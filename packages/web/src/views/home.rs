use dioxus::prelude::*;
use mindvault_core::{parse_document_blocks, BlockKind, DocumentKind};
use ui::components::ui::badge::{Badge, BadgeVariant};
use ui::components::ui::button::{Button, ButtonSize, ButtonVariant};
use ui::components::ui::dialog::{
    Dialog, DialogContent, DialogDescription, DialogOverlay, DialogTitle, DismissBehavior,
};
use ui::components::ui::menubar::{
    Menubar, MenubarContent, MenubarItem, MenubarMenu, MenubarSeparator, MenubarTrigger,
};
use ui::icons::{
    ArrowLeftIcon, ArrowRightIcon, BookOpenIcon, CloseIcon, CodeIcon, ColumnsIcon, FilePlusIcon,
    FolderIcon, HelpCircleIcon, LinkIcon, LinkOutIcon, ListTreeIcon, MoonIcon, NetworkIcon,
    PanelLeftIcon, PanelRightIcon, PlusIcon, SearchIcon, SettingsIcon, StarIcon, SunIcon, TagIcon,
    TrashIcon,
};

use crate::state::{ActivePage, EditorMode, LeftPanel, RightPanel, WebState};
use crate::views::{CanvasView, DbBuilderView, DocumentView, GraphView, SettingsView};

