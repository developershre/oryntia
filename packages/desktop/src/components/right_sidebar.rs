use dioxus::prelude::*;
use orynthia_core::{parse_document_blocks, BlockKind};
use ui::components::ui::badge::{Badge, BadgeVariant};
use ui::components::ui::context_menu::{
    ContextMenu, ContextMenuContent, ContextMenuItem, ContextMenuLabel, ContextMenuSeparator,
    ContextMenuTrigger,
};
use ui::components::ui::empty::{Empty, EmptyDescription, EmptyHeader, EmptyMedia};
use ui::components::ui::scroll_area::{ScrollArea, ScrollAreaOrientation, ScrollAreaViewport};
use ui::icons::NetworkIcon;

use crate::components::AssistantChat;
use crate::state::{LeftPanel, RightPanel, WorkspaceState};

/// Resizable right panel with icon tabs (Backlinks, Outgoing, Properties, Outline) and rounded pill headers.
#[component]
pub fn RightSidebar() -> Element {
    let mut state = use_context::<WorkspaceState>();
    let active = (state.right_panel)();
    let active_note = (state.active_note_path)();
    let backlinks = (state.backlinks)();
    let outgoing = (state.outgoing_links)();
    let tags = (state.active_tags)();
    let width = (state.right_sidebar_width)();
    let resizing = (state.resizing_right_sidebar)();
    let doc_kind = (state.active_doc_kind)();
    let content = (state.active_note_content)();

    let headings: Vec<(u8, String)> = if active == RightPanel::Outline && active_note.is_some() {
        parse_document_blocks(doc_kind, &content)
            .into_iter()
            .filter_map(|b| match b.kind {
                BlockKind::Heading { level, text } => Some((level, text)),
                _ => None,
            })
            .collect()
    } else {
        Vec::new()
    };

    rsx! {
        ContextMenu {
            ContextMenuTrigger { class: "relative flex shrink-0 min-h-0",
                // Left-edge drag handle for resizing the right sidebar
            div {
                title: "Drag to resize panel",
                class: if resizing {
                    "absolute top-0 left-0 bottom-0 w-1.5 cursor-col-resize bg-primary/60 z-20"
                } else {
                    "absolute top-0 left-0 bottom-0 w-1.5 cursor-col-resize hover:bg-primary/40 transition-colors z-20"
                },
                onmousedown: move |e: MouseEvent| {
                    e.prevent_default();
                    let mut st = state;
                    st.resizing_right_sidebar.set(true);
                    let min_w = crate::state::MIN_LEFT_SIDEBAR_WIDTH;
                    let max_w = crate::state::MAX_LEFT_SIDEBAR_WIDTH;
                    let start_w = (st.right_sidebar_width)();
                    spawn(async move {
                        let mut eval = document::eval(&format!(
                            r#"
                            const minW = {min_w};
                            const maxW = {max_w};
                            let latestW = {start_w};
                            let rafId = 0;
                            const aside = document.querySelector('[data-right-sidebar="true"]');
                            document.body.style.cursor = 'col-resize';
                            const applyW = () => {{
                                rafId = 0;
                                if (aside) aside.style.width = latestW + 'px';
                            }};
                            const onMove = (ev) => {{
                                latestW = Math.max(minW, Math.min(maxW, window.innerWidth - ev.clientX));
                                if (!rafId) rafId = requestAnimationFrame(applyW);
                            }};
                            const finish = () => {{
                                if (rafId) cancelAnimationFrame(rafId);
                                applyW();
                                window.removeEventListener('mousemove', onMove);
                                window.removeEventListener('mouseup', finish);
                                window.removeEventListener('blur', finish);
                                document.body.style.cursor = '';
                                dioxus.send(latestW);
                            }};
                            window.addEventListener('mousemove', onMove);
                            window.addEventListener('mouseup', finish);
                            window.addEventListener('blur', finish);
                            "#
                        ));
                        if let Ok(final_w) = eval.recv::<f64>().await {
                            let clamped = final_w.clamp(min_w, max_w);
                            st.right_sidebar_width.set(clamped);
                            st.resizing_right_sidebar.set(false);
                            st.save_app_setting("right_sidebar_width", &format!("{clamped:.0}"));
                            st.save_vault_workspace();
                        } else {
                            st.resizing_right_sidebar.set(false);
                        }
                    });
                },
            }

            aside {
                "data-print-hide": "true",
                "data-right-sidebar": "true",
                style: "width: {width}px;",
                class: if resizing {
                    "shrink-0 border-l border-sidebar-border bg-sidebar text-sidebar-foreground flex flex-col min-h-0 select-none"
                } else {
                    "shrink-0 border-l border-sidebar-border bg-sidebar text-sidebar-foreground flex flex-col min-h-0 select-none transition-[width] duration-200 ease-out"
                },

                // Panel body (panel selector tabs live in the titlebar)
                if active == RightPanel::Assistant {
                    AssistantChat { compact: true }
                } else if active_note.is_none() {
                    div { class: "flex-1 p-4 flex items-center justify-center min-h-0 overflow-hidden",
                        Empty { class: "border-none p-4",
                            EmptyHeader {
                                EmptyMedia {
                                    NetworkIcon { size: 18, class: "text-muted-foreground/70" }
                                }
                                EmptyDescription { class: "text-sm max-w-48",
                                    "Open a document to inspect backlinks, links, tags, and outline."
                                }
                            }
                        }
                    }
                } else {
                    ScrollArea {
                        orientation: ScrollAreaOrientation::Vertical,
                        class: "flex-1 min-h-0",
                        ScrollAreaViewport { class: "h-full w-full overflow-y-auto overflow-x-hidden p-3.5 space-y-3.5",
                            match active {
                                RightPanel::Backlinks => {
                                    if !(state.plugin_backlinks)() {
                                        rsx! {
                                            p { class: "px-2 text-sm text-muted-foreground",
                                                "Backlinks plugin is disabled in Settings → Core plugins."
                                            }
                                        }
                                    } else {
                                        rsx! {
                                            div { class: "space-y-2.5",
                                                div { class: "rounded-md bg-muted/70 px-3.5 py-2 flex items-center justify-between text-sm font-medium text-foreground",
                                                    span { "Linked mentions" }
                                                    span { class: "text-muted-foreground", "{backlinks.len()}" }
                                                }
                                                if backlinks.is_empty() {
                                                    p { class: "px-2 text-sm text-muted-foreground",
                                                        "No backlinks found."
                                                    }
                                                } else {
                                                    div { class: "space-y-1",
                                                        for bl in backlinks {
                                                            {
                                                                let path = bl.source_path.clone();
                                                                rsx! {
                                                                    button {
                                                                        r#type: "button",
                                                                        class: "w-full text-left px-2.5 py-2 rounded-md text-sm hover:bg-sidebar-accent/70 transition-colors",
                                                                        onclick: move |_| state.open_note(path.clone()),
                                                                        div { class: "font-medium text-foreground truncate", "{bl.source_title}" }
                                                                        div { class: "text-xs text-muted-foreground truncate", "[[{bl.target_text}]]" }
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
                                RightPanel::Outgoing => {
                                    if !(state.plugin_backlinks)() {
                                        rsx! {
                                            p { class: "px-2 text-sm text-muted-foreground",
                                                "Backlinks plugin is disabled in Settings → Core plugins."
                                            }
                                        }
                                    } else {
                                        rsx! {
                                            div { class: "space-y-2",
                                                div { class: "rounded-md bg-muted/70 px-3 py-1.5 flex items-center justify-between text-sm font-medium text-foreground",
                                                    span { "Outgoing links" }
                                                    span { class: "text-muted-foreground", "{outgoing.len()}" }
                                                }
                                                if outgoing.is_empty() {
                                                    p { class: "px-2 text-sm text-muted-foreground",
                                                        "No outgoing WikiLinks in this document."
                                                    }
                                                } else {
                                                    div { class: "space-y-1",
                                                        for link in outgoing {
                                                            {
                                                                let target_path = link.target_path.clone();
                                                                let target_text = link.target_text.clone();
                                                                let resolved = link.resolved;
                                                                rsx! {
                                                                    button {
                                                                        r#type: "button",
                                                                        class: "w-full flex items-center justify-between gap-2 px-2.5 py-2 rounded-md text-sm hover:bg-sidebar-accent/70 transition-colors",
                                                                        onclick: move |_| {
                                                                            if let Some(p) = target_path.clone() {
                                                                                state.open_note(p);
                                                                            } else {
                                                                                let base = target_text.split('|').next().unwrap_or(&target_text).split('#').next().unwrap_or(&target_text).trim().to_string();
                                                                                state.notify(&format!("\"{base}\" not found in vault"));
                                                                            }
                                                                        },
                                                                        span { class: if resolved { "text-primary truncate" } else { "text-muted-foreground truncate" },
                                                                            "[[{link.target_text}]]"
                                                                        }
                                                                        Badge {
                                                                            variant: if resolved { BadgeVariant::Secondary } else { BadgeVariant::Outline },
                                                                            class: "text-[10px] px-1.5 py-0 shrink-0",
                                                                            if resolved { "Linked" } else { "Missing" }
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
                                RightPanel::Properties => rsx! {
                                    div { class: "space-y-2",
                                        div { class: "rounded-md bg-muted/70 px-3 py-1.5 flex items-center justify-between text-sm font-medium text-foreground",
                                            span { "Indexed tags" }
                                            span { class: "text-muted-foreground", "{tags.len()}" }
                                        }
                                        if tags.is_empty() {
                                            p { class: "px-2 text-sm text-muted-foreground", "No tags found." }
                                        } else {
                                            div { class: "flex flex-wrap gap-1 px-1",
                                                for tag in tags {
                                                    {
                                                        let tag_owned = tag.clone();
                                                        rsx! {
                                                            button {
                                                                r#type: "button",
                                                                class: "cursor-pointer",
                                                                onclick: move |_| {
                                                                    state.left_sidebar_open.set(true);
                                                                    state.left_panel.set(LeftPanel::Tags);
                                                                    state.select_tag(Some(tag_owned.clone()));
                                                                },
                                                                Badge { variant: BadgeVariant::Secondary, class: "text-sm font-mono hover:bg-primary/20 hover:text-primary transition-colors",
                                                                    "#{tag}"
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                },
                                RightPanel::Outline => rsx! {
                                    div { class: "space-y-2",
                                        div { class: "rounded-md bg-muted/70 px-3 py-1.5 flex items-center justify-between text-sm font-medium text-foreground",
                                            span { "Outline" }
                                            span { class: "text-muted-foreground", "{headings.len()}" }
                                        }
                                        if headings.is_empty() {
                                            p { class: "px-2 text-sm text-muted-foreground",
                                                "No headings in this document."
                                            }
                                        } else {
                                            div { class: "space-y-0.5",
                                                for (level, text) in headings {
                                                    {
                                                        let pad = (level.saturating_sub(1) as usize) * 10 + 8;
                                                        rsx! {
                                                            div {
                                                                style: "padding-left: {pad}px;",
                                                                class: "py-1.5 pr-2.5 rounded-md text-sm text-sidebar-foreground/90 hover:bg-sidebar-accent/60 truncate",
                                                                "{text}"
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                },
                                RightPanel::Assistant => rsx! {},
                            }
                        }
                    }
                }
            }
            }
            ContextMenuContent { class: "min-w-44",
                ContextMenuLabel { "Right Panel" }
                if (state.plugin_backlinks)() {
                    ContextMenuItem {
                        onclick: move |_| state.right_panel.set(RightPanel::Backlinks),
                        "Backlinks"
                    }
                    ContextMenuItem {
                        onclick: move |_| state.right_panel.set(RightPanel::Outgoing),
                        "Outgoing Links"
                    }
                }
                ContextMenuItem {
                    onclick: move |_| state.right_panel.set(RightPanel::Properties),
                    "Tags & Properties"
                }
                ContextMenuItem {
                    onclick: move |_| state.right_panel.set(RightPanel::Outline),
                    "Document Outline"
                }
                ContextMenuItem {
                    onclick: move |_| state.right_panel.set(RightPanel::Assistant),
                    "AI Assistant"
                }
                ContextMenuSeparator {}
                ContextMenuItem {
                    onclick: move |_| state.right_sidebar_open.set(false),
                    "Hide Panel"
                }
            }
        }
    }
}
