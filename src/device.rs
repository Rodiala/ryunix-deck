use hidapi::{HidApi, HidDevice, HidError};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::actions::{self, ActionOutcome, PressDebouncer, PressDecision, PressInputTracker};
use crate::config::{Action, AppConfig, DeviceControlKind};
use crate::protocol::{self, KEY_COUNT, PID, REPORT_SIZE, USAGE_ID, USAGE_PAGE, VID};
use crate::render;
use crate::sysmon::SysMonitor;

#[derive(Debug, Clone)]
pub enum DeviceCommand {
    SetBrightness(u8),
    SetKeyImages(Vec<(usize, Vec<u8>)>),
    SetWallpaper(Vec<u8>),
    RestoreFactoryLogo,
    ClearAll,
    ClearKey(usize),
    Sleep,
    Wake,
    SystemSuspended(bool),
    SessionLocked(bool),
    SyncFromShared,
    BgSwitchProfile(String),
    BgDeviceControl(DeviceControlKind),
    Reconnect,
    Shutdown,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct PowerState {
    system_suspended: bool,
    session_locked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PowerAction {
    None,
    BlankAndSleep,
    BlankOnly,
    WakeAndBlank,
    WakeAndRestore,
}

impl PowerState {
    fn is_blanked(&self) -> bool {
        self.system_suspended || self.session_locked
    }

    fn set_system_suspended(&mut self, suspended: bool) -> PowerAction {
        let was_blanked = self.is_blanked();
        self.system_suspended = suspended;
        if suspended {
            PowerAction::BlankAndSleep
        } else if self.is_blanked() {
            PowerAction::WakeAndBlank
        } else if was_blanked {
            PowerAction::WakeAndRestore
        } else {
            PowerAction::None
        }
    }

    fn set_session_locked(&mut self, locked: bool) -> PowerAction {
        let was_blanked = self.is_blanked();
        self.session_locked = locked;
        if locked {
            if self.system_suspended {
                PowerAction::None
            } else {
                PowerAction::BlankOnly
            }
        } else if !self.is_blanked() && was_blanked {
            PowerAction::WakeAndRestore
        } else {
            PowerAction::None
        }
    }
}

fn should_drop_while_blanked(cmd: &DeviceCommand, power_state: PowerState) -> bool {
    if !power_state.is_blanked() {
        return false;
    }
    matches!(
        cmd,
        DeviceCommand::SetBrightness(_)
            | DeviceCommand::SetKeyImages(_)
            | DeviceCommand::SetWallpaper(_)
            | DeviceCommand::RestoreFactoryLogo
            | DeviceCommand::ClearAll
            | DeviceCommand::ClearKey(_)
            | DeviceCommand::Wake
            | DeviceCommand::SyncFromShared
            | DeviceCommand::BgSwitchProfile(_)
            | DeviceCommand::BgDeviceControl(_)
    )
}

#[derive(Debug, Clone, Default)]
pub struct DeviceDiagnostics {
    pub path: String,
    pub manufacturer: String,
    pub product: String,
    pub serial: String,
    pub usage_page: u16,
    pub usage: u16,
    pub protocol_version: u8,
    pub last_error: String,
    pub found: bool,
}

impl DeviceDiagnostics {
    pub fn summary_text(&self) -> String {
        format!(
            "VID:{VID:04X} PID:{PID:04X} | found={} | pv={} | usage_page=0x{:04X} usage=0x{:04X}\nmanufacturer={:?} product={:?} serial={:?}\npath={}\nlast_error={}",
            self.found,
            self.protocol_version,
            self.usage_page,
            self.usage,
            self.manufacturer,
            self.product,
            self.serial,
            self.path,
            if self.last_error.is_empty() { "none" } else { &self.last_error }
        )
    }
}

#[derive(Debug, Clone)]
pub enum DeviceEvent {
    Status {
        connected: bool,
        message: String,
        diagnostics: DeviceDiagnostics,
    },
    KeyPressed {
        logical: usize,
    },
    WallpaperProgress {
        sent: usize,
        total: usize,
    },
    WallpaperDone(Result<String, String>),
    Error(String),
}

pub struct DeviceHandle {
    tx: Sender<DeviceCommand>,
    rx: Receiver<DeviceEvent>,
}

impl DeviceHandle {
    pub fn spawn(shared_cfg: Arc<Mutex<AppConfig>>, window_hidden: Arc<AtomicBool>) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (evt_tx, evt_rx) = mpsc::channel();
        let bg_cmd_tx = cmd_tx.clone();
        thread::Builder::new()
            .name("xd100-hid".into())
            .spawn(move || worker_loop(cmd_rx, bg_cmd_tx, evt_tx, shared_cfg, window_hidden))
            .expect("spawn HID worker thread");
        Self {
            tx: cmd_tx,
            rx: evt_rx,
        }
    }

    pub fn send(&self, cmd: DeviceCommand) {
        let _ = self.tx.send(cmd);
    }

    pub fn command_sender(&self) -> Sender<DeviceCommand> {
        self.tx.clone()
    }

    pub fn try_recv(&self) -> Option<DeviceEvent> {
        self.rx.try_recv().ok()
    }
}

impl Drop for DeviceHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(DeviceCommand::Shutdown);
    }
}

