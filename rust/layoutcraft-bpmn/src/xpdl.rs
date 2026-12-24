//! Read-only import of plain XPDL 2.2 files (docs/87-xpdl.md, BP-62 slice).
//!
//! A plain `.xpdl` is one XML document whose root is `{http://www.wfmc.org/2009/XPDL2.2}Package`, unlike a Bizagi `.bpm` ZIP that
//! holds one XPDL `Package` per `.diag` entry. This reader maps it into the same BPMN [`crate::model::Definitions`] the `.bpmn` and
//! `.bpm` readers build and returns a [`Report`] of what was repaired, not understood or not imported. It is read-only: nothing
//! writes XPDL, and no XPDL conformance is claimed. The mapping is the one described in `docs/74-bizagi-bpm.md` and `docs/87-xpdl.md`.
use crate::model::Definitions;
use crate::{bizagi, Error, Report};

/// The XPDL 2.2 namespace.
pub const XPDL_2_2: &str = bizagi::XPDL;

/// Whether `bytes` are a plain XPDL 2.2 file (by XML root and namespace, not by file extension).
pub fn looks_like_xpdl(bytes: &[u8]) -> bool {
    bizagi::looks_like_xpdl_plain(bytes)
}

/// Reads a plain XPDL 2.2 file into the BPMN model and its diagram interchange. Anything that is not an XPDL 2.2 `Package` is
/// refused with a plain sentence (BPMN 2.0 XML, a `.bpm` ZIP, older XPDL namespaces and unrelated XML); a file that opens is read
/// leniently and every repair, skipped part and unsupported XPDL part is in the report.
pub fn read_xpdl(bytes: &[u8]) -> Result<(Definitions, Report), Error> {
    bizagi::read_xpdl_plain(bytes)
}
