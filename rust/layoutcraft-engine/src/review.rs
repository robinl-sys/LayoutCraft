//! A review of a batch of changes (todo T3-09 and T3-12 step 3): mark the drawing as it is ("Before"), let a person or an AI assistant edit it, look at
//! what changed (added, removed, changed, with the pages as Before and After pictures), then keep the batch (ONE undo step) or reject it (the drawing
//! goes back to Before, also one undo step, so a reject can be undone too). The differences are those of Compare Documents (`compare.rs`), so the
//! same words are used everywhere. One review at a time; opening or creating another drawing ends it.
use serde_json::{json, Value};

use crate::compare::Diff;
use crate::Engine;
use layoutcraft_vsdx::Package;

/// The drawing as it was when the review began, and how deep the undo history was then.
#[derive(Debug, Clone)]
pub struct ReviewState {
    before: Vec<u8>,
    depth: usize,
}

/// What changed since the review began.
#[derive(Debug, Clone, PartialEq)]
pub struct ReviewChanges {
    pub diffs: Vec<Diff>,
    pub added: usize,
    pub removed: usize,
    pub changed: usize,
}

impl ReviewChanges {
    pub fn to_json(&self) -> Value {
        let rows: Vec<Value> = self
            .diffs
            .iter()
            .map(|d| json!({"page": d.page, "pageName": d.page_name, "kind": d.kind, "what": d.what, "id": d.id, "label": d.label, "detail": d.detail}))
            .collect();
        json!({"added": self.added, "removed": self.removed, "changed": self.changed, "differences": rows})
    }
}

impl Engine {
    /// Is a review going on?
    pub fn review_active(&self) -> bool {
        self.review.is_some()
    }

    /// Start a review: the drawing as it is now is "Before".
    pub fn review_begin(&mut self) -> Result<(), String> {
        if self.review.is_some() {
            return Err("a review is already going on: keep or reject its changes first".to_string());
        }
        if self.document.is_none() {
            return Err("no document".to_string());
        }
        self.review = Some(ReviewState { before: self.bytes.clone(), depth: self.undo_depth() });
        Ok(())
    }

    /// The Before drawing of the review going on, for a host that keeps it over a restart.
    pub fn review_before_bytes(&self) -> Option<&[u8]> {
        self.review.as_ref().map(|state| state.before.as_slice())
    }

    /// Take up a review again with the Before drawing `before`, kept from an earlier session: keeping or rejecting then covers
    /// every difference between it and the drawing as it is now.
    pub fn review_resume(&mut self, before: Vec<u8>) -> Result<(), String> {
        if self.review.is_some() {
            return Err("a review is already going on: keep or reject its changes first".to_string());
        }
        if self.document.is_none() {
            return Err("no document".to_string());
        }
        Engine::default().open(before.clone()).map_err(|e| format!("could not read the Before drawing: {e}"))?;
        self.review = Some(ReviewState { before, depth: self.undo_depth() });
        Ok(())
    }

    /// The review, or an error that also ends it when the edits since it began were undone away.
    fn review_state(&mut self) -> Result<ReviewState, String> {
        let state = self.review.clone().ok_or("no review is going on: start one first")?;
        if self.undo_depth() < state.depth {
            self.review = None;
            return Err("the review ended because the drawing was undone past the point where it began".to_string());
        }
        Ok(state)
    }

    /// The Before drawing as an engine of its own (read only use).
    fn review_before(&mut self) -> Result<Engine, String> {
        let state = self.review_state()?;
        let mut before = Engine::default();
        before.open(state.before).map_err(|e| format!("could not read the Before drawing: {e}"))?;
        Ok(before)
    }

    /// What changed since the review began: added, removed and changed shapes, connectors and pages.
    pub fn review_changes(&mut self) -> Result<ReviewChanges, String> {
        let before = self.review_before()?;
        let diffs = self.compare_with(&before)?;
        let count = |kind: &str| diffs.iter().filter(|d| d.kind == kind).count();
        Ok(ReviewChanges { added: count("added"), removed: count("removed"), changed: count("changed"), diffs })
    }

    /// Page `page` as it was when the review began, as SVG (the page numbers are those of the Before drawing).
    pub fn review_before_svg(&mut self, page: usize) -> Result<String, String> {
        let before = self.review_before()?;
        before.svg(page, false).ok_or("no document")?
    }

    /// Page `page` as it was when the review began, drawn as straight RGBA at `scale` pixels for each of the 96 per inch,
    /// framed to the whole page (origin the page's top left, size the page's width and height) so it lines up with the After picture.
    pub fn review_before_rgba(&mut self, page: usize, scale: f64) -> Result<(u32, u32, Vec<u8>), String> {
        let before = self.review_before()?;
        before.full_page_rgba(page, scale)
    }

    /// Page `page` as it is now, drawn like [`Engine::review_before_rgba`] (the whole page, same scale), for the After picture.
    pub fn review_after_rgba(&self, page: usize, scale: f64) -> Result<(u32, u32, Vec<u8>), String> {
        self.full_page_rgba(page, scale)
    }

