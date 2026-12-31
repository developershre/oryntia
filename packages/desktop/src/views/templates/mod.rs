mod canvas_templates;
mod db_templates;
mod note_templates;
mod thumbnails;

use std::path::PathBuf;

use dioxus::prelude::*;
use orynthia_core::canvas::CanvasDocument;
use orynthia_core::db_builder::DbSchemaDocument;
use orynthia_core::DocumentKind;
use ui::components::ui::badge::{Badge, BadgeVariant};
use ui::components::ui::button::{Button, ButtonSize, ButtonVariant};
use ui::components::ui::dialog::{
    Dialog, DialogContent, DialogDescription, DialogOverlay, DialogTitle, DismissBehavior,
};
use ui::components::ui::input::{Input, InputSize};
use ui::icons::{
    ArrowLeftIcon, CloseIcon, CopyIcon, FilePlusIcon, PencilIcon, PlusIcon, SearchIcon,
};

use crate::components::{CanvasPreviewSurface, DbSchemaPreviewSurface, MarkdownPreviewSurface};
use crate::state::{ActivePage, WorkspaceState};

use self::canvas_templates::builtin_canvas_templates;
use self::db_templates::builtin_db_templates;
use self::note_templates::BUILTIN_NOTE_TEMPLATES;
use self::thumbnails::{render_thumbnail, template_kind_icon};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TemplateKind {
    Note,
    Canvas,
    Database,
}

impl TemplateKind {
    const fn label(self) -> &'static str {
        match self {
            Self::Note => "Note",
            Self::Canvas => "Canvas",
            Self::Database => "Database",
        }
    }

    const fn ext(self) -> &'static str {
        match self {
            Self::Note => "md",
            Self::Canvas => "canvas",
            Self::Database => "dbschema",
        }
    }
}

#[derive(Clone, PartialEq)]
pub(super) struct TemplateEntry {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) category: &'static str,
    pub(super) filename: String,
    pub(super) kind: TemplateKind,
    pub(super) rel_path: Option<PathBuf>,
    pub(super) content: String,
    pub(super) is_builtin: bool,
    pub(super) is_blank: bool,
}


fn list_vault_all_templates(root: &std::path::Path, folder: &str) -> Vec<TemplateEntry> {
    let dir = root.join(folder);
    if !dir.is_dir() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut stack = vec![dir.clone()];
    while let Some(cur) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&cur) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            if !p.is_file() {
                continue;
            }
            let ext = p
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            let kind = match ext.as_str() {
                "md" => TemplateKind::Note,
                "canvas" => TemplateKind::Canvas,
                "dbschema" | "erd" => TemplateKind::Database,
                _ => continue,
            };
            let Ok(rel) = p.strip_prefix(root) else {
                continue;
            };
            let rel_str = rel.to_string_lossy().replace('\\', "/");
            let name = p
                .strip_prefix(&dir)
                .ok()
                .and_then(|r| r.with_extension("").to_str().map(|s| s.replace('\\', "/")))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| {
                    p.file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Template")
                        .to_string()
                });
            let content = std::fs::read_to_string(&p).unwrap_or_default();
            out.push(TemplateEntry {
                id: format!("vault:{rel_str}"),
                name,
                category: "Vault",
                filename: rel_str,
                kind,
                rel_path: Some(rel.to_path_buf()),
                content,
                is_builtin: false,
                is_blank: false,
            });
        }
    }
    out.sort_by_key(|a| a.name.to_ascii_lowercase());
    out
}

