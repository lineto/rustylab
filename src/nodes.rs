//! The compact node strings of a contour, such as `178 -10  43 152  43 350 s`:
//! points apart by two spaces, each with its flags and a name in braces.

use std::ops::Range;

use crate::{Error, Node, NodeKind};

pub(crate) struct Point<'a> {
    /// Where the x coordinate stands in the string.
    pub span: Range<usize>,
    pub x: f64,
    pub y: f64,
    flags: &'a str,
}

pub(crate) fn points(text: &str) -> Result<Vec<Point<'_>>, Error> {
    let malformed = || Error::Malformed(format!("node {text:?}"));
    let mut points = Vec::new();
    let mut at = 0;
    loop {
        let end = at + end_of_point(&text[at..]);
        let point = &text[at..end];
        let (x, rest) = point.split_once(' ').ok_or_else(malformed)?;
        let (y, flags) = rest.split_once(' ').unwrap_or((rest, ""));
        let number = |text: &str| text.parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(malformed);
        points.push(Point { span: at..at + x.len(), x: number(x)?, y: number(y)?, flags });
        if end == text.len() {
            return Ok(points);
        }
        at = if text[end..].starts_with("  ") { end + 2 } else { return Err(malformed()) };
    }
}

/// Two spaces end a point, except inside its name.
fn end_of_point(text: &str) -> usize {
    let end = text.find("  ").unwrap_or(text.len());
    match text.find('{') {
        Some(name) if name < end => text.find("'}").map_or(text.len(), |close| close + 2),
        _ => end,
    }
}

/// The nodes of one string. Its points before the last are the handles of a
/// cubic segment; a string marked `c` closes the contour and is all handles.
pub(crate) fn read(text: &str, nodes: &mut Vec<Node>) -> Result<(), Error> {
    let points = points(text)?;
    for (index, point) in points.iter().enumerate() {
        let flags = point.flags.split('{').next().unwrap_or_default();
        let has = |flag: &str| flags.split(' ').any(|each| each == flag);
        let kind = if has("o") {
            NodeKind::Quadratic
        } else if index + 1 < points.len() || has("c") {
            NodeKind::Cubic
        } else {
            NodeKind::OnCurve
        };
        nodes.push(Node { x: point.x, y: point.y, kind, is_smooth: has("s") });
    }
    Ok(())
}
