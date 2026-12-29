use dioxus::desktop::use_window;
use dioxus::prelude::*;
use orynthia_core::DocumentKind;
use ui::components::ui::badge::{Badge, BadgeVariant};
use ui::components::ui::breadcrumb::{
    Breadcrumb, BreadcrumbItem, BreadcrumbList, BreadcrumbPage,
};
use ui::components::ui::button::{button_class, Button, ButtonSize, ButtonVariant};
use ui::components::ui::context_menu::{
    ContextMenu, ContextMenuContent, ContextMenuItem, ContextMenuSeparator, ContextMenuShortcut,
    ContextMenuTrigger,
};
use ui::components::ui::density::use_density;
use ui::components::ui::dropdown::{
    Dropdown, DropdownContent, DropdownItem, DropdownLabel, DropdownSeparator, DropdownTrigger,
};
use ui::components::ui::kbd::Kbd;
use ui::components::ui::overlay::{OverlayAlign, OverlaySide};
use ui::icons::{
    ArrowDiagonalIcon, ArrowLeftIcon, ArrowRightIcon, BookOpenIcon, ChevronDownIcon,
    ChevronRightIcon, CloseIcon, CodeIcon, ColumnsIcon, CopyIcon, FilePlusIcon, FolderOpenIcon,
    LinkIcon, MoreVerticalIcon, NetworkIcon, PencilIcon, PlusIcon, SearchIcon, SettingsIcon,
    SparklesIcon, StarIcon, TrashIcon,
};

use crate::components::{DocumentView, LeftSidebar, RightSidebar};
use crate::i18n::strings;
use crate::keybindings::ShortcutAction;
use crate::state::{ActivePage, EditorMode, LeftPanel, RightPanel, TemplateMode, WorkspaceState};
use crate::views::{open_settings_window, AssistantView, CanvasView, DbBuilderView, GraphView};

