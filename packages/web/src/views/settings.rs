use dioxus::prelude::*;
use ui::components::ui::badge::{Badge, BadgeVariant};
use ui::components::ui::button::{Button, ButtonSize, ButtonVariant};
use ui::components::ui::switch::Switch;
use ui::icons::{ArrowLeftIcon, SettingsIcon};

use crate::state::{ActivePage, EditorMode, WebState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WebSettingsSection {
    General,
    Editor,
    Appearance,
    Vault,
}

/// Full-page Settings view for Orynthia Web (mirrors the Desktop Settings window inside a workspace page).
#[component]
pub fn SettingsView() -> Element {
    let mut state = use_context::<WebState>();
    let mut section = use_signal(|| WebSettingsSection::General);
    let dark = (state.dark_mode)();
    let mode = (state.editor_mode)();
    let font_size = (state.editor_font_size)();
    let line_width = (state.editor_line_width)();
    let word_wrap = (state.word_wrap)();
    let left_open = (state.left_sidebar_open)();
    let right_open = (state.right_sidebar_open)();
    let vault_name = (state.vault_name)().unwrap_or_else(|| "My Vault".to_string());
    let note_count = (state.notes)().len();

    rsx! {
        div { class: "flex-1 flex flex-col min-h-0 overflow-hidden bg-background",
            // Page Header
            div { class: "h-10 shrink-0 px-4 border-b border-border flex items-center justify-between text-xs",
                div { class: "flex items-center gap-2",
                    Button {
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Sm,
                        class: "h-7 px-2 gap-1 text-muted-foreground hover:text-foreground",
                        onclick: move |_| state.active_page.set(ActivePage::Workspace),
                        ArrowLeftIcon { size: 14 }
                        "Workspace"
                    }
                    div { class: "h-4 w-px bg-border" }
                    SettingsIcon { size: 15, class: "text-primary" }
                    span { class: "font-semibold text-foreground", "Settings" }
                }
                Badge { variant: BadgeVariant::Outline, "Browser Vault" }
            }

            // Desktop-style 2-Column Settings Body
            div { class: "flex-1 flex min-h-0 overflow-hidden",
                aside { class: "w-52 shrink-0 border-r border-border bg-muted/20 p-2.5 space-y-1 select-none",
                    div { class: "px-2.5 py-1 text-[10px] font-semibold uppercase tracking-wider text-muted-foreground",
                        "Options"
                    }
                    for (sec, label) in [
                        (WebSettingsSection::General, "General"),
                        (WebSettingsSection::Editor, "Editor"),
                        (WebSettingsSection::Appearance, "Appearance"),
                        (WebSettingsSection::Vault, "Vault & Storage"),
                    ] {
                        button {
                            r#type: "button",
                            class: if section() == sec {
                                "w-full text-left px-3 py-1.5 rounded-md text-xs font-medium bg-accent text-foreground cursor-pointer"
                            } else {
                                "w-full text-left px-3 py-1.5 rounded-md text-xs text-muted-foreground hover:bg-accent/60 hover:text-foreground cursor-pointer"
                            },
                            onclick: move |_| section.set(sec),
                            "{label}"
                        }
                    }
                }

                div { class: "flex-1 overflow-y-auto p-6",
                    div { class: "max-w-2xl space-y-4",
                        match section() {
                            WebSettingsSection::General => rsx! {
                                div { class: "space-y-1",
                                    h2 { class: "text-base font-semibold", "General" }
                                    p { class: "text-xs text-muted-foreground", "Workspace panels and default behavior." }
                                }
                                div { class: "rounded-lg border border-border/80 bg-card/40 divide-y divide-border/70",
                                    div { class: "px-4 py-3 flex items-center justify-between gap-4",
                                        div {
                                            div { class: "text-sm font-medium", "Left Sidebar" }
                                            div { class: "text-xs text-muted-foreground", "Show File Explorer, Search, and Tags sidebar." }
                                        }
                                        Switch {
                                            checked: left_open,
                                            on_checked_change: move |next| state.left_sidebar_open.set(next),
                                        }
                                    }
                                    div { class: "px-4 py-3 flex items-center justify-between gap-4",
                                        div {
                                            div { class: "text-sm font-medium", "Right Sidebar" }
                                            div { class: "text-xs text-muted-foreground", "Show Backlinks, Outgoing Links, Properties, and Outline." }
                                        }
                                        Switch {
                                            checked: right_open,
                                            on_checked_change: move |next| state.right_sidebar_open.set(next),
                                        }
                                    }
                                }
                            },
                            WebSettingsSection::Editor => rsx! {
                                div { class: "space-y-1",
                                    h2 { class: "text-base font-semibold", "Editor" }
                                    p { class: "text-xs text-muted-foreground", "Customize Markdown editing and typography." }
                                }
                                div { class: "rounded-lg border border-border/80 bg-card/40 divide-y divide-border/70",
                                    div { class: "px-4 py-3 flex items-center justify-between gap-4",
                                        div {
                                            div { class: "text-sm font-medium", "Editing Mode" }
                                            div { class: "text-xs text-muted-foreground", "Choose Live Preview, Split View, or Source Mode." }
                                        }
                                        div { class: "flex items-center gap-1",
                                            for (m, lbl) in [
                                                (EditorMode::Hybrid, "Preview"),
                                                (EditorMode::Split, "Split"),
                                                (EditorMode::Source, "Source"),
                                            ] {
                                                Button {
                                                    variant: if mode == m { ButtonVariant::Primary } else { ButtonVariant::Outline },
                                                    size: ButtonSize::Sm,
                                                    class: "h-7 text-xs",
                                                    onclick: move |_| state.editor_mode.set(m),
                                                    "{lbl}"
                                                }
                                            }
                                        }
                                    }
                                    div { class: "px-4 py-3 flex items-center justify-between gap-4",
                                        div {
                                            div { class: "text-sm font-medium", "Font Size" }
                                            div { class: "text-xs text-muted-foreground", "Editor and preview font size ({font_size}px)." }
                                        }
                                        div { class: "flex items-center gap-1.5",
                                            Button {
                                                variant: ButtonVariant::Outline,
                                                size: ButtonSize::Sm,
                                                class: "h-7 w-7 p-0",
                                                onclick: move |_| state.adjust_font_size(-1),
                                                "−"
                                            }
                                            span { class: "w-11 text-center font-mono text-xs", "{font_size}px" }
                                            Button {
                                                variant: ButtonVariant::Outline,
                                                size: ButtonSize::Sm,
                                                class: "h-7 w-7 p-0",
                                                onclick: move |_| state.adjust_font_size(1),
                                                "+"
                                            }
                                        }
                                    }
                                    div { class: "px-4 py-3 flex items-center justify-between gap-4",
                                        div {
                                            div { class: "text-sm font-medium", "Readable Line Width" }
                                            div { class: "text-xs text-muted-foreground", "Maximum column width in Preview mode." }
                                        }
                                        div { class: "flex items-center gap-1",
                                            for w in [640u32, 720, 840, 960] {
                                                Button {
                                                    variant: if line_width == w { ButtonVariant::Primary } else { ButtonVariant::Outline },
                                                    size: ButtonSize::Sm,
                                                    class: "h-7 px-2 text-xs",
                                                    onclick: move |_| state.editor_line_width.set(w),
                                                    "{w}px"
                                                }
                                            }
                                        }
                                    }
                                    div { class: "px-4 py-3 flex items-center justify-between gap-4",
                                        div {
                                            div { class: "text-sm font-medium", "Word Wrap" }
                                            div { class: "text-xs text-muted-foreground", "Wrap long lines in Source mode." }
                                        }
                                        Switch {
                                            checked: word_wrap,
                                            on_checked_change: move |next| state.word_wrap.set(next),
                                        }
                                    }
                                }
                            },
                            WebSettingsSection::Appearance => rsx! {
                                div { class: "space-y-1",
                                    h2 { class: "text-base font-semibold", "Appearance" }
                                    p { class: "text-xs text-muted-foreground", "Theme and visual preferences." }
                                }
                                div { class: "rounded-lg border border-border/80 bg-card/40 divide-y divide-border/70",
                                    div { class: "px-4 py-3 flex items-center justify-between gap-4",
                                        div {
                                            div { class: "text-sm font-medium", "Dark Theme" }
                                            div { class: "text-xs text-muted-foreground", "Use dark color palette across workspace." }
                                        }
                                        Switch {
                                            checked: dark,
                                            on_checked_change: move |next| state.dark_mode.set(next),
                                        }
                                    }
                                }
                            },
                            WebSettingsSection::Vault => rsx! {
                                div { class: "space-y-1",
                                    h2 { class: "text-base font-semibold", "Vault & Storage" }
                                    p { class: "text-xs text-muted-foreground", "Local browser storage details." }
                                }
                                div { class: "rounded-lg border border-border/80 bg-card/40 divide-y divide-border/70",
                                    div { class: "px-4 py-3 flex items-center justify-between gap-4",
                                        div {
                                            div { class: "text-sm font-medium", "Active Vault" }
                                            div { class: "text-xs text-muted-foreground", "{vault_name} ({note_count} documents)" }
                                        }
                                        Badge {
                                            variant: BadgeVariant::Secondary,
                                            if (state.indexeddb_ready)() { "IndexedDB" } else { "Local" }
                                        }
                                    }
                                    div { class: "px-4 py-3 flex items-center justify-between gap-4",
                                        div {
                                            div { class: "text-sm font-medium", "Quick Actions" }
                                            div { class: "text-xs text-muted-foreground", "Open About dialog to view version and capabilities." }
                                        }
                                        Button {
                                            variant: ButtonVariant::Outline,
                                            size: ButtonSize::Sm,
                                            onclick: move |_| state.about_open.set(true),
                                            "About Orynthia"
                                        }
                                    }
                                }
                            },
                        }
                    }
                }
            }
        }
    }
}
