use dioxus::prelude::*;
use orynthia_core::editor_engine::{tokenize_visible_lines, LineIndex, TokenKind};

use crate::editor::config::EditorConfig;
use crate::editor::context_menu::EditorContextMenu;
use crate::editor::state::{EditorMode, EditorState};

/// Pure-Rust CodeMirror 6-inspired Markdown Editor:
/// - Notepad-style native editing (IME, selection, clipboard, undo/redo, word-wrap)
/// - Stateful Markdown block & inline syntax highlighting in Rust
/// - O(log N) `LineIndex` + viewport virtualization when line wrapping is off
#[component]
pub fn MarkdownEditor(
    /// Authoritative Markdown source passed in by the parent.
    content: String,
    /// Optional document identity (e.g. file path or tab ID).
    #[props(default)]
    doc_id: Option<String>,
    /// Editing mode (`Source`, `LivePreview`, `Reading`).
    #[props(default)]
    mode: EditorMode,
    /// Visual theme (`"dark"` or `"light"`).
    #[props(default = "dark".to_string())]
    theme: String,
    /// Editor behavior & typography configuration.
    #[props(default)]
    config: EditorConfig,
    /// Read-only flag.
    #[props(default)]
    read_only: bool,
    /// Callback invoked with updated Markdown when the user edits the document.
    on_change: EventHandler<String>,
    /// Optional callback for state updates (counts, cursor position, readiness).
    #[props(default)]
    on_state_change: Option<EventHandler<EditorState>>,
) -> Element {
    let mut local_text = use_signal(|| content.clone());
    let mut last_prop_content = use_signal(|| content.clone());
    let mut last_doc_id = use_signal(|| doc_id.clone());
    let mut scroll_top = use_signal(|| 0.0_f64);
    let mut scroll_left = use_signal(|| 0.0_f64);
    let mut cursor_line = use_signal(|| 1usize);
    let cursor_col = use_signal(|| 1usize);
    let mut ctx_menu_pos = use_signal(|| Option::<(f64, f64)>::None);

    if last_doc_id() != doc_id || last_prop_content() != content {
        let doc_changed = last_doc_id() != doc_id;
        last_doc_id.set(doc_id.clone());
        last_prop_content.set(content.clone());
        local_text.set(content.clone());
        if doc_changed {
            scroll_top.set(0.0);
            scroll_left.set(0.0);
        }
    }

    let cur_text = local_text();
    let font_sz = (config.font_size.max(12) as f64).min(28.0);
    let line_h = (font_sz * (config.line_height as f64)).round().max(18.0);
    let is_dark = theme != "light";
    let wrap_lines = config.line_wrapping;

    let index = LineIndex::build(&cur_text);
    let total_lines = index.line_count().max(1);
    let (vis_start, vis_end) = if wrap_lines {
        (0, total_lines)
    } else {
        index.visible_window(scroll_top(), 2400.0, line_h, 16)
    };
    let visible_lines = tokenize_visible_lines(&cur_text, &index, vis_start, vis_end);

    let top_spacer_h = (vis_start as f64) * line_h;
    let bottom_spacer_h = (total_lines.saturating_sub(vis_end) as f64) * line_h;
    let total_content_h = (total_lines as f64) * line_h + 48.0;

    let caret_col = if is_dark { "#f4f4f5" } else { "#18181b" };
    let active_line_bg = if is_dark {
        "rgba(255,255,255,0.035)"
    } else {
        "rgba(15,23,42,0.04)"
    };
    let active_ln = cursor_line();
    let show_gutter = config.show_line_numbers && !wrap_lines;

    let emit_state = move |txt: &str, ln: usize, col: usize, dirty: bool| {
        if let Some(ref handler) = on_state_change {
            let mut st = EditorState::from_content(txt.to_string(), mode);
            st.cursor_line = ln;
            st.cursor_column = col;
            st.is_dirty = dirty;
            st.is_ready = true;
            handler.call(st);
        }
    };

    let line_wrap_cls = if wrap_lines {
        "whitespace-pre-wrap break-words min-h-[1em]"
    } else {
        "whitespace-pre"
    };
    let textarea_wrap_cls = if wrap_lines {
        "absolute inset-0 z-10 w-full h-full resize-none focus:outline-none overflow-y-auto overflow-x-hidden whitespace-pre-wrap break-words selection:bg-primary/25"
    } else {
        "absolute inset-0 z-10 w-full h-full resize-none focus:outline-none overflow-auto whitespace-pre selection:bg-primary/25"
    };

    rsx! {
        div {
            class: "relative flex-1 flex h-full min-h-0 w-full overflow-hidden bg-transparent",
            style: "font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, 'Liberation Mono', monospace;",

            if show_gutter {
                div {
                    class: "w-12 shrink-0 select-none overflow-hidden bg-muted/20 text-right pr-3 text-muted-foreground/50",
                    style: "font-size: {font_sz * 0.85}px; line-height: {line_h}px;",
                    div { style: "transform: translateY(-{scroll_top()}px); padding-top: 16px;",
                        div { style: "height: {top_spacer_h}px;" }
                        for vline in &visible_lines {
                            div {
                                key: "gutter-{vline.line_number}",
                                style: if vline.line_number == active_ln {
                                    format!("height: {line_h}px; background: {active_line_bg};")
                                } else {
                                    format!("height: {line_h}px;")
                                },
                                class: if vline.line_number == active_ln {
                                    "text-foreground/85 font-medium"
                                } else {
                                    ""
                                },
                                "{vline.line_number}"
                            }
                        }
                        div { style: "height: {bottom_spacer_h}px;" }
                    }
                }
            }

            div { class: "relative flex-1 min-w-0 min-h-0 h-full overflow-hidden",
                // 1. Rust Syntax-Highlighted Layer
                div {
                    class: "pointer-events-none absolute inset-0 overflow-hidden",
                    div {
                        style: "transform: translate(-{scroll_left()}px, -{scroll_top()}px); padding: 16px 20px; min-height: {total_content_h}px;",
                        if !wrap_lines {
                            div { style: "height: {top_spacer_h}px;" }
                        }
                        for vline in &visible_lines {
                            div {
                                key: "line-{vline.line_number}",
                                style: if wrap_lines {
                                    format!("min-height: {line_h}px; line-height: {line_h}px; font-size: {font_sz}px;")
                                } else if vline.line_number == active_ln {
                                    format!("height: {line_h}px; line-height: {line_h}px; font-size: {font_sz}px; background: {active_line_bg};")
                                } else {
                                    format!("height: {line_h}px; line-height: {line_h}px; font-size: {font_sz}px;")
                                },
                                class: "{line_wrap_cls}",
                                if vline.spans.is_empty() || (vline.spans.len() == 1 && vline.spans[0].text.is_empty()) {
                                    "\u{200B}"
                                } else {
                                    for (si, span) in vline.spans.iter().enumerate() {
                                        span {
                                            key: "sp-{vline.line_number}-{si}",
                                            class: token_class(span.kind, is_dark),
                                            "{span.text}"
                                        }
                                    }
                                }
                            }
                        }
                        if !wrap_lines {
                            div { style: "height: {bottom_spacer_h}px;" }
                        }
                    }
                }

                // 2. Native Synchronized Textarea (Notepad ergonomics: IME, selection, undo/redo)
                textarea {
                    "data-note-editor": "true",
                    readonly: read_only,
                    spellcheck: if config.spellcheck { "true" } else { "false" },
                    wrap: if wrap_lines { "soft" } else { "off" },
                    value: "{cur_text}",
                    placeholder: "Start writing Markdown...",
                    style: "font-size: {font_sz}px; line-height: {line_h}px; padding: 16px 20px; color: transparent; caret-color: {caret_col}; background: transparent; tab-size: 4;",
                    class: "{textarea_wrap_cls} overscroll-contain",
                    onscroll: move |e| {
                        scroll_top.set(e.scroll_top());
                        scroll_left.set(e.scroll_left());
                    },
                    oncontextmenu: move |e: MouseEvent| {
                        if !read_only {
                            e.prevent_default();
                            e.stop_propagation();
                            let coords = e.client_coordinates();
                            ctx_menu_pos.set(Some((coords.x, coords.y)));
                        }
                    },
                    oninput: move |e| {
                        let val = e.value();
                        last_prop_content.set(val.clone());
                        local_text.set(val.clone());
                        emit_state(&val, cursor_line(), cursor_col(), true);
                        on_change.call(val);
                    },
                    onkeydown: move |e: KeyboardEvent| {
                        let ctrl = e.modifiers().ctrl() || e.modifiers().meta();
                        if e.key() == Key::Tab && !read_only {
                            e.prevent_default();
                            let _ = document::eval("document.execCommand('insertText', false, '    ');");
                        } else if ctrl && !read_only {
                            match e.key() {
                                Key::Character(ref ch) if ch.eq_ignore_ascii_case("b") => {
                                    e.prevent_default();
                                    let _ = document::eval(
                                        "const el = document.activeElement; if (el && el.tagName === 'TEXTAREA') { const s = el.value.slice(el.selectionStart, el.selectionEnd); document.execCommand('insertText', false, '**' + s + '**'); }",
                                    );
                                }
                                Key::Character(ref ch) if ch.eq_ignore_ascii_case("i") => {
                                    e.prevent_default();
                                    let _ = document::eval(
                                        "const el = document.activeElement; if (el && el.tagName === 'TEXTAREA') { const s = el.value.slice(el.selectionStart, el.selectionEnd); document.execCommand('insertText', false, '*' + s + '*'); }",
                                    );
                                }
                                _ => {}
                            }
                        }
                        if e.key() == Key::ArrowDown {
                            cursor_line.set((cursor_line() + 1).min(total_lines));
                        } else if e.key() == Key::ArrowUp {
                            cursor_line.set(cursor_line().saturating_sub(1).max(1));
                        }
                    },
                }

                if let Some((mx, my)) = ctx_menu_pos() {
                    EditorContextMenu {
                        x: mx,
                        y: my,
                        on_close: move |_| ctx_menu_pos.set(None),
                        on_wrap: move |(prefix, suffix): (String, String)| {
                            let p = serde_json::to_string(&prefix).unwrap_or_default();
                            let s = serde_json::to_string(&suffix).unwrap_or_default();
                            let _ = document::eval(&format!(
                                "const el = document.querySelector('[data-note-editor=\"true\"]'); if (el) {{ el.focus(); const start = el.selectionStart ?? 0; const end = el.selectionEnd ?? 0; const sel = el.value.slice(start, end); el.setRangeText({p} + sel + {s}, start, end, 'select'); el.dispatchEvent(new Event('input', {{ bubbles: true }})); }}"
                            ));
                        },
                        on_insert: move |snippet: String| {
                            if let Ok(json_snip) = serde_json::to_string(&snippet) {
                                let _ = document::eval(&format!(
                                    "const el = document.querySelector('[data-note-editor=\"true\"]'); if (el) {{ el.focus(); const start = el.selectionStart ?? el.value.length; const end = el.selectionEnd ?? el.value.length; el.setRangeText({json_snip}, start, end, 'end'); el.dispatchEvent(new Event('input', {{ bubbles: true }})); }}"
                                ));
                            }
                        },
                    }
                }
            }
        }
    }
}

