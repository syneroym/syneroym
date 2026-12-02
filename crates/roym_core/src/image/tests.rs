//! The header walk: each format's sides, the allowed list, and each limit at
//! its edge.

use super::*;

const JPEG: &[u8] = include_bytes!("tests/sample.jpg");
const PNG: &[u8] = include_bytes!("tests/sample.png");
const WEBP: &[u8] = include_bytes!("tests/sample.webp");

// ---------------------------------------------------------------- builders

fn segment(marker: u8, data: &[u8]) -> Vec<u8> {
    let len = u16::try_from(data.len() + 2).expect("a test segment fits");
    let mut out = vec![0xFF, marker];
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(data);
    out
}

fn jfif() -> Vec<u8> {
    segment(0xE0, b"JFIF\0\x01\x01\x00\x00\x01\x00\x01\x00\x00")
}

fn sof0(width: u16, height: u16) -> Vec<u8> {
    let mut data = vec![8];
    data.extend_from_slice(&height.to_be_bytes());
    data.extend_from_slice(&width.to_be_bytes());
    data.push(3);
    segment(0xC0, &data)
}

fn sos() -> Vec<u8> {
    segment(0xDA, &[1, 1, 0, 0, 63, 0])
}

/// A JPEG the walk accepts: SOI, JFIF, SOF0, one scan with a stuffed byte,
/// then any `extra` segments, then EOI.
fn jpeg_with(width: u16, height: u16, extra: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8];
    out.extend(jfif());
    out.extend(sof0(width, height));
    out.extend(sos());
    out.extend([0x11, 0x22, 0xFF, 0x00, 0x33]);
    for part in extra {
        out.extend_from_slice(part);
    }
    out.extend([0xFF, 0xD9]);
    out
}

fn jpeg(width: u16, height: u16) -> Vec<u8> {
    jpeg_with(width, height, &[])
}

fn png_chunk(name: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&u32::try_from(data.len()).expect("a test chunk fits").to_be_bytes());
    out.extend_from_slice(name);
    out.extend_from_slice(data);
    // The walk checks structure and metadata, not CRCs.
    out.extend_from_slice(&[0, 0, 0, 0]);
    out
}

fn ihdr(width: u32, height: u32) -> Vec<u8> {
    let mut data = Vec::new();
    data.extend_from_slice(&width.to_be_bytes());
    data.extend_from_slice(&height.to_be_bytes());
    data.extend_from_slice(&[8, 2, 0, 0, 0]);
    png_chunk(b"IHDR", &data)
}

fn png_with(chunks: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    for chunk in chunks {
        out.extend_from_slice(chunk);
    }
    out
}

fn png(width: u32, height: u32) -> Vec<u8> {
    png_with(&[ihdr(width, height), png_chunk(b"IDAT", &[0x78, 0x9C]), png_chunk(b"IEND", &[])])
}

fn riff(fourcc: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(fourcc);
    out.extend_from_slice(&u32::try_from(data.len()).expect("a test chunk fits").to_le_bytes());
    out.extend_from_slice(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
    out
}

fn webp_with(chunks: &[Vec<u8>]) -> Vec<u8> {
    let mut body = b"WEBP".to_vec();
    for chunk in chunks {
        body.extend_from_slice(chunk);
    }
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&u32::try_from(body.len()).expect("a test file fits").to_le_bytes());
    out.extend_from_slice(&body);
    out
}

fn vp8(width: u16, height: u16) -> Vec<u8> {
    let mut data = vec![0x50, 0x01, 0x00, 0x9D, 0x01, 0x2A];
    data.extend_from_slice(&width.to_le_bytes());
    data.extend_from_slice(&height.to_le_bytes());
    data.extend_from_slice(&[0x00, 0x00]);
    riff(b"VP8 ", &data)
}

fn webp(width: u16, height: u16) -> Vec<u8> {
    webp_with(&[vp8(width, height)])
}

// ------------------------------------------------------------------ JPEG

