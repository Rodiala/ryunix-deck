use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use image::{Rgba, RgbaImage};

/// Folder where extracted app icon PNGs are cached persistently.
pub fn cache_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("ryunix-deck").join("app_icons")
}

/// Resolves a bare command name like `calc.exe` or `wt.exe` to a full filesystem path when possible.
pub fn resolve_app_path(input: &str) -> Option<PathBuf> {
    let trimmed = input.trim().trim_matches('"');
    if trimmed.is_empty() {
        return None;
    }
    let p = Path::new(trimmed);
    if p.exists() {
        return Some(p.to_path_buf());
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(trimmed);
            if candidate.exists() {
                return Some(candidate);
            }
            if p.extension().is_none() {
                let exe = dir.join(format!("{trimmed}.exe"));
                if exe.exists() {
                    return Some(exe);
                }
            }
        }
    }
    if let Some(win_dir) = std::env::var_os("WINDIR") {
        let sys32 = PathBuf::from(&win_dir).join("System32").join(trimmed);
        if sys32.exists() {
            return Some(sys32);
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let wapps = PathBuf::from(local)
            .join("Microsoft")
            .join("WindowsApps")
            .join(trimmed);
        if wapps.exists() {
            return Some(wapps);
        }
    }
    None
}

/// Extracts the highest-quality icon from an `.exe`, `.lnk`, `.ico`, `.dll`, or image file
/// and saves it as a transparent PNG in `%APPDATA%\ryunix-deck\app_icons\`.
pub fn extract_app_icon_png(app_path: &str) -> Result<PathBuf, String> {
    let resolved = resolve_app_path(app_path)
        .ok_or_else(|| format!("File not found for icon extraction: {app_path}"))?;

    let mut hasher = DefaultHasher::new();
    resolved
        .to_string_lossy()
        .to_ascii_lowercase()
        .hash(&mut hasher);
    let hash = hasher.finish();
    let stem: String = resolved
        .file_stem()
        .map(|s| {
            s.to_string_lossy()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                .collect()
        })
        .unwrap_or_else(|| "app".into());
    let dir = cache_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("create icon cache dir: {e}"))?;
    let out_path = dir.join(format!("{stem}_{hash:016x}.png"));

    let img = extract_icon_rgba(&resolved)?;
    img.save(&out_path)
        .map_err(|e| format!("save extracted icon PNG: {e}"))?;
    Ok(out_path)
}

/// Returns a clean display name derived from an app path (e.g. `C:\...\chrome.exe` -> `CHROME`).
pub fn short_app_label(app_path: &str) -> String {
    Path::new(app_path.trim().trim_matches('"'))
        .file_stem()
        .map(|s| s.to_string_lossy().to_uppercase())
        .unwrap_or_default()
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

/// Resolves `.lnk` shortcut target and optional explicit icon location via PowerShell.
#[cfg(target_os = "windows")]
fn resolve_lnk_icon_source(lnk_path: &Path) -> Option<(PathBuf, i32)> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let p_str = lnk_path.to_string_lossy().replace('\'', "''");
    let script = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{p_str}'); Write-Output ($s.IconLocation + '|' + $s.TargetPath)"
    );
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().last()?.trim();
    let (icon_loc, target) = line.split_once('|')?;
    let icon_loc = icon_loc.trim();
    if !icon_loc.is_empty() && icon_loc != ",0" {
        let (raw_path, idx) = match icon_loc.rsplit_once(',') {
            Some((p, n)) => (p.trim(), n.trim().parse::<i32>().unwrap_or(0)),
            None => (icon_loc, 0),
        };
        let pb = PathBuf::from(expand_env_vars(raw_path));
        if pb.exists() {
            return Some((pb, idx));
        }
    }
    let target = target.trim();
    if !target.is_empty() {
        let pb = PathBuf::from(target);
        if pb.exists() {
            return Some((pb, 0));
        }
    }
    None
}

