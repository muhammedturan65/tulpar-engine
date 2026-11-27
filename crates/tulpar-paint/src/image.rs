//! Image Decode Pipeline, Sniffing, Decompression Bomb Limits, and Format Matrix.
//!
//! Provides image format detection, decompression bomb protection (memory & dimension caps),
//! and safe decoding into RGBA software surfaces.

use crate::color::ColorSpace;
use crate::rasterizer::SoftwareSurface;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tulpar_style::Color;

/// Cooperative decode cancellation token for large image decoders.
#[derive(Debug, Clone, Default)]
pub struct DecodeCancellationToken {
    cancelled: Arc<AtomicBool>,
}

impl DecodeCancellationToken {
    pub fn new() -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

/// ICC Color Profile header metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct IccProfileMetadata {
    pub profile_name: String,
    pub color_space: ColorSpace,
    pub profile_size: usize,
}

/// EXIF Orientation Tag values (1 to 8) per TIFF 6.0 and EXIF 2.3 standards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExifOrientation {
    #[default]
    TopLeft = 1, // Normal (0 deg)
    TopRight = 2,    // Flipped horizontally
    BottomRight = 3, // Rotated 180 deg
    BottomLeft = 4,  // Flipped vertically
    LeftTop = 5,     // Transposed
    RightTop = 6,    // Rotated 90 deg clockwise
    RightBottom = 7, // Transversed
    LeftBottom = 8,  // Rotated 270 deg clockwise
}

impl ExifOrientation {
    pub fn from_u16(val: u16) -> Option<Self> {
        match val {
            1 => Some(Self::TopLeft),
            2 => Some(Self::TopRight),
            3 => Some(Self::BottomRight),
            4 => Some(Self::BottomLeft),
            5 => Some(Self::LeftTop),
            6 => Some(Self::RightTop),
            7 => Some(Self::RightBottom),
            8 => Some(Self::LeftBottom),
            _ => None,
        }
    }
}

/// Parses EXIF orientation metadata from JPEG APP1 or TIFF headers.
pub fn parse_exif_orientation(data: &[u8]) -> Option<ExifOrientation> {
    if data.len() < 14 {
        return None;
    }

    // Check for JPEG container
    if data.starts_with(b"\xff\xd8") {
        let mut idx = 2;
        while idx + 4 <= data.len() {
            if data[idx] != 0xff {
                break;
            }
            let marker = data[idx + 1];
            if marker == 0xda || marker == 0xd9 {
                // Start of scan or end of image
                break;
            }
            let seg_len = u16::from_be_bytes([data[idx + 2], data[idx + 3]]) as usize;
            if marker == 0xe1 && idx + 4 + seg_len <= data.len() {
                // APP1 segment
                let app1_data = &data[idx + 4..idx + 2 + seg_len];
                if app1_data.starts_with(b"Exif\0\0") && app1_data.len() > 14 {
                    let tiff = &app1_data[6..];
                    return parse_tiff_orientation(tiff);
                }
            }
            idx += 2 + seg_len;
        }
    } else {
        // Direct TIFF stream
        return parse_tiff_orientation(data);
    }

    None
}

fn parse_tiff_orientation(tiff: &[u8]) -> Option<ExifOrientation> {
    if tiff.len() < 8 {
        return None;
    }
    let is_little_endian = match &tiff[0..2] {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };

    let read_u16 = |buf: &[u8], offset: usize| -> Option<u16> {
        if offset + 2 <= buf.len() {
            if is_little_endian {
                Some(u16::from_le_bytes([buf[offset], buf[offset + 1]]))
            } else {
                Some(u16::from_be_bytes([buf[offset], buf[offset + 1]]))
            }
        } else {
            None
        }
    };

    let read_u32 = |buf: &[u8], offset: usize| -> Option<u32> {
        if offset + 4 <= buf.len() {
            if is_little_endian {
                Some(u32::from_le_bytes([
                    buf[offset],
                    buf[offset + 1],
                    buf[offset + 2],
                    buf[offset + 3],
                ]))
            } else {
                Some(u32::from_be_bytes([
                    buf[offset],
                    buf[offset + 1],
                    buf[offset + 2],
                    buf[offset + 3],
                ]))
            }
        } else {
            None
        }
    };

    let magic = read_u16(tiff, 2)?;
    if magic != 42 {
        return None;
    }

    let ifd_offset = read_u32(tiff, 4)? as usize;
    if ifd_offset + 2 > tiff.len() {
        return None;
    }

    let num_entries = read_u16(tiff, ifd_offset)? as usize;
    let mut entry_offset = ifd_offset + 2;

    for _ in 0..num_entries {
        if entry_offset + 12 > tiff.len() {
            break;
        }
        let tag = read_u16(tiff, entry_offset)?;
        if tag == 0x0112 {
            // Orientation tag
            let orientation_val = read_u16(tiff, entry_offset + 8)?;
            return ExifOrientation::from_u16(orientation_val);
        }
        entry_offset += 12;
    }

    None
}

