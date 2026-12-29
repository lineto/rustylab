//! New sidebearings, written into the layers they change.

use std::collections::{HashMap, HashSet};

use crate::edits::{block, deeper, space_inside, Edits};
use crate::json::{quoted, Node};
use crate::nodes::points;
use crate::read::{label, position, reference, transform, Shared};
use crate::{Error, Transform};

/// New sidebearings of one layer: how much each side grows.
#[derive(Clone, Debug, PartialEq)]
pub struct Spacing {
    pub glyph: String,
    pub layer: String,
    pub left: f64,
    pub right: f64,
}

pub(crate) fn edits(text: &str, root: &Node, changes: &[Spacing]) -> Result<Edits, Error> {
    if changes.iter().any(|each| !each.left.is_finite() || !each.right.is_finite()) {
        return Err(Error::NotFinite);
    }
    let Some(font) = root.get("font") else { return Ok(Edits::default()) };
    let changes = changes.iter().map(|each| ((each.glyph.as_str(), each.layer.as_str()), (each.left, each.right)));
    let mut spacer = Spacer { text, shared: Shared::of(font), changes: changes.collect(), edits: Edits::default() };
    for glyph in font.list("glyphs") {
        for layer in glyph.list("layers") {
            spacer.layer(layer, glyph.text("name").unwrap_or_default())?;
        }
    }
    Ok(spacer.edits)
}

struct Spacer<'a> {
    text: &'a str,
    shared: Shared<'a>,
    changes: HashMap<(&'a str, &'a str), (f64, f64)>,
    edits: Edits,
}

/// The layer whose shapes are placed.
#[derive(Clone, Copy)]
struct Place<'a> {
    glyph: &'a str,
    layer: &'a str,
}

impl Place<'_> {
    fn unsupported(self, what: &str) -> Error {
        Error::Unsupported { glyph: self.glyph.to_owned(), what: what.to_owned() }
    }
}

impl<'a> Spacer<'a> {
    fn layer(&mut self, node: &'a Node, glyph: &'a str) -> Result<(), Error> {
        let layer = node.text("name").unwrap_or_default();
        let (left, right) = self.changes.get(&(glyph, layer)).copied().unwrap_or_default();
        if left + right != 0.0 {
            let advance = node.number("advanceWidth", 0.0)?;
            self.edits.set(self.text, node, "advanceWidth", number(advance + left + right));
        }
        for element in node.list("elements") {
            self.shape(element, left, Place { glyph, layer })?;
        }
        if left != 0.0 {
            for line in ["guidelines", "hints", "zones"].iter().flat_map(|key| node.list(key)) {
                self.guideline(line, left)?;
            }
            for anchor in node.list("anchors") {
                self.position(anchor, "point", left)?;
            }
        }
        Ok(())
    }

    /// Move one shape by `x`, and a component also back by the change of its
    /// glyph.
    fn shape(&mut self, node: &'a Node, x: f64, place: Place<'a>) -> Result<(), Error> {
        if is_shared(node) {
            return if x != 0.0 || self.shows_change(node, place.layer)? {
                Err(place.unsupported("an element used in several places"))
            } else {
                Ok(())
            };
        }
        let data = node.get("elementData");
        let resolved = data.map(|data| self.shared.resolve(data)).transpose()?;

        let base = match node.get("component").or_else(|| resolved?.get("component")) {
            Some(component) => self.change_of(self.shared.resolve(component)?, place.layer),
            None => 0.0,
        };
        if let Some(group) = resolved.and_then(|data| data.get("composite")) {
            if !data.is_some_and(is_shared) && !is_shared(group) {
                for include in group.list("includes") {
                    self.shape(include, 0.0, place)?;
                }
            } else if self.shows_change(node, place.layer)? {
                return Err(place.unsupported("a component inside a shared group"));
            }
        }

        let key = if node.get("tx").is_some() { "tx" } else { "transform" };
        let held = node.get(key);
        if held.is_some_and(|held| (x, base) != (0.0, 0.0) && is_shared(held)) {
            return Err(place.unsupported("a transform used in several places"));
        }
        // The glyph of a component moves inside the transform:
        let Transform { x_scale, xy_scale, x_offset, y_offset, .. } = held.map(transform).transpose()?.unwrap_or_default();
        let (x, y) = (x - x_scale * base, -xy_scale * base);
        if (x, y) == (0.0, 0.0) {
            return Ok(());
        }
        match (held, data.and_then(plain_nodes)) {
            (None, Some(nodes)) => self.nodes(&nodes, x)?,
            (Some(held), _) => {
                if x != 0.0 {
                    self.edits.set(self.text, held, "xOffset", number(x_offset + x));
                }
                if y != 0.0 {
                    self.edits.set(self.text, held, "yOffset", number(y_offset + y));
                }
            }
            (None, None) => {
                let outer = space_inside(self.text, node);
                let entry = format!("\"xOffset\":{}", number(x));
                self.edits.set(self.text, node, key, block(['{', '}'], &[entry], outer, &deeper(outer)));
            }
        }
        Ok(())
    }

