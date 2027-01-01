use std::collections::BTreeMap;
use std::path::PathBuf;

use dioxus::html::geometry::WheelDelta;
use dioxus::prelude::*;
use orynthia_core::{
    apply_pdf_annotations, delete_pdf_page, get_pdf_summary_from_path,
    read_pdf_pages_window_from_path, rotate_pdf_page, search_pdf_in_path, PdfAnnotation,
    PdfAnnotationKind, PdfDocumentSummary, PdfPageContent, VaultManager,
};
use ui::components::ui::badge::{Badge, BadgeVariant};
use ui::components::ui::button::{Button, ButtonSize, ButtonVariant};
use ui::components::ui::input::{Input, InputSize, InputVariant};
use ui::components::ui::separator::{Separator, SeparatorOrientation};
use ui::components::ui::tabs::{Tabs, TabsContent, TabsList, TabsTrigger};
use ui::icons::{
    ArrowLeftIcon, ArrowRightIcon, CloseIcon, CursorIcon, NetworkIcon, PencilIcon, RefreshIcon,
    SaveIcon, SearchIcon, TrashIcon, TypeIcon, ZoomInIcon, ZoomOutIcon,
};

use crate::state::WorkspaceState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PdfDisplayMode {
    Reader,
    Editor,
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PdfTool {
    Select,
    Text,
    Highlight,
    Whiteout,
    Draw,
}

#[derive(Debug, Clone, PartialEq)]
enum PdfDrag {
    None,
    Moving {
        id: String,
        last_norm: (f32, f32),
    },
    Highlighting {
        page: u32,
        start: (f32, f32),
        curr: (f32, f32),
    },
    Whiteout {
        page: u32,
        start: (f32, f32),
        curr: (f32, f32),
    },
    Drawing {
        page: u32,
        points: Vec<(f32, f32)>,
    },
}

fn next_ann_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("ann-{nanos:x}")
}

fn rgb_to_css(c: (f32, f32, f32)) -> String {
    let r = (c.0 * 255.0).round() as u8;
    let g = (c.1 * 255.0).round() as u8;
    let b = (c.2 * 255.0).round() as u8;
    format!("rgb({r},{g},{b})")
}

fn scroll_to_pdf_page(page: u32) {
    let js = format!(
        "document.getElementById('pdf-page-{page}')?.scrollIntoView({{ behavior: 'smooth', block: 'start' }});"
    );
    let _ = document::eval(&js);
}

const PDF_SCROLL_SYNC_SCRIPT: &str = r#"
const container = document.getElementById('orynthia-pdf-scroll');
if (!container) return;
if (window.__orynthiaPdfScrollCleanup) {
    window.__orynthiaPdfScrollCleanup();
}
let raf = 0;
let lastSent = 0;
const detectVisiblePage = () => {
    raf = 0;
    const rect = container.getBoundingClientRect();
    const midY = rect.top + rect.height * 0.35;
    const pages = container.querySelectorAll('[data-pdf-page]');
    let bestPage = 1;
    let bestDist = Infinity;
    for (const el of pages) {
        const r = el.getBoundingClientRect();
        if (r.top <= midY && r.bottom >= midY) {
            bestPage = parseInt(el.getAttribute('data-pdf-page') || '1', 10) || 1;
            bestDist = 0;
            break;
        }
        const center = (r.top + r.bottom) * 0.5;
        const dist = Math.abs(center - midY);
        if (dist < bestDist) {
            bestDist = dist;
            bestPage = parseInt(el.getAttribute('data-pdf-page') || '1', 10) || 1;
        }
    }
    if (bestPage !== lastSent) {
        lastSent = bestPage;
        dioxus.send(bestPage);
    }
};
const onScroll = () => {
    if (!raf) raf = requestAnimationFrame(detectVisiblePage);
};
container.addEventListener('scroll', onScroll, { passive: true });
window.__orynthiaPdfScrollCleanup = () => {
    if (raf) cancelAnimationFrame(raf);
    container.removeEventListener('scroll', onScroll);
};
"#;

