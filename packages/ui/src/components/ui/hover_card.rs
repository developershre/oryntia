//! HoverCard: for sighted users to preview content available behind a link.
use super::utils::merge_classes;
use dioxus::prelude::*;

#[derive(Clone, Copy)]
struct HoverCardContext {
    open: Signal<bool>,
}

#[component]
pub fn HoverCard(children: Element) -> Element {
    let open = use_signal(|| false);
    use_context_provider(|| HoverCardContext { open });
    rsx! {
        span {
            "data-slot": "hover-card",
            class: "relative inline-block",
            onmouseenter: move |_| {
                let mut o = open;
                o.set(true);
            },
            onmouseleave: move |_| {
                let mut o = open;
                o.set(false);
            },
            {children}
        }
    }
}

#[component]
pub fn HoverCardTrigger(#[props(default)] class: String, children: Element) -> Element {
    rsx! {
        span {
            "data-slot": "hover-card-trigger",
            class,
            {children}
        }
    }
}

#[component]
pub fn HoverCardContent(#[props(default)] class: String, children: Element) -> Element {
    let ctx = use_context::<HoverCardContext>();
    if !(ctx.open)() {
        return rsx! {};
    }
    let class = merge_classes(
        "mv-panel-enter absolute left-1/2 top-full mt-2 -translate-x-1/2 z-50 w-64 rounded-lg border border-border bg-popover p-4 text-popover-foreground shadow-md outline-none".to_string(),
        &class,
    );
    rsx! {
        div {
            "data-state": "open",
            "data-slot": "hover-card-content",
            class,
            {children}
        }
    }
}
