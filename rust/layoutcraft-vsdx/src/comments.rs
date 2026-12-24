//! Comments (Visio's "Review > New Comment"): the part `visio/comments.xml`.
//!
//! Visio (probe-comments.ps1, Visio 16.0, test/corpus/comments.vsdx): comments live in ONE part, `/visio/comments.xml`
//! (content type `application/vnd.ms-visio.comments+xml`), related from `visio/_rels/document.xml.rels` with the type
//! `http://schemas.microsoft.com/visio/2010/relationships/comments`; the pages and shapes carry nothing. The root is
//! `<Comments ShowCommentTags='1' xmlns='http://schemas.microsoft.com/office/visio/2012/main' ...>` with an `AuthorList` of
//! `AuthorEntry Name Initials ResolutionID ID` and a `CommentList` of `CommentEntry AuthorID PageID [ShapeID] Date EditDate CommentID
//! AutoCommentType` whose text is the comment (newlines kept, `xml:space='preserve'`). `PageID` is the page's `ID` in pages.xml, a comment
//! on the page itself has no `ShapeID`. Dates are local time `YYYY-MM-DDTHH:MM:SS`. COM reads them as `Shape.Comments`, `Page.Comments`
//! (all comments of the page), `Document.Comments` with Text, AuthorName, AuthorInitials, CreateDate, EditDate, AssociatedObject.

use std::collections::BTreeMap;

use crate::writer::{escape_attr, find_shape_range, write_package_edit};
use crate::{Error, Package, Result};

const PART: &str = "visio/comments.xml";
const DOC_RELS: &str = "visio/_rels/document.xml.rels";
const TYPES: &str = "[Content_Types].xml";
const REL_TYPE: &str = "http://schemas.microsoft.com/visio/2010/relationships/comments";
const CONTENT_TYPE: &str = "application/vnd.ms-visio.comments+xml";
const ROOT_OPEN: &str = "<Comments ShowCommentTags='1' xmlns='http://schemas.microsoft.com/office/visio/2012/main' xmlns:r='http://schemas.openxmlformats.org/officeDocument/2006/relationships' xml:space='preserve'>";
const MAX_COMMENTS: usize = 2000;
const MAX_TEXT: usize = 32_000;
const MAX_NAME: usize = 255;
const MAX_CATEGORY: usize = 64;
const CATEGORIES_ATTR: &str = "LayoutCraftCategories";
const CATEGORY_ATTR: &str = "LayoutCraftCategory";

/// A comment as the shell shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct CommentInfo {
    pub id: String,
    pub author: String,
    pub initials: String,
    /// The index of the page the comment belongs to (None when its `PageID` matches no page).
    pub page_index: Option<usize>,
    /// The shape it is attached to; None for a comment on the page itself.
    pub shape_id: Option<String>,
    pub date: String,
    pub edit_date: String,
    pub text: String,
    /// The comment this one answers (a reply); None for a comment that starts a thread.
    pub parent_id: Option<String>,
    /// Marked resolved in LayoutCraft (`LayoutCraftResolved='1'`), an attribute Visio does not know and ignores.
    pub resolved: bool,
    /// The comment category in LayoutCraft (`LayoutCraftCategory`), a name from the drawing's category list; None when untagged.
    pub category: Option<String>,
}

