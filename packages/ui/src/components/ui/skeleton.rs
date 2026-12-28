//! Skeleton: a placeholder to show while content is loading.
use super::utils::merge_classes;
use dioxus::prelude::*;

#[component]
pub fn Skeleton(#[props(default)] class: String) -> Element {
    let class = merge_classes("bg-accent animate-pulse rounded-md".to_string(), &class);
    rsx! {
        div {
            "data-slot": "skeleton",
            class,
        }
    }
}
