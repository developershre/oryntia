use std::path::PathBuf;

use dioxus::html::geometry::WheelDelta;
use dioxus::html::input_data::MouseButton;
use dioxus::prelude::*;
use orynthia_core::{
    edge_svg_path, smooth_svg_path, ArrowKind, CanvasDocument, CanvasEdge, CanvasNode,
    CanvasNodeKind, DocumentKind, EdgeSide, EdgeStyle, Rect, Vec2, VectorShape,
};
use ui::components::ui::badge::{Badge, BadgeVariant};
use ui::components::ui::button::{Button, ButtonSize, ButtonVariant};
use ui::components::ui::separator::{Separator, SeparatorOrientation};
use ui::components::ui::tabs::{Tabs, TabsContent, TabsList, TabsTrigger};
use ui::components::ui::textarea::{Textarea, TextareaVariant};
use ui::components::ui::toggle::{Toggle, ToggleSize, ToggleVariant};
use ui::icons::{
    ArrowDownIcon, ArrowUpIcon, CloseIcon, CopyIcon, GridIcon, RedoIcon, TrashIcon, UndoIcon,
    ZoomInIcon, ZoomOutIcon,
};

use super::canvas_cards::{NoteCardNode, SchemaCardNode};
use crate::state::WorkspaceState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CanvasTool {
    Select,
    Pan,
    Frame,
    Section,
    Rect,
    RoundedRect,
    Ellipse,
    Diamond,
    Hexagon,
    Triangle,
    Star,
    Pill,
    Text,
    Code,
    Pen,
    Line,
    Arrow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResizeHandle {
    Nw,
    N,
    Ne,
    E,
    Se,
    S,
    Sw,
    W,
}

#[derive(Debug, Clone, PartialEq)]
enum DragAction {
    None,
    Panning {
        last_client: Vec2,
    },
    MovingNodes {
        primary_id: String,
        start_client: Vec2,
        last_client: Vec2,
        moved: bool,
        allow_open: bool,
    },
    ResizingNode {
        node_id: String,
        handle: ResizeHandle,
        last_client: Vec2,
        aspect_ratio: Option<f64>,
    },
    MarqueeSelect {
        start_world: Vec2,
        curr_world: Vec2,
        start_client: Vec2,
    },
    CreatingShape {
        tool: CanvasTool,
        start_world: Vec2,
        curr_world: Vec2,
        start_client: Vec2,
    },
    DrawingFreehand {
        points: Vec<Vec2>,
        start_client: Vec2,
        last_world: Vec2,
    },
    DrawingConnector {
        arrow_kind: ArrowKind,
        from_node: Option<String>,
        from_side: Option<EdgeSide>,
        start_world: Vec2,
        curr_world: Vec2,
        start_client: Vec2,
    },
}

#[derive(Debug, Clone, PartialEq)]
enum RightClickSheet {
    Node { id: String, x: f64, y: f64 },
    Edge { id: String, x: f64, y: f64 },
    Canvas { x: f64, y: f64 },
}

const SWATCH_COLORS: [&str; 8] = [
    "#ffffff", "#18181b", "#6366f1", "#0ea5e9", "#10b981", "#f59e0b", "#f43f5e", "#a855f7",
];

fn next_id(prefix: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{prefix}-{nanos:x}")
}

fn wrap_svg_lines(text: &str, max_chars: usize, max_lines: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let limit = max_chars.max(6);
    for raw_line in text.lines() {
        if raw_line.trim().is_empty() {
            lines.push(String::new());
            if lines.len() >= max_lines {
                break;
            }
            continue;
        }
        let mut current = String::new();
        for word in raw_line.split_whitespace() {
            if current.is_empty() {
                current.push_str(word);
            } else if current.len() + 1 + word.len() <= limit {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(std::mem::take(&mut current));
                if lines.len() >= max_lines {
                    break;
                }
                current.push_str(word);
            }
        }
        if lines.len() >= max_lines {
            break;
        }
        if !current.is_empty() {
            lines.push(current);
        }
        if lines.len() >= max_lines {
            break;
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn pick_image_data_uri() -> Option<String> {
    let path = rfd::FileDialog::new()
        .add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif", "svg"])
        .pick_file()?;
    let bytes = std::fs::read(&path).ok()?;
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();
    let mime = match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        _ => "image/png",
    };
    Some(format!("data:{mime};base64,{}", encode_base64(&bytes)))
}

fn shape_from_tool(tool: CanvasTool) -> Option<(CanvasNodeKind, f64, f64)> {
    match tool {
        CanvasTool::Rect => Some((
            CanvasNodeKind::Shape {
                shape: VectorShape::Rectangle,
                label: String::new(),
            },
            180.0,
            110.0,
        )),
        CanvasTool::RoundedRect => Some((
            CanvasNodeKind::Shape {
                shape: VectorShape::RoundedRect,
                label: String::new(),
            },
            200.0,
            120.0,
        )),
        CanvasTool::Ellipse => Some((
            CanvasNodeKind::Shape {
                shape: VectorShape::Ellipse,
                label: String::new(),
            },
            140.0,
            140.0,
        )),
        CanvasTool::Diamond => Some((
            CanvasNodeKind::Shape {
                shape: VectorShape::Diamond,
                label: String::new(),
            },
            160.0,
            120.0,
        )),
        CanvasTool::Hexagon => Some((
            CanvasNodeKind::Shape {
                shape: VectorShape::Hexagon,
                label: String::new(),
            },
            160.0,
            120.0,
        )),
        CanvasTool::Triangle => Some((
            CanvasNodeKind::Shape {
                shape: VectorShape::Triangle,
                label: String::new(),
            },
            150.0,
            130.0,
        )),
        CanvasTool::Star => Some((
            CanvasNodeKind::Shape {
                shape: VectorShape::Star,
                label: String::new(),
            },
            150.0,
            150.0,
        )),
        CanvasTool::Pill => Some((
            CanvasNodeKind::Shape {
                shape: VectorShape::Pill,
                label: String::new(),
            },
            180.0,
            64.0,
        )),
        CanvasTool::Frame => Some((
            CanvasNodeKind::Frame {
                title: "Frame".to_string(),
            },
            360.0,
            240.0,
        )),
        CanvasTool::Section => Some((
            CanvasNodeKind::Section {
                title: "Section".to_string(),
            },
            480.0,
            320.0,
        )),
        CanvasTool::Code => Some((
            CanvasNodeKind::Code {
                code: "fn main() {\n    println!(\"Hello, Canvas!\");\n}".to_string(),
                language: "rust".to_string(),
            },
            320.0,
            180.0,
        )),
        CanvasTool::Text => Some((
            CanvasNodeKind::Text {
                text: "Text".to_string(),
            },
            160.0,
            40.0,
        )),
        _ => None,
    }
}

/// Compute Figma-style smart alignment guide lines and snap deltas for the dragged node.
fn compute_snap_guides(doc: &CanvasDocument, active_id: &str) -> (Option<f64>, Option<f64>) {
    let Some(active) = doc.node_by_id(active_id) else {
        return (None, None);
    };
    let acx = active.x + active.width * 0.5;
    let acy = active.y + active.height * 0.5;
    let ax2 = active.x + active.width;
    let ay2 = active.y + active.height;

    let mut snap_x = None;
    let mut snap_y = None;
    let tol = 5.0;

    for other in &doc.nodes {
        if other.id == active_id {
            continue;
        }
        let ocx = other.x + other.width * 0.5;
        let ocy = other.y + other.height * 0.5;
        let ox2 = other.x + other.width;
        let oy2 = other.y + other.height;

        if snap_x.is_none() {
            for candidate in [other.x, ocx, ox2] {
                if (active.x - candidate).abs() < tol
                    || (acx - candidate).abs() < tol
                    || (ax2 - candidate).abs() < tol
                {
                    snap_x = Some(candidate);
                    break;
                }
            }
        }
        if snap_y.is_none() {
            for candidate in [other.y, ocy, oy2] {
                if (active.y - candidate).abs() < tol
                    || (acy - candidate).abs() < tol
                    || (ay2 - candidate).abs() < tol
                {
                    snap_y = Some(candidate);
                    break;
                }
            }
        }
        if snap_x.is_some() && snap_y.is_some() {
            break;
        }
    }
    (snap_x, snap_y)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AlignAxis {
    Left,
    CenterH,
    Right,
    Top,
    CenterV,
    Bottom,
}

fn align_selected_nodes(doc: &mut CanvasDocument, selected: &[String], axis: AlignAxis) {
    let Some(bounds) = doc.bounds_of_nodes(selected) else {
        return;
    };
    for node in &mut doc.nodes {
        if node.locked || !selected.iter().any(|id| id == &node.id) {
            continue;
        }
        match axis {
            AlignAxis::Left => node.x = bounds.x,
            AlignAxis::CenterH => node.x = bounds.x + (bounds.w - node.width) * 0.5,
            AlignAxis::Right => node.x = bounds.x + bounds.w - node.width,
            AlignAxis::Top => node.y = bounds.y,
            AlignAxis::CenterV => node.y = bounds.y + (bounds.h - node.height) * 0.5,
            AlignAxis::Bottom => node.y = bounds.y + bounds.h - node.height,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DistributeAxis {
    Horizontal,
    Vertical,
}

fn distribute_selected_nodes(doc: &mut CanvasDocument, selected: &[String], axis: DistributeAxis) {
    let mut indices: Vec<usize> = doc
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| !n.locked && selected.iter().any(|id| id == &n.id))
        .map(|(i, _)| i)
        .collect();
    if indices.len() < 3 {
        return;
    }
    match axis {
        DistributeAxis::Horizontal => {
            indices.sort_by(|&a, &b| doc.nodes[a].x.partial_cmp(&doc.nodes[b].x).unwrap_or(std::cmp::Ordering::Equal));
            let first_x = doc.nodes[indices[0]].x;
            let last_idx = *indices.last().unwrap();
            let last_right = doc.nodes[last_idx].x + doc.nodes[last_idx].width;
            let total_w: f64 = indices.iter().map(|&i| doc.nodes[i].width).sum();
            let gap = ((last_right - first_x - total_w) / ((indices.len() - 1) as f64)).max(0.0);
            let mut cursor = first_x;
            for i in indices {
                doc.nodes[i].x = cursor.round();
                cursor += doc.nodes[i].width + gap;
            }
        }
        DistributeAxis::Vertical => {
            indices.sort_by(|&a, &b| doc.nodes[a].y.partial_cmp(&doc.nodes[b].y).unwrap_or(std::cmp::Ordering::Equal));
            let first_y = doc.nodes[indices[0]].y;
            let last_idx = *indices.last().unwrap();
            let last_bottom = doc.nodes[last_idx].y + doc.nodes[last_idx].height;
            let total_h: f64 = indices.iter().map(|&i| doc.nodes[i].height).sum();
            let gap = ((last_bottom - first_y - total_h) / ((indices.len() - 1) as f64)).max(0.0);
            let mut cursor = first_y;
            for i in indices {
                doc.nodes[i].y = cursor.round();
                cursor += doc.nodes[i].height + gap;
            }
        }
    }
}

fn triangle_points(x: f64, y: f64, w: f64, h: f64) -> String {
    format!(
        "{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}",
        x + w * 0.5,
        y,
        x + w,
        y + h,
        x,
        y + h
    )
}

fn star_points(x: f64, y: f64, w: f64, h: f64) -> String {
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let rx = w * 0.5;
    let ry = h * 0.5;
    let mut pts = Vec::with_capacity(10);
    for i in 0..10 {
        let angle = -std::f64::consts::FRAC_PI_2 + (i as f64) * std::f64::consts::PI / 5.0;
        let r_scale = if i % 2 == 0 { 1.0 } else { 0.42 };
        pts.push(format!(
            "{:.1},{:.1}",
            cx + rx * r_scale * angle.cos(),
            cy + ry * r_scale * angle.sin()
        ));
    }
    pts.join(" ")
}

fn hexagon_points(x: f64, y: f64, w: f64, h: f64) -> String {
    let dx = w * 0.22;
    let cy = y + h * 0.5;
    format!(
        "{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1} {:.1},{:.1}",
        x + dx,
        y,
        x + w - dx,
        y,
        x + w,
        cy,
        x + w - dx,
        y + h,
        x + dx,
        y + h,
        x,
        cy
    )
}

fn world_path_for_node(node: &CanvasNode, points: &[Vec2], closed: bool) -> String {
    let world_pts: Vec<Vec2> = points
        .iter()
        .map(|p| Vec2::new(node.x + p.x * node.width, node.y + p.y * node.height))
        .collect();
    smooth_svg_path(&world_pts, closed)
}

fn export_canvas_svg(doc: &CanvasDocument, dark: bool) -> String {
    let mut min_x = f64::MAX;
    let mut min_y = f64::MAX;
    let mut max_x = f64::MIN;
    let mut max_y = f64::MIN;
    for n in &doc.nodes {
        min_x = min_x.min(n.x);
        min_y = min_y.min(n.y);
        max_x = max_x.max(n.x + n.width);
        max_y = max_y.max(n.y + n.height);
    }
    if doc.nodes.is_empty() {
        min_x = 0.0;
        min_y = 0.0;
        max_x = 800.0;
        max_y = 600.0;
    }
    let pad = 40.0;
    let vx = min_x - pad;
    let vy = min_y - pad;
    let vw = (max_x - min_x + pad * 2.0).max(200.0);
    let vh = (max_y - min_y + pad * 2.0).max(200.0);
    let bg = doc
        .background_color
        .clone()
        .unwrap_or_else(|| if dark { "#111318".into() } else { "#f1f5f9".into() });
    let def_edge = if dark { "#94a3b8" } else { "#475569" };

    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{vx:.1} {vy:.1} {vw:.1} {vh:.1}\" width=\"{vw:.0}\" height=\"{vh:.0}\">\n\
         <defs>\n\
           <marker id=\"arrow-end\" viewBox=\"0 0 10 10\" refX=\"8.5\" refY=\"5\" markerWidth=\"6.5\" markerHeight=\"6.5\" orient=\"auto-start-reverse\">\n\
             <path d=\"M 0 1.5 L 9 5 L 0 8.5 z\" fill=\"context-stroke\"/>\n\
           </marker>\n\
           <marker id=\"arrow-start\" viewBox=\"0 0 10 10\" refX=\"1.5\" refY=\"5\" markerWidth=\"6.5\" markerHeight=\"6.5\" orient=\"auto-start-reverse\">\n\
             <path d=\"M 10 1.5 L 1 5 L 10 8.5 z\" fill=\"context-stroke\"/>\n\
           </marker>\n\
         </defs>\n\
         <rect x=\"{vx:.1}\" y=\"{vy:.1}\" width=\"{vw:.1}\" height=\"{vh:.1}\" fill=\"{bg}\"/>\n"
    );

    for edge in &doc.edges {
        if let Some((d, _)) = edge_svg_path(doc, edge) {
            let stroke = edge.stroke_color.as_deref().unwrap_or(def_edge);
            let dash = if edge.dashed { " stroke-dasharray=\"6 4\"" } else { "" };
            let m_end = if matches!(edge.arrow_kind, ArrowKind::End | ArrowKind::Both) {
                " marker-end=\"url(#arrow-end)\""
            } else {
                ""
            };
            let m_start = if edge.arrow_kind == ArrowKind::Both {
                " marker-start=\"url(#arrow-start)\""
            } else {
                ""
            };
            out.push_str(&format!(
                "  <path d=\"{d}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{:.1}\"{dash}{m_start}{m_end}/>\n",
                edge.stroke_width
            ));
        }
    }

    for node in &doc.nodes {
        let fill = node.effective_fill(dark);
        let stroke = node.effective_border(dark);
        let sw = node.border_width;
        let x = node.x;
        let y = node.y;
        let w = node.width;
        let h = node.height;
        match &node.kind {
            CanvasNodeKind::Shape { shape: VectorShape::Ellipse, .. } => {
                out.push_str(&format!(
                    "  <ellipse cx=\"{:.1}\" cy=\"{:.1}\" rx=\"{:.1}\" ry=\"{:.1}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw:.1}\" opacity=\"{:.2}\"/>\n",
                    x + w * 0.5, y + h * 0.5, w * 0.5, h * 0.5, node.opacity
                ));
            }
            CanvasNodeKind::Shape { shape: VectorShape::Diamond, .. } => {
                let cx = x + w * 0.5;
                let cy = y + h * 0.5;
                out.push_str(&format!(
                    "  <polygon points=\"{cx:.1},{y:.1} {:.1},{cy:.1} {cx:.1},{:.1} {x:.1},{cy:.1}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw:.1}\" opacity=\"{:.2}\"/>\n",
                    x + w, y + h, node.opacity
                ));
            }
            CanvasNodeKind::Shape { shape: VectorShape::Hexagon, .. } => {
                let pts = hexagon_points(x, y, w, h);
                out.push_str(&format!(
                    "  <polygon points=\"{pts}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw:.1}\" opacity=\"{:.2}\"/>\n",
                    node.opacity
                ));
            }
            CanvasNodeKind::Shape { shape: VectorShape::Triangle, .. } => {
                let pts = triangle_points(x, y, w, h);
                out.push_str(&format!(
                    "  <polygon points=\"{pts}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw:.1}\" opacity=\"{:.2}\"/>\n",
                    node.opacity
                ));
            }
            CanvasNodeKind::Shape { shape: VectorShape::Star, .. } => {
                let pts = star_points(x, y, w, h);
                out.push_str(&format!(
                    "  <polygon points=\"{pts}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw:.1}\" opacity=\"{:.2}\"/>\n",
                    node.opacity
                ));
            }
            CanvasNodeKind::Path { points, closed } => {
                let d = world_path_for_node(node, points, *closed);
                out.push_str(&format!(
                    "  <path d=\"{d}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw:.1}\" stroke-linecap=\"round\" stroke-linejoin=\"round\" opacity=\"{:.2}\"/>\n",
                    node.opacity
                ));
            }
            _ => {
                let r = node.border_radius.unwrap_or(match node.kind {
                    CanvasNodeKind::Shape { shape: VectorShape::Pill, .. } => (h * 0.5).min(999.0),
                    CanvasNodeKind::Shape { shape: VectorShape::RoundedRect, .. } => 24.0,
                    _ => 6.0,
                });
                out.push_str(&format!(
                    "  <rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" rx=\"{r:.1}\" ry=\"{r:.1}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw:.1}\" opacity=\"{:.2}\"/>\n",
                    node.opacity
                ));
            }
        }
    }
    out.push_str("</svg>\n");
    out
}

#[component]
fn ToolIcon(tool: CanvasTool) -> Element {
    let svg_props = "width: 17px; height: 17px;";
    match tool {
        CanvasTool::Select => rsx! {
            svg {
                style: "{svg_props}",
                view_box: "0 0 16 16",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "1.5",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                path { d: "M3.2 2.4L12.6 7.8L8.4 9.1L6.6 13.4L3.2 2.4Z" }
            }
        },
        CanvasTool::Pan => rsx! {
            svg {
                style: "{svg_props}",
                view_box: "0 0 16 16",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "1.4",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                path { d: "M6 8V3.5a1 1 0 0 1 2 0V7m0-3.5a1 1 0 0 1 2 0V7m0-2.5a1 1 0 0 1 2 0V9.5a4 4 0 0 1-4 4H7.2a3.5 3.5 0 0 1-2.8-1.4L2.6 9.5a1 1 0 0 1 1.6-1.2L6 10" }
            }
        },
        CanvasTool::RoundedRect => rsx! {
            svg {
                style: "{svg_props}",
                view_box: "0 0 16 16",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "1.5",
                rect { x: "2.2", y: "3.2", width: "11.6", height: "9.6", rx: "3.2" }
            }
        },
        CanvasTool::Rect => rsx! {
            svg {
                style: "{svg_props}",
                view_box: "0 0 16 16",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "1.5",
                rect { x: "2.5", y: "3.2", width: "11", height: "9.6", rx: "1" }
            }
        },
        CanvasTool::Ellipse => rsx! {
            svg {
                style: "{svg_props}",
                view_box: "0 0 16 16",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "1.5",
                circle { cx: "8", cy: "8", r: "5.2" }
            }
        },
        CanvasTool::Diamond => rsx! {
            svg {
                style: "{svg_props}",
                view_box: "0 0 16 16",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "1.5",
                stroke_linejoin: "round",
                polygon { points: "8,2.2 13.8,8 8,13.8 2.2,8" }
            }
        },
        CanvasTool::Hexagon => rsx! {
            svg {
                style: "{svg_props}",
                view_box: "0 0 16 16",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "1.5",
                stroke_linejoin: "round",
                polygon { points: "5,2.6 11,2.6 14,8 11,13.4 5,13.4 2,8" }
            }
        },
        CanvasTool::Triangle => rsx! {
            svg {
                style: "{svg_props}",
                view_box: "0 0 16 16",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "1.5",
                stroke_linejoin: "round",
                polygon { points: "8,2.5 14,13.5 2,13.5" }
            }
        },
        CanvasTool::Star => rsx! {
            svg {
                style: "{svg_props}",
                view_box: "0 0 16 16",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "1.4",
                stroke_linejoin: "round",
                polygon { points: "8,1.8 9.9,5.8 14.3,6.4 11.1,9.5 11.9,13.9 8,11.8 4.1,13.9 4.9,9.5 1.7,6.4 6.1,5.8" }
            }
        },
        CanvasTool::Pill => rsx! {
            svg {
                style: "{svg_props}",
                view_box: "0 0 16 16",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "1.5",
                rect { x: "1.8", y: "4.6", width: "12.4", height: "6.8", rx: "3.4" }
            }
        },
        CanvasTool::Frame => rsx! {
            svg {
                style: "{svg_props}",
                view_box: "0 0 16 16",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "1.5",
                stroke_linecap: "round",
                path { d: "M5 2v12M11 2v12M2 5h12M2 11h12" }
            }
        },
        CanvasTool::Section => rsx! {
            svg {
                style: "{svg_props}",
                view_box: "0 0 16 16",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "1.5",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                rect { x: "2.2", y: "2.4", width: "11.6", height: "11.2", rx: "2" }
                path { d: "M2.2 6h5.5V2.4" }
            }
        },
        CanvasTool::Code => rsx! {
            svg {
                style: "{svg_props}",
                view_box: "0 0 16 16",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "1.5",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                path { d: "M5.5 3.2C4.2 3.2 4 4.2 4 5.3v1.3c0 .8-.6 1.4-1.3 1.4.7 0 1.3.6 1.3 1.4v1.3c0 1.1.2 2.1 1.5 2.1" }
                path { d: "M10.5 3.2c1.3 0 1.5 1 1.5 2.1v1.3c0 .8.6 1.4 1.3 1.4-.7 0-1.3.6-1.3 1.4v1.3c0 1.1-.2 2.1-1.5 2.1" }
            }
        },
        CanvasTool::Text => rsx! {
            svg {
                style: "{svg_props}",
                view_box: "0 0 16 16",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "1.6",
                stroke_linecap: "round",
                path { d: "M3.2 3.5h9.6M8 3.5v9.2M5.8 12.7h4.4" }
            }
        },
        CanvasTool::Pen => rsx! {
            svg {
                style: "{svg_props}",
                view_box: "0 0 16 16",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "1.5",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                path { d: "M11.2 2.4l2.4 2.4-7.4 7.4-3.2.8.8-3.2 7.4-7.4z" }
                path { d: "M9.6 4l2.4 2.4" }
            }
        },
        CanvasTool::Line => rsx! {
            svg {
                style: "{svg_props}",
                view_box: "0 0 16 16",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "1.6",
                stroke_linecap: "round",
                line { x1: "3", y1: "13", x2: "13", y2: "3" }
            }
        },
        CanvasTool::Arrow => rsx! {
            svg {
                style: "{svg_props}",
                view_box: "0 0 16 16",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "1.6",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                line { x1: "3", y1: "13", x2: "12.5", y2: "3.5" }
                polyline { points: "7,3.5 12.5,3.5 12.5,9" }
            }
        },
    }
}

/// Vector Design Canvas page with Figma-style bottom dock and right-click property sheet.
#[component]
pub fn CanvasView() -> Element {
    let mut state = use_context::<WorkspaceState>();
    let active_path = (state.active_note_path)();
    let active_kind = (state.active_doc_kind)();
    let source_text = (state.active_note_content)();
    let dark = (state.dark_mode)();
    let gpu = (state.hardware_acceleration)();

    let is_canvas_file = active_path.is_some() && active_kind == DocumentKind::Canvas;

    let mut loaded_path = use_signal(|| Option::<PathBuf>::None);
    let mut doc = use_signal(|| {
        if is_canvas_file {
            CanvasDocument::from_json(&source_text)
        } else {
            CanvasDocument::default()
        }
    });
    let mut pan = use_signal(|| Vec2::new(80.0, 60.0));
    let mut zoom = use_signal(|| 1.0_f64);
    let mut tool = use_signal(|| CanvasTool::Select);
    let mut last_frame_tool = use_signal(|| CanvasTool::Frame);
    let mut last_shape_tool = use_signal(|| CanvasTool::Rect);
    let mut last_conn_tool = use_signal(|| CanvasTool::Arrow);
    let mut dev_mode = use_signal(|| false);
    let mut open_tool_menu = use_signal(|| Option::<&'static str>::None);
    let mut node_scrolls = use_signal(std::collections::HashMap::<String, f64>::new);
    let mut space_panning = use_signal(|| false);
    let mut selected_nodes = use_signal(Vec::<String>::new);
    let mut selected_edge = use_signal(|| Option::<String>::None);
    let mut editing_node = use_signal(|| Option::<String>::None);
    let mut editing_text = use_signal(String::new);
    let mut drag_action = use_signal(|| DragAction::None);
    let mut right_sheet = use_signal(|| Option::<RightClickSheet>::None);
    let mut canvas_title_draft = use_signal(String::new);
    let mut undo_stack = use_signal(Vec::<CanvasDocument>::new);
    let mut redo_stack = use_signal(Vec::<CanvasDocument>::new);
    let mut snap_to_grid = use_signal(|| false);
    let mut shift_held = use_signal(|| false);
    let mut hover_port = use_signal(|| Option::<(String, EdgeSide, Vec2)>::None);

    if is_canvas_file && loaded_path() != active_path {
        loaded_path.set(active_path.clone());
        let stem = active_path
            .as_ref()
            .and_then(|p| p.file_stem().or_else(|| p.file_name()))
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled")
            .to_string();
        canvas_title_draft.set(stem);
        doc.set(CanvasDocument::from_json(&source_text));
        selected_nodes.set(Vec::new());
        selected_edge.set(None);
        editing_node.set(None);
        right_sheet.set(None);
        drag_action.set(DragAction::None);
        undo_stack.set(Vec::new());
        redo_stack.set(Vec::new());
        hover_port.set(None);
    }

    // Focus/zoom onto a specific canvas node/frame/section when opened via [[Canvas#node]]
    if let Some((ref target_path, ref fragment)) = (state.pending_canvas_focus)() {
        if active_path.as_ref() == Some(target_path) && loaded_path() == active_path {
            let frag_owned = fragment.trim().to_string();
            let frag_lower = frag_owned.to_ascii_lowercase();
            state.pending_canvas_focus.set(None);
            let target_node = {
                let d = doc.read();
                d.node_by_id(&frag_owned)
                    .or_else(|| {
                        d.nodes
                            .iter()
                            .find(|n| n.title_or_text().trim().eq_ignore_ascii_case(&frag_owned))
                    })
                    .or_else(|| {
                        d.nodes.iter().find(|n| {
                            n.title_or_text()
                                .lines()
                                .next()
                                .unwrap_or("")
                                .trim()
                                .eq_ignore_ascii_case(&frag_owned)
                        })
                    })
                    .or_else(|| {
                        d.nodes.iter().find(|n| {
                            n.title_or_text()
                                .to_ascii_lowercase()
                                .contains(&frag_lower)
                        })
                    })
                    .cloned()
            };
            if let Some(node) = target_node {
                let fit_z = (520.0 / node.width.max(80.0))
                    .min(380.0 / node.height.max(60.0))
                    .clamp(0.4, 1.5);
                let center = node.center();
                zoom.set(fit_z);
                pan.set(Vec2::new(
                    420.0 - center.x * fit_z,
                    280.0 - center.y * fit_z,
                ));
                selected_nodes.set(vec![node.id]);
                selected_edge.set(None);
            }
        }
    }

    let mut sync_to_state = move || {
        if is_canvas_file {
            let json = doc.read().to_json();
            state.active_note_content.set(json);
            state.is_dirty.set(true);
        }
    };

    let mut push_history = move || {
        let snap = doc.read().clone();
        let mut stack = undo_stack.write();
        if stack.last() != Some(&snap) {
            stack.push(snap);
            if stack.len() > 25 {
                stack.remove(0);
            }
        }
        let mut redo = redo_stack.write();
        redo.clear();
        redo.shrink_to_fit();
    };

    let current_pan = pan();
    let current_zoom = zoom();
    let current_tool = tool();
    let is_space_pan = space_panning();
    let current_sel_nodes = selected_nodes();
    let current_sel_node = current_sel_nodes.last().cloned();
    let current_sel_edge = selected_edge();
    let current_editing = editing_node();
    let current_drag = drag_action();
    let current_sheet = right_sheet();
    let is_snap_grid = snap_to_grid();
    let can_undo = !undo_stack.read().is_empty();
    let can_redo = !redo_stack.read().is_empty();
    let current_hover_port = hover_port();

    let viewport_rect = Rect::new(
        -current_pan.x / current_zoom - 300.0,
        -current_pan.y / current_zoom - 300.0,
        2600.0 / current_zoom + 600.0,
        1800.0 / current_zoom + 600.0,
    );

    let doc_read = doc.read();
    let visible_nodes: Vec<CanvasNode> = doc_read
        .visible_nodes(viewport_rect)
        .into_iter()
        .cloned()
        .collect();
    let rendered_edges: Vec<(CanvasEdge, String, Vec2)> = doc_read
        .edges
        .iter()
        .filter_map(|e| edge_svg_path(&doc_read, e).map(|(p, m)| (e.clone(), p, m)))
        .collect();
    let editing_node_data = current_editing
        .as_deref()
        .and_then(|id| doc_read.node_by_id(id))
        .cloned();
    let sheet_node_data = match &current_sheet {
        Some(RightClickSheet::Node { id, .. }) => doc_read.node_by_id(id).cloned(),
        _ => None,
    };
    let sheet_edge_data = match &current_sheet {
        Some(RightClickSheet::Edge { id, .. }) => {
            doc_read.edges.iter().find(|e| e.id == *id).cloned()
        }
        _ => None,
    };
    let (guide_x, guide_y) = match &current_drag {
        DragAction::MovingNodes { primary_id, .. }
        | DragAction::ResizingNode { node_id: primary_id, .. } => {
            compute_snap_guides(&doc_read, primary_id)
        }
        _ => (None, None),
    };
    let canvas_bg = doc_read.background_color.clone().unwrap_or_else(|| {
        if dark {
            "#111318".to_string()
        } else {
            "#f1f5f9".to_string()
        }
    });
    let show_grid = doc_read.show_grid;
    let total_nodes = doc_read.nodes.len();
    let total_edges = doc_read.edges.len();
    drop(doc_read);

    let grid_step = (24.0 * current_zoom).max(8.0);
    let grid_dot_color = if dark { "#262933" } else { "#cbd5e1" };
    let default_edge_stroke = if dark { "#94a3b8" } else { "#475569" };
    let figma_blue = "#0d99ff";
    let figma_guide = "#f43f5e";
    let sub_text_color = if dark { "#a1a1aa" } else { "#52525b" };
    let svg_layer_cls = if gpu {
        "w-full h-full block gpu-layer"
    } else {
        "w-full h-full block"
    };
    let zoom_pct = (current_zoom * 100.0).round() as i32;

    let svg_cursor = if is_space_pan || current_tool == CanvasTool::Pan {
        "cursor: grab;"
    } else if current_tool == CanvasTool::Select {
        "cursor: default;"
    } else {
        "cursor: crosshair;"
    };

    rsx! {
        div {
            class: "flex-1 flex flex-col min-h-0 overflow-hidden bg-background select-none outline-none",
            tabindex: 0,
            onkeydown: move |e: KeyboardEvent| {
                if editing_node().is_some() {
                    if e.key() == Key::Escape {
                        editing_node.set(None);
                    }
                    return;
                }
                let ctrl = e.modifiers().ctrl();
                let shift = e.modifiers().shift();
                shift_held.set(shift);
                match e.key() {
                    Key::Character(ref ch) if ch == " " => {
                        e.prevent_default();
                        space_panning.set(true);
                    }
                    Key::Character(ref ch) if ctrl && shift && ch.eq_ignore_ascii_case("z") => {
                        e.prevent_default();
                        if let Some(next_doc) = redo_stack.write().pop() {
                            undo_stack.write().push(doc.read().clone());
                            doc.set(next_doc);
                            selected_nodes.set(Vec::new());
                            selected_edge.set(None);
                            sync_to_state();
                        }
                    }
                    Key::Character(ref ch) if ctrl && ch.eq_ignore_ascii_case("z") => {
                        e.prevent_default();
                        if let Some(prev_doc) = undo_stack.write().pop() {
                            redo_stack.write().push(doc.read().clone());
                            doc.set(prev_doc);
                            selected_nodes.set(Vec::new());
                            selected_edge.set(None);
                            sync_to_state();
                        }
                    }
                    Key::Character(ref ch) if ctrl && ch.eq_ignore_ascii_case("y") => {
                        e.prevent_default();
                        if let Some(next_doc) = redo_stack.write().pop() {
                            undo_stack.write().push(doc.read().clone());
                            doc.set(next_doc);
                            selected_nodes.set(Vec::new());
                            selected_edge.set(None);
                            sync_to_state();
                        }
                    }
                    Key::Character(ref ch) if ctrl && ch.eq_ignore_ascii_case("a") => {
                        e.prevent_default();
                        let all_ids: Vec<String> =
                            doc.read().nodes.iter().map(|n| n.id.clone()).collect();
                        selected_nodes.set(all_ids);
                        selected_edge.set(None);
                    }
                    Key::Character(ref ch) if ctrl && ch.eq_ignore_ascii_case("d") => {
                        e.prevent_default();
                        let sel = selected_nodes();
                        if !sel.is_empty() {
                            push_history();
                            let clones: Vec<CanvasNode> = doc
                                .read()
                                .nodes
                                .iter()
                                .filter(|n| sel.contains(&n.id))
                                .cloned()
                                .collect();
                            let mut new_ids = Vec::with_capacity(clones.len());
                            let mut d = doc.write();
                            for mut node in clones {
                                let new_id = next_id("node");
                                node.id = new_id.clone();
                                node.x += 24.0;
                                node.y += 24.0;
                                node.locked = false;
                                new_ids.push(new_id);
                                d.nodes.push(node);
                            }
                            drop(d);
                            selected_nodes.set(new_ids);
                            sync_to_state();
                        }
                    }
                    Key::Character(ref ch) if ch == "]" => {
                        if let Some(sid) = selected_nodes().last().cloned() {
                            push_history();
                            let mut d = doc.write();
                            if let Some(pos) = d.nodes.iter().position(|n| n.id == sid) {
                                if pos + 1 < d.nodes.len() {
                                    d.nodes.swap(pos, pos + 1);
                                }
                            }
                            drop(d);
                            sync_to_state();
                        }
                    }
                    Key::Character(ref ch) if ch == "[" => {
                        if let Some(sid) = selected_nodes().last().cloned() {
                            push_history();
                            let mut d = doc.write();
                            if let Some(pos) = d.nodes.iter().position(|n| n.id == sid) {
                                if pos > 0 {
                                    d.nodes.swap(pos, pos - 1);
                                }
                            }
                            drop(d);
                            sync_to_state();
                        }
                    }
                    Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown => {
                        let sel = selected_nodes();
                        if !sel.is_empty() {
                            e.prevent_default();
                            let step = if shift { 10.0 } else { 1.0 };
                            let (dx, dy) = match e.key() {
                                Key::ArrowLeft => (-step, 0.0),
                                Key::ArrowRight => (step, 0.0),
                                Key::ArrowUp => (0.0, -step),
                                Key::ArrowDown => (0.0, step),
                                _ => (0.0, 0.0),
                            };
                            push_history();
                            let mut d = doc.write();
                            for node in &mut d.nodes {
                                if !node.locked && sel.contains(&node.id) {
                                    node.x += dx;
                                    node.y += dy;
                                }
                            }
                            drop(d);
                            sync_to_state();
                        }
                    }
                    Key::Character(ref ch) if !ctrl && ch.eq_ignore_ascii_case("v") => tool.set(CanvasTool::Select),
                    Key::Character(ref ch) if !ctrl && ch.eq_ignore_ascii_case("h") => tool.set(CanvasTool::Pan),
                    Key::Character(ref ch) if !ctrl && !shift && ch.eq_ignore_ascii_case("f") => {
                        last_frame_tool.set(CanvasTool::Frame);
                        tool.set(CanvasTool::Frame);
                    }
                    Key::Character(ref ch) if !ctrl && shift && ch.eq_ignore_ascii_case("s") => {
                        last_frame_tool.set(CanvasTool::Section);
                        tool.set(CanvasTool::Section);
                    }
                    Key::Character(ref ch) if !ctrl && ch.eq_ignore_ascii_case("c") => tool.set(CanvasTool::Code),
                    Key::Character(ref ch) if !ctrl && ch.eq_ignore_ascii_case("r") => {
                        last_shape_tool.set(CanvasTool::Rect);
                        tool.set(CanvasTool::Rect);
                    }
                    Key::Character(ref ch) if !ctrl && ch.eq_ignore_ascii_case("o") => {
                        last_shape_tool.set(CanvasTool::Ellipse);
                        tool.set(CanvasTool::Ellipse);
                    }
                    Key::Character(ref ch) if !ctrl && ch.eq_ignore_ascii_case("t") => tool.set(CanvasTool::Text),
                    Key::Character(ref ch) if !ctrl && ch.eq_ignore_ascii_case("p") => tool.set(CanvasTool::Pen),
                    Key::Character(ref ch) if !ctrl && ch.eq_ignore_ascii_case("l") => {
                        last_conn_tool.set(CanvasTool::Line);
                        tool.set(CanvasTool::Line);
                    }
                    Key::Character(ref ch) if !ctrl && ch.eq_ignore_ascii_case("a") => {
                        last_conn_tool.set(CanvasTool::Arrow);
                        tool.set(CanvasTool::Arrow);
                    }
                    Key::Escape => {
                        open_tool_menu.set(None);
                        right_sheet.set(None);
                        selected_nodes.set(Vec::new());
                        selected_edge.set(None);
                        drag_action.set(DragAction::None);
                        hover_port.set(None);
                        tool.set(CanvasTool::Select);
                    }
                    Key::Delete | Key::Backspace => {
                        let sel = selected_nodes();
                        if !sel.is_empty() {
                            push_history();
                            let mut d = doc.write();
                            d.nodes.retain(|n| n.locked || !sel.contains(&n.id));
                            let remaining: std::collections::HashSet<String> =
                                d.nodes.iter().map(|n| n.id.clone()).collect();
                            d.edges.retain(|ed| {
                                (ed.from_node.is_empty() || remaining.contains(&ed.from_node))
                                    && (ed.to_node.is_empty() || remaining.contains(&ed.to_node))
                            });
                            drop(d);
                            selected_nodes.set(Vec::new());
                            right_sheet.set(None);
                            sync_to_state();
                        } else if let Some(edge_id) = selected_edge() {
                            push_history();
                            doc.write().edges.retain(|ed| ed.id != edge_id);
                            selected_edge.set(None);
                            right_sheet.set(None);
                            sync_to_state();
                        }
                    }
                    _ => {}
                }
            },
            onkeyup: move |e: KeyboardEvent| {
                shift_held.set(e.modifiers().shift());
                if let Key::Character(ref ch) = e.key() {
                    if ch == " " {
                        space_panning.set(false);
                    }
                }
            },

            // Full-Bleed Infinite Vector Artboard
            div {
                class: "relative flex-1 min-w-0 min-h-0 overflow-hidden",
                style: "background-color: {canvas_bg};",

                // Floating Top-Right Pill (Undo/Redo + Zoom + Fit + Snap + Grid + Export SVG)
                div {
                    class: "absolute top-3.5 right-3.5 z-20 flex items-center gap-1.5 rounded-2xl bg-card/90 px-2.5 py-1.5 shadow-xl ring-1 ring-black/5 dark:ring-white/10 backdrop-blur-md text-xs",
                    onmousedown: move |e: MouseEvent| e.stop_propagation(),
                    Button {
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Xs,
                        disabled: !can_undo,
                        title: "Undo (ctrl+z)",
                        class: "h-7 w-7 p-0",
                        onclick: move |_| {
                            if let Some(prev_doc) = undo_stack.write().pop() {
                                redo_stack.write().push(doc.read().clone());
                                doc.set(prev_doc);
                                selected_nodes.set(Vec::new());
                                selected_edge.set(None);
                                sync_to_state();
                            }
                        },
                        UndoIcon { size: 14 }
                    }
                    Button {
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Xs,
                        disabled: !can_redo,
                        title: "Redo (ctrl+y)",
                        class: "h-7 w-7 p-0",
                        onclick: move |_| {
                            if let Some(next_doc) = redo_stack.write().pop() {
                                undo_stack.write().push(doc.read().clone());
                                doc.set(next_doc);
                                selected_nodes.set(Vec::new());
                                selected_edge.set(None);
                                sync_to_state();
                            }
                        },
                        RedoIcon { size: 14 }
                    }
                    Separator { orientation: SeparatorOrientation::Vertical, class: "h-4 mx-0.5" }
                    Button {
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Xs,
                        title: "Zoom out",
                        class: "h-7 w-7 p-0",
                        onclick: move |_| zoom.set((zoom() - 0.15).clamp(0.25, 4.0)),
                        ZoomOutIcon { size: 14 }
                    }
                    Button {
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Xs,
                        title: "Reset zoom (100%)",
                        class: "h-7 px-1.5 font-mono text-[11px]",
                        onclick: move |_| {
                            pan.set(Vec2::new(80.0, 60.0));
                            zoom.set(1.0);
                        },
                        "{zoom_pct}%"
                    }
                    Button {
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Xs,
                        title: "Zoom in",
                        class: "h-7 w-7 p-0",
                        onclick: move |_| zoom.set((zoom() + 0.15).clamp(0.25, 4.0)),
                        ZoomInIcon { size: 14 }
                    }
                    Button {
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Xs,
                        title: "Fit all nodes to view",
                        class: "h-7 px-2 text-[11px]",
                        onclick: move |_| {
                            let nodes = doc.read().nodes.clone();
                            if nodes.is_empty() {
                                pan.set(Vec2::new(80.0, 60.0));
                                zoom.set(1.0);
                            } else {
                                let mut min_x = f64::MAX;
                                let mut min_y = f64::MAX;
                                let mut max_x = f64::MIN;
                                let mut max_y = f64::MIN;
                                for n in &nodes {
                                    min_x = min_x.min(n.x);
                                    min_y = min_y.min(n.y);
                                    max_x = max_x.max(n.x + n.width);
                                    max_y = max_y.max(n.y + n.height);
                                }
                                let content_w = (max_x - min_x).max(120.0);
                                let content_h = (max_y - min_y).max(120.0);
                                let fit_z = (720.0 / content_w).min(460.0 / content_h).clamp(0.3, 1.5);
                                zoom.set(fit_z);
                                pan.set(Vec2::new(100.0 - min_x * fit_z, 90.0 - min_y * fit_z));
                            }
                        },
                        "Fit"
                    }
                    Separator { orientation: SeparatorOrientation::Vertical, class: "h-4 mx-0.5" }
                    Toggle {
                        variant: ToggleVariant::Default,
                        size: ToggleSize::Sm,
                        pressed: is_snap_grid,
                        title: "Snap to 24px Grid",
                        class: "h-7 px-2 text-[11px]",
                        on_pressed_change: move |next| snap_to_grid.set(next),
                        "Snap"
                    }
                    Toggle {
                        variant: ToggleVariant::Default,
                        size: ToggleSize::Sm,
                        pressed: show_grid,
                        title: "Toggle Dot Grid",
                        class: "h-7 w-7 p-0",
                        on_pressed_change: move |next| {
                            push_history();
                            doc.write().show_grid = next;
                            sync_to_state();
                        },
                        GridIcon { size: 14 }
                    }
                    Button {
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Xs,
                        title: "Export vector SVG",
                        class: "h-7 px-2 text-[11px]",
                        onclick: move |_| {
                            let svg = export_canvas_svg(&doc.read(), dark);
                            let default_name = format!("{}.svg", canvas_title_draft().trim());
                            if let Some(save_path) = rfd::FileDialog::new()
                                .set_file_name(&default_name)
                                .add_filter("SVG Vector", &["svg"])
                                .save_file()
                            {
                                match std::fs::write(&save_path, svg) {
                                    Ok(()) => state.notify(format!("Exported SVG to {}", save_path.display())),
                                    Err(err) => state.notify(format!("SVG export failed: {err}")),
                                }
                            }
                        },
                        "SVG"
                    }
                }

                svg {
                    class: "{svg_layer_cls}",
                    style: "{svg_cursor}",
                    onmousemove: move |e: MouseEvent| {
                        let c = e.client_coordinates();
                        let el = e.element_coordinates();
                        let curr = Vec2::new(c.x, c.y);
                        let p = pan();
                        let z = zoom().max(0.25);
                        let shift = e.modifiers().shift() || shift_held();
                        shift_held.set(shift);

                        match drag_action() {
                            DragAction::None => {
                                if matches!(current_tool, CanvasTool::Line | CanvasTool::Arrow) {
                                    let world_pt = Vec2::new((el.x - p.x) / z, (el.y - p.y) / z);
                                    let d = doc.read();
                                    let found = d
                                        .hit_test_node(world_pt)
                                        .and_then(|n| d.nearest_anchor(&n.id, world_pt).map(|(s, pt)| (n.id.clone(), s, pt)));
                                    hover_port.set(found);
                                } else if hover_port().is_some() {
                                    hover_port.set(None);
                                }
                            }
                            DragAction::Panning { last_client } => {
                                pan.set(Vec2::new(
                                    p.x + (curr.x - last_client.x),
                                    p.y + (curr.y - last_client.y),
                                ));
                                drag_action.set(DragAction::Panning { last_client: curr });
                            }
                            DragAction::MovingNodes {
                                primary_id,
                                start_client,
                                last_client,
                                moved,
                                allow_open,
                            } => {
                                if !moved && curr.distance(start_client) <= 4.0 {
                                    // Preserve click intent against tiny micro-jitter on click
                                } else {
                                    if !moved {
                                        push_history();
                                    }
                                    let mut dx = (curr.x - last_client.x) / z;
                                    let mut dy = (curr.y - last_client.y) / z;
                                    if shift {
                                        if (curr.x - start_client.x).abs() >= (curr.y - start_client.y).abs() {
                                            dy = 0.0;
                                        } else {
                                            dx = 0.0;
                                        }
                                    }
                                    let sel = selected_nodes();
                                    let mut d = doc.write();
                                    for node in &mut d.nodes {
                                        if !node.locked && (node.id == primary_id || sel.contains(&node.id)) {
                                            node.x += dx;
                                            node.y += dy;
                                        }
                                    }
                                    drop(d);
                                    drag_action.set(DragAction::MovingNodes {
                                        primary_id,
                                        start_client,
                                        last_client: curr,
                                        moved: true,
                                        allow_open,
                                    });
                                }
                            }
                            DragAction::ResizingNode {
                                node_id,
                                handle,
                                last_client,
                                aspect_ratio,
                            } => {
                                let dx = (curr.x - last_client.x) / z;
                                let dy = (curr.y - last_client.y) / z;
                                if let Some(node) = doc.write().node_by_id_mut(&node_id) {
                                    if !node.locked {
                                        match handle {
                                            ResizeHandle::E => {
                                                node.width = (node.width + dx).max(24.0);
                                            }
                                            ResizeHandle::W => {
                                                let nw = (node.width - dx).max(24.0);
                                                node.x += node.width - nw;
                                                node.width = nw;
                                            }
                                            ResizeHandle::S => {
                                                node.height = (node.height + dy).max(20.0);
                                            }
                                            ResizeHandle::N => {
                                                let nh = (node.height - dy).max(20.0);
                                                node.y += node.height - nh;
                                                node.height = nh;
                                            }
                                            ResizeHandle::Se => {
                                                let nw = (node.width + dx).max(24.0);
                                                let nh = if shift {
                                                    (nw / aspect_ratio.unwrap_or(1.0)).max(20.0)
                                                } else {
                                                    (node.height + dy).max(20.0)
                                                };
                                                node.width = nw;
                                                node.height = nh;
                                            }
                                            ResizeHandle::Sw => {
                                                let nw = (node.width - dx).max(24.0);
                                                node.x += node.width - nw;
                                                node.width = nw;
                                                node.height = if shift {
                                                    (nw / aspect_ratio.unwrap_or(1.0)).max(20.0)
                                                } else {
                                                    (node.height + dy).max(20.0)
                                                };
                                            }
                                            ResizeHandle::Ne => {
                                                let nw = (node.width + dx).max(24.0);
                                                let nh = if shift {
                                                    (nw / aspect_ratio.unwrap_or(1.0)).max(20.0)
                                                } else {
                                                    (node.height - dy).max(20.0)
                                                };
                                                node.y += node.height - nh;
                                                node.width = nw;
                                                node.height = nh;
                                            }
                                            ResizeHandle::Nw => {
                                                let nw = (node.width - dx).max(24.0);
                                                let nh = if shift {
                                                    (nw / aspect_ratio.unwrap_or(1.0)).max(20.0)
                                                } else {
                                                    (node.height - dy).max(20.0)
                                                };
                                                node.x += node.width - nw;
                                                node.y += node.height - nh;
                                                node.width = nw;
                                                node.height = nh;
                                            }
                                        }
                                    }
                                }
                                drag_action.set(DragAction::ResizingNode {
                                    node_id,
                                    handle,
                                    last_client: curr,
                                    aspect_ratio,
                                });
                            }
                            DragAction::MarqueeSelect {
                                start_world,
                                start_client,
                                ..
                            } => {
                                let curr_world = Vec2::new(
                                    start_world.x + (curr.x - start_client.x) / z,
                                    start_world.y + (curr.y - start_client.y) / z,
                                );
                                drag_action.set(DragAction::MarqueeSelect {
                                    start_world,
                                    curr_world,
                                    start_client,
                                });
                            }
                            DragAction::CreatingShape {
                                tool: t,
                                start_world,
                                start_client,
                                ..
                            } => {
                                let mut curr_world = Vec2::new(
                                    start_world.x + (curr.x - start_client.x) / z,
                                    start_world.y + (curr.y - start_client.y) / z,
                                );
                                if shift {
                                    let dx = curr_world.x - start_world.x;
                                    let dy = curr_world.y - start_world.y;
                                    let side = dx.abs().max(dy.abs());
                                    curr_world = Vec2::new(
                                        start_world.x + side * dx.signum(),
                                        start_world.y + side * dy.signum(),
                                    );
                                }
                                drag_action.set(DragAction::CreatingShape {
                                    tool: t,
                                    start_world,
                                    curr_world,
                                    start_client,
                                });
                            }
                            DragAction::DrawingFreehand {
                                mut points,
                                start_client,
                                last_world,
                            } => {
                                let curr_world = Vec2::new(
                                    points[0].x + (curr.x - start_client.x) / z,
                                    points[0].y + (curr.y - start_client.y) / z,
                                );
                                if curr_world.distance(last_world) >= 3.0 {
                                    points.push(curr_world);
                                    drag_action.set(DragAction::DrawingFreehand {
                                        points,
                                        start_client,
                                        last_world: curr_world,
                                    });
                                }
                            }
                            DragAction::DrawingConnector {
                                arrow_kind,
                                from_node,
                                from_side,
                                start_world,
                                start_client,
                                ..
                            } => {
                                let raw_world = Vec2::new(
                                    start_world.x + (curr.x - start_client.x) / z,
                                    start_world.y + (curr.y - start_client.y) / z,
                                );
                                let mut curr_world = if shift {
                                    raw_world.snap_angle_45(start_world)
                                } else {
                                    raw_world
                                };
                                let d = doc.read();
                                let snapped_port = d
                                    .hit_test_node(raw_world)
                                    .filter(|n| Some(&n.id) != from_node.as_ref())
                                    .and_then(|n| d.nearest_anchor(&n.id, raw_world).map(|(s, pt)| (n.id.clone(), s, pt)));
                                if let Some((_, _, pt)) = &snapped_port {
                                    curr_world = *pt;
                                }
                                hover_port.set(snapped_port);
                                drop(d);
                                drag_action.set(DragAction::DrawingConnector {
                                    arrow_kind,
                                    from_node,
                                    from_side,
                                    start_world,
                                    curr_world,
                                    start_client,
                                });
                            }
                        }
                    },
                    onmouseup: move |_| {
                        match drag_action() {
                            DragAction::MovingNodes { primary_id, moved, allow_open, .. } => {
                                if !moved && allow_open {
                                    let open_kind = doc.read().node_by_id(&primary_id).map(|n| n.kind.clone());
                                    drag_action.set(DragAction::None);
                                    match open_kind {
                                        Some(CanvasNodeKind::File { file }) => {
                                            state.open_wikilink(&file);
                                            return;
                                        }
                                        Some(CanvasNodeKind::Schema { .. }) => {
                                            state.open_db_builder_tab();
                                            return;
                                        }
                                        _ => {}
                                    }
                                } else if moved {
                                    if is_snap_grid {
                                        let sel = selected_nodes();
                                        let mut d = doc.write();
                                        for node in &mut d.nodes {
                                            if !node.locked && (node.id == primary_id || sel.contains(&node.id)) {
                                                node.x = (node.x / 24.0).round() * 24.0;
                                                node.y = (node.y / 24.0).round() * 24.0;
                                            }
                                        }
                                    } else {
                                        // Apply smart alignment snap on release if within tolerance
                                        let (gx, gy) = compute_snap_guides(&doc.read(), &primary_id);
                                        let mut dx_snap = 0.0;
                                        let mut dy_snap = 0.0;
                                        if let Some(node) = doc.read().node_by_id(&primary_id) {
                                            if let Some(tx) = gx {
                                                for cand in [node.x, node.x + node.width * 0.5, node.x + node.width] {
                                                    if (cand - tx).abs() < 5.0 {
                                                        dx_snap = tx - cand;
                                                        break;
                                                    }
                                                }
                                            }
                                            if let Some(ty) = gy {
                                                for cand in [node.y, node.y + node.height * 0.5, node.y + node.height] {
                                                    if (cand - ty).abs() < 5.0 {
                                                        dy_snap = ty - cand;
                                                        break;
                                                    }
                                                }
                                            }
                                        }
                                        if dx_snap.abs() > 0.01 || dy_snap.abs() > 0.01 {
                                            let sel = selected_nodes();
                                            let mut d = doc.write();
                                            for node in &mut d.nodes {
                                                if !node.locked && (node.id == primary_id || sel.contains(&node.id)) {
                                                    node.x += dx_snap;
                                                    node.y += dy_snap;
                                                }
                                            }
                                        }
                                    }
                                    sync_to_state();
                                }
                            }
                            DragAction::ResizingNode { .. } => {
                                sync_to_state();
                            }
                            DragAction::MarqueeSelect { start_world, curr_world, .. } => {
                                let box_rect = Rect::from_points(start_world, curr_world);
                                if box_rect.w > 4.0 || box_rect.h > 4.0 {
                                    let hits: Vec<String> = doc
                                        .read()
                                        .nodes
                                        .iter()
                                        .filter(|n| n.bounds().intersects(box_rect))
                                        .map(|n| n.id.clone())
                                        .collect();
                                    selected_nodes.set(hits);
                                    selected_edge.set(None);
                                }
                            }
                            DragAction::CreatingShape { tool: t, start_world, curr_world, .. } => {
                                if let Some((kind, def_w, def_h)) = shape_from_tool(t) {
                                    let raw_w = (curr_world.x - start_world.x).abs();
                                    let raw_h = (curr_world.y - start_world.y).abs();
                                    let (mut x, mut y, mut w, mut h) = if raw_w < 8.0 && raw_h < 8.0 {
                                        (start_world.x, start_world.y, def_w, def_h)
                                    } else {
                                        (
                                            start_world.x.min(curr_world.x),
                                            start_world.y.min(curr_world.y),
                                            raw_w.max(24.0),
                                            raw_h.max(20.0),
                                        )
                                    };
                                    if is_snap_grid {
                                        x = (x / 24.0).round() * 24.0;
                                        y = (y / 24.0).round() * 24.0;
                                        w = (w / 24.0).round().max(1.0) * 24.0;
                                        h = (h / 24.0).round().max(1.0) * 24.0;
                                    }
                                    push_history();
                                    let id = next_id("node");
                                    let new_node = CanvasNode::new(id.clone(), kind, x, y, w, h);
                                    if matches!(t, CanvasTool::Frame | CanvasTool::Section) {
                                        doc.write().nodes.insert(0, new_node);
                                    } else {
                                        doc.write().nodes.push(new_node);
                                    }
                                    selected_nodes.set(vec![id]);
                                    selected_edge.set(None);
                                    tool.set(CanvasTool::Select);
                                    sync_to_state();
                                }
                            }
                            DragAction::DrawingFreehand { points, .. } => {
                                if let Some(node) = CanvasNode::from_freehand_points(next_id("path"), &points, false) {
                                    push_history();
                                    let id = node.id.clone();
                                    doc.write().nodes.push(node);
                                    selected_nodes.set(vec![id]);
                                    selected_edge.set(None);
                                    sync_to_state();
                                }
                            }
                            DragAction::DrawingConnector {
                                arrow_kind,
                                from_node,
                                from_side,
                                start_world,
                                curr_world,
                                ..
                            } if start_world.distance(curr_world) >= 8.0 => {
                                push_history();
                                let mut d = doc.write();
                                let target_port = hover_port().or_else(|| {
                                    d.hit_test_node(curr_world).and_then(|n| {
                                        d.nearest_anchor(&n.id, curr_world).map(|(s, pt)| (n.id.clone(), s, pt))
                                    })
                                });
                                let edge = if let (Some(fid), Some((tid, t_side, _))) = (from_node.clone(), target_port.clone()) {
                                    if fid != tid {
                                        let fs = from_side.unwrap_or_else(|| {
                                            d.node_by_id(&fid)
                                                .zip(d.node_by_id(&tid))
                                                .map(|(f, t)| CanvasDocument::auto_sides(f, t).0)
                                                .unwrap_or(EdgeSide::Right)
                                        });
                                        Some(CanvasEdge::new_connected(
                                            next_id("edge"),
                                            fid,
                                            fs,
                                            tid,
                                            t_side,
                                            arrow_kind,
                                            EdgeStyle::Curved,
                                        ))
                                    } else {
                                        None
                                    }
                                } else {
                                    Some(CanvasEdge::new_free(
                                        next_id("edge"),
                                        start_world,
                                        curr_world,
                                        arrow_kind,
                                    ))
                                };
                                if let Some(ed) = edge {
                                    let eid = ed.id.clone();
                                    d.edges.push(ed);
                                    selected_edge.set(Some(eid));
                                    selected_nodes.set(Vec::new());
                                }
                                drop(d);
                                hover_port.set(None);
                                tool.set(CanvasTool::Select);
                                sync_to_state();
                            }
                            _ => {}
                        }
                        drag_action.set(DragAction::None);
                    },
                    onwheel: move |e: WheelEvent| {
                        e.prevent_default();
                        let dy = match e.delta() {
                            WheelDelta::Pixels(v) => v.y,
                            WheelDelta::Lines(v) => v.y * 24.0,
                            WheelDelta::Pages(v) => v.y * 200.0,
                        };
                        let ctrl = e.modifiers().ctrl() || e.modifiers().meta();
                        let el = e.element_coordinates();
                        let old_z = zoom().max(0.25);
                        let old_p = pan();
                        if !ctrl {
                            let world_pt = Vec2::new((el.x - old_p.x) / old_z, (el.y - old_p.y) / old_z);
                            let sel = selected_nodes();
                            if let Some(hit_id) = doc
                                .read()
                                .nodes
                                .iter()
                                .rev()
                                .find(|n| {
                                    sel.contains(&n.id)
                                        && matches!(n.kind, CanvasNodeKind::File { .. })
                                        && n.bounds().contains_point(world_pt)
                                })
                                .map(|n| n.id.clone())
                            {
                                let mut map = node_scrolls.write();
                                let cur = map.get(&hit_id).copied().unwrap_or(0.0);
                                map.insert(hit_id, (cur + dy * 0.65).clamp(0.0, 2400.0));
                                return;
                            }
                        }
                        let factor = if dy < 0.0 { 1.1 } else { 0.9 };
                        let new_z = (old_z * factor).clamp(0.25, 4.0);
                        let scale_ratio = new_z / old_z;
                        pan.set(Vec2::new(
                            el.x - (el.x - old_p.x) * scale_ratio,
                            el.y - (el.y - old_p.y) * scale_ratio,
                        ));
                        zoom.set(new_z);
                    },

                    defs {
                        pattern {
                            id: "canvas-dot-grid",
                            width: "{grid_step}",
                            height: "{grid_step}",
                            x: "{current_pan.x}",
                            y: "{current_pan.y}",
                            pattern_units: "userSpaceOnUse",
                            circle {
                                cx: "1.5",
                                cy: "1.5",
                                r: "1.2",
                                fill: "{grid_dot_color}",
                            }
                        }
                        marker {
                            id: "figma-arrow-end",
                            view_box: "0 0 10 10",
                            ref_x: "8.5",
                            ref_y: "5",
                            marker_width: "6.5",
                            marker_height: "6.5",
                            orient: "auto-start-reverse",
                            path {
                                d: "M 0 1.5 L 9 5 L 0 8.5 z",
                                fill: "context-stroke",
                            }
                        }
                        marker {
                            id: "figma-arrow-start",
                            view_box: "0 0 10 10",
                            ref_x: "1.5",
                            ref_y: "5",
                            marker_width: "6.5",
                            marker_height: "6.5",
                            orient: "auto-start-reverse",
                            path {
                                d: "M 10 1.5 L 1 5 L 10 8.5 z",
                                fill: "context-stroke",
                            }
                        }
                    }

                    // Background Artboard Hit Surface
                    rect {
                        x: "0",
                        y: "0",
                        width: "100%",
                        height: "100%",
                        fill: if show_grid { "url(#canvas-dot-grid)" } else { "transparent" },
                        oncontextmenu: move |e: MouseEvent| {
                            e.prevent_default();
                            e.stop_propagation();
                            let el = e.element_coordinates();
                            right_sheet.set(Some(RightClickSheet::Canvas { x: el.x, y: el.y }));
                        },
                        onmousedown: move |e: MouseEvent| {
                            open_tool_menu.set(None);
                            let c = e.client_coordinates();
                            let el = e.element_coordinates();
                            let client_pt = Vec2::new(c.x, c.y);
                            let p = pan();
                            let z = zoom().max(0.25);
                            let world_pt = Vec2::new((el.x - p.x) / z, (el.y - p.y) / z);

                            if let Some(eid) = editing_node() {
                                push_history();
                                if let Some(node) = doc.write().node_by_id_mut(&eid) {
                                    node.set_text(editing_text());
                                }
                                editing_node.set(None);
                                sync_to_state();
                            }
                            selected_nodes.set(Vec::new());
                            selected_edge.set(None);
                            right_sheet.set(None);

                            if is_space_pan || e.data().trigger_button() == Some(MouseButton::Auxiliary) {
                                drag_action.set(DragAction::Panning { last_client: client_pt });
                                return;
                            }

                            match current_tool {
                                CanvasTool::Select => {
                                    drag_action.set(DragAction::MarqueeSelect {
                                        start_world: world_pt,
                                        curr_world: world_pt,
                                        start_client: client_pt,
                                    });
                                }
                                CanvasTool::Pan => {
                                    drag_action.set(DragAction::Panning { last_client: client_pt });
                                }
                                CanvasTool::Frame
                                | CanvasTool::Section
                                | CanvasTool::Rect
                                | CanvasTool::RoundedRect
                                | CanvasTool::Ellipse
                                | CanvasTool::Diamond
                                | CanvasTool::Hexagon
                                | CanvasTool::Triangle
                                | CanvasTool::Star
                                | CanvasTool::Pill
                                | CanvasTool::Text
                                | CanvasTool::Code => {
                                    drag_action.set(DragAction::CreatingShape {
                                        tool: current_tool,
                                        start_world: world_pt,
                                        curr_world: world_pt,
                                        start_client: client_pt,
                                    });
                                }
                                CanvasTool::Pen => {
                                    drag_action.set(DragAction::DrawingFreehand {
                                        points: vec![world_pt],
                                        start_client: client_pt,
                                        last_world: world_pt,
                                    });
                                }
                                CanvasTool::Line => {
                                    drag_action.set(DragAction::DrawingConnector {
                                        arrow_kind: ArrowKind::None,
                                        from_node: None,
                                        from_side: None,
                                        start_world: world_pt,
                                        curr_world: world_pt,
                                        start_client: client_pt,
                                    });
                                }
                                CanvasTool::Arrow => {
                                    drag_action.set(DragAction::DrawingConnector {
                                        arrow_kind: ArrowKind::End,
                                        from_node: None,
                                        from_side: None,
                                        start_world: world_pt,
                                        curr_world: world_pt,
                                        start_client: client_pt,
                                    });
                                }
                            }
                        },
                    }

                    // World-Space Transform Group
                    g {
                        transform: "translate({current_pan.x}, {current_pan.y}) scale({current_zoom})",

                        // Vector Lines & Arrows
                        for (edge, path_d, label_pt) in rendered_edges {
                            {
                                let edge_id = edge.id.clone();
                                let edge_id_ctx = edge.id.clone();
                                let is_edge_sel = current_sel_edge.as_deref() == Some(edge_id.as_str());
                                let base_stroke = edge
                                    .stroke_color
                                    .clone()
                                    .unwrap_or_else(|| default_edge_stroke.to_string());
                                let stroke_col = if is_edge_sel {
                                    figma_blue.to_string()
                                } else {
                                    base_stroke
                                };
                                let stroke_w = if is_edge_sel {
                                    edge.stroke_width + 0.8
                                } else {
                                    edge.stroke_width
                                };
                                let dash = if edge.dashed { "6 4" } else { "none" };
                                let marker_end = match edge.arrow_kind {
                                    ArrowKind::None => "none",
                                    ArrowKind::End | ArrowKind::Both => "url(#figma-arrow-end)",
                                };
                                let marker_start = match edge.arrow_kind {
                                    ArrowKind::Both => "url(#figma-arrow-start)",
                                    _ => "none",
                                };
                                let label_txt = edge.label.clone();
                                rsx! {
                                    g {
                                        path {
                                            d: "{path_d}",
                                            fill: "none",
                                            stroke: "transparent",
                                            stroke_width: "14",
                                            style: "cursor: pointer;",
                                            oncontextmenu: move |e: MouseEvent| {
                                                e.prevent_default();
                                                e.stop_propagation();
                                                let el = e.client_coordinates();
                                                selected_nodes.set(Vec::new());
                                                selected_edge.set(Some(edge_id_ctx.clone()));
                                                right_sheet.set(Some(RightClickSheet::Edge {
                                                    id: edge_id_ctx.clone(),
                                                    x: el.x,
                                                    y: el.y,
                                                }));
                                            },
                                            onmousedown: move |e: MouseEvent| {
                                                e.stop_propagation();
                                                right_sheet.set(None);
                                                selected_nodes.set(Vec::new());
                                                selected_edge.set(Some(edge_id.clone()));
                                            },
                                        }
                                        path {
                                            d: "{path_d}",
                                            fill: "none",
                                            stroke: "{stroke_col}",
                                            stroke_width: "{stroke_w}",
                                            stroke_dasharray: "{dash}",
                                            marker_start: "{marker_start}",
                                            marker_end: "{marker_end}",
                                            pointer_events: "none",
                                        }
                                        if !label_txt.trim().is_empty() {
                                            text {
                                                x: "{label_pt.x}",
                                                y: "{label_pt.y - 6.0}",
                                                text_anchor: "middle",
                                                font_size: "11",
                                                fill: "{sub_text_color}",
                                                pointer_events: "none",
                                                "{label_txt}"
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // Frustum-Culled Vector Nodes
                        for node in visible_nodes {
                            {
                                let node_id = node.id.clone();
                                let node_id_ctx = node.id.clone();
                                let node_id_dbl = node.id.clone();
                                let nid_nw = node.id.clone();
                                let nid_n = node.id.clone();
                                let nid_ne = node.id.clone();
                                let nid_e = node.id.clone();
                                let nid_se = node.id.clone();
                                let nid_s = node.id.clone();
                                let nid_sw = node.id.clone();
                                let nid_w = node.id.clone();
                                let is_selected = current_sel_nodes.iter().any(|id| id == &node_id);
                                let is_primary_selected = current_sel_node.as_deref() == Some(node_id.as_str()) && current_sel_nodes.len() == 1;
                                let is_locked = node.locked;

                                let fill_col = node.effective_fill(dark);
                                let border_col = node.effective_border(dark);
                                let text_col = node.effective_text_color(dark);
                                let stroke_col = if is_selected {
                                    figma_blue.to_string()
                                } else {
                                    border_col
                                };
                                let stroke_w = node.border_width;

                                let title_text = node.title_or_text().to_string();
                                let font_sz = node.font_size.max(8.0);
                                let max_chars = ((node.width - 16.0) / (font_sz * 0.56)).max(6.0) as usize;
                                let line_h = font_sz * 1.35;
                                let max_lines = ((node.height - 12.0) / line_h).max(1.0) as usize;
                                let wrapped = wrap_svg_lines(&title_text, max_chars, max_lines);

                                let x = node.x;
                                let y = node.y;
                                let w = node.width;
                                let h = node.height;
                                let cx = x + w * 0.5;
                                let cy = y + h * 0.5;
                                let aspect = (w / h.max(1.0)).max(0.1);
                                let is_shape = matches!(node.kind, CanvasNodeKind::Shape { .. });
                                let radius = node.border_radius.unwrap_or(match node.kind {
                                    CanvasNodeKind::Shape { shape: VectorShape::Pill, .. } => (h * 0.5).min(999.0),
                                    CanvasNodeKind::Shape { shape: VectorShape::RoundedRect, .. } => 24.0,
                                    CanvasNodeKind::Shape { shape: VectorShape::Rectangle, .. } => 4.0,
                                    _ => 6.0,
                                });
                                let node_for_port = node.clone();
                                let dim_pill = if is_locked {
                                    format!("{:.0} × {:.0} 🔒", w, h)
                                } else {
                                    format!("{:.0} × {:.0}", w, h)
                                };

                                rsx! {
                                    g {
                                        key: "{node.id}",
                                        opacity: "{node.opacity}",
                                        style: if is_space_pan || current_tool == CanvasTool::Pan {
                                            "cursor: grab;"
                                        } else if matches!(current_tool, CanvasTool::Line | CanvasTool::Arrow) {
                                            "cursor: crosshair;"
                                        } else if matches!(node.kind, CanvasNodeKind::File { .. } | CanvasNodeKind::Schema { .. }) {
                                            "cursor: pointer;"
                                        } else {
                                            "cursor: move;"
                                        },
                                        oncontextmenu: move |e: MouseEvent| {
                                            e.prevent_default();
                                            e.stop_propagation();
                                            let c = e.client_coordinates();
                                            selected_edge.set(None);
                                            if !selected_nodes().contains(&node_id_ctx) {
                                                selected_nodes.set(vec![node_id_ctx.clone()]);
                                            }
                                            right_sheet.set(Some(RightClickSheet::Node {
                                                id: node_id_ctx.clone(),
                                                x: c.x,
                                                y: c.y,
                                            }));
                                        },
                                        onmousedown: move |e: MouseEvent| {
                                            e.stop_propagation();
                                            right_sheet.set(None);
                                            let c = e.client_coordinates();
                                            let el = e.element_coordinates();
                                            let pt = Vec2::new(c.x, c.y);

                                            if is_space_pan || current_tool == CanvasTool::Pan || e.data().trigger_button() == Some(MouseButton::Auxiliary) {
                                                drag_action.set(DragAction::Panning { last_client: pt });
                                                return;
                                            }

                                            let p = pan();
                                            let z = zoom().max(0.25);
                                            let world_pt = Vec2::new((el.x - p.x) / z, (el.y - p.y) / z);
                                            let nearest = [
                                                EdgeSide::Top,
                                                EdgeSide::Right,
                                                EdgeSide::Bottom,
                                                EdgeSide::Left,
                                            ]
                                            .into_iter()
                                            .map(|s| (s, node_for_port.anchor(s)))
                                            .min_by(|a, b| a.1.distance(world_pt).total_cmp(&b.1.distance(world_pt)))
                                            .unwrap_or((EdgeSide::Right, node_for_port.center()));

                                            match current_tool {
                                                CanvasTool::Line => {
                                                    drag_action.set(DragAction::DrawingConnector {
                                                        arrow_kind: ArrowKind::None,
                                                        from_node: Some(node_id.clone()),
                                                        from_side: Some(nearest.0),
                                                        start_world: nearest.1,
                                                        curr_world: nearest.1,
                                                        start_client: pt,
                                                    });
                                                }
                                                CanvasTool::Arrow => {
                                                    drag_action.set(DragAction::DrawingConnector {
                                                        arrow_kind: ArrowKind::End,
                                                        from_node: Some(node_id.clone()),
                                                        from_side: Some(nearest.0),
                                                        start_world: nearest.1,
                                                        curr_world: nearest.1,
                                                        start_client: pt,
                                                    });
                                                }
                                                _ => {
                                                    selected_edge.set(None);
                                                    let shift = e.modifiers().shift() || shift_held();
                                                    let mut sel = selected_nodes();
                                                    if shift {
                                                        if let Some(pos) = sel.iter().position(|id| id == &node_id) {
                                                            sel.remove(pos);
                                                        } else {
                                                            sel.push(node_id.clone());
                                                        }
                                                        selected_nodes.set(sel);
                                                    } else if !sel.contains(&node_id) {
                                                        selected_nodes.set(vec![node_id.clone()]);
                                                    }
                                                    if !is_locked {
                                                        let is_primary_plain = !shift
                                                            && current_tool == CanvasTool::Select
                                                            && e.data().trigger_button() == Some(MouseButton::Primary);
                                                        drag_action.set(DragAction::MovingNodes {
                                                            primary_id: node_id.clone(),
                                                            start_client: pt,
                                                            last_client: pt,
                                                            moved: false,
                                                            allow_open: is_primary_plain,
                                                        });
                                                    } else if !shift
                                                        && current_tool == CanvasTool::Select
                                                        && e.data().trigger_button() == Some(MouseButton::Primary)
                                                    {
                                                        match &node_for_port.kind {
                                                            CanvasNodeKind::File { file } => {
                                                                state.open_wikilink(file);
                                                            }
                                                            CanvasNodeKind::Schema { .. } => {
                                                                state.open_db_builder_tab();
                                                            }
                                                            _ => {}
                                                        }
                                                    }
                                                }
                                            }
                                        },
                                        ondoubleclick: move |e: MouseEvent| {
                                            e.stop_propagation();
                                            match &node.kind {
                                                CanvasNodeKind::File { file } => {
                                                    state.open_wikilink(file);
                                                }
                                                CanvasNodeKind::Schema { .. } => {
                                                    state.open_db_builder_tab();
                                                }
                                                _ => {
                                                    if !is_locked && !matches!(node.kind, CanvasNodeKind::Path { .. } | CanvasNodeKind::Image { .. }) {
                                                        editing_text.set(title_text.clone());
                                                        editing_node.set(Some(node_id_dbl.clone()));
                                                    }
                                                }
                                            }
                                        },

                                        match &node.kind {
                                            CanvasNodeKind::Frame { title } => {
                                                let title_col = if is_selected {
                                                    figma_blue.to_string()
                                                } else {
                                                    sub_text_color.to_string()
                                                };
                                                rsx! {
                                                    g {
                                                        rect {
                                                            x: "{x}",
                                                            y: "{y}",
                                                            width: "{w}",
                                                            height: "{h}",
                                                            rx: "{node.border_radius.unwrap_or(2.0)}",
                                                            fill: "{fill_col}",
                                                            stroke: "{stroke_col}",
                                                            stroke_width: "{stroke_w}",
                                                        }
                                                        text {
                                                            x: "{x + 2.0}",
                                                            y: "{y - 7.0}",
                                                            font_size: "11",
                                                            font_weight: "500",
                                                            fill: "{title_col}",
                                                            pointer_events: "none",
                                                            "{title}"
                                                        }
                                                    }
                                                }
                                            }
                                            CanvasNodeKind::Section { title } => {
                                                let pill_w = ((title.len() as f64) * 6.8 + 18.0).clamp(64.0, w - 16.0);
                                                rsx! {
                                                    g {
                                                        rect {
                                                            x: "{x}",
                                                            y: "{y}",
                                                            width: "{w}",
                                                            height: "{h}",
                                                            rx: "{node.border_radius.unwrap_or(14.0)}",
                                                            fill: "{fill_col}",
                                                            stroke: "{stroke_col}",
                                                            stroke_width: "{stroke_w}",
                                                        }
                                                        rect {
                                                            x: "{x + 10.0}",
                                                            y: "{y + 10.0}",
                                                            width: "{pill_w}",
                                                            height: "22",
                                                            rx: "6",
                                                            fill: if is_selected { figma_blue } else { "#4f46e5" },
                                                            pointer_events: "none",
                                                        }
                                                        text {
                                                            x: "{x + 19.0}",
                                                            y: "{y + 24.5}",
                                                            font_size: "11",
                                                            font_weight: "600",
                                                            fill: "#ffffff",
                                                            pointer_events: "none",
                                                            "{title}"
                                                        }
                                                    }
                                                }
                                            }
                                            CanvasNodeKind::Code { code, language } => {
                                                let code_lines: Vec<&str> = code.lines().collect();
                                                let max_code_lines = ((h - 38.0) / (font_sz * 1.4)).max(1.0) as usize;
                                                rsx! {
                                                    g {
                                                        rect {
                                                            x: "{x}",
                                                            y: "{y}",
                                                            width: "{w}",
                                                            height: "{h}",
                                                            rx: "{node.border_radius.unwrap_or(10.0)}",
                                                            fill: "{fill_col}",
                                                            stroke: "{stroke_col}",
                                                            stroke_width: "{stroke_w}",
                                                        }
                                                        rect {
                                                            x: "{x}",
                                                            y: "{y}",
                                                            width: "{w}",
                                                            height: "26",
                                                            rx: "{node.border_radius.unwrap_or(10.0)}",
                                                            fill: "rgba(255,255,255,0.04)",
                                                            pointer_events: "none",
                                                        }
                                                        line {
                                                            x1: "{x}",
                                                            y1: "{y + 26.0}",
                                                            x2: "{x + w}",
                                                            y2: "{y + 26.0}",
                                                            stroke: "#30363d",
                                                            stroke_width: "1",
                                                            pointer_events: "none",
                                                        }
                                                        circle { cx: "{x + 12.0}", cy: "{y + 13.0}", r: "3.5", fill: "#ff5f56", pointer_events: "none" }
                                                        circle { cx: "{x + 23.0}", cy: "{y + 13.0}", r: "3.5", fill: "#ffbd2e", pointer_events: "none" }
                                                        circle { cx: "{x + 34.0}", cy: "{y + 13.0}", r: "3.5", fill: "#27c93f", pointer_events: "none" }
                                                        text {
                                                            x: "{x + w - 10.0}",
                                                            y: "{y + 16.5}",
                                                            text_anchor: "end",
                                                            font_size: "10",
                                                            font_family: "ui-monospace, SFMono-Regular, Menlo, monospace",
                                                            fill: "#8b949e",
                                                            pointer_events: "none",
                                                            "{language}"
                                                        }
                                                        if current_editing.as_deref() != Some(node.id.as_str()) {
                                                            for (li, cline) in code_lines.iter().take(max_code_lines).enumerate() {
                                                                {
                                                                    let ly = y + 44.0 + (li as f64) * (font_sz * 1.4);
                                                                    rsx! {
                                                                        text {
                                                                            x: "{x + 12.0}",
                                                                            y: "{ly}",
                                                                            font_size: "{font_sz}",
                                                                            font_family: "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace",
                                                                            fill: "{text_col}",
                                                                            pointer_events: "none",
                                                                            "{cline}"
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                            CanvasNodeKind::Shape { shape: VectorShape::Ellipse, .. } => rsx! {
                                                ellipse {
                                                    cx: "{cx}",
                                                    cy: "{cy}",
                                                    rx: "{w * 0.5}",
                                                    ry: "{h * 0.5}",
                                                    fill: "{fill_col}",
                                                    stroke: "{stroke_col}",
                                                    stroke_width: "{stroke_w}",
                                                }
                                            },
                                            CanvasNodeKind::Shape { shape: VectorShape::Diamond, .. } => {
                                                let pts = format!(
                                                    "{cx},{y} {rx},{cy} {cx},{by} {x},{cy}",
                                                    rx = x + w,
                                                    by = y + h
                                                );
                                                rsx! {
                                                    polygon {
                                                        points: "{pts}",
                                                        fill: "{fill_col}",
                                                        stroke: "{stroke_col}",
                                                        stroke_width: "{stroke_w}",
                                                        stroke_linejoin: "round",
                                                    }
                                                }
                                            }
                                            CanvasNodeKind::Shape { shape: VectorShape::Hexagon, .. } => {
                                                let pts = hexagon_points(x, y, w, h);
                                                let rot = if node.rotation.abs() > 0.01 {
                                                    format!("rotate({} {} {})", node.rotation, cx, cy)
                                                } else {
                                                    String::new()
                                                };
                                                let dash = node.stroke_dash.as_deref().unwrap_or("");
                                                rsx! {
                                                    polygon {
                                                        points: "{pts}",
                                                        transform: "{rot}",
                                                        fill: "{fill_col}",
                                                        stroke: "{stroke_col}",
                                                        stroke_width: "{stroke_w}",
                                                        stroke_dasharray: "{dash}",
                                                        stroke_linejoin: "round",
                                                    }
                                                }
                                            }
                                            CanvasNodeKind::Shape { shape: VectorShape::Triangle, .. } => {
                                                let pts = triangle_points(x, y, w, h);
                                                let rot = if node.rotation.abs() > 0.01 {
                                                    format!("rotate({} {} {})", node.rotation, cx, cy)
                                                } else {
                                                    String::new()
                                                };
                                                let dash = node.stroke_dash.as_deref().unwrap_or("");
                                                rsx! {
                                                    polygon {
                                                        points: "{pts}",
                                                        transform: "{rot}",
                                                        fill: "{fill_col}",
                                                        stroke: "{stroke_col}",
                                                        stroke_width: "{stroke_w}",
                                                        stroke_dasharray: "{dash}",
                                                        stroke_linejoin: "round",
                                                    }
                                                }
                                            }
                                            CanvasNodeKind::Shape { shape: VectorShape::Star, .. } => {
                                                let pts = star_points(x, y, w, h);
                                                let rot = if node.rotation.abs() > 0.01 {
                                                    format!("rotate({} {} {})", node.rotation, cx, cy)
                                                } else {
                                                    String::new()
                                                };
                                                let dash = node.stroke_dash.as_deref().unwrap_or("");
                                                rsx! {
                                                    polygon {
                                                        points: "{pts}",
                                                        transform: "{rot}",
                                                        fill: "{fill_col}",
                                                        stroke: "{stroke_col}",
                                                        stroke_width: "{stroke_w}",
                                                        stroke_dasharray: "{dash}",
                                                        stroke_linejoin: "round",
                                                    }
                                                }
                                            }
                                            CanvasNodeKind::Path { points, closed } => {
                                                let d = world_path_for_node(&node, points, *closed);
                                                let rot = if node.rotation.abs() > 0.01 {
                                                    format!("rotate({} {} {})", node.rotation, cx, cy)
                                                } else {
                                                    String::new()
                                                };
                                                let dash = node.stroke_dash.as_deref().unwrap_or("");
                                                rsx! {
                                                    g {
                                                        transform: "{rot}",
                                                        path {
                                                            d: "{d}",
                                                            fill: "none",
                                                            stroke: "transparent",
                                                            stroke_width: "14",
                                                        }
                                                        path {
                                                            d: "{d}",
                                                            fill: "{fill_col}",
                                                            stroke: "{stroke_col}",
                                                            stroke_width: "{stroke_w}",
                                                            stroke_dasharray: "{dash}",
                                                            stroke_linecap: "round",
                                                            stroke_linejoin: "round",
                                                        }
                                                    }
                                                }
                                            }
                                            CanvasNodeKind::Image { src } => rsx! {
                                                g {
                                                    image {
                                                        href: "{src}",
                                                        x: "{x}",
                                                        y: "{y}",
                                                        width: "{w}",
                                                        height: "{h}",
                                                        preserve_aspect_ratio: "xMidYMid meet",
                                                    }
                                                    if stroke_w > 0.0 {
                                                        rect {
                                                            x: "{x}",
                                                            y: "{y}",
                                                            width: "{w}",
                                                            height: "{h}",
                                                            rx: "{radius}",
                                                            ry: "{radius}",
                                                            fill: "none",
                                                            stroke: "{stroke_col}",
                                                            stroke_width: "{stroke_w}",
                                                            pointer_events: "none",
                                                        }
                                                    }
                                                }
                                            },
                                            CanvasNodeKind::File { file } => {
                                                let vault_root = (state.vault)().map(|v| v.root_path);
                                                let watcher_gen = (state.vault_watcher_gen)();
                                                let active_db_schema = Some((state.db_schema)());
                                                let scroll_y = node_scrolls().get(&node.id).copied().unwrap_or(0.0);
                                                rsx! {
                                                    NoteCardNode {
                                                        node: node.clone(),
                                                        file: file.clone(),
                                                        vault_root,
                                                        watcher_gen,
                                                        active_db_schema,
                                                        scroll_y,
                                                        is_selected,
                                                        dark,
                                                        figma_blue: figma_blue.to_string(),
                                                    }
                                                }
                                            },
                                            CanvasNodeKind::Schema { title, engine, code } => rsx! {
                                                SchemaCardNode {
                                                    node: node.clone(),
                                                    title: title.clone(),
                                                    engine: engine.clone(),
                                                    code: code.clone(),
                                                    is_selected,
                                                    dark,
                                                    figma_blue: figma_blue.to_string(),
                                                }
                                            },
                                            _ => rsx! {
                                                rect {
                                                    x: "{x}",
                                                    y: "{y}",
                                                    width: "{w}",
                                                    height: "{h}",
                                                    rx: "{radius}",
                                                    ry: "{radius}",
                                                    fill: "{fill_col}",
                                                    stroke: "{stroke_col}",
                                                    stroke_width: "{stroke_w}",
                                                }
                                            },
                                        }

                                        if current_editing.as_deref() != Some(node.id.as_str())
                                            && !title_text.is_empty()
                                            && !matches!(
                                                node.kind,
                                                CanvasNodeKind::Frame { .. }
                                                    | CanvasNodeKind::Section { .. }
                                                    | CanvasNodeKind::Code { .. }
                                                    | CanvasNodeKind::File { .. }
                                                    | CanvasNodeKind::Schema { .. }
                                            )
                                        {
                                            if is_shape {
                                                for (idx, line) in wrapped.iter().enumerate() {
                                                    {
                                                        let total = wrapped.len() as f64;
                                                        let start_y = cy - (total - 1.0) * (line_h * 0.5) + font_sz * 0.35;
                                                        let ly = start_y + (idx as f64) * line_h;
                                                        rsx! {
                                                            text {
                                                                x: "{cx}",
                                                                y: "{ly}",
                                                                text_anchor: "middle",
                                                                font_size: "{font_sz}",
                                                                font_weight: "500",
                                                                fill: "{text_col}",
                                                                pointer_events: "none",
                                                                "{line}"
                                                            }
                                                        }
                                                    }
                                                }
                                            } else {
                                                for (idx, line) in wrapped.iter().enumerate() {
                                                    {
                                                        let ly = y + font_sz + 6.0 + (idx as f64) * line_h;
                                                        rsx! {
                                                            text {
                                                                x: "{x + 8.0}",
                                                                y: "{ly}",
                                                                font_size: "{font_sz}",
                                                                fill: "{text_col}",
                                                                pointer_events: "none",
                                                                "{line}"
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }

                                        // Figma 8-Handle Selection Box + Blue Dimension Pill
                                        if is_selected {
                                            rect {
                                                x: "{x}",
                                                y: "{y}",
                                                width: "{w}",
                                                height: "{h}",
                                                fill: "none",
                                                stroke: "{figma_blue}",
                                                stroke_width: "1.2",
                                                pointer_events: "none",
                                            }
                                            if is_primary_selected {
                                                rect {
                                                    x: "{cx - 38.0}",
                                                    y: "{y + h + 8.0}",
                                                    width: "76",
                                                    height: "18",
                                                    rx: "4",
                                                    fill: "{figma_blue}",
                                                    pointer_events: "none",
                                                }
                                                text {
                                                    x: "{cx}",
                                                    y: "{y + h + 20.5}",
                                                    text_anchor: "middle",
                                                    font_size: "10.5",
                                                    font_weight: "600",
                                                    fill: "#ffffff",
                                                    pointer_events: "none",
                                                    "{dim_pill}"
                                                }
                                            }
                                            if is_primary_selected && !is_locked {
                                                rect {
                                                    x: "{x - 4.0}", y: "{y - 4.0}", width: "8", height: "8", rx: "1",
                                                    fill: "#ffffff", stroke: "{figma_blue}", stroke_width: "1.5",
                                                    style: "cursor: nwse-resize;",
                                                    onmousedown: move |e: MouseEvent| {
                                                        e.stop_propagation();
                                                        push_history();
                                                        let c = e.client_coordinates();
                                                        drag_action.set(DragAction::ResizingNode { node_id: nid_nw.clone(), handle: ResizeHandle::Nw, last_client: Vec2::new(c.x, c.y), aspect_ratio: Some(aspect) });
                                                    },
                                                }
                                                rect {
                                                    x: "{cx - 4.0}", y: "{y - 4.0}", width: "8", height: "8", rx: "1",
                                                    fill: "#ffffff", stroke: "{figma_blue}", stroke_width: "1.5",
                                                    style: "cursor: ns-resize;",
                                                    onmousedown: move |e: MouseEvent| {
                                                        e.stop_propagation();
                                                        push_history();
                                                        let c = e.client_coordinates();
                                                        drag_action.set(DragAction::ResizingNode { node_id: nid_n.clone(), handle: ResizeHandle::N, last_client: Vec2::new(c.x, c.y), aspect_ratio: Some(aspect) });
                                                    },
                                                }
                                                rect {
                                                    x: "{x + w - 4.0}", y: "{y - 4.0}", width: "8", height: "8", rx: "1",
                                                    fill: "#ffffff", stroke: "{figma_blue}", stroke_width: "1.5",
                                                    style: "cursor: nesw-resize;",
                                                    onmousedown: move |e: MouseEvent| {
                                                        e.stop_propagation();
                                                        push_history();
                                                        let c = e.client_coordinates();
                                                        drag_action.set(DragAction::ResizingNode { node_id: nid_ne.clone(), handle: ResizeHandle::Ne, last_client: Vec2::new(c.x, c.y), aspect_ratio: Some(aspect) });
                                                    },
                                                }
                                                rect {
                                                    x: "{x + w - 4.0}", y: "{cy - 4.0}", width: "8", height: "8", rx: "1",
                                                    fill: "#ffffff", stroke: "{figma_blue}", stroke_width: "1.5",
                                                    style: "cursor: ew-resize;",
                                                    onmousedown: move |e: MouseEvent| {
                                                        e.stop_propagation();
                                                        push_history();
                                                        let c = e.client_coordinates();
                                                        drag_action.set(DragAction::ResizingNode { node_id: nid_e.clone(), handle: ResizeHandle::E, last_client: Vec2::new(c.x, c.y), aspect_ratio: Some(aspect) });
                                                    },
                                                }
                                                rect {
                                                    x: "{x + w - 4.0}", y: "{y + h - 4.0}", width: "8", height: "8", rx: "1",
                                                    fill: "#ffffff", stroke: "{figma_blue}", stroke_width: "1.5",
                                                    style: "cursor: nwse-resize;",
                                                    onmousedown: move |e: MouseEvent| {
                                                        e.stop_propagation();
                                                        push_history();
                                                        let c = e.client_coordinates();
                                                        drag_action.set(DragAction::ResizingNode { node_id: nid_se.clone(), handle: ResizeHandle::Se, last_client: Vec2::new(c.x, c.y), aspect_ratio: Some(aspect) });
                                                    },
                                                }
                                                rect {
                                                    x: "{cx - 4.0}", y: "{y + h - 4.0}", width: "8", height: "8", rx: "1",
                                                    fill: "#ffffff", stroke: "{figma_blue}", stroke_width: "1.5",
                                                    style: "cursor: ns-resize;",
                                                    onmousedown: move |e: MouseEvent| {
                                                        e.stop_propagation();
                                                        push_history();
                                                        let c = e.client_coordinates();
                                                        drag_action.set(DragAction::ResizingNode { node_id: nid_s.clone(), handle: ResizeHandle::S, last_client: Vec2::new(c.x, c.y), aspect_ratio: Some(aspect) });
                                                    },
                                                }
                                                rect {
                                                    x: "{x - 4.0}", y: "{y + h - 4.0}", width: "8", height: "8", rx: "1",
                                                    fill: "#ffffff", stroke: "{figma_blue}", stroke_width: "1.5",
                                                    style: "cursor: nesw-resize;",
                                                    onmousedown: move |e: MouseEvent| {
                                                        e.stop_propagation();
                                                        push_history();
                                                        let c = e.client_coordinates();
                                                        drag_action.set(DragAction::ResizingNode { node_id: nid_sw.clone(), handle: ResizeHandle::Sw, last_client: Vec2::new(c.x, c.y), aspect_ratio: Some(aspect) });
                                                    },
                                                }
                                                rect {
                                                    x: "{x - 4.0}", y: "{cy - 4.0}", width: "8", height: "8", rx: "1",
                                                    fill: "#ffffff", stroke: "{figma_blue}", stroke_width: "1.5",
                                                    style: "cursor: ew-resize;",
                                                    onmousedown: move |e: MouseEvent| {
                                                        e.stop_propagation();
                                                        push_history();
                                                        let c = e.client_coordinates();
                                                        drag_action.set(DragAction::ResizingNode { node_id: nid_w.clone(), handle: ResizeHandle::W, last_client: Vec2::new(c.x, c.y), aspect_ratio: Some(aspect) });
                                                    },
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        if let Some(gx) = guide_x {
                            line {
                                x1: "{gx}", y1: "-4000", x2: "{gx}", y2: "4000",
                                stroke: "{figma_guide}", stroke_width: "1", stroke_dasharray: "4 3", pointer_events: "none",
                            }
                        }
                        if let Some(gy) = guide_y {
                            line {
                                x1: "-4000", y1: "{gy}", x2: "4000", y2: "{gy}",
                                stroke: "{figma_guide}", stroke_width: "1", stroke_dasharray: "4 3", pointer_events: "none",
                            }
                        }

                        if let Some((_, _, port_pt)) = current_hover_port {
                            circle {
                                cx: "{port_pt.x}",
                                cy: "{port_pt.y}",
                                r: "5.5",
                                fill: "{figma_blue}",
                                stroke: "#ffffff",
                                stroke_width: "1.5",
                                pointer_events: "none",
                            }
                        }

                        match current_drag {
                            DragAction::MarqueeSelect { start_world, curr_world, .. } => {
                                let mr = Rect::from_points(start_world, curr_world);
                                rsx! {
                                    rect {
                                        x: "{mr.x}",
                                        y: "{mr.y}",
                                        width: "{mr.w}",
                                        height: "{mr.h}",
                                        fill: "rgba(13, 153, 255, 0.10)",
                                        stroke: "{figma_blue}",
                                        stroke_width: "1",
                                        stroke_dasharray: "4 2",
                                        pointer_events: "none",
                                    }
                                }
                            }
                            DragAction::DrawingFreehand { points, .. } => {
                                let d = smooth_svg_path(&points, false);
                                rsx! {
                                    path {
                                        d: "{d}",
                                        fill: "none",
                                        stroke: "{figma_blue}",
                                        stroke_width: "2.5",
                                        stroke_linecap: "round",
                                        stroke_linejoin: "round",
                                        pointer_events: "none",
                                    }
                                }
                            }
                            DragAction::CreatingShape { start_world, curr_world, .. } => {
                                let px = start_world.x.min(curr_world.x);
                                let py = start_world.y.min(curr_world.y);
                                let pw = (curr_world.x - start_world.x).abs();
                                let ph = (curr_world.y - start_world.y).abs();
                                let dim_label = format!("{:.0} × {:.0}", pw, ph);
                                rsx! {
                                    g { pointer_events: "none",
                                        rect {
                                            x: "{px}",
                                            y: "{py}",
                                            width: "{pw}",
                                            height: "{ph}",
                                            fill: "rgba(13, 153, 255, 0.12)",
                                            stroke: "{figma_blue}",
                                            stroke_width: "1.5",
                                        }
                                        rect {
                                            x: "{px + pw * 0.5 - 32.0}",
                                            y: "{py + ph + 8.0}",
                                            width: "64",
                                            height: "18",
                                            rx: "4",
                                            fill: "{figma_blue}",
                                        }
                                        text {
                                            x: "{px + pw * 0.5}",
                                            y: "{py + ph + 20.5}",
                                            text_anchor: "middle",
                                            font_size: "10.5",
                                            font_weight: "600",
                                            fill: "#ffffff",
                                            "{dim_label}"
                                        }
                                    }
                                }
                            }
                            DragAction::DrawingConnector { arrow_kind, start_world, curr_world, .. } => {
                                let marker_end = if arrow_kind == ArrowKind::None {
                                    "none"
                                } else {
                                    "url(#figma-arrow-end)"
                                };
                                rsx! {
                                    line {
                                        x1: "{start_world.x}",
                                        y1: "{start_world.y}",
                                        x2: "{curr_world.x}",
                                        y2: "{curr_world.y}",
                                        stroke: "{figma_blue}",
                                        stroke_width: "2",
                                        stroke_dasharray: "5 3",
                                        marker_end: "{marker_end}",
                                        pointer_events: "none",
                                    }
                                }
                            }
                            _ => rsx! {},
                        }
                    }
                }

                // Inline Text / Code / Frame Editor Overlay
                if let Some(enode) = editing_node_data {
                    {
                        let is_code_node = matches!(enode.kind, CanvasNodeKind::Code { .. });
                        let is_frame_or_section = matches!(
                            enode.kind,
                            CanvasNodeKind::Frame { .. } | CanvasNodeKind::Section { .. }
                        );
                        let code_lang = match &enode.kind {
                            CanvasNodeKind::Code { language, .. } => language.clone(),
                            _ => String::new(),
                        };
                        let left = enode.x * current_zoom + current_pan.x;
                        let top = if is_frame_or_section {
                            (enode.y - 26.0) * current_zoom + current_pan.y
                        } else if is_code_node {
                            (enode.y + 26.0) * current_zoom + current_pan.y
                        } else {
                            enode.y * current_zoom + current_pan.y
                        };
                        let width = if is_frame_or_section {
                            180.0
                        } else {
                            (enode.width * current_zoom).max(160.0)
                        };
                        let height = if is_frame_or_section {
                            28.0
                        } else if is_code_node {
                            ((enode.height - 26.0) * current_zoom).max(80.0)
                        } else {
                            (enode.height * current_zoom).max(44.0)
                        };
                        let enode_id = enode.id.clone();
                        let enode_id_esc = enode.id.clone();
                        let enode_id_lang = enode.id.clone();
                        rsx! {
                            div {
                                style: "left: {left}px; top: {top}px; width: {width}px;",
                                class: "absolute z-30 flex flex-col gap-1",
                                if is_code_node {
                                    div { class: "flex items-center justify-between rounded-t border border-[#0d99ff] bg-[#161b22] px-2 py-0.5 text-[10px] text-[#e6edf3]",
                                        span { class: "opacity-70", "Language:" }
                                        select {
                                            class: "bg-transparent font-mono outline-none cursor-pointer",
                                            value: "{code_lang}",
                                            onchange: move |e| {
                                                let lang = e.value();
                                                if let Some(n) = doc.write().node_by_id_mut(&enode_id_lang) {
                                                    if let CanvasNodeKind::Code { ref mut language, .. } = n.kind {
                                                        *language = lang;
                                                    }
                                                }
                                                sync_to_state();
                                            },
                                            for l in ["rust", "ts", "js", "py", "html", "css", "json", "bash"] {
                                                option { value: "{l}", "{l}" }
                                            }
                                        }
                                    }
                                }
                                textarea {
                                    style: "height: {height}px;",
                                    class: if is_code_node {
                                        "w-full rounded-b border-2 border-[#0d99ff] bg-[#0d1117] p-2.5 font-mono text-xs text-[#e6edf3] outline-none resize-none shadow-xl leading-relaxed"
                                    } else {
                                        "w-full rounded border-2 border-[#0d99ff] bg-background/95 p-2 text-xs text-foreground outline-none resize-none shadow-lg"
                                    },
                                    value: "{editing_text}",
                                    autofocus: true,
                                    oninput: move |e| editing_text.set(e.value()),
                                    onkeydown: move |e: KeyboardEvent| {
                                        if e.key() == Key::Tab && is_code_node {
                                            e.prevent_default();
                                            let mut cur = editing_text();
                                            cur.push_str("    ");
                                            editing_text.set(cur);
                                        } else if e.key() == Key::Escape {
                                            if let Some(n) = doc.write().node_by_id_mut(&enode_id_esc) {
                                                n.set_text(editing_text());
                                            }
                                            editing_node.set(None);
                                            sync_to_state();
                                        }
                                    },
                                    onblur: move |_| {
                                        if let Some(n) = doc.write().node_by_id_mut(&enode_id) {
                                            n.set_text(editing_text());
                                        }
                                        editing_node.set(None);
                                        sync_to_state();
                                    },
                                }
                            }
                        }
                    }
                }

                // Dev / Code Inspector Panel (shadcn Tabs + Textarea + Button + Badge)
                if dev_mode() {
                    {
                        let live_json = doc.read().to_json();
                        let live_svg = export_canvas_svg(&doc.read(), dark);
                        let svg_for_copy = live_svg.clone();
                        let json_for_copy = live_json.clone();
                        rsx! {
                            div {
                                class: "mv-panel-enter absolute top-16 right-3.5 bottom-20 w-84 z-25 rounded-2xl bg-card/95 shadow-2xl ring-1 ring-black/5 dark:ring-white/10 backdrop-blur-md flex flex-col overflow-hidden text-xs",
                                onmousedown: move |e: MouseEvent| e.stop_propagation(),
                                Tabs {
                                    default_value: Some("json".to_string()),
                                    class: "flex-1 flex flex-col min-h-0",
                                    div { class: "h-11 shrink-0 px-4 bg-muted/25 flex items-center justify-between gap-2",
                                        TabsList { class: "h-8 p-1 rounded-lg",
                                            TabsTrigger { value: "json".to_string(), class: "h-6 px-3 text-[11px]", "JSON" }
                                            TabsTrigger { value: "svg".to_string(), class: "h-6 px-3 text-[11px]", "SVG" }
                                        }
                                        div { class: "flex items-center gap-1",
                                            Button {
                                                variant: ButtonVariant::Secondary,
                                                size: ButtonSize::Xs,
                                                title: "Insert Code Block on Canvas",
                                                class: "h-6 px-2 text-[10px]",
                                                onclick: move |_| {
                                                    let z = zoom().max(0.25);
                                                    let p = pan();
                                                    let wx = (-p.x + 180.0) / z;
                                                    let wy = (-p.y + 120.0) / z;
                                                    push_history();
                                                    let id = next_id("code");
                                                    doc.write().nodes.push(CanvasNode::new(
                                                        id.clone(),
                                                        CanvasNodeKind::Code {
                                                            code: "fn main() {\n    println!(\"Hello, Canvas!\");\n}".to_string(),
                                                            language: "rust".to_string(),
                                                        },
                                                        wx,
                                                        wy,
                                                        320.0,
                                                        180.0,
                                                    ));
                                                    selected_nodes.set(vec![id]);
                                                    selected_edge.set(None);
                                                    sync_to_state();
                                                },
                                                "+ Code"
                                            }
                                            Badge { variant: BadgeVariant::Secondary, class: "text-[10px]",
                                                "{total_nodes}n · {total_edges}e"
                                            }
                                            Button {
                                                variant: ButtonVariant::Ghost,
                                                size: ButtonSize::Xs,
                                                class: "h-6 w-6 p-0",
                                                onclick: move |_| dev_mode.set(false),
                                                CloseIcon { size: 13 }
                                            }
                                        }
                                    }
                                    TabsContent { value: "json".to_string(), class: "flex-1 flex flex-col min-h-0 p-4 gap-3",
                                        div { class: "flex items-center justify-between text-[11px] text-muted-foreground",
                                            span { "Live editable Canvas JSON" }
                                            Button {
                                                variant: ButtonVariant::Secondary,
                                                size: ButtonSize::Xs,
                                                class: "h-7 px-2.5 text-[11px]",
                                                onclick: move |_| {
                                                    WorkspaceState::copy_to_clipboard(&json_for_copy);
                                                    state.notify("Copied Canvas JSON");
                                                },
                                                "Copy JSON"
                                            }
                                        }
                                        Textarea {
                                            variant: TextareaVariant::Soft,
                                            class: "flex-1 w-full font-mono text-[11px] resize-none leading-relaxed p-3.5 rounded-xl",
                                            value: live_json,
                                            on_value_change: move |raw: String| {
                                                if let Ok(parsed) = serde_json::from_str::<CanvasDocument>(&raw) {
                                                    doc.set(parsed);
                                                    sync_to_state();
                                                }
                                            },
                                        }
                                    }
                                    TabsContent { value: "svg".to_string(), class: "flex-1 flex flex-col min-h-0 p-4 gap-3",
                                        div { class: "flex items-center justify-between text-[11px] text-muted-foreground",
                                            span { "Generated Vector SVG" }
                                            Button {
                                                variant: ButtonVariant::Secondary,
                                                size: ButtonSize::Xs,
                                                class: "h-7 px-2.5 text-[11px]",
                                                onclick: move |_| {
                                                    WorkspaceState::copy_to_clipboard(&svg_for_copy);
                                                    state.notify("Copied SVG to clipboard");
                                                },
                                                "Copy SVG"
                                            }
                                        }
                                        Textarea {
                                            variant: TextareaVariant::Soft,
                                            class: "flex-1 w-full font-mono text-[11px] resize-none leading-relaxed p-3.5 rounded-xl",
                                            value: live_svg,
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Empty Canvas Hint
                if total_nodes == 0 && total_edges == 0 {
                    div { class: "pointer-events-none absolute inset-0 flex items-center justify-center",
                        div { class: "text-center space-y-1 opacity-60",
                            div { class: "text-xs font-medium text-muted-foreground",
                                "Empty Canvas"
                            }
                            div { class: "text-[11px] text-muted-foreground/80",
                                "Pick a shape, text, line, or arrow below and drag to draw · Right-click any shape to style"
                            }
                        }
                    }
                }

                // Floating Right-Click Edit Sheet (replaces permanent sidebars)
                if let Some(sheet) = current_sheet {
                    match sheet {
                        RightClickSheet::Node { x: sx, y: sy, .. } => {
                            if let Some(sel) = sheet_node_data {
                                let sid = sel.id.clone();
                                let sid_front = sid.clone();
                                let sid_back = sid.clone();
                                let sid_dup = sid.clone();
                                let sid_w = sid.clone();
                                let sid_h = sid.clone();
                                let sid_rad = sid.clone();
                                let sid_op = sid.clone();
                                let sid_fill_pick = sid.clone();
                                let sid_fill_hex = sid.clone();
                                let sid_fill_none = sid.clone();
                                let sid_border_pick = sid.clone();
                                let sid_border_hex = sid.clone();
                                let sid_border_none = sid.clone();
                                let sid_bw = sid.clone();
                                let sid_tc = sid.clone();
                                let sid_fs = sid.clone();
                                let sid_txt = sid.clone();
                                let sid_lock = sid.clone();
                                let sid_del = sid.clone();

                                let cur_fill = sel.effective_fill(dark);
                                let cur_border = sel.effective_border(dark);
                                let cur_tc = sel.effective_text_color(dark);
                                let cur_rad = sel.border_radius.unwrap_or(8.0);
                                let cur_txt = sel.title_or_text().to_string();
                                let op_pct = (sel.opacity * 100.0).round() as i32;

                                rsx! {
                                    div {
                                        style: "position: fixed; left: {sx}px; top: {sy}px; transform: translate(8px, 8px);",
                                        class: "z-50 w-72 rounded-xl border border-border/80 bg-popover/95 p-4 text-popover-foreground shadow-xl shadow-black/15 ring-1 ring-foreground/5 backdrop-blur-md space-y-3 text-xs",
                                        onmousedown: move |e: MouseEvent| e.stop_propagation(),

                                        div { class: "flex items-center justify-between pb-2",
                                            span { class: "font-semibold text-foreground", "Edit Shape" }
                                            div { class: "flex items-center gap-1",
                                                button {
                                                    r#type: "button",
                                                    title: "Bring to Front (])",
                                                    class: "h-7 w-7 rounded-lg inline-flex items-center justify-center text-muted-foreground hover:bg-accent hover:text-foreground transition-colors",
                                                    onclick: move |_| {
                                                        let mut d = doc.write();
                                                        if let Some(pos) = d.nodes.iter().position(|n| n.id == sid_front) {
                                                            let n = d.nodes.remove(pos);
                                                            d.nodes.push(n);
                                                        }
                                                        drop(d);
                                                        sync_to_state();
                                                    },
                                                    ArrowUpIcon { size: 16 }
                                                }
                                                button {
                                                    r#type: "button",
                                                    title: "Send to Back ([)",
                                                    class: "h-6 w-6 rounded inline-flex items-center justify-center text-muted-foreground hover:bg-accent hover:text-foreground",
                                                    onclick: move |_| {
                                                        let mut d = doc.write();
                                                        if let Some(pos) = d.nodes.iter().position(|n| n.id == sid_back) {
                                                            let n = d.nodes.remove(pos);
                                                            d.nodes.insert(0, n);
                                                        }
                                                        drop(d);
                                                        sync_to_state();
                                                    },
                                                    ArrowDownIcon { size: 16 }
                                                }
                                                button {
                                                    r#type: "button",
                                                    title: "Duplicate (ctrl+d)",
                                                    class: "h-6 w-6 rounded inline-flex items-center justify-center text-muted-foreground hover:bg-accent hover:text-foreground",
                                                    onclick: move |_| {
                                                        push_history();
                                                        let cloned = doc.read().node_by_id(&sid_dup).cloned();
                                                        if let Some(mut n) = cloned {
                                                            let nid = next_id("node");
                                                            n.id = nid.clone();
                                                            n.x += 24.0;
                                                            n.y += 24.0;
                                                            n.locked = false;
                                                            doc.write().nodes.push(n);
                                                            selected_nodes.set(vec![nid]);
                                                            right_sheet.set(None);
                                                            sync_to_state();
                                                        }
                                                    },
                                                    CopyIcon { size: 16 }
                                                }
                                                button {
                                                    r#type: "button",
                                                    title: if sel.locked { "Unlock shape" } else { "Lock shape" },
                                                    class: if sel.locked {
                                                        "h-6 px-1.5 rounded inline-flex items-center justify-center text-[10px] bg-accent text-foreground"
                                                    } else {
                                                        "h-6 px-1.5 rounded inline-flex items-center justify-center text-[10px] text-muted-foreground hover:bg-accent hover:text-foreground"
                                                    },
                                                    onclick: move |_| {
                                                        push_history();
                                                        if let Some(n) = doc.write().node_by_id_mut(&sid_lock) {
                                                            n.locked = !n.locked;
                                                        }
                                                        sync_to_state();
                                                    },
                                                    if sel.locked { "Unlock" } else { "Lock" }
                                                }
                                                button {
                                                    r#type: "button",
                                                    title: "Delete (Del)",
                                                    class: "h-6 w-6 rounded inline-flex items-center justify-center text-muted-foreground hover:bg-destructive/15 hover:text-destructive",
                                                    onclick: move |_| {
                                                        push_history();
                                                        let mut d = doc.write();
                                                        d.nodes.retain(|n| n.id != sid_del);
                                                        d.edges.retain(|ed| ed.from_node != sid_del && ed.to_node != sid_del);
                                                        drop(d);
                                                        selected_nodes.set(Vec::new());
                                                        right_sheet.set(None);
                                                        sync_to_state();
                                                    },
                                                    CloseIcon { size: 16 }
                                                }
                                            }
                                        }

                                        div { class: "grid grid-cols-4 gap-1.5",
                                            label { class: "min-w-0 flex items-center gap-1 rounded bg-muted/60 px-2 py-1",
                                                span { class: "text-[10px] text-muted-foreground shrink-0", "W" }
                                                input {
                                                    r#type: "number",
                                                    class: "min-w-0 w-full bg-transparent text-[11px] tabular-nums outline-none [appearance:textfield] [&::-webkit-outer-spin-button]:appearance-none [&::-webkit-inner-spin-button]:appearance-none",
                                                    value: "{sel.width.round()}",
                                                    oninput: move |e| {
                                                        if let Ok(v) = e.value().parse::<f64>() {
                                                            if let Some(n) = doc.write().node_by_id_mut(&sid_w) {
                                                                n.width = v.max(24.0);
                                                            }
                                                            sync_to_state();
                                                        }
                                                    },
                                                }
                                            }
                                            label { class: "min-w-0 flex items-center gap-1 rounded bg-muted/60 px-2 py-1",
                                                span { class: "text-[10px] text-muted-foreground shrink-0", "H" }
                                                input {
                                                    r#type: "number",
                                                    class: "min-w-0 w-full bg-transparent text-[11px] tabular-nums outline-none [appearance:textfield] [&::-webkit-outer-spin-button]:appearance-none [&::-webkit-inner-spin-button]:appearance-none",
                                                    value: "{sel.height.round()}",
                                                    oninput: move |e| {
                                                        if let Ok(v) = e.value().parse::<f64>() {
                                                            if let Some(n) = doc.write().node_by_id_mut(&sid_h) {
                                                                n.height = v.max(20.0);
                                                            }
                                                            sync_to_state();
                                                        }
                                                    },
                                                }
                                            }
                                            label { class: "min-w-0 flex items-center gap-1 rounded bg-muted/60 px-2 py-1",
                                                span { class: "text-[10px] text-muted-foreground shrink-0", "R" }
                                                input {
                                                    r#type: "number",
                                                    class: "min-w-0 w-full bg-transparent text-[11px] tabular-nums outline-none [appearance:textfield] [&::-webkit-outer-spin-button]:appearance-none [&::-webkit-inner-spin-button]:appearance-none",
                                                    value: "{cur_rad.round()}",
                                                    oninput: move |e| {
                                                        if let Ok(v) = e.value().parse::<f64>() {
                                                            if let Some(n) = doc.write().node_by_id_mut(&sid_rad) {
                                                                n.border_radius = Some(v.clamp(0.0, 200.0));
                                                            }
                                                            sync_to_state();
                                                        }
                                                    },
                                                }
                                            }
                                            label { class: "min-w-0 flex items-center gap-1 rounded bg-muted/60 px-2 py-1",
                                                span { class: "text-[10px] text-muted-foreground shrink-0", "%" }
                                                input {
                                                    r#type: "number",
                                                    class: "min-w-0 w-full bg-transparent text-[11px] tabular-nums outline-none [appearance:textfield] [&::-webkit-outer-spin-button]:appearance-none [&::-webkit-inner-spin-button]:appearance-none",
                                                    value: "{op_pct}",
                                                    oninput: move |e| {
                                                        if let Ok(v) = e.value().parse::<f64>() {
                                                            if let Some(n) = doc.write().node_by_id_mut(&sid_op) {
                                                                n.opacity = (v / 100.0).clamp(0.1, 1.0);
                                                            }
                                                            sync_to_state();
                                                        }
                                                    },
                                                }
                                            }
                                        }

                                        // Background / Fill
                                        div { class: "space-y-1",
                                            div { class: "flex items-center justify-between text-[11px] text-muted-foreground",
                                                span { "Background" }
                                                button {
                                                    r#type: "button",
                                                    class: "text-[10px] hover:text-foreground",
                                                    onclick: move |_| {
                                                        if let Some(n) = doc.write().node_by_id_mut(&sid_fill_none) {
                                                            n.fill_color = Some("transparent".to_string());
                                                        }
                                                        sync_to_state();
                                                    },
                                                    "Clear"
                                                }
                                            }
                                            div { class: "flex items-center gap-1.5 rounded bg-muted/60 px-2 py-1",
                                                input {
                                                    r#type: "color",
                                                    class: "h-4 w-4 shrink-0 rounded border-none bg-transparent cursor-pointer p-0",
                                                    value: if cur_fill == "transparent" { "#18181b" } else { "{cur_fill}" },
                                                    oninput: move |e| {
                                                        if let Some(n) = doc.write().node_by_id_mut(&sid_fill_pick) {
                                                            n.fill_color = Some(e.value());
                                                        }
                                                        sync_to_state();
                                                    },
                                                }
                                                input {
                                                    r#type: "text",
                                                    class: "flex-1 bg-transparent text-[11px] font-mono outline-none",
                                                    value: "{cur_fill}",
                                                    oninput: move |e| {
                                                        let val = e.value();
                                                        if val.starts_with('#') || val == "transparent" {
                                                            if let Some(n) = doc.write().node_by_id_mut(&sid_fill_hex) {
                                                                n.fill_color = Some(val);
                                                            }
                                                            sync_to_state();
                                                        }
                                                    },
                                                }
                                            }
                                        }

                                        // Border / Stroke Color & Width
                                        div { class: "space-y-1",
                                            div { class: "flex items-center justify-between text-[11px] text-muted-foreground",
                                                span { "Border" }
                                                button {
                                                    r#type: "button",
                                                    class: "text-[10px] hover:text-foreground",
                                                    onclick: move |_| {
                                                        if let Some(n) = doc.write().node_by_id_mut(&sid_border_none) {
                                                            n.border_color = Some("transparent".to_string());
                                                            n.border_width = 0.0;
                                                        }
                                                        sync_to_state();
                                                    },
                                                    "None"
                                                }
                                            }
                                            div { class: "flex items-center gap-1.5",
                                                div { class: "flex-1 flex items-center gap-1.5 rounded bg-muted/60 px-2 py-1",
                                                    input {
                                                        r#type: "color",
                                                        class: "h-4 w-4 shrink-0 rounded border-none bg-transparent cursor-pointer p-0",
                                                        value: if cur_border == "transparent" { "#6366f1" } else { "{cur_border}" },
                                                        oninput: move |e| {
                                                            if let Some(n) = doc.write().node_by_id_mut(&sid_border_pick) {
                                                                n.border_color = Some(e.value());
                                                                if n.border_width <= 0.0 {
                                                                    n.border_width = 1.5;
                                                                }
                                                            }
                                                            sync_to_state();
                                                        },
                                                    }
                                                    input {
                                                        r#type: "text",
                                                        class: "w-full bg-transparent text-[11px] font-mono outline-none",
                                                        value: "{cur_border}",
                                                        oninput: move |e| {
                                                            let val = e.value();
                                                            if val.starts_with('#') || val == "transparent" {
                                                                if let Some(n) = doc.write().node_by_id_mut(&sid_border_hex) {
                                                                    n.border_color = Some(val);
                                                                }
                                                                sync_to_state();
                                                            }
                                                        },
                                                    }
                                                }
                                                label { class: "w-14 flex items-center gap-1 rounded bg-muted/60 px-1.5 py-1",
                                                    span { class: "text-[10px] text-muted-foreground", "W" }
                                                    input {
                                                        r#type: "number",
                                                        min: "0",
                                                        max: "24",
                                                        step: "0.5",
                                                        class: "w-full bg-transparent text-[11px] outline-none",
                                                        value: "{sel.border_width}",
                                                        oninput: move |e| {
                                                            if let Ok(v) = e.value().parse::<f64>() {
                                                                if let Some(n) = doc.write().node_by_id_mut(&sid_bw) {
                                                                    n.border_width = v.clamp(0.0, 24.0);
                                                                }
                                                                sync_to_state();
                                                            }
                                                        },
                                                    }
                                                }
                                            }
                                        }

                                        // Text & Font Size
                                        div { class: "space-y-1",
                                            div { class: "flex items-center gap-1.5",
                                                div { class: "flex-1 flex items-center gap-1.5 rounded bg-muted/60 px-2 py-1",
                                                    input {
                                                        r#type: "color",
                                                        class: "h-4 w-4 shrink-0 rounded border-none bg-transparent cursor-pointer p-0",
                                                        value: "{cur_tc}",
                                                        oninput: move |e| {
                                                            if let Some(n) = doc.write().node_by_id_mut(&sid_tc) {
                                                                n.text_color = Some(e.value());
                                                            }
                                                            sync_to_state();
                                                        },
                                                    }
                                                    span { class: "text-[11px] font-mono text-muted-foreground", "{cur_tc}" }
                                                }
                                                label { class: "w-14 flex items-center gap-1 rounded bg-muted/60 px-1.5 py-1",
                                                    span { class: "text-[10px] text-muted-foreground", "px" }
                                                    input {
                                                        r#type: "number",
                                                        class: "w-full bg-transparent text-[11px] outline-none",
                                                        value: "{sel.font_size.round()}",
                                                        oninput: move |e| {
                                                            if let Ok(v) = e.value().parse::<f64>() {
                                                                if let Some(n) = doc.write().node_by_id_mut(&sid_fs) {
                                                                    n.font_size = v.clamp(8.0, 72.0);
                                                                }
                                                                sync_to_state();
                                                            }
                                                        },
                                                    }
                                                }
                                            }
                                            input {
                                                r#type: "text",
                                                placeholder: "Label / text...",
                                                class: "w-full rounded bg-muted/60 px-2 py-1.5 text-xs outline-none focus:ring-1 focus:ring-[#0d99ff]",
                                                value: "{cur_txt}",
                                                oninput: move |e| {
                                                    if let Some(n) = doc.write().node_by_id_mut(&sid_txt) {
                                                        n.set_text(e.value());
                                                    }
                                                    sync_to_state();
                                                },
                                            }
                                        }
                                    }
                                }
                            } else {
                                rsx! {}
                            }
                        }
                        RightClickSheet::Edge { x: sx, y: sy, .. } => {
                            if let Some(edge) = sheet_edge_data {
                                let eid = edge.id.clone();
                                let eid_line = eid.clone();
                                let eid_end = eid.clone();
                                let eid_both = eid.clone();
                                let eid_str = eid.clone();
                                let eid_cur = eid.clone();
                                let eid_ortho = eid.clone();
                                let eid_col = eid.clone();
                                let eid_w = eid.clone();
                                let eid_dash = eid.clone();
                                let eid_lbl = eid.clone();
                                let eid_del = eid.clone();
                                let cur_col = edge
                                    .stroke_color
                                    .clone()
                                    .unwrap_or_else(|| default_edge_stroke.to_string());

                                rsx! {
                                    div {
                                        style: "position: fixed; left: {sx}px; top: {sy}px; transform: translate(8px, 8px);",
                                        class: "z-50 w-60 rounded-xl border border-border/80 bg-popover/95 p-4 text-popover-foreground shadow-xl shadow-black/15 ring-1 ring-foreground/5 backdrop-blur-md space-y-2.5 text-xs",
                                        onmousedown: move |e: MouseEvent| e.stop_propagation(),

                                        div { class: "flex items-center justify-between pb-2",
                                            span { class: "font-semibold text-foreground", "Edit Connector" }
                                            button {
                                                r#type: "button",
                                                class: "h-6 w-6 rounded inline-flex items-center justify-center text-muted-foreground hover:bg-destructive/15 hover:text-destructive",
                                                onclick: move |_| {
                                                    doc.write().edges.retain(|ed| ed.id != eid_del);
                                                    selected_edge.set(None);
                                                    right_sheet.set(None);
                                                    sync_to_state();
                                                },
                                                CloseIcon { size: 16 }
                                            }
                                        }

                                        div { class: "grid grid-cols-3 gap-1",
                                            Button {
                                                variant: if edge.arrow_kind == ArrowKind::None { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                                                size: ButtonSize::Sm,
                                                class: "h-6 text-[11px]",
                                                onclick: move |_| {
                                                    if let Some(ed) = doc.write().edge_by_id_mut(&eid_line) {
                                                        ed.arrow_kind = ArrowKind::None;
                                                    }
                                                    sync_to_state();
                                                },
                                                "Line"
                                            }
                                            Button {
                                                variant: if edge.arrow_kind == ArrowKind::End { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                                                size: ButtonSize::Sm,
                                                class: "h-6 text-[11px]",
                                                onclick: move |_| {
                                                    if let Some(ed) = doc.write().edge_by_id_mut(&eid_end) {
                                                        ed.arrow_kind = ArrowKind::End;
                                                    }
                                                    sync_to_state();
                                                },
                                                "Arrow"
                                            }
                                            Button {
                                                variant: if edge.arrow_kind == ArrowKind::Both { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                                                size: ButtonSize::Sm,
                                                class: "h-6 text-[11px]",
                                                onclick: move |_| {
                                                    if let Some(ed) = doc.write().edge_by_id_mut(&eid_both) {
                                                        ed.arrow_kind = ArrowKind::Both;
                                                    }
                                                    sync_to_state();
                                                },
                                                "Both"
                                            }
                                        }

                                        div { class: "grid grid-cols-3 gap-1",
                                            Button {
                                                variant: if edge.edge_style == EdgeStyle::Straight { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                                                size: ButtonSize::Sm,
                                                class: "h-6 text-[11px]",
                                                onclick: move |_| {
                                                    push_history();
                                                    if let Some(ed) = doc.write().edge_by_id_mut(&eid_str) {
                                                        ed.edge_style = EdgeStyle::Straight;
                                                    }
                                                    sync_to_state();
                                                },
                                                "Straight"
                                            }
                                            Button {
                                                variant: if edge.edge_style == EdgeStyle::Curved { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                                                size: ButtonSize::Sm,
                                                class: "h-6 text-[11px]",
                                                onclick: move |_| {
                                                    push_history();
                                                    if let Some(ed) = doc.write().edge_by_id_mut(&eid_cur) {
                                                        ed.edge_style = EdgeStyle::Curved;
                                                    }
                                                    sync_to_state();
                                                },
                                                "Curved"
                                            }
                                            Button {
                                                variant: if edge.edge_style == EdgeStyle::Orthogonal { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                                                size: ButtonSize::Sm,
                                                class: "h-6 text-[11px]",
                                                onclick: move |_| {
                                                    push_history();
                                                    if let Some(ed) = doc.write().edge_by_id_mut(&eid_ortho) {
                                                        ed.edge_style = EdgeStyle::Orthogonal;
                                                    }
                                                    sync_to_state();
                                                },
                                                "Ortho"
                                            }
                                        }

                                        div { class: "flex items-center gap-1.5",
                                            div { class: "flex-1 flex items-center gap-1.5 rounded bg-muted/60 px-2 py-1",
                                                input {
                                                    r#type: "color",
                                                    class: "h-4 w-4 shrink-0 rounded border-none bg-transparent cursor-pointer p-0",
                                                    value: "{cur_col}",
                                                    oninput: move |e| {
                                                        if let Some(ed) = doc.write().edge_by_id_mut(&eid_col) {
                                                            ed.stroke_color = Some(e.value());
                                                        }
                                                        sync_to_state();
                                                    },
                                                }
                                                span { class: "text-[11px] font-mono text-muted-foreground", "{cur_col}" }
                                            }
                                            label { class: "w-14 flex items-center gap-1 rounded bg-muted/60 px-1.5 py-1",
                                                span { class: "text-[10px] text-muted-foreground", "W" }
                                                input {
                                                    r#type: "number",
                                                    min: "1",
                                                    max: "12",
                                                    step: "0.5",
                                                    class: "w-full bg-transparent text-[11px] outline-none",
                                                    value: "{edge.stroke_width}",
                                                    oninput: move |e| {
                                                        if let Ok(v) = e.value().parse::<f64>() {
                                                            if let Some(ed) = doc.write().edge_by_id_mut(&eid_w) {
                                                                ed.stroke_width = v.clamp(1.0, 12.0);
                                                            }
                                                            sync_to_state();
                                                        }
                                                    },
                                                }
                                            }
                                        }

                                        Button {
                                            variant: if edge.dashed { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                                            size: ButtonSize::Sm,
                                            class: "w-full h-6 text-[11px]",
                                            onclick: move |_| {
                                                if let Some(ed) = doc.write().edge_by_id_mut(&eid_dash) {
                                                    ed.dashed = !ed.dashed;
                                                }
                                                sync_to_state();
                                            },
                                            if edge.dashed { "Dashed: On" } else { "Dashed: Off" }
                                        }

                                        input {
                                            r#type: "text",
                                            placeholder: "Label...",
                                            class: "w-full rounded bg-muted/60 px-2 py-1 text-xs outline-none",
                                            value: "{edge.label}",
                                            oninput: move |e| {
                                                if let Some(ed) = doc.write().edge_by_id_mut(&eid_lbl) {
                                                    ed.label = e.value();
                                                }
                                                sync_to_state();
                                            },
                                        }
                                    }
                                }
                            } else {
                                rsx! {}
                            }
                        }
                        RightClickSheet::Canvas { x: sx, y: sy } => rsx! {
                            div {
                                style: "position: fixed; left: {sx}px; top: {sy}px; transform: translate(8px, 8px);",
                                class: "z-50 w-56 rounded-xl border border-border/80 bg-popover/95 p-4 text-popover-foreground shadow-xl shadow-black/15 ring-1 ring-foreground/5 backdrop-blur-md space-y-2.5 text-xs",
                                onmousedown: move |e: MouseEvent| e.stop_propagation(),

                                div { class: "flex items-center justify-between pb-1.5 border-b border-border/60",
                                    span { class: "font-semibold text-foreground", "Canvas" }
                                    button {
                                        r#type: "button",
                                        class: "text-[10px] text-muted-foreground hover:text-foreground",
                                        onclick: move |_| {
                                            doc.write().background_color = None;
                                            sync_to_state();
                                        },
                                        "Reset"
                                    }
                                }
                                div { class: "flex items-center gap-1.5 flex-wrap",
                                    input {
                                        r#type: "color",
                                        class: "h-5 w-5 rounded border-none bg-transparent cursor-pointer p-0",
                                        value: "{canvas_bg}",
                                        oninput: move |e| {
                                            doc.write().background_color = Some(e.value());
                                            sync_to_state();
                                        },
                                    }
                                    for sw in SWATCH_COLORS {
                                        button {
                                            r#type: "button",
                                            style: "background-color: {sw};",
                                            class: "h-4 w-4 rounded-full border border-border/80 hover:scale-110 transition-transform",
                                            onclick: move |_| {
                                                doc.write().background_color = Some(sw.to_string());
                                                sync_to_state();
                                            },
                                        }
                                    }
                                }
                                Button {
                                    variant: if show_grid { ButtonVariant::Secondary } else { ButtonVariant::Ghost },
                                    size: ButtonSize::Sm,
                                    class: "w-full h-7 text-xs",
                                    onclick: move |_| {
                                        let cur = doc.read().show_grid;
                                        doc.write().show_grid = !cur;
                                        sync_to_state();
                                    },
                                    if show_grid { "Dot Grid: Visible" } else { "Dot Grid: Hidden" }
                                }
                            }
                        },
                    }
                }

                // Quick-Action Bar for Selected Node(s) + 1-Click Bottom Tool Dock
                {
                    let sel_list = selected_nodes();
                    let sel_count = sel_list.len();
                    rsx! {
                        if sel_count > 0 {
                            if editing_node().is_none() && right_sheet().is_none() {
                                div { class: "pointer-events-none absolute bottom-20 inset-x-0 z-30 flex justify-center",
                                    div {
                                        class: "pointer-events-auto flex items-center gap-1.5 rounded-2xl bg-card/95 px-2.5 py-1.5 shadow-2xl ring-1 ring-black/5 dark:ring-white/10 backdrop-blur-md text-xs",
                                        onmousedown: move |e: MouseEvent| e.stop_propagation(),

                                    // Style Popover (Fill + Border Width + Opacity)
                                    div { class: "relative",
                                        {
                                            let preview_col = doc
                                                .read()
                                                .nodes
                                                .iter()
                                                .find(|n| sel_list.contains(&n.id))
                                                .map(|n| n.effective_fill(dark))
                                                .unwrap_or_else(|| "#6366f1".to_string());
                                            let sel_sw = sel_list.clone();
                                            let sel_clear = sel_list.clone();
                                            let sel_bw = sel_list.clone();
                                            let sel_op = sel_list.clone();
                                            let style_open = open_tool_menu() == Some("style");
                                            rsx! {
                                                button {
                                                    r#type: "button",
                                                    class: if style_open {
                                                        "h-7 px-2.5 rounded-lg inline-flex items-center gap-1.5 text-xs font-medium bg-primary/15 text-primary cursor-pointer transition-colors"
                                                    } else {
                                                        "h-7 px-2.5 rounded-lg inline-flex items-center gap-1.5 text-xs font-medium text-foreground/90 hover:bg-accent cursor-pointer transition-colors"
                                                    },
                                                    onclick: move |_| {
                                                        open_tool_menu.set(if style_open { None } else { Some("style") });
                                                    },
                                                    span {
                                                        style: "background-color: {preview_col};",
                                                        class: "h-3.5 w-3.5 rounded-full ring-1 ring-black/15 dark:ring-white/20 shrink-0",
                                                    }
                                                    "Style"
                                                }
                                                if style_open {
                                                    div {
                                                        class: "mv-panel-enter absolute bottom-full mb-3 left-0 z-50 w-60 rounded-2xl bg-popover/95 backdrop-blur-md p-3.5 shadow-2xl ring-1 ring-black/5 dark:ring-white/10 space-y-3 text-xs",
                                                        div { class: "text-xs font-semibold text-foreground", "Appearance" }
                                                    div { class: "space-y-1.5",
                                                        div { class: "flex items-center justify-between text-[11px] text-muted-foreground",
                                                            span { "Fill" }
                                                            Button {
                                                                variant: ButtonVariant::Ghost,
                                                                size: ButtonSize::Xs,
                                                                class: "h-6 px-2 text-[10px]",
                                                                onclick: move |_| {
                                                                    push_history();
                                                                    let mut d = doc.write();
                                                                    for node in &mut d.nodes {
                                                                        if sel_clear.contains(&node.id) {
                                                                            node.fill_color = Some("transparent".to_string());
                                                                        }
                                                                    }
                                                                    drop(d);
                                                                    sync_to_state();
                                                                },
                                                                "Clear"
                                                            }
                                                        }
                                                        div { class: "flex items-center gap-1.5 flex-wrap",
                                                            for sw in SWATCH_COLORS {
                                                                {
                                                                    let sel_c = sel_sw.clone();
                                                                    rsx! {
                                                                        button {
                                                                            r#type: "button",
                                                                            title: "Color {sw}",
                                                                            style: "background-color: {sw};",
                                                                            class: "h-5 w-5 rounded-full ring-1 ring-black/15 dark:ring-white/20 hover:scale-110 transition-transform cursor-pointer",
                                                                            onclick: move |_| {
                                                                                push_history();
                                                                                let mut d = doc.write();
                                                                                for node in &mut d.nodes {
                                                                                    if sel_c.contains(&node.id) {
                                                                                        if matches!(node.kind, CanvasNodeKind::Path { .. }) {
                                                                                            node.border_color = Some(sw.to_string());
                                                                                        } else {
                                                                                            node.fill_color = Some(sw.to_string());
                                                                                        }
                                                                                    }
                                                                                }
                                                                                drop(d);
                                                                                sync_to_state();
                                                                            },
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                    div { class: "h-px bg-border/40" }
                                                    div { class: "space-y-1.5",
                                                        span { class: "text-[11px] text-muted-foreground", "Stroke Width" }
                                                        div { class: "grid grid-cols-3 gap-1",
                                                            for (bw_val, bw_lbl) in [(0.0, "None"), (1.5, "Thin"), (3.0, "Bold")] {
                                                                {
                                                                    let sel_b = sel_bw.clone();
                                                                    rsx! {
                                                                        Button {
                                                                            variant: ButtonVariant::Secondary,
                                                                            size: ButtonSize::Xs,
                                                                            class: "h-6 text-[10px]",
                                                                            onclick: move |_| {
                                                                                push_history();
                                                                                let mut d = doc.write();
                                                                                for node in &mut d.nodes {
                                                                                    if sel_b.contains(&node.id) {
                                                                                        node.border_width = bw_val;
                                                                                    }
                                                                                }
                                                                                drop(d);
                                                                                sync_to_state();
                                                                            },
                                                                            "{bw_lbl}"
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                    div { class: "space-y-1.5",
                                                        span { class: "text-[11px] text-muted-foreground", "Opacity" }
                                                        div { class: "grid grid-cols-3 gap-1",
                                                            for (op_val, op_lbl) in [(0.3, "30%"), (0.65, "65%"), (1.0, "100%")] {
                                                                {
                                                                    let sel_o = sel_op.clone();
                                                                    rsx! {
                                                                        Button {
                                                                            variant: ButtonVariant::Secondary,
                                                                            size: ButtonSize::Xs,
                                                                            class: "h-6 text-[10px]",
                                                                            onclick: move |_| {
                                                                                push_history();
                                                                                let mut d = doc.write();
                                                                                for node in &mut d.nodes {
                                                                                    if sel_o.contains(&node.id) {
                                                                                        node.opacity = op_val;
                                                                                    }
                                                                                }
                                                                                drop(d);
                                                                                sync_to_state();
                                                                            },
                                                                            "{op_lbl}"
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                    div { class: "space-y-1.5",
                                                        span { class: "text-[11px] text-muted-foreground", "Stroke Style" }
                                                        div { class: "grid grid-cols-3 gap-1",
                                                            for (dash_val, dash_lbl) in [(None, "Solid"), (Some("6,4"), "Dashed"), (Some("2,4"), "Dotted")] {
                                                                {
                                                                    let sel_d = sel_list.clone();
                                                                    rsx! {
                                                                        Button {
                                                                            variant: ButtonVariant::Secondary,
                                                                            size: ButtonSize::Xs,
                                                                            class: "h-6 text-[10px]",
                                                                            onclick: move |_| {
                                                                                push_history();
                                                                                let mut d = doc.write();
                                                                                for node in &mut d.nodes {
                                                                                    if sel_d.contains(&node.id) {
                                                                                        node.stroke_dash = dash_val.map(str::to_string);
                                                                                    }
                                                                                }
                                                                                drop(d);
                                                                                sync_to_state();
                                                                            },
                                                                            "{dash_lbl}"
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                    div { class: "space-y-1.5",
                                                        span { class: "text-[11px] text-muted-foreground", "Rotate" }
                                                        div { class: "grid grid-cols-4 gap-1",
                                                            for (rot_val, rot_lbl) in [(0.0, "0°"), (45.0, "45°"), (90.0, "90°"), (-45.0, "-45°")] {
                                                                {
                                                                    let sel_r = sel_list.clone();
                                                                    rsx! {
                                                                        Button {
                                                                            variant: ButtonVariant::Secondary,
                                                                            size: ButtonSize::Xs,
                                                                            class: "h-6 text-[10px]",
                                                                            onclick: move |_| {
                                                                                push_history();
                                                                                let mut d = doc.write();
                                                                                for node in &mut d.nodes {
                                                                                    if sel_r.contains(&node.id) {
                                                                                        node.rotation = rot_val;
                                                                                    }
                                                                                }
                                                                                drop(d);
                                                                                sync_to_state();
                                                                            },
                                                                            "{rot_lbl}"
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                    if doc.read().nodes.iter().any(|n| sel_list.contains(&n.id) && matches!(n.kind, CanvasNodeKind::Path { .. })) {
                                                        div { class: "space-y-1.5",
                                                            span { class: "text-[11px] text-muted-foreground", "Vector Path" }
                                                            div { class: "grid grid-cols-2 gap-1",
                                                                {
                                                                    let sel_p = sel_list.clone();
                                                                    let sel_fh = sel_list.clone();
                                                                    let sel_fv = sel_list.clone();
                                                                    let sel_sim = sel_list.clone();
                                                                    rsx! {
                                                                        Button {
                                                                            variant: ButtonVariant::Secondary,
                                                                            size: ButtonSize::Xs,
                                                                            class: "h-6 text-[10px]",
                                                                            onclick: move |_| {
                                                                                push_history();
                                                                                let mut d = doc.write();
                                                                                for node in &mut d.nodes {
                                                                                    if sel_p.contains(&node.id) {
                                                                                        if let CanvasNodeKind::Path { ref mut closed, .. } = node.kind {
                                                                                            *closed = !*closed;
                                                                                        }
                                                                                    }
                                                                                }
                                                                                drop(d);
                                                                                sync_to_state();
                                                                            },
                                                                            "Toggle Close"
                                                                        }
                                                                        Button {
                                                                            variant: ButtonVariant::Secondary,
                                                                            size: ButtonSize::Xs,
                                                                            class: "h-6 text-[10px]",
                                                                            onclick: move |_| {
                                                                                push_history();
                                                                                let mut d = doc.write();
                                                                                for node in &mut d.nodes {
                                                                                    if sel_sim.contains(&node.id) {
                                                                                        if let CanvasNodeKind::Path { ref mut points, .. } = node.kind {
                                                                                            *points = orynthia_core::canvas::simplify_polyline(points, 0.025);
                                                                                        }
                                                                                    }
                                                                                }
                                                                                drop(d);
                                                                                sync_to_state();
                                                                            },
                                                                            "Simplify"
                                                                        }
                                                                        Button {
                                                                            variant: ButtonVariant::Secondary,
                                                                            size: ButtonSize::Xs,
                                                                            class: "h-6 text-[10px]",
                                                                            onclick: move |_| {
                                                                                push_history();
                                                                                let mut d = doc.write();
                                                                                for node in &mut d.nodes {
                                                                                    if sel_fh.contains(&node.id) {
                                                                                        if let CanvasNodeKind::Path { ref mut points, .. } = node.kind {
                                                                                            for p in points.iter_mut() {
                                                                                                p.x = 1.0 - p.x;
                                                                                            }
                                                                                        }
                                                                                    }
                                                                                }
                                                                                drop(d);
                                                                                sync_to_state();
                                                                            },
                                                                            "Flip H"
                                                                        }
                                                                        Button {
                                                                            variant: ButtonVariant::Secondary,
                                                                            size: ButtonSize::Xs,
                                                                            class: "h-6 text-[10px]",
                                                                            onclick: move |_| {
                                                                                push_history();
                                                                                let mut d = doc.write();
                                                                                for node in &mut d.nodes {
                                                                                    if sel_fv.contains(&node.id) {
                                                                                        if let CanvasNodeKind::Path { ref mut points, .. } = node.kind {
                                                                                            for p in points.iter_mut() {
                                                                                                p.y = 1.0 - p.y;
                                                                                            }
                                                                                        }
                                                                                    }
                                                                                }
                                                                                drop(d);
                                                                                sync_to_state();
                                                                            },
                                                                            "Flip V"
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

                                    // Align Menu (when 2+ nodes are selected)
                                    if sel_count >= 2 {
                                        div { class: "w-px h-4 bg-border/40 mx-0.5" }
                                        div { class: "relative",
                                            {
                                                let align_open = open_tool_menu() == Some("align");
                                                rsx! {
                                                    button {
                                                        r#type: "button",
                                                        class: if align_open {
                                                            "h-7 px-2.5 rounded-lg inline-flex items-center gap-1 text-xs font-medium bg-primary/15 text-primary cursor-pointer transition-colors"
                                                        } else {
                                                            "h-7 px-2.5 rounded-lg inline-flex items-center gap-1 text-xs font-medium text-foreground/90 hover:bg-accent cursor-pointer transition-colors"
                                                        },
                                                        onclick: move |_| {
                                                            open_tool_menu.set(if align_open { None } else { Some("align") });
                                                        },
                                                        "Align"
                                                        svg {
                                                            style: "width: 8px; height: 8px;",
                                                            view_box: "0 0 10 10",
                                                            fill: "none",
                                                            stroke: "currentColor",
                                                            stroke_width: "1.5",
                                                            stroke_linecap: "round",
                                                            stroke_linejoin: "round",
                                                            polyline { points: "2,3.5 5,6.5 8,3.5" }
                                                        }
                                                    }
                                                    if align_open {
                                                        div {
                                                            class: "mv-panel-enter absolute bottom-full mb-3 left-1/2 -translate-x-1/2 z-50 w-44 rounded-2xl bg-popover/95 backdrop-blur-md p-1.5 shadow-2xl ring-1 ring-black/5 dark:ring-white/10 space-y-0.5 text-xs",
                                                            for (axis, tip) in [
                                                                (AlignAxis::Left, "Align Left"),
                                                                (AlignAxis::CenterH, "Align Center"),
                                                                (AlignAxis::Right, "Align Right"),
                                                                (AlignAxis::Top, "Align Top"),
                                                                (AlignAxis::CenterV, "Align Middle"),
                                                                (AlignAxis::Bottom, "Align Bottom"),
                                                            ] {
                                                                {
                                                                    let sel_a = sel_list.clone();
                                                                    rsx! {
                                                                        button {
                                                                            r#type: "button",
                                                                            class: "w-full flex items-center rounded-xl px-2.5 py-2 text-left text-foreground hover:bg-accent cursor-pointer transition-colors",
                                                                            onclick: move |_| {
                                                                                open_tool_menu.set(None);
                                                                                push_history();
                                                                                align_selected_nodes(&mut doc.write(), &sel_a, axis);
                                                                                sync_to_state();
                                                                            },
                                                                            "{tip}"
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                            if sel_count >= 3 {
                                                                div { class: "my-1 h-px bg-border/40" }
                                                                for (d_axis, d_tip) in [
                                                                    (DistributeAxis::Horizontal, "Distribute Horizontally"),
                                                                    (DistributeAxis::Vertical, "Distribute Vertically"),
                                                                ] {
                                                                    {
                                                                        let sel_dist = sel_list.clone();
                                                                        rsx! {
                                                                            button {
                                                                                r#type: "button",
                                                                                class: "w-full flex items-center rounded-xl px-2.5 py-2 text-left text-foreground hover:bg-accent cursor-pointer transition-colors",
                                                                                onclick: move |_| {
                                                                                    open_tool_menu.set(None);
                                                                                    push_history();
                                                                                    distribute_selected_nodes(&mut doc.write(), &sel_dist, d_axis);
                                                                                    sync_to_state();
                                                                                },
                                                                                "{d_tip}"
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

                                    Separator { orientation: SeparatorOrientation::Vertical, class: "h-4 mx-0.5" }
                                    {
                                        let sel_link = sel_list.clone();
                                        let sel_dup = sel_list.clone();
                                        let sel_del = sel_list.clone();
                                        rsx! {
                                            if sel_count == 1 && is_canvas_file {
                                                Button {
                                                    variant: ButtonVariant::Ghost,
                                                    size: ButtonSize::Xs,
                                                    title: "Copy WikiLink to this part of canvas for Notes",
                                                    class: "h-7 px-2 text-xs gap-1",
                                                    onclick: move |_| {
                                                        if let (Some(nid), Some(ref cpath)) = (sel_link.first(), &active_path) {
                                                            let c_name = cpath
                                                                .file_name()
                                                                .and_then(|s| s.to_str())
                                                                .unwrap_or("Canvas.canvas");
                                                            let label = doc
                                                                .read()
                                                                .node_by_id(nid)
                                                                .map(|n| n.title_or_text().trim().to_string())
                                                                .unwrap_or_default();
                                                            let link = if label.is_empty() {
                                                                format!("[[{c_name}#{nid}]]")
                                                            } else {
                                                                let safe_lbl = label.replace(['[', ']', '|', '\n'], " ");
                                                                format!("[[{c_name}#{nid}|{safe_lbl}]]")
                                                            };
                                                            WorkspaceState::copy_to_clipboard(&link);
                                                            state.notify(format!("Copied {link}"));
                                                        }
                                                    },
                                                    "Link"
                                                }
                                            }
                                            Button {
                                                variant: ButtonVariant::Ghost,
                                                size: ButtonSize::Xs,
                                                title: "Duplicate (ctrl+d)",
                                                class: "h-7 px-2",
                                                onclick: move |_| {
                                                    push_history();
                                                    let copies: Vec<CanvasNode> = doc
                                                        .read()
                                                        .nodes
                                                        .iter()
                                                        .filter(|n| sel_dup.contains(&n.id))
                                                        .cloned()
                                                        .collect();
                                                    let mut new_ids = Vec::with_capacity(copies.len());
                                                    let mut d = doc.write();
                                                    for mut copy in copies {
                                                        let new_id = next_id("node");
                                                        copy.id = new_id.clone();
                                                        copy.x += 28.0;
                                                        copy.y += 28.0;
                                                        copy.locked = false;
                                                        new_ids.push(new_id);
                                                        d.nodes.push(copy);
                                                    }
                                                    drop(d);
                                                    selected_nodes.set(new_ids);
                                                    sync_to_state();
                                                },
                                                CopyIcon { size: 13 }
                                            }
                                            Button {
                                                variant: ButtonVariant::Ghost,
                                                size: ButtonSize::Xs,
                                                title: "Delete (Del)",
                                                class: "h-7 px-2 text-destructive hover:bg-destructive/15 hover:text-destructive",
                                                onclick: move |_| {
                                                    push_history();
                                                    let mut d = doc.write();
                                                    d.nodes.retain(|n| n.locked || !sel_del.contains(&n.id));
                                                    let remaining: std::collections::HashSet<String> =
                                                        d.nodes.iter().map(|n| n.id.clone()).collect();
                                                    d.edges.retain(|ed| {
                                                        (ed.from_node.is_empty() || remaining.contains(&ed.from_node))
                                                            && (ed.to_node.is_empty() || remaining.contains(&ed.to_node))
                                                    });
                                                    drop(d);
                                                    selected_nodes.set(Vec::new());
                                                    sync_to_state();
                                                },
                                                TrashIcon { size: 13 }
                                            }
                                        }
                                    }
                                    }
                                }
                            }
                        }

                        {
                            let move_active = matches!(current_tool, CanvasTool::Select | CanvasTool::Pan);
                            let frame_active = matches!(current_tool, CanvasTool::Frame | CanvasTool::Section);
                            let shape_active = matches!(
                                current_tool,
                                CanvasTool::RoundedRect
                                    | CanvasTool::Rect
                                    | CanvasTool::Ellipse
                                    | CanvasTool::Diamond
                                    | CanvasTool::Hexagon
                                    | CanvasTool::Triangle
                                    | CanvasTool::Star
                                    | CanvasTool::Pill
                            );
                            let draw_active = matches!(current_tool, CanvasTool::Pen | CanvasTool::Arrow | CanvasTool::Line);
                            let active_move = if move_active { current_tool } else { CanvasTool::Select };
                            let active_frame = if frame_active { current_tool } else { last_frame_tool() };
                            let active_shape = if shape_active { current_tool } else { last_shape_tool() };
                            let active_draw = if draw_active { current_tool } else { last_conn_tool() };
                            let is_dev = dev_mode();
                            let mut select_tool = move |next_tool: CanvasTool| {
                                open_tool_menu.set(None);
                                if let Some(eid) = editing_node() {
                                    push_history();
                                    if let Some(n) = doc.write().node_by_id_mut(&eid) {
                                        n.set_text(editing_text());
                                    }
                                    editing_node.set(None);
                                    sync_to_state();
                                }
                                right_sheet.set(None);
                                hover_port.set(None);
                                tool.set(next_tool);
                            };

                            let cur_menu = open_tool_menu();
                            let mut note_files: Vec<String> = Vec::new();
                            fn collect_md(nodes: &[orynthia_core::VaultNode], out: &mut Vec<String>) {
                                for n in nodes {
                                    if out.len() >= 64 { return; }
                                    match n {
                                        orynthia_core::VaultNode::Note { relative_path, kind: orynthia_core::DocumentKind::Markdown, .. } => {
                                            out.push(relative_path.to_string_lossy().replace('\\', "/"));
                                        }
                                        orynthia_core::VaultNode::Folder { children, .. } => collect_md(children, out),
                                        _ => {}
                                    }
                                }
                            }
                            collect_md(&(state.vault_tree)(), &mut note_files);
                            note_files.sort();

                            let mut db_files: Vec<String> = Vec::new();
                            fn collect_db(nodes: &[orynthia_core::VaultNode], out: &mut Vec<String>) {
                                for n in nodes {
                                    if out.len() >= 64 { return; }
                                    match n {
                                        orynthia_core::VaultNode::Note { relative_path, kind: orynthia_core::DocumentKind::Database, .. } => {
                                            out.push(relative_path.to_string_lossy().replace('\\', "/"));
                                        }
                                        orynthia_core::VaultNode::Folder { children, .. } => collect_db(children, out),
                                        _ => {}
                                    }
                                }
                            }
                            collect_db(&(state.vault_tree)(), &mut db_files);
                            db_files.sort();
                            let active_schema = (state.db_schema)();

                            rsx! {
                                div { class: "pointer-events-none absolute bottom-4 inset-x-0 z-30 flex justify-center",
                                    div {
                                        class: "pointer-events-auto",
                                        onmousedown: move |e: MouseEvent| e.stop_propagation(),
                                        div {
                                            class: "flex flex-row items-center gap-1.5 rounded-2xl bg-card/95 text-card-foreground px-3 py-2 shadow-2xl ring-1 ring-black/5 dark:ring-white/10 backdrop-blur-md",

                                            // 1. Move / Hand Split Pill
                                            div {
                                                class: if move_active {
                                                    "relative flex items-center rounded-xl bg-primary/15 p-0.5"
                                                } else {
                                                    "relative flex items-center rounded-xl hover:bg-muted/50 p-0.5 transition-colors"
                                                },
                                                button {
                                                    r#type: "button",
                                                    title: if active_move == CanvasTool::Pan { "Hand / Pan (H)" } else { "Move / Select (V)" },
                                                    class: if move_active {
                                                        "h-8 w-8 rounded-lg inline-flex items-center justify-center bg-primary text-primary-foreground shadow-sm cursor-pointer transition-all"
                                                    } else {
                                                        "h-8 w-8 rounded-lg inline-flex items-center justify-center text-muted-foreground hover:text-foreground cursor-pointer transition-all"
                                                    },
                                                    onclick: move |_| select_tool(active_move),
                                                    ToolIcon { tool: active_move }
                                                }
                                                button {
                                                    r#type: "button",
                                                    title: "Move & Hand tools",
                                                    class: "h-8 w-5 rounded-lg inline-flex items-center justify-center text-muted-foreground hover:text-foreground hover:bg-muted/60 cursor-pointer transition-colors",
                                                    onclick: move |_| {
                                                        open_tool_menu.set(if open_tool_menu() == Some("move") { None } else { Some("move") });
                                                    },
                                                    svg {
                                                        style: "width: 9px; height: 9px;",
                                                        view_box: "0 0 10 10",
                                                        fill: "none",
                                                        stroke: "currentColor",
                                                        stroke_width: "1.6",
                                                        stroke_linecap: "round",
                                                        stroke_linejoin: "round",
                                                        polyline { points: "2,3.5 5,6.5 8,3.5" }
                                                    }
                                                }
                                                if cur_menu == Some("move") {
                                                    div {
                                                        class: "mv-panel-enter absolute bottom-full mb-3 left-0 z-50 w-44 rounded-2xl bg-popover/95 backdrop-blur-md p-1.5 shadow-2xl ring-1 ring-black/5 dark:ring-white/10 space-y-0.5 text-xs",
                                                        for (mt, mname, mkey) in [
                                                            (CanvasTool::Select, "Move", "v"),
                                                            (CanvasTool::Pan, "Hand tool", "h"),
                                                        ] {
                                                            button {
                                                                r#type: "button",
                                                                class: if current_tool == mt {
                                                                    "w-full flex items-center justify-between gap-2 rounded-xl px-3 py-2 bg-primary/15 text-primary font-medium cursor-pointer"
                                                                } else {
                                                                    "w-full flex items-center justify-between gap-2 rounded-xl px-3 py-2 text-foreground hover:bg-accent cursor-pointer transition-colors"
                                                                },
                                                                onclick: move |_| select_tool(mt),
                                                                span { class: "flex items-center gap-2.5",
                                                                    ToolIcon { tool: mt }
                                                                    "{mname}"
                                                                }
                                                                span { class: "text-[10px] font-mono text-muted-foreground uppercase", "{mkey}" }
                                                            }
                                                        }
                                                    }
                                                }
                                            }

                                            // 2. Frame / Section Split Pill
                                            div {
                                                class: if frame_active {
                                                    "relative flex items-center rounded-xl bg-primary/15 p-0.5"
                                                } else {
                                                    "relative flex items-center rounded-xl hover:bg-muted/50 p-0.5 transition-colors"
                                                },
                                                button {
                                                    r#type: "button",
                                                    title: if active_frame == CanvasTool::Section { "Section (shift+s)" } else { "Frame (f)" },
                                                    class: if frame_active {
                                                        "h-8 w-8 rounded-lg inline-flex items-center justify-center bg-primary text-primary-foreground shadow-sm cursor-pointer transition-all"
                                                    } else {
                                                        "h-8 w-8 rounded-lg inline-flex items-center justify-center text-muted-foreground hover:text-foreground cursor-pointer transition-all"
                                                    },
                                                    onclick: move |_| select_tool(active_frame),
                                                    ToolIcon { tool: active_frame }
                                                }
                                                button {
                                                    r#type: "button",
                                                    title: "Frame & Section tools",
                                                    class: "h-8 w-5 rounded-lg inline-flex items-center justify-center text-muted-foreground hover:text-foreground hover:bg-muted/60 cursor-pointer transition-colors",
                                                    onclick: move |_| {
                                                        open_tool_menu.set(if open_tool_menu() == Some("frame") { None } else { Some("frame") });
                                                    },
                                                    svg {
                                                        style: "width: 9px; height: 9px;",
                                                        view_box: "0 0 10 10",
                                                        fill: "none",
                                                        stroke: "currentColor",
                                                        stroke_width: "1.6",
                                                        stroke_linecap: "round",
                                                        stroke_linejoin: "round",
                                                        polyline { points: "2,3.5 5,6.5 8,3.5" }
                                                    }
                                                }
                                                if cur_menu == Some("frame") {
                                                    div {
                                                        class: "mv-panel-enter absolute bottom-full mb-3 left-0 z-50 w-48 rounded-2xl bg-popover/95 backdrop-blur-md p-1.5 shadow-2xl ring-1 ring-black/5 dark:ring-white/10 space-y-0.5 text-xs",
                                                        for (ft, fname, fkey) in [
                                                            (CanvasTool::Frame, "Frame", "f"),
                                                            (CanvasTool::Section, "Section", "shift+s"),
                                                        ] {
                                                            button {
                                                                r#type: "button",
                                                                class: if current_tool == ft {
                                                                    "w-full flex items-center justify-between gap-2 rounded-xl px-3 py-2 bg-primary/15 text-primary font-medium cursor-pointer"
                                                                } else {
                                                                    "w-full flex items-center justify-between gap-2 rounded-xl px-3 py-2 text-foreground hover:bg-accent cursor-pointer transition-colors"
                                                                },
                                                                onclick: move |_| {
                                                                    last_frame_tool.set(ft);
                                                                    select_tool(ft);
                                                                },
                                                                span { class: "flex items-center gap-2.5",
                                                                    ToolIcon { tool: ft }
                                                                    "{fname}"
                                                                }
                                                                span { class: "text-[10px] font-mono text-muted-foreground uppercase", "{fkey}" }
                                                            }
                                                        }
                                                    }
                                                }
                                            }

                                            // 3. Shapes & Image Split Pill
                                            div {
                                                class: if shape_active {
                                                    "relative flex items-center rounded-xl bg-primary/15 p-0.5"
                                                } else {
                                                    "relative flex items-center rounded-xl hover:bg-muted/50 p-0.5 transition-colors"
                                                },
                                                button {
                                                    r#type: "button",
                                                    title: "Shapes",
                                                    class: if shape_active {
                                                        "h-8 w-8 rounded-lg inline-flex items-center justify-center bg-primary text-primary-foreground shadow-sm cursor-pointer transition-all"
                                                    } else {
                                                        "h-8 w-8 rounded-lg inline-flex items-center justify-center text-muted-foreground hover:text-foreground cursor-pointer transition-all"
                                                    },
                                                    onclick: move |_| select_tool(active_shape),
                                                    ToolIcon { tool: active_shape }
                                                }
                                                button {
                                                    r#type: "button",
                                                    title: "Shape & Image tools",
                                                    class: "h-8 w-5 rounded-lg inline-flex items-center justify-center text-muted-foreground hover:text-foreground hover:bg-muted/60 cursor-pointer transition-colors",
                                                    onclick: move |_| {
                                                        open_tool_menu.set(if open_tool_menu() == Some("shapes") { None } else { Some("shapes") });
                                                    },
                                                    svg {
                                                        style: "width: 9px; height: 9px;",
                                                        view_box: "0 0 10 10",
                                                        fill: "none",
                                                        stroke: "currentColor",
                                                        stroke_width: "1.6",
                                                        stroke_linecap: "round",
                                                        stroke_linejoin: "round",
                                                        polyline { points: "2,3.5 5,6.5 8,3.5" }
                                                    }
                                                }
                                                if cur_menu == Some("shapes") {
                                                    div {
                                                        class: "mv-panel-enter absolute bottom-full mb-3 left-1/2 -translate-x-1/2 z-50 w-64 rounded-2xl bg-popover/95 backdrop-blur-md p-2 shadow-2xl ring-1 ring-black/5 dark:ring-white/10 space-y-2 text-xs",
                                                        div { class: "px-2 pt-1 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground",
                                                            "Shapes"
                                                        }
                                                        div { class: "grid grid-cols-2 gap-1",
                                                            for (st, name, key_hint) in [
                                                                (CanvasTool::Rect, "Rectangle", "r"),
                                                                (CanvasTool::RoundedRect, "Card", ""),
                                                                (CanvasTool::Ellipse, "Ellipse", "o"),
                                                                (CanvasTool::Diamond, "Diamond", ""),
                                                                (CanvasTool::Hexagon, "Hexagon", ""),
                                                                (CanvasTool::Triangle, "Triangle", ""),
                                                                (CanvasTool::Star, "Star", ""),
                                                                (CanvasTool::Pill, "Pill", ""),
                                                            ] {
                                                                button {
                                                                    r#type: "button",
                                                                    class: if current_tool == st {
                                                                        "flex items-center justify-between gap-1.5 rounded-xl px-2.5 py-2 bg-primary/15 text-primary font-medium cursor-pointer"
                                                                    } else {
                                                                        "flex items-center justify-between gap-1.5 rounded-xl px-2.5 py-2 text-foreground hover:bg-accent cursor-pointer transition-colors"
                                                                    },
                                                                    onclick: move |_| {
                                                                        last_shape_tool.set(st);
                                                                        select_tool(st);
                                                                    },
                                                                    span { class: "flex items-center gap-2 truncate",
                                                                        ToolIcon { tool: st }
                                                                        "{name}"
                                                                    }
                                                                    if !key_hint.is_empty() {
                                                                        span { class: "text-[10px] font-mono text-muted-foreground uppercase", "{key_hint}" }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                        div { class: "pt-1 border-t border-border/30",
                                                            button {
                                                                r#type: "button",
                                                                class: "w-full flex items-center gap-2.5 rounded-xl px-2.5 py-2 text-foreground hover:bg-accent cursor-pointer transition-colors",
                                                                onclick: move |_| {
                                                                    open_tool_menu.set(None);
                                                                    if let Some(src) = pick_image_data_uri() {
                                                                        let z = zoom().max(0.25);
                                                                        let p = pan();
                                                                        let wx = (-p.x + 220.0) / z;
                                                                        let wy = (-p.y + 140.0) / z;
                                                                        push_history();
                                                                        let id = next_id("img");
                                                                        doc.write().nodes.push(CanvasNode::new(
                                                                            id.clone(),
                                                                            CanvasNodeKind::Image { src },
                                                                            wx,
                                                                            wy,
                                                                            260.0,
                                                                            180.0,
                                                                        ));
                                                                        selected_nodes.set(vec![id]);
                                                                        selected_edge.set(None);
                                                                        select_tool(CanvasTool::Select);
                                                                        sync_to_state();
                                                                    }
                                                                },
                                                                svg {
                                                                    style: "width: 15px; height: 15px;",
                                                                    view_box: "0 0 16 16",
                                                                    fill: "none",
                                                                    stroke: "currentColor",
                                                                    stroke_width: "1.5",
                                                                    stroke_linecap: "round",
                                                                    stroke_linejoin: "round",
                                                                    rect { x: "2.2", y: "2.6", width: "11.6", height: "10.8", rx: "2" }
                                                                    circle { cx: "5.8", cy: "6.2", r: "1" }
                                                                    path { d: "M2.6 11.4l3.2-3 2.4 2.2 2-1.8 3.2 2.6" }
                                                                }
                                                                "Place image..."
                                                            }
                                                        }
                                                    }
                                                }
                                            }

                                            // 4. Pen / Connectors Split Pill
                                            div {
                                                class: if draw_active {
                                                    "relative flex items-center rounded-xl bg-primary/15 p-0.5"
                                                } else {
                                                    "relative flex items-center rounded-xl hover:bg-muted/50 p-0.5 transition-colors"
                                                },
                                                button {
                                                    r#type: "button",
                                                    title: "Pen & Connectors",
                                                    class: if draw_active {
                                                        "h-8 w-8 rounded-lg inline-flex items-center justify-center bg-primary text-primary-foreground shadow-sm cursor-pointer transition-all"
                                                    } else {
                                                        "h-8 w-8 rounded-lg inline-flex items-center justify-center text-muted-foreground hover:text-foreground cursor-pointer transition-all"
                                                    },
                                                    onclick: move |_| select_tool(active_draw),
                                                    ToolIcon { tool: active_draw }
                                                }
                                                button {
                                                    r#type: "button",
                                                    title: "Pen & Connector tools",
                                                    class: "h-8 w-5 rounded-lg inline-flex items-center justify-center text-muted-foreground hover:text-foreground hover:bg-muted/60 cursor-pointer transition-colors",
                                                    onclick: move |_| {
                                                        open_tool_menu.set(if open_tool_menu() == Some("draw") { None } else { Some("draw") });
                                                    },
                                                    svg {
                                                        style: "width: 9px; height: 9px;",
                                                        view_box: "0 0 10 10",
                                                        fill: "none",
                                                        stroke: "currentColor",
                                                        stroke_width: "1.6",
                                                        stroke_linecap: "round",
                                                        stroke_linejoin: "round",
                                                        polyline { points: "2,3.5 5,6.5 8,3.5" }
                                                    }
                                                }
                                                if cur_menu == Some("draw") {
                                                    div {
                                                        class: "mv-panel-enter absolute bottom-full mb-3 left-1/2 -translate-x-1/2 z-50 w-44 rounded-2xl bg-popover/95 backdrop-blur-md p-1.5 shadow-2xl ring-1 ring-black/5 dark:ring-white/10 space-y-0.5 text-xs",
                                                        for (ct, cname, key_hint) in [
                                                            (CanvasTool::Pen, "Pencil", "p"),
                                                            (CanvasTool::Arrow, "Arrow", "a"),
                                                            (CanvasTool::Line, "Line", "l"),
                                                        ] {
                                                            button {
                                                                r#type: "button",
                                                                class: if current_tool == ct {
                                                                    "w-full flex items-center justify-between gap-2 rounded-xl px-3 py-2 bg-primary/15 text-primary font-medium cursor-pointer"
                                                                } else {
                                                                    "w-full flex items-center justify-between gap-2 rounded-xl px-3 py-2 text-foreground hover:bg-accent cursor-pointer transition-colors"
                                                                },
                                                                onclick: move |_| {
                                                                    last_conn_tool.set(ct);
                                                                    select_tool(ct);
                                                                },
                                                                span { class: "flex items-center gap-2.5",
                                                                    ToolIcon { tool: ct }
                                                                    "{cname}"
                                                                }
                                                                span { class: "text-[10px] font-mono text-muted-foreground uppercase", "{key_hint}" }
                                                            }
                                                        }
                                                    }
                                                }
                                            }

                                            // 5. Text (T)
                                            button {
                                                r#type: "button",
                                                title: "Text (t)",
                                                class: if current_tool == CanvasTool::Text {
                                                    "h-9 w-9 rounded-xl inline-flex items-center justify-center bg-primary text-primary-foreground shadow-sm cursor-pointer transition-all"
                                                } else {
                                                    "h-9 w-9 rounded-xl inline-flex items-center justify-center text-muted-foreground hover:text-foreground hover:bg-muted/50 cursor-pointer transition-all"
                                                },
                                                onclick: move |_| select_tool(CanvasTool::Text),
                                                ToolIcon { tool: CanvasTool::Text }
                                            }

                                            // 6. Code Block {} (C)
                                            button {
                                                r#type: "button",
                                                title: "Code Block (C)",
                                                class: if current_tool == CanvasTool::Code {
                                                    "h-9 w-9 rounded-xl inline-flex items-center justify-center bg-primary text-primary-foreground shadow-sm cursor-pointer transition-all"
                                                } else {
                                                    "h-9 w-9 rounded-xl inline-flex items-center justify-center text-muted-foreground hover:text-foreground hover:bg-muted/50 cursor-pointer transition-all"
                                                },
                                                onclick: move |_| select_tool(CanvasTool::Code),
                                                ToolIcon { tool: CanvasTool::Code }
                                            }

                                            div { class: "w-px h-5 bg-border/40 mx-1" }

                                            // 7. Link Vault Note onto Canvas
                                            div { class: "relative",
                                                button {
                                                    r#type: "button",
                                                    title: "Link Vault Note",
                                                    class: if cur_menu == Some("notes") {
                                                        "h-9 px-3 rounded-xl inline-flex items-center gap-1.5 bg-primary/15 text-primary text-xs font-medium cursor-pointer transition-all"
                                                    } else {
                                                        "h-9 px-3 rounded-xl inline-flex items-center gap-1.5 text-muted-foreground hover:text-foreground hover:bg-muted/50 text-xs font-medium cursor-pointer transition-all"
                                                    },
                                                    onclick: move |_| {
                                                        open_tool_menu.set(if open_tool_menu() == Some("notes") { None } else { Some("notes") });
                                                    },
                                                    svg {
                                                        style: "width: 15px; height: 15px;",
                                                        view_box: "0 0 16 16",
                                                        fill: "none",
                                                        stroke: "currentColor",
                                                        stroke_width: "1.5",
                                                        stroke_linecap: "round",
                                                        stroke_linejoin: "round",
                                                        path { d: "M4 2.2h5.2L12.8 5.8v8a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V3.2a1 1 0 0 1 1-1z" }
                                                        polyline { points: "9,2.2 9,6 12.8,6" }
                                                        line { x1: "5.5", y1: "8.8", x2: "10.5", y2: "8.8" }
                                                        line { x1: "5.5", y1: "11.3", x2: "8.8", y2: "11.3" }
                                                    }
                                                    "Note"
                                                }
                                                if cur_menu == Some("notes") {
                                                    div {
                                                        class: "mv-panel-enter absolute bottom-full mb-3 left-1/2 -translate-x-1/2 z-50 w-64 rounded-2xl bg-popover/95 backdrop-blur-md p-2 shadow-2xl ring-1 ring-black/5 dark:ring-white/10 text-xs",
                                                        div { class: "px-2.5 py-1.5 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground",
                                                            "Link Vault Note"
                                                        }
                                                        if note_files.is_empty() {
                                                            div { class: "px-2.5 py-3 text-xs text-muted-foreground text-center",
                                                                "No notes in vault"
                                                            }
                                                        } else {
                                                            div { class: "max-h-60 overflow-y-auto overscroll-contain space-y-0.5 pr-0.5",
                                                                for nf in note_files {
                                                                    {
                                                                        let nf_click = nf.clone();
                                                                        rsx! {
                                                                            button {
                                                                                r#type: "button",
                                                                                class: "w-full flex items-center justify-between gap-2 rounded-xl px-2.5 py-2 text-left text-foreground hover:bg-accent cursor-pointer transition-colors",
                                                                                onclick: move |_| {
                                                                                    open_tool_menu.set(None);
                                                                                    let z = zoom().max(0.25);
                                                                                    let p = pan();
                                                                                    let idx_n = (doc.read().nodes.len() % 4) as f64;
                                                                                    let wx = (-p.x + 240.0) / z + idx_n * 28.0;
                                                                                    let wy = (-p.y + 160.0) / z + idx_n * 28.0;
                                                                                    push_history();
                                                                                    let id = next_id("note");
                                                                                    doc.write().nodes.push(CanvasNode::new(
                                                                                        id.clone(),
                                                                                        CanvasNodeKind::File { file: nf_click.clone() },
                                                                                        wx,
                                                                                        wy,
                                                                                        300.0,
                                                                                        220.0,
                                                                                    ));
                                                                                    selected_nodes.set(vec![id]);
                                                                                    selected_edge.set(None);
                                                                                    select_tool(CanvasTool::Select);
                                                                                    sync_to_state();
                                                                                },
                                                                                span { class: "font-mono truncate text-[11px]", "{nf}" }
                                                                                Badge { variant: BadgeVariant::Secondary, class: "text-[9px] px-1.5 py-0 shrink-0", "MD" }
                                                                            }
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }

                                            // 8. Add Database Schema onto Canvas
                                            div { class: "relative",
                                                button {
                                                    r#type: "button",
                                                    title: "Add Database Schema",
                                                    class: if cur_menu == Some("schemas") {
                                                        "h-9 px-3 rounded-xl inline-flex items-center gap-1.5 bg-primary/15 text-primary text-xs font-medium cursor-pointer transition-all"
                                                    } else {
                                                        "h-9 px-3 rounded-xl inline-flex items-center gap-1.5 text-muted-foreground hover:text-foreground hover:bg-muted/50 text-xs font-medium cursor-pointer transition-all"
                                                    },
                                                    onclick: move |_| {
                                                        open_tool_menu.set(if open_tool_menu() == Some("schemas") { None } else { Some("schemas") });
                                                    },
                                                    svg {
                                                        style: "width: 15px; height: 15px;",
                                                        view_box: "0 0 16 16",
                                                        fill: "none",
                                                        stroke: "currentColor",
                                                        stroke_width: "1.5",
                                                        stroke_linecap: "round",
                                                        stroke_linejoin: "round",
                                                        ellipse { cx: "8", cy: "4.2", rx: "5", ry: "1.9" }
                                                        path { d: "M3 4.2v3.8c0 1.05 2.24 1.9 5 1.9s5-.85 5-1.9V4.2" }
                                                        path { d: "M3 8v3.8c0 1.05 2.24 1.9 5 1.9s5-.85 5-1.9V8" }
                                                    }
                                                    "Schema"
                                                }
                                                if cur_menu == Some("schemas") {
                                                    div {
                                                        class: "mv-panel-enter absolute bottom-full mb-3 left-1/2 -translate-x-1/2 z-50 w-64 rounded-2xl bg-popover/95 backdrop-blur-md p-2 shadow-2xl ring-1 ring-black/5 dark:ring-white/10 text-xs",
                                                        div { class: "px-2.5 py-1.5 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground",
                                                            "Add Database Schema"
                                                        }
                                                        div { class: "max-h-60 overflow-y-auto overscroll-contain space-y-0.5 pr-0.5",
                                                            button {
                                                                r#type: "button",
                                                                class: "w-full flex items-center justify-between gap-2 rounded-xl px-2.5 py-2 text-left text-foreground hover:bg-accent cursor-pointer transition-colors",
                                                                onclick: move |_| {
                                                                    open_tool_menu.set(None);
                                                                    let z = zoom().max(0.25);
                                                                    let p = pan();
                                                                    let idx_n = (doc.read().nodes.len() % 4) as f64;
                                                                    let wx = (-p.x + 240.0) / z + idx_n * 28.0;
                                                                    let wy = (-p.y + 160.0) / z + idx_n * 28.0;
                                                                    push_history();
                                                                    let s = (state.db_schema)();
                                                                    let engine_str = match s.engine {
                                                                        orynthia_core::db_builder::DbEngine::Sql => "sql",
                                                                        orynthia_core::db_builder::DbEngine::Postgres => "postgres",
                                                                        orynthia_core::db_builder::DbEngine::MongoDb => "mongodb",
                                                                    }.to_string();
                                                                    let id = next_id("schema");
                                                                    doc.write().nodes.push(CanvasNode::new(
                                                                        id.clone(),
                                                                        CanvasNodeKind::Schema {
                                                                            title: s.name.clone(),
                                                                            engine: engine_str,
                                                                            code: s.generate_code(),
                                                                        },
                                                                        wx,
                                                                        wy,
                                                                        540.0,
                                                                        320.0,
                                                                    ));
                                                                    selected_nodes.set(vec![id]);
                                                                    selected_edge.set(None);
                                                                    select_tool(CanvasTool::Select);
                                                                    sync_to_state();
                                                                },
                                                                span { class: "font-mono truncate text-[11px]", "{active_schema.name}" }
                                                                Badge { variant: BadgeVariant::Default, class: "text-[9px] px-1.5 py-0 shrink-0", "Active" }
                                                            }
                                                            for dbf in db_files {
                                                                {
                                                                    let dbf_click = dbf.clone();
                                                                    rsx! {
                                                                        button {
                                                                            r#type: "button",
                                                                            class: "w-full flex items-center justify-between gap-2 rounded-xl px-2.5 py-2 text-left text-foreground hover:bg-accent cursor-pointer transition-colors",
                                                                            onclick: move |_| {
                                                                                open_tool_menu.set(None);
                                                                                let Some(info) = (state.vault)() else { return; };
                                                                                let Ok(raw) = std::fs::read_to_string(info.root_path.join(&dbf_click)) else { return; };
                                                                                let s = orynthia_core::db_builder::DbSchemaDocument::from_json(&raw);
                                                                                let engine_str = match s.engine {
                                                                                    orynthia_core::db_builder::DbEngine::Sql => "sql",
                                                                                    orynthia_core::db_builder::DbEngine::Postgres => "postgres",
                                                                                    orynthia_core::db_builder::DbEngine::MongoDb => "mongodb",
                                                                                }.to_string();
                                                                                let z = zoom().max(0.25);
                                                                                let p = pan();
                                                                                let idx_n = (doc.read().nodes.len() % 4) as f64;
                                                                                let wx = (-p.x + 240.0) / z + idx_n * 28.0;
                                                                                let wy = (-p.y + 160.0) / z + idx_n * 28.0;
                                                                                push_history();
                                                                                let id = next_id("schema");
                                                                                doc.write().nodes.push(CanvasNode::new(
                                                                                    id.clone(),
                                                                                    CanvasNodeKind::Schema {
                                                                                        title: s.name.clone(),
                                                                                        engine: engine_str,
                                                                                        code: s.generate_code(),
                                                                                    },
                                                                                    wx,
                                                                                    wy,
                                                                                    540.0,
                                                                                    320.0,
                                                                                ));
                                                                                selected_nodes.set(vec![id]);
                                                                                selected_edge.set(None);
                                                                                select_tool(CanvasTool::Select);
                                                                                sync_to_state();
                                                                            },
                                                                            span { class: "font-mono truncate text-[11px]", "{dbf}" }
                                                                            Badge { variant: BadgeVariant::Secondary, class: "text-[9px] px-1.5 py-0 shrink-0", "DB" }
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }

                                            div { class: "w-px h-5 bg-border/40 mx-1" }

                                            // 9. Dev / Code Inspector Toggle
                                            button {
                                                r#type: "button",
                                                title: "Toggle Code & SVG Inspector",
                                                class: if is_dev {
                                                    "h-9 px-3 rounded-xl inline-flex items-center justify-center bg-primary/15 text-primary cursor-pointer transition-all"
                                                } else {
                                                    "h-9 px-3 rounded-xl inline-flex items-center justify-center text-muted-foreground hover:text-foreground hover:bg-muted/50 cursor-pointer transition-all"
                                                },
                                                onclick: move |_| {
                                                    open_tool_menu.set(None);
                                                    dev_mode.set(!is_dev);
                                                },
                                                svg {
                                                    style: "width: 17px; height: 17px;",
                                                    view_box: "0 0 16 16",
                                                    fill: "none",
                                                    stroke: "currentColor",
                                                    stroke_width: "1.5",
                                                    stroke_linecap: "round",
                                                    stroke_linejoin: "round",
                                                    polyline { points: "5.5,4.5 2,8 5.5,11.5" }
                                                    polyline { points: "10.5,4.5 14,8 10.5,11.5" }
                                                    line { x1: "9", y1: "3.5", x2: "7", y2: "12.5" }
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
}
