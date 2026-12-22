use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::OnceLock;

use image::imageops::FilterType;
use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

use crate::config::IconPack;

static ACTIVE_ICON_PACK: AtomicU8 = AtomicU8::new(0);
static SHOW_ICON_BG: AtomicBool = AtomicBool::new(true);

pub fn set_active_icon_pack(pack: IconPack) {
    ACTIVE_ICON_PACK.store(
        match pack {
            IconPack::Default => 0,
            IconPack::Logo => 1,
            IconPack::Line => 2,
        },
        Ordering::Relaxed,
    );
}

pub fn active_icon_pack() -> IconPack {
    match ACTIVE_ICON_PACK.load(Ordering::Relaxed) {
        1 => IconPack::Logo,
        2 => IconPack::Line,
        _ => IconPack::Default,
    }
}

pub fn set_show_icon_bg(show: bool) {
    SHOW_ICON_BG.store(show, Ordering::Relaxed);
}

pub fn show_icon_bg() -> bool {
    SHOW_ICON_BG.load(Ordering::Relaxed)
}

fn logo_png_bytes(icon: IconId) -> &'static [u8] {
    match icon {
        IconId::Play => include_bytes!("../assets/icons-logo/png/play.png"),
        IconId::Pause => include_bytes!("../assets/icons-logo/png/pause.png"),
        IconId::PlayPause => include_bytes!("../assets/icons-logo/png/play_pause.png"),
        IconId::Stop => include_bytes!("../assets/icons-logo/png/stop.png"),
        IconId::Next => include_bytes!("../assets/icons-logo/png/next.png"),
        IconId::Prev => include_bytes!("../assets/icons-logo/png/prev.png"),
        IconId::VolumeUp => include_bytes!("../assets/icons-logo/png/volume_up.png"),
        IconId::VolumeDown => include_bytes!("../assets/icons-logo/png/volume_down.png"),
        IconId::Mute => include_bytes!("../assets/icons-logo/png/mute.png"),
        IconId::AudioSwitch => include_bytes!("../assets/icons-logo/png/audio_switch.png"),
        IconId::Mic => include_bytes!("../assets/icons-logo/png/mic.png"),
        IconId::MicOff => include_bytes!("../assets/icons-logo/png/mic_off.png"),
        IconId::Music => include_bytes!("../assets/icons-logo/png/music.png"),
        IconId::Terminal => include_bytes!("../assets/icons-logo/png/terminal.png"),
        IconId::TaskMgr => include_bytes!("../assets/icons-logo/png/task_mgr.png"),
        IconId::Lock => include_bytes!("../assets/icons-logo/png/lock.png"),
        IconId::Desktop => include_bytes!("../assets/icons-logo/png/desktop.png"),
        IconId::Sleep => include_bytes!("../assets/icons-logo/png/sleep.png"),
        IconId::Power => include_bytes!("../assets/icons-logo/png/power.png"),
        IconId::Close => include_bytes!("../assets/icons-logo/png/close.png"),
        IconId::Screenshot => include_bytes!("../assets/icons-logo/png/screenshot.png"),
        IconId::Camera => include_bytes!("../assets/icons-logo/png/camera.png"),
        IconId::Calculator => include_bytes!("../assets/icons-logo/png/calculator.png"),
        IconId::Folder => include_bytes!("../assets/icons-logo/png/folder.png"),
        IconId::Search => include_bytes!("../assets/icons-logo/png/search.png"),
        IconId::Settings => include_bytes!("../assets/icons-logo/png/settings.png"),
        IconId::Globe => include_bytes!("../assets/icons-logo/png/globe.png"),
        IconId::Back => include_bytes!("../assets/icons-logo/png/back.png"),
        IconId::Forward => include_bytes!("../assets/icons-logo/png/forward.png"),
        IconId::Refresh => include_bytes!("../assets/icons-logo/png/refresh.png"),
        IconId::Bookmark => include_bytes!("../assets/icons-logo/png/bookmark.png"),
        IconId::Mouse => include_bytes!("../assets/icons-logo/png/mouse.png"),
        IconId::BrightnessUp => include_bytes!("../assets/icons-logo/png/brightness_up.png"),
        IconId::BrightnessDown => include_bytes!("../assets/icons-logo/png/brightness_down.png"),
        IconId::Layers => include_bytes!("../assets/icons-logo/png/layers.png"),
        IconId::MultiAction => include_bytes!("../assets/icons-logo/png/multi_action.png"),
        IconId::Cycle => include_bytes!("../assets/icons-logo/png/cycle.png"),
        IconId::Record => include_bytes!("../assets/icons-logo/png/record.png"),
        IconId::Chat => include_bytes!("../assets/icons-logo/png/chat.png"),
        IconId::Code => include_bytes!("../assets/icons-logo/png/code.png"),
        IconId::Bolt => include_bytes!("../assets/icons-logo/png/bolt.png"),
        IconId::Clock => include_bytes!("../assets/icons-logo/png/clock.png"),
        IconId::History => include_bytes!("../assets/icons-logo/png/history.png"),
    }
}

