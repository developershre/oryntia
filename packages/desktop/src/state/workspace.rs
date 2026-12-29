#![allow(dead_code)]

use std::collections::HashSet;
use std::path::PathBuf;

use dioxus::prelude::*;
use orynthia_core::{
    AiProviderConfig, AssistantScope, ChatMessage, DocumentKind,
    VaultInfo, VaultNode,
};
use orynthia_storage::{
    BacklinkRecord, NoteSummary, OutgoingLinkRecord, RecentNoteRecord, TagCount, VaultDatabase, VaultEntry, VaultStats,
};

use crate::i18n::AppLanguage;
use crate::keybindings::KeybindingsConfig;
use super::persistence::open_app_settings_db;
use super::template_ops::TemplateMode;
use super::types::*;

/// Centralized UI, vault, and SQLite index state for the Orynthia desktop app.
#[derive(Clone, Copy)]
pub struct WorkspaceState {
    pub dark_mode: Signal<bool>,
    pub left_sidebar_open: Signal<bool>,
    pub left_sidebar_width: Signal<f64>,
    pub resizing_left_sidebar: Signal<bool>,
    pub right_sidebar_open: Signal<bool>,
    pub right_sidebar_width: Signal<f64>,
    pub resizing_right_sidebar: Signal<bool>,
    pub left_panel: Signal<LeftPanel>,
    pub right_panel: Signal<RightPanel>,
    pub active_page: Signal<ActivePage>,
    pub editor_mode: Signal<EditorMode>,
    pub editor_font_size: Signal<u32>,
    pub editor_line_width: Signal<u32>,
    pub search_limit: Signal<usize>,
    pub show_inline_hint: Signal<bool>,
    pub auto_reopen_vault: Signal<bool>,
    /// Vault captured while building the state, consumed once by
    /// [`Self::restore_session`] on the first render.
    pub pending_vault_restore: Signal<Option<PathBuf>>,
    pub hardware_acceleration: Signal<bool>,
    pub status_message: Signal<Option<String>>,
    pub about_open: Signal<bool>,
    pub show_welcome_page: Signal<bool>,
    pub settings_tx: Signal<Option<tokio::sync::mpsc::UnboundedSender<SettingsEvent>>>,

    // Vault & Document state
    pub app_db: Signal<Option<VaultDatabase>>,
    pub vault: Signal<Option<VaultInfo>>,
    pub known_vaults: Signal<Vec<VaultEntry>>,
    pub db: Signal<Option<VaultDatabase>>,
    pub vault_stats: Signal<VaultStats>,
    pub vault_tree: Signal<Vec<VaultNode>>,
    pub collapsed_folders: Signal<HashSet<PathBuf>>,
    pub active_note_path: Signal<Option<PathBuf>>,
    pub active_note_content: Signal<String>,
    pub active_doc_kind: Signal<DocumentKind>,
    pub active_doc_editable: Signal<bool>,
    pub is_dirty: Signal<bool>,
    pub search_query: Signal<String>,
    pub new_note_dialog_open: Signal<bool>,
    /// Template pre-selected in the New Note dialog (`None` = blank note).
    pub new_note_template: Signal<Option<PathBuf>>,
    pub new_canvas_dialog_open: Signal<bool>,
<<<<<<< HEAD
    pub template_picker_open: Signal<bool>,
    pub template_picker_mode: Signal<TemplatePickerMode>,
=======
    // Template picker (insert into the active note or seed a new note)
    pub template_picker_open: Signal<bool>,
    pub template_picker_mode: Signal<TemplateMode>,
    pub template_picker_query: Signal<String>,
>>>>>>> e7f7dabd68e02c1b62a28aa803f69b30f476d9f4

