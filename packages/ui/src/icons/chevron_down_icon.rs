use dioxus::prelude::*;

/// Chevron down icon. (Iconex Duotone)
#[component]
pub fn ChevronDownIcon(#[props(default = 16)] size: u32, #[props(default)] class: String) -> Element {
    rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            class: "shrink-0 {class}",
            path { d: "M5 9L12 15", width: "1.5", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round" }
            path { d: "M12 15L19 9", width: "1.5", opacity: "0.2", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round" }
        }
    }
}