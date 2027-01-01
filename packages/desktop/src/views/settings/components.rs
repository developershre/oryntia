use dioxus::prelude::*;
use ui::components::ui::button::{Button, ButtonSize, ButtonVariant};
use ui::components::ui::kbd::Kbd;
use ui::components::ui::switch::Switch;
use ui::icons::{
    CommandIcon, CopyIcon, FilePlusIcon, FolderOpenIcon, GridIcon, InfoIcon, LinkIcon,
    NetworkIcon, PanelLeftIcon, RestoreIcon, SearchIcon, SettingsIcon, SparklesIcon, SunIcon,
    TagIcon,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SettingsSection {
    General,
    Appearance,
    Interface,
    Editor,
    FilesAndLinks,
    Hotkeys,
    Assistant,
    Performance,
    CorePlugins,
    About,
    // Core plugins
    PluginBacklinks,
    PluginCanvas,
    PluginCommandPalette,
    PluginDailyNotes,
    PluginFileRecovery,
    PluginQuickSwitcher,
    PluginTemplates,
}

impl SettingsSection {
    pub(super) const fn description(self) -> &'static str {
        match self {
            Self::General => "Language, storage paths, vault index, and workspace startup behavior.",
            Self::Appearance => "Color theme, typography, and visual styling preferences.",
            Self::Interface => "Default sidebar visibility, ribbon, and layout behavior.",
            Self::Editor => "Editing mode, font size, line width, and Markdown authoring options.",
            Self::FilesAndLinks => "Link resolution, attachments, and file management defaults.",
            Self::Hotkeys => "Customize keyboard shortcuts across the workspace.",
            Self::Assistant => "Configure AI providers, models, and vault context grounding.",
            Self::Performance => "GPU acceleration, memory trimming, and database maintenance.",
            Self::CorePlugins => "Enable or disable built-in Orynthia workspace capabilities.",
            Self::About => "Version details, architecture, and local-first storage overview.",
            Self::PluginBacklinks => "Show incoming and outgoing note references in the right sidebar.",
            Self::PluginCanvas => "Infinite spatial whiteboard for notes, shapes, and diagrams.",
            Self::PluginCommandPalette => "Quickly run workspace actions from the keyboard.",
            Self::PluginDailyNotes => "Create and open dated daily journal notes automatically.",
            Self::PluginFileRecovery => "Periodic snapshots and safe recovery for note edits.",
            Self::PluginQuickSwitcher => "Jump to any note, canvas, or schema in your vault.",
            Self::PluginTemplates => "Reusable Markdown, Canvas, and Database starter templates.",
        }
    }

    pub(super) const OPTIONS: [Self; 10] = [
        Self::General,
        Self::Appearance,
        Self::Interface,
        Self::Editor,
        Self::FilesAndLinks,
        Self::Hotkeys,
        Self::Assistant,
        Self::Performance,
        Self::CorePlugins,
        Self::About,
    ];

    pub(super) const CORE_PLUGINS: [Self; 7] = [
        Self::PluginBacklinks,
        Self::PluginCanvas,
        Self::PluginCommandPalette,
        Self::PluginDailyNotes,
        Self::PluginFileRecovery,
        Self::PluginQuickSwitcher,
        Self::PluginTemplates,
    ];

    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance",
            Self::Interface => "Interface",
            Self::Editor => "Editor",
            Self::FilesAndLinks => "Files and links",
            Self::Hotkeys => "Hotkeys",
            Self::Assistant => "AI Assistant",
            Self::Performance => "Performance",
            Self::CorePlugins => "Core plugins",
            Self::About => "About",
            Self::PluginBacklinks => "Backlinks",
            Self::PluginCanvas => "Canvas",
            Self::PluginCommandPalette => "Command palette",
            Self::PluginDailyNotes => "Daily notes",
            Self::PluginFileRecovery => "File recovery",
            Self::PluginQuickSwitcher => "Quick switcher",
            Self::PluginTemplates => "Templates",
        }
    }
}

#[component]
pub(super) fn HotkeyRow(label: &'static str, keys: &'static str) -> Element {
    rsx! {
        div { class: "px-4 py-3 flex items-center justify-between gap-3",
            span { class: "text-sm text-foreground", "{label}" }
            Kbd { class: "lowercase", "{keys}" }
        }
    }
}

