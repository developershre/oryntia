use dioxus::prelude::*;

/// Orynthia geometric logo icon.
#[component]
pub fn OrynthiaLogo(#[props(default = 20)] size: u32, #[props(default)] class: String) -> Element {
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
            // Outer hexagon / vault frame
            path { d: "M12 2L20.5 7V17L12 22L3.5 17V7L12 2Z" }
            // Knowledge graph nodes & edges inside
            circle { cx: "12", cy: "8.5", r: "1.4", fill: "currentColor", stroke: "none" }
            circle { cx: "8.5", cy: "14.5", r: "1.4", fill: "currentColor", stroke: "none" }
            circle { cx: "15.5", cy: "14.5", r: "1.4", fill: "currentColor", stroke: "none" }
            path { d: "M12 8.5L8.5 14.5M12 8.5L15.5 14.5M8.5 14.5H15.5" }
        }
    }
}