fn expand_env_vars(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            let mut var = String::new();
            let mut closed = false;
            for n in chars.by_ref() {
                if n == '%' {
                    closed = true;
                    break;
                }
                var.push(n);
            }
            if closed && !var.is_empty() {
                if let Ok(val) = std::env::var(&var) {
                    out.push_str(&val);
                } else {
                    out.push('%');
                    out.push_str(&var);
                    out.push('%');
                }
            } else {
                out.push('%');
                out.push_str(&var);
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(target_os = "windows")]
fn extract_icon_rgba(path: &Path) -> Result<RgbaImage, String> {
    use windows_sys::Win32::UI::Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON, PrivateExtractIconsW};

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp") {
        let img = image::open(path).map_err(|e| format!("open image: {e}"))?;
        return Ok(img.to_rgba8());
    }

    let (source_path, icon_index) = if ext == "lnk" {
        resolve_lnk_icon_source(path).unwrap_or_else(|| (path.to_path_buf(), 0))
    } else {
        (path.to_path_buf(), 0)
    };

    // Extract highest available resolution (256 -> 128 -> 96 -> 64 -> 48).
    let wide = to_wide_null(&source_path.to_string_lossy());
    for target_size in [256u32, 128, 96, 64, 48] {
        let mut hicon: HICON = std::ptr::null_mut();
        let mut icon_id: u32 = 0;
        let extracted = unsafe {
            PrivateExtractIconsW(
                wide.as_ptr(),
                icon_index,
                target_size as i32,
                target_size as i32,
                &mut hicon,
                &mut icon_id,
                1,
                0,
            )
        };
        if extracted > 0 && !hicon.is_null() {
            let res = hicon_to_rgba(hicon);
            unsafe {
                DestroyIcon(hicon);
            }
            if let Ok(img) = res {
                return Ok(trim_transparent_padding(img));
            }
        }
    }

    // Fallback: SHGetFileInfoW handles .lnk, UWP stubs, and shell file associations.
    let orig_wide = to_wide_null(&path.to_string_lossy());
    let mut sfi: SHFILEINFOW = unsafe { std::mem::zeroed() };
    let ok = unsafe {
        SHGetFileInfoW(
            orig_wide.as_ptr(),
            0,
            &mut sfi,
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    };
    if ok != 0 && !sfi.hIcon.is_null() {
        let res = hicon_to_rgba(sfi.hIcon);
        unsafe {
            DestroyIcon(sfi.hIcon);
        }
        return res.map(trim_transparent_padding);
    }

    Err(format!(
        "Could not extract an icon from {}",
        path.to_string_lossy()
    ))
}

#[cfg(target_os = "windows")]
fn hicon_to_rgba(
    hicon: windows_sys::Win32::UI::WindowsAndMessaging::HICON,
) -> Result<RgbaImage, String> {
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS,
        DeleteDC, DeleteObject, GetDIBits, GetObjectW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetIconInfo, ICONINFO};

    unsafe {
        let mut info: ICONINFO = std::mem::zeroed();
        if GetIconInfo(hicon, &mut info) == 0 {
            return Err("GetIconInfo failed".into());
        }

        let hbm = if !info.hbmColor.is_null() {
            info.hbmColor
        } else {
            info.hbmMask
        };

        let mut bm: BITMAP = std::mem::zeroed();
        let got = GetObjectW(
            hbm as _,
            std::mem::size_of::<BITMAP>() as i32,
            &mut bm as *mut _ as *mut _,
        );
        if got == 0 || bm.bmWidth <= 0 || bm.bmHeight <= 0 {
            if !info.hbmColor.is_null() {
                DeleteObject(info.hbmColor as _);
            }
            if !info.hbmMask.is_null() {
                DeleteObject(info.hbmMask as _);
            }
            return Err("GetObjectW failed on icon bitmap".into());
        }

        let w = bm.bmWidth as u32;
        let h = bm.bmHeight as u32;
        let is_monochrome = info.hbmColor.is_null();

        let hdc = CreateCompatibleDC(std::ptr::null_mut());
        if hdc.is_null() {
            if !info.hbmColor.is_null() {
                DeleteObject(info.hbmColor as _);
            }
            if !info.hbmMask.is_null() {
                DeleteObject(info.hbmMask as _);
            }
            return Err("CreateCompatibleDC failed".into());
        }

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32), // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [std::mem::zeroed()],
        };

        let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
        let lines = GetDIBits(
            hdc,
            hbm,
            0,
            h,
            bgra.as_mut_ptr() as *mut _,
            &mut bmi,
            DIB_RGB_COLORS,
        );

        let mut mask_bgra = vec![0u8; (w as usize) * (h as usize) * 4];
        let has_alpha = if !is_monochrome {
            bgra.chunks_exact(4).any(|px| px[3] != 0)
        } else {
            false
        };

        if !has_alpha && !info.hbmMask.is_null() {
            GetDIBits(
                hdc,
                info.hbmMask,
                0,
                h,
                mask_bgra.as_mut_ptr() as *mut _,
                &mut bmi,
                DIB_RGB_COLORS,
            );
        }

        DeleteDC(hdc);
        if !info.hbmColor.is_null() {
            DeleteObject(info.hbmColor as _);
        }
        if !info.hbmMask.is_null() {
            DeleteObject(info.hbmMask as _);
        }

        if lines == 0 {
            return Err("GetDIBits failed".into());
        }

        let mut img = RgbaImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                let b = bgra[i];
                let g = bgra[i + 1];
                let r = bgra[i + 2];
                let a = if has_alpha {
                    bgra[i + 3]
                } else if mask_bgra[i] == 0 {
                    255
                } else {
                    0
                };
                img.put_pixel(x, y, Rgba([r, g, b, a]));
            }
        }
        Ok(img)
    }
}

/// Crops excess fully-transparent border pixels while preserving a square aspect ratio.
fn trim_transparent_padding(img: RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut any = false;
    for y in 0..h {
        for x in 0..w {
            if img.get_pixel(x, y).0[3] > 8 {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
                any = true;
            }
        }
    }
    if !any {
        return img;
    }
    let bw = max_x - min_x + 1;
    let bh = max_y - min_y + 1;
    let side = bw.max(bh);
    let mut out = RgbaImage::from_pixel(side, side, Rgba([0, 0, 0, 0]));
    let ox = (side - bw) / 2;
    let oy = (side - bh) / 2;
    for y in 0..bh {
        for x in 0..bw {
            out.put_pixel(x + ox, y + oy, *img.get_pixel(min_x + x, min_y + y));
        }
    }
    out
}

