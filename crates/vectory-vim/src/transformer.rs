//! Transformers between the SVG model and the Vector Image Model.
//!
//! [`from_svg`] resolves an [`SvgDocument`] into a [`Drawing`]: it walks the
//! element tree, composes the transform list of every ancestor into the geometry,
//! resolves presentation attributes through inheritance, resolves lengths into
//! user units, and inlines `use` references. A `text` element and its `tspan`
//! children become one [`Geometry::Text`] of runs. Everything it could not
//! carry is reported in the loss ledger.
//!
//! [`to_svg`] is the other direction: it emits canonical SVG for a drawing,
//! writing only the style properties that differ from the parent so that
//! inheritance survives the trip back.
//!
//! # Round-trip
//!
//! For any document SVG can model, `from_svg(to_svg(from_svg(d)))` equals
//! `from_svg(d)`, and the geometry of `to_svg(from_svg(d))` matches the geometry
//! of `d` with its transforms applied, exactly. Nothing is approximated: an arc
//! stays an arc under any affine transform, and a primitive keeps its own
//! geometry type whenever the transform allows it.

use vectory_svg::{
    compose, parse_length, Attribute, AttributeValue, Length, Point, SvgDocument, SvgElementName,
    SvgNode, Transform, TransformOp, Unit, ViewBox,
};

use crate::capability::{attribute_support, element_support};
use crate::color::{parse_color, parse_css_color};
use crate::error::VimError;
use crate::ledger::{Ledger, LossKind};
use crate::model::{
    Drawing, FillRule, FontStyle, Geometry, Linecap, Linejoin, Paint, Shape, Style, Text,
    TextAnchor, TextRun, TextStyle,
};

/// How deep a chain of `use` references may go before it is reported as
/// unresolved.
const MAX_REFERENCE_DEPTH: usize = 16;

/// The reference a percentage resolves against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reference {
    /// The viewport's width.
    Width,
    /// The viewport's height.
    Height,
    /// The viewport's normalized diagonal, `sqrt((width² + height²) / 2)`, which
    /// SVG defines for lengths that have no axis.
    Diagonal,
}

/// What became of a length-valued attribute.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Resolved {
    /// The attribute is absent or empty.
    Absent,
    /// The attribute resolved to a value in user units.
    Value(f64),
    /// The attribute is in a unit that has no fixed size in user units; a loss
    /// has been recorded.
    Unresolved,
}

/// The resolved size of the viewport a document establishes.
#[derive(Debug, Clone, Copy)]
struct Viewport {
    width: f64,
    height: f64,
}

impl Viewport {
    /// The length a percentage of the given reference resolves against.
    fn reference(self, reference: Reference) -> f64 {
        match reference {
            Reference::Width => self.width,
            Reference::Height => self.height,
            Reference::Diagonal => {
                ((self.width * self.width + self.height * self.height) / 2.0).sqrt()
            }
        }
    }
}

/// The coordinate system and resolved style a node is interpreted in.
#[derive(Debug, Clone)]
struct Frame {
    transform: Transform,
    style: Style,
    /// The inherited font, which only text uses but every container passes on.
    text: TextStyle,
}

/// Where the next character of a text goes, as far as the source declared it.
///
/// A value is `None` when no element up to here set it.
#[derive(Debug, Clone, Copy, Default)]
struct Position {
    x: Option<f64>,
    y: Option<f64>,
    dx: Option<f64>,
    dy: Option<f64>,
}

impl Position {
    /// Returns `true` when any value was set by the source.
    fn is_declared(self) -> bool {
        self.x.is_some() || self.y.is_some() || self.dx.is_some() || self.dy.is_some()
    }

    /// This position, with `outer` filling the values it leaves unset.
    fn or(self, outer: Self) -> Self {
        Self {
            x: self.x.or(outer.x),
            y: self.y.or(outer.y),
            dx: self.dx.or(outer.dx),
            dy: self.dy.or(outer.dy),
        }
    }
}

/// Reads an SVG document into a drawing, reporting what it dropped.
///
/// # Errors
///
/// Returns [`VimError::UnexpectedRoot`] when the document's root is not `svg`,
/// [`VimError::MissingViewport`] when the document declares no usable size, and
/// [`VimError::UnresolvablePercentage`] when a root dimension is a percentage
/// and no `viewBox` sizes it.
pub fn from_svg(document: &SvgDocument) -> Result<(Drawing, Vec<crate::ledger::Loss>), VimError> {
    let root = &document.root;
    if root.name != SvgElementName::Svg {
        return Err(VimError::UnexpectedRoot {
            found: root.name.to_string(),
        });
    }
    let view_box = read_view_box(root);
    let viewport = viewport_of(root, view_box)?;
    let mut converter = Converter {
        document,
        viewport,
        ledger: Ledger::new(),
        references: Vec::new(),
    };
    let metadata = read_metadata(root);
    let style = converter.style_of(root, &Style::default());
    let text = converter.text_style_of(root, &TextStyle::default());
    let frame = Frame {
        transform: converter.local_transform(root),
        style,
        text,
    };
    let mut shapes = Vec::new();
    for child in &root.children {
        if matches!(child.name, SvgElementName::Title | SvgElementName::Desc) {
            continue;
        }
        shapes.extend(converter.element_shapes(child, &frame, 0));
    }
    converter.attribute_losses(root);
    Ok((
        Drawing {
            width: viewport.width,
            height: viewport.height,
            view_box,
            shapes,
            metadata,
        },
        converter.ledger.into_losses(),
    ))
}

