#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod app_icon;
mod config;
mod device;
mod icons;
mod protocol;
mod render;
mod sysmon;
mod tray;
mod ui_theme;

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Color32, ColorImage, CornerRadius, FontId, Layout, Margin, Pos2, Rect, RichText,
    Sense, Stroke, TextureHandle, TextureOptions, Vec2,
};

use actions::{ActionOutcome, PressDecision, PressInputTracker};
use config::{
    Action, AppConfig, CustomShortcut, DeviceControlKind, IconFit, IconPack, KeyConfig, KeyStyle,
    KeyTheme, MediaKind, MouseKind, MultiStep, PressActivationMode, Profile,
};
use device::{DeviceCommand, DeviceDiagnostics, DeviceEvent, DeviceHandle};
use icons::IconId;
use protocol::{COLS, KEY_COUNT, LOGO_HEIGHT, LOGO_WIDTH, PID, ROWS, VID};
use sysmon::{SysMetric, SysMonitor};
use tray::{TrayEvent, TrayHandle};
use ui_theme::{
    ACCENT, ACCENT_SOFT, BG_CANVAS, BG_CONTROL, BG_HEADER, BG_PANEL, BG_SIDEBAR, BG_STATUS_BAR,
    BORDER_HAIRLINE, BORDER_HOVER, ERROR, ERROR_BG, ERROR_BORDER, NavIcon, SUCCESS, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY, WARNING,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Deck,
    Icons,
    Wallpaper,
    Profiles,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DragPayload {
    CatalogItem(usize),
    CustomShortcut(usize),
    KeySlot(usize),
}

struct ActionCatalogItem {
    category: &'static str,
    name: &'static str,
    icon: IconId,
    hint: &'static str,
    default_label: &'static str,
    default_style: KeyStyle,
    default_accent: Option<[u8; 3]>,
    action_fn: fn(&[String]) -> Action,
}

impl ActionCatalogItem {
    fn new(
        category: &'static str,
        name: &'static str,
        icon: IconId,
        default_label: &'static str,
        action_fn: fn(&[String]) -> Action,
    ) -> Self {
        Self {
            category,
            name,
            icon,
            hint: icon.usage(),
            default_label,
            default_style: KeyStyle::Standard,
            default_accent: None,
            action_fn,
        }
    }

    fn with_hint(mut self, hint: &'static str) -> Self {
        self.hint = hint;
        self
    }

    fn metric(
        name: &'static str,
        icon: IconId,
        style: KeyStyle,
        metric: SysMetric,
        action_fn: fn(&[String]) -> Action,
    ) -> Self {
        Self {
            category: "System Monitor",
            name,
            icon,
            hint: metric.description(),
            default_label: metric.short_header(),
            default_style: style,
            default_accent: Some(metric.default_accent()),
            action_fn,
        }
    }
}

fn action_catalog() -> Vec<ActionCatalogItem> {
    vec![
        // Live Windows System Monitor (Ring / Liquid gauges matching reference style)
        ActionCatalogItem::metric("Active Time", IconId::Clock, KeyStyle::LiquidGauge, SysMetric::ActiveTime, |_| {
            Action::SystemMonitor { metric: SysMetric::ActiveTime }
        }),
        ActionCatalogItem::metric("Last Active", IconId::History, KeyStyle::LiquidGauge, SysMetric::LastActive, |_| {
            Action::SystemMonitor { metric: SysMetric::LastActive }
        }),
        ActionCatalogItem::metric("CPU Usage", IconId::Bolt, KeyStyle::RingGauge, SysMetric::Cpu, |_| {
            Action::SystemMonitor { metric: SysMetric::Cpu }
        }),
        ActionCatalogItem::metric("RAM Usage", IconId::Bolt, KeyStyle::LiquidGauge, SysMetric::Ram, |_| {
            Action::SystemMonitor { metric: SysMetric::Ram }
        }),
        ActionCatalogItem::metric("GPU Usage", IconId::Bolt, KeyStyle::RingGauge, SysMetric::Gpu, |_| {
            Action::SystemMonitor { metric: SysMetric::Gpu }
        }),
        ActionCatalogItem::metric("GPU Temp", IconId::Bolt, KeyStyle::LiquidGauge, SysMetric::GpuTemp, |_| {
            Action::SystemMonitor { metric: SysMetric::GpuTemp }
        }),
        ActionCatalogItem::metric("Disk (C:)", IconId::Bolt, KeyStyle::RingGauge, SysMetric::Disk, |_| {
            Action::SystemMonitor { metric: SysMetric::Disk }
        }),
        ActionCatalogItem::metric("Net Down", IconId::Bolt, KeyStyle::LiquidGauge, SysMetric::NetDown, |_| {
            Action::SystemMonitor { metric: SysMetric::NetDown }
        }),
        ActionCatalogItem::metric("Net Up", IconId::Bolt, KeyStyle::LiquidGauge, SysMetric::NetUp, |_| {
            Action::SystemMonitor { metric: SysMetric::NetUp }
        }),
        ActionCatalogItem::metric("Battery", IconId::Bolt, KeyStyle::RingGauge, SysMetric::Battery, |_| {
            Action::SystemMonitor { metric: SysMetric::Battery }
        }),
        ActionCatalogItem::metric("Live Clock", IconId::Clock, KeyStyle::LiquidGauge, SysMetric::Clock, |_| {
            Action::SystemMonitor { metric: SysMetric::Clock }
        }),
        ActionCatalogItem::metric("Uptime", IconId::History, KeyStyle::LiquidGauge, SysMetric::Uptime, |_| {
            Action::SystemMonitor { metric: SysMetric::Uptime }
        }),
        // Audio & Media
        ActionCatalogItem::new("Audio & Media", "Play / Pause", IconId::Music, "", |_| {
            Action::MediaKey { kind: MediaKind::PlayPause }
        }),
        ActionCatalogItem::new("Audio & Media", "Mute Toggle", IconId::Mute, "", |_| {
            Action::MediaKey { kind: MediaKind::Mute }
        }),
        ActionCatalogItem::new("Audio & Media", "Volume Up", IconId::VolumeUp, "", |_| {
            Action::MediaKey { kind: MediaKind::VolumeUp }
        }),
        ActionCatalogItem::new("Audio & Media", "Volume Down", IconId::VolumeDown, "", |_| {
            Action::MediaKey { kind: MediaKind::VolumeDown }
        }),
        ActionCatalogItem::new("Audio & Media", "Next Track", IconId::Next, "", |_| {
            Action::MediaKey { kind: MediaKind::NextTrack }
        }),
        ActionCatalogItem::new("Audio & Media", "Previous Track", IconId::Prev, "", |_| {
            Action::MediaKey { kind: MediaKind::PrevTrack }
        }),
        ActionCatalogItem::new("Audio & Media", "Stop Media", IconId::Stop, "", |_| {
            Action::MediaKey { kind: MediaKind::Stop }
        }),
        ActionCatalogItem::new("Audio & Media", "Audio Output Switch", IconId::AudioSwitch, "AUDIO", |_| {
            Action::SwitchAudioOutput
        })
        .with_hint("Cycle to the next active Windows audio output device"),
        // System & Shortcuts
        ActionCatalogItem::new("System", "Open App", IconId::Folder, "", |_| {
            Action::OpenApp { path: String::new(), args: String::new() }
        }),
        ActionCatalogItem::new("System", "Terminal", IconId::Terminal, "", |_| {
            Action::OpenApp { path: "wt.exe".into(), args: String::new() }
        }),
        ActionCatalogItem::new("System", "Calculator", IconId::Calculator, "", |_| {
            Action::OpenApp { path: "calc.exe".into(), args: String::new() }
        }),
        ActionCatalogItem::new("System", "Task Manager", IconId::TaskMgr, "", |_| {
            Action::Hotkey { ctrl: true, alt: false, shift: true, win: false, key: "Esc".into() }
        }),
        ActionCatalogItem::new("System", "Screenshot", IconId::Screenshot, "", |_| {
            Action::Hotkey { ctrl: false, alt: false, shift: true, win: true, key: "S".into() }
        }),
        ActionCatalogItem::new("System", "Show Desktop", IconId::Desktop, "", |_| {
            Action::Hotkey { ctrl: false, alt: false, shift: false, win: true, key: "D".into() }
        }),
        ActionCatalogItem::new("System", "Lock PC", IconId::Lock, "", |_| {
            Action::Hotkey { ctrl: false, alt: false, shift: false, win: true, key: "L".into() }
        }),
        ActionCatalogItem::new("System", "Sleep PC", IconId::Sleep, "", |_| Action::SleepPc),
        ActionCatalogItem::new("System", "Shutdown PC", IconId::Power, "", |_| Action::ShutdownPc)
            .with_hint("Shut down Windows immediately"),
        ActionCatalogItem::new("System", "Close Window", IconId::Close, "", |_| {
            Action::Hotkey { ctrl: false, alt: true, shift: false, win: false, key: "F4".into() }
        }),
        ActionCatalogItem::new("System", "Hotkey", IconId::Bolt, "", |_| {
            Action::Hotkey { ctrl: true, alt: false, shift: false, win: false, key: "C".into() }
        }),
        ActionCatalogItem::new("System", "Run Command", IconId::Code, "", |_| {
            Action::RunCommand { command: String::new() }
        }),
        ActionCatalogItem::new("System", "Type Text", IconId::Chat, "", |_| {
            Action::TypeText { text: String::new() }
        }),
        ActionCatalogItem::new("System", "File Explorer", IconId::Folder, "FILES", |_| {
            Action::OpenApp { path: "explorer.exe".into(), args: String::new() }
        })
        .with_hint("Open Windows File Explorer"),
        ActionCatalogItem::new("System", "Windows Settings", IconId::Settings, "SET", |_| {
            Action::OpenApp { path: "ms-settings:".into(), args: String::new() }
        })
        .with_hint("Open Windows Settings"),
        ActionCatalogItem::new("System", "Sound Settings", IconId::VolumeUp, "AUDIO", |_| {
            Action::OpenApp { path: "ms-settings:sound".into(), args: String::new() }
        })
        .with_hint("Open Windows Sound input/output settings"),
        ActionCatalogItem::new("System", "Display Settings", IconId::Desktop, "DISP", |_| {
            Action::OpenApp { path: "ms-settings:display".into(), args: String::new() }
        })
        .with_hint("Open Windows Display & monitor settings"),
        ActionCatalogItem::new("System", "Notepad", IconId::Chat, "NOTE", |_| {
            Action::OpenApp { path: "notepad.exe".into(), args: String::new() }
        })
        .with_hint("Open Notepad for quick notes"),
        ActionCatalogItem::new("System", "Clipboard History", IconId::Bookmark, "CLIP", |_| {
            Action::Hotkey { ctrl: false, alt: false, shift: false, win: true, key: "V".into() }
        })
        .with_hint("Open Windows Clipboard History (Win+V)"),
        ActionCatalogItem::new("System", "Switch App", IconId::Layers, "TAB", |_| {
            Action::Hotkey { ctrl: false, alt: true, shift: false, win: false, key: "Tab".into() }
        })
        .with_hint("Switch to the previous window (Alt+Tab)"),
        ActionCatalogItem::new("System", "Copy", IconId::Bolt, "COPY", |_| {
            Action::Hotkey { ctrl: true, alt: false, shift: false, win: false, key: "C".into() }
        })
        .with_hint("Copy selection (Ctrl+C)"),
        ActionCatalogItem::new("System", "Paste", IconId::Bolt, "PASTE", |_| {
            Action::Hotkey { ctrl: true, alt: false, shift: false, win: false, key: "V".into() }
        })
        .with_hint("Paste clipboard (Ctrl+V)"),
        ActionCatalogItem::new("System", "Undo", IconId::Back, "UNDO", |_| {
            Action::Hotkey { ctrl: true, alt: false, shift: false, win: false, key: "Z".into() }
        })
        .with_hint("Undo last action (Ctrl+Z)"),
        // Browser
        ActionCatalogItem::new("Browser", "Website", IconId::Globe, "", |_| {
            Action::OpenUrl { url: "https://".into() }
        }),
        ActionCatalogItem::new("Browser", "New Tab", IconId::Globe, "NEW", |_| {
            Action::Hotkey { ctrl: true, alt: false, shift: false, win: false, key: "T".into() }
        })
        .with_hint("Open a new browser tab (Ctrl+T)"),
        ActionCatalogItem::new("Browser", "Close Tab", IconId::Close, "TAB X", |_| {
            Action::Hotkey { ctrl: true, alt: false, shift: false, win: false, key: "W".into() }
        })
        .with_hint("Close current browser tab (Ctrl+W)"),
        ActionCatalogItem::new("Browser", "Reopen Tab", IconId::Refresh, "REOPEN", |_| {
            Action::Hotkey { ctrl: true, alt: false, shift: true, win: false, key: "T".into() }
        })
        .with_hint("Reopen last closed browser tab (Ctrl+Shift+T)"),
        ActionCatalogItem::new("Browser", "Back", IconId::Back, "", |_| {
            Action::Hotkey { ctrl: false, alt: true, shift: false, win: false, key: "Left".into() }
        }),
        ActionCatalogItem::new("Browser", "Forward", IconId::Forward, "", |_| {
            Action::Hotkey { ctrl: false, alt: true, shift: false, win: false, key: "Right".into() }
        }),
        ActionCatalogItem::new("Browser", "Refresh", IconId::Refresh, "", |_| {
            Action::Hotkey { ctrl: false, alt: false, shift: false, win: false, key: "F5".into() }
        }),
        ActionCatalogItem::new("Browser", "Bookmark", IconId::Bookmark, "", |_| {
            Action::Hotkey { ctrl: true, alt: false, shift: false, win: false, key: "D".into() }
        }),
        // Mouse
        ActionCatalogItem::new("Mouse", "Left Click", IconId::Mouse, "", |_| {
            Action::Mouse { kind: MouseKind::LeftClick }
        }),
        ActionCatalogItem::new("Mouse", "Double Click", IconId::Mouse, "", |_| {
            Action::Mouse { kind: MouseKind::DoubleClick }
        }),
        ActionCatalogItem::new("Mouse", "Right Click", IconId::Mouse, "RMB", |_| {
            Action::Mouse { kind: MouseKind::RightClick }
        })
        .with_hint("Send a right mouse click"),
        ActionCatalogItem::new("Mouse", "Middle Click", IconId::Mouse, "MMB", |_| {
            Action::Mouse { kind: MouseKind::MiddleClick }
        })
        .with_hint("Send a middle mouse click (open links in new tab / close tab)"),
        ActionCatalogItem::new("Mouse", "Scroll Up", IconId::Mouse, "SCR+", |_| {
            Action::Mouse { kind: MouseKind::ScrollUp }
        })
        .with_hint("Scroll mouse wheel up"),
        ActionCatalogItem::new("Mouse", "Scroll Down", IconId::Mouse, "SCR-", |_| {
            Action::Mouse { kind: MouseKind::ScrollDown }
        })
        .with_hint("Scroll mouse wheel down"),
        // Device
        ActionCatalogItem::new("Device", "Brightness +10%", IconId::BrightnessUp, "", |_| {
            Action::DeviceControl { kind: DeviceControlKind::BrightnessUp }
        }),
        ActionCatalogItem::new("Device", "Brightness -10%", IconId::BrightnessDown, "", |_| {
            Action::DeviceControl { kind: DeviceControlKind::BrightnessDown }
        }),
        ActionCatalogItem::new("Device", "Sleep Screen", IconId::Sleep, "", |_| {
            Action::DeviceControl { kind: DeviceControlKind::Sleep }
        }),
        ActionCatalogItem::new("Device", "Next Profile", IconId::Layers, "NEXT", |_| {
            Action::DeviceControl { kind: DeviceControlKind::NextProfile }
        })
        .with_hint("Cycle forward to the next deck profile"),
        ActionCatalogItem::new("Device", "Previous Profile", IconId::Layers, "PREV", |_| {
            Action::DeviceControl { kind: DeviceControlKind::PrevProfile }
        })
        .with_hint("Cycle back to the previous deck profile"),
        ActionCatalogItem::new("Device", "Next Page", IconId::Forward, "NEXT PG", |_| {
            Action::DeviceControl { kind: DeviceControlKind::NextPage }
        })
        .with_hint("Switch to the next page in this profile"),
        ActionCatalogItem::new("Device", "Previous Page", IconId::Back, "PREV PG", |_| {
            Action::DeviceControl { kind: DeviceControlKind::PrevPage }
        })
        .with_hint("Switch to the previous page in this profile"),
        ActionCatalogItem::new("Device", "Home Page", IconId::Desktop, "HOME", |_| {
            Action::DeviceControl { kind: DeviceControlKind::HomePage }
        })
        .with_hint("Return to Page 1 (Home) of this profile"),
        ActionCatalogItem::new("Device", "Sync Display", IconId::Refresh, "SYNC", |_| {
            Action::DeviceControl { kind: DeviceControlKind::SyncAll }
        })
        .with_hint("Re-send all 18 slots to the XD100 display"),
        // Automation
        ActionCatalogItem::new("Automation", "Switch Profile", IconId::Layers, "", |profiles| {
            Action::SwitchProfile { profile: profiles.first().cloned().unwrap_or_default() }
        }),
        ActionCatalogItem::new("Automation", "Multi Action", IconId::MultiAction, "", |_| {
            Action::MultiAction { steps: Vec::new() }
        }),
        ActionCatalogItem::new("Automation", "Action Cycle", IconId::Cycle, "", |_| {
            Action::ToggleAction { actions: Vec::new() }
        }),
    ]
}

fn style_colors(icon: IconId, theme: KeyTheme) -> ([u8; 3], [u8; 3]) {
    let brand = icon.brand_color();
    match theme {
        KeyTheme::MinimalDark => ([0, 0, 0], [244, 246, 250]),
        KeyTheme::VibrantBrand => {
            if brand == [236, 239, 244] {
                ([24, 28, 36], [255, 255, 255])
            } else {
                (brand, [255, 255, 255])
            }
        }
        KeyTheme::SoftTint => ([brand[0] / 6, brand[1] / 6, brand[2] / 6], brand),
        KeyTheme::NeonFrame => (
            [0, 0, 0],
            if brand == [236, 239, 244] {
                [114, 178, 255]
            } else {
                brand
            },
        ),
        KeyTheme::Memphis => ([24, 33, 58], [255, 245, 200]),
        KeyTheme::Vaporwave => ([42, 16, 78], [88, 244, 255]),
        KeyTheme::WindowsStyle => ([22, 28, 38], [240, 246, 255]),
        KeyTheme::WindowsUltra => (
            [12, 20, 36],
            if brand == [236, 239, 244] {
                [88, 178, 255]
            } else {
                brand
            },
        ),
    }
}

fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/ryunix-deck-256.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let start_minimized = std::env::args().any(|a| a == "--minimized");
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Ryunix Deck — XD100 Controller")
        .with_inner_size([1240.0, 720.0])
        .with_min_inner_size([960.0, 580.0])
        .with_visible(!start_minimized)
        .with_active(!start_minimized);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Ryunix Deck",
        options,
        Box::new(move |cc| {
            ui_theme::apply_theme(&cc.egui_ctx);
            Ok(Box::new(RyunixApp::new(cc.egui_ctx.clone(), start_minimized)))
        }),
    )
}

struct RyunixApp {
    cfg: AppConfig,
    shared_cfg: Arc<Mutex<AppConfig>>,
    window_hidden: Arc<AtomicBool>,
    main_hwnd: isize,
    startup_hide_frames: u8,
    tray: TrayHandle,
    really_quit: bool,
    device: DeviceHandle,
    connected: bool,
    status_text: String,
    diagnostics: DeviceDiagnostics,
    last_event_text: String,
    page: Page,
    selected_key: usize,
    pressed_flash: [Option<Instant>; KEY_COUNT],
    textures: Vec<Option<TextureHandle>>,
    icon_textures: HashMap<IconId, TextureHandle>,
    theme_icon_textures: HashMap<(IconId, KeyTheme), TextureHandle>,
    dirty_preview: [bool; KEY_COUNT],
    key_rects: [Rect; KEY_COUNT],
    dragging: Option<DragPayload>,
    sysmon: SysMonitor,
    last_sysmon_hw_sync: Instant,
    last_metric_text: HashMap<usize, String>,
    action_search: String,
    icon_gallery_search: String,
    delete_page_confirm: Option<(usize, Instant)>,
    new_profile_name: String,
    rename_profile_buf: String,
    renaming_profile: Option<usize>,
    config_dirty: bool,
    toggle_cursor: [usize; KEY_COUNT],
    press_tracker: PressInputTracker,
    pending_steps: VecDeque<(Instant, Action)>,
    last_activity: Instant,
    is_sleeping: bool,
    wallpaper_busy: bool,
    wallpaper_progress: Option<(usize, usize)>,
    wallpaper_image_path: Option<PathBuf>,
    wallpaper_preview_tex: Option<TextureHandle>,
    wallpaper_show_grid: bool,
    app_picker_key: Option<usize>,
    app_picker_search: String,
    app_picker_focus_search: bool,
    installed_apps: Vec<app_icon::InstalledApp>,
    custom_sc_modal: bool,
    custom_sc_name: String,
    custom_sc_label: String,
    custom_sc_icon: IconId,
    custom_sc_kind: usize,
    custom_sc_value: String,
    custom_sc_filter: String,
    custom_sc_ctrl: bool,
    custom_sc_alt: bool,
    custom_sc_shift: bool,
    custom_sc_win: bool,
    toast: Option<(String, String, Instant)>,
}

