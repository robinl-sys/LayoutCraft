//! Reading DWG files, the AutoCAD drawing format, for R13 to R2007.
//!
//! Evidence (AGENTS rule 14): the public "Open Design Specification for .dwg files" of the Open Design Alliance, chapters 2 (the bit-coded
//! types), 3 (R13-R15 file organisation), 4 (R2004), 5 (R2007), 10 (class section), 20.4 (the entities) and 23 (object map). The
//! MIT-licensed ACadSharp reader was read for chapter 5.10 only, to cross-check the R21 copy table; no GPL, LGPL or AGPL source was read.
//! The plan and its stages are in `docs/64-dwg-reader.md`.
//!
//! The module reads the container of each version and draws the entities it understands: the file header, sections and object map
//! (R13 to R2000), the page, section and object sections (R2004 and R2007), and the lines, arcs, circles, light polylines, texts,
//! hatches and block inserts those objects hold.

mod bits;
mod classes;
mod container;
mod crc;
mod crc64;
pub mod draw;
mod objects;
pub mod r2004;
pub mod r2007;

pub use container::{
    class_section, header_variables_section, object_map, read_header, section_bytes, DwgHeader, DwgVersion, ObjectLocation, SectionLocator,
};
pub use bits::BitReader;
pub use classes::{classes, classes_r2004, classes_r2007, classes_r2010, ClassDefinition};
pub use crc::crc16;
pub use objects::{absolute_handle, entity_layer, object_handles, read_layer, Layer, builtin_entity, read_light_polyline, LightPolyline, read_envelope, read_primitive, EntityFields, ObjectEnvelope, ObjectReader, Primitive, TYPE_ARC, TYPE_CIRCLE, TYPE_LINE, TYPE_TEXT};
