//! Reading and editing FontLab files.
//!
//! [`Vfj`] holds a FontLab JSON file. [`Vfj::font`] reads it as a [`Font`].
//! Edits replace only the values they change, so every other byte of the file
//! stays as it is, including what this library does not know.
//!
//! Lineto makes this library. It is not affiliated with FontLab.

mod edits;
mod error;
mod font;
mod json;
mod kerning;
mod nodes;
mod read;
mod space;
mod vfj;

pub use error::Error;
pub use font::{
    Anchor, Axis, Content, Contour, Font, Glyph, Group, Kerning, Layer, Master, Node, NodeKind, Shape, Transform,
};
pub use space::Spacing;
pub use vfj::Vfj;

/// Compiles the example in the readme with the tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
