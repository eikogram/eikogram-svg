//! Reading SVG text into the model.

use crate::error::SvgError;
use crate::model::{Attribute, AttributeValue, SvgDocument, SvgElementName, SvgNode, TextRun};

/// Parses SVG text into a typed document.
///
/// The XML must be well formed, its root element must be `svg`, and every
/// geometry-bearing attribute must hold a value the model can type. Nothing else
/// is validated: paint, CSS, and unknown elements pass through as written.
///
/// The character data of `text` and `tspan` is kept untrimmed, in order, as
/// [`TextRun`]s placed between their child elements; on those two elements
/// `x`, `y`, `dx`, and `dy` are length lists.
///
/// Unknown namespaced attributes keep their qualified names, raw values, and
/// the bindings needed to serialize them. Bindings are stored on each node that
/// uses them, including when the source declaration was on an ancestor.
///
/// # Errors
///
/// Returns [`SvgError::Xml`] for malformed XML, [`SvgError::MissingSvgRoot`]
/// when the root element is not `svg`, and [`SvgError::Path`],
/// [`SvgError::Transform`], or [`SvgError::Numeric`] for a geometry attribute
/// that does not parse.
pub fn parse(text: &str) -> Result<SvgDocument, SvgError> {
    let document = roxmltree::Document::parse(text).map_err(SvgError::Xml)?;
    let root = document.root_element();
    let name = root.tag_name().name();
    if name != "svg" {
        return Err(SvgError::MissingSvgRoot {
            found: name.to_string(),
        });
    }
    let root = convert_node(root)?;
    Ok(SvgDocument { root })
}

/// Converts one XML element into a model node.
fn convert_node(node: roxmltree::Node<'_, '_>) -> Result<SvgNode, SvgError> {
    let name = SvgElementName::from_name(node.tag_name().name());
    let mut attributes = Vec::new();
    let mut namespaces = Vec::new();
    for attribute in node.attributes() {
        let key = match Attribute::from_name(attribute.name(), attribute.namespace()) {
            Some(key) => key,
            None => {
                // Positions retain the actual prefix, even when several prefixes
                // (or the default namespace) refer to the same URI.
                let qualified = &node.document().input_text()[attribute.range_qname()];
                let prefix = qualified.split(':').next().unwrap_or_default();
                let prefix = if prefix == "xlink" {
                    // Known XLink attributes use a canonical prefix. Reserve it
                    // even if the source used that spelling for a foreign URI.
                    let mut index = 1;
                    loop {
                        let candidate = format!("xlink_{index}");
                        if node.lookup_namespace_uri(Some(&candidate)).is_none() {
                            break candidate;
                        }
                        index += 1;
                    }
                } else {
                    prefix.to_string()
                };
                if !namespaces.iter().any(|(name, _)| name == &prefix) {
                    namespaces.push((
                        prefix.clone(),
                        attribute.namespace().unwrap_or_default().to_string(),
                    ));
                }
                Attribute::Other(format!("{prefix}:{}", attribute.name()))
            }
        };
        let value = AttributeValue::parse_on(&name, &key, attribute.value())?;
        attributes.push((key, value));
    }
    let mut children = Vec::new();
    let mut text = String::new();
    let mut text_runs: Vec<TextRun> = Vec::new();
    let mixed_content = name.is_text_content();
    for child in node.children() {
        if child.is_element() {
            children.push(convert_node(child)?);
        } else if child.is_text() {
            let Some(fragment) = child.text() else {
                continue;
            };
            if !mixed_content {
                text.push_str(fragment);
            } else if let Some(run) = text_runs
                .last_mut()
                .filter(|run| run.position == children.len())
            {
                // A comment or processing instruction between two pieces of
                // text does not split the run.
                run.text.push_str(fragment);
            } else if !fragment.is_empty() {
                text_runs.push(TextRun {
                    position: children.len(),
                    text: fragment.to_string(),
                });
            }
        }
    }
    let text = normalize_text(&text);
    Ok(SvgNode {
        name,
        attributes,
        namespaces,
        children,
        text,
        text_runs,
    })
}

/// Trims a node's text and drops it when nothing but whitespace remains.
fn normalize_text(text: &str) -> Option<String> {
    let trimmed = text.trim_matches(|character: char| character.is_whitespace());
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}
