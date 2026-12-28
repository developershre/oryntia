//! Empty: a structured placeholder for empty states.
use super::utils::merge_classes;
use dioxus::prelude::*;

#[component]
pub fn Empty(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes(
        "flex min-w-0 flex-1 flex-col items-center justify-center gap-6 rounded-xl border border-dashed border-border p-6 text-center md:p-12".to_string(),
        &class,
    );
    rsx! {
        div { "data-slot": "empty", class, {children} }
    }
}

#[component]
pub fn EmptyHeader(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes("flex max-w-sm flex-col items-center gap-2 text-center".to_string(), &class);
    rsx! {
        div { "data-slot": "empty-header", class, {children} }
    }
}

#[component]
pub fn EmptyMedia(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes(
        "mb-2 flex size-10 shrink-0 items-center justify-center rounded-lg bg-muted text-foreground".to_string(),
        &class,
    );
    rsx! {
        div { "data-slot": "empty-media", class, {children} }
    }
}

#[component]
pub fn EmptyTitle(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes("text-lg font-medium tracking-tight".to_string(), &class);
    rsx! {
        div { "data-slot": "empty-title", class, {children} }
    }
}

#[component]
pub fn EmptyDescription(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes("text-sm/relaxed text-muted-foreground".to_string(), &class);
    rsx! {
        div { "data-slot": "empty-description", class, {children} }
    }
}

#[component]
pub fn EmptyContent(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes(
        "flex w-full max-w-sm min-w-0 flex-col items-center gap-4 text-sm".to_string(),
        &class,
    );
    rsx! {
        div { "data-slot": "empty-content", class, {children} }
    }
}
