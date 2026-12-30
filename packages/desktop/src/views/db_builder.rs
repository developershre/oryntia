use dioxus::prelude::*;
use orynthia_core::db_builder::{
    DbColumn, DbEngine, DbSchemaDocument, DbTable, ERD_PALETTE, FieldType, ReferentialAction,
    SchemaDiagnostic,
};
use ui::components::ui::button::{Button, ButtonSize, ButtonVariant};
use ui::components::ui::separator::Separator;
use ui::icons::{
    ChevronDownIcon, CloseIcon, CodeIcon, CopyIcon, GridIcon, LinkIcon, NetworkIcon, PlusIcon,
    SaveIcon, TrashIcon,
};

use crate::state::WorkspaceState;

const TABLE_CARD_W: f64 = 336.0;
const TABLE_HEADER_H: f64 = 38.0;
const TABLE_ROW_H: f64 = 28.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum RelationCardinality {
    OneToMany,
    OneToOne,
    ManyToMany,
}

#[derive(Clone, Copy)]
struct PendingConnection {
    src_table: usize,
    src_col: Option<usize>,
    start_wx: f64,
    start_wy: f64,
    start_mx: f64,
    start_my: f64,
    cur_wx: f64,
    cur_wy: f64,
}

fn unique_table_name(schema: &DbSchemaDocument, base: &str) -> String {
    if !schema
        .tables
        .iter()
        .any(|t| t.name.eq_ignore_ascii_case(base))
    {
        return base.to_string();
    }
    let mut n = 2usize;
    loop {
        let candidate = format!("{base}_{n}");
        if !schema
            .tables
            .iter()
            .any(|t| t.name.eq_ignore_ascii_case(&candidate))
        {
            return candidate;
        }
        n += 1;
    }
}

fn next_free_table_pos(schema: &DbSchemaDocument) -> (f64, f64) {
    for row in 0..12 {
        for col in 0..4 {
            let x = 80.0 + (col as f64) * 330.0;
            let y = 80.0 + (row as f64) * 240.0;
            let overlaps = schema
                .tables
                .iter()
                .any(|t| (t.x - x).abs() < 260.0 && (t.y - y).abs() < 180.0);
            if !overlaps {
                return (x, y);
            }
        }
    }
    (80.0, 80.0)
}

fn create_table_from_preset(schema: &mut DbSchemaDocument, preset: &str) -> usize {
    let is_mongo = schema.engine == DbEngine::MongoDb;
    let id_col = || {
        if is_mongo {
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
        }
    };
    let (base_name, cols) = match preset {
        "user" => (
            "users",
            vec![
                id_col(),
                DbColumn {
                    nullable: false,
                    unique: true,
                    indexed: true,
                    ..DbColumn::new("email", FieldType::Text)
                },
                DbColumn {
                    nullable: false,
                    ..DbColumn::new("username", FieldType::Text)
                },
                DbColumn {
                    nullable: false,
                    ..DbColumn::new("password_hash", FieldType::Text)
                },
                DbColumn {
                    nullable: false,
                    ..DbColumn::new("created_at", FieldType::Timestamp)
                },
            ],
        ),
        "post" => (
            "posts",
            vec![
                id_col(),
                DbColumn {
                    nullable: false,
                    ..DbColumn::new("title", FieldType::Text)
                },
                DbColumn::new("body", FieldType::Text),
                DbColumn {
                    nullable: false,
                    default_value: "false".to_string(),
                    ..DbColumn::new("published", FieldType::Boolean)
                },
                DbColumn {
                    nullable: false,
                    ..DbColumn::new("created_at", FieldType::Timestamp)
                },
            ],
        ),
        "order" => (
            "orders",
            vec![
                id_col(),
                DbColumn {
                    nullable: false,
                    default_value: "'pending'".to_string(),
                    ..DbColumn::new("status", FieldType::Text)
                },
                DbColumn {
                    nullable: false,
                    ..DbColumn::new("total_cents", FieldType::Integer)
                },
                DbColumn {
                    nullable: false,
                    ..DbColumn::new("ordered_at", FieldType::Timestamp)
                },
            ],
        ),
        "junction" => (
            "links",
            vec![
                id_col(),
                DbColumn {
                    nullable: false,
                    ..DbColumn::new("left_id", FieldType::Id)
                },
                DbColumn {
                    nullable: false,
                    ..DbColumn::new("right_id", FieldType::Id)
                },
                DbColumn {
                    nullable: false,
                    ..DbColumn::new("created_at", FieldType::Timestamp)
                },
            ],
        ),
        _ => (
            if is_mongo { "model" } else { "table" },
            vec![
                id_col(),
                DbColumn {
                    nullable: false,
                    ..DbColumn::new("name", FieldType::Text)
                },
                DbColumn {
                    nullable: false,
                    ..DbColumn::new("created_at", FieldType::Timestamp)
                },
            ],
        ),
    };

    let name = unique_table_name(schema, base_name);
    let (x, y) = next_free_table_pos(schema);
    let n = schema.tables.len() + 1;
    schema.tables.push(DbTable {
        id: format!("tbl_{n}"),
        name,
        x,
        y,
        color: ERD_PALETTE[n % ERD_PALETTE.len()].to_string(),
        columns: cols,
    });
    schema.tables.len() - 1
}

fn connect_tables_in_schema(
    schema: &mut DbSchemaDocument,
    src_t: usize,
    src_col: Option<usize>,
    dst_t: usize,
    dst_col: Option<usize>,
    one_to_one: bool,
) -> bool {
    if src_t == dst_t || src_t >= schema.tables.len() || dst_t >= schema.tables.len() {
        return false;
    }
    let is_mongo = schema.engine == DbEngine::MongoDb;
    let dst_table_name = schema.tables[dst_t].name.clone();
    let dst_col_obj = dst_col
        .and_then(|idx| schema.tables[dst_t].columns.get(idx))
        .or_else(|| schema.tables[dst_t].columns.iter().find(|c| c.primary_key))
        .or_else(|| schema.tables[dst_t].columns.first());
    let dst_col_name = dst_col_obj
        .map(|c| c.name.clone())
        .unwrap_or_else(|| if is_mongo { "_id".to_string() } else { "id".to_string() });
    let dst_field_type = dst_col_obj
        .map(|c| c.field_type.clone())
        .unwrap_or(if is_mongo {
            FieldType::ObjectId
        } else {
            FieldType::Id
        });

    let Some(src_table) = schema.tables.get_mut(src_t) else {
        return false;
    };
    if let Some(c_idx) = src_col {
        if let Some(col) = src_table.columns.get_mut(c_idx) {
            col.ref_table = Some(dst_table_name);
            col.ref_column = Some(dst_col_name);
            col.unique = one_to_one;
            col.nullable = false;
            if col.field_type == FieldType::Text {
                col.field_type = dst_field_type;
                col.raw_type = None;
            }
            return true;
        }
        return false;
    }

    let singular = dst_table_name
        .trim_end_matches('s')
        .to_ascii_lowercase();
    let base_fk = if singular.is_empty() {
        "ref_id".to_string()
    } else {
        format!("{singular}_id")
    };
    let mut fk_name = base_fk.clone();
    let mut suffix = 2usize;
    while src_table
        .columns
        .iter()
        .any(|c| c.name.eq_ignore_ascii_case(&fk_name))
    {
        fk_name = format!("{base_fk}_{suffix}");
        suffix += 1;
    }
    src_table.columns.push(DbColumn {
        nullable: false,
        unique: one_to_one,
        ref_table: Some(dst_table_name),
        ref_column: Some(dst_col_name),
        ..DbColumn::new(fk_name, dst_field_type)
    });
    true
}

fn create_many_to_many_junction(
    schema: &mut DbSchemaDocument,
    src_t: usize,
    dst_t: usize,
) -> bool {
    if src_t == dst_t || src_t >= schema.tables.len() || dst_t >= schema.tables.len() {
        return false;
    }
    let is_mongo = schema.engine == DbEngine::MongoDb;
    let src_name = schema.tables[src_t].name.clone();
    let dst_name = schema.tables[dst_t].name.clone();
    let src_pk = schema.tables[src_t]
        .columns
        .iter()
        .find(|c| c.primary_key)
        .or_else(|| schema.tables[src_t].columns.first());
    let dst_pk = schema.tables[dst_t]
        .columns
        .iter()
        .find(|c| c.primary_key)
        .or_else(|| schema.tables[dst_t].columns.first());
    let src_pk_name = src_pk
        .map(|c| c.name.clone())
        .unwrap_or_else(|| if is_mongo { "_id".to_string() } else { "id".to_string() });
    let dst_pk_name = dst_pk
        .map(|c| c.name.clone())
        .unwrap_or_else(|| if is_mongo { "_id".to_string() } else { "id".to_string() });
    let src_ty = src_pk
        .map(|c| c.field_type.clone())
        .unwrap_or(if is_mongo { FieldType::ObjectId } else { FieldType::Id });
    let dst_ty = dst_pk
        .map(|c| c.field_type.clone())
        .unwrap_or(if is_mongo { FieldType::ObjectId } else { FieldType::Id });

    let a_sing = src_name.trim_end_matches('s').to_ascii_lowercase();
    let b_sing = dst_name.trim_end_matches('s').to_ascii_lowercase();
    let fk_a = if a_sing.is_empty() { "left_id".to_string() } else { format!("{a_sing}_id") };
    let fk_b = if b_sing.is_empty() { "right_id".to_string() } else { format!("{b_sing}_id") };

    let base_junc = format!("{}_{}", src_name.to_ascii_lowercase(), dst_name.to_ascii_lowercase());
    let junc_name = unique_table_name(schema, &base_junc);
    let mid_x = ((schema.tables[src_t].x + schema.tables[dst_t].x) * 0.5).round();
    let mid_y = ((schema.tables[src_t].y + schema.tables[dst_t].y) * 0.5 + 160.0).round();
    let n = schema.tables.len() + 1;
    let id_col = if is_mongo {
        DbColumn { primary_key: true, nullable: false, ..DbColumn::new("_id", FieldType::ObjectId) }
    } else {
        DbColumn { primary_key: true, nullable: false, ..DbColumn::new("id", FieldType::Id) }
    };

    schema.tables.push(DbTable {
        id: format!("tbl_{n}"),
        name: junc_name,
        x: mid_x,
        y: mid_y,
        color: ERD_PALETTE[n % ERD_PALETTE.len()].to_string(),
        columns: vec![
            id_col,
            DbColumn {
                nullable: false,
                indexed: true,
                ref_table: Some(src_name),
                ref_column: Some(src_pk_name),
                ..DbColumn::new(fk_a, src_ty)
            },
            DbColumn {
                nullable: false,
                indexed: true,
                ref_table: Some(dst_name),
                ref_column: Some(dst_pk_name),
                ..DbColumn::new(fk_b, dst_ty)
            },
            DbColumn {
                nullable: false,
                ..DbColumn::new("created_at", FieldType::Timestamp)
            },
        ],
    });
    true
}

