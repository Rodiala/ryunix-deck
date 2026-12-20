use image::{DynamicImage, GenericImageView, ImageError, codecs::jpeg::JpegEncoder, ColorType};

pub const VID: u16 = 0x5548;
pub const PID: u16 = 0x6670;
pub const USAGE_PAGE: u16 = 0xFFA0; // 65440
pub const USAGE_ID: u16 = 0x0001;

pub const ROWS: usize = 3;
pub const COLS: usize = 6;
pub const KEY_COUNT: usize = ROWS * COLS; // 15 buttons + 3 side LCD windows
pub const DEFAULT_KEY_SIZE: u32 = 85;
pub const DEFAULT_SECOND_SCREEN_SIZE: u32 = 80;
pub const LOGO_WIDTH: u32 = 854;
pub const LOGO_HEIGHT: u32 = 480;
pub const LOGO_BYTE_LEN: usize = (LOGO_WIDTH as usize) * (LOGO_HEIGHT as usize) * 3; // 1_229_760 = 0x0012C3C0

pub const PACKET_SIZE: usize = 512;
pub const REPORT_SIZE: usize = PACKET_SIZE + 1;

/// Logical 6x3 row-major slot index (0..18) -> hardware device key index (0..18).
/// Column 5 (logical 5, 11, 17) maps to the 3 side LCD display windows (device 15, 16, 17).
const LOGICAL_TO_DEVICE: [u8; KEY_COUNT] = [
    12, 9, 6, 3, 0, 15,
    13, 10, 7, 4, 1, 16,
    14, 11, 8, 5, 2, 17,
];

/// Hardware device key index (0..18) -> logical 6x3 row-major slot index (0..18).
const DEVICE_TO_LOGICAL: [usize; KEY_COUNT] = [
    4, 10, 16,
    3, 9, 15,
    2, 8, 14,
    1, 7, 13,
    0, 6, 12,
    5, 11, 17,
];

#[inline]
pub fn is_lcd_only(logical: usize) -> bool {
    logical % COLS == 5
}

#[inline]
pub fn logical_to_device(logical: usize) -> u8 {
    LOGICAL_TO_DEVICE[logical]
}

#[inline]
pub fn device_1based_to_logical(device_key_1based: u8) -> Option<usize> {
    if device_key_1based == 0 {
        return None;
    }
    let idx = (device_key_1based - 1) as usize;
    DEVICE_TO_LOGICAL.get(idx).copied()
}

fn make_crt_report(payload: &[u8]) -> [u8; REPORT_SIZE] {
    let mut buf = [0u8; REPORT_SIZE];
    buf[0] = 0x00; // HID report ID
    buf[1] = b'C';
    buf[2] = b'R';
    buf[3] = b'T';
    buf[4] = 0x00;
    buf[5] = 0x00;
    let end = (6 + payload.len()).min(REPORT_SIZE);
    buf[6..end].copy_from_slice(&payload[..end - 6]);
    buf
}

pub fn cmd_init_dis() -> [u8; REPORT_SIZE] {
    make_crt_report(b"DIS")
}

pub fn cmd_brightness(percent: u8) -> [u8; REPORT_SIZE] {
    let p = percent.min(100);
    make_crt_report(&[b'L', b'I', b'G', 0x00, 0x00, p])
}

pub fn cmd_clear_key(logical: usize) -> [u8; REPORT_SIZE] {
    let dev_key = logical_to_device(logical);
    make_crt_report(&[b'C', b'L', b'E', 0x00, 0x00, 0x00, dev_key + 1])
}

pub fn cmd_clear_all() -> [u8; REPORT_SIZE] {
    make_crt_report(&[b'C', b'L', b'E', 0x00, 0x00, 0x00, 0xFF])
}

/// Clears screen and displays the stored boot/background logo (`CLE 0x44 0x43`).
pub fn cmd_restore_logo() -> [u8; REPORT_SIZE] {
    make_crt_report(&[b'C', b'L', b'E', 0x00, 0x00, 0x44, 0x43])
}

/// Header for StreamDock 293S full-screen background/boot logo (`854x480` raw BGR888 = 0x0012C3C0).
pub fn cmd_logo_header() -> [u8; REPORT_SIZE] {
    make_crt_report(&[b'L', b'O', b'G', 0x00, 0x12, 0xC3, 0xC0, 0x01])
}

