#![allow(dead_code)]

use std::collections::HashSet;
use std::path::PathBuf;

use dioxus::prelude::*;
use orynthia_core::{
    DocumentKind, VaultManager, VaultNode,
};
use orynthia_storage::{
    SearchHit, VaultDatabase, VaultStats,
};

use super::types::*;
use super::workspace::WorkspaceState;

impl WorkspaceState {
    pub fn open_vault_dialog(&mut self) {
        if let Some(folder) = rfd::FileDialog::new()
            .set_title("Open Orynthia Vault")
            .pick_folder()
        {
            self.open_vault_path(folder);
        }
    }

    /// Open a vault at the given path, initialize `.orynthia/database.sqlite`, and index its documents.
    pub fn open_vault_path(&mut self, path: PathBuf) {
        match VaultManager::open_vault(&path) {
            Ok(info) => {
                let name = info.name.clone();
                let root = info.root_path.clone();
                self.vault.set(Some(info));
                self.active_note_path.set(None);
                self.active_note_content.set(String::new());
                // Tabs belong to the vault they were opened from. Dropping them
                // here stops the strip from pointing at documents that are no
                // longer the active file after a vault switch.
                self.open_tabs.set(vec![TabItem::NewTab]);
                self.active_tab_index.set(0);
                self.active_doc_kind.set(DocumentKind::Markdown);
                self.active_doc_editable.set(true);
                self.editing_block_id.set(None);
                self.is_dirty.set(false);
                self.backlinks.set(Vec::new());
                self.outgoing_links.set(Vec::new());
                self.active_tags.set(Vec::new());
                self.recent_notes.set(Vec::new());
                self.left_sidebar_open.set(true);
                self.right_sidebar_open.set(false);
                self.left_panel.set(LeftPanel::Explorer);
                self.active_page.set(ActivePage::Workspace);

                self.save_app_setting("last_vault_path", &root.to_string_lossy());
                if let Some(app_db) = (self.app_db)() {
                    let _ = app_db.record_vault_open(&name, &root);
                    if let Ok(list) = app_db.list_vaults() {
                        self.known_vaults.set(list);
                    }
                }
                match VaultDatabase::open(&root) {
                    Ok(database) => {
                        let cached = database.cached_tree();
                        if !cached.is_empty() {
                            self.vault_tree.set(cached);
                        } else {
                            self.refresh_tree();
                        }
                        self.collapse_all_folders();

                        let tags = database.all_tags().unwrap_or_default();
                        let recent = database.recent_notes(5).unwrap_or_default();
                        let stats = database.stats().unwrap_or_default();
                        let app_cfg = database.app_config();
                        let app_theme = database.appearance_config();
                        let ws_data = database.workspace_data();

                        self.editor_font_size.set(app_cfg.editor_font_size);
                        self.editor_line_width.set(app_cfg.editor_line_width);
                        self.show_inline_hint.set(app_cfg.show_inline_hint);
                        self.search_limit.set(app_cfg.search_limit);
                        self.editor_mode.set(match app_cfg.default_view_mode.as_str() {
                            "Source" => EditorMode::Source,
                            "Split" => EditorMode::Split,
                            _ => EditorMode::Hybrid,
                        });
                        let vault_theme = match app_theme.theme.to_ascii_lowercase().as_str() {
                            "dark" => ThemeMode::Dark,
                            "light" => ThemeMode::Light,
                            _ => ThemeMode::System,
                        };
                        self.theme_mode.set(vault_theme);
                        self.dark_mode.set(vault_theme.resolve_dark());

                        self.left_sidebar_open.set(ws_data.left_open);
                        self.left_sidebar_width.set(ws_data.left_width.clamp(MIN_LEFT_SIDEBAR_WIDTH, MAX_LEFT_SIDEBAR_WIDTH));
                        self.right_sidebar_open.set(false);
                        self.right_sidebar_width.set(ws_data.right_width.clamp(MIN_LEFT_SIDEBAR_WIDTH, MAX_LEFT_SIDEBAR_WIDTH));
                        self.bookmarked_notes.set(
                            ws_data.bookmarks.iter().map(PathBuf::from).collect(),
                        );

                        self.all_tags.set(tags);
                        self.recent_notes.set(recent);
                        self.vault_stats.set(stats);
                        self.db.set(Some(database.clone()));
                        self.start_vault_watcher(root.clone());

                        if database.needs_rebuild() {
                            let db_bg = database.clone();
                            let root_bg = root.clone();
                            let mut st_bg = *self;
                            spawn(async move {
                                let res = tokio::task::spawn_blocking(move || db_bg.rebuild_index(&root_bg)).await;
                                if let Ok(Ok(_)) = res {
                                    if let Some(cur_db) = (st_bg.db)() {
                                        if let Ok(new_stats) = cur_db.stats() {
                                            st_bg.vault_stats.set(new_stats);
                                        }
                                        if let Ok(new_tags) = cur_db.all_tags() {
                                            st_bg.all_tags.set(new_tags);
                                        }
                                    }
                                    crate::run_gc_and_trim();
                                }
                            });
                        }

                        // Restore vault tabs & active note from .oryntia/workspace.json
                        let mut restored_tabs: Vec<TabItem> = ws_data
                            .open_tabs
                            .iter()
                            .filter_map(|rel| {
                                let p = PathBuf::from(rel);
                                if root.join(&p).is_file() {
                                    let title = p
                                        .file_stem()
                                        .or_else(|| p.file_name())
                                        .and_then(|s| s.to_str())
                                        .unwrap_or("Untitled")
                                        .to_string();
                                    Some(TabItem::Document { title, rel_path: p })
                                } else {
                                    None
                                }
                            })
                            .collect();
                        if restored_tabs.is_empty() {
                            restored_tabs.push(TabItem::NewTab);
                        }
                        self.open_tabs.set(restored_tabs);
                        if let Some(active_rel) = ws_data.active_file {
                            let active_p = PathBuf::from(active_rel);
                            if root.join(&active_p).is_file() {
                                self.open_note(active_p);
                            }
                        }
                        self.notify(format!("Opened vault: {name}"));
                        crate::run_gc_and_trim();
                    }
                    Err(err) => {
                        self.loading_message.set(None);
                        self.refresh_tree();
                        self.db.set(None);
                        self.vault_stats.set(VaultStats::default());
                        self.notify(format!("Opened vault: {name} (Index error: {err})"));
                    }
                }
            }
            Err(err) => {
                self.notify(format!("Failed to open vault: {err}"));
            }
        }
    }

