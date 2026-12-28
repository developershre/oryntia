use dioxus::prelude::*;

/// Search icon. (Iconex Duotone)
#[component]
pub fn SearchIcon(#[props(default = 16)] size: u32, #[props(default)] class: String) -> Element {
    rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            class: "shrink-0 {class}",
            circle { cx: "11", cy: "11", r: "8", opacity: "0.3", fill: "currentColor" }
            path { d: "M18.0419 18.5L21.5 21.9578", width: "1.5", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round" }
        }
    }
}