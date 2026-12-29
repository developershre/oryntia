use std::collections::BTreeMap;

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

/// All user-configurable keyboard shortcut actions in Orynthia.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ShortcutAction {
    NewNote,
    NewFolder,
    NewTab,
    CloseTab,
    NextTab,
    PrevTab,
    Save,
    NavigateBack,
    NavigateForward,
    QuickSwitcher,
    GlobalSearch,
    FindInNote,
    ReplaceInNote,
    CommandPalette,
    ToggleMode,
    ToggleGraph,
    OpenDbBuilder,
    OpenAssistant,
    ToggleLeftSidebar,
    ToggleRightSidebar,
    GoToLine,
    ToggleWordWrap,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Undo,
    Redo,
    SelectAll,
    OpenSettings,
    CommitBlockEdit,
    InsertEditCheckbox,
}

impl ShortcutAction {
    pub const ALL: &'static [Self] = &[
        Self::NewNote,
        Self::NewFolder,
        Self::NewTab,
        Self::CloseTab,
        Self::NextTab,
        Self::PrevTab,
        Self::Save,
        Self::NavigateBack,
        Self::NavigateForward,
        Self::QuickSwitcher,
        Self::GlobalSearch,
        Self::FindInNote,
        Self::ReplaceInNote,
        Self::CommandPalette,
        Self::ToggleMode,
        Self::ToggleGraph,
        Self::OpenDbBuilder,
        Self::OpenAssistant,
        Self::ToggleLeftSidebar,
        Self::ToggleRightSidebar,
        Self::GoToLine,
        Self::ToggleWordWrap,
        Self::ZoomIn,
        Self::ZoomOut,
        Self::ZoomReset,
        Self::Undo,
        Self::Redo,
        Self::SelectAll,
        Self::OpenSettings,
        Self::CommitBlockEdit,
        Self::InsertEditCheckbox,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::NewNote => "new_note",
            Self::NewFolder => "new_folder",
            Self::NewTab => "new_tab",
            Self::CloseTab => "close_tab",
            Self::NextTab => "next_tab",
            Self::PrevTab => "prev_tab",
            Self::Save => "save",
            Self::NavigateBack => "navigate_back",
            Self::NavigateForward => "navigate_forward",
            Self::QuickSwitcher => "quick_switcher",
            Self::GlobalSearch => "global_search",
            Self::FindInNote => "find_in_note",
            Self::ReplaceInNote => "replace_in_note",
            Self::CommandPalette => "command_palette",
            Self::ToggleMode => "toggle_mode",
            Self::ToggleGraph => "toggle_graph",
            Self::OpenDbBuilder => "open_db_builder",
            Self::OpenAssistant => "open_assistant",
            Self::ToggleLeftSidebar => "toggle_left_sidebar",
            Self::ToggleRightSidebar => "toggle_right_sidebar",
            Self::GoToLine => "go_to_line",
            Self::ToggleWordWrap => "toggle_word_wrap",
            Self::ZoomIn => "zoom_in",
            Self::ZoomOut => "zoom_out",
            Self::ZoomReset => "zoom_reset",
            Self::Undo => "undo",
            Self::Redo => "redo",
            Self::SelectAll => "select_all",
            Self::OpenSettings => "open_settings",
            Self::CommitBlockEdit => "commit_block_edit",
            Self::InsertEditCheckbox => "insert_edit_checkbox",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::NewNote => "New note",
            Self::NewFolder => "New folder (inline in sidebar)",
            Self::NewTab => "New tab",
            Self::CloseTab => "Close current tab",
            Self::NextTab => "Next tab",
            Self::PrevTab => "Previous tab",
            Self::Save => "Save active note",
            Self::NavigateBack => "Navigate back",
            Self::NavigateForward => "Navigate forward",
            Self::QuickSwitcher => "Search vault / Quick switcher",
            Self::GlobalSearch => "Global search",
            Self::FindInNote => "Find in current note",
            Self::ReplaceInNote => "Replace in current note",
            Self::CommandPalette => "Command palette",
            Self::ToggleMode => "Toggle Reading / Source mode",
            Self::ToggleGraph => "Toggle Knowledge Graph",
            Self::OpenDbBuilder => "Open Database Builder",
            Self::OpenAssistant => "Open AI Assistant",
            Self::ToggleLeftSidebar => "Toggle Left Sidebar",
            Self::ToggleRightSidebar => "Toggle Right Sidebar",
            Self::GoToLine => "Go to line",
            Self::ToggleWordWrap => "Toggle word wrap",
            Self::ZoomIn => "Zoom in",
            Self::ZoomOut => "Zoom out",
            Self::ZoomReset => "Reset zoom",
            Self::Undo => "Undo",
            Self::Redo => "Redo",
            Self::SelectAll => "Select all",
            Self::OpenSettings => "Open Settings window",
            Self::CommitBlockEdit => "Commit inline block edit",
            Self::InsertEditCheckbox => "Insert edit/note checkbox (- [e] )",
        }
    }

    /// Lowercase canonical default binding.
    pub const fn default_shortcut(self) -> &'static str {
        match self {
            Self::NewNote => "ctrl+n",
            Self::NewFolder => "ctrl+shift+n",
            Self::NewTab => "ctrl+t",
            Self::CloseTab => "ctrl+w",
            Self::NextTab => "ctrl+tab",
            Self::PrevTab => "ctrl+shift+tab",
            Self::Save => "ctrl+s",
            Self::NavigateBack => "alt+left",
            Self::NavigateForward => "alt+right",
            Self::QuickSwitcher => "ctrl+o",
            Self::GlobalSearch => "ctrl+shift+f",
            Self::FindInNote => "ctrl+f",
            Self::ReplaceInNote => "ctrl+h",
            Self::CommandPalette => "ctrl+p",
            Self::ToggleMode => "ctrl+e",
            Self::ToggleGraph => "ctrl+g",
            Self::OpenDbBuilder => "ctrl+shift+d",
            Self::OpenAssistant => "ctrl+shift+a",
            Self::ToggleLeftSidebar => "ctrl+\\",
            Self::ToggleRightSidebar => "ctrl+shift+\\",
            Self::GoToLine => "alt+g",
            Self::ToggleWordWrap => "alt+z",
            Self::ZoomIn => "ctrl+=",
            Self::ZoomOut => "ctrl+-",
            Self::ZoomReset => "ctrl+0",
            Self::Undo => "ctrl+z",
            Self::Redo => "ctrl+y",
            Self::SelectAll => "ctrl+a",
            Self::OpenSettings => "ctrl+,",
            Self::CommitBlockEdit => "ctrl+enter",
            Self::InsertEditCheckbox => "ctrl+shift+e",
        }
    }
}

