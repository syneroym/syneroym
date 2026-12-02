//! The header walk. One function per format, each reading the width and the
//! height and checking every segment or chunk against a short allowed list.
//!
//! An allowed list is used on purpose: a new kind of metadata is refused
//! before anybody knows about it. The list is not widened for one browser;
//! the Hub removes a segment it does not need before it uploads.

use super::{ImageError, MAX_IMAGE_SIDE, MAX_THUMB_SIDE, MediaType, Scanned};

/// Reads an image's type, width and height, and refuses any metadata.
pub fn scan(bytes: &[u8]) -> Result<Scanned, ImageError> {
    dispatch(bytes, MAX_IMAGE_SIDE)
}

/// The same walk for a thumbnail, with the smaller side limit.
pub fn scan_thumbnail(bytes: &[u8]) -> Result<Scanned, ImageError> {
    dispatch(bytes, MAX_THUMB_SIDE)
}

fn dispatch(bytes: &[u8], max_side: u32) -> Result<Scanned, ImageError> {
    if bytes.starts_with(&[0xFF, 0xD8]) {
        scan_jpeg(bytes, max_side)
    } else if bytes.starts_with(PNG_SIGNATURE) {
        scan_png(bytes, max_side)
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        scan_webp(bytes, max_side)
    } else {
        Err(ImageError::NotAnImage)
    }
}

fn finish(
    media_type: MediaType,
    width: u32,
    height: u32,
    max_side: u32,
) -> Result<Scanned, ImageError> {
    if width == 0 || height == 0 || width > max_side || height > max_side {
        return Err(ImageError::TooLarge);
    }
    Ok(Scanned { media_type, width, height })
}

fn u16_at(bytes: &[u8], at: usize) -> Result<u16, ImageError> {
    let raw = bytes.get(at..at + 2).ok_or(ImageError::NotAnImage)?;
    let raw: [u8; 2] = raw.try_into().map_err(|_| ImageError::NotAnImage)?;
    Ok(u16::from_be_bytes(raw))
}

fn u16_le_at(bytes: &[u8], at: usize) -> Result<u16, ImageError> {
    let raw = bytes.get(at..at + 2).ok_or(ImageError::NotAnImage)?;
    let raw: [u8; 2] = raw.try_into().map_err(|_| ImageError::NotAnImage)?;
    Ok(u16::from_le_bytes(raw))
}

fn u32_be_at(bytes: &[u8], at: usize) -> Result<u32, ImageError> {
    let raw = bytes.get(at..at + 4).ok_or(ImageError::NotAnImage)?;
    let raw: [u8; 4] = raw.try_into().map_err(|_| ImageError::NotAnImage)?;
    Ok(u32::from_be_bytes(raw))
}

fn u32_le_at(bytes: &[u8], at: usize) -> Result<u32, ImageError> {
    let raw = bytes.get(at..at + 4).ok_or(ImageError::NotAnImage)?;
    let raw: [u8; 4] = raw.try_into().map_err(|_| ImageError::NotAnImage)?;
    Ok(u32::from_le_bytes(raw))
}

/// A three-byte little-endian number, as a WebP canvas side stores it.
fn u24_le_at(bytes: &[u8], at: usize) -> Result<u32, ImageError> {
    let raw = bytes.get(at..at + 3).ok_or(ImageError::NotAnImage)?;
    Ok(u32::from(raw[0]) | (u32::from(raw[1]) << 8) | (u32::from(raw[2]) << 16))
}

// ---------------------------------------------------------------- JPEG

/// A segment's data, past its two length bytes. A segment that runs past the
/// end of the file, or whose length is under two, is not an image.
fn jpeg_segment<'a>(bytes: &'a [u8], pos: &mut usize) -> Result<&'a [u8], ImageError> {
    let len = usize::from(u16_at(bytes, *pos)?);
    if len < 2 {
        return Err(ImageError::NotAnImage);
    }
    let start = *pos + 2;
    let end = *pos + len;
    let data = bytes.get(start..end).ok_or(ImageError::NotAnImage)?;
    *pos = end;
    Ok(data)
}

fn is_sof(marker: u8) -> bool {
    matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF)
}

/// Advances past entropy-coded data to the next real marker, skipping
/// stuffed bytes and restart markers. Leaves `pos` on the `0xFF` that starts
/// the marker.
fn skip_scan_data(bytes: &[u8], pos: &mut usize) {
    while *pos < bytes.len() {
        if bytes[*pos] != 0xFF {
            *pos += 1;
            continue;
        }
        let mut next = *pos + 1;
        while bytes.get(next) == Some(&0xFF) {
            next += 1;
        }
        match bytes.get(next) {
            Some(0x00) | Some(0xD0..=0xD7) => *pos = next + 1,
            _ => return,
        }
    }
}