fn line_png_bytes(icon: IconId) -> &'static [u8] {
    match icon {
        IconId::Play => include_bytes!("../assets/icons-line/png/play.png"),
        IconId::Pause => include_bytes!("../assets/icons-line/png/pause.png"),
        IconId::PlayPause => include_bytes!("../assets/icons-line/png/play_pause.png"),
        IconId::Stop => include_bytes!("../assets/icons-line/png/stop.png"),
        IconId::Next => include_bytes!("../assets/icons-line/png/next.png"),
        IconId::Prev => include_bytes!("../assets/icons-line/png/prev.png"),
        IconId::VolumeUp => include_bytes!("../assets/icons-line/png/volume_up.png"),
        IconId::VolumeDown => include_bytes!("../assets/icons-line/png/volume_down.png"),
        IconId::Mute => include_bytes!("../assets/icons-line/png/mute.png"),
        IconId::AudioSwitch => include_bytes!("../assets/icons-line/png/audio_switch.png"),
        IconId::Mic => include_bytes!("../assets/icons-line/png/mic.png"),
        IconId::MicOff => include_bytes!("../assets/icons-line/png/mic_off.png"),
        IconId::Music => include_bytes!("../assets/icons-line/png/music.png"),
        IconId::Terminal => include_bytes!("../assets/icons-line/png/terminal.png"),
        IconId::TaskMgr => include_bytes!("../assets/icons-line/png/task_mgr.png"),
        IconId::Lock => include_bytes!("../assets/icons-line/png/lock.png"),
        IconId::Desktop => include_bytes!("../assets/icons-line/png/desktop.png"),
        IconId::Sleep => include_bytes!("../assets/icons-line/png/sleep.png"),
        IconId::Power => include_bytes!("../assets/icons-line/png/power.png"),
        IconId::Close => include_bytes!("../assets/icons-line/png/close.png"),
        IconId::Screenshot => include_bytes!("../assets/icons-line/png/screenshot.png"),
        IconId::Camera => include_bytes!("../assets/icons-line/png/camera.png"),
        IconId::Calculator => include_bytes!("../assets/icons-line/png/calculator.png"),
        IconId::Folder => include_bytes!("../assets/icons-line/png/folder.png"),
        IconId::Search => include_bytes!("../assets/icons-line/png/search.png"),
        IconId::Settings => include_bytes!("../assets/icons-line/png/settings.png"),
        IconId::Globe => include_bytes!("../assets/icons-line/png/globe.png"),
        IconId::Back => include_bytes!("../assets/icons-line/png/back.png"),
        IconId::Forward => include_bytes!("../assets/icons-line/png/forward.png"),
        IconId::Refresh => include_bytes!("../assets/icons-line/png/refresh.png"),
        IconId::Bookmark => include_bytes!("../assets/icons-line/png/bookmark.png"),
        IconId::Mouse => include_bytes!("../assets/icons-line/png/mouse.png"),
        IconId::BrightnessUp => include_bytes!("../assets/icons-line/png/brightness_up.png"),
        IconId::BrightnessDown => include_bytes!("../assets/icons-line/png/brightness_down.png"),
        IconId::Layers => include_bytes!("../assets/icons-line/png/layers.png"),
        IconId::MultiAction => include_bytes!("../assets/icons-line/png/multi_action.png"),
        IconId::Cycle => include_bytes!("../assets/icons-line/png/cycle.png"),
        IconId::Record => include_bytes!("../assets/icons-line/png/record.png"),
        IconId::Chat => include_bytes!("../assets/icons-line/png/chat.png"),
        IconId::Code => include_bytes!("../assets/icons-line/png/code.png"),
        IconId::Bolt => include_bytes!("../assets/icons-line/png/bolt.png"),
        IconId::Clock => include_bytes!("../assets/icons-line/png/clock.png"),
        IconId::History => include_bytes!("../assets/icons-line/png/history.png"),
    }
}

fn logo_icon_cache() -> &'static HashMap<IconId, RgbaImage> {
    static CACHE: OnceLock<HashMap<IconId, RgbaImage>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let mut map = HashMap::with_capacity(IconId::ALL.len());
        for icon in IconId::ALL {
            if let Ok(img) = image::load_from_memory(logo_png_bytes(icon)) {
                map.insert(icon, img.to_rgba8());
            }
        }
        map
    })
}

fn line_icon_cache() -> &'static HashMap<IconId, RgbaImage> {
    static CACHE: OnceLock<HashMap<IconId, RgbaImage>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let mut map = HashMap::with_capacity(IconId::ALL.len());
        for icon in IconId::ALL {
            if let Ok(img) = image::load_from_memory(line_png_bytes(icon)) {
                map.insert(icon, img.to_rgba8());
            }
        }
        map
    })
}

