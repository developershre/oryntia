use dioxus::prelude::*;
use mindvault_core::db_builder::{
    DbColumn, DbEngine, DbSchemaDocument, DbTable, FieldType, SchemaDiagnostic, ERD_PALETTE,
};
use mindvault_core::DocumentKind;
use ui::components::ui::button::{Button, ButtonSize, ButtonVariant};
use ui::icons::{CloseIcon, CodeIcon, NetworkIcon, PlusIcon, TrashIcon};

use crate::state::WebState;

const TABLE_CARD_W: f64 = 248.0;
const TABLE_HEADER_H: f64 = 32.0;
const TABLE_ROW_H: f64 = 26.0;

struct RelCurve {
    d: String,
    sx: f64,
    sy: f64,
    src_dir: f64,
    ex: f64,
    ey: f64,
    dst_dir: f64,
    color: String,
    highlighted: bool,
}

fn table_card_h(tbl: &DbTable) -> f64 {
    TABLE_HEADER_H + (tbl.columns.len().max(1) as f64) * TABLE_ROW_H + 8.0
}

fn compute_rel_curves(schema: &DbSchemaDocument, selected_idx: Option<usize>) -> Vec<RelCurve> {
    let mut out = Vec::new();
    for (src_i, src) in schema.tables.iter().enumerate() {
        for (col_i, col) in src.columns.iter().enumerate() {
            let Some(ref rt) = col.ref_table else {
                continue;
            };
            let Some((dst_i, dst)) = schema
                .tables
                .iter()
                .enumerate()
                .find(|(_, t)| t.name.eq_ignore_ascii_case(rt))
            else {
                continue;
            };
            if src_i == dst_i {
                continue;
            }
            let sy = src.y + TABLE_HEADER_H + (col_i as f64 + 0.5) * TABLE_ROW_H;
            let dst_col_i = col
                .ref_column
                .as_deref()
                .and_then(|rc| {
                    dst.columns
                        .iter()
                        .position(|c| c.name.eq_ignore_ascii_case(rc))
                })
                .unwrap_or(0);
            let ey = dst.y + TABLE_HEADER_H + (dst_col_i as f64 + 0.5) * TABLE_ROW_H;

            let src_cx = src.x + TABLE_CARD_W * 0.5;
            let dst_cx = dst.x + TABLE_CARD_W * 0.5;
            let (sx, src_dir, ex, dst_dir) = if src_cx >= dst_cx {
                (src.x, -1.0, dst.x + TABLE_CARD_W, 1.0)
            } else {
                (src.x + TABLE_CARD_W, 1.0, dst.x, -1.0)
            };
            let bend = ((ex - sx).abs() * 0.5).max(36.0);
            let d = format!(
                "M {sx:.1} {sy:.1} C {c1x:.1} {sy:.1}, {c2x:.1} {ey:.1}, {ex:.1} {ey:.1}",
                c1x = sx + src_dir * bend,
                c2x = ex + dst_dir * bend
            );
            let highlighted = selected_idx == Some(src_i) || selected_idx == Some(dst_i);
            out.push(RelCurve {
                d,
                sx,
                sy,
                src_dir,
                ex,
                ey,
                dst_dir,
                color: dst.color.clone(),
                highlighted,
            });
        }
    }
    out
}

