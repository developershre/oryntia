use dioxus::prelude::*;

/// Document / reading icon. (Iconex Duotone)
#[component]
pub fn BookOpenIcon(#[props(default = 16)] size: u32, #[props(default)] class: String) -> Element {
    rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            class: "shrink-0 {class}",
            path { d: "M3.25 6C3.25 3.37665 5.37665 1.25 8 1.25H16C18.6234 1.25 20.75 3.37665 20.75 6V18C20.75 20.6234 18.6234 22.75 16 22.75H8C5.37665 22.75 3.25 20.6234 3.25 18V6Z", opacity: "0.3", fill: "currentColor" }
            path { d: "M8 7H16", width: "1.5", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round" }
            path { d: "M8 12H16", width: "1.5", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round" }
            path { d: "M8 17H12", width: "1.5", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round" }
        }
    }
}