/// The name an error line shows for a refused marker.
fn jpeg_marker_name(marker: u8) -> String {
    match marker {
        0xE0..=0xEF => format!("APP{}", marker - 0xE0),
        0xFE => "COM".to_string(),
        0xCC => "DAC".to_string(),
        0xDC => "DNL".to_string(),
        0xC8 => "JPG".to_string(),
        other => format!("marker FF {other:02X}"),
    }
}

fn scan_jpeg(bytes: &[u8], max_side: u32) -> Result<Scanned, ImageError> {
    let mut pos = 2;
    let mut size: Option<(u32, u32)> = None;
    loop {
        if bytes.get(pos) != Some(&0xFF) {
            return Err(ImageError::NotAnImage);
        }
        while bytes.get(pos) == Some(&0xFF) {
            pos += 1;
        }
        let marker = *bytes.get(pos).ok_or(ImageError::NotAnImage)?;
        pos += 1;
        match marker {
            // A stuffed byte, a second start, or a restart marker outside
            // scan data is a broken structure.
            0x00 | 0xD8 | 0xD0..=0xD7 => return Err(ImageError::NotAnImage),
            0xD9 => {
                if pos != bytes.len() {
                    return Err(ImageError::Metadata("trailing".to_string()));
                }
                let (width, height) = size.ok_or(ImageError::NotAnImage)?;
                return finish(MediaType::Jpeg, width, height, max_side);
            }
            0xDA => {
                jpeg_segment(bytes, &mut pos)?;
                if size.is_none() {
                    return Err(ImageError::NotAnImage);
                }
                skip_scan_data(bytes, &mut pos);
            }
            marker if is_sof(marker) => {
                let data = jpeg_segment(bytes, &mut pos)?;
                if size.is_none() {
                    // precision, height, width, then the components
                    size = Some((u32::from(u16_at(data, 3)?), u32::from(u16_at(data, 1)?)));
                }
            }
            0xDB | 0xC4 | 0xDD => {
                jpeg_segment(bytes, &mut pos)?;
            }
            0xE0 => {
                let data = jpeg_segment(bytes, &mut pos)?;
                check_jfif(data)?;
            }
            0xE2 => {
                let data = jpeg_segment(bytes, &mut pos)?;
                if !data.starts_with(b"ICC_PROFILE\0") {
                    return Err(ImageError::Metadata("APP2".to_string()));
                }
            }
            0xEE => {
                let data = jpeg_segment(bytes, &mut pos)?;
                if data.len() != 12 || !data.starts_with(b"Adobe") {
                    return Err(ImageError::Metadata("APP14".to_string()));
                }
            }
            other => return Err(ImageError::Metadata(jpeg_marker_name(other))),
        }
    }
}

/// `APP0` is allowed only as JFIF with no embedded thumbnail: `JFXX` and a
/// JFIF thumbnail can each hold a picture with its own metadata.
fn check_jfif(data: &[u8]) -> Result<(), ImageError> {
    let refused = || ImageError::Metadata("APP0".to_string());
    if !data.starts_with(b"JFIF\0") {
        return Err(refused());
    }
    // Identifier, version, density unit, two densities, then the two
    // thumbnail sizes.
    let (x_thumb, y_thumb) = match (data.get(12), data.get(13)) {
        (Some(x), Some(y)) => (*x, *y),
        _ => return Err(refused()),
    };
    if x_thumb != 0 || y_thumb != 0 {
        return Err(refused());
    }
    Ok(())
}

// ----------------------------------------------------------------- PNG

const PNG_SIGNATURE: &[u8] = &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

/// The chunks a PNG may carry. Anything else is refused by name, so a new
/// kind of metadata never slips through.
const PNG_ALLOWED: &[&[u8; 4]] = &[
    b"IHDR", b"PLTE", b"IDAT", b"IEND", b"tRNS", b"cHRM", b"gAMA", b"iCCP", b"sBIT", b"sRGB",
    b"bKGD", b"pHYs",
];

