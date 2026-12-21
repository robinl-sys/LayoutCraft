//! A page batch (issue #325): draw many shapes, set their text and add connectors while the shapes
//! collect in memory, then write the page XML and the package once. One undo step at the engine.
use std::collections::{BTreeMap, HashMap};

use crate::draw::DrawKind;
use crate::groupedit::{connector_between_parts, EndTarget, GroupEditor};
use crate::writer::{find_shape_range, patch_shape_xml, patch_shapes_in_text, write_package, ShapeCellPatch};
use crate::{Error, MasterCatalog, Package, Result};

/// How much a batch did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BatchCounts {
    pub shapes: usize,
    pub connectors: usize,
    pub operations: usize,
}

/// Shapes, text and connectors added to one page, written together by [`PageBatch::finish`].
pub struct PageBatch {
    page: usize,
    page_part: String,
    page_xml: String,
    next_id: u64,
    catalog: MasterCatalog,
    editor: GroupEditor,
    new_shapes: Vec<String>,
    shape_index: HashMap<String, usize>,
    existing_patches: Vec<ShapeCellPatch>,
    connect_rows: String,
    master: Option<String>,
    counts: BatchCounts,
}

impl PageBatch {
    /// Start a batch on `page` of `package`: the page is read once and the editor resolves its shapes once.
    pub fn new(package: &Package, page: usize) -> Result<Self> {
        let pages = package.pages()?;
        let page_ref = pages.get(page).ok_or_else(|| Error(format!("page {page} is out of range")))?;
        let page_part = page_ref.part.clone();
        let page_xml = package.text(&page_part)?.to_string();
        let next_id = crate::writer::next_shape_id(package, page)?;
        let catalog = MasterCatalog::load(package)?;
        let editor = GroupEditor::open_with_catalog(package, page, &catalog)?;
        Ok(Self {
            page,
            page_part,
            page_xml,
            next_id,
            catalog,
            editor,
            new_shapes: Vec::new(),
            shape_index: HashMap::new(),
            existing_patches: Vec::new(),
            connect_rows: String::new(),
            master: None,
            counts: BatchCounts::default(),
        })
    }

    /// Route connectors round the other shapes as well (the engine's `avoid_shapes` setting).
    pub fn set_avoid_shapes(&mut self, avoid: bool) {
        self.editor.set_avoid_shapes(avoid);
    }

    pub fn page(&self) -> usize {
        self.page
    }

    pub fn counts(&self) -> BatchCounts {
        self.counts
    }

    fn add_new_shape(&mut self, id: &str, xml: String) -> Result<()> {
        let node = crate::shapes::parse_shape_xml(&xml)?;
        let mut roots = self.catalog.resolve(&[node])?;
        let root = roots.pop().ok_or_else(|| Error(format!("could not resolve the new shape {id}")))?;
        self.editor.push_root(root);
        let index = self.new_shapes.len();
        self.new_shapes.push(xml);
        self.shape_index.insert(id.to_string(), index);
        Ok(())
    }

    /// Draw a shape from scratch in the batch and return its id.
    pub fn draw(&mut self, package: &Package, kind: DrawKind, x0: f64, y0: f64, x1: f64, y1: f64) -> Result<String> {
        crate::draw::check_draw(kind, x0, y0, x1, y1)?;
        let id = self.next_id.to_string();
        let xml = crate::draw::draw_shape_xml(package, self.next_id, kind, x0, y0, x1, y1);
        self.add_new_shape(&id, xml)?;
        self.next_id += 1;
        self.counts.shapes += 1;
        self.counts.operations += 1;
        Ok(id)
    }

    /// Set the text of a shape: one drawn in this batch (patched in its stored XML) or one already on the
    /// page (patched when the batch writes the page). Same text handling as `Engine::edit` op 8.
    pub fn set_text(&mut self, id: &str, text: &str) -> Result<()> {
        let patch = ShapeCellPatch::new(id).edit_text(crate::writer::file_text(text));
        if let Some(&index) = self.shape_index.get(id) {
            self.new_shapes[index] = patch_shape_xml(&self.new_shapes[index], &patch)?;
        } else if find_shape_range(&self.page_xml, id).is_some() {
            self.existing_patches.push(patch);
        } else {
            return Err(Error(format!("shape {id} not found")));
        }
        self.counts.operations += 1;
        Ok(())
    }

