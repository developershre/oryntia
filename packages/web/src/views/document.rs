use dioxus::prelude::*;
use mindvault_core::document::parse_yaml_entries;
use mindvault_core::{parse_inline_line, DocumentKind, InlineSpan};

use crate::state::{EditorMode, WebState};

/// Split optional leading YAML frontmatter (`--- ... ---\n`) from the Markdown body.
fn split_frontmatter_and_body(content: &str) -> (String, Vec<(String, String, Vec<String>)>, String) {
    let norm = content.replace("\r\n", "\n");
    if let Some(after_open) = norm.strip_prefix("---\n") {
        if let Some(end_idx) = after_open.find("\n---") {
            let yaml_raw = &after_open[..end_idx];
            let rest = &after_open[end_idx + 4..];
            let body = rest.strip_prefix('\n').unwrap_or(rest).to_string();
            let fm_raw = format!("---\n{yaml_raw}\n---\n");
            let entries = parse_yaml_entries(yaml_raw)
                .into_iter()
                .map(|e| (e.key, e.value, e.items))
                .collect();
            return (fm_raw, entries, body);
        }
    }
    (String::new(), Vec::new(), norm)
}

fn mutate_body_lines<R>(mut state: WebState, f: impl FnOnce(&mut Vec<String>) -> R) -> R {
    let content = state.active_note().map(|n| n.content).unwrap_or_default();
    let (fm_raw, _, body) = split_frontmatter_and_body(&content);
    let mut lines: Vec<String> = if body.is_empty() {
        vec![String::new()]
    } else {
        body.split('\n').map(|s| s.to_string()).collect()
    };
    let res = f(&mut lines);
    let new_body = lines.join("\n");
    state.update_active_content(format!("{fm_raw}{new_body}"));
    res
}

fn active_line_editor_class(line: &str, in_code_fence: bool) -> &'static str {
    if in_code_fence {
        return "w-full bg-muted/40 rounded px-2 py-0.5 text-foreground font-mono leading-relaxed outline-none resize-none overflow-hidden";
    }
    let trimmed = line.trim_start();
    if trimmed.starts_with("# ") {
        "w-full bg-transparent text-2xl font-bold tracking-tight text-foreground outline-none resize-none overflow-hidden"
    } else if trimmed.starts_with("## ") {
        "w-full bg-transparent text-xl font-semibold tracking-tight text-foreground outline-none resize-none overflow-hidden"
    } else if trimmed.starts_with("### ") {
        "w-full bg-transparent text-lg font-semibold text-foreground outline-none resize-none overflow-hidden"
    } else if trimmed.starts_with("> ") {
        "w-full bg-transparent border-l-2 border-primary/60 pl-3 italic text-muted-foreground leading-relaxed outline-none resize-none overflow-hidden"
    } else {
        "w-full bg-transparent text-foreground leading-relaxed outline-none resize-none overflow-hidden placeholder:text-muted-foreground/35"
    }
}

fn next_line_continuation(line: &str) -> (Option<String>, String) {
    let trimmed = line.trim_start();
    let indent_len = line.len().saturating_sub(trimmed.len());
    let indent = &line[..indent_len];
    for prefix in ["- [ ] ", "- [x] ", "- [X] "] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            if rest.trim().is_empty() {
                return (Some(String::new()), String::new());
            }
            return (None, format!("{indent}- [ ] "));
        }
    }
    for prefix in ["- ", "* ", "> "] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            if rest.trim().is_empty() {
                return (Some(String::new()), String::new());
            }
            return (None, format!("{indent}{prefix}"));
        }
    }
    if let Some((num_str, rest)) = trimmed.split_once(". ") {
        if !num_str.is_empty() && num_str.bytes().all(|b| b.is_ascii_digit()) {
            if rest.trim().is_empty() {
                return (Some(String::new()), String::new());
            }
            let next_num = num_str.parse::<usize>().unwrap_or(1) + 1;
            return (None, format!("{indent}{next_num}. "));
        }
    }
    (None, String::new())
}