    /// Remove a folder from the added/known vaults dropdown without deleting files on disk.
    pub fn remove_known_vault(&mut self, root_path: PathBuf) {
        if let Some(app_db) = (self.app_db)() {
            let _ = app_db.remove_vault(&root_path);
            if let Ok(list) = app_db.list_vaults() {
                self.known_vaults.set(list);
            }
        }
    }

    /// Rescan the currently opened vault's folder and document tree.
    pub fn refresh_tree(&mut self) {
        if let Some(info) = (self.vault)() {
            match VaultManager::scan_tree(&info.root_path) {
                Ok(tree) => self.vault_tree.set(tree),
                Err(err) => self.notify(format!("Scan error: {err}")),
            }
        }
    }

    /// Start a live recursive filesystem watcher for `root`, replacing any previous watcher.
    fn start_vault_watcher(&mut self, root: PathBuf) {
        let next_gen = (self.vault_watcher_gen)().wrapping_add(1);
        self.vault_watcher_gen.set(next_gen);

        let Ok((watcher, std_rx)) = orynthia_core::watcher::VaultWatcher::start(&root) else {
            return;
        };
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Vec<PathBuf>>();
        let gen_sig = self.vault_watcher_gen;
        std::thread::spawn(move || {
            let _watcher = watcher;
            while let Ok(ev) = std_rx.recv() {
                if tx.send(ev.paths).is_err() {
                    break;
                }
            }
        });

        let mut st = *self;
        spawn(async move {
            while let Some(mut batch) = rx.recv().await {
                if gen_sig() != next_gen {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(350)).await;
                while let Ok(more) = rx.try_recv() {
                    batch.extend(more);
                }
                if gen_sig() != next_gen {
                    break;
                }
                let Some(info) = (st.vault)() else {
                    break;
                };
                if info.root_path != root {
                    break;
                }
                st.refresh_tree();
                if let Some(database) = (st.db)() {
                    let _ = database.rebuild_index(&root);
                    if let Ok(stats) = database.stats() {
                        st.vault_stats.set(stats);
                    }
                    if let Ok(tags) = database.all_tags() {
                        st.all_tags.set(tags);
                    }
                    crate::trim_process_memory();
                }
                if !(st.is_dirty)() {
                    if let Some(active_rel) = (st.active_note_path)() {
                        let norm_active = active_rel.to_string_lossy().replace('\\', "/");
                        let touched = batch.iter().any(|p| {
                            p.to_string_lossy().replace('\\', "/") == norm_active
                        });
                        if touched {
                            if let Ok(doc) = VaultManager::read_document(&root, &active_rel) {
                                if doc.text != (st.active_note_content)() {
                                    st.active_note_content.set(doc.text);
                                    st.refresh_active_metadata();
                                }
                            }
                        }
                    }
                }
            }
        });
    }

