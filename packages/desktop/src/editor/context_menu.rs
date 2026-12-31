use dioxus::prelude::*;
use ui::icons::{
    ArrowRightIcon, ChevronDownIcon, CloseIcon, CodeIcon, ColumnsIcon, CopyIcon, GridIcon,
    LinkIcon, NetworkIcon, RedoIcon, SaveIcon, SearchIcon, SquareCheckIcon, UndoIcon,
};

use crate::state::{ActivePage, EditorMode, WorkspaceState};

const CHECKBOX_OPTIONS: &[(&str, &str, &str)] = &[
    ("Task Checkbox", "- [ ]", "\n- [ ] "),
    ("Completed Task", "- [x]", "\n- [x] "),
    ("In Progress", "- [/]", "\n- [/] "),
    ("Edit / Note", "- [e]", "\n- [e] "),
    ("Completed Note", "- [E]", "\n- [E] "),
    ("Important", "- [!]", "\n- [!] "),
    ("Question", "- [?]", "\n- [?] "),
    ("Starred", "- [*]", "\n- [*] "),
    ("Cancelled", "- [-]", "\n- [-] "),
    ("Nested Sub-task", "  - [ ]", "\n  - [ ] "),
];

const TABLE_OPTIONS: &[(&str, &str, &str)] = &[
    (
        "Basic Table (2x2)",
        "2x2",
        "\n| Column 1 | Column 2 |\n| --- | --- |\n| Cell 1 | Cell 2 |\n",
    ),
    (
        "Grid Table (3x3)",
        "3x3",
        "\n| Column 1 | Column 2 | Column 3 |\n| --- | --- | --- |\n| A1 | B1 | C1 |\n| A2 | B2 | C2 |\n",
    ),
    (
        "Comparison Table",
        "vs",
        "\n| Feature | Option A | Option B |\n| --- | --- | --- |\n| Speed | Fast | Moderate |\n| Cost | Free | Paid |\n",
    ),
    (
        "Schedule / Timeline",
        "Time",
        "\n| Time | Activity | Status |\n| --- | --- | --- |\n| 09:00 | Planning | Pending |\n| 11:00 | Deep Work | In Progress |\n",
    ),
    (
        "Task Tracker",
        "Tasks",
        "\n| Task | Owner | Priority | Done |\n| --- | --- | --- | --- |\n| Setup | @me | High | [ ] |\n| Review | @team | Medium | [ ] |\n",
    ),
    (
        "Budget / Pricing",
        "$",
        "\n| Item | Qty | Cost | Total |\n| --- | --- | --- | --- |\n| Item A | 1 | $10 | $10 |\n| Item B | 2 | $15 | $30 |\n",
    ),
];

#[component]
fn ScissorsSvg() -> Element {
    rsx! {
        svg {
            width: "13",
            height: "13",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            circle { cx: "6", cy: "6", r: "3" }
            circle { cx: "6", cy: "18", r: "3" }
            line { x1: "20", y1: "4", x2: "8.12", y2: "15.88" }
            line { x1: "14.47", y1: "14.48", x2: "20", y2: "20" }
            line { x1: "8.12", y1: "8.12", x2: "12", y2: "12" }
        }
    }
}

#[component]
fn ClipboardSvg() -> Element {
    rsx! {
        svg {
            width: "13",
            height: "13",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            rect { width: "8", height: "4", x: "8", y: "2", rx: "1", ry: "1" }
            path { d: "M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2" }
        }
    }
}

#[component]
fn SelectAllSvg() -> Element {
    rsx! {
        svg {
            width: "13",
            height: "13",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            rect { width: "16", height: "16", x: "4", y: "4", rx: "2", stroke_dasharray: "3 3" }
            rect { width: "8", height: "8", x: "8", y: "8", rx: "1" }
        }
    }
}

#[component]
fn WrapTextSvg() -> Element {
    rsx! {
        svg {
            width: "13",
            height: "13",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            line { x1: "3", y1: "6", x2: "21", y2: "6" }
            path { d: "M3 12h15a3 3 0 1 1 0 6h-4" }
            polyline { points: "16 16 14 18 16 20" }
            line { x1: "3", y1: "18", x2: "10", y2: "18" }
        }
    }
}

#[component]
fn SigmaSvg() -> Element {
    rsx! {
        svg {
            width: "13",
            height: "13",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: "M18 7V4H6l6 8-6 8h12v-3" }
        }
    }
}

