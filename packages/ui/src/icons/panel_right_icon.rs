use dioxus::prelude::*;

/// Right sidebar toggle icon.
#[component]
pub fn PanelRightIcon(
    #[props(default = 16)] size: u32,
    #[props(default)] class: String,
) -> Element {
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
            rect { width: "18", height: "18", x: "3", y: "3", rx: "3" }
            path { d: "M15 3v18" }
        }
    }
}
