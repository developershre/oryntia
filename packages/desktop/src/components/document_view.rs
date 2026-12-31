use dioxus::prelude::*;
use orynthia_core::canvas::{
    edge_svg_path, smooth_svg_path, ArrowKind, CanvasDocument, CanvasNode, CanvasNodeKind, Rect,
    Vec2, VectorShape,
};
use orynthia_core::{
    parse_document_blocks, BlockKind, DocumentBlock, DocumentKind, InlineSpan, YamlEntry,
};
use ui::components::ui::alert::{Alert, AlertDescription};
use ui::components::ui::badge::{Badge, BadgeVariant};
use ui::components::ui::checkbox::Checkbox;
use ui::components::ui::scroll_area::{ScrollArea, ScrollAreaOrientation, ScrollAreaViewport};
use ui::components::ui::separator::Separator;
use ui::icons::{
    CalendarIcon, CloseIcon, HelpCircleIcon, InfoIcon, PencilIcon, PlusIcon, SquareCheckIcon,
    StarIcon, TagIcon,
};

use crate::components::{MediaViewer, PdfViewer};
use crate::editor::{
    EditorConfig as CmEditorConfig, EditorContextMenu, EditorMode as CmEditorMode, MarkdownEditor,
};
use crate::state::{EditorMode, LeftPanel, WorkspaceState};

