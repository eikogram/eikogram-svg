use vectory_vim::{
    Color, Drawing, FontStyle, Geometry, Linecap, Linejoin, LossKind, Paint, PathCommand, Point,
    Shape, Style, Text, TextAnchor, TextRun, Transform, ViewBox,
};

/// Text and tspan runs inside a translated group that sets the font.
const TEXT_FIXTURE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100">
  <g font-family="Helvetica" font-size="12" fill="#000080" transform="translate(5 10)">
    <text x="10" y="20" dx="1" text-anchor="middle">Hello<tspan x="40" dy="4" font-weight="bold" fill="#ff0000">bold</tspan><tspan font-style="italic" font-size="150%">big</tspan><textPath href="#curve">along</textPath></text>
  </g>
</svg>"##;

fn text_of(shape: &Shape) -> &Text {
    let Geometry::Text(text) = &shape.geometry else {
        panic!("expected text geometry, found {:?}", shape.geometry);
    };
    text
}

#[test]
fn svg_text_and_tspans_become_text_runs() {
    let (drawing, losses) = vectory_vim::from_svg_str(TEXT_FIXTURE).expect("fixture converts");
    let Geometry::Group(children) = &drawing.shapes[0].geometry else {
        panic!("expected the group");
    };
    let text = text_of(&children[0]);
    assert_eq!(text.transform, Transform::identity());
    assert_eq!(text.runs.len(), 3);

    // The text's own characters, at its position with the group's
    // translation folded in, in the font the group sets.
    let hello = &text.runs[0];
    assert_eq!(hello.content, "Hello");
    assert_eq!((hello.x, hello.y), (Some(15.0), Some(30.0)));
    assert_eq!((hello.dx, hello.dy), (1.0, 0.0));
    assert_eq!(hello.text_style.font_family.as_deref(), Some("Helvetica"));
    assert_eq!(hello.text_style.font_size, 12.0);
    assert_eq!(hello.text_style.font_weight, 400);
    assert_eq!(hello.text_style.font_style, FontStyle::Normal);
    assert_eq!(hello.text_style.text_anchor, TextAnchor::Middle);
    assert_eq!(hello.style.fill, Some(Paint::Color(Color::rgb(0, 0, 128))));

    // A tspan with its own x keeps the text's y flowing on.
    let bold = &text.runs[1];
    assert_eq!(bold.content, "bold");
    assert_eq!((bold.x, bold.y), (Some(45.0), None));
    assert_eq!((bold.dx, bold.dy), (0.0, 4.0));
    assert_eq!(bold.text_style.font_weight, 700);
    assert_eq!(bold.text_style.text_anchor, TextAnchor::Middle);
    assert_eq!(bold.style.fill, Some(Paint::Color(Color::rgb(255, 0, 0))));

    // A tspan without a position continues where the previous run ended, and
    // a percentage font size is relative to the inherited one.
    let big = &text.runs[2];
    assert_eq!(big.content, "big");
    assert_eq!((big.x, big.y), (None, None));
    assert_eq!((big.dx, big.dy), (0.0, 0.0));
    assert_eq!(big.text_style.font_style, FontStyle::Italic);
    assert_eq!(big.text_style.font_size, 18.0);
    assert_eq!(big.text_style.font_weight, 400);
    assert_eq!(big.style.fill, Some(Paint::Color(Color::rgb(0, 0, 128))));

    let summary: Vec<_> = losses
        .iter()
        .map(|loss| (loss.kind, loss.subject.as_str()))
        .collect();
    assert_eq!(summary, [(LossKind::UnsupportedElement, "textPath")]);
}

fn contents(text: &Text) -> Vec<&str> {
    text.runs.iter().map(|run| run.content.as_str()).collect()
}

