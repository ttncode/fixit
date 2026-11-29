//! What the popup shows and allows, apart from drawing: tabs, results per style, and stale replies.

use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabResult {
    Loading,
    Done(String),
    Failed(String),
}

/// Ask Gemini for `style`; the reply comes back tagged with `generation`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub generation: u64,
    pub style: String,
}

const COPIED_MS: u64 = 1800;

#[derive(Debug)]
pub struct PopupState {
    tabs: Vec<String>,
    selected: usize,
    /// Unique per popup, so a reply meant for an earlier popup is ignored.
    generation: u64,
    results: HashMap<String, TabResult>,
    copied_at: Option<u64>,
}

impl PopupState {
    pub fn new(tabs: Vec<String>, generation: u64) -> Self {
        Self { tabs, selected: 0, generation, results: HashMap::new(), copied_at: None }
    }

    pub fn tabs(&self) -> &[String] {
        &self.tabs
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Shows tab `i`; returns a request when that style has no result yet, or failed before.
    pub fn select(&mut self, i: usize) -> Option<Request> {
        self.selected = i.min(self.tabs.len().saturating_sub(1));
        self.copied_at = None;
        let style = self.tabs.get(self.selected)?.clone();
        match self.results.get(&style) {
            Some(TabResult::Loading | TabResult::Done(_)) => None,
            None | Some(TabResult::Failed(_)) => {
                self.results.insert(style.clone(), TabResult::Loading);
                Some(Request { generation: self.generation, style })
            }
        }
    }

    pub fn on_response(&mut self, generation: u64, style: &str, reply: Result<String, String>) {
        if generation != self.generation {
            return;
        }
        let result = match reply {
            Ok(text) => TabResult::Done(text),
            Err(message) => TabResult::Failed(message),
        };
        self.results.insert(style.to_string(), result);
    }

    pub fn shown(&self) -> &TabResult {
        self.tabs.get(self.selected).and_then(|style| self.results.get(style)).unwrap_or(&TabResult::Loading)
    }

    /// Copy and Replace are enabled only when the shown tab has a result.
    pub fn can_act(&self) -> bool {
        matches!(self.shown(), TabResult::Done(_))
    }

    pub fn copied(&mut self, now_ms: u64) {
        self.copied_at = Some(now_ms);
    }

    pub fn is_copied(&self, now_ms: u64) -> bool {
        self.copied_at.is_some_and(|at| now_ms.saturating_sub(at) < COPIED_MS)
    }

    /// "fix" → "Fix".
    pub fn label(style: &str) -> String {
        let mut chars = style.chars();
        chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> PopupState {
        PopupState::new(["fix", "better", "casual"].map(String::from).to_vec(), 7)
    }

    #[test]
    fn first_select_requests() {
        let mut s = state();
        assert_eq!(s.select(0), Some(Request { generation: 7, style: "fix".into() }));
        assert_eq!(s.shown(), &TabResult::Loading);
        assert_eq!(s.select(0), None, "already in flight");
    }

    #[test]
    fn cached_tab_does_not_rerequest() {
        let mut s = state();
        s.select(0);
        s.on_response(7, "fix", Ok("Fixed.".into()));
        assert!(s.select(1).is_some());
        assert_eq!(s.select(0), None);
        assert_eq!(s.shown(), &TabResult::Done("Fixed.".into()));
    }

    #[test]
    fn stale_response_cached_not_shown() {
        let mut s = state();
        s.select(0);
        s.select(1);
        s.on_response(7, "fix", Ok("Fixed.".into()));
        assert_eq!(s.shown(), &TabResult::Loading, "tab 1 still waiting");
        assert_eq!(s.select(0), None);
        assert_eq!(s.shown(), &TabResult::Done("Fixed.".into()));
    }

    #[test]
    fn other_popup_response_ignored() {
        let mut s = state();
        s.select(0);
        s.on_response(6, "fix", Ok("old popup".into()));
        assert_eq!(s.shown(), &TabResult::Loading);
    }

    #[test]
    fn error_disables_actions() {
        let mut s = state();
        s.select(0);
        s.on_response(7, "fix", Err("HTTP 503".into()));
        assert_eq!(s.shown(), &TabResult::Failed("HTTP 503".into()));
        assert!(!s.can_act());
    }

    #[test]
    fn failed_tab_retries_on_select() {
        let mut s = state();
        s.select(0);
        s.on_response(7, "fix", Err("HTTP 503".into()));
        s.select(1);
        assert_eq!(s.select(0), Some(Request { generation: 7, style: "fix".into() }));
        assert_eq!(s.shown(), &TabResult::Loading);
    }

    #[test]
    fn loading_disables_actions() {
        let mut s = state();
        s.select(0);
        assert!(!s.can_act());
        s.on_response(7, "fix", Ok("Fixed.".into()));
        assert!(s.can_act());
    }

    #[test]
    fn copied_expires_after_1800ms() {
        let mut s = state();
        s.copied(1000);
        assert!(s.is_copied(1000));
        assert!(s.is_copied(2799));
        assert!(!s.is_copied(2800));
        s.copied(5000);
        s.select(1);
        assert!(!s.is_copied(5001), "a new tab clears it");
    }

    #[test]
    fn label_capitalizes() {
        assert_eq!(PopupState::label("fix"), "Fix");
        assert_eq!(PopupState::label("professional"), "Professional");
        assert_eq!(PopupState::label("élan"), "Élan");
        assert_eq!(PopupState::label(""), "");
    }
}
