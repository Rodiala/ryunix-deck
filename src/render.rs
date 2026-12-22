use ab_glyph::{Font, FontArc, PxScale, ScaleFont};
use image::{DynamicImage, Rgba, RgbaImage, imageops::FilterType};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::SystemTime;

use crate::config::{Action, IconFit, KeyConfig, KeyStyle, KeyTheme};
use crate::icons;
use crate::sysmon::SystemSnapshot;

static CUSTOM_ICON_CACHE: LazyLock<
    Mutex<HashMap<String, (Option<SystemTime>, u64, Arc<DynamicImage>)>>,
> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn load_custom_icon_cached(path: &str) -> Option<Arc<DynamicImage>> {
    let meta = std::fs::metadata(path).ok()?;
    let mtime = meta.modified().ok();
    let len = meta.len();
    if let Ok(cache) = CUSTOM_ICON_CACHE.lock() {
        if let Some((cached_mtime, cached_len, img)) = cache.get(path) {
            if *cached_mtime == mtime && *cached_len == len {
                return Some(Arc::clone(img));
            }
        }
    }
    let img = Arc::new(image::open(path).ok()?);
    if let Ok(mut cache) = CUSTOM_ICON_CACHE.lock() {
        if cache.len() >= 128 && !cache.contains_key(path) {
            cache.clear();
        }
        cache.insert(path.to_string(), (mtime, len, Arc::clone(&img)));
    }
    Some(img)
}

static SYSTEM_FONT: LazyLock<Option<FontArc>> = LazyLock::new(|| {
    let candidates = [
        r"C:\Windows\Fonts\segoeuib.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arialbd.ttf",
        r"C:\Windows\Fonts\arial.ttf",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            if let Ok(font) = FontArc::try_from_vec(bytes) {
                return Some(font);
            }
        }
    }
    None
});

fn load_system_font() -> Option<FontArc> {
    SYSTEM_FONT.clone()
}

/// Renders an RGBA tile without live telemetry (uses static/default metric preview).
#[allow(dead_code)]
pub fn render_key_tile(cfg: &KeyConfig, size: u32) -> DynamicImage {
    render_key_tile_live(cfg, size, None)
}

