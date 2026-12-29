//! Template picker dialog: choose a Markdown template to insert into the
//! active note or to seed a brand new note.

use dioxus::prelude::*;

use ui::components::ui::button::{Button, ButtonSize, ButtonVariant};
use ui::components::ui::dialog::{
    Dialog, DialogContent, DialogDescription, DialogOverlay, DialogTitle, DismissBehavior,
};
use ui::components::ui::input::{Input, InputSize};
use ui::components::ui::label::Label;
use ui::icons::{FilePlusIcon, SearchIcon, SparklesIcon};

use crate::state::{TemplateMode, WorkspaceState};

/// Dialog listing the vault's Markdown templates.
///
/// In [`TemplateMode::Insert`] mode the chosen template is expanded and
/// appended to the active note; in [`TemplateMode::NewNote`] mode it creates
/// a new note pre-filled with the expanded template.
#[component]
pub fn TemplatePicker() -> Element {
    let state = use_context::<WorkspaceState>();
    let open = (state.template_picker_open)();
    let mode = (state.template_picker_mode)();
    let is_insert = mode == TemplateMode::Insert;
    let folder = (state.templates_folder)();
    let folder = if folder.trim().is_empty() {
        "Templates".to_string()
    } else {
        folder.trim().to_string()
    };

    // Only touch the filesystem while the dialog is actually visible.
    let templates = if open {
        state.filtered_templates()
    } else {
        Vec::new()
    };
    let template_count = templates.len();

    let mut query = use_signal(String::new);
    let mut selected = use_signal(|| 0usize);
    let mut note_title = use_signal(String::new);

    let active_idx = if template_count == 0 {
        0
    } else {
        selected().min(template_count - 1)
    };

    let primary_label = if is_insert {
        "Insert Template"
    } else {
        "Create Note"
    };
    let description = if is_insert {
        "Insert a template at the end of the active note."
    } else {
        "Create a new note pre-filled with the selected template."
    };

    // Shared action for clicks and the Enter key.
    let apply_selection = move |idx: usize| {
        let Some(entry) = state.filtered_templates().into_iter().nth(idx) else {
            return;
        };
        let mut s = state;
        match mode {
            TemplateMode::Insert => {
                s.insert_template(&entry.rel_path);
                s.close_template_picker();
            }
            TemplateMode::NewNote => {
                let typed = note_title().trim().to_string();
                let title = if typed.is_empty() {
                    entry.label.clone()
                } else {
                    typed
                };
                if s.create_note_from_template(title, Some(&entry.rel_path)) {
                    let mut t = note_title;
                    t.set(String::new());
                    s.close_template_picker();
                }
            }
        }
    };

    let create_blank = move || {
        let typed = note_title().trim().to_string();
        let title = if typed.is_empty() {
            "Untitled".to_string()
        } else {
            typed
        };
        let mut s = state;
        if s.create_note_from_template(title, None) {
            let mut t = note_title;
            t.set(String::new());
            s.close_template_picker();
        }
    };

    let close = move || {
        let mut q = query;
        let mut sel = selected;
        let mut t = note_title;
        state.close_template_picker();
        q.set(String::new());
        sel.set(0);
        t.set(String::new());
    };

    rsx! {
        Dialog {
            open,
            on_open_change: move |is_open: bool| {
                if !is_open {
                    close();
                }
            },
            DialogOverlay {
                dismiss: DismissBehavior {
                    escape_key: true,
                    outside_pointer: true,
                    focus_outside: false,
                },
            }
            DialogContent { class: "max-w-md p-0 overflow-hidden",
                div { class: "flex items-start gap-3 p-4 pb-3",
                    span { class: "mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-md bg-primary/10 text-primary",
                        FilePlusIcon { size: 16 }
                    }
                    div { class: "space-y-1",
                        DialogTitle { "{primary_label}" }
                        DialogDescription { "{description}" }
                    }
                }

                if !is_insert {
                    div { class: "px-4 pb-3 space-y-1.5",
                        Label { "Note Title" }
                        Input {
                            size: InputSize::Sm,
                            placeholder: "e.g. Rust Ownership",
                            value: note_title(),
                            on_value_change: move |val| note_title.set(val),
                            onkeydown: move |e: KeyboardEvent| {
                                if e.key() == Key::Enter {
                                    e.prevent_default();
                                    if template_count > 0 {
                                        apply_selection(active_idx);
                                    } else {
                                        create_blank();
                                    }
                                }
                            },
                        }
                    }
                }

                div { class: "px-4 pb-2",
                    div { class: "relative",
                        SearchIcon {
                            size: 13,
                            class: "absolute left-3 top-1/2 -translate-y-1/2 text-muted-foreground pointer-events-none"
                        }
                        Input {
                            size: InputSize::Sm,
                            placeholder: "Search templates...",
                            class: "pl-8 pr-3.5 bg-muted/30",
                            value: query(),
                            onmounted: move |evt: MountedEvent| {
                                spawn(async move {
                                    let _ = evt.set_focus(true).await;
                                });
                            },
                            on_value_change: move |val| {
                                query.set(val);
                                selected.set(0);
                            },
                            onkeydown: move |e: KeyboardEvent| {
                                match e.key() {
                                    Key::ArrowDown => {
                                        e.prevent_default();
                                        if template_count > 0 {
                                            selected.set((active_idx + 1) % template_count);
                                        }
                                    }
                                    Key::ArrowUp => {
                                        e.prevent_default();
                                        if template_count > 0 {
                                            selected.set(
                                                (active_idx + template_count - 1) % template_count,
                                            );
                                        }
                                    }
                                    Key::Enter => {
                                        e.prevent_default();
                                        if template_count > 0 {
                                            apply_selection(active_idx);
                                        } else if !is_insert {
                                            create_blank();
                                        }
                                    }
                                    Key::Escape => {
                                        e.prevent_default();
                                        close();
                                    }
                                    _ => {}
                                }
                            },
                        }
                    }
                }

                div { class: "max-h-72 min-h-24 overflow-y-auto p-1.5 space-y-0.5 text-xs border-t border-border",
                    if templates.is_empty() {
                        div { class: "px-4 py-6 text-center space-y-3",
                            div { class: "text-muted-foreground leading-relaxed",
                                if query().trim().is_empty() {
                                    span {
                                        "No templates yet. Add Markdown files to "
                                        code { class: "font-mono text-foreground", "{folder}/" }
                                        " to reuse them."
                                    }
                                } else {
                                    "No templates match your search."
                                }
                            }
                            if query().trim().is_empty() {
                                Button {
                                    variant: ButtonVariant::Secondary,
                                    size: ButtonSize::Sm,
                                    class: "gap-1.5",
                                    onclick: move |_| {
                                        let mut s = state;
                                        s.seed_default_templates();
                                        selected.set(0);
                                    },
                                    SparklesIcon { size: 13 }
                                    "Add starter templates"
                                }
                            }
                        }
                    } else {
                        for (idx, entry) in templates.iter().enumerate() {
                            {
                                let is_sel = idx == active_idx;
                                let entry = entry.clone();
                                let file_name = entry
                                    .rel_path
                                    .file_name()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or(".md")
                                    .to_string();
                                rsx! {
                                    button {
                                        r#type: "button",
                                        style: "scroll-margin: 6px;",
                                        class: if is_sel {
                                            "w-full flex items-center justify-between gap-3 rounded-md px-3 py-2 text-left bg-accent text-accent-foreground cursor-pointer"
                                        } else {
                                            "w-full flex items-center justify-between gap-3 rounded-md px-3 py-2 text-left hover:bg-accent/60 text-foreground cursor-pointer"
                                        },
                                        onmouseenter: move |_| selected.set(idx),
                                        onclick: move |_| apply_selection(idx),
                                        span { class: "truncate", "{entry.label}" }
                                        span { class: "text-[10px] text-muted-foreground font-mono shrink-0",
                                            "{file_name}"
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                div { class: "flex items-center justify-between gap-2 px-4 py-3 border-t border-border bg-muted/20",
                    span { class: "text-[10px] text-muted-foreground",
                        "{template_count} template(s) in {folder}/"
                    }
                    div { class: "flex items-center gap-2",
                        if is_insert {
                            Button {
                                variant: ButtonVariant::Ghost,
                                size: ButtonSize::Sm,
                                onclick: move |_| {
                                    let name = query().trim().to_string();
                                    let mut s = state;
                                    let name_ref: &str = if name.is_empty() {
                                        "Untitled Template"
                                    } else {
                                        &name
                                    };
                                    if let Some(rel) = s.create_template(name_ref) {
                                        s.open_note(rel);
                                        s.close_template_picker();
                                    }
                                },
                                "New Template"
                            }
                        }
                        if !is_insert {
                            Button {
                                variant: ButtonVariant::Ghost,
                                size: ButtonSize::Sm,
                                onclick: move |_| create_blank(),
                                "Blank Note"
                            }
                        }
                        Button {
                            variant: ButtonVariant::Secondary,
                            size: ButtonSize::Sm,
                            onclick: move |_| close(),
                            "Cancel"
                        }
                        Button {
                            size: ButtonSize::Sm,
                            disabled: is_insert && template_count == 0,
                            onclick: move |_| {
                                if template_count > 0 {
                                    apply_selection(active_idx);
                                } else if !is_insert {
                                    create_blank();
                                }
                            },
                            "{primary_label}"
                        }
                    }
                }
            }
        }
    }
}
