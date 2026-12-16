//! The hover tip of a shape (a ScreenTip): Visio keeps it in the shape's own `Comment` cell (probe on a hidden Visio, 2026-12-16: setting
//! `Shape.CellsU("Comment").FormulaU = """My screen tip"""` on a new rectangle and saving wrote `<Cell N='Comment' V='My screen tip'/>` among
//! the shape's cells). This reads and writes that cell. Other cells are left alone; an empty text removes the cell. Only the shape's own cells are
//! looked at, never those of a group's members. (A shape named `DefaultLabel...` uses the same cell as its label text, see `import.rs`.)
use crate::writer::{escape_attr, find_shape_range, with_part};
use crate::{Error, Package, Result};

const MAX_TIP: usize = 1024;

fn page_part(package: &Package, page_index: usize) -> Result<String> {
    Ok(package.pages()?.get(page_index).ok_or_else(|| Error(format!("page {page_index} does not exist")))?.part.clone())
}

/// The part of `shape` that is the shape's own (a group's members come after `<Shapes`).
fn own_len(shape: &str) -> usize {
    shape.find("<Shapes").unwrap_or(shape.len())
}

/// The byte range of the shape's own `Comment` cell, from `<Cell` to the end of that element.
fn comment_cell(shape: &str) -> Option<(usize, usize)> {
    let own = &shape[..own_len(shape)];
    // cells of the shape itself come before its first section; a `Comment` cell inside a section is a different thing
    let limit = own.find("<Section").unwrap_or(own.len());
    let mut search = 0usize;
    while let Some(relative) = own[search..limit].find("<Cell") {
        let start = search + relative;
        let close = own[start..].find('>')? + start;
        let tag = &own[start..=close];
        if tag.contains("N='Comment'") || tag.contains("N=\"Comment\"") {
            if tag.ends_with("/>") {
                return Some((start, close + 1));
            }
            let end = own[close..].find("</Cell>")? + close + "</Cell>".len();
            return Some((start, end));
        }
        search = close + 1;
    }
    None
}

/// The tip of the shape element `shape`, if it has one.
pub fn tip_of(shape: &str) -> Option<String> {
    let (start, end) = comment_cell(shape)?;
    let cell = &shape[start..end];
    let at = cell.find(" V='").map(|i| (i + 4, '\'')).or_else(|| cell.find(" V=\"").map(|i| (i + 4, '"')))?;
    let value = &cell[at.0..];
    let text = &value[..value.find(at.1)?];
    let text = text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&");
    (!text.trim().is_empty()).then_some(text)
}

/// The shape element with its tip set (an empty text removes the cell).
pub(crate) fn edit_shape(shape: &str, text: &str) -> String {
    let cell = format!("<Cell N='Comment' V='{}'/>", escape_attr(text));
    if let Some((s, e)) = comment_cell(shape) {
        let replacement = if text.is_empty() { String::new() } else { cell };
        return format!("{}{}{}", &shape[..s], replacement, &shape[e..]);
    }
    if text.is_empty() {
        return shape.to_string();
    }
    let own = &shape[..own_len(shape)];
    // after the last cell of the shape itself, before its first section, text or members
    let members = (own.len() < shape.len()).then_some(own.len());
    let before = ["<Section", "<Text"].iter().filter_map(|needle| own.find(needle)).chain(members).min();
    match before {
        Some(at) => format!("{}{}{}", &shape[..at], cell, &shape[at..]),
        None if shape.ends_with("/>") && !shape.contains("</Shape>") => format!("{}>{}</Shape>", &shape[..shape.len() - 2], cell),
        None => {
            let at = shape.rfind("</Shape>").unwrap_or(shape.len());
            format!("{}{}{}", &shape[..at], cell, &shape[at..])
        }
    }
}

/// The tip of shape `shape_id` on page `page_index` (`None`: it has none).
pub fn read_tip(package: &Package, page_index: usize, shape_id: &str) -> Result<Option<String>> {
    let part = page_part(package, page_index)?;
    let xml = package.text(&part)?;
    let (start, end) = find_shape_range(xml, shape_id).ok_or_else(|| Error(format!("shape {shape_id} not found")))?;
    Ok(tip_of(&xml[start..end]))
}

/// Set the tip of shape `shape_id` on page `page_index` (an empty text removes it). Returns the new package bytes.
pub fn set_tip(package: &Package, page_index: usize, shape_id: &str, text: &str) -> Result<Vec<u8>> {
    if text.chars().count() > MAX_TIP {
        return Err(Error(format!("the tip can have at most {MAX_TIP} characters")));
    }
    let part = page_part(package, page_index)?;
    let mut xml = package.text(&part)?.to_string();
    let (start, end) = find_shape_range(&xml, shape_id).ok_or_else(|| Error(format!("shape {shape_id} not found")))?;
    let new_shape = edit_shape(&xml[start..end], text);
    xml.replace_range(start..end, &new_shape);
    with_part(package, &part, xml.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::{edit_shape, tip_of};

    #[test]
    fn a_tip_is_written_among_the_shapes_cells_and_removed_again() {
        let shape = "<Shape ID='1'><Cell N='PinX' V='1'/><Section N='Geometry' IX='0'></Section></Shape>";
        let with = edit_shape(shape, "Tom & \"Jerry\"");
        assert_eq!(with, "<Shape ID='1'><Cell N='PinX' V='1'/><Cell N='Comment' V='Tom &amp; &quot;Jerry&quot;'/><Section N='Geometry' IX='0'></Section></Shape>");
        assert_eq!(tip_of(&with).as_deref(), Some("Tom & \"Jerry\""));
        assert_eq!(edit_shape(&with, ""), shape, "removing it gives the original back");
        assert_eq!(edit_shape(&with, "other"), edit_shape(shape, "other"), "a second tip replaces the first");
    }

    #[test]
    fn a_group_members_tip_is_not_the_groups() {
        let group = "<Shape ID='1' Type='Group'><Cell N='PinX' V='1'/><Shapes><Shape ID='2'><Cell N='Comment' V='member'/></Shape></Shapes></Shape>";
        assert_eq!(tip_of(group), None);
        let with = edit_shape(group, "group tip");
        assert_eq!(tip_of(&with).as_deref(), Some("group tip"));
        assert!(with.contains("<Cell N='Comment' V='member'/>"), "{with}");
    }

    #[test]
    fn a_comment_cell_inside_a_section_is_not_a_tip() {
        let shape = "<Shape ID='1'><Section N='User'><Row N='x'><Cell N='Comment' V='no'/></Row></Section></Shape>";
        assert_eq!(tip_of(shape), None);
    }
}
