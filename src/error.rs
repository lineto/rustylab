use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// The text is not JSON, or a value has not the type its place asks for.
    Malformed(String),
    /// A format version this library was not tested with.
    Version(String),
    UnknownMaster(String),
    /// An edit reached a construction it cannot change without guessing.
    Unsupported { glyph: String, what: String },
    /// A new value is not a finite number.
    NotFinite,
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Malformed(reason) => write!(out, "not a readable FontLab file: {reason}"),
            Error::Version(version) => write!(out, "FontLab format version {version} is not supported"),
            Error::UnknownMaster(name) => write!(out, "the font has no master {name}"),
            Error::Unsupported { glyph, what } => write!(out, "glyph {glyph} holds {what}, which cannot be edited"),
            Error::NotFinite => write!(out, "a new value is not a finite number"),
        }
    }
}

impl std::error::Error for Error {}
