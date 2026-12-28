//! Breadcrumb: displays the path to the current resource using a hierarchy of links.
use super::utils::merge_classes;
use dioxus::prelude::*;

#[component]
pub fn Breadcrumb(#[props(default)] class: String, children: Element) -> Element {
    rsx! {
        nav {
            "aria-label": "breadcrumb",
            "data-slot": "breadcrumb",
            class,
            {children}
        }
    }
}

#[component]
pub fn BreadcrumbList(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes(
        "text-muted-foreground flex flex-wrap items-center gap-1.5 text-sm break-words sm:gap-2.5".to_string(),
        &class,
    );
    rsx! {
        ol {
            "data-slot": "breadcrumb-list",
            class,
            {children}
        }
    }
}

#[component]
pub fn BreadcrumbItem(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes("inline-flex items-center gap-1.5".to_string(), &class);
    rsx! {
        li {
            "data-slot": "breadcrumb-item",
            class,
            {children}
        }
    }
}

#[component]
pub fn BreadcrumbLink(
    #[props(default)] class: String,
    #[props(default)] onclick: Option<EventHandler<MouseEvent>>,
    children: Element,
) -> Element {
    let class = merge_classes(
        "hover:text-foreground transition-colors cursor-pointer".to_string(),
        &class,
    );
    rsx! {
        button {
            r#type: "button",
            "data-slot": "breadcrumb-link",
            class,
            onclick: move |e| {
                if let Some(cb) = &onclick {
                    cb.call(e);
                }
            },
            {children}
        }
    }
}

#[component]
pub fn BreadcrumbPage(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes("text-foreground font-normal".to_string(), &class);
    rsx! {
        span {
            role: "link",
            "aria-disabled": "true",
            "aria-current": "page",
            "data-slot": "breadcrumb-page",
            class,
            {children}
        }
    }
}

#[component]
pub fn BreadcrumbSeparator(#[props(default)] class: String, children: Option<Element>) -> Element {
    let class = merge_classes("[&>svg]:size-3.5 text-muted-foreground/70".to_string(), &class);
    rsx! {
        li {
            role: "presentation",
            "aria-hidden": "true",
            "data-slot": "breadcrumb-separator",
            class,
            if let Some(c) = children {
                {c}
            } else {
                svg {
                    view_box: "0 0 16 16",
                    fill: "none",
                    stroke: "currentColor",
                    stroke_width: "1.6",
                    stroke_linecap: "round",
                    stroke_linejoin: "round",
                    polyline { points: "6,3.5 10.5,8 6,12.5" }
                }
            }
        }
    }
}

#[component]
pub fn BreadcrumbEllipsis(#[props(default)] class: String) -> Element {
    let class = merge_classes("flex size-9 items-center justify-center".to_string(), &class);
    rsx! {
        span {
            role: "presentation",
            "aria-hidden": "true",
            "data-slot": "breadcrumb-ellipsis",
            class,
            "…"
        }
    }
}