#[component]
pub(super) fn EditableHotkeyRow(
    label: &'static str,
    keys: String,
    recording: bool,
    customized: bool,
    conflict: Option<String>,
    on_start_record: EventHandler<MouseEvent>,
    on_reset: EventHandler<MouseEvent>,
) -> Element {
    rsx! {
        div { class: "px-4 py-2.5 flex items-center justify-between gap-3",
            div { class: "min-w-0",
                div { class: "text-sm text-foreground truncate", "{label}" }
                if let Some(msg) = conflict {
                    div { class: "text-[11px] text-amber-500 mt-0.5 truncate", "{msg}" }
                }
            }
            div { class: "flex items-center gap-1.5 shrink-0",
                if customized {
                    button {
                        r#type: "button",
                        title: "Reset to default",
                        class: "h-7 px-2 rounded border border-border/70 text-[11px] text-muted-foreground hover:text-foreground hover:bg-accent cursor-pointer",
                        onclick: move |e| on_reset.call(e),
                        "reset"
                    }
                }
                button {
                    r#type: "button",
                    title: if recording {
                        "Press keys to assign, or esc to cancel"
                    } else {
                        "Click to change shortcut"
                    },
                    class: if recording {
                        "h-7 min-w-28 px-2.5 rounded border border-primary bg-primary/15 text-primary font-mono text-[11px] lowercase cursor-pointer"
                    } else {
                        "h-7 min-w-20 px-2.5 rounded border border-border bg-muted/50 hover:bg-accent hover:border-primary/40 text-foreground font-mono text-[11px] lowercase cursor-pointer transition-colors"
                    },
                    onclick: move |e| on_start_record.call(e),
                    if recording {
                        "press keys..."
                    } else {
                        "{keys}"
                    }
                }
            }
        }
    }
}

#[component]
pub(super) fn CorePluginToggleRow(
    name: &'static str,
    desc: &'static str,
    enabled: bool,
    on_toggle: EventHandler<bool>,
    on_open: EventHandler<MouseEvent>,
) -> Element {
    rsx! {
        div { class: "px-4 py-3 flex items-center justify-between gap-4",
            div { class: "space-y-0.5 min-w-0",
                div { class: "text-sm font-medium text-foreground", "{name}" }
                div { class: "text-xs text-muted-foreground", "{desc}" }
            }
            div { class: "flex items-center gap-2.5 shrink-0",
                if enabled {
                    Button {
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Sm,
                        class: "h-7 px-2 text-xs text-muted-foreground",
                        onclick: move |e| on_open.call(e),
                        SettingsIcon { size: 14 }
                    }
                }
                Switch {
                    checked: enabled,
                    on_checked_change: move |v| on_toggle.call(v),
                }
            }
        }
    }
}

pub(super) fn section_icon(section: SettingsSection) -> Element {
    match section {
        SettingsSection::General => rsx! { SettingsIcon { size: 15 } },
        SettingsSection::Appearance => rsx! { SunIcon { size: 15 } },
        SettingsSection::Interface => rsx! { PanelLeftIcon { size: 15 } },
        SettingsSection::Editor => rsx! { FilePlusIcon { size: 15 } },
        SettingsSection::Performance => rsx! { NetworkIcon { size: 15 } },
        SettingsSection::FilesAndLinks => rsx! { FolderOpenIcon { size: 15 } },
        SettingsSection::Hotkeys => rsx! { CommandIcon { size: 15 } },
        SettingsSection::Assistant => rsx! { SparklesIcon { size: 15 } },
        SettingsSection::CorePlugins => rsx! { TagIcon { size: 15 } },
        SettingsSection::About => rsx! { InfoIcon { size: 15 } },
        SettingsSection::PluginBacklinks => rsx! { LinkIcon { size: 15 } },
        SettingsSection::PluginCanvas => rsx! { GridIcon { size: 15 } },
        SettingsSection::PluginCommandPalette => rsx! { CommandIcon { size: 15 } },
        SettingsSection::PluginDailyNotes => rsx! { FilePlusIcon { size: 15 } },
        SettingsSection::PluginFileRecovery => rsx! { RestoreIcon { size: 15 } },
        SettingsSection::PluginQuickSwitcher => rsx! { SearchIcon { size: 15 } },
        SettingsSection::PluginTemplates => rsx! { CopyIcon { size: 15 } },
    }
}