/// Applies an EXIF orientation transformation onto a SoftwareSurface.
pub fn apply_exif_orientation(
    surface: &SoftwareSurface,
    orientation: ExifOrientation,
) -> SoftwareSurface {
    let w = surface.width;
    let h = surface.height;

    match orientation {
        ExifOrientation::TopLeft => surface.clone(),
        ExifOrientation::TopRight => {
            // Flip horizontal
            let mut result = SoftwareSurface::new(w, h);
            for y in 0..h {
                for x in 0..w {
                    if let Some(px) = surface.get_pixel(x, y) {
                        result.set_pixel(w - 1 - x, y, px);
                    }
                }
            }
            result
        }
        ExifOrientation::BottomRight => {
            // Rotate 180 deg
            let mut result = SoftwareSurface::new(w, h);
            for y in 0..h {
                for x in 0..w {
                    if let Some(px) = surface.get_pixel(x, y) {
                        result.set_pixel(w - 1 - x, h - 1 - y, px);
                    }
                }
            }
            result
        }
        ExifOrientation::BottomLeft => {
            // Flip vertical
            let mut result = SoftwareSurface::new(w, h);
            for y in 0..h {
                for x in 0..w {
                    if let Some(px) = surface.get_pixel(x, y) {
                        result.set_pixel(x, h - 1 - y, px);
                    }
                }
            }
            result
        }
        ExifOrientation::RightTop => {
            // Rotate 90 deg clockwise
            let mut result = SoftwareSurface::new(h, w);
            for y in 0..h {
                for x in 0..w {
                    if let Some(px) = surface.get_pixel(x, y) {
                        result.set_pixel(h - 1 - y, x, px);
                    }
                }
            }
            result
        }
        ExifOrientation::LeftBottom => {
            // Rotate 270 deg clockwise (90 deg CCW)
            let mut result = SoftwareSurface::new(h, w);
            for y in 0..h {
                for x in 0..w {
                    if let Some(px) = surface.get_pixel(x, y) {
                        result.set_pixel(y, w - 1 - x, px);
                    }
                }
            }
            result
        }
        ExifOrientation::LeftTop => {
            // Transpose (flip along main diagonal)
            let mut result = SoftwareSurface::new(h, w);
            for y in 0..h {
                for x in 0..w {
                    if let Some(px) = surface.get_pixel(x, y) {
                        result.set_pixel(y, x, px);
                    }
                }
            }
            result
        }
        ExifOrientation::RightBottom => {
            // Transverse
            let mut result = SoftwareSurface::new(h, w);
            for y in 0..h {
                for x in 0..w {
                    if let Some(px) = surface.get_pixel(x, y) {
                        result.set_pixel(h - 1 - y, w - 1 - x, px);
                    }
                }
            }
            result
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Png,
    Jpeg,
    Gif,
    WebP,
    Avif,
    Bmp,
    Ppm,
    Svg,
    Unknown,
}

impl ImageFormat {
    pub fn mime_type(&self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Gif => "image/gif",
            Self::WebP => "image/webp",
            Self::Avif => "image/avif",
            Self::Bmp => "image/bmp",
            Self::Ppm => "image/x-portable-pixmap",
            Self::Svg => "image/svg+xml",
            Self::Unknown => "application/octet-stream",
        }
    }

    pub fn extension(&self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Gif => "gif",
            Self::WebP => "webp",
            Self::Avif => "avif",
            Self::Bmp => "bmp",
            Self::Ppm => "ppm",
            Self::Svg => "svg",
            Self::Unknown => "bin",
        }
    }
}