impl RyunixApp {
    fn new(ctx: egui::Context, start_minimized: bool) -> Self {
        let mut cfg = AppConfig::load();
        icons::set_active_icon_pack(cfg.icon_pack);
        icons::set_show_icon_bg(cfg.show_icon_bg);
        #[cfg(target_os = "windows")]
        {
            cfg.start_with_windows = tray::is_autostart_enabled();
        }
        let shared_cfg = Arc::new(Mutex::new(cfg.clone()));
        let window_hidden = Arc::new(AtomicBool::new(start_minimized));
        let device = DeviceHandle::spawn(
            Arc::clone(&shared_cfg),
            Arc::clone(&window_hidden),
            ctx.clone(),
        );
        let main_hwnd = tray::current_thread_main_hwnd();
        if start_minimized {
            tray::prepare_hidden_startup(main_hwnd);
        }
        let tray = TrayHandle::spawn(
            ctx,
            main_hwnd,
            device.command_sender(),
            Arc::clone(&window_hidden),
        );
        let sysmon = SysMonitor::new();
        Self {
            cfg,
            shared_cfg,
            window_hidden,
            main_hwnd,
            startup_hide_frames: if start_minimized { 2 } else { 0 },
            tray,
            really_quit: false,
            device,
            connected: false,
            status_text: "Searching for XD100…".into(),
            diagnostics: DeviceDiagnostics::default(),
            last_event_text: "Ready · drag actions onto keys, swap keys, or drag outside to clear".into(),
            page: Page::Deck,
            selected_key: 0,
            pressed_flash: [None; KEY_COUNT],
            textures: vec![None; KEY_COUNT],
            icon_textures: HashMap::new(),
            theme_icon_textures: HashMap::new(),
            dirty_preview: [true; KEY_COUNT],
            key_rects: [Rect::NOTHING; KEY_COUNT],
            dragging: None,
            sysmon,
            last_sysmon_hw_sync: Instant::now() - Duration::from_secs(5),
            last_metric_text: HashMap::new(),
            action_search: String::new(),
            icon_gallery_search: String::new(),
            delete_page_confirm: None,
            new_profile_name: String::new(),
            rename_profile_buf: String::new(),
            renaming_profile: None,
            config_dirty: false,
            toggle_cursor: [0; KEY_COUNT],
            press_tracker: PressInputTracker::new(),
            pending_steps: VecDeque::new(),
            last_activity: Instant::now(),
            is_sleeping: false,
            wallpaper_busy: false,
            wallpaper_progress: None,
            wallpaper_image_path: None,
            wallpaper_preview_tex: None,
            wallpaper_show_grid: true,
            app_picker_key: None,
            app_picker_search: String::new(),
            app_picker_focus_search: false,
            installed_apps: Vec::new(),
            custom_sc_modal: false,
            custom_sc_name: String::new(),
            custom_sc_label: String::new(),
            custom_sc_icon: IconId::Bolt,
            custom_sc_kind: 0,
            custom_sc_value: String::new(),
            custom_sc_filter: String::new(),
            custom_sc_ctrl: false,
            custom_sc_alt: false,
            custom_sc_shift: false,
            custom_sc_win: false,
            toast: None,
        }
    }

    fn open_custom_shortcut_modal(&mut self) {
        if self.installed_apps.is_empty() {
            self.installed_apps = app_icon::list_installed_apps();
        }
        self.custom_sc_name.clear();
        self.custom_sc_label.clear();
        self.custom_sc_icon = IconId::Bolt;
        self.custom_sc_kind = 0;
        self.custom_sc_value.clear();
        self.custom_sc_filter.clear();
        self.custom_sc_ctrl = false;
        self.custom_sc_alt = false;
        self.custom_sc_shift = false;
        self.custom_sc_win = false;
        self.custom_sc_modal = true;
    }

    fn render_custom_shortcut_modal(&mut self, ctx: &egui::Context) {
        if !self.custom_sc_modal {
            return;
        }
        let mut close_modal = false;
        let mut save_shortcut = false;
        let mut browse_file = false;
        let mut refresh_list = false;

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            close_modal = true;
        }
        let screen = ctx.screen_rect().size();
        let modal_w = (screen.x - 64.0).clamp(380.0, 500.0);

