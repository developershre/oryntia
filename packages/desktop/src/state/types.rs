use std::path::PathBuf;

use orynthia_core::AiProviderConfig;

use crate::i18n::AppLanguage;
use crate::keybindings::KeybindingsConfig;

pub const MIN_LEFT_SIDEBAR_WIDTH: f64 = 240.0;
pub const MAX_LEFT_SIDEBAR_WIDTH: f64 = 420.0;
pub const DEFAULT_LEFT_SIDEBAR_WIDTH: f64 = 256.0;
pub const DEFAULT_RIGHT_SIDEBAR_WIDTH: f64 = 264.0;

/// Theme mode for the application.
/// - System: follows the operating system's theme preference
/// - Dark: forces dark theme
/// - Light: forces light theme
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeMode {
    #[default]
    System,
    Dark,
    Light,
}

impl ThemeMode {
    /// Returns the human-readable label for this theme mode.
    pub fn label(&self) -> &'static str {
        match self {
            ThemeMode::System => "System",
            ThemeMode::Dark => "Dark",
            ThemeMode::Light => "Light",
        }
    }

    /// Resolve whether dark mode should be active for this theme mode.
    pub fn resolve_dark(self) -> bool {
        match self {
            ThemeMode::System => detect_system_dark_mode(),
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
        }
    }
}

/// Detect the operating system's current dark/light preference.
pub fn detect_system_dark_mode() -> bool {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        if let Ok(out) = std::process::Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                "/v",
                "AppsUseLightTheme",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            if text.contains("0x0") {
                return true;
            }
            if text.contains("0x1") {
                return false;
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(gtk) = std::env::var("GTK_THEME") {
            let low = gtk.to_ascii_lowercase();
            if low.contains("light") {
                return false;
            }
            if low.contains("dark") {
                return true;
            }
        }
    }
    true
}

/// Events sent from the separate Settings window back to the main workspace window.
#[derive(Debug, Clone)]
pub enum SettingsEvent {
    ThemeMode(ThemeMode),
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
