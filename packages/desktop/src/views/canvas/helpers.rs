use dioxus::prelude::*;
use orynthia_core::{
    edge_svg_path, smooth_svg_path, ArrowKind, CanvasDocument, CanvasNode, CanvasNodeKind,
    EdgeSide, Vec2, VectorShape,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CanvasTool {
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
pub(super) enum ResizeHandle {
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
pub(super) enum DragAction {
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
pub(super) enum RightClickSheet {
    Node { id: String, x: f64, y: f64 },
    Edge { id: String, x: f64, y: f64 },
    Canvas { x: f64, y: f64 },
}

pub(super) const SWATCH_COLORS: [&str; 8] = [
    "#ffffff", "#18181b", "#6366f1", "#0ea5e9", "#10b981", "#f59e0b", "#f43f5e", "#a855f7",
];

pub(super) fn next_id(prefix: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{prefix}-{nanos:x}")
}

pub(super) fn wrap_svg_lines(text: &str, max_chars: usize, max_lines: usize) -> Vec<String> {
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

pub(super) fn encode_base64(bytes: &[u8]) -> String {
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

pub(super) fn pick_image_data_uri() -> Option<String> {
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

pub(super) fn shape_from_tool(tool: CanvasTool) -> Option<(CanvasNodeKind, f64, f64)> {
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
pub(super) fn compute_snap_guides(doc: &CanvasDocument, active_id: &str) -> (Option<f64>, Option<f64>) {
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
pub(super) enum AlignAxis {
    Left,
    CenterH,
    Right,
    Top,
    CenterV,
    Bottom,
}

pub(super) fn align_selected_nodes(doc: &mut CanvasDocument, selected: &[String], axis: AlignAxis) {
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
pub(super) enum DistributeAxis {
    Horizontal,
    Vertical,
}

pub(super) fn distribute_selected_nodes(doc: &mut CanvasDocument, selected: &[String], axis: DistributeAxis) {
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

pub(super) fn triangle_points(x: f64, y: f64, w: f64, h: f64) -> String {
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

pub(super) fn star_points(x: f64, y: f64, w: f64, h: f64) -> String {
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

pub(super) fn hexagon_points(x: f64, y: f64, w: f64, h: f64) -> String {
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

pub(super) fn world_path_for_node(node: &CanvasNode, points: &[Vec2], closed: bool) -> String {
    let world_pts: Vec<Vec2> = points
        .iter()
        .map(|p| Vec2::new(node.x + p.x * node.width, node.y + p.y * node.height))
        .collect();
    smooth_svg_path(&world_pts, closed)
}

pub(super) fn export_canvas_svg(doc: &CanvasDocument, dark: bool) -> String {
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
pub(super) fn ToolIcon(tool: CanvasTool) -> Element {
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
