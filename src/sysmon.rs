use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Idle threshold before Active Time resets and commits the finished session to Last Active.
pub const IDLE_RESET_SECS: u64 = 15 * 60;
/// Minimum session duration required to overwrite an existing non-zero Last Active value.
const MIN_LAST_ACTIVE_SECS: u64 = 60;
const ACTIVE_SAVE_INTERVAL_SECS: u64 = 60;
const ACTIVE_GOAL_SECS: f32 = 8.0 * 3600.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SysMetric {
    Cpu,
    Ram,
    Gpu,
    GpuTemp,
    Disk,
    NetDown,
    NetUp,
    Battery,
    Clock,
    Uptime,
    ActiveTime,
    LastActive,
}

impl SysMetric {
    pub const ALL: [SysMetric; 12] = [
        SysMetric::Cpu,
        SysMetric::Ram,
        SysMetric::Gpu,
        SysMetric::GpuTemp,
        SysMetric::Disk,
        SysMetric::NetDown,
        SysMetric::NetUp,
        SysMetric::Battery,
        SysMetric::Clock,
        SysMetric::Uptime,
        SysMetric::ActiveTime,
        SysMetric::LastActive,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SysMetric::Cpu => "CPU Usage",
            SysMetric::Ram => "RAM Usage",
            SysMetric::Gpu => "GPU Usage",
            SysMetric::GpuTemp => "GPU Temp",
            SysMetric::Disk => "Disk (C:)",
            SysMetric::NetDown => "Net Down",
            SysMetric::NetUp => "Net Up",
            SysMetric::Battery => "Battery",
            SysMetric::Clock => "Clock",
            SysMetric::Uptime => "Uptime",
            SysMetric::ActiveTime => "Active Time",
            SysMetric::LastActive => "Last Active",
        }
    }

    pub fn short_header(self) -> &'static str {
        match self {
            SysMetric::Cpu => "CPU",
            SysMetric::Ram => "RAM",
            SysMetric::Gpu => "GPU",
            SysMetric::GpuTemp => "GPU °C",
            SysMetric::Disk => "DISK",
            SysMetric::NetDown => "DOWN",
            SysMetric::NetUp => "UP",
            SysMetric::Battery => "BATT",
            SysMetric::Clock => "TIME",
            SysMetric::Uptime => "UPTIME",
            SysMetric::ActiveTime => "ACTIVE",
            SysMetric::LastActive => "LAST ACT",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            SysMetric::Cpu => "Live CPU load across all cores.",
            SysMetric::Ram => "System memory usage (% of installed RAM).",
            SysMetric::Gpu => "NVIDIA GPU utilization via nvidia-smi.",
            SysMetric::GpuTemp => "NVIDIA GPU core temperature (°C).",
            SysMetric::Disk => "Used space percentage on drive C:.",
            SysMetric::NetDown => "Live network download throughput.",
            SysMetric::NetUp => "Live network upload throughput.",
            SysMetric::Battery => "Battery charge level (or AC when plugged in without battery).",
            SysMetric::Clock => "Local PC clock (HH:MM).",
            SysMetric::Uptime => "Time since Windows last booted.",
            SysMetric::ActiveTime => {
                "Starts on mouse/keyboard activity. Resets after 15 min idle and saves the session to Last Active (single ~100 B file, no growing logs)."
            }
            SysMetric::LastActive => {
                "Duration of your previous active session before the 15 min idle reset (stored in ~100 B active_time.json, no growing logs)."
            }
        }
    }

    pub fn default_accent(self) -> [u8; 3] {
        match self {
            SysMetric::Cpu => [88, 178, 255],      // electric cyan-blue
            SysMetric::Ram => [234, 179, 86],      // warm amber (matches HEALTH gauge)
            SysMetric::Gpu => [52, 211, 153],      // emerald mint
            SysMetric::GpuTemp => [248, 113, 113], // coral red
            SysMetric::Disk => [167, 139, 250],    // violet
            SysMetric::NetDown => [56, 189, 248],  // sky blue
            SysMetric::NetUp => [192, 132, 252],   // lavender
            SysMetric::Battery => [74, 222, 128],  // green
            SysMetric::Clock => [240, 244, 248],   // crisp white
            SysMetric::Uptime => [148, 163, 184],  // slate
            SysMetric::ActiveTime => [224, 179, 92], // warm gold (matches LiquidGauge fallback)
            SysMetric::LastActive => [167, 139, 250], // violet
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SystemSnapshot {
    pub cpu_pct: f32,
    pub ram_pct: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub gpu_pct: Option<f32>,
    pub gpu_temp_c: Option<f32>,
    pub disk_pct: f32,
    pub net_down_kbps: f32,
    pub net_up_kbps: f32,
    pub battery_pct: Option<f32>,
    pub battery_charging: bool,
    pub clock_hhmm: String,
    pub uptime_text: String,
    pub active_secs: u64,
    pub last_active_secs: u64,
}

impl SystemSnapshot {
    /// Returns `(percent_0_to_100, big_value_text, default_header)`.
    pub fn format_metric(&self, metric: SysMetric) -> (f32, String, &'static str) {
        match metric {
            SysMetric::Cpu => (
                self.cpu_pct.clamp(0.0, 100.0),
                format!("{:.0}%", self.cpu_pct),
                "CPU",
            ),
            SysMetric::Ram => (
                self.ram_pct.clamp(0.0, 100.0),
                format!("{:.0}%", self.ram_pct),
                "RAM",
            ),
            SysMetric::Gpu => match self.gpu_pct {
                Some(v) => (v.clamp(0.0, 100.0), format!("{v:.0}%"), "GPU"),
                None => (0.0, "N/A".into(), "GPU"),
            },
            SysMetric::GpuTemp => match self.gpu_temp_c {
                Some(t) => (t.clamp(0.0, 100.0), format!("{t:.0}°"), "GPU °C"),
                None => (0.0, "N/A".into(), "GPU °C"),
            },
            SysMetric::Disk => (
                self.disk_pct.clamp(0.0, 100.0),
                format!("{:.0}%", self.disk_pct),
                "DISK",
            ),
            SysMetric::NetDown => {
                let pct = (self.net_down_kbps / 10240.0 * 100.0).clamp(0.0, 100.0);
                (pct, format_rate(self.net_down_kbps), "DOWN")
            }
            SysMetric::NetUp => {
                let pct = (self.net_up_kbps / 5120.0 * 100.0).clamp(0.0, 100.0);
                (pct, format_rate(self.net_up_kbps), "UP")
            }
            SysMetric::Battery => match self.battery_pct {
                Some(v) => (
                    v.clamp(0.0, 100.0),
                    format!("{v:.0}%"),
                    if self.battery_charging { "CHG" } else { "BATT" },
                ),
                None => (100.0, "AC".into(), "POWER"),
            },
            SysMetric::Clock => (100.0, self.clock_hhmm.clone(), "TIME"),
            SysMetric::Uptime => (100.0, self.uptime_text.clone(), "UPTIME"),
            SysMetric::ActiveTime => (6.0, format_duration_compact(self.active_secs), "ACTIVE"),
            SysMetric::LastActive => {
                let pct = if self.last_active_secs == 0 {
                    0.0
                } else {
                    ((self.last_active_secs as f32 / ACTIVE_GOAL_SECS) * 100.0).clamp(6.0, 100.0)
                };
                let text = if self.last_active_secs == 0 {
                    "--".into()
                } else {
                    format_duration_compact(self.last_active_secs)
                };
                (pct, text, "LAST ACT")
            }
        }
    }
}

pub fn format_duration_compact(secs: u64) -> String {
    if secs == 0 {
        return "0m".into();
    }
    if secs < 60 {
        return format!("{secs}s");
    }
    let mins = secs / 60;
    let hrs = mins / 60;
    let days = hrs / 24;
    if days > 0 {
        format!("{days}d{}h", hrs % 24)
    } else if hrs > 0 {
        format!("{hrs}h{:02}m", mins % 60)
    } else {
        format!("{mins}m")
    }
}

/// Fixed-size single-record state persisted to `%APPDATA%\ryunix-deck\active_time.json` (~100 B).
/// Always overwritten atomically — never appends logs or history arrays.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ActiveTimeState {
    session_start_unix: u64,
    last_input_unix: u64,
    last_active_secs: u64,
    last_tick_unix: u64,
}

#[derive(Debug, Clone, Default)]
struct ActiveTracker {
    state: ActiveTimeState,
    last_save_unix: u64,
}

impl ActiveTracker {
    fn path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("ryunix-deck").join("active_time.json")
    }

    fn load() -> Self {
        let path = Self::path();
        let state = fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<ActiveTimeState>(&raw).ok())
            .unwrap_or_default();
        Self {
            state,
            last_save_unix: 0,
        }
    }

    fn save(&self) {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string(&self.state) {
            let tmp = path.with_extension("json.tmp");
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, &path);
            }
        }
    }

    fn current_active_secs(&self) -> u64 {
        if self.state.session_start_unix == 0 {
            0
        } else {
            self.state
                .last_input_unix
                .saturating_sub(self.state.session_start_unix)
        }
    }

    fn commit_and_reset(&mut self) {
        let completed = self.current_active_secs();
        if completed >= MIN_LAST_ACTIVE_SECS
            || (completed > 0 && self.state.last_active_secs == 0)
        {
            self.state.last_active_secs = completed;
        }
        self.state.session_start_unix = 0;
        self.state.last_input_unix = 0;
    }

    /// Evaluates one sample. Returns `(active_secs, last_active_secs, should_save)`.
    fn tick(&mut self, now_unix: u64, idle_secs: u64) -> (u64, u64, bool) {
        let mut dirty = false;

        // Handle PC sleep or app restart after >= 15 min without input.
        if self.state.session_start_unix > 0
            && self.state.last_input_unix > 0
            && now_unix.saturating_sub(self.state.last_input_unix) >= IDLE_RESET_SECS
        {
            self.commit_and_reset();
            dirty = true;
        }

        let active_secs = if idle_secs >= IDLE_RESET_SECS {
            if self.state.session_start_unix > 0 {
                self.commit_and_reset();
                dirty = true;
            }
            0
        } else {
            let input_unix = now_unix.saturating_sub(idle_secs);
            if self.state.session_start_unix == 0 {
                self.state.session_start_unix = input_unix;
                dirty = true;
            }
            if input_unix > self.state.last_input_unix {
                self.state.last_input_unix = input_unix;
            }
            self.current_active_secs()
        };

        self.state.last_tick_unix = now_unix;

        let should_save = dirty
            || (self.state.session_start_unix > 0
                && now_unix.saturating_sub(self.last_save_unix) >= ACTIVE_SAVE_INTERVAL_SECS);
        if should_save {
            self.last_save_unix = now_unix;
        }

        (active_secs, self.state.last_active_secs, should_save)
    }
}