        egui::Window::new("Add Custom Shortcut")
            .id(egui::Id::new("custom_shortcut_modal"))
            .collapsible(false)
            .resizable(false)
            .default_width(modal_w)
            .max_width(modal_w)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Saved directly to config.json — no rebuild needed.")
                        .size(11.0)
                        .color(TEXT_MUTED),
                );
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    ui.label(RichText::new("Name").size(12.0).color(TEXT_SECONDARY));
                    ui.add_sized(
                        [ui.available_width(), 24.0],
                        egui::TextEdit::singleline(&mut self.custom_sc_name)
                            .hint_text("e.g. Shutdown PC, Discord, My Script"),
                    );
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Label").size(12.0).color(TEXT_SECONDARY));
                    ui.add_sized(
                        [160.0, 24.0],
                        egui::TextEdit::singleline(&mut self.custom_sc_label)
                            .hint_text("Optional key text"),
                    );
                    ui.add_space(8.0);
                    ui.label(RichText::new("Icon").size(12.0).color(TEXT_SECONDARY));
                    egui::ComboBox::from_id_salt("custom_sc_icon_pick")
                        .selected_text(self.custom_sc_icon.label())
                        .width(120.0)
                        .show_ui(ui, |ui| {
                            for ic in IconId::ALL {
                                ui.selectable_value(&mut self.custom_sc_icon, ic, ic.label());
                            }
                        });
                });
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    ui.label(RichText::new("Type").size(12.0).color(TEXT_SECONDARY));
                    let kinds = [
                        (0, "App / Shortcut"),
                        (1, "Run Command"),
                        (2, "Hotkey"),
                        (3, "Open URL"),
                    ];
                    let current = kinds
                        .iter()
                        .find(|(id, _)| *id == self.custom_sc_kind)
                        .map(|(_, s)| *s)
                        .unwrap_or("App / Shortcut");
                    egui::ComboBox::from_id_salt("custom_sc_kind_pick")
                        .selected_text(current)
                        .width(150.0)
                        .show_ui(ui, |ui| {
                            for (id, label) in kinds {
                                if ui.selectable_value(&mut self.custom_sc_kind, id, label).changed() {
                                    self.custom_sc_value.clear();
                                    if id == 3 {
                                        self.custom_sc_value = "https://".into();
                                    }
                                }
                            }
                        });
                });
                ui.add_space(6.0);

                match self.custom_sc_kind {
                    0 => {
                        ui.horizontal(|ui| {
                            ui.add_sized(
                                [(ui.available_width() - 80.0).max(160.0), 24.0],
                                egui::TextEdit::singleline(&mut self.custom_sc_value)
                                    .hint_text("Path to .lnk, .url, .exe, .bat, or .cmd"),
                            );
                            if ui.button("Browse…").clicked() {
                                browse_file = true;
                            }
                        });
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Pick from existing PC shortcuts:")
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .small_button("Refresh")
                                    .on_hover_text("Re-scan Desktop & Start Menu shortcuts")
                                    .clicked()
                                {
                                    refresh_list = true;
                                }
                            });
                        });
                        ui_theme::search_box(
                            ui,
                            &mut self.custom_sc_filter,
                            "Filter Desktop & Start Menu shortcuts",
                        );
                        ui.add_space(4.0);
                        let q = self.custom_sc_filter.trim().to_ascii_lowercase();
                        let matches: Vec<&app_icon::InstalledApp> = self
                            .installed_apps
                            .iter()
                            .filter(|a| {
                                q.is_empty()
                                    || a.name.to_ascii_lowercase().contains(&q)
                                    || a.path.to_ascii_lowercase().contains(&q)
                            })
                            .take(60)
                            .collect();
                        egui::ScrollArea::vertical()
                            .id_salt("custom_sc_apps_scroll")
                            .max_height(145.0)
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                for app in matches {
                                    let (row_r, resp) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 24.0),
                                        Sense::click(),
                                    );
                                    if resp.hovered() {
                                        ui.painter().rect_filled(row_r, 4.0, BG_CONTROL);
                                    }
                                    ui.painter().text(
                                        Pos2::new(row_r.min.x + 6.0, row_r.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        &app.name,
                                        FontId::proportional(11.5),
                                        if resp.hovered() { TEXT_PRIMARY } else { TEXT_SECONDARY },
                                    );
                                    ui.painter().text(
                                        Pos2::new(row_r.max.x - 6.0, row_r.center().y),
                                        egui::Align2::RIGHT_CENTER,
                                        app.source,
                                        FontId::proportional(10.0),
                                        TEXT_MUTED,
                                    );
                                    if resp.clicked() {
                                        self.custom_sc_value = app.path.clone();
                                        if self.custom_sc_name.trim().is_empty() {
                                            self.custom_sc_name = app.name.clone();
                                        }
                                        if self.custom_sc_label.trim().is_empty() {
                                            self.custom_sc_label =
                                                app.name.to_uppercase().chars().take(10).collect();
                                        }
                                    }
                                    resp.on_hover_text(&app.path);
                                }
                            });
                    }
                    1 => {
                        ui.add_sized(
                            [ui.available_width(), 24.0],
                            egui::TextEdit::singleline(&mut self.custom_sc_value)
                                .hint_text("e.g. shutdown /s /t 0"),
                        );
                        ui.label(
                            RichText::new("Runs silently via cmd /C (e.g. shutdown, scripts, CLI tools).")
                                .size(11.0)
                                .color(TEXT_MUTED),
                        );
                    }
                    2 => {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut self.custom_sc_ctrl, "Ctrl");
                            ui.checkbox(&mut self.custom_sc_alt, "Alt");
                            ui.checkbox(&mut self.custom_sc_shift, "Shift");
                            ui.checkbox(&mut self.custom_sc_win, "Win");
                        });
                        ui.add_sized(
                            [ui.available_width(), 24.0],
                            egui::TextEdit::singleline(&mut self.custom_sc_value)
                                .hint_text("Key name (e.g. C, F4, Space, Enter, S)"),
                        );
                    }
                    _ => {
                        ui.add_sized(
                            [ui.available_width(), 24.0],
                            egui::TextEdit::singleline(&mut self.custom_sc_value)
                                .hint_text("https://example.com"),
                        );
                    }
                }

                ui.add_space(10.0);
                let can_save =
                    !self.custom_sc_name.trim().is_empty() && !self.custom_sc_value.trim().is_empty();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_enabled(can_save, egui::Button::new("Save Shortcut"))
                        .clicked()
                    {
                        save_shortcut = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close_modal = true;
                    }
                });
            });

        if refresh_list {
            self.installed_apps = app_icon::list_installed_apps();
        }
        if browse_file {
            if let Some(file) = rfd::FileDialog::new()
                .set_title("Select App or Shortcut")
                .add_filter(
                    "Apps & Shortcuts",
                    &["exe", "lnk", "url", "bat", "cmd", "msc", "appref-ms"],
                )
                .add_filter("All Files", &["*"])
                .pick_file()
            {
                let p = file.to_string_lossy().to_string();
                let lbl = app_icon::short_app_label(&p);
                self.custom_sc_value = p;
                if self.custom_sc_name.trim().is_empty() {
                    self.custom_sc_name = lbl.clone();
                }
                if self.custom_sc_label.trim().is_empty() {
                    self.custom_sc_label = lbl.to_uppercase();
                }
            }
        }
        if save_shortcut {
            let name = self.custom_sc_name.trim().to_string();
            let label = self.custom_sc_label.trim().to_string();
            let val = self.custom_sc_value.trim().to_string();
            let action = match self.custom_sc_kind {
                0 => Action::OpenApp {
                    path: val,
                    args: String::new(),
                },
                1 => Action::RunCommand { command: val },
                2 => Action::Hotkey {
                    ctrl: self.custom_sc_ctrl,
                    alt: self.custom_sc_alt,
                    shift: self.custom_sc_shift,
                    win: self.custom_sc_win,
                    key: val,
                },
                _ => Action::OpenUrl { url: val },
            };
            self.cfg.custom_shortcuts.push(CustomShortcut {
                name: name.clone(),
                label,
                icon: self.custom_sc_icon,
                action,
            });
            self.config_dirty = true;
            self.last_event_text = format!("Added custom shortcut '{name}'");
            self.toast = Some((
                "Shortcut saved".into(),
                format!("'{name}' added to Actions → Custom"),
                Instant::now(),
            ));
            close_modal = true;
        }
        if close_modal {
            self.custom_sc_modal = false;
        }
    }

    fn open_app_picker(&mut self, idx: usize) {
        if self.installed_apps.is_empty() {
            self.installed_apps = app_icon::list_installed_apps();
        }
        self.app_picker_search.clear();
        self.app_picker_focus_search = true;
        self.app_picker_key = Some(idx);
    }

    fn assign_app_to_key(&mut self, idx: usize, app_name: &str, app_path: &str) {
        let fallback_icon = match app_path {
            p if p.starts_with("ms-settings:sound") => IconId::VolumeUp,
            p if p.starts_with("ms-settings:display") => IconId::Desktop,
            p if p.starts_with("ms-settings:") => IconId::Settings,
            p if p.eq_ignore_ascii_case("ms-screenclip:") => IconId::Screenshot,
            _ => IconId::Folder,
        };
        let (bg, fg) = style_colors(fallback_icon, self.cfg.icon_theme);
        let style = if self.cfg.icon_theme == KeyTheme::NeonFrame {
            KeyStyle::Framed
        } else {
            KeyStyle::Standard
        };
        let extracted_icon = app_icon::extract_app_icon_png(app_path).ok();
        let display_label = if app_name.trim().is_empty() {
            app_icon::short_app_label(app_path)
        } else {
            app_name.trim().to_string()
        };
        let theme = self.cfg.icon_theme;
        let k = &mut self.cfg.active_mut().active_keys_mut()[idx];
        k.action = Action::OpenApp {
            path: app_path.to_string(),
            args: String::new(),
        };
        k.style = style;
        k.theme = theme;
        k.bg_color = bg;
        k.fg_color = fg;
        k.show_border = false;
        if let Some(png) = extracted_icon {
            k.style = KeyStyle::Standard;
            k.theme = KeyTheme::MinimalDark;
            k.bg_color = [0, 0, 0];
            k.fg_color = [244, 246, 250];
            k.show_border = false;
            k.icon_path = Some(png.to_string_lossy().to_string());
            k.icon_id = None;
            k.icon_fit = IconFit::Contain;
            k.label = String::new();
        } else {
            k.icon_path = None;
            k.icon_id = Some(fallback_icon);
            k.label = display_label.to_uppercase();
        }
        self.selected_key = idx;
        self.config_dirty = true;
        self.sync_single_key(idx);
        self.last_event_text = format!("Assigned '{display_label}' to Key {}", idx + 1);
    }

    fn render_app_picker_modal(&mut self, ctx: &egui::Context) {
        let Some(target_idx) = self.app_picker_key else {
            return;
        };
        let mut chosen: Option<(String, String)> = None;
        let mut browse_file = false;
        let mut close_modal = false;
        let mut refresh_list = false;

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            close_modal = true;
        }
        let screen = ctx.screen_rect().size();
        let modal_w = (screen.x - 64.0).clamp(360.0, 480.0);
        let modal_h = (screen.y - 64.0).clamp(340.0, 520.0);

        egui::Window::new(format!("Choose Installed App (Key {})", target_idx + 1))
            .id(egui::Id::new("app_picker_modal"))
            .collapsible(false)
            .resizable(false)
            .fixed_size(Vec2::new(modal_w, modal_h))
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(ui.available_width());
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), 30.0),
                    Layout::right_to_left(Align::Center),
                    |ui| {
                        if ui
                            .button("Browse…")
                            .on_hover_text("Pick a portable .exe, .lnk, .bat, or .cmd file directly")
                            .clicked()
                        {
                            browse_file = true;
                        }
                        if ui
                            .button("Refresh")
                            .on_hover_text("Re-scan Start Menu for newly installed apps")
                            .clicked()
                        {
                            refresh_list = true;
                        }
                        let search_w = ui.available_width().max(140.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(search_w, 28.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                let resp = ui_theme::search_box(
                                    ui,
                                    &mut self.app_picker_search,
                                    "Search installed apps",
                                );
                                if self.app_picker_focus_search {
                                    resp.request_focus();
                                    self.app_picker_focus_search = false;
                                }
                            },
                        );
                    },
                );
                ui.add_space(6.0);
                let q = self.app_picker_search.trim().to_ascii_lowercase();
                let filtered: Vec<&app_icon::InstalledApp> = self
                    .installed_apps
                    .iter()
                    .filter(|a| {
                        q.is_empty()
                            || a.name.to_ascii_lowercase().contains(&q)
                            || a.path.to_ascii_lowercase().contains(&q)
                    })
                    .collect();
                ui.label(
                    RichText::new(format!(
                        "{} app(s) shown · in-memory list (nothing cached to disk)",
                        filtered.len()
                    ))
                    .size(11.0)
                    .color(TEXT_MUTED),
                );
                ui.add_space(6.0);

                let list_h = (modal_h - 145.0).max(160.0);
                egui::ScrollArea::vertical()
                    .max_height(list_h)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        if filtered.is_empty() {
                            ui.label(
                                RichText::new("No matching apps — try clearing the search or click Browse…")
                                    .size(12.0)
                                    .color(TEXT_MUTED),
                            );
                        }
                        for app in filtered {
                            let (row_r, resp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 28.0),
                                Sense::click(),
                            );
                            if resp.hovered() {
                                ui.painter().rect_filled(row_r, 5.0, BG_CONTROL);
                            }
                            let name_clip = Rect::from_min_max(
                                row_r.min,
                                Pos2::new((row_r.max.x - 76.0).max(row_r.min.x + 40.0), row_r.max.y),
                            );
                            ui.painter().with_clip_rect(name_clip).text(
                                Pos2::new(row_r.min.x + 8.0, row_r.center().y),
                                egui::Align2::LEFT_CENTER,
                                &app.name,
                                FontId::proportional(12.5),
                                if resp.hovered() {
                                    TEXT_PRIMARY
                                } else {
                                    TEXT_SECONDARY
                                },
                            );
                            ui.painter().text(
                                Pos2::new(row_r.max.x - 8.0, row_r.center().y),
                                egui::Align2::RIGHT_CENTER,
                                app.source,
                                FontId::proportional(10.5),
                                TEXT_MUTED,
                            );
                            if resp.clicked() {
                                chosen = Some((app.name.clone(), app.path.clone()));
                            }
                            resp.on_hover_text(&app.path);
                        }
                    });

                ui.add_space(8.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Cancel").clicked() {
                        close_modal = true;
                    }
                });
            });

        if refresh_list {
            self.installed_apps = app_icon::list_installed_apps();
        }
        if browse_file {
            if let Some(file) = rfd::FileDialog::new()
                .set_title("Select App or Shortcut")
                .add_filter(
                    "Apps & Shortcuts",
                    &["exe", "lnk", "bat", "cmd", "url", "msc", "appref-ms"],
                )
                .add_filter("All Files", &["*"])
                .pick_file()
            {
                let p = file.to_string_lossy().to_string();
                let lbl = app_icon::short_app_label(&p);
                self.assign_app_to_key(target_idx, &lbl, &p);
                self.app_picker_key = None;
            }
        } else if let Some((name, path)) = chosen {
            self.assign_app_to_key(target_idx, &name, &path);
            self.app_picker_key = None;
        } else if close_modal {
            self.app_picker_key = None;
        }
    }

    fn ensure_theme_icon_texture(
        &mut self,
        ctx: &egui::Context,
        icon: IconId,
        theme: KeyTheme,
    ) -> egui::TextureId {
        if let Some(tex) = self.theme_icon_textures.get(&(icon, theme)) {
            return tex.id();
        }
        let (bg, fg) = style_colors(icon, theme);
        let style = if theme == KeyTheme::NeonFrame {
            KeyStyle::Framed
        } else {
            KeyStyle::Standard
        };
        let cfg = KeyConfig {
            icon_id: Some(icon),
            bg_color: bg,
            fg_color: fg,
            style,
            theme,
            label: if style == KeyStyle::Framed {
                icon.label().to_uppercase()
            } else {
                String::new()
            },
            ..KeyConfig::default()
        };
        let tile = render::render_key_tile_live(&cfg, 96, Some(self.sysmon.snapshot())).to_rgba8();
        let color_image = ColorImage::from_rgba_unmultiplied(
            [tile.width() as usize, tile.height() as usize],
            tile.as_raw(),
        );
        let tex = ctx.load_texture(
            format!("theme_icon_{icon:?}_{theme:?}"),
            color_image,
            TextureOptions::LINEAR,
        );
        let id = tex.id();
        self.theme_icon_textures.insert((icon, theme), tex);
        id
    }

    fn poll_sysmon(&mut self) {
        if !self.sysmon.maybe_poll(Duration::from_millis(1000)) {
            return;
        }
        let snap = self.sysmon.snapshot();
        let mut changed_slots = Vec::new();
        for i in 0..KEY_COUNT {
            if let Action::SystemMonitor { metric } = self.cfg.active().active_keys()[i].action {
                let (_, val, _) = snap.format_metric(metric);
                let prev = self.last_metric_text.get(&i).map(String::as_str);
                if prev != Some(val.as_str()) {
                    self.last_metric_text.insert(i, val);
                    self.dirty_preview[i] = true;
                    changed_slots.push(i);
                }
            }
        }
        if !changed_slots.is_empty()
            && self.connected
            && !self.is_sleeping
            && !self.wallpaper_busy
            && self.last_sysmon_hw_sync.elapsed() >= Duration::from_millis(1500)
        {
            self.last_sysmon_hw_sync = Instant::now();
            let rot = self.cfg.rotation_deg;
            let mut batch = Vec::with_capacity(changed_slots.len());
            for i in changed_slots {
                let size = self.slot_size_px(i);
                let tile = render::render_key_tile_live(&self.cfg.active().active_keys()[i], size, Some(snap));
                if let Ok(jpg) = protocol::encode_key_jpeg(&tile, size, rot) {
                    batch.push((i, jpg));
                }
            }
            if !batch.is_empty() {
                self.device.send(DeviceCommand::SetKeyImages(batch));
            }
        }
    }

    fn apply_catalog_item_to_key(&mut self, item: &ActionCatalogItem, idx: usize) {
        if protocol::is_lcd_only(idx) && !matches!((item.action_fn)(&[]), Action::SystemMonitor { .. }) {
            self.last_event_text = "Column 6 is display-only — pick a key in columns 1–5".into();
            return;
        }
        let profile_names: Vec<String> = self.cfg.profiles.iter().map(|p| p.name.clone()).collect();
        let action = (item.action_fn)(&profile_names);
        let picked_app_label: Option<String> = None;
        if let Action::OpenApp { ref path, .. } = action {
            if path.trim().is_empty() {
                self.open_app_picker(idx);
                return;
            }
        }
        let (bg, fg) = if let Some(accent) = item.default_accent {
            ([0, 0, 0], accent)
        } else {
            style_colors(item.icon, self.cfg.icon_theme)
        };
        let style = if matches!(action, Action::SystemMonitor { .. }) {
            item.default_style
        } else if self.cfg.icon_theme == KeyTheme::NeonFrame {
            KeyStyle::Framed
        } else {
            item.default_style
        };
        let mut extracted_icon: Option<PathBuf> = None;
        if let Action::OpenApp { ref path, .. } = action {
            if !path.trim().is_empty() {
                extracted_icon = app_icon::extract_app_icon_png(path).ok();
            }
        }
        let display_name = picked_app_label
            .clone()
            .unwrap_or_else(|| item.name.to_uppercase());
        let theme = self.cfg.icon_theme;
        let k = &mut self.cfg.active_mut().active_keys_mut()[idx];
        k.action = action;
        k.style = style;
        k.theme = if matches!(item.default_style, KeyStyle::LiquidGauge | KeyStyle::RingGauge) {
            KeyTheme::MinimalDark
        } else {
            theme
        };
        k.bg_color = bg;
        k.fg_color = fg;
        k.show_border = false;
        if let Some(png) = extracted_icon {
            k.style = KeyStyle::Standard;
            k.theme = KeyTheme::MinimalDark;
            k.bg_color = [0, 0, 0];
            k.fg_color = [244, 246, 250];
            k.show_border = false;
            k.icon_path = Some(png.to_string_lossy().to_string());
            k.icon_id = None;
            k.icon_fit = IconFit::Contain;
            k.label = String::new();
        } else if matches!(style, KeyStyle::LiquidGauge | KeyStyle::RingGauge) {
            k.icon_id = None;
            k.icon_path = None;
            k.label = item.default_label.into();
        } else {
            k.icon_id = Some(item.icon);
            k.icon_path = None;
            k.label = if let Some(lbl) = picked_app_label.clone() {
                lbl
            } else if style == KeyStyle::Framed && item.default_label.is_empty() {
                display_name.clone()
            } else {
                item.default_label.into()
            };
        }
        self.selected_key = idx;
        self.config_dirty = true;
        self.sync_single_key(idx);
        self.last_event_text = if let Some(lbl) = picked_app_label {
            format!("Assigned '{lbl}' to Key {}", idx + 1)
        } else {
            format!("Assigned '{}' to Key {}", item.name, idx + 1)
        };
    }

    fn apply_custom_shortcut_to_key(&mut self, custom_idx: usize, idx: usize) {
        if protocol::is_lcd_only(idx) {
            self.last_event_text = "Column 6 is display-only — pick a key in columns 1–5".into();
            return;
        }
        let Some(sc) = self.cfg.custom_shortcuts.get(custom_idx).cloned() else {
            return;
        };
        let (bg, fg) = style_colors(sc.icon, self.cfg.icon_theme);
        let style = if self.cfg.icon_theme == KeyTheme::NeonFrame {
            KeyStyle::Framed
        } else {
            KeyStyle::Standard
        };
        let mut extracted_icon: Option<PathBuf> = None;
        if let Action::OpenApp { ref path, .. } = sc.action {
            if !path.trim().is_empty() {
                extracted_icon = app_icon::extract_app_icon_png(path).ok();
            }
        }
        let theme = self.cfg.icon_theme;
        let k = &mut self.cfg.active_mut().active_keys_mut()[idx];
        k.action = sc.action;
        k.style = style;
        k.theme = theme;
        k.bg_color = bg;
        k.fg_color = fg;
        k.show_border = false;
        if let Some(png) = extracted_icon {
            k.style = KeyStyle::Standard;
            k.theme = KeyTheme::MinimalDark;
            k.bg_color = [0, 0, 0];
            k.fg_color = [244, 246, 250];
            k.icon_path = Some(png.to_string_lossy().to_string());
            k.icon_id = None;
            k.icon_fit = IconFit::Contain;
            k.label = sc.label.clone();
        } else {
            k.icon_path = None;
            k.icon_id = Some(sc.icon);
            k.label = if sc.label.is_empty() && style == KeyStyle::Framed {
                sc.name.to_uppercase()
            } else {
                sc.label.clone()
            };
        }
        self.selected_key = idx;
        self.config_dirty = true;
        self.sync_single_key(idx);
        self.last_event_text = format!("Assigned '{}' to Key {}", sc.name, idx + 1);
    }

    fn apply_theme_to_deck(&mut self, theme: KeyTheme) {
        let mut updated = 0usize;
        let mut skipped_custom = 0usize;
        for profile in &mut self.cfg.profiles {
            for key in profile.all_pages_mut().flat_map(|page| page.iter_mut()) {
                if matches!(key.style, KeyStyle::LiquidGauge | KeyStyle::RingGauge)
                    || matches!(key.action, Action::SystemMonitor { .. })
                {
                    continue;
                }
                let has_custom = key.icon_path.as_deref().is_some_and(|p| !p.trim().is_empty());
                if has_custom && theme != KeyTheme::NeonFrame {
                    skipped_custom += 1;
                    continue;
                }
                let icon = key
                    .icon_id
                    .or_else(|| config::default_streamdeck_icon_for_action(&key.action));
                let Some(ic) = icon else { continue };
                let (bg, fg) = style_colors(ic, theme);
                key.theme = theme;
                key.bg_color = bg;
                key.fg_color = fg;
                if theme == KeyTheme::NeonFrame {
                    key.style = KeyStyle::Framed;
                } else if key.style == KeyStyle::Framed {
                    key.style = KeyStyle::Standard;
                }
                if !has_custom {
                    key.icon_id = Some(ic);
                }
                updated += 1;
            }
        }
        self.cfg.icon_theme = theme;
        self.save_config();
        self.dirty_preview = [true; KEY_COUNT];
        if self.connected {
            self.sync_all_keys();
        }
        self.last_event_text = if skipped_custom > 0 {
            format!(
                "Applied '{}' theme across profiles ({updated} updated, {skipped_custom} app/custom icon(s) preserved)",
                theme.label()
            )
        } else {
            format!(
                "Applied '{}' theme across profiles ({updated} buttons updated)",
                theme.label()
            )
        };
    }

    fn swap_keys(&mut self, a: usize, b: usize) {
        if a == b || a >= KEY_COUNT || b >= KEY_COUNT {
            return;
        }
        self.cfg.active_mut().active_keys_mut().swap(a, b);
        self.selected_key = b;
        self.config_dirty = true;
        self.last_metric_text.clear();
        self.sync_single_key(a);
        self.sync_single_key(b);
        self.last_event_text = format!("Swapped slot {} ↔ slot {}", a + 1, b + 1);
    }

    fn clear_key_slot(&mut self, idx: usize) {
        if idx >= KEY_COUNT {
            return;
        }
        self.cfg.active_mut().active_keys_mut()[idx] = KeyConfig::default();
        self.last_metric_text.remove(&idx);
        self.save_config();
        self.dirty_preview[idx] = true;
        if self.connected {
            // Send CLE then overwrite every pixel with pure black (#000000) JPEG
            // so XD100 keys never retain stale edge pixels from the previous image.
            self.device.send(DeviceCommand::ClearKey(idx));
            self.sync_single_key(idx);
        }
        self.last_event_text = format!("Cleared slot {}", idx + 1);
    }

    fn clear_device_display_black(&mut self) {
        self.device.send(DeviceCommand::ClearAll);
        let rot = self.cfg.rotation_deg;
        let blank = KeyConfig::default();
        let mut batch = Vec::with_capacity(KEY_COUNT);
        for i in 0..KEY_COUNT {
            let size = self.slot_size_px(i);
            let tile = render::render_key_tile_live(&blank, size, None);
            if let Ok(jpg) = protocol::encode_key_jpeg(&tile, size, rot) {
                batch.push((i, jpg));
            }
        }
        if !batch.is_empty() {
            self.device.send(DeviceCommand::SetKeyImages(batch));
        }
    }

    fn handle_dropped_os_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if dropped.is_empty() {
            return;
        }
        let pointer = ctx.input(|i| i.pointer.hover_pos().or(i.pointer.latest_pos()));
        let target = pointer
            .and_then(|pos| self.key_rects.iter().position(|r| r.contains(pos)))
            .unwrap_or(self.selected_key);
        let Some(file) = dropped.first() else { return };
        let Some(path) = &file.path else { return };
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let path_str = path.to_string_lossy().to_string();

        if matches!(
            ext.as_str(),
            "exe" | "lnk" | "bat" | "cmd" | "url" | "msc" | "appref-ms"
        ) {
            if protocol::is_lcd_only(target) {
                self.last_event_text = "Column 6 is display-only — drop apps on columns 1–5".into();
                return;
            }
            let theme = self.cfg.icon_theme;
            let (bg, fg) = style_colors(IconId::Folder, theme);
            let icon_res = app_icon::extract_app_icon_png(&path_str);
            let k = &mut self.cfg.active_mut().active_keys_mut()[target];
            k.action = Action::OpenApp {
                path: path_str.clone(),
                args: String::new(),
            };
            k.theme = theme;
            k.style = if theme == KeyTheme::NeonFrame {
                KeyStyle::Framed
            } else {
                KeyStyle::Standard
            };
            k.bg_color = bg;
            k.fg_color = fg;
            k.show_border = false;
            if let Ok(png) = icon_res {
                k.style = KeyStyle::Standard;
                k.theme = KeyTheme::MinimalDark;
                k.bg_color = [0, 0, 0];
                k.fg_color = [244, 246, 250];
                k.show_border = false;
                k.icon_path = Some(png.to_string_lossy().to_string());
                k.icon_id = None;
                k.icon_fit = IconFit::Contain;
                k.label.clear();
                self.last_event_text = format!(
                    "Created shortcut + extracted icon for {} on Key {}",
                    app_icon::short_app_label(&path_str),
                    target + 1
                );
            } else {
                k.icon_id = Some(IconId::Folder);
                k.icon_path = None;
                k.label = app_icon::short_app_label(&path_str);
                self.last_event_text = format!(
                    "Created shortcut for {} on Key {} (no icon extracted)",
                    app_icon::short_app_label(&path_str),
                    target + 1
                );
            }
            self.selected_key = target;
            self.config_dirty = true;
            self.sync_single_key(target);
        } else if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif") {
            let k = &mut self.cfg.active_mut().active_keys_mut()[target];
            k.icon_path = Some(path_str);
            k.icon_id = None;
            k.icon_fit = IconFit::Cover;
            self.selected_key = target;
            self.config_dirty = true;
            self.sync_single_key(target);
            self.last_event_text = format!("Applied image to Key {}", target + 1);
        }
    }

    fn slot_size_px(&self, idx: usize) -> u32 {
        if protocol::is_lcd_only(idx) {
            self.cfg.second_screen_size_px
        } else {
            self.cfg.key_size_px
        }
    }

    fn ensure_icon_texture(&mut self, ctx: &egui::Context, icon: IconId) -> egui::TextureId {
        if let Some(tex) = self.icon_textures.get(&icon) {
            return tex.id();
        }
        let sz = 64u32;
        let mut rgba = image::RgbaImage::from_pixel(sz, sz, image::Rgba([0, 0, 0, 0]));
        let mut alpha_canvas = image::RgbaImage::from_pixel(sz, sz, image::Rgba([0, 0, 0, 255]));
        icons::draw_icon_to_rgba(&mut alpha_canvas, icon, [255, 255, 255], 32.0, 32.0, 25.0);
        for (dst, src) in rgba.pixels_mut().zip(alpha_canvas.pixels()) {
            let a = src.0[0];
            *dst = image::Rgba([255, 255, 255, a]);
        }
        let color_image =
            ColorImage::from_rgba_unmultiplied([sz as usize, sz as usize], rgba.as_raw());
        let tex = ctx.load_texture(format!("sdf_icon_{icon:?}"), color_image, TextureOptions::LINEAR);
        let id = tex.id();
        self.icon_textures.insert(icon, tex);
        id
    }

    fn save_config(&mut self) {
        if let Ok(mut shared) = self.shared_cfg.lock() {
            *shared = self.cfg.clone();
        }
        if let Err(e) = self.cfg.save() {
            self.last_event_text = format!("Save error: {e}");
        } else {
            self.config_dirty = false;
        }
    }

    fn pull_bg_config_changes(&mut self) {
        if let Ok(shared) = self.shared_cfg.lock() {
            let page_changed = shared.profiles.get(shared.active_profile).map(|p| p.active_page_index())
                != self.cfg.profiles.get(self.cfg.active_profile).map(|p| p.active_page_index());
            if shared.active_profile != self.cfg.active_profile
                || page_changed
                || shared.brightness != self.cfg.brightness
            {
                self.cfg.active_profile = shared.active_profile;
                if let (Some(src), Some(dst)) = (
                    shared.profiles.get(shared.active_profile),
                    self.cfg.profiles.get_mut(self.cfg.active_profile),
                ) {
                    dst.active_page = src.active_page_index();
                }
                self.cfg.brightness = shared.brightness;
                self.last_metric_text.clear();
                self.dirty_preview = [true; KEY_COUNT];
            }
        }
    }

    fn poll_tray(&mut self, ctx: &egui::Context) {
        while let Some(evt) = self.tray.try_recv() {
            match evt {
                TrayEvent::Show => {
                    self.pull_bg_config_changes();
                    self.window_hidden.store(false, Ordering::Relaxed);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    ctx.request_repaint();
                }
                TrayEvent::SyncAll => {
                    if self.connected {
                        if self.window_hidden.load(Ordering::Relaxed) {
                            self.device.send(DeviceCommand::SyncFromShared);
                        } else {
                            self.sync_all_keys();
                        }
                    }
                }
                TrayEvent::Quit => {
                    self.really_quit = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    fn send_all_key_images(&mut self) {
        let rot = self.cfg.rotation_deg;
        let mut batch = Vec::with_capacity(KEY_COUNT);
        let snap = self.sysmon.snapshot();
        for i in 0..KEY_COUNT {
            let size = self.slot_size_px(i);
            let tile = render::render_key_tile_live(&self.cfg.active().active_keys()[i], size, Some(snap));
            match protocol::encode_key_jpeg(&tile, size, rot) {
                Ok(jpg) => batch.push((i, jpg)),
                Err(e) => {
                    self.last_event_text = format!("Key {} encode error: {e}", i + 1);
                }
            }
            self.dirty_preview[i] = true;
        }
        self.device.send(DeviceCommand::SetKeyImages(batch));
    }

    fn sync_all_keys(&mut self) {
        self.device
            .send(DeviceCommand::SetBrightness(self.cfg.brightness));
        self.send_all_key_images();
    }

    fn sync_single_key(&mut self, idx: usize) {
        self.dirty_preview[idx] = true;
        if !self.connected {
            return;
        }
        let size = self.slot_size_px(idx);
        let rot = self.cfg.rotation_deg;
        let tile = render::render_key_tile_live(
            &self.cfg.active().active_keys()[idx],
            size,
            Some(self.sysmon.snapshot()),
        );
        match protocol::encode_key_jpeg(&tile, size, rot) {
            Ok(jpg) => self
                .device
                .send(DeviceCommand::SetKeyImages(vec![(idx, jpg)])),
            Err(e) => {
                self.last_event_text = format!("Key {} encode error: {e}", idx + 1);
            }
        }
    }

    fn send_solid_wallpaper(&mut self, color: [u8; 3]) {
        if !self.connected {
            self.last_event_text = "Connect XD100 before writing wallpaper".into();
            return;
        }
        let bgr = protocol::encode_solid_logo_bgr888(color);
        self.wallpaper_busy = true;
        self.wallpaper_progress = Some((0, 1));
        self.last_event_text = "Uploading solid wallpaper (854×480 BGR888)…".into();
        self.device.send(DeviceCommand::SetWallpaper(bgr));
    }

    fn send_image_wallpaper(&mut self, path: &std::path::Path) {
        if !self.connected {
            self.last_event_text = "Connect XD100 before writing wallpaper".into();
            return;
        }
        match image::open(path) {
            Ok(img) => match protocol::encode_logo_bgr888(&img, 270) {
                Ok(bgr) => {
                    self.wallpaper_busy = true;
                    self.wallpaper_progress = Some((0, 1));
                    self.last_event_text = "Uploading wallpaper image (854×480 BGR888)…".into();
                    self.device.send(DeviceCommand::SetWallpaper(bgr));
                }
                Err(e) => {
                    self.last_event_text = format!("Wallpaper encode error: {e}");
                }
            },
            Err(e) => {
                self.last_event_text = format!("Failed to open wallpaper image: {e}");
            }
        }
    }

    fn load_wallpaper_preview(&mut self, ctx: &egui::Context, path: &std::path::Path) {
        if let Ok(img) = image::open(path) {
            let fitted = img
                .resize_to_fill(427, 240, image::imageops::FilterType::Triangle)
                .to_rgba8();
            let color_image = ColorImage::from_rgba_unmultiplied(
                [fitted.width() as usize, fitted.height() as usize],
                fitted.as_raw(),
            );
            self.wallpaper_preview_tex = Some(ctx.load_texture(
                "wallpaper_preview",
                color_image,
                TextureOptions::LINEAR,
            ));
            self.wallpaper_image_path = Some(path.to_path_buf());
        } else {
            self.last_event_text = "Could not load image preview".into();
        }
    }

    fn switch_profile_by_index(&mut self, pos: usize) {
        if pos < self.cfg.profiles.len() {
            self.cfg.active_profile = pos;
            self.delete_page_confirm = None;
            self.toggle_cursor = [0; KEY_COUNT];
            self.press_tracker.reset_all();
            self.last_metric_text.clear();
            self.dirty_preview = [true; KEY_COUNT];
            self.save_config();
            if self.connected {
                self.send_all_key_images();
            }
            self.last_event_text = format!("Switched to profile '{}'", self.cfg.active().name);
        }
    }

    fn show_toast(&mut self, title: impl Into<String>, body: impl Into<String>) {
        self.toast = Some((title.into(), body.into(), Instant::now()));
    }

    fn render_toast(&mut self, ctx: &egui::Context) {
        const TOAST_DURATION: f32 = 5.0;
        const ENTER_ANIM: f32 = 0.24;
        const EXIT_ANIM: f32 = 0.25;

        let Some((title, body, created_at)) = self.toast.clone() else {
            return;
        };
        let elapsed = created_at.elapsed().as_secs_f32();
        if elapsed >= TOAST_DURATION {
            self.toast = None;
            return;
        }
        let remaining = (TOAST_DURATION - elapsed).max(0.0);
        let progress = (remaining / TOAST_DURATION).clamp(0.0, 1.0);

        // Smooth popup entrance (ease-out back for gentle pop) + clean exit fade.
        let enter_t = (elapsed / ENTER_ANIM).clamp(0.0, 1.0);
        let c1 = 1.70158_f32;
        let c3 = c1 + 1.0;
        let enter_pop = 1.0 + c3 * (enter_t - 1.0).powi(3) + c1 * (enter_t - 1.0).powi(2);
        let exit_t = (remaining / EXIT_ANIM).clamp(0.0, 1.0);
        let alpha = (enter_t / 0.7).clamp(0.0, 1.0) * exit_t;
        let offset_y = (1.0 - enter_pop) * -22.0;
        let offset_x = (1.0 - enter_pop) * 10.0;

        let mut dismiss = false;
        let toast_w = 336.0;
        egui::Area::new(egui::Id::new("top_right_toast"))
            .anchor(
                egui::Align2::RIGHT_TOP,
                Vec2::new(-18.0 + offset_x, 62.0 + offset_y),
            )
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.multiply_opacity(alpha);
                let frame_resp = egui::Frame::new()
                    .fill(Color32::from_rgb(20, 27, 40))
                    .stroke(Stroke::new(1.5_f32, ACCENT))
                    .corner_radius(CornerRadius::same(10))
                    .shadow(egui::Shadow {
                        offset: [0, 8],
                        blur: 22,
                        spread: 2,
                        color: Color32::from_rgba_unmultiplied(0, 0, 0, 165),
                    })
                    .inner_margin(Margin {
                        left: 14,
                        right: 12,
                        top: 12,
                        bottom: 16,
                    })
                    .show(ui, |ui| {
                        ui.set_width(toast_w);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            let (badge_r, _) =
                                ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                            ui.painter().circle_filled(
                                badge_r.center(),
                                11.0,
                                ACCENT_SOFT,
                            );
                            ui.painter().circle_stroke(
                                badge_r.center(),
                                11.0,
                                Stroke::new(1.2_f32, ACCENT),
                            );
                            ui.painter().text(
                                badge_r.center(),
                                egui::Align2::CENTER_CENTER,
                                "i",
                                FontId::proportional(13.0),
                                ACCENT,
                            );

                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 3.0;
                                ui.set_width(toast_w - 58.0);
                                ui.label(
                                    RichText::new(&title)
                                        .size(13.5)
                                        .strong()
                                        .color(Color32::from_rgb(245, 248, 255)),
                                );
                                ui.label(
                                    RichText::new(&body)
                                        .size(12.0)
                                        .color(Color32::from_rgb(205, 214, 228)),
                                );
                            });

                            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                                let (xr, xresp) =
                                    ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                                if xresp.hovered() {
                                    ui.painter().circle_filled(
                                        xr.center(),
                                        10.0,
                                        Color32::from_rgba_unmultiplied(255, 255, 255, 26),
                                    );
                                }
                                let xc = xr.center();
                                let xs = Stroke::new(
                                    1.6_f32,
                                    if xresp.hovered() {
                                        Color32::WHITE
                                    } else {
                                        TEXT_SECONDARY
                                    },
                                );
                                ui.painter().line_segment(
                                    [xc + Vec2::new(-3.8, -3.8), xc + Vec2::new(3.8, 3.8)],
                                    xs,
                                );
                                ui.painter().line_segment(
                                    [xc + Vec2::new(-3.8, 3.8), xc + Vec2::new(3.8, -3.8)],
                                    xs,
                                );
                                if xresp.clicked() {
                                    dismiss = true;
                                }
                            });
                        });
                    });

                // Animated progress bar draining from right to left along the bottom edge.
                let card_rect = frame_resp.response.rect;
                let bar_h = 4.0_f32;
                let bar_inset = 10.0_f32;
                let track = Rect::from_min_max(
                    Pos2::new(card_rect.min.x + bar_inset, card_rect.max.y - bar_h - 4.0),
                    Pos2::new(card_rect.max.x - bar_inset, card_rect.max.y - 4.0),
                );
                let fill_w = track.width() * progress;
                let fill = Rect::from_min_max(
                    track.min,
                    Pos2::new(track.min.x + fill_w, track.max.y),
                );
                let painter = ui.painter();
                painter.rect_filled(
                    track,
                    2.0,
                    Color32::from_rgba_unmultiplied(255, 255, 255, 28),
                );
                if fill_w > 0.5 {
                    painter.rect_filled(fill, 2.0, ACCENT);
                }
            });

        if dismiss {
            self.toast = None;
        } else {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }

    fn switch_page_by_index(&mut self, page: usize) {
        let page_count = self.cfg.active().page_count();
        if page < page_count {
            self.cfg.active_mut().active_page = page;
            self.delete_page_confirm = None;
            self.toggle_cursor = [0; KEY_COUNT];
            self.press_tracker.reset_all();
            self.last_metric_text.clear();
            self.dirty_preview = [true; KEY_COUNT];
            if let Ok(mut shared) = self.shared_cfg.lock() {
                *shared = self.cfg.clone();
            }
            if self.connected {
                self.send_all_key_images();
            }
            // Defer disk write until after queuing USB images (same frame via update()).
            self.config_dirty = true;
            let suffix = if page == 0 { " (Home)" } else { "" };
            self.last_event_text = format!(
                "Switched to Page {} / {}{}",
                page + 1,
                page_count,
                suffix
            );
        }
    }

    fn add_page_and_toast(&mut self) {
        let Some(new_idx) = self.cfg.active_mut().add_page() else {
            self.last_event_text = format!("Maximum of {} pages per profile reached", config::MAX_PAGES);
            return;
        };
        self.switch_page_by_index(new_idx);
        self.show_toast(
            format!("Page {} Created", new_idx + 1),
            "Add Next/Prev or Home shortcuts so you can switch between pages from your deck.",
        );
    }

    fn remove_active_page(&mut self) {
        let cur = self.cfg.active().active_page_index();
        self.delete_page_confirm = None;
        if cur == 0 {
            self.last_event_text = "Home page cannot be deleted".into();
            return;
        }
        if self.cfg.active_mut().remove_page(cur) {
            let next = self.cfg.active().active_page_index();
            self.switch_page_by_index(next);
            self.last_event_text = format!("Deleted Page {}", cur + 1);
        }
    }

    fn page_display_name(page: usize) -> String {
        if page == 0 {
            "Home".to_string()
        } else {
            format!("Page {}", page + 1)
        }
    }

    fn copy_page_layout_to(&mut self, from_page: usize, to_page: usize) {
        if !self.cfg.active_mut().copy_page_layout(from_page, to_page) {
            return;
        }
        let src_name = Self::page_display_name(from_page);
        let dst_name = Self::page_display_name(to_page);
        self.save_config();
        if self.cfg.active().active_page_index() == to_page {
            self.dirty_preview = [true; KEY_COUNT];
            if self.connected {
                self.send_all_key_images();
            }
        }
        self.last_event_text = format!("Copied layout: {src_name} → {dst_name}");
        self.show_toast(
            "Layout Copied",
            format!("Copied all buttons from {src_name} to {dst_name}."),
        );
    }

    fn copy_page_layout_to_new_page(&mut self, from_page: usize) {
        let Some(new_idx) = self.cfg.active_mut().add_page() else {
            self.last_event_text = format!("Maximum of {} pages per profile reached", config::MAX_PAGES);
            return;
        };
        if !self.cfg.active_mut().copy_page_layout(from_page, new_idx) {
            return;
        }
        let src_name = Self::page_display_name(from_page);
        let dst_name = Self::page_display_name(new_idx);
        self.switch_page_by_index(new_idx);
        self.last_event_text = format!("Copied layout: {src_name} → {dst_name}");
        self.show_toast(
            "Layout Copied",
            format!("Created {dst_name} with all buttons from {src_name}."),
        );
    }

    fn switch_profile_by_name(&mut self, name: &str) {
        if let Some(pos) = self
            .cfg
            .profiles
            .iter()
            .position(|p| p.name.eq_ignore_ascii_case(name))
        {
            self.switch_profile_by_index(pos);
        } else {
            self.last_event_text = format!("Profile '{name}' not found");
        }
    }

    fn run_device_control(&mut self, kind: DeviceControlKind) {
        match kind {
            DeviceControlKind::BrightnessUp => {
                self.cfg.brightness = self.cfg.brightness.saturating_add(10).min(100);
                self.config_dirty = true;
                self.device
                    .send(DeviceCommand::SetBrightness(self.cfg.brightness));
                self.last_event_text = format!("Brightness → {}%", self.cfg.brightness);
            }
            DeviceControlKind::BrightnessDown => {
                self.cfg.brightness = self.cfg.brightness.saturating_sub(10);
                self.config_dirty = true;
                self.device
                    .send(DeviceCommand::SetBrightness(self.cfg.brightness));
                self.last_event_text = format!("Brightness → {}%", self.cfg.brightness);
            }
            DeviceControlKind::BrightnessSet(pct) => {
                self.cfg.brightness = pct.min(100);
                self.config_dirty = true;
                self.device
                    .send(DeviceCommand::SetBrightness(self.cfg.brightness));
                self.last_event_text = format!("Brightness → {}%", self.cfg.brightness);
            }
            DeviceControlKind::Sleep => {
                self.device.send(DeviceCommand::Sleep);
                self.is_sleeping = true;
                self.last_event_text = "Sent sleep (HAN)".into();
            }
            DeviceControlKind::NextProfile => {
                let next = (self.cfg.active_profile + 1) % self.cfg.profiles.len();
                self.switch_profile_by_index(next);
            }
            DeviceControlKind::PrevProfile => {
                let len = self.cfg.profiles.len();
                let prev = (self.cfg.active_profile + len - 1) % len;
                self.switch_profile_by_index(prev);
            }
            DeviceControlKind::NextPage => {
                let len = self.cfg.active().page_count();
                if len > 1 {
                    let next = (self.cfg.active().active_page_index() + 1) % len;
                    self.switch_page_by_index(next);
                } else {
                    self.last_event_text = "Only 1 page in this profile — click + to add a page".into();
                }
            }
            DeviceControlKind::PrevPage => {
                let len = self.cfg.active().page_count();
                if len > 1 {
                    let prev = (self.cfg.active().active_page_index() + len - 1) % len;
                    self.switch_page_by_index(prev);
                } else {
                    self.last_event_text = "Only 1 page in this profile — click + to add a page".into();
                }
            }
            DeviceControlKind::HomePage => {
                self.switch_page_by_index(0);
            }
            DeviceControlKind::SyncAll => {
                self.sync_all_keys();
                self.last_event_text = "Synced all 18 slots to XD100".into();
            }
        }
    }

    fn run_action(&mut self, idx: usize, action: &Action) {
        match actions::execute_action(action) {
            Ok(ActionOutcome::None) => {
                self.last_event_text = format!("Key {} pressed (no action)", idx + 1);
            }
            Ok(ActionOutcome::Executed(msg)) => {
                self.last_event_text = format!("Key {} → {msg}", idx + 1);
            }
            Ok(ActionOutcome::SwitchProfile(name)) => {
                self.switch_profile_by_name(&name);
            }
            Ok(ActionOutcome::DeviceControl(kind)) => {
                self.run_device_control(kind);
            }
            Ok(ActionOutcome::MultiSteps(steps)) => {
                let mut at = Instant::now();
                let count = steps.len();
                for (step_action, delay_ms) in steps {
                    self.pending_steps.push_back((at, step_action));
                    at += Duration::from_millis(delay_ms as u64);
                }
                self.last_event_text =
                    format!("Key {} → queued {count} multi-action steps", idx + 1);
            }
            Err(e) => {
                self.last_event_text = format!("Key {} error: {e}", idx + 1);
            }
        }
    }

    fn trigger_key_action(&mut self, idx: usize) {
        let action = self.cfg.active().active_keys()[idx].action.clone();
        if let Action::ToggleAction { actions } = action {
            if actions.is_empty() {
                self.last_event_text = format!("Key {} cycle is empty", idx + 1);
                return;
            }
            let pos = self.toggle_cursor[idx] % actions.len();
            self.toggle_cursor[idx] = (pos + 1) % actions.len();
            let chosen = actions[pos].clone();
            self.run_action(idx, &chosen);
        } else {
            self.run_action(idx, &action);
        }
    }

    fn poll_pending_steps(&mut self) {
        let now = Instant::now();
        while let Some((due, _)) = self.pending_steps.front() {
            if *due > now {
                break;
            }
            if let Some((_, act)) = self.pending_steps.pop_front() {
                let idx = self.selected_key;
                self.run_action(idx, &act);
            }
        }
    }

    fn check_idle_sleep(&mut self) {
        if self.cfg.idle_sleep_mins == 0
            || !self.connected
            || self.is_sleeping
            || self.wallpaper_busy
        {
            return;
        }
        let limit = Duration::from_secs(self.cfg.idle_sleep_mins as u64 * 60);
        if self.last_activity.elapsed() >= limit {
            self.device.send(DeviceCommand::Sleep);
            self.is_sleeping = true;
            self.last_event_text = format!(
                "Idle sleep after {} min (press any key to wake)",
                self.cfg.idle_sleep_mins
            );
        }
    }

    fn poll_device_events(&mut self) {
        while let Some(evt) = self.device.try_recv() {
            match evt {
                DeviceEvent::Status {
                    connected,
                    message,
                    diagnostics,
                } => {
                    let newly_connected = connected && !self.connected;
                    self.connected = connected;
                    self.status_text = message;
                    self.diagnostics = diagnostics;
                    if !connected {
                        self.wallpaper_busy = false;
                        self.wallpaper_progress = None;
                    } else if newly_connected {
                        self.is_sleeping = false;
                        self.last_activity = Instant::now();
                        self.sync_all_keys();
                    }
                }
                DeviceEvent::KeyPressed { logical } => {
                    if logical < KEY_COUNT {
                        self.last_activity = Instant::now();
                        self.pressed_flash[logical] = Some(Instant::now());
                        self.selected_key = logical;
                        if self.is_sleeping {
                            self.is_sleeping = false;
                            self.press_tracker.reset(logical);
                            self.device.send(DeviceCommand::Wake);
                            self.sync_all_keys();
                            self.last_event_text = "Woke XD100 from idle sleep".into();
                        } else {
                            let (mode, action) = {
                                let k = &self.cfg.active().active_keys()[logical];
                                (k.activation_mode, k.action.clone())
                            };
                            match self.press_tracker.evaluate(
                                logical,
                                mode,
                                &action,
                                Instant::now(),
                            ) {
                                PressDecision::Trigger => self.trigger_key_action(logical),
                                PressDecision::Pending { count, required } => {
                                    self.last_event_text = format!(
                                        "Key {} · tap {count}/{required} ({})",
                                        logical + 1,
                                        mode.label()
                                    );
                                }
                            }
                        }
                    }
                }
                DeviceEvent::WallpaperProgress { sent, total } => {
                    self.wallpaper_progress = Some((sent, total));
                    self.last_event_text = format!("Uploading wallpaper… {sent}/{total} chunks");
                }
                DeviceEvent::WallpaperDone(result) => {
                    self.wallpaper_busy = false;
                    self.wallpaper_progress = None;
                    match result {
                        Ok(msg) => {
                            self.last_event_text = format!("{msg} — syncing keys");
                            self.sync_all_keys();
                        }
                        Err(e) => {
                            self.last_event_text = format!("Wallpaper error: {e}");
                        }
                    }
                }
                DeviceEvent::Error(msg) => {
                    self.last_event_text = msg;
                }
            }
        }
    }

    fn ensure_preview_texture(&mut self, ctx: &egui::Context, idx: usize) {
        if !self.dirty_preview[idx] && self.textures[idx].is_some() {
            return;
        }
        let tile = render::render_key_tile_live(
            &self.cfg.active().active_keys()[idx],
            128,
            Some(self.sysmon.snapshot()),
        )
        .to_rgba8();
        let color_image = ColorImage::from_rgba_unmultiplied(
            [tile.width() as usize, tile.height() as usize],
            tile.as_raw(),
        );
        self.textures[idx] = Some(ctx.load_texture(
            format!("key_tile_{idx}"),
            color_image,
            TextureOptions::LINEAR,
        ));
        self.dirty_preview[idx] = false;
    }

    // ────────────────────────── SHELL CHROME ──────────────────────────

    fn render_sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(184.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(0.0_f32, Color32::TRANSPARENT))
                    .inner_margin(Margin::symmetric(10, 14)),
            )
            .show(ctx, |ui| {
                let pr = ui.max_rect();
                ui.painter().line_segment(
                    [
                        Pos2::new(pr.max.x + 10.0, pr.min.y - 14.0),
                        Pos2::new(pr.max.x + 10.0, pr.max.y + 14.0),
                    ],
                    Stroke::new(1.0_f32, BORDER_HAIRLINE),
                );

                ui.horizontal(|ui| {
                    let (mark_rect, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                    ui_theme::draw_brand_mark(ui.painter(), mark_rect);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(
                            RichText::new("Ryunix Deck")
                                .size(14.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.label(RichText::new("XD100 Studio").size(10.5).color(TEXT_MUTED));
                    });
                });

                ui.add_space(18.0);

                let nav_items = [
                    (Page::Deck, NavIcon::Deck, "Deck"),
                    (Page::Icons, NavIcon::Icons, "Icons"),
                    (Page::Wallpaper, NavIcon::Wallpaper, "Wallpaper"),
                    (Page::Profiles, NavIcon::Profiles, "Profiles"),
                    (Page::Settings, NavIcon::Settings, "Settings"),
                ];
                for (target, icon, label) in nav_items {
                    let active = self.page == target;
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(ui.available_width(), 33.0), Sense::click());
                    resp.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label)
                    });
                    let bg = if active {
                        ACCENT_SOFT
                    } else if resp.hovered() {
                        BG_CONTROL
                    } else {
                        Color32::TRANSPARENT
                    };
                    if bg != Color32::TRANSPARENT {
                        ui.painter().rect_filled(rect, 7.0, bg);
                    }
                    if active {
                        ui.painter().rect_stroke(
                            rect,
                            7.0,
                            Stroke::new(1.0_f32, Color32::from_rgb(56, 98, 174)),
                            egui::StrokeKind::Inside,
                        );
                    }
                    let fg = if active || resp.hovered() {
                        TEXT_PRIMARY
                    } else {
                        TEXT_SECONDARY
                    };
                    let icon_col = if active { ACCENT } else { fg };
                    let icon_rect = Rect::from_center_size(
                        Pos2::new(rect.min.x + 18.0, rect.center().y),
                        Vec2::splat(14.0),
                    );
                    ui_theme::draw_nav_icon(ui.painter(), icon_rect, icon, icon_col);
                    ui.painter().text(
                        Pos2::new(rect.min.x + 35.0, rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        label,
                        FontId::proportional(12.5),
                        fg,
                    );
                    if resp.clicked() {
                        self.page = target;
                    }
                    ui.add_space(2.0);
                }

                // Pure top-down footer pinning: avoids bottom_up/top_down nesting overlap in egui.
                let footer_h_id = egui::Id::new("sidebar_footer_height");
                let last_footer_h =
                    ctx.data_mut(|d| d.get_temp::<f32>(footer_h_id).unwrap_or(186.0));
                let spacer = (ui.available_height() - last_footer_h).max(16.0);
                ui.add_space(spacer);
                let footer_top = ui.cursor().min.y;

                // 1. Brightness
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Brightness").size(11.0).color(TEXT_SECONDARY));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{}%", self.cfg.brightness))
                                .size(11.0)
                                .color(TEXT_MUTED),
                        );
                    });
                });
                ui.add_space(3.0);
                let mut br = self.cfg.brightness;
                let slider = egui::Slider::new(&mut br, 0..=100).show_value(false);
                if ui.add_sized([ui.available_width(), 18.0], slider).changed() {
                    self.cfg.brightness = br;
                    self.config_dirty = true;
                    self.device.send(DeviceCommand::SetBrightness(br));
                }

                ui.add_space(10.0);

                // 2. Connection status card
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let (dot_color, title) = if self.connected {
                            (SUCCESS, "Connected")
                        } else if self.diagnostics.found {
                            (ERROR, "Write Blocked")
                        } else {
                            (WARNING, "Offline")
                        };
                        ui.horizontal(|ui| {
                            let (dot_r, _) =
                                ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                            ui.painter().circle_filled(dot_r.center(), 3.6, dot_color);
                            ui.label(
                                RichText::new(title).size(12.0).strong().color(TEXT_PRIMARY),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .small_button("Retry")
                                    .on_hover_text("Reconnect to XD100")
                                    .clicked()
                                {
                                    self.device.send(DeviceCommand::Reconnect);
                                }
                            });
                        });
                        ui.add_space(3.0);
                        let sub = if self.connected {
                            "XD100 · 15 keys + 3 LCD"
                        } else if self.diagnostics.found {
                            "USB access blocked"
                        } else {
                            "Connect XD100 via USB"
                        };
                        ui.label(RichText::new(sub).size(10.5).color(TEXT_MUTED));
                    });

                ui.add_space(8.0);

                // 3. Icon Pack drop-up card
                let popup_id = egui::Id::new("sidebar_icon_pack_dropup");
                let mut dropup_open =
                    ctx.data_mut(|d| d.get_temp::<bool>(popup_id).unwrap_or(false));
                let mut trigger_rect = Rect::NOTHING;

                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Icon Pack")
                                    .size(10.5)
                                    .color(TEXT_MUTED),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new("Keys & UI")
                                        .size(9.5)
                                        .color(TEXT_MUTED),
                                );
                            });
                        });
                        ui.add_space(5.0);
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 28.0),
                            Sense::click(),
                        );
                        trigger_rect = rect;
                        let bg = if dropup_open || resp.hovered() {
                            BG_CONTROL
                        } else {
                            Color32::from_rgb(20, 23, 29)
                        };
                        let border = if dropup_open {
                            Color32::from_rgb(66, 114, 198)
                        } else {
                            BORDER_HAIRLINE
                        };
                        ui.painter().rect(
                            rect,
                            6.0,
                            bg,
                            Stroke::new(1.0_f32, border),
                            egui::StrokeKind::Inside,
                        );
                        let pack_label = if self.cfg.show_icon_bg {
                            self.cfg.icon_pack.label().to_string()
                        } else {
                            format!("{} · No BG", self.cfg.icon_pack.label())
                        };
                        ui.painter().text(
                            Pos2::new(rect.min.x + 10.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            pack_label,
                            FontId::proportional(12.0),
                            TEXT_PRIMARY,
                        );
                        let cx = rect.max.x - 13.0;
                        let cy = rect.center().y;
                        let dir = if dropup_open { 1.0_f32 } else { -1.0_f32 };
                        ui.painter().add(egui::Shape::line(
                            vec![
                                Pos2::new(cx - 4.0, cy - dir * 1.8),
                                Pos2::new(cx, cy + dir * 2.2),
                                Pos2::new(cx + 4.0, cy - dir * 1.8),
                            ],
                            Stroke::new(1.4_f32, TEXT_SECONDARY),
                        ));
                        if resp.clicked() {
                            dropup_open = !dropup_open;
                        }
                    });

                let footer_bottom = ui.cursor().min.y;
                let measured_h = (footer_bottom - footer_top).max(120.0);
                ctx.data_mut(|d| d.insert_temp(footer_h_id, measured_h));

                if dropup_open {
                    let area_resp = egui::Area::new(popup_id.with("menu"))
                        .order(egui::Order::Foreground)
                        .pivot(egui::Align2::LEFT_BOTTOM)
                        .fixed_pos(Pos2::new(trigger_rect.min.x, trigger_rect.min.y - 6.0))
                        .show(ctx, |ui| {
                            egui::Frame::new()
                                .fill(Color32::from_rgb(24, 28, 35))
                                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(56, 66, 82)))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::same(5))
                                .show(ui, |ui| {
                                    ui.set_width(trigger_rect.width().max(150.0));
                                    for pack in IconPack::ALL {
                                        let active = self.cfg.icon_pack == pack;
                                        let (row_r, row_resp) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 40.0),
                                            Sense::click(),
                                        );
                                        let r_bg = if active {
                                            ACCENT_SOFT
                                        } else if row_resp.hovered() {
                                            BG_CONTROL
                                        } else {
                                            Color32::TRANSPARENT
                                        };
                                        if r_bg != Color32::TRANSPARENT {
                                            ui.painter().rect_filled(row_r, 6.0, r_bg);
                                        }
                                        ui.painter().text(
                                            Pos2::new(row_r.min.x + 10.0, row_r.min.y + 13.0),
                                            egui::Align2::LEFT_CENTER,
                                            pack.label(),
                                            FontId::proportional(12.0),
                                            if active || row_resp.hovered() {
                                                TEXT_PRIMARY
                                            } else {
                                                TEXT_SECONDARY
                                            },
                                        );
                                        ui.painter().text(
                                            Pos2::new(row_r.min.x + 10.0, row_r.min.y + 28.0),
                                            egui::Align2::LEFT_CENTER,
                                            pack.description(),
                                            FontId::proportional(10.0),
                                            TEXT_MUTED,
                                        );
                                        if active {
                                            ui.painter().circle_filled(
                                                Pos2::new(row_r.max.x - 12.0, row_r.center().y),
                                                3.2,
                                                ACCENT,
                                            );
                                        }
                                        if row_resp.clicked() {
                                            if !active {
                                                self.cfg.icon_pack = pack;
                                                icons::set_active_icon_pack(pack);
                                                self.icon_textures.clear();
                                                self.theme_icon_textures.clear();
                                                self.dirty_preview = [true; KEY_COUNT];
                                                self.config_dirty = true;
                                                if self.connected {
                                                    self.sync_all_keys();
                                                }
                                                self.last_event_text =
                                                    format!("Icon pack: {}", pack.label());
                                            }
                                            dropup_open = false;
                                        }
                                    }
                                    ui.add_space(4.0);
                                    let sep_r = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 1.0),
                                        Sense::hover(),
                                    ).0;
                                    ui.painter().rect_filled(sep_r, 0.0, BORDER_HAIRLINE);
                                    ui.add_space(4.0);
                                    let (bg_row_r, bg_row_resp) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 38.0),
                                        Sense::click(),
                                    );
                                    if bg_row_resp.hovered() {
                                        ui.painter().rect_filled(bg_row_r, 6.0, BG_CONTROL);
                                    }
                                    ui.painter().text(
                                        Pos2::new(bg_row_r.min.x + 10.0, bg_row_r.min.y + 13.0),
                                        egui::Align2::LEFT_CENTER,
                                        "Icon Background",
                                        FontId::proportional(11.5),
                                        TEXT_PRIMARY,
                                    );
                                    ui.painter().text(
                                        Pos2::new(bg_row_r.min.x + 10.0, bg_row_r.min.y + 27.0),
                                        egui::Align2::LEFT_CENTER,
                                        if self.cfg.show_icon_bg {
                                            "Show tile color & theme"
                                        } else {
                                            "Pure black background"
                                        },
                                        FontId::proportional(9.5),
                                        TEXT_MUTED,
                                    );
                                    let pill_r = Rect::from_center_size(
                                        Pos2::new(bg_row_r.max.x - 20.0, bg_row_r.center().y),
                                        Vec2::new(28.0, 15.0),
                                    );
                                    let pill_bg = if self.cfg.show_icon_bg {
                                        ACCENT
                                    } else {
                                        Color32::from_rgb(56, 63, 74)
                                    };
                                    ui.painter().rect_filled(pill_r, 8.0, pill_bg);
                                    let knob_x = if self.cfg.show_icon_bg {
                                        pill_r.max.x - 7.5
                                    } else {
                                        pill_r.min.x + 7.5
                                    };
                                    ui.painter().circle_filled(
                                        Pos2::new(knob_x, pill_r.center().y),
                                        5.5,
                                        Color32::WHITE,
                                    );
                                    if bg_row_resp.clicked() {
                                        self.cfg.show_icon_bg = !self.cfg.show_icon_bg;
                                        icons::set_show_icon_bg(self.cfg.show_icon_bg);
                                        self.icon_textures.clear();
                                        self.theme_icon_textures.clear();
                                        self.dirty_preview = [true; KEY_COUNT];
                                        self.config_dirty = true;
                                        if self.connected {
                                            self.sync_all_keys();
                                        }
                                        self.last_event_text = format!(
                                            "Icon background: {}",
                                            if self.cfg.show_icon_bg { "On" } else { "Off" }
                                        );
                                    }
                                });
                        });
                    let ptr_pos = ctx.input(|i| i.pointer.interact_pos().unwrap_or(Pos2::ZERO));
                    let clicked_outside = ctx.input(|i| i.pointer.any_pressed())
                        && !area_resp.response.rect.contains(ptr_pos)
                        && !trigger_rect.contains(ptr_pos);
                    if clicked_outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                        dropup_open = false;
                    }
                }
                ctx.data_mut(|d| d.insert_temp(popup_id, dropup_open));
            });
    }

    fn render_top_header(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("header")
            .exact_height(50.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_HEADER)
                    .stroke(Stroke::new(0.0_f32, Color32::TRANSPARENT))
                    .inner_margin(Margin::symmetric(18, 0)),
            )
            .show(ctx, |ui| {
                let r = ui.max_rect();
                ui.painter().line_segment(
                    [Pos2::new(r.min.x - 18.0, r.max.y), Pos2::new(r.max.x + 18.0, r.max.y)],
                    Stroke::new(1.0_f32, BORDER_HAIRLINE),
                );
                ui.horizontal_centered(|ui| {
                    let title = match self.page {
                        Page::Deck => "Stream Deck",
                        Page::Icons => "Icon Library",
                        Page::Wallpaper => "Wallpaper",
                        Page::Profiles => "Profiles",
                        Page::Settings => "Settings",
                    };
                    ui.label(RichText::new(title).size(17.0).strong().color(TEXT_PRIMARY));

                    if self.page == Page::Deck {
                        ui.add_space(10.0);
                        let current_name = self.cfg.active().name.clone();
                        let mut switched = None;
                        egui::ComboBox::from_id_salt("header_profile_pick")
                            .selected_text(format!("Profile: {current_name}"))
                            .width(150.0)
                            .show_ui(ui, |ui| {
                                for (i, p) in self.cfg.profiles.iter().enumerate() {
                                    if ui
                                        .selectable_label(i == self.cfg.active_profile, &p.name)
                                        .clicked()
                                        && i != self.cfg.active_profile
                                    {
                                        switched = Some(i);
                                    }
                                }
                            });
                        if let Some(i) = switched {
                            self.switch_profile_by_index(i);
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        match self.page {
                            Page::Deck => {
                                if ui
                                    .add_enabled(self.connected, ui_theme::primary_button("Sync All"))
                                    .clicked()
                                {
                                    self.sync_all_keys();
                                    self.last_event_text = "Synced all 18 slots to XD100".into();
                                }
                                if ui
                                    .button("Icon Theme")
                                    .on_hover_text(format!(
                                        "Apply saved '{}' icon theme pack across profiles (preserves gauges & app icons)",
                                        self.cfg.icon_theme.label()
                                    ))
                                    .clicked()
                                {
                                    let th = self.cfg.icon_theme;
                                    self.apply_theme_to_deck(th);
                                }
                                let p = self.cfg.active();
                                let any_outline = std::iter::once(&p.keys)
                                    .chain(p.extra_pages.iter())
                                    .flat_map(|page| page.iter())
                                    .any(|k| k.show_border);
                                let outline_label = if any_outline {
                                    "Outline: On"
                                } else {
                                    "Outline: Off"
                                };
                                let outline_btn = egui::Button::new(
                                    RichText::new(outline_label).size(12.0).color(if any_outline {
                                        ACCENT
                                    } else {
                                        TEXT_SECONDARY
                                    }),
                                );
                                if ui
                                    .add(outline_btn)
                                    .on_hover_text(
                                        "Toggle outer border/outline on all keys across all pages in the active profile",
                                    )
                                    .clicked()
                                {
                                    let next = !any_outline;
                                    for page in self.cfg.active_mut().all_pages_mut() {
                                        for k in page.iter_mut() {
                                            k.show_border = next;
                                        }
                                    }
                                    self.dirty_preview = [true; KEY_COUNT];
                                    self.config_dirty = true;
                                    if self.connected {
                                        self.sync_all_keys();
                                    }
                                    self.last_event_text = format!(
                                        "Outlines: {}",
                                        if next { "On" } else { "Off" }
                                    );
                                }
                                if ui
                                    .add_enabled(self.connected, egui::Button::new("Clear"))
                                    .clicked()
                                {
                                    self.clear_device_display_black();
                                    self.last_event_text = "Cleared device display".into();
                                }
                                if ui
                                    .add_enabled(self.connected, egui::Button::new("Sleep"))
                                    .clicked()
                                {
                                    self.device.send(DeviceCommand::Sleep);
                                    self.is_sleeping = true;
                                    self.last_event_text = "Sent sleep (HAN)".into();
                                }
                                if ui
                                    .add_enabled(self.connected, egui::Button::new("Wake"))
                                    .clicked()
                                {
                                    self.device.send(DeviceCommand::Wake);
                                    self.is_sleeping = false;
                                    self.last_activity = Instant::now();
                                    self.sync_all_keys();
                                    self.last_event_text = "Sent wake (DIS) + synced".into();
                                }
                            }
                            Page::Icons => {
                                ui.label(
                                    RichText::new(format!(
                                        "Target: {}",
                                        if protocol::is_lcd_only(self.selected_key) {
                                            format!("LCD {}", self.selected_key / COLS + 1)
                                        } else {
                                            format!("Key {}", self.selected_key + 1)
                                        }
                                    ))
                                    .size(12.0)
                                    .color(TEXT_SECONDARY),
                                );
                            }
                            Page::Wallpaper => {
                                if ui
                                    .add_enabled(
                                        self.connected && !self.wallpaper_busy,
                                        ui_theme::primary_button("Apply Solid Color"),
                                    )
                                    .clicked()
                                {
                                    let c = self.cfg.wallpaper_color;
                                    self.send_solid_wallpaper(c);
                                }
                                if ui
                                    .add_enabled(self.connected, egui::Button::new("Show Stored Logo"))
                                    .clicked()
                                {
                                    self.device.send(DeviceCommand::RestoreFactoryLogo);
                                    self.last_event_text = "Sent CLE 0x44 0x43 (show stored logo)".into();
                                }
                            }
                            Page::Profiles => {
                                if ui.button("Back to Deck").clicked() {
                                    self.page = Page::Deck;
                                }
                            }
                            Page::Settings => {
                                if ui.add(ui_theme::primary_button("Retry Connection")).clicked() {
                                    self.device.send(DeviceCommand::Reconnect);
                                }
                                if ui.button("Open Config Folder").clicked() {
                                    if let Some(dir) = AppConfig::path().parent() {
                                        let _ = std::process::Command::new("explorer.exe")
                                            .arg(dir)
                                            .spawn();
                                    }
                                }
                            }
                        }
                    });
                });
            });
    }

    fn render_status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(26.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_STATUS_BAR)
                    .stroke(Stroke::new(0.0_f32, Color32::TRANSPARENT))
                    .inner_margin(Margin::symmetric(14, 0)),
            )
            .show(ctx, |ui| {
                let r = ui.max_rect();
                ui.painter().line_segment(
                    [Pos2::new(r.min.x - 14.0, r.min.y), Pos2::new(r.max.x + 14.0, r.min.y)],
                    Stroke::new(1.0_f32, BORDER_HAIRLINE),
                );
                ui.horizontal_centered(|ui| {
                    if let Some((sent, total)) = self.wallpaper_progress {
                        let frac = if total > 0 {
                            sent as f32 / total as f32
                        } else {
                            0.0
                        };
                        ui.add(
                            egui::ProgressBar::new(frac)
                                .desired_width(160.0)
                                .text(format!("{sent}/{total}")),
                        );
                        ui.add_space(6.0);
                    }
                    ui.label(
                        RichText::new(&self.last_event_text)
                            .size(11.0)
                            .color(TEXT_SECONDARY),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "VID:{VID:04X} PID:{PID:04X}  ·  {}px / {}px",
                                self.cfg.key_size_px, self.cfg.second_screen_size_px
                            ))
                            .size(10.5)
                            .color(TEXT_MUTED),
                        );
                    });
                });
            });
    }

    fn render_connection_banner(&mut self, ui: &mut egui::Ui) {
        if self.connected {
            return;
        }
        egui::Frame::new()
            .fill(ERROR_BG)
            .stroke(Stroke::new(1.0_f32, ERROR_BORDER))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (icon_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    ui_theme::draw_alert_icon(ui.painter(), icon_r, ERROR);
                    ui.add_space(2.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(
                            RichText::new(&self.status_text)
                                .size(12.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.label(
                            RichText::new("Offline editing is active — changes auto-save and sync once reconnected.")
                                .size(11.0)
                                .color(Color32::from_rgb(214, 178, 182)),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if self.page != Page::Settings && ui.button("Diagnostics").clicked() {
                            self.page = Page::Settings;
                        }
                        if ui.button("Retry").clicked() {
                            self.device.send(DeviceCommand::Reconnect);
                        }
                    });
                });
            });
        ui.add_space(10.0);
    }

    // ────────────────────────── RIGHT ACTION LIBRARY (STREAM DECK STYLE) ──────────────────────────

    fn render_action_library(&mut self, ctx: &egui::Context) {
        let items = action_catalog();

        egui::SidePanel::right("action_library")
            .resizable(false)
            .exact_width(244.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(0.0_f32, Color32::TRANSPARENT))
                    .inner_margin(Margin::symmetric(12, 12)),
            )
            .show(ctx, |ui| {
                let pr = ui.max_rect();
                ui.painter().line_segment(
                    [
                        Pos2::new(pr.min.x - 12.0, pr.min.y - 12.0),
                        Pos2::new(pr.min.x - 12.0, pr.max.y + 12.0),
                    ],
                    Stroke::new(1.0_f32, BORDER_HAIRLINE),
                );

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Actions")
                            .size(13.5)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .small_button("+ Add")
                            .on_hover_text(
                                "Add a reusable custom shortcut (app, .lnk/.url, command, hotkey, or URL) without rebuilding",
                            )
                            .clicked()
                        {
                            self.open_custom_shortcut_modal();
                        }
                    });
                });
                ui.add_space(6.0);
                ui_theme::search_box(ui, &mut self.action_search, "Search actions");
                ui.add_space(8.0);

                let q = self.action_search.trim().to_ascii_lowercase();
                const FAVORITE_ACTION_NAMES: &[&str] = &[
                    // Open App
                    "Open App",
                    // Audio & Media
                    "Audio Output Switch",
                    "Play / Pause",
                    "Volume Up",
                    "Volume Down",
                    "Mute Toggle",
                    "Next Track",
                    "Previous Track",
                    // System
                    "Task Manager",
                    "Screenshot",
                    "Lock PC",
                    "Sleep PC",
                    "Show Desktop",
                    "File Explorer",
                    "Terminal",
                    "Clipboard History",
                ];
                let categories = [
                    "Favorite",
                    "System Monitor",
                    "Audio & Media",
                    "System",
                    "Browser",
                    "Mouse",
                    "Device",
                    "Automation",
                ];

                let mut remove_custom_idx: Option<usize> = None;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let custom_matches: Vec<(usize, CustomShortcut)> = self
                        .cfg
                        .custom_shortcuts
                        .iter()
                        .enumerate()
                        .filter(|(_, sc)| {
                            q.is_empty()
                                || sc.name.to_ascii_lowercase().contains(&q)
                                || sc.label.to_ascii_lowercase().contains(&q)
                                || "custom".contains(&q)
                                || sc.action.kind_name().to_ascii_lowercase().contains(&q)
                        })
                        .map(|(i, sc)| (i, sc.clone()))
                        .collect();
                    if !custom_matches.is_empty() {
                        egui::CollapsingHeader::new(
                            RichText::new("Custom")
                                .size(12.0)
                                .strong()
                                .color(TEXT_SECONDARY),
                        )
                        .default_open(true)
                        .show(ui, |ui| {
                            for (ci, sc) in custom_matches {
                                let (bg, fg) = style_colors(sc.icon, self.cfg.icon_theme);
                                let (row_r, resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 30.0),
                                    Sense::drag(),
                                );
                                let is_dragging_this =
                                    self.dragging == Some(DragPayload::CustomShortcut(ci));
                                if resp.hovered() || is_dragging_this {
                                    ui.painter().rect_filled(row_r, 6.0, BG_CONTROL);
                                }
                                let icon_box = Rect::from_center_size(
                                    Pos2::new(row_r.min.x + 15.0, row_r.center().y),
                                    Vec2::splat(22.0),
                                );
                                ui.painter().rect_filled(
                                    icon_box,
                                    5.0,
                                    Color32::from_rgb(bg[0], bg[1], bg[2]),
                                );
                                ui.painter().rect_stroke(
                                    icon_box,
                                    5.0,
                                    Stroke::new(1.0_f32, BORDER_HAIRLINE),
                                    egui::StrokeKind::Inside,
                                );
                                let tex_id = self.ensure_icon_texture(ctx, sc.icon);
                                ui.painter().image(
                                    tex_id,
                                    icon_box.shrink(3.5),
                                    Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                                    Color32::from_rgb(fg[0], fg[1], fg[2]),
                                );
                                let name_clip = Rect::from_min_max(
                                    Pos2::new(row_r.min.x + 34.0, row_r.min.y),
                                    Pos2::new(row_r.max.x - 24.0, row_r.max.y),
                                );
                                ui.painter().with_clip_rect(name_clip).text(
                                    Pos2::new(row_r.min.x + 34.0, row_r.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    &sc.name,
                                    FontId::proportional(12.0),
                                    if resp.hovered() { TEXT_PRIMARY } else { TEXT_SECONDARY },
                                );
                                if resp.drag_started() {
                                    self.dragging = Some(DragPayload::CustomShortcut(ci));
                                }
                                let del_r = Rect::from_center_size(
                                    Pos2::new(row_r.max.x - 12.0, row_r.center().y),
                                    Vec2::splat(16.0),
                                );
                                let del_resp = ui.interact(
                                    del_r,
                                    egui::Id::new(("del_custom_sc", ci)),
                                    Sense::click(),
                                );
                                if resp.hovered() || del_resp.hovered() {
                                    ui.painter().text(
                                        del_r.center(),
                                        egui::Align2::CENTER_CENTER,
                                        "×",
                                        FontId::proportional(13.0),
                                        if del_resp.hovered() { ERROR } else { TEXT_MUTED },
                                    );
                                }
                                if del_resp.clicked() {
                                    remove_custom_idx = Some(ci);
                                }
                                del_resp.on_hover_text("Delete custom shortcut");
                                resp.on_hover_text(format!(
                                    "{} — {} (drag onto any key)",
                                    sc.name,
                                    sc.action.kind_name()
                                ));
                            }
                        });
                    }
                    for cat in categories {
                        let matches: Vec<(usize, &ActionCatalogItem)> = if cat == "Favorite" {
                            FAVORITE_ACTION_NAMES
                                .iter()
                                .filter_map(|fav_name| {
                                    items.iter().enumerate().find(|(_, it)| it.name == *fav_name)
                                })
                                .filter(|(_, it)| {
                                    q.is_empty()
                                        || it.name.to_ascii_lowercase().contains(&q)
                                        || it.category.to_ascii_lowercase().contains(&q)
                                        || "favorite".contains(&q)
                                        || it.hint.to_ascii_lowercase().contains(&q)
                                })
                                .collect()
                        } else {
                            items
                                .iter()
                                .enumerate()
                                .filter(|(_, it)| {
                                    it.category == cat
                                        && (q.is_empty()
                                            || it.name.to_ascii_lowercase().contains(&q)
                                            || it.category.to_ascii_lowercase().contains(&q)
                                            || it.hint.to_ascii_lowercase().contains(&q))
                                })
                                .collect()
                        };
                        if matches.is_empty() {
                            continue;
                        }

                        egui::CollapsingHeader::new(
                            RichText::new(cat).size(12.0).strong().color(TEXT_SECONDARY),
                        )
                        .default_open(true)
                        .show(ui, |ui| {
                            for (item_idx, item) in matches {
                                let (bg, fg) = if let Some(acc) = item.default_accent {
                                    ([0, 0, 0], acc)
                                } else {
                                    style_colors(item.icon, self.cfg.icon_theme)
                                };
                                let (row_r, resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 30.0),
                                    Sense::drag(),
                                );
                                let is_dragging_this =
                                    self.dragging == Some(DragPayload::CatalogItem(item_idx));
                                if resp.hovered() || is_dragging_this {
                                    ui.painter().rect_filled(row_r, 6.0, BG_CONTROL);
                                }
                                let icon_box = Rect::from_center_size(
                                    Pos2::new(row_r.min.x + 15.0, row_r.center().y),
                                    Vec2::splat(22.0),
                                );
                                ui.painter().rect_filled(
                                    icon_box,
                                    5.0,
                                    Color32::from_rgb(bg[0], bg[1], bg[2]),
                                );
                                ui.painter().rect_stroke(
                                    icon_box,
                                    5.0,
                                    Stroke::new(
                                        1.0_f32,
                                        if item.default_style == KeyStyle::Framed
                                            || self.cfg.icon_theme == KeyTheme::NeonFrame
                                        {
                                            Color32::from_rgb(fg[0], fg[1], fg[2])
                                        } else {
                                            BORDER_HAIRLINE
                                        },
                                    ),
                                    egui::StrokeKind::Inside,
                                );
                                match item.default_style {
                                    KeyStyle::RingGauge => {
                                        ui.painter().circle_stroke(
                                            icon_box.center(),
                                            6.5,
                                            Stroke::new(
                                                2.2_f32,
                                                Color32::from_rgb(fg[0], fg[1], fg[2]),
                                            ),
                                        );
                                    }
                                    KeyStyle::LiquidGauge => {
                                        let half = Rect::from_min_max(
                                            Pos2::new(icon_box.min.x + 2.0, icon_box.center().y),
                                            Pos2::new(icon_box.max.x - 2.0, icon_box.max.y - 2.0),
                                        );
                                        ui.painter().rect_filled(
                                            half,
                                            2.0,
                                            Color32::from_rgba_unmultiplied(
                                                fg[0], fg[1], fg[2], 95,
                                            ),
                                        );
                                        ui.painter().line_segment(
                                            [
                                                Pos2::new(icon_box.min.x + 2.0, icon_box.center().y),
                                                Pos2::new(icon_box.max.x - 2.0, icon_box.center().y),
                                            ],
                                            Stroke::new(
                                                1.5_f32,
                                                Color32::from_rgb(fg[0], fg[1], fg[2]),
                                            ),
                                        );
                                    }
                                    _ => {
                                        let tex_id = self.ensure_icon_texture(ctx, item.icon);
                                        ui.painter().image(
                                            tex_id,
                                            icon_box.shrink(3.5),
                                            Rect::from_min_max(
                                                Pos2::new(0.0, 0.0),
                                                Pos2::new(1.0, 1.0),
                                            ),
                                            Color32::from_rgb(fg[0], fg[1], fg[2]),
                                        );
                                    }
                                }
                                ui.painter().text(
                                    Pos2::new(row_r.min.x + 34.0, row_r.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    item.name,
                                    FontId::proportional(12.0),
                                    if resp.hovered() {
                                        TEXT_PRIMARY
                                    } else {
                                        TEXT_SECONDARY
                                    },
                                );
                                // Subtle drag grip dots on hover.
                                if resp.hovered() {
                                    let gx = row_r.max.x - 12.0;
                                    let gy = row_r.center().y;
                                    for dy in [-4.0_f32, 0.0, 4.0] {
                                        ui.painter().circle_filled(
                                            Pos2::new(gx, gy + dy),
                                            1.1,
                                            TEXT_MUTED,
                                        );
                                        ui.painter().circle_filled(
                                            Pos2::new(gx + 3.5, gy + dy),
                                            1.1,
                                            TEXT_MUTED,
                                        );
                                    }
                                }
                                if resp.drag_started() {
                                    self.dragging = Some(DragPayload::CatalogItem(item_idx));
                                }
                                let hint = if item.name == "Open App" {
                                    "List installed PC apps to pick one (or browse for a file) — drag onto a key"
                                        .to_string()
                                } else {
                                    format!("{} — {} (drag onto any key)", item.name, item.hint)
                                };
                                resp.on_hover_text(hint);
                            }
                        });
                    }
                });
                if let Some(ci) = remove_custom_idx {
                    if ci < self.cfg.custom_shortcuts.len() {
                        let removed = self.cfg.custom_shortcuts.remove(ci);
                        self.config_dirty = true;
                        self.last_event_text = format!("Removed custom shortcut '{}'", removed.name);
                    }
                }
            });
    }

    // ────────────────────────── BOTTOM HORIZONTAL PROPERTY INSPECTOR ──────────────────────────

    fn render_bottom_inspector(&mut self, ctx: &egui::Context) {
        let idx = self.selected_key;
        let is_lcd = protocol::is_lcd_only(idx);
        let profile_names: Vec<String> = self.cfg.profiles.iter().map(|p| p.name.clone()).collect();
        let sys_snap = self.sysmon.snapshot().clone();
        let mut changed = false;
        let mut test_now = false;
        let mut clear_this = false;
        let mut open_icons = false;
        let mut open_app_picker_now = false;
        let mut extract_msg: Option<String> = None;

        egui::TopBottomPanel::bottom("deck_inspector")
            .exact_height(216.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(0.0_f32, Color32::TRANSPARENT))
                    .inner_margin(Margin::symmetric(18, 12)),
            )
            .show(ctx, |ui| {
                let pr = ui.max_rect();
                ui.painter().line_segment(
                    [
                        Pos2::new(pr.min.x - 18.0, pr.min.y - 12.0),
                        Pos2::new(pr.max.x + 18.0, pr.min.y - 12.0),
                    ],
                    Stroke::new(1.0_f32, BORDER_HAIRLINE),
                );

                // Top row: Selected key heading + action buttons.
                ui.horizontal(|ui| {
                    let heading = if is_lcd {
                        format!("LCD Window {}  ·  Display Only", idx / COLS + 1)
                    } else {
                        format!(
                            "Key {}  ·  Row {}, Col {}",
                            idx + 1,
                            idx / COLS + 1,
                            idx % COLS + 1
                        )
                    };
                    ui.label(RichText::new(heading).size(13.0).strong().color(TEXT_PRIMARY));

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Clear Slot").clicked() {
                            clear_this = true;
                        }
                        if !is_lcd && ui.add(ui_theme::primary_button("Test Action")).clicked() {
                            test_now = true;
                        }
                    });
                });

                ui.add_space(10.0);

                let key = &mut self.cfg.active_mut().active_keys_mut()[idx];
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        // Left: Large square tile preview + Icon / Image buttons.
                        ui.vertical(|ui| {
                            let (thumb_r, resp) =
                                ui.allocate_exact_size(Vec2::splat(88.0), Sense::click());
                            ui.painter().rect_filled(thumb_r, 12.0, Color32::BLACK);
                            if let Some(tex) = &self.textures[idx] {
                                ui.painter().image(
                                    tex.id(),
                                    thumb_r.shrink(2.0),
                                    Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            }
                            ui.painter().rect_stroke(
                                thumb_r,
                                12.0,
                                Stroke::new(1.5_f32, if resp.hovered() { ACCENT } else { BORDER_HOVER }),
                                egui::StrokeKind::Inside,
                            );
                            if resp.clicked() {
                                open_icons = true;
                            }
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                if ui.small_button("Icons…").clicked() {
                                    open_icons = true;
                                }
                                if ui.small_button("Image…").clicked() {
                                    if let Some(path) = rfd::FileDialog::new()
                                        .add_filter(
                                            "Images",
                                            &["png", "jpg", "jpeg", "webp", "bmp", "gif"],
                                        )
                                        .pick_file()
                                    {
                                        key.icon_path = Some(path.to_string_lossy().to_string());
                                        key.icon_id = None;
                                        changed = true;
                                    }
                                }
                            });
                            if key.icon_path.is_some() || key.icon_id.is_some() {
                                if ui.small_button("Remove Icon").clicked() {
                                    key.icon_path = None;
                                    key.icon_id = None;
                                    changed = true;
                                }
                            }
                        });

                        ui.add_space(18.0);

                        // Middle: Stream Deck title, icon scale, colors & style presets.
                        ui.vertical(|ui| {
                            ui.set_width(248.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Title").size(12.0).color(TEXT_SECONDARY));
                                changed |= ui
                                    .add(
                                        egui::TextEdit::singleline(&mut key.label)
                                            .hint_text("Blank for pure icon")
                                            .desired_width(178.0),
                                    )
                                    .changed();
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Style").size(12.0).color(TEXT_SECONDARY));
                                egui::ComboBox::from_id_salt("key_style_pick")
                                    .selected_text(key.style.label())
                                    .width(108.0)
                                    .show_ui(ui, |ui| {
                                        for st in KeyStyle::ALL {
                                            if ui.selectable_value(&mut key.style, st, st.label()).changed() {
                                                changed = true;
                                            }
                                        }
                                    });
                                egui::ComboBox::from_id_salt("key_theme_pick")
                                    .selected_text(key.theme.label())
                                    .width(96.0)
                                    .show_ui(ui, |ui| {
                                        for th in KeyTheme::ALL {
                                            if ui.selectable_value(&mut key.theme, th, th.label()).changed() {
                                                let ic = key.icon_id.or_else(|| {
                                                    config::default_streamdeck_icon_for_action(&key.action)
                                                });
                                                if let Some(icon) = ic {
                                                    let (bg, fg) = style_colors(icon, th);
                                                    key.bg_color = bg;
                                                    key.fg_color = fg;
                                                }
                                                if th == KeyTheme::NeonFrame {
                                                    key.style = KeyStyle::Framed;
                                                } else if key.style == KeyStyle::Framed {
                                                    key.style = KeyStyle::Standard;
                                                }
                                                changed = true;
                                            }
                                        }
                                    });
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Tile").size(12.0).color(TEXT_SECONDARY));
                                changed |= ui.color_edit_button_srgb(&mut key.bg_color).changed();
                                ui.add_space(8.0);
                                ui.label(RichText::new("Icon").size(12.0).color(TEXT_SECONDARY));
                                changed |= ui.color_edit_button_srgb(&mut key.fg_color).changed();
                                ui.add_space(6.0);
                                changed |= ui
                                    .checkbox(&mut key.show_border, "Outline")
                                    .on_hover_text("Toggle outer border/outline on this key")
                                    .changed();
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Size").size(12.0).color(TEXT_SECONDARY));
                                changed |= ui
                                    .add(egui::Slider::new(&mut key.icon_scale, 0.35..=0.88).show_value(false))
                                    .changed();
                                if key.icon_path.is_some() {
                                    changed |= ui
                                        .selectable_value(&mut key.icon_fit, IconFit::Cover, "Full")
                                        .changed();
                                    changed |= ui
                                        .selectable_value(&mut key.icon_fit, IconFit::Contain, "Fit")
                                        .changed();
                                }
                            });
                        });

                        ui.add_space(18.0);

                        // Right: Action editor.
                        ui.vertical(|ui| {
                            ui.set_min_width(230.0);
                            if !is_lcd || matches!(key.action, Action::SystemMonitor { .. }) {
                                let (c, msg, want_apps) = render_action_inspector(
                                    ui,
                                    key,
                                    &profile_names,
                                    &sys_snap,
                                );
                                changed |= c;
                                if msg.is_some() {
                                    extract_msg = msg;
                                }
                                if want_apps {
                                    open_app_picker_now = true;
                                }
                            } else {
                                ui.label(
                                    RichText::new("Display-only LCD window. Drag a System Monitor metric here or set an icon above.")
                                        .size(11.5)
                                        .color(TEXT_MUTED),
                                );
                            }
                        });
                    });
                });
            });

        if open_icons {
            self.page = Page::Icons;
        }
        if open_app_picker_now {
            self.open_app_picker(idx);
        }
        if let Some(m) = extract_msg {
            self.last_event_text = m;
        }
        if clear_this {
            self.clear_key_slot(idx);
        } else if changed {
            self.last_metric_text.remove(&idx);
            self.config_dirty = true;
            self.sync_single_key(idx);
        }
        if test_now {
            self.trigger_key_action(idx);
        }
    }

    // ────────────────────────── PAGE: DECK ──────────────────────────

    fn render_deck_canvas(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        self.render_connection_banner(ui);

        let now = Instant::now();
        for i in 0..KEY_COUNT {
            self.ensure_preview_texture(ctx, i);
        }

        let max_by_w = (ui.available_width() - 120.0) / 6.0;
        let max_by_h = (ui.available_height() - 172.0) / 3.0;
        let tile_size = max_by_w.min(max_by_h).clamp(62.0, 96.0);
        let gap = 11.0;
        let strip_gap = 20.0;
        let bezel_w = tile_size * COLS as f32 + gap * 4.0 + strip_gap + 44.0;
        let bezel_outer_w = bezel_w + 48.0;

        let page_count = self.cfg.active().page_count();
        let active_page = self.cfg.active().active_page_index();
        let mut request_confirm_delete = false;
        let mut perform_delete_page = false;
        let mut copy_layout_target: Option<usize> = None;
        let mut copy_layout_new_page = false;

        // Auto-expire delete confirmation after 4 seconds.
        let is_confirming_delete = match self.delete_page_confirm {
            Some((p, started)) if p == active_page && active_page > 0 && started.elapsed() < Duration::from_secs(4) => {
                ctx.request_repaint_after(Duration::from_millis(200));
                true
            }
            Some(_) => {
                self.delete_page_confirm = None;
                false
            }
            None => false,
        };

        ui.vertical_centered(|ui| {
            ui.add_space(((ui.available_height() - (tile_size * 3.0 + gap * 2.0 + 146.0)) * 0.4).max(4.0));

            // Outer top toolbar aligned with the device bezel: Copy Layout (left) and 2-click Delete Page (right).
            ui.allocate_ui_with_layout(
                Vec2::new(bezel_outer_w, 28.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    let cur_page_name = Self::page_display_name(active_page);
                    let copy_btn = ui.menu_button(
                        RichText::new("Copy Layout").size(12.0).color(TEXT_PRIMARY),
                        |ui| {
                            ui.set_min_width(170.0);
                            ui.label(
                                RichText::new(format!("Copy {cur_page_name} to:"))
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                            );
                            ui.separator();
                            for p in 0..page_count {
                                if p == active_page {
                                    continue;
                                }
                                let target_name = Self::page_display_name(p);
                                if ui
                                    .button(target_name)
                                    .on_hover_text(format!(
                                        "Overwrite all buttons on {} with {cur_page_name}",
                                        Self::page_display_name(p)
                                    ))
                                    .clicked()
                                {
                                    copy_layout_target = Some(p);
                                    ui.close_menu();
                                }
                            }
                            if page_count < config::MAX_PAGES {
                                if page_count > 1 {
                                    ui.separator();
                                }
                                let new_label = format!("+ New Page (Page {})", page_count + 1);
                                if ui
                                    .button(RichText::new(new_label).color(ACCENT))
                                    .on_hover_text(format!(
                                        "Create Page {} and copy all buttons from {cur_page_name}",
                                        page_count + 1
                                    ))
                                    .clicked()
                                {
                                    copy_layout_new_page = true;
                                    ui.close_menu();
                                }
                            }
                        },
                    );
                    copy_btn.response.on_hover_text(format!(
                        "Copy all buttons from {cur_page_name} to another page"
                    ));

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if page_count > 1 && active_page > 0 {
                            let btn_label = if is_confirming_delete {
                                "Confirm Delete"
                            } else {
                                "Delete Page"
                            };
                            let btn_fill = if is_confirming_delete {
                                ERROR
                            } else {
                                Color32::from_rgb(48, 28, 30)
                            };
                            let btn_stroke = if is_confirming_delete {
                                Color32::from_rgb(252, 165, 165)
                            } else {
                                Color32::from_rgb(220, 82, 82)
                            };
                            let btn_fg = if is_confirming_delete {
                                Color32::WHITE
                            } else {
                                Color32::from_rgb(252, 165, 165)
                            };
                            let btn = egui::Button::new(
                                RichText::new(btn_label).size(12.0).strong().color(btn_fg),
                            )
                            .fill(btn_fill)
                            .stroke(Stroke::new(1.2_f32, btn_stroke))
                            .corner_radius(CornerRadius::same(7))
                            .min_size(Vec2::new(if is_confirming_delete { 118.0 } else { 96.0 }, 26.0));
                            let tip = if is_confirming_delete {
                                format!("Click again to permanently delete Page {}", active_page + 1)
                            } else {
                                format!("Delete Page {} (click twice to confirm)", active_page + 1)
                            };
                            if ui.add(btn).on_hover_text(tip).clicked() {
                                if is_confirming_delete {
                                    perform_delete_page = true;
                                } else {
                                    request_confirm_delete = true;
                                }
                            }
                        }
                    });
                },
            );
            ui.add_space(6.0);

            // Neutral graphite matte bezel matching live Elgato Stream Deck window (#2D2D2D canvas).
            egui::Frame::new()
                .fill(Color32::from_rgb(24, 24, 24))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(58, 58, 58)))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::symmetric(24, 18))
                .show(ui, |ui| {
                    ui.set_max_width(bezel_w);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("RYUNIX DECK")
                                .size(11.5)
                                .strong()
                                .color(Color32::from_rgb(142, 142, 142)),
                        );
                    });
                    ui.add_space(12.0);

                    for row in 0..ROWS {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            for col in 0..COLS {
                                if col == 5 {
                                    ui.add_space(strip_gap * 0.5);
                                    let (_, div_r) = ui.allocate_exact_size(
                                        Vec2::new(1.0, tile_size),
                                        Sense::hover(),
                                    );
                                    ui.painter().line_segment(
                                        [
                                            Pos2::new(div_r.rect.center().x, div_r.rect.min.y + 4.0),
                                            Pos2::new(div_r.rect.center().x, div_r.rect.max.y - 4.0),
                                        ],
                                        Stroke::new(1.0_f32, Color32::from_rgb(56, 56, 56)),
                                    );
                                    ui.add_space(strip_gap * 0.5);
                                } else if col > 0 {
                                    ui.add_space(gap);
                                }

                                let idx = row * COLS + col;
                                let is_selected = self.selected_key == idx;
                                let is_lcd = protocol::is_lcd_only(idx);
                                let flashing = self.pressed_flash[idx].is_some_and(|t| {
                                    now.duration_since(t) < Duration::from_millis(240)
                                });

                                let (rect, resp) = ui.allocate_exact_size(
                                    Vec2::splat(tile_size),
                                    Sense::click_and_drag(),
                                );
                                self.key_rects[idx] = rect;
                                if resp.clicked() {
                                    self.selected_key = idx;
                                }
                                if resp.drag_started() {
                                    self.dragging = Some(DragPayload::KeySlot(idx));
                                }

                                let pointer_pos = ctx.input(|i| i.pointer.hover_pos());
                                let is_drop_hover = self.dragging.is_some()
                                    && self.dragging != Some(DragPayload::KeySlot(idx))
                                    && pointer_pos.is_some_and(|p| rect.contains(p));
                                let is_drag_src = self.dragging == Some(DragPayload::KeySlot(idx));

                                let corner = if is_lcd { 7.0 } else { 12.0 };
                                // Pure black recessed keycap housing matching Elgato Stream Deck photo.
                                ui.painter().rect_filled(rect, corner, Color32::BLACK);

                                if let Some(tex) = &self.textures[idx] {
                                    let tint = if is_drag_src {
                                        Color32::from_rgba_unmultiplied(255, 255, 255, 110)
                                    } else {
                                        Color32::WHITE
                                    };
                                    ui.painter().image(
                                        tex.id(),
                                        rect.shrink(3.0),
                                        Rect::from_min_max(
                                            Pos2::new(0.0, 0.0),
                                            Pos2::new(1.0, 1.0),
                                        ),
                                        tint,
                                    );
                                }

                                if is_drop_hover {
                                    ui.painter().rect_filled(
                                        rect,
                                        corner,
                                        Color32::from_rgba_unmultiplied(47, 139, 255, 42),
                                    );
                                }

                                let border_color = if is_drop_hover {
                                    Color32::from_rgb(96, 178, 255)
                                } else if flashing {
                                    SUCCESS
                                } else if is_selected {
                                    ACCENT
                                } else if resp.hovered() {
                                    Color32::from_rgb(102, 102, 102)
                                } else {
                                    Color32::from_rgb(50, 50, 50)
                                };
                                let sw = if is_drop_hover {
                                    3.0_f32
                                } else if is_selected || flashing {
                                    2.5_f32
                                } else {
                                    1.2_f32
                                };
                                ui.painter().rect_stroke(
                                    rect,
                                    corner,
                                    Stroke::new(sw, border_color),
                                    egui::StrokeKind::Inside,
                                );
                            }
                        });
                        if row + 1 < ROWS {
                            ui.add_space(gap);
                        }
                    }
                });

            ui.add_space(10.0);
            let mut switch_page: Option<usize> = None;
            let mut add_page_now = false;
            let pill_h = 26.0_f32;
            let pill_r = 13.0_f32;
            let gap_x = 6.0_f32;
            let page_w = |p: usize| if p == 0 { 58.0_f32 } else { 62.0_f32 };
            let mut bar_w = (0..page_count).map(page_w).sum::<f32>()
                + (page_count.saturating_sub(1)) as f32 * gap_x;
            if page_count < config::MAX_PAGES {
                bar_w += gap_x + pill_h;
            }
            ui.horizontal(|ui| {
                ui.add_space(((ui.available_width() - bar_w) * 0.5).max(0.0));
                ui.spacing_mut().item_spacing.x = gap_x;
                for p in 0..page_count {
                    let is_cur = p == active_page;
                    let label = if p == 0 {
                        "Home".to_string()
                    } else {
                        format!("Page {}", p + 1)
                    };
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::new(page_w(p), pill_h), Sense::click());
                    let fill = if is_cur {
                        ACCENT_SOFT
                    } else if resp.hovered() {
                        Color32::from_rgb(56, 62, 74)
                    } else {
                        BG_CONTROL
                    };
                    let border = if is_cur {
                        ACCENT
                    } else if resp.hovered() {
                        Color32::from_rgb(104, 114, 132)
                    } else {
                        BORDER_HAIRLINE
                    };
                    ui.painter().rect_filled(rect, pill_r, fill);
                    ui.painter().rect_stroke(
                        rect,
                        pill_r,
                        Stroke::new(1.0_f32, border),
                        egui::StrokeKind::Inside,
                    );
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        label,
                        FontId::proportional(11.5),
                        if is_cur || resp.hovered() {
                            TEXT_PRIMARY
                        } else {
                            TEXT_SECONDARY
                        },
                    );
                    if resp.clicked() && !is_cur {
                        switch_page = Some(p);
                    }
                }
                if page_count < config::MAX_PAGES {
                    let (rect, resp) =
                        ui.allocate_exact_size(Vec2::splat(pill_h), Sense::click());
                    let fill = if resp.hovered() {
                        Color32::from_rgb(56, 62, 74)
                    } else {
                        BG_CONTROL
                    };
                    let border = if resp.hovered() {
                        ACCENT
                    } else {
                        BORDER_HAIRLINE
                    };
                    ui.painter().rect_filled(rect, pill_r, fill);
                    ui.painter().rect_stroke(
                        rect,
                        pill_r,
                        Stroke::new(1.0_f32, border),
                        egui::StrokeKind::Inside,
                    );
                    let c = rect.center();
                    let s = Stroke::new(
                        1.7_f32,
                        if resp.hovered() {
                            Color32::WHITE
                        } else {
                            TEXT_PRIMARY
                        },
                    );
                    ui.painter()
                        .line_segment([c + Vec2::new(-4.5, 0.0), c + Vec2::new(4.5, 0.0)], s);
                    ui.painter()
                        .line_segment([c + Vec2::new(0.0, -4.5), c + Vec2::new(0.0, 4.5)], s);
                    if resp
                        .on_hover_text(format!(
                            "Add new page (max {} pages per profile)",
                            config::MAX_PAGES
                        ))
                        .clicked()
                    {
                        add_page_now = true;
                    }
                }
            });
            if request_confirm_delete {
                self.delete_page_confirm = Some((active_page, Instant::now()));
                self.last_event_text = format!(
                    "Click 'Confirm Delete' to permanently remove Page {}",
                    active_page + 1
                );
            } else if perform_delete_page {
                self.remove_active_page();
            } else if let Some(target_page) = copy_layout_target {
                self.copy_page_layout_to(active_page, target_page);
            } else if copy_layout_new_page {
                self.copy_page_layout_to_new_page(active_page);
            } else if let Some(p) = switch_page {
                self.switch_page_by_index(p);
            } else if add_page_now {
                self.add_page_and_toast();
            }
        });
    }

    // ────────────────────────── PAGE: ICONS GALLERY ──────────────────────────

    fn render_icons_page(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        self.render_connection_banner(ui);

        let mut picked: Option<IconId> = None;
        ui_theme::card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(240.0, 28.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui_theme::search_box(ui, &mut self.icon_gallery_search, "Search icons");
                    },
                );
                ui.add_space(12.0);
                ui.label(RichText::new("Pack").size(12.5).color(TEXT_SECONDARY));
                let mut theme_changed = false;
                for th in KeyTheme::ALL {
                    if ui
                        .selectable_value(&mut self.cfg.icon_theme, th, th.label())
                        .changed()
                    {
                        theme_changed = true;
                    }
                }
                if theme_changed {
                    self.save_config();
                    self.last_event_text = format!(
                        "Saved default theme pack: {}",
                        self.cfg.icon_theme.label()
                    );
                }
                if ui
                    .add(ui_theme::primary_button("Apply Theme to Deck"))
                    .on_hover_text("Apply the selected icon pack style across non-gauge buttons (preserves app icons)")
                    .clicked()
                {
                    let th = self.cfg.icon_theme;
                    self.apply_theme_to_deck(th);
                }
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Icons change a button's graphic only — the assigned Action decides what pressing it does. Hover any icon for its usage.",
                )
                .size(11.5)
                .color(TEXT_MUTED),
            );
            ui.add_space(8.0);

            let q = self.icon_gallery_search.trim().to_ascii_lowercase();
            let filtered: Vec<IconId> = IconId::ALL
                .iter()
                .copied()
                .filter(|ic| {
                    q.is_empty()
                        || ic.label().to_ascii_lowercase().contains(&q)
                        || ic.usage().to_ascii_lowercase().contains(&q)
                })
                .collect();

            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(10.0, 10.0);
                    let active_theme = self.cfg.icon_theme;
                    for icon in filtered {
                        let tex_id = self.ensure_theme_icon_texture(ctx, icon, active_theme);
                        let (card_r, resp) =
                            ui.allocate_exact_size(Vec2::new(86.0, 96.0), Sense::click());
                        let tile_r = Rect::from_min_size(card_r.min, Vec2::splat(72.0))
                            .translate(Vec2::new(7.0, 0.0));
                        ui.painter().image(
                            tex_id,
                            tile_r,
                            Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                        ui.painter().rect_stroke(
                            tile_r,
                            12.0,
                            Stroke::new(
                                if resp.hovered() { 2.0_f32 } else { 1.0_f32 },
                                if resp.hovered() { ACCENT } else { BORDER_HOVER },
                            ),
                            egui::StrokeKind::Inside,
                        );
                        ui.painter().text(
                            Pos2::new(card_r.center().x, card_r.max.y - 8.0),
                            egui::Align2::CENTER_CENTER,
                            icon.label(),
                            FontId::proportional(11.0),
                            if resp.hovered() { TEXT_PRIMARY } else { TEXT_SECONDARY },
                        );
                        if resp.clicked() {
                            picked = Some(icon);
                        }
                        resp.on_hover_text(format!("{} — {}", icon.label(), icon.usage()));
                    }
                });
            });
        });

        if let Some(icon) = picked {
            let idx = self.selected_key;
            let theme = self.cfg.icon_theme;
            let (bg, fg) = style_colors(icon, theme);
            let k = &mut self.cfg.active_mut().active_keys_mut()[idx];
            k.icon_id = Some(icon);
            k.icon_path = None;
            k.theme = theme;
            k.style = if theme == KeyTheme::NeonFrame {
                KeyStyle::Framed
            } else {
                KeyStyle::Standard
            };
            k.bg_color = bg;
            k.fg_color = fg;
            k.show_border = false;
            self.config_dirty = true;
            self.sync_single_key(idx);
            self.last_event_text = format!(
                "Applied '{}' ({}) to Key {}",
                icon.label(),
                theme.label(),
                idx + 1
            );
            self.page = Page::Deck;
        }
    }

    // ────────────────────────── PAGE: WALLPAPER ──────────────────────────

    fn render_wallpaper_page(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            self.render_connection_banner(ui);

            ui_theme::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Screen Background Preview (854×480)")
                            .size(13.5)
                            .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.checkbox(&mut self.wallpaper_show_grid, "Show key overlay");
                    });
                });
                ui.add_space(10.0);

                let prev_w = ui.available_width().min(620.0);
                let prev_h = prev_w * (LOGO_HEIGHT as f32 / LOGO_WIDTH as f32);
                let (rect, _) = ui.allocate_exact_size(Vec2::new(prev_w, prev_h), Sense::hover());

                let wc = self.cfg.wallpaper_color;
                ui.painter()
                    .rect_filled(rect, 10.0, Color32::from_rgb(wc[0], wc[1], wc[2]));
                if let Some(tex) = &self.wallpaper_preview_tex {
                    ui.painter().image(
                        tex.id(),
                        rect,
                        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                if self.wallpaper_show_grid {
                    let cell_w = rect.width() / 6.35;
                    let cell_h = rect.height() / 3.35;
                    let gap_x = (rect.width() - cell_w * 6.0) / 7.0;
                    let gap_y = (rect.height() - cell_h * 3.0) / 4.0;
                    for r in 0..3 {
                        for c in 0..6 {
                            let x = rect.min.x + gap_x + c as f32 * (cell_w + gap_x);
                            let y = rect.min.y + gap_y + r as f32 * (cell_h + gap_y);
                            let k = Rect::from_min_size(Pos2::new(x, y), Vec2::new(cell_w, cell_h));
                            ui.painter().rect_stroke(
                                k,
                                5.0,
                                Stroke::new(
                                    1.0_f32,
                                    Color32::from_rgba_unmultiplied(236, 239, 244, 70),
                                ),
                                egui::StrokeKind::Inside,
                            );
                        }
                    }
                }
                ui.painter().rect_stroke(
                    rect,
                    10.0,
                    Stroke::new(1.0_f32, BORDER_HOVER),
                    egui::StrokeKind::Inside,
                );

                ui.add_space(12.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Solid Color").size(12.5));
                    if ui
                        .color_edit_button_srgb(&mut self.cfg.wallpaper_color)
                        .changed()
                    {
                        self.config_dirty = true;
                        self.wallpaper_preview_tex = None;
                        self.wallpaper_image_path = None;
                    }
                    for (name, rgb) in [
                        ("Pure Black", [0u8, 0, 0]),
                        ("Charcoal", [13, 15, 19]),
                        ("Slate", [24, 30, 42]),
                        ("Plum", [28, 22, 38]),
                        ("Forest", [16, 32, 28]),
                    ] {
                        let c = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                        if ui
                            .add(
                                egui::Button::new(RichText::new(name).size(11.5))
                                    .fill(c)
                                    .stroke(Stroke::new(1.0_f32, BORDER_HOVER)),
                            )
                            .clicked()
                        {
                            self.cfg.wallpaper_color = rgb;
                            self.wallpaper_preview_tex = None;
                            self.wallpaper_image_path = None;
                            self.config_dirty = true;
                        }
                    }
                });

                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Choose Image…").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Images", &["png", "jpg", "jpeg", "webp", "bmp"])
                            .pick_file()
                        {
                            self.load_wallpaper_preview(ctx, &path);
                        }
                    }
                    if let Some(path) = self.wallpaper_image_path.clone() {
                        if ui
                            .add_enabled(
                                self.connected && !self.wallpaper_busy,
                                ui_theme::primary_button("Upload Selected Image"),
                            )
                            .clicked()
                        {
                            self.send_image_wallpaper(&path);
                        }
                        if ui.button("Clear Image").clicked() {
                            self.wallpaper_image_path = None;
                            self.wallpaper_preview_tex = None;
                        }
                    }
                });

                if let Some((sent, total)) = self.wallpaper_progress {
                    ui.add_space(10.0);
                    let frac = if total > 0 {
                        sent as f32 / total as f32
                    } else {
                        0.0
                    };
                    ui.add(
                        egui::ProgressBar::new(frac)
                            .text(format!("Uploading {sent}/{total} packets…")),
                    );
                }

                ui.add_space(10.0);
                ui.label(
                    RichText::new(
                        "Caution: LOG writes directly to device flash (854×480 BGR888, fixed 270° SDK orientation). Not yet live-verified on pv0 firmware; do not unplug during upload.",
                    )
                    .size(11.5)
                    .color(WARNING),
                );
            });
        });
    }

    // ────────────────────────── PAGE: PROFILES ──────────────────────────

    fn render_profiles_page(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            self.render_connection_banner(ui);

            ui_theme::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Create Profile").size(13.5).strong());
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.new_profile_name)
                            .hint_text("Profile name (e.g. Streaming, Coding)")
                            .desired_width(280.0),
                    );
                    if ui.add(ui_theme::primary_button("+ Add Profile")).clicked() {
                        let name = self.new_profile_name.trim().to_string();
                        if !name.is_empty() {
                            self.cfg.profiles.push(Profile::new(name));
                            self.cfg.active_profile = self.cfg.profiles.len() - 1;
                            self.new_profile_name.clear();
                            self.toggle_cursor = [0; KEY_COUNT];
                            self.dirty_preview = [true; KEY_COUNT];
                            self.save_config();
                            if self.connected {
                                self.sync_all_keys();
                            }
                        }
                    }
                });
            });

            ui.add_space(12.0);

            let profile_count = self.cfg.profiles.len();
            let mut action_switch = None;
            let mut action_duplicate = None;
            let mut action_delete = None;

            for i in 0..profile_count {
                let is_active = i == self.cfg.active_profile;
                let name = self.cfg.profiles[i].name.clone();
                let page_count = self.cfg.profiles[i].page_count();
                let assigned = self.cfg.profiles[i].configured_button_count();

                ui_theme::card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        if self.renaming_profile == Some(i) {
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.rename_profile_buf)
                                    .desired_width(200.0),
                            );
                            if ui.button("Save").clicked()
                                || (resp.lost_focus()
                                    && ui.input(|inp| inp.key_pressed(egui::Key::Enter)))
                            {
                                let new_name = self.rename_profile_buf.trim().to_string();
                                if !new_name.is_empty() {
                                    self.cfg.profiles[i].name = new_name;
                                    self.save_config();
                                }
                                self.renaming_profile = None;
                            }
                            if ui.button("Cancel").clicked() {
                                self.renaming_profile = None;
                            }
                        } else {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&name)
                                            .size(14.0)
                                            .strong()
                                            .color(TEXT_PRIMARY),
                                    );
                                    if is_active {
                                        egui::Frame::new()
                                            .fill(ACCENT_SOFT)
                                            .stroke(Stroke::new(1.0_f32, ACCENT))
                                            .corner_radius(CornerRadius::same(10))
                                            .inner_margin(Margin::symmetric(8, 2))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    RichText::new("Active")
                                                        .size(10.5)
                                                        .color(ACCENT),
                                                );
                                            });
                                    }
                                });
                                ui.label(
                                    RichText::new(if page_count > 1 {
                                        format!("{assigned} / {} buttons configured · {page_count} pages", page_count * 15)
                                    } else {
                                        format!("{assigned} / 15 buttons configured")
                                    })
                                    .size(11.5)
                                    .color(TEXT_MUTED),
                                );
                            });
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if profile_count > 1 && ui.button("Delete").clicked() {
                                action_delete = Some(i);
                            }
                            if ui.button("Duplicate").clicked() {
                                action_duplicate = Some(i);
                            }
                            if ui.button("Rename").clicked() {
                                self.renaming_profile = Some(i);
                                self.rename_profile_buf = name;
                            }
                            if !is_active && ui.add(ui_theme::primary_button("Activate")).clicked()
                            {
                                action_switch = Some(i);
                            }
                        });
                    });
                });
                ui.add_space(8.0);
            }

            if let Some(i) = action_switch {
                self.switch_profile_by_index(i);
            }
            if let Some(i) = action_duplicate {
                let mut copy = self.cfg.profiles[i].clone();
                copy.name = format!("{} Copy", copy.name);
                self.cfg.profiles.push(copy);
                self.save_config();
            }
            if let Some(i) = action_delete {
                self.cfg.profiles.remove(i);
                if self.cfg.active_profile >= self.cfg.profiles.len() {
                    self.cfg.active_profile = self.cfg.profiles.len() - 1;
                }
                self.toggle_cursor = [0; KEY_COUNT];
                self.dirty_preview = [true; KEY_COUNT];
                self.save_config();
                if self.connected {
                    self.sync_all_keys();
                }
            }
        });
    }

    // ────────────────────────── PAGE: SETTINGS ──────────────────────────

    fn render_settings_page(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            self.render_connection_banner(ui);

            ui_theme::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Display & Hardware Format").size(13.5).strong());
                ui.add_space(10.0);

                egui::Grid::new("settings_display_grid")
                    .num_columns(2)
                    .spacing([24.0, 12.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Key Orientation").size(12.5).color(TEXT_SECONDARY));
                        ui.horizontal(|ui| {
                            for deg in [0u16, 90, 180, 270] {
                                if ui
                                    .selectable_value(
                                        &mut self.cfg.rotation_deg,
                                        deg,
                                        format!("{deg}°"),
                                    )
                                    .changed()
                                {
                                    self.save_config();
                                    if self.connected {
                                        self.sync_all_keys();
                                    }
                                }
                            }
                            ui.label(RichText::new("XD100 default: 270°").size(11.0).color(TEXT_MUTED));
                        });
                        ui.end_row();

                        ui.label(RichText::new("Main Key Size (px)").size(12.5).color(TEXT_SECONDARY));
                        ui.horizontal(|ui| {
                            for sz in [85u32, 96, 100, 112] {
                                if ui
                                    .selectable_value(
                                        &mut self.cfg.key_size_px,
                                        sz,
                                        format!("{sz}×{sz}"),
                                    )
                                    .changed()
                                {
                                    self.save_config();
                                    if self.connected {
                                        self.sync_all_keys();
                                    }
                                }
                            }
                            ui.label(RichText::new("SDK default: 85×85").size(11.0).color(TEXT_MUTED));
                        });
                        ui.end_row();

                        ui.label(RichText::new("Side LCD Size (px)").size(12.5).color(TEXT_SECONDARY));
                        ui.horizontal(|ui| {
                            for sz in [80u32, 85, 96] {
                                if ui
                                    .selectable_value(
                                        &mut self.cfg.second_screen_size_px,
                                        sz,
                                        format!("{sz}×{sz}"),
                                    )
                                    .changed()
                                {
                                    self.save_config();
                                    if self.connected {
                                        self.sync_all_keys();
                                    }
                                }
                            }
                            ui.label(RichText::new("SDK default: 80×80").size(11.0).color(TEXT_MUTED));
                        });
                        ui.end_row();

                        ui.label(RichText::new("Brightness").size(12.5).color(TEXT_SECONDARY));
                        let mut br = self.cfg.brightness;
                        if ui
                            .add(egui::Slider::new(&mut br, 0..=100).suffix("%"))
                            .changed()
                        {
                            self.cfg.brightness = br;
                            self.config_dirty = true;
                            self.device.send(DeviceCommand::SetBrightness(br));
                        }
                        ui.end_row();

                        ui.label(RichText::new("Auto-sleep Idle").size(12.5).color(TEXT_SECONDARY));
                        ui.horizontal(|ui| {
                            let mut mins = self.cfg.idle_sleep_mins;
                            if ui
                                .add(egui::DragValue::new(&mut mins).range(0..=120).suffix(" min"))
                                .changed()
                            {
                                self.cfg.idle_sleep_mins = mins;
                                self.config_dirty = true;
                            }
                            ui.label(
                                RichText::new("0 disables auto-sleep · wakes on any keypress")
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                            );
                        });
                        ui.end_row();

                        ui.label(RichText::new("Press Debounce").size(12.5).color(TEXT_SECONDARY));
                        ui.horizontal(|ui| {
                            let mut ms = self.cfg.press_debounce_ms;
                            if ui
                                .add(
                                    egui::DragValue::new(&mut ms)
                                        .range(0..=500)
                                        .speed(5)
                                        .suffix(" ms"),
                                )
                                .changed()
                            {
                                self.cfg.press_debounce_ms = ms;
                                self.config_dirty = true;
                            }
                            ui.label(
                                RichText::new(
                                    "0 disables · ignores rapid repeat chatter within cooldown (50 ms default)",
                                )
                                .size(11.0)
                                .color(TEXT_MUTED),
                            );
                        });
                        ui.end_row();
                    });
            });

            ui.add_space(12.0);

            ui_theme::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Background & Startup").size(13.5).strong());
                ui.add_space(8.0);
                if ui
                    .checkbox(
                        &mut self.cfg.close_to_tray,
                        "Keep running in system tray when window is closed (XD100 stays active)",
                    )
                    .changed()
                {
                    self.save_config();
                }
                ui.add_space(4.0);
                if ui
                    .checkbox(
                        &mut self.cfg.start_with_windows,
                        "Start automatically with Windows",
                    )
                    .changed()
                {
                    match tray::set_autostart(self.cfg.start_with_windows, self.cfg.start_minimized)
                    {
                        Ok(()) => {
                            self.save_config();
                            self.last_event_text = if self.cfg.start_with_windows {
                                "Enabled Start with Windows".into()
                            } else {
                                "Disabled Start with Windows".into()
                            };
                        }
                        Err(e) => {
                            self.cfg.start_with_windows = !self.cfg.start_with_windows;
                            self.last_event_text = format!("Autostart error: {e}");
                        }
                    }
                }
                ui.add_space(4.0);
                if ui
                    .add_enabled(
                        self.cfg.start_with_windows,
                        egui::Checkbox::new(
                            &mut self.cfg.start_minimized,
                            "Start minimized to system tray on login",
                        ),
                    )
                    .changed()
                {
                    let _ = tray::set_autostart(true, self.cfg.start_minimized);
                    self.save_config();
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "To exit completely, right-click the Ryunix Deck tray icon → Quit.",
                    )
                    .size(11.0)
                    .color(TEXT_MUTED),
                );
            });

            ui.add_space(12.0);

            ui_theme::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new("USB HID Diagnostics").size(13.5).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Copy Diagnostics").clicked() {
                            ctx.copy_text(self.diagnostics.summary_text());
                            self.last_event_text = "Copied USB HID diagnostics to clipboard".into();
                        }
                    });
                });
                ui.add_space(10.0);

                let d = &self.diagnostics;
                egui::Grid::new("settings_diag_grid")
                    .num_columns(2)
                    .spacing([24.0, 8.0])
                    .show(ui, |ui| {
                        diag_row(
                            ui,
                            "Connection",
                            if self.connected {
                                "Connected"
                            } else if d.found {
                                "Detected, init write failed"
                            } else {
                                "Not detected"
                            },
                            if self.connected { SUCCESS } else { ERROR },
                        );
                        diag_row(
                            ui,
                            "Device ID",
                            &format!("VID:{VID:04X}  PID:{PID:04X}"),
                            TEXT_PRIMARY,
                        );
                        diag_row(
                            ui,
                            "Usage Page / ID",
                            &format!("0x{:04X} / 0x{:04X}", d.usage_page, d.usage),
                            TEXT_PRIMARY,
                        );
                        diag_row(
                            ui,
                            "Protocol",
                            &format!("pv{} (KeyDown only)", d.protocol_version),
                            TEXT_PRIMARY,
                        );
                        diag_row(
                            ui,
                            "Serial / Product",
                            &format!(
                                "{} / {}",
                                if d.serial.is_empty() { "—" } else { &d.serial },
                                if d.product.is_empty() { "—" } else { &d.product }
                            ),
                            TEXT_PRIMARY,
                        );
                        diag_row(
                            ui,
                            "HID Path",
                            if d.path.is_empty() { "—" } else { &d.path },
                            TEXT_MUTED,
                        );
                        diag_row(
                            ui,
                            "Last Error",
                            if d.last_error.is_empty() {
                                "None"
                            } else {
                                &d.last_error
                            },
                            if d.last_error.is_empty() {
                                TEXT_MUTED
                            } else {
                                ERROR
                            },
                        );
                    });
            });

            ui.add_space(12.0);

            ui_theme::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Configuration Storage").size(13.5).strong());
                ui.add_space(6.0);
                ui.label(
                    RichText::new(AppConfig::path().display().to_string())
                        .size(12.0)
                        .monospace()
                        .color(TEXT_SECONDARY),
                );
            });
        });
    }
}

