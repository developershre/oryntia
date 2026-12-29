use dioxus::desktop::{use_window, Config, DesktopContext, LogicalSize, WindowBuilder};
use dioxus::prelude::*;

use components::{DesktopTitlebar, TemplatePicker};
use keybindings::ShortcutAction;
use state::{
<<<<<<< HEAD
    open_app_settings_db, EditorMode, LeftPanel, SettingsEvent, TemplatePickerMode,
    WorkspaceState, MAX_LEFT_SIDEBAR_WIDTH, MIN_LEFT_SIDEBAR_WIDTH,
=======
    open_app_settings_db, EditorMode, LeftPanel, SettingsEvent, TemplateMode, WorkspaceState,
    MAX_LEFT_SIDEBAR_WIDTH, MIN_LEFT_SIDEBAR_WIDTH,
>>>>>>> e7f7dabd68e02c1b62a28aa803f69b30f476d9f4
};
use ui::components::ui::button::{Button, ButtonSize, ButtonVariant};
use ui::components::ui::dialog::{
    Dialog, DialogContent, DialogDescription, DialogOverlay, DialogTitle, DismissBehavior,
};
use ui::components::ui::input::{Input, InputSize};
use ui::components::ui::label::Label;
use ui::components::ui::select::{Select, SelectContent, SelectItem, SelectTrigger};
use ui::icons::{ChevronDownIcon, CloseIcon};
use views::{open_settings_window, Home, WelcomeView};

mod components;
mod editor;
mod i18n;
mod keybindings;
mod state;
mod views;

pub(crate) const MAIN_CSS: Asset = asset!("/assets/main.css");
pub(crate) const APP_LOGO: Asset = asset!("/assets/logo.png");
pub(crate) const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub(crate) fn load_app_icon() -> Option<dioxus::desktop::tao::window::Icon> {
    let img = image::load_from_memory(include_bytes!("../assets/logo.png"))
        .ok()?
        .into_rgba8();
    let (width, height) = img.dimensions();
    dioxus::desktop::tao::window::Icon::from_rgba(img.into_raw(), width, height).ok()
}

/// Compute a monitor-clamped logical size and centered physical outer position for a window.
/// Leaves breathing room for OS taskbars/docks/panels so windows never spill off-screen on
/// smaller displays or high-DPI scaling factors.
fn compute_centered_window_bounds(
    monitor: &dioxus::desktop::tao::monitor::MonitorHandle,
    logical_w: f64,
    logical_h: f64,
    actual_outer_px: Option<dioxus::desktop::tao::dpi::PhysicalSize<u32>>,
) -> (
    LogicalSize<f64>,
    dioxus::desktop::tao::dpi::PhysicalPosition<i32>,
) {
    let raw_scale = monitor.scale_factor();
    let scale = if raw_scale.is_finite() && raw_scale > 0.0 {
        raw_scale
    } else {
        1.0
    };
    let mon_pos = monitor.position();
    let mon_size = monitor.size();
    let mon_logical_w = mon_size.width as f64 / scale;
    let mon_logical_h = mon_size.height as f64 / scale;

    // Reserve space for OS taskbar / dock / top panel when the display is large enough.
    let max_w = if mon_logical_w > 600.0 {
        mon_logical_w - 48.0
    } else {
        mon_logical_w
    };
    let max_h = if mon_logical_h > 480.0 {
        mon_logical_h - 72.0
    } else {
        mon_logical_h
    };

    let fit_w = logical_w.min(max_w).max(320.0_f64.min(mon_logical_w));
    let fit_h = logical_h.min(max_h).max(240.0_f64.min(mon_logical_h));
    let fit_size = LogicalSize::new(fit_w, fit_h);

    let (win_w, win_h) = match actual_outer_px {
        Some(outer) if outer.width > 0 && outer.height > 0 => (
            (outer.width as i32).min(mon_size.width as i32),
            (outer.height as i32).min(mon_size.height as i32),
        ),
        _ => (
            ((fit_w * scale).round() as i32).min(mon_size.width as i32),
            ((fit_h * scale).round() as i32).min(mon_size.height as i32),
        ),
    };

    let max_x = mon_pos.x + (mon_size.width as i32 - win_w).max(0);
    let max_y = mon_pos.y + (mon_size.height as i32 - win_h).max(0);
    let x = (mon_pos.x + (mon_size.width as i32 - win_w) / 2).clamp(mon_pos.x, max_x);
    let y = (mon_pos.y + (mon_size.height as i32 - win_h) / 2).clamp(mon_pos.y, max_y);

    (
        fit_size,
        dioxus::desktop::tao::dpi::PhysicalPosition::new(x, y),
    )
}

fn target_monitor_for_window(
    window: &DesktopContext,
) -> Option<dioxus::desktop::tao::monitor::MonitorHandle> {
    window
        .current_monitor()
        .or_else(|| window.primary_monitor())
        .or_else(|| window.available_monitors().next())
}

/// Apply monitor-clamped size and centered initial position onto a `WindowBuilder`,
/// targeting the same monitor as `parent` so secondary windows open centered from frame 1.
pub(crate) fn with_centered_window_bounds(
    wb: WindowBuilder,
    parent: &DesktopContext,
    logical_w: f64,
    logical_h: f64,
) -> WindowBuilder {
    if let Some(monitor) = target_monitor_for_window(parent) {
        let (size, pos) = compute_centered_window_bounds(&monitor, logical_w, logical_h, None);
        wb.with_inner_size(size).with_position(pos)
    } else {
        wb.with_inner_size(LogicalSize::new(logical_w, logical_h))
    }
}

fn apply_center_window(
    window: &DesktopContext,
    logical_w: f64,
    logical_h: f64,
    use_actual_outer: bool,
) {
    if window.is_maximized() || window.fullscreen().is_some() {
        return;
    }
    if let Some(monitor) = target_monitor_for_window(window) {
        let actual_outer = if use_actual_outer {
            let outer = window.outer_size();
            (outer.width > 0 && outer.height > 0).then_some(outer)
        } else {
            None
        };
        let (size, pos) =
            compute_centered_window_bounds(&monitor, logical_w, logical_h, actual_outer);
        if !use_actual_outer {
            window.set_inner_size(size);
        }
        window.set_outer_position(pos);
    } else if !use_actual_outer {
        window.set_inner_size(LogicalSize::new(logical_w, logical_h));
    }
}

/// Center immediately and re-apply once after the OS/window manager maps and resizes the window.
pub(crate) fn schedule_center_window(window: DesktopContext, logical_w: f64, logical_h: f64) {
    apply_center_window(&window, logical_w, logical_h, false);
    spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(60)).await;
        apply_center_window(&window, logical_w, logical_h, true);
    });
}

pub(crate) fn windows_gpu_args(hw_accel: bool) -> &'static str {
    if hw_accel {
        "--enable-gpu-rasterization --ignore-gpu-blocklist --in-process-gpu --num-raster-threads=1 --enable-low-end-device-mode --renderer-process-limit=1 --disable-site-isolation-trials --js-flags=\"--max-old-space-size=24 --optimize-for-size\" --disk-cache-size=2097152 --media-cache-size=524288 --disable-background-networking --disable-sync --no-pings --disable-default-apps --disable-extensions --disable-features=Translate,BackForwardCache,MediaRouter,OptimizationHints,CalculateNativeWinOcclusion,AutofillServerCommunication,CertificateTransparencyComponentUpdater,SitePerProcess,IsolateOrigins"
    } else {
        "--disable-gpu --disable-gpu-compositing --in-process-gpu --num-raster-threads=1 --enable-low-end-device-mode --renderer-process-limit=1 --disable-site-isolation-trials --js-flags=\"--max-old-space-size=24 --optimize-for-size\" --disk-cache-size=2097152 --media-cache-size=524288 --disable-background-networking --disable-sync --no-pings --disable-default-apps --disable-extensions --disable-features=Translate,BackForwardCache,MediaRouter,OptimizationHints,CalculateNativeWinOcclusion,AutofillServerCommunication,CertificateTransparencyComponentUpdater,SitePerProcess,IsolateOrigins"
    }
}