/// Interactive bidirectional Database Builder (SQL / PostgreSQL / MongoDB) for Orynthia Web.
#[component]
pub fn DbBuilderView() -> Element {
    let mut state = use_context::<WebState>();
    let active_note = state.active_note();
    let is_db_file = active_note
        .as_ref()
        .is_some_and(|n| n.kind == DocumentKind::Database);
    let active_path = active_note.as_ref().map(|n| n.path.clone());

    let mut schema = (state.db_schema)();
    let mut code_text = use_signal(|| schema.generate_code());
    let mut diagnostics = use_signal(Vec::<SchemaDiagnostic>::new);
    let mut selected_table_idx = use_signal(|| Option::<usize>::None);
    let mut show_code_panel = use_signal(|| false);
    let mut show_templates = use_signal(|| false);
    let mut pan_x = use_signal(|| 24.0_f64);
    let mut pan_y = use_signal(|| 24.0_f64);
    let mut zoom = use_signal(|| 1.0_f64);
    let mut panning = use_signal(|| false);
    let mut pan_start = use_signal(|| (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64));
    let mut dragging_table = use_signal(|| Option::<(usize, f64, f64, f64, f64)>::None);
    let mut loaded_path = use_signal(|| Option::<String>::None);

    if is_db_file && loaded_path() != active_path {
        loaded_path.set(active_path.clone());
        if let Some(ref note) = active_note {
            if let Ok(parsed) = serde_json::from_str::<DbSchemaDocument>(&note.content) {
                code_text.set(parsed.generate_code());
                state.db_schema.set(parsed);
                schema = (state.db_schema)();
            }
        }
    } else if !is_db_file && loaded_path().is_some() {
        loaded_path.set(None);
    }

    let persist_if_file = move |next_schema: &DbSchemaDocument| {
        if is_db_file {
            if let Ok(json) = serde_json::to_string_pretty(next_schema) {
                let mut st = state;
                st.update_active_content(json);
            }
        }
    };

    let cur_px = pan_x();
    let cur_py = pan_y();
    let cur_zoom = zoom();
    let cur_sel = selected_table_idx();
    let has_selection = cur_sel.is_some();
    let rel_lines = compute_rel_curves(&schema, cur_sel);
    let table_names: Vec<String> = schema.tables.iter().map(|t| t.name.clone()).collect();
    let table_count = schema.tables.len();
    let rel_count = rel_lines.len();
    let item_noun = if schema.engine == DbEngine::MongoDb {
        "Collection"
    } else {
        "Table"
    };

    rsx! {
        div { class: "flex-1 flex flex-col min-h-0 overflow-hidden bg-background",
            // Top Toolbar
            div { class: "h-11 shrink-0 px-3 border-b border-border flex items-center justify-between gap-2 bg-muted/25 select-none",
                div { class: "flex items-center gap-2 min-w-0",
                    CodeIcon { size: 16, class: "text-primary shrink-0" }
                    input {
                        r#type: "text",
                        value: "{schema.name}",
                        class: "h-7 w-40 rounded border border-border/70 bg-background px-2 font-mono text-xs font-semibold text-foreground focus:outline-none focus:border-primary",
                        oninput: move |e| {
                            let mut s = (state.db_schema)();
                            s.name = e.value();
                            let next_code = s.generate_code();
                            persist_if_file(&s);
                            state.db_schema.set(s);
                            code_text.set(next_code);
                        },
                    }
                    // Engine Selector
                    div { class: "inline-flex items-center rounded-lg border border-border bg-background p-0.5",
                        for eng in DbEngine::ALL {
                            button {
                                r#type: "button",
                                class: if schema.engine == eng {
                                    "h-6 px-2.5 rounded-md text-xs font-medium bg-primary text-primary-foreground cursor-pointer"
                                } else {
                                    "h-6 px-2.5 rounded-md text-xs text-muted-foreground hover:text-foreground cursor-pointer"
                                },
                                onclick: move |_| {
                                    let mut s = (state.db_schema)();
                                    s.engine = eng;
                                    let next_code = s.generate_code();
                                    persist_if_file(&s);
                                    state.db_schema.set(s);
                                    code_text.set(next_code);
                                    diagnostics.set(Vec::new());
                                },
                                "{eng.label()}"
                            }
                        }
                    }

                    // Templates Dropdown
                    div { class: "relative",
                        Button {
                            variant: ButtonVariant::Outline,
                            size: ButtonSize::Sm,
                            class: "h-7 text-xs",
                            onclick: move |_| show_templates.set(!show_templates()),
                            "Templates..."
                        }
                        if show_templates() {
                            div {
                                class: "fixed inset-0 z-30",
                                onclick: move |_| show_templates.set(false),
                            }
                            div {
                                class: "absolute left-0 top-8 z-40 w-48 rounded-lg border border-border bg-popover p-1 shadow-xl text-xs",
                                for (tid, tname) in [
                                    ("blog", "Blog Platform"),
                                    ("ecommerce", "E-Commerce Core"),
                                    ("auth", "Auth & RBAC"),
                                    ("blank", "Blank Schema"),
                                ] {
                                    button {
                                        r#type: "button",
                                        class: "w-full text-left px-2.5 py-1.5 rounded hover:bg-accent cursor-pointer",
                                        onclick: move |_| {
                                            let eng = (state.db_schema)().engine;
                                            let mut s = match tid {
                                                "ecommerce" => DbSchemaDocument::starter_ecommerce(eng),
                                                "auth" => DbSchemaDocument::starter_auth(eng),
                                                "blank" => DbSchemaDocument {
                                                    name: "schema".to_string(),
                                                    engine: eng,
                                                    tables: Vec::new(),
                                                },
                                                _ => DbSchemaDocument::starter_blog(),
                                            };
                                            s.engine = eng;
                                            let next_code = s.generate_code();
                                            persist_if_file(&s);
                                            state.db_schema.set(s);
                                            code_text.set(next_code);
                                            selected_table_idx.set(None);
                                            show_templates.set(false);
                                        },
                                        "{tname}"
                                    }
                                }
                            }
                        }
                    }
                }

                div { class: "flex items-center gap-1.5 shrink-0",
                    Button {
                        variant: if show_code_panel() { ButtonVariant::Secondary } else { ButtonVariant::Outline },
                        size: ButtonSize::Sm,
                        class: "h-7 text-xs gap-1",
                        onclick: move |_| show_code_panel.set(!show_code_panel()),
                        CodeIcon { size: 12 }
                        if show_code_panel() { "Hide Code" } else { "Show Code" }
                    }
                    Button {
                        variant: ButtonVariant::Outline,
                        size: ButtonSize::Sm,
                        class: "h-7 text-xs",
                        onclick: move |_| {
                            let mut s = (state.db_schema)();
                            s.auto_layout();
                            let next_code = s.generate_code();
                            persist_if_file(&s);
                            state.db_schema.set(s);
                            code_text.set(next_code);
                        },
                        "Auto Layout"
                    }
                    Button {
                        variant: ButtonVariant::Outline,
                        size: ButtonSize::Sm,
                        class: "h-7 text-xs gap-1",
                        title: "Add this schema to Canvas",
                        onclick: move |_| {
                            let s = (state.db_schema)();
                            let eng = match s.engine {
                                DbEngine::Sql => "sql",
                                DbEngine::Postgres => "postgres",
                                DbEngine::MongoDb => "mongodb",
                            }.to_string();
                            state.add_node_to_active_canvas(
                                mindvault_core::CanvasNodeKind::Schema {
                                    title: s.name.clone(),
                                    engine: eng,
                                    code: s.generate_code(),
                                },
                                540.0,
                                320.0,
                            );
                        },
                        NetworkIcon { size: 12 }
                        "To Canvas"
                    }
                    if !is_db_file {
                        Button {
                            variant: ButtonVariant::Primary,
                            size: ButtonSize::Sm,
                            class: "h-7 text-xs",
                            onclick: move |_| {
                                state.create_untitled_db_schema();
                            },
                            "Save to Vault"
                        }
                    }
                }
            }

            // Main Split: Collapsible Code Editor + Visual ERD Canvas
            div { class: "flex-1 flex min-h-0 overflow-hidden",
                if show_code_panel() {
                    div { class: "w-[38%] min-w-72 max-w-[520px] shrink-0 border-r border-border flex flex-col min-h-0 bg-muted/10",
                        div { class: "h-8 shrink-0 px-3 border-b border-border/70 flex items-center justify-between text-[11px] text-muted-foreground",
                            span { class: "font-mono", "{schema.engine.dialect_hint()}" }
                            span { "{diagnostics().len()} issues" }
                        }
                        textarea {
                            value: "{code_text}",
                            spellcheck: false,
                            placeholder: "Write CREATE TABLE ..., Mongoose Schema, or edit diagram cards...",
                            class: "flex-1 w-full resize-none bg-background text-foreground p-3 font-mono text-xs leading-relaxed outline-none",
                            oninput: move |e| {
                                let raw = e.value();
                                code_text.set(raw.clone());
                                let cur = (state.db_schema)();
                                let res = cur.parse_from_code(&raw);
                                diagnostics.set(res.diagnostics);
                                persist_if_file(&res.document);
                                state.db_schema.set(res.document);
                            },
                        }
                        if !diagnostics().is_empty() {
                            div { class: "max-h-24 overflow-y-auto border-t border-border bg-destructive/10 px-3 py-1.5 text-[11px] text-destructive space-y-0.5",
                                for d in diagnostics() {
                                    div { "Line {d.line}: {d.message}" }
                                }
                            }
                        }
                    }
                }

                // Interactive ERD Canvas
                div {
                    class: "flex-1 relative min-w-0 min-h-0 overflow-hidden bg-background select-none",
                    style: "background-image: radial-gradient(circle, rgba(128,128,128,0.18) 1px, transparent 1px); background-size: 20px 20px;",
                    onmousedown: move |e| {
                        selected_table_idx.set(None);
                        let c = e.client_coordinates();
                        panning.set(true);
                        pan_start.set((c.x, c.y, cur_px, cur_py));
                    },
                    onmousemove: move |e| {
                        let c = e.client_coordinates();
                        if let Some((t_idx, mx0, my0, tx0, ty0)) = dragging_table() {
                            let dx = (c.x - mx0) / cur_zoom;
                            let dy = (c.y - my0) / cur_zoom;
                            let mut s = (state.db_schema)();
                            if let Some(t) = s.tables.get_mut(t_idx) {
                                t.x = (tx0 + dx).round();
                                t.y = (ty0 + dy).round();
                            }
                            persist_if_file(&s);
                            state.db_schema.set(s);
                        } else if panning() {
                            let (mx0, my0, px0, py0) = pan_start();
                            pan_x.set(px0 + (c.x - mx0));
                            pan_y.set(py0 + (c.y - my0));
                        }
                    },
                    onmouseup: move |_| {
                        dragging_table.set(None);
                        panning.set(false);
                    },
                    onwheel: move |e| {
                        let delta = e.delta().strip_units().y;
                        let factor = if delta < 0.0 { 1.08 } else { 0.92 };
                        zoom.set((cur_zoom * factor).clamp(0.35, 2.0));
                    },

                    // Top-Left + New Table/Model Button
                    div {
                        class: "absolute top-3 left-3 z-10 flex items-center gap-2",
                        onmousedown: move |e| e.stop_propagation(),
                        button {
                            r#type: "button",
                            class: "inline-flex items-center gap-1.5 rounded-lg border border-border bg-card/95 backdrop-blur px-3 py-1.5 text-xs font-medium text-foreground shadow-sm hover:bg-accent cursor-pointer",
                            onclick: move |_| {
                                let mut s = (state.db_schema)();
                                let n = s.tables.len() + 1;
                                let name = if s.engine == DbEngine::MongoDb {
                                    format!("model_{n}")
                                } else {
                                    format!("table_{n}")
                                };
                                let id_col = if s.engine == DbEngine::MongoDb {
                                    DbColumn {
                                        primary_key: true,
                                        nullable: false,
                                        ..DbColumn::new("_id", FieldType::ObjectId)
                                    }
                                } else {
                                    DbColumn {
                                        primary_key: true,
                                        nullable: false,
                                        ..DbColumn::new("id", FieldType::Id)
                                    }
                                };
                                s.tables.push(DbTable {
                                    id: format!("tbl_{n}"),
                                    name,
                                    x: 80.0 + ((n % 3) as f64) * 300.0,
                                    y: 70.0 + ((n / 3) as f64) * 230.0,
                                    color: ERD_PALETTE[n % ERD_PALETTE.len()].to_string(),
                                    columns: vec![
                                        id_col,
                                        DbColumn {
                                            nullable: false,
                                            ..DbColumn::new("name", FieldType::Text)
                                        },
                                    ],
                                });
                                let new_idx = s.tables.len() - 1;
                                let next_code = s.generate_code();
                                persist_if_file(&s);
                                state.db_schema.set(s);
                                code_text.set(next_code);
                                selected_table_idx.set(Some(new_idx));
                            },
                            PlusIcon { size: 12 }
                            "New {item_noun}"
                        }
                    }

                    // Top-Right Stats HUD
                    div {
                        class: "absolute top-3 right-3 z-10 flex items-center gap-2 rounded-lg border border-border bg-card/90 backdrop-blur px-3 py-1.5 text-[11px] shadow-sm",
                        onmousedown: move |e| e.stop_propagation(),
                        span { class: "font-semibold text-foreground", "{schema.engine.label()}" }
                        span { class: "text-border", "•" }
                        span { class: "font-mono text-muted-foreground", "{table_count} {item_noun}s" }
                        span { class: "text-border", "•" }
                        span { class: "font-mono text-muted-foreground", "{rel_count} FKs" }
                    }

                    // Transformed World Layer
                    div {
                        class: "absolute inset-0 origin-top-left pointer-events-none",
                        style: "transform: translate({cur_px}px, {cur_py}px) scale({cur_zoom});",

                        // SVG Relationship Lines
                        svg {
                            class: "overflow-visible pointer-events-none absolute top-0 left-0",
                            width: "1",
                            height: "1",
                            for rel in rel_lines {
                                {
                                    let sw = if rel.highlighted { "2.5" } else { "1.75" };
                                    let op = if !has_selection || rel.highlighted { "0.88" } else { "0.25" };
                                    let cx = rel.sx + rel.src_dir * 9.0;
                                    let tx = rel.ex + rel.dst_dir * 7.0;
                                    rsx! {
                                        g { opacity: "{op}",
                                            path { d: "{rel.d}", fill: "none", stroke: "{rel.color}", stroke_width: "{sw}" }
                                            line { x1: "{rel.sx}", y1: "{rel.sy}", x2: "{cx}", y2: "{rel.sy - 5.0}", stroke: "{rel.color}", stroke_width: "{sw}" }
                                            line { x1: "{rel.sx}", y1: "{rel.sy}", x2: "{cx}", y2: "{rel.sy + 5.0}", stroke: "{rel.color}", stroke_width: "{sw}" }
                                            line { x1: "{tx}", y1: "{rel.ey - 5.0}", x2: "{tx}", y2: "{rel.ey + 5.0}", stroke: "{rel.color}", stroke_width: "{sw}" }
                                            circle { cx: "{rel.ex}", cy: "{rel.ey}", r: "3.5", fill: "{rel.color}" }
                                        }
                                    }
                                }
                            }
                        }

                        // Table Cards
                        for (t_idx, tbl) in schema.tables.iter().enumerate() {
                            {
                                let is_sel = cur_sel == Some(t_idx);
                                let tx = tbl.x;
                                let ty = tbl.y;
                                let hdr_col = tbl.color.clone();
                                let other_tables: Vec<String> = table_names
                                    .iter()
                                    .filter(|n| *n != &tbl.name)
                                    .cloned()
                                    .collect();
                                let _h = table_card_h(tbl);
                                rsx! {
                                    div {
                                        key: "web-erd-{t_idx}",
                                        style: "left: {tx}px; top: {ty}px; width: {TABLE_CARD_W}px;",
                                        class: if is_sel {
                                            "pointer-events-auto absolute rounded-lg border-2 border-primary bg-card shadow-2xl overflow-hidden"
                                        } else {
                                            "pointer-events-auto absolute rounded-lg border border-border bg-card shadow-lg overflow-hidden"
                                        },
                                        onmousedown: move |e| {
                                            e.stop_propagation();
                                            selected_table_idx.set(Some(t_idx));
                                            let c = e.client_coordinates();
                                            dragging_table.set(Some((t_idx, c.x, c.y, tx, ty)));
                                        },
                                        div {
                                            style: "height: {TABLE_HEADER_H}px; border-top: 3.5px solid {hdr_col};",
                                            class: "px-2.5 bg-muted/60 border-b border-border flex items-center justify-between gap-1.5 cursor-move",
                                            if is_sel {
                                                input {
                                                    r#type: "text",
                                                    value: "{tbl.name}",
                                                    class: "h-6 flex-1 min-w-0 rounded border border-border/80 bg-background px-1.5 font-mono text-xs font-semibold text-foreground focus:outline-none focus:border-primary",
                                                    onmousedown: move |e| e.stop_propagation(),
                                                    oninput: move |e| {
                                                        let mut s = (state.db_schema)();
                                                        if let Some(t) = s.tables.get_mut(t_idx) {
                                                            t.name = e.value();
                                                        }
                                                        let next_code = s.generate_code();
                                                        persist_if_file(&s);
                                                        state.db_schema.set(s);
                                                        code_text.set(next_code);
                                                    },
                                                }
                                                div {
                                                    class: "flex items-center gap-1 shrink-0",
                                                    onmousedown: move |e| e.stop_propagation(),
                                                    button {
                                                        r#type: "button",
                                                        title: "Add column",
                                                        class: "h-5 w-5 rounded inline-flex items-center justify-center hover:bg-accent text-foreground cursor-pointer",
                                                        onclick: move |_| {
                                                            let mut s = (state.db_schema)();
                                                            if let Some(t) = s.tables.get_mut(t_idx) {
                                                                let cn = t.columns.len() + 1;
                                                                t.columns.push(DbColumn::new(format!("field_{cn}"), FieldType::Text));
                                                            }
                                                            let next_code = s.generate_code();
                                                            persist_if_file(&s);
                                                            state.db_schema.set(s);
                                                            code_text.set(next_code);
                                                        },
                                                        PlusIcon { size: 11 }
                                                    }
                                                    button {
                                                        r#type: "button",
                                                        title: "Delete table",
                                                        class: "h-5 w-5 rounded inline-flex items-center justify-center text-muted-foreground hover:text-destructive cursor-pointer",
                                                        onclick: move |_| {
                                                            let mut s = (state.db_schema)();
                                                            if t_idx < s.tables.len() {
                                                                s.tables.remove(t_idx);
                                                            }
                                                            let next_code = s.generate_code();
                                                            persist_if_file(&s);
                                                            state.db_schema.set(s);
                                                            code_text.set(next_code);
                                                            selected_table_idx.set(None);
                                                        },
                                                        TrashIcon { size: 11 }
                                                    }
                                                }
                                            } else {
                                                div { class: "flex items-center gap-2 min-w-0",
                                                    span { class: "h-2 w-2 rounded-full shrink-0", style: "background-color: {hdr_col};" }
                                                    span { class: "font-mono text-xs font-semibold text-foreground truncate", "{tbl.name}" }
                                                }
                                                span { class: "text-[10px] font-mono text-muted-foreground", "{tbl.columns.len()}" }
                                            }
                                        }

                                        div { class: "divide-y divide-border/40 py-0.5",
                                            for (c_idx, col) in tbl.columns.iter().enumerate() {
                                                {
                                                    let cur_type = col.field_type;
                                                    let disp_type = col.display_type(schema.engine).to_string();
                                                    let ref_lbl = col.ref_table.clone().unwrap_or_default();
                                                    rsx! {
                                                        div {
                                                            key: "web-col-{t_idx}-{c_idx}",
                                                            style: "height: {TABLE_ROW_H}px;",
                                                            class: "px-2 flex items-center justify-between gap-1 text-[11px]",
                                                            onmousedown: move |e| if is_sel { e.stop_propagation(); },
                                                            if is_sel {
                                                                button {
                                                                    r#type: "button",
                                                                    title: "Toggle Primary Key",
                                                                    class: if col.primary_key {
                                                                        "px-1 rounded bg-amber-500/20 text-amber-400 font-mono text-[9px] font-bold cursor-pointer shrink-0"
                                                                    } else {
                                                                        "px-1 rounded bg-muted text-muted-foreground font-mono text-[9px] cursor-pointer shrink-0"
                                                                    },
                                                                    onclick: move |_| {
                                                                        let mut s = (state.db_schema)();
                                                                        if let Some(c) = s.tables.get_mut(t_idx).and_then(|t| t.columns.get_mut(c_idx)) {
                                                                            c.primary_key = !c.primary_key;
                                                                            if c.primary_key { c.nullable = false; }
                                                                        }
                                                                        let next_code = s.generate_code();
                                                                        persist_if_file(&s);
                                                                        state.db_schema.set(s);
                                                                        code_text.set(next_code);
                                                                    },
                                                                    "PK"
                                                                }
                                                                input {
                                                                    r#type: "text",
                                                                    value: "{col.name}",
                                                                    class: "h-5 flex-1 min-w-0 rounded border border-border/50 bg-background px-1 font-mono text-[11px] outline-none",
                                                                    oninput: move |e| {
                                                                        let mut s = (state.db_schema)();
                                                                        if let Some(c) = s.tables.get_mut(t_idx).and_then(|t| t.columns.get_mut(c_idx)) {
                                                                            c.name = e.value();
                                                                        }
                                                                        let next_code = s.generate_code();
                                                                        persist_if_file(&s);
                                                                        state.db_schema.set(s);
                                                                        code_text.set(next_code);
                                                                    },
                                                                }
                                                                select {
                                                                    class: "h-5 w-16 rounded border border-border/50 bg-background text-[10px] font-mono outline-none",
                                                                    onchange: move |e| {
                                                                        let ft = FieldType::ALL.iter().copied().find(|f| format!("{f:?}") == e.value()).unwrap_or(FieldType::Text);
                                                                        let mut s = (state.db_schema)();
                                                                        if let Some(c) = s.tables.get_mut(t_idx).and_then(|t| t.columns.get_mut(c_idx)) {
                                                                            c.field_type = ft;
                                                                            c.raw_type = None;
                                                                        }
                                                                        let next_code = s.generate_code();
                                                                        persist_if_file(&s);
                                                                        state.db_schema.set(s);
                                                                        code_text.set(next_code);
                                                                    },
                                                                    for ft in FieldType::ALL {
                                                                        option {
                                                                            value: "{ft:?}",
                                                                            selected: ft == cur_type,
                                                                            "{ft.label()}"
                                                                        }
                                                                    }
                                                                }
                                                                if !other_tables.is_empty() && !col.primary_key {
                                                                    select {
                                                                        class: "h-5 w-14 rounded border border-border/50 bg-background text-[10px] font-mono outline-none",
                                                                        title: "Foreign Key target",
                                                                        onchange: move |e| {
                                                                            let val = e.value();
                                                                            let mut s = (state.db_schema)();
                                                                            if let Some(c) = s.tables.get_mut(t_idx).and_then(|t| t.columns.get_mut(c_idx)) {
                                                                                if val.is_empty() {
                                                                                    c.ref_table = None;
                                                                                    c.ref_column = None;
                                                                                } else {
                                                                                    c.ref_table = Some(val);
                                                                                    c.ref_column = Some("id".to_string());
                                                                                }
                                                                            }
                                                                            let next_code = s.generate_code();
                                                                            persist_if_file(&s);
                                                                            state.db_schema.set(s);
                                                                            code_text.set(next_code);
                                                                        },
                                                                        option { value: "", selected: ref_lbl.is_empty(), "—" }
                                                                        for ot in &other_tables {
                                                                            option { value: "{ot}", selected: ot == &ref_lbl, "→{ot}" }
                                                                        }
                                                                    }
                                                                }
                                                                button {
                                                                    r#type: "button",
                                                                    class: "h-4 w-4 rounded inline-flex items-center justify-center text-muted-foreground hover:text-destructive cursor-pointer shrink-0",
                                                                    onclick: move |_| {
                                                                        let mut s = (state.db_schema)();
                                                                        if let Some(t) = s.tables.get_mut(t_idx) {
                                                                            if c_idx < t.columns.len() {
                                                                                t.columns.remove(c_idx);
                                                                            }
                                                                        }
                                                                        let next_code = s.generate_code();
                                                                        persist_if_file(&s);
                                                                        state.db_schema.set(s);
                                                                        code_text.set(next_code);
                                                                    },
                                                                    CloseIcon { size: 10 }
                                                                }
                                                            } else {
                                                                div { class: "flex items-center gap-1.5 min-w-0",
                                                                    if col.primary_key {
                                                                        span { class: "px-1 rounded bg-amber-500/20 text-amber-400 font-mono text-[9px] font-bold shrink-0", "PK" }
                                                                    } else if col.ref_table.is_some() {
                                                                        span { class: "px-1 rounded bg-sky-500/20 text-sky-400 font-mono text-[9px] font-bold shrink-0", "FK" }
                                                                    } else {
                                                                        span { class: "h-1.5 w-1.5 rounded-full bg-muted-foreground/40 shrink-0" }
                                                                    }
                                                                    span { class: "font-mono text-foreground truncate", "{col.name}" }
                                                                }
                                                                span { class: "font-mono text-[10px] text-muted-foreground shrink-0", "{disp_type}" }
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
}