    // Indexed metadata for active document & vault
    pub backlinks: Signal<Vec<BacklinkRecord>>,
    pub outgoing_links: Signal<Vec<OutgoingLinkRecord>>,
    pub active_tags: Signal<Vec<String>>,
    pub all_tags: Signal<Vec<TagCount>>,
    pub selected_tag: Signal<Option<String>>,
    pub tag_notes: Signal<Vec<NoteSummary>>,
    pub recent_notes: Signal<Vec<RecentNoteRecord>>,

    // Tabs state
    pub open_tabs: Signal<Vec<TabItem>>,
    pub active_tab_index: Signal<usize>,

    // Block-level inline editing state
    pub editing_block_id: Signal<Option<usize>>,
    pub editing_block_range: Signal<(usize, usize)>,
    pub editing_block_draft: Signal<String>,

    // Command palette, in-note find, and bookmarks
    pub command_palette_open: Signal<bool>,
    pub find_in_note_open: Signal<bool>,
    pub find_in_note_query: Signal<String>,
    pub find_in_note_index: Signal<usize>,
    pub find_replace_open: Signal<bool>,
    pub find_replace_text: Signal<String>,
    pub find_match_case: Signal<bool>,
    pub find_focus_seq: Signal<u64>,
    pub note_undo_stack: Signal<Vec<Vec<u8>>>,
    pub note_redo_stack: Signal<Vec<Vec<u8>>>,
    pub vault_watcher_gen: Signal<u64>,
    pub secondary_note_path: Signal<Option<PathBuf>>,
    pub word_wrap: Signal<bool>,
    pub go_to_line_open: Signal<bool>,
    pub pending_goto_line: Signal<Option<usize>>,
    pub db_schema: Signal<orynthia_core::db_builder::DbSchemaDocument>,
    pub trigger_add_property: Signal<u64>,
    pub bookmarked_notes: Signal<HashSet<PathBuf>>,
    pub language: Signal<AppLanguage>,
    pub keybindings: Signal<KeybindingsConfig>,
    pub graph_split_open: Signal<bool>,
    pub nav_history: Signal<Vec<PathBuf>>,
    pub nav_index: Signal<Option<usize>>,
    pub pending_folder_rename: Signal<Option<PathBuf>>,
    pub pending_canvas_focus: Signal<Option<(PathBuf, String)>>,

    // Files & links + Core plugins settings
    pub new_note_folder: Signal<String>,
    pub attachment_folder: Signal<String>,
    pub confirm_delete: Signal<bool>,
    pub pending_delete: Signal<Option<PendingDelete>>,
    pub daily_notes_folder: Signal<String>,
    pub daily_notes_format: Signal<String>,
    pub templates_folder: Signal<String>,
    pub plugin_backlinks: Signal<bool>,
    pub plugin_canvas: Signal<bool>,
    pub plugin_command_palette: Signal<bool>,
    pub plugin_daily_notes: Signal<bool>,
    pub plugin_file_recovery: Signal<bool>,
    pub plugin_quick_switcher: Signal<bool>,
    pub plugin_templates: Signal<bool>,

    // AI Knowledge Assistant config & session state (fully user-defined providers)
    pub ai_providers: Signal<Vec<AiProviderConfig>>,
    pub ai_active_provider_id: Signal<Option<String>>,
    pub ai_max_chunks: Signal<usize>,
    pub assistant_messages: Signal<Vec<ChatMessage>>,
    pub assistant_scope: Signal<AssistantScope>,
    pub assistant_loading: Signal<bool>,
    pub assistant_error: Signal<Option<String>>,
    pub assistant_draft: Signal<String>,
    pub assistant_request_id: Signal<u64>,
    pub assistant_cancel: Signal<Option<std::sync::Arc<tokio::sync::Notify>>>,
}

impl WorkspaceState {
    pub fn new() -> Self {
        Self::new_with_vault(None)
    }

