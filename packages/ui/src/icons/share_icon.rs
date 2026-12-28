use dioxus::prelude::*;

/// Share icon. (Iconex Duotone)
#[component]
pub fn ShareIcon(#[props(default = 16)] size: u32, #[props(default)] class: String) -> Element {
    rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            class: "shrink-0 {class}",
            circle { width: "1.5", cx: "17.5", cy: "4.5", r: "2.5", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round", fill: "currentColor" }
            circle { width: "1.5", cx: "5.5", cy: "11.5", r: "2.5", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round", fill: "currentColor" }
            path { d: "M15 6L8 10", width: "1.5", opacity: "0.3", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round" }
            path { d: "M7.5 13.5L15 18", width: "1.5", opacity: "0.3", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round" }
            circle { width: "1.5", cx: "17.5", cy: "19.5", r: "2.5", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round", fill: "currentColor" }
        }
    }
}