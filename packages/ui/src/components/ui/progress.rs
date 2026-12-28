//! Progress: displays an indicator showing the completion progress of a task.
use super::utils::merge_classes;
use dioxus::prelude::*;

#[component]
pub fn Progress(
    #[props(default = 0.0)] value: f64,
    #[props(default = 100.0)] max: f64,
    #[props(default)] class: String,
) -> Element {
    let pct = if max > 0.0 {
        ((value / max) * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    let class = merge_classes(
        "bg-primary/20 relative h-2 w-full overflow-hidden rounded-full".to_string(),
        &class,
    );
    rsx! {
        div {
            role: "progressbar",
            "aria-valuemin": "0",
            "aria-valuemax": "{max}",
            "aria-valuenow": "{value}",
            "data-slot": "progress",
            class,
            div {
                "data-slot": "progress-indicator",
                class: "bg-primary h-full flex-1 transition-all duration-300 ease-out",
                style: "width: {pct}%;",
            }
        }
    }
}
