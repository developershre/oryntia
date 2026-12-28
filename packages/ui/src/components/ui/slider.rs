//! Slider: an input where the user selects a value from within a given range.
use super::utils::merge_classes;
use dioxus::prelude::*;

#[component]
pub fn Slider(
    #[props(default = 0.0)] value: f64,
    #[props(default = 0.0)] min: f64,
    #[props(default = 100.0)] max: f64,
    #[props(default = 1.0)] step: f64,
    #[props(default)] disabled: bool,
    #[props(default)] class: String,
    #[props(default)] on_value_change: Option<EventHandler<f64>>,
) -> Element {
    let class = merge_classes(
        "w-full accent-primary h-1.5 rounded-full bg-muted cursor-pointer disabled:opacity-50 disabled:cursor-not-allowed".to_string(),
        &class,
    );
    rsx! {
        input {
            r#type: "range",
            min: "{min}",
            max: "{max}",
            step: "{step}",
            value: "{value}",
            disabled,
            "data-slot": "slider",
            class,
            oninput: move |e| {
                if let Ok(v) = e.value().parse::<f64>() {
                    if let Some(cb) = &on_value_change {
                        cb.call(v);
                    }
                }
            },
        }
    }
}