fn shared_active_tracker() -> &'static Mutex<ActiveTracker> {
    static TRACKER: OnceLock<Mutex<ActiveTracker>> = OnceLock::new();
    TRACKER.get_or_init(|| Mutex::new(ActiveTracker::load()))
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn format_rate(kbps: f32) -> String {
    if kbps >= 1024.0 {
        format!("{:.1}M", kbps / 1024.0)
    } else if kbps >= 10.0 {
        format!("{:.0}K", kbps)
    } else {
        format!("{:.1}K", kbps.max(0.0))
    }
}

#[derive(Default)]
struct GpuSample {
    util_pct: Option<f32>,
    temp_c: Option<f32>,
}

pub struct SysMonitor {
    snapshot: SystemSnapshot,
    last_poll: Instant,
    prev_cpu: Option<(u64, u64, u64)>,
    prev_net: Option<(Instant, u64, u64)>,
    gpu_shared: Arc<Mutex<GpuSample>>,
}

impl SysMonitor {
    pub fn new() -> Self {
        let gpu_shared = Arc::new(Mutex::new(GpuSample::default()));
        #[cfg(target_os = "windows")]
        {
            let shared = Arc::clone(&gpu_shared);
            let _ = thread::Builder::new()
                .name("gpu-monitor".into())
                .spawn(move || gpu_poll_loop(shared));
        }

        let mut mon = Self {
            snapshot: SystemSnapshot::default(),
            last_poll: Instant::now() - Duration::from_secs(10),
            prev_cpu: None,
            prev_net: None,
            gpu_shared,
        };
        mon.poll_now();
        mon
    }