fn diag_row(ui: &mut egui::Ui, label: &str, value: &str, color: Color32) {
    ui.label(RichText::new(label).size(12.0).color(TEXT_SECONDARY));
    ui.label(RichText::new(value).size(12.0).monospace().color(color));
    ui.end_row();
}

fn render_action_inspector(
    ui: &mut egui::Ui,
    key: &mut KeyConfig,
    profile_names: &[String],
    sys_snap: &sysmon::SystemSnapshot,
) -> (bool, Option<String>, bool) {
    let mut changed = false;
    let mut status_msg: Option<String> = None;
    let mut open_app_picker = false;

    let current_kind = key.action.kind_name();
    ui.horizontal(|ui| {
        ui.label(RichText::new("Action").size(12.0).color(TEXT_SECONDARY));
        egui::ComboBox::from_id_salt("action_type")
            .selected_text(current_kind)
            .width(155.0)
            .show_ui(ui, |ui| {
                let choices = [
                    ("None", Action::None),
                    ("System Monitor", Action::SystemMonitor { metric: SysMetric::Cpu }),
                    ("Open App", Action::OpenApp { path: String::new(), args: String::new() }),
                    ("Sleep PC", Action::SleepPc),
                    ("Shutdown PC", Action::ShutdownPc),
                    ("Hotkey", Action::Hotkey { ctrl: true, alt: false, shift: false, win: false, key: "C".into() }),
                    ("Media Key", Action::MediaKey { kind: MediaKind::PlayPause }),
                    ("Audio Output", Action::SwitchAudioOutput),
                    ("Mouse Event", Action::Mouse { kind: MouseKind::LeftClick }),
                    ("Open URL", Action::OpenUrl { url: "https://".into() }),
                    ("Run Command", Action::RunCommand { command: String::new() }),
                    ("Type Text", Action::TypeText { text: String::new() }),
                    ("Switch Profile", Action::SwitchProfile { profile: profile_names.first().cloned().unwrap_or_default() }),
                    ("Device Control", Action::DeviceControl { kind: DeviceControlKind::NextProfile }),
                    ("Multi Action", Action::MultiAction { steps: Vec::new() }),
                    ("Action Cycle", Action::ToggleAction { actions: Vec::new() }),
                ];
                for (label, proto) in choices {
                    if ui.selectable_label(current_kind == label, label).clicked()
                        && current_kind != label
                    {
                        if let Action::SystemMonitor { metric } = proto {
                            key.style = KeyStyle::RingGauge;
                            key.fg_color = metric.default_accent();
                            key.bg_color = [0, 0, 0];
                            key.icon_id = None;
                            key.icon_path = None;
                            key.label = metric.short_header().into();
                        } else if matches!(proto, Action::OpenApp { ref path, .. } if path.is_empty()) {
                            open_app_picker = true;
                        }
                        key.action = proto;
                        changed = true;
                    }
                }
            });
    });

    if !matches!(key.action, Action::SystemMonitor { .. }) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Press").size(12.0).color(TEXT_SECONDARY));
            egui::ComboBox::from_id_salt("press_activation_mode")
                .selected_text(key.activation_mode.label())
                .width(155.0)
                .show_ui(ui, |ui| {
                    for mode in PressActivationMode::ALL {
                        if ui
                            .selectable_value(&mut key.activation_mode, mode, mode.label())
                            .changed()
                        {
                            changed = true;
                        }
                    }
                });
        });
        if key.activation_mode != PressActivationMode::Instant {
            let hint = if matches!(key.action, Action::OpenApp { .. }) {
                "Applies on first launch when closed; 1 press once app is open"
            } else {
                "Tap consecutively within 650 ms to trigger"
            };
            ui.label(RichText::new(hint).size(10.5).color(TEXT_MUTED));
        }
    }

    ui.add_space(6.0);
    match &mut key.action {
        Action::None => {
            ui.label(
                RichText::new("Drag any action onto a key, drop an .exe/.lnk file, or drag a key outside to clear.")
                    .size(11.0)
                    .color(TEXT_MUTED),
            );
        }
        Action::SwitchAudioOutput => {
            ui.label(
                RichText::new("Cycles through all active Windows playback devices (1 → 2 → … → 1).")
                    .size(11.0)
                    .color(TEXT_MUTED),
            );
        }
        Action::SleepPc => {
            ui.label(
                RichText::new("Puts this Windows PC to sleep (suspend).")
                    .size(11.0)
                    .color(TEXT_MUTED),
            );
        }
        Action::ShutdownPc => {
            ui.label(
                RichText::new("Shuts down this Windows PC immediately. Tip: use Double/Triple Press above to prevent accidental taps.")
                    .size(11.0)
                    .color(TEXT_MUTED),
            );
        }
        Action::SystemMonitor { metric } => {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("sysmon_metric_pick")
                    .selected_text(metric.label())
                    .width(145.0)
                    .show_ui(ui, |ui| {
                        for m in SysMetric::ALL {
                            if ui.selectable_value(metric, m, m.label()).changed() {
                                key.fg_color = m.default_accent();
                                key.label = m.short_header().into();
                                changed = true;
                            }
                        }
                    });
                let (_, val, _) = sys_snap.format_metric(*metric);
                ui.label(
                    RichText::new(format!("Live: {val}"))
                        .size(11.5)
                        .color(SUCCESS),
                );
            });
            ui.label(
                RichText::new(metric.description())
                    .size(10.5)
                    .color(TEXT_MUTED),
            );
        }
        Action::Hotkey { ctrl, alt, shift, win, key: key_name } => {
            ui.horizontal(|ui| {
                changed |= ui.checkbox(ctrl, "Ctrl").changed();
                changed |= ui.checkbox(alt, "Alt").changed();
                changed |= ui.checkbox(shift, "Shift").changed();
                changed |= ui.checkbox(win, "Win").changed();
            });
            ui.horizontal(|ui| {
                ui.label("Key");
                changed |= ui.add(egui::TextEdit::singleline(key_name).desired_width(110.0)).changed();
            });
        }
        Action::MediaKey { kind } => {
            egui::ComboBox::from_id_salt("media_kind")
                .selected_text(kind.label())
                .width(180.0)
                .show_ui(ui, |ui| {
                    for m in MediaKind::ALL {
                        if ui.selectable_value(kind, m, m.label()).changed() {
                            changed = true;
                        }
                    }
                });
        }
        Action::Mouse { kind } => {
            egui::ComboBox::from_id_salt("mouse_kind")
                .selected_text(kind.label())
                .width(180.0)
                .show_ui(ui, |ui| {
                    for m in MouseKind::ALL {
                        if ui.selectable_value(kind, m, m.label()).changed() {
                            changed = true;
                        }
                    }
                });
        }
        Action::OpenApp { path, args } => {
            let mut extract_now = false;
            let field_w = ui.available_width().clamp(180.0, 260.0);
            changed |= ui
                .add(egui::TextEdit::singleline(path).hint_text("Path or chrome.exe").desired_width(field_w))
                .changed();
            ui.horizontal(|ui| {
                if ui
                    .small_button("Apps")
                    .on_hover_text("Pick from installed PC apps")
                    .clicked()
                {
                    open_app_picker = true;
                }
                if ui.small_button("Browse").clicked() {
                    if let Some(f) = rfd::FileDialog::new()
                        .add_filter(
                            "Apps & Shortcuts",
                            &["exe", "lnk", "bat", "cmd", "url", "msc", "appref-ms"],
                        )
                        .add_filter("All Files", &["*"])
                        .pick_file()
                    {
                        *path = f.to_string_lossy().to_string();
                        extract_now = true;
                        changed = true;
                    }
                }
                if ui
                    .small_button("App Icon")
                    .on_hover_text("Extract and apply this app's icon to the key")
                    .clicked()
                {
                    extract_now = true;
                }
            });
            if extract_now && !path.trim().is_empty() {
                match app_icon::extract_app_icon_png(path) {
                    Ok(png) => {
                        key.style = KeyStyle::Standard;
                        key.theme = KeyTheme::MinimalDark;
                        key.bg_color = [0, 0, 0];
                        key.fg_color = [244, 246, 250];
                        key.show_border = false;
                        key.icon_path = Some(png.to_string_lossy().to_string());
                        key.icon_id = None;
                        key.icon_fit = IconFit::Contain;
                        key.label.clear();
                        status_msg = Some(format!(
                            "Extracted app icon for {}",
                            app_icon::short_app_label(path)
                        ));
                        changed = true;
                    }
                    Err(e) => {
                        status_msg = Some(format!("Icon extract failed: {e}"));
                    }
                }
            }
            changed |= ui
                .add(egui::TextEdit::singleline(args).hint_text("Arguments (optional)").desired_width(215.0))
                .changed();
        }
        Action::OpenUrl { url } => {
            changed |= ui
                .add(egui::TextEdit::singleline(url).hint_text("https://...").desired_width(195.0))
                .changed();
        }
        Action::RunCommand { command } => {
            changed |= ui
                .add(egui::TextEdit::singleline(command).hint_text("cmd /C ...").desired_width(195.0))
                .changed();
        }
        Action::TypeText { text } => {
            changed |= ui
                .add(egui::TextEdit::multiline(text).desired_rows(2).desired_width(195.0))
                .changed();
        }
        Action::SwitchProfile { profile } => {
            egui::ComboBox::from_id_salt("target_profile")
                .selected_text(profile.as_str())
                .width(180.0)
                .show_ui(ui, |ui| {
                    for p in profile_names {
                        if ui.selectable_value(profile, p.clone(), p).changed() {
                            changed = true;
                        }
                    }
                });
        }
        Action::DeviceControl { kind } => {
            egui::ComboBox::from_id_salt("dev_ctrl_kind")
                .selected_text(kind.label())
                .width(180.0)
                .show_ui(ui, |ui| {
                    for d in DeviceControlKind::ALL_PRESETS {
                        if ui.selectable_value(kind, d, d.label()).changed() {
                            changed = true;
                        }
                    }
                });
            if let DeviceControlKind::BrightnessSet(pct) = kind {
                changed |= ui.add(egui::Slider::new(pct, 0..=100).suffix("%")).changed();
            }
        }
        Action::MultiAction { steps } => {
            let mut remove_idx = None;
            for (si, step) in steps.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("{}.", si + 1));
                    changed |= render_simple_action_editor(ui, ("multi_step", si), &mut step.action, profile_names);
                    changed |= ui.add(egui::DragValue::new(&mut step.delay_ms).range(0..=10_000).suffix("ms")).changed();
                    if ui.small_button("×").clicked() {
                        remove_idx = Some(si);
                    }
                });
            }
            if let Some(ri) = remove_idx {
                steps.remove(ri);
                changed = true;
            }
            if ui.small_button("+ Add Step").clicked() {
                steps.push(MultiStep {
                    action: Action::Hotkey { ctrl: false, alt: false, shift: false, win: false, key: "Enter".into() },
                    delay_ms: 100,
                });
                changed = true;
            }
        }
        Action::ToggleAction { actions } => {
            let mut remove_idx = None;
            for (ai, act) in actions.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(format!("{}.", ai + 1));
                    changed |= render_simple_action_editor(ui, ("toggle_act", ai), act, profile_names);
                    if ui.small_button("×").clicked() {
                        remove_idx = Some(ai);
                    }
                });
            }
            if let Some(ri) = remove_idx {
                actions.remove(ri);
                changed = true;
            }
            if ui.small_button("+ Add State").clicked() {
                actions.push(Action::MediaKey { kind: MediaKind::PlayPause });
                changed = true;
            }
        }
    }
    (changed, status_msg, open_app_picker)
}