/// Parsed, canonical lowercase keybinding (e.g. `ctrl+shift+n`, `alt+g`, `ctrl+,`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KeyBinding {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
    /// Lowercase key identifier (e.g. `"n"`, `"tab"`, `"enter"`, `"left"`, `","`, `"\\"`).
    pub key: String,
}

fn normalize_key_token(raw: &str) -> Option<String> {
    let lower = raw.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }
    let normalized = match lower.as_str() {
        "control" | "ctrl" | "shift" | "alt" | "option" | "meta" | "super" | "cmd" | "command" => {
            return None;
        }
        "esc" | "escape" => "escape".to_string(),
        "return" | "enter" => "enter".to_string(),
        "tab" => "tab".to_string(),
        "space" | "spacebar" | " " => "space".to_string(),
        "arrowleft" | "left" => "left".to_string(),
        "arrowright" | "right" => "right".to_string(),
        "arrowup" | "up" => "up".to_string(),
        "arrowdown" | "down" => "down".to_string(),
        "backspace" => "backspace".to_string(),
        "delete" | "del" => "delete".to_string(),
        "home" => "home".to_string(),
        "end" => "end".to_string(),
        "pageup" => "pageup".to_string(),
        "pagedown" => "pagedown".to_string(),
        "comma" => ",".to_string(),
        "backslash" => "\\".to_string(),
        "plus" => "=".to_string(),
        "minus" => "-".to_string(),
        "|" => "\\".to_string(),
        "_" => "-".to_string(),
        "+" => "=".to_string(),
        other => other.to_string(),
    };
    Some(normalized)
}

