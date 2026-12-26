use std::process::Command;

use crate::config::{Action, DeviceControlKind, MediaKind, MouseKind};

#[cfg(target_os = "windows")]
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEEVENTF_WHEEL, MapVirtualKeyW, MOUSEINPUT, SendInput, VK_BACK, VK_CONTROL, VK_DELETE,
    VK_DOWN, VK_END, VK_ESCAPE, VK_F1, VK_HOME, VK_LEFT, VK_LWIN, VK_MEDIA_NEXT_TRACK,
    VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_MEDIA_STOP, VK_MENU, VK_NEXT, VK_PRIOR,
    VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP, VK_VOLUME_DOWN, VK_VOLUME_MUTE,
    VK_VOLUME_UP,
};

pub enum ActionOutcome {
    Executed(String),
    SwitchProfile(String),
    DeviceControl(DeviceControlKind),
    MultiSteps(Vec<(Action, u32)>),
    None,
}

pub fn execute_action(action: &Action) -> Result<ActionOutcome, String> {
    match action {
        Action::None => Ok(ActionOutcome::None),
        Action::SwitchProfile { profile } => Ok(ActionOutcome::SwitchProfile(profile.clone())),
        Action::DeviceControl { kind } => Ok(ActionOutcome::DeviceControl(*kind)),
        Action::Mouse { kind } => {
            send_mouse(*kind)?;
            Ok(ActionOutcome::Executed(format!("Mouse: {}", kind.label())))
        }
        Action::MultiAction { steps } => {
            let pairs = steps
                .iter()
                .map(|s| (s.action.clone(), s.delay_ms))
                .collect();
            Ok(ActionOutcome::MultiSteps(pairs))
        }
        Action::ToggleAction { actions } => {
            let Some(first) = actions.first() else {
                return Ok(ActionOutcome::None);
            };
            execute_action(first)
        }
        Action::SystemMonitor { metric } => Ok(ActionOutcome::Executed(format!(
            "Monitor: {}",
            metric.label()
        ))),
        Action::SwitchAudioOutput => {
            let name = switch_next_audio_output()?;
            Ok(ActionOutcome::Executed(format!("Audio: {name}")))
        }
        Action::SleepPc => {
            sleep_pc()?;
            Ok(ActionOutcome::Executed("Put PC to sleep".into()))
        }
        Action::ShutdownPc => {
            shutdown_pc()?;
            Ok(ActionOutcome::Executed("Shutting down PC".into()))
        }
        Action::MediaKey { kind } => {
            send_media_key(*kind)?;
            Ok(ActionOutcome::Executed(format!("Media: {}", kind.label())))
        }
        Action::Hotkey {
            ctrl,
            alt,
            shift,
            win,
            key,
        } => {
            let msg = send_hotkey_smart(*ctrl, *alt, *shift, *win, key)?;
            Ok(ActionOutcome::Executed(msg))
        }
        Action::TypeText { text } => {
            send_unicode_text(text)?;
            Ok(ActionOutcome::Executed(format!("Typed {} chars", text.chars().count())))
        }
        Action::OpenUrl { url } => {
            let trimmed = url.trim();
            if !is_safe_url(trimmed) {
                return Err("URL must start with http:// or https://".into());
            }
            // Spawn explorer.exe directly (CreateProcessW) so shell metacharacters like '&', '|', '^'
            // in query strings are never interpreted by cmd.exe.
            Command::new("explorer.exe")
                .arg(trimmed)
                .spawn()
                .map_err(|e| format!("Open URL failed: {e}"))?;
            Ok(ActionOutcome::Executed(format!("Opened {trimmed}")))
        }
        Action::OpenApp { path, args } => {
            let trimmed = normalize_app_target(path);
            if trimmed.is_empty() {
                return Err("App path is empty".into());
            }
            let msg = open_or_toggle_app(trimmed, args.trim())?;
            Ok(ActionOutcome::Executed(msg))
        }
        Action::RunCommand { command } => {
            let trimmed = command.trim();
            if trimmed.is_empty() {
                return Err("Command is empty".into());
            }
            Command::new("cmd")
                .args(["/C", trimmed])
                .spawn()
                .map_err(|e| format!("Command failed: {e}"))?;
            Ok(ActionOutcome::Executed(format!("Ran: {trimmed}")))
        }
    }
}

#[cfg(target_os = "windows")]
fn is_extended_vk(vk: u16) -> bool {
    matches!(
        vk,
        VK_LWIN
            | VK_LEFT
            | VK_RIGHT
            | VK_UP
            | VK_DOWN
            | VK_HOME
            | VK_END
            | VK_PRIOR
            | VK_NEXT
            | VK_DELETE
            | VK_MEDIA_NEXT_TRACK
            | VK_MEDIA_PREV_TRACK
            | VK_MEDIA_STOP
            | VK_MEDIA_PLAY_PAUSE
            | VK_VOLUME_MUTE
            | VK_VOLUME_DOWN
            | VK_VOLUME_UP
    )
}

#[cfg(target_os = "windows")]
fn key_input(vk: u16, flags: u32) -> INPUT {
    let ext = if is_extended_vk(vk) {
        KEYEVENTF_EXTENDEDKEY
    } else {
        0
    };
    let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) as u16 };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags | ext,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