    /// The whole page (0, 0) to (width, height) in page inches rendered at `scale` times 96 dpi on white paper, as straight RGBA.
    fn full_page_rgba(&self, page: usize, scale: f64) -> Result<(u32, u32, Vec<u8>), String> {
        let size: serde_json::Value = serde_json::from_str(&self.page_size_json(page)?).map_err(|e| e.to_string())?;
        let (w, h) = (size["w"].as_f64().unwrap_or(8.5), size["h"].as_f64().unwrap_or(11.0));
        let document = self.document.as_ref().ok_or("no document")?;
        let mut media = std::collections::BTreeMap::new();
        if let Some(package) = self.package.as_ref() {
            for (id, record) in &document.media {
                if let Some(bytes) = layoutcraft_vsdx::media_bytes(package, record) {
                    media.insert(id.clone(), bytes);
                }
            }
        }
        let mut scene = layoutcraft_render::scene_from_document_with_options(document, page, &media, layoutcraft_render::SceneOptions { print: true, fit_text: true }).map_err(|e| e.to_string())?;
        scene.min_x = 0.0;
        scene.min_y = 0.0;
        scene.width = w * 96.0;
        scene.height = h * 96.0;
        let (width, height, rgb) = layoutcraft_render::render_rgb(&scene, scale, [255, 255, 255])?;
        let mut rgba = Vec::with_capacity(rgb.len() / 3 * 4);
        for pixel in rgb.chunks_exact(3) {
            rgba.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
        }
        Ok((width, height, rgba))
    }

    /// Keep the changes: everything done since the review began becomes ONE undo step. Returns how many edits were merged.
    pub fn review_accept(&mut self) -> Result<usize, String> {
        let state = self.review_state()?;
        let made = self.undo_depth() - state.depth;
        self.collapse_history(state.depth);
        self.review = None;
        Ok(made)
    }

    /// Keep only the differences at the positions in `keep` (positions in the `diffs` of [`Engine::review_changes`]):
    /// the drawing goes back to Before with those differences applied from the drawing as it is now, and every other
    /// difference is undone. Like rejecting, the batch is merged into one undo step and the partial keep is one more, so a
    /// single Undo brings the whole batch back. Returns how many differences were kept. A page added, removed or renamed, a
    /// picture shape (its media is not copied) and a bad position are refused and leave the review going; keeping every
    /// difference is the same as [`Engine::review_accept`], keeping none the same as [`Engine::review_reject`].
    pub fn review_accept_partial(&mut self, keep: &[usize]) -> Result<usize, String> {
        let state = self.review_state()?;
        let before = self.review_before()?;
        let diffs = self.compare_with(&before)?;
        let mut chosen = std::collections::BTreeSet::new();
        for &index in keep {
            if index >= diffs.len() {
                return Err(format!("difference {index} is out of range: the review has {} difference(s) (numbered from 0)", diffs.len()));
            }
            chosen.insert(index);
        }
        if diffs.iter().any(|d| d.what == "page") {
            return Err("the review adds, removes or renames a page; a partial keep is for shapes and connectors on existing pages: keep or reject the whole batch".to_string());
        }
        if chosen.is_empty() {
            self.review_reject()?;
            return Ok(0);
        }
        if chosen.len() == diffs.len() {
            let kept = diffs.len();
            self.review_accept()?;
            return Ok(kept);
        }
        let before_package = Package::from_bytes(&state.before).map_err(|e| e.to_string())?;
        let after_package = self.package.as_ref().ok_or("no document")?;
        let before_pages = before_package.pages().map_err(|e| e.to_string())?;
        let after_pages = after_package.pages().map_err(|e| e.to_string())?;
        if before_pages.iter().map(|p| p.name.as_str()).ne(after_pages.iter().map(|p| p.name.as_str())) {
            return Err("pages were added, removed or reordered; a partial keep is for shapes and connectors on existing pages: keep or reject the whole batch".to_string());
        }
        let mut by_page: std::collections::BTreeMap<usize, Vec<layoutcraft_vsdx::ReviewEdit>> = std::collections::BTreeMap::new();
        for &index in &chosen {
            let d = &diffs[index];
            if d.page < 0 || d.page as usize >= after_pages.len() {
                return Err(format!("difference {index} is on a page that is not in the drawing; keep or reject the whole batch"));
            }
            let edit = match d.kind.as_str() {
                "added" => layoutcraft_vsdx::ReviewEdit::Added { what: d.what.clone(), id: d.id.clone() },
                "changed" => layoutcraft_vsdx::ReviewEdit::Changed { what: d.what.clone(), id: d.id.clone() },
                "removed" => layoutcraft_vsdx::ReviewEdit::Removed { what: d.what.clone(), id: d.id.clone() },
                other => return Err(format!("difference {index} has an unknown kind {other}")),
            };
            by_page.entry(d.page as usize).or_default().push(edit);
        }
        let mut bytes = state.before.clone();
        for (page, edits) in &by_page {
            let work = Package::from_bytes(&bytes).map_err(|e| e.to_string())?;
            bytes = layoutcraft_vsdx::merge_review_edits(&work, after_package, *page, edits).map_err(|e| e.to_string())?;
        }
        Package::from_written_bytes(&bytes).map_err(|e| e.to_string())?;
        self.collapse_history(state.depth);
        self.commit(bytes)?;
        self.review = None;
        Ok(chosen.len())
    }

    /// Reject the changes: the drawing goes back to Before. The batch is merged into one undo step and the return is one more, so a single Undo brings
    /// the rejected changes back.
    pub fn review_reject(&mut self) -> Result<usize, String> {
        let state = self.review_state()?;
        let made = self.undo_depth() - state.depth;
        self.collapse_history(state.depth);
        if made > 0 {
            self.commit(state.before)?;
        }
        self.review = None;
        Ok(made)
    }
}