/// Renders the active document in Obsidian-style Live Preview, Source, or Split mode.
#[component]
pub fn DocumentView() -> Element {
    let mut state = use_context::<WorkspaceState>();
    let doc_kind = (state.active_doc_kind)();
    if doc_kind == DocumentKind::Pdf {
        return rsx! { PdfViewer {} };
    }
    if doc_kind.is_media() {
        return rsx! { MediaViewer {} };
    }
    let mode = (state.editor_mode)();
    let editable = (state.active_doc_editable)();
    let content = (state.active_note_content)();
    let font_size = (state.editor_font_size)();
    let line_width = (state.editor_line_width)();
    let active_note = (state.active_note_path)();
    let page_title = {
        let (fm_raw, _, _) = split_frontmatter_and_body(&content);
        let fm_title = parse_frontmatter_props(&fm_raw)
            .into_iter()
            .find_map(|p| {
                if p.key.eq_ignore_ascii_case("title") {
                    match p.value {
                        YamlPropValue::Text(t) if !t.trim().is_empty() => Some(t),
                        _ => None,
                    }
                } else {
                    None
                }
            });
        fm_title.unwrap_or_else(|| {
            active_note
                .as_ref()
                .and_then(|p| p.file_stem())
                .and_then(|s| s.to_str())
                .unwrap_or("Untitled")
                .to_string()
        })
    };
    let width_style = if line_width == 0 {
        "max-width: 100%;".to_string()
    } else {
        format!("max-width: {line_width}px;")
    };

    let mut editing_line = use_signal(|| Option::<usize>::None);
    let last_undo_at = use_hook(|| {
        std::rc::Rc::new(std::cell::Cell::new(Option::<std::time::Instant>::None))
    });
    let mut preview_ctx_pos = use_signal(|| Option::<(f64, f64)>::None);
    let mut selected_blocks = use_signal(|| Option::<(usize, usize)>::None);
    let mut last_cursor_block = use_signal(|| Option::<usize>::None);
    let mut prev_note_for_sel = use_signal(|| active_note.clone());
    if prev_note_for_sel() != active_note {
        prev_note_for_sel.set(active_note.clone());
        selected_blocks.set(None);
        last_cursor_block.set(None);
    }

    if active_note.is_some() && content.trim().is_empty() && editing_line().is_none() {
        editing_line.set(Some(0));
    }

    let blocks_memo = use_memo(move || {
        let k = (state.active_doc_kind)();
        let m = (state.editor_mode)();
        let ed = (state.active_doc_editable)();
        if ed && m == EditorMode::Source {
            return Vec::new();
        }
        let c = (state.active_note_content)();
        parse_document_blocks(k, &c)
    });
    let blocks = blocks_memo();
    let block_count = blocks.len();
    let block_ranges: Vec<(usize, usize)> =
        blocks.iter().map(|b| (b.raw_start, b.raw_end)).collect();
    let block_ranges_for_ctx = block_ranges.clone();
    let content_len = content.len();

    rsx! {
        div { class: "flex-1 flex min-h-0 overflow-hidden",
            if (mode == EditorMode::Source || mode == EditorMode::Split) && editable {
                div {
                    class: if mode == EditorMode::Split {
                        "w-1/2 h-full border-r border-border flex flex-col min-h-0 overflow-y-auto"
                    } else {
                        "flex-1 h-full flex flex-col min-h-0 overflow-y-auto"
                    },
                    div {
                        style: "max-width: 100%;",
                        class: "w-full px-5 py-4 flex-1 flex flex-col min-h-0",
                        if !page_title.is_empty() {
                            h1 { class: "text-3xl font-bold tracking-tight text-foreground mb-5 select-text",
                                "{page_title}"
                            }
                        }
                        if doc_kind == DocumentKind::Markdown && (mode == EditorMode::Source || mode == EditorMode::Split) {
                            MarkdownEditor {
                                content: content.clone(),
                                doc_id: active_note.as_ref().map(|p| p.display().to_string()),
                                mode: if mode == EditorMode::Split {
                                    CmEditorMode::LivePreview
                                } else {
                                    CmEditorMode::Source
                                },
                                theme: if (state.dark_mode)() {
                                    "dark".to_string()
                                } else {
                                    "light".to_string()
                                },
                                config: CmEditorConfig {
                                    font_size: font_size as u16,
                                    line_wrapping: (state.word_wrap)(),
                                    show_line_numbers: false,
                                    ..Default::default()
                                },
                                on_change: {
                                    let undo_timer = last_undo_at.clone();
                                    move |updated| {
                                        let now = std::time::Instant::now();
                                        let should_snap = undo_timer
                                            .get()
                                            .is_none_or(|t| now.duration_since(t).as_millis() >= 600);
                                        if should_snap {
                                            undo_timer.set(Some(now));
                                            state.push_note_undo();
                                        }
                                        state.active_note_content.set(updated);
                                        state.is_dirty.set(true);
                                    }
                                },
                            }
                        } else {
                            textarea {
                            "data-note-editor": "true",
                            value: "{content}",
                            placeholder: "Start writing...",
                            oncontextmenu: move |e: MouseEvent| {
                                e.prevent_default();
                                e.stop_propagation();
                                let coords = e.client_coordinates();
                                preview_ctx_pos.set(Some((coords.x, coords.y)));
                            },
                            style: "font-size: {font_size}px;",
                            class: if (state.word_wrap)() {
                                "flex-1 w-full min-h-[65vh] resize-none bg-transparent text-foreground font-mono leading-relaxed focus:outline-none placeholder:text-muted-foreground/35 whitespace-pre-wrap"
                            } else {
                                "flex-1 w-full min-h-[65vh] resize-none bg-transparent text-foreground font-mono leading-relaxed focus:outline-none placeholder:text-muted-foreground/35 whitespace-pre overflow-x-auto"
                            },
                            oninput: move |e| {
                                state.push_note_undo();
                                state.active_note_content.set(e.value());
                                state.is_dirty.set(true);
                            },
                            onkeydown: move |e: KeyboardEvent| {
                                let ctrl = e.modifiers().ctrl() || e.modifiers().meta();
                                if e.key() == Key::Tab {
                                    e.prevent_default();
                                    let _ = document::eval(
                                        r#"
                                        const ta = document.activeElement;
                                        if (ta && ta.tagName === 'TEXTAREA') {
                                            const s = ta.selectionStart ?? 0;
                                            const end = ta.selectionEnd ?? 0;
                                            ta.setRangeText('  ', s, end, 'end');
                                            ta.dispatchEvent(new Event('input', { bubbles: true }));
                                        }
                                        "#,
                                    );
                                } else if ctrl {
                                    if let Key::Character(ref ch) = e.key() {
                                        if ch.eq_ignore_ascii_case("b") {
                                            e.prevent_default();
                                            let _ = document::eval(
                                                r#"
                                                const ta = document.activeElement;
                                                if (ta && ta.tagName === 'TEXTAREA') {
                                                    const s = ta.selectionStart ?? 0;
                                                    const end = ta.selectionEnd ?? 0;
                                                    const sel = ta.value.slice(s, end);
                                                    ta.setRangeText('**' + sel + '**', s, end, 'select');
                                                    ta.dispatchEvent(new Event('input', { bubbles: true }));
                                                }
                                                "#,
                                            );
                                        } else if ch.eq_ignore_ascii_case("i") {
                                            e.prevent_default();
                                            let _ = document::eval(
                                                r#"
                                                const ta = document.activeElement;
                                                if (ta && ta.tagName === 'TEXTAREA') {
                                                    const s = ta.selectionStart ?? 0;
                                                    const end = ta.selectionEnd ?? 0;
                                                    const sel = ta.value.slice(s, end);
                                                    ta.setRangeText('*' + sel + '*', s, end, 'select');
                                                    ta.dispatchEvent(new Event('input', { bubbles: true }));
                                                }
                                                "#,
                                            );
                                        }
                                    }
                                }
                            },
                        }
                        }
                    }
                }
            }

            if mode == EditorMode::Hybrid || mode == EditorMode::Split || !editable {
                ScrollArea {
                    orientation: ScrollAreaOrientation::Vertical,
                    class: if mode == EditorMode::Split && editable {
                        "w-1/2 h-full min-h-0"
                    } else {
                        "flex-1 h-full min-h-0"
                    },
                    ScrollAreaViewport { class: "gpu-layer h-full w-full overflow-y-auto overflow-x-hidden focus:outline-none focus-visible:outline-none focus-visible:ring-0",
                        div {
                            "data-print-note": "true",
                            tabindex: 0,
                            style: "{width_style} font-size: {font_size}px;",
                            class: "px-6 py-5 mx-auto min-h-full w-full min-w-0 flex flex-col break-words [overflow-wrap:anywhere] select-text outline-none",
                            onkeydown: move |e: KeyboardEvent| {
                                if !editable || (state.editing_block_id)().is_some() {
                                    return;
                                }
                                let shift = e.modifiers().shift();
                                let ctrl = e.modifiers().ctrl() || e.modifiers().meta();
                                match e.key() {
                                    Key::ArrowDown | Key::ArrowUp if shift && block_count > 0 => {
                                        e.prevent_default();
                                        let is_down = e.key() == Key::ArrowDown;
                                        let (anchor, focus) = selected_blocks().unwrap_or_else(|| {
                                            let c = last_cursor_block()
                                                .unwrap_or(0)
                                                .min(block_count.saturating_sub(1));
                                            (c, c)
                                        });
                                        let new_focus = if is_down {
                                            (focus + 1).min(block_count - 1)
                                        } else {
                                            focus.saturating_sub(1)
                                        };
                                        selected_blocks.set(Some((anchor, new_focus)));
                                    }
                                    Key::ArrowDown | Key::ArrowUp if !shift && block_count > 0 => {
                                        e.prevent_default();
                                        let is_down = e.key() == Key::ArrowDown;
                                        let cur = selected_blocks()
                                            .map(|(_, f)| f)
                                            .or_else(|| last_cursor_block())
                                            .unwrap_or(0)
                                            .min(block_count - 1);
                                        let next = if is_down {
                                            (cur + 1).min(block_count - 1)
                                        } else {
                                            cur.saturating_sub(1)
                                        };
                                        selected_blocks.set(None);
                                        last_cursor_block.set(Some(next));
                                    }
                                    Key::Home | Key::End if shift && block_count > 0 => {
                                        e.prevent_default();
                                        let anchor = selected_blocks()
                                            .map(|(a, _)| a)
                                            .or_else(|| last_cursor_block())
                                            .unwrap_or(0)
                                            .min(block_count - 1);
                                        let focus = if e.key() == Key::Home {
                                            0
                                        } else {
                                            block_count - 1
                                        };
                                        selected_blocks.set(Some((anchor, focus)));
                                    }
                                    Key::Escape => {
                                        selected_blocks.set(None);
                                    }
                                    Key::Enter if !shift && !ctrl && block_count > 0 => {
                                        let target_idx = selected_blocks()
                                            .map(|(a, f)| a.min(f))
                                            .or_else(|| last_cursor_block())
                                            .unwrap_or(0)
                                            .min(block_count - 1);
                                        if let Some(&(s, end_pos)) = block_ranges.get(target_idx) {
                                            e.prevent_default();
                                            selected_blocks.set(None);
                                            let cur = (state.active_note_content)();
                                            let raw = cur
                                                .get(clamp_char_boundary(&cur, s)..clamp_char_boundary(&cur, end_pos))
                                                .unwrap_or("")
                                                .to_string();
                                            state.start_editing_block(target_idx, s, end_pos, raw);
                                        }
                                    }
                                    Key::Tab if selected_blocks().is_some() => {
                                        if let Some((a, f)) = selected_blocks() {
                                            e.prevent_default();
                                            let lo = a.min(f);
                                            let hi = a.max(f);
                                            if let (Some(&(s, _)), Some(&(_, end_pos))) =
                                                (block_ranges.get(lo), block_ranges.get(hi))
                                            {
                                                state.push_note_undo();
                                                let cur = (state.active_note_content)();
                                                let updated = indent_content_range(&cur, s, end_pos, shift);
                                                state.active_note_content.set(updated);
                                                state.is_dirty.set(true);
                                            }
                                        }
                                    }
                                    Key::Character(ref ch) if ctrl && ch.eq_ignore_ascii_case("a") && block_count > 0 => {
                                        e.prevent_default();
                                        selected_blocks.set(Some((0, block_count - 1)));
                                    }
                                    Key::Character(ref ch) if ctrl && ch.eq_ignore_ascii_case("c") => {
                                        if let Some((a, f)) = selected_blocks() {
                                            e.prevent_default();
                                            let lo = a.min(f);
                                            let hi = a.max(f);
                                            if let (Some(&(s, _)), Some(&(_, end_pos))) =
                                                (block_ranges.get(lo), block_ranges.get(hi))
                                            {
                                                let cur = (state.active_note_content)();
                                                let slice = cur
                                                    .get(clamp_char_boundary(&cur, s)..clamp_char_boundary(&cur, end_pos))
                                                    .unwrap_or("");
                                                if let Ok(json) = serde_json::to_string(slice) {
                                                    let _ = document::eval(&format!(
                                                        "navigator.clipboard?.writeText({json});"
                                                    ));
                                                }
                                            }
                                        }
                                    }
                                    Key::Character(ref ch) if ctrl && ch.eq_ignore_ascii_case("x") => {
                                        if let Some((a, f)) = selected_blocks() {
                                            e.prevent_default();
                                            let lo = a.min(f);
                                            let hi = a.max(f);
                                            if let (Some(&(s, _)), Some(&(_, end_pos))) =
                                                (block_ranges.get(lo), block_ranges.get(hi))
                                            {
                                                let cur = (state.active_note_content)();
                                                let slice = cur
                                                    .get(clamp_char_boundary(&cur, s)..clamp_char_boundary(&cur, end_pos))
                                                    .unwrap_or("")
                                                    .to_string();
                                                if let Ok(json) = serde_json::to_string(&slice) {
                                                    let _ = document::eval(&format!(
                                                        "navigator.clipboard?.writeText({json});"
                                                    ));
                                                }
                                                state.push_note_undo();
                                                let updated = delete_content_range(&cur, s, end_pos);
                                                state.active_note_content.set(updated);
                                                state.is_dirty.set(true);
                                            }
                                            selected_blocks.set(None);
                                            last_cursor_block.set(Some(lo.min(block_count.saturating_sub(2))));
                                        }
                                    }
                                    Key::Character(ref ch) if ctrl && ch.eq_ignore_ascii_case("z") => {
                                        e.prevent_default();
                                        if shift {
                                            state.redo_note();
                                        } else {
                                            state.undo_note();
                                        }
                                        selected_blocks.set(None);
                                    }
                                    Key::Character(ref ch) if ctrl && ch.eq_ignore_ascii_case("y") => {
                                        e.prevent_default();
                                        state.redo_note();
                                        selected_blocks.set(None);
                                    }
                                    Key::Character(ref ch)
                                        if ctrl
                                            && (ch.eq_ignore_ascii_case("b")
                                                || ch.eq_ignore_ascii_case("i")
                                                || ch.eq_ignore_ascii_case("k")) =>
                                    {
                                        if let Some((a, f)) = selected_blocks() {
                                            e.prevent_default();
                                            let (prefix, suffix) = if ch.eq_ignore_ascii_case("b") {
                                                ("**", "**")
                                            } else if ch.eq_ignore_ascii_case("i") {
                                                ("*", "*")
                                            } else {
                                                ("`", "`")
                                            };
                                            let lo = a.min(f);
                                            let hi = a.max(f);
                                            if let (Some(&(s, _)), Some(&(_, end_pos))) =
                                                (block_ranges.get(lo), block_ranges.get(hi))
                                            {
                                                state.push_note_undo();
                                                let cur = (state.active_note_content)();
                                                let updated =
                                                    wrap_content_range(&cur, s, end_pos, prefix, suffix);
                                                state.active_note_content.set(updated);
                                                state.is_dirty.set(true);
                                            }
                                        }
                                    }
                                    Key::Backspace | Key::Delete => {
                                        if let Some((a, f)) = selected_blocks() {
                                            e.prevent_default();
                                            let lo = a.min(f);
                                            let hi = a.max(f);
                                            if let (Some(&(del_start, _)), Some(&(_, del_end))) =
                                                (block_ranges.get(lo), block_ranges.get(hi))
                                            {
                                                state.push_note_undo();
                                                let cur = (state.active_note_content)();
                                                let updated = delete_content_range(&cur, del_start, del_end);
                                                state.active_note_content.set(updated);
                                                state.is_dirty.set(true);
                                            }
                                            selected_blocks.set(None);
                                            last_cursor_block.set(Some(lo.min(block_count.saturating_sub(2))));
                                        } else {
                                            let mut st = state;
                                            spawn(async move {
                                                let mut eval = document::eval(
                                                    r#"
                                                    const s = window.getSelection && window.getSelection();
                                                    if (!s || s.isCollapsed || !s.toString().length) {
                                                        dioxus.send(null);
                                                    } else {
                                                        const findBlock = (node) => {
                                                            let el = node && node.nodeType === 1 ? node : node?.parentElement;
                                                            while (el && !el.hasAttribute('data-raw-start')) {
                                                                el = el.parentElement;
                                                            }
                                                            return el;
                                                        };
                                                        const a = findBlock(s.anchorNode);
                                                        const b = findBlock(s.focusNode);
                                                        if (a && b) {
                                                            const aStart = Number(a.getAttribute('data-raw-start'));
                                                            const aEnd = Number(a.getAttribute('data-raw-end'));
                                                            const bStart = Number(b.getAttribute('data-raw-start'));
                                                            const bEnd = Number(b.getAttribute('data-raw-end'));
                                                            const lo = Math.min(aStart, bStart);
                                                            const hi = Math.max(aEnd, bEnd);
                                                            s.removeAllRanges();
                                                            dioxus.send([lo, hi]);
                                                        } else {
                                                            dioxus.send(null);
                                                        }
                                                    }
                                                    "#,
                                                );
                                                if let Ok(Some((del_start, del_end))) =
                                                    eval.recv::<Option<(usize, usize)>>().await
                                                {
                                                    if del_start < del_end {
                                                        st.push_note_undo();
                                                        let cur = (st.active_note_content)();
                                                        let updated =
                                                            delete_content_range(&cur, del_start, del_end);
                                                        st.active_note_content.set(updated);
                                                        st.is_dirty.set(true);
                                                    }
                                                }
                                            });
                                        }
                                    }
                                    _ => {}
                                }
                            },
                            oncontextmenu: move |e: MouseEvent| {
                                if editable && (mode == EditorMode::Hybrid || mode == EditorMode::Split) {
                                    e.prevent_default();
                                    e.stop_propagation();
                                    let coords = e.client_coordinates();
                                    preview_ctx_pos.set(Some((coords.x, coords.y)));
                                }
                            },
                            if !editable {
                                Alert { class: "mb-4 flex items-center justify-between bg-muted/40 px-3.5 py-2.5 text-xs text-muted-foreground",
                                    AlertDescription { class: "text-xs",
                                        "PDF document converted to text preview (read-only)."
                                    }
                                    Badge { variant: BadgeVariant::Outline, class: "text-[10px]", "PDF" }
                                }
                            }

                            if !page_title.is_empty() {
                                h1 { class: "text-3xl font-bold tracking-tight text-foreground mb-5 select-text",
                                    "{page_title}"
                                }
                            }

                            if blocks.is_empty() && editable {
                                textarea {
                                    value: "{content}",
                                    placeholder: "",
                                    style: "font-size: {font_size}px;",
                                    class: "flex-1 w-full min-h-[65vh] resize-none bg-transparent text-foreground leading-relaxed focus:outline-none",
                                    oninput: move |e| {
                                        state.active_note_content.set(e.value());
                                        state.is_dirty.set(true);
                                    },
                                }
                            } else {
                                div { class: "space-y-2.5",
                                    for block in blocks {
                                        BlockItem {
                                            block,
                                            editable,
                                            font_size,
                                            block_count,
                                            selected_blocks,
                                            last_cursor_block,
                                        }
                                    }
                                }
                                if editable {
                                    if (state.editing_block_id)() == Some(block_count) {
                                        div { class: "py-0.5 mt-2",
                                            InlineBlockTextarea {
                                                font_size,
                                                placeholder: "Continue writing...".to_string(),
                                            }
                                        }
                                    } else {
                                        TrailingBlockTrigger {
                                            block_count,
                                            content_len,
                                            ends_with_double_nl: content.is_empty() || content.ends_with("\n\n"),
                                            ends_with_nl: content.ends_with('\n'),
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if let Some((mx, my)) = preview_ctx_pos() {
                EditorContextMenu {
                    x: mx,
                    y: my,
                    on_close: move |_| preview_ctx_pos.set(None),
                    on_wrap: move |(prefix, suffix): (String, String)| {
                        if (state.editing_block_id)().is_some() {
                            let p = serde_json::to_string(&prefix).unwrap_or_default();
                            let s = serde_json::to_string(&suffix).unwrap_or_default();
                            let _ = document::eval(&format!(
                                "const el = document.activeElement; if (el && el.tagName === 'TEXTAREA') {{ const start = el.selectionStart ?? 0; const end = el.selectionEnd ?? 0; const sel = el.value.slice(start, end); el.setRangeText({p} + sel + {s}, start, end, 'select'); el.dispatchEvent(new Event('input', {{ bubbles: true }})); }}"
                            ));
                        } else if let Some((a, f)) = selected_blocks() {
                            let lo = a.min(f);
                            let hi = a.max(f);
                            if let (Some(&(s, _)), Some(&(_, end_pos))) =
                                (block_ranges_for_ctx.get(lo), block_ranges_for_ctx.get(hi))
                            {
                                state.push_note_undo();
                                let cur = (state.active_note_content)();
                                let updated =
                                    wrap_content_range(&cur, s, end_pos, &prefix, &suffix);
                                state.active_note_content.set(updated);
                                state.is_dirty.set(true);
                            }
                        } else {
                            state.push_note_undo();
                            let mut cur = (state.active_note_content)();
                            if !cur.is_empty() && !cur.ends_with('\n') {
                                cur.push('\n');
                            }
                            cur.push_str(&prefix);
                            cur.push_str(&suffix);
                            state.active_note_content.set(cur);
                            state.is_dirty.set(true);
                        }
                    },
                    on_insert: move |snippet: String| {
                        if (state.editing_block_id)().is_some() {
                            let mut draft = (state.editing_block_draft)();
                            draft.push_str(&snippet);
                            state.editing_block_draft.set(draft);
                        } else {
                            state.push_note_undo();
                            let mut cur = (state.active_note_content)();
                            if !cur.is_empty() && !cur.ends_with('\n') {
                                cur.push('\n');
                            }
                            cur.push_str(snippet.trim_start_matches('\n'));
                            state.active_note_content.set(cur);
                            state.is_dirty.set(true);
                        }
                    },
                }
            }
        }
    }
}

#[component]
fn InlineBlockTextarea(
    font_size: u32,
    #[props(default)] match_parent_font_size: bool,
    #[props(default)] placeholder: String,
    #[props(default)] block_count: usize,
    #[props(default)] selected_blocks: Option<Signal<Option<(usize, usize)>>>,
) -> Element {
    let mut state = use_context::<WorkspaceState>();
    let draft = (state.editing_block_draft)();
    let rows = draft.lines().count().max(1);

    rsx! {
        textarea {
            "data-inline-block-editor": "true",
            value: "{draft}",
            rows: "{rows}",
            autofocus: true,
            onmounted: move |evt| async move {
                let _ = evt.set_focus(true).await;
                let _ = document::eval(
                    r#"
                    const input = document.querySelector('[data-inline-block-editor="true"]');
                    if (input) {
                        input.style.height = 'auto';
                        input.style.height = `${input.scrollHeight}px`;
                        input.setSelectionRange(0, 0);
                    }
                    "#,
                );
            },
            placeholder: "{placeholder}",
            style: if match_parent_font_size {
                "font-size: inherit; overflow-y: hidden;"
            } else {
                "font-size: {font_size}px; overflow-y: hidden;"
            },
            class: "block w-full min-h-0 bg-transparent text-foreground outline-none resize-none leading-relaxed font-mono whitespace-pre-wrap break-words placeholder:text-muted-foreground/35",
            oninput: move |e| {
                state.editing_block_draft.set(e.value());
                let _ = document::eval(
                    r#"
                    const input = document.querySelector('[data-inline-block-editor="true"]');
                    if (input) {
                        input.style.height = 'auto';
                        input.style.height = `${input.scrollHeight}px`;
                    }
                    "#,
                );
            },
            onblur: move |_| state.commit_block_edit(),
            onkeydown: move |e: KeyboardEvent| {
                if e.key() == Key::Escape {
                    e.stop_propagation();
                    state.cancel_block_edit();
                } else if e.modifiers().shift()
                    && matches!(e.key(), Key::ArrowUp | Key::ArrowDown)
                    && selected_blocks.is_some()
                    && block_count > 0
                {
                    let is_down = e.key() == Key::ArrowDown;
                    let mut st = state;
                    let mut sel_sig = selected_blocks.unwrap();
                    let cur_block = (state.editing_block_id)();
                    spawn(async move {
                        let mut eval = document::eval(&format!(
                            r#"
                            const el = document.querySelector('[data-inline-block-editor="true"]');
                            if (!el) {{ dioxus.send(false); }}
                            else {{
                                const pos = el.selectionStart ?? 0;
                                const val = el.value || '';
                                const atBoundary = {is_down} ? !val.slice(pos).includes('\n') : !val.slice(0, pos).includes('\n');
                                dioxus.send(atBoundary);
                            }}
                            "#
                        ));
                        if eval.recv::<bool>().await.unwrap_or(false) {
                            if let Some(cur) = cur_block {
                                st.commit_block_edit();
                                let next = if is_down {
                                    (cur + 1).min(block_count.saturating_sub(1))
                                } else {
                                    cur.saturating_sub(1)
                                };
                                sel_sig.set(Some((cur, next)));
                                let _ = document::eval(
                                    "document.querySelector('[data-print-note=\"true\"]')?.focus();",
                                );
                            }
                        }
                    });
                } else if (state.keybindings)()
                    .matches(crate::keybindings::ShortcutAction::CommitBlockEdit, &e)
                {
                    e.stop_propagation();
                    state.commit_block_edit();
                }
            },
        }
    }
}

#[component]
fn TrailingBlockTrigger(
    block_count: usize,
    content_len: usize,
    ends_with_double_nl: bool,
    ends_with_nl: bool,
) -> Element {
    let mut state = use_context::<WorkspaceState>();

    rsx! {
        div {
            class: "flex-1 min-h-[220px] cursor-text",
            onclick: move |_| {
                if !ends_with_double_nl {
                    let mut updated = (state.active_note_content)();
                    updated.push_str(if ends_with_nl { "\n" } else { "\n\n" });
                    let new_len = updated.len();
                    state.active_note_content.set(updated);
                    state.start_editing_block(block_count, new_len, new_len, String::new());
                } else {
                    state.start_editing_block(block_count, content_len, content_len, String::new());
                }
            },
        }
    }
}

#[component]
fn BlockItem(
    block: DocumentBlock,
    editable: bool,
    font_size: u32,
    block_count: usize,
    mut selected_blocks: Signal<Option<(usize, usize)>>,
    mut last_cursor_block: Signal<Option<usize>>,
) -> Element {
    let state = use_context::<WorkspaceState>();
    let is_editing = (state.editing_block_id)() == Some(block.id);
    let is_editing_whole_block = is_editing
        && is_whole_block_edit(block.raw_start, &block.raw, (state.editing_block_range)());
    let is_selected = selected_blocks().is_some_and(|(a, f)| {
        let lo = a.min(f);
        let hi = a.max(f);
        block.id >= lo && block.id <= hi
    });

    if is_editing_whole_block {
        return rsx! {
            div { class: "py-0.5",
                InlineBlockTextarea {
                    font_size,
                    block_count,
                    selected_blocks: Some(selected_blocks),
                }
            }
        };
    }

    let raw_for_click = block.raw.clone();
    let block_id = block.id;
    let start = block.raw_start;
    let end = block.raw_end;

    rsx! {
        div {
            "data-line-idx": "{block_id}",
            "data-raw-start": "{start}",
            "data-raw-end": "{end}",
            class: match (editable, is_selected) {
                (true, true) => "doc-block group relative py-0.5 cursor-text bg-primary/15 ring-1 ring-primary/40 rounded-sm px-1 -mx-1",
                (true, false) => "doc-block group relative py-0.5 cursor-text",
                (false, true) => "doc-block py-0.5 bg-primary/15 ring-1 ring-primary/40 rounded-sm px-1 -mx-1",
                (false, false) => "doc-block py-0.5",
            },
            onclick: move |e: MouseEvent| {
                if editable {
                    if e.modifiers().shift() {
                        e.stop_propagation();
                        let anchor = last_cursor_block()
                            .or_else(|| selected_blocks().map(|(a, _)| a))
                            .unwrap_or(block_id);
                        selected_blocks.set(Some((anchor, block_id)));
                        last_cursor_block.set(Some(block_id));
                        let _ = document::eval(
                            "document.querySelector('[data-print-note=\"true\"]')?.focus();",
                        );
                        return;
                    }
                    selected_blocks.set(None);
                    last_cursor_block.set(Some(block_id));
                    let mut st = state;
                    let raw_c = raw_for_click.clone();
                    spawn(async move {
                        let mut eval = document::eval(
                            "const s = window.getSelection && window.getSelection(); dioxus.send(Boolean(s && !s.isCollapsed && s.toString().length > 0));",
                        );
                        let has_selection = eval.recv::<bool>().await.unwrap_or(false);
                        if !has_selection {
                            st.start_editing_block(block_id, start, end, raw_c);
                        }
                    });
                }
            },
            {render_block_preview(&block, state, editable, font_size)}
        }
    }
}

fn clamp_char_boundary(s: &str, idx: usize) -> usize {
    let mut i = idx.min(s.len());
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn delete_content_range(content: &str, start: usize, end: usize) -> String {
    let mut s = clamp_char_boundary(content, start);
    let mut e = clamp_char_boundary(content, end).max(s);
    if s == 0 || content[..s].ends_with('\n') {
        if content[e..].starts_with("\r\n") {
            e += 2;
        } else if content[e..].starts_with('\n') {
            e += 1;
        } else if s > 0 && e == content.len() {
            if content[..s].ends_with("\r\n") {
                s -= 2;
            } else if content[..s].ends_with('\n') {
                s -= 1;
            }
        }
    }
    let mut out = String::with_capacity(content.len().saturating_sub(e - s));
    out.push_str(&content[..s]);
    out.push_str(&content[e..]);
    out
}

fn wrap_content_range(
    content: &str,
    start: usize,
    end: usize,
    prefix: &str,
    suffix: &str,
) -> String {
    let s = clamp_char_boundary(content, start);
    let e = clamp_char_boundary(content, end).max(s);
    let selected = content[s..e].trim_end_matches(['\r', '\n']);
    let trailing = &content[s + selected.len()..e];
    let mut out = String::with_capacity(content.len() + prefix.len() + suffix.len());
    out.push_str(&content[..s]);
    out.push_str(prefix);
    out.push_str(selected);
    out.push_str(suffix);
    out.push_str(trailing);
    out.push_str(&content[e..]);
    out
}

fn indent_content_range(content: &str, start: usize, end: usize, outdent: bool) -> String {
    let s = clamp_char_boundary(content, start);
    let e = clamp_char_boundary(content, end).max(s);
    let mut out = String::with_capacity(content.len() + 16);
    out.push_str(&content[..s]);
    for line in content[s..e].split_inclusive('\n') {
        if outdent {
            if let Some(rest) = line.strip_prefix("  ") {
                out.push_str(rest);
            } else if let Some(rest) = line.strip_prefix('\t') {
                out.push_str(rest);
            } else if let Some(rest) = line.strip_prefix(' ') {
                out.push_str(rest);
            } else {
                out.push_str(line);
            }
        } else {
            out.push_str("  ");
            out.push_str(line);
        }
    }
    out.push_str(&content[e..]);
    out
}

fn is_whole_block_edit(
    block_start: usize,
    block_raw: &str,
    editing_range: (usize, usize),
) -> bool {
    let editable_end = block_start + block_raw.trim_end_matches(['\r', '\n']).len();
    editing_range == (block_start, editable_end)
}

fn markdown_list_item_line_ranges(raw: &str, raw_start: usize) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut offset = 0;
    for raw_line in raw.split_inclusive('\n') {
        let line = raw_line.trim_end_matches(['\r', '\n']);
        let marker = line.trim_start();
        let bytes = marker.as_bytes();
        let is_item = if bytes
            .first()
            .is_some_and(|byte| matches!(*byte, b'-' | b'+' | b'*'))
        {
            bytes.get(1) == Some(&b' ')
        } else if bytes.first().is_some_and(u8::is_ascii_digit) {
            let digits = bytes
                .iter()
                .take_while(|byte| byte.is_ascii_digit())
                .count();
            digits > 0
                && bytes
                    .get(digits)
                    .is_some_and(|byte| matches!(*byte, b'.' | b')'))
                && bytes.get(digits + 1) == Some(&b' ')
        } else {
            false
        };
        if is_item {
            let start = raw_start + offset;
            ranges.push((start, start + line.len()));
        }
        offset += raw_line.len();
    }
    ranges
}

#[cfg(test)]
mod inline_block_tests {
    use super::{
        delete_content_range, indent_content_range, is_whole_block_edit,
        markdown_list_item_line_ranges, wrap_content_range,
    };

    #[test]
    fn wraps_and_indents_multi_line_block_ranges() {
        assert_eq!(
            wrap_content_range("Hello\nWorld\n", 6, 12, "**", "**"),
            "Hello\n**World**\n"
        );
        assert_eq!(
            indent_content_range("One\nTwo\n", 0, 8, false),
            "  One\n  Two\n"
        );
        assert_eq!(
            indent_content_range("  One\n  Two\n", 0, 12, true),
            "One\nTwo\n"
        );
    }

    #[test]
    fn deletes_multi_line_block_range_cleanly() {
        let doc = "First\nSecond\nThird\nFourth";
        assert_eq!(delete_content_range(doc, 6, 18), "First\nFourth");
        assert_eq!(delete_content_range(doc, 0, 12), "Third\nFourth");
        assert_eq!(delete_content_range(doc, 19, 25), "First\nSecond\nThird");
    }

    #[test]
    fn recognizes_heading_edit_ranges_without_trailing_line_ending() {
        let raw = "# Heading\r\n";
        let start = 40;
        assert!(is_whole_block_edit(
            start,
            raw,
            (start, start + "# Heading".len())
        ));
    }

    #[test]
    fn list_item_ranges_exclude_continuation_lines_and_newlines() {
        let raw = "- first\n+ second\n* third\n  continuation\n  - nested\r\n3. ordered\r\n12) paren\r\n";
        let ranges = markdown_list_item_line_ranges(raw, 40);
        let lines: Vec<&str> = ranges
            .iter()
            .map(|(start, end)| &raw[start - 40..end - 40])
            .collect();

        assert_eq!(
            lines,
            vec![
                "- first",
                "+ second",
                "* third",
                "  - nested",
                "3. ordered",
                "12) paren"
            ]
        );
    }
}

fn split_md_table_row(line: &str) -> Vec<String> {
    let trimmed = line.trim();
    let inner = trimmed.strip_prefix('|').unwrap_or(trimmed);
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    inner.split('|').map(|c| c.trim().to_string()).collect()
}

fn parse_raw_md_table(raw: &str, col_fallback: usize) -> (Vec<String>, Vec<Vec<String>>) {
    let lines: Vec<&str> = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.len() < 2 {
        let cols = col_fallback.max(2);
        return (
            (1..=cols).map(|i| format!("Col {i}")).collect(),
            vec![vec![String::new(); cols]],
        );
    }
    let headers = split_md_table_row(lines[0]);
    let cols = headers.len().max(1);
    let mut rows = Vec::new();
    for line in lines.iter().skip(2) {
        let mut r = split_md_table_row(line);
        r.resize(cols, String::new());
        rows.push(r);
    }
    (headers, rows)
}

fn serialize_md_table(headers: &[String], rows: &[Vec<String>]) -> String {
    let cols = headers.len().max(1);
    let mut out = String::new();
    let fmt_row = |cells: &[String]| -> String {
        let mut s = String::from("|");
        for i in 0..cols {
            let val = cells.get(i).map(|v| v.trim()).unwrap_or("");
            s.push(' ');
            s.push_str(val);
            s.push_str(" |");
        }
        s.push('\n');
        s
    };
    out.push_str(&fmt_row(headers));
    out.push('|');
    for _ in 0..cols {
        out.push_str(" --- |");
    }
    out.push('\n');
    for row in rows {
        out.push_str(&fmt_row(row));
    }
    out.trim_end_matches('\n').to_string()
}

#[component]
fn InteractiveTableBlock(
    raw: String,
    raw_start: usize,
    raw_end: usize,
    headers: Vec<Vec<InlineSpan>>,
    rows: Vec<Vec<Vec<InlineSpan>>>,
    editable: bool,
) -> Element {
    let mut state = use_context::<WorkspaceState>();
    let mut editing_cell = use_signal(|| Option::<(bool, usize, usize)>::None);
    let mut cell_draft = use_signal(String::new);
    let mut table_variant = use_signal(|| 0u8); // 0 = Default, 1 = Striped, 2 = Grid, 3 = Minimal

    let trimmed_raw = raw.trim_end_matches(&['\r', '\n'][..]);
    let trimmed_end = (raw_start + trimmed_raw.len()).min(raw_end);
    let (raw_headers, raw_rows) = parse_raw_md_table(trimmed_raw, headers.len());

    let mut commit_table = move |new_headers: Vec<String>, new_rows: Vec<Vec<String>>| {
        let md = serialize_md_table(&new_headers, &new_rows);
        let cur = (state.active_note_content)();
        let updated = orynthia_core::replace_block_raw(&cur, raw_start, trimmed_end, &md);
        if updated != cur {
            state.push_note_undo();
            state.active_note_content.set(updated);
            state.is_dirty.set(true);
        }
    };

    let variant = table_variant();
    let wrapper_cls = match variant {
        3 => "overflow-x-auto border-y border-border/70",
        _ => "overflow-x-auto rounded-lg border border-border",
    };
    let thead_cls = match variant {
        2 => "bg-muted/70 border-b border-border",
        3 => "border-b border-border/70",
        _ => "bg-muted/60 border-b border-border",
    };
    let cell_border_cls = if variant == 2 { " border-x border-border/40" } else { "" };

    rsx! {
        div {
            class: "group/tbl space-y-1",
            div { class: "{wrapper_cls}",
                table { class: "w-full text-left text-xs border-collapse",
                    thead { class: "{thead_cls}",
                        tr {
                            for (ci, cell) in headers.iter().enumerate() {
                                {
                                    let is_ed = editable && editing_cell() == Some((true, 0, ci));
                                    let raw_val = raw_headers.get(ci).cloned().unwrap_or_default();
                                    let hdrs_for_commit = raw_headers.clone();
                                    let rows_for_commit = raw_rows.clone();
                                    let hdrs_for_key = raw_headers.clone();
                                    let rows_for_key = raw_rows.clone();
                                    rsx! {
                                        th {
                                            key: "th-{ci}",
                                            class: if editable {
                                                format!("px-3 py-2 font-semibold text-foreground cursor-text hover:bg-muted/80{cell_border_cls}")
                                            } else {
                                                format!("px-3 py-2 font-semibold text-foreground{cell_border_cls}")
                                            },
                                            onclick: move |e| {
                                                if editable {
                                                    e.stop_propagation();
                                                    cell_draft.set(raw_val.clone());
                                                    editing_cell.set(Some((true, 0, ci)));
                                                }
                                            },
                                            if is_ed {
                                                input {
                                                    r#type: "text",
                                                    value: "{cell_draft}",
                                                    autofocus: true,
                                                    onmounted: move |evt| async move {
                                                        let _ = evt.set_focus(true).await;
                                                    },
                                                    class: "w-full bg-transparent outline-none font-semibold text-foreground p-0 m-0",
                                                    oninput: move |e| cell_draft.set(e.value()),
                                                    onblur: move |_| {
                                                        let mut h = hdrs_for_commit.clone();
                                                        if let Some(slot) = h.get_mut(ci) {
                                                            *slot = cell_draft();
                                                        }
                                                        editing_cell.set(None);
                                                        commit_table(h, rows_for_commit.clone());
                                                    },
                                                    onkeydown: move |e: KeyboardEvent| {
                                                        if e.key() == Key::Enter || e.key() == Key::Escape {
                                                            e.prevent_default();
                                                            e.stop_propagation();
                                                            if e.key() == Key::Enter {
                                                                let mut h = hdrs_for_key.clone();
                                                                if let Some(slot) = h.get_mut(ci) {
                                                                    *slot = cell_draft();
                                                                }
                                                                commit_table(h, rows_for_key.clone());
                                                            }
                                                            editing_cell.set(None);
                                                        }
                                                    },
                                                }
                                            } else {
                                                {render_inline_spans(cell, state)}
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    tbody { class: "divide-y divide-border/60",
                        for (ri, row) in rows.iter().enumerate() {
                            tr {
                                key: "tr-{ri}",
                                class: if variant == 1 && ri % 2 == 1 {
                                    "bg-muted/30 hover:bg-muted/45"
                                } else {
                                    "hover:bg-muted/25"
                                },
                                for (ci, cell) in row.iter().enumerate() {
                                    {
                                        let is_ed = editable && editing_cell() == Some((false, ri, ci));
                                        let raw_val = raw_rows
                                            .get(ri)
                                            .and_then(|r| r.get(ci))
                                            .cloned()
                                            .unwrap_or_default();
                                        let hdrs_for_commit = raw_headers.clone();
                                        let rows_for_commit = raw_rows.clone();
                                        let hdrs_for_key = raw_headers.clone();
                                        let rows_for_key = raw_rows.clone();
                                        rsx! {
                                            td {
                                                key: "td-{ri}-{ci}",
                                                class: if editable {
                                                    format!("px-3 py-2 text-foreground/90 cursor-text hover:bg-muted/40{cell_border_cls}")
                                                } else {
                                                    format!("px-3 py-2 text-foreground/90{cell_border_cls}")
                                                },
                                                onclick: move |e| {
                                                    if editable {
                                                        e.stop_propagation();
                                                        cell_draft.set(raw_val.clone());
                                                        editing_cell.set(Some((false, ri, ci)));
                                                    }
                                                },
                                                if is_ed {
                                                    input {
                                                        r#type: "text",
                                                        value: "{cell_draft}",
                                                        autofocus: true,
                                                        onmounted: move |evt| async move {
                                                            let _ = evt.set_focus(true).await;
                                                        },
                                                        class: "w-full bg-transparent outline-none text-foreground p-0 m-0",
                                                        oninput: move |e| cell_draft.set(e.value()),
                                                        onblur: move |_| {
                                                            let mut r = rows_for_commit.clone();
                                                            if let Some(row_vec) = r.get_mut(ri) {
                                                                if let Some(slot) = row_vec.get_mut(ci) {
                                                                    *slot = cell_draft();
                                                                }
                                                            }
                                                            editing_cell.set(None);
                                                            commit_table(hdrs_for_commit.clone(), r);
                                                        },
                                                        onkeydown: move |e: KeyboardEvent| {
                                                            if e.key() == Key::Enter || e.key() == Key::Escape {
                                                                e.prevent_default();
                                                                e.stop_propagation();
                                                                if e.key() == Key::Enter {
                                                                    let mut r = rows_for_key.clone();
                                                                    if let Some(row_vec) = r.get_mut(ri) {
                                                                        if let Some(slot) = row_vec.get_mut(ci) {
                                                                            *slot = cell_draft();
                                                                        }
                                                                    }
                                                                    commit_table(hdrs_for_key.clone(), r);
                                                                }
                                                                editing_cell.set(None);
                                                            }
                                                        },
                                                    }
                                                } else {
                                                    {render_inline_spans(cell, state)}
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if editable {
                div {
                    class: "flex items-center gap-1.5 opacity-0 group-hover/tbl:opacity-100 transition-opacity text-[11px] text-muted-foreground",
                    onclick: move |e| e.stop_propagation(),
                    {
                        let h = raw_headers.clone();
                        let mut r = raw_rows.clone();
                        rsx! {
                            button {
                                r#type: "button",
                                class: "px-2 py-0.5 rounded hover:bg-accent hover:text-foreground cursor-pointer",
                                onclick: move |_| {
                                    r.push(vec![String::new(); h.len().max(1)]);
                                    commit_table(h.clone(), r.clone());
                                },
                                "+ Row"
                            }
                        }
                    }
                    {
                        let mut h = raw_headers.clone();
                        let mut r = raw_rows.clone();
                        rsx! {
                            button {
                                r#type: "button",
                                class: "px-2 py-0.5 rounded hover:bg-accent hover:text-foreground cursor-pointer",
                                onclick: move |_| {
                                    let idx = h.len() + 1;
                                    h.push(format!("Col {idx}"));
                                    for row in &mut r {
                                        row.push(String::new());
                                    }
                                    commit_table(h.clone(), r.clone());
                                },
                                "+ Col"
                            }
                        }
                    }
                    if raw_rows.len() > 1 {
                        {
                            let h = raw_headers.clone();
                            let mut r = raw_rows.clone();
                            rsx! {
                                button {
                                    r#type: "button",
                                    class: "px-2 py-0.5 rounded hover:bg-accent hover:text-foreground cursor-pointer",
                                    onclick: move |_| {
                                        r.pop();
                                        commit_table(h.clone(), r.clone());
                                    },
                                    "- Row"
                                }
                            }
                        }
                    }
                    if raw_headers.len() > 1 {
                        {
                            let mut h = raw_headers.clone();
                            let mut r = raw_rows.clone();
                            rsx! {
                                button {
                                    r#type: "button",
                                    class: "px-2 py-0.5 rounded hover:bg-accent hover:text-foreground cursor-pointer",
                                    onclick: move |_| {
                                        h.pop();
                                        for row in &mut r {
                                            row.pop();
                                        }
                                        commit_table(h.clone(), r.clone());
                                    },
                                    "- Col"
                                }
                            }
                        }
                    }
                    span { class: "mx-1 text-border", "|" }
                    for (vi, vlabel) in [(0u8, "Default"), (1, "Striped"), (2, "Grid"), (3, "Minimal")] {
                        button {
                            r#type: "button",
                            class: if variant == vi {
                                "px-1.5 py-0.5 rounded bg-accent text-foreground font-medium cursor-pointer"
                            } else {
                                "px-1.5 py-0.5 rounded hover:bg-accent hover:text-foreground cursor-pointer"
                            },
                            onclick: move |_| table_variant.set(vi),
                            "{vlabel}"
                        }
                    }
                }
            }
        }
    }
}

fn callout_style(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "TIP" | "HINT" | "IMPORTANT" => ("border-emerald-500/60 bg-emerald-500/10", "text-emerald-400"),
        "WARNING" | "CAUTION" | "ATTENTION" => ("border-amber-500/60 bg-amber-500/10", "text-amber-400"),
        "DANGER" | "ERROR" | "BUG" | "FAIL" => ("border-red-500/60 bg-red-500/10", "text-red-400"),
        "SUCCESS" | "CHECK" | "DONE" => ("border-green-500/60 bg-green-500/10", "text-green-400"),
        "QUESTION" | "HELP" | "FAQ" => ("border-violet-500/60 bg-violet-500/10", "text-violet-400"),
        "QUOTE" | "CITE" => ("border-zinc-500/60 bg-zinc-500/10", "text-zinc-300"),
        _ => ("border-primary/60 bg-primary/10", "text-primary"),
    }
}

fn render_block_preview(
    block: &DocumentBlock,
    mut state: WorkspaceState,
    editable: bool,
    font_size: u32,
) -> Element {
    let raw_start = block.raw_start;
    let raw_end = block.raw_end;
    let block_id = block.id;

    match &block.kind {
        BlockKind::Frontmatter { entries } => rsx! {
            YamlCard { title: "Properties", entries: entries.clone(), editable }
        },
        BlockKind::YamlSection { entries } => rsx! {
            YamlCard { title: "YAML", entries: entries.clone(), editable: false }
        },
        BlockKind::Heading { level, text } => {
            let inline_spans = orynthia_core::parse_inline_line(text);
            match level {
                1 => rsx! {
                    h1 { class: "text-2xl font-bold tracking-tight mt-5 mb-2 pb-1.5 border-b border-border/60",
                        if let Some(ref sp) = inline_spans {
                            {render_inline_spans(sp, state)}
                        } else {
                            "{text}"
                        }
                    }
                },
                2 => rsx! {
                    h2 { class: "text-xl font-semibold tracking-tight mt-4 mb-1.5 pb-1 border-b border-border/45",
                        if let Some(ref sp) = inline_spans {
                            {render_inline_spans(sp, state)}
                        } else {
                            "{text}"
                        }
                    }
                },
                3 => rsx! {
                    h3 { class: "text-lg font-semibold mt-3 mb-1",
                        if let Some(ref sp) = inline_spans {
                            {render_inline_spans(sp, state)}
                        } else {
                            "{text}"
                        }
                    }
                },
                _ => rsx! {
                    h4 { class: "text-base font-semibold text-foreground/90 mt-2.5",
                        if let Some(ref sp) = inline_spans {
                            {render_inline_spans(sp, state)}
                        } else {
                            "{text}"
                        }
                    }
                },
            }
        }
        BlockKind::Paragraph { spans } => {
            let canvas_links = collect_canvas_wikilinks(spans, &state);
            let schema_links = collect_schema_wikilinks(spans, &state);
            rsx! {
                div { class: "space-y-2",
                    p { class: "text-sm leading-relaxed text-foreground/90",
                        {render_inline_spans(spans, state)}
                    }
                    for target in canvas_links {
                        CanvasEmbedFrame { target }
                    }
                    for target in schema_links {
                        SchemaEmbedCard { target }
                    }
                }
            }
        }
        BlockKind::List { ordered, items } => {
            let item_ranges = markdown_list_item_line_ranges(&block.raw, raw_start);
            let editing_list_block =
                editable && (state.editing_block_id)() == Some(block_id);
            let editing_range = (state.editing_block_range)();
            if *ordered {
                rsx! {
                    ol { class: "list-decimal pl-6 space-y-1 text-sm text-foreground/90",
                        for (item_idx, item) in items.iter().enumerate() {
                            {
                                let item_edit = item_ranges.get(item_idx).and_then(|(start, end)| {
                                    let local_start = start.saturating_sub(raw_start);
                                    let local_end = end.saturating_sub(raw_start);
                                    block.raw.get(local_start..local_end).map(|raw| {
                                        (*start, *end, raw.to_string())
                                    })
                                });
                                let is_editing_item = editing_list_block
                                    && item_edit.as_ref().is_some_and(|(start, end, _)| {
                                        editing_range == (*start, *end)
                                    });
                                rsx! {
                                    li {
                                        class: if is_editing_item { "list-none" } else { "" },
                                        onclick: move |e: MouseEvent| {
                                            if is_editing_item {
                                                e.stop_propagation();
                                            } else if editable && !e.modifiers().shift() {
                                                if let Some((start, end, raw)) = item_edit.clone() {
                                                    e.stop_propagation();
                                                    let mut st = state;
                                                    spawn(async move {
                                                        let mut eval = document::eval(
                                                            "const s = window.getSelection && window.getSelection(); dioxus.send(Boolean(s && !s.isCollapsed && s.toString().length > 0));",
                                                        );
                                                        let has_selection = eval.recv::<bool>().await.unwrap_or(false);
                                                        if !has_selection {
                                                            st.start_editing_block(block_id, start, end, raw);
                                                        }
                                                    });
                                                }
                                            }
                                        },
                                        if is_editing_item {
                                            InlineBlockTextarea {
                                                font_size,
                                                match_parent_font_size: true,
                                            }
                                        } else {
                                            {render_inline_spans(&item.spans, state)}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            } else {
                let mut task_idx = 0usize;
                let mut edit_idx = 0usize;
                rsx! {
                    ul { class: "space-y-1 text-sm text-foreground/90",
                        for (item_idx, item) in items.iter().enumerate() {
                            {
                                let item_edit = item_ranges.get(item_idx).and_then(|(start, end)| {
                                    let local_start = start.saturating_sub(raw_start);
                                    let local_end = end.saturating_sub(raw_start);
                                    block.raw.get(local_start..local_end).map(|raw| {
                                        (*start, *end, raw.to_string())
                                    })
                                });
                                let is_editing_item = editing_list_block
                                    && item_edit.as_ref().is_some_and(|(start, end, _)| {
                                        editing_range == (*start, *end)
                                    });
                                let current_task_idx = if item.checked.is_some() {
                                    let idx = task_idx;
                                    task_idx += 1;
                                    Some(idx)
                                } else {
                                    None
                                };
                                let custom_box: Option<(&'static str, &'static str, usize)> = if item.checked.is_none() {
                                    match item.spans.first() {
                                        Some(InlineSpan::Text(t)) if t == "[e]" || t.starts_with("[e] ") => {
                                            let idx = edit_idx;
                                            edit_idx += 1;
                                            Some(("e", "border-amber-500/75 text-amber-500 hover:bg-amber-500/10", idx))
                                        }
                                        Some(InlineSpan::Text(t)) if t == "[E]" || t.starts_with("[E] ") => {
                                            let idx = edit_idx;
                                            edit_idx += 1;
                                            Some(("E", "border-primary bg-primary text-primary-foreground", idx))
                                        }
                                        Some(InlineSpan::Text(t)) if t == "[/]" || t.starts_with("[/] ") => {
                                            let idx = edit_idx;
                                            edit_idx += 1;
                                            Some(("/", "border-sky-500/75 text-sky-400 hover:bg-sky-500/10", idx))
                                        }
                                        Some(InlineSpan::Text(t)) if t == "[!]" || t.starts_with("[!] ") => {
                                            let idx = edit_idx;
                                            edit_idx += 1;
                                            Some(("!", "border-rose-500/80 text-rose-500 hover:bg-rose-500/10", idx))
                                        }
                                        Some(InlineSpan::Text(t)) if t == "[?]" || t.starts_with("[?] ") => {
                                            let idx = edit_idx;
                                            edit_idx += 1;
                                            Some(("?", "border-violet-500/80 text-violet-400 hover:bg-violet-500/10", idx))
                                        }
                                        Some(InlineSpan::Text(t)) if t == "[*]" || t.starts_with("[*] ") => {
                                            let idx = edit_idx;
                                            edit_idx += 1;
                                            Some(("*", "border-amber-400/80 text-amber-400 hover:bg-amber-400/10", idx))
                                        }
                                        Some(InlineSpan::Text(t)) if t == "[-]" || t.starts_with("[-] ") => {
                                            let idx = edit_idx;
                                            edit_idx += 1;
                                            Some(("-", "border-muted-foreground/50 text-muted-foreground hover:bg-muted/40", idx))
                                        }
                                        _ => None,
                                    }
                                } else {
                                    None
                                };
                                let display_spans: Vec<InlineSpan> = if custom_box.is_some() {
                                    let mut cloned = item.spans.clone();
                                    if let Some(InlineSpan::Text(ref mut t)) = cloned.first_mut() {
                                        *t = t.get(4..).unwrap_or("").to_string();
                                    }
                                    cloned
                                } else {
                                    item.spans.clone()
                                };
                                rsx! {
                                    li {
                                        class: if is_editing_item { "list-none" } else { "flex items-start gap-2" },
                                        onclick: move |e: MouseEvent| {
                                            if is_editing_item {
                                                e.stop_propagation();
                                            } else if editable && !e.modifiers().shift() {
                                                if let Some((start, end, raw)) = item_edit.clone() {
                                                    e.stop_propagation();
                                                    let mut st = state;
                                                    spawn(async move {
                                                        let mut eval = document::eval(
                                                            "const s = window.getSelection && window.getSelection(); dioxus.send(Boolean(s && !s.isCollapsed && s.toString().length > 0));",
                                                        );
                                                        let has_selection = eval.recv::<bool>().await.unwrap_or(false);
                                                        if !has_selection {
                                                            st.start_editing_block(block_id, start, end, raw);
                                                        }
                                                    });
                                                }
                                            }
                                        },
                                        if is_editing_item {
                                            InlineBlockTextarea {
                                                font_size,
                                                match_parent_font_size: true,
                                            }
                                        } else {
                                            if let (Some(checked), Some(idx)) = (item.checked, current_task_idx) {
                                                span {
                                                    class: "mt-1 inline-flex shrink-0",
                                                    onclick: move |e| e.stop_propagation(),
                                                    Checkbox {
                                                        checked,
                                                        on_checked_change: move |_| {
                                                            state.toggle_task_checkbox(raw_start, raw_end, idx);
                                                        },
                                                    }
                                                }
                                            } else if let Some((kind, style_cls, idx)) = custom_box {
                                                button {
                                                    r#type: "button",
                                                    role: "checkbox",
                                                    "aria-checked": (kind == "E").to_string(),
                                                    title: "Toggle checkbox (- [{kind}])",
                                                    class: "size-4 mt-1 shrink-0 rounded-[4px] border bg-transparent shadow-xs inline-flex items-center justify-center cursor-pointer {style_cls}",
                                                    onclick: move |e| {
                                                        e.stop_propagation();
                                                        state.toggle_edit_checkbox(raw_start, raw_end, idx);
                                                    },
                                                    match kind {
                                                        "E" => rsx! { SquareCheckIcon { size: 11 } },
                                                        "e" => rsx! { PencilIcon { size: 10 } },
                                                        "*" => rsx! { StarIcon { size: 10 } },
                                                        "?" => rsx! { HelpCircleIcon { size: 10 } },
                                                        "/" => rsx! {
                                                            svg {
                                                                width: "10",
                                                                height: "10",
                                                                view_box: "0 0 24 24",
                                                                fill: "none",
                                                                stroke: "currentColor",
                                                                stroke_width: "2.5",
                                                                circle { cx: "12", cy: "12", r: "8" }
                                                                path { d: "M12 4a8 8 0 0 1 0 16Z", fill: "currentColor" }
                                                            }
                                                        },
                                                        "!" => rsx! {
                                                            svg {
                                                                width: "10",
                                                                height: "10",
                                                                view_box: "0 0 24 24",
                                                                fill: "none",
                                                                stroke: "currentColor",
                                                                stroke_width: "2.5",
                                                                stroke_linecap: "round",
                                                                line { x1: "12", y1: "5", x2: "12", y2: "14" }
                                                                circle { cx: "12", cy: "18.5", r: "1", fill: "currentColor" }
                                                            }
                                                        },
                                                        _ => rsx! {
                                                            svg {
                                                                width: "10",
                                                                height: "10",
                                                                view_box: "0 0 24 24",
                                                                fill: "none",
                                                                stroke: "currentColor",
                                                                stroke_width: "2.5",
                                                                stroke_linecap: "round",
                                                                line { x1: "5", y1: "12", x2: "19", y2: "12" }
                                                            }
                                                        },
                                                    }
                                                }
                                            } else {
                                                span { class: "text-muted-foreground mt-0.5", "•" }
                                            }
                                            span {
                                                class: if item.checked == Some(true) || custom_box.is_some_and(|(k, ..)| k == "E" || k == "-") { "line-through text-muted-foreground" } else { "" },
                                                {render_inline_spans(&display_spans, state)}
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        BlockKind::Blockquote { text } => {
            let inner_blocks = parse_document_blocks(DocumentKind::Markdown, text);
            rsx! {
                blockquote { class: "border-l-2 border-primary/60 pl-4 italic text-sm text-muted-foreground space-y-1.5",
                    if inner_blocks.is_empty() {
                        "{text}"
                    } else {
                        for ib in inner_blocks {
                            {render_nested_markdown_block(&ib, state)}
                        }
                    }
                }
            }
        }
        BlockKind::Callout { kind, title, body } => {
            let (box_cls, title_cls) = callout_style(kind);
            let title_spans = orynthia_core::parse_inline_line(title);
            let body_blocks = if body.is_empty() {
                Vec::new()
            } else {
                parse_document_blocks(DocumentKind::Markdown, body)
            };
            rsx! {
                div { class: "rounded-lg border-l-4 px-4 py-3 space-y-1.5 {box_cls}",
                    div { class: "flex items-center gap-2 text-xs font-semibold uppercase tracking-wide {title_cls}",
                        InfoIcon { size: 14 }
                        span {
                            if let Some(ref sp) = title_spans {
                                {render_inline_spans(sp, state)}
                            } else {
                                "{title}"
                            }
                        }
                    }
                    if !body.is_empty() {
                        div { class: "text-sm leading-relaxed text-foreground/90 space-y-1.5",
                            if body_blocks.is_empty() {
                                "{body}"
                            } else {
                                for bb in body_blocks {
                                    {render_nested_markdown_block(&bb, state)}
                                }
                            }
                        }
                    }
                }
            }
        }
        BlockKind::Table { headers, rows } => rsx! {
            InteractiveTableBlock {
                raw: block.raw.clone(),
                raw_start,
                raw_end,
                headers: headers.clone(),
                rows: rows.clone(),
                editable,
            }
        },
        BlockKind::CodeBlock { language, code } => {
            if language
                .as_deref()
                .is_some_and(|l| l.eq_ignore_ascii_case("mermaid"))
            {
                rsx! { MermaidDiagramCard { code: code.clone() } }
            } else {
                rsx! {
                    div { class: "rounded-lg border border-border/80 bg-muted/40 overflow-hidden",
                        div { class: "px-3 py-1.5 border-b border-border/70 bg-muted/50 flex items-center justify-between text-[10px] uppercase tracking-wider text-muted-foreground font-mono",
                            span {
                                if let Some(lang) = language { "{lang}" } else { "code" }
                            }
                            {
                                let code_copy = code.clone();
                                rsx! {
                                    button {
                                        r#type: "button",
                                        class: "rounded px-1.5 py-0.5 text-[10px] normal-case tracking-normal hover:bg-accent hover:text-foreground cursor-pointer",
                                        onclick: move |e| {
                                            e.stop_propagation();
                                            WorkspaceState::copy_to_clipboard(&code_copy);
                                            state.notify("Copied code");
                                        },
                                        "Copy"
                                    }
                                }
                            }
                        }
                        pre { class: "p-3.5 text-xs font-mono leading-relaxed overflow-x-auto text-foreground",
                            "{code}"
                        }
                    }
                }
            }
        },
        BlockKind::HorizontalRule => rsx! {
            Separator { class: "my-2" }
        },
        BlockKind::PlainText { text } => rsx! {
            p { class: "text-sm leading-relaxed text-foreground/90 whitespace-pre-wrap",
                "{text}"
            }
        },
    }
}

/// Parse an optional Obsidian-style embed size suffix (`|500`, `|500px`, `|h=500`, `|x500`, `|800x500`).
fn parse_embed_dimensions(raw: &str) -> Option<(Option<f64>, f64)> {
    let (_, rhs) = raw.split_once('|')?;
    let s = rhs.trim().to_ascii_lowercase();
    let s = s
        .strip_prefix("h=")
        .or_else(|| s.strip_prefix("h:"))
        .or_else(|| s.strip_prefix("height="))
        .or_else(|| s.strip_prefix("height:"))
        .unwrap_or(&s)
        .trim();
    if let Some((w_str, h_str)) = s.split_once('x') {
        let h = h_str.trim().trim_end_matches("px").parse::<f64>().ok()?;
        let w = if w_str.trim().is_empty() {
            None
        } else {
            w_str.trim().trim_end_matches("px").parse::<f64>().ok()
        };
        return Some((w.map(|v| v.clamp(200.0, 2000.0)), h.clamp(140.0, 960.0)));
    }
    let h = s.trim_end_matches("px").parse::<f64>().ok()?;
    Some((None, h.clamp(140.0, 960.0)))
}

/// Format a WikiLink (`[[target|alias]]` or `[[target#heading]]`) the way Obsidian renders it.
fn format_wikilink_display(raw: &str) -> String {
    if parse_embed_dimensions(raw).is_none() {
        if let Some((_, alias)) = raw.split_once('|') {
            let alias = alias.trim();
            if !alias.is_empty() {
                return alias.to_string();
            }
        }
    }
    let target = raw.split('|').next().unwrap_or(raw).trim();
    if let Some((note, heading)) = target.split_once('#') {
        let note = note.trim();
        let heading = heading.trim();
        if note.is_empty() {
            return heading.to_string();
        }
        if !heading.is_empty() {
            return format!("{note} > {heading}");
        }
    }
    target.to_string()
}

fn render_highlighted_text(text: &str, query: &str, match_case: bool) -> Element {
    let q = query.trim();
    if q.is_empty() {
        return rsx! { "{text}" };
    }
    let haystack = if match_case {
        text.to_string()
    } else {
        text.to_ascii_lowercase()
    };
    let needle = if match_case {
        q.to_string()
    } else {
        q.to_ascii_lowercase()
    };
    if !haystack.contains(&needle) {
        return rsx! { "{text}" };
    }

    let mut parts: Vec<(String, bool)> = Vec::new();
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(&needle) {
        let abs = start + pos;
        if abs > start {
            parts.push((text[start..abs].to_string(), false));
        }
        let end = (abs + needle.len()).min(text.len());
        parts.push((text[abs..end].to_string(), true));
        start = end;
    }
    if start < text.len() {
        parts.push((text[start..].to_string(), false));
    }

    rsx! {
        for (chunk, is_match) in parts {
            if is_match {
                mark {
                    "data-find-match": "true",
                    class: "rounded-xs bg-yellow-400/35 px-0.5 text-foreground",
                    "{chunk}"
                }
            } else {
                "{chunk}"
            }
        }
    }
}

fn render_nested_markdown_block(
    block: &orynthia_core::DocumentBlock,
    state: WorkspaceState,
) -> Element {
    match &block.kind {
        BlockKind::Paragraph { spans } => rsx! {
            p { class: "text-sm leading-relaxed",
                {render_inline_spans(spans, state)}
            }
        },
        BlockKind::Heading { level, text } => {
            let cls = match level {
                1 => "text-lg font-bold",
                2 => "text-base font-semibold",
                _ => "text-sm font-semibold",
            };
            let sp = orynthia_core::parse_inline_line(text);
            rsx! {
                div { class: "{cls}",
                    if let Some(ref s) = sp {
                        {render_inline_spans(s, state)}
                    } else {
                        "{text}"
                    }
                }
            }
        }
        BlockKind::List { ordered, items } => {
            if *ordered {
                rsx! {
                    ol { class: "list-decimal pl-5 space-y-1 text-sm",
                        for item in items {
                            li {
                                {render_inline_spans(&item.spans, state)}
                            }
                        }
                    }
                }
            } else {
                rsx! {
                    ul { class: "list-disc pl-5 space-y-1 text-sm",
                        for item in items {
                            li {
                                {render_inline_spans(&item.spans, state)}
                            }
                        }
                    }
                }
            }
        }
        BlockKind::Blockquote { text } => {
            let nested = parse_document_blocks(DocumentKind::Markdown, text);
            rsx! {
                blockquote { class: "border-l-2 border-primary/50 pl-3 italic text-muted-foreground space-y-1",
                    if nested.is_empty() {
                        "{text}"
                    } else {
                        for nb in nested {
                            {render_nested_markdown_block(&nb, state)}
                        }
                    }
                }
            }
        }
        BlockKind::CodeBlock { code, .. } => rsx! {
            pre { class: "rounded bg-muted/60 p-2.5 text-xs font-mono overflow-x-auto", "{code}" }
        },
        BlockKind::HorizontalRule => rsx! { Separator { class: "my-1.5" } },
        BlockKind::PlainText { text } => rsx! {
            p { class: "text-sm leading-relaxed whitespace-pre-wrap", "{text}" }
        },
        _ => rsx! {
            p { class: "text-sm leading-relaxed whitespace-pre-wrap", "{block.raw}" }
        },
    }
}

fn render_inline_spans(spans: &[InlineSpan], mut state: WorkspaceState) -> Element {
    let find_query = if (state.find_in_note_open)() {
        (state.find_in_note_query)()
    } else {
        String::new()
    };
    let match_case = (state.find_match_case)();
    rsx! {
        for span in spans {
            match span {
                InlineSpan::Text(t) => render_highlighted_text(t, &find_query, match_case),
                InlineSpan::Bold(t) => rsx! { strong { class: "font-semibold text-foreground", "{t}" } },
                InlineSpan::Italic(t) => rsx! { em { class: "italic", "{t}" } },
                InlineSpan::Strikethrough(t) => rsx! { del { class: "line-through text-muted-foreground", "{t}" } },
                InlineSpan::Highlight(t) => rsx! {
                    mark { class: "rounded bg-yellow-400/25 px-1 text-foreground", "{t}" }
                },
                InlineSpan::Code(c) => rsx! {
                    code { class: "rounded bg-muted px-1.5 py-0.5 font-mono text-xs text-primary", "{c}" }
                },
                InlineSpan::Math(expr) => rsx! {
                    span { class: "inline-flex items-baseline gap-0.5 font-serif text-[1.03em] text-foreground px-0.5",
                        {render_latex_math(expr)}
                    }
                },
                InlineSpan::Superscript(t) => rsx! {
                    sup { class: "text-[0.75em] align-super", "{t}" }
                },
                InlineSpan::Subscript(t) => rsx! {
                    sub { class: "text-[0.75em] align-sub", "{t}" }
                },
                InlineSpan::Kbd(t) => rsx! {
                    kbd { class: "inline-flex items-center rounded border border-border bg-muted/80 px-1.5 py-0.5 font-mono text-[11px] font-medium text-foreground shadow-2xs",
                        "{t}"
                    }
                },
                InlineSpan::FootnoteRef(id) => rsx! {
                    sup { class: "ml-0.5 rounded bg-primary/15 px-1 text-[10px] font-mono text-primary",
                        "[{id}]"
                    }
                },
                InlineSpan::Html(html) => {
                    let safe = sanitize_html_fragment(html);
                    rsx! {
                        span {
                            class: "inline-block align-baseline [&_a]:text-primary [&_a]:underline [&_u]:underline [&_abbr]:underline [&_abbr]:decoration-dotted [&_abbr]:cursor-help [&_mark]:bg-yellow-400/30 [&_mark]:px-0.5 [&_code]:font-mono [&_code]:bg-muted [&_code]:px-1 [&_code]:rounded",
                            dangerous_inner_html: "{safe}"
                        }
                    }
                }
                InlineSpan::Tag(tag) => {
                    let tag_owned = tag.clone();
                    rsx! {
                        button {
                            r#type: "button",
                            class: "inline-flex items-center rounded-full bg-primary/15 hover:bg-primary/25 px-2 py-0.5 text-xs font-medium text-primary cursor-pointer transition-colors",
                            onclick: move |e| {
                                e.stop_propagation();
                                state.left_sidebar_open.set(true);
                                state.left_panel.set(LeftPanel::Tags);
                                state.select_tag(Some(tag_owned.clone()));
                            },
                            "#{tag}"
                        }
                    }
                }
                InlineSpan::WikiLink(target) => {
                    let target_owned = target.clone();
                    let display_text = format_wikilink_display(target);
                    rsx! {
                        button {
                            r#type: "button",
                            class: "text-primary underline decoration-primary/45 underline-offset-2 hover:decoration-primary cursor-pointer",
                            onclick: move |e| {
                                e.stop_propagation();
                                state.open_wikilink(&target_owned);
                            },
                            "{display_text}"
                        }
                    }
                }
                InlineSpan::Embed(target) => {
                    let target_owned = target.clone();
                    if WorkspaceState::is_schema_link(target) || state.resolve_database_link(target).is_some() {
                        rsx! {
                            SchemaEmbedCard { target: target_owned }
                        }
                    } else if state.resolve_canvas_link(target).is_some() {
                        rsx! {
                            CanvasEmbedFrame { target: target_owned }
                        }
                    } else if state.resolve_note_link(target).is_some() {
                        rsx! {
                            NoteEmbedCard { target: target_owned }
                        }
                    } else {
                        rsx! {
                            button {
                                r#type: "button",
                                class: "inline-flex items-center gap-1 rounded border border-primary/30 bg-primary/10 px-1.5 py-0.5 text-xs font-medium text-primary hover:bg-primary/20 cursor-pointer",
                                onclick: move |e| {
                                    e.stop_propagation();
                                    state.open_wikilink(&target_owned);
                                },
                                "![[{target}]]"
                            }
                        }
                    }
                }
                InlineSpan::Link { label, .. } => rsx! {
                    span { class: "text-info underline underline-offset-2", "{label}" }
                },
            }
        }
    }
}

#[component]
fn PropertyTypeIcon(key_name: String, value: String, has_items: bool) -> Element {
    let k = key_name.to_ascii_lowercase();
    if k == "tags" || k == "tag" {
        return rsx! { TagIcon { size: 14, class: "text-muted-foreground/75 shrink-0".to_string() } };
    }
    if k == "aliases" || k == "alias" {
        return rsx! {
            svg {
                width: "14",
                height: "14",
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "1.8",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                class: "text-muted-foreground/75 shrink-0",
                polyline { points: "15 14 20 9 15 4" }
                path { d: "M4 20v-7a4 4 0 0 1 4-4h12" }
            }
        };
    }
    let v = value.trim();
    if !has_items && !v.is_empty() && v.parse::<f64>().is_ok() {
        // 01 / 10 numeric icon matching Obsidian
        return rsx! {
            svg {
                width: "14",
                height: "14",
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "1.8",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                class: "text-muted-foreground/75 shrink-0",
                rect { x: "4", y: "3", width: "5", height: "7", rx: "1" }
                path { d: "M15 3v7" }
                path { d: "M6 14v7" }
                rect { x: "13", y: "14", width: "5", height: "7", rx: "1" }
            }
        };
    }
    if !has_items && (v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("false")) {
        return rsx! { SquareCheckIcon { size: 14, class: "text-muted-foreground/75 shrink-0".to_string() } };
    }
    if k.contains("date") || k == "created" || k == "updated" {
        return rsx! { CalendarIcon { size: 14, class: "text-muted-foreground/75 shrink-0".to_string() } };
    }
    // Default text / list lines icon
    rsx! {
        svg {
            width: "14",
            height: "14",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.8",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            class: "text-muted-foreground/75 shrink-0",
            line { x1: "4", y1: "6", x2: "20", y2: "6" }
            line { x1: "4", y1: "12", x2: "16", y2: "12" }
            line { x1: "4", y1: "18", x2: "12", y2: "18" }
        }
    }
}

fn serialize_frontmatter(entries: &[YamlEntry]) -> String {
    if entries.is_empty() {
        return String::new();
    }
    let mut out = String::from("---\n");
    for e in entries {
        if !e.items.is_empty() {
            out.push_str(&format!("{}:\n", e.key));
            for item in &e.items {
                out.push_str(&format!("  - {item}\n"));
            }
        } else {
            out.push_str(&format!("{}: {}\n", e.key, e.value));
        }
    }
    out.push_str("---\n");
    out
}

fn apply_frontmatter_update(
    mut state: WorkspaceState,
    entries: &[YamlEntry],
    mutate: impl FnOnce(&mut Vec<YamlEntry>),
) {
    let mut next = entries.to_vec();
    mutate(&mut next);
    let cur = (state.active_note_content)();
    let (fm_raw, _tags, body) = split_frontmatter_and_body(&cur);
    let new_fm = serialize_frontmatter(&next);
    let updated = if fm_raw.is_empty() {
        format!("{new_fm}{cur}")
    } else {
        format!("{new_fm}{body}")
    };
    state.push_note_undo();
    state.active_note_content.set(updated);
    state.is_dirty.set(true);
    state.refresh_active_metadata();
}

#[component]
fn YamlCard(title: String, entries: Vec<YamlEntry>, #[props(default = false)] editable: bool) -> Element {
    let mut state = use_context::<WorkspaceState>();
    let mut editing_key = use_signal(|| Option::<String>::None);
    let mut editing_val = use_signal(String::new);
    let mut adding_item_for = use_signal(|| Option::<String>::None);
    let mut new_item_val = use_signal(String::new);
    let mut adding_prop = use_signal(|| false);
    let mut new_key = use_signal(String::new);
    let mut new_val = use_signal(String::new);
    let mut last_trigger = use_signal(|| 0u64);

    let trig = (state.trigger_add_property)();
    if editable && title == "Properties" && trig != last_trigger() {
        last_trigger.set(trig);
        adding_prop.set(true);
    }

    let is_properties = title == "Properties";

    rsx! {
        div { class: "py-1.5 space-y-2 select-none",
            div { class: "text-sm font-semibold text-foreground tracking-tight",
                "{title}"
            }
            div { class: "space-y-1 text-[13px]",
                for entry in entries.iter().cloned() {
                    {
                        let key_str = entry.key.clone();
                        let key_lower = key_str.to_ascii_lowercase();
                        let is_tags = key_lower == "tags" || key_lower == "tag";
                        let is_editing_this = editing_key().as_deref() == Some(key_str.as_str());
                        let entries_for_edit = entries.clone();
                        let entries_for_enter = entries.clone();
                        let key_for_click = key_str.clone();
                        let key_for_enter = key_str.clone();
                        let key_for_span = key_str.clone();
                        let key_for_add_item = key_str.clone();
                        let key_for_add_btn = key_str.clone();
                        let key_for_bool = key_str.clone();
                        let key_for_del_prop = key_str.clone();
                        let entries_for_add_item = entries.clone();
                        let entries_for_bool = entries.clone();
                        let entries_for_del_prop = entries.clone();
                        let is_adding_item = adding_item_for().as_deref() == Some(key_str.as_str());
                        let is_bool = entry.items.is_empty()
                            && (entry.value.trim().eq_ignore_ascii_case("true")
                                || entry.value.trim().eq_ignore_ascii_case("false"));
                        let bool_checked = entry.value.trim().eq_ignore_ascii_case("true");
                        let val_for_click = entry.value.clone();

                        rsx! {
                            div { class: "group flex items-start gap-3 py-0.5 rounded-md hover:bg-muted/35 px-1.5 -mx-1.5 transition-colors",
                                div {
                                    title: "{key_str}",
                                    class: "w-36 shrink-0 flex items-center gap-2 text-muted-foreground pt-0.5 min-w-0",
                                    PropertyTypeIcon {
                                        key_name: key_str.clone(),
                                        value: entry.value.clone(),
                                        has_items: !entry.items.is_empty(),
                                    }
                                    span { class: "truncate", "{key_str}" }
                                }
                                div { class: "flex-1 min-w-0 flex flex-wrap items-center gap-1.5",
                                    if !entry.items.is_empty() {
                                        for (item_idx, item) in entry.items.iter().cloned().enumerate() {
                                            {
                                                let item_for_tag = item.clone();
                                                let entries_for_rm = entries.clone();
                                                let key_for_rm = key_str.clone();
                                                rsx! {
                                                    span {
                                                        class: if is_tags {
                                                            "inline-flex items-center gap-1 rounded-full bg-primary/12 text-primary px-2.5 py-0.5 text-xs font-medium"
                                                        } else {
                                                            "inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-foreground/90 bg-muted/45 text-[13px]"
                                                        },
                                                        if is_tags {
                                                            button {
                                                                r#type: "button",
                                                                class: "hover:underline cursor-pointer",
                                                                onclick: move |e| {
                                                                    e.stop_propagation();
                                                                    state.left_sidebar_open.set(true);
                                                                    state.left_panel.set(LeftPanel::Tags);
                                                                    state.select_tag(Some(item_for_tag.clone()));
                                                                },
                                                                "{item}"
                                                            }
                                                        } else {
                                                            span { "{item}" }
                                                        }
                                                        if editable && is_properties {
                                                            button {
                                                                r#type: "button",
                                                                title: "Remove",
                                                                class: "opacity-60 hover:opacity-100 cursor-pointer inline-flex items-center",
                                                                onclick: move |e| {
                                                                    e.stop_propagation();
                                                                    apply_frontmatter_update(state, &entries_for_rm, |list| {
                                                                        if let Some(target) = list.iter_mut().find(|x| x.key == key_for_rm) {
                                                                            if item_idx < target.items.len() {
                                                                                target.items.remove(item_idx);
                                                                            }
                                                                        }
                                                                    });
                                                                },
                                                                CloseIcon { size: 11 }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        if editable && is_properties {
                                            if is_adding_item {
                                                input {
                                                    r#type: "text",
                                                    autofocus: true,
                                                    value: "{new_item_val}",
                                                    placeholder: "Add...",
                                                    class: "w-28 rounded-full border border-primary/60 bg-background px-2 py-0.5 text-xs text-foreground focus:outline-none",
                                                    onclick: move |e| e.stop_propagation(),
                                                    oninput: move |e| new_item_val.set(e.value()),
                                                    onkeydown: move |e: KeyboardEvent| {
                                                        if e.key() == Key::Enter {
                                                            let item_txt = new_item_val().trim().trim_start_matches('#').to_string();
                                                            let k = key_for_add_item.clone();
                                                            if !item_txt.is_empty() {
                                                                apply_frontmatter_update(state, &entries_for_add_item, |list| {
                                                                    if let Some(target) = list.iter_mut().find(|x| x.key == k) {
                                                                        if !target.items.iter().any(|x| x.eq_ignore_ascii_case(&item_txt)) {
                                                                            target.items.push(item_txt);
                                                                        }
                                                                    }
                                                                });
                                                            }
                                                            new_item_val.set(String::new());
                                                            adding_item_for.set(None);
                                                        } else if e.key() == Key::Escape {
                                                            adding_item_for.set(None);
                                                        }
                                                    },
                                                    onblur: move |_| {
                                                        adding_item_for.set(None);
                                                    },
                                                }
                                            } else {
                                                button {
                                                    r#type: "button",
                                                    title: "Add item",
                                                    class: "opacity-0 group-hover:opacity-100 inline-flex items-center justify-center h-5 w-5 rounded-full text-muted-foreground hover:text-foreground hover:bg-muted cursor-pointer transition-opacity",
                                                    onclick: move |e| {
                                                        e.stop_propagation();
                                                        new_item_val.set(String::new());
                                                        adding_item_for.set(Some(key_for_add_btn.clone()));
                                                    },
                                                    PlusIcon { size: 11 }
                                                }
                                            }
                                        }
                                    } else if is_bool && editable && is_properties {
                                        div {
                                            class: "inline-flex items-center",
                                            onclick: move |e| e.stop_propagation(),
                                            Checkbox {
                                                checked: bool_checked,
                                                on_checked_change: move |next_checked| {
                                                    let k = key_for_bool.clone();
                                                    apply_frontmatter_update(state, &entries_for_bool, |list| {
                                                        if let Some(target) = list.iter_mut().find(|x| x.key == k) {
                                                            target.value = if next_checked { "true" } else { "false" }.to_string();
                                                        }
                                                    });
                                                },
                                            }
                                        }
                                    } else if is_editing_this && editable && is_properties {
                                        input {
                                            r#type: "text",
                                            autofocus: true,
                                            value: "{editing_val}",
                                            class: "w-full max-w-md rounded border border-primary/60 bg-background px-2 py-0.5 text-[13px] text-foreground focus:outline-none",
                                            onclick: move |e| e.stop_propagation(),
                                            oninput: move |e| editing_val.set(e.value()),
                                            onkeydown: move |e: KeyboardEvent| {
                                                if e.key() == Key::Enter {
                                                    let next_v = editing_val().trim().to_string();
                                                    let k = key_for_enter.clone();
                                                    apply_frontmatter_update(state, &entries_for_enter, |list| {
                                                        if let Some(target) = list.iter_mut().find(|x| x.key == k) {
                                                            target.value = next_v;
                                                        }
                                                    });
                                                    editing_key.set(None);
                                                } else if e.key() == Key::Escape {
                                                    editing_key.set(None);
                                                }
                                            },
                                            onblur: move |_| {
                                                let next_v = editing_val().trim().to_string();
                                                let k = key_for_click.clone();
                                                apply_frontmatter_update(state, &entries_for_edit, |list| {
                                                    if let Some(target) = list.iter_mut().find(|x| x.key == k) {
                                                        target.value = next_v;
                                                    }
                                                });
                                                editing_key.set(None);
                                            },
                                        }
                                    } else {
                                        span {
                                            class: if editable && is_properties {
                                                "text-foreground/90 cursor-text hover:text-foreground min-h-[20px] inline-block"
                                            } else {
                                                "text-foreground/90"
                                            },
                                            onclick: move |e| {
                                                if editable && is_properties {
                                                    e.stop_propagation();
                                                    editing_val.set(val_for_click.clone());
                                                    editing_key.set(Some(key_for_span.clone()));
                                                }
                                            },
                                            "{entry.value}"
                                        }
                                    }
                                }
                                if editable && is_properties {
                                    button {
                                        r#type: "button",
                                        title: "Remove property",
                                        class: "opacity-0 group-hover:opacity-100 p-0.5 rounded text-muted-foreground hover:text-destructive cursor-pointer transition-opacity shrink-0",
                                        onclick: move |e| {
                                            e.stop_propagation();
                                            let k = key_for_del_prop.clone();
                                            apply_frontmatter_update(state, &entries_for_del_prop, |list| {
                                                list.retain(|x| x.key != k);
                                            });
                                        },
                                        CloseIcon { size: 12 }
                                    }
                                }
                            }
                        }
                    }
                }

                if editable && is_properties {
                    if adding_prop() {
                        {
                            let entries_add = entries.clone();
                            rsx! {
                                div {
                                    class: "flex items-center gap-2 pt-1",
                                    onclick: move |e| e.stop_propagation(),
                                    input {
                                        r#type: "text",
                                        value: "{new_key}",
                                        placeholder: "Property name...",
                                        class: "w-36 rounded border border-border bg-background px-2 py-1 text-xs text-foreground focus:outline-none focus:border-primary",
                                        oninput: move |e| new_key.set(e.value()),
                                    }
                                    input {
                                        r#type: "text",
                                        value: "{new_val}",
                                        placeholder: "Value...",
                                        class: "flex-1 max-w-xs rounded border border-border bg-background px-2 py-1 text-xs text-foreground focus:outline-none focus:border-primary",
                                        oninput: move |e| new_val.set(e.value()),
                                        onkeydown: move |e: KeyboardEvent| {
                                            if e.key() == Key::Enter {
                                                let k = new_key().trim().to_string();
                                                let v = new_val().trim().to_string();
                                                if !k.is_empty() {
                                                    let is_list = k.eq_ignore_ascii_case("tags")
                                                        || k.eq_ignore_ascii_case("aliases")
                                                        || v.contains(',');
                                                    let items: Vec<String> = if is_list {
                                                        v.split(',')
                                                            .map(|s| s.trim().to_string())
                                                            .filter(|s| !s.is_empty())
                                                            .collect()
                                                    } else {
                                                        Vec::new()
                                                    };
                                                    apply_frontmatter_update(state, &entries_add, |list| {
                                                        list.push(YamlEntry {
                                                            key: k,
                                                            value: if items.is_empty() { v } else { String::new() },
                                                            items,
                                                        });
                                                    });
                                                }
                                                new_key.set(String::new());
                                                new_val.set(String::new());
                                                adding_prop.set(false);
                                            } else if e.key() == Key::Escape {
                                                adding_prop.set(false);
                                            }
                                        },
                                    }
                                    button {
                                        r#type: "button",
                                        class: "px-2 py-1 rounded bg-primary text-primary-foreground text-xs cursor-pointer",
                                        onclick: move |_| {
                                            let k = new_key().trim().to_string();
                                            let v = new_val().trim().to_string();
                                            if !k.is_empty() {
                                                let is_list = k.eq_ignore_ascii_case("tags")
                                                    || k.eq_ignore_ascii_case("aliases")
                                                    || v.contains(',');
                                                let items: Vec<String> = if is_list {
                                                    v.split(',')
                                                        .map(|s| s.trim().to_string())
                                                        .filter(|s| !s.is_empty())
                                                        .collect()
                                                } else {
                                                    Vec::new()
                                                };
                                                apply_frontmatter_update(state, &entries, |list| {
                                                    list.push(YamlEntry {
                                                        key: k,
                                                        value: if items.is_empty() { v } else { String::new() },
                                                        items,
                                                    });
                                                });
                                            }
                                            new_key.set(String::new());
                                            new_val.set(String::new());
                                            adding_prop.set(false);
                                        },
                                        "Add"
                                    }
                                    button {
                                        r#type: "button",
                                        class: "px-2 py-1 rounded text-xs text-muted-foreground hover:text-foreground cursor-pointer",
                                        onclick: move |_| adding_prop.set(false),
                                        "Cancel"
                                    }
                                }
                            }
                        }
                    } else {
                        button {
                            r#type: "button",
                            class: "inline-flex items-center gap-1.5 text-[13px] text-muted-foreground hover:text-foreground py-1 px-1.5 -mx-1.5 rounded hover:bg-muted/45 cursor-pointer transition-colors",
                            onclick: move |e| {
                                e.stop_propagation();
                                new_key.set(String::new());
                                new_val.set(String::new());
                                adding_prop.set(true);
                            },
                            PlusIcon { size: 14 }
                            span { "Add property" }
                        }
                    }
                }
            }
        }
    }
}

/// Split optional YAML frontmatter (`---\n...\n---\n`) from the Markdown body and extract `tags`.
fn split_frontmatter_and_body(content: &str) -> (String, Vec<String>, String) {
    let after_open = if let Some(s) = content.strip_prefix("---\r\n") {
        (5usize, s)
    } else if let Some(s) = content.strip_prefix("---\n") {
        (4usize, s)
    } else {
        return (String::new(), Vec::new(), content.to_string());
    };

    let (open_len, rest) = after_open;
    let mut offset = 0usize;
    for line in rest.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(&['\r', '\n'][..]);
        if trimmed == "---" {
            let fm_raw = content[..open_len + offset + line.len()].to_string();
            let yaml_body = &rest[..offset];
            let mut tags = Vec::new();
            let mut in_tags = false;
            for yline in yaml_body.lines() {
                let t = yline.trim();
                if t.is_empty() || t.starts_with('#') {
                    continue;
                }
                if let Some(after_k) = t.strip_prefix("tags:") {
                    in_tags = true;
                    let inline = after_k.trim().trim_matches(&['[', ']'][..]);
                    for part in inline.split(',') {
                        let tag = part.trim().trim_start_matches('#');
                        if !tag.is_empty() {
                            tags.push(tag.to_string());
                        }
                    }
                } else if in_tags {
                    if let Some(item) = t.strip_prefix("- ") {
                        let tag = item.trim().trim_start_matches('#');
                        if !tag.is_empty() {
                            tags.push(tag.to_string());
                        }
                    } else if t.contains(':') {
                        in_tags = false;
                    }
                }
            }
            let body = content[fm_raw.len()..].to_string();
            return (fm_raw, tags, body);
        }
        offset += line.len();
    }

    (String::new(), Vec::new(), content.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum YamlPropValue {
    Text(String),
    List(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct YamlProp {
    key: String,
    value: YamlPropValue,
}

fn is_list_property_key(key: &str) -> bool {
    matches!(key.trim().to_ascii_lowercase().as_str(), "tags" | "aliases")
}

fn parse_frontmatter_props(fm_raw: &str) -> Vec<YamlProp> {
    let mut props: Vec<YamlProp> = Vec::new();
    let trimmed_fm = fm_raw.trim();
    if trimmed_fm.is_empty() {
        return props;
    }
    let inner = trimmed_fm
        .strip_prefix("---")
        .unwrap_or(trimmed_fm)
        .strip_suffix("---")
        .unwrap_or(trimmed_fm);

    let mut current_idx: Option<usize> = None;
    for raw_line in inner.lines() {
        let t = raw_line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if let Some(item) = t.strip_prefix("- ") {
            if let Some(idx) = current_idx {
                let val = item.trim().trim_matches(&['"', '\''][..]).to_string();
                match &mut props[idx].value {
                    YamlPropValue::List(items) => {
                        if !val.is_empty() {
                            items.push(val);
                        }
                    }
                    YamlPropValue::Text(prev) => {
                        let mut items = Vec::new();
                        if !prev.is_empty() {
                            items.push(std::mem::take(prev));
                        }
                        if !val.is_empty() {
                            items.push(val);
                        }
                        props[idx].value = YamlPropValue::List(items);
                    }
                }
            }
            continue;
        }
        if let Some((k, rest)) = t.split_once(':') {
            let key = k.trim().to_string();
            if key.is_empty() {
                current_idx = None;
                continue;
            }
            let val_part = rest.trim();
            let value = if (val_part.starts_with('[') && val_part.ends_with(']'))
                || (val_part.is_empty() && is_list_property_key(&key))
                || is_list_property_key(&key)
            {
                let inner_list = val_part.trim_matches(&['[', ']'][..]);
                let items: Vec<String> = inner_list
                    .split(',')
                    .map(|p| {
                        let s = p.trim().trim_matches(&['"', '\''][..]);
                        if key.eq_ignore_ascii_case("tags") {
                            s.trim_start_matches('#').to_string()
                        } else {
                            s.to_string()
                        }
                    })
                    .filter(|s| !s.is_empty())
                    .collect();
                YamlPropValue::List(items)
            } else {
                YamlPropValue::Text(val_part.trim_matches(&['"', '\''][..]).to_string())
            };
            props.push(YamlProp { key, value });
            current_idx = Some(props.len() - 1);
        }
    }
    props
}

#[derive(Clone)]
enum MathNode {
    Var(String),
    Text(String),
    Sup(Vec<MathNode>),
    Sub(Vec<MathNode>),
    Frac(Vec<MathNode>, Vec<MathNode>),
    Sqrt(Vec<MathNode>),
}

fn read_math_group(chars: &[char], idx: &mut usize) -> Vec<MathNode> {
    while *idx < chars.len() && chars[*idx].is_whitespace() {
        *idx += 1;
    }
    if *idx >= chars.len() {
        return Vec::new();
    }
    if chars[*idx] == '{' {
        *idx += 1;
        let mut depth = 1usize;
        let start = *idx;
        while *idx < chars.len() && depth > 0 {
            if chars[*idx] == '{' {
                depth += 1;
            } else if chars[*idx] == '}' {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            *idx += 1;
        }
        let inner: String = chars[start..*idx].iter().collect();
        if *idx < chars.len() && chars[*idx] == '}' {
            *idx += 1;
        }
        parse_math_nodes(&inner)
    } else if chars[*idx] == '\\' {
        let mut cmd = String::new();
        *idx += 1;
        while *idx < chars.len() && chars[*idx].is_ascii_alphabetic() {
            cmd.push(chars[*idx]);
            *idx += 1;
        }
        vec![MathNode::Text(latex_symbol(&cmd).to_string())]
    } else {
        let ch = chars[*idx];
        *idx += 1;
        if ch.is_ascii_alphabetic() {
            vec![MathNode::Var(ch.to_string())]
        } else {
            vec![MathNode::Text(ch.to_string())]
        }
    }
}

fn latex_symbol(cmd: &str) -> &str {
    match cmd {
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" | "varepsilon" => "ε",
        "theta" => "θ",
        "lambda" => "λ",
        "mu" => "μ",
        "pi" => "π",
        "sigma" => "σ",
        "phi" => "φ",
        "omega" => "ω",
        "Delta" => "Δ",
        "Sigma" | "sum" => "∑",
        "prod" => "∏",
        "int" => "∫",
        "infty" => "∞",
        "pm" => "±",
        "mp" => "∓",
        "times" => "×",
        "div" => "÷",
        "cdot" => "·",
        "le" | "leq" => "≤",
        "ge" | "geq" => "≥",
        "neq" | "ne" => "≠",
        "approx" => "≈",
        "equiv" => "≡",
        "to" | "rightarrow" => "→",
        "leftarrow" => "←",
        "Rightarrow" => "⇒",
        "forall" => "∀",
        "exists" => "∃",
        "in" => "∈",
        "notin" => "∉",
        "subset" => "⊂",
        "cup" => "∪",
        "cap" => "∩",
        "partial" => "∂",
        "nabla" => "∇",
        _ => cmd,
    }
}

fn parse_math_nodes(expr: &str) -> Vec<MathNode> {
    let chars: Vec<char> = expr.chars().collect();
    let mut i = 0usize;
    let mut out = Vec::new();
    while i < chars.len() {
        let ch = chars[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if ch == '\\' {
            i += 1;
            let mut cmd = String::new();
            while i < chars.len() && chars[i].is_ascii_alphabetic() {
                cmd.push(chars[i]);
                i += 1;
            }
            if cmd == "frac" {
                let num = read_math_group(&chars, &mut i);
                let den = read_math_group(&chars, &mut i);
                out.push(MathNode::Frac(num, den));
            } else if cmd == "sqrt" {
                let inner = read_math_group(&chars, &mut i);
                out.push(MathNode::Sqrt(inner));
            } else if !cmd.is_empty() {
                out.push(MathNode::Text(latex_symbol(&cmd).to_string()));
            }
            continue;
        }
        if ch == '^' {
            i += 1;
            let grp = read_math_group(&chars, &mut i);
            out.push(MathNode::Sup(grp));
            continue;
        }
        if ch == '_' {
            i += 1;
            let grp = read_math_group(&chars, &mut i);
            out.push(MathNode::Sub(grp));
            continue;
        }
        if ch.is_ascii_alphabetic() {
            out.push(MathNode::Var(ch.to_string()));
            i += 1;
            continue;
        }
        if matches!(ch, '+' | '-' | '=' | '<' | '>') {
            out.push(MathNode::Text(format!(" {ch} ")));
            i += 1;
            continue;
        }
        let mut num_or_punct = String::new();
        while i < chars.len()
            && !chars[i].is_whitespace()
            && !chars[i].is_ascii_alphabetic()
            && !matches!(chars[i], '\\' | '^' | '_' | '+' | '-' | '=' | '<' | '>')
        {
            num_or_punct.push(chars[i]);
            i += 1;
        }
        out.push(MathNode::Text(num_or_punct));
    }
    out
}

fn render_math_nodes(nodes: Vec<MathNode>) -> Element {
    rsx! {
        for node in nodes {
            match node {
                MathNode::Var(v) => rsx! { span { class: "italic", "{v}" } },
                MathNode::Text(t) => rsx! { span { "{t}" } },
                MathNode::Sup(inner) => rsx! {
                    sup { class: "text-[0.7em] leading-none ml-0.5 align-super",
                        {render_math_nodes(inner)}
                    }
                },
                MathNode::Sub(inner) => rsx! {
                    sub { class: "text-[0.7em] leading-none ml-0.5 align-sub",
                        {render_math_nodes(inner)}
                    }
                },
                MathNode::Frac(num, den) => rsx! {
                    span { class: "inline-flex flex-col items-center justify-center align-middle mx-1 text-[0.85em] leading-tight",
                        span { class: "px-1 border-b border-current pb-0.5",
                            {render_math_nodes(num)}
                        }
                        span { class: "px-1 pt-0.5",
                            {render_math_nodes(den)}
                        }
                    }
                },
                MathNode::Sqrt(inner) => rsx! {
                    span { class: "inline-flex items-center mx-0.5",
                        span { class: "mr-0.5", "√" }
                        span { class: "border-t border-current px-0.5",
                            {render_math_nodes(inner)}
                        }
                    }
                },
            }
        }
    }
}

fn render_latex_math(expr: &str) -> Element {
    let nodes = parse_math_nodes(expr);
    render_math_nodes(nodes)
}

fn sanitize_html_fragment(raw: &str) -> String {
    let mut out = raw.to_string();
    loop {
        let low = out.to_ascii_lowercase();
        let Some(start) = low.find("<script") else {
            break;
        };
        let end = low[start..]
            .find("</script>")
            .map(|rel| start + rel + 9)
            .unwrap_or(out.len());
        out.replace_range(start..end, "");
    }
    out
}

fn collect_schema_wikilinks(spans: &[InlineSpan], state: &WorkspaceState) -> Vec<String> {
    let mut out = Vec::new();
    for span in spans {
        if let InlineSpan::WikiLink(target) = span {
            if (WorkspaceState::is_schema_link(target)
                || state.resolve_database_link(target).is_some())
                && !out.contains(target)
            {
                out.push(target.clone());
            }
        }
    }
    out
}

fn collect_canvas_wikilinks(spans: &[InlineSpan], state: &WorkspaceState) -> Vec<String> {
    let mut out = Vec::new();
    for span in spans {
        if let InlineSpan::WikiLink(target) = span {
            if state.resolve_canvas_link(target).is_some() && !out.contains(target) {
                out.push(target.clone());
            }
        }
    }
    out
}

fn find_canvas_fragment_node<'a>(doc: &'a CanvasDocument, frag: &str) -> Option<&'a CanvasNode> {
    let f_lower = frag.trim().to_ascii_lowercase();
    if f_lower.is_empty() {
        return None;
    }
    doc.nodes
        .iter()
        .find(|n| n.id == frag || n.id.eq_ignore_ascii_case(frag))
        .or_else(|| {
            doc.nodes.iter().find(|n| {
                let title = n.title_or_text().trim();
                !title.is_empty() && title.eq_ignore_ascii_case(frag.trim())
            })
        })
        .or_else(|| {
            doc.nodes.iter().find(|n| {
                let first_line = n.title_or_text().lines().next().unwrap_or("").trim();
                !first_line.is_empty() && first_line.eq_ignore_ascii_case(frag.trim())
            })
        })
        .or_else(|| {
            doc.nodes.iter().find(|n| {
                let title = n.title_or_text().to_ascii_lowercase();
                !title.is_empty() && title.contains(&f_lower)
            })
        })
}

fn rects_intersect(a: Rect, b: Rect) -> bool {
    a.x <= b.x + b.w && a.x + a.w >= b.x && a.y <= b.y + b.h && a.y + a.h >= b.y
}

#[component]
fn CanvasEmbedFrame(target: String) -> Element {
    let mut state = use_context::<WorkspaceState>();
    let parsed_dims = parse_embed_dimensions(&target);
    let initial_height = parsed_dims.map(|(_, h)| h).unwrap_or(320.0);
    let mut frame_height = use_signal(move || initial_height);
    let mut resizing = use_signal(|| false);
    let mut drag_start_y = use_signal(|| 0.0_f64);
    let mut drag_start_h = use_signal(move || initial_height);
    let mut pan_x = use_signal(|| 0.0_f64);
    let mut pan_y = use_signal(|| 0.0_f64);
    let mut zoom = use_signal(|| 1.0_f64);
    let mut panning = use_signal(|| false);
    let mut pan_start = use_signal(|| (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64));

    use_effect(use_reactive!(|initial_height| {
        frame_height.set(initial_height);
    }));

    let doc_memo = use_memo(use_reactive!(|target| {
        let (rel_path, fragment_opt) = state.resolve_canvas_link(&target)?;
        let info = (state.vault)()?;
        let full_path = info.root_path.join(&rel_path);
        let raw = std::fs::read_to_string(&full_path).ok()?;
        let doc = CanvasDocument::from_json(&raw);
        let canvas_name = rel_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Canvas")
            .to_string();
        Some((canvas_name, fragment_opt, doc))
    }));
    let Some((canvas_name, fragment_opt, doc)) = doc_memo() else {
        return rsx! {};
    };
    let dark = (state.dark_mode)();

    // Determine which nodes to include in this frame.
    let mut selected_nodes: Vec<&CanvasNode> = Vec::new();
    let mut frame_bounds: Option<Rect> = None;

    if let Some(frag) = fragment_opt.as_deref() {
        if let Some(target_node) = find_canvas_fragment_node(&doc, frag) {
            let target_rect = target_node.bounds();
            let is_container = matches!(
                target_node.kind,
                CanvasNodeKind::Frame { .. } | CanvasNodeKind::Section { .. }
            );
            for n in &doc.nodes {
                if n.id == target_node.id || (is_container && rects_intersect(target_rect, n.bounds())) {
                    selected_nodes.push(n);
                }
            }
            frame_bounds = Some(target_rect);
        }
    }

    if selected_nodes.is_empty() {
        selected_nodes = doc.nodes.iter().collect();
    }

    // Sort so Frames/Sections render behind other items.
    selected_nodes.sort_by_key(|n| match n.kind {
        CanvasNodeKind::Section { .. } => 0u8,
        CanvasNodeKind::Frame { .. } => 1u8,
        _ => 2u8,
    });

    let included_ids: std::collections::HashSet<&str> =
        selected_nodes.iter().map(|n| n.id.as_str()).collect();

    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    if let Some(fb) = frame_bounds {
        min_x = min_x.min(fb.x);
        min_y = min_y.min(fb.y);
        max_x = max_x.max(fb.x + fb.w);
        max_y = max_y.max(fb.y + fb.h);
    }
    for n in &selected_nodes {
        let b = n.bounds();
        min_x = min_x.min(b.x);
        min_y = min_y.min(b.y);
        max_x = max_x.max(b.x + b.w);
        max_y = max_y.max(b.y + b.h);
    }
    if !min_x.is_finite() {
        min_x = 0.0;
        min_y = 0.0;
        max_x = 640.0;
        max_y = 360.0;
    }
    let pad = 28.0;
    let vx = min_x - pad;
    let vy = min_y - pad;
    let vw = (max_x - min_x + pad * 2.0).max(160.0);
    let vh = (max_y - min_y + pad * 2.0).max(120.0);
    let view_box = format!("{vx:.1} {vy:.1} {vw:.1} {vh:.1}");

    let edges_to_render: Vec<_> = doc
        .edges
        .iter()
        .filter(|e| {
            included_ids.contains(e.from_node.as_str())
                && included_ids.contains(e.to_node.as_str())
        })
        .collect();

    let target_open = target.clone();
    let frag_badge = fragment_opt.clone();
    let cur_height = (frame_height)().round() as i32;
    let svg_w = ((cur_height as f64) * (vw / vh)).round().max(160.0) as i32;

    rsx! {
        div {
            class: "my-2 overflow-hidden rounded-lg border border-border bg-card/70 shadow-sm",
            onclick: move |e| e.stop_propagation(),
            if (resizing)() {
                div {
                    class: "fixed inset-0 z-50 cursor-ns-resize select-none",
                    onmousemove: move |e| {
                        let dy = e.client_coordinates().y - (drag_start_y)();
                        let next = ((drag_start_h)() + dy).clamp(140.0, 960.0);
                        frame_height.set(next);
                    },
                    onmouseup: move |e| {
                        e.stop_propagation();
                        resizing.set(false);
                    },
                }
            }
            div { class: "flex items-center justify-between gap-2 border-b border-border bg-muted/40 px-3 py-1.5",
                div { class: "flex items-center gap-2 min-w-0",
                    span { class: "inline-flex items-center rounded bg-primary/15 px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wide text-primary",
                        "Canvas"
                    }
                    span { class: "truncate text-xs font-medium text-foreground",
                        "{canvas_name}"
                    }
                    if let Some(frag) = frag_badge {
                        span { class: "truncate rounded bg-muted px-1.5 py-0.5 text-[11px] font-mono text-muted-foreground",
                            "#{frag}"
                        }
                    }
                }
                div { class: "flex shrink-0 items-center gap-1.5",
                    div { class: "inline-flex items-center rounded border border-border bg-background/60 text-[11px]",
                        button {
                            r#type: "button",
                            title: "Shrink preview",
                            class: "px-1.5 py-0.5 text-muted-foreground hover:bg-accent hover:text-foreground cursor-pointer",
                            onclick: move |e| {
                                e.stop_propagation();
                                let next = ((frame_height)() - 80.0).clamp(140.0, 960.0);
                                frame_height.set(next);
                            },
                            "−"
                        }
                        span { class: "px-1.5 py-0.5 font-mono text-[10px] text-muted-foreground border-x border-border",
                            "{cur_height}px"
                        }
                        button {
                            r#type: "button",
                            title: "Expand preview",
                            class: "px-1.5 py-0.5 text-muted-foreground hover:bg-accent hover:text-foreground cursor-pointer",
                            onclick: move |e| {
                                e.stop_propagation();
                                let next = ((frame_height)() + 80.0).clamp(140.0, 960.0);
                                frame_height.set(next);
                            },
                            "+"
                        }
                    }
                    button {
                        r#type: "button",
                        class: "inline-flex shrink-0 items-center gap-1 rounded border border-border bg-background/80 px-2 py-0.5 text-[11px] font-medium text-foreground hover:bg-accent cursor-pointer",
                        onclick: move |e| {
                            e.stop_propagation();
                            state.open_wikilink(&target_open);
                        },
                        "Open in Canvas"
                    }
                }
            }
            {
                let cur_px = (pan_x)();
                let cur_py = (pan_y)();
                let cur_zoom = (zoom)();
                let grid_bg = if dark {
                    "radial-gradient(circle, rgba(255,255,255,0.09) 1px, transparent 1px)"
                } else {
                    "radial-gradient(circle, rgba(15,23,42,0.11) 1px, transparent 1px)"
                };
                let grid_step = (20.0 * cur_zoom).max(8.0);
                rsx! {
                    div {
                        class: "relative w-full overflow-hidden overscroll-contain select-none cursor-grab active:cursor-grabbing",
                        style: "height: {cur_height}px; background-image: {grid_bg}; background-size: {grid_step}px {grid_step}px; background-position: {cur_px}px {cur_py}px;",
                        onmousedown: move |e| {
                            e.stop_propagation();
                            let c = e.client_coordinates();
                            panning.set(true);
                            pan_start.set((c.x, c.y, (pan_x)(), (pan_y)()));
                        },
                        onmousemove: move |e| {
                            if (panning)() {
                                let c = e.client_coordinates();
                                let (mx0, my0, px0, py0) = (pan_start)();
                                pan_x.set(px0 + (c.x - mx0));
                                pan_y.set(py0 + (c.y - my0));
                            }
                        },
                        onmouseup: move |_| panning.set(false),
                        onmouseleave: move |_| panning.set(false),
                        onwheel: move |e| {
                            e.prevent_default();
                            e.stop_propagation();
                            let delta = e.delta().strip_units().y;
                            let factor = if delta < 0.0 { 1.08 } else { 0.92 };
                            zoom.set((cur_zoom * factor).clamp(0.35, 2.5));
                        },
                        if selected_nodes.is_empty() {
                            div { class: "flex h-full items-center justify-center text-xs text-muted-foreground",
                                "No items in this canvas frame."
                            }
                        } else {
                            div {
                                class: "w-full h-full origin-center pointer-events-none p-2",
                                style: "transform: translate({cur_px}px, {cur_py}px) scale({cur_zoom});",
                                svg {
                                    class: "block select-none rounded",
                                    style: "width: {svg_w}px; min-width: 100%; height: 100%;",
                                    view_box: "{view_box}",
                                    preserve_aspect_ratio: "xMidYMid meet",
                                    // Render nodes
                                    for node in selected_nodes {
                                        {render_canvas_embed_node(node, dark)}
                                    }
                                    // Render edges
                                    for edge in edges_to_render {
                                        if let Some((path_d, label_pt)) = edge_svg_path(&doc, edge) {
                                            {
                                                let stroke_col = edge
                                                    .stroke_color
                                                    .clone()
                                                    .unwrap_or_else(|| if dark { "#8b949e".to_string() } else { "#64748b".to_string() });
                                                let sw = edge.stroke_width.max(1.2);
                                                let dash = if edge.dashed { "6 4" } else { "" };
                                                let end_pt = edge_end_point(&doc, edge);
                                                let show_end_dot = matches!(edge.arrow_kind, ArrowKind::End | ArrowKind::Both);
                                                rsx! {
                                                    g {
                                                        path {
                                                            d: "{path_d}",
                                                            fill: "none",
                                                            stroke: "{stroke_col}",
                                                            stroke_width: "{sw}",
                                                            stroke_dasharray: "{dash}",
                                                            stroke_linecap: "round",
                                                        }
                                                        if show_end_dot {
                                                            circle {
                                                                cx: "{end_pt.0}",
                                                                cy: "{end_pt.1}",
                                                                r: "3.5",
                                                                fill: "{stroke_col}",
                                                            }
                                                        }
                                                        if !edge.label.trim().is_empty() {
                                                            text {
                                                                x: "{label_pt.x}",
                                                                y: "{label_pt.y - 6.0}",
                                                                text_anchor: "middle",
                                                                font_size: "11",
                                                                fill: "{stroke_col}",
                                                                "{edge.label}"
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        // Bottom-Left Infinite Canvas Zoom Pill
                        div {
                            class: "absolute bottom-2 left-2 z-10 flex items-center gap-1 rounded-md border border-border bg-card/90 backdrop-blur px-1.5 py-0.5 text-[10px] shadow-sm",
                            onmousedown: move |e| e.stop_propagation(),
                            button {
                                r#type: "button",
                                class: "px-1 rounded hover:bg-accent cursor-pointer",
                                onclick: move |_| zoom.set((cur_zoom - 0.15).max(0.35)),
                                "−"
                            }
                            span { class: "px-1 font-mono text-muted-foreground", "{(cur_zoom * 100.0).round() as i32}%" }
                            button {
                                r#type: "button",
                                class: "px-1 rounded hover:bg-accent cursor-pointer",
                                onclick: move |_| zoom.set((cur_zoom + 0.15).min(2.5)),
                                "+"
                            }
                            button {
                                r#type: "button",
                                class: "px-1 rounded hover:bg-accent text-muted-foreground hover:text-foreground cursor-pointer",
                                onclick: move |_| {
                                    pan_x.set(0.0);
                                    pan_y.set(0.0);
                                    zoom.set(1.0);
                                },
                                "Fit"
                            }
                        }
                    }
                }
            }
            div {
                title: "Drag to resize preview height",
                class: "flex h-2.5 w-full items-center justify-center border-t border-border/60 bg-muted/30 hover:bg-muted/70 cursor-ns-resize select-none",
                onmousedown: move |e| {
                    e.prevent_default();
                    e.stop_propagation();
                    resizing.set(true);
                    drag_start_y.set(e.client_coordinates().y);
                    drag_start_h.set((frame_height)());
                },
                div { class: "h-0.5 w-10 rounded-full bg-muted-foreground/40" }
            }
        }
    }
}

fn edge_end_point(doc: &CanvasDocument, edge: &orynthia_core::canvas::CanvasEdge) -> (f64, f64) {
    if let Some(p) = edge.to_pos {
        return (p.x, p.y);
    }
    if let Some(n) = doc.nodes.iter().find(|n| n.id == edge.to_node) {
        let p = n.anchor(edge.to_side);
        (p.x, p.y)
    } else {
        (0.0, 0.0)
    }
}

fn render_canvas_embed_node(node: &CanvasNode, dark: bool) -> Element {
    let x = node.x;
    let y = node.y;
    let w = node.width.max(1.0);
    let h = node.height.max(1.0);
    let fill = node.effective_fill(dark);
    let border = node.effective_border(dark);
    let text_col = node.effective_text_color(dark);
    let sw = node.border_width.max(1.0);
    let dash_attr = node.stroke_dash.as_deref().unwrap_or("");
    let rot_attr = if node.rotation.abs() > 0.01 {
        format!("rotate({} {} {})", node.rotation, x + w * 0.5, y + h * 0.5)
    } else {
        String::new()
    };

    let inner = match &node.kind {
        CanvasNodeKind::Frame { title } | CanvasNodeKind::Section { title } => {
            let is_frame = matches!(node.kind, CanvasNodeKind::Frame { .. });
            let trimmed = title.trim();
            let display = if trimmed.is_empty() {
                if is_frame { "Frame" } else { "Section" }
            } else {
                trimmed
            };
            let dash = if is_frame { "" } else { "6 4" };
            rsx! {
                g {
                    rect {
                        x: "{x}",
                        y: "{y}",
                        width: "{w}",
                        height: "{h}",
                        rx: "10",
                        ry: "10",
                        fill: "{fill}",
                        stroke: "{border}",
                        stroke_width: "{sw}",
                        stroke_dasharray: "{dash}",
                    }
                    text {
                        x: "{x + 10.0}",
                        y: "{y + 18.0}",
                        font_size: "12",
                        font_weight: "600",
                        fill: "{text_col}",
                        "{display}"
                    }
                }
            }
        }
        CanvasNodeKind::Shape { shape, label } => {
            let label = label.trim();
            let cx = x + w * 0.5;
            let cy = y + h * 0.5;
            rsx! {
                g {
                    match shape {
                        VectorShape::Ellipse => rsx! {
                            ellipse {
                                cx: "{cx}",
                                cy: "{cy}",
                                rx: "{w * 0.5}",
                                ry: "{h * 0.5}",
                                fill: "{fill}",
                                stroke: "{border}",
                                stroke_width: "{sw}",
                            }
                        },
                        VectorShape::Diamond => {
                            let pts = format!("{cx},{y} {},{cy} {cx},{} {x},{cy}", x + w, y + h);
                            rsx! {
                                polygon {
                                    points: "{pts}",
                                    fill: "{fill}",
                                    stroke: "{border}",
                                    stroke_width: "{sw}",
                                }
                            }
                        }
                        VectorShape::Hexagon => {
                            let inset = (w * 0.2).min(28.0);
                            let pts = format!(
                                "{},{} {},{} {},{} {},{} {},{} {},{}",
                                x + inset, y,
                                x + w - inset, y,
                                x + w, cy,
                                x + w - inset, y + h,
                                x + inset, y + h,
                                x, cy
                            );
                            rsx! {
                                polygon {
                                    points: "{pts}",
                                    fill: "{fill}",
                                    stroke: "{border}",
                                    stroke_width: "{sw}",
                                }
                            }
                        }
                        VectorShape::Triangle => {
                            let pts = format!(
                                "{},{} {},{} {},{}",
                                x + w * 0.5, y,
                                x + w, y + h,
                                x, y + h
                            );
                            rsx! {
                                polygon {
                                    points: "{pts}",
                                    fill: "{fill}",
                                    stroke: "{border}",
                                    stroke_width: "{sw}",
                                }
                            }
                        }
                        VectorShape::Star => {
                            let cx = x + w * 0.5;
                            let cy = y + h * 0.5;
                            let rx = w * 0.5;
                            let ry = h * 0.5;
                            let mut pts_vec = Vec::with_capacity(10);
                            for i in 0..10 {
                                let angle = -std::f64::consts::FRAC_PI_2 + (i as f64) * std::f64::consts::PI / 5.0;
                                let r_scale = if i % 2 == 0 { 1.0 } else { 0.42 };
                                pts_vec.push(format!("{:.1},{:.1}", cx + rx * r_scale * angle.cos(), cy + ry * r_scale * angle.sin()));
                            }
                            let pts = pts_vec.join(" ");
                            rsx! {
                                polygon {
                                    points: "{pts}",
                                    fill: "{fill}",
                                    stroke: "{border}",
                                    stroke_width: "{sw}",
                                }
                            }
                        }
                        VectorShape::Rectangle | VectorShape::RoundedRect | VectorShape::Pill => {
                            let rx = match shape {
                                VectorShape::Rectangle => 2.0,
                                VectorShape::RoundedRect => 10.0,
                                VectorShape::Pill => (h * 0.5).min(999.0),
                                _ => 8.0,
                            };
                            rsx! {
                                rect {
                                    x: "{x}",
                                    y: "{y}",
                                    width: "{w}",
                                    height: "{h}",
                                    rx: "{rx}",
                                    ry: "{rx}",
                                    fill: "{fill}",
                                    stroke: "{border}",
                                    stroke_width: "{sw}",
                                }
                            }
                        }
                    }
                    if !label.is_empty() {
                        text {
                            x: "{cx}",
                            y: "{cy + 4.0}",
                            text_anchor: "middle",
                            font_size: "12",
                            fill: "{text_col}",
                            "{label}"
                        }
                    }
                }
            }
        }
        CanvasNodeKind::Path { points, closed } => {
            let world_pts: Vec<Vec2> = points
                .iter()
                .map(|p| Vec2::new(x + p.x * w, y + p.y * h))
                .collect();
            let d = smooth_svg_path(&world_pts, *closed);
            let fill_attr = if *closed { fill.as_str() } else { "none" };
            rsx! {
                path {
                    d: "{d}",
                    fill: "{fill_attr}",
                    stroke: "{border}",
                    stroke_width: "{sw.max(2.0)}",
                    stroke_dasharray: "{dash_attr}",
                    stroke_linecap: "round",
                    stroke_linejoin: "round",
                }
            }
        }
        CanvasNodeKind::Code { code, language } => {
            let lang = if language.trim().is_empty() { "code" } else { language.as_str() };
            let lines: Vec<&str> = code.lines().take(5).collect();
            rsx! {
                g {
                    rect {
                        x: "{x}",
                        y: "{y}",
                        width: "{w}",
                        height: "{h}",
                        rx: "8",
                        ry: "8",
                        fill: "{fill}",
                        stroke: "{border}",
                        stroke_width: "{sw}",
                    }
                    text {
                        x: "{x + 10.0}",
                        y: "{y + 18.0}",
                        font_size: "10",
                        font_family: "monospace",
                        fill: "{border}",
                        "{lang}"
                    }
                    for (i, line) in lines.into_iter().enumerate() {
                        text {
                            x: "{x + 10.0}",
                            y: "{y + 34.0 + (i as f64) * 14.0}",
                            font_size: "11",
                            font_family: "monospace",
                            fill: "{text_col}",
                            "{line}"
                        }
                    }
                }
            }
        }
        CanvasNodeKind::File { file } => {
            let doc_kind = DocumentKind::from_path(std::path::Path::new(file))
                .unwrap_or(DocumentKind::Markdown);
            let stem = std::path::Path::new(file)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(file.as_str());
            let accent = if dark { "#818cf8" } else { "#4f46e5" };
            let card_bg = if dark { "#16161b" } else { "#ffffff" };
            let card_border = if dark { "#2c2c35" } else { "#e4e4e7" };
            let hdr_bg = if dark { "rgba(255,255,255,0.04)" } else { "rgba(0,0,0,0.03)" };
            let txt_col = if dark { "#f4f4f5" } else { "#18181b" };
            let muted_col = if dark { "#a1a1aa" } else { "#71717a" };
            rsx! {
                g {
                    rect {
                        x: "{x}",
                        y: "{y}",
                        width: "{w}",
                        height: "{h}",
                        rx: "8",
                        ry: "8",
                        fill: "{card_bg}",
                        stroke: "{card_border}",
                        stroke_width: "1.2",
                    }
                    rect {
                        x: "{x}",
                        y: "{y}",
                        width: "{w}",
                        height: "24",
                        rx: "8",
                        ry: "8",
                        fill: "{hdr_bg}",
                    }
                    rect {
                        x: "{x}",
                        y: "{y}",
                        width: "{w}",
                        height: "2.5",
                        fill: "{accent}",
                    }
                    text {
                        x: "{x + 10.0}",
                        y: "{y + 16.0}",
                        font_size: "10",
                        font_weight: "700",
                        font_family: "monospace",
                        fill: "{accent}",
                        "{doc_kind.badge_label()}"
                    }
                    text {
                        x: "{x + 36.0}",
                        y: "{y + 16.0}",
                        font_size: "11",
                        font_weight: "600",
                        fill: "{txt_col}",
                        "{stem}"
                    }
                    text {
                        x: "{x + 10.0}",
                        y: "{y + 42.0}",
                        font_size: "10",
                        font_family: "monospace",
                        fill: "{muted_col}",
                        "{file}"
                    }
                }
            }
        }
        CanvasNodeKind::Schema { title, engine, code } => {
            let db_engine = match engine.to_ascii_lowercase().as_str() {
                "sql" | "sqlite" => orynthia_core::db_builder::DbEngine::Sql,
                "mongodb" | "mongo" => orynthia_core::db_builder::DbEngine::MongoDb,
                _ => orynthia_core::db_builder::DbEngine::Postgres,
            };
            let parsed_doc = orynthia_core::db_builder::DbSchemaDocument {
                name: title.clone(),
                engine: db_engine,
                tables: Vec::new(),
            };
            let parsed = parsed_doc.parse_from_code(code).document;
            let accent = match db_engine {
                orynthia_core::db_builder::DbEngine::Postgres => if dark { "#38bdf8" } else { "#0284c7" },
                orynthia_core::db_builder::DbEngine::Sql => if dark { "#818cf8" } else { "#4f46e5" },
                orynthia_core::db_builder::DbEngine::MongoDb => if dark { "#34d399" } else { "#059669" },
            };
            let card_bg = if dark { "#0f1117" } else { "#f4f6fa" };
            let card_border = if dark { "#2c2c35" } else { "#cbd5e1" };
            let hdr_bg = if dark { "#181b23" } else { "#e9edf5" };
            let txt_col = if dark { "#f4f4f5" } else { "#18181b" };
            let muted_col = if dark { "#a1a1aa" } else { "#64748b" };
            rsx! {
                g {
                    rect {
                        x: "{x}",
                        y: "{y}",
                        width: "{w}",
                        height: "{h}",
                        rx: "8",
                        ry: "8",
                        fill: "{card_bg}",
                        stroke: "{card_border}",
                        stroke_width: "1.2",
                    }
                    rect {
                        x: "{x}",
                        y: "{y}",
                        width: "{w}",
                        height: "24",
                        rx: "8",
                        ry: "8",
                        fill: "{hdr_bg}",
                    }
                    rect {
                        x: "{x}",
                        y: "{y}",
                        width: "{w}",
                        height: "2.5",
                        fill: "{accent}",
                    }
                    text {
                        x: "{x + 10.0}",
                        y: "{y + 16.0}",
                        font_size: "10",
                        font_weight: "700",
                        font_family: "monospace",
                        fill: "{accent}",
                        "ERD"
                    }
                    text {
                        x: "{x + 38.0}",
                        y: "{y + 16.0}",
                        font_size: "11",
                        font_weight: "600",
                        fill: "{txt_col}",
                        "{title}"
                    }
                    for (ti, t) in parsed.tables.iter().take(4).enumerate() {
                        text {
                            x: "{x + 10.0}",
                            y: "{y + 42.0 + (ti as f64) * 16.0}",
                            font_size: "10",
                            font_family: "monospace",
                            fill: "{muted_col}",
                            "{t.name} ({t.columns.len()})"
                        }
                    }
                }
            }
        }
        CanvasNodeKind::Text { .. } | CanvasNodeKind::Image { .. } => {
            let title = node.title_or_text();
            let lines: Vec<&str> = title.lines().take(4).collect();
            rsx! {
                g {
                    rect {
                        x: "{x}",
                        y: "{y}",
                        width: "{w}",
                        height: "{h}",
                        rx: "8",
                        ry: "8",
                        fill: "{fill}",
                        stroke: "{border}",
                        stroke_width: "{sw}",
                    }
                    for (i, line) in lines.into_iter().enumerate() {
                        text {
                            x: "{x + 10.0}",
                            y: "{y + 22.0 + (i as f64) * 16.0}",
                            font_size: "12",
                            fill: "{text_col}",
                            "{line}"
                        }
                    }
                }
            }
        }
    };
    if rot_attr.is_empty() {
        inner
    } else {
        rsx! {
            g { transform: "{rot_attr}", {inner} }
        }
    }
}

#[component]
fn SchemaEmbedCard(target: String) -> Element {
    let mut state = use_context::<WorkspaceState>();
    let parsed_dims = parse_embed_dimensions(&target);
    let initial_height = parsed_dims.map(|(_, h)| h).unwrap_or(340.0);
    let mut frame_height = use_signal(move || initial_height);
    let mut resizing = use_signal(|| false);
    let mut drag_start_y = use_signal(|| 0.0_f64);
    let mut drag_start_h = use_signal(move || initial_height);
    let mut pan_x = use_signal(|| 0.0_f64);
    let mut pan_y = use_signal(|| 0.0_f64);
    let mut zoom = use_signal(|| 1.0_f64);
    let mut panning = use_signal(|| false);
    let mut pan_start = use_signal(|| (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64));

    use_effect(use_reactive!(|initial_height| {
        frame_height.set(initial_height);
    }));

    let resolved_db = state.resolve_database_link(&target);
    let schema = if let Some((ref rel_path, _)) = resolved_db {
        if (state.active_note_path)().as_ref() == Some(rel_path) {
            orynthia_core::db_builder::DbSchemaDocument::from_json(&(state.active_note_content)())
        } else if let Some(info) = (state.vault)() {
            std::fs::read_to_string(info.root_path.join(rel_path))
                .map(|raw| orynthia_core::db_builder::DbSchemaDocument::from_json(&raw))
                .unwrap_or_else(|_| (state.db_schema)())
        } else {
            (state.db_schema)()
        }
    } else {
        (state.db_schema)()
    };
    let open_path = resolved_db.as_ref().map(|(p, _)| p.clone());
    let dark = (state.dark_mode)();

    const CARD_W: f64 = 264.0;
    const HDR_H: f64 = 34.0;
    const ROW_H: f64 = 26.0;

    // Compute bounding box of the entire ERD canvas
    let mut min_x = f64::MAX;
    let mut min_y = f64::MAX;
    let mut max_x = f64::MIN;
    let mut max_y = f64::MIN;
    for tbl in &schema.tables {
        let th = HDR_H + (tbl.columns.len().max(1) as f64) * ROW_H + 4.0;
        min_x = min_x.min(tbl.x);
        min_y = min_y.min(tbl.y);
        max_x = max_x.max(tbl.x + CARD_W);
        max_y = max_y.max(tbl.y + th);
    }
    let (vx, vy, vw, vh) = if schema.tables.is_empty() || min_x == f64::MAX {
        (0.0, 0.0, 640.0, 320.0)
    } else {
        let pad = 36.0;
        (
            min_x - pad,
            min_y - pad,
            (max_x - min_x + pad * 2.0).max(320.0),
            (max_y - min_y + pad * 2.0).max(200.0),
        )
    };

    // Precompute SVG relationship lines
    struct EmbedRel {
        d: String,
        sx: f64,
        sy: f64,
        ex: f64,
        ey: f64,
        src_dir: f64,
        dst_dir: f64,
        color: String,
    }
    let mut rels: Vec<EmbedRel> = Vec::new();
    for src_t in &schema.tables {
        for (src_col_idx, col) in src_t.columns.iter().enumerate() {
            let Some(ref target_t_name) = col.ref_table else {
                continue;
            };
            let Some(dst_t) = schema
                .tables
                .iter()
                .find(|t| t.name.eq_ignore_ascii_case(target_t_name))
            else {
                continue;
            };
            let dst_col_idx = col
                .ref_column
                .as_ref()
                .and_then(|rc| dst_t.columns.iter().position(|c| c.name.eq_ignore_ascii_case(rc)))
                .unwrap_or(0);

            let sy = src_t.y + HDR_H + (src_col_idx as f64) * ROW_H + ROW_H * 0.5;
            let ey = dst_t.y + HDR_H + (dst_col_idx as f64) * ROW_H + ROW_H * 0.5;
            let src_center = src_t.x + CARD_W * 0.5;
            let dst_center = dst_t.x + CARD_W * 0.5;
            let (sx, ex, c1x, c2x, src_dir, dst_dir) = if dst_center >= src_center {
                let sx = src_t.x + CARD_W;
                let ex = dst_t.x;
                let dx = ((ex - sx).abs() * 0.5).max(48.0);
                (sx, ex, sx + dx, ex - dx, 1.0, -1.0)
            } else {
                let sx = src_t.x;
                let ex = dst_t.x + CARD_W;
                let dx = ((ex - sx).abs() * 0.5).max(48.0);
                (sx, ex, sx - dx, ex + dx, -1.0, 1.0)
            };
            rels.push(EmbedRel {
                d: format!("M {sx:.1} {sy:.1} C {c1x:.1} {sy:.1}, {c2x:.1} {ey:.1}, {ex:.1} {ey:.1}"),
                sx,
                sy,
                ex,
                ey,
                src_dir,
                dst_dir,
                color: src_t.color.clone(),
            });
        }
    }

    let card_bg = if dark { "#18181b" } else { "#ffffff" };
    let hdr_bg = if dark { "#27272a" } else { "#f4f4f5" };
    let card_stroke = if dark { "#3f3f46" } else { "#e4e4e7" };
    let text_col = if dark { "#f4f4f5" } else { "#18181b" };
    let muted_col = if dark { "#a1a1aa" } else { "#71717a" };
    let canvas_bg = if dark { "#09090b" } else { "#fafafa" };
    let cur_h = frame_height();

    rsx! {
        div {
            class: "my-3 rounded-xl border border-border bg-card/80 overflow-hidden shadow-sm select-none",
            if resizing() {
                div {
                    class: "fixed inset-0 z-50 cursor-ns-resize",
                    onmousemove: move |e| {
                        let dy = e.client_coordinates().y - drag_start_y();
                        frame_height.set((drag_start_h() + dy).clamp(180.0, 960.0));
                    },
                    onmouseup: move |e| {
                        e.stop_propagation();
                        resizing.set(false);
                    },
                }
            }

            // Header bar
            div { class: "px-3.5 py-2 border-b border-border/60 bg-muted/25 flex items-center justify-between gap-2",
                div { class: "flex items-center gap-2 min-w-0",
                    span { class: "h-2 w-2 rounded-full bg-primary shrink-0" }
                    span { class: "text-xs font-semibold font-mono text-foreground truncate",
                        "{schema.name}"
                    }
                    Badge { variant: BadgeVariant::Secondary, class: "text-[10px] px-1.5 py-0",
                        "{schema.engine.label()}"
                    }
                    span { class: "text-[11px] font-mono text-muted-foreground",
                        "{schema.tables.len()} tables · {rels.len()} FKs"
                    }
                }
                div { class: "flex items-center gap-1.5 shrink-0",
                    div { class: "inline-flex items-center rounded border border-border bg-background/60 text-[11px]",
                        button {
                            r#type: "button",
                            title: "Shrink preview",
                            class: "px-1.5 py-0.5 text-muted-foreground hover:bg-accent hover:text-foreground cursor-pointer",
                            onclick: move |e| {
                                e.stop_propagation();
                                frame_height.set((cur_h - 60.0).max(180.0));
                            },
                            "−"
                        }
                        span { class: "px-1.5 py-0.5 font-mono text-[10px] text-muted-foreground border-x border-border",
                            "{cur_h.round() as i32}px"
                        }
                        button {
                            r#type: "button",
                            title: "Expand preview",
                            class: "px-1.5 py-0.5 text-muted-foreground hover:bg-accent hover:text-foreground cursor-pointer",
                            onclick: move |e| {
                                e.stop_propagation();
                                frame_height.set((cur_h + 60.0).min(960.0));
                            },
                            "+"
                        }
                    }
                    button {
                        r#type: "button",
                        class: "rounded-md border border-border bg-background px-2.5 py-0.5 text-[11px] font-medium text-primary hover:bg-accent cursor-pointer",
                        onclick: move |e| {
                            e.stop_propagation();
                            if let Some(ref p) = open_path {
                                state.open_note(p.clone());
                            } else {
                                state.open_db_builder_tab();
                            }
                        },
                        "Open in ERD Studio"
                    }
                }
            }

            // Full Infinite ERD Canvas SVG Viewport
            {
                let cur_px = (pan_x)();
                let cur_py = (pan_y)();
                let cur_zoom = (zoom)();
                let grid_bg = if dark {
                    "radial-gradient(circle, rgba(255,255,255,0.09) 1px, transparent 1px)"
                } else {
                    "radial-gradient(circle, rgba(15,23,42,0.11) 1px, transparent 1px)"
                };
                let grid_step = (20.0 * cur_zoom).max(8.0);
                rsx! {
                    div {
                        style: "height: {cur_h}px; background-color: {canvas_bg}; background-image: {grid_bg}; background-size: {grid_step}px {grid_step}px; background-position: {cur_px}px {cur_py}px;",
                        class: "relative w-full overflow-hidden overscroll-contain select-none cursor-grab active:cursor-grabbing",
                        onmousedown: move |e| {
                            e.stop_propagation();
                            let c = e.client_coordinates();
                            panning.set(true);
                            pan_start.set((c.x, c.y, (pan_x)(), (pan_y)()));
                        },
                        onmousemove: move |e| {
                            if (panning)() {
                                let c = e.client_coordinates();
                                let (mx0, my0, px0, py0) = (pan_start)();
                                pan_x.set(px0 + (c.x - mx0));
                                pan_y.set(py0 + (c.y - my0));
                            }
                        },
                        onmouseup: move |_| panning.set(false),
                        onmouseleave: move |_| panning.set(false),
                        onwheel: move |e| {
                            e.prevent_default();
                            e.stop_propagation();
                            let delta = e.delta().strip_units().y;
                            let factor = if delta < 0.0 { 1.08 } else { 0.92 };
                            zoom.set((cur_zoom * factor).clamp(0.35, 2.5));
                        },
                        if schema.tables.is_empty() {
                            div { class: "h-full flex items-center justify-center text-xs text-muted-foreground",
                                "Empty database schema"
                            }
                        } else {
                            div {
                                class: "w-full h-full origin-center pointer-events-none",
                                style: "transform: translate({cur_px}px, {cur_py}px) scale({cur_zoom});",
                                svg {
                                    class: "w-full h-full",
                                    view_box: "{vx} {vy} {vw} {vh}",
                                    preserve_aspect_ratio: "xMidYMid meet",

                                    // Relationship connectors
                                    for rel in rels {
                                        {
                                            let cx = rel.sx + rel.src_dir * 8.0;
                                            let tx = rel.ex + rel.dst_dir * 7.0;
                                            rsx! {
                                                g { opacity: "0.85",
                                                    path {
                                                        d: "{rel.d}",
                                                        fill: "none",
                                                        stroke: "{rel.color}",
                                                        stroke_width: "2",
                                                    }
                                                    line { x1: "{rel.sx}", y1: "{rel.sy}", x2: "{cx}", y2: "{rel.sy - 4.5}", stroke: "{rel.color}", stroke_width: "2" }
                                                    line { x1: "{rel.sx}", y1: "{rel.sy}", x2: "{cx}", y2: "{rel.sy + 4.5}", stroke: "{rel.color}", stroke_width: "2" }
                                                    line { x1: "{tx}", y1: "{rel.ey - 4.5}", x2: "{tx}", y2: "{rel.ey + 4.5}", stroke: "{rel.color}", stroke_width: "2" }
                                                    circle { cx: "{rel.ex}", cy: "{rel.ey}", r: "3.5", fill: "{rel.color}" }
                                                }
                                            }
                                        }
                                    }

                                    // Table / Model cards
                                    for tbl in &schema.tables {
                                        {
                                            let th = HDR_H + (tbl.columns.len().max(1) as f64) * ROW_H + 4.0;
                                            let tx = tbl.x;
                                            let ty = tbl.y;
                                            rsx! {
                                                g {
                                                    rect {
                                                        x: "{tx}",
                                                        y: "{ty}",
                                                        width: "{CARD_W}",
                                                        height: "{th}",
                                                        rx: "8",
                                                        ry: "8",
                                                        fill: "{card_bg}",
                                                        stroke: "{card_stroke}",
                                                        stroke_width: "1.2",
                                                    }
                                                    rect {
                                                        x: "{tx}",
                                                        y: "{ty}",
                                                        width: "{CARD_W}",
                                                        height: "{HDR_H}",
                                                        rx: "8",
                                                        ry: "8",
                                                        fill: "{hdr_bg}",
                                                    }
                                                    rect {
                                                        x: "{tx}",
                                                        y: "{ty}",
                                                        width: "{CARD_W}",
                                                        height: "3.5",
                                                        rx: "2",
                                                        fill: "{tbl.color}",
                                                    }
                                                    text {
                                                        x: "{tx + 12.0}",
                                                        y: "{ty + 22.0}",
                                                        font_size: "12",
                                                        font_weight: "600",
                                                        font_family: "monospace",
                                                        fill: "{text_col}",
                                                        "{tbl.name}"
                                                    }
                                                    text {
                                                        x: "{tx + CARD_W - 12.0}",
                                                        y: "{ty + 22.0}",
                                                        text_anchor: "end",
                                                        font_size: "10",
                                                        font_family: "monospace",
                                                        fill: "{muted_col}",
                                                        "{tbl.columns.len()}"
                                                    }
                                                    for (ci, col) in tbl.columns.iter().enumerate() {
                                                        {
                                                            let ry = ty + HDR_H + (ci as f64) * ROW_H;
                                                            let badge = if col.primary_key {
                                                                Some(("PK", "#f59e0b"))
                                                            } else if col.ref_table.is_some() {
                                                                Some(("FK", "#38bdf8"))
                                                            } else if col.unique {
                                                                Some(("UQ", "#34d399"))
                                                            } else {
                                                                None
                                                            };
                                                            let ty_str = col.display_type(schema.engine);
                                                            rsx! {
                                                                g {
                                                                    line {
                                                                        x1: "{tx}",
                                                                        y1: "{ry}",
                                                                        x2: "{tx + CARD_W}",
                                                                        y2: "{ry}",
                                                                        stroke: "{card_stroke}",
                                                                        stroke_width: "0.6",
                                                                    }
                                                                    if let Some((b_txt, b_col)) = badge {
                                                                        text {
                                                                            x: "{tx + 10.0}",
                                                                            y: "{ry + 17.0}",
                                                                            font_size: "9",
                                                                            font_weight: "700",
                                                                            font_family: "monospace",
                                                                            fill: "{b_col}",
                                                                            "{b_txt}"
                                                                        }
                                                                    }
                                                                    text {
                                                                        x: "{tx + 30.0}",
                                                                        y: "{ry + 17.0}",
                                                                        font_size: "11",
                                                                        font_family: "monospace",
                                                                        fill: "{text_col}",
                                                                        "{col.name}"
                                                                    }
                                                                    text {
                                                                        x: "{tx + CARD_W - 10.0}",
                                                                        y: "{ry + 17.0}",
                                                                        text_anchor: "end",
                                                                        font_size: "10",
                                                                        font_family: "monospace",
                                                                        fill: "{muted_col}",
                                                                        "{ty_str}"
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        // Bottom-Left Infinite Canvas Zoom Pill
                        div {
                            class: "absolute bottom-2 left-2 z-10 flex items-center gap-1 rounded-md border border-border bg-card/90 backdrop-blur px-1.5 py-0.5 text-[10px] shadow-sm",
                            onmousedown: move |e| e.stop_propagation(),
                            button {
                                r#type: "button",
                                class: "px-1 rounded hover:bg-accent cursor-pointer",
                                onclick: move |_| zoom.set((cur_zoom - 0.15).max(0.35)),
                                "−"
                            }
                            span { class: "px-1 font-mono text-muted-foreground", "{(cur_zoom * 100.0).round() as i32}%" }
                            button {
                                r#type: "button",
                                class: "px-1 rounded hover:bg-accent cursor-pointer",
                                onclick: move |_| zoom.set((cur_zoom + 0.15).min(2.5)),
                                "+"
                            }
                            button {
                                r#type: "button",
                                class: "px-1 rounded hover:bg-accent text-muted-foreground hover:text-foreground cursor-pointer",
                                onclick: move |_| {
                                    pan_x.set(0.0);
                                    pan_y.set(0.0);
                                    zoom.set(1.0);
                                },
                                "Fit"
                            }
                        }
                    }
                }
            }

            // Bottom resize handle
            div {
                class: "h-2 w-full cursor-ns-resize bg-muted/20 hover:bg-primary/30 transition-colors flex items-center justify-center border-t border-border/50",
                onmousedown: move |e| {
                    e.stop_propagation();
                    resizing.set(true);
                    drag_start_y.set(e.client_coordinates().y);
                    drag_start_h.set(frame_height());
                },
                div { class: "w-10 h-0.5 rounded-full bg-border" }
            }
        }
    }
}

#[component]
fn NoteEmbedCard(target: String) -> Element {
    let mut state = use_context::<WorkspaceState>();
    let embed_memo = use_memo(use_reactive!(|target| {
        let (rel_path, heading_opt) = state.resolve_note_link(&target)?;
        if (state.active_note_path)().as_ref() == Some(&rel_path) {
            return Some((String::new(), None, Vec::new(), true));
        }
        let info = (state.vault)()?;
        let raw = std::fs::read_to_string(info.root_path.join(&rel_path)).ok()?;
        let (_, _, body) = split_frontmatter_and_body(&raw);
        let snippet = match heading_opt.as_deref() {
            Some(h) => extract_markdown_section(&body, h),
            None => body,
        };
        let blocks = parse_document_blocks(DocumentKind::Markdown, &snippet);
        let title = rel_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Note")
            .to_string();
        Some((title, heading_opt, blocks, false))
    }));
    let Some((title, heading_opt, blocks, is_self)) = embed_memo() else {
        return rsx! {};
    };
    if is_self {
        return rsx! {
            div { class: "my-2 rounded-md border border-border bg-muted/30 px-3 py-2 text-xs text-muted-foreground",
                "Self-embed skipped: [[{target}]]"
            }
        };
    }
    let target_open = target.clone();

    rsx! {
        div {
            class: "my-2 overflow-hidden rounded-lg border border-border bg-card/60 shadow-xs",
            onclick: move |e| e.stop_propagation(),
            div { class: "flex items-center justify-between gap-2 border-b border-border bg-muted/35 px-3 py-1.5",
                div { class: "flex items-center gap-2 min-w-0",
                    span { class: "inline-flex items-center rounded bg-primary/15 px-1.5 py-0.5 text-[10px] font-semibold uppercase tracking-wide text-primary",
                        "Note"
                    }
                    span { class: "truncate text-xs font-medium text-foreground",
                        "{title}"
                    }
                    if let Some(h) = heading_opt {
                        span { class: "truncate rounded bg-muted px-1.5 py-0.5 text-[11px] font-mono text-muted-foreground",
                            "#{h}"
                        }
                    }
                }
                button {
                    r#type: "button",
                    class: "inline-flex shrink-0 items-center rounded border border-border bg-background/80 px-2 py-0.5 text-[11px] font-medium text-foreground hover:bg-accent cursor-pointer",
                    onclick: move |e| {
                        e.stop_propagation();
                        state.open_wikilink(&target_open);
                    },
                    "Open Note"
                }
            }
            div { class: "max-h-80 overflow-y-auto overscroll-contain px-4 py-3 space-y-2 text-sm",
                if blocks.is_empty() {
                    span { class: "text-xs text-muted-foreground", "Empty note." }
                } else {
                    for block in blocks {
                        {render_block_preview(&block, state, false, 14)}
                    }
                }
            }
        }
    }
}

fn extract_markdown_section(body: &str, heading: &str) -> String {
    let target_lower = heading.trim().to_ascii_lowercase();
    let mut capturing = false;
    let mut target_level = 0usize;
    let mut out = Vec::new();
    for line in body.lines() {
        let trimmed = line.trim_start();
        let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
        let is_heading = (1..=6).contains(&hashes)
            && trimmed
                .as_bytes()
                .get(hashes)
                .is_some_and(|b| *b == b' ' || *b == b'\t');
        if is_heading {
            let h_text = trimmed[hashes..].trim().to_ascii_lowercase();
            if !capturing && h_text == target_lower {
                capturing = true;
                target_level = hashes;
                out.push(line);
                continue;
            } else if capturing && hashes <= target_level {
                break;
            }
        }
        if capturing {
            out.push(line);
        }
    }
    if out.is_empty() {
        body.to_string()
    } else {
        out.join("\n")
    }
}

#[component]
fn MermaidDiagramCard(code: String) -> Element {
    let mut show_source = use_signal(|| false);
    let state = use_context::<WorkspaceState>();
    let dark = (state.dark_mode)();

    let first_line = code
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("%%"))
        .unwrap_or("")
        .to_ascii_lowercase();

    enum MermaidKind {
        Pie(MermaidPie),
        Git(MermaidGitGraph),
        Sequence(MermaidSequence),
        Gantt(MermaidGantt),
        Mindmap(MermaidMindmap),
        Flow(MermaidGraph),
    }

    let kind = if first_line.starts_with("pie") {
        MermaidKind::Pie(parse_mermaid_pie(&code))
    } else if first_line.starts_with("gitgraph") {
        MermaidKind::Git(parse_mermaid_gitgraph(&code))
    } else if first_line.starts_with("sequencediagram") {
        MermaidKind::Sequence(parse_mermaid_sequence(&code))
    } else if first_line.starts_with("gantt") {
        MermaidKind::Gantt(parse_mermaid_gantt(&code))
    } else if first_line.starts_with("mindmap") {
        MermaidKind::Mindmap(parse_mermaid_mindmap(&code))
    } else if first_line.starts_with("classdiagram") {
        MermaidKind::Flow(parse_mermaid_class_as_flow(&code))
    } else if first_line.starts_with("erdiagram") {
        MermaidKind::Flow(parse_mermaid_er_as_flow(&code))
    } else {
        MermaidKind::Flow(parse_mermaid_flowchart(&code))
    };

    let is_empty = match &kind {
        MermaidKind::Pie(p) => p.slices.is_empty(),
        MermaidKind::Git(g) => g.commits.is_empty(),
        MermaidKind::Sequence(s) => s.participants.is_empty(),
        MermaidKind::Gantt(g) => g.tasks.is_empty(),
        MermaidKind::Mindmap(m) => m.nodes.is_empty(),
        MermaidKind::Flow(f) => f.nodes.is_empty(),
    };

    rsx! {
        div {
            class: "my-2 overflow-hidden rounded-lg border border-border bg-card/60",
            onclick: move |e| e.stop_propagation(),
            div { class: "flex items-center justify-between border-b border-border bg-muted/40 px-3 py-1.5 text-[11px]",
                span { class: "font-mono uppercase tracking-wider text-muted-foreground",
                    match &kind {
                        MermaidKind::Pie(_) => "Mermaid · Pie",
                        MermaidKind::Git(_) => "Mermaid · GitGraph",
                        MermaidKind::Sequence(_) => "Mermaid · Sequence",
                        MermaidKind::Gantt(_) => "Mermaid · Gantt",
                        MermaidKind::Mindmap(_) => "Mermaid · Mindmap",
                        MermaidKind::Flow(_) => "Mermaid",
                    }
                }
                button {
                    r#type: "button",
                    class: "rounded border border-border bg-background/80 px-2 py-0.5 text-[10px] font-medium text-foreground hover:bg-accent cursor-pointer",
                    onclick: move |e| {
                        e.stop_propagation();
                        show_source.set(!show_source());
                    },
                    if show_source() { "Diagram" } else { "Source" }
                }
            }
            if show_source() || is_empty {
                pre { class: "p-3 text-xs font-mono overflow-x-auto text-foreground",
                    "{code}"
                }
            } else {
                match &kind {
                    MermaidKind::Pie(p) => render_mermaid_pie_svg(p, dark),
                    MermaidKind::Git(g) => render_mermaid_gitgraph_svg(g, dark),
                    MermaidKind::Sequence(s) => render_mermaid_sequence_svg(s, dark),
                    MermaidKind::Gantt(g) => render_mermaid_gantt_svg(g, dark),
                    MermaidKind::Mindmap(m) => render_mermaid_mindmap_svg(m, dark),
                    MermaidKind::Flow(f) => render_mermaid_svg(f, dark),
                }
            }
        }
    }
}

struct MermaidSequence {
    participants: Vec<String>,
    messages: Vec<(usize, usize, String, bool)>,
}

fn parse_mermaid_sequence(code: &str) -> MermaidSequence {
    let mut participants: Vec<String> = Vec::new();
    let mut messages = Vec::new();
    let mut get_p = |name: &str| -> usize {
        let n = name.trim();
        if let Some(i) = participants.iter().position(|p| p == n) {
            i
        } else {
            participants.push(n.to_string());
            participants.len() - 1
        }
    };

    for line in code.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with("%%") {
            continue;
        }
        let low = t.to_ascii_lowercase();
        if low.starts_with("sequencediagram")
            || low.starts_with("autonumber")
            || low.starts_with("note ")
            || low.starts_with("loop ")
            || low.starts_with("alt ")
            || low.starts_with("else")
            || low == "end"
        {
            continue;
        }
        if let Some(rest) = t.strip_prefix("participant ").or_else(|| t.strip_prefix("actor ")) {
            let name = rest.split(" as ").next().unwrap_or(rest).trim();
            if !name.is_empty() {
                get_p(name);
            }
            continue;
        }
        for (op, dashed) in [("-->>", true), ("->>", false), ("-->", true), ("->", false)] {
            if let Some((lhs, rhs)) = t.split_once(op) {
                let (to_name, msg) = rhs.split_once(':').unwrap_or((rhs, ""));
                let u = get_p(lhs.trim());
                let v = get_p(to_name.trim());
                messages.push((u, v, msg.trim().to_string(), dashed));
                break;
            }
        }
    }
    MermaidSequence {
        participants,
        messages,
    }
}

fn render_mermaid_sequence_svg(seq: &MermaidSequence, dark: bool) -> Element {
    let col_w = 140.0_f64;
    let pad = 32.0_f64;
    let top_y = 24.0_f64;
    let box_h = 34.0_f64;
    let row_h = 44.0_f64;
    let n = seq.participants.len();
    let m = seq.messages.len();
    let vw = (pad * 2.0 + (n as f64) * col_w).max(280.0);
    let vh = top_y + box_h + 24.0 + (m as f64) * row_h + 28.0;
    let view_box = format!("0 0 {vw:.0} {vh:.0}");
    let box_fill = if dark { "#1e293b" } else { "#e8f2ff" };
    let box_stroke = if dark { "#818cf8" } else { "#60a5fa" };
    let text_col = if dark { "#f8fafc" } else { "#0f172a" };
    let line_col = if dark { "#64748b" } else { "#94a3b8" };
    let msg_col = if dark { "#cbd5e1" } else { "#334155" };

    rsx! {
        div { class: "w-full overflow-x-auto bg-background/60 p-3",
            svg {
                class: "mx-auto max-h-96 select-none",
                style: "min-width: 280px;",
                view_box: "{view_box}",
                for (i, name) in seq.participants.iter().enumerate() {
                    {
                        let cx = pad + (i as f64) * col_w + col_w * 0.5;
                        let bw = ((name.len() as f64) * 7.8 + 24.0).clamp(80.0, col_w - 16.0);
                        rsx! {
                            g {
                                line {
                                    x1: "{cx}",
                                    y1: "{top_y + box_h}",
                                    x2: "{cx}",
                                    y2: "{vh - 16.0}",
                                    stroke: "{line_col}",
                                    stroke_width: "1.2",
                                    stroke_dasharray: "4 4",
                                }
                                rect {
                                    x: "{cx - bw * 0.5}",
                                    y: "{top_y}",
                                    width: "{bw}",
                                    height: "{box_h}",
                                    rx: "6",
                                    fill: "{box_fill}",
                                    stroke: "{box_stroke}",
                                    stroke_width: "1.4",
                                }
                                text {
                                    x: "{cx}",
                                    y: "{top_y + box_h * 0.5 + 4.0}",
                                    text_anchor: "middle",
                                    font_size: "12",
                                    font_weight: "600",
                                    fill: "{text_col}",
                                    "{name}"
                                }
                            }
                        }
                    }
                }
                for (idx, (u, v, msg, dashed)) in seq.messages.iter().enumerate() {
                    {
                        let x1 = pad + (*u as f64) * col_w + col_w * 0.5;
                        let x2 = pad + (*v as f64) * col_w + col_w * 0.5;
                        let y = top_y + box_h + 30.0 + (idx as f64) * row_h;
                        let mx = (x1 + x2) * 0.5;
                        let dir = if x2 >= x1 { 1.0 } else { -1.0 };
                        let arrow = format!("{x2},{y} {},{} {},{}", x2 - 7.0 * dir, y - 4.0, x2 - 7.0 * dir, y + 4.0);
                        let dash = if *dashed { "5 4" } else { "" };
                        rsx! {
                            g {
                                line {
                                    x1: "{x1}",
                                    y1: "{y}",
                                    x2: "{x2}",
                                    y2: "{y}",
                                    stroke: "{msg_col}",
                                    stroke_width: "1.5",
                                    stroke_dasharray: "{dash}",
                                }
                                polygon { points: "{arrow}", fill: "{msg_col}" }
                                if !msg.is_empty() {
                                    text {
                                        x: "{mx}",
                                        y: "{y - 7.0}",
                                        text_anchor: "middle",
                                        font_size: "11",
                                        fill: "{msg_col}",
                                        "{msg}"
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

struct MermaidGantt {
    title: String,
    tasks: Vec<(String, usize)>,
}

fn parse_mermaid_gantt(code: &str) -> MermaidGantt {
    let mut title = String::new();
    let mut tasks = Vec::new();
    for line in code.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with("%%") {
            continue;
        }
        let low = t.to_ascii_lowercase();
        if low.starts_with("gantt") || low.starts_with("dateformat") || low.starts_with("section ") {
            continue;
        }
        if let Some(rest) = t.strip_prefix("title ") {
            title = rest.trim().to_string();
            continue;
        }
        if let Some((name, meta)) = t.split_once(':') {
            let days = meta
                .split(',')
                .filter_map(|p| p.trim().strip_suffix('d'))
                .find_map(|d| d.trim().parse::<usize>().ok())
                .unwrap_or(5);
            tasks.push((name.trim().to_string(), days.clamp(1, 30)));
        }
    }
    MermaidGantt { title, tasks }
}

fn render_mermaid_gantt_svg(g: &MermaidGantt, dark: bool) -> Element {
    let row_h = 34.0_f64;
    let left_w = 160.0_f64;
    let top_y = if g.title.is_empty() { 20.0 } else { 44.0 };
    let total_days: usize = g.tasks.iter().map(|(_, d)| *d).sum::<usize>().max(10);
    let chart_w = 340.0_f64;
    let px_per_day = chart_w / (total_days as f64);
    let vw = left_w + chart_w + 32.0;
    let vh = top_y + (g.tasks.len() as f64) * row_h + 20.0;
    let view_box = format!("0 0 {vw:.0} {vh:.0}");
    let text_col = if dark { "#e2e8f0" } else { "#1e293b" };
    let mut cur_day = 0usize;

    rsx! {
        div { class: "w-full overflow-x-auto bg-background/60 p-3",
            svg {
                class: "mx-auto max-h-80 select-none",
                style: "min-width: 300px;",
                view_box: "{view_box}",
                if !g.title.is_empty() {
                    text {
                        x: "{vw * 0.5}",
                        y: "24",
                        text_anchor: "middle",
                        font_size: "13",
                        font_weight: "600",
                        fill: "{text_col}",
                        "{g.title}"
                    }
                }
                for (i, (name, days)) in g.tasks.iter().enumerate() {
                    {
                        let y = top_y + (i as f64) * row_h;
                        let bx = left_w + (cur_day as f64) * px_per_day;
                        let bw = ((*days as f64) * px_per_day).max(24.0);
                        cur_day += *days;
                        rsx! {
                            g {
                                text {
                                    x: "{left_w - 10.0}",
                                    y: "{y + 18.0}",
                                    text_anchor: "end",
                                    font_size: "11",
                                    fill: "{text_col}",
                                    "{name}"
                                }
                                rect {
                                    x: "{bx}",
                                    y: "{y + 4.0}",
                                    width: "{bw}",
                                    height: "20",
                                    rx: "5",
                                    fill: "#6366f1",
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

struct MermaidMindmap {
    nodes: Vec<(usize, String)>, // (indent_level, label)
}

fn parse_mermaid_mindmap(code: &str) -> MermaidMindmap {
    let mut nodes = Vec::new();
    for line in code.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("%%") || trimmed.eq_ignore_ascii_case("mindmap") {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        let (_, label, _) = parse_mermaid_node_token(trimmed);
        nodes.push((indent / 2, label));
    }
    MermaidMindmap { nodes }
}

fn render_mermaid_mindmap_svg(m: &MermaidMindmap, dark: bool) -> Element {
    let row_h = 34.0_f64;
    let indent_w = 34.0_f64;
    let vw = 460.0_f64;
    let vh = (24.0 + (m.nodes.len() as f64) * row_h + 16.0).max(100.0);
    let view_box = format!("0 0 {vw:.0} {vh:.0}");
    let fill = if dark { "#1e293b" } else { "#e8f2ff" };
    let stroke = if dark { "#818cf8" } else { "#60a5fa" };
    let text_col = if dark { "#f8fafc" } else { "#0f172a" };

    rsx! {
        div { class: "w-full overflow-x-auto bg-background/60 p-3",
            svg {
                class: "mx-auto max-h-80 select-none",
                style: "min-width: 280px;",
                view_box: "{view_box}",
                for (i, (lvl, lbl)) in m.nodes.iter().enumerate() {
                    {
                        let x = 20.0 + (*lvl as f64) * indent_w;
                        let y = 18.0 + (i as f64) * row_h;
                        let bw = ((lbl.chars().count() as f64) * 7.6 + 24.0).clamp(80.0, 240.0);
                        rsx! {
                            g {
                                rect {
                                    x: "{x}",
                                    y: "{y}",
                                    width: "{bw}",
                                    height: "26",
                                    rx: "13",
                                    fill: "{fill}",
                                    stroke: "{stroke}",
                                    stroke_width: "1.4",
                                }
                                text {
                                    x: "{x + bw * 0.5}",
                                    y: "{y + 17.0}",
                                    text_anchor: "middle",
                                    font_size: "11",
                                    fill: "{text_col}",
                                    "{lbl}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn parse_mermaid_class_as_flow(code: &str) -> MermaidGraph {
    let mut normalized = String::from("flowchart TD\n");
    for line in code.lines() {
        let t = line.trim();
        if t.to_ascii_lowercase().starts_with("classdiagram") || t.is_empty() || t.starts_with("%%") {
            continue;
        }
        if let Some((a, b)) = t.split_once("<|--") {
            let b_clean = b.split(':').next().unwrap_or(b).trim();
            normalized.push_str(&format!("{} --> {}\n", a.trim(), b_clean));
        } else if let Some((a, b)) = t.split_once("--|>") {
            let b_clean = b.split(':').next().unwrap_or(b).trim();
            normalized.push_str(&format!("{} --> {}\n", a.trim(), b_clean));
        } else if let Some((a, b)) = t.split_once("-->") {
            let b_clean = b.split(':').next().unwrap_or(b).trim();
            normalized.push_str(&format!("{} --> {}\n", a.trim(), b_clean));
        }
    }
    parse_mermaid_flowchart(&normalized)
}

fn parse_mermaid_er_as_flow(code: &str) -> MermaidGraph {
    let mut normalized = String::from("flowchart LR\n");
    for line in code.lines() {
        let t = line.trim();
        if t.to_ascii_lowercase().starts_with("erdiagram") || t.is_empty() || t.starts_with("%%") {
            continue;
        }
        for op in ["||--o{", "}o--||", "||--|{", "}|--||", "||--||", "--"] {
            if let Some((a, rhs)) = t.split_once(op) {
                let (b, lbl) = rhs.split_once(':').unwrap_or((rhs, ""));
                let lbl = lbl.trim().trim_matches('"');
                if lbl.is_empty() {
                    normalized.push_str(&format!("{} --> {}\n", a.trim(), b.trim()));
                } else {
                    normalized.push_str(&format!("{} -->|{}| {}\n", a.trim(), lbl, b.trim()));
                }
                break;
            }
        }
    }
    parse_mermaid_flowchart(&normalized)
}

struct MermaidPie {
    title: String,
    slices: Vec<(String, f64)>,
}

fn parse_mermaid_pie(code: &str) -> MermaidPie {
    let mut title = String::new();
    let mut slices = Vec::new();
    for line in code.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with("%%") {
            continue;
        }
        let low = t.to_ascii_lowercase();
        if low.starts_with("pie") {
            if let Some(idx) = low.find("title ") {
                title = t[idx + 6..].trim().to_string();
            }
            continue;
        }
        if low.starts_with("title ") {
            title = t[6..].trim().to_string();
            continue;
        }
        if low == "showdata" {
            continue;
        }
        if let Some((lbl_part, val_part)) = t.split_once(':') {
            let lbl = lbl_part.trim().trim_matches('"').trim_matches('\'').trim();
            if let Ok(val) = val_part.trim().parse::<f64>() {
                if val > 0.0 && !lbl.is_empty() {
                    slices.push((lbl.to_string(), val));
                }
            }
        }
    }
    MermaidPie { title, slices }
}

fn render_mermaid_pie_svg(pie: &MermaidPie, dark: bool) -> Element {
    let palette = [
        "#6366f1", "#10b981", "#f59e0b", "#ec4899", "#06b6d4", "#8b5cf6", "#ef4444", "#84cc16",
    ];
    let total: f64 = pie.slices.iter().map(|(_, v)| *v).sum();
    if total <= 0.0 {
        return rsx! {};
    }

    let cx = 140.0_f64;
    let cy = if pie.title.is_empty() { 130.0 } else { 148.0 };
    let r = 95.0_f64;
    let mut angle = -std::f64::consts::FRAC_PI_2;
    let mut paths: Vec<(String, &'static str, String, f64, f64, f64)> = Vec::new();

    for (i, (label, val)) in pie.slices.iter().enumerate() {
        let frac = *val / total;
        let sweep = frac * std::f64::consts::TAU;
        let end_angle = angle + sweep;
        let col = palette[i % palette.len()];
        let pct = frac * 100.0;

        let d = if pie.slices.len() == 1 {
            format!(
                "M {cx} {} A {r} {r} 0 1 1 {cx} {} A {r} {r} 0 1 1 {cx} {} Z",
                cy - r,
                cy + r,
                cy - r
            )
        } else {
            let x1 = cx + r * angle.cos();
            let y1 = cy + r * angle.sin();
            let x2 = cx + r * end_angle.cos();
            let y2 = cy + r * end_angle.sin();
            let large_arc = if sweep > std::f64::consts::PI { 1 } else { 0 };
            format!("M {cx:.2} {cy:.2} L {x1:.2} {y1:.2} A {r} {r} 0 {large_arc} 1 {x2:.2} {y2:.2} Z")
        };
        let mid_angle = angle + sweep * 0.5;
        let lx = cx + (r * 0.62) * mid_angle.cos();
        let ly = cy + (r * 0.62) * mid_angle.sin();
        paths.push((d, col, format!("{label}: {val} ({pct:.1}%)"), pct, lx, ly));
        angle = end_angle;
    }

    let legend_x = 270.0_f64;
    let legend_y0 = if pie.title.is_empty() { 45.0 } else { 62.0 };
    let vw = 520.0_f64;
    let vh = (cy + r + 30.0).max(legend_y0 + (pie.slices.len() as f64) * 26.0 + 20.0);
    let view_box = format!("0 0 {vw:.0} {vh:.0}");
    let text_col = if dark { "#f8fafc" } else { "#0f172a" };
    let sub_col = if dark { "#94a3b8" } else { "#475569" };
    let stroke_col = if dark { "#0f172a" } else { "#ffffff" };

    rsx! {
        div { class: "w-full overflow-x-auto bg-background/60 p-3",
            svg {
                class: "mx-auto max-h-80 select-none",
                style: "min-width: 300px;",
                view_box: "{view_box}",
                if !pie.title.is_empty() {
                    text {
                        x: "{vw * 0.5}",
                        y: "24",
                        text_anchor: "middle",
                        font_size: "14",
                        font_weight: "600",
                        fill: "{text_col}",
                        "{pie.title}"
                    }
                }
                for (d, col, _, pct, lx, ly) in &paths {
                    g {
                        path {
                            d: "{d}",
                            fill: "{col}",
                            stroke: "{stroke_col}",
                            stroke_width: "2",
                        }
                        if *pct >= 7.0 {
                            text {
                                x: "{lx}",
                                y: "{ly + 4.0}",
                                text_anchor: "middle",
                                font_size: "11",
                                font_weight: "600",
                                fill: "#ffffff",
                                "{pct:.0}%"
                            }
                        }
                    }
                }
                for (i, (_, col, legend_lbl, _, _, _)) in paths.iter().enumerate() {
                    {
                        let y = legend_y0 + (i as f64) * 26.0;
                        rsx! {
                            g {
                                rect {
                                    x: "{legend_x}",
                                    y: "{y}",
                                    width: "14",
                                    height: "14",
                                    rx: "3",
                                    fill: "{col}",
                                }
                                text {
                                    x: "{legend_x + 22.0}",
                                    y: "{y + 11.0}",
                                    font_size: "12",
                                    fill: "{sub_col}",
                                    "{legend_lbl}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

struct GitCommit {
    branch: usize,
    parent: Option<usize>,
    merge_parent: Option<usize>,
    id: String,
    tag: String,
    highlight: bool,
}

struct MermaidGitGraph {
    branches: Vec<String>,
    commits: Vec<GitCommit>,
}

fn extract_quoted_attr(line: &str, key: &str) -> Option<String> {
    let idx = line.find(key)?;
    let rest = line[idx + key.len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    if let Some(after_q) = rest.strip_prefix('"') {
        after_q.split('"').next().map(|s| s.to_string())
    } else if let Some(after_q) = rest.strip_prefix('\'') {
        after_q.split('\'').next().map(|s| s.to_string())
    } else {
        rest.split_whitespace().next().map(|s| s.to_string())
    }
}

fn parse_mermaid_gitgraph(code: &str) -> MermaidGitGraph {
    let mut branches = vec!["main".to_string()];
    let mut branch_heads: Vec<Option<usize>> = vec![None];
    let mut current_branch = 0usize;
    let mut commits: Vec<GitCommit> = Vec::new();
    let mut auto_id = 1usize;

    for line in code.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with("%%") {
            continue;
        }
        let low = t.to_ascii_lowercase();
        if low.starts_with("gitgraph") {
            continue;
        }
        if let Some(rest) = t.strip_prefix("branch ").or_else(|| t.strip_prefix("Branch ")) {
            let name = rest.split_whitespace().next().unwrap_or("").trim();
            if !name.is_empty() && !branches.iter().any(|b| b == name) {
                branches.push(name.to_string());
                branch_heads.push(branch_heads[current_branch]);
                current_branch = branches.len() - 1;
            }
            continue;
        }
        if let Some(rest) = t
            .strip_prefix("checkout ")
            .or_else(|| t.strip_prefix("switch "))
        {
            let name = rest.split_whitespace().next().unwrap_or("").trim();
            if let Some(idx) = branches.iter().position(|b| b == name) {
                current_branch = idx;
            }
            continue;
        }
        if let Some(rest) = t.strip_prefix("merge ") {
            let name = rest.split_whitespace().next().unwrap_or("").trim();
            if let Some(src_branch) = branches.iter().position(|b| b == name) {
                let c_idx = commits.len();
                let id = extract_quoted_attr(t, "id").unwrap_or_else(|| {
                    let s = format!("c{auto_id}");
                    auto_id += 1;
                    s
                });
                let tag = extract_quoted_attr(t, "tag").unwrap_or_default();
                commits.push(GitCommit {
                    branch: current_branch,
                    parent: branch_heads[current_branch],
                    merge_parent: branch_heads[src_branch],
                    id,
                    tag,
                    highlight: low.contains("highlight"),
                });
                branch_heads[current_branch] = Some(c_idx);
            }
            continue;
        }
        if low.starts_with("commit") || low.starts_with("cherry-pick") {
            let c_idx = commits.len();
            let id = extract_quoted_attr(t, "id").unwrap_or_else(|| {
                let s = format!("c{auto_id}");
                auto_id += 1;
                s
            });
            let tag = extract_quoted_attr(t, "tag").unwrap_or_default();
            commits.push(GitCommit {
                branch: current_branch,
                parent: branch_heads[current_branch],
                merge_parent: None,
                id,
                tag,
                highlight: low.contains("highlight"),
            });
            branch_heads[current_branch] = Some(c_idx);
        }
    }

    MermaidGitGraph { branches, commits }
}

fn render_mermaid_gitgraph_svg(git: &MermaidGitGraph, dark: bool) -> Element {
    let branch_colors = [
        "#6366f1", "#10b981", "#f59e0b", "#ec4899", "#06b6d4", "#8b5cf6",
    ];
    let left_pad = 120.0_f64;
    let top_pad = 44.0_f64;
    let step_x = 68.0_f64;
    let lane_h = 54.0_f64;

    let coords: Vec<(f64, f64)> = git
        .commits
        .iter()
        .enumerate()
        .map(|(i, c)| (left_pad + (i as f64) * step_x, top_pad + (c.branch as f64) * lane_h))
        .collect();

    let vw = (left_pad + (git.commits.len() as f64) * step_x + 48.0).max(320.0);
    let vh = (top_pad + (git.branches.len() as f64) * lane_h + 28.0).max(130.0);
    let view_box = format!("0 0 {vw:.0} {vh:.0}");
    let label_col = if dark { "#cbd5e1" } else { "#334155" };
    let lane_col = if dark { "rgba(148,163,184,0.16)" } else { "rgba(100,116,139,0.18)" };
    let dot_stroke = if dark { "#0f172a" } else { "#ffffff" };

    rsx! {
        div { class: "w-full overflow-x-auto bg-background/60 p-3",
            svg {
                class: "mx-auto max-h-80 select-none",
                style: "min-width: 300px;",
                view_box: "{view_box}",
                // Branch swimlanes and labels
                for (b_idx, b_name) in git.branches.iter().enumerate() {
                    {
                        let y = top_pad + (b_idx as f64) * lane_h;
                        let col = branch_colors[b_idx % branch_colors.len()];
                        rsx! {
                            g {
                                line {
                                    x1: "{left_pad - 12.0}",
                                    y1: "{y}",
                                    x2: "{vw - 20.0}",
                                    y2: "{y}",
                                    stroke: "{lane_col}",
                                    stroke_width: "1",
                                    stroke_dasharray: "4 4",
                                }
                                rect {
                                    x: "12",
                                    y: "{y - 11.0}",
                                    width: "88",
                                    height: "22",
                                    rx: "6",
                                    fill: "{col}",
                                }
                                text {
                                    x: "56",
                                    y: "{y + 4.0}",
                                    text_anchor: "middle",
                                    font_size: "11",
                                    font_weight: "600",
                                    fill: "#ffffff",
                                    "{b_name}"
                                }
                            }
                        }
                    }
                }
                // Parent & merge edges
                for (i, c) in git.commits.iter().enumerate() {
                    {
                        let (x2, y2) = coords[i];
                        let col = branch_colors[c.branch % branch_colors.len()];
                        rsx! {
                            if let Some(p) = c.parent {
                                {
                                    let (x1, y1) = coords[p];
                                    let d = if (y1 - y2).abs() < 1.0 {
                                        format!("M {x1:.1} {y1:.1} L {x2:.1} {y2:.1}")
                                    } else {
                                        let mx = (x1 + x2) * 0.5;
                                        format!("M {x1:.1} {y1:.1} C {mx:.1} {y1:.1}, {mx:.1} {y2:.1}, {x2:.1} {y2:.1}")
                                    };
                                    rsx! {
                                        path {
                                            d: "{d}",
                                            fill: "none",
                                            stroke: "{col}",
                                            stroke_width: "2.5",
                                        }
                                    }
                                }
                            }
                            if let Some(mp) = c.merge_parent {
                                {
                                    let (x1, y1) = coords[mp];
                                    let mcol = branch_colors[git.commits[mp].branch % branch_colors.len()];
                                    let mx = (x1 + x2) * 0.5;
                                    let d = format!("M {x1:.1} {y1:.1} C {mx:.1} {y1:.1}, {mx:.1} {y2:.1}, {x2:.1} {y2:.1}");
                                    rsx! {
                                        path {
                                            d: "{d}",
                                            fill: "none",
                                            stroke: "{mcol}",
                                            stroke_width: "2",
                                            stroke_dasharray: "4 3",
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                // Commit dots, IDs & tags
                for (i, c) in git.commits.iter().enumerate() {
                    {
                        let (x, y) = coords[i];
                        let col = branch_colors[c.branch % branch_colors.len()];
                        let r = if c.highlight { "9" } else { "7" };
                        rsx! {
                            g {
                                circle {
                                    cx: "{x}",
                                    cy: "{y}",
                                    r: "{r}",
                                    fill: "{col}",
                                    stroke: "{dot_stroke}",
                                    stroke_width: "2",
                                }
                                text {
                                    x: "{x}",
                                    y: "{y + 21.0}",
                                    text_anchor: "middle",
                                    font_size: "10",
                                    font_family: "monospace",
                                    fill: "{label_col}",
                                    "{c.id}"
                                }
                                if !c.tag.is_empty() {
                                    rect {
                                        x: "{x - (c.tag.len() as f64 * 3.5 + 6.0)}",
                                        y: "{y - 28.0}",
                                        width: "{c.tag.len() as f64 * 7.0 + 12.0}",
                                        height: "16",
                                        rx: "4",
                                        fill: "{col}",
                                    }
                                    text {
                                        x: "{x}",
                                        y: "{y - 17.0}",
                                        text_anchor: "middle",
                                        font_size: "10",
                                        font_weight: "600",
                                        fill: "#ffffff",
                                        "{c.tag}"
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MermaidShape {
    Rect,
    Rounded,
    Diamond,
    Circle,
    Cylinder,
}

struct MermaidNode {
    id: String,
    label: String,
    shape: MermaidShape,
}

struct MermaidEdge {
    from: usize,
    to: usize,
    label: String,
    dashed: bool,
    thick: bool,
    has_arrow: bool,
}

struct MermaidGraph {
    nodes: Vec<MermaidNode>,
    edges: Vec<MermaidEdge>,
    horizontal: bool,
}

fn parse_mermaid_node_token(raw: &str) -> (String, String, MermaidShape) {
    let trimmed = raw.trim().trim_end_matches(';').trim();
    if let Some((a, b)) = trimmed.split_once("[(") {
        let lbl = b.trim_end_matches(")]").trim_matches('"').trim();
        return (a.trim().to_string(), lbl.to_string(), MermaidShape::Cylinder);
    }
    if let Some((a, b)) = trimmed.split_once("((") {
        let lbl = b.trim_end_matches("))").trim_matches('"').trim();
        return (a.trim().to_string(), lbl.to_string(), MermaidShape::Circle);
    }
    if let Some((a, b)) = trimmed.split_once("([") {
        let lbl = b.trim_end_matches("])").trim_matches('"').trim();
        return (a.trim().to_string(), lbl.to_string(), MermaidShape::Rounded);
    }
    if let Some((a, b)) = trimmed.split_once('[') {
        let lbl = b.trim_end_matches(']').trim_matches('"').trim();
        return (a.trim().to_string(), lbl.to_string(), MermaidShape::Rect);
    }
    if let Some((a, b)) = trimmed.split_once('(') {
        let lbl = b.trim_end_matches(')').trim_matches('"').trim();
        return (a.trim().to_string(), lbl.to_string(), MermaidShape::Rounded);
    }
    if let Some((a, b)) = trimmed.split_once('{') {
        let lbl = b.trim_end_matches('}').trim_matches('"').trim();
        return (a.trim().to_string(), lbl.to_string(), MermaidShape::Diamond);
    }
    (trimmed.to_string(), trimmed.to_string(), MermaidShape::Rect)
}

fn find_next_mermaid_op(s: &str) -> Option<(usize, usize, bool, bool, bool)> {
    // Returns (byte_start, byte_len, dashed, thick, has_arrow)
    let ops = [
        ("-.->", true, false, true),
        ("-.-", true, false, false),
        ("==>", false, true, true),
        ("===", false, true, false),
        ("-->", false, false, true),
        ("---", false, false, false),
    ];
    let mut best: Option<(usize, usize, bool, bool, bool)> = None;
    for (pat, dashed, thick, arrow) in ops {
        if let Some(pos) = s.find(pat) {
            if best.is_none_or(|(bpos, _, _, _, _)| pos < bpos) {
                best = Some((pos, pat.len(), dashed, thick, arrow));
            }
        }
    }
    best
}

fn parse_mermaid_flowchart(code: &str) -> MermaidGraph {
    let mut nodes: Vec<MermaidNode> = Vec::new();
    let mut edges: Vec<MermaidEdge> = Vec::new();
    let mut horizontal = false;

    let mut get_or_insert = |raw: &str| -> usize {
        let (id, label, shape) = parse_mermaid_node_token(raw);
        if let Some(pos) = nodes.iter().position(|n| n.id == id) {
            if !label.is_empty() && nodes[pos].label == nodes[pos].id && label != id {
                nodes[pos].label = label;
                nodes[pos].shape = shape;
            }
            pos
        } else {
            nodes.push(MermaidNode { id, label, shape });
            nodes.len() - 1
        }
    };

    for line in code.lines() {
        let t = line.trim();
        if t.is_empty()
            || t.starts_with("%%")
            || t.starts_with("subgraph ")
            || t == "end"
            || t.starts_with("style ")
            || t.starts_with("classDef ")
            || t.starts_with("class ")
        {
            continue;
        }
        let low = t.to_ascii_lowercase();
        if low.starts_with("graph ") || low.starts_with("flowchart ") {
            if low.contains(" lr") || low.contains(" rl") {
                horizontal = true;
            }
            continue;
        }

        // Parse chained edges on a single line (e.g. `A --> B -->|ok| C`)
        let mut rest = t;
        let mut prev_node: Option<usize> = None;
        let mut matched_op = false;
        while let Some((pos, op_len, dashed, thick, has_arrow)) = find_next_mermaid_op(rest) {
            matched_op = true;
            let lhs = rest[..pos].trim();
            let u = if !lhs.is_empty() {
                get_or_insert(lhs)
            } else if let Some(p) = prev_node {
                p
            } else {
                break;
            };
            let after_op = rest[pos + op_len..].trim_start();
            let (lbl, rhs_start) = if let Some(after_bar) = after_op.strip_prefix('|') {
                if let Some((l, rem)) = after_bar.split_once('|') {
                    (l.trim().to_string(), rem.trim_start())
                } else {
                    (String::new(), after_op)
                }
            } else {
                (String::new(), after_op)
            };

            // Determine where the target node ends (either at next operator or end of line)
            let next_op = find_next_mermaid_op(rhs_start);
            let target_slice = match next_op {
                Some((npos, _, _, _, _)) => rhs_start[..npos].trim(),
                None => rhs_start.trim(),
            };
            if target_slice.is_empty() {
                break;
            }
            let v = get_or_insert(target_slice);
            edges.push(MermaidEdge {
                from: u,
                to: v,
                label: lbl,
                dashed,
                thick,
                has_arrow,
            });
            prev_node = Some(v);
            match next_op {
                Some((npos, _, _, _, _)) => rest = &rhs_start[npos..],
                None => break,
            }
        }

        // Standalone node declaration without an edge (e.g. `A[Standalone Node]`)
        if !matched_op && (t.contains('[') || t.contains('(') || t.contains('{')) {
            let _ = get_or_insert(t);
        }
    }

    MermaidGraph {
        nodes,
        edges,
        horizontal,
    }
}

fn render_mermaid_svg(g: &MermaidGraph, dark: bool) -> Element {
    let n = g.nodes.len();
    let box_h = 44.0_f64;
    let layer_gap = 64.0_f64;
    let sibling_gap = 32.0_f64;
    let pad = 48.0_f64;

    let widths: Vec<f64> = g
        .nodes
        .iter()
        .map(|node| {
            let base = (node.label.chars().count() as f64) * 7.8 + 36.0;
            if node.shape == MermaidShape::Diamond {
                base.clamp(124.0, 220.0)
            } else {
                base.clamp(112.0, 240.0)
            }
        })
        .collect();

    // 1. Classify back-edges via DFS so cycles (e.g. K -> D, L -> E) never corrupt layer ranks.
    let mut adj: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    for (e_idx, e) in g.edges.iter().enumerate() {
        adj[e.from].push((e.to, e_idx));
    }
    let mut state_dfs = vec![0u8; n]; // 0=unvisited, 1=on_stack, 2=done
    let mut is_back_edge = vec![false; g.edges.len()];
    fn dfs_cycle(
        u: usize,
        adj: &[Vec<(usize, usize)>],
        state: &mut [u8],
        is_back: &mut [bool],
    ) {
        state[u] = 1;
        for &(v, e_idx) in &adj[u] {
            if u == v || state[v] == 1 {
                is_back[e_idx] = true;
            } else if state[v] == 0 {
                dfs_cycle(v, adj, state, is_back);
            }
        }
        state[u] = 2;
    }
    for i in 0..n {
        if state_dfs[i] == 0 {
            dfs_cycle(i, &adj, &mut state_dfs, &mut is_back_edge);
        }
    }

    // 2. Assign topological layers (longest path in DAG of non-back edges).
    let mut layer = vec![0usize; n];
    let mut dag_in_deg = vec![0usize; n];
    for (e_idx, e) in g.edges.iter().enumerate() {
        if !is_back_edge[e_idx] {
            dag_in_deg[e.to] += 1;
        }
    }
    let mut queue: std::collections::VecDeque<usize> =
        (0..n).filter(|&i| dag_in_deg[i] == 0).collect();
    let mut topo_order = Vec::with_capacity(n);
    while let Some(u) = queue.pop_front() {
        topo_order.push(u);
        for &(v, e_idx) in &adj[u] {
            if is_back_edge[e_idx] {
                continue;
            }
            if layer[v] < layer[u] + 1 {
                layer[v] = layer[u] + 1;
            }
            dag_in_deg[v] = dag_in_deg[v].saturating_sub(1);
            if dag_in_deg[v] == 0 {
                queue.push_back(v);
            }
        }
    }

    let max_layer = layer.iter().copied().max().unwrap_or(0);
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); max_layer + 1];
    for (idx, &l) in layer.iter().enumerate() {
        layers[l].push(idx);
    }

    let mut positions: Vec<(f64, f64)> = vec![(0.0, 0.0); n];
    let (mut vw, mut vh) = if g.horizontal {
        let mut layer_x = vec![pad; max_layer + 1];
        for l in 1..=max_layer {
            let prev_max_w = layers[l - 1]
                .iter()
                .map(|&i| widths[i])
                .fold(112.0_f64, f64::max);
            layer_x[l] = layer_x[l - 1] + prev_max_w + layer_gap;
        }
        let max_col_h = layers
            .iter()
            .map(|col| (col.len() as f64) * box_h + (col.len().saturating_sub(1) as f64) * sibling_gap)
            .fold(box_h, f64::max);
        for (l, col) in layers.iter().enumerate() {
            let col_h = (col.len() as f64) * box_h + (col.len().saturating_sub(1) as f64) * sibling_gap;
            let start_y = pad + (max_col_h - col_h) * 0.5;
            for (row_idx, &node_idx) in col.iter().enumerate() {
                positions[node_idx] = (layer_x[l], start_y + (row_idx as f64) * (box_h + sibling_gap));
            }
        }
        let last_w = layers
            .last()
            .map(|col| col.iter().map(|&i| widths[i]).fold(112.0_f64, f64::max))
            .unwrap_or(120.0);
        (layer_x[max_layer] + last_w + pad, max_col_h + pad * 2.0)
    } else {
        let max_row_w = layers
            .iter()
            .map(|row| {
                let sum_w: f64 = row.iter().map(|&i| widths[i]).sum();
                sum_w + (row.len().saturating_sub(1) as f64) * sibling_gap
            })
            .fold(120.0_f64, f64::max);
        for (l, row) in layers.iter().enumerate() {
            let row_w: f64 = row.iter().map(|&i| widths[i]).sum::<f64>()
                + (row.len().saturating_sub(1) as f64) * sibling_gap;
            let mut cur_x = pad + (max_row_w - row_w) * 0.5;
            let cur_y = pad + (l as f64) * (box_h + layer_gap);
            for &node_idx in row {
                positions[node_idx] = (cur_x, cur_y);
                cur_x += widths[node_idx] + sibling_gap;
            }
        }
        (
            max_row_w + pad * 2.0,
            (max_layer as f64 + 1.0) * box_h + (max_layer as f64) * layer_gap + pad * 2.0,
        )
    };

    let back_count = is_back_edge.iter().filter(|&&b| b).count();
    if back_count > 0 {
        if g.horizontal {
            vh += (back_count as f64) * 24.0;
        } else {
            vw += (back_count as f64) * 26.0;
        }
    }

    let view_box = format!("0 0 {:.0} {:.0}", vw.max(220.0), vh.max(140.0));
    let node_fill = if dark { "#1e293b" } else { "#e8f2ff" };
    let node_stroke = if dark { "#818cf8" } else { "#93c5fd" };
    let node_text = if dark { "#f8fafc" } else { "#0f4c81" };
    let edge_col = if dark { "#94a3b8" } else { "#64748b" };
    let label_bg = if dark { "#0f172a" } else { "#ffffff" };

    let mut back_lane = 0usize;

    rsx! {
        div { class: "w-full overflow-x-auto bg-background/60 p-3",
            svg {
                class: "mx-auto max-h-[560px] select-none",
                style: "min-width: 280px;",
                view_box: "{view_box}",
                for (e_idx, e) in g.edges.iter().enumerate() {
                    {
                        let (x1, y1) = positions[e.from];
                        let (x2, y2) = positions[e.to];
                        let w1 = widths[e.from];
                        let w2 = widths[e.to];
                        let is_back = is_back_edge[e_idx];
                        let (d, mx, my, arrow_pts) = if is_back {
                            back_lane += 1;
                            let lane_offset = 24.0 + (back_lane as f64) * 22.0;
                            if g.horizontal {
                                let sx = x1 + w1 * 0.5;
                                let sy = y1 + box_h;
                                let ex = x2 + w2 * 0.5;
                                let ey = y2 + box_h;
                                let rail_y = vh - pad * 0.5 - (back_lane as f64) * 18.0;
                                let d = format!("M {sx:.1} {sy:.1} L {sx:.1} {rail_y:.1} L {ex:.1} {rail_y:.1} L {ex:.1} {ey:.1}");
                                let pts = format!("{ex},{ey} {},{} {},{}", ex - 4.0, ey + 7.0, ex + 4.0, ey + 7.0);
                                (d, (sx + ex) * 0.5, rail_y, pts)
                            } else {
                                let sx = x1 + w1;
                                let sy = y1 + box_h * 0.5;
                                let ex = x2 + w2;
                                let ey = y2 + box_h * 0.5;
                                let rail_x = (vw - pad * 0.4) - ((back_count - back_lane) as f64) * 22.0;
                                let d = format!("M {sx:.1} {sy:.1} L {rail_x:.1} {sy:.1} L {rail_x:.1} {ey:.1} L {ex:.1} {ey:.1}");
                                let pts = format!("{ex},{ey} {},{} {},{}", ex + 7.0, ey - 4.0, ex + 7.0, ey + 4.0);
                                let _ = lane_offset;
                                (d, rail_x, (sy + ey) * 0.5, pts)
                            }
                        } else if g.horizontal {
                            let sx = x1 + w1;
                            let sy = y1 + box_h * 0.5;
                            let ex = x2;
                            let ey = y2 + box_h * 0.5;
                            let dx = ((ex - sx).abs() * 0.5).max(24.0);
                            let d = format!("M {sx:.1} {sy:.1} C {:.1} {sy:.1}, {:.1} {ey:.1}, {ex:.1} {ey:.1}", sx + dx, ex - dx);
                            let pts = format!("{ex},{ey} {},{} {},{}", ex - 7.0, ey - 4.0, ex - 7.0, ey + 4.0);
                            (d, (sx + ex) * 0.5, (sy + ey) * 0.5, pts)
                        } else {
                            let sx = x1 + w1 * 0.5;
                            let sy = y1 + box_h;
                            let ex = x2 + w2 * 0.5;
                            let ey = y2;
                            let mid_y = (sy + ey) * 0.5;
                            let d = if (sx - ex).abs() < 2.0 {
                                format!("M {sx:.1} {sy:.1} L {ex:.1} {ey:.1}")
                            } else {
                                format!("M {sx:.1} {sy:.1} L {sx:.1} {mid_y:.1} L {ex:.1} {mid_y:.1} L {ex:.1} {ey:.1}")
                            };
                            let pts = format!("{ex},{ey} {},{} {},{}", ex - 4.0, ey - 7.0, ex + 4.0, ey - 7.0);
                            (d, (sx + ex) * 0.5, mid_y, pts)
                        };
                        let sw = if e.thick { "2.4" } else { "1.4" };
                        let dash = if e.dashed { "5 4" } else { "" };
                        rsx! {
                            g {
                                path {
                                    d: "{d}",
                                    fill: "none",
                                    stroke: "{edge_col}",
                                    stroke_width: "{sw}",
                                    stroke_dasharray: "{dash}",
                                    stroke_linejoin: "round",
                                }
                                if e.has_arrow {
                                    polygon {
                                        points: "{arrow_pts}",
                                        fill: "{edge_col}",
                                    }
                                }
                                if !e.label.is_empty() {
                                    rect {
                                        x: "{mx - (e.label.len() as f64 * 3.8 + 8.0)}",
                                        y: "{my - 10.0}",
                                        width: "{e.label.len() as f64 * 7.6 + 16.0}",
                                        height: "20",
                                        rx: "10",
                                        fill: "{label_bg}",
                                        stroke: "{node_stroke}",
                                        stroke_width: "1",
                                    }
                                    text {
                                        x: "{mx}",
                                        y: "{my + 3.5}",
                                        text_anchor: "middle",
                                        font_size: "11",
                                        fill: "{node_text}",
                                        "{e.label}"
                                    }
                                }
                            }
                        }
                    }
                }
                for (i, node) in g.nodes.iter().enumerate() {
                    {
                        let (x, y) = positions[i];
                        let bw = widths[i];
                        let cx = x + bw * 0.5;
                        let cy = y + box_h * 0.5;
                        rsx! {
                            g {
                                match node.shape {
                                    MermaidShape::Diamond => {
                                        let pts = format!("{cx},{y} {},{cy} {cx},{} {x},{cy}", x + bw, y + box_h);
                                        rsx! {
                                            polygon {
                                                points: "{pts}",
                                                fill: "{node_fill}",
                                                stroke: "{node_stroke}",
                                                stroke_width: "1.5",
                                            }
                                        }
                                    }
                                    MermaidShape::Circle => rsx! {
                                        ellipse {
                                            cx: "{cx}",
                                            cy: "{cy}",
                                            rx: "{bw * 0.5}",
                                            ry: "{box_h * 0.5}",
                                            fill: "{node_fill}",
                                            stroke: "{node_stroke}",
                                            stroke_width: "1.5",
                                        }
                                    },
                                    MermaidShape::Cylinder => rsx! {
                                        g {
                                            rect {
                                                x: "{x}",
                                                y: "{y + 6.0}",
                                                width: "{bw}",
                                                height: "{box_h - 12.0}",
                                                fill: "{node_fill}",
                                                stroke: "{node_stroke}",
                                                stroke_width: "1.5",
                                            }
                                            ellipse {
                                                cx: "{cx}",
                                                cy: "{y + box_h - 6.0}",
                                                rx: "{bw * 0.5}",
                                                ry: "6",
                                                fill: "{node_fill}",
                                                stroke: "{node_stroke}",
                                                stroke_width: "1.5",
                                            }
                                            ellipse {
                                                cx: "{cx}",
                                                cy: "{y + 6.0}",
                                                rx: "{bw * 0.5}",
                                                ry: "6",
                                                fill: "{node_fill}",
                                                stroke: "{node_stroke}",
                                                stroke_width: "1.5",
                                            }
                                        }
                                    },
                                    MermaidShape::Rounded | MermaidShape::Rect => {
                                        let rx = if node.shape == MermaidShape::Rounded { "20" } else { "8" };
                                        rsx! {
                                            rect {
                                                x: "{x}",
                                                y: "{y}",
                                                width: "{bw}",
                                                height: "{box_h}",
                                                rx: "{rx}",
                                                ry: "{rx}",
                                                fill: "{node_fill}",
                                                stroke: "{node_stroke}",
                                                stroke_width: "1.5",
                                            }
                                        }
                                    }
                                }
                                text {
                                    x: "{cx}",
                                    y: "{cy + 4.0}",
                                    text_anchor: "middle",
                                    font_size: "12",
                                    font_weight: "500",
                                    fill: "{node_text}",
                                    "{node.label}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Reusable Canvas SVG preview using the app's native `render_canvas_embed_node` + Bezier edge renderer.
#[component]
pub fn CanvasPreviewSurface(
    doc: CanvasDocument,
    dark: bool,
    #[props(default = false)] interactive: bool,
    #[props(default = "h-full".to_string())] height_class: String,
) -> Element {
    let mut pan_x = use_signal(|| 0.0_f64);
    let mut pan_y = use_signal(|| 0.0_f64);
    let mut zoom = use_signal(|| 1.0_f64);
    let mut panning = use_signal(|| false);
    let mut pan_start = use_signal(|| (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64));

    let mut nodes: Vec<&CanvasNode> = doc.nodes.iter().collect();
    nodes.sort_by_key(|n| match n.kind {
        CanvasNodeKind::Section { .. } => 0u8,
        CanvasNodeKind::Frame { .. } => 1u8,
        _ => 2u8,
    });

    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for n in &nodes {
        let b = n.bounds();
        min_x = min_x.min(b.x);
        min_y = min_y.min(b.y);
        max_x = max_x.max(b.x + b.w);
        max_y = max_y.max(b.y + b.h);
    }
    if !min_x.is_finite() {
        min_x = 0.0;
        min_y = 0.0;
        max_x = 640.0;
        max_y = 360.0;
    }
    let pad = 28.0;
    let vx = min_x - pad;
    let vy = min_y - pad;
    let vw = (max_x - min_x + pad * 2.0).max(160.0);
    let vh = (max_y - min_y + pad * 2.0).max(120.0);
    let view_box = format!("{vx:.1} {vy:.1} {vw:.1} {vh:.1}");

    let cur_px = (pan_x)();
    let cur_py = (pan_y)();
    let cur_zoom = (zoom)();
    let grid_bg = if dark {
        "radial-gradient(circle, rgba(255,255,255,0.09) 1px, transparent 1px)"
    } else {
        "radial-gradient(circle, rgba(15,23,42,0.11) 1px, transparent 1px)"
    };
    let grid_step = (20.0 * cur_zoom).max(8.0);
    let cursor_cls = if interactive {
        "cursor-grab active:cursor-grabbing"
    } else {
        ""
    };

    rsx! {
        div {
            class: "relative w-full {height_class} overflow-hidden select-none {cursor_cls}",
            style: "background-image: {grid_bg}; background-size: {grid_step}px {grid_step}px; background-position: {cur_px}px {cur_py}px;",
            onmousedown: move |e| {
                if interactive {
                    e.stop_propagation();
                    let c = e.client_coordinates();
                    panning.set(true);
                    pan_start.set((c.x, c.y, (pan_x)(), (pan_y)()));
                }
            },
            onmousemove: move |e| {
                if interactive && (panning)() {
                    let c = e.client_coordinates();
                    let (mx0, my0, px0, py0) = (pan_start)();
                    pan_x.set(px0 + (c.x - mx0));
                    pan_y.set(py0 + (c.y - my0));
                }
            },
            onmouseup: move |_| {
                if interactive {
                    panning.set(false);
                }
            },
            onmouseleave: move |_| {
                if interactive {
                    panning.set(false);
                }
            },
            onwheel: move |e| {
                if interactive {
                    e.prevent_default();
                    e.stop_propagation();
                    let delta = e.delta().strip_units().y;
                    let factor = if delta < 0.0 { 1.08 } else { 0.92 };
                    zoom.set((cur_zoom * factor).clamp(0.35, 2.5));
                }
            },
            if nodes.is_empty() {
                div { class: "flex h-full items-center justify-center text-xs text-muted-foreground",
                    "Empty Canvas"
                }
            } else {
                div {
                    class: "w-full h-full origin-center pointer-events-none p-1.5",
                    style: "transform: translate({cur_px}px, {cur_py}px) scale({cur_zoom});",
                    svg {
                        class: "w-full h-full block select-none",
                        view_box: "{view_box}",
                        preserve_aspect_ratio: "xMidYMid meet",
                        for node in nodes {
                            {render_canvas_embed_node(node, dark)}
                        }
                        for edge in &doc.edges {
                            if let Some((path_d, label_pt)) = edge_svg_path(&doc, edge) {
                                {
                                    let stroke_col = edge
                                        .stroke_color
                                        .clone()
                                        .unwrap_or_else(|| if dark { "#8b949e".to_string() } else { "#64748b".to_string() });
                                    let sw = edge.stroke_width.max(1.2);
                                    let dash = if edge.dashed { "6 4" } else { "" };
                                    let end_pt = edge_end_point(&doc, edge);
                                    let show_end_dot = matches!(edge.arrow_kind, ArrowKind::End | ArrowKind::Both);
                                    rsx! {
                                        g {
                                            path {
                                                d: "{path_d}",
                                                fill: "none",
                                                stroke: "{stroke_col}",
                                                stroke_width: "{sw}",
                                                stroke_dasharray: "{dash}",
                                                stroke_linecap: "round",
                                            }
                                            if show_end_dot {
                                                circle {
                                                    cx: "{end_pt.0}",
                                                    cy: "{end_pt.1}",
                                                    r: "3.5",
                                                    fill: "{stroke_col}",
                                                }
                                            }
                                            if !edge.label.trim().is_empty() {
                                                text {
                                                    x: "{label_pt.x}",
                                                    y: "{label_pt.y - 6.0}",
                                                    text_anchor: "middle",
                                                    font_size: "11",
                                                    fill: "{stroke_col}",
                                                    "{edge.label}"
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if interactive {
                div {
                    class: "absolute bottom-2 left-2 z-10 flex items-center gap-1 rounded-md border border-border bg-card/90 backdrop-blur px-1.5 py-0.5 text-[10px] shadow-sm",
                    onmousedown: move |e| e.stop_propagation(),
                    button {
                        r#type: "button",
                        class: "px-1 rounded hover:bg-accent cursor-pointer",
                        onclick: move |_| zoom.set((cur_zoom - 0.15).max(0.35)),
                        "−"
                    }
                    span { class: "px-1 font-mono text-muted-foreground", "{(cur_zoom * 100.0).round() as i32}%" }
                    button {
                        r#type: "button",
                        class: "px-1 rounded hover:bg-accent cursor-pointer",
                        onclick: move |_| zoom.set((cur_zoom + 0.15).min(2.5)),
                        "+"
                    }
                    button {
                        r#type: "button",
                        class: "px-1 rounded hover:bg-accent text-muted-foreground hover:text-foreground cursor-pointer",
                        onclick: move |_| {
                            pan_x.set(0.0);
                            pan_y.set(0.0);
                            zoom.set(1.0);
                        },
                        "Reset"
                    }
                }
            }
        }
    }
}

/// Reusable DB Schema ERD preview using the app's native ERD card + crow's-foot Bezier renderer.
#[component]
pub fn DbSchemaPreviewSurface(
    schema: orynthia_core::db_builder::DbSchemaDocument,
    dark: bool,
    #[props(default = false)] interactive: bool,
    #[props(default = "h-full".to_string())] height_class: String,
) -> Element {
    let mut pan_x = use_signal(|| 0.0_f64);
    let mut pan_y = use_signal(|| 0.0_f64);
    let mut zoom = use_signal(|| 1.0_f64);
    let mut panning = use_signal(|| false);
    let mut pan_start = use_signal(|| (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64));

    const CARD_W: f64 = 264.0;
    const HDR_H: f64 = 34.0;
    const ROW_H: f64 = 26.0;

    let mut min_x = f64::MAX;
    let mut min_y = f64::MAX;
    let mut max_x = f64::MIN;
    let mut max_y = f64::MIN;
    for tbl in &schema.tables {
        let th = HDR_H + (tbl.columns.len().max(1) as f64) * ROW_H + 4.0;
        min_x = min_x.min(tbl.x);
        min_y = min_y.min(tbl.y);
        max_x = max_x.max(tbl.x + CARD_W);
        max_y = max_y.max(tbl.y + th);
    }
    let (vx, vy, vw, vh) = if schema.tables.is_empty() || min_x == f64::MAX {
        (0.0, 0.0, 640.0, 320.0)
    } else {
        let pad = 32.0;
        (
            min_x - pad,
            min_y - pad,
            (max_x - min_x + pad * 2.0).max(320.0),
            (max_y - min_y + pad * 2.0).max(200.0),
        )
    };

    struct PreviewRel {
        d: String,
        sx: f64,
        sy: f64,
        ex: f64,
        ey: f64,
        src_dir: f64,
        dst_dir: f64,
        color: String,
    }
    let mut rels = Vec::new();
    for src_t in &schema.tables {
        for (src_col_idx, col) in src_t.columns.iter().enumerate() {
            let Some(ref target_tbl) = col.ref_table else {
                continue;
            };
            let Some(dst_t) = schema.tables.iter().find(|t| t.name.eq_ignore_ascii_case(target_tbl)) else {
                continue;
            };
            let dst_col_idx = col
                .ref_column
                .as_ref()
                .and_then(|rc| dst_t.columns.iter().position(|c| c.name.eq_ignore_ascii_case(rc)))
                .unwrap_or(0);

            let sy = src_t.y + HDR_H + (src_col_idx as f64) * ROW_H + ROW_H * 0.5;
            let ey = dst_t.y + HDR_H + (dst_col_idx as f64) * ROW_H + ROW_H * 0.5;
            let src_center = src_t.x + CARD_W * 0.5;
            let dst_center = dst_t.x + CARD_W * 0.5;
            let (sx, ex, c1x, c2x, src_dir, dst_dir) = if dst_center >= src_center {
                let sx = src_t.x + CARD_W;
                let ex = dst_t.x;
                let dx = ((ex - sx).abs() * 0.5).max(48.0);
                (sx, ex, sx + dx, ex - dx, 1.0, -1.0)
            } else {
                let sx = src_t.x;
                let ex = dst_t.x + CARD_W;
                let dx = ((ex - sx).abs() * 0.5).max(48.0);
                (sx, ex, sx - dx, ex + dx, -1.0, 1.0)
            };
            rels.push(PreviewRel {
                d: format!("M {sx:.1} {sy:.1} C {c1x:.1} {sy:.1}, {c2x:.1} {ey:.1}, {ex:.1} {ey:.1}"),
                sx,
                sy,
                ex,
                ey,
                src_dir,
                dst_dir,
                color: src_t.color.clone(),
            });
        }
    }

    let card_bg = if dark { "#18181b" } else { "#ffffff" };
    let hdr_bg = if dark { "#27272a" } else { "#f4f4f5" };
    let card_stroke = if dark { "#3f3f46" } else { "#e4e4e7" };
    let text_col = if dark { "#f4f4f5" } else { "#18181b" };
    let muted_col = if dark { "#a1a1aa" } else { "#71717a" };
    let canvas_bg = if dark { "#09090b" } else { "#fafafa" };
    let grid_bg = if dark {
        "radial-gradient(circle, rgba(255,255,255,0.09) 1px, transparent 1px)"
    } else {
        "radial-gradient(circle, rgba(15,23,42,0.11) 1px, transparent 1px)"
    };
    let cur_px = (pan_x)();
    let cur_py = (pan_y)();
    let cur_zoom = (zoom)();
    let grid_step = (20.0 * cur_zoom).max(8.0);
    let cursor_cls = if interactive {
        "cursor-grab active:cursor-grabbing"
    } else {
        ""
    };

    rsx! {
        div {
            style: "background-color: {canvas_bg}; background-image: {grid_bg}; background-size: {grid_step}px {grid_step}px; background-position: {cur_px}px {cur_py}px;",
            class: "relative w-full {height_class} overflow-hidden select-none {cursor_cls}",
            onmousedown: move |e| {
                if interactive {
                    e.stop_propagation();
                    let c = e.client_coordinates();
                    panning.set(true);
                    pan_start.set((c.x, c.y, (pan_x)(), (pan_y)()));
                }
            },
            onmousemove: move |e| {
                if interactive && (panning)() {
                    let c = e.client_coordinates();
                    let (mx0, my0, px0, py0) = (pan_start)();
                    pan_x.set(px0 + (c.x - mx0));
                    pan_y.set(py0 + (c.y - my0));
                }
            },
            onmouseup: move |_| {
                if interactive {
                    panning.set(false);
                }
            },
            onmouseleave: move |_| {
                if interactive {
                    panning.set(false);
                }
            },
            onwheel: move |e| {
                if interactive {
                    e.prevent_default();
                    e.stop_propagation();
                    let delta = e.delta().strip_units().y;
                    let factor = if delta < 0.0 { 1.08 } else { 0.92 };
                    zoom.set((cur_zoom * factor).clamp(0.35, 2.5));
                }
            },
            if schema.tables.is_empty() {
                div { class: "h-full flex items-center justify-center text-xs text-muted-foreground",
                    "Empty database schema"
                }
            } else {
                div {
                    class: "w-full h-full origin-center pointer-events-none",
                    style: "transform: translate({cur_px}px, {cur_py}px) scale({cur_zoom});",
                    svg {
                        class: "w-full h-full",
                        view_box: "{vx} {vy} {vw} {vh}",
                        preserve_aspect_ratio: "xMidYMid meet",
                        for rel in rels {
                            {
                                let cx = rel.sx + rel.src_dir * 8.0;
                                let tx = rel.ex + rel.dst_dir * 7.0;
                                rsx! {
                                    g { opacity: "0.85",
                                        path {
                                            d: "{rel.d}",
                                            fill: "none",
                                            stroke: "{rel.color}",
                                            stroke_width: "2",
                                        }
                                        line { x1: "{rel.sx}", y1: "{rel.sy}", x2: "{cx}", y2: "{rel.sy - 4.5}", stroke: "{rel.color}", stroke_width: "2" }
                                        line { x1: "{rel.sx}", y1: "{rel.sy}", x2: "{cx}", y2: "{rel.sy + 4.5}", stroke: "{rel.color}", stroke_width: "2" }
                                        line { x1: "{tx}", y1: "{rel.ey - 4.5}", x2: "{tx}", y2: "{rel.ey + 4.5}", stroke: "{rel.color}", stroke_width: "2" }
                                        circle { cx: "{rel.ex}", cy: "{rel.ey}", r: "3.5", fill: "{rel.color}" }
                                    }
                                }
                            }
                        }
                        for tbl in &schema.tables {
                            {
                                let th = HDR_H + (tbl.columns.len().max(1) as f64) * ROW_H + 4.0;
                                let tx = tbl.x;
                                let ty = tbl.y;
                                rsx! {
                                    g {
                                        rect {
                                            x: "{tx}",
                                            y: "{ty}",
                                            width: "{CARD_W}",
                                            height: "{th}",
                                            rx: "8",
                                            ry: "8",
                                            fill: "{card_bg}",
                                            stroke: "{card_stroke}",
                                            stroke_width: "1.2",
                                        }
                                        rect {
                                            x: "{tx}",
                                            y: "{ty}",
                                            width: "{CARD_W}",
                                            height: "{HDR_H}",
                                            rx: "8",
                                            ry: "8",
                                            fill: "{hdr_bg}",
                                        }
                                        rect {
                                            x: "{tx}",
                                            y: "{ty}",
                                            width: "{CARD_W}",
                                            height: "3.5",
                                            rx: "2",
                                            fill: "{tbl.color}",
                                        }
                                        text {
                                            x: "{tx + 12.0}",
                                            y: "{ty + 22.0}",
                                            font_size: "12",
                                            font_weight: "600",
                                            font_family: "monospace",
                                            fill: "{text_col}",
                                            "{tbl.name}"
                                        }
                                        text {
                                            x: "{tx + CARD_W - 12.0}",
                                            y: "{ty + 22.0}",
                                            text_anchor: "end",
                                            font_size: "10",
                                            font_family: "monospace",
                                            fill: "{muted_col}",
                                            "{tbl.columns.len()}"
                                        }
                                        for (c_idx, col) in tbl.columns.iter().enumerate() {
                                            {
                                                let ry = ty + HDR_H + (c_idx as f64) * ROW_H;
                                                let ty_txt = ry + 17.0;
                                                let ty_str = col.display_type(schema.engine);
                                                let badge_col = if col.primary_key {
                                                    "#f59e0b"
                                                } else if col.ref_table.is_some() {
                                                    "#38bdf8"
                                                } else {
                                                    muted_col
                                                };
                                                let badge_txt = if col.primary_key {
                                                    "PK"
                                                } else if col.ref_table.is_some() {
                                                    "FK"
                                                } else {
                                                    "•"
                                                };
                                                rsx! {
                                                    g {
                                                        line {
                                                            x1: "{tx}",
                                                            y1: "{ry}",
                                                            x2: "{tx + CARD_W}",
                                                            y2: "{ry}",
                                                            stroke: "{card_stroke}",
                                                            stroke_width: "0.6",
                                                            opacity: "0.5",
                                                        }
                                                        text {
                                                            x: "{tx + 12.0}",
                                                            y: "{ty_txt}",
                                                            font_size: "9",
                                                            font_weight: "700",
                                                            font_family: "monospace",
                                                            fill: "{badge_col}",
                                                            "{badge_txt}"
                                                        }
                                                        text {
                                                            x: "{tx + 32.0}",
                                                            y: "{ty_txt}",
                                                            font_size: "11",
                                                            font_family: "monospace",
                                                            fill: "{text_col}",
                                                            "{col.name}"
                                                        }
                                                        text {
                                                            x: "{tx + CARD_W - 12.0}",
                                            y: "{ty_txt}",
                                            text_anchor: "end",
                                            font_size: "10",
                                            font_family: "monospace",
                                            fill: "{muted_col}",
                                                            "{ty_str}"
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if interactive {
                div {
                    class: "absolute bottom-2 left-2 z-10 flex items-center gap-1 rounded-md border border-border bg-card/90 backdrop-blur px-1.5 py-0.5 text-[10px] shadow-sm",
                    onmousedown: move |e| e.stop_propagation(),
                    button {
                        r#type: "button",
                        class: "px-1 rounded hover:bg-accent cursor-pointer",
                        onclick: move |_| zoom.set((cur_zoom - 0.15).max(0.35)),
                        "−"
                    }
                    span { class: "px-1 font-mono text-muted-foreground", "{(cur_zoom * 100.0).round() as i32}%" }
                    button {
                        r#type: "button",
                        class: "px-1 rounded hover:bg-accent cursor-pointer",
                        onclick: move |_| zoom.set((cur_zoom + 0.15).min(2.5)),
                        "+"
                    }
                    button {
                        r#type: "button",
                        class: "px-1 rounded hover:bg-accent text-muted-foreground hover:text-foreground cursor-pointer",
                        onclick: move |_| {
                            pan_x.set(0.0);
                            pan_y.set(0.0);
                            zoom.set(1.0);
                        },
                        "Reset"
                    }
                }
            }
        }
    }
}


/// Read-only rendered Markdown preview surface used in template preview dialogs.
#[component]
pub fn MarkdownPreviewSurface(
    content: String,
    #[props(default = 14)] font_size: u32,
) -> Element {
    let state = use_context::<WorkspaceState>();
    let blocks = parse_document_blocks(DocumentKind::Markdown, &content);
    rsx! {
        div {
            style: "font-size: {font_size}px;",
            class: "h-full w-full overflow-y-auto overflow-x-hidden px-5 py-4 space-y-2.5 text-foreground break-words [overflow-wrap:anywhere] select-text",
            for block in blocks {
                div { key: "tpl-blk-{block.id}",
                    { render_block_preview(&block, state, false, font_size) }
                }
            }
        }
    }
}
