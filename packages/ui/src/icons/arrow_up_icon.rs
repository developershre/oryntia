use dioxus::prelude::*;

/// Up arrow icon. (Iconex Duotone)
#[component]
pub fn ArrowUpIcon(#[props(default = 16)] size: u32, #[props(default)] class: String) -> Element {
    rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            class: "shrink-0 {class}",
            path { d: "M8 8L11.2929 4.70711C11.6834 4.31658 12.3166 4.31658 12.7071 4.70711L16 8", width: "1.5", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round" }
            path { d: "M12 5L12 19", width: "1.5", opacity: "0.2", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round" }
        }
    }
}