use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use crate::icons::IconId;
use crate::protocol::{DEFAULT_KEY_SIZE, DEFAULT_SECOND_SCREEN_SIZE, KEY_COUNT};
use crate::sysmon::SysMetric;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum IconFit {
    #[default]
    Cover,
    Contain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum IconPack {
    #[default]
    Default,
    Logo,
    Line,
}

impl IconPack {
    pub const ALL: [IconPack; 3] = [IconPack::Default, IconPack::Logo, IconPack::Line];

    pub fn label(self) -> &'static str {
        match self {
            IconPack::Default => "Classic",
            IconPack::Logo => "Logo",
            IconPack::Line => "Line",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            IconPack::Default => "Default SDF icons",
            IconPack::Logo => "Bold geometric marks",
            IconPack::Line => "Crisp rounded strokes",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum KeyStyle {
    #[default]
    Standard,
    /// Neon rounded inner bezel frame + centered icon + small uppercase label (like MOBIGLAS / STARMAP).
    Framed,
    /// Bottom-up liquid level fill + bright horizontal meniscus line + big bold value (like HEALTH 46.7).
    LiquidGauge,
    /// 20-segment radial arc ring gauge + centered label and bold value (like OXYGEN 55%).
    RingGauge,
}

impl KeyStyle {
    pub const ALL: [KeyStyle; 4] = [
        KeyStyle::Standard,
        KeyStyle::Framed,
        KeyStyle::LiquidGauge,
        KeyStyle::RingGauge,
    ];

    pub fn label(self) -> &'static str {
        match self {
            KeyStyle::Standard => "Standard",
            KeyStyle::Framed => "Neon Frame",
            KeyStyle::LiquidGauge => "Liquid Gauge",
            KeyStyle::RingGauge => "Ring Gauge",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum KeyTheme {
    #[default]
    MinimalDark,
    VibrantBrand,
    SoftTint,
    NeonFrame,
    /// Original geometric retro pattern inspired by Memphis design.
    Memphis,
    /// Original synthwave gradient + horizon grid inspired by Vaporwave aesthetic.
    Vaporwave,
    /// Original clean Fluent dark frosted card inspired by Windows 11.
    WindowsStyle,
    /// Original layered glass bevel card inspired by Windows Ultra icons.
    WindowsUltra,
}

impl KeyTheme {
    pub const ALL: [KeyTheme; 8] = [
        KeyTheme::MinimalDark,
        KeyTheme::VibrantBrand,
        KeyTheme::SoftTint,
        KeyTheme::NeonFrame,
        KeyTheme::Memphis,
        KeyTheme::Vaporwave,
        KeyTheme::WindowsStyle,
        KeyTheme::WindowsUltra,
    ];

    pub fn label(self) -> &'static str {
        match self {
            KeyTheme::MinimalDark => "Dark",
            KeyTheme::VibrantBrand => "Brand",
            KeyTheme::SoftTint => "Tint",
            KeyTheme::NeonFrame => "Neon Frame",
            KeyTheme::Memphis => "Memphis",
            KeyTheme::Vaporwave => "Vaporwave",
            KeyTheme::WindowsStyle => "Win Style",
            KeyTheme::WindowsUltra => "Win Ultra",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MouseKind {
    LeftClick,
    RightClick,
    MiddleClick,
    DoubleClick,
    ScrollUp,
    ScrollDown,
}

impl MouseKind {
    pub const ALL: [MouseKind; 6] = [
        MouseKind::LeftClick,
        MouseKind::RightClick,
        MouseKind::MiddleClick,
        MouseKind::DoubleClick,
        MouseKind::ScrollUp,
        MouseKind::ScrollDown,
    ];

    pub fn label(self) -> &'static str {
        match self {
            MouseKind::LeftClick => "Left Click",
            MouseKind::RightClick => "Right Click",
            MouseKind::MiddleClick => "Middle Click",
            MouseKind::DoubleClick => "Double Click",
            MouseKind::ScrollUp => "Scroll Up",
            MouseKind::ScrollDown => "Scroll Down",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceControlKind {
    BrightnessUp,
    BrightnessDown,
    BrightnessSet(u8),
    Sleep,
    NextProfile,
    PrevProfile,
    NextPage,
    PrevPage,
    HomePage,
    SyncAll,
}

impl DeviceControlKind {
    pub const ALL_PRESETS: [DeviceControlKind; 10] = [
        DeviceControlKind::BrightnessUp,
        DeviceControlKind::BrightnessDown,
        DeviceControlKind::BrightnessSet(50),
        DeviceControlKind::Sleep,
        DeviceControlKind::NextProfile,
        DeviceControlKind::PrevProfile,
        DeviceControlKind::NextPage,
        DeviceControlKind::PrevPage,
        DeviceControlKind::HomePage,
        DeviceControlKind::SyncAll,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DeviceControlKind::BrightnessUp => "Brightness +10%",
            DeviceControlKind::BrightnessDown => "Brightness -10%",
            DeviceControlKind::BrightnessSet(_) => "Set Brightness",
            DeviceControlKind::Sleep => "Sleep Screen",
            DeviceControlKind::NextProfile => "Next Profile",
            DeviceControlKind::PrevProfile => "Previous Profile",
            DeviceControlKind::NextPage => "Next Page",
            DeviceControlKind::PrevPage => "Previous Page",
            DeviceControlKind::HomePage => "Home Page",
            DeviceControlKind::SyncAll => "Sync Display",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiStep {
    pub action: Action,
    #[serde(default)]
    pub delay_ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaKind {
    PlayPause,
    NextTrack,
    PrevTrack,
    Stop,
    VolumeUp,
    VolumeDown,
    Mute,
}

impl MediaKind {
    pub const ALL: [MediaKind; 7] = [
        MediaKind::PlayPause,
        MediaKind::PrevTrack,
        MediaKind::NextTrack,
        MediaKind::Stop,
        MediaKind::VolumeUp,
        MediaKind::VolumeDown,
        MediaKind::Mute,
    ];

    pub fn label(self) -> &'static str {
        match self {
            MediaKind::PlayPause => "Play / Pause",
            MediaKind::NextTrack => "Next Track",
            MediaKind::PrevTrack => "Previous Track",
            MediaKind::Stop => "Stop",
            MediaKind::VolumeUp => "Volume Up",
            MediaKind::VolumeDown => "Volume Down",
            MediaKind::Mute => "Mute Toggle",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Action {
    None,
    Hotkey {
        ctrl: bool,
        alt: bool,
        shift: bool,
        win: bool,
        key: String,
    },
    MediaKey {
        kind: MediaKind,
    },
    OpenApp {
        path: String,
        args: String,
    },
    OpenUrl {
        url: String,
    },
    RunCommand {
        command: String,
    },
    TypeText {
        text: String,
    },
    SwitchProfile {
        profile: String,
    },
    Mouse {
        kind: MouseKind,
    },
    DeviceControl {
        kind: DeviceControlKind,
    },
    MultiAction {
        steps: Vec<MultiStep>,
    },
    ToggleAction {
        actions: Vec<Action>,
    },
    SystemMonitor {
        metric: SysMetric,
    },
    SwitchAudioOutput,
    SleepPc,
    ShutdownPc,
}

impl Default for Action {
    fn default() -> Self {
        Action::None
    }
}

impl Action {
    pub fn kind_name(&self) -> &'static str {
        match self {
            Action::None => "None",
            Action::Hotkey { .. } => "Hotkey",
            Action::MediaKey { .. } => "Media Key",
            Action::OpenApp { .. } => "Open App",
            Action::OpenUrl { .. } => "Open URL",
            Action::RunCommand { .. } => "Run Command",
            Action::TypeText { .. } => "Type Text",
            Action::SwitchProfile { .. } => "Switch Profile",
            Action::Mouse { .. } => "Mouse Event",
            Action::DeviceControl { .. } => "Device Control",
            Action::MultiAction { .. } => "Multi Action",
            Action::ToggleAction { .. } => "Action Cycle",
            Action::SystemMonitor { .. } => "System Monitor",
            Action::SwitchAudioOutput => "Audio Output",
            Action::SleepPc => "Sleep PC",
            Action::ShutdownPc => "Shutdown PC",
        }
    }
}

fn default_icon_scale() -> f32 {
    0.56
}

pub fn default_streamdeck_icon_for_action(action: &Action) -> Option<IconId> {
    match action {
        Action::None => None,
        Action::MediaKey { kind } => Some(match kind {
            MediaKind::PlayPause => IconId::PlayPause,
            MediaKind::NextTrack => IconId::Next,
            MediaKind::PrevTrack => IconId::Prev,
            MediaKind::Stop => IconId::Stop,
            MediaKind::VolumeUp => IconId::VolumeUp,
            MediaKind::VolumeDown => IconId::VolumeDown,
            MediaKind::Mute => IconId::Mute,
        }),
        Action::Mouse { .. } => Some(IconId::Mouse),
        Action::Hotkey { key, alt, ctrl, shift, win } => {
            let k = key.to_ascii_lowercase();
            if *alt && k == "left" {
                Some(IconId::Back)
            } else if *alt && k == "right" {
                Some(IconId::Forward)
            } else if k == "f5" {
                Some(IconId::Refresh)
            } else if *ctrl && k == "d" {
                Some(IconId::Bookmark)
            } else if *alt && k == "f4" {
                Some(IconId::Close)
            } else if *win && k == "d" {
                Some(IconId::Desktop)
            } else if *win && k == "l" {
                Some(IconId::Lock)
            } else if *win && *shift && k == "s" {
                Some(IconId::Screenshot)
            } else if *ctrl && *shift && k == "esc" {
                Some(IconId::TaskMgr)
            } else {
                Some(IconId::Bolt)
            }
        }
        Action::OpenApp { path, .. } => {
            let p = path.to_ascii_lowercase();
            if p.contains("wt") || p.contains("cmd") || p.contains("powershell") || p.contains("bash") {
                Some(IconId::Terminal)
            } else if p.contains("calc") {
                Some(IconId::Calculator)
            } else if p.contains("code") {
                Some(IconId::Code)
            } else {
                Some(IconId::Folder)
            }
        }
        Action::OpenUrl { .. } => Some(IconId::Globe),
        Action::RunCommand { .. } => Some(IconId::Terminal),
        Action::TypeText { .. } => Some(IconId::Chat),
        Action::SwitchProfile { .. } => Some(IconId::Layers),
        Action::DeviceControl { kind } => Some(match kind {
            DeviceControlKind::BrightnessUp => IconId::BrightnessUp,
            DeviceControlKind::BrightnessDown => IconId::BrightnessDown,
            DeviceControlKind::BrightnessSet(_) => IconId::BrightnessUp,
            DeviceControlKind::Sleep => IconId::Sleep,
            DeviceControlKind::NextProfile | DeviceControlKind::PrevProfile => IconId::Layers,
            DeviceControlKind::NextPage => IconId::Forward,
            DeviceControlKind::PrevPage => IconId::Back,
            DeviceControlKind::HomePage => IconId::Desktop,
            DeviceControlKind::SyncAll => IconId::Refresh,
        }),
        Action::MultiAction { .. } => Some(IconId::MultiAction),
        Action::ToggleAction { .. } => Some(IconId::Cycle),
        Action::SystemMonitor { metric } => Some(match metric {
            SysMetric::Clock | SysMetric::ActiveTime => IconId::Clock,
            SysMetric::Uptime | SysMetric::LastActive => IconId::History,
            _ => IconId::Bolt,
        }),
        Action::SwitchAudioOutput => Some(IconId::AudioSwitch),
        Action::SleepPc => Some(IconId::Sleep),
        Action::ShutdownPc => Some(IconId::Power),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PressActivationMode {
    #[default]
    Instant,
    DoublePress,
    TriplePress,
}

impl PressActivationMode {
    pub const ALL: [PressActivationMode; 3] = [
        PressActivationMode::Instant,
        PressActivationMode::DoublePress,
        PressActivationMode::TriplePress,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PressActivationMode::Instant => "Instant (1 Press)",
            PressActivationMode::DoublePress => "Double Press (2x)",
            PressActivationMode::TriplePress => "Triple Press (3x)",
        }
    }

    pub fn required_presses(self) -> u8 {
        match self {
            PressActivationMode::Instant => 1,
            PressActivationMode::DoublePress => 2,
            PressActivationMode::TriplePress => 3,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyConfig {
    pub label: String,
    pub bg_color: [u8; 3],
    pub fg_color: [u8; 3],
    pub icon_path: Option<String>,
    #[serde(default)]
    pub icon_id: Option<IconId>,
    #[serde(default = "default_icon_scale")]
    pub icon_scale: f32,
    #[serde(default)]
    pub icon_fit: IconFit,
    #[serde(default)]
    pub show_border: bool,
    #[serde(default)]
    pub style: KeyStyle,
    #[serde(default)]
    pub theme: KeyTheme,
    #[serde(default)]
    pub activation_mode: PressActivationMode,
    #[serde(default)]
    pub action: Action,
}

impl Default for KeyConfig {
    fn default() -> Self {
        Self {
            label: String::new(),
            bg_color: [0, 0, 0],
            fg_color: [242, 244, 248],
            icon_path: None,
            icon_id: None,
            icon_scale: default_icon_scale(),
            icon_fit: IconFit::Cover,
            show_border: false,
            style: KeyStyle::Standard,
            theme: KeyTheme::MinimalDark,
            activation_mode: PressActivationMode::Instant,
            action: Action::None,
        }
    }
}

pub const MAX_PAGES: usize = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    /// Page 1 (Home page). Kept as `keys` for backwards compatibility with existing config.json files.
    pub keys: Vec<KeyConfig>,
    /// Additional pages (Page 2, Page 3) up to `MAX_PAGES - 1`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_pages: Vec<Vec<KeyConfig>>,
    #[serde(default)]
    pub active_page: usize,
}

impl Profile {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            keys: vec![KeyConfig::default(); KEY_COUNT],
            extra_pages: Vec::new(),
            active_page: 0,
        }
    }

    pub fn page_count(&self) -> usize {
        1 + self.extra_pages.len()
    }

    pub fn active_page_index(&self) -> usize {
        self.active_page.min(self.page_count().saturating_sub(1))
    }

    pub fn active_keys(&self) -> &[KeyConfig] {
        match self.active_page_index() {
            0 => &self.keys,
            n => &self.extra_pages[n - 1],
        }
    }

    pub fn active_keys_mut(&mut self) -> &mut [KeyConfig] {
        match self.active_page_index() {
            0 => &mut self.keys,
            n => &mut self.extra_pages[n - 1],
        }
    }

    pub fn all_pages_mut(&mut self) -> impl Iterator<Item = &mut Vec<KeyConfig>> {
        std::iter::once(&mut self.keys).chain(self.extra_pages.iter_mut())
    }

    pub fn configured_button_count(&self) -> usize {
        std::iter::once(&self.keys)
            .chain(self.extra_pages.iter())
            .flat_map(|page| page.iter().enumerate())
            .filter(|(k, cfg)| {
                !crate::protocol::is_lcd_only(*k) && !matches!(cfg.action, Action::None)
            })
            .count()
    }

    pub fn add_page(&mut self) -> Option<usize> {
        if self.page_count() >= MAX_PAGES {
            return None;
        }
        self.extra_pages.push(vec![KeyConfig::default(); KEY_COUNT]);
        Some(self.page_count() - 1)
    }

    pub fn remove_page(&mut self, page: usize) -> bool {
        // Page 0 (Home) can never be deleted.
        if page == 0 || page >= self.page_count() {
            return false;
        }
        self.extra_pages.remove(page - 1);
        if self.active_page >= self.page_count() {
            self.active_page = self.page_count() - 1;
        }
        true
    }

    pub fn copy_page_layout(&mut self, from_page: usize, to_page: usize) -> bool {
        let count = self.page_count();
        if from_page >= count || to_page >= count || from_page == to_page {
            return false;
        }
        let cloned = match from_page {
            0 => self.keys.clone(),
            n => self.extra_pages[n - 1].clone(),
        };
        match to_page {
            0 => self.keys = cloned,
            n => self.extra_pages[n - 1] = cloned,
        }
        true
    }

    pub fn normalize(&mut self) {
        self.keys.resize_with(KEY_COUNT, KeyConfig::default);
        self.keys.truncate(KEY_COUNT);
        self.extra_pages.truncate(MAX_PAGES - 1);
        for page in &mut self.extra_pages {
            page.resize_with(KEY_COUNT, KeyConfig::default);
            page.truncate(KEY_COUNT);
        }
        if self.active_page >= self.page_count() {
            self.active_page = 0;
        }
    }
}

fn default_second_screen_size() -> u32 {
    DEFAULT_SECOND_SCREEN_SIZE
}

fn default_true() -> bool {
    true
}

fn default_press_debounce_ms() -> u32 {
    50
}

fn default_custom_shortcut_icon() -> IconId {
    IconId::Bolt
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomShortcut {
    pub name: String,
    #[serde(default)]
    pub label: String,
    #[serde(default = "default_custom_shortcut_icon")]
    pub icon: IconId,
    pub action: Action,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub brightness: u8,
    pub rotation_deg: u16,
    pub key_size_px: u32,
    #[serde(default = "default_second_screen_size")]
    pub second_screen_size_px: u32,
    #[serde(default)]
    pub idle_sleep_mins: u32,
    #[serde(default = "default_press_debounce_ms")]
    pub press_debounce_ms: u32,
    #[serde(default)]
    pub wallpaper_color: [u8; 3],
    #[serde(default)]
    pub icon_theme: KeyTheme,
    #[serde(default)]
    pub icon_pack: IconPack,
    #[serde(default = "default_true")]
    pub show_icon_bg: bool,
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    #[serde(default)]
    pub start_with_windows: bool,
    #[serde(default = "default_true")]
    pub start_minimized: bool,
    pub active_profile: usize,
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub custom_shortcuts: Vec<CustomShortcut>,
}

impl Default for AppConfig {
    fn default() -> Self {
        let mut main = Profile::new("Default");
        main.keys[0] = KeyConfig {
            bg_color: [239, 68, 68],
            fg_color: [255, 255, 255],
            icon_id: Some(IconId::Mute),
            action: Action::MediaKey { kind: MediaKind::Mute },
            ..KeyConfig::default()
        };
        main.keys[1] = KeyConfig {
            bg_color: [0, 0, 0],
            fg_color: [255, 255, 255],
            icon_id: Some(IconId::VolumeDown),
            action: Action::MediaKey { kind: MediaKind::VolumeDown },
            ..KeyConfig::default()
        };
        main.keys[2] = KeyConfig {
            bg_color: [0, 0, 0],
            fg_color: [255, 255, 255],
            icon_id: Some(IconId::VolumeUp),
            action: Action::MediaKey { kind: MediaKind::VolumeUp },
            ..KeyConfig::default()
        };
        main.keys[3] = KeyConfig {
            bg_color: [0, 0, 0],
            fg_color: [34, 197, 94],
            icon_id: Some(IconId::Music),
            action: Action::MediaKey { kind: MediaKind::PlayPause },
            ..KeyConfig::default()
        };
        main.keys[4] = KeyConfig {
            bg_color: [88, 101, 242],
            fg_color: [255, 255, 255],
            icon_id: Some(IconId::Next),
            action: Action::MediaKey { kind: MediaKind::NextTrack },
            ..KeyConfig::default()
        };
        main.keys[5] = KeyConfig {
            bg_color: [0, 0, 0],
            fg_color: [240, 244, 248],
            icon_id: Some(IconId::Bolt),
            ..KeyConfig::default()
        };
        main.keys[6] = KeyConfig {
            bg_color: [139, 92, 246],
            fg_color: [255, 255, 255],
            icon_id: Some(IconId::TaskMgr),
            action: Action::Hotkey {
                ctrl: true,
                alt: false,
                shift: true,
                win: false,
                key: "Esc".into(),
            },
            ..KeyConfig::default()
        };
        main.keys[7] = KeyConfig {
            bg_color: [0, 0, 0],
            fg_color: [255, 255, 255],
            icon_id: Some(IconId::Terminal),
            action: Action::OpenApp {
                path: "wt.exe".into(),
                args: String::new(),
            },
            ..KeyConfig::default()
        };
        main.keys[8] = KeyConfig {
            bg_color: [0, 0, 0],
            fg_color: [255, 255, 255],
            icon_id: Some(IconId::Screenshot),
            action: Action::Hotkey {
                ctrl: false,
                alt: false,
                shift: true,
                win: true,
                key: "S".into(),
            },
            ..KeyConfig::default()
        };
        main.keys[9] = KeyConfig {
            bg_color: [0, 0, 0],
            fg_color: [255, 255, 255],
            icon_id: Some(IconId::Mic),
            ..KeyConfig::default()
        };
        main.keys[10] = KeyConfig {
            bg_color: [0, 0, 0],
            fg_color: [255, 255, 255],
            icon_id: Some(IconId::Camera),
            ..KeyConfig::default()
        };
        main.keys[11] = KeyConfig {
            label: "MAIN".into(),
            bg_color: [0, 0, 0],
            fg_color: [220, 226, 236],
            ..KeyConfig::default()
        };
        main.keys[12] = KeyConfig {
            bg_color: [0, 0, 0],
            fg_color: [255, 255, 255],
            icon_id: Some(IconId::Lock),
            action: Action::Hotkey {
                ctrl: false,
                alt: false,
                shift: false,
                win: true,
                key: "L".into(),
            },
            ..KeyConfig::default()
        };
        main.keys[13] = KeyConfig {
            bg_color: [59, 130, 246],
            fg_color: [255, 255, 255],
            icon_id: Some(IconId::Record),
            ..KeyConfig::default()
        };
        main.keys[14] = KeyConfig {
            bg_color: [0, 0, 0],
            fg_color: [255, 255, 255],
            icon_id: Some(IconId::Desktop),
            action: Action::Hotkey {
                ctrl: false,
                alt: false,
                shift: false,
                win: true,
                key: "D".into(),
            },
            ..KeyConfig::default()
        };
        main.keys[15] = KeyConfig {
            bg_color: [0, 0, 0],
            fg_color: [255, 255, 255],
            icon_id: Some(IconId::BrightnessDown),
            action: Action::DeviceControl {
                kind: DeviceControlKind::BrightnessDown,
            },
            ..KeyConfig::default()
        };
        main.keys[16] = KeyConfig {
            bg_color: [0, 0, 0],
            fg_color: [255, 255, 255],
            icon_id: Some(IconId::BrightnessUp),
            action: Action::DeviceControl {
                kind: DeviceControlKind::BrightnessUp,
            },
            ..KeyConfig::default()
        };
        main.keys[17] = KeyConfig {
            label: "XD100".into(),
            bg_color: [0, 0, 0],
            fg_color: [148, 163, 184],
            ..KeyConfig::default()
        };

        let mut media = Profile::new("Media");
        media.keys[0] = KeyConfig {
            bg_color: [0, 0, 0],
            fg_color: [255, 255, 255],
            icon_id: Some(IconId::Prev),
            action: Action::MediaKey { kind: MediaKind::PrevTrack },
            ..KeyConfig::default()
        };
        media.keys[1] = KeyConfig {
            bg_color: [34, 197, 94],
            fg_color: [255, 255, 255],
            icon_id: Some(IconId::PlayPause),
            action: Action::MediaKey { kind: MediaKind::PlayPause },
            ..KeyConfig::default()
        };
        media.keys[2] = KeyConfig {
            bg_color: [0, 0, 0],
            fg_color: [255, 255, 255],
            icon_id: Some(IconId::Next),
            action: Action::MediaKey { kind: MediaKind::NextTrack },
            ..KeyConfig::default()
        };
        media.keys[3] = KeyConfig {
            bg_color: [0, 0, 0],
            fg_color: [255, 255, 255],
            icon_id: Some(IconId::Back),
            action: Action::SwitchProfile { profile: "Default".into() },
            ..KeyConfig::default()
        };
        media.keys[5] = KeyConfig {
            label: "MEDIA".into(),
            bg_color: [0, 0, 0],
            fg_color: [34, 197, 94],
            ..KeyConfig::default()
        };

        Self {
            brightness: 70,
            rotation_deg: 270,
            key_size_px: DEFAULT_KEY_SIZE,
            second_screen_size_px: DEFAULT_SECOND_SCREEN_SIZE,
            idle_sleep_mins: 0,
            press_debounce_ms: default_press_debounce_ms(),
            wallpaper_color: [0, 0, 0],
            icon_theme: KeyTheme::MinimalDark,
            icon_pack: IconPack::Default,
            show_icon_bg: true,
            close_to_tray: true,
            start_with_windows: false,
            start_minimized: true,
            active_profile: 0,
            profiles: vec![main, media],
            custom_shortcuts: Vec::new(),
        }
    }
}

impl AppConfig {
    pub fn path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("ryunix-deck").join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::path();
        let raw = match fs::read_to_string(&path) {
            Ok(s) => s,
            Err(_) => return Self::default(),
        };
        match serde_json::from_str::<AppConfig>(&raw) {
            Ok(mut cfg) => {
                cfg.normalize();
                cfg
            }
            Err(err) => {
                // Preserve unreadable config instead of silently overwriting it with defaults.
                let backup = path.with_extension("json.corrupt");
                let _ = fs::copy(&path, &backup);
                eprintln!(
                    "ryunix-deck: failed to parse {} ({err}); backed up to {}",
                    path.display(),
                    backup.display()
                );
                Self::default()
            }
        }
    }

    pub fn save(&self) -> Result<(), String> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static SAVE_SEQ: AtomicU64 = AtomicU64::new(0);

        let path = Self::path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create config dir failed: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("serialize config failed: {e}"))?;
        let seq = SAVE_SEQ.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let tmp = path.with_extension(format!("json.{pid}.{seq}.tmp"));
        fs::write(&tmp, json).map_err(|e| format!("write temp config failed: {e}"))?;

        let mut last_err = None;
        for _ in 0..3 {
            match fs::rename(&tmp, &path) {
                Ok(()) => return Ok(()),
                Err(e) => {
                    last_err = Some(e);
                    std::thread::sleep(std::time::Duration::from_millis(15));
                }
            }
        }
        let _ = fs::remove_file(&tmp);
        Err(format!(
            "commit config failed: {}",
            last_err.map_or_else(|| "unknown error".into(), |e| e.to_string())
        ))
    }

    pub fn normalize(&mut self) {
        if self.profiles.is_empty() {
            self.profiles.push(Profile::new("Default"));
        }
        for p in &mut self.profiles {
            p.normalize();
        }
        if self.active_profile >= self.profiles.len() {
            self.active_profile = 0;
        }
        self.brightness = self.brightness.min(100);
        self.press_debounce_ms = self.press_debounce_ms.min(500);
        if self.key_size_px == 0 {
            self.key_size_px = DEFAULT_KEY_SIZE;
        }
        if self.second_screen_size_px == 0 {
            self.second_screen_size_px = DEFAULT_SECOND_SCREEN_SIZE;
        }
    }

    pub fn active(&self) -> &Profile {
        &self.profiles[self.active_profile]
    }

    pub fn active_mut(&mut self) -> &mut Profile {
        &mut self.profiles[self.active_profile]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_theme_and_tray_settings_persist_with_safe_defaults() {
        let mut cfg = AppConfig::default();
        cfg.icon_theme = KeyTheme::WindowsUltra;
        cfg.icon_pack = IconPack::Logo;
        cfg.close_to_tray = false;
        cfg.start_with_windows = true;
        cfg.start_minimized = false;

        let json = serde_json::to_string(&cfg).expect("serialize config");
        let loaded: AppConfig = serde_json::from_str(&json).expect("deserialize config");
        assert_eq!(loaded.icon_theme, KeyTheme::WindowsUltra);
        assert_eq!(loaded.icon_pack, IconPack::Logo);
        assert!(!loaded.close_to_tray);
        assert!(loaded.start_with_windows);
        assert!(!loaded.start_minimized);

        // Old configs without the new fields must still deserialize cleanly.
        let legacy = r#"{"brightness":50,"rotation_deg":270,"key_size_px":85,"active_profile":0,"profiles":[{"name":"Default","keys":[]}]}"#;
        let mut legacy_cfg: AppConfig = serde_json::from_str(legacy).expect("deserialize legacy");
        legacy_cfg.normalize();
        assert_eq!(legacy_cfg.icon_theme, KeyTheme::MinimalDark);
        assert_eq!(legacy_cfg.icon_pack, IconPack::Default);
        assert!(legacy_cfg.close_to_tray);
        assert!(!legacy_cfg.start_with_windows);
        assert!(legacy_cfg.start_minimized);
        assert_eq!(legacy_cfg.press_debounce_ms, 50);
        assert_eq!(
            legacy_cfg.profiles[0].keys[0].activation_mode,
            PressActivationMode::Instant
        );
    }

    #[test]
    fn press_debounce_and_activation_mode_persist_and_clamp() {
        let mut cfg = AppConfig::default();
        cfg.press_debounce_ms = 900;
        cfg.profiles[0].keys[2].activation_mode = PressActivationMode::TriplePress;
        cfg.normalize();
        assert_eq!(cfg.press_debounce_ms, 500);

        let json = serde_json::to_string(&cfg).expect("serialize");
        let loaded: AppConfig = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(loaded.press_debounce_ms, 500);
        assert_eq!(
            loaded.profiles[0].keys[2].activation_mode,
            PressActivationMode::TriplePress
        );
    }

    #[test]
    fn profile_pages_cap_at_three_normalize_and_persist() {
        let mut p = Profile::new("Work");
        p.keys[0].label = "P1".into();
        assert_eq!(p.page_count(), 1);
        assert_eq!(p.active_page_index(), 0);

        assert_eq!(p.add_page(), Some(1));
        assert_eq!(p.add_page(), Some(2));
        assert_eq!(p.add_page(), None);
        assert_eq!(p.page_count(), MAX_PAGES);

        p.active_page = 1;
        p.active_keys_mut()[0].label = "P2".into();
        p.active_page = 2;
        p.active_keys_mut()[0].label = "P3".into();

        // Overflow and out-of-range active_page are clamped by normalize.
        p.extra_pages.push(vec![KeyConfig::default(); KEY_COUNT]);
        p.active_page = 99;
        p.normalize();
        assert_eq!(p.page_count(), MAX_PAGES);
        assert_eq!(p.active_page, 0);

        // Home (page 0) can never be deleted, even when extra pages exist.
        assert!(!p.remove_page(0));
        assert_eq!(p.page_count(), MAX_PAGES);
        assert_eq!(p.keys[0].label, "P1");

        // Removing Page 2 (index 1) keeps Home and shifts Page 3 down to index 1.
        assert!(p.remove_page(1));
        assert_eq!(p.page_count(), 2);
        assert_eq!(p.keys[0].label, "P1");
        assert_eq!(p.extra_pages[0][0].label, "P3");
        assert!(p.remove_page(1));
        assert_eq!(p.page_count(), 1);
        assert!(!p.remove_page(0));

        // Page navigation actions round-trip via serde.
        for kind in [
            DeviceControlKind::NextPage,
            DeviceControlKind::PrevPage,
            DeviceControlKind::HomePage,
        ] {
            let act = Action::DeviceControl { kind };
            let json = serde_json::to_string(&act).expect("serialize page action");
            let parsed: Action = serde_json::from_str(&json).expect("deserialize page action");
            assert_eq!(parsed, act);
        }
    }

    #[test]
    fn copy_page_layout_clones_all_slots_and_guards_bounds() {
        let mut p = Profile::new("Work");
        p.keys[0].label = "HOME0".into();
        p.keys[5].label = "HOME5".into();
        let p2 = p.add_page().expect("add page 2");
        assert_eq!(p2, 1);

        assert!(!p.copy_page_layout(0, 0));
        assert!(!p.copy_page_layout(0, 5));
        assert!(!p.copy_page_layout(5, 0));

        assert!(p.copy_page_layout(0, 1));
        assert_eq!(p.extra_pages[0][0].label, "HOME0");
        assert_eq!(p.extra_pages[0][5].label, "HOME5");

        // Deep clone: mutating target must not affect source.
        p.extra_pages[0][0].label = "EDITED".into();
        assert_eq!(p.keys[0].label, "HOME0");

        // Reverse copy (Page 2 -> Home).
        assert!(p.copy_page_layout(1, 0));
        assert_eq!(p.keys[0].label, "EDITED");
    }

    #[test]
    fn custom_shortcuts_default_empty_and_roundtrip() {
        let cfg = AppConfig::default();
        assert!(cfg.custom_shortcuts.is_empty());

        let mut with_sc = cfg.clone();
        with_sc.custom_shortcuts.push(CustomShortcut {
            name: "Shutdown PC".into(),
            label: "OFF".into(),
            icon: IconId::Power,
            action: Action::RunCommand {
                command: "shutdown /s /t 0".into(),
            },
        });
        let json = serde_json::to_string(&with_sc).expect("serialize config");
        let parsed: AppConfig = serde_json::from_str(&json).expect("deserialize config");
        assert_eq!(parsed.custom_shortcuts.len(), 1);
        assert_eq!(parsed.custom_shortcuts[0].name, "Shutdown PC");
        assert_eq!(parsed.custom_shortcuts[0].icon, IconId::Power);

        // Legacy config JSON without custom_shortcuts field still loads cleanly.
        let mut val: serde_json::Value = serde_json::from_str(&json).expect("parse value");
        val.as_object_mut().unwrap().remove("custom_shortcuts");
        let legacy: AppConfig = serde_json::from_value(val).expect("deserialize legacy config");
        assert!(legacy.custom_shortcuts.is_empty());
    }
}
