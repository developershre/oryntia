//! Table: a responsive table component.
use super::utils::merge_classes;
use dioxus::prelude::*;

#[component]
pub fn Table(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes("w-full caption-bottom text-sm".to_string(), &class);
    rsx! {
        div { "data-slot": "table-container", class: "relative w-full overflow-x-auto",
            table { "data-slot": "table", class, {children} }
        }
    }
}

#[component]
pub fn TableHeader(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes("[&_tr]:border-b".to_string(), &class);
    rsx! { thead { "data-slot": "table-header", class, {children} } }
}

#[component]
pub fn TableBody(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes("[&_tr:last-child]:border-0".to_string(), &class);
    rsx! { tbody { "data-slot": "table-body", class, {children} } }
}

#[component]
pub fn TableFooter(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes(
        "bg-muted/50 border-t font-medium [&>tr]:last:border-b-0".to_string(),
        &class,
    );
    rsx! { tfoot { "data-slot": "table-footer", class, {children} } }
}

#[component]
pub fn TableRow(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes(
        "hover:bg-muted/50 data-[state=selected]:bg-muted border-b border-border transition-colors".to_string(),
        &class,
    );
    rsx! { tr { "data-slot": "table-row", class, {children} } }
}

#[component]
pub fn TableHead(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes(
        "text-foreground h-10 px-3 text-left align-middle font-medium whitespace-nowrap".to_string(),
        &class,
    );
    rsx! { th { "data-slot": "table-head", class, {children} } }
}

#[component]
pub fn TableCell(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes("p-3 align-middle whitespace-nowrap".to_string(), &class);
    rsx! { td { "data-slot": "table-cell", class, {children} } }
}

#[component]
pub fn TableCaption(#[props(default)] class: String, children: Element) -> Element {
    let class = merge_classes("text-muted-foreground mt-4 text-sm".to_string(), &class);
    rsx! { caption { "data-slot": "table-caption", class, {children} } }
}