/// Description of format capabilities and license status.
#[derive(Debug, Clone)]
pub struct ImageFormatEntry {
    pub format: ImageFormat,
    pub mime_type: &'static str,
    pub supports_alpha: bool,
    pub supports_animation: bool,
    pub decoder_status: &'static str,
    pub license_notes: &'static str,
}

pub struct ImageFormatMatrix;

impl ImageFormatMatrix {
    pub fn entries() -> Vec<ImageFormatEntry> {
        vec![
            ImageFormatEntry {
                format: ImageFormat::Png,
                mime_type: "image/png",
                supports_alpha: true,
                supports_animation: false,
                decoder_status:
                    "Standard WHATWG baseline, header sniffer and dimension validator active",
                license_notes: "Open W3C / ISO/IEC standard; royalty-free",
            },
            ImageFormatEntry {
                format: ImageFormat::Jpeg,
                mime_type: "image/jpeg",
                supports_alpha: false,
                supports_animation: false,
                decoder_status: "JFIF/EXIF header sniffer active",
                license_notes: "ISO/IEC 10918-1; core baseline patents expired",
            },
            ImageFormatEntry {
                format: ImageFormat::Gif,
                mime_type: "image/gif",
                supports_alpha: true,
                supports_animation: true,
                decoder_status: "GIF87a/GIF89a sniffer active",
                license_notes: "Compuserve standard; LZW patents expired worldwide",
            },
            ImageFormatEntry {
                format: ImageFormat::WebP,
                mime_type: "image/webp",
                supports_alpha: true,
                supports_animation: true,
                decoder_status: "RIFF/WEBP header sniffer active",
                license_notes: "Google royalty-free specification",
            },
            ImageFormatEntry {
                format: ImageFormat::Avif,
                mime_type: "image/avif",
                supports_alpha: true,
                supports_animation: true,
                decoder_status: "ISO/IEC 23000-22 ftyp avif box sniffer active",
                license_notes: "AOMedia royalty-free specification",
            },
            ImageFormatEntry {
                format: ImageFormat::Bmp,
                mime_type: "image/bmp",
                supports_alpha: true,
                supports_animation: false,
                decoder_status: "Fully implemented 24-bit RGB and 32-bit RGBA software decoder",
                license_notes: "Public Microsoft specification; unencumbered",
            },
            ImageFormatEntry {
                format: ImageFormat::Ppm,
                mime_type: "image/x-portable-pixmap",
                supports_alpha: false,
                supports_animation: false,
                decoder_status: "Fully implemented P6 binary and P3 ASCII decoder",
                license_notes: "Netpbm format; public domain",
            },
            ImageFormatEntry {
                format: ImageFormat::Svg,
                mime_type: "image/svg+xml",
                supports_alpha: true,
                supports_animation: false,
                decoder_status:
                    "Safe SVG vector subset parser active with script execution blocked",
                license_notes: "W3C Recommendation; royalty-free",
            },
        ]
    }
}

/// Resource and security limits to prevent Decompression Bombs (Zip bombs for images).
#[derive(Debug, Clone, Copy)]
pub struct ImageSecurityLimits {
    pub max_width: usize,
    pub max_height: usize,
    pub max_decoded_bytes: usize,
    pub max_compression_ratio: usize,
}