#[test]
fn text_mixed_with_tspans_keeps_its_order_and_spaces() {
    let (drawing, losses) = vectory_vim::from_svg_str(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="20">
  <text x="1" y="10">Total: <tspan font-weight="bold">5</tspan> items</text>
</svg>"#,
    )
    .expect("document converts");
    assert!(losses.is_empty(), "{losses:?}");
    let text = text_of(&drawing.shapes[0]);
    assert_eq!(contents(text), ["Total: ", "5", " items"]);
    // The characters after the tspan continue from it, in the text's style.
    assert_eq!((text.runs[2].x, text.runs[2].y), (None, None));
    assert_eq!(text.runs[1].text_style.font_weight, 700);
    assert_eq!(text.runs[2].text_style.font_weight, 400);

    let emitted = vectory_vim::to_svg_string(&drawing);
    let (again, _) = vectory_vim::from_svg_str(&emitted).expect("emitted SVG converts");
    assert_eq!(again, drawing, "{emitted}");
}

#[test]
fn white_space_collapses_as_css_normal_white_space() {
    let (drawing, losses) = vectory_vim::from_svg_str(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="20">
  <text x="1" y="10">  two   spaces	and a tab  </text>
  <text x="1" y="20">
    <tspan>one</tspan>
    <tspan dx="2"> two </tspan>
  </text>
</svg>"#,
    )
    .expect("document converts");
    assert!(losses.is_empty(), "{losses:?}");
    assert_eq!(
        contents(text_of(&drawing.shapes[0])),
        ["two spaces and a tab"]
    );
    // Indentation between tspans is one space, and a space after a space is
    // dropped across the run boundary.
    let indented = text_of(&drawing.shapes[1]);
    assert_eq!(contents(indented), ["one ", "two"]);
    // Leading white space draws nothing, so the first tspan keeps the text's
    // position.
    assert_eq!(
        (indented.runs[0].x, indented.runs[0].y),
        (Some(1.0), Some(20.0))
    );
    assert_eq!(indented.runs[1].dx, 2.0);
}

#[test]
fn a_positioned_tspan_holding_only_a_space_keeps_its_position() {
    let (drawing, losses) = vectory_vim::from_svg_str(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
  <text x="1" y="2">a<tspan x="50"> </tspan>b</text>
  <text x="1" y="5">c<tspan x="60"> </tspan></text>
</svg>"#,
    )
    .expect("document converts");
    assert!(losses.is_empty(), "{losses:?}");
    // The space is placed at x=50, and "b" continues from there.
    let text = text_of(&drawing.shapes[0]);
    let runs: Vec<_> = text
        .runs
        .iter()
        .map(|run| (run.content.as_str(), run.x, run.y))
        .collect();
    assert_eq!(
        runs,
        [
            ("a", Some(1.0), Some(2.0)),
            (" ", Some(50.0), None),
            ("b", None, None),
        ]
    );
    // A trailing space draws nothing, so no empty run is left behind.
    assert_eq!(contents(text_of(&drawing.shapes[1])), ["c"]);

    let emitted = vectory_vim::to_svg_string(&drawing);
    let (again, _) = vectory_vim::from_svg_str(&emitted).expect("emitted SVG converts");
    assert_eq!(again, drawing, "{emitted}");
}

#[test]
fn per_character_positions_beyond_the_first_are_reported() {
    let (drawing, losses) = vectory_vim::from_svg_str(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="20">
  <text x="1 5 9" y="10">abc</text>
</svg>"#,
    )
    .expect("document converts");
    let text = text_of(&drawing.shapes[0]);
    assert_eq!((text.runs[0].x, text.runs[0].y), (Some(1.0), Some(10.0)));
    let summary: Vec<_> = losses
        .iter()
        .map(|loss| (loss.kind, loss.subject.as_str()))
        .collect();
    assert_eq!(summary, [(LossKind::UnsupportedStyleValue, "text@x")]);
}