#[cfg(target_os = "windows")]
fn send_inputs(inputs: &[INPUT]) -> Result<(), String> {
    if inputs.is_empty() {
        return Ok(());
    }
    let sent = unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        )
    };
    if sent as usize != inputs.len() {
        return Err(format!("SendInput sent {sent}/{} events", inputs.len()));
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn resolve_vk(name: &str) -> Option<u16> {
    let up = name.trim().to_ascii_uppercase();
    if up.len() == 1 {
        let ch = up.as_bytes()[0];
        if ch.is_ascii_alphanumeric() {
            return Some(ch as u16);
        }
    }
    if let Some(num) = up.strip_prefix('F') {
        if let Ok(n) = num.parse::<u16>() {
            if (1..=24).contains(&n) {
                return Some(VK_F1 + (n - 1));
            }
        }
    }
    match up.as_str() {
        "ESC" | "ESCAPE" => Some(VK_ESCAPE),
        "ENTER" | "RETURN" => Some(VK_RETURN),
        "SPACE" | "SPACEBAR" => Some(VK_SPACE),
        "TAB" => Some(VK_TAB),
        "BACKSPACE" | "BS" => Some(VK_BACK),
        "DEL" | "DELETE" => Some(VK_DELETE),
        "HOME" => Some(VK_HOME),
        "END" => Some(VK_END),
        "PGUP" | "PAGEUP" => Some(VK_PRIOR),
        "PGDN" | "PAGEDOWN" => Some(VK_NEXT),
        "UP" => Some(VK_UP),
        "DOWN" => Some(VK_DOWN),
        "LEFT" => Some(VK_LEFT),
        "RIGHT" => Some(VK_RIGHT),
        _ => None,
    }
}

#[cfg(target_os = "windows")]
mod audio_switch {
    use std::ffi::c_void;
    use std::ptr;

    use windows_sys::core::GUID;
    use windows_sys::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
        CoUninitialize,
    };

    const S_OK: i32 = 0;
    const S_FALSE: i32 = 1;
    const RPC_E_CHANGED_MODE: i32 = -2147417850_i32; // 0x80010106
    const E_RENDER: u32 = 0;
    const E_CONSOLE: u32 = 0;
    const E_MULTIMEDIA: u32 = 1;
    const E_COMMUNICATIONS: u32 = 2;
    const DEVICE_STATE_ACTIVE: u32 = 1;
    const STGM_READ: u32 = 0;
    const VT_LPWSTR: u16 = 31;

    const CLSID_MMDEVICE_ENUMERATOR: GUID = GUID {
        data1: 0xBCDE0395,
        data2: 0xE52F,
        data3: 0x467C,
        data4: [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E],
    };
    const IID_IMMDEVICE_ENUMERATOR: GUID = GUID {
        data1: 0xA95664D2,
        data2: 0x9614,
        data3: 0x4F35,
        data4: [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6],
    };
    const CLSID_POLICY_CONFIG: GUID = GUID {
        data1: 0x870AF99C,
        data2: 0x171D,
        data3: 0x4F9E,
        data4: [0xAF, 0x0D, 0xE6, 0x3D, 0xF4, 0x0C, 0x2B, 0xC9],
    };
    const IID_IPOLICY_CONFIG: GUID = GUID {
        data1: 0xF8679F50,
        data2: 0x850A,
        data3: 0x41CF,
        data4: [0x9C, 0x72, 0x43, 0x0F, 0x29, 0x02, 0x90, 0xC8],
    };

    #[repr(C)]
    struct PropertyKey {
        fmtid: GUID,
        pid: u32,
    }

    const PKEY_DEVICE_FRIENDLY_NAME: PropertyKey = PropertyKey {
        fmtid: GUID {
            data1: 0xA45C254E,
            data2: 0xDF1C,
            data3: 0x4EFD,
            data4: [0x80, 0x20, 0x67, 0xD1, 0x46, 0xA8, 0x50, 0xE0],
        },
        pid: 14,
    };

    #[repr(C)]
    struct PropVariant {
        vt: u16,
        reserved1: u16,
        reserved2: u16,
        reserved3: u16,
        pwsz_val: *mut u16,
        extra: u64,
    }

    #[link(name = "ole32")]
    extern "system" {
        fn PropVariantClear(pvar: *mut PropVariant) -> i32;
    }

    struct ComInitGuard {
        should_uninit: bool,
    }

    impl ComInitGuard {
        fn new() -> Result<Self, String> {
            let hr = unsafe { CoInitializeEx(ptr::null(), COINIT_MULTITHREADED as u32) };
            if hr == S_OK || hr == S_FALSE {
                Ok(Self { should_uninit: true })
            } else if hr == RPC_E_CHANGED_MODE {
                Ok(Self { should_uninit: false })
            } else {
                Err(format!("CoInitializeEx failed: 0x{:08X}", hr as u32))
            }
        }
    }

    impl Drop for ComInitGuard {
        fn drop(&mut self) {
            if self.should_uninit {
                unsafe { CoUninitialize() };
            }
        }
    }

    struct ComPtr(*mut c_void);

    impl ComPtr {
        fn as_ptr(&self) -> *mut c_void {
            self.0
        }

        unsafe fn vtable_fn(&self, index: usize) -> *const c_void {
            let vtbl = *(self.0 as *const *const *const c_void);
            *vtbl.add(index)
        }
    }

    impl Drop for ComPtr {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let release: extern "system" fn(*mut c_void) -> u32 =
                        std::mem::transmute(self.vtable_fn(2));
                    release(self.0);
                }
            }
        }
    }

    unsafe fn wide_ptr_to_string(p: *const u16) -> String {
        if p.is_null() {
            return String::new();
        }
        let mut len = 0usize;
        while *p.add(len) != 0 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
    }

    unsafe fn device_id(dev: &ComPtr) -> Result<String, String> {
        let get_id: extern "system" fn(*mut c_void, *mut *mut u16) -> i32 =
            std::mem::transmute(dev.vtable_fn(5));
        let mut raw_id: *mut u16 = ptr::null_mut();
        let hr = get_id(dev.as_ptr(), &mut raw_id);
        if hr != S_OK || raw_id.is_null() {
            return Err(format!("IMMDevice::GetId failed: 0x{:08X}", hr as u32));
        }
        let s = wide_ptr_to_string(raw_id);
        CoTaskMemFree(raw_id as *const c_void);
        Ok(s)
    }

    unsafe fn device_friendly_name(dev: &ComPtr) -> String {
        let open_props: extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 =
            std::mem::transmute(dev.vtable_fn(4));
        let mut store_raw: *mut c_void = ptr::null_mut();
        if open_props(dev.as_ptr(), STGM_READ, &mut store_raw) != S_OK || store_raw.is_null() {
            return "Audio Output".into();
        }
        let store = ComPtr(store_raw);
        let get_value: extern "system" fn(*mut c_void, *const PropertyKey, *mut PropVariant) -> i32 =
            std::mem::transmute(store.vtable_fn(5));
        let mut pv = PropVariant {
            vt: 0,
            reserved1: 0,
            reserved2: 0,
            reserved3: 0,
            pwsz_val: ptr::null_mut(),
            extra: 0,
        };
        let hr = get_value(store.as_ptr(), &PKEY_DEVICE_FRIENDLY_NAME, &mut pv);
        let name = if hr == S_OK && pv.vt == VT_LPWSTR && !pv.pwsz_val.is_null() {
            wide_ptr_to_string(pv.pwsz_val)
        } else {
            "Audio Output".into()
        };
        PropVariantClear(&mut pv);
        name
    }

    pub fn list_active_outputs() -> Result<(Vec<(String, String)>, Option<String>), String> {
        let _com = ComInitGuard::new()?;
        unsafe {
            let mut enum_raw: *mut c_void = ptr::null_mut();
            let hr = CoCreateInstance(
                &CLSID_MMDEVICE_ENUMERATOR,
                ptr::null_mut(),
                CLSCTX_ALL,
                &IID_IMMDEVICE_ENUMERATOR,
                &mut enum_raw,
            );
            if hr != S_OK || enum_raw.is_null() {
                return Err(format!("CoCreateInstance(MMDeviceEnumerator) failed: 0x{:08X}", hr as u32));
            }
            let enumerator = ComPtr(enum_raw);

            let get_default: extern "system" fn(*mut c_void, u32, u32, *mut *mut c_void) -> i32 =
                std::mem::transmute(enumerator.vtable_fn(4));
            let mut def_raw: *mut c_void = ptr::null_mut();
            let default_id = if get_default(enumerator.as_ptr(), E_RENDER, E_CONSOLE, &mut def_raw) == S_OK
                && !def_raw.is_null()
            {
                let def_dev = ComPtr(def_raw);
                device_id(&def_dev).ok()
            } else {
                None
            };

            let enum_endpoints: extern "system" fn(*mut c_void, u32, u32, *mut *mut c_void) -> i32 =
                std::mem::transmute(enumerator.vtable_fn(3));
            let mut col_raw: *mut c_void = ptr::null_mut();
            let hr = enum_endpoints(enumerator.as_ptr(), E_RENDER, DEVICE_STATE_ACTIVE, &mut col_raw);
            if hr != S_OK || col_raw.is_null() {
                return Err(format!("EnumAudioEndpoints failed: 0x{:08X}", hr as u32));
            }
            let collection = ComPtr(col_raw);

            let get_count: extern "system" fn(*mut c_void, *mut u32) -> i32 =
                std::mem::transmute(collection.vtable_fn(3));
            let mut count = 0u32;
            let hr = get_count(collection.as_ptr(), &mut count);
            if hr != S_OK {
                return Err(format!("IMMDeviceCollection::GetCount failed: 0x{:08X}", hr as u32));
            }

            let get_item: extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 =
                std::mem::transmute(collection.vtable_fn(4));
            let mut devices = Vec::with_capacity(count as usize);
            for i in 0..count {
                let mut dev_raw: *mut c_void = ptr::null_mut();
                if get_item(collection.as_ptr(), i, &mut dev_raw) == S_OK && !dev_raw.is_null() {
                    let dev = ComPtr(dev_raw);
                    if let Ok(id) = device_id(&dev) {
                        let name = device_friendly_name(&dev);
                        devices.push((id, name));
                    }
                }
            }
            Ok((devices, default_id))
        }
    }

    pub fn set_default_output(id: &str) -> Result<(), String> {
        let _com = ComInitGuard::new()?;
        let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let mut policy_raw: *mut c_void = ptr::null_mut();
            let hr = CoCreateInstance(
                &CLSID_POLICY_CONFIG,
                ptr::null_mut(),
                CLSCTX_ALL,
                &IID_IPOLICY_CONFIG,
                &mut policy_raw,
            );
            if hr != S_OK || policy_raw.is_null() {
                return Err(format!("CoCreateInstance(PolicyConfig) failed: 0x{:08X}", hr as u32));
            }
            let policy = ComPtr(policy_raw);
            let set_default: extern "system" fn(*mut c_void, *const u16, u32) -> i32 =
                std::mem::transmute(policy.vtable_fn(13));
            for role in [E_CONSOLE, E_MULTIMEDIA, E_COMMUNICATIONS] {
                let hr = set_default(policy.as_ptr(), wide.as_ptr(), role);
                if hr != S_OK {
                    return Err(format!(
                        "SetDefaultEndpoint(role={role}) failed: 0x{:08X}",
                        hr as u32
                    ));
                }
            }
            Ok(())
        }
    }

    pub fn switch_next() -> Result<String, String> {
        let (devices, default_id) = list_active_outputs()?;
        if devices.is_empty() {
            return Err("No active audio output devices found".into());
        }
        if devices.len() == 1 {
            return Ok(devices[0].1.clone());
        }
        let next_idx = match default_id.as_deref() {
            Some(cur) => devices
                .iter()
                .position(|(id, _)| id == cur)
                .map(|i| (i + 1) % devices.len())
                .unwrap_or(0),
            None => 0,
        };
        let (next_id, next_name) = &devices[next_idx];
        set_default_output(next_id)?;
        Ok(next_name.clone())
    }
}