impl Default for ImageSecurityLimits {
    fn default() -> Self {
        Self {
            max_width: 16384,
            max_height: 16384,
            max_decoded_bytes: 64 * 1024 * 1024, // 64 MB maximum uncompressed buffer per image
            max_compression_ratio: 250,          // Reject if uncompressed/compressed ratio > 250
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageDecodeError {
    CorruptedHeader(String),
    DimensionLimitExceeded {
        width: usize,
        height: usize,
        max: usize,
    },
    MemoryCapExceeded {
        requested_bytes: usize,
        max_bytes: usize,
    },
    DecompressionBombDetected {
        ratio: usize,
        max_ratio: usize,
    },
    UnsupportedFormat(String),
    TruncatedData,
}

impl fmt::Display for ImageDecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CorruptedHeader(s) => write!(f, "Corrupted image header: {}", s),
            Self::DimensionLimitExceeded { width, height, max } => {
                write!(
                    f,
                    "Image dimensions {}x{} exceed maximum limit {}px",
                    width, height, max
                )
            }
            Self::MemoryCapExceeded {
                requested_bytes,
                max_bytes,
            } => {
                write!(
                    f,
                    "Decoded buffer size {} bytes exceeds memory cap {} bytes",
                    requested_bytes, max_bytes
                )
            }
            Self::DecompressionBombDetected { ratio, max_ratio } => {
                write!(
                    f,
                    "Decompression bomb detected: expansion ratio {}:1 exceeds threshold {}:1",
                    ratio, max_ratio
                )
            }
            Self::UnsupportedFormat(s) => write!(f, "Unsupported image format: {}", s),
            Self::TruncatedData => write!(f, "Unexpected end of image data"),
        }
    }
}

impl std::error::Error for ImageDecodeError {}

/// Sniffs content type and magic bytes from a byte buffer according to WHATWG MIME Sniffing standard.
pub fn sniff_image_format(data: &[u8]) -> ImageFormat {
    if data.len() >= 8 && &data[0..8] == b"\x89PNG\r\n\x1a\n" {
        return ImageFormat::Png;
    }
    if data.len() >= 3 && &data[0..3] == b"\xff\xd8\xff" {
        return ImageFormat::Jpeg;
    }
    if data.len() >= 6 && (&data[0..6] == b"GIF87a" || &data[0..6] == b"GIF89a") {
        return ImageFormat::Gif;
    }
    if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        return ImageFormat::WebP;
    }
    if data.len() >= 12
        && &data[4..8] == b"ftyp"
        && (&data[8..12] == b"avif" || &data[8..12] == b"avis")
    {
        return ImageFormat::Avif;
    }
    if data.len() >= 2 && &data[0..2] == b"BM" {
        return ImageFormat::Bmp;
    }
    if data.len() >= 2 && (&data[0..2] == b"P6" || &data[0..2] == b"P3") {
        return ImageFormat::Ppm;
    }
    let trimmed = data
        .iter()
        .take(256)
        .map(|&b| b as char)
        .collect::<String>();
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("<svg") || (lower.contains("<?xml") && lower.contains("<svg")) {
        return ImageFormat::Svg;
    }
    ImageFormat::Unknown
}

/// Decodes image data into a SoftwareSurface with strict dimension and decompression bomb enforcement.
pub fn decode_image(
    data: &[u8],
    limits: &ImageSecurityLimits,
) -> Result<SoftwareSurface, ImageDecodeError> {
    if data.is_empty() {
        return Err(ImageDecodeError::TruncatedData);
    }

    let format = sniff_image_format(data);
    match format {
        ImageFormat::Bmp => decode_bmp(data, limits),
        ImageFormat::Ppm => decode_ppm(data, limits),
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP => {
            decode_with_image_crate(data, format, limits)
        }
        ImageFormat::Svg => Err(ImageDecodeError::UnsupportedFormat(
            "SVG requires vector rasterizer pipeline (use SvgDocument::render)".to_string(),
        )),
        ImageFormat::Unknown => Err(ImageDecodeError::UnsupportedFormat(
            "Unknown image magic bytes".to_string(),
        )),
        other => Err(ImageDecodeError::UnsupportedFormat(format!(
            "Decoder for {:?} is pending hardware/platform codec delegation",
            other
        ))),
    }
}

