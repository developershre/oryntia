//! Sheet: extends the Dialog component to display content that complements the main content.
use super::utils::merge_classes;
use dioxus::prelude::*;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SheetSide {
    Top,
    #[default]
    Right,
    Bottom,
    Left,
}

impl SheetSide {
    pub const fn class(self) -> &'static str {
        match self {
            Self::Top => "inset-x-0 top-0 border-b",
            Self::Right => "inset-y-0 right-0 h-full w-3/4 border-l sm:max-w-sm",
            Self::Bottom => "inset-x-0 bottom-0 border-t",
            Self::Left => "inset-y-0 left-0 h-full w-3/4 border-r sm:max-w-sm",
        }
    }
}

#[derive(Clone, Copy)]
struct SheetContext {
    open: Signal<bool>,
}

#[component]
pub fn Sheet(#[props(default)] default_open: bool, children: Element) -> Element {
    let open = use_signal(move || default_open);
    use_context_provider(|| SheetContext { open });
    rsx! { {children} }
}

#[component]
pub fn SheetTrigger(#[props(default)] class: String, children: Element) -> Element {
    let mut ctx = use_context::<SheetContext>();
    rsx! {
        button {
            r#type: "button",
            "data-slot": "sheet-trigger",
            class,
            onclick: move |_| ctx.open.set(true),
            {children}
        }
    }
}

#[component]
pub fn SheetContent(
    #[props(default)] side: SheetSide,
    #[props(default)] class: String,
    children: Element,
) -> Element {
    let mut ctx = use_context::<SheetContext>();
    if !(ctx.open)() {
        return rsx! {};
    }
    let base = format!(
        "bg-background fixed z-50 flex flex-col gap-4 p-6 shadow-xl border-border {}",
        side.class()
    );
    let class = merge_classes(base, &class);
    rsx! {
        div {
            "data-slot": "sheet-overlay",
            "data-state": "open",
            class: "fixed inset-0 z-50 bg-black/50 backdrop-blur-[1px]",
            onclick: move |_| ctx.open.set(false),
        }
        div {
            role: "dialog",
            "aria-modal": "true",
            "data-state": "open",
            "data-slot": "sheet-content",
            class,
            button {
                r#type: "button",
                "aria-label": "Close",
                class: "absolute top-4 right-4 rounded-xs opacity-70 transition-opacity hover:opacity-100 focus:outline-none focus:ring-2 focus:ring-ring cursor-pointer",
                onclick: move |_| ctx.open.set(false),
                "✕"
            }
            {children}
        }
    }
}

#[component]
pub fn SheetHeader(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes("flex flex-col gap-1.5".to_string(), &class);
    rsx! { div { "data-slot": "sheet-header", class, {children} } }
}

#[component]
pub fn SheetFooter(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes("mt-auto flex flex-col gap-2".to_string(), &class);
    rsx! { div { "data-slot": "sheet-footer", class, {children} } }
}

#[component]
pub fn SheetTitle(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes("text-foreground font-semibold".to_string(), &class);
    rsx! { h2 { "data-slot": "sheet-title", class, {children} } }
}

#[component]
pub fn SheetDescription(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes("text-muted-foreground text-sm".to_string(), &class);
    rsx! { p { "data-slot": "sheet-description", class, {children} } }
}
