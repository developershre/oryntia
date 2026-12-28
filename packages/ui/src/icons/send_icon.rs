use dioxus::prelude::*;

/// Send icon. (Iconex Duotone)
#[component]
pub fn SendIcon(#[props(default = 16)] size: u32, #[props(default)] class: String) -> Element {
    rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            class: "shrink-0 {class}",
            path { d: "M20.993 4.59319C21.2495 3.82358 21.0069 3.07285 20.5076 2.5835L8.91699 14.1741C9.06495 14.3194 9.19277 14.4852 9.2962 14.6671L12.3913 20.1102C13.2255 21.5772 15.4028 21.3639 15.9364 19.763L20.993 4.59319Z", opacity: "0.3", fill: "currentColor" }
            path { d: "M18.5035 2.10368C19.2731 1.84714 20.0238 2.08977 20.5132 2.58909L8.92259 14.1797C8.77726 14.0317 8.61152 13.9039 8.4296 13.8005L2.98643 10.7053C1.51949 9.87119 1.73276 7.69392 3.33368 7.16029L18.5035 2.10368Z", fill: "currentColor" }
        }
    }
}