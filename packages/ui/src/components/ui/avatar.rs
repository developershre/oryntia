//! Avatar: an image element with a fallback for representing a user.
use super::utils::{classes, merge_classes};
use dioxus::prelude::*;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum AvatarSize {
    Sm,
    #[default]
    Md,
    Lg,
}

impl AvatarSize {
    pub const fn class(self) -> &'static str {
        match self {
            Self::Sm => "size-6 text-[10px]",
            Self::Md => "size-8 text-xs",
            Self::Lg => "size-10 text-sm",
        }
    }
}

const AVATAR_BASE_CLASS: &str = "relative flex shrink-0 overflow-hidden rounded-full select-none";

#[component]
pub fn Avatar(
    #[props(default)] size: AvatarSize,
    #[props(default)] class: String,
    children: Element,
) -> Element {
    let class = merge_classes(classes([Some(AVATAR_BASE_CLASS), Some(size.class())]), &class);
    rsx! {
        span {
            "data-slot": "avatar",
            class,
            {children}
        }
    }
}

#[component]
pub fn AvatarImage(
    src: String,
    #[props(default)] alt: String,
    #[props(default)] class: String,
) -> Element {
    let mut failed = use_signal(|| false);
    let class = merge_classes("aspect-square size-full object-cover".to_string(), &class);
    if failed() || src.is_empty() {
        return rsx! {};
    }
    rsx! {
        img {
            "data-slot": "avatar-image",
            src,
            alt,
            class,
            onerror: move |_| failed.set(true),
        }
    }
}

#[component]
pub fn AvatarFallback(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes(
        "bg-muted text-muted-foreground flex size-full items-center justify-center rounded-full font-medium".to_string(),
        &class,
    );
    rsx! {
        span {
            "data-slot": "avatar-fallback",
            class,
            {children}
        }
    }
}