/// Renders an RGBA tile with optional live system monitor telemetry.
/// Used identically for hardware JPEG encoding and UI key previews.
pub fn render_key_tile_live(
    cfg: &KeyConfig,
    size: u32,
    snapshot: Option<&SystemSnapshot>,
) -> DynamicImage {
    let show_bg = icons::show_icon_bg();
    let base_bg = if show_bg {
        Rgba([cfg.bg_color[0], cfg.bg_color[1], cfg.bg_color[2], 255])
    } else {
        Rgba([0, 0, 0, 255])
    };
    let mut canvas = RgbaImage::from_pixel(size, size, base_bg);

    // Paint procedural theme backgrounds when icon backgrounds are enabled.
    if show_bg {
        match cfg.theme {
            KeyTheme::Memphis => draw_memphis_bg(&mut canvas, cfg.fg_color, cfg.show_border),
            KeyTheme::Vaporwave => draw_vaporwave_bg(&mut canvas, cfg.show_border),
            KeyTheme::WindowsStyle => draw_windows_style_bg(&mut canvas, cfg.show_border),
            KeyTheme::WindowsUltra => draw_windows_ultra_bg(&mut canvas, cfg.fg_color, cfg.show_border),
            KeyTheme::MinimalDark | KeyTheme::VibrantBrand | KeyTheme::SoftTint | KeyTheme::NeonFrame => {}
        }
    } else if cfg.show_border {
        let outline_col = match cfg.theme {
            KeyTheme::Memphis => [45u8, 212, 191],
            KeyTheme::Vaporwave => [255u8, 72, 186],
            KeyTheme::WindowsStyle => [92u8, 118, 152],
            KeyTheme::WindowsUltra => {
                if cfg.fg_color[0] > 40 || cfg.fg_color[1] > 40 || cfg.fg_color[2] > 40 {
                    cfg.fg_color
                } else {
                    [66u8, 165, 245]
                }
            }
            _ => [
                cfg.bg_color[0].saturating_add(56),
                cfg.bg_color[1].saturating_add(56),
                cfg.bg_color[2].saturating_add(56),
            ],
        };
        draw_rounded_frame_stroke(&mut canvas, 2.0, (size as f32) * 0.14, 1.3, outline_col, 0.85);
    }

    match cfg.style {
        KeyStyle::LiquidGauge => {
            let (pct, value_txt, header_txt) = resolve_gauge_values(cfg, snapshot);
            draw_liquid_gauge(&mut canvas, pct, &header_txt, &value_txt, cfg.fg_color);
            return DynamicImage::ImageRgba8(canvas);
        }
        KeyStyle::RingGauge => {
            let (pct, value_txt, header_txt) = resolve_gauge_values(cfg, snapshot);
            draw_ring_gauge(&mut canvas, pct, &header_txt, &value_txt, cfg.fg_color);
            return DynamicImage::ImageRgba8(canvas);
        }
        KeyStyle::Framed => {
            draw_framed_key(&mut canvas, cfg);
            return DynamicImage::ImageRgba8(canvas);
        }
        KeyStyle::Standard => {}
    }

    // If a SystemMonitor action is set on Standard style, show clean compact metric text automatically.
    if let Action::SystemMonitor { metric } = cfg.action {
        let (pct, value_txt, default_hdr) = snapshot
            .map(|s| s.format_metric(metric))
            .unwrap_or_else(|| (55.0, "55%".into(), metric.short_header()));
        let header = if cfg.label.trim().is_empty() {
            default_hdr
        } else {
            cfg.label.trim()
        };
        draw_ring_gauge(&mut canvas, pct, header, &value_txt, cfg.fg_color);
        return DynamicImage::ImageRgba8(canvas);
    }

    let has_label = !cfg.label.trim().is_empty();
    let has_custom_img = cfg
        .icon_path
        .as_deref()
        .is_some_and(|p| !p.trim().is_empty());
    let has_builtin_icon = !has_custom_img && cfg.icon_id.is_some();

    if has_custom_img {
        if let Some(path) = cfg.icon_path.as_deref() {
            if let Some(icon) = load_custom_icon_cached(path) {
                let (rgba, ox, oy) = match cfg.icon_fit {
                    IconFit::Cover => {
                        let fitted = icon.resize_to_fill(size, size, FilterType::Lanczos3);
                        (fitted.to_rgba8(), 0i64, 0i64)
                    }
                    IconFit::Contain => {
                        let max_w = size.saturating_sub(14);
                        let max_h = if has_label {
                            size.saturating_mul(60) / 100
                        } else {
                            size.saturating_sub(14)
                        };
                        let resized =
                            icon.resize(max_w.max(8), max_h.max(8), FilterType::Lanczos3);
                        let rgba = resized.to_rgba8();
                        let ox = (size.saturating_sub(rgba.width())) / 2;
                        let oy = if has_label {
                            (size.saturating_mul(8)) / 100
                        } else {
                            (size.saturating_sub(rgba.height())) / 2
                        };
                        (rgba, ox as i64, oy as i64)
                    }
                };
                image::imageops::overlay(&mut canvas, &rgba, ox, oy);
            }
        }
    } else if let Some(icon) = cfg.icon_id {
        let scale = cfg.icon_scale.clamp(0.35, 0.90);
        let half = (size as f32) * scale * 0.52 * if has_label { 0.84 } else { 1.0 };
        let cy = if has_label {
            (size as f32) * 0.40
        } else {
            (size as f32) * 0.50
        };
        icons::draw_icon_to_rgba(&mut canvas, icon, cfg.fg_color, (size as f32) * 0.5, cy, half);
    }

    if show_bg
        && cfg.show_border
        && !matches!(
            cfg.theme,
            KeyTheme::Memphis
                | KeyTheme::Vaporwave
                | KeyTheme::WindowsStyle
                | KeyTheme::WindowsUltra
        )
    {
        draw_rounded_frame_stroke(
            &mut canvas,
            2.0,
            (size as f32) * 0.14,
            1.2,
            [
                cfg.bg_color[0].saturating_add(36),
                cfg.bg_color[1].saturating_add(36),
                cfg.bg_color[2].saturating_add(36),
            ],
            0.9,
        );
    }

    if has_label {
        if let Some(font) = load_system_font() {
            let lines: Vec<&str> = cfg.label.lines().take(3).collect();
            let has_icon = has_custom_img || has_builtin_icon;
            let base_scale = if has_icon {
                (size as f32) * 0.165
            } else if lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) <= 5 {
                (size as f32) * 0.25
            } else {
                (size as f32) * 0.19
            };
            let scale = PxScale::from(base_scale);
            let scaled = font.as_scaled(scale);
            let line_h = scaled.ascent() - scaled.descent() + scaled.line_gap() * 0.8;
            let total_h = line_h * lines.len() as f32;
            let mut y_baseline = if has_icon {
                (size as f32) - total_h - (size as f32) * 0.05 + scaled.ascent()
            } else {
                ((size as f32) - total_h) * 0.5 + scaled.ascent()
            };

            let fg = if cfg.theme == KeyTheme::MinimalDark || cfg.theme == KeyTheme::NeonFrame {
                cfg.fg_color
            } else {
                [245, 248, 252]
            };
            for line in lines {
                draw_centered_line(&mut canvas, &font, scale, line, y_baseline, fg);
                y_baseline += line_h;
            }
        }
    }

    DynamicImage::ImageRgba8(canvas)
}