struct ConnectedDevice {
    hid: HidDevice,
    protocol_version: u8,
    diag: DeviceDiagnostics,
}

fn is_io_pending_error(err: &HidError) -> bool {
    let raw = err.to_string().to_ascii_lowercase();
    raw.contains("0x000003e5")
        || raw.contains("overlapped i/o")
        || raw.contains("i/o operation is in progress")
}

/// Writes one HID report without retrying on the same handle.
/// On Windows, hidapi-2.6.7's `hid_write` returns ERROR_IO_PENDING (0x3E5) on timeout without
/// calling CancelIo, leaving the overlapped write and `dev->write_ol` in flight. Retrying on
/// the same handle risks overlapped-struct reuse and duplicating unframed BAT/LOG payload chunks.
/// Callers disconnect/reconnect so the OS handle closes cleanly and retry at frame boundaries.
fn write_hid(hid: &HidDevice, data: &[u8], prefix: &str) -> Result<(), String> {
    hid.write(data).map_err(|e| describe_hid_error(prefix, &e))?;
    Ok(())
}

fn describe_hid_error(prefix: &str, err: &HidError) -> String {
    let raw = err.to_string();
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("hidapi error:") {
        format!(
            "{prefix}: USB write timed out or endpoint stalled — unplug & replug the XD100 USB cable (or close StreamDock.exe if running)"
        )
    } else if is_io_pending_error(err) {
        format!(
            "{prefix}: device busy (ERROR_IO_PENDING 0x3E5) — reconnecting automatically"
        )
    } else {
        format!("{prefix}: {trimmed}")
    }
}

/// Drain any stale IN reports waiting in the HID buffer so firmware responses cannot stall OUT writes.
fn drain_input(hid: &HidDevice, max_reads: usize) {
    let mut buf = [0u8; REPORT_SIZE];
    for _ in 0..max_reads {
        match hid.read_timeout(&mut buf, 10) {
            Ok(n) if n > 0 => continue,
            _ => break,
        }
    }
}

fn open_xd100(api: &HidApi) -> Result<ConnectedDevice, (String, DeviceDiagnostics)> {
    let mut best = None;
    for info in api.device_list() {
        if info.vendor_id() != VID || info.product_id() != PID {
            continue;
        }
        let exact = info.usage_page() == USAGE_PAGE && info.usage() == USAGE_ID;
        if exact {
            best = Some(info);
            break;
        }
        if best.is_none() {
            best = Some(info);
        }
    }

    let Some(info) = best else {
        let msg = format!("XD100 (VID:{VID:04X} PID:{PID:04X}) not detected — check USB cable");
        let diag = DeviceDiagnostics {
            found: false,
            last_error: msg.clone(),
            ..DeviceDiagnostics::default()
        };
        return Err((msg, diag));
    };

    let serial = info.serial_number().unwrap_or_default().to_string();
    // Missing serial number indicates legacy pv0 firmware (no ACK prefix on input).
    let protocol_version = if serial.trim().is_empty() { 0 } else { 1 };
    let mut diag = DeviceDiagnostics {
        path: info.path().to_string_lossy().to_string(),
        manufacturer: info.manufacturer_string().unwrap_or_default().to_string(),
        product: info.product_string().unwrap_or_default().to_string(),
        serial,
        usage_page: info.usage_page(),
        usage: info.usage(),
        protocol_version,
        last_error: String::new(),
        found: true,
    };

    let hid = api.open_path(info.path()).map_err(|e| {
        let msg = describe_hid_error("Open failed (close StreamDock.exe if running)", &e);
        diag.last_error = msg.clone();
        (msg, diag.clone())
    })?;

    drain_input(&hid, 8);

    // Send DIS wake/init; on error, return so the reconnect loop closes and reopens the handle.
    let init = protocol::cmd_init_dis();
    if let Err(msg) = write_hid(&hid, &init, "Init write failed") {
        diag.last_error = msg.clone();
        return Err((msg, diag));
    }

    Ok(ConnectedDevice {
        hid,
        protocol_version,
        diag,
    })
}

