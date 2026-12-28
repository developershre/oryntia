use dioxus::prelude::*;

/// Download icon. (Iconex Duotone)
#[component]
pub fn DownloadIcon(#[props(default = 16)] size: u32, #[props(default)] class: String) -> Element {
    rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            class: "shrink-0 {class}",
            path { d: "M23 16.75L23 11.75C23 9.54086 21.2091 7.75 19 7.75L17 7.75L9 7.75L7 7.75C4.79086 7.75 3 9.54086 3 11.75L3 16.75C3 18.9591 4.79086 20.75 7 20.75L19 20.75C21.2091 20.75 23 18.9591 23 16.75Z", opacity: "0.3", fill: "currentColor" }
            path { d: "M10 12.75L12.2929 15.0429C12.6834 15.4334 13.3166 15.4334 13.7071 15.0429L16 12.75M13 14.75L13 2.75", width: "1.5", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round" }
        }
    }
}