#[component]
pub fn Home() -> Element {
    let mut state = use_context::<WebState>();
    let dark = (state.dark_mode)();
    let left_open = (state.left_sidebar_open)();
    let right_open = (state.right_sidebar_open)();
    let left_panel = (state.left_panel)();
    let right_panel = (state.right_panel)();
    let page = (state.active_page)();
    let mode = (state.editor_mode)();
    let tabs = (state.open_tabs)();
    let active_idx = (state.active_tab_index)();
    let notes = (state.notes)();
    let active_note = state.active_note();
    let query = (state.search_query)();
    let selected_tag = (state.selected_tag)();

    let mut title_draft = use_signal(String::new);
    let mut tracked_path = use_signal(|| Option::<String>::None);
    let cur_path = active_note.as_ref().map(|n| n.path.clone());
    if tracked_path() != cur_path {
        tracked_path.set(cur_path.clone());
        title_draft.set(
            active_note
                .as_ref()
                .map(|n| n.title.clone())
                .unwrap_or_default(),
        );
    }

    let theme = if dark { "dark " } else { "" };
    let content_str = active_note.as_ref().map(|n| n.content.as_str()).unwrap_or("");
    let words = if active_note.is_some() {
        content_str.split_whitespace().count()
    } else {
        0
    };
    let chars = if active_note.is_some() {
        content_str.chars().count()
    } else {
        0
    };
    let lines = if active_note.is_some() {
        content_str.lines().count().max(1)
    } else {
        0
    };
    let can_prev = active_idx > 0;
    let can_next = active_idx + 1 < tabs.len();
    let vault_name = (state.vault_name)();
    let vault_loaded = (state.vault_loaded)();
    let mut new_vault_input = use_signal(|| "My Vault".to_string());

    if vault_loaded && vault_name.is_none() {
        return rsx! {
            div { class: "{theme}web-app h-screen w-screen overflow-hidden flex items-center justify-center bg-background text-foreground p-6",
                div { class: "w-full max-w-md rounded-xl border border-border bg-card p-6 space-y-5 shadow-lg",
                    div { class: "flex flex-col items-center text-center gap-2",
                        img { src: crate::APP_LOGO, alt: "Orynthia", class: "h-12 w-12 rounded-xl" }
                        h1 { class: "text-xl font-semibold tracking-tight", "Create your Orynthia Web Vault" }
                        p { class: "text-xs text-muted-foreground",
                            "Web mode supports one local browser vault persisted in IndexedDB."
                        }
                    }
                    div { class: "space-y-3",
                        input {
                            r#type: "text",
                            placeholder: "Vault name...",
                            class: "w-full h-9 rounded-md border border-border bg-background px-3 text-sm outline-none focus:ring-1 focus:ring-primary",
                            value: "{new_vault_input}",
                            oninput: move |e| new_vault_input.set(e.value()),
                            onkeydown: move |e: KeyboardEvent| {
                                if e.key() == Key::Enter {
                                    state.create_single_vault(new_vault_input());
                                }
                            },
                        }
                        button {
                            r#type: "button",
                            class: "w-full h-9 rounded-md bg-primary text-primary-foreground text-sm font-medium hover:opacity-90 cursor-pointer",
                            onclick: move |_| {
                                state.create_single_vault(new_vault_input());
                            },
                            "Create Vault"
                        }
                    }
                }
            }
        };
    }

    let bookmarked_list: Vec<_> = notes
        .iter()
        .filter(|n| state.is_bookmarked(&n.path))
        .cloned()
        .collect();
    let recent_list: Vec<_> = (state.recent_notes)()
        .into_iter()
        .filter_map(|p| notes.iter().find(|n| n.path == p).cloned())
        .take(5)
        .collect();

    rsx! {
        div {
            class: "{theme}web-app h-screen w-screen overflow-hidden flex flex-col bg-background text-foreground",

            // Desktop-Identical Top Titlebar (Menubar, Sidebar Icons, Connected Browser Tabs, Right Panel Controls)
            header {
                class: "h-10 w-full shrink-0 bg-muted/40 border-b border-border flex items-center select-none z-30",
                if left_open {
                    div {
                        class: "w-[256px] h-full shrink-0 bg-sidebar border-r border-sidebar-border px-2.5 flex items-center justify-between",
                        div { class: "flex items-center gap-1.5",
                            Menubar { class: "h-8 border-none bg-transparent p-0 gap-0 shadow-none",
                                MenubarMenu {
                                    value: "app-menu",
                                    MenubarTrigger {
                                        class: "h-8 w-8 p-0 rounded inline-flex items-center justify-center hover:bg-sidebar-accent/70 cursor-pointer",
                                        img { src: crate::APP_LOGO, alt: "Orynthia", class: "h-5 w-5 rounded-md" }
                                    }
                                    MenubarContent { class: "min-w-48",
                                        MenubarItem {
                                            onclick: move |_| state.create_untitled_note(),
                                            "New Note"
                                        }
                                        MenubarItem {
                                            onclick: move |_| state.create_untitled_canvas(),
                                            "New Canvas"
                                        }
                                        MenubarItem {
                                            onclick: move |_| state.create_untitled_db_schema(),
                                            "New Database Schema"
                                        }
                                        MenubarItem {
                                            onclick: move |_| state.open_db_builder_tab(),
                                            "Database Builder"
                                        }
                                        MenubarItem {
                                            onclick: move |_| state.active_page.set(ActivePage::Graph),
                                            "Knowledge Graph"
                                        }
                                        MenubarSeparator {}
                                        MenubarItem {
                                            onclick: move |_| state.open_settings_tab(),
                                            "Settings..."
                                        }
                                        MenubarItem {
                                            onclick: move |_| state.about_open.set(true),
                                            "About Orynthia"
                                        }
                                    }
                                }
                            }
                            button {
                                r#type: "button",
                                title: "Files",
                                class: if left_panel == LeftPanel::Explorer { "h-8 w-8 rounded inline-flex items-center justify-center bg-sidebar-accent text-sidebar-accent-foreground cursor-pointer" } else { "h-8 w-8 rounded inline-flex items-center justify-center text-muted-foreground hover:bg-sidebar-accent/60 hover:text-foreground cursor-pointer" },
                                onclick: move |_| state.left_panel.set(LeftPanel::Explorer),
                                FolderIcon { size: 16 }
                            }
                            button {
                                r#type: "button",
                                title: "Search",
                                class: if left_panel == LeftPanel::Search { "h-8 w-8 rounded inline-flex items-center justify-center bg-sidebar-accent text-sidebar-accent-foreground cursor-pointer" } else { "h-8 w-8 rounded inline-flex items-center justify-center text-muted-foreground hover:bg-sidebar-accent/60 hover:text-foreground cursor-pointer" },
                                onclick: move |_| state.left_panel.set(LeftPanel::Search),
                                SearchIcon { size: 16 }
                            }
                            button {
                                r#type: "button",
                                title: "Tags",
                                class: if left_panel == LeftPanel::Tags { "h-8 w-8 rounded inline-flex items-center justify-center bg-sidebar-accent text-sidebar-accent-foreground cursor-pointer" } else { "h-8 w-8 rounded inline-flex items-center justify-center text-muted-foreground hover:bg-sidebar-accent/60 hover:text-foreground cursor-pointer" },
                                onclick: move |_| state.left_panel.set(LeftPanel::Tags),
                                TagIcon { size: 16 }
                            }
                        }
                        button {
                            r#type: "button",
                            title: "Collapse Left Sidebar",
                            class: "h-8 w-8 rounded inline-flex items-center justify-center text-muted-foreground hover:bg-sidebar-accent/60 hover:text-foreground cursor-pointer",
                            onclick: move |_| state.left_sidebar_open.set(false),
                            PanelLeftIcon { size: 16 }
                        }
                    }
                } else {
                    div { class: "h-full px-2.5 flex items-center gap-1.5",
                        img { src: crate::APP_LOGO, alt: "Orynthia", class: "h-5 w-5 rounded-md" }
                        button {
                            r#type: "button",
                            title: "Expand Left Sidebar",
                            class: "h-7 w-7 rounded inline-flex items-center justify-center text-muted-foreground hover:bg-accent hover:text-foreground cursor-pointer",
                            onclick: move |_| state.left_sidebar_open.set(true),
                            PanelLeftIcon { size: 16 }
                        }
                    }
                }

                // Connected Browser-style Tab Strip
                div { class: "flex-1 h-full flex items-end min-w-0 pl-1.5 overflow-x-auto",
                    div { class: "flex items-end gap-0.5 h-full pt-1.5",
                        for (idx, tab) in tabs.iter().enumerate() {
                            {
                                let is_active = idx == active_idx && page != ActivePage::Graph;
                                let label = tab.label().to_string();
                                rsx! {
                                    div {
                                        key: "{idx}-{label}",
                                        class: if is_active {
                                            "group h-full min-w-40 max-w-56 shrink-0 px-3 rounded-t-lg bg-background border-t border-l border-r border-border flex items-center justify-between gap-2 text-xs text-foreground cursor-pointer relative z-10 translate-y-[1px] pb-[1px]"
                                        } else {
                                            "group h-[calc(100%-2px)] min-w-32 max-w-48 shrink-0 px-3 rounded-t-lg hover:bg-background/50 flex items-center justify-between gap-2 text-xs text-muted-foreground cursor-pointer transition-colors"
                                        },
                                        onclick: move |_| state.select_tab(idx),
                                        span { class: "truncate", "{label}" }
                                        button {
                                            r#type: "button",
                                            title: "Close tab",
                                            class: "h-4 w-4 rounded inline-flex items-center justify-center opacity-55 hover:opacity-100 hover:bg-accent shrink-0 cursor-pointer",
                                            onclick: move |e: MouseEvent| {
                                                e.stop_propagation();
                                                state.close_tab(idx);
                                            },
                                            CloseIcon { size: 12 }
                                        }
                                    }
                                }
                            }
                        }
                        button {
                            r#type: "button",
                            title: "New tab",
                            class: "h-7 w-7 mb-0.5 ml-0.5 rounded inline-flex items-center justify-center text-muted-foreground hover:bg-accent/70 hover:text-foreground shrink-0 cursor-pointer",
                            onclick: move |_| state.new_tab(),
                            PlusIcon { size: 16 }
                        }
                    }
                }

                // Right Controls (matching Desktop titlebar.rs)
                div { class: "flex items-center gap-0.5 px-2 shrink-0",
                    button {
                        r#type: "button",
                        title: "Database Builder",
                        class: if page == ActivePage::DbBuilder { "h-8 w-8 rounded inline-flex items-center justify-center bg-accent text-primary cursor-pointer" } else { "h-8 w-8 rounded inline-flex items-center justify-center text-muted-foreground hover:bg-accent hover:text-foreground cursor-pointer" },
                        onclick: move |_| state.open_db_builder_tab(),
                        CodeIcon { size: 16 }
                    }
                    button {
                        r#type: "button",
                        title: "Toggle Theme",
                        class: "h-8 w-8 rounded inline-flex items-center justify-center text-muted-foreground hover:bg-accent hover:text-foreground cursor-pointer",
                        onclick: move |_| state.dark_mode.set(!dark),
                        if dark { SunIcon { size: 16 } } else { MoonIcon { size: 16 } }
                    }
                    if right_open {
                        div { class: "h-4 w-px bg-border/70 mx-1" }
                        button { r#type: "button", title: "Backlinks", class: if right_panel == RightPanel::Backlinks { "h-8 w-8 rounded inline-flex items-center justify-center bg-accent text-foreground cursor-pointer" } else { "h-8 w-8 rounded inline-flex items-center justify-center text-muted-foreground hover:bg-accent hover:text-foreground cursor-pointer" }, onclick: move |_| state.right_panel.set(RightPanel::Backlinks), LinkIcon { size: 16 } }
                        button { r#type: "button", title: "Outgoing Links", class: if right_panel == RightPanel::Outgoing { "h-8 w-8 rounded inline-flex items-center justify-center bg-accent text-foreground cursor-pointer" } else { "h-8 w-8 rounded inline-flex items-center justify-center text-muted-foreground hover:bg-accent hover:text-foreground cursor-pointer" }, onclick: move |_| state.right_panel.set(RightPanel::Outgoing), LinkOutIcon { size: 16 } }
                        button { r#type: "button", title: "Tags & Properties", class: if right_panel == RightPanel::Properties { "h-8 w-8 rounded inline-flex items-center justify-center bg-accent text-foreground cursor-pointer" } else { "h-8 w-8 rounded inline-flex items-center justify-center text-muted-foreground hover:bg-accent hover:text-foreground cursor-pointer" }, onclick: move |_| state.right_panel.set(RightPanel::Properties), TagIcon { size: 16 } }
                        button { r#type: "button", title: "Outline", class: if right_panel == RightPanel::Outline { "h-8 w-8 rounded inline-flex items-center justify-center bg-accent text-foreground cursor-pointer" } else { "h-8 w-8 rounded inline-flex items-center justify-center text-muted-foreground hover:bg-accent hover:text-foreground cursor-pointer" }, onclick: move |_| state.right_panel.set(RightPanel::Outline), ListTreeIcon { size: 16 } }
                    }
                    button {
                        r#type: "button",
                        title: "Toggle Right Sidebar",
                        class: if right_open { "h-8 w-8 rounded inline-flex items-center justify-center bg-accent text-foreground cursor-pointer" } else { "h-8 w-8 rounded inline-flex items-center justify-center text-muted-foreground hover:bg-accent hover:text-foreground cursor-pointer" },
                        onclick: move |_| state.right_sidebar_open.set(!right_open),
                        PanelRightIcon { size: 16 }
                    }
                }
            }

            // Main 3-Pane Body
            div { class: "flex-1 flex min-h-0 overflow-hidden",
                if left_open {
                    aside { class: "w-[256px] shrink-0 border-r border-sidebar-border bg-sidebar text-sidebar-foreground flex flex-col min-h-0 select-none",
                        match left_panel {
                            LeftPanel::Explorer => rsx! {
                                div { class: "h-10 px-3 flex items-center justify-center text-sm text-muted-foreground",
                                    div { class: "flex items-center gap-1",
                                        button {
                                            r#type: "button",
                                            title: "New Note",
                                            class: "h-7 w-7 rounded inline-flex items-center justify-center hover:bg-sidebar-accent hover:text-foreground cursor-pointer",
                                            onclick: move |_| state.create_untitled_note(),
                                            FilePlusIcon { size: 16 }
                                        }
                                        button {
                                            r#type: "button",
                                            title: "New Canvas",
                                            class: "h-7 w-7 rounded inline-flex items-center justify-center hover:bg-sidebar-accent hover:text-foreground cursor-pointer",
                                            onclick: move |_| state.create_untitled_canvas(),
                                            NetworkIcon { size: 16 }
                                        }
                                        button {
                                            r#type: "button",
                                            title: "New Database",
                                            class: "h-7 w-7 rounded inline-flex items-center justify-center hover:bg-sidebar-accent hover:text-foreground cursor-pointer",
                                            onclick: move |_| state.create_untitled_db_schema(),
                                            CodeIcon { size: 15 }
                                        }
                                    }
                                }
                                div { class: "flex-1 min-h-0 overflow-y-auto px-2 pb-2 space-y-1",
                                    if !bookmarked_list.is_empty() {
                                        div { class: "pb-1 mb-1 border-b border-sidebar-border/60 space-y-0.5",
                                            div { class: "px-2 py-1 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground",
                                                "Bookmarks"
                                            }
                                            for bm in bookmarked_list {
                                                {
                                                    let bm_p = bm.path.clone();
                                                    rsx! {
                                                        button {
                                                            r#type: "button",
                                                            class: "w-full flex items-center gap-1.5 px-2 py-1.5 rounded-md text-xs text-sidebar-foreground/90 hover:bg-sidebar-accent/60 cursor-pointer text-left",
                                                            onclick: move |_| state.open_note(bm_p.clone()),
                                                            StarIcon { size: 12, class: "text-amber-400 shrink-0" }
                                                            span { class: "truncate", "{bm.title}" }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    for note in &notes {
                                        {
                                            let is_sel = cur_path.as_deref() == Some(note.path.as_str());
                                            let open_p = note.path.clone();
                                            let bm_p = note.path.clone();
                                            let del_p = note.path.clone();
                                            let badge = note.kind.badge_label();
                                            let is_bm = state.is_bookmarked(&note.path);
                                            rsx! {
                                                div {
                                                    key: "{note.path}",
                                                    class: if is_sel {
                                                        "group w-full flex items-center justify-between gap-1 px-2.5 py-2 rounded-md text-sm bg-sidebar-accent text-sidebar-accent-foreground font-medium cursor-pointer"
                                                    } else {
                                                        "group w-full flex items-center justify-between gap-1 px-2.5 py-2 rounded-md text-sm text-sidebar-foreground/80 hover:bg-sidebar-accent/60 cursor-pointer"
                                                    },
                                                    onclick: move |_| state.open_note(open_p.clone()),
                                                    div { class: "flex-1 flex items-center justify-between gap-1.5 min-w-0",
                                                        span { class: "truncate", "{note.path}" }
                                                        if badge != "MD" {
                                                            span { class: "text-[10px] uppercase px-1 rounded bg-muted/80 text-muted-foreground shrink-0", "{badge}" }
                                                        }
                                                    }
                                                    div { class: "opacity-0 group-hover:opacity-100 flex items-center gap-0.5 shrink-0 transition-opacity",
                                                        button {
                                                            r#type: "button",
                                                            title: "Toggle bookmark",
                                                            class: if is_bm { "h-5 w-5 rounded inline-flex items-center justify-center text-amber-400 cursor-pointer" } else { "h-5 w-5 rounded inline-flex items-center justify-center text-muted-foreground hover:text-foreground cursor-pointer" },
                                                            onclick: move |e: MouseEvent| {
                                                                e.stop_propagation();
                                                                state.toggle_bookmark(&bm_p);
                                                            },
                                                            StarIcon { size: 13 }
                                                        }
                                                        button {
                                                            r#type: "button",
                                                            title: "Delete file",
                                                            class: "h-5 w-5 rounded inline-flex items-center justify-center text-muted-foreground hover:text-destructive cursor-pointer",
                                                            onclick: move |e: MouseEvent| {
                                                                e.stop_propagation();
                                                                state.delete_note(&del_p);
                                                            },
                                                            TrashIcon { size: 13 }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            },
                            LeftPanel::Search => {
                                let hits = state.search_vault(&query);
                                rsx! {
                                    div { class: "flex-1 flex flex-col min-h-0 p-2.5 gap-2",
                                        div { class: "relative flex items-center",
                                            input {
                                                r#type: "text",
                                                value: "{query}",
                                                placeholder: "Search...",
                                                class: "w-full h-9 rounded-md border border-border bg-background px-2.5 pr-8 text-sm outline-none focus:ring-1 focus:ring-primary",
                                                oninput: move |e| state.search_query.set(e.value()),
                                            }
                                            if !query.is_empty() {
                                                button {
                                                    r#type: "button",
                                                    class: "absolute right-2 h-5 w-5 rounded inline-flex items-center justify-center text-muted-foreground hover:text-foreground cursor-pointer",
                                                    onclick: move |_| state.search_query.set(String::new()),
                                                    CloseIcon { size: 14 }
                                                }
                                            }
                                        }
                                        if query.trim().is_empty() {
                                            p { class: "px-1 pt-2 text-sm text-muted-foreground",
                                                "Type to search note titles, content, and tags."
                                            }
                                        } else if hits.is_empty() {
                                            p { class: "px-1 pt-2 text-sm text-muted-foreground", "No matches found." }
                                        } else {
                                            div { class: "flex-1 min-h-0 overflow-y-auto space-y-1",
                                                for hit in hits {
                                                    {
                                                        let open_p = hit.path.clone();
                                                        rsx! {
                                                            button {
                                                                r#type: "button",
                                                                class: "w-full flex flex-col items-start gap-0.5 px-2 py-1.5 rounded-md text-left hover:bg-sidebar-accent/60 cursor-pointer",
                                                                onclick: move |_| state.open_note(open_p.clone()),
                                                                span { class: "text-sm font-medium truncate w-full", "{hit.title}" }
                                                                if !hit.snippet.is_empty() {
                                                                    span { class: "text-xs text-muted-foreground line-clamp-2", "{hit.snippet}" }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            },
                            LeftPanel::Tags => {
                                let tags = state.all_tags();
                                let tag_notes = selected_tag.as_deref().map(|t| state.notes_with_tag(t)).unwrap_or_default();
                                rsx! {
                                    div { class: "h-10 px-3 flex items-center justify-between text-sm font-medium text-foreground/80",
                                        span { "Tags" }
                                        if selected_tag.is_some() {
                                            button { r#type: "button", class: "text-xs text-primary hover:underline cursor-pointer", onclick: move |_| state.selected_tag.set(None), "Clear" }
                                        }
                                    }
                                    div { class: "flex-1 min-h-0 overflow-y-auto px-2 pb-2 space-y-2",
                                        for tag in tags {
                                            {
                                                let tname = tag.name.clone();
                                                let is_sel = selected_tag.as_deref() == Some(tname.as_str());
                                                rsx! {
                                                    button {
                                                        r#type: "button",
                                                        class: if is_sel { "w-full flex items-center justify-between px-2 py-1 rounded-md text-sm bg-sidebar-accent cursor-pointer" } else { "w-full flex items-center justify-between px-2 py-1 rounded-md text-sm hover:bg-sidebar-accent/60 cursor-pointer" },
                                                        onclick: move |_| state.selected_tag.set(if is_sel { None } else { Some(tname.clone()) }),
                                                        span { class: "text-primary font-mono", "#{tag.name}" }
                                                        span { class: "text-xs text-muted-foreground", "{tag.count}" }
                                                    }
                                                }
                                            }
                                        }
                                        if let Some(sel) = selected_tag {
                                            div { class: "pt-2 border-t border-sidebar-border space-y-1",
                                                div { class: "px-1 text-xs text-muted-foreground", "Notes with #{sel}" }
                                                for n in tag_notes {
                                                    {
                                                        let open_p = n.path.clone();
                                                        rsx! {
                                                            button { r#type: "button", class: "w-full text-left px-2 py-1 rounded text-sm hover:bg-sidebar-accent/60 truncate cursor-pointer", onclick: move |_| state.open_note(open_p.clone()), "{n.title}" }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            },
                        }

                        // Sidebar Bottom Footer (matches Desktop left_sidebar.rs)
                        div { class: "h-10 shrink-0 border-t border-sidebar-border px-2.5 flex items-center justify-between text-xs text-muted-foreground",
                            span { class: "font-medium text-foreground/85 truncate",
                                {vault_name.clone().unwrap_or_else(|| "Vault".to_string())}
                            }
                            div { class: "flex items-center gap-0.5 shrink-0",
                                button {
                                    r#type: "button",
                                    title: "About Orynthia",
                                    class: "h-8 w-8 rounded inline-flex items-center justify-center hover:bg-sidebar-accent hover:text-foreground cursor-pointer",
                                    onclick: move |_| state.about_open.set(true),
                                    HelpCircleIcon { size: 16 }
                                }
                                button {
                                    r#type: "button",
                                    title: "Settings",
                                    class: "h-8 w-8 rounded inline-flex items-center justify-center hover:bg-sidebar-accent hover:text-foreground cursor-pointer",
                                    onclick: move |_| state.open_settings_tab(),
                                    SettingsIcon { size: 16 }
                                }
                            }
                        }
                    }
                }

                // Center Workspace
                section { class: "flex-1 flex flex-col min-w-0 min-h-0 overflow-hidden bg-background",
                    match page {
                        ActivePage::Graph => rsx! { GraphView {} },
                        ActivePage::Canvas => rsx! { CanvasView {} },
                        ActivePage::DbBuilder => rsx! { DbBuilderView {} },
                        ActivePage::Settings => rsx! { SettingsView {} },
                        ActivePage::Workspace => rsx! {
                            div { class: "h-10 shrink-0 px-3.5 flex items-center justify-between text-xs select-none",
                                div { class: "flex items-center gap-2 text-muted-foreground min-w-0",
                                    div { class: "flex items-center gap-0.5",
                                        button { r#type: "button", disabled: !can_prev, title: "Navigate back", class: "h-7 w-7 rounded inline-flex items-center justify-center hover:bg-accent disabled:opacity-35 cursor-pointer disabled:cursor-default", onclick: move |_| if can_prev { state.select_tab(active_idx - 1); }, ArrowLeftIcon { size: 16 } }
                                        button { r#type: "button", disabled: !can_next, title: "Navigate forward", class: "h-7 w-7 rounded inline-flex items-center justify-center hover:bg-accent disabled:opacity-35 cursor-pointer disabled:cursor-default", onclick: move |_| if can_next { state.select_tab(active_idx + 1); }, ArrowRightIcon { size: 16 } }
                                    }
                                    if let Some(note) = &active_note {
                                        {
                                            let old_p = note.path.clone();
                                            let old_p_blur = note.path.clone();
                                            let bm_p = note.path.clone();
                                            let is_bm = state.is_bookmarked(&note.path);
                                            let note_rel = note.path.clone();
                                            rsx! {
                                                input {
                                                    r#type: "text",
                                                    class: "min-w-28 max-w-64 h-7 rounded px-2 bg-transparent hover:bg-muted/60 focus:bg-muted/80 focus:ring-1 focus:ring-primary text-xs font-medium text-foreground/90 outline-none",
                                                    value: "{title_draft}",
                                                    oninput: move |e| {
                                                        let val = e.value();
                                                        title_draft.set(val.clone());
                                                        state.rename_note(&old_p, &val);
                                                        tracked_path.set(state.active_note().map(|n| n.path));
                                                    },
                                                    onblur: move |_| {
                                                        state.rename_note(&old_p_blur, &title_draft());
                                                        tracked_path.set(None);
                                                    },
                                                }
                                                Badge { variant: BadgeVariant::Outline, "{note.kind.badge_label()}" }
                                                button {
                                                    r#type: "button",
                                                    title: "Bookmark note",
                                                    class: if is_bm { "h-7 w-7 rounded inline-flex items-center justify-center text-amber-400 hover:bg-accent cursor-pointer" } else { "h-7 w-7 rounded inline-flex items-center justify-center text-muted-foreground hover:bg-accent cursor-pointer" },
                                                    onclick: move |_| state.toggle_bookmark(&bm_p),
                                                    StarIcon { size: 14 }
                                                }
                                                if note.kind == DocumentKind::Markdown {
                                                    Button {
                                                        variant: ButtonVariant::Ghost,
                                                        size: ButtonSize::Sm,
                                                        class: "h-7 px-2 text-[11px] text-muted-foreground hover:text-foreground gap-1",
                                                        title: "Add this note to Canvas",
                                                        onclick: move |_| {
                                                            state.add_node_to_active_canvas(
                                                                mindvault_core::CanvasNodeKind::File { file: note_rel.clone() },
                                                                300.0,
                                                                220.0,
                                                            );
                                                        },
                                                        NetworkIcon { size: 12 }
                                                        "Canvas"
                                                    }
                                                }
                                            }
                                        }
                                    } else {
                                        span { class: "text-foreground/90 font-medium", "New tab" }
                                    }
                                }

                                if active_note.is_some() {
                                    div { class: "flex items-center gap-1 shrink-0",
                                        Button {
                                            variant: if mode == EditorMode::Hybrid { ButtonVariant::Secondary } else { ButtonVariant::Ghost },
                                            size: ButtonSize::Sm,
                                            class: if mode == EditorMode::Hybrid { "h-7 w-7 p-0 text-primary" } else { "h-7 w-7 p-0 text-muted-foreground" },
                                            title: "Live Preview",
                                            onclick: move |_| state.editor_mode.set(EditorMode::Hybrid),
                                            BookOpenIcon { size: 15 }
                                        }
                                        Button {
                                            variant: if mode == EditorMode::Split { ButtonVariant::Secondary } else { ButtonVariant::Ghost },
                                            size: ButtonSize::Sm,
                                            class: if mode == EditorMode::Split { "h-7 w-7 p-0 text-primary" } else { "h-7 w-7 p-0 text-muted-foreground" },
                                            title: "Split View",
                                            onclick: move |_| state.editor_mode.set(EditorMode::Split),
                                            ColumnsIcon { size: 15 }
                                        }
                                        Button {
                                            variant: if mode == EditorMode::Source { ButtonVariant::Secondary } else { ButtonVariant::Ghost },
                                            size: ButtonSize::Sm,
                                            class: if mode == EditorMode::Source { "h-7 w-7 p-0 text-primary" } else { "h-7 w-7 p-0 text-muted-foreground" },
                                            title: "Source Mode",
                                            onclick: move |_| state.editor_mode.set(EditorMode::Source),
                                            CodeIcon { size: 15 }
                                        }
                                        div { class: "h-4 w-px bg-border/70 mx-0.5" }
                                        Button {
                                            variant: if (state.find_in_note_open)() { ButtonVariant::Secondary } else { ButtonVariant::Ghost },
                                            size: ButtonSize::Sm,
                                            class: "h-7 w-7 p-0 text-muted-foreground",
                                            title: "Find & Replace in Note",
                                            onclick: move |_| {
                                                let next = !(state.find_in_note_open)();
                                                state.find_in_note_open.set(next);
                                                state.find_replace_open.set(next);
                                            },
                                            SearchIcon { size: 14 }
                                        }
                                    }
                                }
                            }

                            // In-Note Find & Replace Bar
                            if (state.find_in_note_open)() && active_note.is_some() {
                                {
                                    let q_find = (state.find_in_note_query)();
                                    let match_count = if q_find.trim().is_empty() {
                                        0usize
                                    } else {
                                        content_str.to_ascii_lowercase().matches(&q_find.to_ascii_lowercase()).count()
                                    };
                                    rsx! {
                                        div { class: "shrink-0 border-y border-border bg-muted/30 px-3 py-1.5 flex items-center gap-2 text-xs",
                                            input {
                                                r#type: "text",
                                                placeholder: "Find in note...",
                                                value: "{q_find}",
                                                class: "h-7 w-48 rounded border border-border bg-background px-2 text-xs outline-none focus:border-primary",
                                                oninput: move |e| state.find_in_note_query.set(e.value()),
                                            }
                                            span { class: "text-[11px] text-muted-foreground font-mono", "{match_count} matches" }
                                            if (state.find_replace_open)() {
                                                input {
                                                    r#type: "text",
                                                    placeholder: "Replace with...",
                                                    value: "{(state.find_replace_text)()}",
                                                    class: "h-7 w-40 rounded border border-border bg-background px-2 text-xs outline-none focus:border-primary",
                                                    oninput: move |e| state.find_replace_text.set(e.value()),
                                                }
                                                button {
                                                    r#type: "button",
                                                    class: "h-7 px-2 rounded border border-border hover:bg-accent cursor-pointer",
                                                    onclick: move |_| {
                                                        let q_cur = (state.find_in_note_query)();
                                                        if !q_cur.is_empty() {
                                                            if let Some(n) = state.active_note() {
                                                                let rep = (state.find_replace_text)();
                                                                state.update_active_content(n.content.replace(&q_cur, &rep));
                                                            }
                                                        }
                                                    },
                                                    "Replace all"
                                                }
                                            }
                                            button {
                                                r#type: "button",
                                                class: "ml-auto h-6 w-6 rounded inline-flex items-center justify-center hover:bg-accent cursor-pointer",
                                                onclick: move |_| {
                                                    state.find_in_note_open.set(false);
                                                    state.find_replace_open.set(false);
                                                },
                                                CloseIcon { size: 12 }
                                            }
                                        }
                                    }
                                }
                            }

                            if active_note.is_some() {
                                DocumentView {}
                            } else {
                                // Desktop-Identical New Tab Launcher (no shortcut badges)
                                div { class: "flex-1 flex items-center justify-center p-6 min-h-0 overflow-y-auto",
                                    div { class: "w-full max-w-xl space-y-6",
                                        div { class: "flex items-center gap-3",
                                            img { src: crate::APP_LOGO, alt: "Orynthia", class: "h-9 w-9 rounded-xl shadow-sm" }
                                            div {
                                                h1 { class: "text-base font-semibold tracking-tight",
                                                    {vault_name.clone().unwrap_or_else(|| "Orynthia Web".to_string())}
                                                }
                                                p { class: "text-xs text-muted-foreground",
                                                    "{notes.len()} documents in browser vault"
                                                }
                                            }
                                        }

                                        div { class: "grid grid-cols-2 gap-2.5",
                                            button {
                                                r#type: "button",
                                                class: "group rounded-xl border border-border bg-card/60 hover:bg-accent/50 hover:border-primary/40 p-3.5 text-left transition-all cursor-pointer flex items-start gap-3",
                                                onclick: move |_| state.create_untitled_note(),
                                                div { class: "h-8 w-8 rounded-lg bg-primary/10 text-primary flex items-center justify-center shrink-0",
                                                    FilePlusIcon { size: 16 }
                                                }
                                                div { class: "min-w-0",
                                                    div { class: "text-xs font-semibold text-foreground", "New Note" }
                                                    div { class: "text-[11px] text-muted-foreground mt-0.5", "Markdown document with WikiLinks" }
                                                }
                                            }
                                            button {
                                                r#type: "button",
                                                class: "group rounded-xl border border-border bg-card/60 hover:bg-accent/50 hover:border-primary/40 p-3.5 text-left transition-all cursor-pointer flex items-start gap-3",
                                                onclick: move |_| state.create_untitled_canvas(),
                                                div { class: "h-8 w-8 rounded-lg bg-emerald-500/10 text-emerald-400 flex items-center justify-center shrink-0",
                                                    NetworkIcon { size: 16 }
                                                }
                                                div { class: "min-w-0",
                                                    div { class: "text-xs font-semibold text-foreground", "New Canvas" }
                                                    div { class: "text-[11px] text-muted-foreground mt-0.5", "Infinite spatial board, frames & nodes" }
                                                }
                                            }
                                            button {
                                                r#type: "button",
                                                class: "group rounded-xl border border-border bg-card/60 hover:bg-accent/50 hover:border-primary/40 p-3.5 text-left transition-all cursor-pointer flex items-start gap-3",
                                                onclick: move |_| state.create_untitled_db_schema(),
                                                div { class: "h-8 w-8 rounded-lg bg-sky-500/10 text-sky-400 flex items-center justify-center shrink-0",
                                                    CodeIcon { size: 16 }
                                                }
                                                div { class: "min-w-0",
                                                    div { class: "text-xs font-semibold text-foreground", "New Database" }
                                                    div { class: "text-[11px] text-muted-foreground mt-0.5", "Visual ERD for SQL, PostgreSQL & Mongoose" }
                                                }
                                            }
                                            button {
                                                r#type: "button",
                                                class: "group rounded-xl border border-border bg-card/60 hover:bg-accent/50 hover:border-primary/40 p-3.5 text-left transition-all cursor-pointer flex items-start gap-3",
                                                onclick: move |_| state.open_db_builder_tab(),
                                                div { class: "h-8 w-8 rounded-lg bg-violet-500/10 text-violet-400 flex items-center justify-center shrink-0",
                                                    CodeIcon { size: 16 }
                                                }
                                                div { class: "min-w-0",
                                                    div { class: "text-xs font-semibold text-foreground", "Database Studio" }
                                                    div { class: "text-[11px] text-muted-foreground mt-0.5", "Bidirectional SQL & ERD designer" }
                                                }
                                            }
                                        }

                                        // Quick Actions Row (wider Search Vault + Settings, no shortcut badges)
                                        div { class: "flex items-center gap-2",
                                            button {
                                                r#type: "button",
                                                class: "flex-1 min-w-48 inline-flex items-center gap-2 rounded-lg border border-border bg-muted/20 hover:bg-accent/60 px-3.5 py-2 text-xs text-foreground cursor-pointer transition-colors",
                                                onclick: move |_| {
                                                    state.left_sidebar_open.set(true);
                                                    state.left_panel.set(LeftPanel::Search);
                                                },
                                                SearchIcon { size: 13, class: "text-muted-foreground" }
                                                "Search Vault"
                                            }
                                            button {
                                                r#type: "button",
                                                class: "inline-flex items-center gap-2 rounded-lg border border-border bg-muted/20 hover:bg-accent/60 px-3 py-2 text-xs text-foreground cursor-pointer transition-colors shrink-0",
                                                onclick: move |_| state.open_settings_tab(),
                                                SettingsIcon { size: 13, class: "text-muted-foreground" }
                                                "Settings"
                                            }
                                        }

                                        if !recent_list.is_empty() {
                                            div { class: "space-y-2",
                                                p { class: "text-[11px] font-semibold uppercase tracking-wider text-muted-foreground",
                                                    "Recent Notes"
                                                }
                                                div { class: "rounded-xl border border-border/70 bg-card/30 divide-y divide-border/50",
                                                    for rn in recent_list {
                                                        {
                                                            let rp = rn.path.clone();
                                                            rsx! {
                                                                button {
                                                                    r#type: "button",
                                                                    class: "w-full px-3.5 py-2 flex items-center justify-between text-xs text-foreground hover:bg-accent/50 transition-colors cursor-pointer text-left",
                                                                    onclick: move |_| state.open_note(rp.clone()),
                                                                    span { class: "truncate font-medium", "{rn.title}" }
                                                                    span { class: "text-[10px] font-mono text-muted-foreground shrink-0 ml-2", "{rn.path}" }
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
                        },
                    }
                }

                // Right Metadata Sidebar (closed by default, 264px matching Desktop)
                if right_open {
                    aside { class: "w-[264px] shrink-0 border-l border-sidebar-border bg-sidebar text-sidebar-foreground flex flex-col min-h-0 select-none",
                        div { class: "flex-1 overflow-y-auto p-3 space-y-2 text-sm",
                            match right_panel {
                                RightPanel::Backlinks => {
                                    let items = cur_path.as_deref().map(|p| state.backlinks_for(p)).unwrap_or_default();
                                    rsx! {
                                        div { class: "rounded-lg bg-muted/70 px-2.5 py-1 flex items-center justify-between font-medium",
                                            span { "Linked mentions" }
                                            span { class: "text-muted-foreground", "{items.len()}" }
                                        }
                                        if items.is_empty() {
                                            p { class: "px-2 pt-2 text-muted-foreground", "No backlinks found." }
                                        } else {
                                            for (bp, btitle) in items {
                                                {
                                                    let open_p = bp.clone();
                                                    rsx! { button { r#type: "button", class: "w-full text-left px-2 py-1 rounded hover:bg-sidebar-accent/60 truncate cursor-pointer", onclick: move |_| state.open_note(open_p.clone()), "{btitle}" } }
                                                }
                                            }
                                        }
                                    }
                                }
                                RightPanel::Outgoing => {
                                    let items = cur_path.as_deref().map(|p| state.outgoing_links_for(p)).unwrap_or_default();
                                    rsx! {
                                        div { class: "rounded-lg bg-muted/70 px-2.5 py-1 flex items-center justify-between font-medium",
                                            span { "Outgoing links" }
                                            span { class: "text-muted-foreground", "{items.len()}" }
                                        }
                                        if items.is_empty() {
                                            p { class: "px-2 pt-2 text-muted-foreground", "No outgoing WikiLinks." }
                                        } else {
                                            for link in items {
                                                {
                                                    let tgt = link.clone();
                                                    rsx! { button { r#type: "button", class: "w-full text-left px-2 py-1 rounded hover:bg-sidebar-accent/60 text-primary truncate cursor-pointer", onclick: move |_| state.open_wikilink(&tgt), "[[{link}]]" } }
                                                }
                                            }
                                        }
                                    }
                                }
                                RightPanel::Properties => {
                                    let tags = cur_path.as_deref().map(|p| state.tags_for(p)).unwrap_or_default();
                                    rsx! {
                                        div { class: "rounded-lg bg-muted/70 px-2.5 py-1 flex items-center justify-between font-medium",
                                            span { "Tags" }
                                            span { class: "text-muted-foreground", "{tags.len()}" }
                                        }
                                        if tags.is_empty() {
                                            p { class: "px-2 pt-2 text-muted-foreground", "No tags in this document." }
                                        } else {
                                            div { class: "flex flex-wrap gap-1 pt-1",
                                                for t in tags {
                                                    span { class: "px-2 py-0.5 rounded bg-primary/15 text-primary font-mono text-xs", "#{t}" }
                                                }
                                            }
                                        }
                                    }
                                }
                                RightPanel::Outline => {
                                    let headings: Vec<(u8, String)> = active_note.as_ref().map(|n| {
                                        parse_document_blocks(n.kind, &n.content)
                                            .into_iter()
                                            .filter_map(|b| match b.kind {
                                                BlockKind::Heading { level, text } => Some((level, text)),
                                                _ => None,
                                            })
                                            .collect()
                                    }).unwrap_or_default();
                                    rsx! {
                                        div { class: "rounded-lg bg-muted/70 px-2.5 py-1 flex items-center justify-between font-medium",
                                            span { "Outline" }
                                            span { class: "text-muted-foreground", "{headings.len()}" }
                                        }
                                        if headings.is_empty() {
                                            p { class: "px-2 pt-2 text-muted-foreground", "No headings in this document." }
                                        } else {
                                            for (lvl, txt) in headings {
                                                div {
                                                    style: "padding-left: {(lvl.saturating_sub(1) as usize) * 10 + 8}px;",
                                                    class: "py-1 text-foreground/85 truncate",
                                                    "{txt}"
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

            // Bottom Status Bar (Desktop Parity)
            footer { class: "h-6 shrink-0 border-t border-border/60 bg-background px-3 flex items-center justify-between text-[11px] text-muted-foreground/80 select-none",
                div { class: "flex items-center gap-3",
                    span { class: "font-medium text-foreground/80",
                        {
                            let vname = vault_name.as_deref().unwrap_or("Vault");
                            let store = if (state.indexeddb_ready)() { "IndexedDB" } else { "Local" };
                            format!("Orynthia Web · {vname} · {store}")
                        }
                    }
                    if let Some(msg) = (state.status_message)() {
                        span { class: "text-primary", "{msg}" }
                    }
                }
                div { class: "flex items-center gap-4",
                    if active_note.is_some() {
                        span { "{lines} lines" }
                        button {
                            r#type: "button",
                            class: "hover:text-foreground cursor-pointer",
                            onclick: move |_| state.word_wrap.set(!(state.word_wrap)()),
                            if (state.word_wrap)() { "Wrap: On" } else { "Wrap: Off" }
                        }
                    }
                    span { "{words} words · {chars} chars" }
                    span { "{(state.editor_font_size)()}px" }
                    span { if dark { "Dark theme" } else { "Light theme" } }
                }
            }

            // About Orynthia Dialog (replaces separate Desktop About window)
            Dialog {
                open: (state.about_open)(),
                on_open_change: move |open| state.about_open.set(open),
                DialogOverlay {
                    dismiss: DismissBehavior {
                        escape_key: true,
                        outside_pointer: true,
                        focus_outside: false,
                    },
                }
                DialogContent {
                    class: "w-full max-w-sm rounded-xl border border-border bg-card p-6 shadow-2xl space-y-4 text-center",
                    div { class: "flex flex-col items-center gap-2",
                        img { src: crate::APP_LOGO, alt: "Orynthia", class: "h-12 w-12 rounded-xl" }
                        DialogTitle { class: "text-base font-semibold", "Orynthia Web" }
                        Badge { variant: BadgeVariant::Secondary, "v{env!(\"CARGO_PKG_VERSION\")}" }
                    }
                    DialogDescription { class: "text-xs text-muted-foreground leading-relaxed",
                        "Local-first Markdown workspace, infinite vector canvas, visual database ERD studio, and knowledge graph built purely in Rust & WebAssembly."
                    }
                    div { class: "pt-1",
                        Button {
                            variant: ButtonVariant::Primary,
                            size: ButtonSize::Sm,
                            onclick: move |_| state.about_open.set(false),
                            "Close"
                        }
                    }
                }
            }
        }
    }
}