#[cfg(target_os = "windows")]
pub fn switch_next_audio_output() -> Result<String, String> {
    audio_switch::switch_next()
}

#[cfg(all(test, target_os = "windows"))]
pub fn list_audio_outputs() -> Result<(Vec<(String, String)>, Option<String>), String> {
    audio_switch::list_active_outputs()
}

#[cfg(not(target_os = "windows"))]
pub fn switch_next_audio_output() -> Result<String, String> {
    Err("Audio output switching is only supported on Windows".into())
}

#[cfg(target_os = "windows")]
fn send_media_key(kind: MediaKind) -> Result<(), String> {
    let vk = match kind {
        MediaKind::PlayPause => VK_MEDIA_PLAY_PAUSE,
        MediaKind::NextTrack => VK_MEDIA_NEXT_TRACK,
        MediaKind::PrevTrack => VK_MEDIA_PREV_TRACK,
        MediaKind::Stop => VK_MEDIA_STOP,
        MediaKind::VolumeUp => VK_VOLUME_UP,
        MediaKind::VolumeDown => VK_VOLUME_DOWN,
        MediaKind::Mute => VK_VOLUME_MUTE,
    };
    send_inputs(&[key_input(vk, 0), key_input(vk, KEYEVENTF_KEYUP)])
}

/// Handles Windows-blocked synthetic shortcuts natively (Lock PC, Screenshot, Task Manager),
/// then falls back to SendInput with extended key flags and scan codes.
#[cfg(target_os = "windows")]
fn send_hotkey_smart(
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
    key: &str,
) -> Result<String, String> {
    let up = key.trim().to_ascii_uppercase();
    // Windows blocks synthetic Win+L via SendInput for security.
    if win && !ctrl && !alt && !shift && up == "L" {
        lock_workstation()?;
        return Ok("Locked PC".into());
    }
    // Native Snipping Tool trigger is far more reliable than synthetic Win+Shift+S.
    if win && shift && !ctrl && !alt && up == "S" {
        launch_app("ms-screenclip:", "")?;
        return Ok("Opened Screenshot".into());
    }
    // Launching taskmgr.exe directly bypasses UIPI/focus suppression of Ctrl+Shift+Esc.
    if ctrl && shift && !alt && !win && (up == "ESC" || up == "ESCAPE") {
        launch_app("taskmgr.exe", "")?;
        return Ok("Opened Task Manager".into());
    }
    send_hotkey(ctrl, alt, shift, win, key)?;
    Ok(format!("Hotkey: {key}"))
}

#[cfg(not(target_os = "windows"))]
fn send_hotkey_smart(
    _ctrl: bool,
    _alt: bool,
    _shift: bool,
    _win: bool,
    _key: &str,
) -> Result<String, String> {
    Err("Hotkeys only implemented on Windows".into())
}

#[cfg(target_os = "windows")]
fn lock_workstation() -> Result<(), String> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Shutdown::LockWorkStation;

    let ok = unsafe { LockWorkStation() };
    if ok == 0 {
        let err = unsafe { GetLastError() };
        Err(format!("Lock PC failed (Win32 error {err})"))
    } else {
        Ok(())
    }
}

#[cfg(target_os = "windows")]
fn send_hotkey(ctrl: bool, alt: bool, shift: bool, win: bool, key: &str) -> Result<(), String> {
    let vk = resolve_vk(key).ok_or_else(|| format!("Unsupported key name: '{key}'"))?;
    let mut mods = Vec::new();
    if ctrl {
        mods.push(VK_CONTROL);
    }
    if alt {
        mods.push(VK_MENU);
    }
    if shift {
        mods.push(VK_SHIFT);
    }
    if win {
        mods.push(VK_LWIN);
    }

    let mut inputs = Vec::with_capacity(mods.len() * 2 + 2);
    for &m in &mods {
        inputs.push(key_input(m, 0));
    }
    inputs.push(key_input(vk, 0));
    inputs.push(key_input(vk, KEYEVENTF_KEYUP));
    for &m in mods.iter().rev() {
        inputs.push(key_input(m, KEYEVENTF_KEYUP));
    }
    send_inputs(&inputs)
}

#[cfg(target_os = "windows")]
fn send_unicode_text(text: &str) -> Result<(), String> {
    let mut inputs = Vec::with_capacity(text.len() * 2);
    for unit in text.encode_utf16() {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: unit,
                    dwFlags: KEYEVENTF_UNICODE,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: 0,
                    wScan: unit,
                    dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
    }
    send_inputs(&inputs)
}