#[test]
fn each_format_reads_its_width_and_height() {
    let jpeg = scan(JPEG).expect("the sample JPEG is accepted");
    assert_eq!((jpeg.media_type, jpeg.width, jpeg.height), (MediaType::Jpeg, 2, 2));
    let png = scan(PNG).expect("the sample PNG is accepted");
    assert_eq!((png.media_type, png.width, png.height), (MediaType::Png, 2, 2));
    let webp = scan(WEBP).expect("the sample WebP is accepted");
    assert_eq!((webp.media_type, webp.width, webp.height), (MediaType::Webp, 2, 2));
}

#[test]
fn a_jpeg_with_app1_exif_is_refused() {
    let bytes = jpeg_with(2, 2, &[segment(0xE1, b"Exif\0\0\x01\x02")]);
    assert_eq!(scan(&bytes), Err(ImageError::Metadata("APP1".to_string())));
}

#[test]
fn a_jpeg_with_app1_xmp_is_refused() {
    let bytes = jpeg_with(2, 2, &[segment(0xE1, b"http://ns.adobe.com/xap/1.0/\0")]);
    assert_eq!(scan(&bytes), Err(ImageError::Metadata("APP1".to_string())));
}

#[test]
fn a_jpeg_with_a_comment_is_refused() {
    let bytes = jpeg_with(2, 2, &[segment(0xFE, b"taken at home")]);
    assert_eq!(scan(&bytes), Err(ImageError::Metadata("COM".to_string())));
}

#[test]
fn a_segment_after_a_scan_is_checked() {
    // A progressive JPEG holds segments between its scans, so the walk
    // cannot stop at the first SOS.
    let bytes = jpeg_with(2, 2, &[segment(0xE1, b"Exif\0\0")]);
    assert_eq!(scan(&bytes), Err(ImageError::Metadata("APP1".to_string())));
}

#[test]
fn a_jpeg_with_bytes_after_eoi_is_refused() {
    let mut bytes = jpeg(2, 2);
    bytes.push(0x00);
    assert_eq!(scan(&bytes), Err(ImageError::Metadata("trailing".to_string())));
}

#[test]
fn a_jpeg_with_an_mpf_segment_is_refused() {
    // The Multi-Picture Format points at a second picture, such as a depth
    // map, which carries its own metadata.
    let bytes = jpeg_with(2, 2, &[segment(0xE2, b"MPF\0\x01\x02")]);
    assert_eq!(scan(&bytes), Err(ImageError::Metadata("APP2".to_string())));
}

#[test]
fn a_jfif_with_an_embedded_thumbnail_is_refused() {
    let mut data = b"JFIF\0\x01\x01\x00\x00\x01\x00\x01".to_vec();
    data.extend_from_slice(&[1, 1]);
    let bytes = jpeg_with(2, 2, &[segment(0xE0, &data)]);
    assert_eq!(scan(&bytes), Err(ImageError::Metadata("APP0".to_string())));
}

#[test]
fn a_jfxx_segment_is_refused() {
    let bytes = jpeg_with(2, 2, &[segment(0xE0, b"JFXX\0\x10")]);
    assert_eq!(scan(&bytes), Err(ImageError::Metadata("APP0".to_string())));
}

#[test]
fn an_app14_that_is_not_adobe_is_refused() {
    let bytes = jpeg_with(2, 2, &[segment(0xEE, b"NotAdobeAtAll")]);
    assert_eq!(scan(&bytes), Err(ImageError::Metadata("APP14".to_string())));
}

#[test]
fn a_long_app14_is_refused() {
    let mut data = b"Adobe".to_vec();
    data.extend_from_slice(&[0; 8]);
    let bytes = jpeg_with(2, 2, &[segment(0xEE, &data)]);
    assert_eq!(scan(&bytes), Err(ImageError::Metadata("APP14".to_string())));
}