fn key_from_dioxus(key: &Key, shift: bool) -> Option<String> {
    match key {
        Key::Control | Key::Shift | Key::Alt | Key::Meta | Key::Super | Key::Hyper => None,
        Key::Escape => Some("escape".to_string()),
        Key::Enter => Some("enter".to_string()),
        Key::Tab => Some("tab".to_string()),
        Key::ArrowLeft => Some("left".to_string()),
        Key::ArrowRight => Some("right".to_string()),
        Key::ArrowUp => Some("up".to_string()),
        Key::ArrowDown => Some("down".to_string()),
        Key::Backspace => Some("backspace".to_string()),
        Key::Delete => Some("delete".to_string()),
        Key::Home => Some("home".to_string()),
        Key::End => Some("end".to_string()),
        Key::PageUp => Some("pageup".to_string()),
        Key::PageDown => Some("pagedown".to_string()),
        Key::F1 => Some("f1".to_string()),
        Key::F2 => Some("f2".to_string()),
        Key::F3 => Some("f3".to_string()),
        Key::F4 => Some("f4".to_string()),
        Key::F5 => Some("f5".to_string()),
        Key::F6 => Some("f6".to_string()),
        Key::F7 => Some("f7".to_string()),
        Key::F8 => Some("f8".to_string()),
        Key::F9 => Some("f9".to_string()),
        Key::F10 => Some("f10".to_string()),
        Key::F11 => Some("f11".to_string()),
        Key::F12 => Some("f12".to_string()),
        Key::Character(ch) => {
            if ch == " " {
                return Some("space".to_string());
            }
            if shift {
                match ch.as_str() {
                    "|" => return Some("\\".to_string()),
                    "_" => return Some("-".to_string()),
                    "+" => return Some("=".to_string()),
                    _ => {}
                }
            }
            Some(ch.to_ascii_lowercase())
        }
        _ => None,
    }
}

impl KeyBinding {
    /// Parse any shortcut string (case-insensitive, spaces ignored) into canonical lowercase form.
    /// Supports literal `+` key such as `ctrl++` or `ctrl+shift++`.
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }

        let mut ctrl = false;
        let mut alt = false;
        let mut shift = false;
        let mut meta = false;
        let mut key: Option<String> = None;

        // Handle trailing `++` meaning literal `+` key (normalized to `=`).
        let (body, trailing_plus) = if let Some(prefix) = trimmed.strip_suffix("++") {
            (prefix, true)
        } else if trimmed == "+" {
            ("", true)
        } else {
            (trimmed, false)
        };

        for part in body.split('+') {
            let token = part.trim().to_ascii_lowercase();
            if token.is_empty() {
                continue;
            }
            match token.as_str() {
                "ctrl" | "control" => ctrl = true,
                "alt" | "option" => alt = true,
                "shift" => shift = true,
                "meta" | "super" | "cmd" | "command" => meta = true,
                other => {
                    key = normalize_key_token(other);
                }
            }
        }
        if trailing_plus {
            key = Some("=".to_string());
        }

        let key = key?;
        Some(Self {
            ctrl,
            alt,
            shift,
            meta,
            key,
        })
    }

    /// Build a binding directly from a pressed keyboard event (returns `None` for bare modifier presses).
    pub fn from_keyboard_event(e: &KeyboardEvent) -> Option<Self> {
        let mods = e.modifiers();
        let shift = mods.shift();
        let key = key_from_dioxus(&e.key(), shift)?;
        Some(Self {
            ctrl: mods.ctrl(),
            alt: mods.alt(),
            shift,
            meta: mods.meta(),
            key,
        })
    }

    /// Canonical lowercase representation, e.g. `"ctrl+shift+n"`.
    pub fn format_lower(&self) -> String {
        let mut parts: Vec<&str> = Vec::with_capacity(5);
        if self.ctrl {
            parts.push("ctrl");
        }
        if self.alt {
            parts.push("alt");
        }
        if self.shift {
            parts.push("shift");
        }
        if self.meta {
            parts.push("meta");
        }
        parts.push(&self.key);
        parts.join("+")
    }

    /// Match a `KeyboardEvent` against this normalized lowercase binding.
    pub fn matches(&self, e: &KeyboardEvent) -> bool {
        let mods = e.modifiers();
        let shift = mods.shift();
        // Allow `ctrl++` (which sets shift on US layouts) when bound to `ctrl+=`.
        if self.key == "="
            && self.ctrl
            && !self.alt
            && !self.meta
            && !self.shift
            && mods.ctrl()
            && !mods.alt()
            && !mods.meta()
        {
            if let Key::Character(ref ch) = e.key() {
                if ch == "=" || ch == "+" {
                    return true;
                }
            }
        }
        if self.ctrl != mods.ctrl()
            || self.alt != mods.alt()
            || self.shift != shift
            || self.meta != mods.meta()
        {
            return false;
        }
        key_from_dioxus(&e.key(), shift).is_some_and(|k| k == self.key)
    }
}

