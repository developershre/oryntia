#![allow(dead_code)]

use std::path::PathBuf;

use dioxus::prelude::*;
use orynthia_core::{
    rename_markdown_title, replace_block_raw, DocumentKind, VaultManager, VaultNode,
};

use super::persistence::{current_utc_hm, current_utc_ymd};
use super::types::*;
use super::workspace::WorkspaceState;

fn prepare_block_edit_range(start: usize, end: usize, raw: String) -> (usize, String) {
    if end.checked_sub(start) != Some(raw.len()) {
        return (end, raw);
    }

    let editable_raw = raw.trim_end_matches(['\r', '\n']);
    let trailing_line_ending_len = raw.len() - editable_raw.len();
    (end - trailing_line_ending_len, editable_raw.to_string())
}

impl WorkspaceState {
    fn sync_renamed_markdown_title(
        &mut self,
        root: &std::path::Path,
        old_rel: &std::path::Path,
        new_rel: &std::path::Path,
    ) {
        if DocumentKind::from_path(old_rel) != Some(DocumentKind::Markdown) {
            return;
        }

        let Some(old_title) = old_rel.file_stem().and_then(|s| s.to_str()) else {
            return;
        };
        let Some(new_title) = new_rel.file_stem().and_then(|s| s.to_str()) else {
            return;
        };
        let is_active = (self.active_note_path)().as_deref() == Some(old_rel);
        let content = if is_active {
            (self.active_note_content)()
        } else {
            match VaultManager::read_note(root, new_rel) {
                Ok(content) => content,
                Err(err) => {
                    self.notify(format!(
                        "Could not read renamed note to update its title: {err}"
                    ));
                    return;
                }
            }

        };
        let updated = rename_markdown_title(&content, old_title, new_title);
        if updated == content {
            return;
        }

        if is_active {
            self.active_note_content.set(updated.clone());
            self.is_dirty.set(true);
        }
        match VaultManager::save_note(root, new_rel, &updated) {
            Ok(()) => {
                if is_active {
                    self.is_dirty.set(false);
                }
            }
            Err(err) => self.notify(format!(
                "Could not update the note title after rename: {err}"
            )),
        }
    }

    pub fn show_in_system_explorer(&self, rel_path: &std::path::Path) {
        let Some(info) = (self.vault)() else {
            return;
        };
        let full = info.root_path.join(rel_path);
        #[cfg(target_os = "windows")]
        {
            let full_str = full.to_string_lossy().replace('/', "\\");
            if full.is_dir() {
                let _ = std::process::Command::new("explorer").arg(&full_str).spawn();
            } else {
                let _ = std::process::Command::new("explorer")
                    .args(["/select,", &full_str])
                    .spawn();
            }
        }
        #[cfg(target_os = "macos")]
        {
            let full_str = full.display().to_string();
            let _ = std::process::Command::new("open")
                .args(["-R", &full_str])
                .spawn();
        }
        #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
        {
            let dir = if full.is_dir() { full } else { full.parent().map(|p| p.to_path_buf()).unwrap_or(full) };
            let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
        }
    }