#[cfg(not(target_os = "windows"))]
fn send_media_key(_kind: MediaKind) -> Result<(), String> {
    Err("Media keys only implemented on Windows".into())
}

#[cfg(not(target_os = "windows"))]
fn send_hotkey(_ctrl: bool, _alt: bool, _shift: bool, _win: bool, _key: &str) -> Result<(), String> {
    Err("Hotkeys only implemented on Windows".into())
}

#[cfg(target_os = "windows")]
fn mouse_input(flags: u32, mouse_data: u32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: mouse_data,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

#[cfg(target_os = "windows")]
fn send_mouse(kind: MouseKind) -> Result<(), String> {
    let inputs = match kind {
        MouseKind::LeftClick => vec![
            mouse_input(MOUSEEVENTF_LEFTDOWN, 0),
            mouse_input(MOUSEEVENTF_LEFTUP, 0),
        ],
        MouseKind::RightClick => vec![
            mouse_input(MOUSEEVENTF_RIGHTDOWN, 0),
            mouse_input(MOUSEEVENTF_RIGHTUP, 0),
        ],
        MouseKind::MiddleClick => vec![
            mouse_input(MOUSEEVENTF_MIDDLEDOWN, 0),
            mouse_input(MOUSEEVENTF_MIDDLEUP, 0),
        ],
        MouseKind::DoubleClick => vec![
            mouse_input(MOUSEEVENTF_LEFTDOWN, 0),
            mouse_input(MOUSEEVENTF_LEFTUP, 0),
            mouse_input(MOUSEEVENTF_LEFTDOWN, 0),
            mouse_input(MOUSEEVENTF_LEFTUP, 0),
        ],
        MouseKind::ScrollUp => vec![mouse_input(MOUSEEVENTF_WHEEL, 120)],
        MouseKind::ScrollDown => vec![mouse_input(MOUSEEVENTF_WHEEL, (-120i32) as u32)],
    };
    send_inputs(&inputs)
}

#[cfg(not(target_os = "windows"))]
fn send_mouse(_kind: MouseKind) -> Result<(), String> {
    Err("Mouse events only implemented on Windows".into())
}

#[cfg(not(target_os = "windows"))]
fn send_unicode_text(_text: &str) -> Result<(), String> {
    Err("TypeText only implemented on Windows".into())
}

fn normalize_app_target(raw: &str) -> &str {
    let trimmed = raw.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        trimmed[1..trimmed.len() - 1].trim()
    } else {
        trimmed
    }
}

#[cfg(target_os = "windows")]
fn to_wide_null(s: &str) -> Vec<u16> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

#[cfg(target_os = "windows")]
fn should_pass_parent_dir(target: &str) -> bool {
    let lower = target.to_ascii_lowercase();
    if lower.starts_with("shell:") {
        return false;
    }
    let ext = std::path::Path::new(target)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    // Preserve shortcut's own "Start in" directory for .lnk/.url/.msc/.appref-ms.
    !matches!(ext.as_str(), "lnk" | "url" | "msc" | "appref-ms")
}

#[cfg(target_os = "windows")]
fn shell_execute_error_message(code: isize) -> String {
    match code {
        0 => "Out of memory or resources".into(),
        2 => "File not found".into(),
        3 => "Path not found".into(),
        5 => "Access denied".into(),
        8 => "Not enough memory".into(),
        11 => "Invalid executable format".into(),
        26 => "Sharing violation".into(),
        27 | 31 => "No application associated with this file type".into(),
        _ => format!("ShellExecuteW failed (code {code})"),
    }
}

#[cfg(target_os = "windows")]
struct ComStaGuard(bool);

#[cfg(target_os = "windows")]
impl ComStaGuard {
    fn init() -> Self {
        use windows_sys::Win32::System::Com::{
            COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx,
        };
        let hr = unsafe {
            CoInitializeEx(
                std::ptr::null(),
                (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
            )
        };
        // S_OK (0) and S_FALSE (1) require a matching CoUninitialize; RPC_E_CHANGED_MODE does not.
        Self(hr >= 0)
    }
}

#[cfg(target_os = "windows")]
impl Drop for ComStaGuard {
    fn drop(&mut self) {
        if self.0 {
            use windows_sys::Win32::System::Com::CoUninitialize;
            unsafe {
                CoUninitialize();
            }
        }
    }
}

#[cfg(target_os = "windows")]
fn launch_app(target: &str, args: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let _com = ComStaGuard::init();
    let op_w = to_wide_null("open");
    let file_w = to_wide_null(target);
    let args_w = if args.is_empty() {
        None
    } else {
        Some(to_wide_null(args))
    };
    let dir_w = if should_pass_parent_dir(target) {
        std::path::Path::new(target)
            .parent()
            .filter(|p| !p.as_os_str().is_empty() && p.exists())
            .map(|p| to_wide_null(&p.to_string_lossy()))
    } else {
        None
    };

    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op_w.as_ptr(),
            file_w.as_ptr(),
            args_w.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
            dir_w.as_ref().map_or(std::ptr::null(), |v| v.as_ptr()),
            SW_SHOWNORMAL,
        )
    } as isize;

    if rc <= 32 {
        Err(format!("Launch failed: {}", shell_execute_error_message(rc)))
    } else {
        Ok(())
    }
}

#[cfg(not(target_os = "windows"))]
fn launch_app(target: &str, args: &str) -> Result<(), String> {
    let mut cmd = Command::new(target);
    if !args.is_empty() {
        cmd.args(args.split_whitespace());
    }
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Launch failed: {e}"))
}