    pub fn new_with_vault(initial_vault: Option<PathBuf>) -> Self {
        let app_db = open_app_settings_db();
        let initial_dark = app_db
            .as_ref()
            .and_then(|d| d.get_setting("dark_mode").ok().flatten())
            .map(|v| v != "false")
            .unwrap_or(true);
        let initial_left_w = app_db
            .as_ref()
            .and_then(|d| d.get_setting("left_sidebar_width").ok().flatten())
            .and_then(|v| v.parse::<f64>().ok())
            .map(|w| w.clamp(MIN_LEFT_SIDEBAR_WIDTH, MAX_LEFT_SIDEBAR_WIDTH))
            .unwrap_or(DEFAULT_LEFT_SIDEBAR_WIDTH);
        let initial_right_w = app_db
            .as_ref()
            .and_then(|d| d.get_setting("right_sidebar_width").ok().flatten())
            .and_then(|v| v.parse::<f64>().ok())
            .map(|w| w.clamp(MIN_LEFT_SIDEBAR_WIDTH, MAX_LEFT_SIDEBAR_WIDTH))
            .unwrap_or(DEFAULT_RIGHT_SIDEBAR_WIDTH);
        let initial_font_size = app_db
            .as_ref()
            .and_then(|d| d.get_setting("editor_font_size").ok().flatten())
            .and_then(|v| v.parse::<u32>().ok())
            .map(|s| s.clamp(12, 22))
            .unwrap_or(16);
        let initial_line_width = app_db
            .as_ref()
            .and_then(|d| d.get_setting("editor_line_width").ok().flatten())
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(672);
        let initial_search_limit = app_db
            .as_ref()
            .and_then(|d| d.get_setting("search_limit").ok().flatten())
            .and_then(|v| v.parse::<usize>().ok())
            .map(|l| l.clamp(10, 250))
            .unwrap_or(50);
        let initial_inline_hint = app_db
            .as_ref()
            .and_then(|d| d.get_setting("show_inline_hint").ok().flatten())
            .map(|v| v != "false")
            .unwrap_or(true);
        let initial_auto_reopen = app_db
            .as_ref()
            .and_then(|d| d.get_setting("auto_reopen_vault").ok().flatten())
            .map(|v| v != "false")
            .unwrap_or(true);
        let initial_hw_accel = app_db
            .as_ref()
            .and_then(|d| d.get_setting("hardware_acceleration").ok().flatten())
            .map(|v| v != "false")
            .unwrap_or(true);
        let last_vault = if initial_auto_reopen {
            app_db
                .as_ref()
                .and_then(|d| d.get_setting("last_vault_path").ok().flatten())
                .map(PathBuf::from)
                .filter(|p| p.is_dir())
        } else {
            None
        };

        let read_str = |key: &str, default: &str| -> String {
            app_db
                .as_ref()
                .and_then(|d| d.get_setting(key).ok().flatten())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| default.to_string())
        };
        let read_bool = |key: &str, default: bool| -> bool {
            app_db
                .as_ref()
                .and_then(|d| d.get_setting(key).ok().flatten())
                .map(|v| v != "false")
                .unwrap_or(default)
        };

        let init_new_note_folder = read_str("new_note_folder", "");
        let init_attachment_folder = read_str("attachment_folder", "Attachments");
        let init_confirm_delete = read_bool("confirm_delete", false);
        let init_daily_folder = read_str("daily_notes_folder", "Daily");
        let init_daily_format = read_str("daily_notes_format", "YYYY-MM-DD");
        let init_templates_folder = read_str("templates_folder", "Templates");
        let init_plug_backlinks = read_bool("plugin_backlinks", true);
        let init_plug_canvas = read_bool("plugin_canvas", true);
        let init_plug_cmd = read_bool("plugin_command_palette", true);
        let init_plug_daily = read_bool("plugin_daily_notes", true);
        let init_plug_recovery = read_bool("plugin_file_recovery", true);
        let init_plug_switcher = read_bool("plugin_quick_switcher", true);
        let init_plug_templates = read_bool("plugin_templates", true);