#[derive(Debug, Clone)]
struct Author {
    id: String,
    attrs: Vec<(String, String)>,
}
impl Author {
    fn get(&self, name: &str) -> &str {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str()).unwrap_or("")
    }
}
#[derive(Debug, Clone)]
struct Entry {
    attrs: Vec<(String, String)>,
    text: String,
}
impl Entry {
    fn get(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
    fn set(&mut self, name: &str, value: &str) {
        match self.attrs.iter_mut().find(|(k, _)| k == name) {
            Some(slot) => slot.1 = value.to_string(),
            None => self.attrs.push((name.to_string(), value.to_string())),
        }
    }
}
struct Parsed {
    root_open: String,
    authors: Vec<Author>,
    entries: Vec<Entry>,
    /// User-defined comment category names, in their order (`LayoutCraftCategories` on the root, a JSON array of strings).
    categories: Vec<String>,
}

fn parse(xml: &str) -> Result<Parsed> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| Error(format!("comments.xml: {e}")))?;
    let root = doc.root_element();
    if root.tag_name().name() != "Comments" {
        return Err(Error("comments.xml has no Comments element".to_string()));
    }
    let start = xml.find("<Comments").ok_or_else(|| Error("comments.xml has no Comments element".to_string()))?;
    let end = xml[start..].find('>').ok_or_else(|| Error("comments.xml is cut off".to_string()))? + start + 1;
    let attrs_of = |n: roxmltree::Node| -> Vec<(String, String)> { n.attributes().map(|a| (a.name().to_string(), a.value().to_string())).collect() };
    let mut authors = Vec::new();
    let mut entries = Vec::new();
    for list in root.children().filter(|n| n.is_element()) {
        match list.tag_name().name() {
            "AuthorList" => {
                for a in list.children().filter(|n| n.is_element() && n.tag_name().name() == "AuthorEntry") {
                    authors.push(Author { id: a.attribute("ID").unwrap_or("").to_string(), attrs: attrs_of(a) });
                }
            }
            "CommentList" => {
                for c in list.children().filter(|n| n.is_element() && n.tag_name().name() == "CommentEntry") {
                    entries.push(Entry { attrs: attrs_of(c), text: c.text().unwrap_or("").to_string() });
                }
            }
            _ => {}
        }
    }
    let categories = root.attribute(CATEGORIES_ATTR).map(clean_categories).unwrap_or_default();
    Ok(Parsed { root_open: xml[start..end].to_string(), authors, entries, categories })
}

/// Category names from a parsed list: trimmed, non-empty, unique without case, in order.
fn clean_categories(json: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    if let Ok(list) = serde_json::from_str::<Vec<String>>(json) {
        for name in list {
            let name = name.trim();
            if !name.is_empty() && !names.iter().any(|existing| existing.eq_ignore_ascii_case(name)) {
                names.push(name.to_string());
            }
        }
    }
    names
}

/// The byte range of attribute `name` (with the whitespace before it and its quoted value) in a start tag such as `<Comments ...>`.
fn find_attr_in_tag(tag: &str, name: &str) -> Option<(usize, usize)> {
    let bytes = tag.as_bytes();
    let n = name.len();
    let mut i = 1usize;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if b == b'\'' || b == b'"' {
            quote = Some(b);
            i += 1;
            continue;
        }
        if b.is_ascii_whitespace() {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j + n <= bytes.len() && &tag[j..j + n] == name {
                let mut k = j + n;
                while k < bytes.len() && bytes[k].is_ascii_whitespace() {
                    k += 1;
                }
                if k < bytes.len() && bytes[k] == b'=' {
                    let mut v = k + 1;
                    while v < bytes.len() && bytes[v].is_ascii_whitespace() {
                        v += 1;
                    }
                    if v < bytes.len() && (bytes[v] == b'\'' || bytes[v] == b'"') {
                        let q = bytes[v];
                        let start = v + 1;
                        let mut end = start;
                        while end < bytes.len() && bytes[end] != q {
                            end += 1;
                        }
                        if end < bytes.len() {
                            return Some((i, end + 1));
                        }
                    }
                }
            }
        }
        i += 1;
    }
    None
}

/// The root start tag with attribute `name` set to `value` (escaped), or removed when `value` is None.
fn set_root_attr(root_open: &str, name: &str, value: Option<&str>) -> String {
    let open_end = root_open.rfind('>').unwrap_or(root_open.len());
    let self_close = root_open[..open_end].trim_end().ends_with('/');
    let body_end = if self_close { root_open[..open_end].trim_end().len() - 1 } else { open_end };
    let mut tag = root_open[..body_end].to_string();
    while let Some((start, end)) = find_attr_in_tag(&tag, name) {
        tag.replace_range(start..end, "");
    }
    if let Some(value) = value {
        tag.push(' ');
        tag.push_str(name);
        tag.push_str("='");
        tag.push_str(&escape_attr(value));
        tag.push('\'');
    }
    let mut out = tag;
    if self_close {
        out.push('/');
    }
    out.push('>');
    out.push_str(&root_open[open_end + 1..]);
    out
}