pub fn cmd_image_header(logical: usize, jpeg_len: usize) -> [u8; REPORT_SIZE] {
    let dev_key = logical_to_device(logical);
    let len_hi = ((jpeg_len >> 8) & 0xFF) as u8;
    let len_lo = (jpeg_len & 0xFF) as u8;
    make_crt_report(&[b'B', b'A', b'T', 0x00, 0x00, len_hi, len_lo, dev_key + 1])
}

pub fn cmd_flush_stp() -> [u8; REPORT_SIZE] {
    make_crt_report(b"STP")
}

pub fn cmd_sleep_han() -> [u8; REPORT_SIZE] {
    make_crt_report(b"HAN")
}

pub fn cmd_keep_alive() -> [u8; REPORT_SIZE] {
    make_crt_report(b"CONNECT")
}

pub fn split_image_packets(jpeg: &[u8]) -> Vec<[u8; REPORT_SIZE]> {
    if jpeg.is_empty() {
        return Vec::new();
    }
    jpeg.chunks(PACKET_SIZE)
        .map(|chunk| {
            let mut pkt = [0u8; REPORT_SIZE];
            pkt[0] = 0x00;
            pkt[1..1 + chunk.len()].copy_from_slice(chunk);
            pkt
        })
        .collect()
}

/// Parses an input HID report from the XD100 / HSV293S (pv0 or pv1).
/// Returns the logical key index (0..18) on a key press event.
pub fn parse_input_report(buf: &[u8], protocol_version: u8) -> Option<usize> {
    if buf.len() < 10 {
        return None;
    }
    // Windows hidapi may or may not strip a leading 0x00 report ID byte depending on driver.
    let data = if buf[0] == 0x00 && buf.len() >= 11 && &buf[1..4] == b"ACK" {
        &buf[1..]
    } else {
        buf
    };
    if protocol_version > 0 && (data.len() < 3 || &data[0..3] != b"ACK") {
        return None;
    }
    if data.len() < 10 {
        return None;
    }
    device_1based_to_logical(data[9])
}

/// Encodes an image to JPEG formatted for the XD100 hardware screen.
/// Default HSV293S orientation is `rotate90().fliph().flipv()` == 270° clockwise.
pub fn encode_key_jpeg(img: &DynamicImage, size: u32, rotation_deg: u16) -> Result<Vec<u8>, ImageError> {
    let resized = if img.dimensions() == (size, size) {
        img.clone()
    } else {
        img.resize_exact(size, size, image::imageops::FilterType::Lanczos3)
    };
    let oriented = match rotation_deg % 360 {
        90 => resized.rotate90(),
        180 => resized.rotate180(),
        270 => resized.rotate270(),
        _ => resized,
    };
    let rgb = oriented.into_rgb8();
    let mut out = Vec::with_capacity(4096);
    let mut enc = JpegEncoder::new_with_quality(&mut out, 90);
    enc.encode(rgb.as_raw(), size, size, ColorType::Rgb8.into())?;
    Ok(out)
}

/// Encodes a full-screen wallpaper/boot logo for StreamDock 293S (`0x5548:0x6670`):
/// center-cropped (cover fit) to `854x480`, rotated 270° CW (90° CCW, matching official SDK),
/// packed as raw `BGR888` (`1,229,760` bytes = `0x0012C3C0`).
pub fn encode_logo_bgr888(img: &DynamicImage, rotation_deg: u16) -> Result<Vec<u8>, String> {
    let fitted = img.resize_to_fill(
        LOGO_WIDTH,
        LOGO_HEIGHT,
        image::imageops::FilterType::Lanczos3,
    );
    let oriented = match rotation_deg % 360 {
        90 => fitted.rotate90(),
        180 => fitted.rotate180(),
        270 => fitted.rotate270(),
        _ => fitted,
    };
    let rgb = oriented.into_rgb8();
    let raw_rgb = rgb.as_raw();
    if raw_rgb.len() != LOGO_BYTE_LEN {
        return Err(format!(
            "Logo byte length mismatch: expected {LOGO_BYTE_LEN}, got {}",
            raw_rgb.len()
        ));
    }
    let mut bgr = Vec::with_capacity(LOGO_BYTE_LEN);
    for px in raw_rgb.chunks_exact(3) {
        bgr.push(px[2]);
        bgr.push(px[1]);
        bgr.push(px[0]);
    }
    Ok(bgr)
}

