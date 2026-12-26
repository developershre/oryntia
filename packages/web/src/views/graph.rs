use std::f64::consts::TAU;

use dioxus::prelude::*;
use mindvault_core::DocumentKind;
use ui::icons::{ArrowLeftIcon, CloseIcon, NetworkIcon, SettingsIcon};

use crate::state::{ActivePage, WebState};

/// Interactive pure-Rust SVG Knowledge Graph for the web workspace (with collapsible settings panel closed by default).
#[component]
pub fn GraphView() -> Element {
    let mut state = use_context::<WebState>();
    let notes = (state.notes)();
    let edges = state.graph_edges();
    let dark = (state.dark_mode)();

    let mut panel_open = use_signal(|| false);
    let mut filter_query = use_signal(String::new);
    let mut show_orphans = use_signal(|| true);
    let mut show_labels = use_signal(|| true);
    let mut pan_x = use_signal(|| 0.0_f64);
    let mut pan_y = use_signal(|| 0.0_f64);
    let mut zoom = use_signal(|| 1.0_f64);
    let mut dragging = use_signal(|| Option::<(f64, f64, f64, f64)>::None);

    let q = filter_query().trim().to_ascii_lowercase();
    let filtered_notes: Vec<_> = notes
        .into_iter()
        .filter(|n| {
            let matches_q = q.is_empty() || n.title.to_ascii_lowercase().contains(&q);
            let is_connected = edges.iter().any(|(a, b)| a == &n.path || b == &n.path);
            matches_q && (show_orphans() || is_connected)
        })
        .collect();

    let count = filtered_notes.len().max(1);
    let cx = 420.0_f64;
    let cy = 270.0_f64;
    let radius = if count <= 2 { 130.0 } else { 185.0 };

    let positions: Vec<(String, String, DocumentKind, f64, f64)> = filtered_notes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let angle = (i as f64) * TAU / (count as f64) - std::f64::consts::FRAC_PI_2;
            let x = cx + radius * angle.cos();
            let y = cy + radius * angle.sin();
            (n.path.clone(), n.title.clone(), n.kind, x, y)
        })
        .collect();

    let edge_stroke = if dark { "#475569" } else { "#94a3b8" };
    let label_fill = if dark { "#e2e8f0" } else { "#1e293b" };
    let px = pan_x();
    let py = pan_y();
    let z = zoom();

    rsx! {
        div { class: "flex-1 flex flex-col min-h-0 overflow-hidden bg-background",
            div { class: "h-9 shrink-0 px-3 border-b border-border flex items-center justify-between text-xs",
                div { class: "flex items-center gap-2",
                    button {
                        r#type: "button",
                        class: "h-7 px-2 rounded-md inline-flex items-center gap-1 hover:bg-accent text-muted-foreground hover:text-foreground cursor-pointer",
                        onclick: move |_| state.active_page.set(ActivePage::Workspace),
                        ArrowLeftIcon { size: 14 }
                        "Workspace"
                    }
                    span { class: "font-medium text-foreground flex items-center gap-1.5",
                        NetworkIcon { size: 16, class: "text-primary" }
                        "Knowledge Graph"
                    }
                }
                span { class: "text-[11px] text-muted-foreground",
                    "{positions.len()} nodes · {edges.len()} links"
                }
            }

            div {
                class: "relative flex-1 min-h-0 flex items-center justify-center overflow-hidden select-none cursor-grab active:cursor-grabbing",
                onmousedown: move |e| {
                    let c = e.client_coordinates();
                    dragging.set(Some((c.x, c.y, px, py)));
                },
                onmousemove: move |e| {
                    if let Some((x0, y0, px0, py0)) = dragging() {
                        let c = e.client_coordinates();
                        pan_x.set(px0 + (c.x - x0));
                        pan_y.set(py0 + (c.y - y0));
                    }
                },
                onmouseup: move |_| dragging.set(None),
                onwheel: move |e| {
                    let dy = e.delta().strip_units().y;
                    zoom.set((z * if dy < 0.0 { 1.08 } else { 0.92 }).clamp(0.4, 2.5));
                },

                svg {
                    view_box: "0 0 840 540",
                    class: "w-full h-full",
                    g { transform: "translate({px}, {py}) scale({z})",
                        for (src, dst) in edges {
                            {
                                let p1 = positions.iter().find(|(p, ..)| p == &src);
                                let p2 = positions.iter().find(|(p, ..)| p == &dst);
                                if let (Some((_, _, _, x1, y1)), Some((_, _, _, x2, y2))) = (p1, p2) {
                                    rsx! {
                                        line {
                                            x1: "{x1}", y1: "{y1}", x2: "{x2}", y2: "{y2}",
                                            stroke: "{edge_stroke}", stroke_width: "1.6", stroke_opacity: "0.75",
                                        }
                                    }
                                } else {
                                    rsx! {}
                                }
                            }
                        }

                        for (path, title, kind, nx, ny) in positions {
                            {
                                let node_fill = match kind {
                                    DocumentKind::Canvas => "#0d99ff",
                                    DocumentKind::Database => "#10b981",
                                    _ => "#6366f1",
                                };
                                let open_p = path.clone();
                                rsx! {
                                    g {
                                        style: "cursor: pointer;",
                                        onmousedown: move |e| e.stop_propagation(),
                                        onclick: move |_| state.open_note(open_p.clone()),
                                        circle { cx: "{nx}", cy: "{ny}", r: "15", fill: "{node_fill}", stroke: "#ffffff", stroke_width: "2" }
                                        if show_labels() {
                                            text {
                                                x: "{nx}", y: "{ny + 28.0}", text_anchor: "middle",
                                                font_size: "12", font_weight: "500", fill: "{label_fill}",
                                                "{title}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Floating Graph Settings (closed by default)
                if panel_open() {
                    div {
                        class: "absolute top-3 right-3 w-60 rounded-xl border border-border bg-card/95 backdrop-blur-sm shadow-lg text-xs overflow-hidden",
                        onmousedown: move |e| e.stop_propagation(),
                        div { class: "h-8 px-3 border-b border-border/60 flex items-center justify-between",
                            span { class: "font-medium text-foreground", "Graph settings" }
                            button {
                                r#type: "button",
                                class: "p-1 rounded hover:bg-accent text-muted-foreground hover:text-foreground cursor-pointer",
                                onclick: move |_| panel_open.set(false),
                                CloseIcon { size: 13 }
                            }
                        }
                        div { class: "p-3 space-y-2.5",
                            input {
                                r#type: "text",
                                value: "{filter_query}",
                                placeholder: "Filter nodes...",
                                class: "w-full h-7 rounded border border-border bg-background px-2 text-xs outline-none focus:border-primary",
                                oninput: move |e| filter_query.set(e.value()),
                            }
                            label { class: "flex items-center justify-between cursor-pointer",
                                span { "Show isolated nodes" }
                                input { r#type: "checkbox", checked: show_orphans(), onchange: move |e| show_orphans.set(e.checked()) }
                            }
                            label { class: "flex items-center justify-between cursor-pointer",
                                span { "Show labels" }
                                input { r#type: "checkbox", checked: show_labels(), onchange: move |e| show_labels.set(e.checked()) }
                            }
                        }
                    }
                } else {
                    button {
                        r#type: "button",
                        title: "Open graph settings",
                        class: "absolute top-3 right-3 h-8 w-8 rounded-lg border border-border bg-card/90 backdrop-blur-sm shadow inline-flex items-center justify-center text-muted-foreground hover:text-foreground cursor-pointer",
                        onmousedown: move |e| e.stop_propagation(),
                        onclick: move |_| panel_open.set(true),
                        SettingsIcon { size: 15 }
                    }
                }
            }
        }
    }
}