fn escape_text(value: &str) -> String {
    value.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn serialize(p: &Parsed) -> String {
    let mut out = String::from("<?xml version='1.0' encoding='utf-8' ?>\n");
    let categories = if p.categories.is_empty() { None } else { serde_json::to_string(&p.categories).ok() };
    let root_open = set_root_attr(&p.root_open, CATEGORIES_ATTR, categories.as_deref());
    out.push_str(&root_open);
    out.push_str("<AuthorList>");
    for a in &p.authors {
        out.push_str("<AuthorEntry");
        for (k, v) in &a.attrs {
            out.push_str(&format!(" {k}='{}'", escape_attr(v)));
        }
        out.push_str("/>");
    }
    out.push_str("</AuthorList><CommentList>");
    for e in &p.entries {
        out.push_str("<CommentEntry");
        for (k, v) in &e.attrs {
            out.push_str(&format!(" {k}='{}'", escape_attr(v)));
        }
        out.push('>');
        out.push_str(&escape_text(&e.text));
        out.push_str("</CommentEntry>");
    }
    out.push_str("</CommentList></Comments>");
    out
}

fn load(package: &Package) -> Result<Option<Parsed>> {
    match package.text(PART) {
        Ok(xml) => parse(xml).map(Some),
        Err(_) => Ok(None),
    }
}

/// All comments of the drawing in file order.
pub fn list_comments(package: &Package) -> Result<Vec<CommentInfo>> {
    let Some(parsed) = load(package)? else { return Ok(Vec::new()) };
    let pages = package.pages()?;
    let mut out = Vec::new();
    for e in &parsed.entries {
        let author = parsed.authors.iter().find(|a| Some(a.id.as_str()) == e.get("AuthorID"));
        let page_id = e.get("PageID").unwrap_or("");
        out.push(CommentInfo {
            id: e.get("CommentID").unwrap_or("").to_string(),
            author: author.map(|a| a.get("Name").to_string()).unwrap_or_default(),
            initials: author.map(|a| a.get("Initials").to_string()).unwrap_or_default(),
            page_index: pages.iter().position(|p| p.id.as_deref() == Some(page_id)),
            shape_id: e.get("ShapeID").map(str::to_string),
            date: e.get("Date").unwrap_or("").to_string(),
            edit_date: e.get("EditDate").unwrap_or("").to_string(),
            text: e.text.clone(),
            parent_id: e.get("ParentCommentID").map(str::to_string),
            resolved: e.get("LayoutCraftResolved") == Some("1"),
            category: e.get("LayoutCraftCategory").map(str::trim).filter(|category| !category.is_empty()).map(str::to_string),
        });
    }
    Ok(out)
}

fn check_text(text: &str) -> Result<()> {
    if text.trim().is_empty() {
        return Err(Error("a comment needs some text".to_string()));
    }
    if text.chars().count() > MAX_TEXT {
        return Err(Error(format!("a comment is limited to {MAX_TEXT} characters")));
    }
    if text.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')) {
        return Err(Error("a comment has a control character".to_string()));
    }
    Ok(())
}
fn check_name(label: &str, value: &str) -> Result<()> {
    if value.trim().is_empty() {
        return Err(Error(format!("the {label} of a comment is empty")));
    }
    if value.chars().count() > MAX_NAME || value.chars().any(char::is_control) {
        return Err(Error(format!("the {label} of a comment is too long or has a control character")));
    }
    Ok(())
}
fn check_date(value: &str) -> Result<()> {
    let b = value.as_bytes();
    let ok = b.len() == 19 && b.iter().enumerate().all(|(i, c)| match i {
        4 | 7 => *c == b'-',
        10 => *c == b'T',
        13 | 16 => *c == b':',
        _ => c.is_ascii_digit(),
    });
    if ok {
        Ok(())
    } else {
        Err(Error("the date must look like 2026-11-11T21:30:34".to_string()))
    }
}