    pub fn snapshot(&self) -> &SystemSnapshot {
        &self.snapshot
    }

    /// Returns `true` if a fresh sample was collected on this call.
    pub fn maybe_poll(&mut self, interval: Duration) -> bool {
        if self.last_poll.elapsed() < interval {
            return false;
        }
        self.poll_now();
        true
    }

    pub fn poll_now(&mut self) {
        self.last_poll = Instant::now();
        #[cfg(target_os = "windows")]
        {
            self.snapshot.cpu_pct = self.sample_cpu();
            let (ram_pct, used_gb, total_gb) = sample_ram();
            self.snapshot.ram_pct = ram_pct;
            self.snapshot.ram_used_gb = used_gb;
            self.snapshot.ram_total_gb = total_gb;
            self.snapshot.disk_pct = sample_disk_c();
            let (down, up) = self.sample_net();
            self.snapshot.net_down_kbps = down;
            self.snapshot.net_up_kbps = up;
            let (batt, chg) = sample_battery();
            self.snapshot.battery_pct = batt;
            self.snapshot.battery_charging = chg;
            self.snapshot.clock_hhmm = sample_clock();
            self.snapshot.uptime_text = sample_uptime();
            let (active_secs, last_active_secs) = sample_active_time();
            self.snapshot.active_secs = active_secs;
            self.snapshot.last_active_secs = last_active_secs;
        }
        if let Ok(g) = self.gpu_shared.lock() {
            self.snapshot.gpu_pct = g.util_pct;
            self.snapshot.gpu_temp_c = g.temp_c;
        }
    }

