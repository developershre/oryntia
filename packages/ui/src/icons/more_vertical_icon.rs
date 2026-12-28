use dioxus::prelude::*;

/// More options menu icon. (Iconex Duotone)
#[component]
pub fn MoreVerticalIcon(#[props(default = 16)] size: u32, #[props(default)] class: String) -> Element {
    rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            class: "shrink-0 {class}",
            path { d: "M12 1.25C6.06294 1.25 1.25 6.06294 1.25 12C1.25 17.9371 6.06294 22.75 12 22.75C17.9371 22.75 22.75 17.9371 22.75 12C22.75 6.06294 17.9371 1.25 12 1.25Z", opacity: "0.3", fill_rule: "evenodd", clip_rule: "evenodd", fill: "currentColor" }
            circle { cx: "7.0498", cy: "12.0498", r: "1.25", fill: "currentColor" }
            circle { cx: "12.0498", cy: "12.0498", r: "1.25", fill: "currentColor" }
            circle { cx: "17.0498", cy: "12.0498", r: "1.25", fill: "currentColor" }
        }
    }
}