/// Ask the OS / allocator to return unused heap pages from the desktop process after heavy operations.
pub(crate) fn trim_process_memory() {
    #[cfg(target_os = "windows")]
    {
        extern "system" {
            fn GetCurrentProcess() -> *mut core::ffi::c_void;
            fn SetProcessWorkingSetSize(
                h_process: *mut core::ffi::c_void,
                dw_minimum_working_set_size: usize,
                dw_maximum_working_set_size: usize,
            ) -> i32;
        }
        unsafe {
            let proc = GetCurrentProcess();
            SetProcessWorkingSetSize(proc, usize::MAX, usize::MAX);
        }
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        extern "C" {
            fn malloc_trim(pad: usize) -> std::ffi::c_int;
        }
        unsafe {
            malloc_trim(0);
        }
    }
}

/// Returns true for standard DevTools shortcuts (`f12`, `ctrl+shift+i`, or `cmd+option+i`) in debug builds.
pub(crate) fn is_devtools_shortcut(e: &KeyboardEvent) -> bool {
    #[cfg(debug_assertions)]
    {
        let mods = e.modifiers();
        if e.key() == Key::F12 {
            return true;
        }
        if matches!(e.key(), Key::Character(ref ch) if ch.eq_ignore_ascii_case("i"))
            && ((mods.ctrl() && mods.shift()) || (mods.meta() && mods.alt()))
        {
            return true;
        }
    }
    #[cfg(not(debug_assertions))]
    {
        let _ = e;
    }
    false
}

/// Toggle the WebView inspector / DevTools window in debug builds.
pub(crate) fn toggle_devtools(window: &DesktopContext) {
    #[cfg(debug_assertions)]
    {
        if window.webview.is_devtools_open() {
            window.webview.close_devtools();
        } else {
            window.webview.open_devtools();
        }
    }
    #[cfg(not(debug_assertions))]
    {
        let _ = window;
    }
}

/// Global Dioxus Desktop `Config` builder shared by all windows (main, vault, settings, vault manager).
/// Pins WebView2 to a single stable `%LOCALAPPDATA%\Orynthia\WebView2` directory so runs never
/// accumulate random `desktop-*` / `orynthia-*` folders.
pub(crate) fn desktop_window_config(window: WindowBuilder, hw_accel: bool) -> Config {
    let mut cfg = Config::new()
        .with_window(window)
        .with_menu(None)
        // dioxus-desktop only calls `webview.with_devtools(true)` (needed by WebKitGTK on Linux)
        // when `disable_context_menu` is false, so in debug builds we keep it false and suppress
        // the native context menu via custom head script instead.
        .with_disable_context_menu(!cfg!(debug_assertions))
        .with_data_directory(state::webview_data_dir())
        .with_windows_browser_args(windows_gpu_args(hw_accel));

    #[cfg(debug_assertions)]
    {
        cfg = cfg.with_custom_head(
            "<script>document.addEventListener('contextmenu',function(e){e.preventDefault();},false);</script>"
                .to_string(),
        );
    }

    if let Some(icon) = load_app_icon() {
        cfg = cfg.with_icon(icon);
    }

    cfg
}

fn main() {
    let hw_accel = open_app_settings_db()
        .and_then(|db| db.get_setting("hardware_acceleration").ok().flatten())
        .map(|v| v != "false")
        .unwrap_or(true);

    let window = WindowBuilder::new()
        .with_title("Orynthia")
        .with_decorations(false)
        .with_inner_size(LogicalSize::new(1280.0, 820.0));

    let cfg = desktop_window_config(window, hw_accel);

    dioxus::LaunchBuilder::desktop().with_cfg(cfg).launch(App);
}

/// Open a vault in its own independent frameless desktop window without closing existing windows.
pub fn open_vault_window(vault_path: std::path::PathBuf, hw_accel: bool, window: &DesktopContext) {
    let title = vault_path
        .file_name()
        .and_then(|s| s.to_str())
        .map(|n| format!("{n} - Orynthia"))
        .unwrap_or_else(|| "Orynthia".to_string());

    let wb = with_centered_window_bounds(
        WindowBuilder::new()
            .with_title(title)
            .with_decorations(false),
        window,
        1280.0,
        820.0,
    );

    let cfg = desktop_window_config(wb, hw_accel);

    let dom = VirtualDom::new_with_props(
        WorkspaceApp,
        WorkspaceAppProps {
            initial_vault: Some(vault_path),
        },
    );
    window.new_window(dom, cfg);
}

#[component]
fn App() -> Element {
    rsx! {
        WorkspaceApp { initial_vault: None }
    }
}

