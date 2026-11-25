//! HTML5 Canvas 2D API subset, Command Recording, and State Model.
//!
//! Conforms to WHATWG Canvas 2D specification subset including state stack (save/restore),
//! 2D affine transforms, path construction, fill/stroke rasterization, and ImageData manipulation.

use crate::rasterizer::SoftwareSurface;
use tulpar_style::Color;

/// 2D Affine Transformation Matrix:
/// | a  c  e |
/// | b  d  f |
/// | 0  0  1 |
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix2D {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

impl Default for Matrix2D {
    fn default() -> Self {
        Self::identity()
    }
}

impl Matrix2D {
    pub fn identity() -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: 0.0,
            f: 0.0,
        }
    }

    pub fn multiply(&self, other: &Matrix2D) -> Matrix2D {
        Matrix2D {
            a: self.a * other.a + self.c * other.b,
            b: self.b * other.a + self.d * other.b,
            c: self.a * other.c + self.c * other.d,
            d: self.b * other.c + self.d * other.d,
            e: self.a * other.e + self.c * other.f + self.e,
            f: self.b * other.e + self.d * other.f + self.f,
        }
    }

    pub fn translate(&mut self, tx: f32, ty: f32) {
        let t = Matrix2D {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: tx,
            f: ty,
        };
        *self = self.multiply(&t);
    }

    pub fn scale(&mut self, sx: f32, sy: f32) {
        let s = Matrix2D {
            a: sx,
            b: 0.0,
            c: 0.0,
            d: sy,
            e: 0.0,
            f: 0.0,
        };
        *self = self.multiply(&s);
    }

    pub fn rotate(&mut self, angle_radians: f32) {
        let cos = angle_radians.cos();
        let sin = angle_radians.sin();
        let r = Matrix2D {
            a: cos,
            b: sin,
            c: -sin,
            d: cos,
            e: 0.0,
            f: 0.0,
        };
        *self = self.multiply(&r);
    }

    pub fn transform_point(&self, x: f32, y: f32) -> (f32, f32) {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }
}

/// Canvas 2D drawing state stored in the save/restore stack.
#[derive(Debug, Clone, PartialEq)]
pub struct CanvasState {
    pub fill_style: Color,
    pub stroke_style: Color,
    pub line_width: f32,
    pub global_alpha: f32,
    pub transform: Matrix2D,
}