/// Reads SVG text into a drawing.
///
/// This is [`vectory_svg::parse`] followed by [`from_svg`], for callers that
/// have text rather than a document.
pub fn from_svg_str(text: &str) -> Result<(Drawing, Vec<crate::ledger::Loss>), VimError> {
    let document = SvgDocument::parse(text)?;
    from_svg(&document)
}

/// Writes a drawing as a canonical SVG document.
///
/// Metadata is emitted first, as `title` and `desc` elements, and then the
/// shapes in order. Only the style properties that differ from the parent are
/// written, so an inherited value stays inherited.
pub fn to_svg(drawing: &Drawing) -> SvgDocument {
    let mut root = SvgNode::new(SvgElementName::Svg);
    root.set_attribute(
        Attribute::Width,
        AttributeValue::Length(Length::user_units(drawing.width)),
    );
    root.set_attribute(
        Attribute::Height,
        AttributeValue::Length(Length::user_units(drawing.height)),
    );
    if let Some(view_box) = drawing.view_box {
        root.set_attribute(Attribute::ViewBox, AttributeValue::ViewBox(view_box));
    }
    for (key, value) in &drawing.metadata {
        let name = match key.as_str() {
            "title" => SvgElementName::Title,
            "desc" => SvgElementName::Desc,
            // No SVG element corresponds to any other key.
            _ => continue,
        };
        let mut node = SvgNode::new(name);
        node.text = Some(value.clone());
        root.push_child(node);
    }
    let parent = Style::default();
    for shape in &drawing.shapes {
        if let Some(node) = shape_node(shape, &parent) {
            root.push_child(node);
        }
    }
    SvgDocument::new(root)
}

/// Writes a drawing as canonical SVG text.
pub fn to_svg_string(drawing: &Drawing) -> String {
    to_svg(drawing).to_string()
}

/// Builds one element for a shape.
fn shape_node(shape: &Shape, parent_style: &Style) -> Option<SvgNode> {
    let geometry = shape.resolved_geometry();
    let mut node = SvgNode::new(SvgElementName::from_name(geometry.element_name()));
    match &geometry {
        Geometry::Path(commands) => {
            node.set_attribute(Attribute::D, AttributeValue::Path(commands.clone()));
        }
        Geometry::Rect {
            x,
            y,
            width,
            height,
            rx,
            ry,
        } => {
            set_length(&mut node, Attribute::X, *x);
            set_length(&mut node, Attribute::Y, *y);
            set_length(&mut node, Attribute::Width, *width);
            set_length(&mut node, Attribute::Height, *height);
            if *rx > 0.0 && *ry > 0.0 {
                set_length(&mut node, Attribute::Rx, *rx);
                set_length(&mut node, Attribute::Ry, *ry);
            }
        }
        Geometry::Circle { cx, cy, r } => {
            set_length(&mut node, Attribute::Cx, *cx);
            set_length(&mut node, Attribute::Cy, *cy);
            set_length(&mut node, Attribute::R, *r);
        }
        Geometry::Ellipse { cx, cy, rx, ry } => {
            set_length(&mut node, Attribute::Cx, *cx);
            set_length(&mut node, Attribute::Cy, *cy);
            set_length(&mut node, Attribute::Rx, *rx);
            set_length(&mut node, Attribute::Ry, *ry);
        }
        Geometry::Line { x1, y1, x2, y2 } => {
            set_length(&mut node, Attribute::X1, *x1);
            set_length(&mut node, Attribute::Y1, *y1);
            set_length(&mut node, Attribute::X2, *x2);
            set_length(&mut node, Attribute::Y2, *y2);
        }
        Geometry::Polyline(points) => {
            node.set_attribute(Attribute::Points, AttributeValue::Points(points.clone()));
        }
        Geometry::Polygon(points) => {
            node.set_attribute(Attribute::Points, AttributeValue::Points(points.clone()));
        }
        Geometry::Group(children) => {
            for child in children {
                if let Some(child_node) = shape_node(child, &shape.style) {
                    node.push_child(child_node);
                }
            }
        }
        Geometry::Text(text) => {
            if !text.transform.is_identity() {
                let Transform { a, b, c, d, e, f } = text.transform;
                node.set_attribute(
                    Attribute::Transform,
                    AttributeValue::TransformList(vec![TransformOp::Matrix { a, b, c, d, e, f }]),
                );
            }
            for run in &text.runs {
                node.push_child(run_node(run, &shape.style));
            }
        }
    }
    for (name, value) in shape.style.differences(parent_style) {
        if let Some(attribute) = Attribute::from_name(name, None) {
            node.set_attribute(attribute, AttributeValue::text(&value));
        }
    }
    Some(node)
}

/// Builds the `tspan` for one run of text.
///
/// Every run is written as a `tspan` so that each keeps its own position. The
/// `text` element carries no font, so a run writes the font properties that
/// differ from the initial values, and the style properties that differ from
/// the text's.
fn run_node(run: &TextRun, text_style: &Style) -> SvgNode {
    let mut node = SvgNode::new(SvgElementName::Tspan);
    if let Some(x) = run.x {
        set_length(&mut node, Attribute::X, x);
    }
    if let Some(y) = run.y {
        set_length(&mut node, Attribute::Y, y);
    }
    if run.dx != 0.0 {
        set_length(&mut node, Attribute::Dx, run.dx);
    }
    if run.dy != 0.0 {
        set_length(&mut node, Attribute::Dy, run.dy);
    }
    let properties = run
        .text_style
        .differences(&TextStyle::default())
        .into_iter()
        .chain(run.style.differences(text_style));
    for (name, value) in properties {
        if let Some(attribute) = Attribute::from_name(name, None) {
            node.set_attribute(attribute, AttributeValue::text(&value));
        }
    }
    if !run.content.is_empty() {
        node.text_runs.push(vectory_svg::TextRun {
            position: 0,
            text: run.content.clone(),
        });
    }
    node
}