/// Resolves `(pct_0_100, value_text, header_text)` for gauge styles.
fn resolve_gauge_values<'a>(
    cfg: &'a KeyConfig,
    snapshot: Option<&SystemSnapshot>,
) -> (f32, String, String) {
    if let Action::SystemMonitor { metric } = cfg.action {
        let (pct, val, default_hdr) = snapshot
            .map(|s| s.format_metric(metric))
            .unwrap_or_else(|| (55.0, "55%".into(), metric.short_header()));
        let hdr = if cfg.label.trim().is_empty() {
            default_hdr.to_string()
        } else {
            cfg.label.trim().to_uppercase()
        };
        return (pct, val, hdr);
    }

    // Static preview/custom gauge mode when not bound to a live system metric.
    let raw_label = cfg.label.trim();
    if let Some((hdr, val)) = raw_label.split_once('/') {
        let parsed = val
            .trim()
            .trim_end_matches('%')
            .parse::<f32>()
            .unwrap_or(55.0)
            .clamp(0.0, 100.0);
        return (parsed, val.trim().to_string(), hdr.trim().to_uppercase());
    }
    let hdr = if raw_label.is_empty() {
        "LEVEL".to_string()
    } else {
        raw_label.to_uppercase()
    };
    let default_pct = match cfg.style {
        KeyStyle::LiquidGauge => 46.7,
        _ => 55.0,
    };
    let val = if cfg.style == KeyStyle::LiquidGauge {
        format!("{default_pct:.1}")
    } else {
        format!("{default_pct:.0}%")
    };
    (default_pct, val, hdr)
}

/// Neon rounded inner frame icon key (matching MOBIGLAS / STARMAP in reference).
fn draw_framed_key(canvas: &mut RgbaImage, cfg: &KeyConfig) {
    let size = canvas.width() as f32;
    let accent = cfg.fg_color;
    // If the user hasn't picked a distinct color, give it a crisp sky-blue neon tint.
    let frame_col = if accent == [242, 244, 248] || accent == [244, 246, 250] || accent == [255, 255, 255] {
        [114, 178, 255]
    } else {
        accent
    };

    // Subtle dark outer bezel + bright inner neon rounded rectangle.
    draw_rounded_frame_stroke(canvas, size * 0.045, size * 0.14, size * 0.055, frame_col, 0.20);
    draw_rounded_frame_stroke(canvas, size * 0.065, size * 0.14, size * 0.032, frame_col, 0.96);

    let has_label = !cfg.label.trim().is_empty();
    let has_custom_img = cfg
        .icon_path
        .as_deref()
        .is_some_and(|p| !p.trim().is_empty());

    if has_custom_img {
        if let Some(path) = cfg.icon_path.as_deref() {
            if let Some(icon) = load_custom_icon_cached(path) {
                let max_s = (size * if has_label { 0.48 } else { 0.58 }) as u32;
                let resized = icon.resize(max_s.max(8), max_s.max(8), FilterType::Lanczos3);
                let rgba = resized.to_rgba8();
                let ox = ((size as u32).saturating_sub(rgba.width())) / 2;
                let oy = if has_label {
                    (size * 0.17) as u32
                } else {
                    ((size as u32).saturating_sub(rgba.height())) / 2
                };
                image::imageops::overlay(canvas, &rgba, ox as i64, oy as i64);
            }
        }
    } else if let Some(icon) = cfg.icon_id {
        let scale = cfg.icon_scale.clamp(0.35, 0.85);
        let half = size * scale * 0.44 * if has_label { 0.88 } else { 1.0 };
        let cy = if has_label { size * 0.42 } else { size * 0.50 };
        icons::draw_icon_to_rgba(canvas, icon, frame_col, size * 0.5, cy, half);
    }

    if has_label {
        if let Some(font) = load_system_font() {
            let txt = cfg.label.trim().to_uppercase();
            let font_px = if txt.len() > 8 {
                size * 0.12
            } else {
                size * 0.135
            };
            let scale = PxScale::from(font_px);
            let scaled = font.as_scaled(scale);
            let baseline = size * 0.84 - scaled.descent() * 0.25;
            draw_centered_line(canvas, &font, scale, &txt, baseline, frame_col);
        }
    }
}

