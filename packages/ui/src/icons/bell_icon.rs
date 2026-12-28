use dioxus::prelude::*;

/// Notification bell icon. (Iconex Duotone)
#[component]
pub fn BellIcon(#[props(default = 16)] size: u32, #[props(default)] class: String) -> Element {
    rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            class: "shrink-0 {class}",
            path { d: "M11.8261 2C8.46435 2 5.73912 4.72522 5.73912 8.08696V10.1795C5.73912 11.2798 5.03004 12.2422 4.46645 13.1872C4.17019 13.684 3.99999 14.2647 3.99999 14.8851C3.99999 16.488 5.14519 17.8633 6.7329 18.0834C8.30958 18.3021 10.2797 18.522 11.8261 18.522C13.3724 18.522 15.3426 18.3021 16.9192 18.0834C18.507 17.8633 19.6522 16.488 19.6522 14.8851C19.6522 14.2647 19.482 13.684 19.1857 13.1872C18.6221 12.2422 17.913 11.2798 17.913 10.1795V8.08696C17.913 4.72522 15.1878 2 11.8261 2Z", width: "1.5", opacity: "0.3", fill_rule: "evenodd", clip_rule: "evenodd", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round", fill: "currentColor" }
            path { d: "M14 20.834C13.5326 21.5369 12.7335 22.0002 11.8261 22.0002C10.9187 22.0002 10.1195 21.5369 9.65218 20.834", width: "1.5", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round" }
        }
    }
}