    #[cfg(target_os = "windows")]
    fn sample_cpu(&mut self) -> f32 {
        use windows_sys::Win32::Foundation::FILETIME;
        use windows_sys::Win32::System::Threading::GetSystemTimes;

        let to_u64 = |ft: FILETIME| ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64);
        let (mut idle, mut kernel, mut user) = unsafe {
            (
                std::mem::zeroed::<FILETIME>(),
                std::mem::zeroed::<FILETIME>(),
                std::mem::zeroed::<FILETIME>(),
            )
        };
        if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
            return self.snapshot.cpu_pct;
        }
        let i = to_u64(idle);
        let k = to_u64(kernel);
        let u = to_u64(user);
        let pct = if let Some((pi, pk, pu)) = self.prev_cpu {
            let di = i.saturating_sub(pi);
            let dk = k.saturating_sub(pk);
            let du = u.saturating_sub(pu);
            let total = dk.saturating_add(du);
            if total > 0 {
                (total.saturating_sub(di) as f32 / total as f32 * 100.0).clamp(0.0, 100.0)
            } else {
                0.0
            }
        } else {
            0.0
        };
        self.prev_cpu = Some((i, k, u));
        pct
    }

    #[cfg(target_os = "windows")]
    fn sample_net(&mut self) -> (f32, f32) {
        use windows_sys::Win32::NetworkManagement::IpHelper::{GetIfTable, MIB_IFTABLE};

        let mut size: u32 = 0;
        let _ = unsafe { GetIfTable(std::ptr::null_mut(), &mut size, 0) };
        if size == 0 || size > 4 * 1024 * 1024 {
            return (0.0, 0.0);
        }
        let mut buf = vec![0u8; size as usize];
        let rc = unsafe { GetIfTable(buf.as_mut_ptr() as *mut MIB_IFTABLE, &mut size, 0) };
        if rc != 0 {
            return (0.0, 0.0);
        }
        let table = unsafe { &*(buf.as_ptr() as *const MIB_IFTABLE) };
        let count = table.dwNumEntries as usize;
        let rows_ptr = table.table.as_ptr();
        let mut rx_total = 0u64;
        let mut tx_total = 0u64;
        for i in 0..count {
            let row = unsafe { &*rows_ptr.add(i) };
            // Skip loopback (type 24) and disconnected interfaces.
            if row.dwType == 24 || row.dwOperStatus < 4 {
                continue;
            }
            rx_total = rx_total.saturating_add(row.dwInOctets as u64);
            tx_total = tx_total.saturating_add(row.dwOutOctets as u64);
        }

        let now = Instant::now();
        let rates = if let Some((prev_t, prev_rx, prev_tx)) = self.prev_net {
            let dt = now.duration_since(prev_t).as_secs_f32().max(0.1);
            let rx_kbps = rx_total.saturating_sub(prev_rx) as f32 / 1024.0 / dt;
            let tx_kbps = tx_total.saturating_sub(prev_tx) as f32 / 1024.0 / dt;
            (rx_kbps, tx_kbps)
        } else {
            (0.0, 0.0)
        };
        self.prev_net = Some((now, rx_total, tx_total));
        rates
    }
}

