use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use crate::device::DeviceCommand;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    Show,
    SyncAll,
    Quit,
}

pub struct TrayHandle {
    rx: Receiver<TrayEvent>,
    #[cfg(target_os = "windows")]
    hwnd: isize,
}

#[cfg(target_os = "windows")]
pub fn current_thread_main_hwnd() -> isize {
    win::current_thread_main_hwnd()
}

#[cfg(not(target_os = "windows"))]
pub fn current_thread_main_hwnd() -> isize {
    0
}

#[cfg(target_os = "windows")]
pub fn prepare_hidden_startup(main_hwnd: isize) {
    win::prepare_hidden_startup(main_hwnd);
}

#[cfg(not(target_os = "windows"))]
pub fn prepare_hidden_startup(_main_hwnd: isize) {}

#[cfg(target_os = "windows")]
pub fn finish_hidden_startup(main_hwnd: isize) {
    win::finish_hidden_startup(main_hwnd);
}

#[cfg(not(target_os = "windows"))]
pub fn finish_hidden_startup(_main_hwnd: isize) {}

impl TrayHandle {
    pub fn spawn(
        ctx: eframe::egui::Context,
        main_hwnd: isize,
        device_tx: Sender<DeviceCommand>,
        window_hidden: Arc<AtomicBool>,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        #[cfg(target_os = "windows")]
        let (hwnd_tx, hwnd_rx) = mpsc::channel();
        #[cfg(target_os = "windows")]
        {
            thread::Builder::new()
                .name("ryunix-tray".into())
                .spawn(move || run_tray_loop(tx, hwnd_tx, ctx, main_hwnd, device_tx, window_hidden))
                .ok();
            let hwnd = hwnd_rx.recv().unwrap_or(0);
            Self { rx, hwnd }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = (tx, ctx, main_hwnd, device_tx, window_hidden);
            Self { rx }
        }
    }

    pub fn try_recv(&self) -> Option<TrayEvent> {
        self.rx.try_recv().ok()
    }
}

impl Drop for TrayHandle {
    fn drop(&mut self) {
        #[cfg(target_os = "windows")]
        if self.hwnd != 0 {
            use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
            unsafe {
                PostMessageW(self.hwnd as _, WM_CLOSE, 0, 0);
            }
        }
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
const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(target_os = "windows")]
const RUN_VALUE_NAME: &str = "RyunixDeck";

#[cfg(target_os = "windows")]
pub fn set_autostart(enabled: bool, minimized: bool) -> Result<(), String> {
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW,
        RegOpenKeyExW, RegSetValueExW,
    };

    let subkey = to_wide_null(RUN_KEY_PATH);
    let value_name = to_wide_null(RUN_VALUE_NAME);
    let mut hkey: HKEY = std::ptr::null_mut();
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_SET_VALUE, &mut hkey) };
    if status != 0 {
        return Err(format!("Open Run registry key failed (error {status})"));
    }

    let result = if enabled {
        let exe = std::env::current_exe().map_err(|e| format!("current_exe failed: {e}"))?;
        let cmd = if minimized {
            format!("\"{}\" --minimized", exe.to_string_lossy())
        } else {
            format!("\"{}\"", exe.to_string_lossy())
        };
        let wide = to_wide_null(&cmd);
        let bytes = (wide.len() * std::mem::size_of::<u16>()) as u32;
        let rc = unsafe {
            RegSetValueExW(
                hkey,
                value_name.as_ptr(),
                0,
                REG_SZ,
                wide.as_ptr() as *const u8,
                bytes,
            )
        };
        if rc == 0 {
            Ok(())
        } else {
            Err(format!("Write Run registry value failed (error {rc})"))
        }
    } else {
        let rc = unsafe { RegDeleteValueW(hkey, value_name.as_ptr()) };
        // ERROR_FILE_NOT_FOUND (2) means already removed.
        if rc == 0 || rc == 2 {
            Ok(())
        } else {
            Err(format!("Delete Run registry value failed (error {rc})"))
        }
    };

    unsafe {
        RegCloseKey(hkey);
    }
    result
}