fn adapt_schema_for_engine(schema: &mut DbSchemaDocument, target: DbEngine) {
    schema.engine = target;
    let is_mongo = target == DbEngine::MongoDb;
    let target_pk = if is_mongo { "_id" } else { "id" };
    for tbl in &mut schema.tables {
        for col in &mut tbl.columns {
            if col.primary_key && (col.name == "id" || col.name == "_id") {
                col.name = target_pk.to_string();
                col.field_type = if is_mongo {
                    FieldType::ObjectId
                } else {
                    FieldType::Id
                };
                col.raw_type = None;
            }
            if col.ref_table.is_some() {
                if col.ref_column.as_deref().is_some_and(|rc| rc == "id" || rc == "_id") {
                    col.ref_column = Some(target_pk.to_string());
                }
                if matches!(col.field_type, FieldType::Id | FieldType::ObjectId) {
                    col.field_type = if is_mongo {
                        FieldType::ObjectId
                    } else {
                        FieldType::Id
                    };
                    col.raw_type = None;
                }
            }
        }
    }
}

fn reverse_connection_in_schema(
    schema: &mut DbSchemaDocument,
    src_t: usize,
    src_col: usize,
) -> bool {
    let Some(col_snapshot) = schema
        .tables
        .get(src_t)
        .and_then(|t| t.columns.get(src_col))
        .cloned()
    else {
        return false;
    };
    let Some(ref dst_name) = col_snapshot.ref_table else {
        return false;
    };
    let Some(dst_t) = schema
        .tables
        .iter()
        .position(|t| t.name.eq_ignore_ascii_case(dst_name))
    else {
        return false;
    };
    if src_t == dst_t {
        return false;
    }

    let is_mongo = schema.engine == DbEngine::MongoDb;
    let src_table_name = schema.tables[src_t].name.clone();
    let src_pk = schema.tables[src_t]
        .columns
        .iter()
        .find(|c| c.primary_key)
        .or_else(|| schema.tables[src_t].columns.first());
    let src_pk_name = src_pk
        .map(|c| c.name.clone())
        .unwrap_or_else(|| if is_mongo { "_id".to_string() } else { "id".to_string() });
    let src_ty = src_pk
        .map(|c| c.field_type.clone())
        .unwrap_or(if is_mongo {
            FieldType::ObjectId
        } else {
            FieldType::Id
        });

    // Clear or remove the old FK column on `src_t`
    if let Some(src_tbl) = schema.tables.get_mut(src_t) {
        if !col_snapshot.primary_key && col_snapshot.name.ends_with("_id") {
            src_tbl.columns.remove(src_col);
        } else if let Some(c) = src_tbl.columns.get_mut(src_col) {
            c.ref_table = None;
            c.ref_column = None;
        }
    }

    // Add or update the reversed FK column on `dst_t` -> `src_t`
    let singular = src_table_name.trim_end_matches('s').to_ascii_lowercase();
    let base_fk = if singular.is_empty() {
        "ref_id".to_string()
    } else {
        format!("{singular}_id")
    };
    if let Some(dst_tbl) = schema.tables.get_mut(dst_t) {
        if let Some(existing) = dst_tbl
            .columns
            .iter_mut()
            .find(|c| c.name.eq_ignore_ascii_case(&base_fk))
        {
            existing.ref_table = Some(src_table_name);
            existing.ref_column = Some(src_pk_name);
            existing.unique = col_snapshot.unique;
            existing.on_delete = col_snapshot.on_delete;
            existing.on_update = col_snapshot.on_update;
        } else {
            dst_tbl.columns.push(DbColumn {
                nullable: false,
                unique: col_snapshot.unique,
                on_delete: col_snapshot.on_delete,
                on_update: col_snapshot.on_update,
                ref_table: Some(src_table_name),
                ref_column: Some(src_pk_name),
                ..DbColumn::new(base_fk, src_ty)
            });
        }
        return true;
    }
    false
}

fn delete_connection_in_schema(
    schema: &mut DbSchemaDocument,
    src_t: usize,
    src_col: usize,
) -> bool {
    if let Some(col) = schema
        .tables
        .get_mut(src_t)
        .and_then(|t| t.columns.get_mut(src_col))
    {
        if col.ref_table.is_some() {
            col.ref_table = None;
            col.ref_column = None;
            return true;
        }
    }
    false
}

fn rename_table_in_schema(schema: &mut DbSchemaDocument, t_idx: usize, new_name: String) {
    let Some(old_name) = schema.tables.get(t_idx).map(|t| t.name.clone()) else {
        return;
    };
    if let Some(t) = schema.tables.get_mut(t_idx) {
        t.name = new_name.clone();
    }
    for (idx, tbl) in schema.tables.iter_mut().enumerate() {
        if idx == t_idx {
            continue;
        }
        for col in &mut tbl.columns {
            if col
                .ref_table
                .as_deref()
                .is_some_and(|rt| rt.eq_ignore_ascii_case(&old_name))
            {
                col.ref_table = Some(new_name.clone());
            }
        }
    }
}

fn rename_column_in_schema(
    schema: &mut DbSchemaDocument,
    t_idx: usize,
    c_idx: usize,
    new_name: String,
) {
    let Some(table_name) = schema.tables.get(t_idx).map(|t| t.name.clone()) else {
        return;
    };
    let Some(old_col) = schema
        .tables
        .get(t_idx)
        .and_then(|t| t.columns.get(c_idx))
        .map(|c| c.name.clone())
    else {
        return;
    };
    if let Some(col) = schema
        .tables
        .get_mut(t_idx)
        .and_then(|t| t.columns.get_mut(c_idx))
    {
        col.name = new_name.clone();
    }
    for tbl in &mut schema.tables {
        for col in &mut tbl.columns {
            if col
                .ref_table
                .as_deref()
                .is_some_and(|rt| rt.eq_ignore_ascii_case(&table_name))
                && col
                    .ref_column
                    .as_deref()
                    .is_some_and(|rc| rc.eq_ignore_ascii_case(&old_col))
            {
                col.ref_column = Some(new_name.clone());
            }
        }
    }
}

fn delete_table_in_schema(schema: &mut DbSchemaDocument, t_idx: usize) {
    if t_idx >= schema.tables.len() {
        return;
    }
    let removed_name = schema.tables.remove(t_idx).name;
    for tbl in &mut schema.tables {
        for col in &mut tbl.columns {
            if col
                .ref_table
                .as_deref()
                .is_some_and(|rt| rt.eq_ignore_ascii_case(&removed_name))
            {
                col.ref_table = None;
                col.ref_column = None;
            }
        }
    }
}

fn connect_with_cardinality(
    schema: &mut DbSchemaDocument,
    src_t: usize,
    src_col: Option<usize>,
    dst_t: usize,
    dst_col: Option<usize>,
    cardinality: RelationCardinality,
) -> bool {
    match cardinality {
        RelationCardinality::ManyToMany => create_many_to_many_junction(schema, src_t, dst_t),
        RelationCardinality::OneToOne => {
            connect_tables_in_schema(schema, src_t, src_col, dst_t, dst_col, true)
        }
        RelationCardinality::OneToMany => {
            connect_tables_in_schema(schema, src_t, src_col, dst_t, dst_col, false)
        }
    }
}