fn app_fallback_candidates(target: &str) -> Vec<&'static str> {
    let lower = target.to_ascii_lowercase();
    let base = std::path::Path::new(&lower)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&lower);
    match base {
        "wt.exe" | "wt" => vec!["pwsh.exe", "powershell.exe", "cmd.exe"],
        "calc.exe" | "calc" => vec![
            r"C:\Windows\System32\win32calc.exe",
            r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App",
        ],
        _ => Vec::new(),
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct AppMatchCriteria {
    exe_names: Vec<String>,
    exe_paths: Vec<String>,
    require_explorer_window: bool,
}

impl AppMatchCriteria {
    fn is_empty(&self) -> bool {
        self.exe_names.is_empty() && self.exe_paths.is_empty()
    }

    fn add_exe_name(&mut self, name: &str) {
        let low = name.trim().to_ascii_lowercase();
        if !low.is_empty() && !self.exe_names.contains(&low) {
            self.exe_names.push(low);
        }
    }

    fn add_exe_path(&mut self, path: &std::path::Path) {
        let full = path.to_string_lossy().to_ascii_lowercase();
        if !full.is_empty() && !self.exe_paths.contains(&full) {
            self.exe_paths.push(full);
        }
        if let Some(fname) = path.file_name().and_then(|n| n.to_str()) {
            self.add_exe_name(fname);
        }
    }
}

fn extract_process_start_exe(args: &str) -> Option<String> {
    let idx = args.to_ascii_lowercase().find("--processstart")?;
    let rest = args[idx + "--processstart".len()..].trim_start();
    let rest = rest.strip_prefix('=').unwrap_or(rest).trim_start();
    let token = if let Some(after_q) = rest.strip_prefix('"') {
        after_q.split('"').next().unwrap_or("")
    } else {
        rest.split_whitespace().next().unwrap_or("")
    };
    let fname = std::path::Path::new(token)
        .file_name()
        .and_then(|n| n.to_str())?
        .trim();
    if fname.is_empty() {
        None
    } else if fname.to_ascii_lowercase().ends_with(".exe") {
        Some(fname.to_string())
    } else {
        Some(format!("{fname}.exe"))
    }
}

#[cfg(target_os = "windows")]
#[derive(Clone)]
struct LnkTargetInfo {
    target_path: String,
    arguments: String,
}

#[cfg(target_os = "windows")]
fn resolve_lnk_target_cached(lnk_path: &std::path::Path) -> Option<LnkTargetInfo> {
    use std::collections::HashMap;
    use std::os::windows::process::CommandExt;
    use std::sync::{Mutex, OnceLock};
    use std::time::SystemTime;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    static CACHE: OnceLock<Mutex<HashMap<String, (Option<SystemTime>, Option<LnkTargetInfo>)>>> =
        OnceLock::new();

    let key = lnk_path.to_string_lossy().to_ascii_lowercase();
    let mtime = std::fs::metadata(lnk_path).and_then(|m| m.modified()).ok();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some((cached_mtime, info)) = guard.get(&key) {
            if *cached_mtime == mtime {
                return info.clone();
            }
        }
    }

    let p_str = lnk_path.to_string_lossy().replace('\'', "''");
    let script = format!(
        "[Console]::OutputEncoding=[System.Text.UTF8Encoding]::new($false); \
         $s=(New-Object -ComObject WScript.Shell).CreateShortcut('{p_str}'); \
         Write-Output ($s.TargetPath + '|' + $s.Arguments)"
    );
    let parsed = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()
        .and_then(|out| {
            let text = String::from_utf8_lossy(&out.stdout);
            let line = text.lines().last()?.trim();
            let (target_path, arguments) = line.split_once('|')?;
            let target_path = target_path.trim().to_string();
            if target_path.is_empty() {
                None
            } else {
                Some(LnkTargetInfo {
                    target_path,
                    arguments: arguments.trim().to_string(),
                })
            }
        });

    if let Ok(mut guard) = cache.lock() {
        guard.insert(key, (mtime, parsed.clone()));
    }
    parsed
}

fn add_known_exe_aliases(criteria: &mut AppMatchCriteria, exe_name_lower: &str) {
    match exe_name_lower {
        "calc.exe" | "calc" => {
            criteria.add_exe_name("calculatorapp.exe");
            criteria.add_exe_name("win32calc.exe");
        }
        "wt.exe" | "wt" => {
            criteria.add_exe_name("windowsterminal.exe");
        }
        "explorer.exe" | "explorer" => {
            criteria.require_explorer_window = true;
        }
        _ => {}
    }
}

fn resolve_app_match_criteria(target: &str) -> AppMatchCriteria {
    let mut criteria = AppMatchCriteria::default();
    let lower = target.to_ascii_lowercase();

    if lower.starts_with("ms-settings:") {
        criteria.add_exe_name("systemsettings.exe");
        return criteria;
    }
    if lower.eq_ignore_ascii_case("ms-screenclip:") {
        criteria.add_exe_name("snippingtool.exe");
        criteria.add_exe_name("screenclippinghost.exe");
        return criteria;
    }
    if lower.starts_with("shell:") {
        if lower.contains("windowscalculator") {
            criteria.add_exe_name("calculatorapp.exe");
        }
        return criteria;
    }

    let p = std::path::Path::new(target);
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if ext == "lnk" {
        #[cfg(target_os = "windows")]
        if let Some(info) = resolve_lnk_target_cached(p) {
            let tp = std::path::Path::new(&info.target_path);
            let tp_name = tp
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if tp_name == "update.exe" {
                if let Some(real_exe) = extract_process_start_exe(&info.arguments) {
                    criteria.add_exe_name(&real_exe);
                }
            } else if matches!(
                tp_name.as_str(),
                "cmd.exe" | "powershell.exe" | "pwsh.exe" | "wscript.exe" | "cscript.exe"
            ) && !info.arguments.is_empty()
            {
                // Wrapper shortcut running a script; let it launch rather than focusing an unrelated shell.
                return criteria;
            } else if tp_name.ends_with(".exe") {
                criteria.add_exe_path(tp);
                add_known_exe_aliases(&mut criteria, &tp_name);
            }
        }
        return criteria;
    }

    if matches!(ext.as_str(), "bat" | "cmd" | "url" | "msc" | "appref-ms") {
        return criteria;
    }

    if ext == "exe" || ext.is_empty() {
        let base_name = p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(target);
        let exe_name = if base_name.to_ascii_lowercase().ends_with(".exe") {
            base_name.to_string()
        } else {
            format!("{base_name}.exe")
        };
        criteria.add_exe_name(&exe_name);
        add_known_exe_aliases(&mut criteria, &exe_name.to_ascii_lowercase());
        if let Some(resolved) = crate::app_icon::resolve_app_path(target) {
            criteria.add_exe_path(&resolved);
        }
    }

    criteria
}

#[cfg(target_os = "windows")]
enum WindowToggleOutcome {
    Focused,
    Minimized,
}

#[cfg(target_os = "windows")]
fn query_process_image_lower(pid: u32) -> Option<(String, String)> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };

    if pid == 0 {
        return None;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        if ok == 0 || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]).to_ascii_lowercase();
        let name = std::path::Path::new(&full)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        Some((full, name))
    }
}

#[cfg(target_os = "windows")]
fn window_class_name(hwnd: windows_sys::Win32::Foundation::HWND) -> String {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetClassNameW;
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if n <= 0 {
        String::new()
    } else {
        String::from_utf16_lossy(&buf[..n as usize])
    }
}

#[cfg(target_os = "windows")]
fn match_score_for_pid(pid: u32, criteria: &AppMatchCriteria) -> u8 {
    let Some((full, name)) = query_process_image_lower(pid) else {
        return 0;
    };
    if criteria.exe_paths.iter().any(|p| p == &full) {
        2
    } else if criteria.exe_names.iter().any(|n| n == &name) {
        1
    } else {
        0
    }
}

#[cfg(target_os = "windows")]
fn match_score_for_window(
    hwnd: windows_sys::Win32::Foundation::HWND,
    class_name: &str,
    criteria: &AppMatchCriteria,
) -> u8 {
    use windows_sys::Win32::Foundation::{HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumChildWindows, GetWindowThreadProcessId};

    let mut pid: u32 = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
    }
    let score = match_score_for_pid(pid, criteria);
    if score > 0 {
        return score;
    }

    if class_name == "ApplicationFrameWindow" {
        struct ChildSearch<'a> {
            host_pid: u32,
            criteria: &'a AppMatchCriteria,
            best: u8,
        }
        unsafe extern "system" fn child_cb(child: HWND, lparam: LPARAM) -> i32 {
            let state = &mut *(lparam as *mut ChildSearch<'_>);
            let mut cpid: u32 = 0;
            GetWindowThreadProcessId(child, &mut cpid);
            if cpid != 0 && cpid != state.host_pid {
                let s = match_score_for_pid(cpid, state.criteria);
                if s > state.best {
                    state.best = s;
                }
                if state.best >= 2 {
                    return 0;
                }
            }
            1
        }
        let mut search = ChildSearch {
            host_pid: pid,
            criteria,
            best: 0,
        };
        unsafe {
            EnumChildWindows(
                hwnd,
                Some(child_cb),
                &mut search as *mut ChildSearch<'_> as LPARAM,
            );
        }
        return search.best;
    }

    0
}

