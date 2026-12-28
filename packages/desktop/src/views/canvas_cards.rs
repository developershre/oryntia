use std::collections::HashMap;

use dioxus::prelude::*;
use mindvault_core::db_builder::{DbColumn, DbEngine, DbSchemaDocument, DbTable};
use mindvault_core::{
    parse_document_blocks, BlockKind, CanvasColor, CanvasNode, DocumentKind, InlineSpan,
};

/// Sanitize a node id for safe use inside SVG `id` / `url(#...)` references.
fn safe_svg_id(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Truncate a string to at most `max_chars`, appending `…` when cut.
fn truncate_chars(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Word-wrap plain text into at most `max_lines` lines of `max_chars`.
fn wrap_text_lines(text: &str, max_chars: usize, max_lines: usize) -> (Vec<String>, bool) {
    if max_lines == 0 || max_chars == 0 {
        return (Vec::new(), !text.trim().is_empty());
    }
    let mut lines = Vec::new();
    let mut truncated = false;
    for para in text.lines() {
        let trimmed = para.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut current = String::new();
        for word in trimmed.split_whitespace() {
            let wlen = word.chars().count();
            let clen = current.chars().count();
            if current.is_empty() {
                if wlen > max_chars {
                    current = truncate_chars(word, max_chars);
                } else {
                    current.push_str(word);
                }
            } else if clen + 1 + wlen <= max_chars {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(current);
                if lines.len() >= max_lines {
                    truncated = true;
                    current = String::new();
                    break;
                }
                current = if wlen > max_chars {
                    truncate_chars(word, max_chars)
                } else {
                    word.to_string()
                };
            }
        }
        if truncated {
            break;
        }
        if !current.is_empty() {
            lines.push(current);
            if lines.len() >= max_lines {
                truncated = true;
                break;
            }
        }
    }
    (lines, truncated)
}

/// Semantic accent hex & matching soft badge background for a canvas node color.
fn accent_for_color(color: CanvasColor, dark: bool) -> (&'static str, &'static str) {
    match (color, dark) {
        (CanvasColor::Default, true) | (CanvasColor::Indigo, true) => {
            ("#818cf8", "rgba(129,140,248,0.16)")
        }
        (CanvasColor::Default, false) | (CanvasColor::Indigo, false) => {
            ("#4f46e5", "rgba(79,70,229,0.10)")
        }
        (CanvasColor::Emerald, true) => ("#34d399", "rgba(52,211,153,0.16)"),
        (CanvasColor::Emerald, false) => ("#059669", "rgba(5,150,105,0.10)"),
        (CanvasColor::Amber, true) => ("#fbbf24", "rgba(251,191,36,0.16)"),
        (CanvasColor::Amber, false) => ("#d97706", "rgba(217,119,6,0.12)"),
        (CanvasColor::Rose, true) => ("#fb7185", "rgba(251,113,133,0.16)"),
        (CanvasColor::Rose, false) => ("#e11d48", "rgba(225,29,72,0.10)"),
        (CanvasColor::Sky, true) => ("#38bdf8", "rgba(56,189,248,0.16)"),
        (CanvasColor::Sky, false) => ("#0284c7", "rgba(2,132,199,0.10)"),
    }
}

/// Split a single CSV line into cells, respecting double-quoted fields and `""` escapes.
fn split_csv_line(line: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' if in_quotes && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' => {
                in_quotes = !in_quotes;
            }
            ',' if !in_quotes => {
                cells.push(cur.trim().to_string());
                cur.clear();
            }
            other => cur.push(other),
        }
    }
    cells.push(cur.trim().to_string());
    cells
}

/// Count words in Markdown text excluding leading YAML frontmatter (`--- ... ---`).
fn markdown_word_count(raw: &str) -> usize {
    let body = if let Some(after_open) = raw.strip_prefix("---\n").or_else(|| raw.strip_prefix("---\r\n")) {
        after_open
            .find("\n---")
            .and_then(|pos| {
                let rest = &after_open[pos + 4..];
                rest.find('\n').map(|nl| &rest[nl + 1..])
            })
            .unwrap_or(raw)
    } else {
        raw
    };
    body.split_whitespace().count()
}

/// Resolve a clean elevated card surface & border (respecting explicit user overrides).
fn card_palette(node: &CanvasNode, is_selected: bool, dark: bool, figma_blue: &str) -> (String, String, String, String, String) {
    let default_fill = if dark { "#16161b" } else { "#ffffff" };
    let default_border = if dark { "#2c2c35" } else { "#e4e4e7" };
    let fill = node
        .fill_color
        .as_deref()
        .filter(|s| !s.trim().is_empty() && !s.eq_ignore_ascii_case("transparent"))
        .unwrap_or(default_fill)
        .to_string();
    let border = if is_selected {
        figma_blue.to_string()
    } else {
        node.border_color
            .as_deref()
            .filter(|s| !s.trim().is_empty() && !s.eq_ignore_ascii_case("transparent"))
            .unwrap_or(default_border)
            .to_string()
    };
    let text = node
        .text_color
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(if dark { "#f4f4f5" } else { "#18181b" })
        .to_string();
    let muted = if dark { "#a1a1aa" } else { "#71717a" }.to_string();
    let divider = if dark { "#26262f" } else { "#ececf0" }.to_string();
    (fill, border, text, muted, divider)
}

/// Compact inline segment used for styled SVG `<tspan>` rendering inside note cards.
#[derive(Clone, PartialEq)]
struct StyledSpan {
    text: String,
    color: Option<String>,
    bold: bool,
    italic: bool,
    mono: bool,
    strike: bool,
}

fn flatten_inline_spans(spans: &[InlineSpan], accent: &str, dark: bool) -> Vec<StyledSpan> {
    let mut out = Vec::new();
    let code_col = if dark { "#f9a8d4" } else { "#be185d" };
    let tag_col = if dark { "#34d399" } else { "#047857" };
    let hl_col = if dark { "#fde68a" } else { "#b45309" };
    let strike_col = if dark { "#71717a" } else { "#a1a1aa" };

    for sp in spans {
        match sp {
            InlineSpan::Text(t) | InlineSpan::Html(t) => out.push(StyledSpan {
                text: t.clone(),
                color: None,
                bold: false,
                italic: false,
                mono: false,
                strike: false,
            }),
            InlineSpan::Bold(t) => out.push(StyledSpan {
                text: t.clone(),
                color: None,
                bold: true,
                italic: false,
                mono: false,
                strike: false,
            }),
            InlineSpan::Italic(t) => out.push(StyledSpan {
                text: t.clone(),
                color: None,
                bold: false,
                italic: true,
                mono: false,
                strike: false,
            }),
            InlineSpan::Strikethrough(t) => out.push(StyledSpan {
                text: t.clone(),
                color: Some(strike_col.to_string()),
                bold: false,
                italic: false,
                mono: false,
                strike: true,
            }),
            InlineSpan::Highlight(t) => out.push(StyledSpan {
                text: t.clone(),
                color: Some(hl_col.to_string()),
                bold: false,
                italic: false,
                mono: false,
                strike: false,
            }),
            InlineSpan::Code(t) | InlineSpan::Kbd(t) | InlineSpan::Math(t) => out.push(StyledSpan {
                text: t.clone(),
                color: Some(code_col.to_string()),
                bold: false,
                italic: false,
                mono: true,
                strike: false,
            }),
            InlineSpan::WikiLink(t) | InlineSpan::Embed(t) => {
                let label = t.split('|').next_back().unwrap_or(t).to_string();
                out.push(StyledSpan {
                    text: label,
                    color: Some(accent.to_string()),
                    bold: false,
                    italic: false,
                    mono: false,
                    strike: false,
                });
            }
            InlineSpan::Link { label, .. } => out.push(StyledSpan {
                text: label.clone(),
                color: Some(accent.to_string()),
                bold: false,
                italic: false,
                mono: false,
                strike: false,
            }),
            InlineSpan::Tag(t) => out.push(StyledSpan {
                text: if t.starts_with('#') { t.clone() } else { format!("#{t}") },
                color: Some(tag_col.to_string()),
                bold: false,
                italic: false,
                mono: false,
                strike: false,
            }),
            InlineSpan::Superscript(t) | InlineSpan::Subscript(t) | InlineSpan::FootnoteRef(t) => {
                out.push(StyledSpan {
                    text: t.clone(),
                    color: None,
                    bold: false,
                    italic: false,
                    mono: false,
                    strike: false,
                });
            }
        }
    }
    out
}

fn spans_plain_text(spans: &[InlineSpan]) -> String {
    let mut s = String::new();
    for sp in spans {
        match sp {
            InlineSpan::Text(t)
            | InlineSpan::Bold(t)
            | InlineSpan::Italic(t)
            | InlineSpan::Strikethrough(t)
            | InlineSpan::Highlight(t)
            | InlineSpan::Code(t)
            | InlineSpan::Math(t)
            | InlineSpan::Superscript(t)
            | InlineSpan::Subscript(t)
            | InlineSpan::Kbd(t)
            | InlineSpan::FootnoteRef(t)
            | InlineSpan::Html(t) => s.push_str(t),
            InlineSpan::WikiLink(t) | InlineSpan::Embed(t) => {
                s.push_str(t.split('|').next_back().unwrap_or(t));
            }
            InlineSpan::Tag(t) => {
                if !t.starts_with('#') {
                    s.push('#');
                }
                s.push_str(t);
            }
            InlineSpan::Link { label, .. } => s.push_str(label),
        }
    }
    s
}

/// Word-wrap styled inline spans into visual lines keeping styling intact.
fn wrap_styled_spans(spans: &[StyledSpan], max_chars: usize, max_lines: usize) -> (Vec<Vec<StyledSpan>>, bool) {
    if max_lines == 0 || max_chars == 0 {
        return (Vec::new(), false);
    }
    let mut lines: Vec<Vec<StyledSpan>> = vec![Vec::new()];
    let mut line_len = 0usize;
    let mut truncated = false;

    for sp in spans {
        // Split preserving single spaces between tokens
        let mut rest = sp.text.as_str();
        while !rest.is_empty() {
            let (token, is_ws) = if let Some(ch) = rest.chars().next() {
                if ch.is_whitespace() {
                    let end = rest.find(|c: char| !c.is_whitespace()).unwrap_or(rest.len());
                    (&rest[..end], true)
                } else {
                    let end = rest.find(|c: char| c.is_whitespace()).unwrap_or(rest.len());
                    (&rest[..end], false)
                }
            } else {
                break;
            };
            rest = &rest[token.len()..];

            if is_ws {
                if line_len > 0 && line_len < max_chars {
                    if let Some(cur) = lines.last_mut() {
                        cur.push(StyledSpan {
                            text: " ".to_string(),
                            ..sp.clone()
                        });
                        line_len += 1;
                    }
                }
                continue;
            }

            let tlen = token.chars().count();
            if line_len > 0 && line_len + tlen > max_chars {
                if lines.len() >= max_lines {
                    truncated = true;
                    break;
                }
                lines.push(Vec::new());
                line_len = 0;
            }

            let chunk = if tlen > max_chars && line_len == 0 {
                truncated = true;
                truncate_chars(token, max_chars)
            } else {
                token.to_string()
            };
            let clen = chunk.chars().count();
            if let Some(cur) = lines.last_mut() {
                cur.push(StyledSpan {
                    text: chunk,
                    ..sp.clone()
                });
                line_len += clen;
            }
        }
        if truncated {
            break;
        }
    }

    // Trim trailing empty line
    while lines.last().is_some_and(|l| l.iter().all(|s| s.text.trim().is_empty())) {
        lines.pop();
    }
    (lines, truncated)
}

