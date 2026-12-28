use dioxus::prelude::*;

/// Document outline / list icon.
#[component]
pub fn ListTreeIcon(#[props(default = 16)] size: u32, #[props(default)] class: String) -> Element {
    rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            class: "shrink-0 {class}",
            path { d: "M21 12h-8" }
            path { d: "M21 6H8" }
            path { d: "M21 18h-8" }
            path { d: "M3 6v4c0 1.1.9 2 2 2h3" }
            path { d: "M3 10v6c0 1.1.9 2 2 2h3" }
        }
    }
}
