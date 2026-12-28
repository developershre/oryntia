//! RadioGroup: a set of checkable buttons where no more than one can be checked at a time.
use super::utils::merge_classes;
use dioxus::prelude::*;

#[derive(Clone)]
struct RadioGroupContext {
    value: Signal<String>,
    on_value_change: Option<EventHandler<String>>,
}

#[component]
pub fn RadioGroup(
    #[props(default)] default_value: String,
    #[props(default)] on_value_change: Option<EventHandler<String>>,
    #[props(default)] class: String,
    children: Element,
) -> Element {
    let value = use_signal(move || default_value.clone());
    use_context_provider(|| RadioGroupContext {
        value,
        on_value_change,
    });
    let class = merge_classes("grid gap-3".to_string(), &class);
    rsx! {
        div {
            role: "radiogroup",
            "data-slot": "radio-group",
            class,
            {children}
        }
    }
}

#[component]
pub fn RadioGroupItem(
    value: String,
    #[props(default)] disabled: bool,
    #[props(default)] class: String,
) -> Element {
    let mut ctx = use_context::<RadioGroupContext>();
    let checked = (ctx.value)() == value;
    let class = merge_classes(
        "border-input text-primary focus-visible:border-ring focus-visible:ring-ring/50 dark:bg-input/30 aspect-square size-4 shrink-0 rounded-full border shadow-xs transition-[color,box-shadow] outline-none focus-visible:ring-[3px] disabled:cursor-not-allowed disabled:opacity-50 inline-flex items-center justify-center cursor-pointer".to_string(),
        &class,
    );
    let val = value.clone();
    rsx! {
        button {
            r#type: "button",
            role: "radio",
            "aria-checked": checked.to_string(),
            "data-state": if checked { "checked" } else { "unchecked" },
            "data-slot": "radio-group-item",
            disabled,
            class,
            onclick: move |_| {
                if !disabled {
                    ctx.value.set(val.clone());
                    if let Some(cb) = &ctx.on_value_change {
                        cb.call(val.clone());
                    }
                }
            },
            if checked {
                span {
                    "data-slot": "radio-group-indicator",
                    class: "size-2 rounded-full bg-primary",
                }
            }
        }
    }
}
