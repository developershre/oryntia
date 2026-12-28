//! Alert: displays a callout for important user attention.
use super::utils::{classes, merge_classes};
use dioxus::prelude::*;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum AlertVariant {
    #[default]
    Default,
    Destructive,
}

impl AlertVariant {
    pub const fn class(self) -> &'static str {
        match self {
            Self::Default => "bg-card text-card-foreground",
            Self::Destructive => {
                "text-destructive bg-card [&>svg]:text-current *:data-[slot=alert-description]:text-destructive/90"
            }
        }
    }
}

const ALERT_BASE_CLASS: &str = "relative w-full rounded-lg border border-border px-4 py-3 text-sm grid has-[>svg]:grid-cols-[calc(var(--spacing)*4)_1fr] grid-cols-[0_1fr] has-[>svg]:gap-x-3 gap-y-0.5 items-start [&>svg]:size-4 [&>svg]:translate-y-0.5 [&>svg]:text-current";

#[component]
pub fn Alert(
    #[props(default)] variant: AlertVariant,
    #[props(default)] class: String,
    children: Element,
) -> Element {
    let class = merge_classes(classes([Some(ALERT_BASE_CLASS), Some(variant.class())]), &class);
    rsx! {
        div {
            role: "alert",
            "data-slot": "alert",
            class,
            {children}
        }
    }
}

#[component]
pub fn AlertTitle(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes(
        "col-start-2 line-clamp-1 min-h-4 font-medium tracking-tight".to_string(),
        &class,
    );
    rsx! {
        div {
            "data-slot": "alert-title",
            class,
            {children}
        }
    }
}

#[component]
pub fn AlertDescription(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes(
        "text-muted-foreground col-start-2 grid justify-items-start gap-1 text-sm [&_p]:leading-relaxed".to_string(),
        &class,
    );
    rsx! {
        div {
            "data-slot": "alert-description",
            class,
            {children}
        }
    }
}
