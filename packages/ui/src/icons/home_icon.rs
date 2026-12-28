use dioxus::prelude::*;

/// Home icon. (Iconex Duotone)
#[component]
pub fn HomeIcon(#[props(default = 16)] size: u32, #[props(default)] class: String) -> Element {
    rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            class: "shrink-0 {class}",
            path { d: "M12 2.59619C11.124 2.59619 10.248 2.88301 9.52142 3.45666L4.02142 7.79877C3.06058 8.55733 2.5 9.71411 2.5 10.9383V17.4999C2.5 19.709 4.29086 21.4999 6.5 21.4999H8C8.55228 21.4999 9 21.0522 9 20.4999V17.4999C9 16.3953 9.89543 15.4999 11 15.4999H12V2.59619Z", width: "1.5", fill_rule: "evenodd", clip_rule: "evenodd", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round", fill: "currentColor" }
            path { d: "M12 2.59619C12.876 2.59619 13.752 2.88301 14.4786 3.45666L19.9786 7.79877C20.9394 8.55733 21.5 9.71411 21.5 10.9383V17.4999C21.5 19.709 19.7091 21.4999 17.5 21.4999H16C15.4477 21.4999 15 21.0522 15 20.4999V17.4999C15 16.3953 14.1046 15.4999 13 15.4999H12V2.59619Z", width: "1.5", opacity: "0.3", fill_rule: "evenodd", clip_rule: "evenodd", stroke: "currentColor", stroke_width: "1.75", stroke_linecap: "round", stroke_linejoin: "round", fill: "currentColor" }
        }
    }
}