    pub fn is_folder_collapsed(&self, rel_path: &PathBuf) -> bool {
        self.collapsed_folders.read().contains(rel_path)
    }

    pub fn toggle_folder_collapsed(&mut self, rel_path: PathBuf) {
        let mut set = self.collapsed_folders.write();
        if !set.remove(&rel_path) {
            set.insert(rel_path);
        }
    }

    pub fn collapse_all_folders(&mut self) {
        fn collect_folders(nodes: &[VaultNode], out: &mut HashSet<PathBuf>) {
            for n in nodes {
                if let VaultNode::Folder {
                    relative_path,
                    children,
                    ..
                } = n
                {
                    out.insert(relative_path.clone());
                    collect_folders(children, out);
                }
            }
        }
        let tree = (self.vault_tree)();
        let mut next = HashSet::new();
        collect_folders(&tree, &mut next);
        self.collapsed_folders.set(next);
    }

    pub fn expand_all_folders(&mut self) {
        self.collapsed_folders.write().clear();
    }

    /// Refresh backlinks, outgoing links, and tags for the active document from SQLite.
    pub fn refresh_active_metadata(&mut self) {
        let Some(database) = (self.db)() else {
            return;
        };
        if let Ok(tags) = database.all_tags() {
            self.all_tags.set(tags);
        }
        if let Ok(recent) = database.recent_notes(5) {
            self.recent_notes.set(recent);
        }
        if let Ok(stats) = database.stats() {
            self.vault_stats.set(stats);
        }
        if let Some(tag) = (self.selected_tag)() {
            self.tag_notes
                .set(database.notes_with_tag(&tag).unwrap_or_default());
        }
        if let Some(rel_path) = (self.active_note_path)() {
            self.backlinks
                .set(database.backlinks_for(&rel_path).unwrap_or_default());
            self.outgoing_links
                .set(database.outgoing_links_for(&rel_path).unwrap_or_default());
            self.active_tags
                .set(database.tags_for(&rel_path).unwrap_or_default());
        } else {
            self.backlinks.set(Vec::new());
            self.outgoing_links.set(Vec::new());
            self.active_tags.set(Vec::new());
        }
    }

    /// Remove a document from the recent notes list.
    pub fn remove_recent_note(&mut self, rel_path: &std::path::Path) {
        if let Some(database) = (self.db)() {
            let _ = database.remove_recent_note(rel_path);
            if let Ok(recent) = database.recent_notes(5) {
                self.recent_notes.set(recent);
            }
        }
    }