    /// Open a file using the OS default application.
    pub fn open_in_default_app(&self, rel_path: &std::path::Path) {
        let Some(info) = (self.vault)() else {
            return;
        };
        let full = info.root_path.join(rel_path);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let full_str = full.to_string_lossy().replace('/', "\\");
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "", &full_str])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();
        }
        #[cfg(target_os = "macos")]
        {
            let full_str = full.display().to_string();
            let _ = std::process::Command::new("open").arg(&full_str).spawn();
        }
        #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
        {
            let _ = std::process::Command::new("xdg-open").arg(&full).spawn();
        }
    }

    /// Open any supported document (Markdown, YAML, TXT, PDF) in the active tab or reuse existing tab.
    pub fn open_note(&mut self, rel_path: PathBuf) {
        self.open_note_with_history(rel_path, true);
    }

    pub(super) fn open_note_with_history(&mut self, rel_path: PathBuf, record_history: bool) {
        // Never point a tab at a file we cannot actually show: otherwise the
        // strip highlights a document while the workspace falls back to the
        // empty "New tab" screen.
        let Some(info) = (self.vault)() else {
            return;
        };
        if !info.root_path.join(&rel_path).is_file() {
            self.notify(format!("File not found: {}", rel_path.display()));
            return;
        }

        if record_history {
            self.push_nav_history(&rel_path);
        }

        let mut tabs = (self.open_tabs)();
        if let Some(existing_idx) = tabs
            .iter()
            .position(|t| matches!(t, TabItem::Document { rel_path: p, .. } if p == &rel_path))
        {
            self.active_tab_index.set(existing_idx);
            self.open_note_in_current_tab(rel_path);
            self.normalize_tabs();
            return;
        }

        let title = rel_path
            .file_stem()
            .or_else(|| rel_path.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled")
            .to_string();

        let idx = (self.active_tab_index)().min(tabs.len().saturating_sub(1));
        if tabs.is_empty() {
            tabs.push(TabItem::Document {
                title,
                rel_path: rel_path.clone(),
            });
            self.active_tab_index.set(0);
        } else {
            tabs[idx] = TabItem::Document {
                title,
                rel_path: rel_path.clone(),
            };
        }
        self.open_tabs.set(tabs);
        self.open_note_in_current_tab(rel_path);
        self.normalize_tabs();
    }

    pub(super) fn open_note_in_current_tab(&mut self, rel_path: PathBuf) {
        let Some(info) = (self.vault)() else {
            return;
        };
        if (self.is_dirty)() {
            self.save_active_note();
        }
        if let Some(kind) = DocumentKind::from_path(&rel_path).filter(|k| k.is_binary()) {
            let label = rel_path.display().to_string();
            if let Some(database) = (self.db)() {
                let _ = database.record_recent_note(&rel_path);
            }
            self.active_note_path.set(Some(rel_path));
            self.active_note_content.set(String::new());
            self.active_note_content.write().shrink_to(0);
            self.active_doc_kind.set(kind);
            self.active_doc_editable.set(false);
            self.editing_block_id.set(None);
            {
                let mut u = self.note_undo_stack.write();
                u.clear();
                u.shrink_to_fit();
            }
            {
                let mut r = self.note_redo_stack.write();
                r.clear();
                r.shrink_to_fit();
            }
            self.is_dirty.set(false);
            self.active_page.set(ActivePage::Workspace);
            self.refresh_active_metadata();
            crate::trim_process_memory();
            self.notify(format!("Opened {label}"));
            return;
        }
        match VaultManager::read_document(&info.root_path, &rel_path) {
            Ok(doc) => {
                let label = rel_path.display().to_string();
                if let Some(database) = (self.db)() {
                    let _ = database.record_recent_note(&rel_path);
                }
                self.active_note_path.set(Some(rel_path));
                self.active_note_content.set(doc.text);
                self.active_doc_kind.set(doc.kind);
                self.active_doc_editable.set(doc.editable);
                self.editing_block_id.set(None);
                {
                    let mut u = self.note_undo_stack.write();
                    u.clear();
                    u.shrink_to_fit();
                }
                {
                    let mut r = self.note_redo_stack.write();
                    r.clear();
                    r.shrink_to_fit();
                }
                self.is_dirty.set(false);
                if doc.kind == DocumentKind::Canvas {
                    self.active_page.set(ActivePage::Canvas);
                } else {
                    self.active_page.set(ActivePage::Workspace);
                }
                self.refresh_active_metadata();
                self.notify(format!("Opened {label}"));
            }
            Err(err) => {
                self.notify(format!("Failed to read document: {err}"));
            }
        }
    }

    /// Enter raw editing mode for a single block in the document.
    pub fn start_editing_block(&mut self, block_id: usize, start: usize, end: usize, raw: String) {
        if !(self.active_doc_editable)() {
            self.notify("PDF preview is read-only");
            return;
        }
        if (self.editing_block_id)().is_some() {
            self.commit_block_edit();
        }
        let (end, raw) = prepare_block_edit_range(start, end, raw);
        self.editing_block_id.set(Some(block_id));
        self.editing_block_range.set((start, end));
        self.editing_block_draft.set(raw);
    }

    /// Splice the edited block back into the document and return to preview mode.
    pub fn commit_block_edit(&mut self) {
        if (self.editing_block_id)().is_none() {
            return;
        }
        let (start, end) = (self.editing_block_range)();
        let draft = (self.editing_block_draft)();
        let current = (self.active_note_content)();
        let updated = replace_block_raw(&current, start, end, &draft);
        if updated != current {
            self.active_note_content.set(updated);
            self.is_dirty.set(true);
        }
        self.editing_block_id.set(None);
    }

    /// Discard the current inline block edit and return to preview mode.
    pub fn cancel_block_edit(&mut self) {
        self.editing_block_id.set(None);
    }

    fn resolve_wikilink_path(
        &self,
        target: &str,
        prefer_canvas: bool,
    ) -> (Option<PathBuf>, String, Option<String>) {
        fn find_in_nodes(
            nodes: &[VaultNode],
            target_lower: &str,
            clean_target: &str,
            prefer_canvas: bool,
        ) -> Option<PathBuf> {
            let mut fallback: Option<PathBuf> = None;
            for node in nodes {
                match node {
                    VaultNode::Note { relative_path, .. } => {
                        let rel = relative_path
                            .to_string_lossy()
                            .replace('\\', "/")
                            .to_ascii_lowercase();
                        let file_name = relative_path
                            .file_name()
                            .and_then(|s| s.to_str())
                            .unwrap_or("")
                            .to_ascii_lowercase();
                        let stem = relative_path
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("")
                            .to_ascii_lowercase();
                        let is_canvas = rel.ends_with(".canvas");
                        let is_db = rel.ends_with(".dbschema") || rel.ends_with(".erd");
                        let matches = stem == clean_target
                            || file_name == target_lower
                            || rel == target_lower
                            || rel == format!("{clean_target}.md")
                            || rel == format!("{clean_target}.canvas")
                            || rel == format!("{clean_target}.dbschema")
                            || rel == format!("{clean_target}.erd")
                            || rel.ends_with(&format!("/{clean_target}.md"))
                            || rel.ends_with(&format!("/{clean_target}.canvas"))
                            || rel.ends_with(&format!("/{clean_target}.dbschema"))
                            || rel.ends_with(&format!("/{clean_target}.erd"))
                            || rel.ends_with(&format!("/{target_lower}"));
                        if matches {
                            if !prefer_canvas || is_canvas || is_db {
                                return Some(relative_path.clone());
                            }
                            if fallback.is_none() {
                                fallback = Some(relative_path.clone());
                            }
                        }
                    }
                    VaultNode::Folder { children, .. } => {
                        if let Some(found) =
                            find_in_nodes(children, target_lower, clean_target, prefer_canvas)
                        {
                            let is_canvas = found
                                .extension()
                                .and_then(|s| s.to_str())
                                .is_some_and(|e| e.eq_ignore_ascii_case("canvas"));
                            if !prefer_canvas || is_canvas {
                                return Some(found);
                            }
                            if fallback.is_none() {
                                fallback = Some(found);
                            }
                        }
                    }
                }
            }
            fallback
        }

        fn find_canvas_with_fragment(
            nodes: &[VaultNode],
            root: &std::path::Path,
            frag_lower: &str,
        ) -> Option<PathBuf> {
            let mut first_canvas: Option<PathBuf> = None;
            for node in nodes {
                match node {
                    VaultNode::Note {
                        relative_path,
                        kind: DocumentKind::Canvas,
                        ..
                    } => {
                        if first_canvas.is_none() {
                            first_canvas = Some(relative_path.clone());
                        }
                        if let Ok(raw) = std::fs::read_to_string(root.join(relative_path)) {
                            let doc = orynthia_core::canvas::CanvasDocument::from_json(&raw);
                            if doc.nodes.iter().any(|n| {
                                n.id.eq_ignore_ascii_case(frag_lower)
                                    || n.title_or_text().trim().eq_ignore_ascii_case(frag_lower)
                                    || n.title_or_text()
                                        .lines()
                                        .next()
                                        .unwrap_or("")
                                        .trim()
                                        .eq_ignore_ascii_case(frag_lower)
                            }) {
                                return Some(relative_path.clone());
                            }
                        }
                    }
                    VaultNode::Folder { children, .. } => {
                        if let Some(found) = find_canvas_with_fragment(children, root, frag_lower) {
                            return Some(found);
                        }
                    }
                    _ => {}
                }
            }
            first_canvas
        }

        let base = target.split('|').next().unwrap_or(target).trim();
        let (note_name, fragment_opt) = match base.split_once('#') {
            Some((n, f)) => (
                n.trim(),
                Some(f.trim().to_string()).filter(|s| !s.is_empty()),
            ),
            None => (base, None),
        };
        if note_name.is_empty() {
            return (None, String::new(), fragment_opt);
        }
        let target_lower = note_name.replace('\\', "/").to_ascii_lowercase();
        let clean_target = target_lower
            .strip_suffix(".canvas")
            .or_else(|| target_lower.strip_suffix(".md"))
            .unwrap_or(&target_lower);
        let prefer = prefer_canvas || fragment_opt.is_some();

        let tree = (self.vault_tree)();
        let mut found = find_in_nodes(&tree, &target_lower, clean_target, prefer);

        // Fallback: if vault_tree was stale or incomplete, scan disk directly.
        if found.is_none() {
            if let Some(info) = (self.vault)() {
                if let Ok(disk_tree) = VaultManager::scan_tree(&info.root_path) {
                    found = find_in_nodes(&disk_tree, &target_lower, clean_target, prefer);
                    if found.is_none()
                        && (clean_target == "canvas" || target_lower.ends_with(".canvas"))
                    {
                        if let Some(frag) = fragment_opt.as_deref() {
                            found = find_canvas_with_fragment(
                                &disk_tree,
                                &info.root_path,
                                &frag.to_ascii_lowercase(),
                            );
                        }
                    }
                }
            }
        }

        (found, note_name.to_string(), fragment_opt)
    }

    /// Resolve a WikiLink or Embed target to a `.canvas` file path and optional `#fragment`.
    pub fn resolve_canvas_link(&self, target: &str) -> Option<(PathBuf, Option<String>)> {
        let (path_opt, _, fragment_opt) = self.resolve_wikilink_path(target, true);
        let path = path_opt?;
        let is_canvas = path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("canvas"));
        if is_canvas {
            Some((path, fragment_opt))
        } else {
            None
        }
    }

    /// Resolve a WikiLink or Embed target to a `.dbschema` / `.erd` file and optional `#table`.
    pub fn resolve_database_link(&self, target: &str) -> Option<(PathBuf, Option<String>)> {
        let (path_opt, _, fragment_opt) = self.resolve_wikilink_path(target, true);
        let path = path_opt?;
        let is_db = path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("dbschema") || e.eq_ignore_ascii_case("erd"));
        if is_db {
            Some((path, fragment_opt))
        } else {
            None
        }
    }

    /// Resolve a WikiLink or Embed target to a `.md` note path and optional `#heading`.
    pub fn resolve_note_link(&self, target: &str) -> Option<(PathBuf, Option<String>)> {
        let (path_opt, _, fragment_opt) = self.resolve_wikilink_path(target, false);
        let path = path_opt?;
        let is_md = path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("md"));
        if is_md {
            Some((path, fragment_opt))
        } else {
            None
        }
    }

    /// Configured templates folder name (defaults to `Templates`).
    pub fn configured_templates_folder(&self) -> String {
        let folder_name = (self.templates_folder)().trim().to_string();
        if folder_name.is_empty() {
            "Templates".to_string()
        } else {
            folder_name
        }
    }

    /// Open the Template Picker modal if the Templates core plugin is enabled.
    pub fn open_template_picker(&mut self, mode: TemplatePickerMode) {
        if !(self.plugin_templates)() {
            self.notify("Templates plugin is disabled in Settings");
            return;
        }
        if mode == TemplatePickerMode::InsertIntoActive && (self.active_note_path)().is_none() {
            self.notify("Open a note first to insert a template");
            return;
        }
        self.template_picker_mode.set(mode);
        self.template_picker_open.set(true);
    }

    /// List `.md` templates in the configured `Templates/` folder (including subfolders).
    pub fn list_templates(&self) -> Vec<(String, PathBuf)> {
        let Some(info) = (self.vault)() else {
            return Vec::new();
        };
        let folder = self.configured_templates_folder();
        let dir = info.root_path.join(&folder);
        if !dir.is_dir() {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut stack = vec![dir.clone()];
        while let Some(cur) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&cur) else {
                continue;
            };
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.is_file()
                    && p.extension()
                        .and_then(|s| s.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("md"))
                {
                    if let Ok(rel_to_vault) = p.strip_prefix(&info.root_path) {
                        let display = p
                            .strip_prefix(&dir)
                            .ok()
                            .and_then(|r| r.with_extension("").to_str().map(|s| s.replace('\\', "/")))
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| {
                                p.file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("Template")
                                    .to_string()
                            });
                        out.push((display, rel_to_vault.to_path_buf()));
                    }
                }
            }
        }
        out.sort_by_key(|a| a.0.to_ascii_lowercase());
        out
    }

    fn expand_template_vars(&self, raw: &str, title: &str) -> String {
        let (y, m, d) = current_utc_ymd();
        let (hh, mm) = current_utc_hm();
        let date = format!("{y:04}-{m:02}-{d:02}");
        let time = format!("{hh:02}:{mm:02}");
        raw.replace("{{title}}", title)
            .replace("{{date}}", &date)
            .replace("{{time}}", &time)
    }

    /// Create starter Markdown templates in the configured `Templates/` folder without overwriting existing files.
    pub fn ensure_default_templates(&mut self) -> usize {
        if !self.ensure_workspace() {
            return 0;
        }
        let Some(info) = (self.vault)() else {
            return 0;
        };
        let folder = self.configured_templates_folder();
        let dir = info.root_path.join(&folder);
        if let Err(err) = std::fs::create_dir_all(&dir) {
            self.notify(format!("Could not create {folder}/: {err}"));
            return 0;
        }

        let starters: [(&str, &str); 4] = [
            (
                "Default.md",
                "---\ntitle: {{title}}\ncreated: {{date}}\ntags: []\n---\n\n# {{title}}\n\n",
            ),
            (
                "Meeting Notes.md",
                "---\ntitle: {{title}}\ndate: {{date}}\ntags:\n  - meeting\n---\n\n# {{title}}\n\n**Date:** {{date}} {{time}}\n**Attendees:**\n-\n\n## Agenda\n-\n\n## Notes\n-\n\n## Action Items\n- [ ] \n",
            ),
            (
                "Project.md",
                "---\ntitle: {{title}}\ncreated: {{date}}\nstatus: active\ntags:\n  - project\n---\n\n# {{title}}\n\n## Overview\n\n## Goals\n- [ ] \n\n## Resources & Links\n-\n",
            ),
            (
                "Daily Note.md",
                "---\ndate: {{date}}\ntags:\n  - daily\n---\n\n# {{date}}\n\n## Top Priorities\n- [ ] \n\n## Notes\n-\n\n## End of Day\n-\n",
            ),
        ];

        let mut created = 0usize;
        for (filename, body) in starters {
            let target = dir.join(filename);
            if !target.exists() && std::fs::write(&target, body).is_ok() {
                created += 1;
                if let (Some(database), Ok(rel)) = ((self.db)(), target.strip_prefix(&info.root_path)) {
                    let _ = database.index_document(rel, DocumentKind::Markdown, body);
                }
            }
        }
        self.refresh_tree();
        self.refresh_active_metadata();
        if created > 0 {
            self.notify(format!("Created {created} starter template(s) in {folder}/"));
        } else {
            self.notify(format!("Starter templates already exist in {folder}/"));
        }
        created
    }

    /// Insert a template from `template_rel` into the active note, substituting `{{title}}`, `{{date}}`, and `{{time}}`.
    pub fn insert_template(&mut self, template_rel: &std::path::Path) {
        let Some(info) = (self.vault)() else {
            return;
        };
        let Ok(raw) = std::fs::read_to_string(info.root_path.join(template_rel)) else {
            self.notify("Could not read template file");
            return;
        };
        self.insert_template_content(&raw);
    }

    /// Insert raw template content into the active note, substituting `{{title}}`, `{{date}}`, and `{{time}}`.
    pub fn insert_template_content(&mut self, raw: &str) {
        if !(self.plugin_templates)() {
            self.notify("Templates plugin is disabled in Settings");
            return;
        }
        if !(self.active_doc_editable)() {
            self.notify("Active document is read-only");
            return;
        }
        let title = (self.active_note_path)()
            .and_then(|p| p.file_stem().and_then(|s| s.to_str()).map(|s| s.to_string()))
            .unwrap_or_else(|| "Untitled".to_string());
        let expanded = self.expand_template_vars(raw, &title);

        self.push_note_undo();
        let mut cur = (self.active_note_content)();
        if !cur.is_empty() && !cur.ends_with('\n') {
            cur.push('\n');
        }
        cur.push_str(&expanded);
        self.active_note_content.set(cur);
        self.is_dirty.set(true);
        self.notify("Template inserted");
    }

    /// Create a new Markdown note initialized from `template_rel` and open it.
    pub fn create_note_from_template(
        &mut self,
        template_rel: &std::path::Path,
        custom_title: Option<String>,
    ) -> bool {
        let Some(info) = (self.vault)() else {
            return false;
        };
        let Ok(raw) = std::fs::read_to_string(info.root_path.join(template_rel)) else {
            self.notify("Could not read template file");
            return false;
        };
        let default_title = template_rel
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled");
        self.create_note_from_template_content(default_title, &raw, custom_title)
    }

    /// Create a new Markdown note from raw template content and open it.
    pub fn create_note_from_template_content(
        &mut self,
        default_title: &str,
        raw: &str,
        custom_title: Option<String>,
    ) -> bool {
        if !(self.plugin_templates)() {
            self.notify("Templates plugin is disabled in Settings");
            return false;
        }
        if !self.ensure_workspace() {
            return false;
        }
        let Some(info) = (self.vault)() else {
            return false;
        };

        let base_title = custom_title
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| default_title.to_string());

        let dir_str = (self.new_note_folder)().trim().to_string();
        let target_dir = if dir_str.is_empty() {
            info.root_path.clone()
        } else {
            info.root_path.join(&dir_str)
        };
        if let Err(err) = std::fs::create_dir_all(&target_dir) {
            self.notify(format!("Could not create note folder: {err}"));
            return false;
        }

        let mut candidate = base_title.clone();
        let mut idx = 1usize;
        while target_dir.join(format!("{candidate}.md")).exists() {
            candidate = format!("{base_title} {idx}");
            idx += 1;
        }

        let full_path = target_dir.join(format!("{candidate}.md"));
        let expanded = self.expand_template_vars(raw, &candidate);
        if let Err(err) = std::fs::write(&full_path, &expanded) {
            self.notify(format!("Could not create note from template: {err}"));
            return false;
        }

        if let Ok(rel_path) = full_path.strip_prefix(&info.root_path) {
            let rel_buf = rel_path.to_path_buf();
            if let Some(database) = (self.db)() {
                let _ = database.index_document(&rel_buf, DocumentKind::Markdown, &expanded);
            }
            self.refresh_tree();
            self.open_note(rel_buf);
            self.notify(format!("Created {candidate}.md from template"));
            return true;
        }
        false
    }

    /// Create a new `.canvas` file from serialized JSON template content and open it.
    pub fn create_canvas_from_template_content(
        &mut self,
        default_title: &str,
        json_content: &str,
        custom_title: Option<String>,
    ) -> bool {
        if !(self.plugin_templates)() {
            self.notify("Templates plugin is disabled in Settings");
            return false;
        }
        if !self.ensure_workspace() {
            return false;
        }
        let Some(info) = (self.vault)() else {
            return false;
        };
        let base_title = custom_title
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| default_title.to_string());

        let mut candidate = base_title.clone();
        let mut idx = 1usize;
        while info.root_path.join(format!("{candidate}.canvas")).exists() {
            candidate = format!("{base_title} {idx}");
            idx += 1;
        }

        let full_path = info.root_path.join(format!("{candidate}.canvas"));
        if let Err(err) = std::fs::write(&full_path, json_content) {
            self.notify(format!("Could not create canvas from template: {err}"));
            return false;
        }

        if let Ok(rel_path) = full_path.strip_prefix(&info.root_path) {
            let rel_buf = rel_path.to_path_buf();
            if let Some(database) = (self.db)() {
                let _ = database.index_document(&rel_buf, DocumentKind::Canvas, json_content);
            }
            self.refresh_tree();
            self.open_note(rel_buf);
            self.notify(format!("Created {candidate}.canvas from template"));
            return true;
        }
        false
    }

    /// Create a new `.dbschema` file from serialized JSON template content and open it.
    pub fn create_db_schema_from_template_content(
        &mut self,
        default_title: &str,
        json_content: &str,
        custom_title: Option<String>,
    ) -> bool {
        if !(self.plugin_templates)() {
            self.notify("Templates plugin is disabled in Settings");
            return false;
        }
        if !self.ensure_workspace() {
            return false;
        }
        let Some(info) = (self.vault)() else {
            return false;
        };
        let base_title = custom_title
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| default_title.to_string());

        let mut candidate = base_title.clone();
        let mut idx = 1usize;
        while info.root_path.join(format!("{candidate}.dbschema")).exists() {
            candidate = format!("{base_title} {idx}");
            idx += 1;
        }

        let full_path = info.root_path.join(format!("{candidate}.dbschema"));
        if let Err(err) = std::fs::write(&full_path, json_content) {
            self.notify(format!("Could not create schema from template: {err}"));
            return false;
        }

        if let Ok(rel_path) = full_path.strip_prefix(&info.root_path) {
            let rel_buf = rel_path.to_path_buf();
            if let Some(database) = (self.db)() {
                let _ = database.index_document(&rel_buf, DocumentKind::Markdown, json_content);
            }
            self.refresh_tree();
            self.open_note(rel_buf);
            self.notify(format!("Created {candidate}.dbschema from template"));
            return true;
        }
        false
    }

    /// Navigate to a WikiLink target (opening an existing note or canvas, or creating a new `.md` note).
    /// Returns true if a WikiLink or Embed target refers to the Database Builder (`[[Schema]]`, `[[Schema#table]]`, `[[DB]]`, `[[DB#table]]`).
    pub fn is_schema_link(target: &str) -> bool {
        let base = target
            .split('|')
            .next()
            .unwrap_or(target)
            .split('#')
            .next()
            .unwrap_or("")
            .trim();
        base.eq_ignore_ascii_case("schema")
            || base.eq_ignore_ascii_case("db")
            || base.eq_ignore_ascii_case("database")
    }

    /// Add a Note or DB Schema node directly to the currently open Canvas (or create one if none is open).
    pub fn add_node_to_active_canvas(
        &mut self,
        kind: orynthia_core::canvas::CanvasNodeKind,
        width: f64,
        height: f64,
    ) {
        // If current active doc is not a Canvas, try to find an existing `.canvas` tab or create a new Canvas
        let is_cur_canvas = (self.active_doc_kind)() == DocumentKind::Canvas
            && (self.active_note_path)().is_some();
        if !is_cur_canvas {
            let canvas_tab_idx = (self.open_tabs)()
                .iter()
                .position(|t| matches!(t, TabItem::Document { rel_path, .. } if rel_path.extension().and_then(|s| s.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("canvas"))));
            if let Some(idx) = canvas_tab_idx {
                self.select_tab(idx);
            } else if !self.create_untitled_canvas() {
                return;
            }
        }

        let raw = (self.active_note_content)();
        let mut doc = orynthia_core::canvas::CanvasDocument::from_json(&raw);
        let offset = (doc.nodes.len() as f64) * 28.0;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let id = format!("node_{}_{}", doc.nodes.len() + 1, stamp);
        let node = orynthia_core::canvas::CanvasNode::new(id, kind, 120.0 + offset, 120.0 + offset, width, height);
        doc.nodes.push(node);
        self.active_note_content.set(doc.to_json());
        self.is_dirty.set(true);
        self.save_active_note();
        self.editor_mode.set(EditorMode::Hybrid);
        self.active_page.set(ActivePage::Workspace);
        self.notify("Added item to Canvas");
    }

    pub fn open_wikilink(&mut self, target: &str) {
        if let Some((db_path, _)) = self.resolve_database_link(target) {
            self.editor_mode.set(EditorMode::Hybrid);
            self.open_note(db_path);
            return;
        }
        if Self::is_schema_link(target) {
            self.open_db_builder_tab();
            return;
        }
        let (existing, note_name, fragment_opt) = self.resolve_wikilink_path(target, false);
        if note_name.is_empty() {
            return;
        }
        if let Some(path) = existing {
            if let Some(frag) = fragment_opt {
                let is_canvas = path
                    .extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("canvas"));
                if is_canvas {
                    self.pending_canvas_focus.set(Some((path.clone(), frag)));
                    self.editor_mode.set(EditorMode::Hybrid);
                }
            }
            self.open_note(path);
        } else if note_name.to_ascii_lowercase().ends_with(".canvas") {
            self.create_new_canvas(note_name);
        } else if note_name.to_ascii_lowercase().ends_with(".dbschema")
            || note_name.to_ascii_lowercase().ends_with(".erd")
        {
            let stem = std::path::Path::new(&note_name)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Schema");
            self.create_named_db_schema(stem.to_string(), None);
        } else {
            self.create_new_note(note_name);
        }
    }

    /// Toggle a Markdown task list checkbox (`[ ]` <-> `[x]`) directly from Preview mode.
    pub fn toggle_task_checkbox(&mut self, raw_start: usize, raw_end: usize, item_index: usize) {
        if !(self.active_doc_editable)() {
            return;
        }
        let current = (self.active_note_content)();
        let start = raw_start.min(current.len());
        let end = raw_end.min(current.len()).max(start);
        let slice = &current[start..end];

        let mut seen = 0usize;
        let mut new_slice = String::with_capacity(slice.len());
        for line in slice.split_inclusive('\n') {
            let trimmed_start = line.trim_start();
            let indent_len = line.len() - trimmed_start.len();
            let is_task = trimmed_start.starts_with("- [ ] ")
                || trimmed_start.starts_with("* [ ] ")
                || trimmed_start.starts_with("- [x] ")
                || trimmed_start.starts_with("- [X] ")
                || trimmed_start.starts_with("* [x] ")
                || trimmed_start.starts_with("* [X] ");
            if is_task {
                if seen == item_index {
                    new_slice.push_str(&line[..indent_len]);
                    let bullet = &trimmed_start[..2];
                    let checked = trimmed_start.as_bytes()[3] != b' ';
                    new_slice.push_str(bullet);
                    new_slice.push_str(if checked { "[ ] " } else { "[x] " });
                    new_slice.push_str(&trimmed_start[6..]);
                } else {
                    new_slice.push_str(line);
                }
                seen += 1;
            } else {
                new_slice.push_str(line);
            }
        }

        let updated = replace_block_raw(&current, start, end, &new_slice);
        if updated != current {
            self.active_note_content.set(updated);
            self.is_dirty.set(true);
        }
    }

    /// Toggle an edit/note checkbox (`- [e] ` <-> `- [E] `) directly from Preview mode.
    pub fn toggle_edit_checkbox(&mut self, raw_start: usize, raw_end: usize, item_index: usize) {
        if !(self.active_doc_editable)() {
            return;
        }
        let current = (self.active_note_content)();
        let start = raw_start.min(current.len());
        let end = raw_end.min(current.len()).max(start);
        let slice = &current[start..end];

        let mut seen = 0usize;
        let mut new_slice = String::with_capacity(slice.len());
        for line in slice.split_inclusive('\n') {
            let trimmed_start = line.trim_start();
            let indent_len = line.len() - trimmed_start.len();
            let is_edit = (trimmed_start.starts_with("- [e]")
                || trimmed_start.starts_with("* [e]")
                || trimmed_start.starts_with("+ [e]")
                || trimmed_start.starts_with("- [E]")
                || trimmed_start.starts_with("* [E]")
                || trimmed_start.starts_with("+ [E]")
                || trimmed_start.starts_with("- [/]")
                || trimmed_start.starts_with("- [!]")
                || trimmed_start.starts_with("- [?]")
                || trimmed_start.starts_with("- [*]")
                || trimmed_start.starts_with("- [-]"))
                && matches!(trimmed_start.as_bytes().get(5), None | Some(b' ' | b'\r' | b'\n'));
            if is_edit {
                if seen == item_index {
                    new_slice.push_str(&line[..indent_len]);
                    let bullet = &trimmed_start[..2];
                    let marker = trimmed_start.as_bytes()[3];
                    let next_marker = match marker {
                        b'E' => "[e]",
                        b'e' => "[E]",
                        b'-' => "[ ]",
                        _ => "[x]",
                    };
                    new_slice.push_str(bullet);
                    new_slice.push_str(next_marker);
                    new_slice.push_str(&trimmed_start[5..]);
                } else {
                    new_slice.push_str(line);
                }
                seen += 1;
            } else {
                new_slice.push_str(line);
            }
        }

        let updated = replace_block_raw(&current, start, end, &new_slice);
        if updated != current {
            self.push_note_undo();
            self.active_note_content.set(updated);
            self.is_dirty.set(true);
        }
    }

    /// Insert an edit/note checkbox (`- [e] `) into the active note.
    pub fn insert_edit_checkbox(&mut self) {
        if (self.active_note_path)().is_none() || !(self.active_doc_editable)() {
            self.notify("Open an editable note to insert an edit checkbox");
            return;
        }
        self.push_note_undo();
        let mut cur = (self.active_note_content)();
        if !cur.is_empty() && !cur.ends_with('\n') {
            cur.push('\n');
        }
        cur.push_str("- [e] ");
        self.active_note_content.set(cur);
        self.is_dirty.set(true);
        self.notify("Inserted edit checkbox (- [e] )");
    }

    /// Save the currently active document to disk and update `.oryntia/index.json`.
    pub fn save_active_note(&mut self) {
        self.save_active_note_inner(true);
    }

    /// Silently autosave the active document to disk without status notification spam.
    pub fn autosave_active_note(&mut self) {
        self.save_active_note_inner(false);
    }

    fn save_active_note_inner(&mut self, notify_success: bool) {
        if (self.editing_block_id)().is_some() {
            self.commit_block_edit();
        }
        let Some(info) = (self.vault)() else {
            if notify_success {
                self.notify("Open a vault first");
            }
            return;
        };
        if !(self.active_doc_editable)() {
            if notify_success {
                self.notify("Preview is read-only");
            }
            return;
        }
        let Some(rel_path) = (self.active_note_path)() else {
            if notify_success {
                self.notify("No active document to save");
            }
            return;
        };
        let content = (self.active_note_content)();
        let kind = (self.active_doc_kind)();
        match VaultManager::save_note(&info.root_path, &rel_path, &content) {
            Ok(()) => {
                self.is_dirty.set(false);
                if let Some(database) = (self.db)() {
                    let _ = database.index_document(&rel_path, kind, &content);
                }
                self.refresh_active_metadata();
                if notify_success {
                    self.notify(format!("Saved {}", rel_path.display()));
                }
            }
            Err(err) => {
                self.notify(format!("Save failed: {err}"));
            }
        }
    }

    /// Create a new Markdown note in the current vault, index it in SQLite, and open it.
    pub fn create_new_note(&mut self, title: String) -> bool {
        if !self.ensure_workspace() {
            return false;
        }
        let Some(info) = (self.vault)() else {
            return false;
        };
        match VaultManager::create_note(&info.root_path, None, &title) {
            Ok(rel_path) => {
                if let Some(database) = (self.db)() {
                    if let Ok(content) = VaultManager::read_note(&info.root_path, &rel_path) {
                        let _ =
                            database.index_document(&rel_path, DocumentKind::Markdown, &content);
                    }
                }
                self.refresh_tree();
                self.open_note(rel_path);
                true
            }
            Err(err) => {
                self.notify(format!("Could not create note: {err}"));
                false
            }
        }
    }

    /// Create a new `.canvas` vector document in the current vault, index it, and open it.
    pub fn create_new_canvas(&mut self, title: String) -> bool {
        if !self.ensure_workspace() {
            return false;
        }
        let Some(info) = (self.vault)() else {
            return false;
        };
        match VaultManager::create_canvas(&info.root_path, None, &title) {
            Ok(rel_path) => {
                if let Some(database) = (self.db)() {
                    if let Ok(content) = VaultManager::read_note(&info.root_path, &rel_path) {
                        let _ = database.index_document(&rel_path, DocumentKind::Canvas, &content);
                    }
                }
                self.refresh_tree();
                self.open_note(rel_path);
                true
            }
            Err(err) => {
                self.notify(format!("Could not create canvas: {err}"));
                false
            }
        }
    }

    /// Immediately create an untitled Markdown note (`Untitled.md`, `Untitled 1.md`, ...) in the configured default folder and open it.
    pub fn create_untitled_note(&mut self) -> bool {
        let dir_str = (self.new_note_folder)().trim().to_string();
        let dir = if dir_str.is_empty() {
            None
        } else {
            Some(PathBuf::from(dir_str))
        };
        self.create_untitled_note_in(dir)
    }

    /// Open or create today's Daily Note using the configured folder and date format (`YYYY-MM-DD`).
    pub fn open_today_daily_note(&mut self) -> bool {
        if !(self.plugin_daily_notes)() {
            self.notify("Daily notes plugin is disabled in Settings");
            return false;
        }
        if !self.ensure_workspace() {
            return false;
        }
        let Some(info) = (self.vault)() else {
            return false;
        };
        let (year, month, day) = current_utc_ymd();
        let fmt = (self.daily_notes_format)();
        let formatted = fmt
            .replace("YYYY", &format!("{year:04}"))
            .replace("MM", &format!("{month:02}"))
            .replace("DD", &format!("{day:02}"));
        let title = if formatted.trim().is_empty() {
            format!("{year:04}-{month:02}-{day:02}")
        } else {
            formatted
        };
        let folder = (self.daily_notes_folder)().trim().to_string();
        let rel_path = if folder.is_empty() {
            PathBuf::from(format!("{title}.md"))
        } else {
            PathBuf::from(&folder).join(format!("{title}.md"))
        };
        let full_path = info.root_path.join(&rel_path);
        if !full_path.exists() {
            if let Some(parent) = full_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let initial = format!("# {title}\n\n");
            if let Err(err) = std::fs::write(&full_path, initial) {
                self.notify(format!("Could not create daily note: {err}"));
                return false;
            }
            if let Some(database) = (self.db)() {
                let _ = database.rebuild_index(&info.root_path);
                self.vault_stats.set(database.stats().unwrap_or_default());
            }
            self.refresh_tree();
        }
        self.open_note(rel_path);
        true
    }

    /// Immediately create an untitled Markdown note inside an optional relative folder.
    pub fn create_untitled_note_in(&mut self, dir: Option<PathBuf>) -> bool {
        if !self.ensure_workspace() {
            return false;
        }
        let Some(info) = (self.vault)() else {
            return false;
        };
        let base_dir = match dir.as_deref() {
            Some(d) if !d.as_os_str().is_empty() => info.root_path.join(d),
            _ => info.root_path.clone(),
        };
        let mut idx = 0usize;
        let title = loop {
            let candidate = if idx == 0 {
                "Untitled".to_string()
            } else {
                format!("Untitled {idx}")
            };
            if !base_dir.join(format!("{candidate}.md")).exists() {
                break candidate;
            }
            idx += 1;
        };
        self.left_panel.set(LeftPanel::Explorer);
        match VaultManager::create_note(&info.root_path, dir.as_deref(), &title) {
            Ok(rel_path) => {
                if let Some(database) = (self.db)() {
                    if let Ok(content) = VaultManager::read_note(&info.root_path, &rel_path) {
                        let _ =
                            database.index_document(&rel_path, DocumentKind::Markdown, &content);
                    }
                }
                self.refresh_tree();
                self.open_note(rel_path);
                true
            }
            Err(err) => {
                self.notify(format!("Could not create note: {err}"));
                false
            }
        }
    }

    /// Immediately create a new `.dbschema` file (`Untitled.dbschema`, ...) and open it in DB Builder.
    pub fn create_untitled_db_schema(&mut self) -> bool {
        self.create_untitled_db_schema_in(None)
    }

    /// Immediately create a new `.dbschema` file inside an optional relative folder.
    pub fn create_untitled_db_schema_in(&mut self, dir: Option<PathBuf>) -> bool {
        if !self.ensure_workspace() {
            return false;
        }
        let Some(info) = (self.vault)() else {
            return false;
        };
        let base_dir = match dir.as_deref() {
            Some(d) if !d.as_os_str().is_empty() => info.root_path.join(d),
            _ => info.root_path.clone(),
        };
        let mut idx = 0usize;
        let title = loop {
            let candidate = if idx == 0 {
                "Database".to_string()
            } else {
                format!("Database {idx}")
            };
            if !base_dir.join(format!("{candidate}.dbschema")).exists() {
                break candidate;
            }
            idx += 1;
        };
        self.create_named_db_schema(title, dir)
    }

    /// Create a named `.dbschema` file in the vault and open it in the Database Builder page.
    pub fn create_named_db_schema(&mut self, title: String, dir: Option<PathBuf>) -> bool {
        if !self.ensure_workspace() {
            return false;
        }
        let Some(info) = (self.vault)() else {
            return false;
        };
        let rel_path = match dir.as_deref() {
            Some(d) if !d.as_os_str().is_empty() => d.join(format!("{title}.dbschema")),
            _ => PathBuf::from(format!("{title}.dbschema")),
        };
        let full_path = info.root_path.join(&rel_path);
        if let Some(parent) = full_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut doc = orynthia_core::db_builder::DbSchemaDocument::default();
        doc.name = title;
        let json = doc.to_json();
        if std::fs::write(&full_path, &json).is_err() {
            self.notify("Could not create database schema file");
            return false;
        }
        if let Some(database) = (self.db)() {
            let _ = database.index_document(&rel_path, DocumentKind::Database, &json);
        }
        self.refresh_tree();
        self.editor_mode.set(EditorMode::Hybrid);
        self.open_note(rel_path);
        true
    }

    /// Immediately create a blank untitled `.canvas` file (`Untitled.canvas`, ...) and open it.
    pub fn create_untitled_canvas(&mut self) -> bool {
        self.create_untitled_canvas_in(None)
    }

    /// Immediately create a blank untitled `.canvas` file inside an optional relative folder.
    pub fn create_untitled_canvas_in(&mut self, dir: Option<PathBuf>) -> bool {
        if !self.ensure_workspace() {
            return false;
        }
        let Some(info) = (self.vault)() else {
            return false;
        };
        let base_dir = match dir.as_deref() {
            Some(d) if !d.as_os_str().is_empty() => info.root_path.join(d),
            _ => info.root_path.clone(),
        };
        let mut idx = 0usize;
        let title = loop {
            let candidate = if idx == 0 {
                "Untitled".to_string()
            } else {
                format!("Untitled {idx}")
            };
            if !base_dir.join(format!("{candidate}.canvas")).exists() {
                break candidate;
            }
            idx += 1;
        };
        self.left_panel.set(LeftPanel::Explorer);
        match VaultManager::create_canvas(&info.root_path, dir.as_deref(), &title) {
            Ok(rel_path) => {
                if let Some(database) = (self.db)() {
                    if let Ok(content) = VaultManager::read_note(&info.root_path, &rel_path) {
                        let _ = database.index_document(&rel_path, DocumentKind::Canvas, &content);
                    }
                }
                self.refresh_tree();
                self.open_note(rel_path);
                true
            }
            Err(err) => {
                self.notify(format!("Could not create canvas: {err}"));
                false
            }
        }
    }

    /// Close the currently active tab.
    pub fn close_active_tab(&mut self) {
        let idx = (self.active_tab_index)();
        self.close_tab(idx);
    }

    /// Switch to the next open tab (wrapping around).
    pub fn next_tab(&mut self) {
        let len = (self.open_tabs)().len();
        if len > 1 {
            let next = ((self.active_tab_index)() + 1) % len;
            self.select_tab(next);
        }
    }

    /// Switch to the previous open tab (wrapping around).
    pub fn prev_tab(&mut self) {
        let len = (self.open_tabs)().len();
        if len > 1 {
            let cur = (self.active_tab_index)();
            let prev = if cur == 0 { len - 1 } else { cur - 1 };
            self.select_tab(prev);
        }
    }

    /// Check if a relative path is bookmarked in the active vault.
    pub fn is_bookmarked(&self, rel_path: &PathBuf) -> bool {
        self.bookmarked_notes.read().contains(rel_path)
    }

    /// Toggle bookmark status for a document and persist to app settings.
    pub fn toggle_bookmark(&mut self, rel_path: PathBuf) {
        let added = {
            let mut set = self.bookmarked_notes.write();
            if set.remove(&rel_path) {
                false
            } else {
                set.insert(rel_path.clone());
                true
            }
        };

        let list: Vec<String> = self
            .bookmarked_notes
            .read()
            .iter()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .collect();
        if let Ok(json) = serde_json::to_string(&list) {
            self.save_app_setting("bookmarks", &json);
        }
        self.save_vault_workspace();
        self.notify(if added {
            format!("Bookmarked {}", rel_path.display())
        } else {
            format!("Removed bookmark {}", rel_path.display())
        });
    }

    /// Expand all ancestor folders of `rel_path`, open the Explorer sidebar, and scroll it into view.
    pub fn reveal_in_navigation(&mut self, rel_path: &std::path::Path) {
        {
            let mut collapsed = self.collapsed_folders.write();
            let mut cur = rel_path.parent();
            while let Some(p) = cur {
                if !p.as_os_str().is_empty() {
                    collapsed.remove(p);
                }
                cur = p.parent();
            }
        }
        self.left_sidebar_open.set(true);
        self.left_panel.set(LeftPanel::Explorer);
        let _ = dioxus::document::eval(
            "requestAnimationFrame(() => requestAnimationFrame(() => document.querySelector('[data-active-nav=\"true\"]')?.scrollIntoView({ block: 'nearest', behavior: 'smooth' })));",
        );
    }

    /// Move the active document to another folder inside the current vault.
    pub fn move_active_document_dialog(&mut self) {
        let Some(info) = (self.vault)() else {
            return;
        };
        let Some(old_rel) = (self.active_note_path)() else {
            return;
        };
        let Some(dest_dir) = rfd::FileDialog::new()
            .set_title("Move File To Folder")
            .set_directory(&info.root_path)
            .pick_folder()
        else {
            return;
        };
        let Ok(rel_dest_dir) = dest_dir.strip_prefix(&info.root_path) else {
            self.notify("Destination folder must be inside the current vault");
            return;
        };
        let Some(file_name) = old_rel.file_name() else {
            return;
        };
        let new_rel = if rel_dest_dir.as_os_str().is_empty() {
            PathBuf::from(file_name)
        } else {
            rel_dest_dir.join(file_name)
        };
        if new_rel == old_rel {
            return;
        }
        let src = info.root_path.join(&old_rel);
        let dst = info.root_path.join(&new_rel);
        if dst.exists() {
            self.notify("A file with that name already exists in the destination");
            return;
        }
        if let Some(parent) = dst.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match std::fs::rename(&src, &dst) {
            Ok(()) => {
                self.active_note_path.set(Some(new_rel.clone()));
                let mut tabs = (self.open_tabs)();
                for tab in &mut tabs {
                    if let TabItem::Document { rel_path, .. } = tab {
                        if *rel_path == old_rel {
                            *rel_path = new_rel.clone();
                        }
                    }
                }
                self.open_tabs.set(tabs);
                if let Some(database) = (self.db)() {
                    let _ = database.delete_document(&old_rel);
                    let kind = DocumentKind::from_path(&new_rel).unwrap_or(DocumentKind::Markdown);
                    if !kind.is_binary() {
                        if let Ok(content) = VaultManager::read_note(&info.root_path, &new_rel) {
                            let _ = database.index_document(&new_rel, kind, &content);
                        }
                    }
                }
                self.refresh_tree();
                self.refresh_active_metadata();
                self.notify(format!("Moved to {}", new_rel.display()));
            }
            Err(err) => {
                self.notify(format!("Move failed: {err}"));
            }
        }
    }

    /// Rename any document by relative path, updating open tabs, SQLite, and the explorer tree.
    pub fn rename_document_at(&mut self, old_rel: PathBuf, new_title: String) -> bool {
        let Some(info) = (self.vault)() else {
            return false;
        };
        match VaultManager::rename_document(&info.root_path, &old_rel, &new_title) {
            Ok(new_rel) => {
                if new_rel != old_rel {
                    let display_title = new_rel
                        .file_stem()
                        .or_else(|| new_rel.file_name())
                        .and_then(|s| s.to_str())
                        .unwrap_or("Untitled")
                        .to_string();

                    self.sync_renamed_markdown_title(&info.root_path, &old_rel, &new_rel);

                    if (self.active_note_path)().as_ref() == Some(&old_rel) {
                        self.active_note_path.set(Some(new_rel.clone()));
                    }

                    let mut tabs = (self.open_tabs)();
                    for tab in &mut tabs {
                        if let TabItem::Document { title, rel_path } = tab {
                            if *rel_path == old_rel {
                                *title = display_title.clone();
                                *rel_path = new_rel.clone();
                            }
                        }
                    }
                    self.open_tabs.set(tabs);

                    if let Some(database) = (self.db)() {
                        let _ = database.delete_document(&old_rel);
                        let kind =
                            DocumentKind::from_path(&new_rel).unwrap_or(DocumentKind::Markdown);
                        if !kind.is_binary() {
                            if let Ok(content) = VaultManager::read_note(&info.root_path, &new_rel)
                            {
                                let _ = database.index_document(&new_rel, kind, &content);
                            }
                        } else {
                            let _ = database.index_document(&new_rel, kind, &display_title);
                        }
                    }
                    self.refresh_tree();
                    self.refresh_active_metadata();
                }
                true
            }
            Err(err) => {
                self.notify(format!("Rename failed: {err}"));
                false
            }
        }
    }

    /// Delete a document from disk (prompting first if `confirm_delete` is enabled).
    pub fn delete_document(&mut self, rel_path: PathBuf) {
        if (self.confirm_delete)() {
            self.pending_delete.set(Some(PendingDelete::File(rel_path)));
            return;
        }
        self.delete_document_now(rel_path);
    }

    pub fn delete_document_now(&mut self, rel_path: PathBuf) {
        let Some(info) = (self.vault)() else {
            return;
        };
        if let Err(err) = VaultManager::delete_document(&info.root_path, &rel_path) {
            self.notify(format!("Delete failed: {err}"));
            return;
        }
        let mut tabs = (self.open_tabs)();
        tabs.retain(|t| !matches!(t, TabItem::Document { rel_path: p, .. } if p == &rel_path));
        if tabs.is_empty() {
            tabs.push(TabItem::NewTab);
        }
        let len = tabs.len();
        let active = (self.active_tab_index)().min(len.saturating_sub(1));
        let mut next_idx = active;
        if matches!(tabs.get(next_idx), Some(TabItem::NewTab)) {
            if let Some(doc_idx) = tabs
                .iter()
                .position(|t| matches!(t, TabItem::Document { .. }))
            {
                next_idx = doc_idx;
            }
        }
        self.open_tabs.set(tabs);
        if (self.active_note_path)().as_ref() == Some(&rel_path) {
            self.select_tab(next_idx);
        } else {
            self.normalize_tabs();
        }
        if let Some(database) = (self.db)() {
            let _ = database.delete_document(&rel_path);
        }
        self.refresh_tree();
        self.refresh_active_metadata();
        self.notify(format!("Deleted {}", rel_path.display()));
    }

    /// Delete a folder and its contents from disk (prompting first if `confirm_delete` is enabled).
    pub fn delete_folder(&mut self, rel_path: PathBuf) {
        if (self.confirm_delete)() {
            self.pending_delete.set(Some(PendingDelete::Folder(rel_path)));
            return;
        }
        self.delete_folder_now(rel_path);
    }

    pub fn delete_folder_now(&mut self, rel_path: PathBuf) {
        let Some(info) = (self.vault)() else {
            return;
        };
        if let Err(err) = VaultManager::delete_folder(&info.root_path, &rel_path) {
            self.notify(format!("Delete folder failed: {err}"));
            return;
        }
        let mut tabs = (self.open_tabs)();
        tabs.retain(
            |t| !matches!(t, TabItem::Document { rel_path: p, .. } if p.starts_with(&rel_path)),
        );
        if tabs.is_empty() {
            tabs.push(TabItem::NewTab);
        }
        let len = tabs.len();
        let active_idx = (self.active_tab_index)().min(len.saturating_sub(1));
        let mut next_idx = active_idx;
        if matches!(tabs.get(next_idx), Some(TabItem::NewTab)) {
            if let Some(doc_idx) = tabs
                .iter()
                .position(|t| matches!(t, TabItem::Document { .. }))
            {
                next_idx = doc_idx;
            }
        }
        self.open_tabs.set(tabs);
        if let Some(active) = (self.active_note_path)() {
            if active.starts_with(&rel_path) {
                self.select_tab(next_idx);
            } else {
                self.normalize_tabs();
            }
        } else {
            self.normalize_tabs();
        }
        if let Some(database) = (self.db)() {
            let _ = database.delete_folder_prefix(&rel_path);
        }
        self.refresh_tree();
        self.refresh_active_metadata();
        self.notify(format!("Deleted folder {}", rel_path.display()));
    }

    /// Rename the active document on disk, update tabs, and refresh the left explorer tree.
    /// Set `reindex_db = true` on commit (Enter/blur) to sync SQLite without slowing down live typing.
    pub fn rename_active_document(&mut self, new_title: String, reindex_db: bool) -> bool {
        let (Some(info), Some(old_rel)) = ((self.vault)(), (self.active_note_path)()) else {
            return false;
        };
        match VaultManager::rename_document(&info.root_path, &old_rel, &new_title) {
            Ok(new_rel) => {
                if new_rel != old_rel {
                    let display_title = new_rel
                        .file_stem()
                        .or_else(|| new_rel.file_name())
                        .and_then(|s| s.to_str())
                        .unwrap_or("Untitled")
                        .to_string();

                    self.sync_renamed_markdown_title(&info.root_path, &old_rel, &new_rel);

                    self.active_note_path.set(Some(new_rel.clone()));

                    let mut tabs = (self.open_tabs)();
                    for tab in &mut tabs {
                        if let TabItem::Document { title, rel_path } = tab {
                            if *rel_path == old_rel {
                                *title = display_title.clone();
                                *rel_path = new_rel.clone();
                            }
                        }
                    }
                    self.open_tabs.set(tabs);
                    self.refresh_tree();
                }

                if reindex_db {
                    if let Some(database) = (self.db)() {
                        if let Some(cur_rel) = (self.active_note_path)() {
                            if cur_rel != old_rel {
                                let _ = database.delete_document(&old_rel);
                            }
                            let kind = (self.active_doc_kind)();
                            let content = (self.active_note_content)();
                            let _ = database.index_document(&cur_rel, kind, &content);
                        }
                    }
                    self.refresh_active_metadata();
                }
                true
            }
            Err(err) => {
                if reindex_db {
                    self.notify(format!("Rename failed: {err}"));
                }
                false
            }
        }
    }

    /// Immediately create an untitled folder on disk (optionally inside `parent`) and open inline rename.
    pub fn create_untitled_folder(&mut self) -> bool {
        self.create_untitled_folder_in(None)
    }

    pub fn create_untitled_folder_in(&mut self, parent: Option<PathBuf>) -> bool {
        if !self.ensure_workspace() {
            return false;
        }
        let Some(info) = (self.vault)() else {
            return false;
        };
        let base_dir = match &parent {
            Some(p) if !p.as_os_str().is_empty() => info.root_path.join(p),
            _ => info.root_path.clone(),
        };
        let mut candidate = "Untitled folder".to_string();
        let mut counter = 1usize;
        while base_dir.join(&candidate).exists() {
            candidate = format!("Untitled folder {counter}");
            counter += 1;
        }
        match VaultManager::create_folder(&info.root_path, parent.as_deref(), &candidate) {
            Ok(rel_path) => {
                if let Some(p) = parent {
                    self.collapsed_folders.write().remove(&p);
                }
                self.left_sidebar_open.set(true);
                self.left_panel.set(LeftPanel::Explorer);
                self.pending_folder_rename.set(Some(rel_path));
                self.refresh_tree();
                true
            }
            Err(err) => {
                self.notify(format!("Could not create folder: {err}"));
                false
            }
        }
    }

    /// Rename a folder on disk and update any open note/tab paths inside it.
    pub fn rename_folder(&mut self, old_rel: PathBuf, new_name: String) -> bool {
        let Some(info) = (self.vault)() else {
            return false;
        };
        let clean: String = new_name
            .trim()
            .chars()
            .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
            .collect();
        if clean.is_empty() {
            return false;
        }
        let new_rel = match old_rel.parent() {
            Some(p) if !p.as_os_str().is_empty() => p.join(&clean),
            _ => PathBuf::from(&clean),
        };
        if new_rel == old_rel {
            return true;
        }
        let old_full = info.root_path.join(&old_rel);
        let new_full = info.root_path.join(&new_rel);
        if new_full.exists() {
            self.notify(format!("Folder already exists: {clean}"));
            return false;
        }
        if let Err(err) = std::fs::rename(&old_full, &new_full) {
            self.notify(format!("Could not rename folder: {err}"));
            return false;
        }

        if let Some(active) = (self.active_note_path)() {
            if let Ok(rest) = active.strip_prefix(&old_rel) {
                self.active_note_path.set(Some(new_rel.join(rest)));
            }
        }
        let mut tabs = (self.open_tabs)();
        for tab in &mut tabs {
            if let TabItem::Document { rel_path, .. } = tab {
                if let Ok(rest) = rel_path.strip_prefix(&old_rel) {
                    *rel_path = new_rel.join(rest);
                }
            }
        }
        self.open_tabs.set(tabs);

        let mut collapsed = (self.collapsed_folders)();
        if collapsed.remove(&old_rel) {
            collapsed.insert(new_rel);
        }
        self.collapsed_folders.set(collapsed);

        if let Some(database) = (self.db)() {
            let _ = database.rebuild_index(&info.root_path);
            self.vault_stats.set(database.stats().unwrap_or_default());
        }
        self.refresh_tree();
        self.refresh_active_metadata();
        true
    }

    /// Move a note or canvas file into `target_folder` (or vault root if `None`) via drag-and-drop.
    pub fn move_document_to_folder(
        &mut self,
        source_rel: PathBuf,
        target_folder: Option<PathBuf>,
    ) -> bool {
        let Some(info) = (self.vault)() else {
            return false;
        };
        let Some(file_name) = source_rel.file_name().map(|s| s.to_os_string()) else {
            return false;
        };
        let dest_rel = match &target_folder {
            Some(folder) if !folder.as_os_str().is_empty() => folder.join(&file_name),
            _ => PathBuf::from(&file_name),
        };
        if dest_rel == source_rel {
            return false;
        }
        let old_full = info.root_path.join(&source_rel);
        let new_full = info.root_path.join(&dest_rel);
        if !old_full.is_file() {
            return false;
        }
        if new_full.exists() {
            self.notify(format!("{} already exists in target folder", dest_rel.display()));
            return false;
        }
        if let Some(parent) = new_full.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(err) = std::fs::rename(&old_full, &new_full) {
            self.notify(format!("Move failed: {err}"));
            return false;
        }

        if let Some(folder) = target_folder {
            self.collapsed_folders.write().remove(&folder);
        }
        if (self.active_note_path)().as_ref() == Some(&source_rel) {
            self.active_note_path.set(Some(dest_rel.clone()));
        }
        let mut tabs = (self.open_tabs)();
        for tab in &mut tabs {
            if let TabItem::Document { rel_path, .. } = tab {
                if *rel_path == source_rel {
                    *rel_path = dest_rel.clone();
                }
            }
        }
        self.open_tabs.set(tabs);

        if let Some(database) = (self.db)() {
            let _ = database.rebuild_index(&info.root_path);
            self.vault_stats.set(database.stats().unwrap_or_default());
        }
        self.refresh_tree();
        self.refresh_active_metadata();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{prepare_block_edit_range, replace_block_raw};

    #[test]
    fn block_edit_keeps_trailing_line_endings_out_of_the_draft() {
        let content = "Original line\r\n\r\n";
        let (edit_end, draft) = prepare_block_edit_range(0, content.len(), content.to_string());

        assert_eq!(draft, "Original line");
        assert_eq!(
            replace_block_raw(content, 0, edit_end, "Updated line"),
            "Updated line\r\n\r\n"
        );
    }
}