/// Decodes real PNG, JPEG, and WebP images into RGBA SoftwareSurfaces using the image crate.
fn decode_with_image_crate(
    data: &[u8],
    format: ImageFormat,
    limits: &ImageSecurityLimits,
) -> Result<SoftwareSurface, ImageDecodeError> {
    let img_format = match format {
        ImageFormat::Png => image::ImageFormat::Png,
        ImageFormat::Jpeg => image::ImageFormat::Jpeg,
        ImageFormat::WebP => image::ImageFormat::WebP,
        _ => {
            return Err(ImageDecodeError::UnsupportedFormat(
                "Not handled by image crate".into(),
            ))
        }
    };

    let reader = image::ImageReader::with_format(std::io::Cursor::new(data), img_format);
    let dimensions = reader.into_dimensions().map_err(|e| {
        ImageDecodeError::CorruptedHeader(format!("Failed to read image dimensions: {e}"))
    })?;

    let width = dimensions.0 as usize;
    let height = dimensions.1 as usize;
    validate_security_limits(width, height, data.len(), limits)?;

    let dynamic_img = image::load_from_memory_with_format(data, img_format).map_err(|e| {
        ImageDecodeError::CorruptedHeader(format!("Failed to decode image data: {e}"))
    })?;

    let rgba = dynamic_img.to_rgba8();
    let raw_pixels = rgba.into_raw();

    let mut surface = SoftwareSurface::new(width, height);
    surface.pixels = raw_pixels;
    Ok(surface)
}

/// Full decoder for Windows Bitmap (BMP) 24-bit and 32-bit images.
fn decode_bmp(
    data: &[u8],
    limits: &ImageSecurityLimits,
) -> Result<SoftwareSurface, ImageDecodeError> {
    if data.len() < 54 {
        return Err(ImageDecodeError::TruncatedData);
    }
    if &data[0..2] != b"BM" {
        return Err(ImageDecodeError::CorruptedHeader(
            "Invalid BMP magic bytes".to_string(),
        ));
    }

    let pixel_offset = u32::from_le_bytes([data[10], data[11], data[12], data[13]]) as usize;
    let dib_header_size = u32::from_le_bytes([data[14], data[15], data[16], data[17]]) as usize;
    if dib_header_size < 40 {
        return Err(ImageDecodeError::CorruptedHeader(
            "Unsupported DIB header size".to_string(),
        ));
    }

    let width_i32 = i32::from_le_bytes([data[18], data[19], data[20], data[21]]);
    let height_i32 = i32::from_le_bytes([data[22], data[23], data[24], data[25]]);
    if width_i32 <= 0 || height_i32 == 0 {
        return Err(ImageDecodeError::CorruptedHeader(
            "Invalid BMP dimensions".to_string(),
        ));
    }

    let width = width_i32 as usize;
    let height = height_i32.unsigned_abs() as usize;
    let top_down = height_i32 < 0;

    validate_security_limits(width, height, data.len(), limits)?;

    let bpp = u16::from_le_bytes([data[28], data[29]]);
    let compression = u32::from_le_bytes([data[30], data[31], data[32], data[33]]);
    if compression != 0 {
        return Err(ImageDecodeError::UnsupportedFormat(
            "Compressed BMP is not supported (BI_RGB only)".to_string(),
        ));
    }

    if bpp != 24 && bpp != 32 {
        return Err(ImageDecodeError::UnsupportedFormat(format!(
            "BMP bit depth {} is not supported (24/32 bpp only)",
            bpp
        )));
    }

    let bytes_per_pixel = (bpp / 8) as usize;
    let row_stride = (width * bytes_per_pixel + 3) & !3; // Rows are 4-byte aligned in BMP

    let mut surface = SoftwareSurface::new(width, height);
    let mut current_offset = pixel_offset;

    for y in 0..height {
        let dest_y = if top_down { y } else { height - 1 - y };
        if current_offset + width * bytes_per_pixel > data.len() {
            return Err(ImageDecodeError::TruncatedData);
        }

        for x in 0..width {
            let px_offset = current_offset + x * bytes_per_pixel;
            let b = data[px_offset];
            let g = data[px_offset + 1];
            let r = data[px_offset + 2];
            let a = if bytes_per_pixel == 4 {
                data[px_offset + 3]
            } else {
                255
            };

            surface.set_pixel(x, dest_y, Color::rgba(r, g, b, a));
        }

        current_offset += row_stride;
    }

    Ok(surface)
}