#[cfg(target_os = "windows")]
fn is_window_cloaked(hwnd: windows_sys::Win32::Foundation::HWND) -> bool {
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    let mut cloaked: u32 = 0;
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            &mut cloaked as *mut u32 as *mut core::ffi::c_void,
            std::mem::size_of::<u32>() as u32,
        )
    };
    hr == 0 && cloaked != 0
}

#[cfg(target_os = "windows")]
struct FoundAppWindow {
    fg: windows_sys::Win32::Foundation::HWND,
    fg_match: windows_sys::Win32::Foundation::HWND,
    best_hwnd: windows_sys::Win32::Foundation::HWND,
}

#[cfg(target_os = "windows")]
fn find_existing_app_window(criteria: &AppMatchCriteria) -> Option<FoundAppWindow> {
    use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GA_ROOTOWNER, GW_OWNER, GWL_EXSTYLE, GetAncestor, GetForegroundWindow,
        GetWindow, GetWindowLongW, GetWindowRect, GetWindowTextLengthW, IsIconic, IsWindowVisible,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    };

    if criteria.is_empty() {
        return None;
    }

    struct SearchState<'a> {
        criteria: &'a AppMatchCriteria,
        fg_root: HWND,
        best_hwnd: HWND,
        best_score: u8,
        fg_match: HWND,
    }

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> i32 {
        let state = &mut *(lparam as *mut SearchState<'_>);
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        if !GetWindow(hwnd, GW_OWNER).is_null() {
            return 1;
        }
        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if (ex_style & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)) != 0 {
            return 1;
        }
        if GetWindowTextLengthW(hwnd) <= 0 {
            return 1;
        }
        if IsIconic(hwnd) == 0 && is_window_cloaked(hwnd) {
            return 1;
        }
        let mut rc: RECT = std::mem::zeroed();
        if GetWindowRect(hwnd, &mut rc) == 0 || rc.right <= rc.left || rc.bottom <= rc.top {
            return 1;
        }

        let class_name = window_class_name(hwnd);
        if matches!(
            class_name.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "DV2ControlHost"
        ) {
            return 1;
        }
        if state.criteria.require_explorer_window
            && !matches!(class_name.as_str(), "CabinetWClass" | "ExploreWClass")
        {
            return 1;
        }

        let score = match_score_for_window(hwnd, &class_name, state.criteria);
        if score == 0 {
            return 1;
        }

        if hwnd == state.fg_root {
            state.fg_match = hwnd;
            return 0;
        }
        if score > state.best_score {
            state.best_score = score;
            state.best_hwnd = hwnd;
        }
        1
    }

    unsafe {
        let fg = GetForegroundWindow();
        let fg_root = if fg.is_null() {
            std::ptr::null_mut()
        } else {
            let root = GetAncestor(fg, GA_ROOTOWNER);
            if root.is_null() { fg } else { root }
        };

        let mut state = SearchState {
            criteria,
            fg_root,
            best_hwnd: std::ptr::null_mut(),
            best_score: 0,
            fg_match: std::ptr::null_mut(),
        };
        EnumWindows(Some(enum_cb), &mut state as *mut SearchState<'_> as LPARAM);

        if state.fg_match.is_null() && state.best_hwnd.is_null() {
            None
        } else {
            Some(FoundAppWindow {
                fg,
                fg_match: state.fg_match,
                best_hwnd: state.best_hwnd,
            })
        }
    }
}

#[cfg(target_os = "windows")]
fn try_toggle_existing_app_window(criteria: &AppMatchCriteria) -> Option<WindowToggleOutcome> {
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        ASFW_ANY, AllowSetForegroundWindow, BringWindowToTop, GetForegroundWindow,
        GetWindowThreadProcessId, IsIconic, SW_MINIMIZE, SW_RESTORE, SW_SHOW, SetForegroundWindow,
        ShowWindow, SwitchToThisWindow,
    };

    let found = find_existing_app_window(criteria)?;
    let fg = found.fg;

    unsafe {
        if !found.fg_match.is_null() && IsIconic(found.fg_match) == 0 {
            ShowWindow(found.fg_match, SW_MINIMIZE);
            return Some(WindowToggleOutcome::Minimized);
        }

        let target_hwnd = if !found.fg_match.is_null() {
            found.fg_match
        } else {
            found.best_hwnd
        };
        if target_hwnd.is_null() {
            return None;
        }

        if IsIconic(target_hwnd) != 0 {
            ShowWindow(target_hwnd, SW_RESTORE);
        } else {
            ShowWindow(target_hwnd, SW_SHOW);
        }

        let fg_tid = if !fg.is_null() {
            GetWindowThreadProcessId(fg, std::ptr::null_mut())
        } else {
            0
        };
        let cur_tid = GetCurrentThreadId();
        let attached = fg_tid != 0 && fg_tid != cur_tid && AttachThreadInput(cur_tid, fg_tid, 1) != 0;
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let ok = SetForegroundWindow(target_hwnd);
        BringWindowToTop(target_hwnd);
        if attached {
            AttachThreadInput(cur_tid, fg_tid, 0);
        }
        if ok == 0 || GetForegroundWindow() != target_hwnd {
            SwitchToThisWindow(target_hwnd, 1);
        }
        Some(WindowToggleOutcome::Focused)
    }
}

pub fn is_app_window_open(target: &str, args: &str) -> bool {
    #[cfg(target_os = "windows")]
    {
        let trimmed = normalize_app_target(target);
        if trimmed.is_empty() || !args.trim().is_empty() {
            return false;
        }
        let criteria = resolve_app_match_criteria(trimmed);
        find_existing_app_window(&criteria).is_some()
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (target, args);
        false
    }
}

pub const MULTI_PRESS_WINDOW: std::time::Duration = std::time::Duration::from_millis(650);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressDecision {
    Trigger,
    Pending { count: u8, required: u8 },
}

#[derive(Debug, Clone, Copy, Default)]
struct KeyTapState {
    tap_count: u8,
    last_tap_at: Option<std::time::Instant>,
}

/// Tracks per-key press counts and debounce timestamps for multi-tap activation.
pub struct PressDebouncer {
    last_accepted_at: [Option<std::time::Instant>; crate::protocol::KEY_COUNT],
}

impl PressDebouncer {
    pub fn new() -> Self {
        Self {
            last_accepted_at: [None; crate::protocol::KEY_COUNT],
        }
    }

    pub fn accept(&mut self, idx: usize, debounce_ms: u32, now: std::time::Instant) -> bool {
        if idx >= crate::protocol::KEY_COUNT {
            return false;
        }
        if debounce_ms > 0 {
            if let Some(prev) = self.last_accepted_at[idx] {
                if now.saturating_duration_since(prev)
                    < std::time::Duration::from_millis(debounce_ms as u64)
                {
                    return false;
                }
            }
        }
        self.last_accepted_at[idx] = Some(now);
        true
    }
}

pub struct PressInputTracker {
    keys: [KeyTapState; crate::protocol::KEY_COUNT],
}