/// Add the comments part (relationship and content type) when the package has none, then write `parsed` into it.
fn write_back(package: &Package, parsed: &Parsed) -> Result<Vec<u8>> {
    let mut extras: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    extras.insert(PART.to_string(), serialize(parsed).into_bytes());
    if !package.contains(PART) {
        let mut rels = package.text(DOC_RELS)?.to_string();
        let mut n = 1;
        while rels.contains(&format!("Id='rId{n}'")) || rels.contains(&format!("Id=\"rId{n}\"")) {
            n += 1;
        }
        if !crate::writer::insert_relationship(&mut rels, &format!("<Relationship Id='rId{n}' Type='{REL_TYPE}' Target='comments.xml'/>")) {
            return Err(Error("bad visio/_rels/document.xml.rels".to_string()));
        }
        extras.insert(DOC_RELS.to_string(), rels.into_bytes());
        let mut types = package.text(TYPES)?.to_string();
        let at = types.rfind("</Types>").ok_or_else(|| Error("bad [Content_Types].xml".to_string()))?;
        types.insert_str(at, &format!("<Override PartName='/{PART}' ContentType='{CONTENT_TYPE}'/>"));
        extras.insert(TYPES.to_string(), types.into_bytes());
    }
    write_package_edit(package, extras, &[])
}

fn next_id<'a>(ids: impl Iterator<Item = &'a str>) -> u64 {
    ids.filter_map(|v| v.parse::<u64>().ok()).max().unwrap_or(0) + 1
}

/// The author entry of `author` (with `initials`), adding it to the author list when it is not there yet; returns its ID.
fn ensure_author(parsed: &mut Parsed, author: &str, initials: &str) -> String {
    match parsed.authors.iter().find(|a| a.get("Name") == author) {
        Some(a) => a.id.clone(),
        None => {
            let id = next_id(parsed.authors.iter().map(|a| a.id.as_str())).to_string();
            let resolution = format!("<resolutionId provider=\"None\"><localId name=\"{}\"/></resolutionId>", escape_attr(author));
            parsed.authors.push(Author { id: id.clone(), attrs: vec![("Name".into(), author.to_string()), ("Initials".into(), initials.to_string()), ("ResolutionID".into(), resolution), ("ID".into(), id.clone())] });
            id
        }
    }
}

/// Add a comment by `author` (`initials`) to page `page_index`, attached to shape `shape_id` or, with `None`, to the page itself.
/// `now` is the local time `YYYY-MM-DDTHH:MM:SS`. Returns the new package bytes and the new comment's ID.
pub fn add_comment(package: &Package, page_index: usize, shape_id: Option<&str>, author: &str, initials: &str, text: &str, now: &str) -> Result<(Vec<u8>, String)> {
    check_text(text)?;
    check_name("author", author)?;
    check_name("initials", initials)?;
    check_date(now)?;
    let pages = package.pages()?;
    let page = pages.get(page_index).ok_or_else(|| Error(format!("page {page_index} does not exist")))?;
    let page_id = page.id.clone().ok_or_else(|| Error("the page has no ID".to_string()))?;
    if let Some(shape) = shape_id {
        let xml = package.text(&page.part)?;
        if find_shape_range(xml, shape).is_none() {
            return Err(Error(format!("shape {shape} not found on page {page_index}")));
        }
    }
    let mut parsed = match load(package)? {
        Some(p) => p,
        None => Parsed { root_open: ROOT_OPEN.to_string(), authors: Vec::new(), entries: Vec::new(), categories: Vec::new() },
    };
    if parsed.entries.len() >= MAX_COMMENTS {
        return Err(Error(format!("a drawing can have at most {MAX_COMMENTS} comments")));
    }
    let author_id = ensure_author(&mut parsed, author, initials);
    let id = next_id(parsed.entries.iter().filter_map(|e| e.get("CommentID"))).to_string();
    let mut attrs = vec![("AuthorID".to_string(), author_id), ("PageID".to_string(), page_id)];
    if let Some(shape) = shape_id {
        attrs.push(("ShapeID".to_string(), shape.to_string()));
    }
    attrs.extend([("Date".to_string(), now.to_string()), ("EditDate".to_string(), now.to_string()), ("CommentID".to_string(), id.clone()), ("AutoCommentType".to_string(), "0".to_string())]);
    parsed.entries.push(Entry { attrs, text: text.to_string() });
    Ok((write_back(package, &parsed)?, id))
}