/// Primary Obsidian-inspired Orynthia workspace view.
#[component]
pub fn Home() -> Element {
    let mut state = use_context::<WorkspaceState>();
    let window = use_window();
    let win_settings = window.clone();
    let page = (state.active_page)();
    let mode = (state.editor_mode)();
    let active_note = (state.active_note_path)();
    let doc_kind = (state.active_doc_kind)();
    let editable = (state.active_doc_editable)();
    let vault = (state.vault)();

    let mut tracked_title_path = use_signal(|| Option::<std::path::PathBuf>::None);
    let mut title_draft = use_signal(String::new);
    let mut note_menu_open = use_signal(|| false);
    let tr = strings((state.language)());
    let kb = (state.keybindings)();

    if tracked_title_path() != active_note {
        tracked_title_path.set(active_note.clone());
        let stem = active_note
            .as_ref()
            .and_then(|p| p.file_stem().or_else(|| p.file_name()))
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        title_draft.set(stem);
    }

    let can_go_prev = state.can_go_back();
    let can_go_next = state.can_go_forward();

    rsx! {
        div { class: "flex-1 flex min-h-0 overflow-hidden",
            if (state.left_sidebar_open)() {
                LeftSidebar {}
            }

            // Center Workspace (with custom ContextMenu)
            ContextMenu {
                ContextMenuTrigger { class: "flex-1 flex flex-col min-w-0 min-h-0 overflow-hidden bg-background",
                    match page {
                    ActivePage::Graph => rsx! { GraphView {} },
                    ActivePage::Canvas => rsx! { CanvasView {} },
                    ActivePage::Assistant => rsx! { AssistantView {} },
                    ActivePage::DbBuilder => rsx! { DbBuilderView {} },
                    ActivePage::Templates => rsx! { crate::views::TemplatesView {} },
                    ActivePage::Workspace => rsx! {
                        div { class: "flex-1 flex min-w-0 min-h-0 overflow-hidden",
                            div { class: "flex-1 flex flex-col min-w-0 min-h-0 overflow-hidden",
                                // Obsidian-style slim view header
                        div {
                            "data-print-hide": "true",
                            class: "h-12 shrink-0 px-5 bg-background flex items-center justify-between text-xs select-none",
                            div { class: "flex items-center gap-3 text-muted-foreground min-w-0",
                                div { class: "flex items-center gap-1",
                                    button {
                                        r#type: "button",
                                        disabled: !can_go_prev,
                                        title: "Navigate back",
                                        class: "h-8 w-8 rounded-lg inline-flex items-center justify-center hover:bg-muted/70 hover:text-foreground transition-colors disabled:opacity-30 cursor-pointer disabled:cursor-default",
                                        onclick: move |_| state.go_back(),
                                        ArrowLeftIcon { size: 16 }
                                    }
                                    button {
                                        r#type: "button",
                                        disabled: !can_go_next,
                                        title: "Navigate forward",
                                        class: "h-8 w-8 rounded-lg inline-flex items-center justify-center hover:bg-muted/70 hover:text-foreground transition-colors disabled:opacity-30 cursor-pointer disabled:cursor-default",
                                        onclick: move |_| state.go_forward(),
                                        ArrowRightIcon { size: 16 }
                                    }
                                }
                                if let Some(folder_txt) = active_note
                                    .as_ref()
                                    .and_then(|p| p.parent())
                                    .map(|p| p.to_string_lossy().replace('\\', "/"))
                                    .filter(|s| !s.is_empty())
                                {
                                    Breadcrumb {
                                        BreadcrumbList { class: "text-xs",
                                            BreadcrumbItem {
                                                BreadcrumbPage { class: "text-muted-foreground/80 truncate max-w-64 px-2 py-0.5 rounded-md bg-muted/40",
                                                    "{folder_txt}"
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            if let Some(rel_path_for_menu) = active_note.clone() {
                                div { class: "relative flex items-center gap-2 shrink-0",
                                    div { class: "inline-flex items-center rounded-lg bg-muted/50 p-1 gap-1",
                                        Button {
                                            variant: if mode == EditorMode::Hybrid { ButtonVariant::Secondary } else { ButtonVariant::Ghost },
                                            size: ButtonSize::Sm,
                                            class: if mode == EditorMode::Hybrid { "h-7 w-8 p-0 rounded-md bg-background text-primary shadow-xs" } else { "h-7 w-8 p-0 rounded-md text-muted-foreground" },
                                            title: "Live Preview (Reading / Hybrid)",
                                            aria_label: "Live Preview",
                                            onclick: move |_| {
                                                state.commit_block_edit();
                                                state.editor_mode.set(EditorMode::Hybrid);
                                            },
                                            BookOpenIcon { size: 15 }
                                        }
                                        if editable {
                                            Button {
                                                variant: if mode == EditorMode::Split { ButtonVariant::Secondary } else { ButtonVariant::Ghost },
                                                size: ButtonSize::Sm,
                                                class: if mode == EditorMode::Split { "h-7 w-7 p-0 rounded-md text-primary shadow-xs" } else { "h-7 w-7 p-0 rounded-md text-muted-foreground" },
                                                title: "Split View (Source + Preview)",
                                                aria_label: "Split View",
                                                onclick: move |_| {
                                                    state.commit_block_edit();
                                                    state.editor_mode.set(EditorMode::Split);
                                                },
                                                ColumnsIcon { size: 15 }
                                            }
                                            Button {
                                                variant: if mode == EditorMode::Source { ButtonVariant::Secondary } else { ButtonVariant::Ghost },
                                                size: ButtonSize::Sm,
                                                class: if mode == EditorMode::Source { "h-7 w-7 p-0 rounded-md text-primary shadow-xs" } else { "h-7 w-7 p-0 rounded-md text-muted-foreground" },
                                                title: "Source Mode",
                                                aria_label: "Source Mode",
                                                onclick: move |_| {
                                                    state.commit_block_edit();
                                                    state.editor_mode.set(EditorMode::Source);
                                                },
                                                CodeIcon { size: 15 }
                                            }
                                        }
                                    }
                                    if editable && doc_kind == DocumentKind::Markdown {
                                        {
                                            let note_rel_canvas = rel_path_for_menu.to_string_lossy().replace('\\', "/");
                                            let density = use_density();
                                            let hdr_trigger_cls = button_class(
                                                ButtonVariant::Ghost,
                                                ButtonSize::Sm,
                                                density,
                                                "h-7 px-2 text-[11px] text-muted-foreground hover:text-foreground gap-1",
                                            );
                                            let mut db_files: Vec<String> = Vec::new();
                                            let mut canvas_files: Vec<String> = Vec::new();
                                            fn collect_vault_links(
                                                nodes: &[orynthia_core::VaultNode],
                                                dbs: &mut Vec<String>,
                                                canvases: &mut Vec<String>,
                                            ) {
                                                for n in nodes {
                                                    match n {
                                                        orynthia_core::VaultNode::Note { relative_path, kind: DocumentKind::Database, .. } if dbs.len() < 64 => {
                                                            dbs.push(relative_path.to_string_lossy().replace('\\', "/"));
                                                        }
                                                        orynthia_core::VaultNode::Note { relative_path, kind: DocumentKind::Canvas, .. } if canvases.len() < 64 => {
                                                            canvases.push(relative_path.to_string_lossy().replace('\\', "/"));
                                                        }
                                                        orynthia_core::VaultNode::Folder { children, .. } => collect_vault_links(children, dbs, canvases),
                                                        _ => {}
                                                    }
                                                }
                                            }
                                            collect_vault_links(&(state.vault_tree)(), &mut db_files, &mut canvas_files);
                                            db_files.sort();
                                            canvas_files.sort();
                                            let active_db_name = (state.db_schema)().name;
                                            rsx! {
                                                div { class: "h-4 w-px bg-border/70 mx-0.5" }
                                                Dropdown {
                                                    DropdownTrigger {
                                                        class: hdr_trigger_cls.clone(),
                                                        title: "Embed Database Schema (resizable)",
                                                        LinkIcon { size: 12 }
                                                        "Schema"
                                                    }
                                                    DropdownContent {
                                                        side: OverlaySide::Bottom,
                                                        align: OverlayAlign::End,
                                                        side_offset: 6,
                                                        class: "min-w-56 p-1",
                                                        DropdownLabel { "Embed Database Schema" }
                                                        DropdownSeparator {}
                                                        DropdownItem {
                                                            class: "justify-between gap-2 text-xs",
                                                            onclick: move |_| {
                                                                state.push_note_undo();
                                                                let mut cur = (state.active_note_content)();
                                                                if !cur.is_empty() && !cur.ends_with('\n') {
                                                                    cur.push('\n');
                                                                }
                                                                cur.push_str("\n![[Schema|360]]\n");
                                                                state.active_note_content.set(cur);
                                                                state.is_dirty.set(true);
                                                                state.notify("Embedded ![[Schema|360]] in note");
                                                            },
                                                            span { class: "font-mono truncate", "{active_db_name}" }
                                                            Badge { variant: BadgeVariant::Default, class: "text-[9px] px-1 py-0 shrink-0", "Active" }
                                                        }
                                                        if !db_files.is_empty() {
                                                            DropdownSeparator {}
                                                            for dbf in db_files {
                                                                {
                                                                    let dbf_click = dbf.clone();
                                                                    rsx! {
                                                                        DropdownItem {
                                                                            class: "justify-between gap-2 text-xs",
                                                                            onclick: move |_| {
                                                                                state.push_note_undo();
                                                                                let mut cur = (state.active_note_content)();
                                                                                if !cur.is_empty() && !cur.ends_with('\n') {
                                                                                    cur.push('\n');
                                                                                }
                                                                                cur.push_str(&format!("\n![[{dbf_click}|360]]\n"));
                                                                                state.active_note_content.set(cur);
                                                                                state.is_dirty.set(true);
                                                                                state.notify(format!("Embedded ![[{dbf_click}|360]]"));
                                                                            },
                                                                            span { class: "font-mono truncate", "{dbf}" }
                                                                            Badge { variant: BadgeVariant::Secondary, class: "text-[9px] px-1 py-0 shrink-0", "DB" }
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                                Dropdown {
                                                    DropdownTrigger {
                                                        class: hdr_trigger_cls,
                                                        title: "Connect Canvas (embed or send note)",
                                                        NetworkIcon { size: 12 }
                                                        "Canvas"
                                                    }
                                                    DropdownContent {
                                                        side: OverlaySide::Bottom,
                                                        align: OverlayAlign::End,
                                                        side_offset: 6,
                                                        class: "min-w-56 p-1",
                                                        DropdownLabel { "Canvas Integration" }
                                                        DropdownSeparator {}
                                                        DropdownItem {
                                                            class: "text-xs",
                                                            onclick: move |_| {
                                                                state.add_node_to_active_canvas(
                                                                    orynthia_core::canvas::CanvasNodeKind::File {
                                                                        file: note_rel_canvas.clone(),
                                                                    },
                                                                    300.0,
                                                                    220.0,
                                                                );
                                                            },
                                                            "Send Note to Canvas"
                                                        }
                                                        if !canvas_files.is_empty() {
                                                            DropdownSeparator {}
                                                            DropdownLabel { "Embed Canvas in Note" }
                                                            for cf in canvas_files {
                                                                {
                                                                    let cf_click = cf.clone();
                                                                    rsx! {
                                                                        DropdownItem {
                                                                            class: "justify-between gap-2 text-xs",
                                                                            onclick: move |_| {
                                                                                state.push_note_undo();
                                                                                let mut cur = (state.active_note_content)();
                                                                                if !cur.is_empty() && !cur.ends_with('\n') {
                                                                                    cur.push('\n');
                                                                                }
                                                                                cur.push_str(&format!("\n![[{cf_click}|360]]\n"));
                                                                                state.active_note_content.set(cur);
                                                                                state.is_dirty.set(true);
                                                                                state.notify(format!("Embedded ![[{cf_click}|360]]"));
                                                                            },
                                                                            span { class: "font-mono truncate", "{cf}" }
                                                                            Badge { variant: BadgeVariant::Secondary, class: "text-[9px] px-1 py-0 shrink-0", "CANVAS" }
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
                                    Button {
                                        variant: if note_menu_open() { ButtonVariant::Secondary } else { ButtonVariant::Ghost },
                                        size: ButtonSize::Sm,
                                        class: "h-7 w-7 p-0",
                                        title: "More options",
                                        aria_label: "More options",
                                        onclick: move |_| note_menu_open.set(!note_menu_open()),
                                        MoreVerticalIcon { size: 15 }
                                    }

                                    if note_menu_open() {
                                        div {
                                            class: "fixed inset-0 z-30",
                                            onclick: move |_| note_menu_open.set(false),
                                        }
                                        div {
                                            class: "absolute right-0 top-9 w-56 rounded-lg border border-border bg-popover p-1 shadow-xl z-40 text-xs text-foreground",
                                            onclick: move |e| e.stop_propagation(),

                                            // View & Find
                                            button {
                                                r#type: "button",
                                                class: if mode == EditorMode::Hybrid {
                                                    "w-full flex items-center justify-between rounded-md px-2.5 py-1.5 text-left bg-accent/60 text-foreground cursor-pointer"
                                                } else {
                                                    "w-full flex items-center justify-between rounded-md px-2.5 py-1.5 text-left hover:bg-accent/70 cursor-pointer"
                                                },
                                                onclick: move |_| {
                                                    note_menu_open.set(false);
                                                    state.commit_block_edit();
                                                    state.editor_mode.set(EditorMode::Hybrid);
                                                },
                                                span { class: "flex items-center gap-2.5",
                                                    BookOpenIcon { size: 14, class: if mode == EditorMode::Hybrid { "text-primary shrink-0" } else { "text-muted-foreground shrink-0" } }
                                                    "{tr.read}"
                                                }
                                            }
                                            if editable {
                                                button {
                                                    r#type: "button",
                                                    class: if mode == EditorMode::Source {
                                                        "w-full flex items-center justify-between rounded-md px-2.5 py-1.5 text-left bg-accent/60 text-foreground cursor-pointer"
                                                    } else {
                                                        "w-full flex items-center justify-between rounded-md px-2.5 py-1.5 text-left hover:bg-accent/70 cursor-pointer"
                                                    },
                                                    onclick: move |_| {
                                                        note_menu_open.set(false);
                                                        state.commit_block_edit();
                                                        state.editor_mode.set(EditorMode::Source);
                                                    },
                                                    span { class: "flex items-center gap-2.5",
                                                        CodeIcon { size: 14, class: if mode == EditorMode::Source { "text-primary shrink-0" } else { "text-muted-foreground shrink-0" } }
                                                        "{tr.source}"
                                                    }
                                                }
                                                button {
                                                    r#type: "button",
                                                    class: if mode == EditorMode::Split {
                                                        "w-full flex items-center justify-between rounded-md px-2.5 py-1.5 text-left bg-accent/60 text-foreground cursor-pointer"
                                                    } else {
                                                        "w-full flex items-center justify-between rounded-md px-2.5 py-1.5 text-left hover:bg-accent/70 cursor-pointer"
                                                    },
                                                    onclick: move |_| {
                                                        note_menu_open.set(false);
                                                        state.commit_block_edit();
                                                        state.editor_mode.set(EditorMode::Split);
                                                    },
                                                    span { class: "flex items-center gap-2.5",
                                                        ColumnsIcon { size: 14, class: if mode == EditorMode::Split { "text-primary shrink-0" } else { "text-muted-foreground shrink-0" } }
                                                        "{tr.split_view}"
                                                    }
                                                }
                                            }
                                            button {
                                                r#type: "button",
                                                class: "w-full flex items-center justify-between rounded-md px-2.5 py-1.5 text-left hover:bg-accent/70 cursor-pointer",
                                                onclick: move |_| {
                                                    note_menu_open.set(false);
                                                    state.find_in_note_index.set(0);
                                                    state.open_find_in_note(false);
                                                },
                                                span { class: "flex items-center gap-2.5",
                                                    SearchIcon { size: 14, class: "text-muted-foreground shrink-0" }
                                                    "{tr.find_in_note}"
                                                }
                                                span { class: "text-[10px] text-muted-foreground font-mono", "{kb.get(ShortcutAction::FindInNote)}" }
                                            }

                                            div { class: "my-1 border-t border-border/60" }

                                            // Bookmark, Properties & Export
                                            {
                                                let bm_path = rel_path_for_menu.clone();
                                                let is_bm = state.is_bookmarked(&bm_path);
                                                rsx! {
                                                    button {
                                                        r#type: "button",
                                                        class: "w-full flex items-center gap-2.5 rounded-md px-2.5 py-1.5 text-left hover:bg-accent/70 cursor-pointer",
                                                        onclick: move |_| {
                                                            note_menu_open.set(false);
                                                            state.toggle_bookmark(bm_path.clone());
                                                        },
                                                        StarIcon { size: 14, class: if is_bm { "text-primary shrink-0" } else { "text-muted-foreground shrink-0" } }
                                                        if is_bm { "{tr.remove_bookmark}" } else { "{tr.bookmark}" }
                                                    }
                                                }
                                            }
                                            if editable {
                                                button {
                                                    r#type: "button",
                                                    class: "w-full flex items-center gap-2.5 rounded-md px-2.5 py-1.5 text-left hover:bg-accent/70 cursor-pointer",
                                                    onclick: move |_| {
                                                        note_menu_open.set(false);
                                                        if (state.editor_mode)() == EditorMode::Source {
                                                            let current = (state.active_note_content)();
                                                            if !current.starts_with("---\n") && !current.starts_with("---\r\n") {
                                                                state.active_note_content.set(format!("---\ntags:\n---\n{current}"));
                                                                state.is_dirty.set(true);
                                                            } else if let Some(end_idx) = current[4..].find("\n---") {
                                                                let insert_at = 4 + end_idx;
                                                                let mut updated = String::with_capacity(current.len() + 12);
                                                                updated.push_str(&current[..insert_at]);
                                                                updated.push_str("\nproperty: ");
                                                                updated.push_str(&current[insert_at..]);
                                                                state.active_note_content.set(updated);
                                                                state.is_dirty.set(true);
                                                            }
                                                        } else {
                                                            let next = (state.trigger_add_property)().wrapping_add(1);
                                                            state.trigger_add_property.set(next);
                                                        }
                                                    },
                                                    PlusIcon { size: 14, class: "text-muted-foreground shrink-0" }
                                                    "{tr.add_file_property}"
                                                }
                                                if (state.plugin_templates)() {
<<<<<<< HEAD
                                                    button {
                                                        r#type: "button",
                                                        class: "w-full flex items-center gap-2.5 rounded-md px-2.5 py-1.5 text-left hover:bg-accent/70 cursor-pointer",
                                                        onclick: move |_| {
                                                            note_menu_open.set(false);
                                                            state.open_template_picker(crate::state::TemplatePickerMode::InsertIntoActive);
                                                        },
                                                        FilePlusIcon { size: 14, class: "text-muted-foreground shrink-0" }
                                                        "Insert template..."
=======
                                                    {
                                                        let template_count = state.template_count();
                                                        rsx! {
                                                            button {
                                                                r#type: "button",
                                                                class: "w-full flex items-center justify-between gap-2 rounded-md px-2.5 py-1.5 text-left hover:bg-accent/70 cursor-pointer",
                                                                onclick: move |_| {
                                                                    note_menu_open.set(false);
                                                                    state.open_template_picker(TemplateMode::Insert);
                                                                },
                                                                span { class: "flex items-center gap-2.5 min-w-0",
                                                                    FilePlusIcon { size: 14, class: "text-muted-foreground shrink-0" }
                                                                    span { class: "truncate",
                                                                        if template_count > 0 {
                                                                            "Insert template"
                                                                        } else {
                                                                            "Insert template…"
                                                                        }
                                                                    }
                                                                }
                                                                if template_count > 0 {
                                                                    span { class: "text-[10px] text-muted-foreground font-mono shrink-0",
                                                                        "{template_count}"
                                                                    }
                                                                }
                                                            }
                                                        }
>>>>>>> e7f7dabd68e02c1b62a28aa803f69b30f476d9f4
                                                    }
                                                }
                                                {
                                                    let split_rel = rel_path_for_menu.clone();
                                                    let has_split = (state.secondary_note_path)().is_some();
                                                    rsx! {
                                                        button {
                                                            r#type: "button",
                                                            class: "w-full flex items-center gap-2.5 rounded-md px-2.5 py-1.5 text-left hover:bg-accent/70 cursor-pointer",
                                                            onclick: move |_| {
                                                                note_menu_open.set(false);
                                                                if has_split {
                                                                    state.secondary_note_path.set(None);
                                                                } else {
                                                                    state.secondary_note_path.set(Some(split_rel.clone()));
                                                                }
                                                            },
                                                            ColumnsIcon { size: 14, class: "text-muted-foreground shrink-0" }
                                                            if has_split { "Close split pane" } else { "Pin to right split pane" }
                                                        }
                                                    }
                                                }
                                            }
                                            button {
                                                r#type: "button",
                                                class: "w-full flex items-center gap-2.5 rounded-md px-2.5 py-1.5 text-left hover:bg-accent/70 cursor-pointer",
                                                onclick: move |_| {
                                                    note_menu_open.set(false);
                                                    let _ = document::eval("requestAnimationFrame(() => window.print());");
                                                },
                                                FilePlusIcon { size: 14, class: "text-muted-foreground shrink-0" }
                                                "{tr.export_pdf}"
                                            }
                                            div { class: "my-1 border-t border-border/60" }

                                            // Path & Navigation
                                            {
                                                let copy_path_str = vault
                                                    .as_ref()
                                                    .map(|v| v.root_path.join(&rel_path_for_menu).display().to_string())
                                                    .unwrap_or_else(|| rel_path_for_menu.display().to_string());
                                                let copy_for_btn = copy_path_str;
                                                let default_app_rel = rel_path_for_menu.clone();
                                                let explorer_rel = rel_path_for_menu.clone();
                                                let del_rel = rel_path_for_menu.clone();
                                                rsx! {
                                                    button {
                                                        r#type: "button",
                                                        class: "w-full flex items-center gap-2.5 rounded-md px-2.5 py-1.5 text-left hover:bg-accent/70 cursor-pointer",
                                                        onclick: move |_| {
                                                            note_menu_open.set(false);
                                                            WorkspaceState::copy_to_clipboard(&copy_for_btn);
                                                            state.notify("Copied file path");
                                                        },
                                                        CopyIcon { size: 14, class: "text-muted-foreground shrink-0" }
                                                        "{tr.copy_path}"
                                                    }

                                                    div { class: "my-1 border-t border-border/60" }

                                                    {
                                                        let rev_rel = rel_path_for_menu.clone();
                                                        rsx! {
                                                            button {
                                                                r#type: "button",
                                                                class: "w-full flex items-center gap-2.5 rounded-md px-2.5 py-1.5 text-left hover:bg-accent/70 cursor-pointer",
                                                                onclick: move |_| {
                                                                    note_menu_open.set(false);
                                                                    state.reveal_in_navigation(&rev_rel);
                                                                },
                                                                FolderOpenIcon { size: 14, class: "text-muted-foreground shrink-0" }
                                                                "{tr.reveal_in_nav}"
                                                            }
                                                        }
                                                    }
                                                    button {
                                                        r#type: "button",
                                                        class: "w-full flex items-center gap-2.5 rounded-md px-2.5 py-1.5 text-left hover:bg-accent/70 cursor-pointer",
                                                        onclick: move |_| {
                                                            note_menu_open.set(false);
                                                            state.right_sidebar_open.set(true);
                                                            state.right_panel.set(RightPanel::Backlinks);
                                                        },
                                                        LinkIcon { size: 14, class: "text-muted-foreground shrink-0" }
                                                        "{tr.open_linked_view}"
                                                    }

                                                    div { class: "my-1 border-t border-border/60" }

                                                    button {
                                                        r#type: "button",
                                                        class: "w-full flex items-center gap-2.5 rounded-md px-2.5 py-1.5 text-left hover:bg-accent/70 cursor-pointer",
                                                        onclick: move |_| {
                                                            note_menu_open.set(false);
                                                            state.open_in_default_app(&default_app_rel);
                                                        },
                                                        ArrowDiagonalIcon { size: 14, class: "text-muted-foreground shrink-0" }
                                                        "{tr.open_default_app}"
                                                    }
                                                    button {
                                                        r#type: "button",
                                                        class: "w-full flex items-center gap-2.5 rounded-md px-2.5 py-1.5 text-left hover:bg-accent/70 cursor-pointer",
                                                        onclick: move |_| {
                                                            note_menu_open.set(false);
                                                            state.show_in_system_explorer(&explorer_rel);
                                                        },
                                                        ArrowDiagonalIcon { size: 14, class: "text-muted-foreground shrink-0" }
                                                        "{tr.show_in_explorer}"
                                                    }

                                                    div { class: "my-1 border-t border-border/60" }

                                                    button {
                                                        r#type: "button",
                                                        class: "w-full flex items-center gap-2.5 rounded-md px-2.5 py-1.5 text-left hover:bg-accent/70 cursor-pointer",
                                                        onclick: move |_| {
                                                            note_menu_open.set(false);
                                                            let _ = document::eval("requestAnimationFrame(() => { const el = document.querySelector('input[title=\"Edit title to rename file\"]'); if (el) { el.focus(); el.select(); } });");
                                                        },
                                                        PencilIcon { size: 14, class: "text-muted-foreground shrink-0" }
                                                        "{tr.rename}"
                                                    }
                                                    button {
                                                        r#type: "button",
                                                        class: "w-full flex items-center gap-2.5 rounded-md px-2.5 py-1.5 text-left hover:bg-accent/70 cursor-pointer",
                                                        onclick: move |_| {
                                                            note_menu_open.set(false);
                                                            state.move_active_document_dialog();
                                                        },
                                                        FolderOpenIcon { size: 14, class: "text-muted-foreground shrink-0" }
                                                        "{tr.move_file_to}"
                                                    }
                                                    button {
                                                        r#type: "button",
                                                        class: "w-full flex items-center gap-2.5 rounded-md px-2.5 py-1.5 text-left hover:bg-destructive/15 text-destructive cursor-pointer",
                                                        onclick: move |_| {
                                                            note_menu_open.set(false);
                                                            state.delete_document(del_rel.clone());
                                                        },
                                                        TrashIcon { size: 14, class: "shrink-0" }
                                                        "{tr.delete_file}"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        if active_note.is_some() {
                            if (state.find_in_note_open)() {
                                {
                                    let q = (state.find_in_note_query)();
                                    let replace_open = (state.find_replace_open)();
                                    let replace_val = (state.find_replace_text)();
                                    let match_case = (state.find_match_case)();
                                    let focus_seq = (state.find_focus_seq)();
                                    let content_str = (state.active_note_content)();
                                    let editable_doc = (state.active_doc_editable)();
                                    let matches = count_find_matches(&content_str, &q, match_case);
                                    let cur_idx = if matches == 0 {
                                        0
                                    } else {
                                        (state.find_in_note_index)() % matches
                                    };
                                    let display_idx = if matches == 0 { 0 } else { cur_idx + 1 };
                                    let q_enter = q.clone();
                                    let q_prev = q.clone();
                                    let q_next = q.clone();
                                    let q_case = q.clone();
                                    let q_rep = q.clone();
                                    let q_rep_all = q.clone();
                                    let rep_one = replace_val.clone();
                                    let rep_all = replace_val.clone();
                                    let _ = focus_seq;
                                    rsx! {
                                        div {
                                            "data-print-hide": "true",
                                            class: "shrink-0 px-4 py-1.5 border-b border-border/60 bg-muted/25 flex flex-col gap-1.5 text-xs",
                                            div { class: "flex items-center justify-between gap-2",
                                                div { class: "flex items-center gap-1.5 flex-1 max-w-xl",
                                                    button {
                                                        r#type: "button",
                                                        title: if replace_open { "Hide Replace".to_string() } else { format!("Show Replace ({})", kb.get(ShortcutAction::ReplaceInNote)) },
                                                        class: "h-6 w-6 rounded inline-flex items-center justify-center text-muted-foreground hover:bg-accent hover:text-foreground cursor-pointer",
                                                        onclick: move |_| state.find_replace_open.set(!replace_open),
                                                        if replace_open {
                                                            ChevronDownIcon { size: 12 }
                                                        } else {
                                                            ChevronRightIcon { size: 12 }
                                                        }
                                                    }
                                                    SearchIcon { size: 13, class: "text-muted-foreground shrink-0" }
                                                    input {
                                                        r#type: "text",
                                                        "data-find-input": "true",
                                                        placeholder: "Find in note...",
                                                        onmounted: move |evt: MountedEvent| {
                                                            spawn(async move {
                                                                let _ = evt.set_focus(true).await;
                                                            });
                                                        },
                                                        class: "flex-1 h-7 rounded border border-border/60 bg-background/80 px-2 text-xs text-foreground focus:outline-none focus:border-primary",
                                                        value: "{q}",
                                                        oninput: move |e| {
                                                            let val = e.value();
                                                            state.find_in_note_index.set(0);
                                                            focus_find_match(0, &val, true, match_case);
                                                            state.find_in_note_query.set(val);
                                                        },
                                                        onkeydown: move |e: KeyboardEvent| {
                                                            if e.key() == Key::Escape {
                                                                state.find_in_note_open.set(false);
                                                            } else if e.key() == Key::Enter && matches > 0 {
                                                                let next_idx = if e.modifiers().shift() {
                                                                    (cur_idx + matches - 1) % matches
                                                                } else {
                                                                    (cur_idx + 1) % matches
                                                                };
                                                                state.find_in_note_index.set(next_idx);
                                                                focus_find_match(next_idx, &q_enter, !e.modifiers().shift(), match_case);
                                                            }
                                                        },
                                                    }
                                                    button {
                                                        r#type: "button",
                                                        title: "Match Case",
                                                        class: if match_case {
                                                            "h-6 px-1.5 rounded border border-primary bg-primary/15 text-[11px] font-mono font-semibold text-primary cursor-pointer"
                                                        } else {
                                                            "h-6 px-1.5 rounded border border-border/60 text-[11px] font-mono text-muted-foreground hover:bg-accent hover:text-foreground cursor-pointer"
                                                        },
                                                        onclick: move |_| {
                                                            let next = !match_case;
                                                            state.find_match_case.set(next);
                                                            state.find_in_note_index.set(0);
                                                            focus_find_match(0, &q_case, true, next);
                                                        },
                                                        "Aa"
                                                    }
                                                    if !q.is_empty() {
                                                        span { class: "text-[11px] text-muted-foreground tabular-nums shrink-0 px-1",
                                                            "{display_idx}/{matches}"
                                                        }
                                                    }
                                                    if matches > 0 {
                                                        div { class: "flex items-center gap-0.5 shrink-0",
                                                            Button {
                                                                variant: ButtonVariant::Ghost,
                                                                size: ButtonSize::IconSm,
                                                                title: "Previous match (shift+enter)",
                                                                class: "h-6 w-6 text-muted-foreground hover:text-foreground",
                                                                onclick: move |_| {
                                                                    let prev_idx = (cur_idx + matches - 1) % matches;
                                                                    state.find_in_note_index.set(prev_idx);
                                                                    focus_find_match(prev_idx, &q_prev, false, match_case);
                                                                },
                                                                ArrowLeftIcon { size: 12 }
                                                            }
                                                            Button {
                                                                variant: ButtonVariant::Ghost,
                                                                size: ButtonSize::IconSm,
                                                                title: "Next match (Enter)",
                                                                class: "h-6 w-6 text-muted-foreground hover:text-foreground",
                                                                onclick: move |_| {
                                                                    let next_idx = (cur_idx + 1) % matches;
                                                                    state.find_in_note_index.set(next_idx);
                                                                    focus_find_match(next_idx, &q_next, true, match_case);
                                                                },
                                                                ArrowRightIcon { size: 12 }
                                                            }
                                                        }
                                                    }
                                                }
                                                Button {
                                                    variant: ButtonVariant::Ghost,
                                                    size: ButtonSize::IconSm,
                                                    class: "h-6 w-6 text-muted-foreground hover:text-foreground",
                                                    onclick: move |_| state.find_in_note_open.set(false),
                                                    CloseIcon { size: 13 }
                                                }
                                            }
                                            if replace_open && editable_doc {
                                                div { class: "flex items-center gap-1.5 pl-7 max-w-xl",
                                                    input {
                                                        r#type: "text",
                                                        placeholder: "Replace with...",
                                                        class: "flex-1 h-7 rounded border border-border/60 bg-background/80 px-2 text-xs text-foreground focus:outline-none focus:border-primary",
                                                        value: "{replace_val}",
                                                        oninput: move |e| state.find_replace_text.set(e.value()),
                                                        onkeydown: move |e: KeyboardEvent| {
                                                            if e.key() == Key::Escape {
                                                                state.find_in_note_open.set(false);
                                                            }
                                                        },
                                                    }
                                                    button {
                                                        r#type: "button",
                                                        disabled: matches == 0,
                                                        class: "h-7 px-2.5 rounded border border-border bg-background/80 text-[11px] font-medium text-foreground hover:bg-accent disabled:opacity-40 cursor-pointer",
                                                        onclick: move |_| {
                                                            if matches > 0 {
                                                                state.push_note_undo();
                                                                let updated = replace_nth_match(
                                                                    &(state.active_note_content)(),
                                                                    &q_rep,
                                                                    &rep_one,
                                                                    cur_idx,
                                                                    match_case,
                                                                );
                                                                state.active_note_content.set(updated);
                                                                state.is_dirty.set(true);
                                                            }
                                                        },
                                                        "Replace"
                                                    }
                                                    button {
                                                        r#type: "button",
                                                        disabled: matches == 0,
                                                        class: "h-7 px-2.5 rounded border border-border bg-background/80 text-[11px] font-medium text-foreground hover:bg-accent disabled:opacity-40 cursor-pointer",
                                                        onclick: move |_| {
                                                            if matches > 0 {
                                                                state.push_note_undo();
                                                                let updated = replace_all_matches(
                                                                    &(state.active_note_content)(),
                                                                    &q_rep_all,
                                                                    &rep_all,
                                                                    match_case,
                                                                );
                                                                state.active_note_content.set(updated);
                                                                state.find_in_note_index.set(0);
                                                                state.is_dirty.set(true);
                                                            }
                                                        },
                                                        "Replace All"
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            if let Some(sec_rel) = (state.secondary_note_path)() {
                                div { class: "flex-1 flex min-h-0 overflow-hidden",
                                    div { class: "w-1/2 h-full flex flex-col min-h-0 border-r border-border",
                                        if doc_kind == DocumentKind::Canvas && mode != EditorMode::Source {
                                            CanvasView {}
                                        } else if doc_kind == DocumentKind::Database && mode != EditorMode::Source {
                                            DbBuilderView {}
                                        } else {
                                            DocumentView {}
                                        }
                                    }
                                    SecondarySplitPane { rel_path: sec_rel }
                                }
                            } else if doc_kind == DocumentKind::Canvas && mode != EditorMode::Source {
                                CanvasView {}
                            } else if doc_kind == DocumentKind::Database && mode != EditorMode::Source {
                                DbBuilderView {}
                            } else {
                                DocumentView {}
                            }
                        } else {
                            // Modern New Tab workspace launcher
                            {
                                let recent_list: Vec<(String, std::path::PathBuf, String)> = (state.recent_notes)()
                                    .into_iter()
                                    .take(5)
                                    .map(|r| {
                                        let disp = r.file_path.to_string_lossy().replace('\\', "/");
                                        (r.title, r.file_path, disp)
                                    })
                                    .collect();
                                let win_nt = window.clone();
                                rsx! {
                                    div { class: "flex-1 flex items-center justify-center p-8 min-h-0 overflow-y-auto",
                                        div { class: "w-full max-w-2xl space-y-6",
                                            // Header
                                            div { class: "flex items-center justify-between gap-4 border-b border-border/60 pb-4",
                                                div { class: "flex items-center gap-3",
                                                    img { src: crate::APP_LOGO, alt: "Orynthia", class: "size-10 rounded-lg" }
                                                    div {
                                                        h1 { class: "text-base font-semibold tracking-tight text-foreground",
                                                            "Orynthia Workspace"
                                                        }
                                                        p { class: "text-xs text-muted-foreground",
                                                            if let Some(ref v) = vault {
                                                                "Vault: {v.name}"
                                                            } else {
                                                                "Local-first Markdown, Canvas, ERD & AI workspace"
                                                            }
                                                        }
                                                    }
                                                }
                                                div { class: "flex items-center gap-2 shrink-0",
                                                    if (state.plugin_templates)() {
                                                        Button {
                                                            variant: ButtonVariant::Outline,
                                                            size: ButtonSize::Sm,
                                                            class: "h-8 text-xs gap-1.5",
                                                            onclick: move |_| state.active_page.set(ActivePage::Templates),
                                                            CopyIcon { size: 13 }
                                                            "Templates"
                                                        }
                                                    }
                                                    Button {
                                                        variant: ButtonVariant::Outline,
                                                        size: ButtonSize::Sm,
                                                        class: "h-8 text-xs gap-1.5",
                                                        onclick: move |_| state.open_vault_dialog(),
                                                        FolderOpenIcon { size: 13 }
                                                        if vault.is_some() { "Switch Vault" } else { "Open Vault" }
                                                    }
                                                }
                                            }

                                            // Primary Create & Build Grid
                                            div { class: "space-y-2",
                                                p { class: "text-[11px] font-semibold uppercase tracking-wider text-muted-foreground",
                                                    "Create & Build"
                                                }
                                                div { class: "grid grid-cols-1 sm:grid-cols-2 gap-2.5",
                                                    button {
                                                        r#type: "button",
                                                        class: "group rounded-xl border border-border bg-card/60 hover:bg-accent/50 hover:border-primary/40 p-3.5 text-left transition-all cursor-pointer flex items-start justify-between gap-3",
                                                        onclick: move |_| { state.create_untitled_note(); },
                                                        div { class: "flex items-start gap-3 min-w-0",
                                                            div { class: "h-8 w-8 rounded-lg bg-primary/10 text-primary flex items-center justify-center shrink-0",
                                                                FilePlusIcon { size: 16 }
                                                            }
                                                            div { class: "min-w-0",
                                                                div { class: "text-xs font-semibold text-foreground", "New Note" }
                                                                div { class: "text-[11px] text-muted-foreground mt-0.5", "Markdown document with WikiLinks & math" }
                                                            }
                                                        }
                                                        Kbd { class: "text-[10px] shrink-0 lowercase", "{kb.get(ShortcutAction::NewNote)}" }
                                                    }
                                                    if (state.plugin_canvas)() {
                                                        button {
                                                            r#type: "button",
                                                            class: "group rounded-xl border border-border bg-card/60 hover:bg-accent/50 hover:border-primary/40 p-3.5 text-left transition-all cursor-pointer flex items-start justify-between gap-3",
                                                            onclick: move |_| { state.create_untitled_canvas(); },
                                                            div { class: "flex items-start gap-3 min-w-0",
                                                                div { class: "h-8 w-8 rounded-lg bg-emerald-500/10 text-emerald-400 flex items-center justify-center shrink-0",
                                                                    NetworkIcon { size: 16 }
                                                                }
                                                                div { class: "min-w-0",
                                                                    div { class: "text-xs font-semibold text-foreground", "New Canvas" }
                                                                    div { class: "text-[11px] text-muted-foreground mt-0.5", "Infinite spatial board, frames & nodes" }
                                                                }
                                                            }
                                                        }
                                                    }
                                                    button {
                                                        r#type: "button",
                                                        class: "group rounded-xl border border-border bg-card/60 hover:bg-accent/50 hover:border-primary/40 p-3.5 text-left transition-all cursor-pointer flex items-start justify-between gap-3",
                                                        onclick: move |_| {
                                                            if (state.vault)().is_some() {
                                                                state.create_untitled_db_schema();
                                                            } else {
                                                                state.open_db_builder_tab();
                                                            }
                                                        },
                                                        div { class: "flex items-start gap-3 min-w-0",
                                                            div { class: "h-8 w-8 rounded-lg bg-sky-500/10 text-sky-400 flex items-center justify-center shrink-0",
                                                                CodeIcon { size: 16 }
                                                            }
                                                            div { class: "min-w-0",
                                                                div { class: "text-xs font-semibold text-foreground", "New Database" }
                                                                div { class: "text-[11px] text-muted-foreground mt-0.5", "Visual ERD page for SQL, PostgreSQL & Mongoose" }
                                                            }
                                                        }
                                                        Kbd { class: "text-[10px] shrink-0 lowercase", "{kb.get(ShortcutAction::OpenDbBuilder)}" }
                                                    }
                                                    button {
                                                        r#type: "button",
                                                        class: "group rounded-xl border border-border bg-card/60 hover:bg-accent/50 hover:border-primary/40 p-3.5 text-left transition-all cursor-pointer flex items-start justify-between gap-3",
                                                        onclick: move |_| state.open_assistant_tab(),
                                                        div { class: "flex items-start gap-3 min-w-0",
                                                            div { class: "h-8 w-8 rounded-lg bg-violet-500/10 text-violet-400 flex items-center justify-center shrink-0",
                                                                SparklesIcon { size: 16 }
                                                            }
                                                            div { class: "min-w-0",
                                                                div { class: "text-xs font-semibold text-foreground", "AI Assistant" }
                                                                div { class: "text-[11px] text-muted-foreground mt-0.5", "Ask questions & draft with your vault context" }
                                                            }
                                                        }
                                                    }
                                                }
                                            }

                                            // Quick Actions Row
                                            div { class: "flex items-center gap-2",
                                                button {
                                                    r#type: "button",
                                                    class: "flex-1 min-w-48 inline-flex items-center justify-between gap-2 rounded-lg border border-border bg-muted/20 hover:bg-accent/60 px-3.5 py-2 text-xs text-foreground cursor-pointer transition-colors",
                                                    onclick: move |_| {
                                                        state.left_sidebar_open.set(true);
                                                        state.left_panel.set(LeftPanel::Search);
                                                    },
                                                    span { class: "inline-flex items-center gap-2",
                                                        SearchIcon { size: 13, class: "text-muted-foreground" }
                                                        "Search Vault"
                                                    }
                                                    Kbd { class: "text-[10px] lowercase", "{kb.get(ShortcutAction::QuickSwitcher)}" }
                                                }
                                                button {
                                                    r#type: "button",
                                                    class: "inline-flex items-center gap-2 rounded-lg border border-border bg-muted/20 hover:bg-accent/60 px-3 py-2 text-xs text-foreground cursor-pointer transition-colors shrink-0",
                                                    onclick: move |_| open_settings_window(&state, &win_nt),
                                                    SettingsIcon { size: 13, class: "text-muted-foreground" }
                                                    "Settings"
                                                    Kbd { class: "text-[10px] ml-1 lowercase", "{kb.get(ShortcutAction::OpenSettings)}" }
                                                }
                                            }

                                            // Recent Notes
                                            if !recent_list.is_empty() {
                                                div { class: "space-y-2",
                                                    p { class: "text-[11px] font-semibold uppercase tracking-wider text-muted-foreground",
                                                        "Recent Notes"
                                                    }
                                                    div { class: "rounded-xl border border-border/70 bg-card/30 divide-y divide-border/50",
                                                        for (title, rel_pb, rel) in recent_list {
                                                            {
                                                                let rel_click = rel_pb.clone();
                                                                let rel_remove = rel_pb.clone();
                                                                rsx! {
                                                                    div {
                                                                        key: "nt-recent-{rel}",
                                                                        class: "group w-full px-3.5 py-2 flex items-center justify-between gap-2 text-xs text-foreground hover:bg-accent/50 transition-colors",
                                                                        button {
                                                                            r#type: "button",
                                                                            class: "flex-1 min-w-0 flex items-center justify-between gap-2 text-left cursor-pointer",
                                                                            onclick: move |_| state.open_note(rel_click.clone()),
                                                                            span { class: "truncate font-medium", "{title}" }
                                                                            span { class: "text-[10px] font-mono text-muted-foreground shrink-0", "{rel}" }
                                                                        }
                                                                        button {
                                                                            r#type: "button",
                                                                            title: "Remove from recent",
                                                                            "aria-label": "Remove from recent",
                                                                            class: "h-5 w-5 rounded inline-flex items-center justify-center text-muted-foreground/60 opacity-60 group-hover:opacity-100 hover:bg-muted hover:text-foreground transition-all cursor-pointer shrink-0",
                                                                            onclick: move |e| {
                                                                                e.stop_propagation();
                                                                                state.remove_recent_note(&rel_remove);
                                                                            },
                                                                            CloseIcon { size: 12 }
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
                            if (state.graph_split_open)() {
                                div { class: "flex-1 flex flex-col min-w-0 min-h-0 overflow-hidden border-l border-border",
                                    GraphView { split_mode: true }
                                }
                            }
                        }
                    },
                }
                }
                ContextMenuContent { class: "min-w-52",
                    ContextMenuItem {
                        onclick: move |_| {
                            state.create_untitled_note();
                        },
                        "New Note"
                        ContextMenuShortcut { "{kb.get(ShortcutAction::NewNote)}" }
                    }
                    if (state.plugin_canvas)() {
                        ContextMenuItem {
                            onclick: move |_| {
                                state.create_untitled_canvas();
                            },
                            "New Canvas"
                        }
                    }
                    if (state.plugin_templates)() {
                        ContextMenuItem {
                            onclick: move |_| {
                                state.open_template_picker(crate::state::TemplatePickerMode::CreateNewNote);
                            },
                            "New from Template"
                        }
                    }
                    ContextMenuItem {
                        onclick: move |_| {
                            state.create_untitled_db_schema();
                        },
                        "New Database Schema"
                    }
                    ContextMenuItem {
                        onclick: move |_| state.open_db_builder_tab(),
                        "Database Builder"
                        ContextMenuShortcut { "{kb.get(ShortcutAction::OpenDbBuilder)}" }
                    }
                    ContextMenuItem {
                        onclick: move |_| state.new_tab(),
                        "New Tab"
                    }
                    ContextMenuItem {
                        onclick: move |_| state.open_vault_dialog(),
                        "Open Vault..."
                    }
                    if active_note.is_some() && editable {
                        ContextMenuItem {
                            onclick: move |_| state.save_active_note(),
                            "Save Document"
                            ContextMenuShortcut { "{kb.get(ShortcutAction::Save)}" }
                        }
                    }
                    ContextMenuSeparator {}
                    ContextMenuItem {
                        onclick: move |_| state.perform_edit_action("cut"),
                        "Cut"
                        ContextMenuShortcut { "ctrl+x" }
                    }
                    ContextMenuItem {
                        onclick: move |_| state.perform_edit_action("copy"),
                        "Copy"
                        ContextMenuShortcut { "ctrl+c" }
                    }
                    ContextMenuItem {
                        onclick: move |_| state.perform_edit_action("paste"),
                        "Paste"
                        ContextMenuShortcut { "ctrl+v" }
                    }
                    ContextMenuItem {
                        onclick: move |_| state.perform_edit_action("select_all"),
                        "Select All"
                        ContextMenuShortcut { "{kb.get(ShortcutAction::SelectAll)}" }
                    }
                    ContextMenuSeparator {}
                    if active_note.is_some() {
                        ContextMenuItem {
                            onclick: move |_| {
                                state.commit_block_edit();
                                state.editor_mode.set(EditorMode::Hybrid);
                            },
                            "Preview Mode"
                        }
                        if editable {
                            ContextMenuItem {
                                onclick: move |_| {
                                    state.commit_block_edit();
                                    state.editor_mode.set(EditorMode::Split);
                                },
                                "Split Mode"
                            }
                            ContextMenuItem {
                                onclick: move |_| {
                                    state.commit_block_edit();
                                    state.editor_mode.set(EditorMode::Source);
                                },
                                "Source Mode"
                            }
                        }
                        ContextMenuSeparator {}
                    }
                    ContextMenuItem {
                        onclick: move |_| {
                            let next = !(state.left_sidebar_open)();
                            state.left_sidebar_open.set(next);
                        },
                        "Toggle Left Sidebar"
                    }
                    ContextMenuItem {
                        onclick: move |_| {
                            let next = !(state.right_sidebar_open)();
                            state.right_sidebar_open.set(next);
                        },
                        "Toggle Right Panel"
                    }
                    ContextMenuItem {
                        onclick: move |_| {
                            if (state.active_page)() == ActivePage::Workspace && (state.active_note_path)().is_some() {
                                let next = !(state.graph_split_open)();
                                state.graph_split_open.set(next);
                            } else {
                                state.active_page.set(ActivePage::Graph);
                            }
                        },
                        "Knowledge Graph"
                    }
                    ContextMenuSeparator {}
                    ContextMenuItem {
                        onclick: move |_| open_settings_window(&state, &win_settings),
                        "Settings..."
                        ContextMenuShortcut { "{kb.get(ShortcutAction::OpenSettings)}" }
                    }
                }
            }

            if (state.right_sidebar_open)() {
                RightSidebar {}
            }
        }
    }
}

#[component]
fn SecondarySplitPane(rel_path: std::path::PathBuf) -> Element {
    let mut state = use_context::<WorkspaceState>();
    let title = rel_path
        .file_stem()
        .or_else(|| rel_path.file_name())
        .and_then(|s| s.to_str())
        .unwrap_or("Note")
        .to_string();
    let content = (state.vault)()
        .and_then(|info| std::fs::read_to_string(info.root_path.join(&rel_path)).ok())
        .unwrap_or_default();
    let open_rel = rel_path.clone();

    rsx! {
        div { class: "w-1/2 h-full flex flex-col min-h-0 bg-background/80",
            div { class: "h-8 shrink-0 px-3 border-b border-border/60 bg-muted/20 flex items-center justify-between gap-2 text-xs",
                span { class: "truncate font-medium text-foreground", "{title}" }
                div { class: "flex items-center gap-1 shrink-0",
                    button {
                        r#type: "button",
                        class: "rounded px-1.5 py-0.5 text-[11px] text-muted-foreground hover:bg-accent hover:text-foreground cursor-pointer",
                        onclick: move |_| state.open_note(open_rel.clone()),
                        "Focus"
                    }
                    button {
                        r#type: "button",
                        title: "Close split pane",
                        class: "h-5 w-5 rounded inline-flex items-center justify-center text-muted-foreground hover:bg-accent hover:text-foreground cursor-pointer",
                        onclick: move |_| state.secondary_note_path.set(None),
                        CloseIcon { size: 12 }
                    }
                }
            }
            div { class: "flex-1 overflow-y-auto px-6 py-5 text-sm leading-relaxed text-foreground/90 whitespace-pre-wrap font-mono",
                "{content}"
            }
        }
    }
}

fn count_find_matches(content: &str, query: &str, match_case: bool) -> usize {
    let q = query.trim();
    if q.is_empty() {
        return 0;
    }
    if match_case {
        content.matches(q).count()
    } else {
        content.to_ascii_lowercase().matches(&q.to_ascii_lowercase()).count()
    }
}

fn find_match_ranges(content: &str, query: &str, match_case: bool) -> Vec<(usize, usize)> {
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    if match_case {
        content.match_indices(q).map(|(i, m)| (i, i + m.len())).collect()
    } else {
        let lower_c = content.to_ascii_lowercase();
        let lower_q = q.to_ascii_lowercase();
        lower_c
            .match_indices(&lower_q)
            .filter_map(|(i, _)| content.get(i..i + q.len()).map(|_| (i, i + q.len())))
            .collect()
    }
}

fn replace_nth_match(
    content: &str,
    query: &str,
    replacement: &str,
    idx: usize,
    match_case: bool,
) -> String {
    let ranges = find_match_ranges(content, query, match_case);
    if ranges.is_empty() {
        return content.to_string();
    }
    let (start, end) = ranges[idx % ranges.len()];
    let mut out = String::with_capacity(content.len() + replacement.len());
    out.push_str(&content[..start]);
    out.push_str(replacement);
    out.push_str(&content[end..]);
    out
}

fn replace_all_matches(
    content: &str,
    query: &str,
    replacement: &str,
    match_case: bool,
) -> String {
    let ranges = find_match_ranges(content, query, match_case);
    if ranges.is_empty() {
        return content.to_string();
    }
    let mut out = String::with_capacity(content.len());
    let mut last = 0;
    for (start, end) in ranges {
        out.push_str(&content[last..start]);
        out.push_str(replacement);
        last = end;
    }
    out.push_str(&content[last..]);
    out
}

fn focus_find_match(idx: usize, query: &str, forward: bool, match_case: bool) {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return;
    }
    let Ok(json_q) = serde_json::to_string(trimmed) else {
        return;
    };
    let backwards = if forward { "false" } else { "true" };
    let case_flag = if match_case { "true" } else { "false" };
    let js = format!(
        r#"requestAnimationFrame(() => {{
            const marks = document.querySelectorAll('[data-find-match="true"]');
            if (marks.length > 0) {{
                marks.forEach((m) => {{
                    m.removeAttribute('data-find-active');
                    m.classList.remove('bg-orange-500/80', 'text-white', 'ring-1', 'ring-orange-400');
                    m.classList.add('bg-yellow-400/35');
                }});
                const target = marks[{idx} % marks.length];
                target.setAttribute('data-find-active', 'true');
                target.classList.remove('bg-yellow-400/35');
                target.classList.add('bg-orange-500/80', 'text-white', 'ring-1', 'ring-orange-400');
                target.scrollIntoView({{ block: 'center', behavior: 'smooth' }});
            }}
            const ta = document.querySelector('textarea[data-note-editor="true"]');
            if (ta && typeof ta.value === 'string') {{
                const q = {json_q};
                const hay = {case_flag} ? ta.value : ta.value.toLowerCase();
                const needle = {case_flag} ? q : q.toLowerCase();
                const positions = [];
                let pos = 0;
                while (needle.length > 0) {{
                    const found = hay.indexOf(needle, pos);
                    if (found === -1) break;
                    positions.push(found);
                    pos = found + needle.length;
                }}
                if (positions.length > 0) {{
                    const start = positions[{idx} % positions.length];
                    ta.setSelectionRange(start, start + q.length);
                }}
            }} else if (marks.length === 0 && window.find) {{
                window.find({json_q}, {case_flag}, {backwards}, true, false, false, false);
            }}
        }});"#
    );
    let _ = document::eval(&js);
}