/// Word/Office-inspired visual template gallery page:
/// - Top row: Blank documents (Blank Note, Blank Canvas, Blank Database) + custom Vault templates
/// - Search bar + "Suggested searches:" category links (All, Notes, Canvas, Database, Productivity, Meetings, Projects, Architecture, Vault)
/// - Visual thumbnail gallery grid (rendered previews, never raw Markdown/JSON)
/// - Clicking a card opens a full rendered preview & creation dialog
#[component]
pub fn TemplatesView() -> Element {
    let mut state = use_context::<WorkspaceState>();
    let mut query = use_signal(String::new);
    let mut active_filter = use_signal(|| "All".to_string());
    let mut modal_entry = use_signal(|| Option::<TemplateEntry>::None);
    let mut new_title = use_signal(String::new);

    let folder = state.configured_templates_folder();
    let dark = (state.dark_mode)();

    let catalog_memo = use_memo(move || {
        let f = state.configured_templates_folder();
        let vault_root = (state.vault)().map(|v| v.root_path);
        let _tree_rev = (state.vault_tree)().len();

        let vault_entries: Vec<TemplateEntry> = if let Some(ref root) = vault_root {
            list_vault_all_templates(root, &f)
        } else {
            Vec::new()
        };

        let blank_entries = vec![
            TemplateEntry {
                id: "blank:note".to_string(),
                name: "Blank note".to_string(),
                category: "Productivity",
                filename: "Untitled.md".to_string(),
                kind: TemplateKind::Note,
                rel_path: None,
                content: String::new(),
                is_builtin: true,
                is_blank: true,
            },
            TemplateEntry {
                id: "blank:canvas".to_string(),
                name: "Blank canvas".to_string(),
                category: "Productivity",
                filename: "Untitled.canvas".to_string(),
                kind: TemplateKind::Canvas,
                rel_path: None,
                content: String::new(),
                is_builtin: true,
                is_blank: true,
            },
            TemplateEntry {
                id: "blank:db".to_string(),
                name: "Blank database".to_string(),
                category: "Architecture",
                filename: "Untitled.dbschema".to_string(),
                kind: TemplateKind::Database,
                rel_path: None,
                content: String::new(),
                is_builtin: true,
                is_blank: true,
            },
        ];

        let mut gallery_entries: Vec<TemplateEntry> = vault_entries.clone();
        for (name, category, filename, content) in BUILTIN_NOTE_TEMPLATES {
            if !vault_entries
                .iter()
                .any(|e| e.kind == TemplateKind::Note && e.name.eq_ignore_ascii_case(name))
            {
                gallery_entries.push(TemplateEntry {
                    id: format!("builtin:note:{name}"),
                    name: name.to_string(),
                    category,
                    filename: format!("{f}/{filename}"),
                    kind: TemplateKind::Note,
                    rel_path: None,
                    content: content.to_string(),
                    is_builtin: true,
                    is_blank: false,
                });
            }
        }
        for entry in builtin_canvas_templates(&f) {
            if !vault_entries
                .iter()
                .any(|e| e.kind == TemplateKind::Canvas && e.name.eq_ignore_ascii_case(&entry.name))
            {
                gallery_entries.push(entry);
            }
        }
        for entry in builtin_db_templates(&f) {
            if !vault_entries
                .iter()
                .any(|e| e.kind == TemplateKind::Database && e.name.eq_ignore_ascii_case(&entry.name))
            {
                gallery_entries.push(entry);
            }
        }
        (blank_entries, gallery_entries)
    });
    let (blank_entries, gallery_entries) = catalog_memo();

    let total_count = gallery_entries.len();
    let q = query().trim().to_ascii_lowercase();
    let f = active_filter();
    let filtered_gallery: Vec<TemplateEntry> = gallery_entries
        .into_iter()
        .filter(|e| match f.as_str() {
            "All" => true,
            "Notes" => e.kind == TemplateKind::Note,
            "Canvas" => e.kind == TemplateKind::Canvas,
            "Database" => e.kind == TemplateKind::Database,
            "Vault" => !e.is_builtin,
            other => e.category.eq_ignore_ascii_case(other),
        })
        .filter(|e| {
            q.is_empty()
                || e.name.to_ascii_lowercase().contains(&q)
                || e.category.to_ascii_lowercase().contains(&q)
                || e.kind.label().to_ascii_lowercase().contains(&q)
                || e.filename.to_ascii_lowercase().contains(&q)
        })
        .collect();

    let has_active_note = (state.active_note_path)().is_some() && (state.active_doc_editable)();
    let suggested = [
        "All",
        "Notes",
        "Canvas",
        "Database",
        "Productivity",
        "Meetings",
        "Projects",
        "Architecture",
        "Engineering",
        "Learning",
        "Personal",
        "Vault",
    ];

    rsx! {
        div { class: "flex-1 flex flex-col min-w-0 min-h-0 bg-background overflow-hidden",
            // Refined Top Bar
            div { class: "h-12 shrink-0 border-b border-border/70 px-6 flex items-center justify-between gap-4 bg-card/20",
                div { class: "flex items-center gap-3 min-w-0",
                    Button {
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Sm,
                        class: "h-8 px-2.5 text-xs gap-1.5",
                        onclick: move |_| state.active_page.set(ActivePage::Workspace),
                        ArrowLeftIcon { size: 14 }
                        "Back"
                    }
                    div { class: "h-4 w-px bg-border/80" }
                    div { class: "flex items-center gap-2 min-w-0",
                        CopyIcon { size: 15, class: "text-primary shrink-0" }
                        h1 { class: "text-sm font-semibold tracking-tight text-foreground truncate",
                            "Templates"
                        }
                        span { class: "text-[11px] text-muted-foreground hidden sm:inline",
                            "· {total_count} available"
                        }
                    }
                }
                Button {
                    variant: ButtonVariant::Outline,
                    size: ButtonSize::Sm,
                    class: "h-7 px-2.5 text-xs gap-1.5",
                    onclick: move |_| {
                        if state.ensure_workspace() {
                            if let Some(info) = (state.vault)() {
                                let dir = info.root_path.join(&folder);
                                let _ = std::fs::create_dir_all(&dir);
                                let mut name = "New Template".to_string();
                                let mut idx = 1usize;
                                while dir.join(format!("{name}.md")).exists() {
                                    name = format!("New Template {idx}");
                                    idx += 1;
                                }
                                let target = dir.join(format!("{name}.md"));
                                let starter = "---\ntitle: {{title}}\ncreated: {{date}}\ntags: []\n---\n\n# {{title}}\n\n";
                                if std::fs::write(&target, starter).is_ok() {
                                    if let Ok(rel) = target.strip_prefix(&info.root_path) {
                                        let rel_buf = rel.to_path_buf();
                                        if let Some(database) = (state.db)() {
                                            let _ = database.index_document(
                                                &rel_buf,
                                                DocumentKind::Markdown,
                                                starter,
                                            );
                                        }
                                        state.refresh_tree();
                                        state.open_note(rel_buf);
                                        state.active_page.set(ActivePage::Workspace);
                                    }
                                }
                            }
                        }
                    },
                    PlusIcon { size: 12 }
                    "New Template"
                }
            }

            // Scrollable Word-style Gallery Body
            div { class: "flex-1 min-h-0 overflow-y-auto px-8 py-7",
                div { class: "max-w-6xl mx-auto space-y-7",
                    // Top Row: Start Blank
                    div { class: "space-y-3 pb-7 border-b border-border/60",
                        div { class: "text-[11px] font-semibold uppercase tracking-wider text-muted-foreground",
                            "Start Blank"
                        }
                        div { class: "flex flex-wrap items-start gap-5",
                            for entry in blank_entries {
                                {
                                    let kind = entry.kind;
                                    rsx! {
                                        button {
                                            r#type: "button",
                                            class: "group w-36 flex flex-col items-center gap-2 text-center cursor-pointer",
                                            onclick: move |_| {
                                                let ok = match kind {
                                                    TemplateKind::Note => state.create_untitled_note(),
                                                    TemplateKind::Canvas => state.create_untitled_canvas(),
                                                    TemplateKind::Database => state.create_untitled_db_schema(),
                                                };
                                                if ok {
                                                    state.active_page.set(ActivePage::Workspace);
                                                }
                                            },
                                            div { class: "w-36 h-44 rounded-lg border border-border/80 bg-card/60 shadow-xs group-hover:border-primary/60 group-hover:shadow-md group-hover:-translate-y-0.5 transition-all duration-150 flex flex-col items-center justify-center p-3 overflow-hidden relative",
                                                { render_thumbnail(&entry, dark) }
                                            }
                                            span { class: "text-xs font-medium text-foreground/90 group-hover:text-primary transition-colors truncate w-full",
                                                "{entry.name}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Search Bar & Filter Pills Row
                    div { class: "space-y-3",
                        div { class: "relative max-w-md",
                            SearchIcon {
                                size: 14,
                                class: "absolute left-3 top-1/2 -translate-y-1/2 text-muted-foreground pointer-events-none",
                            }
                            Input {
                                size: InputSize::Sm,
                                placeholder: "Search templates by name, type, or category...",
                                class: "h-9 pl-9 pr-8 text-xs bg-card/70",
                                value: query(),
                                on_value_change: move |v| query.set(v),
                            }
                            if !query().is_empty() {
                                button {
                                    r#type: "button",
                                    title: "Clear search",
                                    class: "absolute right-2.5 top-1/2 -translate-y-1/2 h-5 w-5 rounded inline-flex items-center justify-center text-muted-foreground hover:text-foreground hover:bg-muted cursor-pointer",
                                    onclick: move |_| query.set(String::new()),
                                    CloseIcon { size: 12 }
                                }
                            }
                        }

                        div { class: "flex items-center flex-wrap gap-1.5 text-xs",
                            span { class: "text-[11px] font-medium text-muted-foreground mr-1", "Filter:" }
                            for item in suggested {
                                {
                                    let is_act = active_filter() == item;
                                    let item_str = item.to_string();
                                    rsx! {
                                        button {
                                            r#type: "button",
                                            class: if is_act {
                                                "px-2.5 py-1 rounded-full text-[11px] font-medium bg-primary text-primary-foreground cursor-pointer transition-colors"
                                            } else {
                                                "px-2.5 py-1 rounded-full text-[11px] font-medium bg-muted/50 text-muted-foreground hover:text-foreground hover:bg-muted cursor-pointer transition-colors"
                                            },
                                            onclick: move |_| active_filter.set(item_str.clone()),
                                            "{item}"
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Template Thumbnail Gallery Grid
                    if filtered_gallery.is_empty() {
                        div { class: "py-14 rounded-xl border border-dashed border-border/70 bg-card/20 text-center space-y-2.5",
                            p { class: "text-xs text-muted-foreground",
                                "No templates match \"{query()}\" in {active_filter()}."
                            }
                            Button {
                                variant: ButtonVariant::Outline,
                                size: ButtonSize::Sm,
                                class: "h-7 px-3 text-xs",
                                onclick: move |_| {
                                    query.set(String::new());
                                    active_filter.set("All".to_string());
                                },
                                "Show all templates"
                            }
                        }
                    } else {
                        div { class: "grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4 pt-1",
                            for entry in filtered_gallery {
                                {
                                    let click_entry = entry.clone();
                                    let icon_badge_cls = match entry.kind {
                                        TemplateKind::Note => "bg-primary/10 text-primary",
                                        TemplateKind::Canvas => "bg-emerald-500/10 text-emerald-500",
                                        TemplateKind::Database => "bg-sky-500/10 text-sky-500",
                                    };
                                    rsx! {
                                        button {
                                            r#type: "button",
                                            class: "group flex flex-col justify-between gap-4 p-5 min-h-44 rounded-xl border border-border/70 bg-card/60 hover:bg-card hover:border-primary/50 hover:shadow-xs transition-all duration-150 text-left cursor-pointer min-w-0",
                                            onclick: move |_| {
                                                new_title.set(String::new());
                                                modal_entry.set(Some(click_entry.clone()));
                                            },
                                            div { class: "flex items-center justify-between gap-2 w-full",
                                                div { class: "flex items-center gap-2 min-w-0",
                                                    div { class: "h-7 w-7 rounded-lg {icon_badge_cls} flex items-center justify-center shrink-0",
                                                        { template_kind_icon(entry.kind) }
                                                    }
                                                    span { class: "text-[11px] font-medium text-muted-foreground",
                                                        "{entry.kind.label()}"
                                                    }
                                                }
                                                if !entry.is_builtin {
                                                    span { class: "px-2 py-0.5 rounded-full bg-primary/10 text-primary text-[10px] font-medium shrink-0",
                                                        "Vault"
                                                    }
                                                } else {
                                                    span { class: "px-2 py-0.5 rounded-full bg-muted text-muted-foreground text-[10px] font-medium shrink-0",
                                                        "{entry.category}"
                                                    }
                                                }
                                            }
                                            div { class: "space-y-1.5 min-w-0 w-full",
                                                h3 { class: "text-sm font-semibold text-foreground group-hover:text-primary transition-colors truncate",
                                                    "{entry.name}"
                                                }
                                                { render_thumbnail(&entry, dark) }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Full Preview & Create Dialog when user clicks a template card
            Dialog {
                open: modal_entry().is_some(),
                on_open_change: move |open: bool| {
                    if !open {
                        modal_entry.set(None);
                        new_title.set(String::new());
                    }
                },
                DialogOverlay {
                    dismiss: DismissBehavior {
                        escape_key: true,
                        outside_pointer: true,
                        focus_outside: false,
                    },
                }
                DialogContent { class: "max-w-2xl h-[calc(100vh-4rem)] overflow-hidden",
                    if let Some(entry) = modal_entry() {
                        {
                            let entry_name = entry.name.clone();
                            let entry_content = entry.content.clone();
                            let entry_rel = entry.rel_path.clone();
                            let entry_is_builtin = entry.is_builtin;
                            let entry_filename = entry.filename.clone();
                            let entry_kind = entry.kind;

                            let title_for_preview = if new_title().trim().is_empty() {
                                entry_name.clone()
                            } else {
                                new_title().trim().to_string()
                            };

                            let name_for_create = entry_name.clone();
                            let content_for_create = entry_content.clone();
                            let content_for_insert = entry_content.clone();
                            let content_for_save = entry_content.clone();
                            let name_for_save = entry_name.clone();

                            let create_label = match entry_kind {
                                TemplateKind::Note => "Create Note",
                                TemplateKind::Canvas => "Create Canvas",
                                TemplateKind::Database => "Create Database",
                            };

                            rsx! {
                                div { class: "flex items-start justify-between gap-4",
                                    div { class: "space-y-1",
                                        DialogTitle { "{entry_name}" }
                                        DialogDescription { "{entry.kind.label()} template · {entry_filename}" }
                                    }
                                    Badge { variant: BadgeVariant::Secondary, class: "text-[10px] shrink-0",
                                        "{entry.category}"
                                    }
                                }

                                div { class: "h-[60vh] min-h-96 max-h-[620px] overflow-hidden rounded-lg border border-border bg-muted/20 my-2 flex flex-col",
                                    match entry_kind {
                                        TemplateKind::Note => {
                                            let preview_text = entry_content
                                                .replace("{{title}}", &title_for_preview)
                                                .replace("{{date}}", "2026-12-29")
                                                .replace("{{time}}", "09:45");
                                            rsx! {
                                                MarkdownPreviewSurface {
                                                    content: preview_text,
                                                    font_size: (state.editor_font_size)().min(15),
                                                }
                                            }
                                        }
                                        TemplateKind::Canvas => {
                                            let doc = CanvasDocument::from_json(&entry_content);
                                            rsx! {
                                                CanvasPreviewSurface {
                                                    doc,
                                                    dark,
                                                    interactive: true,
                                                    height_class: "h-full".to_string(),
                                                }
                                            }
                                        }
                                        TemplateKind::Database => {
                                            let schema = DbSchemaDocument::from_json(&entry_content);
                                            rsx! {
                                                DbSchemaPreviewSurface {
                                                    schema,
                                                    dark,
                                                    interactive: true,
                                                    height_class: "h-full".to_string(),
                                                }
                                            }
                                        }
                                    }
                                }

                                div { class: "flex flex-wrap items-center justify-between gap-2 pt-1",
                                    Input {
                                        size: InputSize::Sm,
                                        placeholder: "Title (defaults to {entry_name})...",
                                        class: "h-8 flex-1 min-w-44 px-3 text-xs",
                                        value: new_title(),
                                        on_value_change: move |v| new_title.set(v),
                                    }

                                    div { class: "flex items-center flex-wrap gap-2",
                                        if let Some(rel) = entry_rel {
                                            Button {
                                                variant: ButtonVariant::Ghost,
                                                size: ButtonSize::Sm,
                                                class: "h-8 px-2.5 text-xs gap-1",
                                                onclick: move |_| {
                                                    modal_entry.set(None);
                                                    state.open_note(rel.clone());
                                                    state.active_page.set(ActivePage::Workspace);
                                                },
                                                PencilIcon { size: 12 }
                                                "Edit"
                                            }
                                        } else if entry_is_builtin {
                                            Button {
                                                variant: ButtonVariant::Ghost,
                                                size: ButtonSize::Sm,
                                                class: "h-8 px-2.5 text-xs gap-1",
                                                onclick: move |_| {
                                                    if state.ensure_workspace() {
                                                        if let Some(info) = (state.vault)() {
                                                            let dir = info.root_path.join(state.configured_templates_folder());
                                                            let _ = std::fs::create_dir_all(&dir);
                                                            let target = dir.join(format!("{name_for_save}.{}", entry_kind.ext()));
                                                            if std::fs::write(&target, &content_for_save).is_ok() {
                                                                if let Ok(rel) = target.strip_prefix(&info.root_path) {
                                                                    let rel_buf = rel.to_path_buf();
                                                                    if let Some(database) = (state.db)() {
                                                                        let doc_k = if entry_kind == TemplateKind::Canvas {
                                                                            DocumentKind::Canvas
                                                                        } else {
                                                                            DocumentKind::Markdown
                                                                        };
                                                                        let _ = database.index_document(
                                                                            &rel_buf,
                                                                            doc_k,
                                                                            &content_for_save,
                                                                        );
                                                                    }
                                                                    modal_entry.set(None);
                                                                    state.refresh_tree();
                                                                    state.open_note(rel_buf);
                                                                    state.active_page.set(ActivePage::Workspace);
                                                                }
                                                            }
                                                        }
                                                    }
                                                },
                                                PencilIcon { size: 12 }
                                                "Save & Edit"
                                            }
                                        }

                                        if entry_kind == TemplateKind::Note && has_active_note {
                                            Button {
                                                variant: ButtonVariant::Outline,
                                                size: ButtonSize::Sm,
                                                class: "h-8 px-3 text-xs gap-1.5",
                                                onclick: move |_| {
                                                    state.insert_template_content(&content_for_insert);
                                                    modal_entry.set(None);
                                                    state.active_page.set(ActivePage::Workspace);
                                                },
                                                CopyIcon { size: 12 }
                                                "Insert"
                                            }
                                        }

                                        Button {
                                            variant: ButtonVariant::Primary,
                                            size: ButtonSize::Sm,
                                            class: "h-8 px-3 text-xs gap-1.5",
                                            onclick: move |_| {
                                                let custom = new_title();
                                                let title_opt = if custom.trim().is_empty() {
                                                    None
                                                } else {
                                                    Some(custom)
                                                };
                                                let ok = match entry_kind {
                                                    TemplateKind::Note => state.create_note_from_template_content(
                                                        &name_for_create,
                                                        &content_for_create,
                                                        title_opt,
                                                    ),
                                                    TemplateKind::Canvas => state.create_canvas_from_template_content(
                                                        &name_for_create,
                                                        &content_for_create,
                                                        title_opt,
                                                    ),
                                                    TemplateKind::Database => state.create_db_schema_from_template_content(
                                                        &name_for_create,
                                                        &content_for_create,
                                                        title_opt,
                                                    ),
                                                };
                                                if ok {
                                                    modal_entry.set(None);
                                                    new_title.set(String::new());
                                                    state.active_page.set(ActivePage::Workspace);
                                                }
                                            },
                                            FilePlusIcon { size: 12 }
                                            "{create_label}"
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