/// Change the text of comment `id`; its edit date becomes `now`.
pub fn set_comment_text(package: &Package, id: &str, text: &str, now: &str) -> Result<Vec<u8>> {
    check_text(text)?;
    check_date(now)?;
    let mut parsed = load(package)?.ok_or_else(|| Error("the drawing has no comments".to_string()))?;
    let entry = parsed.entries.iter_mut().find(|e| e.get("CommentID") == Some(id)).ok_or_else(|| Error(format!("no comment {id}")))?;
    entry.text = text.to_string();
    entry.set("EditDate", now);
    write_back(package, &parsed)
}

/// Delete comment `id` (its author stays in the author list, as Visio keeps it).
pub fn delete_comment(package: &Package, id: &str) -> Result<Vec<u8>> {
    let mut parsed = load(package)?.ok_or_else(|| Error("the drawing has no comments".to_string()))?;
    if !parsed.entries.iter().any(|e| e.get("CommentID") == Some(id)) {
        return Err(Error(format!("no comment {id}")));
    }
    // the replies of a comment (and theirs) go with it
    let mut gone = vec![id.to_string()];
    loop {
        let more: Vec<String> = parsed
            .entries
            .iter()
            .filter(|e| e.get("ParentCommentID").is_some_and(|parent| gone.iter().any(|g| g == parent)))
            .filter_map(|e| e.get("CommentID").map(str::to_string))
            .filter(|child| !gone.contains(child))
            .collect();
        if more.is_empty() {
            break;
        }
        gone.extend(more);
    }
    parsed.entries.retain(|e| !e.get("CommentID").is_some_and(|own| gone.iter().any(|g| g == own)));
    write_back(package, &parsed)
}

/// Add a reply by `author` to comment `parent`: a comment on the same page and shape (so Visio shows it as a comment of its own), carrying the extra
/// attribute `ParentCommentID`. Visio opens such a file and shows every reply as a plain comment, but drops the attribute when it saves the file
/// (measured on a hidden Visio instance, 2026-12-16): a drawing saved by Visio keeps the replies as separate comments. Returns the new bytes and the ID.
pub fn add_reply(package: &Package, parent: &str, author: &str, initials: &str, text: &str, now: &str) -> Result<(Vec<u8>, String)> {
    check_text(text)?;
    check_name("author", author)?;
    check_name("initials", initials)?;
    check_date(now)?;
    let mut parsed = load(package)?.ok_or_else(|| Error("the drawing has no comments".to_string()))?;
    let (page_id, shape) = {
        let entry = parsed.entries.iter().find(|e| e.get("CommentID") == Some(parent)).ok_or_else(|| Error(format!("no comment {parent}")))?;
        (entry.get("PageID").unwrap_or("").to_string(), entry.get("ShapeID").map(str::to_string))
    };
    if parsed.entries.len() >= MAX_COMMENTS {
        return Err(Error(format!("a drawing can have at most {MAX_COMMENTS} comments")));
    }
    let author_id = ensure_author(&mut parsed, author, initials);
    let id = next_id(parsed.entries.iter().filter_map(|e| e.get("CommentID"))).to_string();
    let mut attrs = vec![("AuthorID".to_string(), author_id), ("PageID".to_string(), page_id)];
    if let Some(shape) = shape {
        attrs.push(("ShapeID".to_string(), shape));
    }
    attrs.extend([
        ("Date".to_string(), now.to_string()),
        ("EditDate".to_string(), now.to_string()),
        ("CommentID".to_string(), id.clone()),
        ("AutoCommentType".to_string(), "0".to_string()),
        ("ParentCommentID".to_string(), parent.to_string()),
    ]);
    parsed.entries.push(Entry { attrs, text: text.to_string() });
    Ok((write_back(package, &parsed)?, id))
}

/// Mark comment `id` resolved (true) or open again (false), in the extra attribute `LayoutCraftResolved` (the reply link
/// `ParentCommentID` is kept the same way: Visio does not know the attribute, opens the file and shows the comment; it dropped
/// `ParentCommentID` when it saved, and is expected to drop this one too, which was not separately measured). Its edit date
/// does not change.
pub fn set_comment_resolved(package: &Package, id: &str, resolved: bool) -> Result<Vec<u8>> {
    let mut parsed = load(package)?.ok_or_else(|| Error("the drawing has no comments".to_string()))?;
    let entry = parsed.entries.iter_mut().find(|e| e.get("CommentID") == Some(id)).ok_or_else(|| Error(format!("no comment {id}")))?;
    if resolved {
        entry.set("LayoutCraftResolved", "1");
    } else {
        entry.attrs.retain(|(name, _)| name != "LayoutCraftResolved");
    }
    write_back(package, &parsed)
}

