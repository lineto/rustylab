//! A parsed file as a [`Font`].

use std::cell::Cell;
use std::collections::HashMap;

use crate::json::{Node, Value};
use crate::{
    kerning, nodes, Anchor, Axis, Content, Contour, Error, Font, Glyph, Layer, Master, NodeKind, Shape, Transform,
};

/// How many shapes and nodes a font may hold for its size, once its shared
/// shapes are spelled out. A small file can otherwise grow without end.
const SPARE_PARTS: usize = 100_000;
const PARTS_PER_BYTE: usize = 10;

const MAX_DEPTH: usize = 64;

/// `flags` of a layer that FontLab builds itself.
const AUTOMATIC: u32 = 16;

pub(crate) fn font(root: &Node) -> Result<Font, Error> {
    let font = root.get("font").ok_or_else(|| Error::Malformed("no font".into()))?;
    let shapes = Shapes { shared: Shared::of(font), parts: Cell::new(SPARE_PARTS + PARTS_PER_BYTE * root.span.len()) };
    Ok(Font {
        family: font.get("info").map_or_else(String::new, |info| string(info, "tfn")),
        units_per_em: font.number("upm", 1000.0)?,
        axes: font.list("axes").iter().map(axis).collect::<Result<_, _>>()?,
        masters: masters(font).map(master).collect::<Result<_, _>>()?,
        glyphs: font.list("glyphs").iter().map(|node| glyph(node, &shapes)).collect::<Result<_, _>>()?,
        classes: font.list("classes").iter().map(|class| (string(class, "name"), strings(class, "names"))).collect(),
        features: font.list("openTypeFeatures").iter().map(|part| string(part, "feature")).collect(),
    })
}

pub(crate) fn masters(font: &Node) -> impl Iterator<Item = &Node> {
    font.list("masters").iter().filter_map(|master| master.get("fontMaster"))
}

fn axis(node: &Node) -> Result<Axis, Error> {
    let minimum = node.number("minimum", 0.0)?;
    Ok(Axis {
        name: string(node, "name"),
        short_name: string(node, "shortName"),
        tag: string(node, "tag"),
        minimum,
        default: node.number("default", minimum)?,
        maximum: node.number("maximum", minimum)?,
    })
}

fn master(node: &Node) -> Result<Master, Error> {
    let location = node.get("location").map_or(&[][..], Node::entries);
    let angle = node.get("measurements").and_then(|held| held.text("ItalicAngle")).and_then(|angle| angle.parse().ok());
    let angle = angle.filter(|angle: &f64| angle.is_finite());
    Ok(Master {
        name: string(node, "name"),
        location: location.iter().filter_map(|(axis, at)| Some((axis.clone(), at.as_number()?))).collect(),
        ascender: node.number("ascender", 0.0)?,
        descender: node.number("descender", 0.0)?,
        cap_height: node.number("capsHeight", 0.0)?,
        x_height: node.number("xHeight", 0.0)?,
        italic_angle: node.number("italicAngle", angle.unwrap_or(0.0))?,
        kerning: kerning::read(node)?,
    })
}

fn glyph(node: &Node, shapes: &Shapes) -> Result<Glyph, Error> {
    let unicodes = node.text("unicode").unwrap_or_default().split(',').filter(|code| !code.trim().is_empty());
    let unicode = |code: &str| {
        u32::from_str_radix(code.trim(), 16).map_err(|_| Error::Malformed(format!("Unicode value {code}")))
    };
    Ok(Glyph {
        name: string(node, "name"),
        unicodes: unicodes.map(unicode).collect::<Result<_, _>>()?,
        advance: node.get("advanceWidth").and_then(Node::as_number),
        layers: node.list("layers").iter().map(|layer| self::layer(layer, shapes)).collect::<Result<_, _>>()?,
    })
}

fn layer(node: &Node, shapes: &Shapes) -> Result<Layer, Error> {
    let anchor = |anchor: &Node| {
        let (x, y) = anchor.text("point").map_or(Ok((0.0, 0.0)), position)?;
        Ok(Anchor { name: string(anchor, "name"), x, y })
    };
    Ok(Layer {
        name: string(node, "name"),
        advance: node.number("advanceWidth", 0.0)?,
        is_automatic: node.number("flags", 0.0)? as u32 & AUTOMATIC != 0,
        has_linked_metrics: ["metricsLeft", "metricsRight", "metricsWidth"].iter().any(|key| node.get(key).is_some()),
        shapes: node.list("elements").iter().map(|each| shapes.shape(each, 0)).collect::<Result<_, _>>()?,
        anchors: node.list("anchors").iter().map(anchor).collect::<Result<_, _>>()?,
    })
}

fn string(node: &Node, key: &str) -> String {
    node.text(key).unwrap_or_default().to_owned()
}

pub(crate) fn strings(node: &Node, key: &str) -> Vec<String> {
    node.list(key).iter().filter_map(Node::as_str).map(str::to_owned).collect()
}

/// Two numbers with a space between.
pub(crate) fn position(text: &str) -> Result<(f64, f64), Error> {
    let numbers: Result<Vec<f64>, _> = text.split_whitespace().map(str::parse).collect();
    match numbers.as_deref() {
        Ok([x, y]) if x.is_finite() && y.is_finite() => Ok((*x, *y)),
        _ => Err(Error::Malformed(format!("position {text:?}"))),
    }
}

