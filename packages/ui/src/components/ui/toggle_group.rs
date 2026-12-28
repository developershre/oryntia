//! ToggleGroup: a set of two-state buttons that can be toggled on or off.
use super::toggle::{ToggleSize, ToggleVariant, toggle_class};
use super::utils::merge_classes;
use dioxus::prelude::*;

#[derive(Clone, Copy)]
struct ToggleGroupContext {
    variant: ToggleVariant,
    size: ToggleSize,
}

#[component]
pub fn ToggleGroup(
    #[props(default)] variant: ToggleVariant,
    #[props(default)] size: ToggleSize,
    #[props(default)] class: String,
    children: Element,
) -> Element {
    use_context_provider(|| ToggleGroupContext { variant, size });
    let class = merge_classes(
        "inline-flex w-fit items-center rounded-md shadow-xs".to_string(),
        &class,
    );
    rsx! {
        div {
            role: "group",
            "data-slot": "toggle-group",
            class,
            {children}
        }
    }
}

#[component]
pub fn ToggleGroupItem(
    #[props(default)] pressed: bool,
    #[props(default)] disabled: bool,
    #[props(default)] class: String,
    #[props(default)] on_pressed_change: Option<EventHandler<bool>>,
    children: Element,
) -> Element {
    let ctx = use_context::<ToggleGroupContext>();
    let cls = toggle_class(ctx.variant, ctx.size, pressed, &class);
    rsx! {
        button {
            r#type: "button",
            "aria-pressed": pressed.to_string(),
            "data-state": if pressed { "on" } else { "off" },
            "data-slot": "toggle-group-item",
            disabled,
            class: cls,
            onclick: move |_| {
                if !disabled {
                    if let Some(cb) = &on_pressed_change {
                        cb.call(!pressed);
                    }
                }
            },
            {children}
        }
    }
}
