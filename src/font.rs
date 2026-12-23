//! What a FontLab file says, apart from how the file spells it.

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Font {
    pub family: String,
    pub units_per_em: f64,
    pub axes: Vec<Axis>,
    pub masters: Vec<Master>,
    pub glyphs: Vec<Glyph>,
    /// The glyphs of each class the feature code can name.
    pub classes: Vec<(String, Vec<String>)>,
    /// The feature code, in the parts and the order of the file.
    pub features: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Axis {
    pub name: String,
    /// The key of the axis in [`Master::location`].
    pub short_name: String,
    pub tag: String,
    pub minimum: f64,
    pub default: f64,
    pub maximum: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Master {
    /// Also the name of the layers that belong to this master.
    pub name: String,
    pub location: BTreeMap<String, f64>,
    pub ascender: f64,
    pub descender: f64,
    pub cap_height: f64,
    pub x_height: f64,
    pub italic_angle: f64,
    pub kerning: Kerning,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kerning {
    pub groups: Vec<Group>,
    /// Values by first and second side. A group is written `@name`.
    pub pairs: BTreeMap<(String, String), f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Group {
    pub name: String,
    pub is_first: bool,
    pub is_second: bool,
    pub glyphs: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Glyph {
    pub name: String,
    pub unicodes: Vec<u32>,
    /// The advance of a glyph without layers, such as an empty `.notdef`.
    pub advance: Option<f64>,
    pub layers: Vec<Layer>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layer {
    pub name: String,
    pub advance: f64,
    /// FontLab builds the layer from a recipe and may do so again.
    pub is_automatic: bool,
    /// A sidebearing or the advance follows a formula.
    pub has_linked_metrics: bool,
    pub shapes: Vec<Shape>,
    pub anchors: Vec<Anchor>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub content: Content,
    pub transform: Transform,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    Outline(Vec<Contour>),
    /// Another glyph, from the layer of the same name unless `layer` is set.
    Component { glyph: String, layer: Option<String> },
    Group(Vec<Shape>),
    /// Anything else, such as an image, by its key in the file.
    Other(String),
}

/// `x' = x_scale * x + yx_scale * y + x_offset` and
/// `y' = xy_scale * x + y_scale * y + y_offset`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub x_scale: f64,
    pub xy_scale: f64,
    pub yx_scale: f64,
    pub y_scale: f64,
    pub x_offset: f64,
    pub y_offset: f64,
}

impl Default for Transform {
    fn default() -> Self {
        Self { x_scale: 1.0, xy_scale: 0.0, yx_scale: 0.0, y_scale: 1.0, x_offset: 0.0, y_offset: 0.0 }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Contour {
    pub is_closed: bool,
    pub transform: Transform,
    pub nodes: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub x: f64,
    pub y: f64,
    pub kind: NodeKind,
    pub is_smooth: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    OnCurve,
    /// A handle of a cubic segment.
    Cubic,
    /// A control point of a quadratic segment.
    Quadratic,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Anchor {
    pub name: String,
    pub x: f64,
    pub y: f64,
}
