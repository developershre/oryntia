use dioxus::prelude::*;

/// Split / layout columns icon. (Iconex Duotone)
#[component]
pub fn ColumnsIcon(#[props(default = 16)] size: u32, #[props(default)] class: String) -> Element {
    rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            class: "shrink-0 {class}",
            rect { x: "4", y: "4", width: "7", height: "4", rx: "2", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round", fill: "currentColor" }
            rect { x: "4", y: "11", width: "7", height: "10", rx: "2.5", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round", fill: "currentColor" }
            rect { x: "14", y: "4", width: "7", height: "10", rx: "2.5", opacity: "0.3", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round", fill: "currentColor" }
            rect { x: "14", y: "17", width: "7", height: "4", rx: "2", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round", fill: "currentColor" }
        }
    }
}