/// Liquid level fill gauge with horizontal meniscus line and huge bold readout (matching HEALTH 46.7).
fn draw_liquid_gauge(
    canvas: &mut RgbaImage,
    pct: f32,
    header: &str,
    value_text: &str,
    accent: [u8; 3],
) {
    let w = canvas.width();
    let h = canvas.height();
    let size = w as f32;
    let frac = (pct / 100.0).clamp(0.0, 1.0);
    let pad = size * 0.05;
    let inner_r = size * 0.13;
    let fill_top = (h as f32 - pad) - (h as f32 - pad * 2.0) * frac;
    let col = if accent == [242, 244, 248] || accent == [255, 255, 255] {
        [224, 179, 92]
    } else {
        accent
    };

    // Draw liquid fill clipped cleanly to rounded inner square when pct > 0.
    if frac > 0.0 {
        for y in 0..h {
            let fy = y as f32 + 0.5;
            if fy < fill_top - 1.5 {
                continue;
            }
            for x in 0..w {
                let fx = x as f32 + 0.5;
                let d = sd_rounded_rect(
                    fx - size * 0.5,
                    fy - size * 0.5,
                    size * 0.5 - pad,
                    size * 0.5 - pad,
                    inner_r,
                );
                if d >= 0.8 {
                    continue;
                }
                let edge_cov = (0.8 - d).clamp(0.0, 1.0);
                let px = canvas.get_pixel_mut(x, y);
                let dist_from_line = (fy - fill_top).abs();
                if dist_from_line < (size * 0.020).max(1.2) {
                    // Bright horizontal meniscus level line across the tile.
                    blend_pixel(px, col, edge_cov * 0.96);
                } else if fy > fill_top {
                    // Translucent liquid body slightly brightening near the bottom.
                    let depth = ((fy - fill_top) / size).clamp(0.0, 1.0);
                    let alpha = (0.28 + depth * 0.10) * edge_cov;
                    blend_pixel(px, col, alpha);
                }
            }
        }
    }

    // Subtle dark bezel rim around outer tile.
    draw_rounded_frame_stroke(canvas, pad * 0.5, size * 0.15, 1.2, [58, 62, 70], 0.85);

    if let Some(font) = load_system_font() {
        // Upper header label in crisp white.
        let hdr_scale = PxScale::from(size * 0.145);
        let hdr_baseline = size * 0.27;
        draw_centered_line(canvas, &font, hdr_scale, header, hdr_baseline, [238, 241, 246]);

        // Huge bold colored metric value crossing the meniscus line.
        let val_px = match value_text.len() {
            0..=3 => size * 0.36,
            4 => size * 0.31,
            5 => size * 0.26,
            _ => size * 0.21,
        };
        let val_scale = PxScale::from(val_px);
        let scaled = font.as_scaled(val_scale);
        let val_baseline = size * 0.58 + (scaled.ascent() + scaled.descent()) * 0.48;
        draw_centered_line(canvas, &font, val_scale, value_text, val_baseline, col);
    }
}