/// Full decoder for Netpbm PPM (P6 binary and P3 ASCII).
fn decode_ppm(
    data: &[u8],
    limits: &ImageSecurityLimits,
) -> Result<SoftwareSurface, ImageDecodeError> {
    if data.len() < 3 {
        return Err(ImageDecodeError::TruncatedData);
    }

    let is_binary = data[0..2] == *b"P6";
    let is_ascii = data[0..2] == *b"P3";
    if !is_binary && !is_ascii {
        return Err(ImageDecodeError::CorruptedHeader(
            "Not a PPM image".to_string(),
        ));
    }

    // Tokenize whitespace separated header tokens
    let mut idx = 2;
    let mut tokens: Vec<String> = Vec::new();

    while tokens.len() < 3 && idx < data.len() {
        // Skip whitespace and comments
        while idx < data.len() && data[idx].is_ascii_whitespace() {
            idx += 1;
        }
        if idx < data.len() && data[idx] == b'#' {
            // comment line
            while idx < data.len() && data[idx] != b'\n' {
                idx += 1;
            }
            continue;
        }
        if idx >= data.len() {
            break;
        }

        let start = idx;
        while idx < data.len() && !data[idx].is_ascii_whitespace() {
            idx += 1;
        }
        let tok = String::from_utf8_lossy(&data[start..idx]).to_string();
        tokens.push(tok);
    }

    if tokens.len() < 3 {
        return Err(ImageDecodeError::CorruptedHeader(
            "Malformed PPM header tokens".to_string(),
        ));
    }

    let width: usize = tokens[0]
        .parse()
        .map_err(|_| ImageDecodeError::CorruptedHeader("Invalid PPM width".to_string()))?;
    let height: usize = tokens[1]
        .parse()
        .map_err(|_| ImageDecodeError::CorruptedHeader("Invalid PPM height".to_string()))?;
    let maxval: usize = tokens[2]
        .parse()
        .map_err(|_| ImageDecodeError::CorruptedHeader("Invalid PPM maxval".to_string()))?;

    if maxval == 0 || maxval > 255 {
        return Err(ImageDecodeError::UnsupportedFormat(
            "PPM with maxval != 255 is not supported".to_string(),
        ));
    }

    validate_security_limits(width, height, data.len(), limits)?;

    // Skip single trailing whitespace after header in binary mode
    if idx < data.len() && data[idx].is_ascii_whitespace() {
        idx += 1;
    }

    let mut surface = SoftwareSurface::new(width, height);

    if is_binary {
        let expected_bytes = width * height * 3;
        if data.len() - idx < expected_bytes {
            return Err(ImageDecodeError::TruncatedData);
        }

        let mut data_idx = idx;
        for y in 0..height {
            for x in 0..width {
                let r = data[data_idx];
                let g = data[data_idx + 1];
                let b = data[data_idx + 2];
                data_idx += 3;
                surface.set_pixel(x, y, Color::rgb(r, g, b));
            }
        }
    } else {
        // P3 ASCII parsing
        let remainder = String::from_utf8_lossy(&data[idx..]);
        let mut numbers = remainder.split_whitespace();
        for y in 0..height {
            for x in 0..width {
                let r: u8 = numbers.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                let g: u8 = numbers.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                let b: u8 = numbers.next().and_then(|s| s.parse().ok()).unwrap_or(0);
                surface.set_pixel(x, y, Color::rgb(r, g, b));
            }
        }
    }

    Ok(surface)
}

fn validate_security_limits(
    width: usize,
    height: usize,
    compressed_bytes_len: usize,
    limits: &ImageSecurityLimits,
) -> Result<(), ImageDecodeError> {
    if width > limits.max_width || height > limits.max_height {
        return Err(ImageDecodeError::DimensionLimitExceeded {
            width,
            height,
            max: limits.max_width.max(limits.max_height),
        });
    }

    let requested_bytes = width.saturating_mul(height).saturating_mul(4);
    if requested_bytes > limits.max_decoded_bytes {
        return Err(ImageDecodeError::MemoryCapExceeded {
            requested_bytes,
            max_bytes: limits.max_decoded_bytes,
        });
    }

    if let Some(expansion_ratio) = requested_bytes.checked_div(compressed_bytes_len) {
        if expansion_ratio > limits.max_compression_ratio {
            return Err(ImageDecodeError::DecompressionBombDetected {
                ratio: expansion_ratio,
                max_ratio: limits.max_compression_ratio,
            });
        }
    }

    Ok(())
}