fn draw_png_icon_to_rgba(
    canvas: &mut RgbaImage,
    icon: IconId,
    pack: IconPack,
    color: [u8; 3],
    cx: f32,
    cy: f32,
    half: f32,
) -> bool {
    let cache = match pack {
        IconPack::Logo => logo_icon_cache(),
        IconPack::Line => line_icon_cache(),
        IconPack::Default => return false,
    };
    let Some(src) = cache.get(&icon) else {
        return false;
    };
    let target = (half * 2.15).round().clamp(8.0, 256.0) as u32;
    let resized = image::imageops::resize(src, target, target, FilterType::Lanczos3);
    let ox = (cx - target as f32 * 0.5).round() as i32;
    let oy = (cy - target as f32 * 0.5).round() as i32;
    let cw = canvas.width() as i32;
    let ch = canvas.height() as i32;
    for sy in 0..target as i32 {
        let dy = oy + sy;
        if dy < 0 || dy >= ch {
            continue;
        }
        for sx in 0..target as i32 {
            let dx = ox + sx;
            if dx < 0 || dx >= cw {
                continue;
            }
            let a = resized.get_pixel(sx as u32, sy as u32).0[3] as f32 / 255.0;
            if a > 0.004 {
                blend_pixel(canvas.get_pixel_mut(dx as u32, dy as u32), color, a);
            }
        }
    }
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IconId {
    // Audio & Media
    Play,
    Pause,
    PlayPause,
    Stop,
    Next,
    Prev,
    VolumeUp,
    VolumeDown,
    Mute,
    AudioSwitch,
    Mic,
    MicOff,
    Music,
    // System & Apps
    Terminal,
    TaskMgr,
    Lock,
    Desktop,
    Sleep,
    Power,
    Close,
    Screenshot,
    Camera,
    Calculator,
    Folder,
    Search,
    Settings,
    // Browser & Web
    Globe,
    Back,
    Forward,
    Refresh,
    Bookmark,
    // Stream Deck / Automation / Input
    Mouse,
    BrightnessUp,
    BrightnessDown,
    Layers,
    MultiAction,
    Cycle,
    Record,
    Chat,
    Code,
    Bolt,
    Clock,
    History,
}

impl IconId {
    pub const ALL: [IconId; 43] = [
        IconId::Play,
        IconId::Pause,
        IconId::PlayPause,
        IconId::Stop,
        IconId::Next,
        IconId::Prev,
        IconId::VolumeUp,
        IconId::VolumeDown,
        IconId::Mute,
        IconId::AudioSwitch,
        IconId::Mic,
        IconId::MicOff,
        IconId::Music,
        IconId::Terminal,
        IconId::TaskMgr,
        IconId::Lock,
        IconId::Desktop,
        IconId::Sleep,
        IconId::Power,
        IconId::Close,
        IconId::Screenshot,
        IconId::Camera,
        IconId::Calculator,
        IconId::Folder,
        IconId::Search,
        IconId::Settings,
        IconId::Globe,
        IconId::Back,
        IconId::Forward,
        IconId::Refresh,
        IconId::Bookmark,
        IconId::Mouse,
        IconId::BrightnessUp,
        IconId::BrightnessDown,
        IconId::Layers,
        IconId::MultiAction,
        IconId::Cycle,
        IconId::Record,
        IconId::Chat,
        IconId::Code,
        IconId::Bolt,
        IconId::Clock,
        IconId::History,
    ];

    pub fn label(self) -> &'static str {
        match self {
            IconId::Play => "Play",
            IconId::Pause => "Pause",
            IconId::PlayPause => "Play/Pause",
            IconId::Stop => "Stop",
            IconId::Next => "Next",
            IconId::Prev => "Previous",
            IconId::VolumeUp => "Vol +",
            IconId::VolumeDown => "Vol -",
            IconId::Mute => "Mute",
            IconId::AudioSwitch => "Audio Switch",
            IconId::Mic => "Mic",
            IconId::MicOff => "Mic Off",
            IconId::Music => "Music",
            IconId::Terminal => "Terminal",
            IconId::TaskMgr => "Task Mgr",
            IconId::Lock => "Lock",
            IconId::Desktop => "Desktop",
            IconId::Sleep => "Sleep",
            IconId::Power => "Power",
            IconId::Close => "Close",
            IconId::Screenshot => "Snapshot",
            IconId::Camera => "Camera",
            IconId::Calculator => "Calc",
            IconId::Folder => "Folder",
            IconId::Search => "Search",
            IconId::Settings => "Settings",
            IconId::Globe => "Web",
            IconId::Back => "Back",
            IconId::Forward => "Forward",
            IconId::Refresh => "Refresh",
            IconId::Bookmark => "Bookmark",
            IconId::Mouse => "Mouse",
            IconId::BrightnessUp => "Bright +",
            IconId::BrightnessDown => "Bright -",
            IconId::Layers => "Profile",
            IconId::MultiAction => "Multi",
            IconId::Cycle => "Cycle",
            IconId::Record => "Record",
            IconId::Chat => "Chat",
            IconId::Code => "Code",
            IconId::Bolt => "Shortcut",
            IconId::Clock => "Clock",
            IconId::History => "History",
        }
    }

    /// Plain-language explanation of what this icon represents / is best used for.
    pub fn usage(self) -> &'static str {
        match self {
            IconId::Play => "Start media playback or resume a task",
            IconId::Pause => "Pause media playback",
            IconId::PlayPause => "Toggle media playback between play and pause",
            IconId::Stop => "Stop media playback or cancel an action",
            IconId::Next => "Skip to next track, slide, or item",
            IconId::Prev => "Go back to previous track, slide, or item",
            IconId::VolumeUp => "Increase system or media volume",
            IconId::VolumeDown => "Decrease system or media volume",
            IconId::Mute => "Mute or unmute speaker/audio output",
            IconId::AudioSwitch => "Cycle active Windows audio output devices",
            IconId::Mic => "Microphone active / unmute mic",
            IconId::MicOff => "Mute microphone input",
            IconId::Music => "Audio, Spotify, or media controls",
            IconId::Terminal => "Open terminal, PowerShell, or command prompt",
            IconId::TaskMgr => "Open Windows Task Manager (Ctrl+Shift+Esc)",
            IconId::Lock => "Lock Windows workstation (Win+L)",
            IconId::Desktop => "Show desktop / minimize windows (Win+D)",
            IconId::Sleep => "Put PC or deck screen to sleep",
            IconId::Power => "Power, shutdown, or restart action",
            IconId::Close => "Close active window (Alt+F4)",
            IconId::Screenshot => "Capture a screen snippet (Win+Shift+S)",
            IconId::Camera => "Open camera, OBS scene, or photo action",
            IconId::Calculator => "Launch Calculator or numeric tool",
            IconId::Folder => "Open an app, folder, or local shortcut file",
            IconId::Search => "Open search or quick lookup",
            IconId::Settings => "Open settings or system preferences",
            IconId::Globe => "Open a website URL in your browser",
            IconId::Back => "Navigate back in browser or app (Alt+Left)",
            IconId::Forward => "Navigate forward in browser or app (Alt+Right)",
            IconId::Refresh => "Reload page or sync display (F5)",
            IconId::Bookmark => "Bookmark current page (Ctrl+D)",
            IconId::Mouse => "Simulate mouse click or scroll action",
            IconId::BrightnessUp => "Increase XD100 screen brightness (+10%)",
            IconId::BrightnessDown => "Decrease XD100 screen brightness (-10%)",
            IconId::Layers => "Switch deck profile or page layer",
            IconId::MultiAction => "Run multiple actions sequentially with delays",
            IconId::Cycle => "Cycle/toggle through a list of actions per press",
            IconId::Record => "Start/stop recording or stream capture",
            IconId::Chat => "Type preset text snippet, macro, or chat message",
            IconId::Code => "Run shell command, script, or dev tool",
            IconId::Bolt => "Quick hotkey, custom shortcut, or live trigger",
            IconId::Clock => "Live clock or Active Time session timer",
            IconId::History => "Last Active session duration or uptime history",
        }
    }

    /// Signature Stream Deck-inspired accent color for Vibrant / Tinted presets.
    pub fn brand_color(self) -> [u8; 3] {
        match self {
            IconId::Play | IconId::PlayPause | IconId::Music => [34, 197, 94],
            IconId::Mute | IconId::MicOff | IconId::Record | IconId::Close | IconId::Power => {
                [239, 68, 68]
            }
            IconId::VolumeUp | IconId::VolumeDown | IconId::Prev | IconId::Next | IconId::Stop => {
                [59, 130, 246]
            }
            IconId::Chat | IconId::Layers | IconId::MultiAction | IconId::Cycle => [139, 92, 246],
            IconId::Mic | IconId::Camera | IconId::Screenshot | IconId::Globe | IconId::Bookmark => {
                [88, 101, 242]
            }
            IconId::BrightnessUp | IconId::BrightnessDown | IconId::Bolt | IconId::Sleep => {
                [245, 158, 11]
            }
            IconId::Terminal | IconId::Code | IconId::TaskMgr | IconId::Clock => [45, 212, 191],
            IconId::History => [167, 139, 250],
            _ => [236, 239, 244],
        }
    }
}