/// 20-segment radial arc ring gauge with centered header and bold percentage (matching OXYGEN 55%).
fn draw_ring_gauge(
    canvas: &mut RgbaImage,
    pct: f32,
    header: &str,
    value_text: &str,
    accent: [u8; 3],
) {
    let w = canvas.width();
    let h = canvas.height();
    let size = w as f32;
    let cx = size * 0.5;
    let cy = size * 0.5;
    let outer_r = size * 0.43;
    let inner_r = size * 0.335;
    let segments = 20usize;
    let lit_count = ((pct / 100.0).clamp(0.0, 1.0) * segments as f32).round() as usize;

    let col = if accent == [242, 244, 248] || accent == [255, 255, 255] {
        [96, 165, 250]
    } else {
        accent
    };
    let dim_col = [42u8, 48, 58];

    let step = std::f32::consts::TAU / segments as f32;
    let gap_rad = 0.072; // crisp separation between radial wedges

    for y in 0..h {
        let dy = (y as f32 + 0.5) - cy;
        for x in 0..w {
            let dx = (x as f32 + 0.5) - cx;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < inner_r - 1.0 || dist > outer_r + 1.0 {
                continue;
            }
            let radial_cov = ((dist - (inner_r - 0.5)).min((outer_r + 0.5) - dist)).clamp(0.0, 1.0);
            // Angle clockwise starting from 12 o'clock (top = -PI/2).
            let mut ang = dy.atan2(dx) + std::f32::consts::FRAC_PI_2;
            if ang < 0.0 {
                ang += std::f32::consts::TAU;
            }
            let seg_idx = (ang / step).floor() as usize % segments;
            let local_ang = ang - seg_idx as f32 * step;
            let edge_ang = local_ang.min(step - local_ang) * dist;
            let half_gap_px = gap_rad * 0.5 * dist;
            let ang_cov = (edge_ang - half_gap_px + 0.5).clamp(0.0, 1.0);
            let cov = radial_cov * ang_cov;
            if cov <= 0.01 {
                continue;
            }
            let px = canvas.get_pixel_mut(x, y);
            let c = if seg_idx < lit_count { col } else { dim_col };
            blend_pixel(px, c, cov);
        }
    }

    if let Some(font) = load_system_font() {
        let hdr_px = if header.len() > 5 { size * 0.115 } else { size * 0.13 };
        draw_centered_line(
            canvas,
            &font,
            PxScale::from(hdr_px),
            header,
            size * 0.42,
            [218, 224, 234],
        );

        let val_px = match value_text.len() {
            0..=3 => size * 0.25,
            4 => size * 0.22,
            5 => size * 0.185,
            _ => size * 0.155,
        };
        draw_centered_line(
            canvas,
            &font,
            PxScale::from(val_px),
            value_text,
            size * 0.65,
            [248, 250, 252],
        );
    }
}

/// Original procedural Memphis design background (bold retro geometric accents).
fn draw_memphis_bg(canvas: &mut RgbaImage, accent: [u8; 3], show_border: bool) {
    let w = canvas.width();
    let h = canvas.height();
    let s = w as f32;
    let base = [24u8, 33, 58];
    let yellow = [250u8, 204, 21];
    let coral = [251u8, 113, 133];
    let teal = [45u8, 212, 191];

    for y in 0..h {
        let t = y as f32 / s;
        for x in 0..w {
            let fx = x as f32 / s;
            let mut c = [
                (base[0] as f32 + fx * 10.0) as u8,
                (base[1] as f32 + t * 8.0) as u8,
                (base[2] as f32 + (1.0 - t) * 16.0) as u8,
            ];
            let mut px = Rgba([c[0], c[1], c[2], 255]);
            // Top-left coral dot cluster.
            let d1 = ((fx - 0.16).powi(2) + (t - 0.16).powi(2)).sqrt();
            if d1 < 0.095 {
                blend_pixel(&mut px, coral, ((0.095 - d1) * 80.0).clamp(0.0, 1.0));
            }
            // Top-right yellow angled stripe.
            if fx + t > 1.56 && fx + t < 1.68 {
                blend_pixel(&mut px, yellow, 0.92);
            }
            // Bottom-left teal dot.
            let d2 = ((fx - 0.14).powi(2) + (t - 0.84).powi(2)).sqrt();
            if d2 < 0.075 {
                blend_pixel(&mut px, teal, ((0.075 - d2) * 80.0).clamp(0.0, 1.0));
            }
            // Bottom-right accent ring.
            let d3 = ((fx - 0.86).powi(2) + (t - 0.82).powi(2)).sqrt();
            if (d3 - 0.11).abs() < 0.025 {
                let rcol = if accent[0] > 40 || accent[1] > 40 { accent } else { yellow };
                blend_pixel(&mut px, rcol, 0.90);
            }
            let _ = &mut c;
            canvas.put_pixel(x, y, px);
        }
    }
    if show_border {
        draw_rounded_frame_stroke(canvas, 2.0, s * 0.14, 1.5, teal, 0.65);
    }
}

