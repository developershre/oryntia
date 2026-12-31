mod script;

use self::script::GRAPH_CANVAS_SCRIPT;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;

use dioxus::prelude::*;
use serde::Serialize;
use ui::components::ui::badge::{Badge, BadgeVariant};
use ui::components::ui::button::{Button, ButtonSize, ButtonVariant};
use ui::components::ui::input::{Input, InputSize};
use ui::components::ui::scroll_area::{ScrollArea, ScrollAreaOrientation, ScrollAreaViewport};
use ui::components::ui::switch::Switch;
use ui::icons::{
    ArrowRightIcon, ChevronDownIcon, ChevronRightIcon, CloseIcon, FolderOpenIcon, HomeIcon,
    MaximizeIcon, NetworkIcon, RestoreIcon, SettingsIcon,
};

use crate::state::{ActivePage, WorkspaceState};

#[derive(Serialize)]
struct GraphNodePayload {
    id: String,
    title: String,
    path: String,
    kind: String,
    is_center: bool,
}

#[derive(Serialize)]
struct GraphEdgePayload {
    source: String,
    target: String,
}

#[derive(Serialize)]
struct GraphSettingsPayload {
    arrows: bool,
    show_labels: bool,
    node_size: f32,
    link_thickness: f32,
    center_force: f32,
    repel_force: f32,
    link_distance: f32,
    is_local: bool,
}

