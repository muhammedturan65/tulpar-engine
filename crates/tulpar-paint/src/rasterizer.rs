//! 2D Software Rasterizer and image exporter for testing, CI, and golden screenshot validation.

use crate::display_list::{DisplayItem, DisplayList};
use std::fs::File;
use std::io::{self, Write};
use tulpar_core::Rect;
use tulpar_layout::EdgeDimensions;
use tulpar_style::Color;

/// Result of visual golden comparison between two rendered surfaces.
#[derive(Debug, Clone, PartialEq)]
pub struct VisualDiffResult {
    pub total_pixels: usize,
    pub mismatched_pixels: usize,
    pub diff_percentage: f32,
    pub is_identical: bool,
}

/// 32-bit RGBA software rendering surface.
#[derive(Debug, Clone, PartialEq)]
pub struct SoftwareSurface {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>, // RGBA format, 4 bytes per pixel
}

impl SoftwareSurface {
    /// Creates a new surface initialized to transparent black (0, 0, 0, 0).
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; width * height * 4],
        }
    }

    /// Fills the entire surface with a solid color.
    pub fn clear(&mut self, color: Color) {
        for chunk in self.pixels.as_chunks_mut::<4>().0 {
            chunk[0] = color.r;
            chunk[1] = color.g;
            chunk[2] = color.b;
            chunk[3] = color.a;
        }
    }

    /// Returns pixel at (x, y) as (r, g, b, a).
    pub fn get_pixel(&self, x: usize, y: usize) -> Option<Color> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let idx = (y * self.width + x) * 4;
        Some(Color::rgba(
            self.pixels[idx],
            self.pixels[idx + 1],
            self.pixels[idx + 2],
            self.pixels[idx + 3],
        ))
    }

    /// Sets the pixel at (x, y) unconditionally (without blending).
    pub fn set_pixel(&mut self, x: usize, y: usize, color: Color) {
        if x >= self.width || y >= self.height {
            return;
        }
        let idx = (y * self.width + x) * 4;
        self.pixels[idx] = color.r;
        self.pixels[idx + 1] = color.g;
        self.pixels[idx + 2] = color.b;
        self.pixels[idx + 3] = color.a;
    }

    /// Blends a pixel using standard Porter-Duff source-over alpha blending.
    pub fn blend_pixel(&mut self, x: usize, y: usize, r: u8, g: u8, b: u8, a: u8) {
        if x >= self.width || y >= self.height || a == 0 {
            return;
        }
        let idx = (y * self.width + x) * 4;
        if a == 255 {
            self.pixels[idx] = r;
            self.pixels[idx + 1] = g;
            self.pixels[idx + 2] = b;
            self.pixels[idx + 3] = a;
            return;
        }

        let sa = a as f32 / 255.0;
        let da = self.pixels[idx + 3] as f32 / 255.0;
        let out_a = sa + da * (1.0 - sa);

        if out_a > 0.0 {
            let sr = r as f32;
            let sg = g as f32;
            let sb = b as f32;
            let dr = self.pixels[idx] as f32;
            let dg = self.pixels[idx + 1] as f32;
            let db = self.pixels[idx + 2] as f32;

            self.pixels[idx] = ((sr * sa + dr * da * (1.0 - sa)) / out_a).round() as u8;
            self.pixels[idx + 1] = ((sg * sa + dg * da * (1.0 - sa)) / out_a).round() as u8;
            self.pixels[idx + 2] = ((sb * sa + db * da * (1.0 - sa)) / out_a).round() as u8;
            self.pixels[idx + 3] = (out_a * 255.0).round() as u8;
        }
    }

    /// Rasterizes an entire DisplayList onto this surface.
    pub fn rasterize(&mut self, list: &DisplayList) {
        let mut clip_stack: Vec<Rect<f32>> = Vec::new();
        let mut opacity_stack: Vec<f32> = vec![1.0];

        for item in list.items() {
            let current_opacity = *opacity_stack.last().unwrap_or(&1.0);
            let current_clip = clip_stack.last().copied();

            match item {
                DisplayItem::FillRect { rect, color } => {
                    self.fill_rect(*rect, *color, current_clip, current_opacity);
                }
                DisplayItem::DrawBorder {
                    rect,
                    widths,
                    color,
                } => {
                    self.draw_border(*rect, *widths, *color, current_clip, current_opacity);
                }
                DisplayItem::DrawText {
                    rect,
                    text,
                    font_size,
                    color,
                } => {
                    self.draw_text(
                        *rect,
                        text,
                        *font_size,
                        *color,
                        current_clip,
                        current_opacity,
                    );
                }
                DisplayItem::PushClip { rect } => {
                    let combined_clip = match clip_stack.last() {
                        Some(prev) => intersect_rects(prev, rect),
                        None => *rect,
                    };
                    clip_stack.push(combined_clip);
                }
                DisplayItem::PopClip => {
                    clip_stack.pop();
                }
                DisplayItem::PushOpacity { opacity } => {
                    let cumulative = current_opacity * opacity.clamp(0.0, 1.0);
                    opacity_stack.push(cumulative);
                }
                DisplayItem::PopOpacity => {
                    if opacity_stack.len() > 1 {
                        opacity_stack.pop();
                    }
                }
            }
        }
    }

    /// Fills a rectangle with clipping and opacity modulation.
    pub fn fill_rect(
        &mut self,
        rect: Rect<f32>,
        color: Color,
        clip: Option<Rect<f32>>,
        opacity: f32,
    ) {
        let (min_x, max_x, min_y, max_y) = self.compute_clamped_bounds(rect, clip);
        let eff_alpha = ((color.a as f32) * opacity).round() as u8;
        if eff_alpha == 0 {
            return;
        }

        // Fast-path: Opaque rectangle fill without per-pixel blending
        if eff_alpha == 255 {
            let pixel = [color.r, color.g, color.b, 255];
            for y in min_y..max_y {
                let row_start = (y * self.width + min_x) * 4;
                let row_end = (y * self.width + max_x) * 4;
                let slice = &mut self.pixels[row_start..row_end];
                for chunk in slice.as_chunks_mut::<4>().0 {
                    chunk.copy_from_slice(&pixel);
                }
            }
            return;
        }

        for y in min_y..max_y {
            for x in min_x..max_x {
                self.blend_pixel(x, y, color.r, color.g, color.b, eff_alpha);
            }
        }
    }

    /// Draws four borders around a rectangle.
    pub fn draw_border(
        &mut self,
        rect: Rect<f32>,
        widths: EdgeDimensions,
        color: Color,
        clip: Option<Rect<f32>>,
        opacity: f32,
    ) {
        // Top border
        if widths.top > 0.0 {
            let top_rect = Rect::new(
                rect.origin,
                tulpar_core::Size::new(rect.size.width, widths.top),
            );
            self.fill_rect(top_rect, color, clip, opacity);
        }
        // Bottom border
        if widths.bottom > 0.0 {
            let bottom_rect = Rect::new(
                tulpar_core::Point::new(
                    rect.origin.x,
                    rect.origin.y + rect.size.height - widths.bottom,
                ),
                tulpar_core::Size::new(rect.size.width, widths.bottom),
            );
            self.fill_rect(bottom_rect, color, clip, opacity);
        }
        // Left border
        if widths.left > 0.0 {
            let left_rect = Rect::new(
                rect.origin,
                tulpar_core::Size::new(widths.left, rect.size.height),
            );
            self.fill_rect(left_rect, color, clip, opacity);
        }
        // Right border
        if widths.right > 0.0 {
            let right_rect = Rect::new(
                tulpar_core::Point::new(
                    rect.origin.x + rect.size.width - widths.right,
                    rect.origin.y,
                ),
                tulpar_core::Size::new(widths.right, rect.size.height),
            );
            self.fill_rect(right_rect, color, clip, opacity);
        }
    }

    /// Draws legible rasterized text using a deterministic 5x7 font matrix.
    pub fn draw_text(
        &mut self,
        rect: Rect<f32>,
        text: &str,
        font_size: f32,
        color: Color,
        clip: Option<Rect<f32>>,
        opacity: f32,
    ) {
        let scale = (font_size / 10.0).max(1.0);
        let mut cur_x = rect.origin.x;
        let cur_y = rect.origin.y;

        for ch in text.chars() {
            if ch == ' ' {
                cur_x += 4.0 * scale;
                continue;
            }

            let glyph_bits = get_glyph_bitmap(ch);
            for (row, bits) in glyph_bits.iter().enumerate() {
                for col in 0..5 {
                    if (bits & (1 << (4 - col))) != 0 {
                        let px = cur_x + col as f32 * scale;
                        let py = cur_y + row as f32 * scale;
                        let pixel_rect = Rect::new(
                            tulpar_core::Point::new(px, py),
                            tulpar_core::Size::new(scale, scale),
                        );
                        self.fill_rect(pixel_rect, color, clip, opacity);
                    }
                }
            }
            cur_x += 6.0 * scale;
        }
    }

    fn compute_clamped_bounds(
        &self,
        rect: Rect<f32>,
        clip: Option<Rect<f32>>,
    ) -> (usize, usize, usize, usize) {
        let r = match clip {
            Some(c) => match intersect_rects(&rect, &c) {
                r if r.size.width > 0.0 && r.size.height > 0.0 => r,
                _ => return (0, 0, 0, 0),
            },
            None => rect,
        };

        let min_x = (r.origin.x.floor() as isize).clamp(0, self.width as isize) as usize;
        let max_x =
            ((r.origin.x + r.size.width).ceil() as isize).clamp(0, self.width as isize) as usize;
        let min_y = (r.origin.y.floor() as isize).clamp(0, self.height as isize) as usize;
        let max_y =
            ((r.origin.y + r.size.height).ceil() as isize).clamp(0, self.height as isize) as usize;

        (min_x, max_x, min_y, max_y)
    }

    /// Exports surface as raw binary PPM (P6) bytes.
    pub fn to_ppm(&self) -> Vec<u8> {
        let header = format!("P6\n{} {}\n255\n", self.width, self.height);
        let mut bytes = Vec::with_capacity(header.len() + self.width * self.height * 3);
        bytes.extend_from_slice(header.as_bytes());

        for chunk in self.pixels.as_chunks::<4>().0 {
            bytes.push(chunk[0]); // R
            bytes.push(chunk[1]); // G
            bytes.push(chunk[2]); // B
        }
        bytes
    }

    /// Saves surface to a PPM file at the specified path.
    pub fn save_ppm(&self, path: &str) -> io::Result<()> {
        let mut file = File::create(path)?;
        file.write_all(&self.to_ppm())?;
        Ok(())
    }

    /// Compares two surfaces pixel-by-pixel with an optional per-channel diff tolerance.
    pub fn diff(&self, other: &Self, tolerance: u8) -> VisualDiffResult {
        if self.width != other.width || self.height != other.height {
            let total = self.width * self.height;
            return VisualDiffResult {
                total_pixels: total,
                mismatched_pixels: total,
                diff_percentage: 100.0,
                is_identical: false,
            };
        }

        let total_pixels = self.width * self.height;
        if total_pixels == 0 {
            return VisualDiffResult {
                total_pixels: 0,
                mismatched_pixels: 0,
                diff_percentage: 0.0,
                is_identical: true,
            };
        }

        let mut mismatched = 0;

        for (p1, p2) in self
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .zip(other.pixels.as_chunks::<4>().0.iter())
        {
            let dr = (p1[0] as i16 - p2[0] as i16).unsigned_abs() as u8;
            let dg = (p1[1] as i16 - p2[1] as i16).unsigned_abs() as u8;
            let db = (p1[2] as i16 - p2[2] as i16).unsigned_abs() as u8;
            let da = (p1[3] as i16 - p2[3] as i16).unsigned_abs() as u8;

            if dr > tolerance || dg > tolerance || db > tolerance || da > tolerance {
                mismatched += 1;
            }
        }

        let diff_percentage = (mismatched as f32 / total_pixels as f32) * 100.0;
        VisualDiffResult {
            total_pixels,
            mismatched_pixels: mismatched,
            diff_percentage,
            is_identical: mismatched == 0,
        }
    }
}