fn render_simple_action_editor(
    ui: &mut egui::Ui,
    id_salt: (&str, usize),
    action: &mut Action,
    profile_names: &[String],
) -> bool {
    let mut changed = false;
    let current = action.kind_name();
    egui::ComboBox::from_id_salt(id_salt)
        .selected_text(current)
        .width(96.0)
        .show_ui(ui, |ui| {
            let opts = [
                ("Hotkey", Action::Hotkey { ctrl: false, alt: false, shift: false, win: false, key: "Enter".into() }),
                ("Media Key", Action::MediaKey { kind: MediaKind::PlayPause }),
                ("Audio Output", Action::SwitchAudioOutput),
                ("Mouse Event", Action::Mouse { kind: MouseKind::LeftClick }),
                ("Type Text", Action::TypeText { text: String::new() }),
                ("Open URL", Action::OpenUrl { url: "https://".into() }),
                ("Run Command", Action::RunCommand { command: String::new() }),
                ("Sleep PC", Action::SleepPc),
                ("Shutdown PC", Action::ShutdownPc),
                ("Switch Profile", Action::SwitchProfile { profile: profile_names.first().cloned().unwrap_or_default() }),
                ("Device Control", Action::DeviceControl { kind: DeviceControlKind::NextProfile }),
            ];
            for (lbl, proto) in opts {
                if ui.selectable_label(current == lbl, lbl).clicked() && current != lbl {
                    *action = proto;
                    changed = true;
                }
            }
        });
    match action {
        Action::Hotkey { key, .. } => {
            changed |= ui.add(egui::TextEdit::singleline(key).desired_width(52.0)).changed();
        }
        Action::TypeText { text } => {
            changed |= ui.add(egui::TextEdit::singleline(text).desired_width(60.0)).changed();
        }
        Action::OpenUrl { url } => {
            changed |= ui.add(egui::TextEdit::singleline(url).desired_width(60.0)).changed();
        }
        Action::RunCommand { command } => {
            changed |= ui.add(egui::TextEdit::singleline(command).desired_width(60.0)).changed();
        }
        Action::SwitchProfile { profile } => {
            changed |= ui.add(egui::TextEdit::singleline(profile).desired_width(60.0)).changed();
        }
        Action::MediaKey { kind } => {
            if ui.small_button(kind.label()).clicked() {
                let pos = MediaKind::ALL.iter().position(|m| m == kind).unwrap_or(0);
                *kind = MediaKind::ALL[(pos + 1) % MediaKind::ALL.len()];
                changed = true;
            }
        }
        Action::Mouse { kind } => {
            if ui.small_button(kind.label()).clicked() {
                let pos = MouseKind::ALL.iter().position(|m| m == kind).unwrap_or(0);
                *kind = MouseKind::ALL[(pos + 1) % MouseKind::ALL.len()];
                changed = true;
            }
        }
        Action::DeviceControl { kind } => {
            if ui.small_button(kind.label()).clicked() {
                let pos = DeviceControlKind::ALL_PRESETS
                    .iter()
                    .position(|d| d == kind)
                    .unwrap_or(0);
                *kind = DeviceControlKind::ALL_PRESETS
                    [(pos + 1) % DeviceControlKind::ALL_PRESETS.len()];
                changed = true;
            }
        }
        _ => {}
    }
    changed
}

