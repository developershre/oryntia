use dioxus::prelude::*;

/// Clock / time icon. (Iconex Duotone)
#[component]
pub fn ClockIcon(#[props(default = 16)] size: u32, #[props(default)] class: String) -> Element {
    rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            class: "shrink-0 {class}",
            path { d: "M7 1.25C3.82436 1.25 1.25 3.82436 1.25 7V17C1.25 20.1756 3.82436 22.75 7 22.75H17C20.1756 22.75 22.75 20.1756 22.75 17V7C22.75 3.82436 20.1756 1.25 17 1.25H7Z", opacity: "0.3", fill_rule: "evenodd", clip_rule: "evenodd", fill: "currentColor" }
            path { d: "M12 7V11.75C12 11.9074 12.0741 12.0556 12.2 12.15L16 15", width: "1.5", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round" }
        }
    }
}