#[component]
fn QuoteSvg() -> Element {
    rsx! {
        svg {
            width: "13",
            height: "13",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: "M3 21c3 0 7-1 7-8V5c0-1.25-.756-2.017-2-2H4c-1.25 0-2 .75-2 1.972V11c0 1.25.75 2 2 2 1 0 1 0 1 1v1c0 1-1 2-2 2s-1 .008-1 1.031V20c0 1 0 1 1 1z" }
            path { d: "M15 21c3 0 7-1 7-8V5c0-1.25-.757-2.017-2-2h-4c-1.25 0-2 .75-2 1.972V11c0 1.25.75 2 2 2h.75c0 2.25.25 4-2.75 4v3c0 1 0 1 1 1z" }
        }
    }
}

#[component]
fn BulletListSvg() -> Element {
    rsx! {
        svg {
            width: "13",
            height: "13",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            line { x1: "8", y1: "6", x2: "21", y2: "6" }
            line { x1: "8", y1: "12", x2: "21", y2: "12" }
            line { x1: "8", y1: "18", x2: "21", y2: "18" }
            circle { cx: "4", cy: "6", r: "1", fill: "currentColor" }
            circle { cx: "4", cy: "12", r: "1", fill: "currentColor" }
            circle { cx: "4", cy: "18", r: "1", fill: "currentColor" }
        }
    }
}

#[component]
fn NumberedListSvg() -> Element {
    rsx! {
        svg {
            width: "13",
            height: "13",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            line { x1: "10", y1: "6", x2: "21", y2: "6" }
            line { x1: "10", y1: "12", x2: "21", y2: "12" }
            line { x1: "10", y1: "18", x2: "21", y2: "18" }
            path { d: "M4 6h1v4" }
            path { d: "M4 10h2" }
            path { d: "M6 18H4c0-1 2-2 2-3s-1-1.5-2-1" }
        }
    }
}

#[component]
fn MinusRuleSvg() -> Element {
    rsx! {
        svg {
            width: "13",
            height: "13",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            line { x1: "4", y1: "12", x2: "20", y2: "12" }
        }
    }
}

#[component]
fn DatabaseSchemaSvg() -> Element {
    rsx! {
        svg {
            width: "13",
            height: "13",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            ellipse { cx: "12", cy: "5", rx: "9", ry: "3" }
            path { d: "M3 5v14a9 3 0 0 0 18 0V5" }
            path { d: "M3 12a9 3 0 0 0 18 0" }
        }
    }
}