impl Default for CanvasState {
    fn default() -> Self {
        Self {
            fill_style: Color::BLACK,
            stroke_style: Color::BLACK,
            line_width: 1.0,
            global_alpha: 1.0,
            transform: Matrix2D::identity(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PathCommand {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    Close,
}

/// W3C ImageData representing an underlying pixel buffer.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageData {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>, // RGBA pixels, 4 bytes per pixel
}

impl ImageData {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            data: vec![0; width * height * 4],
        }
    }
}

/// Implementation of HTMLCanvasElement 2D rendering context.
pub struct CanvasRenderingContext2D {
    surface: SoftwareSurface,
    state: CanvasState,
    state_stack: Vec<CanvasState>,
    current_path: Vec<PathCommand>,
}

impl CanvasRenderingContext2D {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            surface: SoftwareSurface::new(width, height),
            state: CanvasState::default(),
            state_stack: Vec::new(),
            current_path: Vec::new(),
        }
    }

    pub fn width(&self) -> usize {
        self.surface.width
    }

    pub fn height(&self) -> usize {
        self.surface.height
    }

    pub fn surface(&self) -> &SoftwareSurface {
        &self.surface
    }

    pub fn surface_mut(&mut self) -> &mut SoftwareSurface {
        &mut self.surface
    }

    // State Stack
    pub fn save(&mut self) {
        self.state_stack.push(self.state.clone());
    }

    pub fn restore(&mut self) {
        if let Some(prev) = self.state_stack.pop() {
            self.state = prev;
        }
    }

    // Styles & Attributes
    pub fn set_fill_style(&mut self, color: Color) {
        self.state.fill_style = color;
    }

    pub fn fill_style(&self) -> Color {
        self.state.fill_style
    }

    pub fn set_stroke_style(&mut self, color: Color) {
        self.state.stroke_style = color;
    }

    pub fn stroke_style(&self) -> Color {
        self.state.stroke_style
    }

    pub fn set_line_width(&mut self, width: f32) {
        if width > 0.0 && !width.is_nan() && !width.is_infinite() {
            self.state.line_width = width;
        }
    }

    pub fn line_width(&self) -> f32 {
        self.state.line_width
    }

    pub fn set_global_alpha(&mut self, alpha: f32) {
        if (0.0..=1.0).contains(&alpha) {
            self.state.global_alpha = alpha;
        }
    }

    pub fn global_alpha(&self) -> f32 {
        self.state.global_alpha
    }

    // Transformations
    pub fn scale(&mut self, sx: f32, sy: f32) {
        self.state.transform.scale(sx, sy);
    }

    pub fn translate(&mut self, tx: f32, ty: f32) {
        self.state.transform.translate(tx, ty);
    }

    pub fn rotate(&mut self, angle_radians: f32) {
        self.state.transform.rotate(angle_radians);
    }

    pub fn reset_transform(&mut self) {
        self.state.transform = Matrix2D::identity();
    }

    // Direct Rectangles
    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let (x0, y0) = self.state.transform.transform_point(x, y);
        let (x1, y1) = self.state.transform.transform_point(x + w, y + h);

        let min_x = x0.min(x1).max(0.0).floor() as usize;
        let max_x = x0.max(x1).min(self.surface.width as f32).ceil() as usize;
        let min_y = y0.min(y1).max(0.0).floor() as usize;
        let max_y = y0.max(y1).min(self.surface.height as f32).ceil() as usize;

        let alpha = (self.state.fill_style.a as f32 * self.state.global_alpha).round() as u8;
        for py in min_y..max_y {
            for px in min_x..max_x {
                self.surface.blend_pixel(
                    px,
                    py,
                    self.state.fill_style.r,
                    self.state.fill_style.g,
                    self.state.fill_style.b,
                    alpha,
                );
            }
        }
    }

    pub fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let lw = self.state.line_width;
        // Top, bottom, left, right edges
        self.fill_rect(x, y, w, lw);
        self.fill_rect(x, y + h - lw, w, lw);
        self.fill_rect(x, y, lw, h);
        self.fill_rect(x + w - lw, y, lw, h);
    }

    pub fn clear_rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let (x0, y0) = self.state.transform.transform_point(x, y);
        let (x1, y1) = self.state.transform.transform_point(x + w, y + h);

        let min_x = x0.min(x1).max(0.0).floor() as usize;
        let max_x = x0.max(x1).min(self.surface.width as f32).ceil() as usize;
        let min_y = y0.min(y1).max(0.0).floor() as usize;
        let max_y = y0.max(y1).min(self.surface.height as f32).ceil() as usize;

        for py in min_y..max_y {
            for px in min_x..max_x {
                self.surface.set_pixel(px, py, Color::TRANSPARENT);
            }
        }
    }

    // Path Construction
    pub fn begin_path(&mut self) {
        self.current_path.clear();
    }

    pub fn move_to(&mut self, x: f32, y: f32) {
        let (tx, ty) = self.state.transform.transform_point(x, y);
        self.current_path.push(PathCommand::MoveTo(tx, ty));
    }

    pub fn line_to(&mut self, x: f32, y: f32) {
        let (tx, ty) = self.state.transform.transform_point(x, y);
        self.current_path.push(PathCommand::LineTo(tx, ty));
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.move_to(x, y);
        self.line_to(x + w, y);
        self.line_to(x + w, y + h);
        self.line_to(x, y + h);
        self.close_path();
    }

    pub fn arc(&mut self, cx: f32, cy: f32, radius: f32, start_angle: f32, end_angle: f32) {
        let segments = 32;
        let angle_step = (end_angle - start_angle) / segments as f32;
        for i in 0..=segments {
            let angle = start_angle + i as f32 * angle_step;
            let px = cx + radius * angle.cos();
            let py = cy + radius * angle.sin();
            if i == 0 && self.current_path.is_empty() {
                self.move_to(px, py);
            } else {
                self.line_to(px, py);
            }
        }
    }

    pub fn close_path(&mut self) {
        self.current_path.push(PathCommand::Close);
    }

    pub fn stroke(&mut self) {
        let alpha = (self.state.stroke_style.a as f32 * self.state.global_alpha).round() as u8;
        let color = self.state.stroke_style;
        let mut last_pt: Option<(f32, f32)> = None;
        let mut first_pt: Option<(f32, f32)> = None;

        let commands = self.current_path.clone();
        for cmd in &commands {
            match *cmd {
                PathCommand::MoveTo(x, y) => {
                    last_pt = Some((x, y));
                    first_pt = Some((x, y));
                }
                PathCommand::LineTo(x, y) => {
                    if let Some((lx, ly)) = last_pt {
                        self.draw_bresenham_line(lx, ly, x, y, color, alpha);
                    }
                    last_pt = Some((x, y));
                }
                PathCommand::Close => {
                    if let (Some((lx, ly)), Some((fx, fy))) = (last_pt, first_pt) {
                        self.draw_bresenham_line(lx, ly, fx, fy, color, alpha);
                    }
                    last_pt = first_pt;
                }
            }
        }
    }

    pub fn fill(&mut self) {
        // Simple bounding box scanline fill for closed paths
        if self.current_path.is_empty() {
            return;
        }

        let mut points: Vec<(f32, f32)> = Vec::new();
        for cmd in &self.current_path {
            match *cmd {
                PathCommand::MoveTo(x, y) | PathCommand::LineTo(x, y) => points.push((x, y)),
                PathCommand::Close => {}
            }
        }

        if points.len() < 3 {
            return;
        }

        let min_x = points
            .iter()
            .map(|p| p.0)
            .fold(f32::INFINITY, f32::min)
            .max(0.0)
            .floor() as usize;
        let max_x = points
            .iter()
            .map(|p| p.0)
            .fold(f32::NEG_INFINITY, f32::max)
            .min(self.surface.width as f32)
            .ceil() as usize;
        let min_y = points
            .iter()
            .map(|p| p.1)
            .fold(f32::INFINITY, f32::min)
            .max(0.0)
            .floor() as usize;
        let max_y = points
            .iter()
            .map(|p| p.1)
            .fold(f32::NEG_INFINITY, f32::max)
            .min(self.surface.height as f32)
            .ceil() as usize;

        let alpha = (self.state.fill_style.a as f32 * self.state.global_alpha).round() as u8;
        let color = self.state.fill_style;

        // Even-odd rule point-in-polygon fill
        for py in min_y..max_y {
            let y_center = py as f32 + 0.5;
            for px in min_x..max_x {
                let x_center = px as f32 + 0.5;
                if point_in_polygon(x_center, y_center, &points) {
                    self.surface
                        .blend_pixel(px, py, color.r, color.g, color.b, alpha);
                }
            }
        }
    }

    // Pixel Manipulation
    pub fn get_image_data(&self, sx: usize, sy: usize, sw: usize, sh: usize) -> ImageData {
        let mut img = ImageData::new(sw, sh);
        for y in 0..sh {
            let src_y = sy + y;
            if src_y >= self.surface.height {
                continue;
            }
            for x in 0..sw {
                let src_x = sx + x;
                if src_x >= self.surface.width {
                    continue;
                }
                if let Some(col) = self.surface.get_pixel(src_x, src_y) {
                    let dest_idx = (y * sw + x) * 4;
                    img.data[dest_idx] = col.r;
                    img.data[dest_idx + 1] = col.g;
                    img.data[dest_idx + 2] = col.b;
                    img.data[dest_idx + 3] = col.a;
                }
            }
        }
        img
    }

    pub fn put_image_data(&mut self, image_data: &ImageData, dx: usize, dy: usize) {
        for y in 0..image_data.height {
            let target_y = dy + y;
            if target_y >= self.surface.height {
                break;
            }
            for x in 0..image_data.width {
                let target_x = dx + x;
                if target_x >= self.surface.width {
                    break;
                }
                let src_idx = (y * image_data.width + x) * 4;
                let r = image_data.data[src_idx];
                let g = image_data.data[src_idx + 1];
                let b = image_data.data[src_idx + 2];
                let a = image_data.data[src_idx + 3];
                self.surface
                    .set_pixel(target_x, target_y, Color::rgba(r, g, b, a));
            }
        }
    }

    fn draw_bresenham_line(
        &mut self,
        mut x0: f32,
        mut y0: f32,
        x1: f32,
        y1: f32,
        color: Color,
        alpha: u8,
    ) {
        let dx = (x1 - x0).abs();
        let dy = (y1 - y0).abs();
        let sx = if x0 < x1 { 1.0 } else { -1.0 };
        let sy = if y0 < y1 { 1.0 } else { -1.0 };
        let mut err = dx - dy;

        loop {
            let ix = x0.round() as i32;
            let iy = y0.round() as i32;
            if ix >= 0
                && iy >= 0
                && (ix as usize) < self.surface.width
                && (iy as usize) < self.surface.height
            {
                self.surface.blend_pixel(
                    ix as usize,
                    iy as usize,
                    color.r,
                    color.g,
                    color.b,
                    alpha,
                );
            }

            if (x0 - x1).abs() < 1.0 && (y0 - y1).abs() < 1.0 {
                break;
            }

            let e2 = 2.0 * err;
            if e2 > -dy {
                err -= dy;
                x0 += sx;
            }
            if e2 < dx {
                err += dx;
                y0 += sy;
            }
        }
    }
}

fn point_in_polygon(x: f32, y: f32, poly: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];

        let intersect = ((yi > y) != (yj > y)) && (x < (xj - xi) * (y - yi) / (yj - yi) + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}