fn is_key_empty(key: &KeyConfig) -> bool {
    matches!(key.action, Action::None)
        && key.label.is_empty()
        && key.icon_id.is_none()
        && key.icon_path.is_none()
}

impl RyunixApp {
    fn process_active_drag(&mut self, ctx: &egui::Context) {
        let Some(payload) = self.dragging else { return };
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.dragging = None;
            return;
        }
        let pointer = ctx.input(|i| i.pointer.hover_pos().or(i.pointer.latest_pos()));
        let drop_target = pointer
            .and_then(|pos| self.key_rects.iter().position(|r| r.contains(pos)));
        // Clear when dropped outside the entire key grid (never inside inter-key gaps),
        // while ignoring focus loss (pointer == None) and already-empty slots.
        let grid_rect = self
            .key_rects
            .iter()
            .copied()
            .filter(|r| r.is_positive())
            .reduce(|a, b| a.union(b));
        let outside_grid = grid_rect.is_some_and(|g| pointer.is_some_and(|pos| !g.contains(pos)));
        let will_clear = match payload {
            DragPayload::KeySlot(src_idx) => {
                drop_target.is_none()
                    && outside_grid
                    && !is_key_empty(&self.cfg.active().active_keys()[src_idx])
            }
            DragPayload::CatalogItem(_) | DragPayload::CustomShortcut(_) => false,
        };

