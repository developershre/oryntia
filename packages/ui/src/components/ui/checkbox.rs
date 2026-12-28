//! Checkbox: a control that allows the user to toggle between checked and not checked.
use super::utils::merge_classes;
use dioxus::prelude::*;

#[component]
pub fn Checkbox(
    #[props(default)] checked: bool,
    #[props(default)] disabled: bool,
    #[props(default)] class: String,
    #[props(default)] on_checked_change: Option<EventHandler<bool>>,
) -> Element {
    let base = if checked {
        "peer size-4 shrink-0 rounded-[4px] border border-primary bg-primary text-primary-foreground shadow-xs transition-shadow outline-none focus-visible:border-ring focus-visible:ring-ring/50 focus-visible:ring-[3px] disabled:cursor-not-allowed disabled:opacity-50 inline-flex items-center justify-center cursor-pointer"
    } else {
        "peer size-4 shrink-0 rounded-[4px] border border-input dark:bg-input/30 shadow-xs transition-shadow outline-none focus-visible:border-ring focus-visible:ring-ring/50 focus-visible:ring-[3px] disabled:cursor-not-allowed disabled:opacity-50 inline-flex items-center justify-center cursor-pointer"
    };
    let class = merge_classes(base.to_string(), &class);

    rsx! {
        button {
            r#type: "button",
            role: "checkbox",
            "aria-checked": checked.to_string(),
            "data-state": if checked { "checked" } else { "unchecked" },
            "data-slot": "checkbox",
            disabled,
            class,
            onclick: move |_| {
                if !disabled {
                    if let Some(cb) = &on_checked_change {
                        cb.call(!checked);
                    }
                }
            },
            if checked {
                svg {
                    class: "size-3.5",
                    view_box: "0 0 16 16",
                    fill: "none",
                    stroke: "currentColor",
                    stroke_width: "2.2",
                    stroke_linecap: "round",
                    stroke_linejoin: "round",
                    polyline { points: "3.5,8.5 6.5,11.5 12.5,4.5" }
                }
            }
        }
    }
}