/// Persistent map of action IDs to normalized lowercase keybinding strings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeybindingsConfig {
    pub bindings: BTreeMap<String, String>,
}

impl Default for KeybindingsConfig {
    fn default() -> Self {
        let mut bindings = BTreeMap::new();
        for &action in ShortcutAction::ALL {
            bindings.insert(action.id().to_string(), action.default_shortcut().to_string());
        }
        Self { bindings }
    }
}

impl KeybindingsConfig {
    /// Load from JSON, falling back to lowercase defaults for any missing/invalid entries.
    pub fn from_json(raw: &str) -> Self {
        let mut cfg = Self::default();
        if let Ok(parsed) = serde_json::from_str::<Self>(raw) {
            for &action in ShortcutAction::ALL {
                if let Some(val) = parsed.bindings.get(action.id()) {
                    if let Some(kb) = KeyBinding::parse(val) {
                        cfg.bindings.insert(action.id().to_string(), kb.format_lower());
                    }
                }
            }
        }
        cfg
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{}".to_string())
    }

    /// Return the normalized lowercase keybinding string for `action`.
    pub fn get(&self, action: ShortcutAction) -> String {
        self.bindings
            .get(action.id())
            .and_then(|s| KeyBinding::parse(s).map(|kb| kb.format_lower()))
            .unwrap_or_else(|| action.default_shortcut().to_string())
    }

    pub fn binding(&self, action: ShortcutAction) -> Option<KeyBinding> {
        KeyBinding::parse(&self.get(action))
    }

    pub fn set(&mut self, action: ShortcutAction, raw: &str) -> bool {
        if let Some(kb) = KeyBinding::parse(raw) {
            self.bindings.insert(action.id().to_string(), kb.format_lower());
            true
        } else {
            false
        }
    }

    pub fn reset(&mut self, action: ShortcutAction) {
        self.bindings
            .insert(action.id().to_string(), action.default_shortcut().to_string());
    }

    pub fn is_default(&self, action: ShortcutAction) -> bool {
        self.get(action) == action.default_shortcut()
    }

    pub fn matches(&self, action: ShortcutAction, e: &KeyboardEvent) -> bool {
        self.binding(action).is_some_and(|kb| kb.matches(e))
    }

    /// Return the first action matching `e` (if any).
    pub fn match_event(&self, e: &KeyboardEvent) -> Option<ShortcutAction> {
        ShortcutAction::ALL
            .iter()
            .copied()
            .find(|&action| self.matches(action, e))
    }

    /// Return any other actions sharing the exact same normalized lowercase binding.
    pub fn conflicts_for(&self, action: ShortcutAction) -> Vec<ShortcutAction> {
        let cur = self.get(action);
        ShortcutAction::ALL
            .iter()
            .copied()
            .filter(|&other| other != action && self.get(other) == cur)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_shortcuts_to_lowercase() {
        let kb = KeyBinding::parse("Ctrl + Shift + N").expect("parse");
        assert_eq!(kb.format_lower(), "ctrl+shift+n");

        let kb2 = KeyBinding::parse("Alt + Left").expect("parse");
        assert_eq!(kb2.format_lower(), "alt+left");

        let kb3 = KeyBinding::parse("CTRL + ,").expect("parse");
        assert_eq!(kb3.format_lower(), "ctrl+,");

        let kb4 = KeyBinding::parse("Shift + Ctrl + |").expect("parse");
        assert_eq!(kb4.format_lower(), "ctrl+shift+\\");
    }

    #[test]
    fn legacy_json_lowercases_and_fills_defaults() {
        let cfg = KeybindingsConfig::from_json(r#"{"bindings":{"new_note":"Ctrl + Shift + M"}}"#);
        assert_eq!(cfg.get(ShortcutAction::NewNote), "ctrl+shift+m");
        assert_eq!(cfg.get(ShortcutAction::Save), "ctrl+s");
    }

    #[test]
    fn detects_conflicts_and_resets() {
        let mut cfg = KeybindingsConfig::default();
        assert!(cfg.conflicts_for(ShortcutAction::NewNote).is_empty());
        assert!(cfg.set(ShortcutAction::NewNote, "ctrl+s"));
        assert_eq!(cfg.conflicts_for(ShortcutAction::NewNote), vec![ShortcutAction::Save]);
        cfg.reset(ShortcutAction::NewNote);
        assert_eq!(cfg.get(ShortcutAction::NewNote), "ctrl+n");
        assert!(cfg.conflicts_for(ShortcutAction::NewNote).is_empty());
    }
}
