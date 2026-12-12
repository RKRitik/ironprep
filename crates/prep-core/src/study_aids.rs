use std::collections::HashMap;

/// UI-agnostic state for progressive hint reveal and pseudocode visibility,
/// keyed by problem or item ID so any section can embed and reuse it.
#[derive(Debug, Default, Clone)]
pub struct StudyAidState {
    revealed_hints: HashMap<String, usize>,
    show_pseudocode: HashMap<String, bool>,
}

impl StudyAidState {
    pub fn revealed_count(&self, item_id: &str, total_hints: usize) -> usize {
        self.revealed_hints
            .get(item_id)
            .copied()
            .unwrap_or(0)
            .min(total_hints)
    }

    pub fn reveal_next_hint(&mut self, item_id: &str, total_hints: usize) -> usize {
        let next = (self.revealed_count(item_id, total_hints) + 1).min(total_hints);
        self.revealed_hints.insert(item_id.to_string(), next);
        next
    }

    pub fn hide_hints(&mut self, item_id: &str) {
        self.revealed_hints.insert(item_id.to_string(), 0);
    }

    pub fn is_pseudocode_visible(&self, item_id: &str) -> bool {
        self.show_pseudocode.get(item_id).copied().unwrap_or(false)
    }

    pub fn toggle_pseudocode(&mut self, item_id: &str) -> bool {
        let next = !self.is_pseudocode_visible(item_id);
        self.show_pseudocode.insert(item_id.to_string(), next);
        next
    }
}
