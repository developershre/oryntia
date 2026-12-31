use orynthia_core::db_builder::{
    DbColumn, DbEngine, DbSchemaDocument, DbTable, ERD_PALETTE, FieldType,
};

pub(super) const TABLE_CARD_W: f64 = 336.0;
pub(super) const TABLE_HEADER_H: f64 = 38.0;
pub(super) const TABLE_ROW_H: f64 = 28.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum RelationCardinality {
    OneToMany,
    OneToOne,
    ManyToMany,
}

#[derive(Clone, Copy)]
pub(super) struct PendingConnection {
    pub(super) src_table: usize,
    pub(super) src_col: Option<usize>,
    pub(super) start_wx: f64,
    pub(super) start_wy: f64,
    pub(super) start_mx: f64,
    pub(super) start_my: f64,
    pub(super) cur_wx: f64,
    pub(super) cur_wy: f64,
}

pub(super) fn unique_table_name(schema: &DbSchemaDocument, base: &str) -> String {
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

pub(super) fn next_free_table_pos(schema: &DbSchemaDocument) -> (f64, f64) {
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

pub(super) fn create_table_from_preset(schema: &mut DbSchemaDocument, preset: &str) -> usize {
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

pub(super) fn connect_tables_in_schema(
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

pub(super) fn create_many_to_many_junction(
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

pub(super) fn adapt_schema_for_engine(schema: &mut DbSchemaDocument, target: DbEngine) {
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

pub(super) fn reverse_connection_in_schema(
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

pub(super) fn delete_connection_in_schema(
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

pub(super) fn rename_table_in_schema(schema: &mut DbSchemaDocument, t_idx: usize, new_name: String) {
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

pub(super) fn rename_column_in_schema(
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

pub(super) fn delete_table_in_schema(schema: &mut DbSchemaDocument, t_idx: usize) {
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

pub(super) fn connect_with_cardinality(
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
