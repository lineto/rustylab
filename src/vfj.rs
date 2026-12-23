use crate::edits::Edits;
use crate::json::{self, Node};
use crate::{kerning, read, space, Error, Font, Kerning, Spacing};

/// The format version FontLab 8 writes.
const VERSION: f64 = 8.0;

/// A FontLab JSON file.
#[derive(Clone, Debug)]
pub struct Vfj {
    text: String,
    root: Node,
}

impl Vfj {
    pub fn parse(text: &str) -> Result<Self, Error> {
        let root = json::parse(text)?;
        let version = root.number("version", 0.0)?;
        if version != VERSION {
            return Err(Error::Version(version.to_string()));
        }
        Ok(Self { text: text.to_owned(), root })
    }

    /// The file as it stands, with the edits so far.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn font(&self) -> Result<Font, Error> {
        read::font(&self.root)
    }

    /// Change sidebearings. Everything with a position in a layer moves with
    /// its left side. A component of a changed glyph moves back by the change,
    /// so a glyph without one keeps its shape. Layers the font lacks are
    /// skipped. After an error the file is as before.
    ///
    /// Formulas and recipes stay in the file, and FontLab may use them to undo
    /// a change: see [`Layer::has_linked_metrics`](crate::Layer) and
    /// [`Layer::is_automatic`](crate::Layer).
    pub fn space(&mut self, changes: &[Spacing]) -> Result<(), Error> {
        let edits = space::edits(&self.text, &self.root, changes)?;
        self.apply(edits)
    }

    /// Replace the kerning groups and pairs of a master. Rows that stay the
    /// same keep their text and their order.
    pub fn set_kerning(&mut self, master: &str, kerning: &Kerning) -> Result<(), Error> {
        let edits = kerning::edits(&self.text, &self.root, master, kerning)?;
        self.apply(edits)
    }

    fn apply(&mut self, edits: Edits) -> Result<(), Error> {
        if !edits.is_empty() {
            *self = Self::parse(&edits.apply(&self.text))?;
        }
        Ok(())
    }
}