        // Draw floating ghost preview under cursor while dragging.
        if let Some(pos) = pointer {
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                egui::Id::new("drag_ghost_layer"),
            ));
            let ghost = Rect::from_center_size(pos, Vec2::splat(64.0));
            let ghost_fill = if will_clear {
                Color32::from_rgba_unmultiplied(64, 20, 22, 232)
            } else {
                Color32::from_rgba_unmultiplied(18, 22, 28, 225)
            };
            let ghost_border = if will_clear { ERROR } else { ACCENT };
            painter.rect_filled(ghost, 10.0, ghost_fill);
            painter.rect_stroke(
                ghost,
                10.0,
                Stroke::new(2.0_f32, ghost_border),
                egui::StrokeKind::Inside,
            );
            match payload {
                DragPayload::KeySlot(src) => {
                    if let Some(tex) = &self.textures[src] {
                        let alpha = if will_clear { 130 } else { 220 };
                        painter.image(
                            tex.id(),
                            ghost.shrink(4.0),
                            Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                            Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
                        );
                    }
                    if will_clear {
                        painter.text(
                            Pos2::new(ghost.center().x, ghost.max.y + 10.0),
                            egui::Align2::CENTER_CENTER,
                            "Drop to clear",
                            FontId::proportional(10.5),
                            ERROR,
                        );
                    }
                }
                DragPayload::CatalogItem(ii) => {
                    let items = action_catalog();
                    if let Some(item) = items.get(ii) {
                        let tex_id = self.ensure_icon_texture(ctx, item.icon);
                        let fg = item.default_accent.unwrap_or([240, 244, 248]);
                        painter.image(
                            tex_id,
                            ghost.shrink(16.0).translate(Vec2::new(0.0, -5.0)),
                            Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                            Color32::from_rgb(fg[0], fg[1], fg[2]),
                        );
                        painter.text(
                            Pos2::new(ghost.center().x, ghost.max.y - 10.0),
                            egui::Align2::CENTER_CENTER,
                            item.name,
                            FontId::proportional(9.5),
                            TEXT_PRIMARY,
                        );
                    }
                }
                DragPayload::CustomShortcut(ci) => {
                    if let Some(sc) = self.cfg.custom_shortcuts.get(ci).cloned() {
                        let tex_id = self.ensure_icon_texture(ctx, sc.icon);
                        painter.image(
                            tex_id,
                            ghost.shrink(16.0).translate(Vec2::new(0.0, -5.0)),
                            Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
                            Color32::from_rgb(240, 244, 248),
                        );
                        painter.text(
                            Pos2::new(ghost.center().x, ghost.max.y - 10.0),
                            egui::Align2::CENTER_CENTER,
                            &sc.name,
                            FontId::proportional(9.5),
                            TEXT_PRIMARY,
                        );
                    }
                }
            }
        }

        if ctx.input(|i| i.pointer.any_released()) {
            // Clear drag state first so modal file pickers (Open App) never leave a stuck ghost.
            self.dragging = None;
            if let Some(target_idx) = drop_target {
                match payload {
                    DragPayload::CatalogItem(ii) => {
                        let items = action_catalog();
                        if let Some(item) = items.get(ii) {
                            self.apply_catalog_item_to_key(item, target_idx);
                        }
                    }
                    DragPayload::CustomShortcut(ci) => {
                        self.apply_custom_shortcut_to_key(ci, target_idx);
                    }
                    DragPayload::KeySlot(src_idx) => {
                        if src_idx != target_idx {
                            self.swap_keys(src_idx, target_idx);
                        }
                    }
                }
            } else if will_clear {
                if let DragPayload::KeySlot(src_idx) = payload {
                    self.clear_key_slot(src_idx);
                }
            }
        }
    }
}