/// Original procedural Vaporwave synthwave gradient + glowing horizon perspective grid.
fn draw_vaporwave_bg(canvas: &mut RgbaImage, show_border: bool) {
    let w = canvas.width();
    let h = canvas.height();
    let s = w as f32;
    let cyan = [56u8, 242, 255];
    let pink = [255u8, 72, 186];

    for y in 0..h {
        let t = y as f32 / s;
        // Deep indigo top -> royal purple mid -> warm neon magenta horizon.
        let (r, g, b) = if t < 0.62 {
            let k = t / 0.62;
            (
                22.0 + k * 78.0,
                10.0 + k * 14.0,
                58.0 + k * 56.0,
            )
        } else {
            let k = (t - 0.62) / 0.38;
            (
                100.0 + k * 84.0,
                24.0 + k * 10.0,
                114.0 - k * 12.0,
            )
        };
        for x in 0..w {
            let mut px = Rgba([r.min(255.0) as u8, g.min(255.0) as u8, b.min(255.0) as u8, 255]);
            let fx = x as f32 / s;
            // Subtle perspective grid on bottom 34%.
            if t > 0.66 {
                let g_t = (t - 0.66) / 0.34;
                let h_line = ((g_t * 5.0).fract()).min(1.0 - (g_t * 5.0).fract());
                let v_coord = (fx - 0.5) / (0.35 + g_t * 1.15) * 4.5;
                let v_line = v_coord.fract().abs().min(1.0 - v_coord.fract().abs());
                if h_line < 0.07 || v_line < 0.055 || (t - 0.66).abs() < 0.015 {
                    blend_pixel(&mut px, cyan, 0.55);
                }
            }
            // Soft neon top glow line.
            if t < 0.04 {
                blend_pixel(&mut px, pink, (0.04 - t) / 0.04 * 0.45);
            }
            canvas.put_pixel(x, y, px);
        }
    }
    if show_border {
        draw_rounded_frame_stroke(canvas, 2.0, s * 0.14, 1.5, pink, 0.80);
    }
}

/// Original clean Windows 11 Fluent dark frosted card.
fn draw_windows_style_bg(canvas: &mut RgbaImage, show_border: bool) {
    let w = canvas.width();
    let h = canvas.height();
    let s = w as f32;
    for y in 0..h {
        let t = y as f32 / s;
        for x in 0..w {
            let fx = x as f32 / s;
            let sheen = ((1.0 - t) * 16.0 + (1.0 - (fx - 0.5).abs() * 2.0) * 6.0).max(0.0);
            let r = (24.0 + sheen * 0.8) as u8;
            let g = (31.0 + sheen * 0.95) as u8;
            let b = (43.0 + sheen * 1.25) as u8;
            canvas.put_pixel(x, y, Rgba([r, g, b, 255]));
        }
    }
    if show_border {
        draw_rounded_frame_stroke(canvas, 1.5, s * 0.14, 1.2, [92, 118, 152], 0.55);
    }
}