#[cfg(not(target_os = "windows"))]
fn extract_icon_rgba(_path: &Path) -> Result<RgbaImage, String> {
    Err("App icon extraction is only supported on Windows".into())
}

#[derive(Debug, Clone)]
pub struct InstalledApp {
    pub name: String,
    pub path: String,
    pub source: &'static str,
}

fn is_noise_shortcut(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return true;
    }
    const PREFIXES: &[&str] = &[
        "uninstall",
        "remove ",
        "readme",
        "read me",
        "release notes",
        "license",
        "user guide",
        "manual",
        "documentation",
        "website",
        "visit ",
        "homepage",
    ];
    PREFIXES.iter().any(|p| lower.starts_with(p))
}

#[cfg(target_os = "windows")]
fn collect_shortcuts(dir: &Path, depth: u8, source: &'static str, out: &mut Vec<InstalledApp>) {
    if depth == 0 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_shortcuts(&p, depth - 1, source, out);
            continue;
        }
        let is_shortcut = p
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk") || e.eq_ignore_ascii_case("url"));
        if !is_shortcut {
            continue;
        }
        let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let name = stem.trim();
        if is_noise_shortcut(name) {
            continue;
        }
        out.push(InstalledApp {
            name: name.to_string(),
            path: p.to_string_lossy().to_string(),
            source,
        });
    }
}

/// Lists launchable installed PC apps in memory (Start Menu shortcuts + built-in Windows apps).
/// Writes nothing to disk.
pub fn list_installed_apps() -> Vec<InstalledApp> {
    let mut raw = Vec::new();
    #[cfg(target_os = "windows")]
    {
        if let Some(pd) = std::env::var_os("ProgramData") {
            let dir = PathBuf::from(pd)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs");
            collect_shortcuts(&dir, 4, "All Users", &mut raw);
        }
        if let Some(ad) = std::env::var_os("APPDATA") {
            let dir = PathBuf::from(ad)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs");
            collect_shortcuts(&dir, 4, "User", &mut raw);
        }
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            let desktop = PathBuf::from(profile).join("Desktop");
            collect_shortcuts(&desktop, 2, "Desktop", &mut raw);
        }
        if let Some(public) = std::env::var_os("PUBLIC") {
            let desktop = PathBuf::from(public).join("Desktop");
            collect_shortcuts(&desktop, 2, "Public", &mut raw);
        }
        const BUILTINS: &[(&str, &str)] = &[
            ("Calculator", "calc.exe"),
            ("Command Prompt", "cmd.exe"),
            ("Control Panel", "control.exe"),
            ("Device Manager", "devmgmt.msc"),
            ("Display Settings", "ms-settings:display"),
            ("File Explorer", "explorer.exe"),
            ("Notepad", "notepad.exe"),
            ("Paint", "mspaint.exe"),
            ("PowerShell", "powershell.exe"),
            ("Snipping Tool", "ms-screenclip:"),
            ("Sound Settings", "ms-settings:sound"),
            ("Task Manager", "taskmgr.exe"),
            ("Windows Settings", "ms-settings:"),
            ("Windows Terminal", "wt.exe"),
        ];
        for &(name, path) in BUILTINS {
            raw.push(InstalledApp {
                name: name.to_string(),
                path: path.to_string(),
                source: "System",
            });
        }
    }

    let mut seen = std::collections::HashSet::new();
    raw.retain(|app| seen.insert(app.name.to_ascii_lowercase()));
    raw.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
    raw
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_and_extracts_windows_app_icon() {
        let resolved =
            resolve_app_path("explorer.exe").expect("explorer.exe should exist on Windows");
        let img = extract_icon_rgba(&resolved).expect("should extract icon from explorer.exe");
        assert!(img.width() >= 16 && img.height() >= 16);
        let visible = img.pixels().filter(|p| p.0[3] > 20).count();
        assert!(visible > 30, "extracted icon should have visible pixels");
    }

    #[test]
    fn lists_installed_apps_sorted_and_deduped() {
        let apps = list_installed_apps();
        assert!(!apps.is_empty(), "expected installed apps on Windows");
        let mut seen = std::collections::HashSet::new();
        for a in &apps {
            assert!(!a.name.is_empty() && !a.path.is_empty());
            assert!(!is_noise_shortcut(&a.name), "noise shortcut leaked: {}", a.name);
            assert!(seen.insert(a.name.to_ascii_lowercase()), "duplicate app: {}", a.name);
        }
        let sorted = apps
            .windows(2)
            .all(|w| w[0].name.to_ascii_lowercase() <= w[1].name.to_ascii_lowercase());
        assert!(sorted, "installed apps should be sorted alphabetically");
    }
}