/// Objects that other places refer to by their label.
pub(crate) struct Shared<'a>(HashMap<&'a str, &'a Node>);

impl<'a> Shared<'a> {
    pub fn of(font: &'a Node) -> Self {
        fn collect<'a>(node: &'a Node, labels: &mut HashMap<&'a str, &'a Node>) {
            if let Some(label) = label(node) {
                labels.insert(label, node);
            }
            for (key, node) in node.entries() {
                // The user's own data may use the same words:
                if key != "lib" {
                    collect(node, labels);
                }
            }
            node.items().iter().for_each(|node| collect(node, labels));
        }
        let mut labels = HashMap::new();
        font.list("glyphs").iter().for_each(|glyph| collect(glyph, &mut labels));
        Self(labels)
    }

    /// The object itself, or the one it refers to.
    pub fn resolve(&self, node: &'a Node) -> Result<&'a Node, Error> {
        match reference(node) {
            Some(label) => self.0.get(label).copied().ok_or_else(|| Error::Malformed(format!("no object {label}"))),
            None => Ok(node),
        }
    }
}

pub(crate) fn label(node: &Node) -> Option<&str> {
    node.text("id").or_else(|| node.text("label"))
}

/// The label an object is referred to by, where it stands elsewhere.
pub(crate) fn reference(node: &Node) -> Option<&str> {
    node.as_str().or_else(|| node.text("href"))
}

struct Shapes<'a> {
    shared: Shared<'a>,
    /// How many more shapes and nodes there may be.
    parts: Cell<usize>,
}

impl<'a> Shapes<'a> {
    fn shape(&self, node: &'a Node, depth: usize) -> Result<Shape, Error> {
        self.count(1)?;
        if depth > MAX_DEPTH {
            return Err(Error::Malformed("a shape holds itself".into()));
        }
        let node = self.shared.resolve(node)?;
        let data = node.get("elementData").map(|data| self.shared.resolve(data)).transpose()?;
        // A component stands on the element or inside its data:
        let component = node.get("component").or_else(|| data?.get("component"));
        let content = if let Some(component) = component {
            let component = self.shared.resolve(component)?;
            Content::Component {
                glyph: string(component, "glyphName"),
                layer: component.text("layerName").filter(|name| !name.is_empty()).map(str::to_owned),
            }
        } else if let Some(contours) = data.and_then(|data| data.get("contours")) {
            Content::Outline(contours.items().iter().map(|each| self.contour(each)).collect::<Result<_, _>>()?)
        } else if let Some(group) = data.and_then(|data| data.get("composite")) {
            let includes = self.shared.resolve(group)?.list("includes");
            Content::Group(includes.iter().map(|each| self.shape(each, depth + 1)).collect::<Result<_, _>>()?)
        } else {
            let keys = data.map_or(&[][..], Node::entries).iter().map(|(key, _)| key.as_str());
            Content::Other(keys.filter(|key| !["id", "label", "name", "note"].contains(key)).collect::<Vec<_>>().join(", "))
        };
        Ok(Shape { content, transform: self.transform(node.get("transform").or_else(|| node.get("tx")))? })
    }

    fn contour(&self, node: &'a Node) -> Result<Contour, Error> {
        let node = self.shared.resolve(node)?;
        let mut nodes = Vec::new();
        for each in node.list("nodes_list") {
            let kind = match each.text("type").unwrap_or_default().to_lowercase().as_str() {
                "curve" => NodeKind::Cubic,
                "off" => NodeKind::Quadratic,
                _ => NodeKind::OnCurve,
            };
            let (x, y) = (each.number("x", 0.0)?, each.number("y", 0.0)?);
            nodes.push(crate::Node { x, y, kind, is_smooth: each.is_true("smooth") });
        }
        if nodes.is_empty() {
            for each in node.list("nodes") {
                nodes::read(each.as_str().unwrap_or_default(), &mut nodes)?;
            }
        }
        self.count(nodes.len())?;
        Ok(Contour { is_closed: !node.is_true("open"), transform: self.transform(node.get("tx"))?, nodes })
    }

    fn transform(&self, node: Option<&'a Node>) -> Result<Transform, Error> {
        match node {
            Some(node) => transform(self.shared.resolve(node)?),
            None => Ok(Transform::default()),
        }
    }

    fn count(&self, parts: usize) -> Result<(), Error> {
        let left = self.parts.get().checked_sub(parts);
        self.parts.set(left.ok_or_else(|| Error::Malformed("its shared shapes multiply too far".into()))?);
        Ok(())
    }
}

pub(crate) fn transform(node: &Node) -> Result<Transform, Error> {
    if !matches!(node.value, Value::Object(_)) {
        return Err(Error::Malformed("a transform is not an object".into()));
    }
    Ok(Transform {
        x_scale: node.number("xScale", 1.0)?,
        xy_scale: node.number("xyScale", 0.0)?,
        yx_scale: node.number("yxScale", 0.0)?,
        y_scale: node.number("yScale", 1.0)?,
        x_offset: node.number("xOffset", 0.0)?,
        y_offset: node.number("yOffset", 0.0)?,
    })
}