#[test]
fn an_icc_profile_is_accepted() {
    // A profile is needed to show the colours right. It can hold text tags
    // and the node accepts that on purpose.
    let bytes = jpeg_with(2, 2, &[segment(0xE2, b"ICC_PROFILE\0\x01\x01\0\0")]);
    assert_eq!(scan(&bytes).map(|s| s.media_type), Ok(MediaType::Jpeg));

    let png = png_with(&[
        ihdr(2, 2),
        png_chunk(b"iCCP", b"profile\0\0\x78\x9C"),
        png_chunk(b"IDAT", &[0x78, 0x9C]),
        png_chunk(b"IEND", &[]),
    ]);
    assert_eq!(scan(&png).map(|s| s.media_type), Ok(MediaType::Png));

    let webp = webp_with(&[riff(b"ICCP", b"profile"), vp8(2, 2)]);
    assert_eq!(scan(&webp).map(|s| s.media_type), Ok(MediaType::Webp));
}

#[test]
fn a_jpeg_with_no_end_marker_is_not_an_image() {
    let mut bytes = jpeg(2, 2);
    bytes.truncate(bytes.len() - 2);
    assert_eq!(scan(&bytes), Err(ImageError::NotAnImage));
}

#[test]
fn a_jpeg_with_no_size_is_not_an_image() {
    let mut bytes = vec![0xFF, 0xD8];
    bytes.extend(jfif());
    bytes.extend(sos());
    bytes.extend([0xFF, 0xD9]);
    assert_eq!(scan(&bytes), Err(ImageError::NotAnImage));
}

// ------------------------------------------------------------------- PNG

#[test]
fn a_png_with_each_text_chunk_is_refused() {
    for name in [b"tEXt", b"zTXt", b"iTXt", b"eXIf", b"tIME"] {
        let bytes =
            png_with(&[ihdr(2, 2), png_chunk(name, &[0, 0, 0, 0]), png_chunk(b"IEND", &[])]);
        let expected = String::from_utf8_lossy(name).into_owned();
        assert_eq!(scan(&bytes), Err(ImageError::Metadata(expected.clone())), "{expected}");
    }
}

#[test]
fn a_png_with_bytes_after_iend_is_refused() {
    let mut bytes = png(2, 2);
    bytes.push(0x00);
    assert_eq!(scan(&bytes), Err(ImageError::Metadata("trailing".to_string())));
}

#[test]
fn a_chunk_past_the_end_is_not_an_image() {
    // A chunk header that declares more data than the file holds.
    let mut png = png_with(&[ihdr(2, 2)]);
    png.extend_from_slice(&[0, 0, 0, 64, b'I', b'D', b'A', b'T']);
    png.extend_from_slice(&[0, 0, 0, 0]);
    assert_eq!(scan(&png), Err(ImageError::NotAnImage));

    let mut jpeg = jpeg(2, 2);
    jpeg.truncate(jpeg.len() - 2);
    jpeg.extend([0xFF, 0xDB, 0x7F, 0xFF, 0x00]);
    assert_eq!(scan(&jpeg), Err(ImageError::NotAnImage));
}

#[test]
fn a_png_chunk_length_that_wraps_is_not_an_image() {
    // A length close to `u32::MAX` must not wrap the 32-bit `usize` of the
    // WASM build; both builds answer the same refusal.
    let mut png = png_with(&[ihdr(2, 2)]);
    png.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0xF8, b'I', b'D', b'A', b'T']);
    assert_eq!(scan(&png), Err(ImageError::NotAnImage));
}

#[test]
fn a_png_that_starts_with_another_chunk_is_not_an_image() {
    // `IHDR` must be first: the sides are read from it before any other
    // chunk is used.
    let bytes = png_with(&[png_chunk(b"PLTE", &[0, 0, 0]), ihdr(2, 2), png_chunk(b"IEND", &[])]);
    assert_eq!(scan(&bytes), Err(ImageError::NotAnImage));
}