#[component]
pub fn WorkspaceApp(initial_vault: Option<std::path::PathBuf>) -> Element {
    let mut state = WorkspaceState::new_with_vault(initial_vault);
    // `WorkspaceState::new` re-runs on every render (it builds this component's
    // hooks), so its one-shot work is guarded here rather than inside it.
    let restored = use_hook(|| std::rc::Rc::new(std::cell::Cell::new(false)));
    if !restored.get() {
        restored.set(true);
        state.restore_session();
    }
    let tx = use_hook(|| {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<SettingsEvent>();
        let mut listener_state = state;
        spawn(async move {
            while let Some(event) = rx.recv().await {
                match event {
                    SettingsEvent::DarkMode(dark) => {
                        listener_state.set_dark_mode(dark);
                        listener_state.save_vault_configs();
                    }
                    SettingsEvent::Language(lang) => listener_state.set_language(lang),
                    SettingsEvent::LeftSidebar(open) => {
                        listener_state.left_sidebar_open.set(open);
                        listener_state.save_vault_workspace();
                    }
                    SettingsEvent::RightSidebar(open) => {
                        listener_state.right_sidebar_open.set(open);
                        listener_state.save_vault_workspace();
                    }
                    SettingsEvent::EditorMode(mode) => {
                        listener_state.editor_mode.set(mode);
                        listener_state.save_vault_configs();
                    }
                    SettingsEvent::EditorFontSize(size) => {
                        listener_state.editor_font_size.set(size);
                        listener_state.save_app_setting("editor_font_size", &size.to_string());
                        listener_state.save_vault_configs();
                    }
                    SettingsEvent::EditorLineWidth(w) => {
                        listener_state.editor_line_width.set(w);
                        listener_state.save_app_setting("editor_line_width", &w.to_string());
                        listener_state.save_vault_configs();
                    }
                    SettingsEvent::SearchLimit(limit) => {
                        listener_state.search_limit.set(limit);
                        listener_state.save_app_setting("search_limit", &limit.to_string());
                        listener_state.save_vault_configs();
                    }
                    SettingsEvent::ShowInlineHint(show) => {
                        listener_state.show_inline_hint.set(show);
                        listener_state.save_app_setting(
                            "show_inline_hint",
                            if show { "true" } else { "false" },
                        );
                        listener_state.save_vault_configs();
                    }
                    SettingsEvent::AutoReopenVault(reopen) => {
                        listener_state.auto_reopen_vault.set(reopen);
                        listener_state.save_app_setting(
                            "auto_reopen_vault",
                            if reopen { "true" } else { "false" },
                        );
                    }
                    SettingsEvent::HardwareAcceleration(enabled) => {
                        listener_state.hardware_acceleration.set(enabled);
                        listener_state.save_app_setting(
                            "hardware_acceleration",
                            if enabled { "true" } else { "false" },
                        );
                        listener_state.notify("Restart Orynthia to apply GPU rendering change");
                    }
                    SettingsEvent::NewNoteFolder(v) => listener_state.new_note_folder.set(v),
                    SettingsEvent::AttachmentFolder(v) => listener_state.attachment_folder.set(v),
                    SettingsEvent::ConfirmDelete(v) => listener_state.confirm_delete.set(v),
                    SettingsEvent::DailyNotesFolder(v) => listener_state.daily_notes_folder.set(v),
                    SettingsEvent::DailyNotesFormat(v) => listener_state.daily_notes_format.set(v),
                    SettingsEvent::TemplatesFolder(v) => listener_state.templates_folder.set(v),
                    SettingsEvent::SeedTemplates => {
                        listener_state.seed_default_templates();
                    }
                    SettingsEvent::PluginBacklinks(v) => listener_state.plugin_backlinks.set(v),
                    SettingsEvent::PluginCanvas(v) => listener_state.plugin_canvas.set(v),
                    SettingsEvent::PluginCommandPalette(v) => listener_state.plugin_command_palette.set(v),
                    SettingsEvent::PluginDailyNotes(v) => listener_state.plugin_daily_notes.set(v),
                    SettingsEvent::PluginFileRecovery(v) => listener_state.plugin_file_recovery.set(v),
                    SettingsEvent::PluginQuickSwitcher(v) => listener_state.plugin_quick_switcher.set(v),
                    SettingsEvent::PluginTemplates(v) => listener_state.plugin_templates.set(v),
                    SettingsEvent::AiProvidersUpdated(list) => listener_state.set_ai_providers(list),
                    SettingsEvent::AiActiveProvider(id) => listener_state.set_active_ai_provider(id),
                    SettingsEvent::AiMaxChunks(n) => listener_state.set_ai_max_chunks(n),
                    SettingsEvent::KeybindingsUpdated(cfg) => listener_state.set_keybindings(cfg),
                    SettingsEvent::RebuildIndex => listener_state.rebuild_database_index(),
                    SettingsEvent::OptimizeDb => listener_state.optimize_databases(),
                }
            }
        });
        tx
    });
    state.settings_tx.set(Some(tx));
    let autosave_gen = use_hook(|| std::rc::Rc::new(std::cell::Cell::new(0u64)));
    use_effect(move || {
        let dirty = (state.is_dirty)();
        let _content = (state.active_note_content)();
        if !dirty || !(state.plugin_file_recovery)() {
            return;
        }
        let ticket = autosave_gen.get().wrapping_add(1);
        autosave_gen.set(ticket);
        let gen_ref = autosave_gen.clone();
        let mut save_state = state;
        spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(600)).await;
            if gen_ref.get() == ticket
                && (save_state.plugin_file_recovery)()
                && (save_state.is_dirty)()
                && (save_state.active_doc_editable)()
                && (save_state.active_note_path)().is_some()
            {
                save_state.autosave_active_note();
            }
        });
    });
    use_context_provider(|| state);
    let window = use_window();
    let win_for_keys = window.clone();
    let win_center = window.clone();
    let did_center = use_hook(|| std::rc::Rc::new(std::cell::Cell::new(false)));
    if !did_center.get() {
        did_center.set(true);
        if !(state.show_welcome_page)() {
            schedule_center_window(win_center, 1280.0, 820.0);
        }
    }

    let dark = (state.dark_mode)();
    let about_open = (state.about_open)();
    let new_note_open = (state.new_note_dialog_open)();
    let new_canvas_open = (state.new_canvas_dialog_open)();
    let template_picker_open = (state.template_picker_open)();
    let command_palette_open = (state.command_palette_open)();

    let mut note_title_input = use_signal(String::new);
    let mut canvas_title_input = use_signal(String::new);
    let mut tpl_query = use_signal(String::new);
    let mut tpl_note_title = use_signal(String::new);
    let mut cmd_query = use_signal(String::new);
    let mut cmd_selected = use_signal(|| 0usize);
    let mut goto_line_input = use_signal(String::new);
    rsx! {
        // Global app resources
        document::Link { rel: "stylesheet", href: ui::TAILWIND_CSS }
        document::Link { rel: "stylesheet", href: MAIN_CSS }

        div {
            tabindex: 0,
            class: {
                let theme_cls = if dark { "dark " } else { "" };
                let gpu_cls = if (state.hardware_acceleration)() {
                    "gpu-accelerated "
                } else {
                    "software-render "
                };
                let resize_cls = if (state.resizing_left_sidebar)() || (state.resizing_right_sidebar)() {
                    " select-none cursor-col-resize"
                } else {
                    ""
                };
                format!("{theme_cls}{gpu_cls}h-screen w-screen overflow-hidden flex flex-col bg-background text-foreground outline-none focus:outline-none focus-visible:outline-none{resize_cls}")
            },
            onmousemove: move |e: MouseEvent| {
                if (state.resizing_left_sidebar)() {
                    let x = e.client_coordinates().x;
                    let clamped = x.clamp(MIN_LEFT_SIDEBAR_WIDTH, MAX_LEFT_SIDEBAR_WIDTH);
                    state.left_sidebar_width.set(clamped);
                } else if (state.resizing_right_sidebar)() {
                    let scale = window.scale_factor();
                    let win_w = window.inner_size().width as f64 / scale;
                    let w = (win_w - e.client_coordinates().x)
                        .clamp(MIN_LEFT_SIDEBAR_WIDTH, MAX_LEFT_SIDEBAR_WIDTH);
                    state.right_sidebar_width.set(w);
                }
            },
            onmouseup: move |_| {
                if (state.resizing_left_sidebar)() {
                    state.resizing_left_sidebar.set(false);
                    state.save_app_setting(
                        "left_sidebar_width",
                        &format!("{:.0}", (state.left_sidebar_width)()),
                    );
                    state.save_vault_workspace();
                }
                if (state.resizing_right_sidebar)() {
                    state.resizing_right_sidebar.set(false);
                    state.save_app_setting(
                        "right_sidebar_width",
                        &format!("{:.0}", (state.right_sidebar_width)()),
                    );
                    state.save_vault_workspace();
                }
            },
            onmouseleave: move |_| {
                if (state.resizing_left_sidebar)() {
                    state.resizing_left_sidebar.set(false);
                }
                if (state.resizing_right_sidebar)() {
                    state.resizing_right_sidebar.set(false);
                }
            },
            onkeydown: move |e: KeyboardEvent| {
                if is_devtools_shortcut(&e) {
                    e.prevent_default();
                    toggle_devtools(&win_for_keys);
                    return;
                }

                let ctrl = e.modifiers().ctrl();
                let shift = e.modifiers().shift();
                let alt = e.modifiers().alt();
                let kb = (state.keybindings)();

                if e.key() == Key::Escape {
                    if (state.command_palette_open)() {
                        e.prevent_default();
                        state.command_palette_open.set(false);
                        return;
                    }
                    if (state.find_in_note_open)() {
                        e.prevent_default();
                        state.find_in_note_open.set(false);
                        return;
                    }
                    if (state.about_open)() {
                        e.prevent_default();
                        state.about_open.set(false);
                        return;
                    }
                    if (state.go_to_line_open)() {
                        e.prevent_default();
                        state.go_to_line_open.set(false);
                        return;
                    }
                }

                // Configurable shortcuts (always matched case-insensitively / lowercase)
                if let Some(action) = kb.match_event(&e) {
                    match action {
                        ShortcutAction::ZoomIn => {
                            e.prevent_default();
                            state.adjust_font_size(1);
                            return;
                        }
                        ShortcutAction::ZoomOut => {
                            e.prevent_default();
                            state.adjust_font_size(-1);
                            return;
                        }
                        ShortcutAction::ZoomReset => {
                            e.prevent_default();
                            state.reset_font_size();
                            return;
                        }
                        ShortcutAction::Save => {
                            e.prevent_default();
                            state.save_active_note();
                            return;
                        }
                        ShortcutAction::OpenDbBuilder => {
                            e.prevent_default();
                            state.open_db_builder_tab();
                            return;
                        }
                        ShortcutAction::NewFolder => {
                            e.prevent_default();
                            state.create_untitled_folder();
                            return;
                        }
                        ShortcutAction::NewNote => {
                            e.prevent_default();
                            state.create_untitled_note();
                            return;
                        }
                        ShortcutAction::NewTab => {
                            e.prevent_default();
                            state.new_tab();
                            return;
                        }
                        ShortcutAction::QuickSwitcher => {
                            e.prevent_default();
                            if (state.plugin_quick_switcher)() {
                                state.left_sidebar_open.set(true);
                                state.left_panel.set(LeftPanel::Search);
                            } else {
                                state.notify("Quick switcher is disabled in Settings");
                            }
                            return;
                        }
                        ShortcutAction::GlobalSearch => {
                            e.prevent_default();
                            state.left_sidebar_open.set(true);
                            state.left_panel.set(LeftPanel::Search);
                            return;
                        }
                        ShortcutAction::FindInNote => {
                            e.prevent_default();
                            state.open_find_in_note(false);
                            return;
                        }
                        ShortcutAction::ReplaceInNote => {
                            e.prevent_default();
                            state.open_find_in_note(true);
                            return;
                        }
                        ShortcutAction::SelectAll => {
                            if (state.active_page)() == state::ActivePage::Workspace
                                && (state.active_note_path)().is_some()
                            {
                                let mut st = state;
                                spawn(async move {
                                    let mut eval = dioxus::document::eval(
                                        r#"
                                        const el = document.activeElement;
                                        const inNative = el && (el.tagName === 'TEXTAREA' || el.tagName === 'INPUT' || el.isContentEditable || el.closest?.('.cm-content'));
                                        dioxus.send(Boolean(inNative));
                                        "#,
                                    );
                                    let in_native = eval.recv::<bool>().await.unwrap_or(false);
                                    if !in_native {
                                        st.perform_edit_action("select_all");
                                    }
                                });
                            }
                            return;
                        }
                        ShortcutAction::Undo => {
                            if (state.active_note_path)().is_some() {
                                let mut st = state;
                                spawn(async move {
                                    let mut eval = dioxus::document::eval(
                                        r#"
                                        const el = document.activeElement;
                                        const inNative = el && (el.tagName === 'TEXTAREA' || el.isContentEditable || el.closest?.('.cm-content'));
                                        dioxus.send(Boolean(inNative));
                                        "#,
                                    );
                                    if !eval.recv::<bool>().await.unwrap_or(false) {
                                        st.undo_note();
                                    }
                                });
                            }
                            return;
                        }
                        ShortcutAction::Redo => {
                            if (state.active_note_path)().is_some() {
                                let mut st = state;
                                spawn(async move {
                                    let mut eval = dioxus::document::eval(
                                        r#"
                                        const el = document.activeElement;
                                        const inNative = el && (el.tagName === 'TEXTAREA' || el.isContentEditable || el.closest?.('.cm-content'));
                                        dioxus.send(Boolean(inNative));
                                        "#,
                                    );
                                    if !eval.recv::<bool>().await.unwrap_or(false) {
                                        st.redo_note();
                                    }
                                });
                            }
                            return;
                        }
                        ShortcutAction::CommandPalette => {
                            e.prevent_default();
                            if (state.plugin_command_palette)() {
                                cmd_query.set(String::new());
                                cmd_selected.set(0);
                                state.command_palette_open.set(!(state.command_palette_open)());
                            } else {
                                state.notify("Command palette is disabled in Settings");
                            }
                            return;
                        }
                        ShortcutAction::CloseTab => {
                            e.prevent_default();
                            state.close_active_tab();
                            return;
                        }
                        ShortcutAction::NextTab => {
                            e.prevent_default();
                            state.next_tab();
                            return;
                        }
                        ShortcutAction::PrevTab => {
                            e.prevent_default();
                            state.prev_tab();
                            return;
                        }
                        ShortcutAction::OpenAssistant => {
                            e.prevent_default();
                            if (state.active_page)() == state::ActivePage::Assistant {
                                state.active_page.set(state::ActivePage::Workspace);
                            } else {
                                state.open_assistant_tab();
                            }
                            return;
                        }
                        ShortcutAction::ToggleGraph => {
                            e.prevent_default();
                            if (state.active_page)() == state::ActivePage::Graph {
                                state.active_page.set(state::ActivePage::Workspace);
                            } else if (state.active_page)() == state::ActivePage::Workspace
                                && (state.active_note_path)().is_some()
                            {
                                let next = !(state.graph_split_open)();
                                state.graph_split_open.set(next);
                            } else {
                                state.active_page.set(state::ActivePage::Graph);
                            }
                            return;
                        }
                        ShortcutAction::ToggleLeftSidebar => {
                            e.prevent_default();
                            state.left_sidebar_open.set(!(state.left_sidebar_open)());
                            return;
                        }
                        ShortcutAction::ToggleRightSidebar => {
                            e.prevent_default();
                            state.right_sidebar_open.set(!(state.right_sidebar_open)());
                            return;
                        }
                        ShortcutAction::ToggleMode => {
                            e.prevent_default();
                            state.commit_block_edit();
                            let next = if (state.editor_mode)() == EditorMode::Source {
                                EditorMode::Hybrid
                            } else {
                                EditorMode::Source
                            };
                            state.editor_mode.set(next);
                            return;
                        }
                        ShortcutAction::OpenSettings => {
                            e.prevent_default();
                            open_settings_window(&state, &win_for_keys);
                            return;
                        }
                        ShortcutAction::GoToLine => {
                            if (state.active_note_path)().is_some() {
                                e.prevent_default();
                                goto_line_input.set(String::new());
                                state.go_to_line_open.set(true);
                                return;
                            }
                        }
                        ShortcutAction::ToggleWordWrap => {
                            e.prevent_default();
                            let next = !(state.word_wrap)();
                            state.word_wrap.set(next);
                            state.notify(if next { "Word Wrap: On" } else { "Word Wrap: Off" });
                            return;
                        }
                        ShortcutAction::NavigateBack => {
                            e.prevent_default();
                            state.go_back();
                            return;
                        }
                        ShortcutAction::NavigateForward => {
                            e.prevent_default();
                            state.go_forward();
                            return;
                        }
                        ShortcutAction::InsertEditCheckbox => {
                            e.prevent_default();
                            state.insert_edit_checkbox();
                            return;
                        }
                        ShortcutAction::CommitBlockEdit => {}
                    }
                }

                if !ctrl && !alt && shift {
                    let dir_gran = match e.key() {
                        Key::ArrowUp => Some(("backward", "line")),
                        Key::ArrowDown => Some(("forward", "line")),
                        Key::ArrowLeft => Some(("backward", "character")),
                        Key::ArrowRight => Some(("forward", "character")),
                        _ => None,
                    };
                    if let Some((dir, gran)) = dir_gran {
                        if (state.active_page)() == state::ActivePage::Workspace
                            && (state.active_note_path)().is_some()
                        {
                            e.prevent_default();
                            let _ = dioxus::document::eval(&format!(
                                r#"
                                const el = document.activeElement;
                                if (el && (el.tagName === 'TEXTAREA' || el.tagName === 'INPUT' || el.isContentEditable || el.closest?.('.cm-content'))) {{
                                    return;
                                }}
                                const sel = window.getSelection && window.getSelection();
                                const noteEl = document.querySelector('[data-print-note="true"]');
                                if (sel && noteEl) {{
                                    if (sel.rangeCount === 0) {{
                                        const firstLine = noteEl.querySelector('[data-line-idx]');
                                        if (firstLine) {{
                                            const r = document.createRange();
                                            r.selectNodeContents(firstLine);
                                            r.collapse(true);
                                            sel.removeAllRanges();
                                            sel.addRange(r);
                                        }}
                                    }}
                                    if (typeof sel.modify === 'function') {{
                                        sel.modify('extend', '{dir}', '{gran}');
                                    }}
                                }}
                                "#
                            ));
                            return;
                        }
                    }
                }

                if !ctrl
                    && !alt
                    && matches!(e.key(), Key::Backspace | Key::Delete)
                    && (state.active_page)() == state::ActivePage::Workspace
                    && (state.active_note_path)().is_some()
                    && (state.active_doc_editable)()
                {
                    let mut st = state;
                    spawn(async move {
                        st.delete_selected_note_lines().await;
                    });
                }

                // Keep `ctrl+shift+z` as secondary redo alias and `ctrl+1..9` tab switching
                if ctrl && !alt {
                    if matches!(e.key(), Key::Character(ref ch) if ch.eq_ignore_ascii_case("z")) && shift {
                        if (state.active_note_path)().is_some() {
                            let mut st = state;
                            spawn(async move {
                                let mut eval = dioxus::document::eval(
                                    r#"
                                    const el = document.activeElement;
                                    const inNative = el && (el.tagName === 'TEXTAREA' || el.isContentEditable || el.closest?.('.cm-content'));
                                    dioxus.send(Boolean(inNative));
                                    "#,
                                );
                                if !eval.recv::<bool>().await.unwrap_or(false) {
                                    st.redo_note();
                                }
                            });
                        }
                        return;
                    }
                    if let Key::Character(ref ch) = e.key() {
                        if ch.len() == 1 && ch.as_bytes()[0].is_ascii_digit() {
                            let digit = (ch.as_bytes()[0] - b'0') as usize;
                            if (1..=9).contains(&digit) {
                                e.prevent_default();
                                state.select_tab(digit - 1);
                            }
                        }
                    }
                }
            },

            if (state.show_welcome_page)() {
                WelcomeView { is_standalone_manager: false }
            } else {
                DesktopTitlebar {}

                main { class: "flex-1 flex min-h-0 overflow-hidden",
                    Home {}
                }
            }

            // Command Palette
            {
                let q = cmd_query().trim().to_ascii_lowercase();
                let kb = (state.keybindings)();
                let mut commands: Vec<(&'static str, &'static str, String)> = vec![
                    ("new_note", "New note", kb.get(ShortcutAction::NewNote)),
                    ("insert_edit_checkbox", "Insert edit/note checkbox (- [e] )", kb.get(ShortcutAction::InsertEditCheckbox)),
                    ("new_folder", "New folder", kb.get(ShortcutAction::NewFolder)),
                    ("new_tab", "New tab", kb.get(ShortcutAction::NewTab)),
                    ("close_tab", "Close current tab", kb.get(ShortcutAction::CloseTab)),
                    ("next_tab", "Next tab", kb.get(ShortcutAction::NextTab)),
                    ("prev_tab", "Previous tab", kb.get(ShortcutAction::PrevTab)),
                    ("save", "Save active note", kb.get(ShortcutAction::Save)),
                    ("go_back", "Navigate back", kb.get(ShortcutAction::NavigateBack)),
                    ("go_forward", "Navigate forward", kb.get(ShortcutAction::NavigateForward)),
                    ("toggle_mode", "Toggle Reading / Source mode", kb.get(ShortcutAction::ToggleMode)),
                    ("find_note", "Find in current note", kb.get(ShortcutAction::FindInNote)),
                    ("search_vault", "Search vault", kb.get(ShortcutAction::GlobalSearch)),
                    ("graph", "Toggle Knowledge Graph", kb.get(ShortcutAction::ToggleGraph)),
                    ("db_builder", "Open Database Builder (SQL / Postgres / MongoDB)", kb.get(ShortcutAction::OpenDbBuilder)),
                    ("assistant", "Open AI Assistant", kb.get(ShortcutAction::OpenAssistant)),
                    ("assistant_sidebar", "Toggle AI Assistant Sidebar", String::new()),
                    ("toggle_left", "Toggle Left Sidebar", kb.get(ShortcutAction::ToggleLeftSidebar)),
                    ("toggle_right", "Toggle Right Sidebar", kb.get(ShortcutAction::ToggleRightSidebar)),
                    ("toggle_theme", "Toggle Dark / Light theme", String::new()),
                    ("rebuild_index", "Refresh & rebuild vault index", String::new()),
                    ("optimize_db", "Optimize & compact storage", String::new()),
                    ("manage_vaults", "Manage vaults...", String::new()),
                    ("settings", "Open Settings", kb.get(ShortcutAction::OpenSettings)),
                ];
                if (state.plugin_daily_notes)() {
                    commands.insert(1, ("daily_note", "Open today's daily note", String::new()));
                }
                if (state.plugin_canvas)() {
                    commands.insert(2, ("new_canvas", "New canvas", String::new()));
                }
<<<<<<< HEAD
                if (state.plugin_templates)() {
                    commands.insert(2, ("insert_template", "Templates: Insert template into current note", String::new()));
                    commands.insert(3, ("new_from_template", "Templates: Create note from template", String::new()));
=======
                if (state.plugin_templates)() && (state.vault)().is_some() {
                    commands.push((
                        "insert_template",
                        "Insert template into note",
                        String::new(),
                    ));
                    commands.push((
                        "new_note_from_template",
                        "New note from template",
                        String::new(),
                    ));
>>>>>>> e7f7dabd68e02c1b62a28aa803f69b30f476d9f4
                }
                #[cfg(debug_assertions)]
                {
                    commands.push(("devtools", "Toggle Inspect / DevTools", "f12 / ctrl+shift+i".to_string()));
                }
                let filtered: Vec<_> = commands
                    .into_iter()
                    .filter(|(_, label, shortcut)| {
                        q.is_empty()
                            || label.to_ascii_lowercase().contains(&q)
                            || shortcut.to_ascii_lowercase().contains(&q)
                    })
                    .collect();
                let filtered_len = filtered.len();
                let active_cmd_idx = if filtered_len == 0 {
                    0
                } else {
                    cmd_selected().min(filtered_len - 1)
                };
                let filtered_for_enter = filtered.clone();
                let win_enter = window.clone();
                let win_list = window.clone();

                rsx! {
            if (state.go_to_line_open)() {
                div {
                    class: "fixed inset-0 z-50 bg-black/45 flex items-start justify-center pt-24 p-4",
                    onclick: move |_| state.go_to_line_open.set(false),
                    div {
                        class: "w-full max-w-xs rounded-lg border border-border bg-popover p-4 shadow-2xl space-y-3 text-xs",
                        onclick: move |e| e.stop_propagation(),
                        div { class: "font-medium text-foreground",
                            "Go to Line ({kb.get(ShortcutAction::GoToLine)})"
                        }
                        input {
                            r#type: "text",
                            placeholder: "Enter line number...",
                            autofocus: true,
                            class: "w-full h-9 rounded-md border border-border bg-background px-3.5 py-2 text-xs text-foreground focus:outline-none focus:border-primary",
                            value: "{goto_line_input}",
                            onmounted: move |evt: MountedEvent| {
                                spawn(async move {
                                    let _ = evt.set_focus(true).await;
                                });
                            },
                            oninput: move |e| goto_line_input.set(e.value()),
                            onkeydown: move |e: KeyboardEvent| {
                                if e.key() == Key::Escape {
                                    state.go_to_line_open.set(false);
                                } else if e.key() == Key::Enter {
                                    if let Ok(line_num) = goto_line_input().trim().parse::<usize>() {
                                        let target = line_num.saturating_sub(1);
                                        state.pending_goto_line.set(Some(target));
                                        state.go_to_line_open.set(false);
                                    }
                                }
                            },
                        }
                    }
                }
            }

                    Dialog {
                        open: command_palette_open,
                        on_open_change: move |open: bool| {
                            state.command_palette_open.set(open);
                            if !open {
                                cmd_query.set(String::new());
                                cmd_selected.set(0);
                            }
                        },
                        DialogOverlay {
                            dismiss: DismissBehavior {
                                escape_key: true,
                                outside_pointer: true,
                                focus_outside: false,
                            },
                        }
                        DialogContent { class: "max-w-md p-0 overflow-hidden",
                            div { class: "flex items-center gap-2 p-3 border-b border-border",
                                Input {
                                    size: InputSize::Sm,
                                    placeholder: "Type a command...",
                                    onmounted: move |evt: MountedEvent| {
                                        spawn(async move {
                                            let _ = evt.set_focus(true).await;
                                        });
                                    },
                                    class: "flex-1 min-w-0 h-9 px-3.5 bg-muted/30",
                                    value: cmd_query(),
                                    on_value_change: move |val| {
                                        cmd_query.set(val);
                                        cmd_selected.set(0);
                                        let _ = document::eval(
                                            "requestAnimationFrame(() => { const el = document.getElementById('cmd-palette-item-0'); if (el) el.scrollIntoView({ block: 'nearest' }); });",
                                        );
                                    },
                                    onkeydown: move |e: KeyboardEvent| {
                                        match e.key() {
                                            Key::ArrowDown => {
                                                e.prevent_default();
                                                if filtered_len > 0 {
                                                    let next = (active_cmd_idx + 1) % filtered_len;
                                                    cmd_selected.set(next);
                                                    let _ = document::eval(&format!(
                                                        "requestAnimationFrame(() => {{ const el = document.getElementById('cmd-palette-item-{next}'); if (el) el.scrollIntoView({{ block: 'nearest' }}); }});"
                                                    ));
                                                }
                                            }
                                            Key::ArrowUp => {
                                                e.prevent_default();
                                                if filtered_len > 0 {
                                                    let next = (active_cmd_idx + filtered_len - 1) % filtered_len;
                                                    cmd_selected.set(next);
                                                    let _ = document::eval(&format!(
                                                        "requestAnimationFrame(() => {{ const el = document.getElementById('cmd-palette-item-{next}'); if (el) el.scrollIntoView({{ block: 'nearest' }}); }});"
                                                    ));
                                                }
                                            }
                                            Key::Enter => {
                                                e.prevent_default();
                                                if let Some(&(id, _, _)) = filtered_for_enter.get(active_cmd_idx) {
                                                    state.command_palette_open.set(false);
                                                    cmd_query.set(String::new());
                                                    cmd_selected.set(0);
                                                    execute_palette_command(id, state, &win_enter);
                                                }
                                            }
                                            Key::Escape => {
                                                e.prevent_default();
                                                state.command_palette_open.set(false);
                                                cmd_query.set(String::new());
                                                cmd_selected.set(0);
                                            }
                                            _ => {}
                                        }
                                    },
                                }
                                Button {
                                    variant: ButtonVariant::Ghost,
                                    size: ButtonSize::IconSm,
                                    title: "Close (Esc)",
                                    "aria-label": "Close command palette",
                                    class: "h-8 w-8 shrink-0 text-muted-foreground hover:text-foreground",
                                    onclick: move |_| {
                                        state.command_palette_open.set(false);
                                        cmd_query.set(String::new());
                                        cmd_selected.set(0);
                                    },
                                    CloseIcon { size: 15 }
                                }
                            }
                            div { class: "max-h-72 overflow-y-auto p-1.5 space-y-0.5 text-xs",
                                if filtered.is_empty() {
                                    div { class: "px-3 py-6 text-center text-muted-foreground",
                                        "No matching commands."
                                    }
                                } else {
                                    for (idx, (id, label, shortcut)) in filtered.into_iter().enumerate() {
                                        {
                                            let win_c = win_list.clone();
                                            let is_sel = idx == active_cmd_idx;
                                            rsx! {
                                                button {
                                                    id: "cmd-palette-item-{idx}",
                                                    style: "scroll-margin: 6px;",
                                                    r#type: "button",
                                                    class: if is_sel {
                                                        "w-full flex items-center justify-between rounded-md px-3 py-2 text-left bg-accent text-accent-foreground cursor-pointer"
                                                    } else {
                                                        "w-full flex items-center justify-between rounded-md px-3 py-2 text-left hover:bg-accent/60 text-foreground cursor-pointer"
                                                    },
                                                    onmouseenter: move |_| cmd_selected.set(idx),
                                                    onclick: move |_| {
                                                        state.command_palette_open.set(false);
                                                        cmd_query.set(String::new());
                                                        cmd_selected.set(0);
                                                        execute_palette_command(id, state, &win_c);
                                                    },
                                                    span { "{label}" }
                                                    if !shortcut.is_empty() {
                                                        span { class: "text-[10px] text-muted-foreground font-mono", "{shortcut}" }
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

            // New Note Dialog
            Dialog {
                open: new_note_open,
                on_open_change: move |open: bool| {
                    if !open {
                        note_title_input.set(String::new());
                        state.new_note_template.set(None);
                    }
                    state.new_note_dialog_open.set(open);
                },
                DialogOverlay {
                    dismiss: DismissBehavior {
                        escape_key: true,
                        outside_pointer: true,
                        focus_outside: false,
                    },
                }
                DialogContent {
                    div { class: "flex flex-col space-y-1.5",
                        DialogTitle { "New Note" }
                        DialogDescription {
                            "Enter a title for the new Markdown note."
                        }
                    }
                    div { class: "space-y-2 py-2",
                        Label { "Note Title" }
                        Input {
                            value: note_title_input(),
                            placeholder: "e.g. Rust Ownership",
                            on_value_change: move |val| note_title_input.set(val),
                            onkeydown: move |e: KeyboardEvent| {
                                if e.key() == Key::Enter {
                                    create_note_from_dialog(state, note_title_input);
                                }
                            },
                        }
                    }
                    {
                        let templates = state.list_templates();
                        if templates.is_empty() {
                            rsx! {}
                        } else {
                            let current: Option<String> = (state.new_note_template)()
                                .map(|p| p.to_string_lossy().to_string());
                            let trigger_label = current
                                .as_deref()
                                .and_then(|value| {
                                    templates
                                        .iter()
                                        .find(|t| t.rel_path.to_string_lossy() == value)
                                        .map(|t| t.label.clone())
                                })
                                .unwrap_or_else(|| "No template (blank note)".to_string());
                            rsx! {
                                div { class: "space-y-2 pb-1",
                                    Label { "Template" }
                                    Select {
                                        value: current,
                                        on_value_change: move |id: String| {
                                            state.new_note_template.set(
                                                (!id.is_empty() && id != "__blank__")
                                                    .then(|| std::path::PathBuf::from(id)),
                                            );
                                        },
                                        SelectTrigger { class: "h-9 w-full justify-between px-3 text-xs",
                                            span { class: "truncate", "{trigger_label}" }
                                            ChevronDownIcon { size: 13, class: "text-muted-foreground shrink-0" }
                                        }
                                        SelectContent { class: "min-w-56 max-h-56 overflow-y-auto",
                                            SelectItem { value: "__blank__", class: "text-xs",
                                                "No template (blank note)"
                                            }
                                            for t in templates {
                                                SelectItem {
                                                    value: t.rel_path.to_string_lossy().to_string(),
                                                    class: "text-xs",
                                                    span { class: "truncate", "{t.label}" }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    div { class: "flex justify-end gap-2 mt-2",
                        Button {
                            variant: ButtonVariant::Secondary,
                            onclick: move |_| {
                                note_title_input.set(String::new());
                                state.new_note_template.set(None);
                                state.new_note_dialog_open.set(false);
                            },
                            "Cancel"
                        }
                        Button {
                            onclick: move |_| create_note_from_dialog(state, note_title_input),
                            "Create Note"
                        }
                    }
                }
            }

            // Confirm Delete Dialog (when confirm_delete is enabled in Settings)
            Dialog {
                open: (state.pending_delete)().is_some(),
                on_open_change: move |open: bool| {
                    if !open {
                        state.pending_delete.set(None);
                    }
                },
                DialogOverlay {
                    dismiss: DismissBehavior {
                        escape_key: true,
                        outside_pointer: true,
                        focus_outside: false,
                    },
                }
                DialogContent {
                    div { class: "flex flex-col space-y-1.5",
                        DialogTitle { "Confirm Deletion" }
                        DialogDescription {
                            match (state.pending_delete)() {
                                Some(state::PendingDelete::Folder(ref p)) => {
                                    format!("Permanently delete folder \"{}\" and all files inside it?", p.display())
                                }
                                Some(state::PendingDelete::File(ref p)) => {
                                    format!("Permanently delete \"{}\"?", p.display())
                                }
                                None => String::new(),
                            }
                        }
                    }
                    div { class: "flex justify-end gap-2 mt-3",
                        Button {
                            variant: ButtonVariant::Secondary,
                            onclick: move |_| state.pending_delete.set(None),
                            "Cancel"
                        }
                        Button {
                            variant: ButtonVariant::Destructive,
                            onclick: move |_| {
                                if let Some(target) = (state.pending_delete)() {
                                    state.pending_delete.set(None);
                                    match target {
                                        state::PendingDelete::File(p) => state.delete_document_now(p),
                                        state::PendingDelete::Folder(p) => state.delete_folder_now(p),
                                    }
                                }
                            },
                            "Delete"
                        }
                    }
                }
            }

            // New Canvas Modal (replaced by instant inline folder creation for folders)

            // New Canvas Dialog
            Dialog {
                open: new_canvas_open,
                on_open_change: move |open: bool| {
                    if !open {
                        canvas_title_input.set(String::new());
                    }
                    state.new_canvas_dialog_open.set(open);
                },
                DialogOverlay {
                    dismiss: DismissBehavior {
                        escape_key: true,
                        outside_pointer: true,
                        focus_outside: false,
                    },
                }
                DialogContent {
                    div { class: "flex flex-col space-y-1.5",
                        DialogTitle { "New Vector Canvas" }
                        DialogDescription {
                            "Enter a name for the new .canvas diagram."
                        }
                    }
                    div { class: "space-y-2 py-2",
                        Label { "Canvas Name" }
                        Input {
                            value: canvas_title_input(),
                            placeholder: "e.g. Architecture Map",
                            on_value_change: move |val| canvas_title_input.set(val),
                            onkeydown: move |e: KeyboardEvent| {
                                if e.key() == Key::Enter {
                                    let title = canvas_title_input();
                                    if state.create_new_canvas(title) {
                                        canvas_title_input.set(String::new());
                                        state.new_canvas_dialog_open.set(false);
                                    }
                                }
                            },
                        }
                    }
                    div { class: "flex justify-end gap-2 mt-2",
                        Button {
                            variant: ButtonVariant::Secondary,
                            onclick: move |_| {
                                canvas_title_input.set(String::new());
                                state.new_canvas_dialog_open.set(false);
                            },
                            "Cancel"
                        }
                        Button {
                            onclick: move |_| {
                                let title = canvas_title_input();
                                if state.create_new_canvas(title) {
                                    canvas_title_input.set(String::new());
                                    state.new_canvas_dialog_open.set(false);
                                }
                            },
                            "Create Canvas"
                        }
                    }
                }
            }

<<<<<<< HEAD
            // Template Picker Dialog
            Dialog {
                open: template_picker_open,
                on_open_change: move |open: bool| {
                    if !open {
                        tpl_query.set(String::new());
                        tpl_note_title.set(String::new());
                    }
                    state.template_picker_open.set(open);
                },
                DialogOverlay {
                    dismiss: DismissBehavior {
                        escape_key: true,
                        outside_pointer: true,
                        focus_outside: false,
                    },
                }
                DialogContent { class: "max-w-md",
                    {
                        let mode = (state.template_picker_mode)();
                        let templates = state.list_templates();
                        let q = tpl_query().trim().to_ascii_lowercase();
                        let filtered_tpls: Vec<_> = templates
                            .into_iter()
                            .filter(|(name, _)| q.is_empty() || name.to_ascii_lowercase().contains(&q))
                            .collect();
                        let folder = state.configured_templates_folder();
                        rsx! {
                            div { class: "flex flex-col space-y-1.5 text-center sm:text-left",
                                DialogTitle {
                                    if mode == TemplatePickerMode::InsertIntoActive {
                                        "Insert Template"
                                    } else {
                                        "New Note from Template"
                                    }
                                }
                                DialogDescription {
                                    "Choose a template from {folder}/. Supports {{title}}, {{date}}, and {{time}}."
                                }
                            }

                            div { class: "space-y-3 py-2",
                                if mode == TemplatePickerMode::CreateNewNote {
                                    Input {
                                        size: InputSize::Sm,
                                        placeholder: "New note title (optional, defaults to template name)...",
                                        class: "h-9 px-3.5 text-xs",
                                        value: tpl_note_title(),
                                        on_value_change: move |v| tpl_note_title.set(v),
                                    }
                                }

                                Input {
                                    size: InputSize::Sm,
                                    placeholder: "Filter templates...",
                                    class: "h-9 px-3.5 text-xs",
                                    value: tpl_query(),
                                    on_value_change: move |v| tpl_query.set(v),
                                    onmounted: move |evt: MountedEvent| {
                                        spawn(async move {
                                            let _ = evt.set_focus(true).await;
                                        });
                                    },
                                }

                                if filtered_tpls.is_empty() {
                                    div { class: "rounded-lg border border-dashed border-border p-5 text-center space-y-3",
                                        p { class: "text-xs text-muted-foreground",
                                            "No Markdown templates found in {folder}/."
                                        }
                                        Button {
                                            variant: ButtonVariant::Secondary,
                                            size: ButtonSize::Sm,
                                            class: "text-xs",
                                            onclick: move |_| {
                                                state.ensure_default_templates();
                                            },
                                            "Create Starter Templates"
                                        }
                                    }
                                } else {
                                    div { class: "max-h-60 overflow-y-auto space-y-1 pr-1",
                                        for (name, rel_path) in filtered_tpls {
                                            {
                                                let path_click = rel_path.clone();
                                                let rel_label = rel_path.to_string_lossy().replace('\\', "/");
                                                rsx! {
                                                    button {
                                                        r#type: "button",
                                                        class: "w-full flex items-center justify-between gap-2 rounded-md px-3 py-2 text-left hover:bg-accent/70 cursor-pointer transition-colors",
                                                        onclick: move |_| {
                                                            if mode == TemplatePickerMode::InsertIntoActive {
                                                                state.insert_template(&path_click);
                                                            } else {
                                                                let custom = tpl_note_title();
                                                                let title_opt = if custom.trim().is_empty() {
                                                                    None
                                                                } else {
                                                                    Some(custom)
                                                                };
                                                                state.create_note_from_template(&path_click, title_opt);
                                                            }
                                                            tpl_query.set(String::new());
                                                            tpl_note_title.set(String::new());
                                                            state.template_picker_open.set(false);
                                                        },
                                                        span { class: "text-xs font-medium text-foreground truncate", "{name}" }
                                                        span { class: "text-[11px] font-mono text-muted-foreground truncate shrink-0 max-w-44", "{rel_label}" }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            div { class: "flex items-center justify-between gap-2 mt-1",
                                Button {
                                    variant: ButtonVariant::Ghost,
                                    size: ButtonSize::Sm,
                                    class: "text-xs text-muted-foreground",
                                    onclick: move |_| {
                                        state.ensure_default_templates();
                                    },
                                    "+ Starter Templates"
                                }
                                Button {
                                    variant: ButtonVariant::Secondary,
                                    size: ButtonSize::Sm,
                                    onclick: move |_| {
                                        tpl_query.set(String::new());
                                        tpl_note_title.set(String::new());
                                        state.template_picker_open.set(false);
                                    },
                                    "Cancel"
                                }
                            }
                        }
                    }
                }
            }
=======
            // Template picker (insert into note / new note from template)
            TemplatePicker {}
>>>>>>> e7f7dabd68e02c1b62a28aa803f69b30f476d9f4

            // About Orynthia Dialog
            Dialog {
                open: about_open,
                on_open_change: move |open| state.about_open.set(open),
                DialogOverlay {
                    dismiss: DismissBehavior {
                        escape_key: true,
                        outside_pointer: true,
                        focus_outside: false,
                    },
                }
                DialogContent {
                    div { class: "flex flex-col space-y-1.5 text-center sm:text-left",
                        DialogTitle { class: "flex items-center gap-2",
                            img { src: APP_LOGO, alt: "Orynthia", class: "h-5 w-5 rounded" }
                            "Orynthia"
                        }
                        DialogDescription {
                            "Local-first Markdown knowledge management built with Rust, Dioxus 0.7, Tailwind CSS, and shadcn components."
                        }
                    }
                    div { class: "flex flex-col-reverse sm:flex-row sm:justify-end sm:space-x-2 mt-4",
                        Button {
                            variant: ButtonVariant::Secondary,
                            onclick: move |_| state.about_open.set(false),
                            "Close"
                        }
                    }
                }
            }
        }
    }
}

/// Create a note from the New Note dialog, seeding it from the selected
/// template when one is chosen.
fn create_note_from_dialog(mut state: WorkspaceState, mut title_input: Signal<String>) {
    let title = title_input();
    let template = (state.new_note_template)();
    let created = match template.as_ref() {
        Some(rel) => state.create_note_from_template(title, Some(rel)),
        None => state.create_new_note(title),
    };
    if created {
        title_input.set(String::new());
        state.new_note_template.set(None);
        state.new_note_dialog_open.set(false);
    }
}

fn execute_palette_command(id: &str, mut state: WorkspaceState, win: &DesktopContext) {
    match id {
        "new_note" => {
            state.create_untitled_note();
        }
        "insert_edit_checkbox" => {
            state.insert_edit_checkbox();
        }
        "daily_note" => {
            state.open_today_daily_note();
        }
        "insert_template" => {
            state.open_template_picker(TemplateMode::Insert);
        }
        "new_note_from_template" => {
            state.open_template_picker(TemplateMode::NewNote);
        }
        "new_canvas" => {
            state.create_untitled_canvas();
        }
        "insert_template" => {
            state.open_template_picker(TemplatePickerMode::InsertIntoActive);
        }
        "new_from_template" => {
            state.open_template_picker(TemplatePickerMode::CreateNewNote);
        }
        "new_folder" => {
            state.create_untitled_folder();
        }
        "new_tab" => {
            state.new_tab();
        }
        "close_tab" => {
            state.close_active_tab();
        }
        "next_tab" => {
            state.next_tab();
        }
        "prev_tab" => {
            state.prev_tab();
        }
        "save" => {
            state.save_active_note();
        }
        "go_back" => {
            state.go_back();
        }
        "go_forward" => {
            state.go_forward();
        }
        "toggle_mode" => {
            state.commit_block_edit();
            let next = if (state.editor_mode)() == EditorMode::Source {
                EditorMode::Hybrid
            } else {
                EditorMode::Source
            };
            state.editor_mode.set(next);
        }
        "find_note" => {
            state.open_find_in_note(false);
        }
        "search_vault" => {
            state.left_sidebar_open.set(true);
            state.left_panel.set(LeftPanel::Search);
        }
        "db_builder" => {
            state.open_db_builder_tab();
        }
        "graph" => {
            if (state.active_page)() == state::ActivePage::Workspace
                && (state.active_note_path)().is_some()
            {
                let next = !(state.graph_split_open)();
                state.graph_split_open.set(next);
            } else {
                state.active_page.set(state::ActivePage::Graph);
            }
        }
        "assistant" => {
            state.active_page.set(state::ActivePage::Assistant);
        }
        "assistant_sidebar" => {
            state.right_sidebar_open.set(true);
            state.right_panel.set(state::RightPanel::Assistant);
        }
        "toggle_left" => {
            state.left_sidebar_open.set(!(state.left_sidebar_open)());
        }
        "toggle_right" => {
            state.right_sidebar_open.set(!(state.right_sidebar_open)());
        }
        "toggle_theme" => {
            state.set_dark_mode(!(state.dark_mode)());
        }
        "rebuild_index" => {
            state.rebuild_database_index();
        }
        "optimize_db" => {
            state.optimize_databases();
        }
        "manage_vaults" => {
            views::open_vault_manager_window(
                (state.dark_mode)(),
                (state.hardware_acceleration)(),
                win,
            );
        }
        "settings" => {
            open_settings_window(&state, win);
        }
        "devtools" => {
            toggle_devtools(win);
        }
        _ => {}
    }
}