#[test]
fn a_symbol_font_reaches_its_text_and_is_not_reported() {
    let (drawing, losses) = vectory_vim::from_svg_str(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100">
  <symbol id="s" font-family="Helvetica" font-size="40" font-weight="bold" font-style="italic" text-anchor="end"><text x="1" y="2">sym</text></symbol>
  <use href="#s"/>
</svg>"##,
    )
    .expect("document converts");
    let text = text_of(&drawing.shapes[0]);
    let style = &text.runs[0].text_style;
    assert_eq!(style.font_family.as_deref(), Some("Helvetica"));
    assert_eq!(style.font_size, 40.0);
    assert_eq!(style.font_weight, 700);
    assert_eq!(style.font_style, FontStyle::Italic);
    assert_eq!(style.text_anchor, TextAnchor::End);
    let summary: Vec<_> = losses
        .iter()
        .map(|loss| (loss.kind, loss.subject.as_str()))
        .collect();
    assert_eq!(summary, [(LossKind::UnsupportedAttribute, "symbol@id")]);
}

#[test]
fn text_survives_a_round_trip_through_svg() {
    let (drawing, _) = vectory_vim::from_svg_str(TEXT_FIXTURE).expect("fixture converts");
    let emitted = vectory_vim::to_svg_string(&drawing);
    let (again, losses) = vectory_vim::from_svg_str(&emitted).expect("emitted SVG converts");
    assert_eq!(again, drawing, "{emitted}");
    assert!(losses.is_empty(), "{losses:?}");
}

#[test]
fn a_transform_that_is_not_a_translation_stays_with_the_text() {
    let (drawing, losses) = vectory_vim::from_svg_str(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
  <text transform="matrix(0 1 -1 0 0 0)" x="1" y="2em" font-size="4">a</text>
</svg>"#,
    )
    .expect("document converts");
    assert!(losses.is_empty(), "{losses:?}");
    let text = text_of(&drawing.shapes[0]);
    assert_eq!(
        text.transform,
        Transform::new(0.0, 1.0, -1.0, 0.0, 0.0, 0.0)
    );
    // Positions stay in the text's own coordinates; `em` uses the font size.
    assert_eq!((text.runs[0].x, text.runs[0].y), (Some(1.0), Some(8.0)));

    let emitted = vectory_vim::to_svg_string(&drawing);
    let (again, _) = vectory_vim::from_svg_str(&emitted).expect("emitted SVG converts");
    assert_eq!(again, drawing, "{emitted}");
}

#[test]
fn text_geometry_folds_translations_and_keeps_other_transforms() {
    let mut continued = TextRun::new("b", 0.0, 0.0);
    continued.x = None;
    continued.y = None;
    continued.dx = 2.0;
    let text = Geometry::Text(Text::new(vec![
        TextRun::new("a", 1.0, 2.0),
        continued.clone(),
    ]));
    assert_eq!(text.element_name(), "text");
    assert!(text.to_path().is_empty());

    let Geometry::Text(moved) = text.transformed(Transform::translate(10.0, 20.0)) else {
        panic!("text stays text");
    };
    assert_eq!(moved.transform, Transform::identity());
    assert_eq!((moved.runs[0].x, moved.runs[0].y), (Some(11.0), Some(22.0)));
    assert_eq!(moved.runs[1], continued);

    let Geometry::Text(scaled) = text.transformed(Transform::scale(2.0, 2.0)) else {
        panic!("text stays text");
    };
    assert_eq!(scaled.transform, Transform::scale(2.0, 2.0));
    assert_eq!((scaled.runs[0].x, scaled.runs[0].y), (Some(1.0), Some(2.0)));
}