#[derive(Serialize)]
struct GraphPayload {
    nodes: Vec<GraphNodePayload>,
    edges: Vec<GraphEdgePayload>,
    gpu: bool,
    dark: bool,
    settings: GraphSettingsPayload,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GraphDisplayMode {
    Canvas,
    List,
}

/// Interactive Obsidian-style Local Knowledge Graph with floating Filters/Display/Forces panel.
#[component]
pub fn GraphView(#[props(default = false)] split_mode: bool) -> Element {
    let mut state = use_context::<WorkspaceState>();
    let active_path_str = (state.active_note_path)()
        .map(|p| p.to_string_lossy().replace('\\', "/"));

    let mut display_mode = use_signal(|| GraphDisplayMode::Canvas);

    // Floating settings panel state (Obsidian style)
    let mut panel_open = use_signal(|| false);
    let mut sec_filters = use_signal(|| false);
    let mut sec_display = use_signal(|| false);
    let mut sec_forces = use_signal(|| false);

    // Filter & visual controls
    let mut filter_query = use_signal(String::new);
    let mut show_attachments = use_signal(|| false);
    let mut show_orphans = use_signal(|| true);
    let mut local_depth = use_signal(|| 1usize);
    let mut show_arrows = use_signal(|| false);
    let mut show_labels = use_signal(|| true);
    let mut node_size = use_signal(|| 6.0f32);
    let mut link_thickness = use_signal(|| 1.0f32);
    let mut center_force = use_signal(|| 0.002f32);
    let mut repel_force = use_signal(|| 950.0f32);
    let mut link_distance = use_signal(|| 145.0f32);

    let db = (state.db)();
    let gpu = (state.hardware_acceleration)();
    let dark = (state.dark_mode)();

    let (all_notes, all_edges) = match db {
        Some(ref database) => (
            database.list_notes().unwrap_or_default(),
            database.all_resolved_edges().unwrap_or_default(),
        ),
        None => (Vec::new(), Vec::new()),
    };

    // Build filtered node & edge sets for the Local Graph around the active note
    let q_lower = filter_query().trim().to_ascii_lowercase();
    let include_attachments = show_attachments();
    let include_orphans = show_orphans();

    let mut note_by_id: HashMap<String, _> = HashMap::with_capacity(all_notes.len());
    for n in &all_notes {
        let id = n.file_path.to_string_lossy().replace('\\', "/");
        note_by_id.insert(id, n);
    }

    // Adjacency list for Local Graph BFS
    let mut adj: HashMap<String, Vec<String>> = HashMap::new();
    for e in &all_edges {
        let s = e.source_path.to_string_lossy().replace('\\', "/");
        let t = e.target_path.to_string_lossy().replace('\\', "/");
        adj.entry(s.clone()).or_default().push(t.clone());
        adj.entry(t).or_default().push(s);
    }

    let mut depth_map: HashMap<String, usize> = HashMap::new();
    let allowed_ids: HashSet<String> = if let Some(ref center_id) = active_path_str {
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();
        visited.insert(center_id.clone());
        depth_map.insert(center_id.clone(), 0);
        queue.push_back((center_id.clone(), 0usize));
        let max_depth = local_depth();
        while let Some((curr, d)) = queue.pop_front() {
            if d >= max_depth {
                continue;
            }
            if let Some(neighbors) = adj.get(&curr) {
                for nb in neighbors {
                    if visited.insert(nb.clone()) {
                        depth_map.insert(nb.clone(), d + 1);
                        queue.push_back((nb.clone(), d + 1));
                    }
                }
            }
        }
        visited
    } else {
        HashSet::new()
    };

    let is_attachment_kind = |kind: &str| {
        matches!(kind, "PDF" | "IMG" | "AUD" | "VID")
    };

    // Filter nodes by attachment toggle and text query
    let mut candidate_ids: HashSet<String> = allowed_ids
        .into_iter()
        .filter(|id| {
            let Some(n) = note_by_id.get(id) else {
                return false;
            };
            if Some(id) == active_path_str.as_ref() {
                return true;
            }
            if !include_attachments && is_attachment_kind(&n.doc_kind) {
                return false;
            }
            if !q_lower.is_empty() && !n.title.to_ascii_lowercase().contains(&q_lower) {
                return false;
            }
            true
        })
        .collect();

    let filtered_edges: Vec<(String, String)> = all_edges
        .iter()
        .filter_map(|e| {
            let s = e.source_path.to_string_lossy().replace('\\', "/");
            let t = e.target_path.to_string_lossy().replace('\\', "/");
            let keep_main = depth_map.get(&s) != depth_map.get(&t);
            if candidate_ids.contains(&s) && candidate_ids.contains(&t) && keep_main {
                Some((s, t))
            } else {
                None
            }
        })
        .collect();

    if !include_orphans {
        let mut connected = HashSet::new();
        for (s, t) in &filtered_edges {
            connected.insert(s.clone());
            connected.insert(t.clone());
        }
        if let Some(ref center) = active_path_str {
            connected.insert(center.clone());
        }
        candidate_ids.retain(|id| connected.contains(id));
    }

    let mut filtered_nodes: Vec<_> = candidate_ids
        .iter()
        .filter_map(|id| note_by_id.get(id).copied())
        .collect();
    filtered_nodes.sort_by(|a, b| a.title.cmp(&b.title));

    let center_title = active_path_str
        .as_ref()
        .and_then(|id| note_by_id.get(id))
        .map(|n| n.title.clone());

    let header_title = match center_title {
        Some(t) => format!("Graph of {t}"),
        None => "Local Graph".to_string(),
    };

    let payload_json_preview = (
        active_path_str.clone(),
        display_mode(),
        filter_query(),
        show_attachments(),
        show_orphans(),
        local_depth(),
        show_arrows(),
        show_labels(),
        node_size(),
        link_thickness(),
        center_force(),
        repel_force(),
        link_distance(),
        gpu,
        dark,
    );
    let _ = payload_json_preview;

    use_effect(move || {
        // Read all reactive signals inside use_effect so clicking any node or changing
        // any note/filter/setting immediately updates the graph canvas.
        if display_mode() != GraphDisplayMode::Canvas {
            return;
        }
        let active_p = (state.active_note_path)()
            .map(|p| p.to_string_lossy().replace('\\', "/"));
        let Some(ref cid) = active_p else {
            return;
        };
        let db_val = (state.db)();
        let (notes_list, edges_list) = match db_val {
            Some(ref database) => (
                database.list_notes().unwrap_or_default(),
                database.all_resolved_edges().unwrap_or_default(),
            ),
            None => (Vec::new(), Vec::new()),
        };
        if notes_list.is_empty() {
            return;
        }

        let q_l = filter_query().trim().to_ascii_lowercase();
        let inc_att = show_attachments();
        let inc_orp = show_orphans();
        let depth_lim = local_depth();

        let mut by_id: HashMap<String, _> = HashMap::with_capacity(notes_list.len());
        for n in &notes_list {
            by_id.insert(n.file_path.to_string_lossy().replace('\\', "/"), n);
        }

        let mut adj_map: HashMap<String, Vec<String>> = HashMap::new();
        for e in &edges_list {
            let s = e.source_path.to_string_lossy().replace('\\', "/");
            let t = e.target_path.to_string_lossy().replace('\\', "/");
            adj_map.entry(s.clone()).or_default().push(t.clone());
            adj_map.entry(t).or_default().push(s);
        }

        let mut d_map: HashMap<String, usize> = HashMap::new();
        let allowed: HashSet<String> = {
            let mut vis = HashSet::new();
            let mut q = VecDeque::new();
            vis.insert(cid.clone());
            d_map.insert(cid.clone(), 0);
            q.push_back((cid.clone(), 0usize));
            while let Some((curr, d)) = q.pop_front() {
                if d >= depth_lim {
                    continue;
                }
                if let Some(nbs) = adj_map.get(&curr) {
                    for nb in nbs {
                        if vis.insert(nb.clone()) {
                            d_map.insert(nb.clone(), d + 1);
                            q.push_back((nb.clone(), d + 1));
                        }
                    }
                }
            }
            vis
        };

        let mut cands: HashSet<String> = allowed
            .into_iter()
            .filter(|id| {
                let Some(n) = by_id.get(id) else {
                    return false;
                };
                if Some(id) == active_p.as_ref() {
                    return true;
                }
                if !inc_att && matches!(n.doc_kind.as_str(), "PDF" | "IMG" | "AUD" | "VID") {
                    return false;
                }
                if !q_l.is_empty() && !n.title.to_ascii_lowercase().contains(&q_l) {
                    return false;
                }
                true
            })
            .collect();

        let f_edges: Vec<(String, String)> = edges_list
            .iter()
            .filter_map(|e| {
                let s = e.source_path.to_string_lossy().replace('\\', "/");
                let t = e.target_path.to_string_lossy().replace('\\', "/");
                let keep_main = d_map.get(&s) != d_map.get(&t);
                if cands.contains(&s) && cands.contains(&t) && keep_main {
                    Some((s, t))
                } else {
                    None
                }
            })
            .collect();

        if !inc_orp {
            let mut conn = HashSet::new();
            for (s, t) in &f_edges {
                conn.insert(s.clone());
                conn.insert(t.clone());
            }
            if let Some(ref c) = active_p {
                conn.insert(c.clone());
            }
            cands.retain(|id| conn.contains(id));
        }

        let mut f_nodes: Vec<_> = cands.iter().filter_map(|id| by_id.get(id).copied()).collect();
        f_nodes.sort_by(|a, b| a.title.cmp(&b.title));
        if f_nodes.is_empty() {
            return;
        }

        let payload = GraphPayload {
            nodes: f_nodes
                .iter()
                .map(|n| {
                    let id = n.file_path.to_string_lossy().replace('\\', "/");
                    let is_center = active_p.as_deref() == Some(id.as_str());
                    GraphNodePayload {
                        id: id.clone(),
                        title: n.title.clone(),
                        path: id,
                        kind: n.doc_kind.clone(),
                        is_center,
                    }
                })
                .collect(),
            edges: f_edges
                .into_iter()
                .map(|(source, target)| GraphEdgePayload { source, target })
                .collect(),
            gpu: (state.hardware_acceleration)(),
            dark: (state.dark_mode)(),
            settings: GraphSettingsPayload {
                arrows: show_arrows(),
                show_labels: show_labels(),
                node_size: node_size(),
                link_thickness: link_thickness(),
                center_force: center_force(),
                repel_force: repel_force(),
                link_distance: link_distance(),
                is_local: true,
            },
        };
        let Ok(json) = serde_json::to_string(&payload) else {
            return;
        };

        let mut eval = document::eval(GRAPH_CANVAS_SCRIPT);
        let _ = eval.send(json);
        let mut click_state = state;
        spawn(async move {
            while let Ok(path) = eval.recv::<String>().await {
                if !path.is_empty() {
                    click_state.open_note(PathBuf::from(path));
                }
            }
        });
    });

    rsx! {
        div { class: "flex-1 flex flex-col min-w-0 min-h-0 overflow-hidden bg-background",
            div { class: "h-9 shrink-0 px-4 border-b border-border/70 flex items-center justify-between text-xs select-none",
                div { class: "flex items-center gap-2 font-medium text-foreground truncate",
                    NetworkIcon { size: 15, class: "text-primary shrink-0" }
                    span { class: "truncate", "{header_title}" }
                    span { class: "text-muted-foreground font-normal shrink-0",
                        "· {filtered_nodes.len()} nodes · {filtered_edges.len()} links"
                    }
                }
                div { class: "flex items-center gap-1 shrink-0",
                    if (state.vault)().is_some() {
                        Button {
                            variant: if display_mode() == GraphDisplayMode::Canvas { ButtonVariant::Secondary } else { ButtonVariant::Ghost },
                            size: ButtonSize::Sm,
                            class: "h-6 px-2 text-xs",
                            onclick: move |_| display_mode.set(GraphDisplayMode::Canvas),
                            "Graph"
                        }
                        Button {
                            variant: if display_mode() == GraphDisplayMode::List { ButtonVariant::Secondary } else { ButtonVariant::Ghost },
                            size: ButtonSize::Sm,
                            class: "h-6 px-2 text-xs",
                            onclick: move |_| display_mode.set(GraphDisplayMode::List),
                            "List"
                        }
                    }
                    if split_mode {
                        Button {
                            variant: ButtonVariant::Ghost,
                            size: ButtonSize::Sm,
                            class: "h-6 w-6 p-0 ml-1",
                            title: "Expand graph to full view",
                            onclick: move |_| {
                                state.graph_split_open.set(false);
                                state.active_page.set(ActivePage::Graph);
                            },
                            MaximizeIcon { size: 13 }
                        }
                        Button {
                            variant: ButtonVariant::Ghost,
                            size: ButtonSize::Sm,
                            class: "h-6 w-6 p-0",
                            title: "Close graph pane",
                            onclick: move |_| state.graph_split_open.set(false),
                            CloseIcon { size: 13 }
                        }
                    } else {
                        Button {
                            variant: ButtonVariant::Ghost,
                            size: ButtonSize::Sm,
                            class: "h-7 gap-1.5 text-xs ml-1",
                            onclick: move |_| state.active_page.set(ActivePage::Workspace),
                            HomeIcon { size: 14 }
                            "Workspace"
                        }
                    }
                }
            }

            if (state.vault)().is_none() {
                div { class: "flex-1 flex items-center justify-center p-6",
                    div { class: "w-full max-w-xs flex flex-col items-center text-center gap-3",
                        NetworkIcon { size: 26, class: "text-primary/80" }
                        div { class: "space-y-1",
                            p { class: "text-sm font-medium text-foreground", "No Vault Opened" }
                            p { class: "text-xs text-muted-foreground",
                                "Open a vault to inspect note relationships."
                            }
                        }
                        Button {
                            variant: ButtonVariant::Outline,
                            size: ButtonSize::Sm,
                            class: "h-7 text-xs gap-1.5",
                            onclick: move |_| state.open_vault_dialog(),
                            FolderOpenIcon { size: 14 }
                            "Open Vault"
                        }
                    }
                }
            } else if active_path_str.is_none() {
                div { class: "flex-1 flex items-center justify-center p-6",
                    div { class: "w-full max-w-xs flex flex-col items-center text-center gap-2",
                        NetworkIcon { size: 26, class: "text-primary/80" }
                        p { class: "text-sm font-medium text-foreground", "No Note Selected" }
                        p { class: "text-xs text-muted-foreground",
                            "Open a note to inspect its local knowledge graph."
                        }
                    }
                }
            } else if display_mode() == GraphDisplayMode::Canvas {
                div { class: "flex-1 relative min-h-0 overflow-hidden",
                    canvas {
                        id: "orynthia-graph-canvas",
                        class: "w-full h-full block gpu-layer cursor-grab active:cursor-grabbing",
                    }

                    // Obsidian-style floating collapsible graph controls in top-right
                    if panel_open() {
                        div { class: "absolute top-3 right-3 w-64 rounded-xl border border-border bg-card/95 backdrop-blur-sm shadow-xs text-xs select-none overflow-hidden",
                            div { class: "h-8 px-3 border-b border-border/60 flex items-center justify-between text-muted-foreground",
                                span { class: "text-[11px] font-medium text-foreground", "Graph settings" }
                                div { class: "flex items-center gap-1",
                                    button {
                                        r#type: "button",
                                        title: "Reset graph settings",
                                        class: "p-1 rounded hover:bg-accent text-muted-foreground hover:text-foreground cursor-pointer",
                                        onclick: move |_| {
                                            filter_query.set(String::new());
                                            show_attachments.set(false);
                                            show_orphans.set(true);
                                            local_depth.set(1);
                                            show_arrows.set(false);
                                            show_labels.set(true);
                                            node_size.set(6.0);
                                            link_thickness.set(1.0);
                                            center_force.set(0.002);
                                            repel_force.set(950.0);
                                            link_distance.set(145.0);
                                        },
                                        RestoreIcon { size: 13 }
                                    }
                                    button {
                                        r#type: "button",
                                        title: "Close graph settings",
                                        class: "p-1 rounded hover:bg-accent text-muted-foreground hover:text-foreground cursor-pointer",
                                        onclick: move |_| panel_open.set(false),
                                        CloseIcon { size: 13 }
                                    }
                                }
                            }

                            div { class: "divide-y divide-border/50 max-h-[70vh] overflow-y-auto",
                                // Filters
                                div {
                                    button {
                                        r#type: "button",
                                        class: "w-full px-3 py-2 flex items-center gap-1.5 font-medium text-foreground hover:bg-accent/40 cursor-pointer",
                                        onclick: move |_| sec_filters.set(!sec_filters()),
                                        if sec_filters() { ChevronDownIcon { size: 13 } } else { ChevronRightIcon { size: 13 } }
                                        "Filters"
                                    }
                                    if sec_filters() {
                                        div { class: "px-3 pb-3 space-y-2.5 text-[11px]",
                                            Input {
                                                size: InputSize::Sm,
                                                value: filter_query(),
                                                placeholder: "Search files...",
                                                class: "h-7 px-2 text-xs",
                                                on_value_change: move |v| filter_query.set(v),
                                            }
                                            div { class: "flex items-center justify-between text-muted-foreground",
                                                span { "Depth" }
                                                div { class: "flex items-center gap-1",
                                                    Button {
                                                        variant: if local_depth() == 1 { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                                                        size: ButtonSize::Xs,
                                                        class: "h-6 px-2 text-[11px]",
                                                        onclick: move |_| local_depth.set(1),
                                                        "1"
                                                    }
                                                    Button {
                                                        variant: if local_depth() == 2 { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                                                        size: ButtonSize::Xs,
                                                        class: "h-6 px-2 text-[11px]",
                                                        onclick: move |_| local_depth.set(2),
                                                        "2"
                                                    }
                                                }
                                            }
                                            div { class: "flex items-center justify-between text-muted-foreground",
                                                span { "Attachments" }
                                                Switch {
                                                    checked: show_attachments(),
                                                    on_checked_change: move |v| show_attachments.set(v),
                                                }
                                            }
                                            div { class: "flex items-center justify-between text-muted-foreground",
                                                span { "Orphans" }
                                                Switch {
                                                    checked: show_orphans(),
                                                    on_checked_change: move |v| show_orphans.set(v),
                                                }
                                            }
                                        }
                                    }
                                }

                                // Display
                                div {
                                    button {
                                        r#type: "button",
                                        class: "w-full px-3 py-2 flex items-center gap-1.5 font-medium text-foreground hover:bg-accent/40 cursor-pointer",
                                        onclick: move |_| sec_display.set(!sec_display()),
                                        if sec_display() { ChevronDownIcon { size: 13 } } else { ChevronRightIcon { size: 13 } }
                                        "Display"
                                    }
                                    if sec_display() {
                                        div { class: "px-3 pb-3 space-y-2.5 text-[11px]",
                                            div { class: "flex items-center justify-between text-muted-foreground",
                                                span { "Arrows" }
                                                Switch {
                                                    checked: show_arrows(),
                                                    on_checked_change: move |v| show_arrows.set(v),
                                                }
                                            }
                                            div { class: "flex items-center justify-between text-muted-foreground",
                                                span { "Show labels" }
                                                Switch {
                                                    checked: show_labels(),
                                                    on_checked_change: move |v| show_labels.set(v),
                                                }
                                            }
                                            label { class: "block space-y-1 text-muted-foreground",
                                                div { class: "flex justify-between",
                                                    span { "Node size" }
                                                    span { "{node_size():.0}" }
                                                }
                                                input {
                                                    r#type: "range",
                                                    min: "3",
                                                    max: "12",
                                                    step: "1",
                                                    value: "{node_size()}",
                                                    class: "w-full accent-primary",
                                                    oninput: move |e| if let Ok(v) = e.value().parse::<f32>() { node_size.set(v); },
                                                }
                                            }
                                            label { class: "block space-y-1 text-muted-foreground",
                                                div { class: "flex justify-between",
                                                    span { "Link thickness" }
                                                    span { "{link_thickness():.1}" }
                                                }
                                                input {
                                                    r#type: "range",
                                                    min: "0.5",
                                                    max: "3.0",
                                                    step: "0.5",
                                                    value: "{link_thickness()}",
                                                    class: "w-full accent-primary",
                                                    oninput: move |e| if let Ok(v) = e.value().parse::<f32>() { link_thickness.set(v); },
                                                }
                                            }
                                        }
                                    }
                                }

                                // Forces
                                div {
                                    button {
                                        r#type: "button",
                                        class: "w-full px-3 py-2 flex items-center gap-1.5 font-medium text-foreground hover:bg-accent/40 cursor-pointer",
                                        onclick: move |_| sec_forces.set(!sec_forces()),
                                        if sec_forces() { ChevronDownIcon { size: 13 } } else { ChevronRightIcon { size: 13 } }
                                        "Forces"
                                    }
                                    if sec_forces() {
                                        div { class: "px-3 pb-3 space-y-2.5 text-[11px]",
                                            label { class: "block space-y-1 text-muted-foreground",
                                                div { class: "flex justify-between",
                                                    span { "Repel force" }
                                                    span { "{repel_force():.0}" }
                                                }
                                                input {
                                                    r#type: "range",
                                                    min: "300",
                                                    max: "2000",
                                                    step: "50",
                                                    value: "{repel_force()}",
                                                    class: "w-full accent-primary",
                                                    oninput: move |e| if let Ok(v) = e.value().parse::<f32>() { repel_force.set(v); },
                                                }
                                            }
                                            label { class: "block space-y-1 text-muted-foreground",
                                                div { class: "flex justify-between",
                                                    span { "Link distance" }
                                                    span { "{link_distance():.0}" }
                                                }
                                                input {
                                                    r#type: "range",
                                                    min: "60",
                                                    max: "260",
                                                    step: "10",
                                                    value: "{link_distance()}",
                                                    class: "w-full accent-primary",
                                                    oninput: move |e| if let Ok(v) = e.value().parse::<f32>() { link_distance.set(v); },
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    } else {
                        Button {
                            variant: ButtonVariant::Outline,
                            size: ButtonSize::IconSm,
                            title: "Open graph settings",
                            class: "absolute top-3 right-3 h-8 w-8 rounded-lg bg-card/90 backdrop-blur-sm shadow text-muted-foreground hover:text-foreground",
                            onclick: move |_| panel_open.set(true),
                            SettingsIcon { size: 15 }
                        }
                    }

                    if filtered_nodes.is_empty() {
                        div { class: "absolute inset-0 flex items-center justify-center pointer-events-none",
                            p { class: "text-xs text-muted-foreground",
                                "No matching nodes in this graph view."
                            }
                        }
                    }
                }
            } else {
                ScrollArea {
                    orientation: ScrollAreaOrientation::Vertical,
                    class: "flex-1 min-h-0",
                    ScrollAreaViewport { class: "h-full w-full overflow-y-auto overflow-x-hidden p-6",
                        div { class: "max-w-3xl mx-auto grid grid-cols-1 md:grid-cols-2 gap-6",
                            div { class: "space-y-2",
                                div { class: "px-2 text-[11px] font-medium uppercase tracking-wider text-muted-foreground",
                                    "Documents ({filtered_nodes.len()})"
                                }
                                div { class: "space-y-0.5",
                                    for note in filtered_nodes {
                                        {
                                            let path = note.file_path.clone();
                                            rsx! {
                                                button {
                                                    r#type: "button",
                                                    class: "w-full flex items-center justify-between px-2.5 py-1.5 rounded-lg text-xs hover:bg-accent/60 transition-colors text-left",
                                                    onclick: move |_| state.open_note(path.clone()),
                                                    span { class: "font-medium text-foreground truncate", "{note.title}" }
                                                    Badge { variant: BadgeVariant::Outline, class: "text-[9px] px-1.5 py-0",
                                                        "{note.doc_kind}"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            div { class: "space-y-2",
                                div { class: "px-2 text-[11px] font-medium uppercase tracking-wider text-muted-foreground",
                                    "Connections ({filtered_edges.len()})"
                                }
                                if filtered_edges.is_empty() {
                                    p { class: "px-2 text-xs text-muted-foreground",
                                        "No resolved [[WikiLinks]] yet."
                                    }
                                } else {
                                    div { class: "space-y-1",
                                        for (src_s, tgt_s) in filtered_edges {
                                            {
                                                let src = PathBuf::from(&src_s);
                                                let tgt = PathBuf::from(&tgt_s);
                                                let src_title = note_by_id.get(&src_s).map(|n| n.title.clone()).unwrap_or(src_s.clone());
                                                let tgt_title = note_by_id.get(&tgt_s).map(|n| n.title.clone()).unwrap_or(tgt_s.clone());
                                                rsx! {
                                                    div { class: "flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-muted/35 text-xs",
                                                        button {
                                                            r#type: "button",
                                                            class: "font-medium text-foreground hover:text-primary truncate",
                                                            onclick: move |_| state.open_note(src.clone()),
                                                            "{src_title}"
                                                        }
                                                        span { class: "text-muted-foreground shrink-0", ArrowRightIcon { size: 14 } }
                                                        button {
                                                            r#type: "button",
                                                            class: "font-medium text-primary hover:underline truncate",
                                                            onclick: move |_| state.open_note(tgt.clone()),
                                                            "{tgt_title}"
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
    }
}

