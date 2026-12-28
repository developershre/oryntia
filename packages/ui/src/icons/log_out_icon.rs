use dioxus::prelude::*;

/// Sign out / exit icon. (Iconex Duotone)
#[component]
pub fn LogOutIcon(#[props(default = 16)] size: u32, #[props(default)] class: String) -> Element {
    rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            class: "shrink-0 {class}",
            path { d: "M12 2H7C4.79086 2 3 3.79086 3 6V8V16V18C3 20.2091 4.79086 22 7 22H12C14.2091 22 16 20.2091 16 18V6C16 3.79086 14.2091 2 12 2Z", opacity: "0.3", fill: "currentColor" }
            path { d: "M19 15L21.2929 12.7071C21.6834 12.3166 21.6834 11.6834 21.2929 11.2929L19 9M21 12L9 12", width: "1.5", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round" }
        }
    }
}