/// Change the author (and initials) of comment `id`; its edit date becomes `now`. A new author is added to the author list.
pub fn set_comment_author(package: &Package, id: &str, author: &str, initials: &str, now: &str) -> Result<Vec<u8>> {
    check_name("author", author)?;
    check_name("initials", initials)?;
    check_date(now)?;
    let mut parsed = load(package)?.ok_or_else(|| Error("the drawing has no comments".to_string()))?;
    let author_id = ensure_author(&mut parsed, author, initials);
    if let Some(existing) = parsed.authors.iter_mut().find(|a| a.id == author_id) {
        existing.attrs.retain(|(name, _)| name != "Initials");
        existing.attrs.push(("Initials".to_string(), initials.to_string()));
    }
    let entry = parsed.entries.iter_mut().find(|e| e.get("CommentID") == Some(id)).ok_or_else(|| Error(format!("no comment {id}")))?;
    entry.set("AuthorID", &author_id);
    entry.set("EditDate", now);
    write_back(package, &parsed)
}

fn check_category(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error("a comment category needs a name".to_string()));
    }
    if name.chars().count() > MAX_CATEGORY || name.chars().any(char::is_control) {
        return Err(Error(format!("a comment category name is limited to {MAX_CATEGORY} characters and cannot have control characters")));
    }
    Ok(name.to_string())
}

/// The user-defined comment categories of the drawing, in their order.
pub fn list_comment_categories(package: &Package) -> Result<Vec<String>> {
    Ok(load(package)?.map(|parsed| parsed.categories).unwrap_or_default())
}

/// Add a comment category (trimmed; unique without case). Creates the comments part when the drawing has none yet. One undo step
/// in the engine; Visio ignores the unknown root attribute and opens the file.
pub fn add_comment_category(package: &Package, name: &str) -> Result<(Vec<u8>, String)> {
    let name = check_category(name)?;
    let mut parsed = match load(package)? {
        Some(parsed) => parsed,
        None => Parsed { root_open: ROOT_OPEN.to_string(), authors: Vec::new(), entries: Vec::new(), categories: Vec::new() },
    };
    if parsed.categories.iter().any(|existing| existing.eq_ignore_ascii_case(&name)) {
        return Err(Error(format!("the comment category \"{name}\" already exists")));
    }
    parsed.categories.push(name.clone());
    Ok((write_back(package, &parsed)?, name))
}

/// Rename a comment category and retag every comment that carries it, in one package write.
pub fn rename_comment_category(package: &Package, from: &str, to: &str) -> Result<Vec<u8>> {
    let from = check_category(from)?;
    let to = check_category(to)?;
    let mut parsed = load(package)?.ok_or_else(|| Error("the drawing has no comments".to_string()))?;
    let Some(index) = parsed.categories.iter().position(|category| category == &from) else {
        return Err(Error(format!("no comment category \"{from}\"")));
    };
    if from == to {
        return Err(Error("the comment category already has that name".to_string()));
    }
    if parsed.categories.iter().enumerate().any(|(other, category)| other != index && category.eq_ignore_ascii_case(&to)) {
        return Err(Error(format!("the comment category \"{to}\" already exists")));
    }
    parsed.categories[index] = to.clone();
    for entry in &mut parsed.entries {
        if entry.get(CATEGORY_ATTR) == Some(from.as_str()) {
            entry.set(CATEGORY_ATTR, &to);
        }
    }
    write_back(package, &parsed)
}

/// Delete a comment category and clear its tag from every comment that carried it, in one package write.
pub fn delete_comment_category(package: &Package, name: &str) -> Result<Vec<u8>> {
    let name = check_category(name)?;
    let mut parsed = load(package)?.ok_or_else(|| Error("the drawing has no comments".to_string()))?;
    let Some(index) = parsed.categories.iter().position(|category| category == &name) else {
        return Err(Error(format!("no comment category \"{name}\"")));
    };
    parsed.categories.remove(index);
    for entry in &mut parsed.entries {
        if entry.get(CATEGORY_ATTR) == Some(name.as_str()) {
            entry.attrs.retain(|(key, _)| key != CATEGORY_ATTR);
        }
    }
    write_back(package, &parsed)
}