fn scan_png(bytes: &[u8], max_side: u32) -> Result<Scanned, ImageError> {
    let mut pos = PNG_SIGNATURE.len();
    let mut seen_ihdr = false;
    let mut size: Option<(u32, u32)> = None;
    loop {
        let len = usize::try_from(u32_be_at(bytes, pos)?).map_err(|_| ImageError::NotAnImage)?;
        let name = bytes.get(pos + 4..pos + 8).ok_or(ImageError::NotAnImage)?;
        let name: [u8; 4] = name.try_into().map_err(|_| ImageError::NotAnImage)?;
        // `IHDR` is the first chunk, and it is the only one that gives the
        // sides, so a file that starts elsewhere is not a PNG.
        if !seen_ihdr && &name != b"IHDR" {
            return Err(ImageError::NotAnImage);
        }
        // A chunk length of up to `u32::MAX` must not wrap `usize` (32 bits
        // on the WASM build).
        let end = pos
            .checked_add(12)
            .and_then(|after_header| after_header.checked_add(len))
            .ok_or(ImageError::NotAnImage)?;
        if end > bytes.len() {
            return Err(ImageError::NotAnImage);
        }
        let data = &bytes[pos + 8..pos + 8 + len];
        match &name {
            b"IHDR" => {
                if size.is_some() || len != 13 {
                    return Err(ImageError::NotAnImage);
                }
                seen_ihdr = true;
                size = Some((u32_be_at(data, 0)?, u32_be_at(data, 4)?));
            }
            b"IEND" => {
                if end != bytes.len() {
                    return Err(ImageError::Metadata("trailing".to_string()));
                }
                let (width, height) = size.ok_or(ImageError::NotAnImage)?;
                return finish(MediaType::Png, width, height, max_side);
            }
            other => {
                if !PNG_ALLOWED.contains(&other) {
                    return Err(ImageError::Metadata(String::from_utf8_lossy(other).into_owned()));
                }
            }
        }
        pos = end;
    }
}

// ---------------------------------------------------------------- WebP

fn scan_webp(bytes: &[u8], max_side: u32) -> Result<Scanned, ImageError> {
    let riff_size = usize::try_from(u32_le_at(bytes, 4)?).map_err(|_| ImageError::NotAnImage)?;
    if riff_size + 8 != bytes.len() {
        return Err(ImageError::NotAnImage);
    }
    let mut pos = 12;
    let mut size: Option<(u32, u32)> = None;
    while pos < bytes.len() {
        let fourcc = bytes.get(pos..pos + 4).ok_or(ImageError::NotAnImage)?;
        let fourcc: [u8; 4] = fourcc.try_into().map_err(|_| ImageError::NotAnImage)?;
        let len =
            usize::try_from(u32_le_at(bytes, pos + 4)?).map_err(|_| ImageError::NotAnImage)?;
        let start = pos + 8;
        let end = start.checked_add(len).ok_or(ImageError::NotAnImage)?;
        let data = bytes.get(start..end).ok_or(ImageError::NotAnImage)?;
        let found = match &fourcc {
            b"VP8 " => Some(vp8_size(data)?),
            b"VP8L" => Some(vp8l_size(data)?),
            b"VP8X" => Some(vp8x_size(data)?),
            b"ALPH" | b"ICCP" => None,
            other => return Err(ImageError::Metadata(String::from_utf8_lossy(other).into_owned())),
        };
        if let (Some(found), None) = (found, size) {
            size = Some(found);
        }
        pos = end + (len & 1);
        if pos > bytes.len() {
            return Err(ImageError::NotAnImage);
        }
    }
    let (width, height) = size.ok_or(ImageError::NotAnImage)?;
    finish(MediaType::Webp, width, height, max_side)
}

fn vp8_size(data: &[u8]) -> Result<(u32, u32), ImageError> {
    // Three bytes of frame tag, then the 9D 01 2A start code, then the two
    // 14-bit sides.
    if data.get(3..6) != Some(&[0x9D, 0x01, 0x2A]) {
        return Err(ImageError::NotAnImage);
    }
    let width = u32::from(u16_le_at(data, 6)? & 0x3FFF);
    let height = u32::from(u16_le_at(data, 8)? & 0x3FFF);
    Ok((width, height))
}

fn vp8l_size(data: &[u8]) -> Result<(u32, u32), ImageError> {
    if data.first() != Some(&0x2F) {
        return Err(ImageError::NotAnImage);
    }
    let bits = u32_le_at(data, 1)?;
    let width = (bits & 0x3FFF) + 1;
    let height = ((bits >> 14) & 0x3FFF) + 1;
    Ok((width, height))
}

fn vp8x_size(data: &[u8]) -> Result<(u32, u32), ImageError> {
    // Flags, then three reserved bytes, then the canvas sides less one.
    let width = u24_le_at(data, 4)? + 1;
    let height = u24_le_at(data, 7)? + 1;
    Ok((width, height))
}