        let init_ai_providers: Vec<AiProviderConfig> = app_db
            .as_ref()
            .and_then(|d| d.get_setting("ai_providers").ok().flatten())
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default();
        let init_ai_active_id: Option<String> = app_db
            .as_ref()
            .and_then(|d| d.get_setting("ai_active_provider_id").ok().flatten())
            .filter(|id| !id.is_empty() && init_ai_providers.iter().any(|p| p.id == *id))
            .or_else(|| init_ai_providers.first().map(|p| p.id.clone()));
        let init_ai_max_chunks = app_db
            .as_ref()
            .and_then(|d| d.get_setting("ai_max_chunks").ok().flatten())
            .and_then(|v| v.parse::<usize>().ok())
            .map(|n| n.clamp(2, 24))
            .unwrap_or(8);

        let initial_lang = app_db
            .as_ref()
            .and_then(|d| d.get_setting("language").ok().flatten())
            .map(|v| AppLanguage::from_code(&v))
            .unwrap_or_default();

        let initial_keybindings = app_db
            .as_ref()
            .and_then(|d| d.get_setting("keybindings").ok().flatten())
            .map(|raw| KeybindingsConfig::from_json(&raw))
            .unwrap_or_default();

        let initial_vaults = app_db
            .as_ref()
            .and_then(|d| d.list_vaults().ok())
            .unwrap_or_default();

        let has_last_vault = last_vault.as_ref().is_some_and(|p| p.exists());
        let onboarding_done = initial_vault.is_some()
            || (app_db
                .as_ref()
                .and_then(|d| d.get_setting("onboarding_completed").ok().flatten())
                .map(|v| v == "true")
                .unwrap_or(false)
                && has_last_vault);

        // Captured here, but only *executed* by `restore_session` on the first
        // render. `new()` re-runs on every render because it builds this
        // component's hooks, so it must stay free of side effects — otherwise
        // re-opening the vault (and clearing `active_note_path`) fires whenever
        // anything `App` reads changes: theme toggle, dialogs, sidebar resize.
        let pending_restore = initial_vault.or_else(|| last_vault.filter(|p| p.exists()));