impl eframe::App for RyunixApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_tray(ctx);

        if self.startup_hide_frames > 0 {
            self.startup_hide_frames -= 1;
            if self.startup_hide_frames == 0 {
                if self.window_hidden.load(Ordering::Relaxed) {
                    tray::finish_hidden_startup(self.main_hwnd);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                }
            } else {
                ctx.request_repaint();
            }
        }

        if ctx.input(|i| i.viewport().close_requested())
            && self.cfg.close_to_tray
            && !self.really_quit
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.window_hidden.store(true, Ordering::Relaxed);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.last_event_text = "Running in system tray — XD100 stays active".into();
        }

        self.poll_device_events();
        self.poll_pending_steps();
        self.poll_sysmon();
        self.check_idle_sleep();

        if self.config_dirty {
            self.save_config();
        }

        self.render_sidebar(ctx);
        self.render_top_header(ctx);
        self.render_status_bar(ctx);
        self.render_app_picker_modal(ctx);
        self.render_custom_shortcut_modal(ctx);
        self.render_toast(ctx);

        if self.page == Page::Deck {
            self.render_action_library(ctx);
            self.render_bottom_inspector(ctx);
        }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(BG_CANVAS)
                    .inner_margin(Margin::same(16)),
            )
            .show(ctx, |ui| match self.page {
                Page::Deck => self.render_deck_canvas(ctx, ui),
                Page::Icons => self.render_icons_page(ctx, ui),
                Page::Wallpaper => self.render_wallpaper_page(ctx, ui),
                Page::Profiles => self.render_profiles_page(ui),
                Page::Settings => self.render_settings_page(ctx, ui),
            });

        if self.page == Page::Deck {
            self.process_active_drag(ctx);
            self.handle_dropped_os_files(ctx);
        }

        let repaint_ms = if self.connected { 16 } else { 120 };
        ctx.request_repaint_after(Duration::from_millis(repaint_ms));
    }
}