/// Draw an icon using the active `IconPack` (`Default` SDF or `Logo` embedded SVG/PNG)
/// into `canvas` centered at `(cx, cy)` with radius `half`.
pub fn draw_icon_to_rgba(
    canvas: &mut RgbaImage,
    icon: IconId,
    color: [u8; 3],
    cx: f32,
    cy: f32,
    half: f32,
) {
    draw_icon_with_pack(canvas, icon, active_icon_pack(), color, cx, cy, half);
}

pub fn draw_icon_with_pack(
    canvas: &mut RgbaImage,
    icon: IconId,
    pack: IconPack,
    color: [u8; 3],
    cx: f32,
    cy: f32,
    half: f32,
) {
    if half <= 1.0 {
        return;
    }
    if pack != IconPack::Default && draw_png_icon_to_rgba(canvas, icon, pack, color, cx, cy, half) {
        return;
    }
    let aa = 1.15 / half;
    let min_x = (cx - half - 2.0).floor().max(0.0) as u32;
    let max_x = (cx + half + 2.0).ceil().min(canvas.width() as f32) as u32;
    let min_y = (cy - half - 2.0).floor().max(0.0) as u32;
    let max_y = (cy + half + 2.0).ceil().min(canvas.height() as f32) as u32;

    for py in min_y..max_y {
        let ny = (py as f32 + 0.5 - cy) / half;
        for px in min_x..max_x {
            let nx = (px as f32 + 0.5 - cx) / half;
            let d = icon_sdf(icon, nx, ny);
            if d < aa {
                let alpha = (0.5 - d / (2.0 * aa)).clamp(0.0, 1.0);
                if alpha > 0.004 {
                    blend_pixel(canvas.get_pixel_mut(px, py), color, alpha);
                }
            }
        }
    }
}

fn blend_pixel(dst: &mut Rgba<u8>, color: [u8; 3], alpha: f32) {
    let inv = 1.0 - alpha;
    dst[0] = (dst[0] as f32 * inv + color[0] as f32 * alpha).round() as u8;
    dst[1] = (dst[1] as f32 * inv + color[1] as f32 * alpha).round() as u8;
    dst[2] = (dst[2] as f32 * inv + color[2] as f32 * alpha).round() as u8;
    dst[3] = 255;
}

#[inline]
fn s_min(a: f32, b: f32) -> f32 {
    a.min(b)
}

#[inline]
fn s_sub(a: f32, b: f32) -> f32 {
    a.max(-b)
}