/// Writes one user-unit length attribute.
fn set_length(node: &mut SvgNode, attribute: Attribute, value: f64) {
    node.set_attribute(attribute, AttributeValue::Length(Length::user_units(value)));
}

/// The conversion state: the source document, the resolved viewport, the ledger,
/// and the chain of references being resolved.
struct Converter<'d> {
    document: &'d SvgDocument,
    viewport: Viewport,
    ledger: Ledger,
    references: Vec<String>,
}

impl<'d> Converter<'d> {
    /// Converts one element into the shapes it draws.
    fn element_shapes(&mut self, node: &'d SvgNode, frame: &Frame, depth: usize) -> Vec<Shape> {
        match &node.name {
            SvgElementName::Title | SvgElementName::Desc => {
                self.ledger.push(
                    LossKind::UnsupportedElement,
                    node.name.to_string(),
                    "non-rendering metadata outside the document root is not carried",
                );
                Vec::new()
            }
            SvgElementName::Style => {
                self.ledger.push(
                    LossKind::UnsupportedElement,
                    "style",
                    "CSS is not modeled, so its declarations are not applied",
                );
                Vec::new()
            }
            SvgElementName::Defs | SvgElementName::Symbol => {
                self.report_definitions(node);
                Vec::new()
            }
            SvgElementName::Use => self.use_shapes(node, frame, depth),
            SvgElementName::G => vec![self.group_shape(node, frame, depth)],
            SvgElementName::Svg => {
                if node.attribute(Attribute::ViewBox).is_some() {
                    self.ledger.push(
                        LossKind::UnsupportedElement,
                        "svg",
                        "a nested viewport is treated as a group and its viewBox is not applied",
                    );
                }
                vec![self.group_shape(node, frame, depth)]
            }
            SvgElementName::Text => self.text_shape(node, frame).into_iter().collect(),
            // A `tspan` draws only inside a `text` element.
            SvgElementName::Tspan | SvgElementName::Other(_) => {
                let name = node.name.to_string();
                self.ledger.push(
                    LossKind::UnsupportedElement,
                    name.clone(),
                    format!("`{name}` is not part of the drawing model"),
                );
                Vec::new()
            }
            shape => match self.primitive_shape(node, frame, &shape.to_string()) {
                Some(primitive) => vec![primitive],
                None => Vec::new(),
            },
        }
    }

    /// Converts a container element into a group shape.
    fn group_shape(&mut self, node: &'d SvgNode, frame: &Frame, depth: usize) -> Shape {
        let style = self.style_of(node, &frame.style);
        let transform = frame.transform.multiply(self.local_transform(node));
        let inner = Frame {
            transform,
            style: style.clone(),
            text: self.text_style_of(node, &frame.text),
        };
        let mut children = Vec::new();
        for child in &node.children {
            children.extend(self.element_shapes(child, &inner, depth));
        }
        self.attribute_losses(node);
        Shape::new(Geometry::Group(children), style)
    }

    /// Reports an element tree the model keeps none of, one entry per element.
    ///
    /// A shape element has no children in the model, so anything nested inside
    /// one — a descriptive element, an animation, a foreign fragment — is
    /// dropped whole.
    fn report_element_tree(&mut self, node: &'d SvgNode) {
        self.ledger.push(
            LossKind::UnsupportedElement,
            node.name.to_string(),
            "content inside a shape element is not carried",
        );
        for child in &node.children {
            self.report_element_tree(child);
        }
    }

    /// Reports every unsupported definition inside a `defs` or `symbol`
    /// element, which is where paint servers and filters live.
    fn report_definitions(&mut self, node: &'d SvgNode) {
        let name = node.name.to_string();
        if element_support(&name).is_none() {
            self.ledger.push(
                LossKind::UnsupportedElement,
                name,
                "a definition the drawing model does not carry",
            );
            return;
        }
        for child in &node.children {
            self.report_definitions(child);
        }
    }

    /// Converts one shape element.
    fn primitive_shape(&mut self, node: &'d SvgNode, frame: &Frame, name: &str) -> Option<Shape> {
        if is_hidden(node) {
            self.ledger.push(
                LossKind::UnrenderableElement,
                name.to_string(),
                "`display` is `none`, so the element draws nothing",
            );
            return None;
        }
        let style = self.style_of(node, &frame.style);
        let local = self.geometry_of(node)?;
        let transform = frame.transform.multiply(self.local_transform(node));
        let geometry = local.transformed(transform);
        for child in &node.children {
            self.report_element_tree(child);
        }
        self.attribute_losses(node);
        Some(Shape {
            geometry,
            style,
            transform: Transform::identity(),
        })
    }

    /// Converts a `text` element and its `tspan` descendants into one text
    /// shape.
    ///
    /// Characters and `tspan` children become runs in source order. White
    /// space collapses as CSS `white-space: normal` collapses it: every
    /// sequence becomes one space, a space after a space is dropped even
    /// across a run boundary, and the text's leading and trailing space go.
    /// A `text` element's `x`, `y`, `dx` and `dy` place the first character
    /// drawn, whichever run it is in, unless that run's `tspan` sets its own.
    /// Any other child — `textPath`, `a`, an animation — is reported and
    /// dropped with its content.
    fn text_shape(&mut self, node: &'d SvgNode, frame: &Frame) -> Option<Shape> {
        if is_hidden(node) {
            self.ledger.push(
                LossKind::UnrenderableElement,
                "text",
                "`display` is `none`, so the element draws nothing",
            );
            return None;
        }
        let style = self.style_of(node, &frame.style);
        let text_style = self.text_style_of(node, &frame.text);
        let own = self.position_of(node, &text_style);
        let start = Position {
            x: Some(own.x.unwrap_or(0.0)),
            y: Some(own.y.unwrap_or(0.0)),
            ..own
        };
        let mut runs = Vec::new();
        self.text_runs(node, &style, &text_style, Some(start), &mut runs);
        // The text's trailing space draws nothing; a run left empty by that,
        // such as a positioned lone space, goes with it.
        while let Some(last) = runs.last_mut() {
            let kept = last.content.trim_end_matches(' ').len();
            last.content.truncate(kept);
            if !last.content.is_empty() {
                break;
            }
            runs.pop();
        }
        let transform = frame.transform.multiply(self.local_transform(node));
        self.attribute_losses(node);
        Some(Shape::new(
            Geometry::Text(Text::new(runs).transformed(transform)),
            style,
        ))
    }