#[test]
fn a_png_with_no_iend_is_not_an_image() {
    let bytes = png_with(&[ihdr(2, 2), png_chunk(b"IDAT", &[0x78, 0x9C])]);
    assert_eq!(scan(&bytes), Err(ImageError::NotAnImage));
}

// ------------------------------------------------------------------ sides

#[test]
fn a_side_over_the_limit_is_too_large() {
    assert!(scan(&jpeg(4096, 1)).is_ok());
    assert_eq!(scan(&jpeg(4097, 1)), Err(ImageError::TooLarge));
    assert!(scan(&png(4096, 1)).is_ok());
    assert_eq!(scan(&png(1, 4097)), Err(ImageError::TooLarge));
    assert!(scan(&webp(4096, 1)).is_ok());
    assert_eq!(scan(&webp(4097, 1)), Err(ImageError::TooLarge));
}

#[test]
fn the_thumbnail_side_limit_is_512() {
    assert!(scan_thumbnail(&jpeg(512, 512)).is_ok());
    assert_eq!(scan_thumbnail(&jpeg(513, 1)), Err(ImageError::TooLarge));
    assert_eq!(scan_thumbnail(&png(1, 513)), Err(ImageError::TooLarge));
}

// ------------------------------------------------------------------ WebP

#[test]
fn a_webp_with_exif_or_xmp_is_refused() {
    let exif = webp_with(&[vp8(2, 2), riff(b"EXIF", b"Exif\0\0")]);
    assert_eq!(scan(&exif), Err(ImageError::Metadata("EXIF".to_string())));
    let xmp = webp_with(&[vp8(2, 2), riff(b"XMP ", b"<x:xmpmeta/>")]);
    assert_eq!(scan(&xmp), Err(ImageError::Metadata("XMP ".to_string())));
}

#[test]
fn an_animated_webp_is_refused() {
    let bytes =
        webp_with(&[riff(b"VP8X", &[0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0]), riff(b"ANIM", &[0; 6])]);
    assert_eq!(scan(&bytes), Err(ImageError::Metadata("ANIM".to_string())));
}

#[test]
fn a_webp_with_a_wrong_riff_size_is_not_an_image() {
    let mut bytes = webp(2, 2);
    bytes[4] = bytes[4].wrapping_add(1);
    assert_eq!(scan(&bytes), Err(ImageError::NotAnImage));
}

// ---------------------------------------------------------------- neither

#[test]
fn svg_and_gif_are_not_images() {
    assert_eq!(scan(b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>"), Err(ImageError::NotAnImage));
    assert_eq!(scan(b"GIF89a\x02\x00\x02\x00"), Err(ImageError::NotAnImage));
    assert_eq!(scan(&[]), Err(ImageError::NotAnImage));
}

#[test]
fn a_hash_is_sixty_four_lowercase_hex() {
    assert!(is_hash("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"));
    assert!(!is_hash("0123456789ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef"));
    assert!(!is_hash("0123456789abcdef"));
    assert!(!is_hash(""));
}

#[test]
fn each_media_type_spells_its_wire_name() {
    assert_eq!(MediaType::Jpeg.as_str(), "image/jpeg");
    assert_eq!(MediaType::Png.as_str(), "image/png");
    assert_eq!(MediaType::Webp.as_str(), "image/webp");
}

#[test]
fn each_browser_engines_output_passes_the_walk() {
    // The Hub redraws every picked file before it uploads it. These are the
    // bytes two engines wrote for the demo story's photo, after the Hub's own
    // segment filter, so the node's allowed list and the browser's output are
    // proven to meet.
    for (name, bytes) in [
        ("chromium", include_bytes!("tests/engine-chromium.jpg").as_slice()),
        ("webkit", include_bytes!("tests/engine-webkit.jpg").as_slice()),
    ] {
        let scanned = scan(bytes).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(scanned.media_type, MediaType::Jpeg, "{name}");
        assert!(scanned.width > 0 && scanned.height > 0, "{name}");
    }
}