    /// Whether a shape shows a changed glyph, itself or in the groups it holds.
    fn shows_change(&self, shape: &'a Node, layer: &'a str) -> Result<bool, Error> {
        // Groups can hold each other, and any number of times:
        let mut seen = HashSet::new();
        let mut shapes = vec![shape];
        while let Some(shape) = shapes.pop() {
            let shape = self.shared.resolve(shape)?;
            if seen.insert(std::ptr::from_ref(shape)) {
                let data = shape.get("elementData").map(|data| self.shared.resolve(data)).transpose()?;
                if let Some(component) = shape.get("component").or_else(|| data?.get("component")) {
                    if self.change_of(self.shared.resolve(component)?, layer) != 0.0 {
                        return Ok(true);
                    }
                } else if let Some(group) = data.and_then(|data| data.get("composite")) {
                    shapes.extend(self.shared.resolve(group)?.list("includes"));
                }
            }
        }
        Ok(false)
    }

    fn change_of(&self, component: &'a Node, layer: &'a str) -> f64 {
        let layer = component.text("layerName").filter(|name| !name.is_empty()).unwrap_or(layer);
        let glyph = component.text("glyphName").unwrap_or_default();
        self.changes.get(&(glyph, layer)).map_or(0.0, |(left, _)| *left)
    }

    fn nodes(&mut self, nodes: &[&Node], x: f64) -> Result<(), Error> {
        for node in nodes {
            let text = node.as_str().unwrap_or_default();
            let mut moved = Edits::default();
            for point in points(text)? {
                moved.replace(point.span, number(point.x + x));
            }
            self.edits.replace(node.span.clone(), quoted(&moved.apply(text)));
        }
        Ok(())
    }

    /// An upright line has a position, and any line can have a center.
    fn guideline(&mut self, node: &Node, x: f64) -> Result<(), Error> {
        if node.is_true("vertical") {
            let position = node.number("position", 0.0)?;
            self.edits.set(self.text, node, "position", number(position + x));
        }
        let center = if node.get("point").is_some() { "point" } else { "center" };
        if node.get(center).is_some() || (node.get("vector").is_some() && !node.is_true("vertical")) {
            self.position(node, center, x)?;
        }
        Ok(())
    }

    fn position(&mut self, node: &Node, key: &str, by: f64) -> Result<(), Error> {
        let (x, y) = node.text(key).map_or(Ok((0.0, 0.0)), position)?;
        self.edits.set(self.text, node, key, quoted(&format!("{} {}", number(x + by), number(y))));
        Ok(())
    }
}

/// Whether other places in the file use an object as well.
fn is_shared(node: &Node) -> bool {
    reference(node).is_some() || label(node).is_some()
}

/// The node strings of an outline that nothing else in the file uses, or None.
fn plain_nodes(data: &Node) -> Option<Vec<&Node>> {
    let has_only = |node: &Node, keys: &[&str]| {
        !node.entries().is_empty() && node.entries().iter().all(|(key, _)| keys.contains(&key.as_str()))
    };
    let contours = data.list("contours");
    let is_plain = has_only(data, &["contours", "name", "note"])
        && !contours.is_empty()
        && contours.iter().all(|each| has_only(each, &["nodes", "open", "name"]));
    is_plain.then(|| contours.iter().flat_map(|each| each.list("nodes")).collect())
}

/// A number the way FontLab writes it, without the noise of the addition.
pub(crate) fn number(value: f64) -> String {
    let rounded = (value * 1e6).round() / 1e6;
    // Not -0:
    format!("{}", rounded + 0.0)
}
