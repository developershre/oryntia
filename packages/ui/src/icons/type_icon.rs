use dioxus::prelude::*;

/// Canvas text tool.
#[component]
pub fn TypeIcon(#[props(default = 16)] size: u32, #[props(default)] class: String) -> Element {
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
            path { d: "M4 6h16" }
            path { d: "M12 6v13" }
            path { d: "M9 19h6" }
        }
    }
}