fn token_class(kind: TokenKind, dark: bool) -> &'static str {
    match kind {
        TokenKind::Plain => "text-foreground/95",
        TokenKind::HeadingMarker => "text-muted-foreground/55 font-bold",
        TokenKind::HeadingText(1) => "text-primary font-bold",
        TokenKind::HeadingText(2) => "text-sky-400 font-bold",
        TokenKind::HeadingText(_) => "text-foreground font-semibold",
        TokenKind::Bold => "text-foreground font-bold",
        TokenKind::Italic => "text-foreground/90 italic",
        TokenKind::Strike => "text-muted-foreground line-through",
        TokenKind::Highlight => {
            if dark {
                "bg-amber-400/20 text-amber-200 rounded-xs"
            } else {
                "bg-amber-300/40 text-amber-950 rounded-xs"
            }
        }
        TokenKind::InlineCode => {
            if dark {
                "bg-muted/70 text-emerald-300 rounded-xs"
            } else {
                "bg-muted text-emerald-700 rounded-xs"
            }
        }
        TokenKind::MathInline | TokenKind::MathBlock => {
            if dark {
                "text-violet-300"
            } else {
                "text-violet-700"
            }
        }
        TokenKind::WikiLink | TokenKind::Embed => "text-primary underline decoration-primary/40",
        TokenKind::Link => "text-sky-400 underline",
        TokenKind::Tag => "text-amber-400 font-medium",
        TokenKind::ListMarker | TokenKind::BlockquoteMarker => "text-primary/80 font-semibold",
        TokenKind::CalloutTag => "text-sky-400 font-semibold",
        TokenKind::CodeFence => "text-muted-foreground/70",
        TokenKind::CodeContent => {
            if dark {
                "text-emerald-300/90"
            } else {
                "text-emerald-800"
            }
        }
        TokenKind::FrontmatterDelim => "text-muted-foreground/60",
        TokenKind::FrontmatterKey => "text-sky-400 font-medium",
        TokenKind::FrontmatterValue => "text-amber-300/90",
        TokenKind::HtmlTag => "text-rose-400",
        TokenKind::TablePipe => "text-primary/60 font-semibold",
        TokenKind::Footnote => "text-violet-400 font-medium",
        TokenKind::Hr => "text-muted-foreground/50",
    }
}
