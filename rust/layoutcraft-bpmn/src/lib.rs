//! BPMN 2.0 in LayoutCraft (docs/72-bpmn.md): the semantic model, the XML reader and writer, and the diagram interchange.
//!
//! The crate has no I/O: it turns bytes into a [`model::Definitions`] (with a [`Report`] of what was repaired or not understood) and
//! back into text. It does not draw and does not run processes. What it can and cannot do is tracked in docs/73-bpmn-coverage.md; the name
//! "BPMN 2.0" is used as the standard asks (docs/72): the project says what it is based on until a conformance class is met in full.
pub mod bizagi;
pub mod check;
pub mod connections;
pub mod imports;
pub mod model;
pub mod notation;
mod read;
mod write;
pub mod xml;
pub mod xpdl;

pub use read::{read, read_str};
pub use write::write;

use std::fmt;

/// Why a file could not be read, in words a person can act on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(String);

impl Error {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// How a finding changed the result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingKind {
    /// Something required was missing or wrong and was filled in (for example an element without an id).
    Repaired,
    /// A reference points at an element that is not in the file; it is kept as written.
    Dangling,
    /// An element or attribute of the BPMN vocabulary that the model does not read; it is kept as written and written back.
    NotUnderstood,
    /// Content of another vocabulary (an extension), kept as written.
    Extension,
    /// Something the person should know, not a repair or a problem (for example the version of another tool's file).
    Note,
}

/// One thing the reader wants the person to know.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub kind: FindingKind,
    /// The id or name of the element it is about (empty for the file as a whole).
    pub subject: String,
    pub message: String,
}

/// What the reader repaired or could not understand. An empty report means the file was read as written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub findings: Vec<Finding>,
}

impl Report {
    pub fn is_empty(&self) -> bool {
        self.findings.is_empty()
    }
    pub(crate) fn add(&mut self, kind: FindingKind, subject: &str, message: impl Into<String>) {
        self.findings.push(Finding { kind, subject: subject.to_string(), message: message.into() });
    }
    /// How many findings of a kind.
    pub fn count(&self, kind: FindingKind) -> usize {
        self.findings.iter().filter(|finding| finding.kind == kind).count()
    }
}