/// Professional Bidirectional Code-and-Diagram ERD Studio for SQL, PostgreSQL, and MongoDB (Mongoose).
#[component]
pub fn DbBuilderView() -> Element {
    let mut state = use_context::<WorkspaceState>();

    // Source-of-truth code buffer edited by the user
    let mut loaded_db_path = use_signal(|| Option::<std::path::PathBuf>::None);
    let mut code_text = use_signal(|| (state.db_schema)().generate_code());
    let mut diagnostics = use_signal(Vec::<SchemaDiagnostic>::new);
    let mut selected_table_idx = use_signal(|| Option::<usize>::None);
    let mut show_code_panel = use_signal(|| false);
    let mut code_pane_width = use_signal(|| 440.0_f64);
    let mut resizing_code = use_signal(|| Option::<(f64, f64)>::None);
    let mut engine_picker_open = use_signal(|| true);
    let mut picker_template = use_signal(|| "blank".to_string());
    let mut db_ctx_menu = use_signal(|| Option::<(f64, f64, Option<usize>)>::None);

    let active_path = (state.active_note_path)();
    let active_kind = (state.active_doc_kind)();
    let is_db_file = active_path.is_some()
        && active_kind == orynthia_core::DocumentKind::Database;

    if is_db_file && loaded_db_path() != active_path {
        loaded_db_path.set(active_path.clone());
        let raw = (state.active_note_content)();
        let is_blank = raw.trim().is_empty();
        let doc = if is_blank {
            DbSchemaDocument::default()
        } else {
            DbSchemaDocument::from_json(&raw)
        };
        let gen_code = doc.generate_code();
        state.db_schema.set(doc);
        code_text.set(gen_code);
        diagnostics.set(Vec::new());
        selected_table_idx.set(None);
        if is_blank {
            engine_picker_open.set(true);
        }
    } else if !is_db_file && loaded_db_path().is_some() {
        loaded_db_path.set(None);
    }

    // Keep `.dbschema` file content in sync whenever `state.db_schema` is edited
    use_effect(move || {
        let s = (state.db_schema)();
        let ap = (state.active_note_path)();
        let ak = (state.active_doc_kind)();
        if ap.is_some() && ak == orynthia_core::DocumentKind::Database && (loaded_db_path)() == ap {
            let next_json = s.to_json();
            if (state.active_note_content)() != next_json {
                state.active_note_content.set(next_json);
                state.is_dirty.set(true);
            }
        }
    });

    // Infinite ERD Canvas Pan / Zoom / Drag state
    let mut pan_x = use_signal(|| 24.0_f64);
    let mut pan_y = use_signal(|| 24.0_f64);
    let mut zoom = use_signal(|| 1.0_f64);
    let mut panning = use_signal(|| false);
    let mut pan_start = use_signal(|| (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64));
    let mut dragging_table = use_signal(|| Option::<(usize, f64, f64, f64, f64)>::None);
    let mut connecting = use_signal(|| Option::<PendingConnection>::None);
    let mut default_cardinality = use_signal(|| RelationCardinality::OneToMany);
    let mut show_table_presets = use_signal(|| false);

    let schema = (state.db_schema)();
    let dark = (state.dark_mode)();
    let cur_code = (code_text)();
    let cur_diags = (diagnostics)();
    let cur_sel = (selected_table_idx)();
    let cur_zoom = (zoom)();
    let cur_px = (pan_x)();
    let cur_py = (pan_y)();
    let cur_code_w = (code_pane_width)();

    let table_count = schema.tables.len();
    let table_names: Vec<String> = schema.tables.iter().map(|t| t.name.clone()).collect();
    let item_noun = if schema.engine == DbEngine::MongoDb {
        "Model"
    } else {
        "Table"
    };

    // Count relations & precompute SVG relationship paths
    struct RelLine {
        src_table_idx: usize,
        src_col_idx: usize,
        one_to_one: bool,
        d: String,
        sx: f64,
        sy: f64,
        ex: f64,
        ey: f64,
        mx: f64,
        my: f64,
        src_dir: f64,
        dst_dir: f64,
        color: String,
        highlighted: bool,
    }
    let mut rel_lines: Vec<RelLine> = Vec::new();
    for (src_idx, src_t) in schema.tables.iter().enumerate() {
        for (src_col_idx, col) in src_t.columns.iter().enumerate() {
            let Some(ref target_t_name) = col.ref_table else {
                continue;
            };
            let Some((dst_idx, dst_t)) = schema
                .tables
                .iter()
                .enumerate()
                .find(|(_, t)| t.name.eq_ignore_ascii_case(target_t_name))
            else {
                continue;
            };
            let dst_col_idx = col
                .ref_column
                .as_ref()
                .and_then(|rc| {
                    dst_t
                        .columns
                        .iter()
                        .position(|c| c.name.eq_ignore_ascii_case(rc))
                })
                .unwrap_or(0);

            let sy = src_t.y
                + TABLE_HEADER_H
                + (src_col_idx as f64) * TABLE_ROW_H
                + TABLE_ROW_H * 0.5;
            let ey = dst_t.y
                + TABLE_HEADER_H
                + (dst_col_idx as f64) * TABLE_ROW_H
                + TABLE_ROW_H * 0.5;

            let (sx, ex, d, mx, my, src_dir, dst_dir) = if src_idx == dst_idx {
                let sx = src_t.x + TABLE_CARD_W;
                let ex = src_t.x + TABLE_CARD_W;
                let loop_x = sx + 72.0;
                let d = format!(
                    "M {sx:.1} {sy:.1} C {loop_x:.1} {sy:.1}, {loop_x:.1} {ey:.1}, {ex:.1} {ey:.1}"
                );
                (sx, ex, d, sx + 54.0, (sy + ey) * 0.5, 1.0, 1.0)
            } else {
                let src_center = src_t.x + TABLE_CARD_W * 0.5;
                let dst_center = dst_t.x + TABLE_CARD_W * 0.5;
                let (sx, ex, c1x, c2x, src_dir, dst_dir) = if dst_center >= src_center {
                    let sx = src_t.x + TABLE_CARD_W;
                    let ex = dst_t.x;
                    let dx = ((ex - sx).abs() * 0.5).max(52.0);
                    (sx, ex, sx + dx, ex - dx, 1.0, -1.0)
                } else {
                    let sx = src_t.x;
                    let ex = dst_t.x + TABLE_CARD_W;
                    let dx = ((ex - sx).abs() * 0.5).max(52.0);
                    (sx, ex, sx - dx, ex + dx, -1.0, 1.0)
                };
                let d = format!(
                    "M {sx:.1} {sy:.1} C {c1x:.1} {sy:.1}, {c2x:.1} {ey:.1}, {ex:.1} {ey:.1}"
                );
                (sx, ex, d, (sx + ex) * 0.5, (sy + ey) * 0.5, src_dir, dst_dir)
            };
            let highlighted = cur_sel == Some(src_idx) || cur_sel == Some(dst_idx);
            rel_lines.push(RelLine {
                src_table_idx: src_idx,
                src_col_idx,
                one_to_one: col.unique || col.primary_key,
                d,
                sx,
                sy,
                ex,
                ey,
                mx,
                my,
                src_dir,
                dst_dir,
                color: src_t.color.clone(),
                highlighted,
            });
        }
    }
    let rel_count = rel_lines.len();
    let has_selection = cur_sel.is_some();

    let grid_bg = if dark {
        "radial-gradient(circle, rgba(255,255,255,0.09) 1px, transparent 1px)"
    } else {
        "radial-gradient(circle, rgba(15,23,42,0.11) 1px, transparent 1px)"
    };
    let grid_step = (22.0 * cur_zoom).max(8.0);
    let line_count = cur_code.lines().count().max(1);

    let code_for_copy = cur_code.clone();
    let code_for_save = cur_code.clone();
    let code_for_note = cur_code.clone();

    rsx! {
        div {
            class: "flex-1 flex flex-col min-h-0 bg-background text-foreground",
            onmousemove: move |e| {
                if let Some((mx0, w0)) = (resizing_code)() {
                    let dx = e.client_coordinates().x - mx0;
                    code_pane_width.set((w0 + dx).clamp(280.0, 720.0));
                }
            },
            onmouseup: move |_| {
                resizing_code.set(None);
            },

            // Top Professional Toolbar
            div { class: "h-12 shrink-0 px-5 bg-background flex items-center justify-between gap-4",
                div { class: "flex items-center gap-3 min-w-0",
                    div { class: "flex items-center gap-2",
                        span { class: "h-2 w-2 rounded-full bg-primary" }
                        span { class: "text-xs font-semibold tracking-wide text-foreground",
                            "ERD Studio"
                        }
                    }
                    if !is_db_file {
                        input {
                            r#type: "text",
                            value: "{schema.name}",
                            placeholder: "database_name",
                            class: "h-8 w-44 rounded-lg bg-muted/50 px-3.5 text-xs font-mono text-foreground focus:outline-none focus:bg-muted/80 focus:ring-2 focus:ring-ring transition-all",
                            oninput: move |e| {
                                let mut s = (state.db_schema)();
                                s.name = e.value();
                                let next_code = s.generate_code();
                                state.db_schema.set(s);
                                code_text.set(next_code);
                                diagnostics.set(Vec::new());
                            },
                        }
                    }
                    // Engine Switcher (converts schema to target dialect)
                    div { class: "inline-flex items-center rounded-lg bg-muted/50 p-1 gap-1",
                        for eng in DbEngine::ALL {
                            button {
                                r#type: "button",
                                class: if schema.engine == eng {
                                    "px-3 py-1 rounded-md text-xs font-medium bg-background text-foreground shadow-xs cursor-pointer transition-all duration-150"
                                } else {
                                    "px-3 py-1 rounded-md text-xs font-medium text-muted-foreground hover:text-foreground cursor-pointer transition-all duration-150"
                                },
                                onclick: move |_| {
                                    let mut s = (state.db_schema)();
                                    adapt_schema_for_engine(&mut s, eng);
                                    let next_code = s.generate_code();
                                    state.db_schema.set(s);
                                    code_text.set(next_code);
                                    diagnostics.set(Vec::new());
                                },
                                "{eng.label()}"
                            }
                        }
                    }
                    // Schema Templates Selector
                    select {
                        class: "h-8 rounded-lg bg-muted/50 px-3 text-xs text-foreground focus:outline-none focus:ring-2 focus:ring-ring cursor-pointer transition-all",
                        onchange: move |e| {
                            let eng = (state.db_schema)().engine;
                            let next = match e.value().as_str() {
                                "blog" => {
                                    let mut d = DbSchemaDocument::starter_blog();
                                    d.engine = eng;
                                    d
                                }
                                "ecommerce" => DbSchemaDocument::starter_ecommerce(eng),
                                "auth" => DbSchemaDocument::starter_auth(eng),
                                "blank" => DbSchemaDocument {
                                    name: "new_schema".to_string(),
                                    engine: eng,
                                    tables: Vec::new(),
                                },
                                _ => return,
                            };
                            let next_code = next.generate_code();
                            state.db_schema.set(next);
                            code_text.set(next_code);
                            diagnostics.set(Vec::new());
                            selected_table_idx.set(None);
                            pan_x.set(24.0);
                            pan_y.set(24.0);
                            zoom.set(1.0);
                        },
                        option { value: "", selected: true, disabled: true, "Templates…" }
                        option { value: "blog", "Blog Platform" }
                        option { value: "ecommerce", "E-Commerce Core" }
                        option { value: "auth", "Auth & RBAC" }
                        option { value: "blank", "Blank Schema" }
                    }
                }

                div { class: "flex items-center gap-2 shrink-0",
                    Button {
                        variant: ButtonVariant::Outline,
                        size: ButtonSize::Sm,
                        class: "h-8 px-3 text-xs gap-1.5",
                        onclick: move |_| engine_picker_open.set(true),
                        "Choose DB"
                    }
                    Button {
                        variant: if show_code_panel() { ButtonVariant::Secondary } else { ButtonVariant::Outline },
                        size: ButtonSize::Sm,
                        class: "h-8 px-3 text-xs gap-1.5",
                        onclick: move |_| show_code_panel.set(!show_code_panel()),
                        CodeIcon { size: 12 }
                        if show_code_panel() { "Hide Code" } else { "Show Code" }
                    }
                    Button {
                        variant: ButtonVariant::Outline,
                        size: ButtonSize::Sm,
                        class: "h-8 px-3 text-xs gap-1.5",
                        onclick: move |_| {
                            state.db_schema.write().auto_layout();
                            pan_x.set(24.0);
                            pan_y.set(24.0);
                            zoom.set(1.0);
                        },
                        GridIcon { size: 12 }
                        "Auto Layout"
                    }
                    Button {
                        variant: ButtonVariant::Outline,
                        size: ButtonSize::Sm,
                        class: "h-8 px-3 text-xs gap-1.5",
                        onclick: move |_| {
                            WorkspaceState::copy_to_clipboard(&code_for_copy);
                            state.notify("Copied schema code to clipboard");
                        },
                        CopyIcon { size: 12 }
                        "Copy"
                    }
                    if !is_db_file && (state.active_note_path)().is_some() && (state.active_doc_editable)() {
                        Button {
                            variant: ButtonVariant::Outline,
                            size: ButtonSize::Sm,
                            class: "h-8 px-3 text-xs gap-1",
                            title: "Embed live schema preview into active note",
                            onclick: move |_| {
                                let frag = cur_sel
                                    .and_then(|idx| (state.db_schema)().tables.get(idx).map(|t| format!("#{}", t.name)))
                                    .unwrap_or_default();
                                state.push_note_undo();
                                let mut cur = (state.active_note_content)();
                                if !cur.is_empty() && !cur.ends_with('\n') {
                                    cur.push('\n');
                                }
                                cur.push_str(&format!("\n![[Schema{frag}]]\n"));
                                state.active_note_content.set(cur);
                                state.is_dirty.set(true);
                                state.notify(format!("Linked ![[Schema{frag}]] in active note"));
                            },
                            LinkIcon { size: 12 }
                            "Link Note"
                        }
                        Button {
                            variant: ButtonVariant::Outline,
                            size: ButtonSize::Sm,
                            class: "h-8 px-3 text-xs",
                            title: "Insert raw schema code block into active note",
                            onclick: move |_| {
                                let lang = if schema.engine == DbEngine::MongoDb { "js" } else { "sql" };
                                state.push_note_undo();
                                let mut cur = (state.active_note_content)();
                                if !cur.is_empty() && !cur.ends_with('\n') {
                                    cur.push('\n');
                                }
                                cur.push_str(&format!("\n```{lang}\n{code_for_note}```\n"));
                                state.active_note_content.set(cur);
                                state.is_dirty.set(true);
                                state.notify("Inserted schema into active note");
                            },
                            "Insert Code"
                        }
                    }
                    Button {
                        variant: ButtonVariant::Outline,
                        size: ButtonSize::Sm,
                        class: "h-8 px-3 text-xs gap-1",
                        title: "Add this schema to Canvas",
                        onclick: move |_| {
                            let s = (state.db_schema)();
                            let eng = match s.engine {
                                DbEngine::Sql => "sql",
                                DbEngine::Postgres => "postgres",
                                DbEngine::MongoDb => "mongodb",
                            }.to_string();
                            state.add_node_to_active_canvas(
                                orynthia_core::canvas::CanvasNodeKind::Schema {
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
                    Button {
                        variant: ButtonVariant::Primary,
                        size: ButtonSize::Sm,
                        class: "h-8 px-3 text-xs gap-1.5",
                        onclick: move |_| {
                            if is_db_file {
                                state.save_active_note();
                                return;
                            }
                            let Some(info) = (state.vault)() else {
                                state.notify("Open a vault first to save schema file");
                                return;
                            };
                            let s = (state.db_schema)();
                            let ext = s.engine.file_ext();
                            let safe_name: String = s
                                .name
                                .trim()
                                .chars()
                                .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
                                .collect();
                            let fname = if safe_name.is_empty() {
                                format!("schema.{ext}")
                            } else {
                                format!("{safe_name}.{ext}")
                            };
                            let full = info.root_path.join(&fname);
                            if std::fs::write(&full, &code_for_save).is_ok() {
                                state.refresh_tree();
                                state.notify(format!("Saved {fname} to vault"));
                            } else {
                                state.notify("Failed to save schema file");
                            }
                        },
                        SaveIcon { size: 12 }
                        "Save"
                    }
                }
            }
            Separator {}

            // Main Split Workspace: Left Schema Code Editor + Right Visual ERD Canvas
            div { class: "flex-1 flex min-h-0 overflow-hidden",
                if show_code_panel() {
                    div {
                        class: "mv-panel-enter shrink-0 bg-muted/20 flex flex-col min-h-0",
                        style: "width: {cur_code_w}px;",

                        // Code Editor Sub-Header
                        div { class: "h-10 shrink-0 px-4 bg-muted/30 flex items-center justify-between gap-2",
                            span { class: "text-[11px] font-mono font-medium text-muted-foreground truncate",
                                "{schema.engine.dialect_hint()}"
                            }
                            div { class: "flex items-center gap-1.5 shrink-0",
                                button {
                                    r#type: "button",
                                    class: "rounded-md bg-muted/60 px-2.5 py-1 text-[11px] font-medium hover:bg-accent transition-colors cursor-pointer",
                                    onclick: move |_| {
                                        let formatted = (state.db_schema)().generate_code();
                                        code_text.set(formatted);
                                        diagnostics.set(Vec::new());
                                    },
                                    "Format"
                                }
                            }
                        }

                        // Code Editor with Line-Number Gutter
                        div { class: "flex-1 flex min-h-0 overflow-hidden bg-background/60",
                            div {
                                class: "w-12 shrink-0 py-4 pr-3 text-right font-mono text-[12px] leading-[20px] text-muted-foreground/45 select-none bg-muted/20 overflow-hidden",
                                for ln in 1..=line_count {
                                    div { "{ln}" }
                                }
                            }
                            textarea {
                                class: "flex-1 w-full h-full resize-none bg-transparent py-4 px-4 font-mono text-[12px] leading-[20px] text-foreground focus:outline-none overflow-auto whitespace-pre",
                                spellcheck: "false",
                                value: "{cur_code}",
                                placeholder: "Write CREATE TABLE ..., Mongoose Schema, or double-click the canvas to add tables...",
                                oninput: move |e| {
                                    let val = e.value();
                                    let parsed = (state.db_schema)().parse_from_code(&val);
                                    code_text.set(val);
                                    state.db_schema.set(parsed.document);
                                    diagnostics.set(parsed.diagnostics);
                                },
                            }
                        }

                        // Live Parse Diagnostics Footer
                        div { class: "shrink-0 bg-muted/30 px-4 py-2.5 text-[11px] font-mono",
                            if cur_diags.is_empty() {
                                div { class: "flex items-center justify-between text-emerald-500",
                                    span { class: "inline-flex items-center gap-1.5",
                                        svg {
                                            width: "12",
                                            height: "12",
                                            view_box: "0 0 24 24",
                                            fill: "none",
                                            stroke: "currentColor",
                                            stroke_width: "2.5",
                                            stroke_linecap: "round",
                                            stroke_linejoin: "round",
                                            polyline { points: "20 6 9 17 4 12" }
                                        }
                                        "Bidirectional sync"
                                    }
                                    span { class: "text-muted-foreground", "{table_count} {item_noun}s · {rel_count} FKs" }
                                }
                            } else {
                                div { class: "space-y-0.5 max-h-20 overflow-y-auto",
                                    for d in &cur_diags {
                                        div {
                                            class: if d.is_error { "text-rose-400 truncate" } else { "text-amber-400 truncate" },
                                            "Line {d.line}: {d.message}"
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Resizable Split Handle
                    div {
                        class: "w-1 shrink-0 cursor-col-resize bg-transparent hover:bg-primary/50 transition-colors",
                        onmousedown: move |e| {
                            resizing_code.set(Some((e.client_coordinates().x, (code_pane_width)())));
                        },
                    }
                }

                // Right/Center: Interactive Bidirectional Visual ERD Canvas
                div {
                    class: "flex-1 relative min-w-0 min-h-0 overflow-hidden select-none cursor-grab active:cursor-grabbing",
                    style: "background-image: {grid_bg}; background-size: {grid_step}px {grid_step}px; background-position: {cur_px}px {cur_py}px;",
                    onmousedown: move |e| {
                        let c = e.client_coordinates();
                        selected_table_idx.set(None);
                        show_table_presets.set(false);
                        db_ctx_menu.set(None);
                        panning.set(true);
                        pan_start.set((c.x, c.y, (pan_x)(), (pan_y)()));
                    },
                    oncontextmenu: move |e: MouseEvent| {
                        e.prevent_default();
                        e.stop_propagation();
                        let c = e.client_coordinates();
                        show_table_presets.set(false);
                        db_ctx_menu.set(Some((c.x, c.y, None)));
                    },
                    onmousemove: move |e| {
                        let c = e.client_coordinates();
                        if let Some(mut conn) = (connecting)() {
                            conn.cur_wx = conn.start_wx + (c.x - conn.start_mx) / cur_zoom;
                            conn.cur_wy = conn.start_wy + (c.y - conn.start_my) / cur_zoom;
                            connecting.set(Some(conn));
                        } else if let Some((t_idx, mx0, my0, tx0, ty0)) = (dragging_table)() {
                            let dx = (c.x - mx0) / cur_zoom;
                            let dy = (c.y - my0) / cur_zoom;
                            if let Some(t) = state.db_schema.write().tables.get_mut(t_idx) {
                                t.x = (tx0 + dx).round();
                                t.y = (ty0 + dy).round();
                            }
                        } else if (panning)() {
                            let (mx0, my0, px0, py0) = (pan_start)();
                            pan_x.set(px0 + (c.x - mx0));
                            pan_y.set(py0 + (c.y - my0));
                        }
                    },
                    onmouseup: move |_| {
                        connecting.set(None);
                        dragging_table.set(None);
                        panning.set(false);
                    },
                    onmouseleave: move |_| {
                        connecting.set(None);
                        dragging_table.set(None);
                        panning.set(false);
                    },
                    onwheel: move |e| {
                        let delta = e.delta().strip_units().y;
                        let factor = if delta < 0.0 { 1.08 } else { 0.92 };
                        zoom.set((cur_zoom * factor).clamp(0.35, 2.0));
                    },

                    // Top-Left Canvas Action Pill (+ New Table/Model, Presets, & 1:N / 1:1 Connection Mode)
                    div {
                        class: "absolute top-3.5 left-3.5 z-10 flex items-center gap-2",
                        onmousedown: move |e| e.stop_propagation(),
                        div { class: "relative flex items-center rounded-xl bg-card/95 backdrop-blur-md shadow-xs ring-1 ring-black/5 dark:ring-white/10",
                            button {
                                r#type: "button",
                                class: "inline-flex items-center gap-1.5 px-3 py-2 text-xs font-medium text-foreground hover:bg-accent rounded-l-xl transition-colors cursor-pointer",
                                onclick: move |_| {
                                    show_table_presets.set(false);
                                    let mut s = (state.db_schema)();
                                    let new_idx = create_table_from_preset(&mut s, "blank");
                                    let next_code = s.generate_code();
                                    state.db_schema.set(s);
                                    code_text.set(next_code);
                                    diagnostics.set(Vec::new());
                                    selected_table_idx.set(Some(new_idx));
                                },
                                PlusIcon { size: 12 }
                                "New {item_noun}"
                            }
                            button {
                                r#type: "button",
                                title: "Table templates",
                                class: "px-2 py-2 border-l border-border/50 text-muted-foreground hover:text-foreground hover:bg-accent rounded-r-xl transition-colors cursor-pointer",
                                onclick: move |_| show_table_presets.set(!show_table_presets()),
                                ChevronDownIcon { size: 12 }
                            }
                            if show_table_presets() {
                                div {
                                    class: "absolute left-0 top-full mt-1.5 z-30 w-48 rounded-xl border border-border bg-popover text-popover-foreground shadow-sm py-1 text-xs",
                                    for (preset_id, preset_label) in [
                                        ("blank", "Blank Table"),
                                        ("user", "User / Account"),
                                        ("post", "Post / Content"),
                                        ("order", "Order / Transaction"),
                                        ("junction", "Junction Table (M:N)"),
                                    ] {
                                        button {
                                            r#type: "button",
                                            class: "w-full px-3 py-1.5 text-left hover:bg-accent cursor-pointer transition-colors",
                                            onclick: move |_| {
                                                show_table_presets.set(false);
                                                let mut s = (state.db_schema)();
                                                let new_idx = create_table_from_preset(&mut s, preset_id);
                                                let next_code = s.generate_code();
                                                state.db_schema.set(s);
                                                code_text.set(next_code);
                                                diagnostics.set(Vec::new());
                                                selected_table_idx.set(Some(new_idx));
                                            },
                                            "{preset_label}"
                                        }
                                    }
                                }
                            }
                        }

                        // Connection Cardinality Selector (1:N, 1:1, M:N)
                        div { class: "inline-flex items-center rounded-xl bg-card/95 backdrop-blur-md p-0.5 shadow-xs ring-1 ring-black/5 dark:ring-white/10 text-[11px]",
                            button {
                                r#type: "button",
                                title: "One-to-Many connection (1:N)",
                                class: if default_cardinality() == RelationCardinality::OneToMany {
                                    "px-2 py-1.5 rounded-lg bg-primary text-primary-foreground font-semibold cursor-pointer"
                                } else {
                                    "px-2 py-1.5 rounded-lg text-muted-foreground hover:text-foreground cursor-pointer"
                                },
                                onclick: move |_| default_cardinality.set(RelationCardinality::OneToMany),
                                "1:N"
                            }
                            button {
                                r#type: "button",
                                title: "One-to-One connection (1:1)",
                                class: if default_cardinality() == RelationCardinality::OneToOne {
                                    "px-2 py-1.5 rounded-lg bg-primary text-primary-foreground font-semibold cursor-pointer"
                                } else {
                                    "px-2 py-1.5 rounded-lg text-muted-foreground hover:text-foreground cursor-pointer"
                                },
                                onclick: move |_| default_cardinality.set(RelationCardinality::OneToOne),
                                "1:1"
                            }
                            button {
                                r#type: "button",
                                title: "Many-to-Many junction table (M:N)",
                                class: if default_cardinality() == RelationCardinality::ManyToMany {
                                    "px-2 py-1.5 rounded-lg bg-primary text-primary-foreground font-semibold cursor-pointer"
                                } else {
                                    "px-2 py-1.5 rounded-lg text-muted-foreground hover:text-foreground cursor-pointer"
                                },
                                onclick: move |_| default_cardinality.set(RelationCardinality::ManyToMany),
                                "M:N"
                            }
                        }

                        if connecting().is_some() {
                            span { class: "rounded-xl bg-primary/15 px-3 py-2 text-[11px] font-medium text-primary backdrop-blur-md",
                                "Drop on a target {item_noun} to connect"
                            }
                        } else if cur_sel.is_some() {
                            span { class: "rounded-xl bg-primary/12 px-3 py-2 text-[11px] font-medium text-primary backdrop-blur-md",
                                "Drag port dots to connect • edits sync to code"
                            }
                        }
                    }

                    // Top-Right Canvas Stats HUD
                    div {
                        class: "absolute top-3.5 right-3.5 z-10 flex items-center gap-2.5 rounded-xl bg-card/90 backdrop-blur-md px-3.5 py-2 text-[11px] shadow-xs ring-1 ring-black/5 dark:ring-white/10",
                        onmousedown: move |e| e.stop_propagation(),
                        span { class: "font-semibold text-foreground", "{schema.engine.label()}" }
                        span { class: "text-muted-foreground/40", "•" }
                        span { class: "font-mono text-muted-foreground", "{table_count} {item_noun}s" }
                        span { class: "text-muted-foreground/40", "•" }
                        span { class: "font-mono text-muted-foreground", "{rel_count} FKs" }
                    }

                    // Empty Canvas Hint
                    if schema.tables.is_empty() {
                        div { class: "absolute inset-0 flex items-center justify-center pointer-events-none",
                            div { class: "rounded-2xl bg-card/90 px-8 py-6 text-center max-w-sm shadow-sm ring-1 ring-black/5 dark:ring-white/10 backdrop-blur-md",
                                p { class: "text-sm font-medium text-foreground mb-1", "No {item_noun}s yet" }
                                p { class: "text-xs text-muted-foreground",
                                    "Write schema code on the left or click '+ New {item_noun}' above to start."
                                }
                            }
                        }
                    }

                    // Transformed World Layer
                    div {
                        class: "absolute inset-0 origin-top-left pointer-events-none",
                        style: "transform: translate({cur_px}px, {cur_py}px) scale({cur_zoom});",

                        // SVG Relationship Lines with 1:N Crow's-Foot & 1:1 Tick Markers + Live Drag Wire
                        svg {
                            class: "overflow-visible pointer-events-none absolute top-0 left-0",
                            width: "1",
                            height: "1",
                            for rel in &rel_lines {
                                {
                                    let stroke_w = if rel.highlighted { "2.5" } else { "1.75" };
                                    let opacity = if !has_selection || rel.highlighted { "0.88" } else { "0.28" };
                                    let cx = rel.sx + rel.src_dir * 9.0;
                                    let cy_top = rel.sy - 5.0;
                                    let cy_bot = rel.sy + 5.0;
                                    let sx_tick = rel.sx + rel.src_dir * 7.0;
                                    let tx = rel.ex + rel.dst_dir * 7.0;
                                    let ty_top = rel.ey - 5.0;
                                    let ty_bot = rel.ey + 5.0;
                                    rsx! {
                                        g { opacity: "{opacity}",
                                            path {
                                                d: "{rel.d}",
                                                fill: "none",
                                                stroke: "{rel.color}",
                                                stroke_width: "{stroke_w}",
                                            }
                                            if rel.one_to_one {
                                                line { x1: "{sx_tick}", y1: "{cy_top}", x2: "{sx_tick}", y2: "{cy_bot}", stroke: "{rel.color}", stroke_width: "{stroke_w}" }
                                                circle { cx: "{rel.sx}", cy: "{rel.sy}", r: "3.5", fill: "{rel.color}" }
                                            } else {
                                                line { x1: "{rel.sx}", y1: "{rel.sy}", x2: "{cx}", y2: "{cy_top}", stroke: "{rel.color}", stroke_width: "{stroke_w}" }
                                                line { x1: "{rel.sx}", y1: "{rel.sy}", x2: "{cx}", y2: "{cy_bot}", stroke: "{rel.color}", stroke_width: "{stroke_w}" }
                                            }
                                            line { x1: "{tx}", y1: "{ty_top}", x2: "{tx}", y2: "{ty_bot}", stroke: "{rel.color}", stroke_width: "{stroke_w}" }
                                            circle { cx: "{rel.ex}", cy: "{rel.ey}", r: "3.5", fill: "{rel.color}" }
                                        }
                                    }
                                }
                            }
                            if let Some(conn) = connecting() {
                                {
                                    let dx = ((conn.cur_wx - conn.start_wx).abs() * 0.5).max(48.0);
                                    let dir = if conn.cur_wx >= conn.start_wx { 1.0 } else { -1.0 };
                                    let c1x = conn.start_wx + dir * dx;
                                    let c2x = conn.cur_wx - dir * dx;
                                    let wire_d = format!(
                                        "M {:.1} {:.1} C {c1x:.1} {:.1}, {c2x:.1} {:.1}, {:.1} {:.1}",
                                        conn.start_wx, conn.start_wy, conn.start_wy, conn.cur_wy, conn.cur_wx, conn.cur_wy
                                    );
                                    rsx! {
                                        path {
                                            d: "{wire_d}",
                                            fill: "none",
                                            stroke: "#3b82f6",
                                            stroke_width: "2.25",
                                            stroke_dasharray: "6 4",
                                        }
                                        circle { cx: "{conn.cur_wx}", cy: "{conn.cur_wy}", r: "4.5", fill: "#3b82f6" }
                                    }
                                }
                            }
                        }

                        // Interactive Relationship Midpoint Pill (1:1 / 1:N toggle, Reverse, Delete)
                        for rel in &rel_lines {
                            {
                                let rel_s_t = rel.src_table_idx;
                                let rel_s_c = rel.src_col_idx;
                                let label = if rel.one_to_one { "1:1" } else { "1:N" };
                                let badge_x = rel.mx;
                                let badge_y = rel.my;
                                let badge_col = rel.color.clone();
                                rsx! {
                                    div {
                                        style: "left: {badge_x}px; top: {badge_y}px; transform: translate(-50%, -50%); border-color: {badge_col};",
                                        class: "pointer-events-auto absolute z-10 inline-flex items-center gap-0.5 rounded-full border bg-card/95 px-1 py-0.5 shadow-sm",
                                        onmousedown: move |e| e.stop_propagation(),
                                        button {
                                            r#type: "button",
                                            title: "Toggle 1:1 / 1:N relationship",
                                            class: "px-1 py-0.5 text-[9px] font-mono font-bold text-foreground hover:text-primary cursor-pointer",
                                            onclick: move |_| {
                                                let mut s = (state.db_schema)();
                                                if let Some(col) = s
                                                    .tables
                                                    .get_mut(rel_s_t)
                                                    .and_then(|t| t.columns.get_mut(rel_s_c))
                                                {
                                                    col.unique = !col.unique;
                                                }
                                                let next_code = s.generate_code();
                                                state.db_schema.set(s);
                                                code_text.set(next_code);
                                            },
                                            "{label}"
                                        }
                                        button {
                                            r#type: "button",
                                            title: "Reverse connection direction",
                                            class: "h-4 w-4 rounded-full inline-flex items-center justify-center text-muted-foreground hover:text-primary hover:bg-primary/15 cursor-pointer",
                                            onclick: move |_| {
                                                let mut s = (state.db_schema)();
                                                if reverse_connection_in_schema(&mut s, rel_s_t, rel_s_c) {
                                                    let next_code = s.generate_code();
                                                    state.db_schema.set(s);
                                                    code_text.set(next_code);
                                                    diagnostics.set(Vec::new());
                                                }
                                            },
                                            svg {
                                                width: "9",
                                                height: "9",
                                                view_box: "0 0 24 24",
                                                fill: "none",
                                                stroke: "currentColor",
                                                stroke_width: "2.4",
                                                stroke_linecap: "round",
                                                stroke_linejoin: "round",
                                                path { d: "m16 3 4 4-4 4" }
                                                path { d: "M20 7H4" }
                                                path { d: "m8 21-4-4 4-4" }
                                                path { d: "M4 17h16" }
                                            }
                                        }
                                        button {
                                            r#type: "button",
                                            title: "Delete link",
                                            class: "h-4 w-4 rounded-full inline-flex items-center justify-center text-muted-foreground hover:text-destructive hover:bg-destructive/15 cursor-pointer",
                                            onclick: move |_| {
                                                let mut s = (state.db_schema)();
                                                if delete_connection_in_schema(&mut s, rel_s_t, rel_s_c) {
                                                    let next_code = s.generate_code();
                                                    state.db_schema.set(s);
                                                    code_text.set(next_code);
                                                    diagnostics.set(Vec::new());
                                                }
                                            },
                                            CloseIcon { size: 9 }
                                        }
                                    }
                                }
                            }
                        }

                        // Draggable & Directly Editable Table / Model Cards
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
                                rsx! {
                                    div {
                                        key: "erd-card-{t_idx}",
                                        style: "left: {tx}px; top: {ty}px; width: {TABLE_CARD_W}px;",
                                        class: if is_sel {
                                            "pointer-events-auto absolute rounded-xl bg-card shadow-sm ring-2 ring-primary overflow-hidden cursor-default transition-shadow"
                                        } else {
                                            "pointer-events-auto absolute rounded-xl bg-card shadow-xs ring-1 ring-black/5 dark:ring-white/10 hover:shadow-sm overflow-hidden cursor-default transition-shadow"
                                        },
                                        onmousedown: move |e| {
                                            e.stop_propagation();
                                            db_ctx_menu.set(None);
                                            selected_table_idx.set(Some(t_idx));
                                            let c = e.client_coordinates();
                                            dragging_table.set(Some((t_idx, c.x, c.y, tx, ty)));
                                        },
                                        oncontextmenu: move |e: MouseEvent| {
                                            e.prevent_default();
                                            e.stop_propagation();
                                            selected_table_idx.set(Some(t_idx));
                                            let c = e.client_coordinates();
                                            db_ctx_menu.set(Some((c.x, c.y, Some(t_idx))));
                                        },
                                        onmouseup: move |e| {
                                            if let Some(conn) = (connecting)() {
                                                e.stop_propagation();
                                                connecting.set(None);
                                                let mut s = (state.db_schema)();
                                                if connect_with_cardinality(&mut s, conn.src_table, conn.src_col, t_idx, None, default_cardinality()) {
                                                    let next_code = s.generate_code();
                                                    state.db_schema.set(s);
                                                    code_text.set(next_code);
                                                    diagnostics.set(Vec::new());
                                                }
                                            }
                                        },
                                        // Colored Header Bar
                                        div {
                                            style: "height: {TABLE_HEADER_H}px; border-top: 3.5px solid {hdr_col};",
                                            class: "px-3.5 bg-muted/50 flex items-center justify-between gap-2 cursor-move",
                                            if is_sel {
                                                input {
                                                    r#type: "text",
                                                    value: "{tbl.name}",
                                                    class: "h-7 flex-1 min-w-0 rounded-md bg-background/90 px-2.5 font-mono text-xs font-semibold text-foreground focus:outline-none focus:ring-2 focus:ring-primary",
                                                    onmousedown: move |e| e.stop_propagation(),
                                                    oninput: move |e| {
                                                        let mut s = (state.db_schema)();
                                                        rename_table_in_schema(&mut s, t_idx, e.value());
                                                        let next_code = s.generate_code();
                                                        state.db_schema.set(s);
                                                        code_text.set(next_code);
                                                        diagnostics.set(Vec::new());
                                                    },
                                                }
                                                div {
                                                    class: "flex items-center gap-1 shrink-0",
                                                    onmousedown: move |e| e.stop_propagation(),
                                                    for hex in ERD_PALETTE {
                                                        button {
                                                            r#type: "button",
                                                            class: "h-2.5 w-2.5 rounded-full hover:scale-125 transition-transform cursor-pointer",
                                                            style: "background-color: {hex};",
                                                            onclick: move |_| {
                                                                if let Some(t) = state.db_schema.write().tables.get_mut(t_idx) {
                                                                    t.color = hex.to_string();
                                                                }
                                                            },
                                                        }
                                                    }
                                                    button {
                                                        r#type: "button",
                                                        title: "Add column",
                                                        class: "ml-0.5 h-5 w-5 rounded inline-flex items-center justify-center hover:bg-accent text-foreground cursor-pointer",
                                                        onclick: move |_| {
                                                            let mut s = (state.db_schema)();
                                                            if let Some(t) = s.tables.get_mut(t_idx) {
                                                                let c_num = t.columns.len() + 1;
                                                                t.columns.push(DbColumn::new(format!("field_{c_num}"), FieldType::Text));
                                                            }
                                                            let next_code = s.generate_code();
                                                            state.db_schema.set(s);
                                                            code_text.set(next_code);
                                                            diagnostics.set(Vec::new());
                                                        },
                                                        PlusIcon { size: 11 }
                                                    }
                                                    button {
                                                        r#type: "button",
                                                        title: "Delete {item_noun}",
                                                        class: "h-5 w-5 rounded inline-flex items-center justify-center text-muted-foreground hover:text-destructive hover:bg-destructive/10 cursor-pointer",
                                                        onclick: move |_| {
                                                            let mut s = (state.db_schema)();
                                                            delete_table_in_schema(&mut s, t_idx);
                                                            let next_code = s.generate_code();
                                                            state.db_schema.set(s);
                                                            code_text.set(next_code);
                                                            diagnostics.set(Vec::new());
                                                            selected_table_idx.set(None);
                                                        },
                                                        TrashIcon { size: 11 }
                                                    }
                                                }
                                            } else {
                                                div { class: "flex items-center gap-2 min-w-0",
                                                    span {
                                                        class: "h-2 w-2 rounded-full shrink-0",
                                                        style: "background-color: {hdr_col};",
                                                    }
                                                    span { class: "font-mono text-xs font-semibold text-foreground truncate",
                                                        "{tbl.name}"
                                                    }
                                                }
                                                div { class: "flex items-center gap-1.5 shrink-0",
                                                    button {
                                                        r#type: "button",
                                                        title: "Drag to connect to another table",
                                                        class: "h-5 w-5 rounded-md inline-flex items-center justify-center bg-background/80 text-muted-foreground hover:text-primary hover:bg-primary/15 cursor-crosshair transition-colors",
                                                        onmousedown: move |e| {
                                                            e.stop_propagation();
                                                            let c = e.client_coordinates();
                                                            let wx = tx + TABLE_CARD_W;
                                                            let wy = ty + TABLE_HEADER_H * 0.5;
                                                            connecting.set(Some(PendingConnection {
                                                                src_table: t_idx,
                                                                src_col: None,
                                                                start_wx: wx,
                                                                start_wy: wy,
                                                                start_mx: c.x,
                                                                start_my: c.y,
                                                                cur_wx: wx,
                                                                cur_wy: wy,
                                                            }));
                                                        },
                                                        LinkIcon { size: 11 }
                                                    }
                                                    span { class: "rounded bg-background/80 px-1.5 py-0.5 text-[10px] font-mono text-muted-foreground",
                                                        "{tbl.columns.len()}"
                                                    }
                                                }
                                            }
                                        }

                                        // Columns (inline editable when card is selected)
                                        div { class: "divide-y divide-border/40",
                                            for (c_idx, col) in tbl.columns.iter().enumerate() {
                                                {
                                                    let ty_label = col.display_type(schema.engine).to_string();
                                                    let cur_ref = col.ref_table.clone().unwrap_or_default();
                                                    let ots = other_tables.clone();
                                                    rsx! {
                                                        if is_sel {
                                                            div {
                                                                key: "sel-col-{t_idx}-{c_idx}",
                                                                style: "height: {TABLE_ROW_H}px;",
                                                                class: "px-2 flex items-center justify-between gap-1 text-[11px] bg-background/40",
                                                                onmousedown: move |e| e.stop_propagation(),
                                                                // Clickable PK/UQ/• badge
                                                                button {
                                                                    r#type: "button",
                                                                    title: "Toggle Primary Key",
                                                                    class: if col.primary_key {
                                                                        "rounded bg-amber-500/20 px-1 py-0.5 text-[9px] font-bold leading-none text-amber-400 cursor-pointer shrink-0"
                                                                    } else if col.ref_table.is_some() {
                                                                        "rounded bg-sky-500/20 px-1 py-0.5 text-[9px] font-bold leading-none text-sky-400 cursor-pointer shrink-0"
                                                                    } else {
                                                                        "rounded bg-muted px-1 py-0.5 text-[9px] font-bold leading-none text-muted-foreground cursor-pointer shrink-0"
                                                                    },
                                                                    onclick: move |_| {
                                                                        let mut s = (state.db_schema)();
                                                                        if let Some(c) = s.tables.get_mut(t_idx).and_then(|t| t.columns.get_mut(c_idx)) {
                                                                            c.primary_key = !c.primary_key;
                                                                            if c.primary_key { c.nullable = false; }
                                                                        }
                                                                        let next_code = s.generate_code();
                                                                        state.db_schema.set(s);
                                                                        code_text.set(next_code);
                                                                    },
                                                                    if col.primary_key { "PK" } else if col.ref_table.is_some() { "FK" } else { "•" }
                                                                }
                                                                // Inline column name
                                                                input {
                                                                    r#type: "text",
                                                                    value: "{col.name}",
                                                                    class: "h-6 w-20 min-w-0 rounded-md bg-muted/60 px-1.5 font-mono text-[10px] text-foreground focus:outline-none focus:ring-1 focus:ring-primary",
                                                                    oninput: move |e| {
                                                                        let mut s = (state.db_schema)();
                                                                        rename_column_in_schema(&mut s, t_idx, c_idx, e.value());
                                                                        let next_code = s.generate_code();
                                                                        state.db_schema.set(s);
                                                                        code_text.set(next_code);
                                                                    },
                                                                }
                                                                // Inline type input
                                                                input {
                                                                    r#type: "text",
                                                                    value: "{ty_label}",
                                                                    class: "h-6 w-16 min-w-0 rounded-md bg-muted/60 px-1.5 font-mono text-[10px] text-muted-foreground focus:outline-none focus:ring-1 focus:ring-primary",
                                                                    oninput: move |e| {
                                                                        let val = e.value();
                                                                        let mut s = (state.db_schema)();
                                                                        if let Some(c) = s.tables.get_mut(t_idx).and_then(|t| t.columns.get_mut(c_idx)) {
                                                                            c.field_type = FieldType::from_type_str(&val);
                                                                            c.raw_type = Some(val);
                                                                        }
                                                                        let next_code = s.generate_code();
                                                                        state.db_schema.set(s);
                                                                        code_text.set(next_code);
                                                                    },
                                                                }
                                                                // Constraint toggles: NN, UQ, AI
                                                                button {
                                                                    r#type: "button",
                                                                    title: "Toggle NOT NULL",
                                                                    class: if !col.nullable {
                                                                        "rounded bg-rose-500/20 px-1 py-0.5 text-[8px] font-bold leading-none text-rose-400 cursor-pointer shrink-0"
                                                                    } else {
                                                                        "rounded bg-muted/50 px-1 py-0.5 text-[8px] font-bold leading-none text-muted-foreground/60 cursor-pointer shrink-0"
                                                                    },
                                                                    onclick: move |_| {
                                                                        let mut s = (state.db_schema)();
                                                                        if let Some(c) = s.tables.get_mut(t_idx).and_then(|t| t.columns.get_mut(c_idx)) {
                                                                            c.nullable = !c.nullable;
                                                                        }
                                                                        let next_code = s.generate_code();
                                                                        state.db_schema.set(s);
                                                                        code_text.set(next_code);
                                                                    },
                                                                    "NN"
                                                                }
                                                                button {
                                                                    r#type: "button",
                                                                    title: "Toggle UNIQUE (1:1 when FK)",
                                                                    class: if col.unique {
                                                                        "rounded bg-emerald-500/20 px-1 py-0.5 text-[8px] font-bold leading-none text-emerald-400 cursor-pointer shrink-0"
                                                                    } else {
                                                                        "rounded bg-muted/50 px-1 py-0.5 text-[8px] font-bold leading-none text-muted-foreground/60 cursor-pointer shrink-0"
                                                                    },
                                                                    onclick: move |_| {
                                                                        let mut s = (state.db_schema)();
                                                                        if let Some(c) = s.tables.get_mut(t_idx).and_then(|t| t.columns.get_mut(c_idx)) {
                                                                            c.unique = !c.unique;
                                                                        }
                                                                        let next_code = s.generate_code();
                                                                        state.db_schema.set(s);
                                                                        code_text.set(next_code);
                                                                    },
                                                                    "UQ"
                                                                }
                                                                button {
                                                                    r#type: "button",
                                                                    title: "Toggle AUTO_INCREMENT / IDENTITY",
                                                                    class: if col.auto_increment {
                                                                        "rounded bg-violet-500/20 px-1 py-0.5 text-[8px] font-bold leading-none text-violet-400 cursor-pointer shrink-0"
                                                                    } else {
                                                                        "rounded bg-muted/50 px-1 py-0.5 text-[8px] font-bold leading-none text-muted-foreground/60 cursor-pointer shrink-0"
                                                                    },
                                                                    onclick: move |_| {
                                                                        let mut s = (state.db_schema)();
                                                                        if let Some(c) = s.tables.get_mut(t_idx).and_then(|t| t.columns.get_mut(c_idx)) {
                                                                            c.auto_increment = !c.auto_increment;
                                                                        }
                                                                        let next_code = s.generate_code();
                                                                        state.db_schema.set(s);
                                                                        code_text.set(next_code);
                                                                    },
                                                                    "AI"
                                                                }
                                                                // Compact FK target selector
                                                                select {
                                                                    title: "Foreign Key / Ref",
                                                                    class: "h-6 w-12 rounded-md bg-muted/60 px-1 text-[9px] text-foreground focus:outline-none focus:ring-1 focus:ring-primary",
                                                                    value: "{cur_ref}",
                                                                    onchange: move |e| {
                                                                        let val = e.value();
                                                                        let mut s = (state.db_schema)();
                                                                        if let Some(c) = s.tables.get_mut(t_idx).and_then(|t| t.columns.get_mut(c_idx)) {
                                                                            if val.is_empty() {
                                                                                c.ref_table = None;
                                                                                c.ref_column = None;
                                                                            } else {
                                                                                c.ref_table = Some(val);
                                                                                c.ref_column = Some(if s.engine == DbEngine::MongoDb { "_id".to_string() } else { "id".to_string() });
                                                                            }
                                                                        }
                                                                        let next_code = s.generate_code();
                                                                        state.db_schema.set(s);
                                                                        code_text.set(next_code);
                                                                    },
                                                                    option { value: "", "FK" }
                                                                    for ot in ots {
                                                                        option { value: "{ot}", selected: cur_ref == ot, "→ {ot}" }
                                                                    }
                                                                }
                                                                if col.ref_table.is_some() {
                                                                    select {
                                                                        title: "ON DELETE action",
                                                                        class: "h-6 w-12 rounded-md bg-muted/60 px-0.5 text-[8px] font-mono text-muted-foreground focus:outline-none focus:ring-1 focus:ring-primary",
                                                                        value: "{col.on_delete.as_sql()}",
                                                                        onchange: move |e| {
                                                                            if let Some(act) = ReferentialAction::from_sql(&e.value()) {
                                                                                let mut s = (state.db_schema)();
                                                                                if let Some(c) = s.tables.get_mut(t_idx).and_then(|t| t.columns.get_mut(c_idx)) {
                                                                                    c.on_delete = act;
                                                                                }
                                                                                let next_code = s.generate_code();
                                                                                state.db_schema.set(s);
                                                                                code_text.set(next_code);
                                                                            }
                                                                        },
                                                                        for act in ReferentialAction::ALL {
                                                                            option {
                                                                                value: "{act.as_sql()}",
                                                                                selected: col.on_delete == act,
                                                                                "{act.as_sql()}"
                                                                            }
                                                                        }
                                                                    }
                                                                }
                                                                // Delete column
                                                                button {
                                                                    r#type: "button",
                                                                    title: "Remove column",
                                                                    class: "h-5 w-4 rounded inline-flex items-center justify-center text-muted-foreground hover:text-destructive cursor-pointer shrink-0",
                                                                    onclick: move |_| {
                                                                        let mut s = (state.db_schema)();
                                                                        if let Some(t) = s.tables.get_mut(t_idx) {
                                                                            if c_idx < t.columns.len() {
                                                                                t.columns.remove(c_idx);
                                                                            }
                                                                        }
                                                                        let next_code = s.generate_code();
                                                                        state.db_schema.set(s);
                                                                        code_text.set(next_code);
                                                                    },
                                                                    CloseIcon { size: 10 }
                                                                }
                                                            }
                                                        } else {
                                                            div {
                                                                key: "ro-col-{t_idx}-{c_idx}",
                                                                style: "height: {TABLE_ROW_H}px;",
                                                                class: "group/col relative px-3.5 flex items-center justify-between gap-2.5 text-[11px] hover:bg-muted/35 transition-colors",
                                                                onmouseup: move |e| {
                                                                    if let Some(conn) = (connecting)() {
                                                                        e.stop_propagation();
                                                                        connecting.set(None);
                                                                        let mut s = (state.db_schema)();
                                                                        if connect_with_cardinality(&mut s, conn.src_table, conn.src_col, t_idx, Some(c_idx), default_cardinality()) {
                                                                            let next_code = s.generate_code();
                                                                            state.db_schema.set(s);
                                                                            code_text.set(next_code);
                                                                            diagnostics.set(Vec::new());
                                                                        }
                                                                    }
                                                                },
                                                                div { class: "flex items-center gap-1.5 min-w-0",
                                                                    if col.primary_key {
                                                                        span { class: "rounded bg-amber-500/20 px-1 py-0.5 text-[9px] font-bold leading-none text-amber-400", "PK" }
                                                                    } else if col.ref_table.is_some() {
                                                                        span { class: "rounded bg-sky-500/20 px-1 py-0.5 text-[9px] font-bold leading-none text-sky-400", "FK" }
                                                                    } else if col.unique {
                                                                        span { class: "rounded bg-emerald-500/20 px-1 py-0.5 text-[9px] font-bold leading-none text-emerald-400", "UQ" }
                                                                    } else if col.indexed {
                                                                        span { class: "rounded bg-violet-500/20 px-1 py-0.5 text-[9px] font-bold leading-none text-violet-400", "IX" }
                                                                    } else {
                                                                        span { class: "w-3 text-center text-muted-foreground/40", "•" }
                                                                    }
                                                                    span { class: "font-mono truncate text-foreground", "{col.name}" }
                                                                    if !col.nullable && !col.primary_key {
                                                                        span { class: "text-rose-400 text-[10px] font-bold", "*" }
                                                                    }
                                                                }
                                                                div { class: "flex items-center gap-1.5 shrink-0",
                                                                    span { class: "rounded bg-muted/60 px-1.5 py-0.5 font-mono text-[10px] text-muted-foreground max-w-[118px] truncate",
                                                                        "{ty_label}"
                                                                    }
                                                                    button {
                                                                        r#type: "button",
                                                                        title: "Drag to connect column",
                                                                        class: "h-3 w-3 rounded-full border border-primary/60 bg-background hover:bg-primary hover:scale-125 opacity-0 group-hover/col:opacity-100 transition-all cursor-crosshair shrink-0",
                                                                        onmousedown: move |e| {
                                                                            e.stop_propagation();
                                                                            let c = e.client_coordinates();
                                                                            let wx = tx + TABLE_CARD_W;
                                                                            let wy = ty + TABLE_HEADER_H + (c_idx as f64) * TABLE_ROW_H + TABLE_ROW_H * 0.5;
                                                                            connecting.set(Some(PendingConnection {
                                                                                src_table: t_idx,
                                                                                src_col: Some(c_idx),
                                                                                start_wx: wx,
                                                                                start_wy: wy,
                                                                                start_mx: c.x,
                                                                                start_my: c.y,
                                                                                cur_wx: wx,
                                                                                cur_wy: wy,
                                                                            }));
                                                                        },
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

                    // Bottom-Left Zoom Controls Pill
                    div {
                        class: "absolute bottom-3.5 left-3.5 z-10 flex items-center gap-1.5 rounded-xl bg-card/90 backdrop-blur-md px-2.5 py-1.5 text-[11px] shadow-xs ring-1 ring-black/5 dark:ring-white/10",
                        onmousedown: move |e| e.stop_propagation(),
                        button {
                            r#type: "button",
                            class: "px-1.5 py-0.5 rounded hover:bg-accent cursor-pointer",
                            onclick: move |_| zoom.set((cur_zoom - 0.1).max(0.35)),
                            "−"
                        }
                        span { class: "px-1 font-mono text-muted-foreground", "{(cur_zoom * 100.0).round() as i32}%" }
                        button {
                            r#type: "button",
                            class: "px-1.5 py-0.5 rounded hover:bg-accent cursor-pointer",
                            onclick: move |_| zoom.set((cur_zoom + 0.1).min(2.0)),
                            "+"
                        }
                        button {
                            r#type: "button",
                            class: "px-1.5 py-0.5 rounded hover:bg-accent text-muted-foreground hover:text-foreground cursor-pointer",
                            onclick: move |_| {
                                pan_x.set(24.0);
                                pan_y.set(24.0);
                                zoom.set(1.0);
                            },
                            "Reset"
                        }
                    }

                    // Database Editor Context Menu
                    if let Some((cx, cy, target_tbl)) = db_ctx_menu() {
                        div {
                            class: "fixed inset-0 z-40",
                            onclick: move |_| db_ctx_menu.set(None),
                            oncontextmenu: move |e: MouseEvent| {
                                e.prevent_default();
                                db_ctx_menu.set(None);
                            },
                        }
                        div {
                            style: "left: {cx}px; top: {cy}px;",
                            class: "fixed z-50 w-56 rounded-xl border border-border bg-popover text-popover-foreground shadow-xs py-1.5 text-xs select-none",
                            onmousedown: move |e| e.stop_propagation(),
                            if let Some(t_idx) = target_tbl {
                                div { class: "px-3 py-1 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground",
                                    "{item_noun} Actions"
                                }
                                button {
                                    r#type: "button",
                                    class: "w-full flex items-center gap-2 px-3 py-1.5 text-left hover:bg-accent cursor-pointer",
                                    onclick: move |_| {
                                        db_ctx_menu.set(None);
                                        let mut s = (state.db_schema)();
                                        if let Some(t) = s.tables.get_mut(t_idx) {
                                            let c_num = t.columns.len() + 1;
                                            t.columns.push(DbColumn::new(format!("field_{c_num}"), FieldType::Text));
                                        }
                                        let next_code = s.generate_code();
                                        state.db_schema.set(s);
                                        code_text.set(next_code);
                                        diagnostics.set(Vec::new());
                                    },
                                    PlusIcon { size: 12 }
                                    "Add Column"
                                }
                                button {
                                    r#type: "button",
                                    class: "w-full flex items-center gap-2 px-3 py-1.5 text-left hover:bg-accent cursor-pointer",
                                    onclick: move |_| {
                                        db_ctx_menu.set(None);
                                        let mut s = (state.db_schema)();
                                        if let Some(orig) = s.tables.get(t_idx).cloned() {
                                            let new_name = unique_table_name(&s, &format!("{}_copy", orig.name));
                                            let n = s.tables.len() + 1;
                                            s.tables.push(DbTable {
                                                id: format!("tbl_{n}"),
                                                name: new_name,
                                                x: orig.x + 40.0,
                                                y: orig.y + 40.0,
                                                color: orig.color,
                                                columns: orig.columns,
                                            });
                                            let new_idx = s.tables.len() - 1;
                                            let next_code = s.generate_code();
                                            state.db_schema.set(s);
                                            code_text.set(next_code);
                                            selected_table_idx.set(Some(new_idx));
                                        }
                                    },
                                    CopyIcon { size: 12 }
                                    "Duplicate {item_noun}"
                                }
                                button {
                                    r#type: "button",
                                    class: "w-full flex items-center gap-2 px-3 py-1.5 text-left text-destructive hover:bg-destructive/10 cursor-pointer",
                                    onclick: move |_| {
                                        db_ctx_menu.set(None);
                                        let mut s = (state.db_schema)();
                                        delete_table_in_schema(&mut s, t_idx);
                                        let next_code = s.generate_code();
                                        state.db_schema.set(s);
                                        code_text.set(next_code);
                                        diagnostics.set(Vec::new());
                                        selected_table_idx.set(None);
                                    },
                                    TrashIcon { size: 12 }
                                    "Delete {item_noun}"
                                }
                                div { class: "my-1 border-t border-border/50" }
                            }
                            div { class: "px-3 py-1 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground",
                                "Insert {item_noun}"
                            }
                            for (preset_id, preset_label) in [
                                ("blank", "Blank Table"),
                                ("user", "User / Account"),
                                ("post", "Post / Content"),
                                ("junction", "Junction Table (M:N)"),
                            ] {
                                button {
                                    r#type: "button",
                                    class: "w-full flex items-center gap-2 px-3 py-1.5 text-left hover:bg-accent cursor-pointer",
                                    onclick: move |_| {
                                        db_ctx_menu.set(None);
                                        let mut s = (state.db_schema)();
                                        let new_idx = create_table_from_preset(&mut s, preset_id);
                                        let next_code = s.generate_code();
                                        state.db_schema.set(s);
                                        code_text.set(next_code);
                                        diagnostics.set(Vec::new());
                                        selected_table_idx.set(Some(new_idx));
                                    },
                                    PlusIcon { size: 12 }
                                    "{preset_label}"
                                }
                            }
                            div { class: "my-1 border-t border-border/50" }
                            button {
                                r#type: "button",
                                class: "w-full flex items-center gap-2 px-3 py-1.5 text-left hover:bg-accent cursor-pointer",
                                onclick: move |_| {
                                    db_ctx_menu.set(None);
                                    state.db_schema.write().auto_layout();
                                    pan_x.set(24.0);
                                    pan_y.set(24.0);
                                    zoom.set(1.0);
                                },
                                GridIcon { size: 12 }
                                "Auto Layout"
                            }
                            button {
                                r#type: "button",
                                class: "w-full flex items-center gap-2 px-3 py-1.5 text-left hover:bg-accent cursor-pointer",
                                onclick: move |_| {
                                    db_ctx_menu.set(None);
                                    show_code_panel.set(!show_code_panel());
                                },
                                CodeIcon { size: 12 }
                                if show_code_panel() { "Hide Code Panel" } else { "Show Code Panel" }
                            }
                            button {
                                r#type: "button",
                                class: "w-full flex items-center gap-2 px-3 py-1.5 text-left hover:bg-accent cursor-pointer",
                                onclick: move |_| {
                                    db_ctx_menu.set(None);
                                    engine_picker_open.set(true);
                                },
                                NetworkIcon { size: 12 }
                                "Choose Database..."
                            }
                        }
                    }

                    // Database Engine Chooser Overlay
                    if engine_picker_open() {
                        div {
                            class: "absolute inset-0 z-40 flex items-center justify-center bg-background/75 backdrop-blur-sm p-6",
                            onmousedown: move |e| e.stop_propagation(),
                            div { class: "w-full max-w-2xl rounded-2xl border border-border bg-card p-6 shadow-sm space-y-5",
                                div { class: "flex items-start justify-between gap-4",
                                    div {
                                        h2 { class: "text-base font-semibold text-foreground",
                                            "Which database do you want to work with?"
                                        }
                                        p { class: "text-xs text-muted-foreground mt-1",
                                            "Tables, primary keys, types, and relationship links will be structured for your chosen engine."
                                        }
                                    }
                                    button {
                                        r#type: "button",
                                        title: "Close",
                                        class: "h-7 w-7 rounded-lg inline-flex items-center justify-center text-muted-foreground hover:text-foreground hover:bg-accent cursor-pointer",
                                        onclick: move |_| engine_picker_open.set(false),
                                        CloseIcon { size: 14 }
                                    }
                                }

                                // Starter structure choice
                                div { class: "flex items-center gap-2 text-xs",
                                    span { class: "text-muted-foreground font-medium", "Initial structure:" }
                                    for (tpl_id, tpl_label) in [
                                        ("blank", "Blank Canvas"),
                                        ("blog", "Blog Platform"),
                                        ("ecommerce", "E-Commerce"),
                                        ("auth", "Auth & RBAC"),
                                    ] {
                                        button {
                                            r#type: "button",
                                            class: if picker_template() == tpl_id {
                                                "px-2.5 py-1 rounded-lg bg-primary text-primary-foreground font-medium cursor-pointer"
                                            } else {
                                                "px-2.5 py-1 rounded-lg bg-muted/60 text-muted-foreground hover:text-foreground cursor-pointer"
                                            },
                                            onclick: move |_| picker_template.set(tpl_id.to_string()),
                                            "{tpl_label}"
                                        }
                                    }
                                }

                                // 3 Database Engine Cards
                                div { class: "grid grid-cols-1 md:grid-cols-3 gap-3",
                                    for (eng, subtitle, details) in [
                                        (
                                            DbEngine::Sql,
                                            "Relational SQL / SQLite",
                                            "INTEGER / TEXT keys, AUTO_INCREMENT, CHECK, FOREIGN KEY with ON DELETE / ON UPDATE."
                                        ),
                                        (
                                            DbEngine::Postgres,
                                            "PostgreSQL",
                                            "UUID (gen_random_uuid), IDENTITY, TIMESTAMPTZ, JSONB, TEXT[], and strict FK constraints."
                                        ),
                                        (
                                            DbEngine::MongoDb,
                                            "MongoDB (Mongoose)",
                                            "Collections with _id ObjectId, Schema.Types.ObjectId refs, unique/index, and timestamps."
                                        ),
                                    ] {
                                        button {
                                            r#type: "button",
                                            class: if schema.engine == eng {
                                                "text-left rounded-xl border-2 border-primary bg-primary/8 p-4 space-y-2 transition-all cursor-pointer"
                                            } else {
                                                "text-left rounded-xl border border-border bg-background/60 hover:border-primary/50 hover:bg-accent/40 p-4 space-y-2 transition-all cursor-pointer"
                                            },
                                            onclick: move |_| {
                                                let mut next = match picker_template().as_str() {
                                                    "ecommerce" => DbSchemaDocument::starter_ecommerce(eng),
                                                    "auth" => DbSchemaDocument::starter_auth(eng),
                                                    "blank" => DbSchemaDocument {
                                                        name: "new_schema".to_string(),
                                                        engine: eng,
                                                        tables: Vec::new(),
                                                    },
                                                    _ => DbSchemaDocument::starter_blog(),
                                                };
                                                adapt_schema_for_engine(&mut next, eng);
                                                let next_code = next.generate_code();
                                                state.db_schema.set(next);
                                                code_text.set(next_code);
                                                diagnostics.set(Vec::new());
                                                selected_table_idx.set(None);
                                                pan_x.set(24.0);
                                                pan_y.set(24.0);
                                                zoom.set(1.0);
                                                engine_picker_open.set(false);
                                            },
                                            div { class: "flex items-center justify-between",
                                                span { class: "text-sm font-semibold text-foreground", "{eng.label()}" }
                                                if schema.engine == eng {
                                                    span { class: "rounded-full bg-primary/20 px-2 py-0.5 text-[10px] font-medium text-primary",
                                                        "Active"
                                                    }
                                                }
                                            }
                                            div { class: "text-[11px] font-medium text-primary/90", "{subtitle}" }
                                            p { class: "text-[11px] text-muted-foreground leading-relaxed", "{details}" }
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

#[cfg(test)]
mod tests {
    use super::{
        adapt_schema_for_engine, delete_connection_in_schema, delete_table_in_schema,
        rename_column_in_schema, rename_table_in_schema, reverse_connection_in_schema,
    };
    use orynthia_core::db_builder::{DbEngine, DbSchemaDocument};

    #[test]
    fn rename_and_delete_propagate_to_foreign_keys() {
        let mut schema = DbSchemaDocument::starter_blog();
        rename_table_in_schema(&mut schema, 0, "accounts".to_string());
        assert_eq!(schema.tables[1].columns[1].ref_table.as_deref(), Some("accounts"));

        rename_column_in_schema(&mut schema, 0, 0, "account_id".to_string());
        assert_eq!(schema.tables[1].columns[1].ref_column.as_deref(), Some("account_id"));

        delete_table_in_schema(&mut schema, 0);
        assert!(schema.tables[0].columns[1].ref_table.is_none());
    }

    #[test]
    fn reverse_delete_and_adapt_engine_work_cleanly() {
        let mut schema = DbSchemaDocument::starter_blog();
        assert!(reverse_connection_in_schema(&mut schema, 1, 1));
        assert!(schema.tables[0]
            .columns
            .iter()
            .any(|c| c.ref_table.as_deref() == Some("posts")));

        let fk_idx = schema.tables[0]
            .columns
            .iter()
            .position(|c| c.ref_table.as_deref() == Some("posts"))
            .unwrap();
        assert!(delete_connection_in_schema(&mut schema, 0, fk_idx));
        assert!(schema.tables[0].columns[fk_idx].ref_table.is_none());

        adapt_schema_for_engine(&mut schema, DbEngine::MongoDb);
        assert_eq!(schema.tables[0].columns[0].name, "_id");
    }
}
