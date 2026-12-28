use dioxus::prelude::*;

/// AI / lightning spark icon. (Iconex Duotone)
#[component]
pub fn SparklesIcon(#[props(default = 16)] size: u32, #[props(default)] class: String) -> Element {
    rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            class: "shrink-0 {class}",
            path { d: "M9.63428 14.3292V21.3964C9.63428 22.3112 10.8004 22.6975 11.3464 21.9635L19.0073 11.6676C19.6208 10.8429 19.0323 9.67139 18.0044 9.67139H14.365L9.63428 14.3292Z", opacity: "0.3", fill: "currentColor" }
            path { d: "M14.3651 2.60418C14.3651 1.68938 13.199 1.30316 12.6529 2.03708L4.99208 12.333C4.37851 13.1577 4.96707 14.3292 5.99493 14.3292H9.63431L14.3651 9.67146V2.60418Z", fill: "currentColor" }
        }
    }
}