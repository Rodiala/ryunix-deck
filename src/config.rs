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
    SyncAll,
}

impl DeviceControlKind {
    pub const ALL_PRESETS: [DeviceControlKind; 7] = [
        DeviceControlKind::BrightnessUp,
        DeviceControlKind::BrightnessDown,
        DeviceControlKind::BrightnessSet(50),
        DeviceControlKind::Sleep,
        DeviceControlKind::NextProfile,
        DeviceControlKind::PrevProfile,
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
    SleepPc,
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
            Action::SleepPc => "Sleep PC",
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
            DeviceControlKind::SyncAll => IconId::Refresh,
        }),
        Action::MultiAction { .. } => Some(IconId::MultiAction),
        Action::ToggleAction { .. } => Some(IconId::Cycle),
        Action::SystemMonitor { metric } => Some(match metric {
            SysMetric::Clock | SysMetric::ActiveTime => IconId::Clock,
            SysMetric::Uptime | SysMetric::LastActive => IconId::History,
            _ => IconId::Bolt,
        }),
        Action::SleepPc => Some(IconId::Sleep),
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub keys: Vec<KeyConfig>,
}

impl Profile {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            keys: vec![KeyConfig::default(); KEY_COUNT],
        }
    }

    pub fn normalize(&mut self) {
        self.keys.resize_with(KEY_COUNT, KeyConfig::default);
        self.keys.truncate(KEY_COUNT);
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
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    #[serde(default)]
    pub start_with_windows: bool,
    #[serde(default = "default_true")]
    pub start_minimized: bool,
    pub active_profile: usize,
    pub profiles: Vec<Profile>,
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
            close_to_tray: true,
            start_with_windows: false,
            start_minimized: true,
            active_profile: 0,
            profiles: vec![main, media],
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
        let Ok(raw) = fs::read_to_string(&path) else {
            return Self::default();
        };
        let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&raw) else {
            return Self::default();
        };
        cfg.normalize();
        cfg
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create config dir failed: {e}"))?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("serialize config failed: {e}"))?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json).map_err(|e| format!("write temp config failed: {e}"))?;
        fs::rename(&tmp, &path).map_err(|e| format!("commit config failed: {e}"))?;
        Ok(())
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
        cfg.close_to_tray = false;
        cfg.start_with_windows = true;
        cfg.start_minimized = false;

        let json = serde_json::to_string(&cfg).expect("serialize config");
        let loaded: AppConfig = serde_json::from_str(&json).expect("deserialize config");
        assert_eq!(loaded.icon_theme, KeyTheme::WindowsUltra);
        assert!(!loaded.close_to_tray);
        assert!(loaded.start_with_windows);
        assert!(!loaded.start_minimized);

        // Old configs without the new fields must still deserialize cleanly.
        let legacy = r#"{"brightness":50,"rotation_deg":270,"key_size_px":85,"active_profile":0,"profiles":[{"name":"Default","keys":[]}]}"#;
        let mut legacy_cfg: AppConfig = serde_json::from_str(legacy).expect("deserialize legacy");
        legacy_cfg.normalize();
        assert_eq!(legacy_cfg.icon_theme, KeyTheme::MinimalDark);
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
}