    /// Appends the runs of one text content element and its descendants.
    ///
    /// `pending` is the position no character has used yet; it is returned
    /// when this element drew nothing, so that the next sibling uses it.
    fn text_runs(
        &mut self,
        node: &'d SvgNode,
        style: &Style,
        text_style: &TextStyle,
        mut pending: Option<Position>,
        runs: &mut Vec<TextRun>,
    ) -> Option<Position> {
        // The parser keeps text content in `text_runs`; `text` only holds
        // characters on a node built by hand.
        if let Some(content) = &node.text {
            push_characters(runs, content, &mut pending, text_style, style);
        }
        let mut characters = node.text_runs.iter().peekable();
        for (index, child) in node.children.iter().enumerate() {
            while let Some(run) = characters.next_if(|run| run.position <= index) {
                push_characters(runs, &run.text, &mut pending, text_style, style);
            }
            if child.name != SvgElementName::Tspan {
                let name = child.name.to_string();
                self.ledger.push(
                    LossKind::UnsupportedElement,
                    name.clone(),
                    format!("`{name}` inside text is not carried, nor is its content"),
                );
                continue;
            }
            if is_hidden(child) {
                self.ledger.push(
                    LossKind::UnrenderableElement,
                    "tspan",
                    "`display` is `none`, so the element draws nothing",
                );
                continue;
            }
            let child_style = self.style_of(child, style);
            let child_text = self.text_style_of(child, text_style);
            let own = self.position_of(child, &child_text);
            let outer = pending;
            let start = own.or(outer.unwrap_or_default());
            let left = self.text_runs(child, &child_style, &child_text, Some(start), runs);
            // A tspan that drew nothing leaves the outer position unused.
            pending = left.and(outer);
            self.attribute_losses(child);
        }
        for run in characters {
            push_characters(runs, &run.text, &mut pending, text_style, style);
        }
        pending
    }

    /// Reads the `x`, `y`, `dx` and `dy` a text content element declares.
    fn position_of(&mut self, node: &SvgNode, text_style: &TextStyle) -> Position {
        let size = text_style.font_size;
        Position {
            x: self.text_length(node, Attribute::X, Reference::Width, size),
            y: self.text_length(node, Attribute::Y, Reference::Height, size),
            dx: self.text_length(node, Attribute::Dx, Reference::Width, size),
            dy: self.text_length(node, Attribute::Dy, Reference::Height, size),
        }
    }

    /// Reads one length of a text position: the first entry of the list,
    /// which places the first character. Further entries place one character
    /// each and are reported, since glyphs are not modeled. `em` resolves
    /// against the font size; a length that does not resolve is reported and
    /// ignored.
    fn text_length(
        &mut self,
        node: &SvgNode,
        attribute: Attribute,
        reference: Reference,
        font_size: f64,
    ) -> Option<f64> {
        let (length, count) = match node.attribute(attribute.clone()) {
            Some(AttributeValue::Length(length)) => (*length, 1),
            Some(AttributeValue::LengthList(lengths)) => (*lengths.first()?, lengths.len()),
            _ => return None,
        };
        let subject = format!("{}@{attribute}", node.name);
        if count > 1 {
            self.ledger.push(
                LossKind::UnsupportedStyleValue,
                subject.clone(),
                format!(
                    "only the first of {count} values is used; per-character positions are not \
                     modeled"
                ),
            );
        }
        let value = match length.unit {
            Unit::Em => Some(length.value * font_size),
            Unit::Percent => Some(self.viewport.reference(reference) * length.value / 100.0),
            unit => unit.user_units().map(|scale| length.value * scale),
        };
        if value.is_none() {
            self.ledger.push(
                LossKind::UnresolvableUnit,
                subject,
                format!("`{attribute}` has no fixed size in user units, so it was ignored"),
            );
        }
        value
    }

    /// Resolves an element's font properties on top of a parent's.
    fn text_style_of(&mut self, node: &SvgNode, parent: &TextStyle) -> TextStyle {
        let mut text_style = parent.clone();
        let element = node.name.to_string();
        for (attribute, value) in &node.attributes {
            let Attribute::Other(name) = attribute else {
                continue;
            };
            let text = match value {
                AttributeValue::Text(text) => text.trim().to_string(),
                _ => continue,
            };
            if text.is_empty() || text.eq_ignore_ascii_case("inherit") {
                continue;
            }
            let mut accepted = true;
            match name.as_str() {
                "font-family" => text_style.font_family = Some(text.clone()),
                "font-size" => match parse_font_size(&text, parent.font_size) {
                    Some(size) => text_style.font_size = size,
                    None => accepted = false,
                },
                "font-weight" => match parse_font_weight(&text, parent.font_weight) {
                    Some(weight) => text_style.font_weight = weight,
                    None => accepted = false,
                },
                "font-style" => match FontStyle::parse(&text) {
                    Some(font_style) => text_style.font_style = font_style,
                    None => accepted = false,
                },
                "text-anchor" => match TextAnchor::parse(&text) {
                    Some(anchor) => text_style.text_anchor = anchor,
                    None => accepted = false,
                },
                _ => {}
            }
            if !accepted {
                self.ledger.push(
                    LossKind::UnsupportedStyleValue,
                    format!("{element}@{name}"),
                    format!("`{text}` is not a value the model understands"),
                );
            }
        }
        text_style
    }

