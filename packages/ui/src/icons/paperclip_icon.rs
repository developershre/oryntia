use dioxus::prelude::*;

/// Attachment paperclip icon. (Iconex Duotone)
#[component]
pub fn PaperclipIcon(#[props(default = 16)] size: u32, #[props(default)] class: String) -> Element {
    rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            class: "shrink-0 {class}",
            path { d: "M18.2634 11.8996L11.5459 18.6171C9.7885 20.3745 6.93926 20.3745 5.1819 18.6171C3.42454 16.8598 3.42454 14.0105 5.1819 12.2532L8.71743 8.71762", width: "1.5", opacity: "0.3", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round" }
            path { d: "M14.0208 7.65685L7.20232 14.4754C6.61653 15.0612 6.61653 16.0109 7.20232 16.5967C7.7881 17.1825 8.73785 17.1825 9.32364 16.5967L17.5564 8.36396C18.728 7.19239 18.728 5.29289 17.5564 4.12132C16.3848 2.94975 14.4853 2.94975 13.3137 4.12132L8.71754 8.71751", width: "1.5", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round" }
        }
    }
}