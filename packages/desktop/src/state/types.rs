use std::path::PathBuf;

use orynthia_core::AiProviderConfig;

use crate::i18n::AppLanguage;
use crate::keybindings::KeybindingsConfig;

pub const MIN_LEFT_SIDEBAR_WIDTH: f64 = 180.0;
pub const MAX_LEFT_SIDEBAR_WIDTH: f64 = 420.0;
pub const DEFAULT_LEFT_SIDEBAR_WIDTH: f64 = 256.0;
pub const DEFAULT_RIGHT_SIDEBAR_WIDTH: f64 = 264.0;

/// Events sent from the separate Settings window back to the main workspace window.
#[derive(Debug, Clone)]
pub enum SettingsEvent {
    DarkMode(bool),
    Language(AppLanguage),
    LeftSidebar(bool),
    RightSidebar(bool),
    EditorMode(EditorMode),
    EditorFontSize(u32),
    EditorLineWidth(u32),
    SearchLimit(usize),
    ShowInlineHint(bool),
    AutoReopenVault(bool),
    HardwareAcceleration(bool),
    NewNoteFolder(String),
    AttachmentFolder(String),
    ConfirmDelete(bool),
    DailyNotesFolder(String),
    DailyNotesFormat(String),
    TemplatesFolder(String),
    SeedTemplates,
    PluginBacklinks(bool),
    PluginCanvas(bool),
    PluginCommandPalette(bool),
    PluginDailyNotes(bool),
    PluginFileRecovery(bool),
    PluginQuickSwitcher(bool),
    PluginTemplates(bool),
    AiProvidersUpdated(Vec<AiProviderConfig>),
    AiActiveProvider(Option<String>),
    AiMaxChunks(usize),
    KeybindingsUpdated(KeybindingsConfig),
    RebuildIndex,
    OptimizeDb,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingDelete {
    File(PathBuf),
    Folder(PathBuf),
}

/// Action mode for the Templates picker modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TemplatePickerMode {
    #[default]
    InsertIntoActive,
    CreateNewNote,
}

/// Active top-level page in Orynthia.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActivePage {
    #[default]
    Workspace,
    Graph,
    Canvas,
    Assistant,
    DbBuilder,
    Templates,
}

/// Editor presentation mode for the central workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditorMode {
    /// Block-level preview where clicking any block switches only that block to raw editing.
    #[default]
    Hybrid,
    /// Full raw document source editor.
    Source,
    /// Side-by-side Source and Preview.
    Split,
}

/// Left sidebar active panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LeftPanel {
    #[default]
    Explorer,
    Search,
    Tags,
}

/// Right sidebar active panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RightPanel {
    #[default]
    Backlinks,
    Outgoing,
    Properties,
    Outline,
    Assistant,
}

/// Represents a single tab in the Obsidian-style tab bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabItem {
    NewTab,
    Assistant,
    DbBuilder,
    Document { title: String, rel_path: PathBuf },
}

impl TabItem {
    pub fn label(&self) -> &str {
        match self {
            Self::NewTab => "New tab",
            Self::Assistant => "AI Assistant",
            Self::DbBuilder => "Database Builder",
            Self::Document { title, .. } => title,
        }
    }
}