/// Tag comment `id` with category `category` (a defined category name) or clear its tag with None. Its edit date does not change.
pub fn set_comment_category(package: &Package, id: &str, category: Option<&str>) -> Result<Vec<u8>> {
    let mut parsed = load(package)?.ok_or_else(|| Error("the drawing has no comments".to_string()))?;
    let canonical = match category {
        Some(name) => {
            let name = check_category(name)?;
            let found = parsed.categories.iter().find(|existing| existing.as_str() == name.as_str()).cloned();
            Some(found.ok_or_else(|| Error(format!("no comment category \"{name}\"")))?)
        }
        None => None,
    };
    let entry = parsed.entries.iter_mut().find(|e| e.get("CommentID") == Some(id)).ok_or_else(|| Error(format!("no comment {id}")))?;
    match canonical {
        Some(category) => entry.set(CATEGORY_ATTR, &category),
        None => entry.attrs.retain(|(key, _)| key != CATEGORY_ATTR),
    }
    write_back(package, &parsed)
}

/// Change what is given of comment `id` in ONE package write: its text, its author and initials, whether it is resolved and its
/// category (`Some(None)` clears the tag). The edit date becomes `now` when the text or the author changes.
pub fn edit_comment_with_category(package: &Package, id: &str, text: Option<&str>, author: Option<(&str, &str)>, resolved: Option<bool>, category: Option<Option<&str>>, now: &str) -> Result<Vec<u8>> {
    if text.is_none() && author.is_none() && resolved.is_none() && category.is_none() {
        return Err(Error("give text, author, resolved or category to change a comment".to_string()));
    }
    if let Some(text) = text {
        check_text(text)?;
    }
    if let Some((name, initials)) = author {
        check_name("author", name)?;
        check_name("initials", initials)?;
    }
    if (text.is_some() || author.is_some()) && now != "" {
        check_date(now)?;
    }
    let mut parsed = load(package)?.ok_or_else(|| Error("the drawing has no comments".to_string()))?;
    let canonical_category = match category {
        Some(Some(name)) => {
            let name = check_category(name)?;
            let found = parsed.categories.iter().find(|existing| existing.as_str() == name.as_str()).cloned();
            Some(Some(found.ok_or_else(|| Error(format!("no comment category \"{name}\"")))?))
        }
        Some(None) => Some(None),
        None => None,
    };
    let author_id = author.map(|(name, initials)| ensure_author(&mut parsed, name, initials));
    if let (Some((_, initials)), Some(author_id)) = (author, author_id.as_deref()) {
        if let Some(existing) = parsed.authors.iter_mut().find(|a| a.id == author_id) {
            existing.attrs.retain(|(key, _)| key != "Initials");
            existing.attrs.push(("Initials".to_string(), initials.to_string()));
        }
    }
    let entry = parsed.entries.iter_mut().find(|e| e.get("CommentID") == Some(id)).ok_or_else(|| Error(format!("no comment {id}")))?;
    if let Some(text) = text {
        entry.text = text.to_string();
    }
    if let Some(author_id) = author_id {
        entry.set("AuthorID", &author_id);
    }
    match resolved {
        Some(true) => entry.set("LayoutCraftResolved", "1"),
        Some(false) => entry.attrs.retain(|(name, _)| name != "LayoutCraftResolved"),
        None => {}
    }
    match canonical_category {
        Some(Some(category)) => entry.set(CATEGORY_ATTR, &category),
        Some(None) => entry.attrs.retain(|(name, _)| name != CATEGORY_ATTR),
        None => {}
    }
    if (text.is_some() || author.is_some()) && !now.is_empty() {
        entry.set("EditDate", now);
    }
    write_back(package, &parsed)
}

/// Change what is given of comment `id` in ONE package write: its text, its author and initials, and whether it is resolved.
/// The edit date becomes `now` when the text or the author changes. Returns an error when nothing is given.
pub fn edit_comment(package: &Package, id: &str, text: Option<&str>, author: Option<(&str, &str)>, resolved: Option<bool>, now: &str) -> Result<Vec<u8>> {
    edit_comment_with_category(package, id, text, author, resolved, None, now)
}