fn push_images(dev: &ConnectedDevice, batch: &[(usize, Vec<u8>)]) -> Result<(), String> {
    if batch.is_empty() {
        return Ok(());
    }
    for (logical, jpeg) in batch {
        if jpeg.len() > u16::MAX as usize {
            return Err(format!("Key {logical} JPEG exceeds 65535 bytes"));
        }
        let hdr = protocol::cmd_image_header(*logical, jpeg.len());
        let hdr_label = format!("BAT header write failed (key {logical})");
        write_hid(&dev.hid, &hdr, &hdr_label)?;
        let packets = protocol::split_image_packets(jpeg);
        let total = packets.len();
        for (i, pkt) in packets.iter().enumerate() {
            let label = format!("Image chunk {}/{} (key {logical}) failed", i + 1, total);
            write_hid(&dev.hid, pkt, &label)?;
        }
        thread::sleep(Duration::from_millis(2));
    }
    write_hid(&dev.hid, &protocol::cmd_flush_stp(), "STP flush failed")?;
    drain_input(&dev.hid, 4);
    thread::sleep(Duration::from_millis(8));
    Ok(())
}

fn push_wallpaper(
    dev: &ConnectedDevice,
    bgr: &[u8],
    evt_tx: &Sender<DeviceEvent>,
) -> Result<(), String> {
    if bgr.len() != protocol::LOGO_BYTE_LEN {
        return Err(format!(
            "Refusing to write wallpaper: expected {} bytes, got {}",
            protocol::LOGO_BYTE_LEN,
            bgr.len()
        ));
    }
    drain_input(&dev.hid, 8);
    write_hid(&dev.hid, &protocol::cmd_logo_header(), "LOG header write failed")?;
    thread::sleep(Duration::from_millis(100));
    drain_input(&dev.hid, 4);

    let packets = protocol::split_image_packets(bgr);
    let total = packets.len();
    for (i, pkt) in packets.iter().enumerate() {
        let label = format!("Wallpaper chunk {}/{} failed", i + 1, total);
        write_hid(&dev.hid, pkt, &label)?;
        if (i + 1) % 8 == 0 || i + 1 == total {
            drain_input(&dev.hid, 2);
            let _ = evt_tx.send(DeviceEvent::WallpaperProgress {
                sent: i + 1,
                total,
            });
            thread::sleep(Duration::from_millis(4));
        } else if (i + 1) % 4 == 0 {
            thread::sleep(Duration::from_millis(2));
        }
    }
    thread::sleep(Duration::from_millis(80));
    write_hid(
        &dev.hid,
        &protocol::cmd_flush_stp(),
        "STP flush failed after wallpaper",
    )?;
    // Give XD100 firmware time to finish committing the 1.2 MB BGR888 framebuffer before follow-up commands.
    thread::sleep(Duration::from_millis(250));
    drain_input(&dev.hid, 8);
    Ok(())
}

fn build_full_batch(cfg: &AppConfig, sysmon: &SysMonitor) -> Vec<(usize, Vec<u8>)> {
    let snap = sysmon.snapshot();
    let mut batch = Vec::with_capacity(KEY_COUNT);
    for i in 0..KEY_COUNT {
        let size = if protocol::is_lcd_only(i) {
            cfg.second_screen_size_px
        } else {
            cfg.key_size_px
        };
        let tile = render::render_key_tile_live(&cfg.active().active_keys()[i], size, Some(snap));
        if let Ok(jpg) = protocol::encode_key_jpeg(&tile, size, cfg.rotation_deg) {
            batch.push((i, jpg));
        }
    }
    batch
}

fn build_blank_batch(cfg: &AppConfig) -> Vec<(usize, Vec<u8>)> {
    let [r, g, b] = cfg.wallpaper_color;
    let mut batch = Vec::with_capacity(KEY_COUNT);
    for i in 0..KEY_COUNT {
        let size = if protocol::is_lcd_only(i) {
            cfg.second_screen_size_px
        } else {
            cfg.key_size_px
        };
        let solid = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            size,
            size,
            image::Rgba([r, g, b, 255]),
        ));
        if let Ok(jpg) = protocol::encode_key_jpeg(&solid, size, cfg.rotation_deg) {
            batch.push((i, jpg));
        }
    }
    batch
}

fn push_blank_wallpaper_color(dev: &ConnectedDevice, cfg: &AppConfig) -> Result<(), String> {
    let batch = build_blank_batch(cfg);
    push_images(dev, &batch)
}

fn push_full_cfg(dev: &ConnectedDevice, cfg: &AppConfig, sysmon: &SysMonitor) -> Result<(), String> {
    write_hid(
        &dev.hid,
        &protocol::cmd_brightness(cfg.brightness),
        "Brightness write failed",
    )?;
    let batch = build_full_batch(cfg, sysmon);
    push_images(dev, &batch)
}

fn apply_bg_switch_profile(
    dev: &ConnectedDevice,
    shared_cfg: &Arc<Mutex<AppConfig>>,
    bg_sysmon: &SysMonitor,
    name: &str,
) {
    let cfg_opt = shared_cfg.lock().ok().and_then(|mut cfg| {
        let pos = cfg
            .profiles
            .iter()
            .position(|p| p.name.eq_ignore_ascii_case(name))?;
        cfg.active_profile = pos;
        let _ = cfg.save();
        Some(cfg.clone())
    });
    if let Some(cfg) = cfg_opt {
        let _ = push_full_cfg(dev, &cfg, bg_sysmon);
    }
}

