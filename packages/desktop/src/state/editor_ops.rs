#![allow(dead_code)]

use std::path::PathBuf;

use dioxus::prelude::*;

use super::types::*;
use super::workspace::WorkspaceState;

impl WorkspaceState {
    pub fn new_tab(&mut self) {
        let tabs = (self.open_tabs)();
        let active = (self.active_tab_index)().min(tabs.len().saturating_sub(1));
        // Already sitting on an empty placeholder: don't stack a second one on
        // top of it (that is what used to leave stranded "New tab" entries in
        // the strip).
        if tabs
            .get(active)
            .is_some_and(|t| matches!(t, TabItem::NewTab))
        {
            return;
        }

        let mut tabs = tabs;
        tabs.push(TabItem::NewTab);
        let idx = tabs.len() - 1;
        self.open_tabs.set(tabs);
        self.active_tab_index.set(idx);
        self.active_note_path.set(None);
        self.active_note_content.set(String::new());
        self.is_dirty.set(false);
        self.editing_block_id.set(None);
        self.active_page.set(ActivePage::Workspace);
        self.refresh_active_metadata();
        self.normalize_tabs();
    }

    /// Open or focus the GUI Database Schema Builder tab.
    pub fn open_db_builder_tab(&mut self) {
        let mut tabs = (self.open_tabs)();
        if let Some(existing_idx) = tabs.iter().position(|t| matches!(t, TabItem::DbBuilder)) {
            self.select_tab(existing_idx);
            return;
        }
        let active = (self.active_tab_index)().min(tabs.len().saturating_sub(1));
        let idx = if tabs
            .get(active)
            .is_some_and(|t| matches!(t, TabItem::NewTab))
        {
            tabs[active] = TabItem::DbBuilder;
            active
        } else {
            tabs.push(TabItem::DbBuilder);
            tabs.len() - 1
        };
        self.open_tabs.set(tabs);
        self.select_tab(idx);
    }

    /// Open or focus the AI Assistant tab in the tab bar.
    pub fn open_assistant_tab(&mut self) {
        let mut tabs = (self.open_tabs)();
        if let Some(existing_idx) = tabs.iter().position(|t| matches!(t, TabItem::Assistant)) {
            self.select_tab(existing_idx);
            return;
        }
        let active = (self.active_tab_index)().min(tabs.len().saturating_sub(1));
        let idx = if tabs
            .get(active)
            .is_some_and(|t| matches!(t, TabItem::NewTab))
        {
            tabs[active] = TabItem::Assistant;
            active
        } else {
            tabs.push(TabItem::Assistant);
            tabs.len() - 1
        };
        self.open_tabs.set(tabs);
        self.select_tab(idx);
    }

    /// Select an existing tab by index.
    pub fn select_tab(&mut self, idx: usize) {
        let tabs = (self.open_tabs)();
        let Some(tab) = tabs.get(idx).cloned() else {
            return;
        };
        self.active_tab_index.set(idx);
        match tab {
            TabItem::NewTab => {
                self.active_note_path.set(None);
                self.active_note_content.set(String::new());
                self.is_dirty.set(false);
                self.editing_block_id.set(None);
                self.active_page.set(ActivePage::Workspace);
                self.refresh_active_metadata();
            }
            TabItem::Assistant => {
                self.active_page.set(ActivePage::Assistant);
            }
            TabItem::DbBuilder => {
                self.active_page.set(ActivePage::DbBuilder);
            }
            TabItem::Document { rel_path, .. } => {
                self.push_nav_history(&rel_path);
                self.open_note_in_current_tab(rel_path);
            }
        }
        self.normalize_tabs();
    }

    /// Close a tab by index (always keeps at least one NewTab).
    pub fn close_tab(&mut self, idx: usize) {
        let mut tabs = (self.open_tabs)();
        if idx >= tabs.len() {
            return;
        }
        tabs.remove(idx);
        if tabs.is_empty() {
            tabs.push(TabItem::NewTab);
        }
        // Land on the tab that slid into this slot, but never on an empty
        // placeholder while a document tab is still open.
        let mut next_idx = idx.min(tabs.len() - 1);
        if matches!(tabs[next_idx], TabItem::NewTab) {
            if let Some(doc_idx) = tabs
                .iter()
                .position(|t| matches!(t, TabItem::Document { .. }))
            {
                next_idx = doc_idx;
            }
        }
        self.open_tabs.set(tabs);
        self.select_tab(next_idx);
        crate::trim_process_memory();
    }

