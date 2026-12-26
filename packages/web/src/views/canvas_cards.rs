use std::collections::HashMap;

use dioxus::prelude::*;
use mindvault_core::db_builder::{DbColumn, DbEngine, DbSchemaDocument};
use mindvault_core::{
    parse_document_blocks, BlockKind, CanvasColor, CanvasNode, DocumentKind, InlineSpan,
};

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

fn truncate_chars(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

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

fn card_palette(
    node: &CanvasNode,
    is_selected: bool,
    dark: bool,
    figma_blue: &str,
) -> (String, String, String, String, String) {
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

fn spans_plain(spans: &[InlineSpan]) -> String {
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

/// Rich formatted Note Card for `CanvasNodeKind::File` in Orynthia Web.
#[component]
pub fn WebNoteCardNode(
    node: CanvasNode,
    file: String,
    raw_content: Option<String>,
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
    let clip_id = format!("web-note-clip-{}", safe_svg_id(&node.id));

    let (fill_col, border_col, text_col, muted_col, divider_col) =
        card_palette(&node, is_selected, dark, &figma_blue);
    let (accent, badge_bg) = accent_for_color(node.color, dark);
    let header_bg = if dark { "rgba(255,255,255,0.035)" } else { "rgba(0,0,0,0.028)" };
    let footer_bg = if dark { "rgba(255,255,255,0.02)" } else { "rgba(0,0,0,0.018)" };

    let doc_kind = DocumentKind::from_path(std::path::Path::new(&file)).unwrap_or(DocumentKind::Markdown);
    let kind_badge = doc_kind.badge_label();
    let stem = std::path::Path::new(&file)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&file)
        .to_string();

    let header_h = 34.0_f64;
    let footer_h = if h >= 122.0 { 22.0 } else { 0.0 };
    let body_top = y + header_h + 10.0;
    let body_bottom = y + h - footer_h - 8.0;
    let pad_x = 13.0_f64;
    let max_chars = ((w - pad_x * 2.0) / 6.3).max(12.0) as usize;

    let mut display_title = stem;
    let mut lines: Vec<(f64, String, bool, bool)> = Vec::new();
    let mut word_count = 0usize;

    if let Some(raw) = raw_content {
        word_count = raw.split_whitespace().count();
        let blocks = parse_document_blocks(doc_kind, &raw);
        let mut cy = body_top;
        for b in blocks {
            if cy + 12.0 > body_bottom {
                break;
            }
            match b.kind {
                BlockKind::Frontmatter { entries } => {
                    for e in entries {
                        if e.key.eq_ignore_ascii_case("title") && !e.value.trim().is_empty() {
                            display_title = e.value.trim().to_string();
                        }
                    }
                }
                BlockKind::Heading { level, text } => {
                    lines.push((cy + 12.0, truncate_chars(text.trim(), max_chars), true, false));
                    cy += if level == 1 { 22.0 } else { 18.0 };
                }
                BlockKind::Paragraph { spans } => {
                    let txt = spans_plain(&spans);
                    lines.push((cy + 11.0, truncate_chars(&txt, max_chars), false, false));
                    cy += 17.0;
                }
                BlockKind::List { items, .. } => {
                    for item in items.iter().take(4) {
                        if cy + 12.0 > body_bottom {
                            break;
                        }
                        let prefix = match item.checked {
                            Some(true) => "☑ ",
                            Some(false) => "☐ ",
                            None => "• ",
                        };
                        let txt = format!("{prefix}{}", spans_plain(&item.spans));
                        lines.push((cy + 11.0, truncate_chars(&txt, max_chars), false, false));
                        cy += 16.0;
                    }
                }
                BlockKind::Blockquote { text } | BlockKind::Callout { body: text, .. } => {
                    lines.push((cy + 11.0, truncate_chars(&text, max_chars), false, true));
                    cy += 17.0;
                }
                _ => {}
            }
        }
        if lines.is_empty() {
            lines.push((body_top + 14.0, "Empty note — click to write".to_string(), false, true));
        }
    } else {
        lines.push((body_top + 14.0, "Click to open note".to_string(), false, true));
    }

    let badge_w = ((kind_badge.len() as f64) * 6.0 + 12.0).max(26.0);
    let shown_title = truncate_chars(&display_title, ((w - badge_w - 60.0) / 6.7).max(6.0) as usize);
    let shown_path = truncate_chars(&file, ((w - 110.0) / 5.7).max(8.0) as usize);

    rsx! {
        g {
            defs {
                clipPath { id: "{clip_id}",
                    rect { x: "{x}", y: "{y}", width: "{w}", height: "{h}", rx: "{radius}", ry: "{radius}" }
                }
            }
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
            g { clip_path: "url(#{clip_id})", pointer_events: "none",
                rect { x: "{x}", y: "{y}", width: "{w}", height: "{header_h}", fill: "{header_bg}" }
                rect { x: "{x}", y: "{y}", width: "{w}", height: "2.5", fill: "{accent}" }
                line { x1: "{x}", y1: "{y + header_h}", x2: "{x + w}", y2: "{y + header_h}", stroke: "{divider_col}", stroke_width: "1" }
                rect { x: "{x + 11.0}", y: "{y + 9.0}", width: "{badge_w}", height: "17", rx: "4", fill: "{badge_bg}" }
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
                text { x: "{x + 11.0 + badge_w + 8.0}", y: "{y + 21.5}", font_size: "12", font_weight: "600", fill: "{text_col}", "{shown_title}" }
                if word_count > 0 {
                    text {
                        x: "{x + w - 12.0}",
                        y: "{y + 21.0}",
                        text_anchor: "end",
                        font_size: "9.5",
                        font_family: "monospace",
                        fill: "{muted_col}",
                        "{word_count}w"
                    }
                }
                for (ly, txt, is_bold, is_muted) in lines {
                    text {
                        x: "{x + pad_x}",
                        y: "{ly}",
                        font_size: if is_bold { "12.5" } else { "11" },
                        font_weight: if is_bold { "700" } else { "400" },
                        font_style: if is_muted { "italic" } else { "normal" },
                        fill: if is_muted { "{muted_col}" } else { "{text_col}" },
                        "{txt}"
                    }
                }
                if footer_h > 0.0 {
                    rect { x: "{x}", y: "{y + h - footer_h}", width: "{w}", height: "{footer_h}", fill: "{footer_bg}" }
                    line { x1: "{x}", y1: "{y + h - footer_h}", x2: "{x + w}", y2: "{y + h - footer_h}", stroke: "{divider_col}", stroke_width: "1" }
                    text { x: "{x + 11.0}", y: "{y + h - 7.5}", font_size: "9.2", font_family: "monospace", fill: "{muted_col}", "{shown_path}" }
                    if w >= 210.0 {
                        text { x: "{x + w - 11.0}", y: "{y + h - 7.5}", text_anchor: "end", font_size: "9", fill: "{muted_col}", opacity: "0.7", "Click to open" }
                    }
                }
            }
        }
    }
}

const MINI_TBL_W: f64 = 192.0;
const MINI_TBL_HDR_H: f64 = 24.0;
const MINI_TBL_ROW_H: f64 = 17.5;

fn short_type(col: &DbColumn, engine: DbEngine) -> String {
    truncate_chars(col.display_type(engine), 11)
}

/// Visual ERD Card for `CanvasNodeKind::Schema` in Orynthia Web.
#[component]
pub fn WebSchemaCardNode(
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
    let clip_id = format!("web-erd-clip-{}", safe_svg_id(&node.id));

    let (fill_col, border_col, text_col, muted_col, divider_col) =
        card_palette(&node, is_selected, dark, &figma_blue);

    let db_engine = match engine.to_ascii_lowercase().as_str() {
        "sql" | "sqlite" => DbEngine::Sql,
        "mongodb" | "mongo" => DbEngine::MongoDb,
        _ => DbEngine::Postgres,
    };
    let (eng_label, eng_accent, eng_bg) = match db_engine {
        DbEngine::Postgres => ("POSTGRES", if dark { "#38bdf8" } else { "#0284c7" }, "rgba(56,189,248,0.16)"),
        DbEngine::Sql => ("SQL", if dark { "#818cf8" } else { "#4f46e5" }, "rgba(129,140,248,0.16)"),
        DbEngine::MongoDb => ("MONGODB", if dark { "#34d399" } else { "#059669" }, "rgba(52,211,153,0.16)"),
    };

    let board_bg = if dark { "#0f1117" } else { "#f4f6fa" };
    let tbl_bg = if dark { "#181b23" } else { "#ffffff" };
    let tbl_hdr_bg = if dark { "#1f2430" } else { "#f1f5f9" };
    let tbl_border = if dark { "#2e3444" } else { "#cbd5e1" };
    let header_bg = if dark { "rgba(255,255,255,0.035)" } else { "rgba(0,0,0,0.028)" };
    let footer_bg = if dark { "rgba(255,255,255,0.02)" } else { "rgba(0,0,0,0.018)" };

    let parsed = DbSchemaDocument {
        name: title.clone(),
        engine: db_engine,
        tables: Vec::new(),
    }
    .parse_from_code(&code)
    .document;

    let header_h = 34.0_f64;
    let footer_h = if h >= 128.0 { 22.0 } else { 0.0 };
    let body_x = x + 10.0;
    let body_y = y + header_h + 10.0;
    let body_w = (w - 20.0).max(40.0);
    let body_h = (h - header_h - footer_h - 20.0).max(40.0);

    // Simple 2-column or dependency-aware layout
    let name_to_idx: HashMap<String, usize> = parsed
        .tables
        .iter()
        .enumerate()
        .map(|(i, t)| (t.name.to_ascii_lowercase(), i))
        .collect();
    let mut layer = vec![0usize; parsed.tables.len()];
    for _ in 0..parsed.tables.len().min(5) {
        for (i, t) in parsed.tables.iter().enumerate() {
            for c in &t.columns {
                if let Some(ref rt) = c.ref_table {
                    if let Some(&ti) = name_to_idx.get(&rt.to_ascii_lowercase()) {
                        if ti != i {
                            layer[i] = layer[i].max((layer[ti] + 1).min(3));
                        }
                    }
                }
            }
        }
    }
    let cols_count = (layer.iter().copied().max().unwrap_or(0) + 1).max(1);
    let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); cols_count];
    for (i, &l) in layer.iter().enumerate() {
        buckets[l.min(cols_count - 1)].push(i);
    }
    buckets.retain(|b| !b.is_empty());

    let mut positions: HashMap<usize, (f64, f64, f64, usize)> = HashMap::new();
    let mut nat_w = 1.0_f64;
    let mut nat_h = 1.0_f64;
    for (bi, bucket) in buckets.iter().enumerate() {
        let bx = (bi as f64) * (MINI_TBL_W + 40.0);
        let mut by = 0.0_f64;
        for &ti in bucket {
            let shown = parsed.tables[ti].columns.len().min(8);
            let th = MINI_TBL_HDR_H + (shown.max(1) as f64) * MINI_TBL_ROW_H + 5.0;
            positions.insert(ti, (bx, by, th, shown));
            nat_w = nat_w.max(bx + MINI_TBL_W);
            nat_h = nat_h.max(by + th);
            by += th + 18.0;
        }
    }

    let scale = (body_w / nat_w).min(body_h / nat_h).clamp(0.1, 1.0);
    let offset_x = body_x + (body_w - nat_w * scale) * 0.5;
    let offset_y = body_y + (body_h - nat_h * scale) * 0.5;

    let table_count = parsed.tables.len();
    let total_cols: usize = parsed.tables.iter().map(|t| t.columns.len()).sum();
    let rel_count: usize = parsed
        .tables
        .iter()
        .flat_map(|t| t.columns.iter())
        .filter(|c| c.ref_table.is_some())
        .count();

    let mut curves: Vec<(String, String)> = Vec::new();
    for (si, src) in parsed.tables.iter().enumerate() {
        let Some(&(sx0, sy0, _, s_shown)) = positions.get(&si) else {
            continue;
        };
        for (ci, col) in src.columns.iter().take(s_shown).enumerate() {
            let Some(ref rt) = col.ref_table else {
                continue;
            };
            let Some(&di) = name_to_idx.get(&rt.to_ascii_lowercase()) else {
                continue;
            };
            if di == si {
                continue;
            }
            let Some(&(dx0, dy0, _, d_shown)) = positions.get(&di) else {
                continue;
            };
            let sy = sy0 + MINI_TBL_HDR_H + (ci as f64 + 0.5) * MINI_TBL_ROW_H;
            let ey = dy0 + MINI_TBL_HDR_H + (0.5_f64.min(d_shown as f64)) * MINI_TBL_ROW_H;
            let (sx, ex, dir) = if sx0 > dx0 {
                (sx0, dx0 + MINI_TBL_W, -1.0)
            } else {
                (sx0 + MINI_TBL_W, dx0, 1.0)
            };
            let bend = ((ex - sx).abs() * 0.5).max(20.0);
            let d = format!(
                "M {sx:.1} {sy:.1} C {c1:.1} {sy:.1}, {c2:.1} {ey:.1}, {ex:.1} {ey:.1}",
                c1 = sx + dir * bend,
                c2 = ex - dir * bend
            );
            curves.push((d, parsed.tables[di].color.clone()));
        }
    }

    rsx! {
        g {
            defs {
                clipPath { id: "{clip_id}",
                    rect { x: "{x}", y: "{y}", width: "{w}", height: "{h}", rx: "{radius}", ry: "{radius}" }
                }
            }
            rect { x: "{x}", y: "{y}", width: "{w}", height: "{h}", rx: "{radius}", ry: "{radius}", fill: "{board_bg}", stroke: "{border_col}", stroke_width: "{stroke_w}" }
            g { clip_path: "url(#{clip_id})", pointer_events: "none",
                rect { x: "{x}", y: "{y}", width: "{w}", height: "{header_h}", fill: "{fill_col}" }
                rect { x: "{x}", y: "{y}", width: "{w}", height: "{header_h}", fill: "{header_bg}" }
                rect { x: "{x}", y: "{y}", width: "{w}", height: "2.5", fill: "{eng_accent}" }
                line { x1: "{x}", y1: "{y + header_h}", x2: "{x + w}", y2: "{y + header_h}", stroke: "{divider_col}", stroke_width: "1" }
                text { x: "{x + 12.0}", y: "{y + 21.5}", font_size: "12", font_weight: "600", fill: "{text_col}", "{truncate_chars(&title, 20)}" }
                rect { x: "{x + w - 74.0}", y: "{y + 9.0}", width: "62", height: "17", rx: "4", fill: "{eng_bg}" }
                text { x: "{x + w - 43.0}", y: "{y + 20.5}", text_anchor: "middle", font_size: "8.5", font_weight: "700", font_family: "monospace", fill: "{eng_accent}", "{eng_label}" }

                if !parsed.tables.is_empty() {
                    g { transform: "translate({offset_x:.2}, {offset_y:.2}) scale({scale:.4})",
                        for (d, col) in curves {
                            path { d: "{d}", fill: "none", stroke: "{col}", stroke_width: "1.8", opacity: "0.88" }
                        }
                        for (ti, tbl) in parsed.tables.iter().enumerate() {
                            if let Some(&(tx, ty, th, shown)) = positions.get(&ti) {
                                {
                                    let tcol = if tbl.color.trim().is_empty() { eng_accent } else { tbl.color.as_str() };
                                    rsx! {
                                        g {
                                            rect { x: "{tx}", y: "{ty}", width: "{MINI_TBL_W}", height: "{th}", rx: "6", fill: "{tbl_bg}", stroke: "{tbl_border}", stroke_width: "1.2" }
                                            rect { x: "{tx + 0.6}", y: "{ty + 0.6}", width: "{MINI_TBL_W - 1.2}", height: "{MINI_TBL_HDR_H}", rx: "5.4", fill: "{tbl_hdr_bg}" }
                                            rect { x: "{tx + 0.6}", y: "{ty + 0.6}", width: "{MINI_TBL_W - 1.2}", height: "3", fill: "{tcol}" }
                                            text { x: "{tx + 12.0}", y: "{ty + 16.5}", font_size: "10.5", font_weight: "700", font_family: "monospace", fill: "{text_col}", "{truncate_chars(&tbl.name, 16)}" }
                                            for (ci, col) in tbl.columns.iter().take(shown).enumerate() {
                                                {
                                                    let ry = ty + MINI_TBL_HDR_H + (ci as f64) * MINI_TBL_ROW_H;
                                                    let tag = if col.primary_key { "PK" } else if col.ref_table.is_some() { "FK" } else { "•" };
                                                    let tfill = if col.primary_key { "#fbbf24" } else if col.ref_table.is_some() { "#38bdf8" } else { muted_col.as_str() };
                                                    rsx! {
                                                        text { x: "{tx + 10.0}", y: "{ry + 12.0}", font_size: "8", font_weight: "700", font_family: "monospace", fill: "{tfill}", "{tag}" }
                                                        text { x: "{tx + 28.0}", y: "{ry + 12.2}", font_size: "9.3", font_family: "monospace", fill: "{text_col}", "{truncate_chars(&col.name, 13)}" }
                                                        text { x: "{tx + MINI_TBL_W - 7.0}", y: "{ry + 12.0}", text_anchor: "end", font_size: "8.2", font_family: "monospace", fill: "{muted_col}", "{short_type(col, db_engine)}" }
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
                if footer_h > 0.0 {
                    rect { x: "{x}", y: "{y + h - footer_h}", width: "{w}", height: "{footer_h}", fill: "{fill_col}" }
                    rect { x: "{x}", y: "{y + h - footer_h}", width: "{w}", height: "{footer_h}", fill: "{footer_bg}" }
                    line { x1: "{x}", y1: "{y + h - footer_h}", x2: "{x + w}", y2: "{y + h - footer_h}", stroke: "{divider_col}", stroke_width: "1" }
                    text { x: "{x + 11.0}", y: "{y + h - 7.5}", font_size: "9.2", font_family: "monospace", fill: "{muted_col}", "{table_count} tables · {total_cols} cols · {rel_count} FKs" }
                    if w >= 280.0 {
                        text { x: "{x + w - 11.0}", y: "{y + h - 7.5}", text_anchor: "end", font_size: "9", fill: "{muted_col}", opacity: "0.7", "Click to edit" }
                    }
                }
            }
        }
    }
}