/// Original elevated Windows Ultra layered glass bevel card.
fn draw_windows_ultra_bg(canvas: &mut RgbaImage, accent: [u8; 3], show_border: bool) {
    let w = canvas.width();
    let h = canvas.height();
    let s = w as f32;
    let glow = if accent[0] > 40 || accent[1] > 40 || accent[2] > 40 {
        accent
    } else {
        [66, 165, 245]
    };

    for y in 0..h {
        let t = y as f32 / s;
        for x in 0..w {
            let fx = x as f32 / s;
            let dx = fx - 0.5;
            let dy = t - 0.42;
            let radial = (1.0 - (dx * dx + dy * dy).sqrt() * 1.45).clamp(0.0, 1.0);
            let mut px = Rgba([
                (12.0 + t * 8.0) as u8,
                (18.0 + t * 14.0) as u8,
                (34.0 + t * 18.0) as u8,
                255,
            ]);
            blend_pixel(&mut px, glow, radial * 0.24);
            // Bottom glowing accent pill bar.
            if t > 0.90 && t < 0.94 && fx > 0.26 && fx < 0.74 {
                blend_pixel(&mut px, glow, 0.85);
            }
            canvas.put_pixel(x, y, px);
        }
    }
    if show_border {
        draw_rounded_frame_stroke(canvas, 2.5, s * 0.15, 2.2, glow, 0.30);
        draw_rounded_frame_stroke(canvas, 3.0, s * 0.15, 1.1, glow, 0.85);
    }
}

fn draw_rounded_frame_stroke(
    canvas: &mut RgbaImage,
    inset: f32,
    radius: f32,
    stroke_w: f32,
    color: [u8; 3],
    alpha: f32,
) {
    let w = canvas.width();
    let h = canvas.height();
    let half_w = w as f32 * 0.5;
    let half_h = h as f32 * 0.5;
    let bx = half_w - inset;
    let by = half_h - inset;
    let half_sw = stroke_w * 0.5;

    for y in 0..h {
        let py = (y as f32 + 0.5) - half_h;
        for x in 0..w {
            let px = (x as f32 + 0.5) - half_w;
            let d = sd_rounded_rect(px, py, bx, by, radius).abs() - half_sw;
            if d < 1.0 {
                let cov = (0.8 - d).clamp(0.0, 1.0) * alpha;
                if cov > 0.005 {
                    blend_pixel(canvas.get_pixel_mut(x, y), color, cov);
                }
            }
        }
    }
}