impl PressInputTracker {
    pub fn new() -> Self {
        Self {
            keys: [KeyTapState::default(); crate::protocol::KEY_COUNT],
        }
    }

    pub fn reset(&mut self, idx: usize) {
        if let Some(slot) = self.keys.get_mut(idx) {
            *slot = KeyTapState::default();
        }
    }

    pub fn reset_all(&mut self) {
        self.keys = [KeyTapState::default(); crate::protocol::KEY_COUNT];
    }

    pub fn evaluate(
        &mut self,
        idx: usize,
        mode: crate::config::PressActivationMode,
        action: &Action,
        now: std::time::Instant,
    ) -> PressDecision {
        self.evaluate_with(idx, mode, action, now, is_app_window_open)
    }

    pub fn evaluate_with<F>(
        &mut self,
        idx: usize,
        mode: crate::config::PressActivationMode,
        action: &Action,
        now: std::time::Instant,
        is_app_open: F,
    ) -> PressDecision
    where
        F: FnOnce(&str, &str) -> bool,
    {
        if idx >= crate::protocol::KEY_COUNT {
            return PressDecision::Trigger;
        }
        let required = required_press_count(mode, action, is_app_open);
        if required <= 1 {
            self.reset(idx);
            return PressDecision::Trigger;
        }
        let state = &mut self.keys[idx];
        let within_window = state
            .last_tap_at
            .is_some_and(|t| now.saturating_duration_since(t) <= MULTI_PRESS_WINDOW);
        let next_count = if within_window {
            state.tap_count.saturating_add(1)
        } else {
            1
        };
        if next_count >= required {
            self.reset(idx);
            PressDecision::Trigger
        } else {
            state.tap_count = next_count;
            state.last_tap_at = Some(now);
            PressDecision::Pending {
                count: next_count,
                required,
            }
        }
    }
}

fn required_press_count<F>(
    mode: crate::config::PressActivationMode,
    action: &Action,
    is_app_open: F,
) -> u8
where
    F: FnOnce(&str, &str) -> bool,
{
    let base = mode.required_presses();
    if base <= 1 {
        return 1;
    }
    if let Action::OpenApp { path, args } = action {
        if is_app_open(path, args) {
            return 1;
        }
    }
    base
}

fn open_or_toggle_app(target: &str, args: &str) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    if args.is_empty() {
        let criteria = resolve_app_match_criteria(target);
        if let Some(outcome) = try_toggle_existing_app_window(&criteria) {
            let label = crate::app_icon::short_app_label(target);
            let display = if label.is_empty() { target } else { label.as_str() };
            return Ok(match outcome {
                WindowToggleOutcome::Focused => format!("Focused {display}"),
                WindowToggleOutcome::Minimized => format!("Minimized {display}"),
            });
        }
    }

    let launched = launch_app_with_fallback(target, args)?;
    Ok(format!("Launched {launched}"))
}

fn launch_app_with_fallback(target: &str, args: &str) -> Result<String, String> {
    match launch_app(target, args) {
        Ok(()) => Ok(target.to_string()),
        Err(first_err) => {
            for candidate in app_fallback_candidates(target) {
                if launch_app(candidate, args).is_ok() {
                    return Ok(candidate.to_string());
                }
            }
            Err(first_err)
        }
    }
}

#[cfg(target_os = "windows")]
fn sleep_pc() -> Result<(), String> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Power::SetSuspendState;

    // bHibernate = 0 (sleep, not hibernate), bForce = 0, bWakeupEventsDisabled = 0.
    let ok = unsafe { SetSuspendState(0, 0, 0) };
    if ok == 0 {
        let err = unsafe { GetLastError() };
        Err(format!("Sleep PC failed (Win32 error {err})"))
    } else {
        Ok(())
    }
}

#[cfg(not(target_os = "windows"))]
fn sleep_pc() -> Result<(), String> {
    Err("Sleep PC is only implemented on Windows".into())
}