    /// Reads an element's geometry in its own coordinate system.
    fn geometry_of(&mut self, node: &'d SvgNode) -> Option<Geometry> {
        let element = node.name.to_string();
        let unrenderable = |converter: &mut Self, detail: &str| {
            converter.ledger.push(
                LossKind::UnrenderableElement,
                element.clone(),
                detail.to_string(),
            );
        };
        match node.name {
            SvgElementName::Path => {
                let commands = match node.attribute(Attribute::D) {
                    Some(AttributeValue::Path(commands)) => commands.clone(),
                    Some(AttributeValue::Empty) => Vec::new(),
                    _ => {
                        unrenderable(self, "`d` is missing, so there is nothing to draw");
                        return None;
                    }
                };
                Some(Geometry::Path(commands))
            }
            SvgElementName::Rect => {
                let x = self.dimension(node, Attribute::X, Reference::Width, 0.0, &element);
                let y = self.dimension(node, Attribute::Y, Reference::Height, 0.0, &element);
                let width = match self.optional_dimension(node, Attribute::Width, Reference::Width)
                {
                    Resolved::Value(value) if value >= 0.0 => value,
                    Resolved::Value(_) => {
                        unrenderable(self, "`width` is negative");
                        return None;
                    }
                    _ => {
                        unrenderable(self, "`width` is missing, so there is nothing to draw");
                        return None;
                    }
                };
                let height =
                    match self.optional_dimension(node, Attribute::Height, Reference::Height) {
                        Resolved::Value(value) if value >= 0.0 => value,
                        Resolved::Value(_) => {
                            unrenderable(self, "`height` is negative");
                            return None;
                        }
                        _ => {
                            unrenderable(self, "`height` is missing, so there is nothing to draw");
                            return None;
                        }
                    };
                let (rx, ry) = match (
                    self.optional_dimension(node, Attribute::Rx, Reference::Width),
                    self.optional_dimension(node, Attribute::Ry, Reference::Height),
                ) {
                    (Resolved::Value(rx), Resolved::Value(ry)) => (rx, ry),
                    (Resolved::Value(radius), _) | (_, Resolved::Value(radius)) => (radius, radius),
                    _ => (0.0, 0.0),
                };
                if rx < 0.0 || ry < 0.0 {
                    unrenderable(self, "a corner radius is negative");
                    return None;
                }
                Some(Geometry::Rect {
                    x,
                    y,
                    width,
                    height,
                    rx,
                    ry,
                })
            }
            SvgElementName::Circle => {
                let cx = self.dimension(node, Attribute::Cx, Reference::Width, 0.0, &element);
                let cy = self.dimension(node, Attribute::Cy, Reference::Height, 0.0, &element);
                let r = match self.optional_dimension(node, Attribute::R, Reference::Diagonal) {
                    Resolved::Value(value) if value >= 0.0 => value,
                    Resolved::Value(_) => {
                        unrenderable(self, "`r` is negative");
                        return None;
                    }
                    _ => {
                        unrenderable(self, "`r` is missing, so there is nothing to draw");
                        return None;
                    }
                };
                Some(Geometry::Circle { cx, cy, r })
            }
            SvgElementName::Ellipse => {
                let cx = self.dimension(node, Attribute::Cx, Reference::Width, 0.0, &element);
                let cy = self.dimension(node, Attribute::Cy, Reference::Height, 0.0, &element);
                let (rx, ry) = match (
                    self.optional_dimension(node, Attribute::Rx, Reference::Width),
                    self.optional_dimension(node, Attribute::Ry, Reference::Height),
                ) {
                    (Resolved::Value(rx), Resolved::Value(ry)) if rx >= 0.0 && ry >= 0.0 => {
                        (rx, ry)
                    }
                    _ => {
                        unrenderable(self, "`rx` and `ry` must both be present and not negative");
                        return None;
                    }
                };
                Some(Geometry::Ellipse { cx, cy, rx, ry })
            }
            SvgElementName::Line => {
                let x1 = self.dimension(node, Attribute::X1, Reference::Width, 0.0, &element);
                let y1 = self.dimension(node, Attribute::Y1, Reference::Height, 0.0, &element);
                let x2 = self.dimension(node, Attribute::X2, Reference::Width, 0.0, &element);
                let y2 = self.dimension(node, Attribute::Y2, Reference::Height, 0.0, &element);
                Some(Geometry::Line { x1, y1, x2, y2 })
            }
            SvgElementName::Polyline => {
                let points = self.points_of(node, &element)?;
                Some(Geometry::Polyline(points))
            }
            SvgElementName::Polygon => {
                let points = self.points_of(node, &element)?;
                Some(Geometry::Polygon(points))
            }
            _ => None,
        }
    }

    /// Reads a `points` attribute, which must be present and non-empty for the
    /// element to draw anything.
    fn points_of(&mut self, node: &'d SvgNode, element: &str) -> Option<Vec<Point>> {
        match node.attribute(Attribute::Points) {
            Some(AttributeValue::Points(points)) if !points.is_empty() => Some(points.clone()),
            _ => {
                self.ledger.push(
                    LossKind::UnrenderableElement,
                    element.to_string(),
                    "`points` is missing or empty, so there is nothing to draw",
                );
                None
            }
        }
    }