    /// Record a visited note in the Back/Forward navigation history.
    pub(super) fn push_nav_history(&mut self, rel_path: &std::path::Path) {
        let mut history = (self.nav_history)();
        let curr_idx = (self.nav_index)();
        if let Some(idx) = curr_idx {
            if history.get(idx).is_some_and(|p| p == rel_path) {
                return;
            }
            history.truncate(idx + 1);
        }
        history.push(rel_path.to_path_buf());
        if history.len() > 50 {
            let excess = history.len() - 50;
            history.drain(0..excess);
        }
        let next_idx = history.len() - 1;
        self.nav_history.set(history);
        self.nav_index.set(Some(next_idx));
    }

    pub fn can_go_back(&self) -> bool {
        matches!((self.nav_index)(), Some(idx) if idx > 0)
    }

    pub fn can_go_forward(&self) -> bool {
        let len = (self.nav_history)().len();
        matches!((self.nav_index)(), Some(idx) if idx + 1 < len)
    }

    pub fn go_back(&mut self) {
        let Some(idx) = (self.nav_index)() else {
            return;
        };
        if idx == 0 {
            return;
        }
        let target = (self.nav_history)().get(idx - 1).cloned();
        if let Some(path) = target {
            self.nav_index.set(Some(idx - 1));
            self.open_note_with_history(path, false);
        }
    }

    pub fn go_forward(&mut self) {
        let Some(idx) = (self.nav_index)() else {
            return;
        };
        let target = (self.nav_history)().get(idx + 1).cloned();
        if let Some(path) = target {
            self.nav_index.set(Some(idx + 1));
            self.open_note_with_history(path, false);
        }
    }

    /// Open a document in a brand-new tab without replacing the current tab.
    pub fn open_in_new_tab(&mut self, rel_path: PathBuf) {
        let Some(info) = (self.vault)() else {
            return;
        };
        if !info.root_path.join(&rel_path).is_file() {
            return;
        }
        let mut tabs = (self.open_tabs)();
        if let Some(existing) = tabs
            .iter()
            .position(|t| matches!(t, TabItem::Document { rel_path: p, .. } if p == &rel_path))
        {
            self.select_tab(existing);
            return;
        }
        let title = rel_path
            .file_stem()
            .or_else(|| rel_path.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled")
            .to_string();
        tabs.push(TabItem::Document {
            title,
            rel_path: rel_path.clone(),
        });
        let new_idx = tabs.len() - 1;
        self.open_tabs.set(tabs);
        self.active_tab_index.set(new_idx);
        self.push_nav_history(&rel_path);
        self.open_note_in_current_tab(rel_path);
        self.normalize_tabs();
    }

    /// Duplicate an existing document on disk (`Name 1.ext`, `Name 2.ext`, ...) and open the copy.
    pub fn duplicate_document(&mut self, rel_path: PathBuf) -> bool {
        let Some(info) = (self.vault)() else {
            return false;
        };
        let src_full = info.root_path.join(&rel_path);
        if !src_full.is_file() {
            return false;
        }
        let stem = rel_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled");
        let ext = rel_path.extension().and_then(|s| s.to_str()).unwrap_or("");
        let parent = rel_path.parent().map(PathBuf::from).unwrap_or_default();

        let mut counter = 1usize;
        let dest_rel = loop {
            let candidate_name = if ext.is_empty() {
                format!("{stem} {counter}")
            } else {
                format!("{stem} {counter}.{ext}")
            };
            let cand = if parent.as_os_str().is_empty() {
                PathBuf::from(&candidate_name)
            } else {
                parent.join(&candidate_name)
            };
            if !info.root_path.join(&cand).exists() {
                break cand;
            }
            counter += 1;
        };

        let dest_full = info.root_path.join(&dest_rel);
        if let Err(err) = std::fs::copy(&src_full, &dest_full) {
            self.notify(format!("Could not copy file: {err}"));
            return false;
        }
        if let Some(database) = (self.db)() {
            let _ = database.rebuild_index(&info.root_path);
            self.vault_stats.set(database.stats().unwrap_or_default());
        }
        self.refresh_tree();
        self.open_note(dest_rel);
        true
    }

    /// Copy text to the OS clipboard reliably, with WebView clipboard API fallback.
    pub fn copy_to_clipboard(text: &str) {
        #[cfg(target_os = "windows")]
        {
            use std::io::Write;
            use std::os::windows::process::CommandExt;
            use std::process::{Command, Stdio};
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            if let Ok(mut child) = Command::new("clip")
                .stdin(Stdio::piped())
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                let _ = child.wait();
            }
        }
        #[cfg(target_os = "macos")]
        {
            use std::io::Write;
            use std::process::{Command, Stdio};
            if let Ok(mut child) = Command::new("pbcopy").stdin(Stdio::piped()).spawn() {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                let _ = child.wait();
            }
        }
        #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
        {
            use std::io::Write;
            use std::process::{Command, Stdio};
            let cmd = Command::new("wl-copy")
                .stdin(Stdio::piped())
                .spawn()
                .or_else(|_| {
                    Command::new("xclip")
                        .args(["-selection", "clipboard"])
                        .stdin(Stdio::piped())
                        .spawn()
                });
            if let Ok(mut child) = cmd {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                let _ = child.wait();
            }
        }
        if let Ok(json_text) = serde_json::to_string(text) {
            let _ = dioxus::document::eval(&format!(
                "navigator.clipboard && navigator.clipboard.writeText({json_text}).catch(() => {{}});"
            ));
        }
    }