    /// Select or clear a tag filter in the Tags panel.
    pub fn select_tag(&mut self, tag: Option<String>) {
        match (&tag, (self.db)()) {
            (Some(t), Some(database)) => {
                self.tag_notes
                    .set(database.notes_with_tag(t).unwrap_or_default());
            }
            _ => {
                self.tag_notes.set(Vec::new());
            }
        }
        self.selected_tag.set(tag);
    }

    /// Manually rebuild the SQLite index from files on disk.
    pub fn rebuild_database_index(&mut self) {
        let (Some(info), Some(database)) = ((self.vault)(), (self.db)()) else {
            self.notify("Open a vault first");
            return;
        };
        match database.rebuild_index(&info.root_path) {
            Ok(count) => {
                self.refresh_tree();
                self.refresh_active_metadata();
                self.notify(format!("Rebuilt SQLite index ({count} documents)"));
            }
            Err(err) => {
                self.notify(format!("Rebuild failed: {err}"));
            }
        }
    }

    /// Optimize and compact both the app SQLite DB and active vault SQLite DB.
    pub fn optimize_databases(&mut self) {
        if let Some(app) = (self.app_db)() {
            let _ = app.optimize();
        }
        if let Some(vault_db) = (self.db)() {
            let _ = vault_db.optimize();
        }
        self.notify("SQLite databases optimized & compacted");
    }

    /// Query SQLite FTS5 for full-text search hits across the entire vault.
    pub fn search_vault(&self, query: &str) -> Vec<SearchHit> {
        if query.trim().is_empty() {
            return Vec::new();
        }
        let Some(database) = (self.db)() else {
            return Vec::new();
        };
        database
            .search(query, (self.search_limit)())
            .unwrap_or_default()
    }

    /// Re-align the tab strip with the document that is actually open.
    ///
    /// Enforces the invariants that keep the workspace focused on the current
    /// file instead of dropping back to the empty "New tab" screen:
    ///
    /// 1. there is at most one `TabItem::NewTab`, and only ever as the selected tab;
    /// 2. `active_tab_index` is always inside the strip;
    /// 3. the selected tab is the one holding `active_note_path`.
    pub(super) fn normalize_tabs(&mut self) {
        let tabs = (self.open_tabs)();
        if tabs.is_empty() {
            self.open_tabs.set(vec![TabItem::NewTab]);
            self.active_tab_index.set(0);
            return;
        }

        let original_len = tabs.len();
        let old_active = (self.active_tab_index)().min(original_len - 1);

        let mut kept: Vec<TabItem> = Vec::with_capacity(original_len);
        let mut new_active = 0usize;
        let mut pruned = false;
        for (i, tab) in tabs.into_iter().enumerate() {
            if matches!(tab, TabItem::NewTab) && i != old_active {
                pruned = true;
                continue;
            }
            if i == old_active {
                new_active = kept.len();
            }
            kept.push(tab);
        }

        // Pin the selection back onto the active page/file that is really open.
        if (self.active_page)() == ActivePage::Assistant {
            if !matches!(kept.get(new_active), Some(TabItem::Assistant)) {
                if let Some(idx) = kept.iter().position(|t| matches!(t, TabItem::Assistant)) {
                    new_active = idx;
                }
            }
        } else if let Some(active_path) = (self.active_note_path)() {
            let selected_is_active = matches!(
                kept.get(new_active),
                Some(TabItem::Document { rel_path, .. }) if *rel_path == active_path
            );
            if !selected_is_active {
                if let Some(idx) = kept.iter().position(
                    |t| matches!(t, TabItem::Document { rel_path, .. } if *rel_path == active_path),
                ) {
                    new_active = idx;
                }
            }
        }

        if pruned {
            self.open_tabs.set(kept);
        }
        if new_active != (self.active_tab_index)() {
            self.active_tab_index.set(new_active);
        }
    }

}