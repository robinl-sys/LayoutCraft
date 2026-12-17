//! A template (`.vstx`) as the start of a new drawing.
//!
//! A template is a drawing package whose main part carries the template content type. Opened as it is, a drawing would be saved
//! under that type and come out as a template again, so the new drawing is the same package with the main part retyped as a drawing.
//! The bytes of the template are only read: the caller keeps the template file untouched and the new drawing has no file name.
use std::collections::BTreeMap;

use crate::writer::write_package_edit;
use crate::{Error, Package};

const CONTENT_TYPES: &str = "[Content_Types].xml";
const TEMPLATE: &str = "ms-visio.template.main+xml";
const TEMPLATE_WITH_MACROS: &str = "ms-visio.template.macroEnabled.main+xml";
const DRAWING: &str = "ms-visio.drawing.main+xml";
const DRAWING_WITH_MACROS: &str = "ms-visio.drawing.macroEnabled.main+xml";
const STENCIL: &str = "ms-visio.stencil";

/// The package of `template` (a `.vstx`, or a drawing used as a model) made into a drawing package for a new, unsaved drawing.
///
/// A macro-enabled template is refused: the new drawing would carry macros that LayoutCraft neither runs nor can describe. A stencil is
/// refused, as it holds shapes and no page to start from.
pub fn template_as_drawing(template: &[u8]) -> Result<Vec<u8>, Error> {
    let package = Package::from_bytes(template).map_err(|error| Error(format!("This file cannot be opened as a template: {error}")))?;
    let types = package.text(CONTENT_TYPES).map_err(|_| Error("This file is not a Visio template: it has no [Content_Types].xml.".to_string()))?;
    if types.contains(TEMPLATE_WITH_MACROS) || types.contains(DRAWING_WITH_MACROS) || package.names().any(|name| name.ends_with("vbaProject.bin")) {
        return Err(Error("This template holds macros, which LayoutCraft does not run or keep. Save it without macros (.vstx) and use that.".to_string()));
    }
    if types.contains(STENCIL) {
        return Err(Error("This file is a stencil, not a template: open it from the Shapes panel instead.".to_string()));
    }
    if !types.contains(TEMPLATE) && !types.contains(DRAWING) {
        return Err(Error("This file is not a Visio template or drawing.".to_string()));
    }
    let retyped = types.replace(TEMPLATE, DRAWING);
    if retyped == types {
        // a drawing used as a model: nothing to change
        return Ok(template.to_vec());
    }
    let mut extras = BTreeMap::new();
    extras.insert(CONTENT_TYPES.to_string(), retyped.into_bytes());
    write_package_edit(&package, extras, &[])
}
