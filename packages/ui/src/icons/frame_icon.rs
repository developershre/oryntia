use dioxus::prelude::*;

/// Canvas frame (rounded rectangle) tool.
#[component]
pub fn FrameIcon(#[props(default = 16)] size: u32, #[props(default)] class: String) -> Element {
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
            rect { x: "3", y: "6", width: "18", height: "12", rx: "6" }
        }
    }
}
