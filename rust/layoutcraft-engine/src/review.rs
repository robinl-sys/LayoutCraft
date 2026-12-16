//! A review of a batch of changes (todo T3-09 and T3-12 step 3): mark the drawing as it is ("Before"), let a person or an AI assistant edit it, look at
//! what changed (added, removed, changed, with the pages as Before and After pictures), then keep the batch (ONE undo step) or reject it (the drawing
//! goes back to Before, also one undo step, so a reject can be undone too). The differences are those of Compare Documents (`compare.rs`), so the
//! same words are used everywhere. One review at a time; opening or creating another drawing ends it.
use serde_json::{json, Value};

use crate::compare::Diff;
use crate::Engine;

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

    /// Keep the changes: everything done since the review began becomes ONE undo step. Returns how many edits were merged.
    pub fn review_accept(&mut self) -> Result<usize, String> {
        let state = self.review_state()?;
        let made = self.undo_depth() - state.depth;
        self.collapse_history(state.depth);
        self.review = None;
        Ok(made)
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