#[cfg(target_os = "windows")]
fn shutdown_pc() -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    Command::new("shutdown.exe")
        .args(["/s", "/t", "0"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Shutdown PC failed: {e}"))
}

#[cfg(not(target_os = "windows"))]
fn shutdown_pc() -> Result<(), String> {
    Err("Shutdown PC is only implemented on Windows".into())
}

fn is_safe_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://"))
        && url.len() > 8
        && !url.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_validation_allows_query_params_and_blocks_bad_schemes() {
        assert!(is_safe_url("https://example.com/path?a=1&b=2"));
        assert!(is_safe_url("HTTP://localhost:8080/"));
        assert!(!is_safe_url(""));
        assert!(!is_safe_url("https://"));
        assert!(!is_safe_url("javascript:alert(1)"));
        assert!(!is_safe_url("file:///C:/Windows/win.ini"));
        assert!(!is_safe_url("https://example.com\ncalc.exe"));
    }

    #[test]
    fn normalize_app_target_strips_surrounding_quotes() {
        assert_eq!(
            normalize_app_target("  \"C:\\Program Files\\App\\app.exe\"  "),
            "C:\\Program Files\\App\\app.exe"
        );
        assert_eq!(normalize_app_target("C:\\app.lnk"), "C:\\app.lnk");
        assert_eq!(normalize_app_target("\"\""), "");
    }

    #[test]
    fn missing_terminal_and_calc_have_fallbacks() {
        assert_eq!(
            app_fallback_candidates("wt.exe"),
            vec!["pwsh.exe", "powershell.exe", "cmd.exe"]
        );
        assert!(app_fallback_candidates("calc.exe").iter().any(|c| c.contains("win32calc.exe")));
        assert!(app_fallback_candidates("notepad.exe").is_empty());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn extended_vk_flags_set_for_win_arrows_and_media() {
        assert!(is_extended_vk(VK_LWIN));
        assert!(is_extended_vk(VK_LEFT));
        assert!(is_extended_vk(VK_RIGHT));
        assert!(is_extended_vk(VK_VOLUME_UP));
        assert!(is_extended_vk(VK_MEDIA_PLAY_PAUSE));
        assert!(!is_extended_vk(b'A' as u16));
        assert!(!is_extended_vk(VK_SHIFT));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn shortcut_parent_dir_is_preserved_and_lnk_launches() {
        assert!(!should_pass_parent_dir("C:\\Users\\test\\Desktop\\App.lnk"));
        assert!(!should_pass_parent_dir("C:\\Users\\test\\Desktop\\Site.url"));
        assert!(!should_pass_parent_dir("shell:AppsFolder\\Pkg!App"));
        assert!(should_pass_parent_dir("C:\\Windows\\explorer.exe"));

        // Verify a real .lnk shortcut launches cleanly via ShellExecuteW without leaving a window.
        let tmp = std::env::temp_dir();
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let lnk = tmp.join(format!("ryunix_test_{stamp}.lnk"));
        let marker = tmp.join(format!("ryunix_test_{stamp}.ok"));
        let ps_cmd = format!(
            "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}'); \
             $s.TargetPath='cmd.exe'; \
             $s.Arguments='/c echo ok > \"{}\"'; \
             $s.WindowStyle=7; \
             $s.Save()",
            lnk.to_string_lossy().replace('\'', "''"),
            marker.to_string_lossy().replace('\'', "''"),
        );
        let status = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &ps_cmd])
            .status()
            .expect("powershell should create temp shortcut");
        assert!(status.success(), "temp .lnk creation failed");

        let res = launch_app(&lnk.to_string_lossy(), "");
        let mut found = false;
        for _ in 0..30 {
            if marker.exists() {
                found = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let _ = std::fs::remove_file(&lnk);
        let _ = std::fs::remove_file(&marker);
        assert!(res.is_ok(), "launch_app failed on .lnk: {res:?}");
        assert!(found, ".lnk shortcut target did not run");
    }

    #[test]
    fn extract_process_start_parses_squirrel_arguments() {
        assert_eq!(
            extract_process_start_exe("--processStart Discord.exe"),
            Some("Discord.exe".into())
        );
        assert_eq!(
            extract_process_start_exe("--processStart=\"My App.exe\" --foo"),
            Some("My App.exe".into())
        );
        assert_eq!(extract_process_start_exe("--other"), None);
    }

    #[test]
    fn app_match_criteria_resolves_builtins_and_protocols() {
        let calc = resolve_app_match_criteria("calc.exe");
        assert!(calc.exe_names.contains(&"calc.exe".to_string()));
        assert!(calc.exe_names.contains(&"calculatorapp.exe".to_string()));
        assert!(!calc.require_explorer_window);

        let exp = resolve_app_match_criteria("explorer.exe");
        assert!(exp.exe_names.contains(&"explorer.exe".to_string()));
        assert!(exp.require_explorer_window);

        let settings = resolve_app_match_criteria("ms-settings:display");
        assert_eq!(settings.exe_names, vec!["systemsettings.exe"]);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn toggle_existing_window_restores_minimized_window() {
        use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, IsIconic, RegisterClassW,
            SW_SHOWMINNOACTIVE, ShowWindow, UnregisterClassW, WNDCLASSW, WS_OVERLAPPEDWINDOW,
            WS_VISIBLE,
        };

        unsafe extern "system" fn wnd_proc(
            hwnd: HWND,
            msg: u32,
            wp: WPARAM,
            lp: LPARAM,
        ) -> LRESULT {
            DefWindowProcW(hwnd, msg, wp, lp)
        }

        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let class_name = to_wide_null(&format!("RyunixToggleTest_{stamp}"));
        let title = to_wide_null("ryunix_toggle_test_window");
        let hinst = unsafe { GetModuleHandleW(std::ptr::null()) };
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
        };
        assert_ne!(unsafe { RegisterClassW(&wc) }, 0, "RegisterClassW failed");

        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class_name.as_ptr(),
                title.as_ptr(),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                -2000,
                -2000,
                200,
                120,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinst,
                std::ptr::null(),
            )
        };
        assert!(!hwnd.is_null(), "CreateWindowExW failed");

        unsafe {
            ShowWindow(hwnd, SW_SHOWMINNOACTIVE);
        }
        assert_ne!(unsafe { IsIconic(hwnd) }, 0, "window should start minimized");

        let cur_exe = std::env::current_exe().expect("current_exe");
        let mut criteria = AppMatchCriteria::default();
        criteria.add_exe_path(&cur_exe);

        let outcome = try_toggle_existing_app_window(&criteria);
        let restored = unsafe { IsIconic(hwnd) == 0 };

        unsafe {
            DestroyWindow(hwnd);
            UnregisterClassW(class_name.as_ptr(), hinst);
        }

        assert!(
            matches!(outcome, Some(WindowToggleOutcome::Focused)),
            "expected Focused outcome, got {:?}",
            outcome.map(|o| match o {
                WindowToggleOutcome::Focused => "Focused",
                WindowToggleOutcome::Minimized => "Minimized",
            })
        );
        assert!(restored, "minimized window should have been restored");
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn list_audio_outputs_reads_active_devices_and_serde_roundtrips() {
        let act = Action::SwitchAudioOutput;
        let json = serde_json::to_string(&act).expect("serialize SwitchAudioOutput");
        let parsed: Action = serde_json::from_str(&json).expect("deserialize SwitchAudioOutput");
        assert_eq!(parsed, act);

        let (devices, default_id) = list_audio_outputs().expect("list_audio_outputs");
        // Headless CI runners may have no active audio outputs attached.
        if let Some(def) = &default_id {
            assert!(
                devices.iter().any(|(id, _)| id == def),
                "default device id {def} not found in active outputs: {devices:?}"
            );
        }
    }

    #[test]
    fn press_debouncer_filters_within_cooldown_and_allows_zero() {
        let mut db = PressDebouncer::new();
        let t0 = std::time::Instant::now();
        assert!(db.accept(0, 50, t0));
        assert!(!db.accept(0, 50, t0 + std::time::Duration::from_millis(20)));
        assert!(db.accept(1, 50, t0 + std::time::Duration::from_millis(20)));
        assert!(db.accept(0, 50, t0 + std::time::Duration::from_millis(50)));
        assert!(db.accept(0, 0, t0 + std::time::Duration::from_millis(51)));
    }

    #[test]
    fn press_tracker_requires_multi_tap_only_when_target_app_is_closed() {
        use crate::config::PressActivationMode;

        let mut tracker = PressInputTracker::new();
        let open_app = Action::OpenApp {
            path: "chrome.exe".into(),
            args: String::new(),
        };
        let t0 = std::time::Instant::now();

        // App closed + DoublePress -> requires 2 taps within window.
        assert_eq!(
            tracker.evaluate_with(0, PressActivationMode::DoublePress, &open_app, t0, |_, _| false),
            PressDecision::Pending { count: 1, required: 2 }
        );
        assert_eq!(
            tracker.evaluate_with(
                0,
                PressActivationMode::DoublePress,
                &open_app,
                t0 + std::time::Duration::from_millis(200),
                |_, _| false,
            ),
            PressDecision::Trigger
        );

        // App already open + TriplePress -> overrides to Instant (1 tap).
        assert_eq!(
            tracker.evaluate_with(
                0,
                PressActivationMode::TriplePress,
                &open_app,
                t0 + std::time::Duration::from_millis(500),
                |_, _| true,
            ),
            PressDecision::Trigger
        );

        // Expired window resets TriplePress count to 1/3.
        assert_eq!(
            tracker.evaluate_with(0, PressActivationMode::TriplePress, &open_app, t0, |_, _| false),
            PressDecision::Pending { count: 1, required: 3 }
        );
        assert_eq!(
            tracker.evaluate_with(
                0,
                PressActivationMode::TriplePress,
                &open_app,
                t0 + MULTI_PRESS_WINDOW + std::time::Duration::from_millis(50),
                |_, _| false,
            ),
            PressDecision::Pending { count: 1, required: 3 }
        );
        assert_eq!(
            tracker.evaluate_with(
                0,
                PressActivationMode::TriplePress,
                &open_app,
                t0 + MULTI_PRESS_WINDOW + std::time::Duration::from_millis(200),
                |_, _| false,
            ),
            PressDecision::Pending { count: 2, required: 3 }
        );
        assert_eq!(
            tracker.evaluate_with(
                0,
                PressActivationMode::TriplePress,
                &open_app,
                t0 + MULTI_PRESS_WINDOW + std::time::Duration::from_millis(350),
                |_, _| false,
            ),
            PressDecision::Trigger
        );
    }
}
