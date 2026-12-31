use dioxus::prelude::*;
use orynthia_core::canvas::CanvasDocument;
use orynthia_core::db_builder::DbSchemaDocument;
use ui::icons::{CodeIcon, FilePlusIcon, NetworkIcon};

use crate::components::{CanvasPreviewSurface, DbSchemaPreviewSurface, MarkdownPreviewSurface};

use super::{TemplateEntry, TemplateKind};

pub(super) fn render_thumbnail(entry: &TemplateEntry, dark: bool) -> Element {
    if entry.is_blank {
        let desc = match entry.kind {
            TemplateKind::Note => "Start with a clean, empty Markdown document.",
            TemplateKind::Canvas => "Open a blank infinite board for freeform thinking.",
            TemplateKind::Database => "Design a new SQL, PostgreSQL, or MongoDB schema from scratch.",
        };
        return rsx! {
            div { class: "h-56 w-full rounded-lg border border-dashed border-border/60 bg-muted/15 flex flex-col items-center justify-center gap-2.5 px-4 text-center pointer-events-none select-none mt-1",
                div { class: "h-10 w-10 rounded-xl bg-muted/60 text-muted-foreground flex items-center justify-center",
                    { template_kind_icon(entry.kind) }
                }
                p { class: "text-xs text-muted-foreground leading-relaxed", "{desc}" }
            }
        };
    }

    match entry.kind {
        TemplateKind::Note => {
            let preview_text = entry
                .content
                .replace("{{title}}", &entry.name)
                .replace("{{date}}", "2026-12-29")
                .replace("{{time}}", "09:45");
            rsx! {
                div { class: "h-56 w-full rounded-lg border border-border/50 bg-background/70 overflow-hidden pointer-events-none select-none relative mt-1",
                    div { class: "origin-top-left scale-[0.78] w-[128.2%] h-[128.2%] overflow-hidden",
                        MarkdownPreviewSurface {
                            content: preview_text,
                            font_size: 13,
                        }
                    }
                }
            }
        }
        TemplateKind::Canvas => {
            let doc = CanvasDocument::from_json(&entry.content);
            rsx! {
                div { class: "h-56 w-full rounded-lg border border-border/50 bg-muted/20 overflow-hidden pointer-events-none select-none mt-1",
                    CanvasPreviewSurface {
                        doc,
                        dark,
                        interactive: false,
                        height_class: "h-full".to_string(),
                    }
                }
            }
        }
        TemplateKind::Database => {
            let schema = DbSchemaDocument::from_json(&entry.content);
            rsx! {
                div { class: "h-56 w-full rounded-lg border border-border/50 bg-muted/20 overflow-hidden pointer-events-none select-none mt-1",
                    DbSchemaPreviewSurface {
                        schema,
                        dark,
                        interactive: false,
                        height_class: "h-full".to_string(),
                    }
                }
            }
        }
    }
}

pub(super) fn template_kind_icon(kind: TemplateKind) -> Element {
    match kind {
        TemplateKind::Note => rsx! { FilePlusIcon { size: 14 } },
        TemplateKind::Canvas => rsx! { NetworkIcon { size: 14 } },
        TemplateKind::Database => rsx! { CodeIcon { size: 14 } },
    }
}
