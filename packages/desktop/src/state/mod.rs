//! Application state split cleanly into UI/component state (	ypes, workspace)
//! and domain/business logic (ault_ops, editor_ops, document_ops, ssistant_ops, persistence).

mod assistant_ops;
mod document_ops;
mod editor_ops;
mod persistence;
mod types;
mod vault_ops;
mod workspace;

pub use persistence::{open_app_settings_db, webview_data_dir};
pub use types::*;
pub use workspace::*;