/// Pre-laid-out SVG drawing instruction inside a note card body.
#[derive(Clone, PartialEq)]
enum NoteDrawItem {
    TagStrip {
        y: f64,
        tags: Vec<String>,
    },
    Heading {
        y: f64,
        level: u8,
        text: String,
        divider_y: Option<f64>,
    },
    RichLine {
        x: f64,
        y: f64,
        font_size: f64,
        spans: Vec<StyledSpan>,
    },
    BulletDot {
        cx: f64,
        cy: f64,
    },
    OrderedMarker {
        x: f64,
        y: f64,
        label: String,
    },
    Checkbox {
        x: f64,
        y: f64,
        checked: bool,
    },
    QuoteBar {
        x: f64,
        y: f64,
        h: f64,
        color: String,
    },
    CalloutBox {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        color: String,
        title: String,
    },
    CodeBox {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        lang: Option<String>,
        lines: Vec<(f64, String, Option<usize>)>,
    },
    TableBox {
        x: f64,
        y: f64,
        w: f64,
        col_w: f64,
        row_h: f64,
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Rule {
        x1: f64,
        x2: f64,
        y: f64,
    },
    MutedHint {
        x: f64,
        y: f64,
        text: String,
    },
    SchemaBox {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        schema: DbSchemaDocument,
    },
    CanvasBox {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        title: String,
        doc: mindvault_core::CanvasDocument,
    },
}

fn resolve_canvas_target(
    target: &str,
    vault_root: Option<&std::path::Path>,
) -> Option<(String, mindvault_core::CanvasDocument)> {
    let base = target
        .split('|')
        .next()
        .unwrap_or(target)
        .split('#')
        .next()
        .unwrap_or("")
        .trim();
    if base.is_empty() {
        return None;
    }
    let lower = base.to_ascii_lowercase();
    if lower.ends_with(".canvas") {
        if let Some(root) = vault_root {
            if let Ok(raw) = std::fs::read_to_string(root.join(base)) {
                let doc = mindvault_core::CanvasDocument::from_json(&raw);
                let title = std::path::Path::new(base)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or(base)
                    .to_string();
                return Some((title, doc));
            }
        }
    }
    None
}

fn resolve_schema_target(
    target: &str,
    vault_root: Option<&std::path::Path>,
    active: Option<&DbSchemaDocument>,
) -> Option<DbSchemaDocument> {
    let base = target
        .split('|')
        .next()
        .unwrap_or(target)
        .split('#')
        .next()
        .unwrap_or("")
        .trim();
    if base.is_empty() {
        return None;
    }
    let lower = base.to_ascii_lowercase();
    if lower.ends_with(".dbschema") || lower.ends_with(".erd") {
        if let Some(root) = vault_root {
            let direct = root.join(base);
            if let Ok(raw) = std::fs::read_to_string(&direct) {
                return Some(DbSchemaDocument::from_json(&raw));
            }
        }
    }
    if lower == "schema" || lower == "db" || lower == "database" {
        return active.cloned();
    }
    None
}

fn callout_accent(kind: &str) -> &'static str {
    match kind.to_ascii_lowercase().as_str() {
        "tip" | "hint" | "important" => "#10b981",
        "warning" | "caution" | "attention" => "#f59e0b",
        "danger" | "error" | "bug" | "fail" => "#f43f5e",
        "example" | "quote" => "#a855f7",
        _ => "#38bdf8",
    }
}