#[cfg(target_os = "windows")]
fn sample_ram() -> (f32, f32, f32) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut mem: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    mem.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut mem) } == 0 {
        return (0.0, 0.0, 0.0);
    }
    let total = mem.ullTotalPhys as f64 / (1024.0 * 1024.0 * 1024.0);
    let avail = mem.ullAvailPhys as f64 / (1024.0 * 1024.0 * 1024.0);
    let used = (total - avail).max(0.0);
    (mem.dwMemoryLoad as f32, used as f32, total as f32)
}

#[cfg(target_os = "windows")]
fn sample_disk_c() -> f32 {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let root: [u16; 4] = [b'C' as u16, b':' as u16, b'\\' as u16, 0];
    let (mut avail, mut total, mut free) = (0u64, 0u64, 0u64);
    if unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut avail, &mut total, &mut free) } == 0
        || total == 0
    {
        return 0.0;
    }
    let used = total.saturating_sub(free);
    (used as f64 / total as f64 * 100.0) as f32
}

#[cfg(target_os = "windows")]
fn sample_battery() -> (Option<f32>, bool) {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut st: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    if unsafe { GetSystemPowerStatus(&mut st) } == 0 {
        return (None, false);
    }
    if st.BatteryFlag & 128 != 0 || st.BatteryLifePercent == 255 {
        return (None, false);
    }
    let charging = st.ACLineStatus == 1;
    (Some(st.BatteryLifePercent as f32), charging)
}

#[cfg(target_os = "windows")]
fn sample_clock() -> String {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut st) };
    format!("{:02}:{:02}", st.wHour, st.wMinute)
}

#[cfg(target_os = "windows")]
fn sample_uptime() -> String {
    use windows_sys::Win32::System::SystemInformation::GetTickCount64;
    let secs = unsafe { GetTickCount64() } / 1000;
    let mins = secs / 60;
    let hrs = mins / 60;
    let days = hrs / 24;
    if days > 0 {
        format!("{}d{}h", days, hrs % 24)
    } else if hrs > 0 {
        format!("{}h{}m", hrs, mins % 60)
    } else {
        format!("{}m", mins)
    }
}

#[cfg(target_os = "windows")]
fn sample_active_time() -> (u64, u64) {
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

    let mut lii = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    let Ok(mut tracker) = shared_active_tracker().lock() else {
        return (0, 0);
    };
    // Skip resetting on transient Win32 GetLastInputInfo failures (e.g. UAC / secure desktop).
    if unsafe { GetLastInputInfo(&mut lii) } == 0 {
        return (tracker.current_active_secs(), tracker.state.last_active_secs);
    }
    let now_tick = unsafe { GetTickCount() };
    let idle_secs = (now_tick.wrapping_sub(lii.dwTime) / 1000) as u64;
    let now_unix = now_unix_secs();
    let (active, last, should_save) = tracker.tick(now_unix, idle_secs);
    if should_save {
        tracker.save();
    }
    (active, last)
}

