use dioxus::prelude::*;

/// Diagonal expand / pop-out icon. (Iconex Duotone)
#[component]
pub fn ArrowDiagonalIcon(#[props(default = 16)] size: u32, #[props(default)] class: String) -> Element {
    rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            class: "shrink-0 {class}",
            path { d: "M8.92293 19.6923L5.30754 19.6923C4.75526 19.6923 4.30754 19.2446 4.30754 18.6923L4.30754 15.0769", width: "1.5", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round" }
            path { d: "M5.07681 18.9232L10.4614 13.5386", width: "1.5", opacity: "0.2", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round" }
            path { d: "M19.6918 8.92293L19.6918 5.30754C19.6918 4.75526 19.2441 4.30754 18.6918 4.30754L15.0764 4.30754", width: "1.5", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round" }
            path { d: "M18.9227 5.07681L13.5381 10.4614", width: "1.5", opacity: "0.2", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round" }
        }
    }
}