/// Render a rich, properly formatted SVG card for a `CanvasNodeKind::File` node.
#[component]
pub fn NoteCardNode(
    node: CanvasNode,
    file: String,
    vault_root: Option<std::path::PathBuf>,
    watcher_gen: u64,
    #[props(default)] active_db_schema: Option<DbSchemaDocument>,
    #[props(default = 0.0)] scroll_y: f64,
    is_selected: bool,
    dark: bool,
    figma_blue: String,
) -> Element {
    let x = node.x;
    let y = node.y;
    let w = node.width.max(120.0);
    let h = node.height.max(80.0);
    let radius = node.border_radius.unwrap_or(10.0).min(16.0);
    let stroke_w = if is_selected { node.border_width.max(1.8) } else { node.border_width.max(1.0) };
    let clip_id = format!("canvas-note-clip-{}", safe_svg_id(&node.id));
    let body_clip_id = format!("canvas-note-body-clip-{}", safe_svg_id(&node.id));
    let fade_id = format!("canvas-note-fade-{}", safe_svg_id(&node.id));

    let (fill_col, border_col, text_col, muted_col, divider_col) =
        card_palette(&node, is_selected, dark, &figma_blue);
    let (accent, badge_bg) = accent_for_color(node.color, dark);
    let header_bg = if dark { "rgba(255,255,255,0.035)" } else { "rgba(0,0,0,0.028)" };
    let footer_bg = if dark { "rgba(255,255,255,0.02)" } else { "rgba(0,0,0,0.018)" };
    let code_bg = if dark { "#0d1117" } else { "#f4f4f5" };
    let code_border = if dark { "#272c36" } else { "#e4e4e7" };

    let path = std::path::Path::new(&file);
    let doc_kind = DocumentKind::from_path(path).unwrap_or(DocumentKind::Markdown);
    let kind_badge = doc_kind.badge_label();
    let file_stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file.as_str())
        .to_string();

    // Cache disk read by (vault_root, file, watcher_gen) so pan/zoom/drag never hits disk at 60fps.
    let cache_key = (vault_root.clone(), file.clone(), watcher_gen, doc_kind.is_binary());
    let mut file_cache = use_signal(|| Option::<((Option<std::path::PathBuf>, String, u64, bool), Option<String>, bool)>::None);
    let (raw_content, file_exists) = {
        let hit = file_cache
            .peek()
            .as_ref()
            .filter(|(k, _, _)| *k == cache_key)
            .map(|(_, content, exists)| (content.clone(), *exists));
        if let Some((content, exists)) = hit {
            (content, exists)
        } else {
            let exists = vault_root
                .as_ref()
                .is_some_and(|root| root.join(&file).exists());
            let content = if !doc_kind.is_binary() {
                vault_root
                    .as_ref()
                    .and_then(|root| std::fs::read_to_string(root.join(&file)).ok())
            } else {
                None
            };
            file_cache.set(Some((cache_key, content.clone(), exists)));
            (content, exists)
        }
    };

    let header_h = 34.0_f64;
    let footer_h = if h >= 122.0 { 22.0 } else { 0.0 };
    let body_top = y + header_h + 10.0;
    let visible_bottom = y + h - footer_h - 8.0;
    let body_bottom = visible_bottom + 2400.0;
    let pad_x = 13.0_f64;
    let inner_w = (w - pad_x * 2.0).max(40.0);

    let mut display_title = file_stem.clone();
    let mut tags: Vec<String> = Vec::new();
    let mut word_count = 0usize;
    let mut items: Vec<NoteDrawItem> = Vec::new();
    let mut has_overflow = false;
    let mut content_end_y = body_top;

    if let Some(ref raw) = raw_content {
        word_count = if doc_kind == DocumentKind::Markdown {
            markdown_word_count(raw)
        } else {
            raw.split_whitespace().count()
        };

        match doc_kind {
            DocumentKind::Markdown => {
                let blocks = parse_document_blocks(DocumentKind::Markdown, raw);
                let mut content_blocks: Vec<&BlockKind> = Vec::new();
                for b in &blocks {
                    match &b.kind {
                        BlockKind::Frontmatter { entries } => {
                            for e in entries {
                                if e.key.eq_ignore_ascii_case("title") && !e.value.trim().is_empty() {
                                    display_title = e.value.trim().to_string();
                                } else if e.key.eq_ignore_ascii_case("tags") {
                                    if !e.items.is_empty() {
                                        tags.extend(e.items.iter().cloned());
                                    } else if !e.value.trim().is_empty() {
                                        tags.extend(
                                            e.value
                                                .split([',', ' '])
                                                .map(|t| t.trim().trim_start_matches('#').to_string())
                                                .filter(|t| !t.is_empty()),
                                        );
                                    }
                                }
                            }
                        }
                        other => content_blocks.push(other),
                    }
                }

                let mut cy = body_top;
                let max_chars_body = (inner_w / 6.3).max(12.0) as usize;

                if !tags.is_empty() && cy + 16.0 <= body_bottom {
                    items.push(NoteDrawItem::TagStrip {
                        y: cy,
                        tags: tags.iter().take(5).cloned().collect(),
                    });
                    cy += 21.0;
                }

                let mut saw_body_besides_heading = false;
                let total_blocks = content_blocks.len();

                for (bi, blk) in content_blocks.iter().enumerate() {
                    if cy >= body_bottom - 4.0 {
                        has_overflow = true;
                        break;
                    }
                    match blk {
                        BlockKind::Heading { level, text } => {
                            let fsize = match *level {
                                1 => 14.5,
                                2 => 12.8,
                                _ => 11.6,
                            };
                            let line_h = fsize + 6.0;
                            let h_chars = (inner_w / (fsize * 0.56)).max(10.0) as usize;
                            let clean = truncate_chars(text.trim(), h_chars);
                            let div_y = if *level == 1 { Some(cy + line_h - 1.5) } else { None };
                            items.push(NoteDrawItem::Heading {
                                y: cy + fsize * 0.9,
                                level: *level,
                                text: clean,
                                divider_y: div_y,
                            });
                            cy += line_h + if *level == 1 { 5.0 } else { 2.0 };
                        }
                        BlockKind::Paragraph { spans } => {
                            saw_body_besides_heading = true;
                            let styled = flatten_inline_spans(spans, accent, dark);
                            let rem_lines = ((body_bottom - cy) / 16.0).floor().max(1.0) as usize;
                            let (wrapped, cut) = wrap_styled_spans(&styled, max_chars_body, rem_lines.min(8));
                            for ln in wrapped {
                                if cy + 12.0 > body_bottom {
                                    has_overflow = true;
                                    break;
                                }
                                items.push(NoteDrawItem::RichLine {
                                    x: x + pad_x,
                                    y: cy + 11.0,
                                    font_size: 11.5,
                                    spans: ln,
                                });
                                cy += 16.0;
                            }
                            if cut {
                                has_overflow = true;
                            }
                            cy += 5.0;

                            // Render embedded DB Schema or Canvas diagrams inside the Note Card on Canvas
                            for sp in spans {
                                if let InlineSpan::Embed(t) | InlineSpan::WikiLink(t) = sp {
                                    if let Some(schema_doc) = resolve_schema_target(
                                        t,
                                        vault_root.as_deref(),
                                        active_db_schema.as_ref(),
                                    ) {
                                        let avail_h = body_bottom - cy;
                                        if avail_h >= 64.0 {
                                            let box_h = avail_h.min(180.0);
                                            items.push(NoteDrawItem::SchemaBox {
                                                x: x + pad_x,
                                                y: cy,
                                                w: inner_w,
                                                h: box_h,
                                                schema: schema_doc,
                                            });
                                            cy += box_h + 6.0;
                                        } else {
                                            has_overflow = true;
                                        }
                                    } else if let Some((ctitle, cdoc)) = resolve_canvas_target(t, vault_root.as_deref()) {
                                        let avail_h = body_bottom - cy;
                                        if avail_h >= 64.0 {
                                            let box_h = avail_h.min(170.0);
                                            items.push(NoteDrawItem::CanvasBox {
                                                x: x + pad_x,
                                                y: cy,
                                                w: inner_w,
                                                h: box_h,
                                                title: ctitle,
                                                doc: cdoc,
                                            });
                                            cy += box_h + 6.0;
                                        } else {
                                            has_overflow = true;
                                        }
                                    }
                                }
                            }
                        }
                        BlockKind::List { ordered, items: list_items } => {
                            saw_body_besides_heading = true;
                            let indent = 16.0;
                            let list_chars = ((inner_w - indent) / 6.2).max(10.0) as usize;
                            for (li, item) in list_items.iter().enumerate() {
                                if cy + 12.0 > body_bottom {
                                    has_overflow = true;
                                    break;
                                }
                                match item.checked {
                                    Some(checked) => {
                                        items.push(NoteDrawItem::Checkbox {
                                            x: x + pad_x,
                                            y: cy + 2.0,
                                            checked,
                                        });
                                    }
                                    None if *ordered => {
                                        items.push(NoteDrawItem::OrderedMarker {
                                            x: x + pad_x,
                                            y: cy + 11.0,
                                            label: format!("{}.", li + 1),
                                        });
                                    }
                                    None => {
                                        items.push(NoteDrawItem::BulletDot {
                                            cx: x + pad_x + 4.0,
                                            cy: cy + 7.5,
                                        });
                                    }
                                }
                                let styled = flatten_inline_spans(&item.spans, accent, dark);
                                let rem_lines = ((body_bottom - cy) / 15.5).floor().max(1.0) as usize;
                                let (wrapped, cut) = wrap_styled_spans(&styled, list_chars, rem_lines.min(2));
                                for ln in wrapped {
                                    if cy + 11.0 > body_bottom {
                                        has_overflow = true;
                                        break;
                                    }
                                    items.push(NoteDrawItem::RichLine {
                                        x: x + pad_x + indent,
                                        y: cy + 11.0,
                                        font_size: 11.2,
                                        spans: ln,
                                    });
                                    cy += 15.5;
                                }
                                if cut {
                                    has_overflow = true;
                                }
                            }
                            cy += 4.0;
                        }
                        BlockKind::Blockquote { text } => {
                            saw_body_besides_heading = true;
                            let q_chars = ((inner_w - 12.0) / 6.1).max(10.0) as usize;
                            let rem_lines = ((body_bottom - cy) / 15.0).floor().max(1.0) as usize;
                            let (wrapped, cut) = wrap_text_lines(text, q_chars, rem_lines.min(4));
                            let box_h = (wrapped.len() as f64) * 15.0 + 2.0;
                            if !wrapped.is_empty() {
                                items.push(NoteDrawItem::QuoteBar {
                                    x: x + pad_x,
                                    y: cy + 1.0,
                                    h: box_h,
                                    color: accent.to_string(),
                                });
                                for ln in wrapped {
                                    items.push(NoteDrawItem::RichLine {
                                        x: x + pad_x + 10.0,
                                        y: cy + 11.0,
                                        font_size: 11.0,
                                        spans: vec![StyledSpan {
                                            text: ln,
                                            color: Some(muted_col.clone()),
                                            bold: false,
                                            italic: true,
                                            mono: false,
                                            strike: false,
                                        }],
                                    });
                                    cy += 15.0;
                                }
                            }
                            if cut {
                                has_overflow = true;
                            }
                            cy += 5.0;
                        }
                        BlockKind::Callout { kind, title, body } => {
                            saw_body_besides_heading = true;
                            let c_col = callout_accent(kind).to_string();
                            let c_chars = ((inner_w - 18.0) / 6.0).max(10.0) as usize;
                            let (wrapped, cut) = wrap_text_lines(body, c_chars, 2);
                            let box_h = 22.0 + (wrapped.len() as f64) * 14.0 + 6.0;
                            if cy + box_h > body_bottom {
                                has_overflow = true;
                                if bi > 0 {
                                    break;
                                }
                            }
                            items.push(NoteDrawItem::CalloutBox {
                                x: x + pad_x,
                                y: cy,
                                w: inner_w,
                                h: box_h,
                                color: c_col,
                                title: truncate_chars(title, c_chars),
                            });
                            let mut by = cy + 20.0;
                            for ln in wrapped {
                                items.push(NoteDrawItem::RichLine {
                                    x: x + pad_x + 10.0,
                                    y: by + 10.0,
                                    font_size: 10.5,
                                    spans: vec![StyledSpan {
                                        text: ln,
                                        color: Some(muted_col.clone()),
                                        bold: false,
                                        italic: false,
                                        mono: false,
                                        strike: false,
                                    }],
                                });
                                by += 14.0;
                            }
                            if cut {
                                has_overflow = true;
                            }
                            cy += box_h + 6.0;
                        }
                        BlockKind::CodeBlock { language, code } => {
                            saw_body_besides_heading = true;
                            let c_chars = ((inner_w - 16.0) / 6.0).max(10.0) as usize;
                            let rem = ((body_bottom - cy - 18.0) / 13.5).floor().max(1.0) as usize;
                            let raw_lines: Vec<&str> = code.lines().collect();
                            let take_n = raw_lines.len().min(rem).min(6);
                            if take_n < raw_lines.len() {
                                has_overflow = true;
                            }
                            let top_pad = if language.is_some() { 16.0 } else { 8.0 };
                            let box_h = top_pad + (take_n.max(1) as f64) * 13.5 + 6.0;
                            let lines = raw_lines
                                .iter()
                                .take(take_n)
                                .enumerate()
                                .map(|(i, l)| (cy + top_pad + 9.0 + (i as f64) * 13.5, truncate_chars(l, c_chars), None))
                                .collect();
                            items.push(NoteDrawItem::CodeBox {
                                x: x + pad_x,
                                y: cy,
                                w: inner_w,
                                h: box_h,
                                lang: language.clone(),
                                lines,
                            });
                            cy += box_h + 6.0;
                        }
                        BlockKind::Table { headers, rows } => {
                            saw_body_besides_heading = true;
                            let cols = headers.len().clamp(1, 4);
                            let col_w = inner_w / (cols as f64);
                            let row_h = 17.0;
                            let max_rows = (((body_bottom - cy - row_h) / row_h).floor().max(0.0) as usize).min(4);
                            if max_rows < rows.len() || cy + row_h > body_bottom {
                                has_overflow = true;
                            }
                            let cell_chars = ((col_w - 8.0) / 5.9).max(4.0) as usize;
                            let hdr_txt: Vec<String> = headers
                                .iter()
                                .take(cols)
                                .map(|c| truncate_chars(&spans_plain_text(c), cell_chars))
                                .collect();
                            let row_txt: Vec<Vec<String>> = rows
                                .iter()
                                .take(max_rows)
                                .map(|r| {
                                    r.iter()
                                        .take(cols)
                                        .map(|c| truncate_chars(&spans_plain_text(c), cell_chars))
                                        .collect()
                                })
                                .collect();
                            let tbl_h = row_h * (1.0 + row_txt.len() as f64);
                            items.push(NoteDrawItem::TableBox {
                                x: x + pad_x,
                                y: cy,
                                w: inner_w,
                                col_w,
                                row_h,
                                headers: hdr_txt,
                                rows: row_txt,
                            });
                            cy += tbl_h + 6.0;
                        }
                        BlockKind::HorizontalRule => {
                            items.push(NoteDrawItem::Rule {
                                x1: x + pad_x,
                                x2: x + w - pad_x,
                                y: cy + 5.0,
                            });
                            cy += 11.0;
                        }
                        BlockKind::YamlSection { entries } => {
                            saw_body_besides_heading = true;
                            for e in entries.iter().take(6) {
                                if cy + 12.0 > body_bottom {
                                    has_overflow = true;
                                    break;
                                }
                                let val = if !e.value.is_empty() {
                                    e.value.clone()
                                } else {
                                    e.items.join(", ")
                                };
                                items.push(NoteDrawItem::RichLine {
                                    x: x + pad_x,
                                    y: cy + 10.5,
                                    font_size: 10.5,
                                    spans: vec![
                                        StyledSpan {
                                            text: format!("{}: ", e.key),
                                            color: Some(accent.to_string()),
                                            bold: true,
                                            italic: false,
                                            mono: true,
                                            strike: false,
                                        },
                                        StyledSpan {
                                            text: truncate_chars(&val, max_chars_body.saturating_sub(e.key.len() + 2)),
                                            color: Some(muted_col.clone()),
                                            bold: false,
                                            italic: false,
                                            mono: true,
                                            strike: false,
                                        },
                                    ],
                                });
                                cy += 15.0;
                            }
                        }
                        BlockKind::PlainText { text } => {
                            saw_body_besides_heading = true;
                            let rem = ((body_bottom - cy) / 15.0).floor().max(1.0) as usize;
                            let (wrapped, cut) = wrap_text_lines(text, max_chars_body, rem.min(6));
                            for ln in wrapped {
                                items.push(NoteDrawItem::RichLine {
                                    x: x + pad_x,
                                    y: cy + 11.0,
                                    font_size: 11.0,
                                    spans: vec![StyledSpan {
                                        text: ln,
                                        color: None,
                                        bold: false,
                                        italic: false,
                                        mono: false,
                                        strike: false,
                                    }],
                                });
                                cy += 15.0;
                            }
                            if cut {
                                has_overflow = true;
                            }
                        }
                        BlockKind::Frontmatter { .. } => {}
                    }
                    if bi + 1 < total_blocks && cy >= body_bottom - 4.0 {
                        has_overflow = true;
                    }
                }

                if content_blocks.is_empty() && tags.is_empty() {
                    items.push(NoteDrawItem::MutedHint {
                        x: x + pad_x,
                        y: cy + 16.0,
                        text: "Empty note — click to write".to_string(),
                    });
                } else if !saw_body_besides_heading && !has_overflow && cy + 18.0 <= body_bottom {
                    items.push(NoteDrawItem::MutedHint {
                        x: x + pad_x,
                        y: cy + 12.0,
                        text: "Empty note — click to write".to_string(),
                    });
                    cy += 20.0;
                }
                content_end_y = cy;
            }
            DocumentKind::Csv => {
                let mut rows_raw = raw.lines().filter(|l| !l.trim().is_empty());
                let hdr: Vec<String> = rows_raw
                    .next()
                    .map(split_csv_line)
                    .unwrap_or_default();
                let cols = hdr.len().clamp(1, 4);
                let col_w = inner_w / (cols as f64);
                let cell_chars = ((col_w - 8.0) / 5.9).max(4.0) as usize;
                let row_h = 17.0;
                let max_rows = (((body_bottom - body_top - row_h) / row_h).floor().max(0.0) as usize).min(7);
                let body_rows: Vec<Vec<String>> = rows_raw
                    .take(max_rows)
                    .map(|l| {
                        split_csv_line(l)
                            .into_iter()
                            .take(cols)
                            .map(|c| truncate_chars(&c, cell_chars))
                            .collect()
                    })
                    .collect();
                items.push(NoteDrawItem::TableBox {
                    x: x + pad_x,
                    y: body_top,
                    w: inner_w,
                    col_w,
                    row_h,
                    headers: hdr.into_iter().take(cols).map(|h| truncate_chars(&h, cell_chars)).collect(),
                    rows: body_rows,
                });
            }
            DocumentKind::Canvas => {
                if let Ok(cd) = serde_json::from_str::<mindvault_core::CanvasDocument>(raw) {
                    let box_h = (body_bottom - body_top).max(64.0);
                    items.push(NoteDrawItem::CanvasBox {
                        x: x + pad_x,
                        y: body_top,
                        w: inner_w,
                        h: box_h,
                        title: display_title.clone(),
                        doc: cd,
                    });
                } else {
                    items.push(NoteDrawItem::MutedHint {
                        x: x + pad_x,
                        y: body_top + 18.0,
                        text: "Visual canvas document".to_string(),
                    });
                }
            }
            DocumentKind::Database => {
                if let Some(schema_doc) = serde_json::from_str::<DbSchemaDocument>(raw).ok() {
                    let box_h = (body_bottom - body_top).max(64.0);
                    items.push(NoteDrawItem::SchemaBox {
                        x: x + pad_x,
                        y: body_top,
                        w: inner_w,
                        h: box_h,
                        schema: schema_doc,
                    });
                } else {
                    items.push(NoteDrawItem::MutedHint {
                        x: x + pad_x,
                        y: body_top + 18.0,
                        text: "Database schema file".to_string(),
                    });
                }
            }
            _ => {
                // Code / JSON / YAML / Text preview with line numbers
                let all_lines: Vec<&str> = raw.lines().collect();
                let rem = ((body_bottom - body_top - 12.0) / 13.5).floor().max(1.0) as usize;
                let take_n = all_lines.len().min(rem).min(12);
                let digits = take_n.max(1).to_string().len();
                let gutter_pad = 12.0 + (digits as f64) * 6.0;
                let c_chars = ((inner_w - gutter_pad - 10.0) / 6.0).max(8.0) as usize;
                has_overflow = take_n < all_lines.len();
                let box_h = (take_n.max(1) as f64) * 13.5 + 14.0;
                let lines = all_lines
                    .iter()
                    .take(take_n)
                    .enumerate()
                    .map(|(i, l)| (body_top + 16.0 + (i as f64) * 13.5, truncate_chars(l, c_chars), Some(i + 1)))
                    .collect();
                items.push(NoteDrawItem::CodeBox {
                    x: x + pad_x,
                    y: body_top,
                    w: inner_w,
                    h: box_h.min(body_bottom - body_top),
                    lang: path.extension().and_then(|e| e.to_str()).map(|s| s.to_string()),
                    lines,
                });
            }
        }
    } else if doc_kind == DocumentKind::Pdf {
        items.push(NoteDrawItem::MutedHint {
            x: x + pad_x,
            y: body_top + 20.0,
            text: "PDF document".to_string(),
        });
        items.push(NoteDrawItem::MutedHint {
            x: x + pad_x,
            y: body_top + 38.0,
            text: "Click to preview".to_string(),
        });
    } else if !file_exists {
        items.push(NoteDrawItem::MutedHint {
            x: x + pad_x,
            y: body_top + 20.0,
            text: "Linked file not found in vault".to_string(),
        });
    } else {
        items.push(NoteDrawItem::MutedHint {
            x: x + pad_x,
            y: body_top + 20.0,
            text: format!("{} media file — click to open", kind_badge),
        });
    }

    let badge_w = ((kind_badge.len() as f64) * 6.0 + 12.0).max(26.0);
    let right_meta = if word_count > 0 {
        format!("{word_count}w")
    } else {
        String::new()
    };
    let meta_reserve = if right_meta.is_empty() { 14.0 } else { (right_meta.len() as f64) * 6.0 + 22.0 };
    let title_max_chars = ((w - badge_w - meta_reserve - 26.0) / 6.7).max(6.0) as usize;
    let shown_title = truncate_chars(&display_title, title_max_chars);
    let path_max_chars = ((w - 118.0) / 5.7).max(8.0) as usize;
    let shown_path = truncate_chars(&file, path_max_chars);

    let visible_h = (visible_bottom - body_top).max(20.0);
    let max_scroll = (content_end_y - visible_bottom).max(0.0);
    let cur_scroll = scroll_y.clamp(0.0, max_scroll);
    if max_scroll > 1.0 && cur_scroll < max_scroll - 2.0 {
        has_overflow = true;
    } else if max_scroll <= 1.0 {
        has_overflow = false;
    }

    rsx! {
        g {
            defs {
                clipPath { id: "{clip_id}",
                    rect {
                        x: "{x}",
                        y: "{y}",
                        width: "{w}",
                        height: "{h}",
                        rx: "{radius}",
                        ry: "{radius}",
                    }
                }
                clipPath { id: "{body_clip_id}",
                    rect {
                        x: "{x}",
                        y: "{y + header_h + 1.0}",
                        width: "{w}",
                        height: "{(h - header_h - footer_h - 2.0).max(1.0)}",
                    }
                }
                linearGradient { id: "{fade_id}", x1: "0", y1: "0", x2: "0", y2: "1",
                    stop { offset: "0%", stop_color: "{fill_col}", stop_opacity: "0" }
                    stop { offset: "100%", stop_color: "{fill_col}", stop_opacity: "0.96" }
                }
            }

            // Card container
            rect {
                x: "{x}",
                y: "{y}",
                width: "{w}",
                height: "{h}",
                rx: "{radius}",
                ry: "{radius}",
                fill: "{fill_col}",
                stroke: "{border_col}",
                stroke_width: "{stroke_w}",
            }

            // Everything inside clipped to the rounded card bounds
            g { clip_path: "url(#{clip_id})", pointer_events: "none",
                // Header background + subtle top accent strip
                rect {
                    x: "{x}",
                    y: "{y}",
                    width: "{w}",
                    height: "{header_h}",
                    fill: "{header_bg}",
                }
                rect {
                    x: "{x}",
                    y: "{y}",
                    width: "{w}",
                    height: "2.5",
                    fill: "{accent}",
                }
                line {
                    x1: "{x}",
                    y1: "{y + header_h}",
                    x2: "{x + w}",
                    y2: "{y + header_h}",
                    stroke: "{divider_col}",
                    stroke_width: "1",
                }

                // Doc-type badge pill
                rect {
                    x: "{x + 11.0}",
                    y: "{y + 9.0}",
                    width: "{badge_w}",
                    height: "17",
                    rx: "4",
                    fill: "{badge_bg}",
                }
                text {
                    x: "{x + 11.0 + badge_w * 0.5}",
                    y: "{y + 20.5}",
                    text_anchor: "middle",
                    font_size: "9",
                    font_weight: "700",
                    font_family: "ui-monospace, SFMono-Regular, Menlo, monospace",
                    fill: "{accent}",
                    "{kind_badge}"
                }

                // Note Title
                text {
                    x: "{x + 11.0 + badge_w + 8.0}",
                    y: "{y + 21.5}",
                    font_size: "12",
                    font_weight: "600",
                    fill: "{text_col}",
                    "{shown_title}"
                }

                // Right-side word count
                if !right_meta.is_empty() {
                    text {
                        x: "{x + w - 12.0}",
                        y: "{y + 21.0}",
                        text_anchor: "end",
                        font_size: "9.5",
                        font_family: "ui-monospace, SFMono-Regular, Menlo, monospace",
                        fill: "{muted_col}",
                        "{right_meta}"
                    }
                }

                // Body rendered blocks (clipped & scrollable)
                g { clip_path: "url(#{body_clip_id})",
                    g { transform: "translate(0, {-cur_scroll:.1})",
                        for item in items {
                    match item {
                        NoteDrawItem::TagStrip { y: ty, tags: tlist } => {
                            let mut tx = x + pad_x;
                            let pills: Vec<(f64, f64, String)> = tlist
                                .into_iter()
                                .filter_map(|t| {
                                    let clean_tag = t.trim().trim_start_matches('#');
                                    if clean_tag.is_empty() {
                                        return None;
                                    }
                                    let lbl = format!("#{}", truncate_chars(clean_tag, 14));
                                    let pw = (lbl.chars().count() as f64) * 5.6 + 10.0;
                                    if tx + pw > x + w - pad_x {
                                        return None;
                                    }
                                    let cur = tx;
                                    tx += pw + 5.0;
                                    Some((cur, pw, lbl))
                                })
                                .collect();
                            rsx! {
                                g {
                                    for (px, pw, lbl) in pills {
                                        rect {
                                            x: "{px}",
                                            y: "{ty}",
                                            width: "{pw}",
                                            height: "15",
                                            rx: "7.5",
                                            fill: "{badge_bg}",
                                        }
                                        text {
                                            x: "{px + pw * 0.5}",
                                            y: "{ty + 10.5}",
                                            text_anchor: "middle",
                                            font_size: "9.5",
                                            font_weight: "500",
                                            fill: "{accent}",
                                            "{lbl}"
                                        }
                                    }
                                }
                            }
                        }
                        NoteDrawItem::Heading { y: hy, level, text: htxt, divider_y } => rsx! {
                            g {
                                text {
                                    x: "{x + pad_x}",
                                    y: "{hy}",
                                    font_size: if level == 1 { "14.5" } else if level == 2 { "12.8" } else { "11.6" },
                                    font_weight: if level <= 2 { "700" } else { "600" },
                                    fill: if level <= 2 { "{text_col}" } else { "{muted_col}" },
                                    "{htxt}"
                                }
                                if let Some(dy) = divider_y {
                                    line {
                                        x1: "{x + pad_x}",
                                        y1: "{dy}",
                                        x2: "{x + w - pad_x}",
                                        y2: "{dy}",
                                        stroke: "{divider_col}",
                                        stroke_width: "1",
                                    }
                                }
                            }
                        },
                        NoteDrawItem::RichLine { x: lx, y: ly, font_size, spans } => rsx! {
                            text {
                                x: "{lx}",
                                y: "{ly}",
                                font_size: "{font_size}",
                                fill: "{text_col}",
                                opacity: "0.92",
                                style: "white-space: pre;",
                                for sp in spans {
                                    tspan {
                                        fill: sp.color.as_deref().unwrap_or(text_col.as_str()),
                                        font_weight: if sp.bold { "700" } else { "400" },
                                        font_style: if sp.italic { "italic" } else { "normal" },
                                        font_family: if sp.mono {
                                            "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace"
                                        } else {
                                            "inherit"
                                        },
                                        text_decoration: if sp.strike { "line-through" } else { "none" },
                                        "{sp.text}"
                                    }
                                }
                            }
                        },
                        NoteDrawItem::BulletDot { cx, cy } => rsx! {
                            circle {
                                cx: "{cx}",
                                cy: "{cy}",
                                r: "2.2",
                                fill: "{accent}",
                                opacity: "0.85",
                            }
                        },
                        NoteDrawItem::OrderedMarker { x: ox, y: oy, label } => rsx! {
                            text {
                                x: "{ox}",
                                y: "{oy}",
                                font_size: "10.5",
                                font_weight: "600",
                                font_family: "ui-monospace, SFMono-Regular, Menlo, monospace",
                                fill: "{accent}",
                                "{label}"
                            }
                        },
                        NoteDrawItem::Checkbox { x: bx, y: by, checked } => rsx! {
                            g {
                                rect {
                                    x: "{bx}",
                                    y: "{by}",
                                    width: "11",
                                    height: "11",
                                    rx: "2.5",
                                    fill: if checked { "{accent}" } else { "none" },
                                    stroke: if checked { "{accent}" } else { "{muted_col}" },
                                    stroke_width: "1.2",
                                }
                                if checked {
                                    path {
                                        d: "M {bx + 2.5} {by + 5.7} L {bx + 4.7} {by + 8.0} L {bx + 8.6} {by + 3.1}",
                                        fill: "none",
                                        stroke: "#ffffff",
                                        stroke_width: "1.5",
                                        stroke_linecap: "round",
                                        stroke_linejoin: "round",
                                    }
                                }
                            }
                        },
                        NoteDrawItem::QuoteBar { x: qx, y: qy, h: qh, color } => rsx! {
                            rect {
                                x: "{qx}",
                                y: "{qy}",
                                width: "2.5",
                                height: "{qh}",
                                rx: "1.25",
                                fill: "{color}",
                                opacity: "0.75",
                            }
                        },
                        NoteDrawItem::CalloutBox { x: cx, y: cy, w: cw, h: ch, color, title } => rsx! {
                            g {
                                rect {
                                    x: "{cx}",
                                    y: "{cy}",
                                    width: "{cw}",
                                    height: "{ch}",
                                    rx: "6",
                                    fill: "{color}",
                                    opacity: "0.10",
                                }
                                rect {
                                    x: "{cx}",
                                    y: "{cy}",
                                    width: "3",
                                    height: "{ch}",
                                    rx: "1.5",
                                    fill: "{color}",
                                }
                                text {
                                    x: "{cx + 10.0}",
                                    y: "{cy + 14.0}",
                                    font_size: "10.5",
                                    font_weight: "700",
                                    fill: "{color}",
                                    "{title}"
                                }
                            }
                        },
                        NoteDrawItem::CodeBox { x: bx, y: by, w: bw, h: bh, lang, lines } => {
                            let max_lno = lines.iter().filter_map(|(_, _, n)| *n).max().unwrap_or(0);
                            let digits = if max_lno > 0 { max_lno.to_string().len() } else { 0 };
                            let lno_x = bx + 8.0 + (digits as f64) * 5.8;
                            let code_x = if digits > 0 { lno_x + 8.0 } else { bx + 8.0 };
                            rsx! {
                                g {
                                    rect {
                                        x: "{bx}",
                                        y: "{by}",
                                        width: "{bw}",
                                        height: "{bh}",
                                        rx: "6",
                                        fill: "{code_bg}",
                                        stroke: "{code_border}",
                                        stroke_width: "1",
                                    }
                                    if let Some(l) = lang {
                                        text {
                                            x: "{bx + bw - 8.0}",
                                            y: "{by + 11.5}",
                                            text_anchor: "end",
                                            font_size: "8.5",
                                            font_family: "ui-monospace, SFMono-Regular, Menlo, monospace",
                                            fill: "{muted_col}",
                                            "{l}"
                                        }
                                    }
                                    for (ly, line_txt, lno) in lines {
                                        if let Some(num) = lno {
                                            text {
                                                x: "{lno_x}",
                                                y: "{ly}",
                                                text_anchor: "end",
                                                font_size: "9.5",
                                                font_family: "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace",
                                                fill: "{muted_col}",
                                                opacity: "0.55",
                                                "{num}"
                                            }
                                        }
                                        text {
                                            x: "{code_x}",
                                            y: "{ly}",
                                            font_size: "9.8",
                                            font_family: "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace",
                                            style: "white-space: pre;",
                                            fill: "{text_col}",
                                            "{line_txt}"
                                        }
                                    }
                                }
                            }
                        }
                        NoteDrawItem::TableBox { x: tx, y: ty, w: tw, col_w, row_h, headers, rows } => {
                            let th = row_h * (1.0 + rows.len() as f64);
                            let col_count = headers.len().max(1);
                            rsx! {
                                g {
                                    rect {
                                        x: "{tx}",
                                        y: "{ty}",
                                        width: "{tw}",
                                        height: "{th}",
                                        rx: "4",
                                        fill: "none",
                                        stroke: "{divider_col}",
                                        stroke_width: "1",
                                    }
                                    rect {
                                        x: "{tx}",
                                        y: "{ty}",
                                        width: "{tw}",
                                        height: "{row_h}",
                                        fill: "{header_bg}",
                                    }
                                    for (ci, htxt) in headers.iter().enumerate() {
                                        text {
                                            x: "{tx + (ci as f64) * col_w + 6.0}",
                                            y: "{ty + row_h - 5.0}",
                                            font_size: "9.5",
                                            font_weight: "600",
                                            fill: "{text_col}",
                                            "{htxt}"
                                        }
                                    }
                                    for (ri, row) in rows.iter().enumerate() {
                                        {
                                            let ry = ty + ((ri + 1) as f64) * row_h;
                                            rsx! {
                                                line {
                                                    x1: "{tx}",
                                                    y1: "{ry}",
                                                    x2: "{tx + tw}",
                                                    y2: "{ry}",
                                                    stroke: "{divider_col}",
                                                    stroke_width: "0.8",
                                                }
                                                for (ci, ctxt) in row.iter().enumerate() {
                                                    text {
                                                        x: "{tx + (ci as f64) * col_w + 6.0}",
                                                        y: "{ry + row_h - 5.0}",
                                                        font_size: "9.5",
                                                        fill: "{muted_col}",
                                                        "{ctxt}"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    for ci in 1..col_count {
                                        line {
                                            x1: "{tx + (ci as f64) * col_w}",
                                            y1: "{ty}",
                                            x2: "{tx + (ci as f64) * col_w}",
                                            y2: "{ty + th}",
                                            stroke: "{divider_col}",
                                            stroke_width: "0.8",
                                        }
                                    }
                                }
                            }
                        }
                        NoteDrawItem::Rule { x1, x2, y: ry } => rsx! {
                            line {
                                x1: "{x1}",
                                y1: "{ry}",
                                x2: "{x2}",
                                y2: "{ry}",
                                stroke: "{divider_col}",
                                stroke_width: "1",
                            }
                        },
                        NoteDrawItem::MutedHint { x: hx, y: hy, text: htxt } => rsx! {
                            text {
                                x: "{hx}",
                                y: "{hy}",
                                font_size: "10.8",
                                font_style: "italic",
                                fill: "{muted_col}",
                                opacity: "0.78",
                                "{htxt}"
                            }
                        },
                        NoteDrawItem::CanvasBox { x: cx_box, y: cy_box, w: cw, h: ch, title: ctitle, doc: cdoc } => {
                            let box_bg = if dark { "rgba(9,9,11,0.72)" } else { "rgba(248,250,252,0.9)" };
                            let node_fill = if dark { "#1e293b" } else { "#e2e8f0" };
                            let node_stroke = if dark { "#475569" } else { "#94a3b8" };
                            let mut min_x = f64::MAX;
                            let mut min_y = f64::MAX;
                            let mut max_x = f64::MIN;
                            let mut max_y = f64::MIN;
                            for cn in &cdoc.nodes {
                                min_x = min_x.min(cn.x);
                                min_y = min_y.min(cn.y);
                                max_x = max_x.max(cn.x + cn.width.max(20.0));
                                max_y = max_y.max(cn.y + cn.height.max(20.0));
                            }
                            let (scale, ox, oy) = if cdoc.nodes.is_empty() || min_x == f64::MAX {
                                (1.0, cx_box + 8.0, cy_box + 24.0)
                            } else {
                                let bw = (max_x - min_x).max(120.0);
                                let bh = (max_y - min_y).max(80.0);
                                let pad = 10.0;
                                let s = ((cw - pad * 2.0) / bw).min((ch - 24.0 - pad * 2.0) / bh).clamp(0.08, 0.8);
                                let ox = cx_box + (cw - bw * s) * 0.5 - min_x * s;
                                let oy = cy_box + 22.0 + ((ch - 22.0) - bh * s) * 0.5 - min_y * s;
                                (s, ox, oy)
                            };
                            rsx! {
                                g {
                                    rect {
                                        x: "{cx_box}",
                                        y: "{cy_box}",
                                        width: "{cw}",
                                        height: "{ch}",
                                        rx: "6",
                                        ry: "6",
                                        fill: "{box_bg}",
                                        stroke: "{node_stroke}",
                                        stroke_width: "1",
                                    }
                                    text {
                                        x: "{cx_box + 8.0}",
                                        y: "{cy_box + 14.0}",
                                        font_size: "9.5",
                                        font_weight: "600",
                                        font_family: "ui-monospace, SFMono-Regular, Menlo, monospace",
                                        fill: "{accent}",
                                        "CANVAS · {ctitle} ({cdoc.nodes.len()})"
                                    }
                                    g { transform: "translate({ox:.2}, {oy:.2}) scale({scale:.4})",
                                        for ce in &cdoc.edges {
                                            if let Some((epath, _)) = mindvault_core::edge_svg_path(&cdoc, ce) {
                                                path { d: "{epath}", fill: "none", stroke: "{node_stroke}", stroke_width: "2.0" }
                                            }
                                        }
                                        for cn in &cdoc.nodes {
                                            rect {
                                                x: "{cn.x}",
                                                y: "{cn.y}",
                                                width: "{cn.width.max(12.0)}",
                                                height: "{cn.height.max(12.0)}",
                                                rx: "6",
                                                fill: "{node_fill}",
                                                stroke: "{node_stroke}",
                                                stroke_width: "1.5",
                                            }
                                        }
                                    }
                                }
                            }
                        },
                        NoteDrawItem::SchemaBox { x: sx, y: sy, w: sw, h: sh, schema } => {
                            let box_bg = if dark { "rgba(9,9,11,0.72)" } else { "rgba(248,250,252,0.9)" };
                            let tbl_bg = if dark { "#18181b" } else { "#ffffff" };
                            let tbl_hdr = if dark { "#27272a" } else { "#f1f5f9" };
                            let tbl_stroke = if dark { "#3f3f46" } else { "#cbd5e1" };
                            let card_w = 240.0_f64;
                            let hdr_h = 28.0_f64;
                            let row_h = 20.0_f64;
                            let mut min_x = f64::MAX;
                            let mut min_y = f64::MAX;
                            let mut max_x = f64::MIN;
                            let mut max_y = f64::MIN;
                            for t in &schema.tables {
                                let th = hdr_h + (t.columns.len().max(1) as f64) * row_h + 4.0;
                                min_x = min_x.min(t.x);
                                min_y = min_y.min(t.y);
                                max_x = max_x.max(t.x + card_w);
                                max_y = max_y.max(t.y + th);
                            }
                            let (scale, ox, oy) = if schema.tables.is_empty() || min_x == f64::MAX {
                                (1.0, sx + 8.0, sy + 24.0)
                            } else {
                                let bw = (max_x - min_x).max(120.0);
                                let bh = (max_y - min_y).max(80.0);
                                let pad = 10.0;
                                let s = ((sw - pad * 2.0) / bw).min((sh - 24.0 - pad * 2.0) / bh).clamp(0.18, 0.85);
                                let ox = sx + (sw - bw * s) * 0.5 - min_x * s;
                                let oy = sy + 22.0 + ((sh - 22.0) - bh * s) * 0.5 - min_y * s;
                                (s, ox, oy)
                            };
                            rsx! {
                                g {
                                    rect {
                                        x: "{sx}",
                                        y: "{sy}",
                                        width: "{sw}",
                                        height: "{sh}",
                                        rx: "6",
                                        ry: "6",
                                        fill: "{box_bg}",
                                        stroke: "{tbl_stroke}",
                                        stroke_width: "1",
                                    }
                                    text {
                                        x: "{sx + 8.0}",
                                        y: "{sy + 14.0}",
                                        font_size: "9.5",
                                        font_weight: "600",
                                        font_family: "ui-monospace, SFMono-Regular, Menlo, monospace",
                                        fill: "{accent}",
                                        "ERD · {schema.name} ({schema.engine.label()})"
                                    }
                                    g { transform: "translate({ox:.2}, {oy:.2}) scale({scale:.4})",
                                        for src_t in &schema.tables {
                                            for (ci, col) in src_t.columns.iter().enumerate() {
                                                if let Some(ref rt) = col.ref_table {
                                                    if let Some(dst_t) = schema.tables.iter().find(|t| t.name.eq_ignore_ascii_case(rt)) {
                                                        {
                                                            let dc = col.ref_column.as_ref().and_then(|rc| dst_t.columns.iter().position(|c| c.name.eq_ignore_ascii_case(rc))).unwrap_or(0);
                                                            let rsy = src_t.y + hdr_h + (ci as f64) * row_h + row_h * 0.5;
                                                            let rey = dst_t.y + hdr_h + (dc as f64) * row_h + row_h * 0.5;
                                                            let (rsx, rex) = if dst_t.x >= src_t.x { (src_t.x + card_w, dst_t.x) } else { (src_t.x, dst_t.x + card_w) };
                                                            let c1x = (rsx + rex) * 0.5;
                                                            let d = format!("M {rsx:.1} {rsy:.1} C {c1x:.1} {rsy:.1}, {c1x:.1} {rey:.1}, {rex:.1} {rey:.1}");
                                                            rsx! {
                                                                path { d: "{d}", fill: "none", stroke: "{src_t.color}", stroke_width: "2.2", opacity: "0.85" }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        for tbl in &schema.tables {
                                            {
                                                let th = hdr_h + (tbl.columns.len().max(1) as f64) * row_h + 4.0;
                                                rsx! {
                                                    g {
                                                        rect { x: "{tbl.x}", y: "{tbl.y}", width: "{card_w}", height: "{th}", rx: "6", fill: "{tbl_bg}", stroke: "{tbl_stroke}", stroke_width: "1.2" }
                                                        rect { x: "{tbl.x}", y: "{tbl.y}", width: "{card_w}", height: "{hdr_h}", rx: "6", fill: "{tbl_hdr}" }
                                                        rect { x: "{tbl.x}", y: "{tbl.y}", width: "{card_w}", height: "3", fill: "{tbl.color}" }
                                                        text { x: "{tbl.x + 10.0}", y: "{tbl.y + 18.0}", font_size: "11", font_weight: "600", font_family: "monospace", fill: "{text_col}", "{tbl.name}" }
                                                        for (ci, col) in tbl.columns.iter().enumerate() {
                                                            {
                                                                let ry = tbl.y + hdr_h + (ci as f64) * row_h;
                                                                rsx! {
                                                                    g {
                                                                        text { x: "{tbl.x + 10.0}", y: "{ry + 14.0}", font_size: "9.5", font_family: "monospace", fill: "{text_col}", "{col.name}" }
                                                                        text { x: "{tbl.x + card_w - 8.0}", y: "{ry + 14.0}", text_anchor: "end", font_size: "8.5", font_family: "monospace", fill: "{muted_col}", "{col.display_type(schema.engine)}" }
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
                        },
                    }
                    }
                }
                }

                // Visual SVG Scrollbar when content exceeds card height
                if max_scroll > 1.0 {
                    {
                        let track_x = x + w - 7.0;
                        let track_y = y + header_h + 6.0;
                        let track_h = (h - header_h - footer_h - 12.0).max(16.0);
                        let thumb_h = ((visible_h / (visible_h + max_scroll)) * track_h).clamp(16.0, track_h);
                        let thumb_y = track_y + (cur_scroll / max_scroll) * (track_h - thumb_h);
                        rsx! {
                            g {
                                rect {
                                    x: "{track_x}",
                                    y: "{track_y}",
                                    width: "3.5",
                                    height: "{track_h}",
                                    rx: "2",
                                    fill: "{divider_col}",
                                    opacity: "0.45",
                                }
                                rect {
                                    x: "{track_x}",
                                    y: "{thumb_y:.1}",
                                    width: "3.5",
                                    height: "{thumb_h:.1}",
                                    rx: "2",
                                    fill: "{accent}",
                                    opacity: if is_selected { "0.9" } else { "0.55" },
                                }
                            }
                        }
                    }
                }

                // Bottom fade indicator when note content overflows card height
                if has_overflow {
                    rect {
                        x: "{x}",
                        y: "{y + h - footer_h - 26.0}",
                        width: "{w}",
                        height: "26",
                        fill: "url(#{fade_id})",
                    }
                }

                // Footer metadata strip
                if footer_h > 0.0 {
                    rect {
                        x: "{x}",
                        y: "{y + h - footer_h}",
                        width: "{w}",
                        height: "{footer_h}",
                        fill: "{footer_bg}",
                    }
                    line {
                        x1: "{x}",
                        y1: "{y + h - footer_h}",
                        x2: "{x + w}",
                        y2: "{y + h - footer_h}",
                        stroke: "{divider_col}",
                        stroke_width: "1",
                    }
                    text {
                        x: "{x + 11.0}",
                        y: "{y + h - 7.5}",
                        font_size: "9.2",
                        font_family: "ui-monospace, SFMono-Regular, Menlo, monospace",
                        fill: "{muted_col}",
                        opacity: "0.85",
                        "{shown_path}"
                    }
                    if w >= 210.0 {
                        text {
                            x: "{x + w - 11.0}",
                            y: "{y + h - 7.5}",
                            text_anchor: "end",
                            font_size: "9",
                            fill: "{muted_col}",
                            opacity: "0.65",
                            "Click to open"
                        }
                    }
                }
            }
        }
    }
}

/// Natural mini-table metrics used to auto-fit any DB schema cleanly inside a canvas card.
const MINI_TBL_W: f64 = 196.0;
const MINI_TBL_HDR_H: f64 = 24.0;
const MINI_TBL_ROW_H: f64 = 17.5;
const MINI_TBL_MAX_COLS: usize = 9;
const MINI_COL_GAP: f64 = 42.0;
const MINI_ROW_GAP: f64 = 20.0;

struct LaidOutTable<'a> {
    idx: usize,
    table: &'a DbTable,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    col_layer: usize,
    shown_cols: usize,
    extra_cols: usize,
}

struct ErdRelation {
    d: String,
    sx: f64,
    sy: f64,
    src_dir: f64,
    ex: f64,
    ey: f64,
    dst_dir: f64,
    color: String,
}

fn mini_table_height(col_count: usize) -> (f64, usize, usize) {
    let shown = col_count.min(MINI_TBL_MAX_COLS);
    let extra = col_count.saturating_sub(shown);
    let rows = shown + usize::from(extra > 0);
    let h = MINI_TBL_HDR_H + (rows.max(1) as f64) * MINI_TBL_ROW_H + 5.0;
    (h, shown, extra)
}

fn short_type_label(col: &DbColumn, engine: DbEngine) -> String {
    let raw = col.display_type(engine);
    let mapped = match raw {
        "Schema.Types.ObjectId" => "ObjectId",
        "Schema.Types.Mixed" => "Mixed",
        "DOUBLE PRECISION" => "DOUBLE",
        other => other,
    };
    truncate_chars(mapped, 11)
}

/// Arrange tables into a clean dependency-aware left-to-right layered ERD inside natural diagram coordinates.
fn layout_erd_tables<'a>(tables: &'a [DbTable]) -> (Vec<LaidOutTable<'a>>, Vec<ErdRelation>, f64, f64) {
    if tables.is_empty() {
        return (Vec::new(), Vec::new(), 1.0, 1.0);
    }

    let name_to_idx: HashMap<String, usize> = tables
        .iter()
        .enumerate()
        .map(|(i, t)| (t.name.to_ascii_lowercase(), i))
        .collect();

    // Compute dependency layer: tables referenced by others sit further left (layer 0 = roots like `users`).
    let mut layer = vec![0usize; tables.len()];
    for _ in 0..tables.len().min(6) {
        let mut changed = false;
        for (i, tbl) in tables.iter().enumerate() {
            for col in &tbl.columns {
                if let Some(ref rt) = col.ref_table {
                    if let Some(&target_i) = name_to_idx.get(&rt.to_ascii_lowercase()) {
                        if target_i != i {
                            let desired = layer[target_i] + 1;
                            if desired > layer[i] && desired <= 3 {
                                layer[i] = desired;
                                changed = true;
                            }
                        }
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }

    // If all tables ended up in layer 0 (no FK links), flow into a balanced grid.
    let all_zero = layer.iter().all(|&l| l == 0);
    let cols_count = if all_zero {
        match tables.len() {
            1 => 1,
            2 => 2,
            3..=4 => 2,
            _ => 3,
        }
    } else {
        layer.iter().copied().max().unwrap_or(0) + 1
    };

    let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); cols_count];
    for (i, &l) in layer.iter().enumerate() {
        let bucket = if all_zero { i % cols_count } else { l.min(cols_count - 1) };
        buckets[bucket].push(i);
    }
    // Remove empty buckets
    buckets.retain(|b| !b.is_empty());

    let mut laid: Vec<LaidOutTable<'a>> = Vec::with_capacity(tables.len());
    let mut max_w = 0.0_f64;
    let mut max_h = 0.0_f64;

    for (bi, bucket) in buckets.iter().enumerate() {
        let bx = (bi as f64) * (MINI_TBL_W + MINI_COL_GAP);
        let mut by = 0.0_f64;
        for &ti in bucket {
            let tbl = &tables[ti];
            let (th, shown_cols, extra_cols) = mini_table_height(tbl.columns.len());
            max_w = max_w.max(bx + MINI_TBL_W);
            max_h = max_h.max(by + th);
            laid.push(LaidOutTable {
                idx: ti,
                table: tbl,
                x: bx,
                y: by,
                w: MINI_TBL_W,
                h: th,
                col_layer: bi,
                shown_cols,
                extra_cols,
            });
            by += th + MINI_ROW_GAP;
        }
    }

    // Center vertically each column bucket relative to total height for cleaner balance
    for bi in 0..buckets.len() {
        let col_bottom = laid
            .iter()
            .filter(|t| t.col_layer == bi)
            .map(|t| t.y + t.h)
            .fold(0.0_f64, f64::max);
        let offset = (max_h - col_bottom) * 0.5;
        if offset > 4.0 {
            for t in laid.iter_mut().filter(|t| t.col_layer == bi) {
                t.y += offset;
            }
        }
    }

    // Build lookup from table index -> position in `laid`
    let mut idx_to_laid = vec![0usize; tables.len()];
    for (li, lt) in laid.iter().enumerate() {
        idx_to_laid[lt.idx] = li;
    }

    // Generate smooth FK relationship curves with crow's-foot markers
    let mut relations = Vec::new();
    let mut loop_counts: HashMap<usize, usize> = HashMap::new();
    for src in &laid {
        for (ci, col) in src.table.columns.iter().enumerate() {
            let Some(ref rt) = col.ref_table else { continue };
            let Some(&dst_ti) = name_to_idx.get(&rt.to_ascii_lowercase()) else { continue };
            let dst = &laid[idx_to_laid[dst_ti]];
            let src_row = ci.min(src.shown_cols.saturating_sub(1));
            let dst_row = col
                .ref_column
                .as_deref()
                .and_then(|rc| {
                    dst.table
                        .columns
                        .iter()
                        .position(|c| c.name.eq_ignore_ascii_case(rc))
                })
                .unwrap_or(0)
                .min(dst.shown_cols.saturating_sub(1));

            let sy = src.y + MINI_TBL_HDR_H + (src_row as f64 + 0.5) * MINI_TBL_ROW_H;
            let ey = dst.y + MINI_TBL_HDR_H + (dst_row as f64 + 0.5) * MINI_TBL_ROW_H;

            let (sx, src_dir, ex, dst_dir, d) = if dst_ti == src.idx {
                // Self-referencing FK: neat staggered loop on the table's right edge
                let loop_idx = {
                    let e = loop_counts.entry(src.col_layer).or_insert(0);
                    let cur = *e;
                    *e += 1;
                    cur
                };
                let sx = src.x + src.w;
                let ex = dst.x + dst.w;
                let loop_x = sx + 20.0 + (loop_idx as f64) * 9.0;
                let y2 = if (sy - ey).abs() < 4.0 { ey + 10.0 } else { ey };
                max_w = max_w.max(loop_x + 6.0);
                (
                    sx,
                    1.0,
                    ex,
                    1.0,
                    format!(
                        "M {sx:.1} {sy:.1} C {loop_x:.1} {sy:.1}, {loop_x:.1} {y2:.1}, {ex:.1} {y2:.1}"
                    ),
                )
            } else if src.col_layer > dst.col_layer {
                let sx = src.x;
                let ex = dst.x + dst.w;
                let bend = ((sx - ex).abs() * 0.5).max(20.0);
                (
                    sx,
                    -1.0,
                    ex,
                    1.0,
                    format!(
                        "M {sx:.1} {sy:.1} C {c1x:.1} {sy:.1}, {c2x:.1} {ey:.1}, {ex:.1} {ey:.1}",
                        c1x = sx - bend,
                        c2x = ex + bend
                    ),
                )
            } else if src.col_layer < dst.col_layer {
                let sx = src.x + src.w;
                let ex = dst.x;
                let bend = ((ex - sx).abs() * 0.5).max(20.0);
                (
                    sx,
                    1.0,
                    ex,
                    -1.0,
                    format!(
                        "M {sx:.1} {sy:.1} C {c1x:.1} {sy:.1}, {c2x:.1} {ey:.1}, {ex:.1} {ey:.1}",
                        c1x = sx + bend,
                        c2x = ex - bend
                    ),
                )
            } else {
                // Same column stack: stagger along the right edge so multiple loops never collide
                let loop_idx = {
                    let e = loop_counts.entry(src.col_layer).or_insert(0);
                    let cur = *e;
                    *e += 1;
                    cur
                };
                let sx = src.x + src.w;
                let ex = dst.x + dst.w;
                let loop_x = sx + 20.0 + (loop_idx as f64) * 9.0;
                max_w = max_w.max(loop_x + 6.0);
                (
                    sx,
                    1.0,
                    ex,
                    1.0,
                    format!(
                        "M {sx:.1} {sy:.1} C {loop_x:.1} {sy:.1}, {loop_x:.1} {ey:.1}, {ex:.1} {ey:.1}"
                    ),
                )
            };

            relations.push(ErdRelation {
                d,
                sx,
                sy,
                src_dir,
                ex,
                ey,
                dst_dir,
                color: dst.table.color.clone(),
            });
        }
    }

    (laid, relations, max_w.max(1.0), max_h.max(1.0))
}

/// Render a rich visual ERD diagram card for a `CanvasNodeKind::Schema` node.
#[component]
pub fn SchemaCardNode(
    node: CanvasNode,
    title: String,
    engine: String,
    code: String,
    is_selected: bool,
    dark: bool,
    figma_blue: String,
) -> Element {
    let x = node.x;
    let y = node.y;
    let w = node.width.max(140.0);
    let h = node.height.max(100.0);
    let radius = node.border_radius.unwrap_or(10.0).min(16.0);
    let stroke_w = if is_selected { node.border_width.max(1.8) } else { node.border_width.max(1.0) };
    let clip_id = format!("canvas-erd-clip-{}", safe_svg_id(&node.id));

    let (fill_col, border_col, text_col, muted_col, divider_col) =
        card_palette(&node, is_selected, dark, &figma_blue);

    let db_engine = match engine.to_ascii_lowercase().as_str() {
        "sql" | "sqlite" => DbEngine::Sql,
        "mongodb" | "mongo" => DbEngine::MongoDb,
        _ => DbEngine::Postgres,
    };
    let (engine_label, engine_accent, engine_bg) = match db_engine {
        DbEngine::Postgres => (
            "POSTGRES",
            if dark { "#38bdf8" } else { "#0284c7" },
            if dark { "rgba(56,189,248,0.16)" } else { "rgba(2,132,199,0.10)" },
        ),
        DbEngine::Sql => (
            "SQL",
            if dark { "#818cf8" } else { "#4f46e5" },
            if dark { "rgba(129,140,248,0.16)" } else { "rgba(79,70,229,0.10)" },
        ),
        DbEngine::MongoDb => (
            "MONGODB",
            if dark { "#34d399" } else { "#059669" },
            if dark { "rgba(52,211,153,0.16)" } else { "rgba(5,150,105,0.10)" },
        ),
    };

    let board_bg = if dark { "#0f1117" } else { "#f4f6fa" };
    let tbl_bg = if dark { "#181b23" } else { "#ffffff" };
    let tbl_hdr_bg = if dark { "#1f2430" } else { "#f1f5f9" };
    let tbl_border = if dark { "#2e3444" } else { "#cbd5e1" };
    let tbl_zebra = if dark { "rgba(255,255,255,0.02)" } else { "rgba(15,23,42,0.025)" };
    let header_bg = if dark { "rgba(255,255,255,0.035)" } else { "rgba(0,0,0,0.028)" };
    let footer_bg = if dark { "rgba(255,255,255,0.02)" } else { "rgba(0,0,0,0.018)" };

    // Cache parsed schema by (title, engine, code) so pan/zoom/drag never re-parses SQL/Mongoose.
    let schema_key = (title.clone(), engine.clone(), code.clone());
    let mut schema_cache = use_signal(|| Option::<((String, String, String), DbSchemaDocument)>::None);
    let parsed = {
        let hit = schema_cache
            .peek()
            .as_ref()
            .filter(|(k, _)| *k == schema_key)
            .map(|(_, doc)| doc.clone());
        if let Some(doc) = hit {
            doc
        } else {
            let parsed_doc = DbSchemaDocument {
                name: title.clone(),
                engine: db_engine,
                tables: Vec::new(),
            };
            let doc = parsed_doc.parse_from_code(&code).document;
            schema_cache.set(Some((schema_key, doc.clone())));
            doc
        }
    };

    let table_count = parsed.tables.len();
    let total_cols: usize = parsed.tables.iter().map(|t| t.columns.len()).sum();
    let rel_count: usize = parsed
        .tables
        .iter()
        .flat_map(|t| t.columns.iter())
        .filter(|c| c.ref_table.is_some())
        .count();
    let noun = if db_engine == DbEngine::MongoDb { "coll" } else { "tbl" };

    let header_h = 34.0_f64;
    let footer_h = if h >= 128.0 { 22.0 } else { 0.0 };
    let body_x = x + 10.0;
    let body_y = y + header_h + 10.0;
    let body_w = (w - 20.0).max(40.0);
    let body_h = (h - header_h - footer_h - 20.0).max(40.0);

    let (laid_tables, relations, nat_w, nat_h) = layout_erd_tables(&parsed.tables);
    let scale = (body_w / nat_w).min(body_h / nat_h).clamp(0.1, 1.0);
    let offset_x = body_x + (body_w - nat_w * scale) * 0.5;
    let offset_y = body_y + (body_h - nat_h * scale) * 0.5;

    let eng_badge_w = (engine_label.len() as f64) * 5.8 + 12.0;
    let top_stats = if w >= 360.0 {
        format!("{table_count} {noun} · {total_cols} cols · {rel_count} FKs")
    } else if w >= 290.0 {
        format!("{table_count} {noun} · {rel_count} FK")
    } else {
        String::new()
    };
    let stats_reserve = if top_stats.is_empty() {
        12.0
    } else {
        (top_stats.len() as f64) * 5.7 + 20.0
    };
    let title_max_chars = ((w - eng_badge_w - stats_reserve - 46.0) / 7.1).max(4.0) as usize;
    let shown_title = truncate_chars(&title, title_max_chars);

    let footer_stats = format!(
        "{table_count} {} · {total_cols} {} · {rel_count} {}",
        if db_engine == DbEngine::MongoDb {
            if table_count == 1 { "collection" } else { "collections" }
        } else if table_count == 1 {
            "table"
        } else {
            "tables"
        },
        if db_engine == DbEngine::MongoDb { "fields" } else { "columns" },
        if rel_count == 1 { "relation" } else { "relations" },
    );

    rsx! {
        g {
            defs {
                clipPath { id: "{clip_id}",
                    rect {
                        x: "{x}",
                        y: "{y}",
                        width: "{w}",
                        height: "{h}",
                        rx: "{radius}",
                        ry: "{radius}",
                    }
                }
            }

            // Outer card container
            rect {
                x: "{x}",
                y: "{y}",
                width: "{w}",
                height: "{h}",
                rx: "{radius}",
                ry: "{radius}",
                fill: "{board_bg}",
                stroke: "{border_col}",
                stroke_width: "{stroke_w}",
            }

            g { clip_path: "url(#{clip_id})", pointer_events: "none",
                // Header chrome
                rect {
                    x: "{x}",
                    y: "{y}",
                    width: "{w}",
                    height: "{header_h}",
                    fill: "{fill_col}",
                }
                rect {
                    x: "{x}",
                    y: "{y}",
                    width: "{w}",
                    height: "{header_h}",
                    fill: "{header_bg}",
                }
                rect {
                    x: "{x}",
                    y: "{y}",
                    width: "{w}",
                    height: "2.5",
                    fill: "{engine_accent}",
                }
                line {
                    x1: "{x}",
                    y1: "{y + header_h}",
                    x2: "{x + w}",
                    y2: "{y + header_h}",
                    stroke: "{divider_col}",
                    stroke_width: "1",
                }

                // Minimal database cylinder icon
                g { transform: "translate({x + 11.0}, {y + 10.5})",
                    ellipse {
                        cx: "6",
                        cy: "2.8",
                        rx: "5.2",
                        ry: "2.1",
                        fill: "none",
                        stroke: "{engine_accent}",
                        stroke_width: "1.3",
                    }
                    path {
                        d: "M 0.8 2.8 L 0.8 11.2 A 5.2 2.1 0 0 0 11.2 11.2 L 11.2 2.8",
                        fill: "none",
                        stroke: "{engine_accent}",
                        stroke_width: "1.3",
                    }
                    path {
                        d: "M 0.8 7.0 A 5.2 2.1 0 0 0 11.2 7.0",
                        fill: "none",
                        stroke: "{engine_accent}",
                        stroke_width: "1.1",
                        opacity: "0.75",
                    }
                }

                // Schema title
                text {
                    x: "{x + 28.0}",
                    y: "{y + 21.5}",
                    font_size: "12",
                    font_weight: "600",
                    fill: "{text_col}",
                    "{shown_title}"
                }

                // Engine pill badge
                {
                    let title_w = (shown_title.chars().count() as f64) * 7.0 + 10.0;
                    let pill_x = (x + 28.0 + title_w).min(x + w - stats_reserve - eng_badge_w - 4.0).max(x + 28.0);
                    rsx! {
                        rect {
                            x: "{pill_x}",
                            y: "{y + 9.0}",
                            width: "{eng_badge_w}",
                            height: "17",
                            rx: "4",
                            fill: "{engine_bg}",
                        }
                        text {
                            x: "{pill_x + eng_badge_w * 0.5}",
                            y: "{y + 20.5}",
                            text_anchor: "middle",
                            font_size: "8.5",
                            font_weight: "700",
                            font_family: "ui-monospace, SFMono-Regular, Menlo, monospace",
                            fill: "{engine_accent}",
                            "{engine_label}"
                        }
                    }
                }

                // Top-right counts
                if !top_stats.is_empty() {
                    text {
                        x: "{x + w - 12.0}",
                        y: "{y + 21.0}",
                        text_anchor: "end",
                        font_size: "9.5",
                        font_family: "ui-monospace, SFMono-Regular, Menlo, monospace",
                        fill: "{muted_col}",
                        "{top_stats}"
                    }
                }

                // ERD Diagram Content
                if parsed.tables.is_empty() {
                    text {
                        x: "{x + w * 0.5}",
                        y: "{body_y + body_h * 0.5 - 4.0}",
                        text_anchor: "middle",
                        font_size: "11.5",
                        font_weight: "500",
                        fill: "{muted_col}",
                        "No tables defined yet"
                    }
                    text {
                        x: "{x + w * 0.5}",
                        y: "{body_y + body_h * 0.5 + 14.0}",
                        text_anchor: "middle",
                        font_size: "10",
                        fill: "{muted_col}",
                        opacity: "0.7",
                        "Click to open DB Builder"
                    }
                } else {
                    g { transform: "translate({offset_x:.2}, {offset_y:.2}) scale({scale:.4})",
                        // Relationship lines drawn underneath table cards
                        for rel in relations {
                            {
                                let cx = rel.sx + rel.src_dir * 7.5;
                                let tx = rel.ex + rel.dst_dir * 6.0;
                                rsx! {
                                    g { opacity: "0.9",
                                        path {
                                            d: "{rel.d}",
                                            fill: "none",
                                            stroke: "{rel.color}",
                                            stroke_width: "1.8",
                                        }
                                        // Crow's-foot (many) marker at FK source
                                        line {
                                            x1: "{rel.sx}",
                                            y1: "{rel.sy}",
                                            x2: "{cx}",
                                            y2: "{rel.sy - 4.5}",
                                            stroke: "{rel.color}",
                                            stroke_width: "1.5",
                                        }
                                        line {
                                            x1: "{rel.sx}",
                                            y1: "{rel.sy}",
                                            x2: "{cx}",
                                            y2: "{rel.sy + 4.5}",
                                            stroke: "{rel.color}",
                                            stroke_width: "1.5",
                                        }
                                        // One-side tick + dot at PK target
                                        line {
                                            x1: "{tx}",
                                            y1: "{rel.ey - 4.5}",
                                            x2: "{tx}",
                                            y2: "{rel.ey + 4.5}",
                                            stroke: "{rel.color}",
                                            stroke_width: "1.5",
                                        }
                                        circle {
                                            cx: "{rel.ex}",
                                            cy: "{rel.ey}",
                                            r: "3.0",
                                            fill: "{rel.color}",
                                        }
                                    }
                                }
                            }
                        }

                        // Individual ERD Table Cards
                        for lt in laid_tables {
                            {
                                let tx = lt.x;
                                let ty = lt.y;
                                let tw = lt.w;
                                let th = lt.h;
                                let tcol = if lt.table.color.trim().is_empty() {
                                    engine_accent
                                } else {
                                    lt.table.color.as_str()
                                };
                                let tname = truncate_chars(&lt.table.name, 16);
                                let col_cnt_lbl = format!("{}", lt.table.columns.len());
                                rsx! {
                                    g {
                                        // Table body
                                        rect {
                                            x: "{tx}",
                                            y: "{ty}",
                                            width: "{tw}",
                                            height: "{th}",
                                            rx: "6",
                                            ry: "6",
                                            fill: "{tbl_bg}",
                                            stroke: "{tbl_border}",
                                            stroke_width: "1.2",
                                        }
                                        // Table header band
                                        rect {
                                            x: "{tx + 0.6}",
                                            y: "{ty + 0.6}",
                                            width: "{tw - 1.2}",
                                            height: "{MINI_TBL_HDR_H}",
                                            rx: "5.4",
                                            fill: "{tbl_hdr_bg}",
                                        }
                                        rect {
                                            x: "{tx + 0.6}",
                                            y: "{ty + MINI_TBL_HDR_H - 5.0}",
                                            width: "{tw - 1.2}",
                                            height: "5.0",
                                            fill: "{tbl_hdr_bg}",
                                        }
                                        // Colored top stripe
                                        rect {
                                            x: "{tx + 0.6}",
                                            y: "{ty + 0.6}",
                                            width: "{tw - 1.2}",
                                            height: "3",
                                            rx: "1.5",
                                            fill: "{tcol}",
                                        }
                                        line {
                                            x1: "{tx}",
                                            y1: "{ty + MINI_TBL_HDR_H}",
                                            x2: "{tx + tw}",
                                            y2: "{ty + MINI_TBL_HDR_H}",
                                            stroke: "{tbl_border}",
                                            stroke_width: "1",
                                        }
                                        circle {
                                            cx: "{tx + 10.0}",
                                            cy: "{ty + 13.0}",
                                            r: "3.0",
                                            fill: "{tcol}",
                                        }
                                        text {
                                            x: "{tx + 18.0}",
                                            y: "{ty + 16.5}",
                                            font_size: "10.5",
                                            font_weight: "700",
                                            font_family: "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace",
                                            fill: "{text_col}",
                                            "{tname}"
                                        }
                                        text {
                                            x: "{tx + tw - 8.0}",
                                            y: "{ty + 16.0}",
                                            text_anchor: "end",
                                            font_size: "8.5",
                                            font_family: "ui-monospace, SFMono-Regular, Menlo, monospace",
                                            fill: "{muted_col}",
                                            "{col_cnt_lbl}"
                                        }

                                        // Column rows
                                        for (ci, col) in lt.table.columns.iter().take(lt.shown_cols).enumerate() {
                                            {
                                                let ry = ty + MINI_TBL_HDR_H + (ci as f64) * MINI_TBL_ROW_H;
                                                let is_pk = col.primary_key;
                                                let is_fk = col.ref_table.is_some();
                                                let is_uq = col.unique;
                                                let cname_max: usize = if is_pk || is_fk || is_uq { 12 } else { 13 };
                                                let cname = if col.nullable && !is_pk {
                                                    format!("{}?", truncate_chars(&col.name, cname_max.saturating_sub(1)))
                                                } else {
                                                    truncate_chars(&col.name, cname_max)
                                                };
                                                let ctype = short_type_label(col, db_engine);
                                                rsx! {
                                                    if ci % 2 == 1 {
                                                        rect {
                                                            x: "{tx + 0.8}",
                                                            y: "{ry}",
                                                            width: "{tw - 1.6}",
                                                            height: "{MINI_TBL_ROW_H}",
                                                            fill: "{tbl_zebra}",
                                                        }
                                                    }
                                                    if ci > 0 {
                                                        line {
                                                            x1: "{tx + 0.8}",
                                                            y1: "{ry}",
                                                            x2: "{tx + tw - 0.8}",
                                                            y2: "{ry}",
                                                            stroke: "{divider_col}",
                                                            stroke_width: "0.7",
                                                        }
                                                    }
                                                    // Key indicator badge (PK / FK / UQ / dot)
                                                    if is_pk {
                                                        rect {
                                                            x: "{tx + 6.0}",
                                                            y: "{ry + 3.2}",
                                                            width: "18",
                                                            height: "11",
                                                            rx: "2.5",
                                                            fill: "rgba(245,158,11,0.20)",
                                                        }
                                                        text {
                                                            x: "{tx + 15.0}",
                                                            y: "{ry + 11.4}",
                                                            text_anchor: "middle",
                                                            font_size: "7.2",
                                                            font_weight: "700",
                                                            font_family: "ui-monospace, SFMono-Regular, Menlo, monospace",
                                                            fill: if dark { "#fbbf24" } else { "#b45309" },
                                                            "PK"
                                                        }
                                                    } else if is_fk {
                                                        rect {
                                                            x: "{tx + 6.0}",
                                                            y: "{ry + 3.2}",
                                                            width: "18",
                                                            height: "11",
                                                            rx: "2.5",
                                                            fill: "rgba(56,189,248,0.20)",
                                                        }
                                                        text {
                                                            x: "{tx + 15.0}",
                                                            y: "{ry + 11.4}",
                                                            text_anchor: "middle",
                                                            font_size: "7.2",
                                                            font_weight: "700",
                                                            font_family: "ui-monospace, SFMono-Regular, Menlo, monospace",
                                                            fill: if dark { "#38bdf8" } else { "#0369a1" },
                                                            "FK"
                                                        }
                                                    } else if is_uq {
                                                        rect {
                                                            x: "{tx + 6.0}",
                                                            y: "{ry + 3.2}",
                                                            width: "18",
                                                            height: "11",
                                                            rx: "2.5",
                                                            fill: "rgba(167,139,250,0.20)",
                                                        }
                                                        text {
                                                            x: "{tx + 15.0}",
                                                            y: "{ry + 11.4}",
                                                            text_anchor: "middle",
                                                            font_size: "7.2",
                                                            font_weight: "700",
                                                            font_family: "ui-monospace, SFMono-Regular, Menlo, monospace",
                                                            fill: if dark { "#a78bfa" } else { "#6d28d9" },
                                                            "UQ"
                                                        }
                                                    } else {
                                                        circle {
                                                            cx: "{tx + 15.0}",
                                                            cy: "{ry + MINI_TBL_ROW_H * 0.5}",
                                                            r: "1.6",
                                                            fill: "{muted_col}",
                                                            opacity: "0.45",
                                                        }
                                                    }
                                                    // Column name
                                                    text {
                                                        x: "{tx + 29.0}",
                                                        y: "{ry + 12.2}",
                                                        font_size: "9.3",
                                                        font_weight: if is_pk { "600" } else { "400" },
                                                        font_family: "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace",
                                                        fill: if col.nullable && !is_pk { "{muted_col}" } else { "{text_col}" },
                                                        "{cname}"
                                                    }
                                                    // Column type (right aligned)
                                                    text {
                                                        x: "{tx + tw - 7.0}",
                                                        y: "{ry + 12.0}",
                                                        text_anchor: "end",
                                                        font_size: "8.2",
                                                        font_family: "ui-monospace, SFMono-Regular, Menlo, monospace",
                                                        fill: "{muted_col}",
                                                        opacity: "0.85",
                                                        "{ctype}"
                                                    }
                                                }
                                            }
                                        }
                                        if lt.extra_cols > 0 {
                                            {
                                                let ry = ty + MINI_TBL_HDR_H + (lt.shown_cols as f64) * MINI_TBL_ROW_H;
                                                rsx! {
                                                    text {
                                                        x: "{tx + 29.0}",
                                                        y: "{ry + 12.0}",
                                                        font_size: "8.5",
                                                        font_style: "italic",
                                                        fill: "{muted_col}",
                                                        "+{lt.extra_cols} more…"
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

                // Footer strip
                if footer_h > 0.0 {
                    rect {
                        x: "{x}",
                        y: "{y + h - footer_h}",
                        width: "{w}",
                        height: "{footer_h}",
                        fill: "{fill_col}",
                    }
                    rect {
                        x: "{x}",
                        y: "{y + h - footer_h}",
                        width: "{w}",
                        height: "{footer_h}",
                        fill: "{footer_bg}",
                    }
                    line {
                        x1: "{x}",
                        y1: "{y + h - footer_h}",
                        x2: "{x + w}",
                        y2: "{y + h - footer_h}",
                        stroke: "{divider_col}",
                        stroke_width: "1",
                    }
                    text {
                        x: "{x + 11.0}",
                        y: "{y + h - 7.5}",
                        font_size: "9.2",
                        font_family: "ui-monospace, SFMono-Regular, Menlo, monospace",
                        fill: "{muted_col}",
                        opacity: "0.85",
                        "{footer_stats}"
                    }
                    if w >= 280.0 {
                        text {
                            x: "{x + w - 11.0}",
                            y: "{y + h - 7.5}",
                            text_anchor: "end",
                            font_size: "9",
                            fill: "{muted_col}",
                            opacity: "0.65",
                            "Click to edit"
                        }
                    }
                }
            }
        }
    }
}
