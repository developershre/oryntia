//! AlertDialog: a modal dialog that interrupts the user with important content and expects a response.
use super::button::{ButtonVariant, button_class};
use super::density::use_density;
use super::utils::{UiDensity, merge_classes};
use dioxus::prelude::*;

#[derive(Clone, Copy)]
struct AlertDialogContext {
    open: Signal<bool>,
}

#[component]
pub fn AlertDialog(
    #[props(default)] default_open: bool,
    children: Element,
) -> Element {
    let open = use_signal(move || default_open);
    use_context_provider(|| AlertDialogContext { open });
    rsx! { {children} }
}

#[component]
pub fn AlertDialogTrigger(
    #[props(default)] class: String,
    children: Element,
) -> Element {
    let mut ctx = use_context::<AlertDialogContext>();
    rsx! {
        button {
            r#type: "button",
            "data-slot": "alert-dialog-trigger",
            class,
            onclick: move |_| ctx.open.set(true),
            {children}
        }
    }
}

#[component]
pub fn AlertDialogContent(
    #[props(default)] class: String,
    children: Element,
) -> Element {
    let ctx = use_context::<AlertDialogContext>();
    if !(ctx.open)() {
        return rsx! {};
    }
    let class = merge_classes(
        "fixed left-1/2 top-1/2 z-50 grid w-full max-w-[calc(100%-2rem)] sm:max-w-lg -translate-x-1/2 -translate-y-1/2 gap-4 rounded-xl border border-border bg-background p-6 shadow-xl outline-none".to_string(),
        &class,
    );
    rsx! {
        div {
            "data-slot": "alert-dialog-overlay",
            "data-state": "open",
            class: "fixed inset-0 z-50 bg-black/50 backdrop-blur-[1px]",
        }
        div {
            role: "alertdialog",
            "aria-modal": "true",
            "data-state": "open",
            "data-slot": "alert-dialog-content",
            class,
            {children}
        }
    }
}

#[component]
pub fn AlertDialogHeader(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes("flex flex-col gap-2 text-center sm:text-left".to_string(), &class);
    rsx! { div { "data-slot": "alert-dialog-header", class, {children} } }
}

#[component]
pub fn AlertDialogFooter(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes(
        "flex flex-col-reverse gap-2 sm:flex-row sm:justify-end".to_string(),
        &class,
    );
    rsx! { div { "data-slot": "alert-dialog-footer", class, {children} } }
}

#[component]
pub fn AlertDialogTitle(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes("text-lg font-semibold".to_string(), &class);
    rsx! { h2 { "data-slot": "alert-dialog-title", class, {children} } }
}

#[component]
pub fn AlertDialogDescription(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes("text-muted-foreground text-sm".to_string(), &class);
    rsx! { p { "data-slot": "alert-dialog-description", class, {children} } }
}

#[component]
pub fn AlertDialogAction(
    #[props(default)] class: String,
    #[props(default)] onclick: Option<EventHandler<MouseEvent>>,
    children: Element,
) -> Element {
    let mut ctx = use_context::<AlertDialogContext>();
    let density: UiDensity = use_density();
    let cls = button_class(ButtonVariant::Primary, super::button::ButtonSize::Md, density, &class);
    rsx! {
        button {
            r#type: "button",
            class: cls,
            onclick: move |e| {
                if let Some(cb) = &onclick {
                    cb.call(e);
                }
                ctx.open.set(false);
            },
            {children}
        }
    }
}

#[component]
pub fn AlertDialogCancel(
    #[props(default)] class: String,
    #[props(default)] onclick: Option<EventHandler<MouseEvent>>,
    children: Element,
) -> Element {
    let mut ctx = use_context::<AlertDialogContext>();
    let density: UiDensity = use_density();
    let cls = button_class(ButtonVariant::Outline, super::button::ButtonSize::Md, density, &class);
    rsx! {
        button {
            r#type: "button",
            class: cls,
            onclick: move |e| {
                if let Some(cb) = &onclick {
                    cb.call(e);
                }
                ctx.open.set(false);
            },
            {children}
        }
    }
}