fn apply_bg_device_control(
    dev: &ConnectedDevice,
    shared_cfg: &Arc<Mutex<AppConfig>>,
    bg_sysmon: &SysMonitor,
    kind: DeviceControlKind,
) {
    match kind {
        DeviceControlKind::BrightnessUp
        | DeviceControlKind::BrightnessDown
        | DeviceControlKind::BrightnessSet(_) => {
            let br_opt = shared_cfg.lock().ok().map(|mut cfg| {
                cfg.brightness = match kind {
                    DeviceControlKind::BrightnessUp => cfg.brightness.saturating_add(10).min(100),
                    DeviceControlKind::BrightnessDown => cfg.brightness.saturating_sub(10),
                    DeviceControlKind::BrightnessSet(p) => p.min(100),
                    _ => cfg.brightness,
                };
                let _ = cfg.save();
                cfg.brightness
            });
            if let Some(br) = br_opt {
                let _ = write_hid(
                    &dev.hid,
                    &protocol::cmd_brightness(br),
                    "Brightness write failed",
                );
            }
        }
        DeviceControlKind::Sleep => {
            let _ = write_hid(
                &dev.hid,
                &protocol::cmd_sleep_han(),
                "Sleep write failed",
            );
        }
        DeviceControlKind::NextProfile | DeviceControlKind::PrevProfile => {
            let cfg_opt = shared_cfg.lock().ok().map(|mut cfg| {
                let len = cfg.profiles.len().max(1);
                cfg.active_profile = if matches!(kind, DeviceControlKind::NextProfile) {
                    (cfg.active_profile + 1) % len
                } else {
                    (cfg.active_profile + len - 1) % len
                };
                let _ = cfg.save();
                cfg.clone()
            });
            if let Some(cfg) = cfg_opt {
                let _ = push_full_cfg(dev, &cfg, bg_sysmon);
            }
        }
        DeviceControlKind::NextPage | DeviceControlKind::PrevPage | DeviceControlKind::HomePage => {
            let cfg_opt = shared_cfg.lock().ok().and_then(|mut cfg| {
                let profile = cfg.active_mut();
                let len = profile.page_count().max(1);
                let cur = profile.active_page_index();
                let target = match kind {
                    DeviceControlKind::NextPage => (cur + 1) % len,
                    DeviceControlKind::PrevPage => (cur + len - 1) % len,
                    DeviceControlKind::HomePage => 0,
                    _ => unreachable!(),
                };
                if target == cur {
                    return None;
                }
                profile.active_page = target;
                let _ = cfg.save();
                Some(cfg.clone())
            });
            if let Some(cfg) = cfg_opt {
                let _ = push_full_cfg(dev, &cfg, bg_sysmon);
            }
        }
        DeviceControlKind::SyncAll => {
            if let Ok(cfg) = shared_cfg.lock().map(|c| c.clone()) {
                let _ = push_full_cfg(dev, &cfg, bg_sysmon);
            }
        }
    }
}

fn execute_bg_action(
    dev: &ConnectedDevice,
    bg_cmd_tx: &Sender<DeviceCommand>,
    shared_cfg: &Arc<Mutex<AppConfig>>,
    bg_sysmon: &SysMonitor,
    action: &Action,
) {
    match actions::execute_action(action) {
        Ok(ActionOutcome::SwitchProfile(name)) => {
            apply_bg_switch_profile(dev, shared_cfg, bg_sysmon, &name);
        }
        Ok(ActionOutcome::DeviceControl(kind)) => {
            apply_bg_device_control(dev, shared_cfg, bg_sysmon, kind);
        }
        Ok(ActionOutcome::MultiSteps(steps)) => {
            let tx = bg_cmd_tx.clone();
            thread::spawn(move || {
                // Match UI timing (main.rs): run step first, then wait delay_ms before the next step.
                for (step, delay_ms) in steps {
                    match actions::execute_action(&step) {
                        Ok(ActionOutcome::SwitchProfile(name)) => {
                            let _ = tx.send(DeviceCommand::BgSwitchProfile(name));
                        }
                        Ok(ActionOutcome::DeviceControl(kind)) => {
                            let _ = tx.send(DeviceCommand::BgDeviceControl(kind));
                        }
                        _ => {}
                    }
                    if delay_ms > 0 {
                        thread::sleep(Duration::from_millis(delay_ms as u64));
                    }
                }
            });
        }
        Ok(ActionOutcome::Executed(_)) | Ok(ActionOutcome::None) | Err(_) => {}
    }
}