#[cfg(target_os = "windows")]
fn gpu_poll_loop(shared: Arc<Mutex<GpuSample>>) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let mut has_nvidia = true;
    while has_nvidia {
        let out = std::process::Command::new("nvidia-smi")
            .args([
                "--query-gpu=utilization.gpu,temperature.gpu",
                "--format=csv,noheader,nounits",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        match out {
            Ok(res) if res.status.success() => {
                let text = String::from_utf8_lossy(&res.stdout);
                if let Some(line) = text.lines().next() {
                    let mut parts = line.split(',').map(|s| s.trim().parse::<f32>().ok());
                    let util = parts.next().flatten();
                    let temp = parts.next().flatten();
                    if let Ok(mut g) = shared.lock() {
                        g.util_pct = util;
                        g.temp_c = temp;
                    }
                }
            }
            Err(_) => {
                has_nvidia = false;
            }
            _ => {}
        }
        if has_nvidia {
            thread::sleep(Duration::from_secs(2));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sys_monitor_polls_without_panic() {
        let mut mon = SysMonitor::new();
        mon.poll_now();
        let snap = mon.snapshot();
        assert!(snap.ram_pct >= 0.0 && snap.ram_pct <= 100.0);
        assert!(snap.disk_pct >= 0.0 && snap.disk_pct <= 100.0);
        assert!(snap.clock_hhmm.contains(':'));
    }

    #[test]
    fn active_tracker_starts_accumulates_resets_and_stays_compact() {
        let mut tr = ActiveTracker::default();

        // Initially idle past 15 min -> stays at 0.
        let (a, l, save) = tr.tick(1000, IDLE_RESET_SECS);
        assert_eq!((a, l, save), (0, 0, false));

        // User moves mouse -> session starts.
        let (a, l, save) = tr.tick(1010, 0);
        assert_eq!((a, l, save), (0, 0, true));

        // Poll periodically across 1h of active work -> tracks start-to-last-input span.
        for t in (1310..4610).step_by(300) {
            let _ = tr.tick(t, 2);
        }
        let (a, l, _) = tr.tick(4610, 2);
        assert_eq!((a, l), (3598, 0));

        // 5 min idle (< 15 min) -> stays active without inflating into the idle tail.
        let (a, l, _) = tr.tick(4910, 302);
        assert_eq!((a, l), (3598, 0));

        // 15 min idle -> commits exact same active duration (no backward jump) & resets.
        let (a, l, save) = tr.tick(5510, IDLE_RESET_SECS);
        assert_eq!((a, l, save), (0, 3598, true));

        // Single brief mouse bump or stray <60s nudge then 15 min idle must NOT clobber last_active_secs.
        let _ = tr.tick(6000, 0);
        let _ = tr.tick(6005, 0);
        let (a, l, save) = tr.tick(6905, IDLE_RESET_SECS);
        assert_eq!((a, l, save), (0, 3598, true));

        // Sleep/restart gap >= 15 min also commits & resets.
        let _ = tr.tick(7000, 0);
        let _ = tr.tick(7300, 0);
        let (a, l, save) = tr.tick(9000, 0);
        assert_eq!(l, 300);
        assert_eq!(a, 0);
        assert!(save);

        // Resume within < 15 min keeps ongoing session.
        let (a, _, _) = tr.tick(9120, 0);
        assert_eq!(a, 120);

        // Compact duration formatting.
        assert_eq!(format_duration_compact(0), "0m");
        assert_eq!(format_duration_compact(45), "45s");
        assert_eq!(format_duration_compact(12 * 60), "12m");
        assert_eq!(format_duration_compact(3600 + 5 * 60), "1h05m");
        assert_eq!(format_duration_compact(25 * 3600), "1d1h");

        // Constant-size JSON payload (no unbounded growth).
        let json = serde_json::to_string(&tr.state).expect("serialize active state");
        assert!(json.len() < 160, "state json too large: {}", json.len());
    }

    #[test]
    fn active_time_metric_uses_fixed_bottom_line_percent() {
        let snap = SystemSnapshot {
            active_secs: 4 * 3600,
            ..SystemSnapshot::default()
        };
        let (pct, text, hdr) = snap.format_metric(SysMetric::ActiveTime);
        assert_eq!(pct, 6.0);
        assert_eq!(text, "4h00m");
        assert_eq!(hdr, "ACTIVE");

        let zero_snap = SystemSnapshot::default();
        assert_eq!(zero_snap.format_metric(SysMetric::ActiveTime).0, 6.0);
        assert_eq!(SysMetric::ActiveTime.default_accent(), [224, 179, 92]);
    }
}
