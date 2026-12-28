use dioxus::prelude::*;

/// Window maximize icon (single square).
#[component]
pub fn MaximizeIcon(#[props(default = 16)] size: u32, #[props(default)] class: String) -> Element {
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
            rect { x: "4", y: "4", width: "16", height: "16", rx: "2.5" }
        }
    }
}