    /// Inlines a `use` element: the referenced element is drawn as if it were a
    /// child, at the offset the `use` gives, inheriting the `use` element's
    /// style.
    fn use_shapes(&mut self, node: &'d SvgNode, frame: &Frame, depth: usize) -> Vec<Shape> {
        let reference = node
            .attribute(Attribute::Href)
            .or_else(|| node.attribute(Attribute::XlinkHref))
            .map(std::string::ToString::to_string);
        let target_id = match reference
            .as_deref()
            .and_then(|text| text.trim().strip_prefix('#'))
        {
            Some(id) if !id.is_empty() => id.to_string(),
            _ => {
                self.ledger.push(
                    LossKind::UnresolvedReference,
                    "use".to_string(),
                    "the element carries no fragment reference",
                );
                return Vec::new();
            }
        };
        let missing = |converter: &mut Self, detail: &str| {
            converter.ledger.push(
                LossKind::UnresolvedReference,
                format!("use#{target_id}"),
                detail.to_string(),
            );
        };
        let target = match self.document.root.find_by_id(&target_id) {
            Some(target) => target,
            None => {
                missing(self, "no element in the document carries that id");
                return Vec::new();
            }
        };
        if self.references.contains(&target_id) {
            missing(self, "the reference chain is circular");
            return Vec::new();
        }
        if depth >= MAX_REFERENCE_DEPTH {
            missing(self, "the reference chain is nested too deeply");
            return Vec::new();
        }
        if matches!(target.name, SvgElementName::Defs | SvgElementName::Use) {
            missing(self, "the referenced element cannot be instantiated");
            return Vec::new();
        }
        let style = self.style_of(node, &frame.style);
        let x = self.dimension(node, Attribute::X, Reference::Width, 0.0, "use");
        let y = self.dimension(node, Attribute::Y, Reference::Height, 0.0, "use");
        let transform = frame
            .transform
            .multiply(self.local_transform(node))
            .multiply(Transform::translate(x, y));
        let text = self.text_style_of(node, &frame.text);
        let inner = Frame {
            transform,
            style,
            text,
        };
        self.references.push(target_id.clone());
        let shapes = match target.name {
            SvgElementName::Svg | SvgElementName::Symbol => {
                let group = self.group_shape(target, &inner, depth + 1);
                match group.geometry {
                    Geometry::Group(children) => children,
                    other => vec![Shape::new(other, group.style)],
                }
            }
            _ => self.element_shapes(target, &inner, depth + 1),
        };
        self.references.pop();
        self.attribute_losses(node);
        shapes
    }

    /// Resolves an element's presentation attributes on top of a parent style.
    fn style_of(&mut self, node: &SvgNode, parent: &Style) -> Style {
        let mut style = parent.clone();
        let element = node.name.to_string();
        for (attribute, value) in &node.attributes {
            let text = match value {
                AttributeValue::Text(text) => text.trim().to_string(),
                _ => continue,
            };
            if text.is_empty() || text.eq_ignore_ascii_case("inherit") {
                continue;
            }
            let rejected = |converter: &mut Self, detail: String| {
                converter.ledger.push(
                    LossKind::UnsupportedStyleValue,
                    format!("{element}@{attribute}"),
                    detail,
                );
            };
            match attribute {
                Attribute::Fill => match parse_paint(&text) {
                    Some(paint @ Paint::Uri(_)) => {
                        self.paint_definition_loss(&element, attribute.clone(), &paint);
                        style.fill = Some(paint);
                    }
                    Some(paint) => style.fill = Some(paint),
                    None => rejected(
                        self,
                        format!("`{text}` is not a paint the model understands"),
                    ),
                },
                Attribute::Stroke => match parse_paint(&text) {
                    Some(paint @ Paint::Uri(_)) => {
                        self.paint_definition_loss(&element, attribute.clone(), &paint);
                        style.stroke = Some(paint);
                    }
                    Some(paint) => style.stroke = Some(paint),
                    None => rejected(
                        self,
                        format!("`{text}` is not a paint the model understands"),
                    ),
                },
                Attribute::StrokeWidth => match self.unit_length(&text) {
                    Resolved::Value(value) => style.stroke_width = value,
                    Resolved::Unresolved => self.ledger.push(
                        LossKind::UnresolvableUnit,
                        format!("{element}@{attribute}"),
                        format!("`{text}` has no fixed size in user units, so 1 was used"),
                    ),
                    Resolved::Absent => rejected(
                        self,
                        format!("`{text}` is not a length the model understands"),
                    ),
                },
                Attribute::StrokeLinecap => match Linecap::parse(&text) {
                    Some(linecap) => style.stroke_linecap = linecap,
                    None => rejected(self, format!("`{text}` is not a line cap")),
                },
                Attribute::StrokeLinejoin => match Linejoin::parse(&text) {
                    Some(linejoin) => style.stroke_linejoin = linejoin,
                    None => rejected(self, format!("`{text}` is not a line join")),
                },
                Attribute::FillRule => match FillRule::parse(&text) {
                    Some(rule) => style.fill_rule = rule,
                    None => rejected(self, format!("`{text}` is not a fill rule")),
                },
                Attribute::Opacity => match parse_alpha(&text) {
                    Some(alpha) => style.opacity = alpha,
                    None => rejected(self, format!("`{text}` is not an opacity")),
                },
                Attribute::FillOpacity => match parse_alpha(&text) {
                    Some(alpha) => style.fill_opacity = alpha,
                    None => rejected(self, format!("`{text}` is not an opacity")),
                },
                Attribute::StrokeOpacity => match parse_alpha(&text) {
                    Some(alpha) => style.stroke_opacity = alpha,
                    None => rejected(self, format!("`{text}` is not an opacity")),
                },
                _ => {}
            }
        }
        style
    }