/// Native low-memory continuous-scroll Orynthia PDF Reader, Editor (Text, Highlights, Whiteout, Freehand, Signature), and Text Extractor.
/// Renders all pages stacked vertically in a scrollable view while caching only a small sliding window of pages in RAM.
#[component]
pub fn PdfViewer() -> Element {
    let mut state = use_context::<WorkspaceState>();
    let vault = (state.vault)();
    let rel_path = (state.active_note_path)();

    let mut mode = use_signal(|| PdfDisplayMode::Reader);
    let mut loaded_key = use_signal(|| Option::<PathBuf>::None);
    let mut loaded_window_key = use_signal(|| Option::<(PathBuf, u32, u32)>::None);
    let mut doc_summary = use_signal(|| PdfDocumentSummary {
        title: None,
        author: None,
        page_sizes: vec![(612.0_f32, 792.0_f32)],
    });
    let mut page_cache = use_signal(BTreeMap::<u32, PdfPageContent>::new);
    let mut current_page = use_signal(|| 1_u32);
    let mut zoom = use_signal(|| 1.0_f32);
    let mut extracted_text = use_signal(|| Option::<String>::None);
    let mut load_error = use_signal(|| Option::<String>::None);

    // Search state
    let mut search_open = use_signal(|| false);
    let mut search_query = use_signal(String::new);
    let mut search_hits = use_signal(Vec::<(u32, String)>::new);

    // Editor state
    let mut tool = use_signal(|| PdfTool::Select);
    let mut ink_color = use_signal(|| (0.07_f32, 0.09_f32, 0.15_f32));
    let mut highlight_color = use_signal(|| (0.98_f32, 0.85_f32, 0.25_f32));
    let mut text_size = use_signal(|| 14.0_f32);
    let mut annotations = use_signal(Vec::<PdfAnnotation>::new);
    let mut selected_ann = use_signal(|| Option::<String>::None);
    let mut drag = use_signal(|| PdfDrag::None);

    // Inline text placement `(page_num, norm_x, norm_y)`
    let mut pending_text_pos = use_signal(|| Option::<(u32, f32, f32)>::None);
    let mut pending_text_val = use_signal(String::new);

    // Signature pad modal state
    let mut sig_modal_open = use_signal(|| false);
    let mut sig_strokes = use_signal(Vec::<Vec<(f32, f32)>>::new);
    let mut sig_active_stroke = use_signal(Vec::<(f32, f32)>::new);
    let mut sig_drawing = use_signal(|| false);
    let mut sig_typed = use_signal(String::new);
    let mut sig_tab = use_signal(|| "draw".to_string());

    // Release temporary buffers & scroll listener when switching away from PdfViewer.
    use_drop(move || {
        let _ = document::eval(
            "if (window.__orynthiaPdfScrollCleanup) { window.__orynthiaPdfScrollCleanup(); window.__orynthiaPdfScrollCleanup = null; }",
        );
        page_cache.write().clear();
        extracted_text.set(None);
        annotations.write().clear();
        annotations.write().shrink_to_fit();
        search_hits.write().clear();
        search_hits.write().shrink_to_fit();
        crate::run_gc_and_trim();
    });

    if loaded_key() != rel_path {
        loaded_key.set(rel_path.clone());
        loaded_window_key.set(None);
        page_cache.write().clear();
        extracted_text.set(None);
        load_error.set(None);
        annotations.set(Vec::new());
        selected_ann.set(None);
        pending_text_pos.set(None);
        search_hits.set(Vec::new());
        search_query.set(String::new());
        current_page.set(1);
        mode.set(PdfDisplayMode::Reader);

        if let (Some(info), Some(rel)) = (vault.clone(), rel_path.clone()) {
            let full = info.root_path.join(&rel);
            match get_pdf_summary_from_path(&full) {
                Ok(summary) => {
                    doc_summary.set(summary);
                }
                Err(err) => {
                    load_error.set(Some(err));
                }
            }
        }
    }

    // Attach scroll-to-page listener whenever document or mode changes back to Reader/Editor
    use_effect(move || {
        let _k = loaded_key();
        let m = mode();
        if m == PdfDisplayMode::Text {
            return;
        }
        let mut eval = document::eval(PDF_SCROLL_SYNC_SCRIPT);
        spawn(async move {
            while let Ok(vis_page) = eval.recv::<u32>().await {
                if vis_page >= 1 && current_page() != vis_page {
                    current_page.set(vis_page);
                }
            }
        });
    });

    let page_sizes: Vec<(f32, f32)> = doc_summary.read().page_sizes.clone();
    let total_pages = page_sizes.len().max(1) as u32;
    let cur_page = current_page().clamp(1, total_pages);

    // Maintain a small sliding window of decoded pages around `cur_page` to keep RAM low.
    let win_start = cur_page.saturating_sub(2).max(1);
    let win_end = (cur_page + 3).min(total_pages);
    let desired_win_key = rel_path.clone().map(|p| (p, win_start, win_end));
    if loaded_window_key() != desired_win_key && load_error().is_none() {
        loaded_window_key.set(desired_win_key);
        let mut evicted = false;
        {
            let mut cache = page_cache.write();
            let prev_len = cache.len();
            cache.retain(|&p, _| p >= win_start && p <= win_end);
            if cache.len() < prev_len {
                evicted = true;
            }
        }
        let missing: Vec<u32> = {
            let cache = page_cache.read();
            (win_start..=win_end)
                .filter(|p| !cache.contains_key(p))
                .collect()
        };
        if !missing.is_empty() {
            if let (Some(info), Some(rel)) = (vault.clone(), rel_path.clone()) {
                let full = info.root_path.join(&rel);
                match read_pdf_pages_window_from_path(&full, &missing) {
                    Ok(loaded) => {
                        let mut cache = page_cache.write();
                        for pc in loaded {
                            cache.insert(pc.page_num, pc);
                        }
                    }
                    Err(err) => load_error.set(Some(err)),
                }
            }
        }
        if evicted {
            crate::trim_process_memory();
        }
    }

    let file_label = rel_path
        .as_ref()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .unwrap_or("Document.pdf")
        .to_string();
    let display_w = (720.0_f32 * zoom()).round();
    let has_unsaved = !annotations.read().is_empty();

    let file_label_for_save = file_label.clone();
    let vault_for_save = vault.clone();
    let rel_for_save = rel_path.clone();
    let save_pdf = move |save_as: bool| {
        let mut st = state;
        let Some((info, rel)) = vault_for_save.as_ref().zip(rel_for_save.as_ref()) else {
            return;
        };
        let src_path = info.root_path.join(rel);
        let raw = match std::fs::read(&src_path) {
            Ok(b) => b,
            Err(err) => {
                st.notify(format!("Failed to read PDF: {err}"));
                return;
            }
        };
        let anns = annotations.read().clone();
        let updated = match apply_pdf_annotations(&raw, &anns) {
            Ok(b) => b,
            Err(err) => {
                st.notify(format!("PDF save failed: {err}"));
                return;
            }
        };
        drop(raw);
        let target_path = if save_as {
            rfd::FileDialog::new()
                .set_file_name(&file_label_for_save)
                .add_filter("PDF Document", &["pdf"])
                .save_file()
        } else {
            Some(src_path.clone())
        };
        let Some(dest) = target_path else {
            return;
        };
        match std::fs::write(&dest, &updated) {
            Ok(()) => {
                drop(updated);
                if !save_as {
                    annotations.set(Vec::new());
                    selected_ann.set(None);
                    page_cache.write().clear();
                    loaded_window_key.set(None);
                    extracted_text.set(None);
                }
                crate::trim_process_memory();
                st.notify(format!("Saved PDF to {}", dest.display()));
            }
            Err(err) => st.notify(format!("Write failed: {err}")),
        }
    };
    let mut save_pdf_as = save_pdf.clone();
    let mut save_pdf_in_place = save_pdf;

    let vault_for_rotate = vault.clone();
    let rel_for_rotate = rel_path.clone();
    let vault_for_del = vault.clone();
    let rel_for_del = rel_path.clone();
    let vault_for_search = vault.clone();
    let rel_for_search = rel_path.clone();

    let active_query_lower = search_query().trim().to_ascii_lowercase();

    rsx! {
        div {
            tabindex: "0",
            class: "flex-1 h-full w-full flex flex-col min-w-0 min-h-0 overflow-hidden bg-background focus:outline-none",
            onkeydown: move |e: KeyboardEvent| {
                let ctrl = e.modifiers().ctrl() || e.modifiers().meta();
                if !ctrl || mode() == PdfDisplayMode::Text {
                    return;
                }
                if let Key::Character(ref ch) = e.key() {
                    if ch == "=" || ch == "+" {
                        e.prevent_default();
                        zoom.set((zoom() + 0.15).min(3.0));
                    } else if ch == "-" || ch == "_" {
                        e.prevent_default();
                        zoom.set((zoom() - 0.15).max(0.5));
                    } else if ch == "0" {
                        e.prevent_default();
                        zoom.set(1.0);
                    }
                }
            },
            // Merged Workspace + PDF Toolbar
            div { class: "h-11 shrink-0 px-4 border-b border-border bg-background flex items-center justify-between gap-2 text-xs select-none",
                div { class: "flex items-center gap-2 min-w-0",
                    div { class: "flex items-center gap-0.5 shrink-0",
                        button {
                            r#type: "button",
                            disabled: !state.can_go_back(),
                            title: "Navigate back",
                            class: "h-7 w-7 rounded-md inline-flex items-center justify-center text-muted-foreground hover:bg-muted/70 hover:text-foreground transition-colors disabled:opacity-30 cursor-pointer disabled:cursor-default",
                            onclick: move |_| state.go_back(),
                            ArrowLeftIcon { size: 15 }
                        }
                        button {
                            r#type: "button",
                            disabled: !state.can_go_forward(),
                            title: "Navigate forward",
                            class: "h-7 w-7 rounded-md inline-flex items-center justify-center text-muted-foreground hover:bg-muted/70 hover:text-foreground transition-colors disabled:opacity-30 cursor-pointer disabled:cursor-default",
                            onclick: move |_| state.go_forward(),
                            ArrowRightIcon { size: 15 }
                        }
                    }
                    Badge { variant: BadgeVariant::Outline, class: "text-[10px]", "PDF" }
                    span { class: "truncate text-foreground/90 font-medium max-w-44", "{file_label}" }
                    if has_unsaved {
                        Badge { variant: BadgeVariant::Secondary, class: "text-[10px] text-primary",
                            "{annotations.read().len()} edits"
                        }
                    }
                }

                // Shared Page Navigation & Zoom (Reader + Editor)
                if mode() != PdfDisplayMode::Text {
                    div { class: "flex items-center gap-1",
                        Button {
                            variant: ButtonVariant::Ghost,
                            size: ButtonSize::Xs,
                            disabled: cur_page <= 1,
                            title: "Previous page",
                            class: "h-7 w-7 p-0",
                            onclick: move |_| {
                                let target = cur_page.saturating_sub(1).max(1);
                                current_page.set(target);
                                scroll_to_pdf_page(target);
                            },
                            ArrowLeftIcon { size: 13 }
                        }
                        span { class: "text-[11px] font-mono text-muted-foreground px-1",
                            "{cur_page}/{total_pages}"
                        }
                        Button {
                            variant: ButtonVariant::Ghost,
                            size: ButtonSize::Xs,
                            disabled: cur_page >= total_pages,
                            title: "Next page",
                            class: "h-7 w-7 p-0",
                            onclick: move |_| {
                                let target = (cur_page + 1).min(total_pages);
                                current_page.set(target);
                                scroll_to_pdf_page(target);
                            },
                            ArrowRightIcon { size: 13 }
                        }

                        Separator { orientation: SeparatorOrientation::Vertical, class: "h-4 mx-0.5" }
                        Button {
                            variant: ButtonVariant::Ghost,
                            size: ButtonSize::Xs,
                            disabled: zoom() <= 0.51,
                            title: "Zoom out (Ctrl+-)",
                            class: "h-7 w-7 p-0",
                            onclick: move |_| zoom.set((zoom() - 0.15).max(0.5)),
                            ZoomOutIcon { size: 13 }
                        }
                        button {
                            r#type: "button",
                            title: "Reset zoom to 100% (Ctrl+0)",
                            class: "text-[11px] font-mono text-muted-foreground hover:text-foreground w-11 text-center rounded hover:bg-accent py-0.5 cursor-pointer",
                            onclick: move |_| zoom.set(1.0),
                            "{(zoom() * 100.0).round() as i32}%"
                        }
                        Button {
                            variant: ButtonVariant::Ghost,
                            size: ButtonSize::Xs,
                            disabled: zoom() >= 2.99,
                            title: "Zoom in (Ctrl+=)",
                            class: "h-7 w-7 p-0",
                            onclick: move |_| zoom.set((zoom() + 0.15).min(3.0)),
                            ZoomInIcon { size: 13 }
                        }

                        if mode() == PdfDisplayMode::Reader {
                            Separator { orientation: SeparatorOrientation::Vertical, class: "h-4 mx-0.5" }
                            Button {
                                variant: if search_open() { ButtonVariant::Secondary } else { ButtonVariant::Ghost },
                                size: ButtonSize::Xs,
                                title: "Search inside PDF",
                                class: "h-7 w-7 p-0",
                                onclick: move |_| search_open.set(!search_open()),
                                SearchIcon { size: 13 }
                            }
                            Button {
                                variant: ButtonVariant::Ghost,
                                size: ButtonSize::Xs,
                                title: "Rotate page 90°",
                                class: "h-7 w-7 p-0",
                                onclick: move |_| {
                                    if let (Some(info), Some(rel)) = (vault_for_rotate.as_ref(), rel_for_rotate.as_ref()) {
                                        let p = info.root_path.join(rel);
                                        if let Ok(raw) = std::fs::read(&p) {
                                            if let Ok(updated) = rotate_pdf_page(&raw, cur_page, 90) {
                                                if std::fs::write(&p, &updated).is_ok() {
                                                    page_cache.write().remove(&cur_page);
                                                    loaded_window_key.set(None);
                                                    state.notify(format!("Rotated page {cur_page} by 90°"));
                                                }
                                            }
                                        }
                                        crate::trim_process_memory();
                                    }
                                },
                                RefreshIcon { size: 13 }
                            }
                            if total_pages > 1 {
                                Button {
                                    variant: ButtonVariant::Ghost,
                                    size: ButtonSize::Xs,
                                    title: "Delete current page",
                                    class: "h-7 w-7 p-0 text-destructive",
                                    onclick: move |_| {
                                        if let (Some(info), Some(rel)) = (vault_for_del.as_ref(), rel_for_del.as_ref()) {
                                            let p = info.root_path.join(rel);
                                            if let Ok(raw) = std::fs::read(&p) {
                                                if let Ok(updated) = delete_pdf_page(&raw, cur_page) {
                                                    if std::fs::write(&p, &updated).is_ok() {
                                                        if let Ok(sum) = get_pdf_summary_from_path(&p) {
                                                            doc_summary.set(sum);
                                                        }
                                                        current_page.set(cur_page.min(total_pages.saturating_sub(1)).max(1));
                                                        page_cache.write().clear();
                                                        loaded_window_key.set(None);
                                                        extracted_text.set(None);
                                                        state.notify(format!("Deleted page {cur_page}"));
                                                    }
                                                }
                                            }
                                            crate::trim_process_memory();
                                        }
                                    },
                                    TrashIcon { size: 13 }
                                }
                            }
                        } else if mode() == PdfDisplayMode::Editor {
                            Separator { orientation: SeparatorOrientation::Vertical, class: "h-4 mx-1" }
                            Button {
                                variant: if tool() == PdfTool::Select { ButtonVariant::Primary } else { ButtonVariant::Ghost },
                                size: ButtonSize::Xs,
                                title: "Select & Move",
                                class: "h-7 px-2 gap-1",
                                onclick: move |_| tool.set(PdfTool::Select),
                                CursorIcon { size: 13 }
                            }
                            Button {
                                variant: if tool() == PdfTool::Text { ButtonVariant::Primary } else { ButtonVariant::Ghost },
                                size: ButtonSize::Xs,
                                title: "Add Text",
                                class: "h-7 px-2 gap-1",
                                onclick: move |_| tool.set(PdfTool::Text),
                                TypeIcon { size: 13 }
                                "Text"
                            }
                            Button {
                                variant: if tool() == PdfTool::Highlight { ButtonVariant::Primary } else { ButtonVariant::Ghost },
                                size: ButtonSize::Xs,
                                title: "Highlight Area",
                                class: "h-7 px-2 gap-1",
                                onclick: move |_| tool.set(PdfTool::Highlight),
                                "Highlight"
                            }
                            Button {
                                variant: if tool() == PdfTool::Whiteout { ButtonVariant::Primary } else { ButtonVariant::Ghost },
                                size: ButtonSize::Xs,
                                title: "Whiteout / Cover Existing Content",
                                class: "h-7 px-2 gap-1",
                                onclick: move |_| tool.set(PdfTool::Whiteout),
                                "Whiteout"
                            }
                            Button {
                                variant: if tool() == PdfTool::Draw { ButtonVariant::Primary } else { ButtonVariant::Ghost },
                                size: ButtonSize::Xs,
                                title: "Freehand Draw",
                                class: "h-7 px-2 gap-1",
                                onclick: move |_| tool.set(PdfTool::Draw),
                                PencilIcon { size: 13 }
                                "Draw"
                            }
                            Button {
                                variant: ButtonVariant::Outline,
                                size: ButtonSize::Xs,
                                title: "Insert Signature",
                                class: "h-7 px-2 gap-1",
                                onclick: move |_| sig_modal_open.set(true),
                                "Sign"
                            }

                            if let Some(sel_id) = selected_ann() {
                                Button {
                                    variant: ButtonVariant::Ghost,
                                    size: ButtonSize::Xs,
                                    title: "Delete Selected Annotation",
                                    class: "h-7 w-7 p-0 text-destructive",
                                    onclick: move |_| {
                                        annotations.write().retain(|a| a.id != sel_id);
                                        selected_ann.set(None);
                                    },
                                    TrashIcon { size: 13 }
                                }
                            }

                            Separator { orientation: SeparatorOrientation::Vertical, class: "h-4 mx-1" }
                            Button {
                                variant: ButtonVariant::Primary,
                                size: ButtonSize::Xs,
                                disabled: !has_unsaved,
                                class: "h-7 px-2.5 gap-1",
                                onclick: move |_| save_pdf_in_place(false),
                                SaveIcon { size: 13 }
                                "Save"
                            }
                            Button {
                                variant: ButtonVariant::Outline,
                                size: ButtonSize::Xs,
                                class: "h-7 px-2",
                                onclick: move |_| save_pdf_as(true),
                                "Save As"
                            }
                        }
                    }
                }

                // Mode Switcher
                div { class: "flex items-center gap-1 shrink-0",
                    Button {
                        variant: if mode() == PdfDisplayMode::Reader { ButtonVariant::Secondary } else { ButtonVariant::Ghost },
                        size: ButtonSize::Sm,
                        class: "h-7 px-2 text-xs",
                        onclick: move |_| mode.set(PdfDisplayMode::Reader),
                        "Reader"
                    }
                    Button {
                        variant: if mode() == PdfDisplayMode::Editor { ButtonVariant::Secondary } else { ButtonVariant::Ghost },
                        size: ButtonSize::Sm,
                        class: "h-7 px-2 text-xs",
                        onclick: move |_| mode.set(PdfDisplayMode::Editor),
                        "Edit & Sign"
                    }
                    Button {
                        variant: if mode() == PdfDisplayMode::Text { ButtonVariant::Secondary } else { ButtonVariant::Ghost },
                        size: ButtonSize::Sm,
                        class: "h-7 px-2 text-xs",
                        onclick: move |_| {
                            if extracted_text().is_none() {
                                if let (Some(info), Some(rel)) = ((state.vault)(), (state.active_note_path)()) {
                                    let text = VaultManager::read_document(&info.root_path, &rel)
                                        .map(|d| d.text)
                                        .unwrap_or_else(|e| format!("Failed to extract text: {e}"));
                                    extracted_text.set(Some(text));
                                }
                            }
                            mode.set(PdfDisplayMode::Text);
                        },
                        "Text"
                    }
                    Separator { orientation: SeparatorOrientation::Vertical, class: "h-4 mx-0.5" }
                    Button {
                        variant: if (state.graph_split_open)() { ButtonVariant::Secondary } else { ButtonVariant::Ghost },
                        size: ButtonSize::Sm,
                        class: "h-7 px-2 text-[11px] text-muted-foreground hover:text-foreground gap-1",
                        title: "Knowledge Graph",
                        onclick: move |_| {
                            let next = !(state.graph_split_open)();
                            state.graph_split_open.set(next);
                        },
                        NetworkIcon { size: 12 }
                        "Graph"
                    }
                }
            }

            // Search bar (Reader mode)
            if mode() == PdfDisplayMode::Reader && search_open() {
                div { class: "shrink-0 px-4 py-2 border-b border-border bg-muted/20 flex flex-wrap items-center gap-2 text-xs",
                    div { class: "relative w-64",
                        SearchIcon {
                            size: 13,
                            class: "absolute left-2.5 top-1/2 -translate-y-1/2 text-muted-foreground pointer-events-none",
                        }
                        Input {
                            size: InputSize::Sm,
                            value: search_query(),
                            placeholder: "Search text across PDF pages...",
                            class: "h-7 pl-8 text-xs",
                            on_value_change: move |v: String| {
                                search_query.set(v.clone());
                                if let (Some(info), Some(rel)) = (vault_for_search.as_ref(), rel_for_search.as_ref()) {
                                    let hits = search_pdf_in_path(&info.root_path.join(rel), &v, 25)
                                        .unwrap_or_default();
                                    search_hits.set(hits);
                                }
                            },
                        }
                    }
                    if !search_hits().is_empty() {
                        div { class: "flex items-center flex-wrap gap-1",
                            for (p, snip) in search_hits() {
                                button {
                                    r#type: "button",
                                    title: "{snip}",
                                    class: if p == cur_page {
                                        "px-2 py-0.5 rounded bg-primary text-primary-foreground text-[11px] font-medium cursor-pointer"
                                    } else {
                                        "px-2 py-0.5 rounded bg-muted hover:bg-accent text-foreground text-[11px] cursor-pointer"
                                    },
                                    onclick: move |_| {
                                        current_page.set(p);
                                        scroll_to_pdf_page(p);
                                    },
                                    "p.{p}"
                                }
                            }
                        }
                    } else if !active_query_lower.is_empty() {
                        span { class: "text-[11px] text-muted-foreground", "No matches found" }
                    }
                }
            }

            // Body
            if let Some(err) = load_error() {
                div { class: "flex-1 flex items-center justify-center p-6 text-xs text-destructive",
                    "{err}"
                }
            } else if mode() == PdfDisplayMode::Reader || mode() == PdfDisplayMode::Editor {
                if mode() == PdfDisplayMode::Editor {
                    // Pinned Editor Color & Font Quick Bar above scroll area
                    div { class: "shrink-0 py-2 px-4 border-b border-border/60 bg-muted/15 flex justify-center",
                        div { class: "flex items-center gap-3 rounded-xl border border-border/80 bg-card px-3 py-1.5 shadow-sm text-[11px]",
                            span { class: "text-muted-foreground", "Ink:" }
                            for (col, lbl) in [
                                ((0.07, 0.09, 0.15), "Black"),
                                ((0.11, 0.30, 0.85), "Blue"),
                                ((0.86, 0.15, 0.15), "Red"),
                                ((0.06, 0.55, 0.32), "Green"),
                            ] {
                                {
                                    let css = rgb_to_css(col);
                                    let active = (ink_color().0 - col.0).abs() < 0.02 && (ink_color().2 - col.2).abs() < 0.02;
                                    rsx! {
                                        button {
                                            r#type: "button",
                                            title: "{lbl}",
                                            style: "background-color: {css};",
                                            class: if active {
                                                "h-4 w-4 rounded-full ring-2 ring-primary ring-offset-1 ring-offset-background cursor-pointer"
                                            } else {
                                                "h-4 w-4 rounded-full border border-border cursor-pointer"
                                            },
                                            onclick: move |_| ink_color.set(col),
                                        }
                                    }
                                }
                            }
                            Separator { orientation: SeparatorOrientation::Vertical, class: "h-4" }
                            span { class: "text-muted-foreground", "Highlight:" }
                            for (hcol, hlbl) in [
                                ((0.98, 0.85, 0.25), "Yellow"),
                                ((0.55, 0.92, 0.55), "Green"),
                                ((0.45, 0.78, 0.98), "Blue"),
                            ] {
                                {
                                    let css = rgb_to_css(hcol);
                                    let active = (highlight_color().0 - hcol.0).abs() < 0.02;
                                    rsx! {
                                        button {
                                            r#type: "button",
                                            title: "{hlbl}",
                                            style: "background-color: {css};",
                                            class: if active {
                                                "h-4 w-4 rounded-full ring-2 ring-primary ring-offset-1 ring-offset-background cursor-pointer"
                                            } else {
                                                "h-4 w-4 rounded-full border border-border cursor-pointer"
                                            },
                                            onclick: move |_| highlight_color.set(hcol),
                                        }
                                    }
                                }
                            }
                            Separator { orientation: SeparatorOrientation::Vertical, class: "h-4" }
                            span { class: "text-muted-foreground", "Text:" }
                            for sz in [12.0_f32, 16.0, 22.0] {
                                Button {
                                    variant: if (text_size() - sz).abs() < 0.5 { ButtonVariant::Secondary } else { ButtonVariant::Ghost },
                                    size: ButtonSize::Xs,
                                    class: "h-5 px-1.5 text-[10px]",
                                    onclick: move |_| text_size.set(sz),
                                    "{sz:.0}px"
                                }
                            }
                        }
                    }
                }

                // Continuous Multi-Page Scroll Container
                div {
                    id: "orynthia-pdf-scroll",
                    class: "flex-1 min-h-0 w-full overflow-auto bg-muted/20 p-6",
                    onwheel: move |e: WheelEvent| {
                        if !(e.modifiers().ctrl() || e.modifiers().meta()) {
                            return;
                        }
                        e.prevent_default();
                        let dy = match e.delta() {
                            WheelDelta::Pixels(v) => v.y,
                            WheelDelta::Lines(v) => v.y * 24.0,
                            WheelDelta::Pages(v) => v.y * 240.0,
                        };
                        if dy < 0.0 {
                            zoom.set((zoom() + 0.1).min(3.0));
                        } else if dy > 0.0 {
                            zoom.set((zoom() - 0.1).max(0.5));
                        }
                    },
                    div { class: "w-fit mx-auto flex flex-col items-center gap-5",
                        for (p_idx, (pw, ph)) in page_sizes.iter().copied().enumerate() {
                            {
                                let p_num = (p_idx + 1) as u32;
                                let p_disp_w = display_w;
                                let p_disp_h = (p_disp_w * (ph / pw.max(1.0))).max(300.0);
                                let p_svg_vh = (1000.0_f32 * (ph / pw.max(1.0))).max(400.0);
                                let p_scale_pt_to_px = p_disp_w / pw.max(1.0);
                                let cached_page = page_cache.read().get(&p_num).cloned();
                                let page_anns: Vec<PdfAnnotation> = annotations
                                    .read()
                                    .iter()
                                    .filter(|a| a.page == p_num)
                                    .cloned()
                                    .collect();

                                rsx! {
                                    div {
                                        key: "pdf-page-{p_num}",
                                        id: "pdf-page-{p_num}",
                                        "data-pdf-page": "{p_num}",
                                        style: "width: {p_disp_w}px; height: {p_disp_h}px;",
                                        class: "relative shrink-0 rounded-lg border border-border bg-white text-zinc-900 shadow-sm overflow-hidden",
                                        // Subtle page number pill in top-right corner
                                        span { class: "absolute right-2.5 top-2 z-10 px-1.5 py-0.5 rounded bg-zinc-100/85 text-[10px] font-mono text-zinc-500 pointer-events-none select-none",
                                            "{p_num} / {total_pages}"
                                        }

                                        if let Some(pc) = cached_page {
                                            div {
                                                style: if pc.rotation != 0 {
                                                    format!("transform: rotate({}deg); transform-origin: center center;", pc.rotation)
                                                } else {
                                                    String::new()
                                                },
                                                class: "absolute inset-0",
                                                // 1. Vector graphics layer
                                                if !pc.vectors.is_empty() {
                                                    svg {
                                                        view_box: "0 0 {pc.width} {pc.height}",
                                                        class: "absolute inset-0 w-full h-full pointer-events-none",
                                                        for vec_path in pc.vectors.iter() {
                                                            {
                                                                let stroke_css = vec_path
                                                                    .stroke
                                                                    .map(rgb_to_css)
                                                                    .unwrap_or_else(|| "none".to_string());
                                                                let fill_css = vec_path
                                                                    .fill
                                                                    .map(rgb_to_css)
                                                                    .unwrap_or_else(|| "none".to_string());
                                                                rsx! {
                                                                    path {
                                                                        d: "{vec_path.svg_d}",
                                                                        stroke: "{stroke_css}",
                                                                        fill: "{fill_css}",
                                                                        stroke_width: "{vec_path.stroke_width}",
                                                                        stroke_linecap: "round",
                                                                        stroke_linejoin: "round",
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }

                                                // 2. Embedded raster images layer (JPEG / PNG)
                                                for img in pc.images.iter() {
                                                    img {
                                                        src: "{img.data_uri}",
                                                        style: "left: {(img.x * 100.0):.2}%; top: {(img.y * 100.0):.2}%; width: {(img.width * 100.0):.2}%; height: {(img.height * 100.0):.2}%;",
                                                        class: "absolute object-contain pointer-events-none select-none",
                                                        draggable: false,
                                                    }
                                                }

                                                // 3. Text layer
                                                if !pc.runs.is_empty() {
                                                    div { class: "absolute inset-0 select-text",
                                                        for run in pc.runs {
                                                            {
                                                                let left_pct = (run.x * 100.0).clamp(0.0, 96.0);
                                                                let top_pct = (run.y * 100.0).clamp(0.0, 98.0);
                                                                let max_w_pct = (100.0 - left_pct - 1.5).max(4.0);
                                                                let px_sz = (run.font_size * p_scale_pt_to_px).clamp(6.0, 120.0);
                                                                let txt_css = rgb_to_css(run.color);
                                                                let matched = !active_query_lower.is_empty()
                                                                    && run.text.to_ascii_lowercase().contains(&active_query_lower);
                                                                rsx! {
                                                                    span {
                                                                        style: "left: {left_pct:.2}%; top: {top_pct:.2}%; max-width: {max_w_pct:.2}%; font-size: {px_sz:.1}px; line-height: 1.15; color: {txt_css};",
                                                                        class: if matched {
                                                                            "absolute whitespace-pre-wrap break-words bg-yellow-300/80 text-zinc-950 rounded px-0.5"
                                                                        } else {
                                                                            "absolute whitespace-pre-wrap break-words"
                                                                        },
                                                                        "{run.text}"
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                } else if !pc.plain_text.is_empty() {
                                                    div {
                                                        style: "font-size: {(13.0 * zoom()):.1}px;",
                                                        class: "relative p-10 whitespace-pre-wrap leading-relaxed text-zinc-900 select-text",
                                                        "{pc.plain_text}"
                                                    }
                                                } else if pc.images.is_empty() && pc.vectors.is_empty() {
                                                    div { class: "absolute inset-0 flex items-center justify-center text-xs text-zinc-400 select-none",
                                                        "Blank PDF page ({pw:.0} × {ph:.0} pt)"
                                                    }
                                                }
                                            }
                                        } else {
                                            div { class: "absolute inset-0 flex items-center justify-center text-xs text-zinc-400 select-none",
                                                "Page {p_num}"
                                            }
                                        }

                                        // 4. Interactive SVG Annotation Overlay
                                        svg {
                                            view_box: "0 0 1000 {p_svg_vh}",
                                            class: if mode() == PdfDisplayMode::Editor {
                                                "absolute inset-0 w-full h-full select-none"
                                            } else {
                                                "absolute inset-0 w-full h-full select-none pointer-events-none"
                                            },
                                            style: if mode() == PdfDisplayMode::Editor {
                                                match tool() {
                                                    PdfTool::Select => "cursor: default;",
                                                    PdfTool::Text => "cursor: text;",
                                                    PdfTool::Highlight | PdfTool::Whiteout | PdfTool::Draw => "cursor: crosshair;",
                                                }
                                            } else {
                                                ""
                                            },
                                            onmousedown: move |e: MouseEvent| {
                                                if mode() != PdfDisplayMode::Editor {
                                                    return;
                                                }
                                                current_page.set(p_num);
                                                let el = e.element_coordinates();
                                                let nx = (el.x as f32 / p_disp_w).clamp(0.0, 1.0);
                                                let ny = (el.y as f32 / p_disp_h).clamp(0.0, 1.0);
                                                selected_ann.set(None);
                                                match tool() {
                                                    PdfTool::Select => {}
                                                    PdfTool::Text => {
                                                        pending_text_pos.set(Some((p_num, nx, ny)));
                                                        pending_text_val.set(String::new());
                                                    }
                                                    PdfTool::Highlight => {
                                                        drag.set(PdfDrag::Highlighting {
                                                            page: p_num,
                                                            start: (nx, ny),
                                                            curr: (nx, ny),
                                                        });
                                                    }
                                                    PdfTool::Whiteout => {
                                                        drag.set(PdfDrag::Whiteout {
                                                            page: p_num,
                                                            start: (nx, ny),
                                                            curr: (nx, ny),
                                                        });
                                                    }
                                                    PdfTool::Draw => {
                                                        drag.set(PdfDrag::Drawing {
                                                            page: p_num,
                                                            points: vec![(nx, ny)],
                                                        });
                                                    }
                                                }
                                            },
                                            onmousemove: move |e: MouseEvent| {
                                                if mode() != PdfDisplayMode::Editor {
                                                    return;
                                                }
                                                let el = e.element_coordinates();
                                                let nx = (el.x as f32 / p_disp_w).clamp(0.0, 1.0);
                                                let ny = (el.y as f32 / p_disp_h).clamp(0.0, 1.0);
                                                match drag() {
                                                    PdfDrag::None => {}
                                                    PdfDrag::Moving { id, last_norm } => {
                                                        let dx = nx - last_norm.0;
                                                        let dy = ny - last_norm.1;
                                                        if let Some(ann) = annotations.write().iter_mut().find(|a| a.id == id) {
                                                            ann.x = (ann.x + dx).clamp(0.0, 0.95);
                                                            ann.y = (ann.y + dy).clamp(0.0, 0.95);
                                                        }
                                                        drag.set(PdfDrag::Moving { id, last_norm: (nx, ny) });
                                                    }
                                                    PdfDrag::Highlighting { page, start, .. } if page == p_num => {
                                                        drag.set(PdfDrag::Highlighting { page, start, curr: (nx, ny) });
                                                    }
                                                    PdfDrag::Whiteout { page, start, .. } if page == p_num => {
                                                        drag.set(PdfDrag::Whiteout { page, start, curr: (nx, ny) });
                                                    }
                                                    PdfDrag::Drawing { page, mut points } if page == p_num => {
                                                        if let Some(&last) = points.last() {
                                                            let dist = ((nx - last.0).powi(2) + (ny - last.1).powi(2)).sqrt();
                                                            if dist > 0.004 {
                                                                points.push((nx, ny));
                                                                drag.set(PdfDrag::Drawing { page, points });
                                                            }
                                                        }
                                                    }
                                                    _ => {}
                                                }
                                            },
                                            onmouseup: move |_| {
                                                if mode() != PdfDisplayMode::Editor {
                                                    return;
                                                }
                                                match drag() {
                                                    PdfDrag::Highlighting { page, start, curr } if page == p_num => {
                                                        let x = start.0.min(curr.0);
                                                        let y = start.1.min(curr.1);
                                                        let w = (curr.0 - start.0).abs().max(0.03);
                                                        let h = (curr.1 - start.1).abs().max(0.018);
                                                        let id = next_ann_id();
                                                        annotations.write().push(PdfAnnotation {
                                                            id: id.clone(),
                                                            page: p_num,
                                                            x,
                                                            y,
                                                            kind: PdfAnnotationKind::Highlight {
                                                                width: w,
                                                                height: h,
                                                                color: highlight_color(),
                                                            },
                                                        });
                                                        selected_ann.set(Some(id));
                                                    }
                                                    PdfDrag::Whiteout { page, start, curr } if page == p_num => {
                                                        let x = start.0.min(curr.0);
                                                        let y = start.1.min(curr.1);
                                                        let w = (curr.0 - start.0).abs().max(0.03);
                                                        let h = (curr.1 - start.1).abs().max(0.02);
                                                        let id = next_ann_id();
                                                        annotations.write().push(PdfAnnotation {
                                                            id: id.clone(),
                                                            page: p_num,
                                                            x,
                                                            y,
                                                            kind: PdfAnnotationKind::Whiteout {
                                                                width: w,
                                                                height: h,
                                                            },
                                                        });
                                                        selected_ann.set(Some(id));
                                                    }
                                                    PdfDrag::Drawing { page, points } if page == p_num && points.len() >= 2 => {
                                                        let id = next_ann_id();
                                                        annotations.write().push(PdfAnnotation {
                                                            id: id.clone(),
                                                            page: p_num,
                                                            x: 0.0,
                                                            y: 0.0,
                                                            kind: PdfAnnotationKind::Freehand {
                                                                points,
                                                                stroke_width: 2.2,
                                                                color: ink_color(),
                                                            },
                                                        });
                                                        selected_ann.set(Some(id));
                                                    }
                                                    _ => {}
                                                }
                                                drag.set(PdfDrag::None);
                                            },

                                            // Existing annotations on this page
                                            for ann in page_anns {
                                                {
                                                    let aid = ann.id.clone();
                                                    let is_sel = selected_ann().as_deref() == Some(aid.as_str());
                                                    let ax = ann.x * 1000.0;
                                                    let ay = ann.y * p_svg_vh;
                                                    match ann.kind {
                                                        PdfAnnotationKind::Highlight { width, height, color } => {
                                                            let rw = width * 1000.0;
                                                            let rh = height * p_svg_vh;
                                                            let css = rgb_to_css(color);
                                                            rsx! {
                                                                rect {
                                                                    x: "{ax}",
                                                                    y: "{ay}",
                                                                    width: "{rw}",
                                                                    height: "{rh}",
                                                                    fill: "{css}",
                                                                    fill_opacity: "0.35",
                                                                    stroke: if is_sel { "#7c5cff" } else { "none" },
                                                                    stroke_width: "2",
                                                                    class: "cursor-move",
                                                                    onmousedown: move |e: MouseEvent| {
                                                                        e.stop_propagation();
                                                                        selected_ann.set(Some(aid.clone()));
                                                                        let el = e.element_coordinates();
                                                                        drag.set(PdfDrag::Moving {
                                                                            id: aid.clone(),
                                                                            last_norm: ((el.x as f32 / p_disp_w).clamp(0.0, 1.0), (el.y as f32 / p_disp_h).clamp(0.0, 1.0)),
                                                                        });
                                                                    },
                                                                }
                                                            }
                                                        }
                                                        PdfAnnotationKind::Whiteout { width, height } => {
                                                            let rw = width * 1000.0;
                                                            let rh = height * p_svg_vh;
                                                            rsx! {
                                                                rect {
                                                                    x: "{ax}",
                                                                    y: "{ay}",
                                                                    width: "{rw}",
                                                                    height: "{rh}",
                                                                    fill: "#ffffff",
                                                                    stroke: if is_sel { "#7c5cff" } else { "#e4e4e7" },
                                                                    stroke_width: if is_sel { "2" } else { "1" },
                                                                    class: "cursor-move",
                                                                    onmousedown: move |e: MouseEvent| {
                                                                        e.stop_propagation();
                                                                        selected_ann.set(Some(aid.clone()));
                                                                        let el = e.element_coordinates();
                                                                        drag.set(PdfDrag::Moving {
                                                                            id: aid.clone(),
                                                                            last_norm: ((el.x as f32 / p_disp_w).clamp(0.0, 1.0), (el.y as f32 / p_disp_h).clamp(0.0, 1.0)),
                                                                        });
                                                                    },
                                                                }
                                                            }
                                                        }
                                                        PdfAnnotationKind::Text { text, font_size, color } => {
                                                            let css = rgb_to_css(color);
                                                            let scaled_fs = font_size * (1000.0 / pw.max(1.0));
                                                            rsx! {
                                                                text {
                                                                    x: "{ax}",
                                                                    y: "{ay + scaled_fs}",
                                                                    fill: "{css}",
                                                                    font_size: "{scaled_fs}",
                                                                    font_family: "sans-serif",
                                                                    text_decoration: if is_sel { "underline" } else { "none" },
                                                                    class: "cursor-move",
                                                                    onmousedown: move |e: MouseEvent| {
                                                                        e.stop_propagation();
                                                                        selected_ann.set(Some(aid.clone()));
                                                                        let el = e.element_coordinates();
                                                                        drag.set(PdfDrag::Moving {
                                                                            id: aid.clone(),
                                                                            last_norm: ((el.x as f32 / p_disp_w).clamp(0.0, 1.0), (el.y as f32 / p_disp_h).clamp(0.0, 1.0)),
                                                                        });
                                                                    },
                                                                    "{text}"
                                                                }
                                                            }
                                                        }
                                                        PdfAnnotationKind::Freehand { points, stroke_width, color } => {
                                                            let d = if points.is_empty() {
                                                                String::new()
                                                            } else {
                                                                let mut s = format!("M {:.1} {:.1}", points[0].0 * 1000.0, points[0].1 * p_svg_vh);
                                                                for &(px, py) in &points[1..] {
                                                                    s.push_str(&format!(" L {:.1} {:.1}", px * 1000.0, py * p_svg_vh));
                                                                }
                                                                s
                                                            };
                                                            let css = rgb_to_css(color);
                                                            rsx! {
                                                                path {
                                                                    d: "{d}",
                                                                    fill: "none",
                                                                    stroke: if is_sel { "#7c5cff" } else { "{css}" },
                                                                    stroke_width: "{stroke_width * 1.4}",
                                                                    stroke_linecap: "round",
                                                                    stroke_linejoin: "round",
                                                                    onmousedown: move |e: MouseEvent| {
                                                                        e.stop_propagation();
                                                                        selected_ann.set(Some(aid.clone()));
                                                                    },
                                                                }
                                                            }
                                                        }
                                                        PdfAnnotationKind::Signature { strokes, typed, width, height, color } => {
                                                            let bw = width * 1000.0;
                                                            let bh = height * p_svg_vh;
                                                            let css = rgb_to_css(color);
                                                            rsx! {
                                                                g {
                                                                    class: "cursor-move",
                                                                    onmousedown: move |e: MouseEvent| {
                                                                        e.stop_propagation();
                                                                        selected_ann.set(Some(aid.clone()));
                                                                        let el = e.element_coordinates();
                                                                        drag.set(PdfDrag::Moving {
                                                                            id: aid.clone(),
                                                                            last_norm: ((el.x as f32 / p_disp_w).clamp(0.0, 1.0), (el.y as f32 / p_disp_h).clamp(0.0, 1.0)),
                                                                        });
                                                                    },
                                                                    rect {
                                                                        x: "{ax}",
                                                                        y: "{ay}",
                                                                        width: "{bw}",
                                                                        height: "{bh}",
                                                                        fill: "transparent",
                                                                        stroke: if is_sel { "#7c5cff" } else { "rgba(124,92,255,0.22)" },
                                                                        stroke_dasharray: "4 3",
                                                                        stroke_width: "1.5",
                                                                    }
                                                                    for st in strokes {
                                                                        {
                                                                            let d = if st.is_empty() {
                                                                                String::new()
                                                                            } else {
                                                                                let mut s = format!("M {:.1} {:.1}", ax + st[0].0 * bw, ay + st[0].1 * bh);
                                                                                for &(sx, sy) in &st[1..] {
                                                                                    s.push_str(&format!(" L {:.1} {:.1}", ax + sx * bw, ay + sy * bh));
                                                                                }
                                                                                s
                                                                            };
                                                                            rsx! {
                                                                                path {
                                                                                    d: "{d}",
                                                                                    fill: "none",
                                                                                    stroke: "{css}",
                                                                                    stroke_width: "2.6",
                                                                                    stroke_linecap: "round",
                                                                                    stroke_linejoin: "round",
                                                                                }
                                                                            }
                                                                        }
                                                                    }
                                                                    if let Some(sig_txt) = typed {
                                                                        text {
                                                                            x: "{ax + 12.0}",
                                                                            y: "{ay + bh * 0.68}",
                                                                            fill: "{css}",
                                                                            font_size: "{(bh * 0.55).clamp(16.0, 44.0)}",
                                                                            font_family: "Georgia, serif",
                                                                            font_style: "italic",
                                                                            "{sig_txt}"
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }

                                            // Active drag preview on this page
                                            match drag() {
                                                PdfDrag::Highlighting { page, start, curr } if page == p_num => {
                                                    let x = start.0.min(curr.0) * 1000.0;
                                                    let y = start.1.min(curr.1) * p_svg_vh;
                                                    let w = (curr.0 - start.0).abs() * 1000.0;
                                                    let h = (curr.1 - start.1).abs() * p_svg_vh;
                                                    let css = rgb_to_css(highlight_color());
                                                    rsx! {
                                                        rect { x: "{x}", y: "{y}", width: "{w}", height: "{h}", fill: "{css}", fill_opacity: "0.35" }
                                                    }
                                                }
                                                PdfDrag::Whiteout { page, start, curr } if page == p_num => {
                                                    let x = start.0.min(curr.0) * 1000.0;
                                                    let y = start.1.min(curr.1) * p_svg_vh;
                                                    let w = (curr.0 - start.0).abs() * 1000.0;
                                                    let h = (curr.1 - start.1).abs() * p_svg_vh;
                                                    rsx! {
                                                        rect { x: "{x}", y: "{y}", width: "{w}", height: "{h}", fill: "#ffffff", stroke: "#7c5cff", stroke_dasharray: "4 2", stroke_width: "1.5" }
                                                    }
                                                }
                                                PdfDrag::Drawing { page, points } if page == p_num && points.len() >= 2 => {
                                                    let mut d = format!("M {:.1} {:.1}", points[0].0 * 1000.0, points[0].1 * p_svg_vh);
                                                    for &(px, py) in &points[1..] {
                                                        d.push_str(&format!(" L {:.1} {:.1}", px * 1000.0, py * p_svg_vh));
                                                    }
                                                    let css = rgb_to_css(ink_color());
                                                    rsx! {
                                                        path { d: "{d}", fill: "none", stroke: "{css}", stroke_width: "3", stroke_linecap: "round", stroke_linejoin: "round" }
                                                    }
                                                }
                                                _ => rsx! {},
                                            }
                                        }

                                        // Inline Text Box input on this page
                                        if mode() == PdfDisplayMode::Editor {
                                            if let Some((tp, tx, ty)) = pending_text_pos() {
                                                if tp == p_num {
                                                    div {
                                                        style: "left: {(tx * 100.0).min(75.0)}%; top: {(ty * 100.0).min(90.0)}%;",
                                                        class: "absolute z-20 flex items-center gap-1 rounded-md border border-primary bg-popover p-1 shadow-md",
                                                        onclick: move |e: MouseEvent| e.stop_propagation(),
                                                        Input {
                                                            size: InputSize::Sm,
                                                            variant: InputVariant::Default,
                                                            value: pending_text_val(),
                                                            placeholder: "Type text...",
                                                            class: "h-7 w-44 text-xs",
                                                            on_value_change: move |v| pending_text_val.set(v),
                                                            onkeydown: move |e: KeyboardEvent| {
                                                                if e.key() == Key::Enter {
                                                                    let val = pending_text_val().trim().to_string();
                                                                    if !val.is_empty() {
                                                                        let id = next_ann_id();
                                                                        annotations.write().push(PdfAnnotation {
                                                                            id: id.clone(),
                                                                            page: p_num,
                                                                            x: tx,
                                                                            y: ty,
                                                                            kind: PdfAnnotationKind::Text {
                                                                                text: val,
                                                                                font_size: text_size(),
                                                                                color: ink_color(),
                                                                            },
                                                                        });
                                                                        selected_ann.set(Some(id));
                                                                    }
                                                                    pending_text_pos.set(None);
                                                                    tool.set(PdfTool::Select);
                                                                } else if e.key() == Key::Escape {
                                                                    pending_text_pos.set(None);
                                                                }
                                                            },
                                                        }
                                                        Button {
                                                            variant: ButtonVariant::Primary,
                                                            size: ButtonSize::Xs,
                                                            class: "h-7 px-2 text-xs",
                                                            onclick: move |_| {
                                                                let val = pending_text_val().trim().to_string();
                                                                if !val.is_empty() {
                                                                    let id = next_ann_id();
                                                                    annotations.write().push(PdfAnnotation {
                                                                        id: id.clone(),
                                                                        page: p_num,
                                                                        x: tx,
                                                                        y: ty,
                                                                        kind: PdfAnnotationKind::Text {
                                                                            text: val,
                                                                            font_size: text_size(),
                                                                            color: ink_color(),
                                                                        },
                                                                    });
                                                                    selected_ann.set(Some(id));
                                                                }
                                                                pending_text_pos.set(None);
                                                                tool.set(PdfTool::Select);
                                                            },
                                                            "Add"
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            } else {
                div { class: "flex-1 min-h-0 w-full overflow-y-auto px-10 py-8",
                    div { class: "max-w-3xl mx-auto whitespace-pre-wrap text-sm leading-relaxed text-foreground select-text",
                        "{extracted_text().unwrap_or_default()}"
                    }
                }
            }

            // Signature Pad Modal
            if sig_modal_open() {
                div {
                    class: "fixed inset-0 z-50 flex items-center justify-center bg-black/55 backdrop-blur-xs",
                    onclick: move |_| sig_modal_open.set(false),
                    div {
                        class: "w-[440px] rounded-xl border border-border bg-popover p-4 shadow-sm space-y-3 text-xs",
                        onclick: move |e: MouseEvent| e.stop_propagation(),
                        div { class: "flex items-center justify-between",
                            span { class: "text-sm font-semibold text-foreground", "Add Signature to Page {cur_page}" }
                            Button {
                                variant: ButtonVariant::Ghost,
                                size: ButtonSize::Xs,
                                class: "h-6 w-6 p-0",
                                onclick: move |_| sig_modal_open.set(false),
                                CloseIcon { size: 14 }
                            }
                        }

                        Tabs {
                            value: Some(sig_tab()),
                            on_value_change: move |v| sig_tab.set(v),
                            TabsList { class: "h-8 w-full grid grid-cols-2",
                                TabsTrigger { value: "draw".to_string(), class: "text-xs", "Draw Signature" }
                                TabsTrigger { value: "type".to_string(), class: "text-xs", "Type Signature" }
                            }
                            TabsContent { value: "draw".to_string(), class: "pt-2 space-y-2",
                                div { class: "relative h-40 w-full rounded-lg border border-border bg-white overflow-hidden",
                                    svg {
                                        view_box: "0 0 400 160",
                                        class: "w-full h-full cursor-crosshair select-none",
                                        onmousedown: move |e: MouseEvent| {
                                            let el = e.element_coordinates();
                                            let nx = (el.x as f32 / 400.0).clamp(0.0, 1.0);
                                            let ny = (el.y as f32 / 160.0).clamp(0.0, 1.0);
                                            sig_drawing.set(true);
                                            sig_active_stroke.set(vec![(nx, ny)]);
                                        },
                                        onmousemove: move |e: MouseEvent| {
                                            if !sig_drawing() {
                                                return;
                                            }
                                            let el = e.element_coordinates();
                                            let nx = (el.x as f32 / 400.0).clamp(0.0, 1.0);
                                            let ny = (el.y as f32 / 160.0).clamp(0.0, 1.0);
                                            sig_active_stroke.write().push((nx, ny));
                                        },
                                        onmouseup: move |_| {
                                            if sig_drawing() {
                                                sig_drawing.set(false);
                                                let s = sig_active_stroke();
                                                if s.len() >= 2 {
                                                    sig_strokes.write().push(s);
                                                }
                                                sig_active_stroke.set(Vec::new());
                                            }
                                        },
                                        line { x1: "24", y1: "128", x2: "376", y2: "128", stroke: "#e5e7eb", stroke_width: "1", stroke_dasharray: "4 3" }
                                        for st in sig_strokes() {
                                            {
                                                let d = if st.is_empty() {
                                                    String::new()
                                                } else {
                                                    let mut s = format!("M {:.1} {:.1}", st[0].0 * 400.0, st[0].1 * 160.0);
                                                    for &(px, py) in &st[1..] {
                                                        s.push_str(&format!(" L {:.1} {:.1}", px * 400.0, py * 160.0));
                                                    }
                                                    s
                                                };
                                                let css = rgb_to_css(ink_color());
                                                rsx! {
                                                    path { d: "{d}", fill: "none", stroke: "{css}", stroke_width: "2.5", stroke_linecap: "round", stroke_linejoin: "round" }
                                                }
                                            }
                                        }
                                        if sig_active_stroke().len() >= 2 {
                                            {
                                                let st = sig_active_stroke();
                                                let mut d = format!("M {:.1} {:.1}", st[0].0 * 400.0, st[0].1 * 160.0);
                                                for &(px, py) in &st[1..] {
                                                    d.push_str(&format!(" L {:.1} {:.1}", px * 400.0, py * 160.0));
                                                }
                                                let css = rgb_to_css(ink_color());
                                                rsx! {
                                                    path { d: "{d}", fill: "none", stroke: "{css}", stroke_width: "2.5", stroke_linecap: "round", stroke_linejoin: "round" }
                                                }
                                            }
                                        }
                                    }
                                }
                                div { class: "flex justify-end",
                                    Button {
                                        variant: ButtonVariant::Ghost,
                                        size: ButtonSize::Xs,
                                        onclick: move |_| {
                                            sig_strokes.set(Vec::new());
                                            sig_active_stroke.set(Vec::new());
                                        },
                                        "Clear Pad"
                                    }
                                }
                            }
                            TabsContent { value: "type".to_string(), class: "pt-2 space-y-2",
                                Input {
                                    value: sig_typed(),
                                    placeholder: "Type your full name...",
                                    class: "h-9 text-sm",
                                    on_value_change: move |v| sig_typed.set(v),
                                }
                                div { class: "h-24 rounded-lg border border-border bg-white flex items-center justify-center px-4",
                                    span {
                                        style: "font-family: Georgia, serif; font-style: italic; font-size: 28px; color: {rgb_to_css(ink_color())};",
                                        if sig_typed().trim().is_empty() { "Signature Preview" } else { "{sig_typed()}" }
                                    }
                                }
                            }
                        }

                        div { class: "flex items-center justify-end gap-2 pt-1",
                            Button {
                                variant: ButtonVariant::Outline,
                                size: ButtonSize::Sm,
                                class: "h-8 px-3 text-xs",
                                onclick: move |_| sig_modal_open.set(false),
                                "Cancel"
                            }
                            Button {
                                variant: ButtonVariant::Primary,
                                size: ButtonSize::Sm,
                                class: "h-8 px-3 text-xs",
                                onclick: move |_| {
                                    let is_draw = sig_tab() == "draw";
                                    let strokes = if is_draw { sig_strokes() } else { Vec::new() };
                                    let typed = if !is_draw {
                                        let t = sig_typed().trim().to_string();
                                        if t.is_empty() { None } else { Some(t) }
                                    } else {
                                        None
                                    };
                                    if strokes.is_empty() && typed.is_none() {
                                        return;
                                    }
                                    let id = next_ann_id();
                                    annotations.write().push(PdfAnnotation {
                                        id: id.clone(),
                                        page: cur_page,
                                        x: 0.35,
                                        y: 0.72,
                                        kind: PdfAnnotationKind::Signature {
                                            strokes,
                                            typed,
                                            width: 0.28,
                                            height: 0.08,
                                            color: ink_color(),
                                        },
                                    });
                                    selected_ann.set(Some(id));
                                    sig_modal_open.set(false);
                                    tool.set(PdfTool::Select);
                                },
                                "Place on PDF"
                            }
                        }
                    }
                }
            }
        }
    }
}