#[test]
fn document_keeps_grouped_paths_and_presentation() {
    let commands = vec![
        PathCommand::MoveTo(Point::new(1.0, 2.0)),
        PathCommand::LineTo(Point::new(3.0, 4.0)),
        PathCommand::CurveTo {
            c1: Point::new(5.0, 6.0),
            c2: Point::new(7.0, 8.0),
            end: Point::new(9.0, 10.0),
        },
        PathCommand::QuadTo {
            control: Point::new(11.0, 12.0),
            end: Point::new(13.0, 14.0),
        },
        PathCommand::ArcTo {
            rx: 15.0,
            ry: 16.0,
            x_axis_rotation: 30.0,
            large_arc: true,
            sweep: false,
            end: Point::new(17.0, 18.0),
        },
        PathCommand::Close,
    ];
    let style = Style {
        fill: Some(Paint::Color(Color::rgba(10, 20, 30, 128))),
        stroke: Some(Paint::Color(Color::WHITE)),
        stroke_width: 2.5,
        stroke_linecap: Linecap::Round,
        stroke_linejoin: Linejoin::Bevel,
        opacity: 0.75,
        fill_opacity: 0.5,
        stroke_opacity: 0.25,
        ..Style::default()
    };
    let path = Shape::new(Geometry::Path(commands.clone()), style.clone());
    let mut drawing = Drawing::new(640.0, 480.0);
    drawing.view_box = Some(ViewBox {
        min_x: -10.0,
        min_y: -20.0,
        width: 320.0,
        height: 240.0,
    });
    drawing.shapes.push(Shape::new(
        Geometry::Group(vec![path.clone()]),
        Style::default(),
    ));

    assert_eq!((drawing.width, drawing.height), (640.0, 480.0));
    assert_eq!(drawing.shapes[0].geometry.to_path(), commands);
    assert_eq!(path.style, style);
    assert_eq!(path.transform, Transform::identity());
    assert_eq!(drawing.clone(), drawing);
}

#[test]
fn group_transform_composes_outside_child_transform() {
    let mut child = Shape::new(
        Geometry::Path(vec![
            PathCommand::MoveTo(Point::new(1.0, 2.0)),
            PathCommand::LineTo(Point::new(3.0, 4.0)),
            PathCommand::Close,
        ]),
        Style::default(),
    );
    child.transform = Transform::scale(2.0, 3.0);
    let mut group = Shape::new(Geometry::Group(vec![child.clone()]), Style::default());
    group.transform = Transform::translate(10.0, 20.0);

    assert_eq!(
        group.resolved_geometry().to_path(),
        vec![
            PathCommand::MoveTo(Point::new(12.0, 26.0)),
            PathCommand::LineTo(Point::new(16.0, 32.0)),
            PathCommand::Close,
        ]
    );
    assert_eq!(group.geometry, Geometry::Group(vec![child]));
}

#[cfg(feature = "serde")]
#[test]
fn drawing_round_trips_through_serde_json() -> Result<(), serde_json::Error> {
    let mut drawing = Drawing::new(640.0, 480.0);
    drawing.view_box = Some(ViewBox {
        min_x: -10.0,
        min_y: -20.0,
        width: 320.0,
        height: 240.0,
    });
    drawing
        .metadata
        .push(("title".into(), "Sample drawing".into()));
    let mut path = Shape::new(
        Geometry::Path(vec![
            PathCommand::MoveTo(Point::new(2.0, 4.0)),
            PathCommand::ArcTo {
                rx: 10.0,
                ry: 6.0,
                x_axis_rotation: 30.0,
                large_arc: true,
                sweep: false,
                end: Point::new(12.0, 8.0),
            },
            PathCommand::Close,
        ]),
        Style {
            fill: Some(Paint::Color(Color::rgba(10, 20, 30, 128))),
            stroke: Some(Paint::Color(Color::WHITE)),
            stroke_width: 2.5,
            stroke_linecap: Linecap::Round,
            stroke_linejoin: Linejoin::Bevel,
            opacity: 0.75,
            ..Style::default()
        },
    );
    path.transform = Transform::new(2.0, 0.5, -0.25, 3.0, 10.0, 20.0);
    drawing
        .shapes
        .push(Shape::new(Geometry::Group(vec![path]), Style::default()));

    let json = serde_json::to_string(&drawing)?;
    assert_eq!(serde_json::from_str::<Drawing>(&json)?, drawing);
    Ok(())
}