    /// Records that a paint names a paint server the model keeps only as a
    /// reference: the reference survives in [`Paint::Uri`], the definition does
    /// not, so the drawing cannot show what the source showed.
    fn paint_definition_loss(&mut self, element: &str, attribute: Attribute, paint: &Paint) {
        self.ledger.push(
            LossKind::UnsupportedPaintDefinition,
            format!("{element}@{attribute}"),
            match paint {
                Paint::Uri(reference) => {
                    format!("`url({reference})` names a paint server that is not modeled")
                }
                _ => "the paint names a paint server that is not modeled".to_string(),
            },
        );
    }

    /// Records the attributes the model does not read.
    fn attribute_losses(&mut self, node: &SvgNode) {
        let element = node.name.to_string();
        for (attribute, _) in &node.attributes {
            let name = attribute.to_string();
            if attribute_support(&element, &name).is_none() {
                self.ledger.push(
                    LossKind::UnsupportedAttribute,
                    format!("{element}@{name}"),
                    "the drawing model does not carry this attribute",
                );
            }
        }
    }

    /// Reads one length-valued attribute, falling back to `default`.
    fn dimension(
        &mut self,
        node: &SvgNode,
        attribute: Attribute,
        reference: Reference,
        default: f64,
        element: &str,
    ) -> f64 {
        match self.optional_dimension(node, attribute.clone(), reference) {
            Resolved::Value(value) => value,
            Resolved::Absent => default,
            Resolved::Unresolved => {
                self.ledger.push(
                    LossKind::UnresolvableUnit,
                    format!("{element}@{attribute}"),
                    format!(
                        "`{}` has no fixed size in user units, so {default} was used",
                        attribute
                    ),
                );
                default
            }
        }
    }

    /// Reads one length-valued attribute without a default.
    fn optional_dimension(
        &mut self,
        node: &SvgNode,
        attribute: Attribute,
        reference: Reference,
    ) -> Resolved {
        let length = match node.attribute(attribute) {
            Some(AttributeValue::Length(length)) => *length,
            _ => return Resolved::Absent,
        };
        if let Some(scale) = length.unit.user_units() {
            return Resolved::Value(length.value * scale);
        }
        if length.unit == Unit::Percent {
            return Resolved::Value(self.viewport.reference(reference) * length.value / 100.0);
        }
        Resolved::Unresolved
    }

    /// Reads a length written in a style property, which has no attribute to
    /// read from and resolves percentages against the viewport.
    fn unit_length(&self, text: &str) -> Resolved {
        let length = match parse_length(text) {
            Some(length) => length,
            None => return Resolved::Absent,
        };
        if let Some(scale) = length.unit.user_units() {
            return Resolved::Value(length.value * scale);
        }
        if length.unit == Unit::Percent {
            return Resolved::Value(
                self.viewport.reference(Reference::Diagonal) * length.value / 100.0,
            );
        }
        Resolved::Unresolved
    }

    /// The transform list an element declares, on its own.
    fn local_transform(&self, node: &SvgNode) -> Transform {
        match node.attribute(Attribute::Transform) {
            Some(AttributeValue::TransformList(ops)) => compose(ops),
            _ => Transform::identity(),
        }
    }
}

/// Returns `true` when the element carries `display="none"`.
fn is_hidden(node: &SvgNode) -> bool {
    match node.attribute(Attribute::Display) {
        Some(AttributeValue::Text(text)) => text.trim().eq_ignore_ascii_case("none"),
        _ => false,
    }
}

/// Reads a document's `viewBox`.
fn read_view_box(root: &SvgNode) -> Option<ViewBox> {
    match root.attribute(Attribute::ViewBox) {
        Some(AttributeValue::ViewBox(view_box)) => Some(*view_box),
        _ => None,
    }
}

/// Reads the `title` and `desc` children of the document root.
fn read_metadata(root: &SvgNode) -> Vec<(String, String)> {
    let mut metadata = Vec::new();
    for child in &root.children {
        let key = match child.name {
            SvgElementName::Title => "title",
            SvgElementName::Desc => "desc",
            _ => continue,
        };
        metadata.push((key.to_string(), child.text.clone().unwrap_or_default()));
    }
    metadata
}

/// Resolves the size of the viewport a document establishes.
///
/// A `width` or `height` that is absent falls back to the corresponding
/// `viewBox` dimension, and a percentage resolves against the `viewBox` too,
/// which is the practical stand-in for the outer viewport a standalone document
/// does not have.
fn viewport_of(root: &SvgNode, view_box: Option<ViewBox>) -> Result<Viewport, VimError> {
    let width = dimension_of(root, Attribute::Width, view_box.map(|view| view.width))?;
    let height = dimension_of(root, Attribute::Height, view_box.map(|view| view.height))?;
    match (width, height) {
        (Some(width), Some(height)) => Ok(Viewport { width, height }),
        _ => Err(VimError::MissingViewport),
    }
}

/// Resolves one root dimension.
fn dimension_of(
    root: &SvgNode,
    attribute: Attribute,
    fallback: Option<f64>,
) -> Result<Option<f64>, VimError> {
    let length = match root.attribute(attribute.clone()) {
        Some(AttributeValue::Length(length)) => *length,
        _ => return Ok(fallback),
    };
    if let Some(scale) = length.unit.user_units() {
        return Ok(Some(length.value * scale));
    }
    if length.unit == Unit::Percent {
        return match fallback {
            Some(base) => Ok(Some(base * length.value / 100.0)),
            None => Err(VimError::UnresolvablePercentage {
                attribute: attribute.to_string(),
            }),
        };
    }
    Ok(fallback)
}