#[inline]
fn sd_rounded_rect(px: f32, py: f32, bx: f32, by: f32, r: f32) -> f32 {
    let qx = px.abs() - (bx - r);
    let qy = py.abs() - (by - r);
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

#[inline]
fn blend_pixel(dst: &mut Rgba<u8>, color: [u8; 3], alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    let inv = 1.0 - a;
    dst[0] = (dst[0] as f32 * inv + color[0] as f32 * a).round() as u8;
    dst[1] = (dst[1] as f32 * inv + color[1] as f32 * a).round() as u8;
    dst[2] = (dst[2] as f32 * inv + color[2] as f32 * a).round() as u8;
    dst[3] = 255;
}

fn draw_centered_line(
    canvas: &mut RgbaImage,
    font: &FontArc,
    scale: PxScale,
    text: &str,
    baseline_y: f32,
    color: [u8; 3],
) {
    let scaled = font.as_scaled(scale);
    let mut glyphs = Vec::with_capacity(text.len());
    let mut caret = 0.0f32;
    let mut prev = None;
    for ch in text.chars() {
        let mut g = scaled.scaled_glyph(ch);
        if let Some(p) = prev {
            caret += scaled.kern(p, g.id);
        }
        g.position = ab_glyph::point(caret, baseline_y);
        caret += scaled.h_advance(g.id);
        prev = Some(g.id);
        glyphs.push(g);
    }

    let width = caret;
    let offset_x = ((canvas.width() as f32) - width) * 0.5;
    let cw = canvas.width() as i32;
    let ch = canvas.height() as i32;

    for mut g in glyphs {
        g.position.x += offset_x;
        if let Some(outlined) = font.outline_glyph(g) {
            let bounds = outlined.px_bounds();
            outlined.draw(|gx, gy, cov| {
                let px = bounds.min.x as i32 + gx as i32;
                let py = bounds.min.y as i32 + gy as i32;
                if px < 0 || py < 0 || px >= cw || py >= ch {
                    return;
                }
                let dst = canvas.get_pixel_mut(px as u32, py as u32);
                blend_pixel(dst, color, cov);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons::IconId;
    use crate::sysmon::SysMetric;

    #[test]
    fn cover_icon_fills_tile_edge_to_edge_without_border() {
        let tmp = std::env::temp_dir().join("ryunix_deck_cover_test.png");
        let img = image::RgbImage::from_pixel(40, 20, image::Rgb([220, 40, 30]));
        img.save(&tmp).unwrap();

        let cfg = KeyConfig {
            label: String::new(),
            bg_color: [10, 20, 30],
            fg_color: [255, 255, 255],
            icon_path: Some(tmp.to_string_lossy().to_string()),
            icon_fit: IconFit::Cover,
            show_border: false,
            ..KeyConfig::default()
        };
        let rendered = render_key_tile(&cfg, 85).to_rgba8();
        let _ = std::fs::remove_file(&tmp);

        let corner = rendered.get_pixel(0, 0).0;
        let center = rendered.get_pixel(42, 42).0;
        assert_eq!(corner, [220, 40, 30, 255]);
        assert_eq!(center, [220, 40, 30, 255]);
    }

    #[test]
    fn gauge_and_framed_styles_and_themes_render_cleanly() {
        let snap = SystemSnapshot {
            cpu_pct: 46.7,
            ram_pct: 55.0,
            ..SystemSnapshot::default()
        };
        for style in KeyStyle::ALL {
            let cfg = KeyConfig {
                label: "CPU".into(),
                fg_color: [96, 165, 250],
                icon_id: Some(IconId::Globe),
                style,
                action: Action::SystemMonitor {
                    metric: SysMetric::Cpu,
                },
                ..KeyConfig::default()
            };
            let tile = render_key_tile_live(&cfg, 96, Some(&snap)).to_rgba8();
            let lit = tile
                .pixels()
                .filter(|p| p.0[0] > 40 || p.0[1] > 40 || p.0[2] > 40)
                .count();
            assert!(lit > 100, "style {:?} rendered too few pixels ({lit})", style);
        }

        for theme in KeyTheme::ALL {
            let cfg = KeyConfig {
                icon_id: Some(IconId::Bolt),
                theme,
                ..KeyConfig::default()
            };
            let tile = render_key_tile_live(&cfg, 85, None).to_rgba8();
            assert_eq!(tile.width(), 85);
            assert_eq!(tile.height(), 85);
        }
    }

    #[test]
    fn empty_key_renders_and_encodes_pure_black() {
        let cfg = KeyConfig::default();
        let tile = render_key_tile_live(&cfg, 85, None);
        let rgba = tile.to_rgba8();
        assert!(
            rgba.pixels().all(|p| p.0[0] == 0 && p.0[1] == 0 && p.0[2] == 0),
            "empty key must render pure black #000000"
        );
        let jpg = crate::protocol::encode_key_jpeg(&tile, 85, 270).expect("encode blank jpeg");
        let decoded = image::load_from_memory(&jpg).expect("decode blank jpeg").to_rgb8();
        assert!(
            decoded.pixels().all(|p| p.0[0] == 0 && p.0[1] == 0 && p.0[2] == 0),
            "encoded blank JPEG must decode to pure black #000000"
        );
    }

    #[test]
    fn active_time_liquid_gauge_draws_bottom_line_only() {
        let snap = SystemSnapshot {
            active_secs: 4 * 3600,
            ..SystemSnapshot::default()
        };
        let cfg = KeyConfig {
            bg_color: [0, 0, 0],
            fg_color: [224, 179, 92],
            style: KeyStyle::LiquidGauge,
            action: Action::SystemMonitor {
                metric: SysMetric::ActiveTime,
            },
            ..KeyConfig::default()
        };
        let tile = render_key_tile_live(&cfg, 96, Some(&snap)).to_rgba8();

        // Area above the fixed 6% bottom line stays pure bg_color (no rising fill).
        for y in 70..83 {
            for x in 14..82 {
                assert_eq!(
                    tile.get_pixel(x, y).0,
                    [0, 0, 0, 255],
                    "unexpected fill pixel above bottom line at ({x}, {y})"
                );
            }
        }

        // Bottom line band contains bright accent-colored meniscus pixels.
        let line_pixels = (84..89)
            .flat_map(|y| (20..76).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let p = tile.get_pixel(x, y).0;
                p[0] > 180 && p[1] > 140
            })
            .count();
        assert!(
            line_pixels > 50,
            "expected visible bottom accent line, got {line_pixels} lit pixels"
        );
    }
}