#[cfg(target_os = "windows")]
pub fn is_autostart_enabled() -> bool {
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
    };

    let subkey = to_wide_null(RUN_KEY_PATH);
    let value_name = to_wide_null(RUN_VALUE_NAME);
    let mut hkey: HKEY = std::ptr::null_mut();
    let status =
        unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_QUERY_VALUE, &mut hkey) };
    if status != 0 {
        return false;
    }
    let rc = unsafe {
        RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    unsafe {
        RegCloseKey(hkey);
    }
    rc == 0
}

#[cfg(not(target_os = "windows"))]
pub fn is_autostart_enabled() -> bool {
    false
}

#[cfg(not(target_os = "windows"))]
pub fn set_autostart(_enabled: bool, _minimized: bool) -> Result<(), String> {
    Err("Autostart is only supported on Windows".into())
}

#[cfg(target_os = "windows")]
mod win {
    use super::*;
    use std::cell::RefCell;
    use std::sync::atomic::AtomicI32;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Shell::{
        NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, BringWindowToTop, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
        DestroyMenu, DestroyWindow, DispatchMessageW, EnumThreadWindows, GWL_EXSTYLE, GetCursorPos,
        GetMessageW, GetSystemMetrics, GetWindowLongW, GetWindowTextW, IDI_APPLICATION, IMAGE_ICON,
        IsIconic, IsWindowVisible, LR_DEFAULTCOLOR, LWA_ALPHA, LoadIconW, LoadImageW, MF_SEPARATOR,
        MF_STRING, MSG, PostQuitMessage, RegisterClassW, SM_CXSMICON, SM_CYSMICON, SW_HIDE,
        SW_RESTORE, SW_SHOW, SW_SHOWNA, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SWP_NOZORDER, SetForegroundWindow, SetLayeredWindowAttributes, SetWindowLongW,
        SetWindowPos, ShowWindow, SwitchToThisWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
        TPM_RETURNCMD, TrackPopupMenu,
        TranslateMessage, WM_APP, WM_CLOSE, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP,
        WM_RBUTTONUP, WNDCLASSW, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    };

    static HIDDEN_STARTUP_ACTIVE: AtomicBool = AtomicBool::new(false);
    static ORIG_EX_STYLE: AtomicI32 = AtomicI32::new(0);

    // eframe 0.31 unconditionally calls window.set_visible(true) after rendering the first frame,
    // ignoring ViewportBuilder::with_visible(false). Keep the HWND transparent, off the taskbar,
    // and non-activating during that single frame until finish_hidden_startup hides it again.
    pub fn prepare_hidden_startup(main_hwnd: isize) {
        if main_hwnd == 0 {
            return;
        }
        let hwnd = main_hwnd as HWND;
        unsafe {
            let orig = GetWindowLongW(hwnd, GWL_EXSTYLE);
            ORIG_EX_STYLE.store(orig, Ordering::Release);
            let stealth = (orig & !(WS_EX_APPWINDOW as i32))
                | (WS_EX_LAYERED as i32)
                | (WS_EX_TOOLWINDOW as i32)
                | (WS_EX_NOACTIVATE as i32);
            SetWindowLongW(hwnd, GWL_EXSTYLE, stealth);
            SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            HIDDEN_STARTUP_ACTIVE.store(true, Ordering::Release);
        }
    }