fn worker_loop(
    cmd_rx: Receiver<DeviceCommand>,
    bg_cmd_tx: Sender<DeviceCommand>,
    evt_tx: Sender<DeviceEvent>,
    shared_cfg: Arc<Mutex<AppConfig>>,
    window_hidden: Arc<AtomicBool>,
) {
    let mut bg_sysmon = SysMonitor::new();
    let mut bg_toggle_cursor = [0usize; KEY_COUNT];
    let mut debouncer = PressDebouncer::new();
    let mut bg_press_tracker = PressInputTracker::new();
    let mut last_bg_metric_sync = Instant::now();
    let mut last_bg_metric_text = std::collections::HashMap::<usize, String>::new();

    let mut api = match HidApi::new() {
        Ok(a) => a,
        Err(e) => {
            let msg = describe_hid_error("HID init error", &e);
            let _ = evt_tx.send(DeviceEvent::Status {
                connected: false,
                message: msg.clone(),
                diagnostics: DeviceDiagnostics {
                    last_error: msg,
                    ..DeviceDiagnostics::default()
                },
            });
            return;
        }
    };

    let mut device: Option<ConnectedDevice> = None;
    let mut power_state = PowerState::default();
    let mut last_attempt = Instant::now() - Duration::from_secs(10);
    let mut last_keepalive = Instant::now();
    let mut read_buf = [0u8; REPORT_SIZE];
    let mut last_status_msg = String::new();
    let mut last_diag = DeviceDiagnostics::default();

    fn emit_status(
        last_status_msg: &mut String,
        last_diag: &mut DeviceDiagnostics,
        evt_tx: &Sender<DeviceEvent>,
        connected: bool,
        msg: String,
        diag: DeviceDiagnostics,
    ) {
        if msg != *last_status_msg || diag.last_error != last_diag.last_error || diag.found != last_diag.found {
            *last_status_msg = msg.clone();
            *last_diag = diag.clone();
            let _ = evt_tx.send(DeviceEvent::Status {
                connected,
                message: msg,
                diagnostics: diag,
            });
        }
    }

    loop {
        // Attempt auto-connect every 3 seconds when disconnected.
        if device.is_none() && last_attempt.elapsed() >= Duration::from_secs(3) {
            last_attempt = Instant::now();
            let _ = api.refresh_devices();
            match open_xd100(&api) {
                Ok(dev) => {
                    let pv = dev.protocol_version;
                    let diag = dev.diag.clone();
                    if let Ok(cfg) = shared_cfg.lock().map(|c| c.clone()) {
                        if power_state.is_blanked() {
                            let _ = push_blank_wallpaper_color(&dev, &cfg);
                            if power_state.system_suspended {
                                let _ = write_hid(
                                    &dev.hid,
                                    &protocol::cmd_sleep_han(),
                                    "Sleep write failed",
                                );
                            }
                        } else if window_hidden.load(Ordering::Relaxed) {
                            let _ = push_full_cfg(&dev, &cfg, &bg_sysmon);
                        }
                    }
                    device = Some(dev);
                    last_keepalive = Instant::now();
                    emit_status(
                        &mut last_status_msg,
                        &mut last_diag,
                        &evt_tx,
                        true,
                        format!("Connected · pv{pv}"),
                        diag,
                    );
                }
                Err((msg, diag)) => {
                    emit_status(
                        &mut last_status_msg,
                        &mut last_diag,
                        &evt_tx,
                        false,
                        msg,
                        diag,
                    );
                }
            }
        }

        // Drain all queued commands without blocking.
        let mut disconnect_needed: Option<String> = None;
        loop {
            match cmd_rx.try_recv() {
                Ok(DeviceCommand::Shutdown) => return,
                Ok(DeviceCommand::Reconnect) => {
                    device = None;
                    last_attempt = Instant::now() - Duration::from_secs(10);
                    last_status_msg.clear();
                }
                Ok(cmd) => {
                    // Always update power/lock state even when disconnected so reconnects respect it.
                    let power_action = match cmd {
                        DeviceCommand::SystemSuspended(s) => Some(power_state.set_system_suspended(s)),
                        DeviceCommand::SessionLocked(l) => Some(power_state.set_session_locked(l)),
                        _ => None,
                    };
                    if let Some(action) = power_action {
                        if let Some(dev) = device.as_ref() {
                            let res = match action {
                                PowerAction::None => Ok(()),
                                PowerAction::BlankAndSleep => {
                                    let r = if let Ok(cfg) = shared_cfg.lock().map(|c| c.clone()) {
                                        push_blank_wallpaper_color(dev, &cfg)
                                    } else {
                                        Ok(())
                                    };
                                    let _ = write_hid(
                                        &dev.hid,
                                        &protocol::cmd_sleep_han(),
                                        "Sleep write failed",
                                    );
                                    r
                                }
                                PowerAction::BlankOnly => {
                                    if let Ok(cfg) = shared_cfg.lock().map(|c| c.clone()) {
                                        push_blank_wallpaper_color(dev, &cfg)
                                    } else {
                                        Ok(())
                                    }
                                }
                                PowerAction::WakeAndBlank => {
                                    let _ = write_hid(
                                        &dev.hid,
                                        &protocol::cmd_init_dis(),
                                        "Wake write failed",
                                    );
                                    if let Ok(cfg) = shared_cfg.lock().map(|c| c.clone()) {
                                        push_blank_wallpaper_color(dev, &cfg)
                                    } else {
                                        Ok(())
                                    }
                                }
                                PowerAction::WakeAndRestore => {
                                    let _ = write_hid(
                                        &dev.hid,
                                        &protocol::cmd_init_dis(),
                                        "Wake write failed",
                                    );
                                    last_bg_metric_text.clear();
                                    if let Ok(cfg) = shared_cfg.lock().map(|c| c.clone()) {
                                        let r = push_full_cfg(dev, &cfg, &bg_sysmon);
                                        if r.is_ok() {
                                            last_keepalive = Instant::now();
                                        }
                                        r
                                    } else {
                                        Ok(())
                                    }
                                }
                            };
                            if let Err(e) = res {
                                let _ = evt_tx.send(DeviceEvent::Error(e.clone()));
                                disconnect_needed = Some(e);
                            }
                        }
                        continue;
                    }
                    if let Some(dev) = device.as_ref() {
                        if should_drop_while_blanked(&cmd, power_state) {
                            if matches!(cmd, DeviceCommand::SetWallpaper(_)) {
                                let _ = evt_tx.send(DeviceEvent::WallpaperDone(Err(
                                    "Display is blanked (sleep/lock)".into(),
                                )));
                            }
                            continue;
                        }
                        let res = match cmd {
                            DeviceCommand::SystemSuspended(_) | DeviceCommand::SessionLocked(_) => {
                                unreachable!("handled above")
                            }
                            DeviceCommand::SetBrightness(pct) => write_hid(
                                &dev.hid,
                                &protocol::cmd_brightness(pct),
                                "Brightness write failed",
                            ),
                            DeviceCommand::SetKeyImages(batch) => {
                                if let Err(e) = push_images(dev, &batch) {
                                    let _ = evt_tx.send(DeviceEvent::Error(e.clone()));
                                    disconnect_needed = Some(e);
                                } else {
                                    last_keepalive = Instant::now();
                                }
                                Ok(())
                            }
                            DeviceCommand::SetWallpaper(bgr) => {
                                match push_wallpaper(dev, &bgr, &evt_tx) {
                                    Ok(()) => {
                                        last_keepalive = Instant::now();
                                        let _ = evt_tx.send(DeviceEvent::WallpaperDone(Ok(
                                            "Wallpaper updated (854×480 BGR888)".into(),
                                        )));
                                    }
                                    Err(e) => {
                                        let _ = evt_tx.send(DeviceEvent::WallpaperDone(Err(e.clone())));
                                        disconnect_needed = Some(e);
                                    }
                                }
                                Ok(())
                            }
                            DeviceCommand::RestoreFactoryLogo => write_hid(
                                &dev.hid,
                                &protocol::cmd_restore_logo(),
                                "Show logo write failed",
                            )
                            .and_then(|_| {
                                write_hid(
                                    &dev.hid,
                                    &protocol::cmd_flush_stp(),
                                    "STP flush failed",
                                )
                            }),
                            DeviceCommand::ClearAll => {
                                let res = write_hid(
                                    &dev.hid,
                                    &protocol::cmd_clear_all(),
                                    "Clear write failed",
                                )
                                .and_then(|_| {
                                    write_hid(
                                        &dev.hid,
                                        &protocol::cmd_flush_stp(),
                                        "STP flush failed",
                                    )
                                });
                                drain_input(&dev.hid, 4);
                                thread::sleep(Duration::from_millis(16));
                                res
                            }
                            DeviceCommand::ClearKey(k) => {
                                let res = write_hid(
                                    &dev.hid,
                                    &protocol::cmd_clear_key(k),
                                    "Clear key write failed",
                                )
                                .and_then(|_| {
                                    write_hid(
                                        &dev.hid,
                                        &protocol::cmd_flush_stp(),
                                        "STP flush failed",
                                    )
                                });
                                drain_input(&dev.hid, 4);
                                thread::sleep(Duration::from_millis(16));
                                res
                            }
                            DeviceCommand::Sleep => write_hid(
                                &dev.hid,
                                &protocol::cmd_sleep_han(),
                                "Sleep write failed",
                            ),
                            DeviceCommand::Wake => write_hid(
                                &dev.hid,
                                &protocol::cmd_init_dis(),
                                "Wake write failed",
                            ),
                            DeviceCommand::SyncFromShared => {
                                if let Ok(cfg) = shared_cfg.lock().map(|c| c.clone()) {
                                    let r = push_full_cfg(dev, &cfg, &bg_sysmon);
                                    if r.is_ok() {
                                        last_keepalive = Instant::now();
                                    }
                                    r
                                } else {
                                    Ok(())
                                }
                            }
                            DeviceCommand::BgSwitchProfile(name) => {
                                bg_press_tracker.reset_all();
                                apply_bg_switch_profile(dev, &shared_cfg, &bg_sysmon, &name);
                                Ok(())
                            }
                            DeviceCommand::BgDeviceControl(kind) => {
                                apply_bg_device_control(dev, &shared_cfg, &bg_sysmon, kind);
                                Ok(())
                            }
                            DeviceCommand::Reconnect | DeviceCommand::Shutdown => Ok(()),
                        };
                        if let Err(e) = res {
                            let _ = evt_tx.send(DeviceEvent::Error(e.clone()));
                            disconnect_needed = Some(e);
                        }
                    } else if matches!(cmd, DeviceCommand::SetWallpaper(_)) {
                        let _ = evt_tx.send(DeviceEvent::WallpaperDone(Err(
                            "Device disconnected before wallpaper upload".into(),
                        )));
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }

        if let Some(reason) = disconnect_needed {
            let mut diag = last_diag.clone();
            diag.last_error = reason.clone();
            device = None;
            // Reconnect quickly (~1.2s) after a transient USB stall instead of waiting the full 3s.
            last_attempt = Instant::now() - Duration::from_millis(1800);
            emit_status(
                &mut last_status_msg,
                &mut last_diag,
                &evt_tx,
                false,
                reason,
                diag,
            );
        }

        if let Some(dev) = device.as_ref() {
            // While hidden in system tray (and not sleeping/locked), keep live SystemMonitor gauges fresh directly.
            if !power_state.is_blanked()
                && window_hidden.load(Ordering::Relaxed)
                && bg_sysmon.maybe_poll(Duration::from_secs(1))
                && last_bg_metric_sync.elapsed() >= Duration::from_millis(1500)
            {
                last_bg_metric_sync = Instant::now();
                if let Ok(cfg) = shared_cfg.lock().map(|c| c.clone()) {
                    let snap = bg_sysmon.snapshot();
                    let mut batch = Vec::new();
                    for i in 0..KEY_COUNT {
                        let key = &cfg.active().active_keys()[i];
                        if let Action::SystemMonitor { metric } = key.action {
                            let (_, val, _) = snap.format_metric(metric);
                            if last_bg_metric_text.get(&i).map(String::as_str) != Some(val.as_str()) {
                                last_bg_metric_text.insert(i, val);
                                let size = if protocol::is_lcd_only(i) {
                                    cfg.second_screen_size_px
                                } else {
                                    cfg.key_size_px
                                };
                                let tile = render::render_key_tile_live(key, size, Some(snap));
                                if let Ok(jpg) = protocol::encode_key_jpeg(&tile, size, cfg.rotation_deg) {
                                    batch.push((i, jpg));
                                }
                            }
                        }
                    }
                    if !batch.is_empty() {
                        let _ = push_images(dev, &batch);
                    }
                }
            }

            if !power_state.is_blanked() && last_keepalive.elapsed() >= Duration::from_secs(30) {
                last_keepalive = Instant::now();
                if let Err(msg) = write_hid(
                    &dev.hid,
                    &protocol::cmd_keep_alive(),
                    "Keep-alive failed",
                ) {
                    let mut diag = dev.diag.clone();
                    diag.last_error = msg.clone();
                    device = None;
                    last_attempt = Instant::now();
                    emit_status(&mut last_status_msg, &mut last_diag, &evt_tx, false, msg, diag);
                    continue;
                }
            }

            match dev.hid.read_timeout(&mut read_buf, 80) {
                Ok(n) if n > 0 => {
                    if power_state.is_blanked() {
                        // Never fire actions or forward presses while PC is sleeping or locked
                        // so a physical button press cannot wake the PC or screen via SendInput.
                        continue;
                    }
                    if let Some(logical) =
                        protocol::parse_input_report(&read_buf[..n], dev.protocol_version)
                    {
                        let (debounce_ms, key_cfg_opt) = shared_cfg
                            .lock()
                            .ok()
                            .map(|cfg| {
                                (
                                    cfg.press_debounce_ms,
                                    cfg.active()
                                        .active_keys()
                                        .get(logical)
                                        .map(|k| (k.activation_mode, k.action.clone())),
                                )
                            })
                            .unwrap_or((0, None));
                        let now = Instant::now();
                        if !debouncer.accept(logical, debounce_ms, now) {
                            continue;
                        }

                        if window_hidden.load(Ordering::Relaxed) {
                            if let Some((mode, action)) = key_cfg_opt {
                                if matches!(
                                    bg_press_tracker.evaluate(logical, mode, &action, now),
                                    PressDecision::Trigger
                                ) {
                                    if let Action::ToggleAction { actions } = action {
                                        if !actions.is_empty() {
                                            let pos = bg_toggle_cursor[logical] % actions.len();
                                            bg_toggle_cursor[logical] = (pos + 1) % actions.len();
                                            execute_bg_action(
                                                dev,
                                                &bg_cmd_tx,
                                                &shared_cfg,
                                                &bg_sysmon,
                                                &actions[pos],
                                            );
                                        }
                                    } else {
                                        execute_bg_action(
                                            dev,
                                            &bg_cmd_tx,
                                            &shared_cfg,
                                            &bg_sysmon,
                                            &action,
                                        );
                                    }
                                }
                            }
                        } else {
                            let _ = evt_tx.send(DeviceEvent::KeyPressed { logical });
                        }
                    }
                }
                Ok(_) => {}
                Err(e) => {
                    let msg = describe_hid_error("Device unplugged", &e);
                    let mut diag = dev.diag.clone();
                    diag.last_error = msg.clone();
                    device = None;
                    last_attempt = Instant::now();
                    emit_status(&mut last_status_msg, &mut last_diag, &evt_tx, false, msg, diag);
                }
            }
        } else {
            thread::sleep(Duration::from_millis(80));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_state_sleep_resume_while_locked_stays_blank_until_unlock() {
        let mut ps = PowerState::default();
        assert!(!ps.is_blanked());

        assert_eq!(ps.set_system_suspended(true), PowerAction::BlankAndSleep);
        assert!(ps.is_blanked());

        // Windows often locks the session during sleep.
        assert_eq!(ps.set_session_locked(true), PowerAction::None);
        assert!(ps.is_blanked());

        // Waking to the lock screen must keep buttons blank.
        assert_eq!(ps.set_system_suspended(false), PowerAction::WakeAndBlank);
        assert!(ps.is_blanked());

        // Unlocking finally restores the deck.
        assert_eq!(ps.set_session_locked(false), PowerAction::WakeAndRestore);
        assert!(!ps.is_blanked());
    }

    #[test]
    fn power_state_lock_then_unlock_without_sleep() {
        let mut ps = PowerState::default();
        assert_eq!(ps.set_session_locked(true), PowerAction::BlankOnly);
        assert!(ps.is_blanked());
        assert_eq!(ps.set_session_locked(true), PowerAction::BlankOnly);
        assert_eq!(ps.set_session_locked(false), PowerAction::WakeAndRestore);
        assert!(!ps.is_blanked());
        assert_eq!(ps.set_session_locked(false), PowerAction::None);
    }

    #[test]
    fn build_blank_batch_encodes_all_slots_with_wallpaper_color() {
        let mut cfg = AppConfig::default();
        cfg.wallpaper_color = [18, 52, 86];
        let batch = build_blank_batch(&cfg);
        assert_eq!(batch.len(), KEY_COUNT);
        for (idx, jpeg) in &batch {
            assert!(*idx < KEY_COUNT);
            assert!(jpeg.starts_with(&[0xFF, 0xD8]));
        }
    }

    #[test]
    fn commands_writing_display_are_dropped_while_blanked() {
        let cmds = [
            DeviceCommand::SetBrightness(80),
            DeviceCommand::SetKeyImages(vec![(0, vec![0xFF, 0xD8])]),
            DeviceCommand::SetWallpaper(vec![0; 3]),
            DeviceCommand::RestoreFactoryLogo,
            DeviceCommand::ClearAll,
            DeviceCommand::ClearKey(0),
            DeviceCommand::Wake,
            DeviceCommand::SyncFromShared,
            DeviceCommand::BgSwitchProfile("Default".into()),
            DeviceCommand::BgDeviceControl(DeviceControlKind::BrightnessUp),
        ];

        let active = PowerState::default();
        let locked = PowerState {
            system_suspended: false,
            session_locked: true,
        };
        let suspended = PowerState {
            system_suspended: true,
            session_locked: false,
        };
        let both = PowerState {
            system_suspended: true,
            session_locked: true,
        };

        for cmd in &cmds {
            assert!(!should_drop_while_blanked(cmd, active));
            assert!(should_drop_while_blanked(cmd, locked));
            assert!(should_drop_while_blanked(cmd, suspended));
            assert!(should_drop_while_blanked(cmd, both));
        }

        // Sleep and lifecycle commands remain permitted while blanked.
        assert!(!should_drop_while_blanked(&DeviceCommand::Sleep, locked));
        assert!(!should_drop_while_blanked(&DeviceCommand::Reconnect, locked));
        assert!(!should_drop_while_blanked(&DeviceCommand::Shutdown, suspended));
    }
}
