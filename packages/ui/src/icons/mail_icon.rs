use dioxus::prelude::*;

/// Mail icon. (Iconex Duotone)
#[component]
pub fn MailIcon(#[props(default = 16)] size: u32, #[props(default)] class: String) -> Element {
    rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            class: "shrink-0 {class}",
            path { d: "M7 3.25C3.82436 3.25 1.25 5.82436 1.25 9V15C1.25 18.1756 3.82436 20.75 7 20.75H17C20.1756 20.75 22.75 18.1756 22.75 15V9C22.75 5.82436 20.1756 3.25 17 3.25H7Z", opacity: "0.3", fill_rule: "evenodd", clip_rule: "evenodd", fill: "currentColor" }
            path { d: "M6 9L10.8 12.6C11.5111 13.1333 12.4889 13.1333 13.2 12.6L18 9", width: "1.5", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round" }
        }
    }
}