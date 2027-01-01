#![allow(dead_code)]

use std::path::PathBuf;

use dioxus::prelude::*;
use orynthia_storage::{
    VaultAppConfig, VaultAppearanceConfig, VaultDatabase,
    VaultWorkspaceData,
};

use crate::i18n::AppLanguage;
use crate::keybindings::KeybindingsConfig;
use super::types::*;
use super::workspace::WorkspaceState;

impl WorkspaceState {
    pub fn restore_session(&mut self) {
        let pending: Option<PathBuf> = (*self.pending_vault_restore.peek()).clone();
        let Some(dir) = pending else {
            return;
        };
        self.pending_vault_restore.set(None);
        let _ = std::fs::create_dir_all(&dir);
        self.open_vault_path(dir);
    }

    /// Change the app interface language and persist it.
    pub fn set_language(&mut self, lang: AppLanguage) {
        self.language.set(lang);
        self.save_app_setting("language", lang.code());
    }

    /// Update custom keybindings live and persist them to `app.json` immediately.
    pub fn set_keybindings(&mut self, cfg: KeybindingsConfig) {
        let json = cfg.to_json();
        self.keybindings.set(cfg);
        self.save_app_setting("keybindings", &json);
    }

    /// Mark first-run onboarding as completed so future launches open directly into the workspace.
    pub fn complete_onboarding(&mut self) {
        self.show_welcome_page.set(false);
        self.save_app_setting("onboarding_completed", "true");
    }

    /// Return the app's own self-contained vault folder (`data/vault` in dev, `%LOCALAPPDATA%\Orynthia\vault` when installed).
    pub fn default_workspace_dir() -> PathBuf {
        if cfg!(debug_assertions) {
            return PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join("..")
                .join("data")
                .join("vault");
        }
        installed_app_data_dir().join("vault")
    }

    /// Ensure a vault is currently open; if not, prompt the user to open or create one instead of creating a temporary vault.
    pub fn ensure_workspace(&mut self) -> bool {
        if (self.vault)().is_some() {
            return true;
        }
        self.notify("Please open or create a vault first");
        self.show_welcome_page.set(true);
        false
    }

    /// Persist a global app setting in `app.sqlite`.
    pub fn save_app_setting(&self, key: &str, value: &str) {
        if let Some(db) = (self.app_db)() {
            let _ = db.set_setting(key, value);
        }
    }

    /// Set and persist the theme mode.
    pub fn set_theme_mode(&mut self, mode: ThemeMode) {
        self.theme_mode.set(mode);
        self.dark_mode.set(mode.resolve_dark());
        let label = match mode {
            ThemeMode::System => "system",
            ThemeMode::Dark => "dark",
            ThemeMode::Light => "light",
        };
        self.save_app_setting("theme_mode", label);
        self.save_vault_configs();
    }

    pub fn notify(&mut self, msg: impl Into<String>) {
        self.status_message.set(Some(msg.into()));
    }

    /// Persist current vault's layout, tabs, active file, and bookmarks to `.orynthia/workspace.json`.
    pub fn save_vault_workspace(&self) {
        let Some(database) = (self.db)() else {
            return;
        };
        let open_tabs: Vec<String> = (self.open_tabs)()
            .into_iter()
            .filter_map(|t| match t {
                TabItem::Document { rel_path, .. } => {
                    Some(rel_path.to_string_lossy().replace('\\', "/"))
                }
                TabItem::NewTab | TabItem::Assistant | TabItem::DbBuilder => None,
            })
            .collect();
        let active_file = (self.active_note_path)()
            .map(|p| p.to_string_lossy().replace('\\', "/"));
        let bookmarks: Vec<String> = self
            .bookmarked_notes
            .read()
            .iter()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .collect();
        let ws = VaultWorkspaceData {
            left_open: (self.left_sidebar_open)(),
            left_width: (self.left_sidebar_width)(),
            right_open: (self.right_sidebar_open)(),
            right_width: (self.right_sidebar_width)(),
            open_tabs,
            active_tab_index: (self.active_tab_index)(),
            active_file,
            last_open_files: Vec::new(),
            bookmarks,
        };
        let _ = database.save_workspace_data(ws);
    }

    /// Persist current vault's editor & appearance config to `.oryntia/app.json` and `.oryntia/appearance.json`.
    pub fn save_vault_configs(&self) {
        let Some(database) = (self.db)() else {
            return;
        };
        let _ = database.save_app_config(VaultAppConfig {
            default_view_mode: match (self.editor_mode)() {
                EditorMode::Source => "Source".to_string(),
                EditorMode::Split => "Split".to_string(),
                EditorMode::Hybrid => "Hybrid".to_string(),
            },
            editor_font_size: (self.editor_font_size)(),
            editor_line_width: (self.editor_line_width)(),
            show_inline_hint: (self.show_inline_hint)(),
            search_limit: (self.search_limit)(),
        });
        let _ = database.save_appearance_config(VaultAppearanceConfig {
                    theme: match (self.theme_mode)() {
                        ThemeMode::System => "system".to_string(),
                        ThemeMode::Dark => "dark".to_string(),
                        ThemeMode::Light => "light".to_string(),
            },
            show_ribbon: false,
        });
    }

}

fn installed_app_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local_app_data).join("Orynthia");
    }
    #[cfg(not(target_os = "windows"))]
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(xdg).join("orynthia");
    } else if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".local").join("share").join("orynthia");
    }
    PathBuf::from("data")
}

/// Single reusable WebView2 data directory (`%LOCALAPPDATA%\Orynthia\WebView2`) so launches and secondary windows don't create extra folders in LocalAppData.
pub fn webview_data_dir() -> PathBuf {
    let dir = installed_app_data_dir().join("WebView2");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn open_app_settings_db() -> Option<VaultDatabase> {
    if cfg!(debug_assertions) {
        let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..");
        let orynthia_dir = repo_root.join(".oryntia");
        let _ = std::fs::create_dir_all(&orynthia_dir);
        let target_db = orynthia_dir.join("orynthia_app.json");
        if !target_db.exists() {
            let legacy_db = repo_root.join("data").join("orynthia_app.json");
            if legacy_db.is_file() {
                let _ = std::fs::copy(&legacy_db, &target_db);
            }
        }
        return VaultDatabase::open_at(&target_db).ok();
    }
    let dir = installed_app_data_dir().join(".oryntia");
    let _ = std::fs::create_dir_all(&dir);
    let target_db = dir.join("orynthia_app.json");
    if !target_db.exists() {
        let legacy_db = installed_app_data_dir().join("orynthia_app.json");
        if legacy_db.is_file() {
            let _ = std::fs::copy(&legacy_db, &target_db);
        } else if let Ok(exe) = std::env::current_exe() {
            if let Some(exe_dir) = exe.parent() {
                let bundled_db = exe_dir.join("data").join("orynthia_app.json");
                if bundled_db.is_file() {
                    let _ = std::fs::copy(&bundled_db, &target_db);
                }
            }
        }
    }
    VaultDatabase::open_at(&target_db).ok()
}

pub(super) fn current_utc_ymd() -> (i32, u32, u32) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let z = secs.div_euclid(86_400) + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u32;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
    (year, m, d)
}

pub(super) fn current_utc_hm() -> (u32, u32) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let day_secs = secs % 86_400;
    let h = (day_secs / 3_600) as u32;
    let m = ((day_secs % 3_600) / 60) as u32;
    (h, m)
}