/// Parses a paint value: a color, `none`, `currentColor`, or a `url()`
/// reference with an optional fallback.
///
/// A fallback after a reference is consumed and ignored, because the model keeps
/// the reference rather than a substitute for it.
fn parse_paint(text: &str) -> Option<Paint> {
    let trimmed = text.trim();
    if trimmed.eq_ignore_ascii_case("none") {
        return Some(Paint::None);
    }
    if trimmed.eq_ignore_ascii_case("currentColor") {
        return Some(Paint::CurrentColor);
    }
    let lower = trimmed.to_ascii_lowercase();
    if let Some(body) = lower.strip_prefix("url(") {
        let end = body.find(')')?;
        let reference = body[..end]
            .trim()
            .trim_matches(|character| character == '"' || character == '\'');
        if reference.is_empty() {
            return None;
        }
        return Some(Paint::Uri(reference.to_string()));
    }
    // Colors the sRGB parser reads keep their 8-bit form; the rest keep the
    // space they were written in.
    match parse_color(trimmed) {
        Some(color) => Some(Paint::Color(color)),
        // Every other form is a function; skipping plain words keeps a
        // rejected keyword from costing a second parse.
        None if trimmed.contains('(') => {
            parse_css_color(trimmed).map(|color| Paint::Css(Box::new(color)))
        }
        None => None,
    }
}

/// Appends character data to the runs of a text, collapsing its white space.
///
/// A space that would follow a space, or open the text, is dropped. Data that
/// is only a space joins the run before it, so it takes no position of its
/// own; the first run that draws a character takes `pending`.
fn push_characters(
    runs: &mut Vec<TextRun>,
    raw: &str,
    pending: &mut Option<Position>,
    text_style: &TextStyle,
    style: &Style,
) {
    let mut content = collapse_whitespace(raw);
    let after_space = match runs.last() {
        Some(run) => run.content.ends_with(' '),
        None => true,
    };
    if after_space {
        if let Some(rest) = content.strip_prefix(' ') {
            content = rest.to_string();
        }
    }
    if content.is_empty() {
        return;
    }
    // A lone space with no declared position joins the run before it; one a
    // tspan positioned keeps that position as a run of its own.
    let declared = pending.is_some_and(Position::is_declared);
    if content == " " && !declared {
        if let Some(last) = runs.last_mut() {
            last.content.push(' ');
        }
        return;
    }
    let at = pending.take().unwrap_or_default();
    runs.push(TextRun {
        content,
        x: at.x,
        y: at.y,
        dx: at.dx.unwrap_or(0.0),
        dy: at.dy.unwrap_or(0.0),
        text_style: text_style.clone(),
        style: style.clone(),
    });
}

/// Turns every sequence of XML white space into one space.
fn collapse_whitespace(text: &str) -> String {
    let mut collapsed = String::with_capacity(text.len());
    let mut in_space = false;
    for character in text.chars() {
        if matches!(character, ' ' | '\t' | '\n' | '\r') {
            if !in_space {
                collapsed.push(' ');
            }
            in_space = true;
        } else {
            collapsed.push(character);
            in_space = false;
        }
    }
    collapsed
}

/// Parses a `font-size`: an absolute or relative keyword, or a length, where
/// `em` and `%` are relative to the parent's size and `ex` is taken as half an
/// `em`, the CSS fallback when no font metrics are available.
fn parse_font_size(text: &str, parent: f64) -> Option<f64> {
    let keyword = match text {
        "xx-small" => Some(9.0),
        "x-small" => Some(10.0),
        "small" => Some(13.0),
        "medium" => Some(16.0),
        "large" => Some(18.0),
        "x-large" => Some(24.0),
        "xx-large" => Some(32.0),
        "xxx-large" => Some(48.0),
        "smaller" => Some(parent / 1.2),
        "larger" => Some(parent * 1.2),
        _ => None,
    };
    let size = match keyword {
        Some(size) => size,
        None => {
            let length = parse_length(text)?;
            match length.unit {
                Unit::Em => length.value * parent,
                Unit::Ex => length.value * parent / 2.0,
                Unit::Percent => length.value * parent / 100.0,
                unit => length.value * unit.user_units()?,
            }
        }
    };
    (size.is_finite() && size >= 0.0).then_some(size)
}

/// Parses a `font-weight`: `normal`, `bold`, a number from 1 to 1000, or
/// `bolder` and `lighter` relative to the parent's weight, as CSS maps them.
fn parse_font_weight(text: &str, parent: u16) -> Option<u16> {
    match text {
        "normal" => Some(400),
        "bold" => Some(700),
        "bolder" => Some(match parent {
            0..=349 => 400,
            350..=549 => 700,
            550..=899 => 900,
            _ => parent,
        }),
        "lighter" => Some(match parent {
            0..=99 => parent,
            100..=549 => 100,
            550..=749 => 400,
            _ => 700,
        }),
        _ => text
            .parse::<u16>()
            .ok()
            .filter(|weight| (1..=1000).contains(weight)),
    }
}

/// Parses an opacity: a number in `0..=1` or a percentage, clamped.
fn parse_alpha(text: &str) -> Option<f64> {
    let value = match text.strip_suffix('%') {
        Some(percent) => percent.trim().parse::<f64>().ok()? / 100.0,
        None => text.parse::<f64>().ok()?,
    };
    if !value.is_finite() {
        return None;
    }
    Some(value.clamp(0.0, 1.0))
}