fn intersect_rects(a: &Rect<f32>, b: &Rect<f32>) -> Rect<f32> {
    let x1 = a.origin.x.max(b.origin.x);
    let y1 = a.origin.y.max(b.origin.y);
    let x2 = (a.origin.x + a.size.width).min(b.origin.x + b.size.width);
    let y2 = (a.origin.y + a.size.height).min(b.origin.y + b.size.height);

    if x2 > x1 && y2 > y1 {
        Rect::new(
            tulpar_core::Point::new(x1, y1),
            tulpar_core::Size::new(x2 - x1, y2 - y1),
        )
    } else {
        Rect::new(
            tulpar_core::Point::new(0.0, 0.0),
            tulpar_core::Size::new(0.0, 0.0),
        )
    }
}

/// 5x7 bitmap representation for ASCII and Turkish glyphs.
pub(crate) fn get_glyph_bitmap(ch: char) -> [u8; 7] {
    match ch {
        // Turkish characters
        'Ç' | 'ç' => [0x0E, 0x11, 0x10, 0x10, 0x11, 0x0E, 0x04],
        'Ğ' | 'ğ' => [0x0A, 0x00, 0x0E, 0x11, 0x13, 0x11, 0x0F],
        'İ' | 'i' => [0x04, 0x00, 0x0C, 0x04, 0x04, 0x04, 0x0E],
        'I' | 'ı' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'Ö' | 'ö' => [0x0A, 0x00, 0x0E, 0x11, 0x11, 0x11, 0x0E],
        'Ş' | 'ş' => [0x0E, 0x11, 0x10, 0x0E, 0x01, 0x0E, 0x04],
        'Ü' | 'ü' => [0x0A, 0x00, 0x11, 0x11, 0x11, 0x11, 0x0E],

        // Digits
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1E, 0x01, 0x01, 0x0E, 0x01, 0x01, 0x1E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],

        // Punctuation and Web Symbols
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        ':' => [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x0C, 0x00],
        '/' => [0x01, 0x02, 0x04, 0x08, 0x10, 0x00, 0x00],
        '\\' => [0x10, 0x08, 0x04, 0x02, 0x01, 0x00, 0x00],
        '\'' | '’' | '`' => [0x0C, 0x0C, 0x08, 0x04, 0x00, 0x00, 0x00],
        '"' => [0x14, 0x14, 0x14, 0x00, 0x00, 0x00, 0x00],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1F],
        '%' => [0x19, 0x19, 0x02, 0x04, 0x08, 0x13, 0x13],
        '?' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x00, 0x04],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C, 0x08],
        ';' => [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x0C, 0x08],
        '=' => [0x00, 0x1F, 0x00, 0x00, 0x1F, 0x00, 0x00],
        '+' => [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00],
        '<' => [0x02, 0x04, 0x08, 0x10, 0x08, 0x04, 0x02],
        '>' => [0x08, 0x04, 0x02, 0x01, 0x02, 0x04, 0x08],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        '[' => [0x0E, 0x08, 0x08, 0x08, 0x08, 0x08, 0x0E],
        ']' => [0x0E, 0x02, 0x02, 0x02, 0x02, 0x02, 0x0E],
        '{' => [0x02, 0x04, 0x04, 0x08, 0x04, 0x04, 0x02],
        '}' => [0x08, 0x04, 0x04, 0x02, 0x04, 0x04, 0x08],
        '&' => [0x08, 0x14, 0x14, 0x08, 0x15, 0x12, 0x0D],
        '*' => [0x00, 0x15, 0x0E, 0x1F, 0x0E, 0x15, 0x00],
        '#' => [0x0A, 0x0A, 0x1F, 0x0A, 0x1F, 0x0A, 0x0A],
        '@' => [0x0E, 0x11, 0x17, 0x15, 0x17, 0x10, 0x0F],
        '|' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        '~' => [0x00, 0x0D, 0x16, 0x00, 0x00, 0x00, 0x00],
        '^' => [0x04, 0x0A, 0x11, 0x00, 0x00, 0x00, 0x00],
        ' ' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],

        // Latin Alphabet (case-insensitive)
        other => match other.to_ascii_uppercase() {
            'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
            'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
            'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
            'D' => [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E],
            'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
            'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
            'G' => [0x0E, 0x11, 0x10, 0x13, 0x11, 0x11, 0x0F],
            'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
            'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
            'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
            'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
            'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
            'M' => [0x11, 0x1B, 0x15, 0x11, 0x11, 0x11, 0x11],
            'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
            'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
            'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
            'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x09, 0x16],
            'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
            'S' => [0x0E, 0x11, 0x10, 0x0E, 0x01, 0x11, 0x0E],
            'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
            'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
            'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
            'W' => [0x11, 0x11, 0x11, 0x11, 0x15, 0x15, 0x0A],
            'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
            'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
            'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
            _ => [0x00, 0x0E, 0x0A, 0x0E, 0x00, 0x00, 0x00], // Small square placeholder for unrecognized
        },
    }
}