/// Microsoft Word-inspired floating Mini Toolbar + compact searchable Context Menu.
#[component]
pub fn EditorContextMenu(
    x: f64,
    y: f64,
    on_close: EventHandler<()>,
    on_insert: EventHandler<String>,
    on_wrap: EventHandler<(String, String)>,
) -> Element {
    let workspace = try_use_context::<WorkspaceState>();
    let mut menu_query = use_signal(String::new);
    let mut toolbar_cb_open = use_signal(|| false);
    let mut toolbar_tbl_open = use_signal(|| false);
    let mut toolbar_schema_open = use_signal(|| false);
    let mut toolbar_canvas_open = use_signal(|| false);

    let (db_files, canvas_files, active_db_name, active_note_rel) = if let Some(ref ws) = workspace {
        let mut dbs: Vec<String> = Vec::new();
        let mut canvases: Vec<String> = Vec::new();
        fn collect_vault_links(
            nodes: &[orynthia_core::VaultNode],
            dbs: &mut Vec<String>,
            canvases: &mut Vec<String>,
        ) {
            for n in nodes {
                match n {
                    orynthia_core::VaultNode::Note {
                        relative_path,
                        kind: orynthia_core::DocumentKind::Database,
                        ..
                    } if dbs.len() < 64 => {
                        dbs.push(relative_path.to_string_lossy().replace('\\', "/"));
                    }
                    orynthia_core::VaultNode::Note {
                        relative_path,
                        kind: orynthia_core::DocumentKind::Canvas,
                        ..
                    } if canvases.len() < 64 => {
                        canvases.push(relative_path.to_string_lossy().replace('\\', "/"));
                    }
                    orynthia_core::VaultNode::Folder { children, .. } => {
                        collect_vault_links(children, dbs, canvases);
                    }
                    _ => {}
                }
            }
        }
        collect_vault_links(&(ws.vault_tree)(), &mut dbs, &mut canvases);
        dbs.sort();
        canvases.sort();
        let db_name = (ws.db_schema)().name;
        let note_rel = (ws.active_note_path)()
            .map(|p| p.to_string_lossy().replace('\\', "/"));
        (dbs, canvases, db_name, note_rel)
    } else {
        (Vec::new(), Vec::new(), "Schema".to_string(), None)
    };
    let q = menu_query().trim().to_ascii_lowercase();
    let font_sz = workspace
        .as_ref()
        .map(|ws| (ws.editor_font_size)())
        .unwrap_or(16);
    let wrap_on = workspace
        .as_ref()
        .map(|ws| (ws.word_wrap)())
        .unwrap_or(true);
    let current_mode = workspace
        .as_ref()
        .map(|ws| (ws.editor_mode)())
        .unwrap_or(EditorMode::Hybrid);

    let show_undo = q.is_empty() || "undo".contains(&q);
    let show_redo = q.is_empty() || "redo".contains(&q);
    let show_cut = q.is_empty() || "cut".contains(&q);
    let show_copy = q.is_empty() || "copy".contains(&q);
    let show_paste = q.is_empty() || "paste".contains(&q);
    let show_select_all = q.is_empty() || "select all".contains(&q);
    let has_edit_group =
        show_undo || show_redo || show_cut || show_copy || show_paste || show_select_all;

    let mode_label = if current_mode == EditorMode::Source {
        "Switch to Preview Mode"
    } else {
        "Switch to Source Mode"
    };
    let show_find = q.is_empty() || "find & replace".contains(&q) || "find replace".contains(&q);
    let show_goto = q.is_empty() || "go to line".contains(&q);
    let show_graph = q.is_empty() || "knowledge graph".contains(&q);
    let show_embed_schema = q.is_empty() || "embed schema".contains(&q) || "database schema".contains(&q);
    let show_send_canvas = q.is_empty() || "send note to canvas".contains(&q) || "canvas".contains(&q);
    let show_mode = q.is_empty() || mode_label.to_ascii_lowercase().contains(&q);
    let show_wrap = q.is_empty() || "word wrap".contains(&q);
    let show_save = q.is_empty() || "save document".contains(&q);
    let has_doc_group = show_find
        || show_goto
        || show_graph
        || show_embed_schema
        || show_send_canvas
        || show_mode
        || show_wrap
        || show_save;

    rsx! {
        // Backdrop
        div {
            class: "fixed inset-0 z-40",
            onclick: move |_| on_close.call(()),
            oncontextmenu: move |e: MouseEvent| {
                e.prevent_default();
                on_close.call(());
            },
        }

        // Floating container anchored at cursor
        div {
            style: "left: {x}px; top: {y}px;",
            class: "fixed z-50 flex flex-col gap-1.5 select-none max-w-[calc(100vw-16px)]",
            onmousedown: move |e| e.prevent_default(),

            // 1. Word-style Floating Mini Formatting Toolbar
            div {
                class: "relative z-20 w-80 rounded-xl border border-border/80 bg-popover/95 backdrop-blur-md text-popover-foreground px-2.5 py-2 space-y-1.5 text-[11px]",
                // Row 1: Font size & Markdown writing tools
                div { class: "flex items-center justify-between gap-1 pb-1.5 border-b border-border/50",
                    div { class: "flex items-center gap-0.5",
                        if let Some(mut ws) = workspace {
                            button {
                                r#type: "button",
                                title: "Decrease font size",
                                class: "px-1.5 py-0.5 rounded-md hover:bg-accent font-medium cursor-pointer transition-colors",
                                onclick: move |_| ws.adjust_font_size(-1),
                                "A-"
                            }
                            span { class: "px-1 text-[10px] font-mono text-muted-foreground tabular-nums", "{font_sz}" }
                            button {
                                r#type: "button",
                                title: "Increase font size",
                                class: "px-1.5 py-0.5 rounded-md hover:bg-accent font-medium cursor-pointer transition-colors",
                                onclick: move |_| ws.adjust_font_size(1),
                                "A+"
                            }
                        }
                    }
                    div { class: "relative flex items-center gap-0.5",
                        button {
                            r#type: "button",
                            title: "Checkbox options",
                            class: "px-1.5 py-1 rounded-md hover:bg-accent cursor-pointer flex items-center gap-0.5 transition-colors",
                            onclick: move |_| {
                                toolbar_tbl_open.set(false);
                                toolbar_schema_open.set(false);
                                toolbar_canvas_open.set(false);
                                toolbar_cb_open.set(!toolbar_cb_open());
                            },
                            SquareCheckIcon { size: 13 }
                            ChevronDownIcon { size: 10, class: "text-muted-foreground".to_string() }
                        }
                        if toolbar_cb_open() {
                            div {
                                class: "absolute left-0 top-full mt-1.5 z-50 w-56 max-h-64 overflow-y-auto rounded-lg border border-border/80 bg-popover text-popover-foreground py-1 text-[11px]",
                                for (label, hint, snippet) in CHECKBOX_OPTIONS {
                                    button {
                                        r#type: "button",
                                        class: "w-full flex items-center justify-between px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                        onclick: move |_| {
                                            toolbar_cb_open.set(false);
                                            on_close.call(());
                                            on_insert.call((*snippet).to_string());
                                        },
                                        span { "{label}" }
                                        span { class: "text-[10px] text-muted-foreground font-mono", "{hint}" }
                                    }
                                }
                            }
                        }
                        button {
                            r#type: "button",
                            title: "Table templates",
                            class: "px-1.5 py-1 rounded-md hover:bg-accent cursor-pointer flex items-center gap-0.5 transition-colors",
                            onclick: move |_| {
                                toolbar_cb_open.set(false);
                                toolbar_schema_open.set(false);
                                toolbar_canvas_open.set(false);
                                toolbar_tbl_open.set(!toolbar_tbl_open());
                            },
                            GridIcon { size: 13 }
                            ChevronDownIcon { size: 10, class: "text-muted-foreground".to_string() }
                        }
                        if toolbar_tbl_open() {
                            div {
                                class: "absolute right-0 top-full mt-1.5 z-50 w-56 max-h-64 overflow-y-auto rounded-lg border border-border/80 bg-popover text-popover-foreground py-1 text-[11px]",
                                for (label, hint, snippet) in TABLE_OPTIONS {
                                    button {
                                        r#type: "button",
                                        class: "w-full flex items-center justify-between px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                        onclick: move |_| {
                                            toolbar_tbl_open.set(false);
                                            on_close.call(());
                                            on_insert.call((*snippet).to_string());
                                        },
                                        span { "{label}" }
                                        span { class: "text-[10px] text-muted-foreground font-mono", "{hint}" }
                                    }
                                }
                            }
                        }
                        button {
                            r#type: "button",
                            title: "Math block",
                            class: "px-1.5 py-1 rounded-md hover:bg-accent cursor-pointer transition-colors",
                            onclick: move |_| {
                                on_close.call(());
                                on_insert.call("\n$$\na^2 + b^2 = c^2\n$$\n".to_string());
                            },
                            SigmaSvg {}
                        }
                        button {
                            r#type: "button",
                            title: "Code block",
                            class: "px-1.5 py-1 rounded-md hover:bg-accent cursor-pointer transition-colors",
                            onclick: move |_| {
                                on_close.call(());
                                on_insert.call("\n```\n\n```\n".to_string());
                            },
                            CodeIcon { size: 13 }
                        }
                        button {
                            r#type: "button",
                            title: "WikiLink",
                            class: "px-1.5 py-1 rounded-md hover:bg-accent cursor-pointer transition-colors",
                            onclick: move |_| {
                                on_close.call(());
                                on_insert.call("[[Note]]".to_string());
                            },
                            LinkIcon { size: 13 }
                        }
                        button {
                            r#type: "button",
                            title: "Callout",
                            class: "px-1.5 py-1 rounded-md hover:bg-accent cursor-pointer transition-colors",
                            onclick: move |_| {
                                on_close.call(());
                                on_insert.call("\n> [!NOTE]\n> ".to_string());
                            },
                            QuoteSvg {}
                        }
                    }
                }
                // Row 2: Inline formatting & Lists
                div { class: "flex items-center justify-between gap-1",
                    div { class: "flex items-center gap-0.5",
                        for (label, title, prefix, suffix) in [
                            ("B", "Bold (Ctrl+B)", "**", "**"),
                            ("I", "Italic (Ctrl+I)", "*", "*"),
                            ("S", "Strikethrough", "~~", "~~"),
                            ("==", "Highlight", "==", "=="),
                            ("`", "Inline code (Ctrl+K)", "`", "`"),
                        ] {
                            button {
                                r#type: "button",
                                title: "{title}",
                                class: "px-1.5 py-0.5 rounded-md hover:bg-accent font-semibold cursor-pointer transition-colors",
                                onclick: move |_| {
                                    on_close.call(());
                                    on_wrap.call((prefix.to_string(), suffix.to_string()));
                                },
                                "{label}"
                            }
                        }
                    }
                    div { class: "flex items-center gap-0.5 pl-1.5 border-l border-border/50",
                        button {
                            r#type: "button",
                            title: "Bullet list",
                            class: "px-1.5 py-1 rounded-md hover:bg-accent cursor-pointer transition-colors",
                            onclick: move |_| {
                                on_close.call(());
                                on_insert.call("\n- ".to_string());
                            },
                            BulletListSvg {}
                        }
                        button {
                            r#type: "button",
                            title: "Numbered list",
                            class: "px-1.5 py-1 rounded-md hover:bg-accent cursor-pointer transition-colors",
                            onclick: move |_| {
                                on_close.call(());
                                on_insert.call("\n1. ".to_string());
                            },
                            NumberedListSvg {}
                        }
                        button {
                            r#type: "button",
                            title: "Task checkbox",
                            class: "px-1.5 py-1 rounded-md hover:bg-accent cursor-pointer transition-colors",
                            onclick: move |_| {
                                on_close.call(());
                                on_insert.call("\n- [ ] ".to_string());
                            },
                            SquareCheckIcon { size: 13 }
                        }
                        button {
                            r#type: "button",
                            title: "Horizontal rule",
                            class: "px-1.5 py-1 rounded-md hover:bg-accent cursor-pointer transition-colors",
                            onclick: move |_| {
                                on_close.call(());
                                on_insert.call("\n---\n".to_string());
                            },
                            MinusRuleSvg {}
                        }
                        if workspace.is_some() {
                            div { class: "w-px h-3.5 bg-border/60 mx-0.5" }
                            div { class: "relative",
                                button {
                                    r#type: "button",
                                    title: "Embed Database Schema",
                                    class: "px-1.5 py-1 rounded-md hover:bg-accent cursor-pointer transition-colors flex items-center",
                                    onclick: move |_| {
                                        toolbar_cb_open.set(false);
                                        toolbar_tbl_open.set(false);
                                        toolbar_canvas_open.set(false);
                                        toolbar_schema_open.set(!toolbar_schema_open());
                                    },
                                    DatabaseSchemaSvg {}
                                }
                                if toolbar_schema_open() {
                                    div {
                                        class: "absolute right-0 top-full mt-1.5 z-50 w-56 max-h-64 overflow-y-auto rounded-lg border border-border/80 bg-popover text-popover-foreground py-1 text-[11px]",
                                        div { class: "px-3 py-1 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground",
                                            "Embed Database Schema"
                                        }
                                        button {
                                            r#type: "button",
                                            class: "w-full flex items-center justify-between gap-2 px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                            onclick: move |_| {
                                                toolbar_schema_open.set(false);
                                                on_close.call(());
                                                on_insert.call("\n![[Schema|360]]\n".to_string());
                                            },
                                            span { class: "font-mono truncate", "{active_db_name}" }
                                            span { class: "text-[9px] px-1 py-0.5 rounded bg-primary/15 text-primary font-medium shrink-0",
                                                "Active"
                                            }
                                        }
                                        if !db_files.is_empty() {
                                            div { class: "my-1 border-t border-border/50" }
                                            for dbf in db_files.iter().cloned() {
                                                {
                                                    let dbf_click = dbf.clone();
                                                    rsx! {
                                                        button {
                                                            r#type: "button",
                                                            class: "w-full flex items-center justify-between gap-2 px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                                            onclick: move |_| {
                                                                toolbar_schema_open.set(false);
                                                                on_close.call(());
                                                                on_insert.call(format!("\n![[{dbf_click}|360]]\n"));
                                                            },
                                                            span { class: "font-mono truncate", "{dbf}" }
                                                            span { class: "text-[9px] px-1 py-0.5 rounded bg-muted text-muted-foreground font-medium shrink-0",
                                                                "DB"
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            div { class: "relative",
                                button {
                                    r#type: "button",
                                    title: "Canvas Integration",
                                    class: "px-1.5 py-1 rounded-md hover:bg-accent cursor-pointer transition-colors flex items-center",
                                    onclick: move |_| {
                                        toolbar_cb_open.set(false);
                                        toolbar_tbl_open.set(false);
                                        toolbar_schema_open.set(false);
                                        toolbar_canvas_open.set(!toolbar_canvas_open());
                                    },
                                    NetworkIcon { size: 13 }
                                }
                                if toolbar_canvas_open() {
                                    div {
                                        class: "absolute right-0 top-full mt-1.5 z-50 w-56 max-h-64 overflow-y-auto rounded-lg border border-border/80 bg-popover text-popover-foreground py-1 text-[11px]",
                                        div { class: "px-3 py-1 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground",
                                            "Canvas Integration"
                                        }
                                        if let (Some(mut ws), Some(rel)) = (workspace, active_note_rel.clone()) {
                                            button {
                                                r#type: "button",
                                                class: "w-full flex items-center justify-between gap-2 px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                                onclick: move |_| {
                                                    toolbar_canvas_open.set(false);
                                                    on_close.call(());
                                                    ws.add_node_to_active_canvas(
                                                        orynthia_core::canvas::CanvasNodeKind::File {
                                                            file: rel.clone(),
                                                        },
                                                        300.0,
                                                        220.0,
                                                    );
                                                },
                                                span { "Send Note to Canvas" }
                                            }
                                        }
                                        if !canvas_files.is_empty() {
                                            div { class: "my-1 border-t border-border/50" }
                                            div { class: "px-3 py-1 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground",
                                                "Embed Canvas in Note"
                                            }
                                            for cf in canvas_files.iter().cloned() {
                                                {
                                                    let cf_click = cf.clone();
                                                    rsx! {
                                                        button {
                                                            r#type: "button",
                                                            class: "w-full flex items-center justify-between gap-2 px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                                            onclick: move |_| {
                                                                toolbar_canvas_open.set(false);
                                                                on_close.call(());
                                                                on_insert.call(format!("\n![[{cf_click}|360]]\n"));
                                                            },
                                                            span { class: "font-mono truncate", "{cf}" }
                                                            span { class: "text-[9px] px-1 py-0.5 rounded bg-muted text-muted-foreground font-medium shrink-0",
                                                                "CANVAS"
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

            // 2. Searchable Word-style Context Menu (actions & navigation only)
            div {
                class: "relative z-10 w-80 max-h-80 flex flex-col overflow-hidden rounded-xl border border-border/80 bg-popover/95 backdrop-blur-md text-popover-foreground text-[12px]",
                // Search box (pinned at top)
                div { class: "shrink-0 px-2.5 py-2 border-b border-border/50",
                    div { class: "relative flex items-center",
                        span { class: "absolute left-2.5 text-muted-foreground/70 pointer-events-none flex items-center",
                            SearchIcon { size: 12 }
                        }
                        input {
                            r#type: "text",
                            value: "{menu_query}",
                            placeholder: "Search the menus",
                            class: "w-full rounded-md border border-border/70 bg-background/70 pl-7 pr-7 py-1 text-[11px] text-foreground placeholder:text-muted-foreground/60 focus:outline-none focus:border-primary/60",
                            onmousedown: move |e| e.stop_propagation(),
                            oninput: move |e| menu_query.set(e.value()),
                        }
                        if !menu_query().is_empty() {
                            button {
                                r#type: "button",
                                title: "Clear search",
                                class: "absolute right-1.5 p-0.5 text-muted-foreground hover:text-foreground cursor-pointer flex items-center",
                                onclick: move |_| menu_query.set(String::new()),
                                CloseIcon { size: 11 }
                            }
                        }
                    }
                }

                // Scrollable command list
                div { class: "flex-1 overflow-y-auto py-1.5",

                // Edit & Clipboard
                if let Some(mut ws) = workspace {
                    if has_edit_group {
                        if show_undo {
                            button {
                                r#type: "button",
                                class: "w-full flex items-center justify-between px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                onclick: move |_| {
                                    on_close.call(());
                                    ws.undo_note();
                                },
                                span { class: "flex items-center gap-2.5",
                                    span { class: "w-4 flex items-center justify-center text-muted-foreground",
                                        UndoIcon { size: 13 }
                                    }
                                    span { "Undo" }
                                }
                                span { class: "text-[10px] text-muted-foreground font-mono", "Ctrl+Z" }
                            }
                        }
                        if show_redo {
                            button {
                                r#type: "button",
                                class: "w-full flex items-center justify-between px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                onclick: move |_| {
                                    on_close.call(());
                                    ws.redo_note();
                                },
                                span { class: "flex items-center gap-2.5",
                                    span { class: "w-4 flex items-center justify-center text-muted-foreground",
                                        RedoIcon { size: 13 }
                                    }
                                    span { "Redo" }
                                }
                                span { class: "text-[10px] text-muted-foreground font-mono", "Ctrl+Y" }
                            }
                        }
                        if show_cut {
                            button {
                                r#type: "button",
                                class: "w-full flex items-center justify-between px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                onclick: move |_| {
                                    on_close.call(());
                                    ws.perform_edit_action("cut");
                                },
                                span { class: "flex items-center gap-2.5",
                                    span { class: "w-4 flex items-center justify-center text-muted-foreground",
                                        ScissorsSvg {}
                                    }
                                    span { "Cut" }
                                }
                                span { class: "text-[10px] text-muted-foreground font-mono", "Ctrl+X" }
                            }
                        }
                        if show_copy {
                            button {
                                r#type: "button",
                                class: "w-full flex items-center justify-between px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                onclick: move |_| {
                                    on_close.call(());
                                    ws.perform_edit_action("copy");
                                },
                                span { class: "flex items-center gap-2.5",
                                    span { class: "w-4 flex items-center justify-center text-muted-foreground",
                                        CopyIcon { size: 13 }
                                    }
                                    span { "Copy" }
                                }
                                span { class: "text-[10px] text-muted-foreground font-mono", "Ctrl+C" }
                            }
                        }
                        if show_paste {
                            button {
                                r#type: "button",
                                class: "w-full flex items-center justify-between px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                onclick: move |_| {
                                    on_close.call(());
                                    ws.perform_edit_action("paste");
                                },
                                span { class: "flex items-center gap-2.5",
                                    span { class: "w-4 flex items-center justify-center text-muted-foreground",
                                        ClipboardSvg {}
                                    }
                                    span { "Paste" }
                                }
                                span { class: "text-[10px] text-muted-foreground font-mono", "Ctrl+V" }
                            }
                        }
                        if show_select_all {
                            button {
                                r#type: "button",
                                class: "w-full flex items-center justify-between px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                onclick: move |_| {
                                    on_close.call(());
                                    ws.perform_edit_action("select_all");
                                },
                                span { class: "flex items-center gap-2.5",
                                    span { class: "w-4 flex items-center justify-center text-muted-foreground",
                                        SelectAllSvg {}
                                    }
                                    span { "Select All" }
                                }
                                span { class: "text-[10px] text-muted-foreground font-mono", "Ctrl+A" }
                            }
                        }
                    }

                    // Document & View
                    if has_doc_group {
                        if has_edit_group {
                            div { class: "my-1.5 border-t border-border/50" }
                        }
                        if show_find {
                            button {
                                r#type: "button",
                                class: "w-full flex items-center justify-between px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                onclick: move |_| {
                                    on_close.call(());
                                    ws.open_find_in_note(true);
                                },
                                span { class: "flex items-center gap-2.5",
                                    span { class: "w-4 flex items-center justify-center text-muted-foreground",
                                        SearchIcon { size: 13 }
                                    }
                                    span { "Find & Replace..." }
                                }
                                span { class: "text-[10px] text-muted-foreground font-mono", "Ctrl+H" }
                            }
                        }
                        if show_goto {
                            button {
                                r#type: "button",
                                class: "w-full flex items-center justify-between px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                onclick: move |_| {
                                    on_close.call(());
                                    ws.go_to_line_open.set(true);
                                },
                                span { class: "flex items-center gap-2.5",
                                    span { class: "w-4 flex items-center justify-center text-muted-foreground",
                                        ArrowRightIcon { size: 13 }
                                    }
                                    span { "Go to Line..." }
                                }
                                span { class: "text-[10px] text-muted-foreground font-mono", "Ctrl+G" }
                            }
                        }
                        if show_graph {
                            button {
                                r#type: "button",
                                class: "w-full flex items-center justify-between px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                onclick: move |_| {
                                    on_close.call(());
                                    ws.active_page.set(ActivePage::Graph);
                                },
                                span { class: "flex items-center gap-2.5",
                                    span { class: "w-4 flex items-center justify-center text-muted-foreground",
                                        NetworkIcon { size: 13 }
                                    }
                                    span { "Knowledge Graph" }
                                }
                                span { class: "text-[10px] text-muted-foreground font-mono", "Ctrl+G" }
                            }
                        }
                        if show_embed_schema {
                            button {
                                r#type: "button",
                                class: "w-full flex items-center justify-between px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                onclick: move |_| {
                                    on_close.call(());
                                    on_insert.call("\n![[Schema|360]]\n".to_string());
                                },
                                span { class: "flex items-center gap-2.5 min-w-0",
                                    span { class: "w-4 flex items-center justify-center text-muted-foreground shrink-0",
                                        LinkIcon { size: 13 }
                                    }
                                    span { class: "truncate", "Embed Schema ({active_db_name})" }
                                }
                                span { class: "text-[10px] text-muted-foreground font-mono shrink-0", "Schema" }
                            }
                            for dbf in db_files.iter().cloned() {
                                {
                                    let dbf_click = dbf.clone();
                                    rsx! {
                                        button {
                                            r#type: "button",
                                            class: "w-full flex items-center justify-between px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                            onclick: move |_| {
                                                on_close.call(());
                                                on_insert.call(format!("\n![[{dbf_click}|360]]\n"));
                                            },
                                            span { class: "flex items-center gap-2.5 min-w-0",
                                                span { class: "w-4 flex items-center justify-center text-muted-foreground shrink-0",
                                                    LinkIcon { size: 13 }
                                                }
                                                span { class: "truncate", "Embed {dbf}" }
                                            }
                                            span { class: "text-[10px] text-muted-foreground font-mono shrink-0", "DB" }
                                        }
                                    }
                                }
                            }
                        }
                        if show_send_canvas {
                            if let Some(rel) = active_note_rel.clone() {
                                button {
                                    r#type: "button",
                                    class: "w-full flex items-center justify-between px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                    onclick: move |_| {
                                        on_close.call(());
                                        ws.add_node_to_active_canvas(
                                            orynthia_core::canvas::CanvasNodeKind::File {
                                                file: rel.clone(),
                                            },
                                            300.0,
                                            220.0,
                                        );
                                    },
                                    span { class: "flex items-center gap-2.5",
                                        span { class: "w-4 flex items-center justify-center text-muted-foreground",
                                            NetworkIcon { size: 13 }
                                        }
                                        span { "Send Note to Canvas" }
                                    }
                                }
                            }
                            for cf in canvas_files.iter().cloned() {
                                {
                                    let cf_click = cf.clone();
                                    rsx! {
                                        button {
                                            r#type: "button",
                                            class: "w-full flex items-center justify-between px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                            onclick: move |_| {
                                                on_close.call(());
                                                on_insert.call(format!("\n![[{cf_click}|360]]\n"));
                                            },
                                            span { class: "flex items-center gap-2.5 min-w-0",
                                                span { class: "w-4 flex items-center justify-center text-muted-foreground shrink-0",
                                                    NetworkIcon { size: 13 }
                                                }
                                                span { class: "truncate", "Embed {cf}" }
                                            }
                                            span { class: "text-[10px] text-muted-foreground font-mono shrink-0", "Canvas" }
                                        }
                                    }
                                }
                            }
                        }
                        if show_mode {
                            button {
                                r#type: "button",
                                class: "w-full flex items-center justify-between px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                onclick: move |_| {
                                    on_close.call(());
                                    let next = if current_mode == EditorMode::Source {
                                        EditorMode::Hybrid
                                    } else {
                                        EditorMode::Source
                                    };
                                    ws.editor_mode.set(next);
                                },
                                span { class: "flex items-center gap-2.5",
                                    span { class: "w-4 flex items-center justify-center text-muted-foreground",
                                        ColumnsIcon { size: 13 }
                                    }
                                    span { "{mode_label}" }
                                }
                                span { class: "text-[10px] text-muted-foreground font-mono", "Ctrl+E" }
                            }
                        }
                        if show_wrap {
                            button {
                                r#type: "button",
                                class: "w-full flex items-center justify-between px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                onclick: move |_| {
                                    on_close.call(());
                                    ws.word_wrap.set(!wrap_on);
                                },
                                span { class: "flex items-center gap-2.5",
                                    span { class: "w-4 flex items-center justify-center text-muted-foreground",
                                        WrapTextSvg {}
                                    }
                                    span { "Word Wrap" }
                                }
                                span { class: "text-[10px] text-muted-foreground font-mono",
                                    if wrap_on { "On" } else { "Off" }
                                }
                            }
                        }
                        if show_save {
                            button {
                                r#type: "button",
                                class: "w-full flex items-center justify-between px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                onclick: move |_| {
                                    on_close.call(());
                                    ws.save_active_note();
                                },
                                span { class: "flex items-center gap-2.5",
                                    span { class: "w-4 flex items-center justify-center text-muted-foreground",
                                        SaveIcon { size: 13 }
                                    }
                                    span { "Save Document" }
                                }
                                span { class: "text-[10px] text-muted-foreground font-mono", "Ctrl+S" }
                            }
                        }
                    }

                    if !has_edit_group && !has_doc_group {
                        div { class: "px-3 py-3 text-center text-[11px] text-muted-foreground",
                            "No matching commands"
                        }
                    }
                }
                }
            }
        }
    }
}