#[inline]
fn sd_circle(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> f32 {
    (x - cx).hypot(y - cy) - r
}

#[inline]
fn sd_ring(x: f32, y: f32, cx: f32, cy: f32, r: f32, thick: f32) -> f32 {
    sd_circle(x, y, cx, cy, r).abs() - thick
}

#[inline]
fn sd_box(x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let dx = (x - cx).abs() - hw + r;
    let dy = (y - cy).abs() - hh + r;
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r
}

#[inline]
fn sd_box_stroke(x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32, t: f32) -> f32 {
    sd_box(x, y, cx, cy, hw, hh, r).abs() - t
}

#[inline]
fn sd_seg(x: f32, y: f32, ax: f32, ay: f32, bx: f32, by: f32, r: f32) -> f32 {
    let pax = x - ax;
    let pay = y - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let h = ((pax * bax + pay * bay) / (bax * bax + bay * bay).max(1e-6)).clamp(0.0, 1.0);
    (pax - bax * h).hypot(pay - bay * h) - r
}

fn sd_tri(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32, cx: f32, cy: f32) -> f32 {
    let e0x = bx - ax;
    let e0y = by - ay;
    let e1x = cx - bx;
    let e1y = cy - by;
    let e2x = ax - cx;
    let e2y = ay - cy;
    let v0x = px - ax;
    let v0y = py - ay;
    let v1x = px - bx;
    let v1y = py - by;
    let v2x = px - cx;
    let v2y = py - cy;

    let t0 = ((v0x * e0x + v0y * e0y) / (e0x * e0x + e0y * e0y)).clamp(0.0, 1.0);
    let t1 = ((v1x * e1x + v1y * e1y) / (e1x * e1x + e1y * e1y)).clamp(0.0, 1.0);
    let t2 = ((v2x * e2x + v2y * e2y) / (e2x * e2x + e2y * e2y)).clamp(0.0, 1.0);

    let pq0x = v0x - e0x * t0;
    let pq0y = v0y - e0y * t0;
    let pq1x = v1x - e1x * t1;
    let pq1y = v1y - e1y * t1;
    let pq2x = v2x - e2x * t2;
    let pq2y = v2y - e2y * t2;

    let s = (e0x * e2y - e0y * e2x).signum();
    let d0 = pq0x * pq0x + pq0y * pq0y;
    let d1 = pq1x * pq1x + pq1y * pq1y;
    let d2 = pq2x * pq2x + pq2y * pq2y;
    let c0 = s * (v0x * e0y - v0y * e0x);
    let c1 = s * (v1x * e1y - v1y * e1x);
    let c2 = s * (v2x * e2y - v2y * e2x);

    let d = d0.min(d1).min(d2);
    let c = c0.min(c1).min(c2);
    -d.sqrt() * c.signum()
}

fn sd_speaker(x: f32, y: f32) -> f32 {
    let body = sd_box(x, y, -0.44, 0.0, 0.22, 0.24, 0.06);
    let cone = sd_tri(x, y, -0.35, 0.0, 0.08, -0.52, 0.08, 0.52);
    s_min(body, cone)
}

fn sd_wave_arc(x: f32, y: f32, cx: f32, cy: f32, r: f32, thick: f32, max_abs_y_ratio: f32) -> f32 {
    let d = sd_ring(x, y, cx, cy, r, thick);
    let mask = if x < cx + 0.02 || (y - cy).abs() > r * max_abs_y_ratio {
        (x - (cx + 0.02)).abs().max((y - cy).abs() - r * max_abs_y_ratio)
    } else {
        -1.0
    };
    d.max(mask)
}

fn icon_sdf(icon: IconId, x: f32, y: f32) -> f32 {
    match icon {
        IconId::Play => sd_tri(x, y, -0.34, -0.54, 0.54, 0.0, -0.34, 0.54) - 0.04,
        IconId::Pause => s_min(
            sd_box(x, y, -0.28, 0.0, 0.16, 0.52, 0.07),
            sd_box(x, y, 0.28, 0.0, 0.16, 0.52, 0.07),
        ),
        IconId::PlayPause => {
            let tri = sd_tri(x, y, -0.62, -0.40, -0.02, 0.0, -0.62, 0.40) - 0.03;
            let b1 = sd_box(x, y, 0.20, 0.0, 0.10, 0.39, 0.04);
            let b2 = sd_box(x, y, 0.52, 0.0, 0.10, 0.39, 0.04);
            s_min(tri, s_min(b1, b2))
        }
        IconId::Stop => sd_box(x, y, 0.0, 0.0, 0.44, 0.44, 0.10),
        IconId::Next => {
            let tri = sd_tri(x, y, -0.50, -0.46, 0.22, 0.0, -0.50, 0.46) - 0.03;
            let bar = sd_box(x, y, 0.44, 0.0, 0.10, 0.46, 0.05);
            s_min(tri, bar)
        }
        IconId::Prev => {
            let tri = sd_tri(x, y, 0.50, -0.46, -0.22, 0.0, 0.50, 0.46) - 0.03;
            let bar = sd_box(x, y, -0.44, 0.0, 0.10, 0.46, 0.05);
            s_min(tri, bar)
        }
        IconId::VolumeUp => {
            let sp = sd_speaker(x + 0.14, y);
            let w1 = sd_wave_arc(x, y, 0.05, 0.0, 0.30, 0.065, 0.72);
            let w2 = sd_wave_arc(x, y, 0.05, 0.0, 0.58, 0.065, 0.72);
            s_min(sp, s_min(w1, w2))
        }
        IconId::VolumeDown => {
            let sp = sd_speaker(x + 0.08, y);
            let w1 = sd_wave_arc(x, y, 0.10, 0.0, 0.34, 0.068, 0.72);
            s_min(sp, w1)
        }
        IconId::Mute => {
            let sp = sd_speaker(x + 0.14, y);
            let x1 = sd_seg(x, y, 0.24, -0.26, 0.68, 0.26, 0.072);
            let x2 = sd_seg(x, y, 0.68, -0.26, 0.24, 0.26, 0.072);
            s_min(sp, s_min(x1, x2))
        }
        IconId::AudioSwitch => {
            let cyc = icon_sdf(IconId::Cycle, x * 0.90, y * 0.90) / 0.90;
            let sp = sd_speaker(x * 1.38 + 0.08, y * 1.38) / 1.38;
            s_min(cyc, sp)
        }
        IconId::Mic => {
            let cap = sd_box(x, y, 0.0, -0.22, 0.23, 0.38, 0.23);
            let arc = sd_ring(x, y, 0.0, -0.06, 0.44, 0.068).max(-y - 0.08);
            let stem = sd_seg(x, y, 0.0, 0.38, 0.0, 0.66, 0.068);
            let base = sd_seg(x, y, -0.28, 0.66, 0.28, 0.66, 0.068);
            s_min(s_min(cap, arc), s_min(stem, base))
        }
        IconId::MicOff => {
            let mic = icon_sdf(IconId::Mic, x, y);
            let slash = sd_seg(x, y, -0.60, -0.58, 0.60, 0.58, 0.08);
            s_min(mic, slash)
        }
        IconId::Music => {
            let c = sd_circle(x, y, 0.0, 0.0, 0.72);
            let a1 = sd_ring(x, y, 0.0, 0.92, 1.18, 0.075).max((x.abs() - 0.42).max(y + 0.14));
            let a2 = sd_ring(x, y, 0.0, 0.88, 0.92, 0.068).max((x.abs() - 0.35).max(y - 0.09));
            let a3 = sd_ring(x, y, 0.0, 0.84, 0.66, 0.062).max((x.abs() - 0.28).max(y - 0.30));
            s_sub(c, s_min(a1, s_min(a2, a3)))
        }
        IconId::Terminal => {
            let frame = sd_box_stroke(x, y, 0.0, 0.0, 0.68, 0.54, 0.12, 0.065);
            let p1 = sd_seg(x, y, -0.40, -0.20, -0.14, 0.04, 0.065);
            let p2 = sd_seg(x, y, -0.14, 0.04, -0.40, 0.28, 0.065);
            let cursor = sd_seg(x, y, 0.02, 0.28, 0.36, 0.28, 0.065);
            s_min(frame, s_min(s_min(p1, p2), cursor))
        }
        IconId::TaskMgr => {
            let frame = sd_box_stroke(x, y, 0.0, 0.0, 0.68, 0.54, 0.12, 0.065);
            let s1 = sd_seg(x, y, -0.50, 0.08, -0.26, 0.08, 0.058);
            let s2 = sd_seg(x, y, -0.26, 0.08, -0.12, -0.32, 0.058);
            let s3 = sd_seg(x, y, -0.12, -0.32, 0.10, 0.30, 0.058);
            let s4 = sd_seg(x, y, 0.10, 0.30, 0.24, -0.06, 0.058);
            let s5 = sd_seg(x, y, 0.24, -0.06, 0.50, -0.06, 0.058);
            s_min(frame, s_min(s_min(s1, s2), s_min(s3, s_min(s4, s5))))
        }
        IconId::Lock => {
            let body = sd_box(x, y, 0.0, 0.22, 0.46, 0.38, 0.10);
            let shackle = sd_ring(x, y, 0.0, -0.18, 0.28, 0.085).max(y + 0.12);
            let hole = sd_circle(x, y, 0.0, 0.20, 0.09);
            s_min(s_sub(body, hole), shackle)
        }
        IconId::Desktop => {
            let mon = sd_box_stroke(x, y, 0.0, -0.10, 0.66, 0.44, 0.10, 0.065);
            let stem = sd_seg(x, y, 0.0, 0.34, 0.0, 0.58, 0.065);
            let base = sd_seg(x, y, -0.32, 0.58, 0.32, 0.58, 0.068);
            s_min(mon, s_min(stem, base))
        }
        IconId::Sleep => {
            let outer = sd_circle(x, y, -0.04, 0.0, 0.56);
            let cut = sd_circle(x, y, 0.26, -0.18, 0.48);
            s_sub(outer, cut)
        }
        IconId::Power => {
            let ring = sd_ring(x, y, 0.0, 0.08, 0.50, 0.085);
            let cut = sd_box(x, y, 0.0, -0.45, 0.22, 0.26, 0.0);
            let stem = sd_seg(x, y, 0.0, -0.60, 0.0, -0.02, 0.085);
            s_min(s_sub(ring, cut), stem)
        }
        IconId::Close => s_min(
            sd_seg(x, y, -0.46, -0.46, 0.46, 0.46, 0.095),
            sd_seg(x, y, 0.46, -0.46, -0.46, 0.46, 0.095),
        ),
        IconId::Screenshot => {
            let body = sd_box_stroke(x, y, 0.0, 0.0, 0.62, 0.52, 0.10, 0.06);
            let cut_h = sd_box(x, y, 0.0, 0.0, 0.70, 0.22, 0.0);
            let cut_v = sd_box(x, y, 0.0, 0.0, 0.28, 0.60, 0.0);
            let corners = s_sub(body, s_min(cut_h, cut_v));
            let dot = sd_circle(x, y, 0.0, 0.0, 0.19);
            s_min(corners, dot)
        }
        IconId::Camera => {
            let body = sd_box(x, y, 0.0, 0.08, 0.64, 0.44, 0.11);
            let bump = sd_box(x, y, 0.0, -0.34, 0.24, 0.16, 0.06);
            let lens = sd_circle(x, y, 0.0, 0.08, 0.22);
            let inner = sd_circle(x, y, 0.0, 0.08, 0.12);
            s_min(s_sub(s_min(body, bump), lens), inner)
        }
        IconId::Calculator => {
            let body = sd_box_stroke(x, y, 0.0, 0.0, 0.52, 0.64, 0.10, 0.065);
            let screen = sd_box(x, y, 0.0, -0.32, 0.30, 0.12, 0.04);
            let k1 = sd_circle(x, y, -0.22, 0.06, 0.08);
            let k2 = sd_circle(x, y, 0.0, 0.06, 0.08);
            let k3 = sd_circle(x, y, 0.22, 0.06, 0.08);
            let k4 = sd_circle(x, y, -0.22, 0.34, 0.08);
            let k5 = sd_circle(x, y, 0.0, 0.34, 0.08);
            let k6 = sd_circle(x, y, 0.22, 0.34, 0.08);
            s_min(
                s_min(body, screen),
                s_min(s_min(k1, s_min(k2, k3)), s_min(k4, s_min(k5, k6))),
            )
        }
        IconId::Folder => {
            let base = sd_box(x, y, 0.0, 0.10, 0.64, 0.42, 0.09);
            let tab = sd_box(x, y, -0.34, -0.32, 0.28, 0.16, 0.06);
            s_min(base, tab)
        }
        IconId::Search => {
            let ring = sd_ring(x, y, -0.14, -0.14, 0.38, 0.085);
            let handle = sd_seg(x, y, 0.14, 0.14, 0.56, 0.56, 0.095);
            s_min(ring, handle)
        }
        IconId::Settings => {
            let mut d = sd_ring(x, y, 0.0, 0.0, 0.38, 0.12);
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                d = s_min(
                    d,
                    sd_seg(x, y, a.cos() * 0.38, a.sin() * 0.38, a.cos() * 0.58, a.sin() * 0.58, 0.105),
                );
            }
            d
        }
        IconId::Globe => {
            let r = sd_ring(x, y, 0.0, 0.0, 0.60, 0.06);
            let eq = sd_seg(x, y, -0.58, 0.0, 0.58, 0.0, 0.048);
            let mer = sd_seg(x, y, 0.0, -0.58, 0.0, 0.58, 0.048);
            let oval = (((x / 0.30).hypot(y / 0.60)) - 1.0).abs() * 0.30 - 0.048;
            s_min(s_min(r, oval), s_min(eq, mer))
        }
        IconId::Back => {
            let shaft = sd_seg(x, y, -0.44, 0.0, 0.52, 0.0, 0.085);
            let u = sd_seg(x, y, -0.44, 0.0, -0.02, -0.44, 0.085);
            let l = sd_seg(x, y, -0.44, 0.0, -0.02, 0.44, 0.085);
            s_min(shaft, s_min(u, l))
        }
        IconId::Forward => {
            let shaft = sd_seg(x, y, 0.44, 0.0, -0.52, 0.0, 0.085);
            let u = sd_seg(x, y, 0.44, 0.0, 0.02, -0.44, 0.085);
            let l = sd_seg(x, y, 0.44, 0.0, 0.02, 0.44, 0.085);
            s_min(shaft, s_min(u, l))
        }
        IconId::Refresh => {
            let ring = sd_ring(x, y, 0.0, 0.0, 0.48, 0.08);
            let gap = sd_box(x, y, 0.44, -0.26, 0.24, 0.22, 0.0);
            let arrow = sd_tri(x, y, 0.14, -0.56, 0.58, -0.54, 0.42, -0.14);
            s_min(s_sub(ring, gap), arrow)
        }
        IconId::Bookmark => {
            let body = sd_box(x, y, 0.0, -0.04, 0.38, 0.56, 0.08);
            let notch = sd_tri(x, y, -0.34, 0.58, 0.0, 0.18, 0.34, 0.58);
            s_sub(body, notch)
        }
        IconId::Mouse => {
            let body = sd_box_stroke(x, y, 0.0, 0.0, 0.40, 0.60, 0.34, 0.068);
            let wheel = sd_seg(x, y, 0.0, -0.34, 0.0, -0.12, 0.068);
            s_min(body, wheel)
        }
        IconId::BrightnessUp => {
            let mut d = sd_circle(x, y, 0.0, 0.0, 0.26);
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                d = s_min(
                    d,
                    sd_seg(x, y, a.cos() * 0.44, a.sin() * 0.44, a.cos() * 0.64, a.sin() * 0.64, 0.065),
                );
            }
            d
        }
        IconId::BrightnessDown => {
            let mut d = sd_ring(x, y, 0.0, 0.0, 0.28, 0.068);
            for i in 0..6 {
                let a = (i as f32) * (std::f32::consts::TAU / 6.0);
                d = s_min(d, sd_circle(x, y, a.cos() * 0.52, a.sin() * 0.52, 0.072));
            }
            d
        }
        IconId::Layers => {
            let r1 = sd_seg(x, y, 0.0, -0.46, 0.58, -0.18, 0.065);
            let r2 = sd_seg(x, y, 0.58, -0.18, 0.0, 0.10, 0.065);
            let r3 = sd_seg(x, y, 0.0, 0.10, -0.58, -0.18, 0.065);
            let r4 = sd_seg(x, y, -0.58, -0.18, 0.0, -0.46, 0.065);
            let b1 = sd_seg(x, y, -0.58, 0.16, 0.0, 0.44, 0.065);
            let b2 = sd_seg(x, y, 0.0, 0.44, 0.58, 0.16, 0.065);
            s_min(s_min(s_min(r1, r2), s_min(r3, r4)), s_min(b1, b2))
        }
        IconId::MultiAction => {
            let l1 = sd_seg(x, y, -0.48, -0.34, 0.48, -0.34, 0.075);
            let l2 = sd_seg(x, y, -0.48, 0.0, 0.48, 0.0, 0.075);
            let l3 = sd_seg(x, y, -0.48, 0.34, 0.24, 0.34, 0.075);
            s_min(l1, s_min(l2, l3))
        }
        IconId::Cycle => {
            let r = sd_ring(x, y, 0.0, 0.0, 0.46, 0.075);
            let cut = sd_box(x, y, 0.0, 0.0, 0.70, 0.14, 0.0);
            let a1 = sd_tri(x, y, 0.20, -0.56, 0.60, -0.42, 0.34, -0.12);
            let a2 = sd_tri(x, y, -0.20, 0.56, -0.60, 0.42, -0.34, 0.12);
            s_min(s_sub(r, cut), s_min(a1, a2))
        }
        IconId::Record => {
            let outer = sd_ring(x, y, 0.0, 0.0, 0.56, 0.075);
            let inner = sd_circle(x, y, 0.0, 0.0, 0.30);
            s_min(outer, inner)
        }
        IconId::Chat => {
            let body = sd_box(x, y, 0.0, -0.08, 0.58, 0.42, 0.16);
            let tail = sd_tri(x, y, -0.28, 0.24, -0.38, 0.60, 0.02, 0.30);
            let l1 = sd_seg(x, y, -0.30, -0.18, 0.30, -0.18, 0.06);
            let l2 = sd_seg(x, y, -0.30, 0.04, 0.14, 0.04, 0.06);
            s_sub(s_min(body, tail), s_min(l1, l2))
        }
        IconId::Code => {
            let l1 = sd_seg(x, y, -0.60, 0.0, -0.28, -0.32, 0.075);
            let l2 = sd_seg(x, y, -0.60, 0.0, -0.28, 0.32, 0.075);
            let r1 = sd_seg(x, y, 0.60, 0.0, 0.28, -0.32, 0.075);
            let r2 = sd_seg(x, y, 0.60, 0.0, 0.28, 0.32, 0.075);
            let sl = sd_seg(x, y, -0.10, 0.42, 0.10, -0.42, 0.068);
            s_min(s_min(s_min(l1, l2), s_min(r1, r2)), sl)
        }
        IconId::Bolt => {
            let t1 = sd_tri(x, y, 0.12, -0.64, -0.40, 0.08, 0.08, 0.08);
            let t2 = sd_tri(x, y, -0.12, 0.64, 0.40, -0.08, -0.08, -0.08);
            s_min(t1, t2)
        }
        IconId::Clock => {
            let rim = sd_ring(x, y, 0.0, 0.0, 0.56, 0.075);
            let h = sd_seg(x, y, 0.0, 0.0, 0.0, -0.34, 0.07);
            let m = sd_seg(x, y, 0.0, 0.0, 0.28, 0.12, 0.068);
            s_min(rim, s_min(h, m))
        }
        IconId::History => {
            let rim = sd_ring(x, y, 0.0, 0.0, 0.52, 0.075);
            let gap = sd_box(x, y, -0.42, -0.36, 0.28, 0.24, 0.0);
            let arrow = sd_tri(x, y, -0.62, -0.14, -0.58, -0.56, -0.22, -0.22);
            let h = sd_seg(x, y, 0.02, 0.0, 0.02, -0.30, 0.065);
            let m = sd_seg(x, y, 0.02, 0.0, 0.26, 0.14, 0.065);
            s_min(s_min(s_sub(rim, gap), arrow), s_min(h, m))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_icons_render_visible_pixels() {
        for icon in IconId::ALL {
            let mut canvas = RgbaImage::from_pixel(64, 64, Rgba([0, 0, 0, 255]));
            draw_icon_with_pack(
                &mut canvas,
                icon,
                IconPack::Default,
                [255, 255, 255],
                32.0,
                32.0,
                24.0,
            );
            let lit = canvas.pixels().filter(|p| p.0[0] > 100).count();
            assert!(lit > 40, "default icon {:?} rendered too few pixels ({lit})", icon);

            let mut logo_canvas = RgbaImage::from_pixel(64, 64, Rgba([0, 0, 0, 255]));
            draw_icon_with_pack(
                &mut logo_canvas,
                icon,
                IconPack::Logo,
                [255, 255, 255],
                32.0,
                32.0,
                24.0,
            );
            let logo_lit = logo_canvas.pixels().filter(|p| p.0[0] > 80).count();
            assert!(
                logo_lit > 60,
                "logo icon {:?} rendered too few pixels ({logo_lit})",
                icon
            );

            let mut line_canvas = RgbaImage::from_pixel(64, 64, Rgba([0, 0, 0, 255]));
            draw_icon_with_pack(
                &mut line_canvas,
                icon,
                IconPack::Line,
                [255, 255, 255],
                32.0,
                32.0,
                24.0,
            );
            let line_lit = line_canvas.pixels().filter(|p| p.0[0] > 80).count();
            assert!(
                line_lit > 60,
                "line icon {:?} rendered too few pixels ({line_lit})",
                icon
            );
        }
    }
}
