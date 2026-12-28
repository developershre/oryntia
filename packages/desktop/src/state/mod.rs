//! Application state split cleanly into UI/component state (`types`, `workspace`)
//! and domain/business logic (`vault_ops`, `editor_ops`, `document_ops`, `assistant_ops`, `persistence`).

mod assistant_ops;
mod document_ops;
mod editor_ops;
mod persistence;
mod template_ops;
mod types;
mod vault_ops;
mod workspace;

pub use persistence::{open_app_settings_db, webview_data_dir};
#[allow(unused_imports)]
pub use template_ops::{TemplateContext, TemplateEntry, TemplateMode};
pub use types::*;
pub use workspace::*;