    /// Add a connector between two ends (a shape in the drawing or one drawn in this batch, or a loose
    /// point) and return its id. The route is planned on the shapes resolved so far.
    pub fn add_connector(&mut self, package: &Package, from: &EndTarget, to: &EndTarget) -> Result<String> {
        self.add_connector_styled(package, from, to, false)
    }

    /// [`PageBuilder::add_connector`] with a choice of route style (`straight` true: ShapeRouteStyle 2 and a straight geometry).
    pub fn add_connector_styled(&mut self, package: &Package, from: &EndTarget, to: &EndTarget, straight: bool) -> Result<String> {
        let id = self.next_id.to_string();
        let (xml, rows, master) = connector_between_parts(&self.editor, package, self.page, from, to, &id, &self.catalog, straight)?;
        self.add_new_shape(&id, xml)?;
        let reserved = master.as_deref().and_then(|m| self.catalog.masters.get(m)).map_or(0, |m| m.shapes.len().saturating_sub(1) as u64);
        self.next_id += 1 + reserved;
        self.connect_rows.push_str(&rows);
        if let Some(master) = master {
            self.master = Some(master);
        }
        self.counts.connectors += 1;
        self.counts.operations += 1;
        Ok(id)
    }

    /// Set cells on a shape drawn in this batch (the connector line ends, as `with_connector_ends` does).
    pub fn set_new_cells(&mut self, id: &str, cells: &[(String, String)]) -> Result<()> {
        let Some(&index) = self.shape_index.get(id) else { return Err(Error(format!("shape {id} was not drawn in this batch"))) };
        let mut patch = ShapeCellPatch::new(id);
        for (name, value) in cells {
            patch = patch.set(name.clone(), value.clone());
        }
        self.new_shapes[index] = patch_shape_xml(&self.new_shapes[index], &patch)?;
        Ok(())
    }

    /// Write every shape and connector added by the batch onto the page in one package write.
    pub fn finish(mut self, package: &Package) -> Result<(Vec<u8>, BatchCounts)> {
        if !self.existing_patches.is_empty() {
            self.page_xml = patch_shapes_in_text(&self.page_xml, &self.existing_patches)?;
        }
        let mut xml = self.page_xml;
        let new_shapes: String = self.new_shapes.concat();
        if !new_shapes.is_empty() {
            if let Some(at) = xml.rfind("</Shapes>") {
                xml.insert_str(at, &new_shapes);
            } else if let Some(at) = xml.find("<Shapes/>") {
                xml.replace_range(at..at + "<Shapes/>".len(), &format!("<Shapes>{new_shapes}</Shapes>"));
            } else if let Some(at) = xml.rfind("</PageContents>") {
                xml.insert_str(at, &format!("<Shapes>{new_shapes}</Shapes>"));
            } else if let Some(at) = xml.rfind("/>") {
                xml.replace_range(at..at + 2, &format!("><Shapes>{new_shapes}</Shapes></PageContents>"));
            } else {
                return Err(Error("page has no root Shapes element".to_string()));
            }
        }
        if !self.connect_rows.is_empty() {
            if let Some(end) = xml.rfind("</Connects>") {
                xml.insert_str(end, &self.connect_rows);
            } else {
                let at = xml.rfind("</PageContents>").or_else(|| xml.rfind("</Shapes>").map(|n| n + "</Shapes>".len())).unwrap_or(xml.len());
                xml.insert_str(at, &format!("<Connects>{}</Connects>", self.connect_rows));
            }
        }
        let mut extras: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        extras.insert(self.page_part.clone(), xml.into_bytes());
        if let Some(master) = &self.master {
            if let Some((rels_part, rels)) = crate::writer::page_master_relationship(package, self.page, master)? {
                extras.insert(rels_part, rels.into_bytes());
            }
        }
        Ok((write_package(package, extras)?, self.counts))
    }
}