/// Seamless Desktop-parity line-by-line Hybrid / Split / Source document editor for Web.
#[component]
pub fn DocumentView() -> Element {
    let mut state = use_context::<WebState>();
    let Some(note) = state.active_note() else {
        return rsx! {};
    };

    let mode = (state.editor_mode)();
    let font_size = (state.editor_font_size)();
    let line_width = (state.editor_line_width)();
    let word_wrap = (state.word_wrap)();
    let content = note.content.clone();
    let is_markdown = note.kind == DocumentKind::Markdown;

    let mut editing_line = use_signal(|| Option::<usize>::None);
    let mut tracked_path = use_signal(|| Option::<String>::None);
    if tracked_path().as_deref() != Some(note.path.as_str()) {
        tracked_path.set(Some(note.path.clone()));
        editing_line.set(None);
    }

    let (_, fm_entries, body) = if is_markdown {
        split_frontmatter_and_body(&content)
    } else {
        (String::new(), Vec::new(), content.clone())
    };
    let lines: Vec<String> = if body.is_empty() {
        vec![String::new()]
    } else {
        body.split('\n')
            .map(|s| s.trim_end_matches('\r').to_string())
            .collect()
    };
    let line_count = lines.len();

    // Track code fence state per line
    let mut fence_flags = Vec::with_capacity(line_count);
    let mut in_fence = false;
    for l in &lines {
        let is_fence_delim = l.trim_start().starts_with("```");
        fence_flags.push(in_fence || is_fence_delim);
        if is_fence_delim {
            in_fence = !in_fence;
        }
    }

    rsx! {
        div { class: "flex-1 flex min-h-0 overflow-hidden",
            if mode == EditorMode::Source || mode == EditorMode::Split {
                div {
                    class: if mode == EditorMode::Split {
                        "w-1/2 h-full border-r border-border flex flex-col min-h-0"
                    } else {
                        "flex-1 h-full flex flex-col min-h-0"
                    },
                    textarea {
                        value: "{content}",
                        placeholder: "Start writing Markdown...",
                        style: "font-size: {font_size}px;",
                        class: if word_wrap {
                            "flex-1 w-full h-full resize-none bg-background text-foreground p-6 font-mono leading-relaxed outline-none whitespace-pre-wrap"
                        } else {
                            "flex-1 w-full h-full resize-none bg-background text-foreground p-6 font-mono leading-relaxed outline-none whitespace-pre overflow-x-auto"
                        },
                        oninput: move |e| state.update_active_content(e.value()),
                    }
                }
            }

            if mode == EditorMode::Hybrid || mode == EditorMode::Split {
                div {
                    class: if mode == EditorMode::Split {
                        "w-1/2 h-full overflow-y-auto"
                    } else {
                        "flex-1 h-full overflow-y-auto"
                    },
                    onclick: move |_| {
                        if mode == EditorMode::Hybrid && is_markdown {
                            let last = line_count.saturating_sub(1);
                            editing_line.set(Some(last));
                        }
                    },
                    article {
                        style: "max-width: {line_width}px; font-size: {font_size}px;",
                        class: "mx-auto px-8 py-6 min-h-full",

                        // Properties Card for YAML Frontmatter
                        if !fm_entries.is_empty() {
                            div {
                                class: "mb-4 rounded-lg border border-border bg-muted/35 p-3 text-xs space-y-1",
                                onclick: move |e: MouseEvent| e.stop_propagation(),
                                for (k, v, items) in fm_entries {
                                    div { class: "flex items-baseline gap-2",
                                        span { class: "font-mono text-muted-foreground shrink-0", "{k}:" }
                                        if items.is_empty() {
                                            span { class: "text-foreground", "{v}" }
                                        } else {
                                            div { class: "flex flex-wrap gap-1",
                                                for item in items {
                                                    span { class: "px-1.5 py-0.5 rounded bg-accent text-accent-foreground text-[11px]",
                                                        "{item}"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        if !is_markdown {
                            pre { class: "text-xs font-mono whitespace-pre-wrap text-foreground/90 leading-relaxed",
                                "{content}"
                            }
                        } else {
                            for idx in 0..line_count {
                                {
                                    let line_val = lines[idx].clone();
                                    let in_code_fence = fence_flags[idx];
                                    let is_editing = mode == EditorMode::Hybrid && editing_line() == Some(idx);

                                    if is_editing {
                                        let approx_rows = ((line_val.chars().count() / 76) + 1).clamp(1, 8);
                                        let line_cls = active_line_editor_class(&line_val, in_code_fence);
                                        rsx! {
                                            div {
                                                key: "edit-line-{idx}",
                                                class: "py-0.5",
                                                onclick: move |e: MouseEvent| e.stop_propagation(),
                                                textarea {
                                                    value: "{line_val}",
                                                    rows: "{approx_rows}",
                                                    autofocus: true,
                                                    onmounted: move |evt| async move {
                                                        let _ = evt.set_focus(true).await;
                                                    },
                                                    placeholder: if line_count == 1 && line_val.is_empty() { "Start writing..." } else { "" },
                                                    style: if line_val.trim_start().starts_with("#") { "" } else { "font-size: {font_size}px;" },
                                                    class: "{line_cls}",
                                                    oninput: move |e| {
                                                        let val = e.value();
                                                        if val.contains('\n') {
                                                            let pasted: Vec<String> = val
                                                                .split('\n')
                                                                .map(|s| s.trim_end_matches('\r').to_string())
                                                                .collect();
                                                            let last_idx = idx + pasted.len().saturating_sub(1);
                                                            mutate_body_lines(state, |ls| {
                                                                if idx < ls.len() {
                                                                    ls.splice(idx..=idx, pasted);
                                                                }
                                                            });
                                                            editing_line.set(Some(last_idx));
                                                        } else {
                                                            mutate_body_lines(state, |ls| {
                                                                if idx < ls.len() {
                                                                    ls[idx] = val.trim_end_matches('\r').to_string();
                                                                }
                                                            });
                                                        }
                                                    },
                                                    onblur: move |_| {
                                                        if editing_line() == Some(idx) {
                                                            editing_line.set(None);
                                                        }
                                                    },
                                                    onkeydown: move |e: KeyboardEvent| {
                                                        match e.key() {
                                                            Key::Escape => {
                                                                e.stop_propagation();
                                                                editing_line.set(None);
                                                            }
                                                            Key::ArrowUp => {
                                                                if idx > 0 {
                                                                    e.prevent_default();
                                                                    editing_line.set(Some(idx - 1));
                                                                }
                                                            }
                                                            Key::ArrowDown => {
                                                                if idx + 1 < line_count {
                                                                    e.prevent_default();
                                                                    editing_line.set(Some(idx + 1));
                                                                }
                                                            }
                                                            Key::Tab => {
                                                                e.prevent_default();
                                                                let unindent = e.modifiers().shift();
                                                                mutate_body_lines(state, |ls| {
                                                                    if idx < ls.len() {
                                                                        if unindent {
                                                                            if let Some(stripped) = ls[idx].strip_prefix("  ") {
                                                                                ls[idx] = stripped.to_string();
                                                                            }
                                                                        } else {
                                                                            ls[idx] = format!("  {}", ls[idx]);
                                                                        }
                                                                    }
                                                                });
                                                            }
                                                            Key::Enter => {
                                                                e.prevent_default();
                                                                let (replace_cur, next_prefix) = next_line_continuation(&line_val);
                                                                mutate_body_lines(state, |ls| {
                                                                    if idx < ls.len() {
                                                                        if let Some(rep) = replace_cur {
                                                                            ls[idx] = rep;
                                                                        } else {
                                                                            ls.insert(idx + 1, next_prefix);
                                                                        }
                                                                    }
                                                                });
                                                                if !line_val.trim_start().starts_with("- [ ] ")
                                                                    || !line_val.trim().ends_with("]")
                                                                {
                                                                    editing_line.set(Some(idx + 1));
                                                                }
                                                            }
                                                            Key::Backspace if line_val.is_empty() && line_count > 1 && idx > 0 => {
                                                                e.prevent_default();
                                                                mutate_body_lines(state, |ls| {
                                                                    if idx < ls.len() {
                                                                        ls.remove(idx);
                                                                    }
                                                                });
                                                                editing_line.set(Some(idx - 1));
                                                            }
                                                            _ => {}
                                                        }
                                                    },
                                                }
                                            }
                                        }
                                    } else {
                                        rsx! {
                                            div {
                                                key: "view-line-{idx}",
                                                class: if mode == EditorMode::Hybrid {
                                                    "py-0.5 cursor-text min-h-[1.65em] hover:bg-accent/20 rounded px-1 -mx-1 transition-colors"
                                                } else {
                                                    "py-0.5 min-h-[1.65em]"
                                                },
                                                onclick: move |e: MouseEvent| {
                                                    if mode == EditorMode::Hybrid {
                                                        e.stop_propagation();
                                                        editing_line.set(Some(idx));
                                                    }
                                                },
                                                {render_markdown_line(&line_val, idx, in_code_fence, font_size, state)}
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

fn render_markdown_line(
    line: &str,
    idx: usize,
    in_code_fence: bool,
    font_size: u32,
    state: WebState,
) -> Element {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return rsx! { div { class: "h-[1.5em]" } };
    }
    if in_code_fence {
        return rsx! {
            div { class: "bg-muted/45 px-2.5 py-0.5 font-mono text-xs text-foreground/90 whitespace-pre overflow-x-auto rounded-sm",
                "{line}"
            }
        };
    }
    if trimmed == "---" || trimmed == "***" || trimmed == "___" {
        return rsx! { hr { class: "border-border my-2" } };
    }

    let ts = line.trim_start();
    if let Some(rest) = ts.strip_prefix("# ") {
        return rsx! { h1 { class: "text-2xl font-bold tracking-tight pb-1.5 border-b border-border/70", "{rest}" } };
    }
    if let Some(rest) = ts.strip_prefix("## ") {
        return rsx! { h2 { class: "text-xl font-semibold tracking-tight pt-1", "{rest}" } };
    }
    if let Some(rest) = ts.strip_prefix("### ") {
        return rsx! { h3 { class: "text-lg font-semibold pt-0.5", "{rest}" } };
    }
    if let Some(rest) = ts.strip_prefix("#### ") {
        return rsx! { h4 { class: "text-base font-medium", "{rest}" } };
    }

    // Callouts (`> [!NOTE] Title`)
    if let Some(q) = ts.strip_prefix("> ") {
        if let Some(after) = q.strip_prefix("[!") {
            if let Some(close) = after.find(']') {
                let kind = after[..close].trim().to_ascii_uppercase();
                let title = after[close + 1..].trim();
                let display = if title.is_empty() { kind.as_str() } else { title };
                return rsx! {
                    div { class: "rounded-t-md border-l-4 border-primary/70 bg-primary/10 px-3 py-1.5 text-xs font-semibold text-primary",
                        "{display}"
                    }
                };
            }
        }
        let spans = parse_inline_line(q).unwrap_or_else(|| vec![InlineSpan::Text(q.to_string())]);
        return rsx! {
            blockquote { class: "border-l-2 border-primary/60 pl-3 italic text-muted-foreground leading-relaxed",
                SpanList { spans }
            }
        };
    }

    // Task checkboxes (`- [ ] ...` / `- [x] ...`)
    let indent_px = (line.len().saturating_sub(ts.len()) / 2) * 18;
    for (prefix, checked) in [("- [ ] ", false), ("- [x] ", true), ("- [X] ", true)] {
        if let Some(rest) = ts.strip_prefix(prefix) {
            let spans = parse_inline_line(rest).unwrap_or_else(|| vec![InlineSpan::Text(rest.to_string())]);
            return rsx! {
                div {
                    style: "padding-left: {indent_px}px;",
                    class: "flex items-start gap-2 leading-relaxed",
                    input {
                        r#type: "checkbox",
                        checked,
                        class: "mt-1.5 h-3.5 w-3.5 accent-primary cursor-pointer shrink-0",
                        onclick: move |e: MouseEvent| {
                            e.stop_propagation();
                            mutate_body_lines(state, |ls| {
                                if idx < ls.len() {
                                    if checked {
                                        ls[idx] = ls[idx].replacen("[x]", "[ ]", 1).replacen("[X]", "[ ]", 1);
                                    } else {
                                        ls[idx] = ls[idx].replacen("[ ]", "[x]", 1);
                                    }
                                }
                            });
                        },
                    }
                    span { class: if checked { "line-through text-muted-foreground" } else { "text-foreground/90" },
                        SpanList { spans }
                    }
                }
            };
        }
    }

    // Unordered bullets (`- ` / `* `)
    if let Some(rest) = ts.strip_prefix("- ").or_else(|| ts.strip_prefix("* ")) {
        let spans = parse_inline_line(rest).unwrap_or_else(|| vec![InlineSpan::Text(rest.to_string())]);
        return rsx! {
            div {
                style: "padding-left: {indent_px}px;",
                class: "flex items-start gap-2 leading-relaxed text-foreground/90",
                span { class: "text-primary/80 select-none mt-0.5", "•" }
                span { SpanList { spans } }
            }
        };
    }

    // Ordered list (`1. ...`)
    if let Some((num, rest)) = ts.split_once(". ") {
        if !num.is_empty() && num.bytes().all(|b| b.is_ascii_digit()) {
            let spans = parse_inline_line(rest).unwrap_or_else(|| vec![InlineSpan::Text(rest.to_string())]);
            return rsx! {
                div {
                    style: "padding-left: {indent_px}px;",
                    class: "flex items-start gap-2 leading-relaxed text-foreground/90",
                    span { class: "font-mono text-xs text-primary/80 select-none mt-1", "{num}." }
                    span { SpanList { spans } }
                }
            };
        }
    }

    let spans = parse_inline_line(line).unwrap_or_else(|| vec![InlineSpan::Text(line.to_string())]);
    rsx! {
        div {
            style: "font-size: {font_size}px;",
            class: "leading-relaxed text-foreground/90",
            SpanList { spans }
        }
    }
}

#[component]
fn SpanList(spans: Vec<InlineSpan>) -> Element {
    let mut state = use_context::<WebState>();
    rsx! {
        for span in spans {
            match span {
                InlineSpan::Text(t) => rsx! { "{t}" },
                InlineSpan::Bold(t) => rsx! { strong { class: "font-semibold", "{t}" } },
                InlineSpan::Italic(t) => rsx! { em { class: "italic", "{t}" } },
                InlineSpan::Strikethrough(t) => rsx! { del { class: "line-through opacity-70", "{t}" } },
                InlineSpan::Highlight(t) => rsx! {
                    mark { class: "rounded bg-yellow-400/25 px-1 text-foreground", "{t}" }
                },
                InlineSpan::Tag(tag) => rsx! {
                    span { class: "inline-flex items-center rounded-full bg-primary/15 px-2 py-0.5 text-xs font-medium text-primary", "#{tag}" }
                },
                InlineSpan::Embed(target) => {
                    let tgt = target.clone();
                    rsx! {
                        button {
                            r#type: "button",
                            class: "text-primary underline decoration-primary/40 hover:decoration-primary cursor-pointer",
                            onclick: move |e: MouseEvent| {
                                e.stop_propagation();
                                state.open_wikilink(&tgt);
                            },
                            "![[{target}]]"
                        }
                    }
                }
                InlineSpan::Code(t) => rsx! {
                    code { class: "rounded bg-muted px-1.5 py-0.5 font-mono text-xs", "{t}" }
                },
                InlineSpan::Math(expr) => rsx! {
                    span { class: "font-serif italic px-1 rounded bg-muted/40 text-primary", "{expr}" }
                },
                InlineSpan::Superscript(t) => rsx! { sup { "{t}" } },
                InlineSpan::Subscript(t) => rsx! { sub { "{t}" } },
                InlineSpan::Kbd(t) => rsx! {
                    kbd { class: "rounded border border-border bg-muted px-1 py-0.5 text-[10px] font-mono", "{t}" }
                },
                InlineSpan::FootnoteRef(id) => rsx! {
                    sup { class: "text-[10px] text-primary font-mono", "[{id}]" }
                },
                InlineSpan::Html(html) => rsx! {
                    span { dangerous_inner_html: "{html}" }
                },
                InlineSpan::WikiLink(target) => {
                    let tgt = target.clone();
                    rsx! {
                        button {
                            r#type: "button",
                            class: "text-primary underline decoration-primary/40 hover:decoration-primary cursor-pointer",
                            onclick: move |e: MouseEvent| {
                                e.stop_propagation();
                                state.open_wikilink(&tgt);
                            },
                            "[[{target}]]"
                        }
                    }
                }
                InlineSpan::Link { label, .. } => rsx! {
                    span { class: "text-primary underline", "{label}" }
                },
            }
        }
    }
}