    fn clear_hidden_startup_styles(hwnd: HWND) {
        if !HIDDEN_STARTUP_ACTIVE.swap(false, Ordering::AcqRel) {
            return;
        }
        let orig = ORIG_EX_STYLE.load(Ordering::Acquire);
        unsafe {
            SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
            SetWindowLongW(hwnd, GWL_EXSTYLE, orig);
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    pub fn finish_hidden_startup(main_hwnd: isize) {
        if main_hwnd == 0 {
            return;
        }
        let hwnd = main_hwnd as HWND;
        unsafe {
            ShowWindow(hwnd, SW_HIDE);
        }
        clear_hidden_startup_styles(hwnd);
    }

    const WM_TRAY: u32 = WM_APP + 42;
    const WM_POWERBROADCAST: u32 = 0x0218;
    const PBT_APMSUSPEND: usize = 0x0004;
    const PBT_APMRESUMESUSPEND: usize = 0x0007;
    const PBT_APMRESUMEAUTOMATIC: usize = 0x0012;
    const WM_WTSSESSION_CHANGE: u32 = 0x02B1;
    const WTS_SESSION_LOCK: usize = 0x0007;
    const WTS_SESSION_UNLOCK: usize = 0x0008;
    const NOTIFY_FOR_THIS_SESSION: u32 = 0;
    const CMD_SHOW: usize = 1001;
    const CMD_SYNC: usize = 1002;
    const CMD_QUIT: usize = 1003;

    #[link(name = "wtsapi32")]
    extern "system" {
        fn WTSRegisterSessionNotification(hwnd: HWND, dwflags: u32) -> i32;
        fn WTSUnRegisterSessionNotification(hwnd: HWND) -> i32;
    }

    fn emit_device_cmd(cmd: DeviceCommand) {
        TRAY_STATE.with(|cell| {
            if let Some(state) = cell.borrow().as_ref() {
                let _ = state.device_tx.send(cmd);
            }
        });
    }

    pub fn current_thread_main_hwnd() -> isize {
        unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> i32 {
            let mut buf = [0u16; 128];
            let len = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
            if len > 0 {
                let title = String::from_utf16_lossy(&buf[..len as usize]);
                if title.starts_with("Ryunix Deck") {
                    unsafe {
                        *(lparam as *mut isize) = hwnd as isize;
                    }
                    return 0;
                }
            }
            1
        }
        let mut found: isize = 0;
        unsafe {
            EnumThreadWindows(
                GetCurrentThreadId(),
                Some(enum_cb),
                &mut found as *mut isize as LPARAM,
            );
        }
        found
    }

    struct TrayState {
        tx: Sender<TrayEvent>,
        ctx: eframe::egui::Context,
        main_hwnd: isize,
        device_tx: Sender<DeviceCommand>,
        window_hidden: Arc<AtomicBool>,
    }

    thread_local! {
        static TRAY_STATE: RefCell<Option<TrayState>> = const { RefCell::new(None) };
    }

    fn restore_main_window(main_hwnd: isize) {
        if main_hwnd == 0 {
            return;
        }
        let hwnd = main_hwnd as HWND;
        clear_hidden_startup_styles(hwnd);
        unsafe {
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            } else {
                ShowWindow(hwnd, SW_SHOW);
            }
            BringWindowToTop(hwnd);
            if SetForegroundWindow(hwnd) == 0 {
                SwitchToThisWindow(hwnd, 1);
            }
        }
    }

    fn emit(evt: TrayEvent) {
        TRAY_STATE.with(|cell| {
            if let Some(state) = cell.borrow().as_ref() {
                match evt {
                    TrayEvent::Show => restore_main_window(state.main_hwnd),
                    TrayEvent::Quit => {
                        // Windows suppresses WM_PAINT while WS_VISIBLE is cleared, so reveal
                        // without activating if hidden so eframe's update loop exits cleanly.
                        if state.main_hwnd != 0
                            && unsafe { IsWindowVisible(state.main_hwnd as HWND) } == 0
                        {
                            unsafe {
                                ShowWindow(state.main_hwnd as HWND, SW_SHOWNA);
                            }
                        }
                    }
                    TrayEvent::SyncAll => {
                        if state.window_hidden.load(Ordering::Relaxed) {
                            let _ = state.device_tx.send(DeviceCommand::SyncFromShared);
                            return;
                        }
                    }
                }
                let _ = state.tx.send(evt);
                state.ctx.request_repaint();
            }
        });
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_TRAY => {
                let mouse_msg = lparam as u32;
                if mouse_msg == WM_LBUTTONUP || mouse_msg == WM_LBUTTONDBLCLK {
                    emit(TrayEvent::Show);
                } else if mouse_msg == WM_RBUTTONUP {
                    let hmenu = unsafe { CreatePopupMenu() };
                    if !hmenu.is_null() {
                        let open_lbl = to_wide_null("Open Ryunix Deck");
                        let sync_lbl = to_wide_null("Sync Display");
                        let quit_lbl = to_wide_null("Quit");
                        unsafe {
                            AppendMenuW(hmenu, MF_STRING, CMD_SHOW, open_lbl.as_ptr());
                            AppendMenuW(hmenu, MF_STRING, CMD_SYNC, sync_lbl.as_ptr());
                            AppendMenuW(hmenu, MF_SEPARATOR, 0, std::ptr::null());
                            AppendMenuW(hmenu, MF_STRING, CMD_QUIT, quit_lbl.as_ptr());
                            let mut pt = POINT { x: 0, y: 0 };
                            GetCursorPos(&mut pt);
                            SetForegroundWindow(hwnd);
                            let cmd = TrackPopupMenu(
                                hmenu,
                                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
                                pt.x,
                                pt.y,
                                0,
                                hwnd,
                                std::ptr::null(),
                            );
                            DestroyMenu(hmenu);
                            match cmd as usize {
                                CMD_SHOW => emit(TrayEvent::Show),
                                CMD_SYNC => emit(TrayEvent::SyncAll),
                                CMD_QUIT => emit(TrayEvent::Quit),
                                _ => {}
                            }
                        }
                    }
                }
                0
            }
            WM_POWERBROADCAST => {
                match wparam {
                    PBT_APMSUSPEND => emit_device_cmd(DeviceCommand::SystemSuspended(true)),
                    PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND => {
                        emit_device_cmd(DeviceCommand::SystemSuspended(false))
                    }
                    _ => {}
                }
                1
            }
            WM_WTSSESSION_CHANGE => {
                match wparam {
                    WTS_SESSION_LOCK => emit_device_cmd(DeviceCommand::SessionLocked(true)),
                    WTS_SESSION_UNLOCK => emit_device_cmd(DeviceCommand::SessionLocked(false)),
                    _ => {}
                }
                0
            }
            WM_CLOSE => {
                unsafe {
                    DestroyWindow(hwnd);
                }
                0
            }
            WM_DESTROY => {
                unsafe {
                    WTSUnRegisterSessionNotification(hwnd);
                    PostQuitMessage(0);
                }
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    pub fn run(
        tx: Sender<TrayEvent>,
        hwnd_tx: Sender<isize>,
        ctx: eframe::egui::Context,
        main_hwnd: isize,
        device_tx: Sender<DeviceCommand>,
        window_hidden: Arc<AtomicBool>,
    ) {
        TRAY_STATE.with(|cell| {
            *cell.borrow_mut() = Some(TrayState {
                tx,
                ctx,
                main_hwnd,
                device_tx,
                window_hidden,
            });
        });

        let class_name = to_wide_null("RyunixDeckTrayWnd");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            lpszClassName: class_name.as_ptr(),
            ..unsafe { std::mem::zeroed() }
        };
        unsafe {
            RegisterClassW(&wc);
        }

        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            )
        };
        let _ = hwnd_tx.send(hwnd as isize);
        if hwnd.is_null() {
            return;
        }

        unsafe {
            WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
        }

        let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY;
        let app_icon = unsafe {
            let hinst = GetModuleHandleW(std::ptr::null());
            let cx = GetSystemMetrics(SM_CXSMICON).max(16);
            let cy = GetSystemMetrics(SM_CYSMICON).max(16);
            let loaded = LoadImageW(hinst, 1 as *const u16, IMAGE_ICON, cx, cy, LR_DEFAULTCOLOR);
            if !loaded.is_null() {
                loaded
            } else {
                LoadIconW(std::ptr::null_mut(), IDI_APPLICATION)
            }
        };
        nid.hIcon = app_icon;
        let tip = to_wide_null("Ryunix Deck — XD100 Controller");
        let copy_len = tip.len().min(nid.szTip.len());
        nid.szTip[..copy_len].copy_from_slice(&tip[..copy_len]);
        unsafe {
            Shell_NotifyIconW(NIM_ADD, &nid);
        }

        let mut msg: MSG = unsafe { std::mem::zeroed() };
        while unsafe { GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) } > 0 {
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &nid);
        }
    }
}

#[cfg(target_os = "windows")]
fn run_tray_loop(
    tx: Sender<TrayEvent>,
    hwnd_tx: Sender<isize>,
    ctx: eframe::egui::Context,
    main_hwnd: isize,
    device_tx: Sender<DeviceCommand>,
    window_hidden: Arc<AtomicBool>,
) {
    win::run(tx, hwnd_tx, ctx, main_hwnd, device_tx, window_hidden);
}
