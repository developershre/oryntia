//! Accordion: a vertically stacked set of interactive headings that reveal content.
use super::utils::merge_classes;
use dioxus::prelude::*;

#[derive(Clone, Copy)]
struct AccordionContext {
    open_value: Signal<Option<String>>,
    collapsible: bool,
}

#[derive(Clone)]
struct AccordionItemContext {
    value: String,
}

#[component]
pub fn Accordion(
    #[props(default)] default_value: Option<String>,
    #[props(default = true)] collapsible: bool,
    #[props(default)] class: String,
    children: Element,
) -> Element {
    let open_value = use_signal(move || default_value.clone());
    use_context_provider(|| AccordionContext {
        open_value,
        collapsible,
    });
    rsx! {
        div {
            "data-slot": "accordion",
            class,
            {children}
        }
    }
}

#[component]
pub fn AccordionItem(
    value: String,
    #[props(default)] class: String,
    children: Element,
) -> Element {
    use_context_provider(|| AccordionItemContext {
        value: value.clone(),
    });
    let class = merge_classes("border-b border-border last:border-b-0".to_string(), &class);
    rsx! {
        div {
            "data-slot": "accordion-item",
            class,
            {children}
        }
    }
}

#[component]
pub fn AccordionTrigger(#[props(default)] class: String, children: Element) -> Element {
    let mut ctx = use_context::<AccordionContext>();
    let item = use_context::<AccordionItemContext>();
    let is_open = (ctx.open_value)().as_deref() == Some(item.value.as_str());
    let class = merge_classes(
        "flex flex-1 w-full items-center justify-between gap-4 rounded-md py-4 text-left text-sm font-medium transition-all outline-none hover:underline focus-visible:border-ring focus-visible:ring-ring/50 focus-visible:ring-[3px] cursor-pointer".to_string(),
        &class,
    );
    let val = item.value.clone();
    rsx! {
        h3 { class: "flex",
            button {
                r#type: "button",
                "aria-expanded": is_open.to_string(),
                "data-state": if is_open { "open" } else { "closed" },
                "data-slot": "accordion-trigger",
                class,
                onclick: move |_| {
                    if is_open && ctx.collapsible {
                        ctx.open_value.set(None);
                    } else {
                        ctx.open_value.set(Some(val.clone()));
                    }
                },
                {children}
                svg {
                    class: if is_open {
                        "text-muted-foreground pointer-events-none size-4 shrink-0 rotate-180 transition-transform duration-200"
                    } else {
                        "text-muted-foreground pointer-events-none size-4 shrink-0 transition-transform duration-200"
                    },
                    view_box: "0 0 16 16",
                    fill: "none",
                    stroke: "currentColor",
                    stroke_width: "1.6",
                    stroke_linecap: "round",
                    stroke_linejoin: "round",
                    polyline { points: "3.5,6 8,10.5 12.5,6" }
                }
            }
        }
    }
}

#[component]
pub fn AccordionContent(#[props(default)] class: String, children: Element) -> Element {
    let ctx = use_context::<AccordionContext>();
    let item = use_context::<AccordionItemContext>();
    let is_open = (ctx.open_value)().as_deref() == Some(item.value.as_str());
    if !is_open {
        return rsx! {};
    }
    let class = merge_classes("pb-4 pt-0 text-sm".to_string(), &class);
    rsx! {
        div {
            "data-state": "open",
            "data-slot": "accordion-content",
            class: "overflow-hidden text-sm mv-panel-enter",
            div { class, {children} }
        }
    }
}