        Self {
            dark_mode: use_signal(|| initial_dark),
            left_sidebar_open: use_signal(|| true),
            left_sidebar_width: use_signal(|| initial_left_w),
            resizing_left_sidebar: use_signal(|| false),
            right_sidebar_open: use_signal(|| false),
            right_sidebar_width: use_signal(|| initial_right_w),
            resizing_right_sidebar: use_signal(|| false),
            left_panel: use_signal(LeftPanel::default),
            right_panel: use_signal(RightPanel::default),
            active_page: use_signal(ActivePage::default),
            editor_mode: use_signal(EditorMode::default),
            editor_font_size: use_signal(|| initial_font_size),
            editor_line_width: use_signal(|| initial_line_width),
            search_limit: use_signal(|| initial_search_limit),
            show_inline_hint: use_signal(|| initial_inline_hint),
            auto_reopen_vault: use_signal(|| initial_auto_reopen),
            pending_vault_restore: use_signal(move || pending_restore),
            hardware_acceleration: use_signal(|| initial_hw_accel),
            status_message: use_signal(|| None),
            about_open: use_signal(|| false),
            show_welcome_page: use_signal(move || !onboarding_done),
            settings_tx: use_signal(|| None),
            app_db: use_signal(|| app_db),
            vault: use_signal(|| None),
            known_vaults: use_signal(|| initial_vaults),
            db: use_signal(|| None),
            vault_stats: use_signal(VaultStats::default),
            vault_tree: use_signal(Vec::new),
            collapsed_folders: use_signal(HashSet::new),
            active_note_path: use_signal(|| None),
            active_note_content: use_signal(String::new),
            active_doc_kind: use_signal(|| DocumentKind::Markdown),
            active_doc_editable: use_signal(|| true),
            is_dirty: use_signal(|| false),
            search_query: use_signal(String::new),
            new_note_dialog_open: use_signal(|| false),
            new_note_template: use_signal(|| None),
            new_canvas_dialog_open: use_signal(|| false),
            template_picker_open: use_signal(|| false),
<<<<<<< HEAD
            template_picker_mode: use_signal(|| TemplatePickerMode::InsertIntoActive),
=======
            template_picker_mode: use_signal(TemplateMode::default),
            template_picker_query: use_signal(String::new),
>>>>>>> e7f7dabd68e02c1b62a28aa803f69b30f476d9f4
            backlinks: use_signal(Vec::new),
            outgoing_links: use_signal(Vec::new),
            active_tags: use_signal(Vec::new),
            all_tags: use_signal(Vec::new),
            selected_tag: use_signal(|| None),
            tag_notes: use_signal(Vec::new),
            recent_notes: use_signal(Vec::new),
            open_tabs: use_signal(|| vec![TabItem::NewTab]),
            active_tab_index: use_signal(|| 0),
            editing_block_id: use_signal(|| None),
            editing_block_range: use_signal(|| (0, 0)),
            editing_block_draft: use_signal(String::new),
            command_palette_open: use_signal(|| false),
            find_in_note_open: use_signal(|| false),
            find_in_note_query: use_signal(String::new),
            find_in_note_index: use_signal(|| 0),
            find_replace_open: use_signal(|| false),
            find_replace_text: use_signal(String::new),
            find_match_case: use_signal(|| false),
            find_focus_seq: use_signal(|| 0),
            note_undo_stack: use_signal(Vec::new),
            note_redo_stack: use_signal(Vec::new),
            vault_watcher_gen: use_signal(|| 0),
            secondary_note_path: use_signal(|| None),
            word_wrap: use_signal(|| true),
            go_to_line_open: use_signal(|| false),
            pending_goto_line: use_signal(|| None),
            db_schema: use_signal(orynthia_core::db_builder::DbSchemaDocument::default),
            trigger_add_property: use_signal(|| 0),
            bookmarked_notes: use_signal(HashSet::new),
            language: use_signal(|| initial_lang),
            keybindings: use_signal(|| initial_keybindings),
            graph_split_open: use_signal(|| false),
            nav_history: use_signal(Vec::new),
            nav_index: use_signal(|| None),
            pending_folder_rename: use_signal(|| None),
            pending_canvas_focus: use_signal(|| None),
            new_note_folder: use_signal(|| init_new_note_folder),
            attachment_folder: use_signal(|| init_attachment_folder),
            confirm_delete: use_signal(|| init_confirm_delete),
            pending_delete: use_signal(|| None),
            daily_notes_folder: use_signal(|| init_daily_folder),
            daily_notes_format: use_signal(|| init_daily_format),
            templates_folder: use_signal(|| init_templates_folder),
            plugin_backlinks: use_signal(|| init_plug_backlinks),
            plugin_canvas: use_signal(|| init_plug_canvas),
            plugin_command_palette: use_signal(|| init_plug_cmd),
            plugin_daily_notes: use_signal(|| init_plug_daily),
            plugin_file_recovery: use_signal(|| init_plug_recovery),
            plugin_quick_switcher: use_signal(|| init_plug_switcher),
            plugin_templates: use_signal(|| init_plug_templates),
            ai_providers: use_signal(|| init_ai_providers),
            ai_active_provider_id: use_signal(|| init_ai_active_id),
            ai_max_chunks: use_signal(|| init_ai_max_chunks),
            assistant_messages: use_signal(Vec::new),
            assistant_scope: use_signal(AssistantScope::default),
            assistant_loading: use_signal(|| false),
            assistant_error: use_signal(|| None),
            assistant_draft: use_signal(String::new),
            assistant_request_id: use_signal(|| 0),
            assistant_cancel: use_signal(|| None),
        }
    }
}