    /// Read plain text from the OS clipboard.
    pub fn read_from_clipboard() -> Option<String> {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            use std::process::Command;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let out = Command::new("powershell")
                .args(["-NoProfile", "-Command", "Get-Clipboard -Raw"])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .ok()?;
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout).to_string();
                let trimmed = text.strip_suffix("\r\n").or_else(|| text.strip_suffix('\n')).unwrap_or(&text);
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
            None
        }
        #[cfg(target_os = "macos")]
        {
            let out = std::process::Command::new("pbpaste").output().ok()?;
            if out.status.success() {
                return Some(String::from_utf8_lossy(&out.stdout).to_string());
            }
            None
        }
        #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
        {
            let out = std::process::Command::new("wl-paste")
                .arg("-n")
                .output()
                .or_else(|_| {
                    std::process::Command::new("xclip")
                        .args(["-o", "-selection", "clipboard"])
                        .output()
                })
                .ok()?;
            if out.status.success() {
                return Some(String::from_utf8_lossy(&out.stdout).to_string());
            }
            None
        }
    }

    /// Perform Cut, Copy, Paste, or Select All across focused inputs, CodeMirror, or active note.
    pub fn perform_edit_action(&mut self, action: &str) {
        match action {
            "copy" | "cut" => {
                let is_cut = action == "cut";
                let mut st = *self;
                spawn(async move {
                    let mut eval = dioxus::document::eval(&format!(
                        r#"
                        const isCut = {is_cut};
                        const active = document.activeElement;
                        const contextTarget = window.__orynthiaContextTarget;
                        const el = active instanceof Element && active.closest('[role="menu"]') && contextTarget?.isConnected
                            ? contextTarget
                            : active;
                        let selected = '';
                        if (el && (el.tagName === 'TEXTAREA' || (el.tagName === 'INPUT' && typeof el.selectionStart === 'number'))) {{
                            const start = el.selectionStart ?? 0;
                            const end = el.selectionEnd ?? 0;
                            if (end > start) {{
                                selected = el.value.slice(start, end);
                                if (isCut && !el.readOnly && !el.disabled) {{
                                    el.focus({{ preventScroll: true }});
                                    el.setRangeText('', start, end, 'start');
                                    el.dispatchEvent(new Event('input', {{ bubbles: true }}));
                                }}
                            }}
                        }} else {{
                            selected = window.getSelection ? window.getSelection().toString() : '';
                            if (isCut) {{
                                document.execCommand && document.execCommand('cut');
                            }} else {{
                                document.execCommand && document.execCommand('copy');
                            }}
                        }}
                        dioxus.send(selected);
                        "#
                    ));
                    if let Ok(text) = eval.recv::<String>().await {
                        if !text.is_empty() {
                            Self::copy_to_clipboard(&text);
                            if is_cut {
                                st.delete_selected_note_lines().await;
                            }
                        }
                    }
                });
            }
            "paste" => {
                let Some(clip) = Self::read_from_clipboard() else {
                    return;
                };
                let Ok(json_clip) = serde_json::to_string(&clip) else {
                    return;
                };
                let mut content_sig = self.active_note_content;
                let mut dirty_sig = self.is_dirty;
                let active_note_exists = (self.active_note_path)().is_some();
                let editable = (self.active_doc_editable)();
                spawn(async move {
                    let mut eval = dioxus::document::eval(&format!(
                        r#"
                        const text = {json_clip};
                        const active = document.activeElement;
                        const contextTarget = window.__orynthiaContextTarget;
                        const el = active instanceof Element && active.closest('[role="menu"]') && contextTarget?.isConnected
                            ? contextTarget
                            : active;
                        if (el && (el.tagName === 'TEXTAREA' || (el.tagName === 'INPUT' && typeof el.selectionStart === 'number')) && !el.readOnly && !el.disabled) {{
                            el.focus({{ preventScroll: true }});
                            const start = el.selectionStart ?? el.value.length;
                            const end = el.selectionEnd ?? el.value.length;
                            el.setRangeText(text, start, end, 'end');
                            el.dispatchEvent(new Event('input', {{ bubbles: true }}));
                            dioxus.send(true);
                        }} else if (el && (el.isContentEditable || el.closest?.('.cm-content'))) {{
                            document.execCommand && document.execCommand('insertText', false, text);
                            dioxus.send(true);
                        }} else {{
                            dioxus.send(false);
                        }}
                        "#
                    ));
                    let handled = eval.recv::<bool>().await.unwrap_or(false);
                    if !handled && active_note_exists && editable {
                        let mut cur = content_sig();
                        if !cur.is_empty() && !cur.ends_with('\n') {
                            cur.push('\n');
                        }
                        cur.push_str(&clip);
                        content_sig.set(cur);
                        dirty_sig.set(true);
                    }
                });
            }
            "select_all" => {
                let _ = dioxus::document::eval(
                    r#"
                    const active = document.activeElement;
                    const contextTarget = window.__orynthiaContextTarget;
                    const el = active instanceof Element && active.closest('[role="menu"]') && contextTarget?.isConnected
                        ? contextTarget
                        : active;
                    if (el && (el.tagName === 'TEXTAREA' || (el.tagName === 'INPUT' && el.select))) {
                        el.focus({ preventScroll: true });
                        el.select();
                    } else if (el && (el.isContentEditable || el.closest?.('.cm-content'))) {
                        el.focus({ preventScroll: true });
                        document.execCommand && document.execCommand('selectAll');
                    } else {
                        const noteEl = document.querySelector('[data-print-note="true"]');
                        const sel = window.getSelection && window.getSelection();
                        if (noteEl && sel) {
                            const range = document.createRange();
                            range.selectNodeContents(noteEl);
                            sel.removeAllRanges();
                            sel.addRange(range);
                        } else {
                            document.execCommand && document.execCommand('selectAll');
                        }
                    }
                    "#,
                );
            }
            "bold" | "italic" => {
                let (prefix, suffix) = if action == "bold" {
                    ("**", "**")
                } else {
                    ("*", "*")
                };
                let Ok(prefix) = serde_json::to_string(prefix) else {
                    return;
                };
                let Ok(suffix) = serde_json::to_string(suffix) else {
                    return;
                };
                let _ = dioxus::document::eval(&format!(
                    r#"
                    const active = document.activeElement;
                    const contextTarget = window.__orynthiaContextTarget;
                    const el = active instanceof Element && active.closest('[role="menu"]') && contextTarget?.isConnected
                        ? contextTarget
                        : active;
                    if (el && el.tagName === 'TEXTAREA' && !el.readOnly && !el.disabled) {{
                        const start = el.selectionStart ?? el.value.length;
                        const end = el.selectionEnd ?? el.value.length;
                        const selected = el.value.slice(start, end);
                        el.focus({{ preventScroll: true }});
                        el.setRangeText({prefix} + selected + {suffix}, start, end, 'end');
                        const selectionStart = start + {prefix}.length;
                        const selectionEnd = selectionStart + selected.length;
                        el.setSelectionRange(selectionStart, selectionEnd);
                        el.dispatchEvent(new Event('input', {{ bubbles: true }}));
                    }}
                    "#
                ));
            }
            "undo" => {
                self.undo_note();
            }
            "redo" => {
                self.redo_note();
            }
            _ => {}
        }
    }

    /// Push a deflate-compressed snapshot of `active_note_content` onto the note undo stack.
    pub fn push_note_undo(&mut self) {
        let cur = (self.active_note_content)();
        let compressed = orynthia_core::compress_text(&cur);
        let mut stack = self.note_undo_stack.write();
        if stack.last().is_some_and(|last| last == &compressed) {
            return;
        }
        if stack.len() >= 40 {
            stack.remove(0);
        }
        stack.push(compressed);
        self.note_redo_stack.write().clear();
    }

    /// Undo the last edit to `active_note_content`.
    pub fn undo_note(&mut self) {
        if !(self.active_doc_editable)() {
            return;
        }
        let prev = { self.note_undo_stack.write().pop() };
        if let Some(prev_bytes) = prev {
            if let Some(prev_content) = orynthia_core::decompress_text(&prev_bytes) {
                let cur = (self.active_note_content)();
                let mut redo = self.note_redo_stack.write();
                if redo.len() >= 40 {
                    redo.remove(0);
                }
                redo.push(orynthia_core::compress_text(&cur));
                drop(redo);
                self.active_note_content.set(prev_content);
                self.is_dirty.set(true);
            }
        } else {
            let _ = dioxus::document::eval(
                "document.execCommand && document.execCommand('undo');",
            );
        }
    }

    /// Redo the last undone edit to `active_note_content`.
    pub fn redo_note(&mut self) {
        if !(self.active_doc_editable)() {
            return;
        }
        let next = { self.note_redo_stack.write().pop() };
        if let Some(next_bytes) = next {
            if let Some(next_content) = orynthia_core::decompress_text(&next_bytes) {
                let cur = (self.active_note_content)();
                self.note_undo_stack
                    .write()
                    .push(orynthia_core::compress_text(&cur));
                self.active_note_content.set(next_content);
                self.is_dirty.set(true);
            }
        } else {
            let _ = dioxus::document::eval(
                "document.execCommand && document.execCommand('redo');",
            );
        }
    }

    /// Delete lines covered by a non-collapsed DOM selection inside the Live Preview page.
    pub async fn delete_selected_note_lines(&mut self) {
        if !(self.active_doc_editable)() {
            return;
        }
        let mut eval = dioxus::document::eval(
            r#"
            const el = document.activeElement;
            if (el && (el.tagName === 'TEXTAREA' || el.tagName === 'INPUT' || el.isContentEditable || el.closest?.('.cm-content'))) {
                dioxus.send(null);
                return;
            }
            const sel = window.getSelection && window.getSelection();
            if (!sel || sel.rangeCount === 0 || sel.isCollapsed) {
                dioxus.send(null);
                return;
            }
            const noteEl = document.querySelector('[data-print-note="true"]');
            if (!noteEl) {
                dioxus.send(null);
                return;
            }
            const range = sel.getRangeAt(0);
            if (!noteEl.contains(range.startContainer) && !noteEl.contains(range.endContainer)) {
                dioxus.send(null);
                return;
            }
            const findIdx = (node) => {
                let cur = node.nodeType === 1 ? node : node.parentElement;
                while (cur && cur !== noteEl) {
                    if (cur.hasAttribute && cur.hasAttribute('data-line-idx')) {
                        return parseInt(cur.getAttribute('data-line-idx'), 10);
                    }
                    cur = cur.parentElement;
                }
                return null;
            };
            let startIdx = findIdx(range.startContainer);
            let endIdx = findIdx(range.endContainer);
            const allLineEls = noteEl.querySelectorAll('[data-line-idx]');
            if (startIdx === null && allLineEls.length > 0) startIdx = 0;
            if (endIdx === null && allLineEls.length > 0) {
                const last = allLineEls[allLineEls.length - 1];
                endIdx = parseInt(last.getAttribute('data-line-idx'), 10);
            }
            const selectedText = sel.toString();
            sel.removeAllRanges();
            dioxus.send({ start: startIdx, end: endIdx, text: selectedText });
            "#,
        );
        #[derive(serde::Deserialize)]
        struct SelRange {
            start: Option<usize>,
            end: Option<usize>,
            text: String,
        }
        let Ok(Some(sel)) = eval.recv::<Option<SelRange>>().await else {
            return;
        };
        if sel.text.is_empty() {
            return;
        }
        let content = (self.active_note_content)();
        let (fm_raw, body) = if let Some(after) = content
            .strip_prefix("---\r\n")
            .or_else(|| content.strip_prefix("---\n"))
        {
            if let Some(end_idx) = after.find("\n---") {
                let split_at = (content.len() - after.len()) + end_idx + 4;
                let rest = &content[split_at..];
                let nl = if rest.starts_with("\r\n") {
                    2
                } else if rest.starts_with('\n') {
                    1
                } else {
                    0
                };
                (&content[..split_at + nl], &content[split_at + nl..])
            } else {
                ("", content.as_str())
            }
        } else {
            ("", content.as_str())
        };

        self.push_note_undo();
        let mut lines: Vec<String> = body
            .split('\n')
            .map(|s| s.trim_end_matches('\r').to_string())
            .collect();
        if lines.is_empty() {
            return;
        }
        if let (Some(s), Some(e)) = (sel.start, sel.end) {
            let lo = s.min(e).min(lines.len() - 1);
            let hi = s.max(e).min(lines.len() - 1);
            if lo == 0 && hi == lines.len() - 1 && sel.text.lines().count() >= lines.len().saturating_sub(1) {
                lines.clear();
            } else if lo == hi {
                if let Some(pos) = lines[lo].find(sel.text.trim()) {
                    let t = sel.text.trim();
                    lines[lo].replace_range(pos..pos + t.len(), "");
                } else {
                    lines.remove(lo);
                }
            } else {
                lines.drain(lo..=hi);
            }
        }
        let new_body = lines.join("\n");
        self.active_note_content.set(format!("{fm_raw}{new_body}"));
        self.is_dirty.set(true);
    }

    /// Adjust editor font size within `12..=28` px.
    pub fn adjust_font_size(&mut self, delta: i32) {
        let cur = (self.editor_font_size)() as i32;
        let next = (cur + delta).clamp(12, 28) as u32;
        self.editor_font_size.set(next);
        self.save_app_setting("editor_font_size", &next.to_string());
        self.notify(format!("Font size: {next}px"));
    }

    /// Reset editor font size to default (`16px`).
    pub fn reset_font_size(&mut self) {
        self.editor_font_size.set(16);
        self.save_app_setting("editor_font_size", "16");
        self.notify("Font size reset to 16px");
    }

    /// Open (or re-focus) the in-note Find / Find & Replace bar, seeding with any selected text.
    pub fn open_find_in_note(&mut self, with_replace: bool) {
        if (self.active_note_path)().is_none() {
            return;
        }
        self.find_in_note_open.set(true);
        if with_replace {
            self.find_replace_open.set(true);
        }
        let next_seq = (self.find_focus_seq)().wrapping_add(1);
        self.find_focus_seq.set(next_seq);

        let mut query_sig = self.find_in_note_query;
        let mut idx_sig = self.find_in_note_index;
        spawn(async move {
            let mut eval = dioxus::document::eval(
                r#"
                let selected = '';
                const el = document.activeElement;
                if (el && (el.tagName === 'TEXTAREA' || (el.tagName === 'INPUT' && typeof el.selectionStart === 'number'))) {
                    const start = el.selectionStart ?? 0;
                    const end = el.selectionEnd ?? 0;
                    if (end > start) {
                        selected = el.value.slice(start, end);
                    }
                } else if (window.getSelection) {
                    selected = window.getSelection().toString();
                }
                dioxus.send(selected.split('\n')[0].trim());
                "#,
            );
            if let Ok(sel) = eval.recv::<String>().await {
                if !sel.is_empty() && sel.len() <= 120 {
                    idx_sig.set(0);
                    query_sig.set(sel);
                }
            }
        });
    }

}