pub fn encode_solid_logo_bgr888(color: [u8; 3]) -> Vec<u8> {
    let mut bgr = Vec::with_capacity(LOGO_BYTE_LEN);
    for _ in 0..(LOGO_WIDTH * LOGO_HEIGHT) {
        bgr.push(color[2]);
        bgr.push(color[1]);
        bgr.push(color[0]);
    }
    bgr
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_mapping_roundtrips() {
        for logical in 0..KEY_COUNT {
            let dev = logical_to_device(logical);
            assert_eq!(device_1based_to_logical(dev + 1), Some(logical));
        }
        assert_eq!(device_1based_to_logical(0), None);
        assert_eq!(device_1based_to_logical(19), None);
    }

    #[test]
    fn lcd_only_column_matches_spec() {
        let lcd: Vec<usize> = (0..KEY_COUNT).filter(|&i| is_lcd_only(i)).collect();
        assert_eq!(lcd, vec![5, 11, 17]);
    }

    #[test]
    fn crt_packets_have_expected_headers_and_size() {
        let b = cmd_brightness(75);
        assert_eq!(b.len(), REPORT_SIZE);
        assert_eq!(&b[0..12], &[0, b'C', b'R', b'T', 0, 0, b'L', b'I', b'G', 0, 0, 75]);

        let clamped = cmd_brightness(250);
        assert_eq!(clamped[11], 100);

        let img_hdr = cmd_image_header(0, 0x1234);
        // logical 0 -> device 12 -> 1-based 13
        assert_eq!(&img_hdr[6..14], &[b'B', b'A', b'T', 0, 0, 0x12, 0x34, 13]);

        let clr_all = cmd_clear_all();
        assert_eq!(&clr_all[6..13], &[b'C', b'L', b'E', 0, 0, 0, 0xFF]);

        let restore = cmd_restore_logo();
        assert_eq!(&restore[6..13], &[b'C', b'L', b'E', 0, 0, 0x44, 0x43]);

        let logo_hdr = cmd_logo_header();
        assert_eq!(
            &logo_hdr[6..14],
            &[b'L', b'O', b'G', 0x00, 0x12, 0xC3, 0xC0, 0x01]
        );
    }

    #[test]
    fn encode_logo_matches_exact_293s_bgr888_spec() {
        let mut rgb = image::RgbImage::new(100, 50);
        for p in rgb.pixels_mut() {
            *p = image::Rgb([0x11, 0x22, 0x33]);
        }
        let img = DynamicImage::ImageRgb8(rgb);
        let bgr = encode_logo_bgr888(&img, 270).unwrap();
        assert_eq!(bgr.len(), LOGO_BYTE_LEN);
        assert_eq!(&bgr[0..3], &[0x33, 0x22, 0x11]);

        let solid = encode_solid_logo_bgr888([0xAA, 0xBB, 0xCC]);
        assert_eq!(solid.len(), LOGO_BYTE_LEN);
        assert_eq!(&solid[0..3], &[0xCC, 0xBB, 0xAA]);
    }

    #[test]
    fn parse_input_handles_pv1_and_pv0_and_report_id() {
        let mut pkt = [0u8; 512];
        pkt[0..3].copy_from_slice(b"ACK");
        pkt[9] = 13; // device 12 -> logical 0
        assert_eq!(parse_input_report(&pkt, 1), Some(0));

        // Leading 0x00 report ID variant
        let mut pkt_id = [0u8; 513];
        pkt_id[1..4].copy_from_slice(b"ACK");
        pkt_id[10] = 13;
        assert_eq!(parse_input_report(&pkt_id, 1), Some(0));

        // Non-ACK rejected on pv1, accepted on pv0
        let mut raw = [0u8; 512];
        raw[9] = 1; // device 0 -> logical 4
        assert_eq!(parse_input_report(&raw, 1), None);
        assert_eq!(parse_input_report(&raw, 0), Some(4));
    }

    #[test]
    fn split_packets_chunks_at_512() {
        let data = vec![0xABu8; 513];
        let pkts = split_image_packets(&data);
        assert_eq!(pkts.len(), 2);
        assert_eq!(pkts[0][0], 0);
        assert_eq!(pkts[0][512], 0xAB);
        assert_eq!(pkts[1][1], 0xAB);
        assert_eq!(pkts[1][2], 0);
    }

    #[test]
    fn encode_jpeg_produces_valid_85x85_soi() {
        let img = DynamicImage::new_rgb8(16, 16);
        let jpg = encode_key_jpeg(&img, DEFAULT_KEY_SIZE, 270).unwrap();
        assert!(jpg.starts_with(&[0xFF, 0xD8, 0xFF]));
        let decoded = image::load_from_memory(&jpg).unwrap();
        assert_eq!(decoded.dimensions(), (85, 85));
    }
}
