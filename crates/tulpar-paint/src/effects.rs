//! CSS 3D Transforms, Blending, and Filter Effects for GPU Compositing (M025).
//!
//! Provides 4x4 matrix mathematics for 3D transforms, perspective projection,
//! blend modes, and CSS filter effects with hardware pipeline compatibility.

use tulpar_core::Point;

/// 4x4 Transformation Matrix in column-major order:
/// | m00 m10 m20 m30 |
/// | m01 m11 m21 m31 |
/// | m02 m12 m22 m32 |
/// | m03 m13 m23 m33 |
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix4x4 {
    pub m: [f32; 16],
}

impl Default for Matrix4x4 {
    fn default() -> Self {
        Self::identity()
    }
}

impl Matrix4x4 {
    /// Creates a 4x4 identity matrix.
    pub fn identity() -> Self {
        Self {
            m: [
                1.0, 0.0, 0.0, 0.0, // col 0
                0.0, 1.0, 0.0, 0.0, // col 1
                0.0, 0.0, 1.0, 0.0, // col 2
                0.0, 0.0, 0.0, 1.0, // col 3
            ],
        }
    }

    /// Multiplies this matrix by another 4x4 matrix: result = self * other.
    pub fn multiply(&self, rhs: &Matrix4x4) -> Matrix4x4 {
        let mut out = [0.0f32; 16];
        for col in 0..4 {
            for row in 0..4 {
                out[col * 4 + row] = self.m[row] * rhs.m[col * 4]
                    + self.m[4 + row] * rhs.m[col * 4 + 1]
                    + self.m[8 + row] * rhs.m[col * 4 + 2]
                    + self.m[12 + row] * rhs.m[col * 4 + 3];
            }
        }
        Matrix4x4 { m: out }
    }

    /// Multiplies matrix with a 3D vector + w (x, y, z, w).
    pub fn transform_point4(&self, p: [f32; 4]) -> [f32; 4] {
        [
            self.m[0] * p[0] + self.m[4] * p[1] + self.m[8] * p[2] + self.m[12] * p[3],
            self.m[1] * p[0] + self.m[5] * p[1] + self.m[9] * p[2] + self.m[13] * p[3],
            self.m[2] * p[0] + self.m[6] * p[1] + self.m[10] * p[2] + self.m[14] * p[3],
            self.m[3] * p[0] + self.m[7] * p[1] + self.m[11] * p[2] + self.m[15] * p[3],
        ]
    }

    /// Transforms a 2D point assuming z=0 and w=1, projecting back by 1/w.
    pub fn transform_point2(&self, pt: Point) -> Point {
        let res = self.transform_point4([pt.x, pt.y, 0.0, 1.0]);
        let w = if res[3].abs() > 1e-6 { res[3] } else { 1.0 };
        Point {
            x: res[0] / w,
            y: res[1] / w,
        }
    }

    /// Applies 3D translation: translate3d(tx, ty, tz).
    pub fn translate3d(&mut self, tx: f32, ty: f32, tz: f32) {
        let t = Matrix4x4 {
            m: [
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, tx, ty, tz, 1.0,
            ],
        };
        *self = self.multiply(&t);
    }

    /// Applies 3D scaling: scale3d(sx, sy, sz).
    pub fn scale3d(&mut self, sx: f32, sy: f32, sz: f32) {
        let s = Matrix4x4 {
            m: [
                sx, 0.0, 0.0, 0.0, 0.0, sy, 0.0, 0.0, 0.0, 0.0, sz, 0.0, 0.0, 0.0, 0.0, 1.0,
            ],
        };
        *self = self.multiply(&s);
    }

    /// Applies rotation around X axis (radians).
    pub fn rotate_x(&mut self, rad: f32) {
        let c = rad.cos();
        let s = rad.sin();
        let r = Matrix4x4 {
            m: [
                1.0, 0.0, 0.0, 0.0, 0.0, c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0,
            ],
        };
        *self = self.multiply(&r);
    }

    /// Applies rotation around Y axis (radians).
    pub fn rotate_y(&mut self, rad: f32) {
        let c = rad.cos();
        let s = rad.sin();
        let r = Matrix4x4 {
            m: [
                c, 0.0, -s, 0.0, 0.0, 1.0, 0.0, 0.0, s, 0.0, c, 0.0, 0.0, 0.0, 0.0, 1.0,
            ],
        };
        *self = self.multiply(&r);
    }

    /// Applies rotation around Z axis (radians).
    pub fn rotate_z(&mut self, rad: f32) {
        let c = rad.cos();
        let s = rad.sin();
        let r = Matrix4x4 {
            m: [
                c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
            ],
        };
        *self = self.multiply(&r);
    }

    /// Applies CSS perspective projection: perspective(d).
    /// Creates depth foreshortening where points further in z become smaller.
    pub fn perspective(&mut self, d: f32) {
        if d <= 0.0 {
            return;
        }
        let p = Matrix4x4 {
            m: [
                1.0,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
                -1.0 / d,
                0.0,
                0.0,
                0.0,
                1.0,
            ],
        };
        *self = self.multiply(&p);
    }

    /// Returns whether the matrix represents a 2D affine transform (no z or perspective).
    pub fn is_2d(&self) -> bool {
        self.m[2].abs() < 1e-6
            && self.m[6].abs() < 1e-6
            && self.m[8].abs() < 1e-6
            && self.m[9].abs() < 1e-6
            && (self.m[10] - 1.0).abs() < 1e-6
            && self.m[11].abs() < 1e-6
            && self.m[14].abs() < 1e-6
    }
}

/// CSS mix-blend-mode and background-blend-mode options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlendMode {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
}

impl BlendMode {
    /// Parses CSS blend mode keyword.
    pub fn from_css(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "multiply" => Self::Multiply,
            "screen" => Self::Screen,
            "overlay" => Self::Overlay,
            "darken" => Self::Darken,
            "lighten" => Self::Lighten,
            "color-dodge" => Self::ColorDodge,
            "color-burn" => Self::ColorBurn,
            "hard-light" => Self::HardLight,
            "soft-light" => Self::SoftLight,
            "difference" => Self::Difference,
            "exclusion" => Self::Exclusion,
            "hue" => Self::Hue,
            "saturation" => Self::Saturation,
            "color" => Self::Color,
            "luminosity" => Self::Luminosity,
            _ => Self::Normal,
        }
    }

    /// Blends top and bottom RGB color channels according to this blend mode.
    pub fn blend_channel(&self, cb: f32, cs: f32) -> f32 {
        match self {
            Self::Normal => cs,
            Self::Multiply => cb * cs,
            Self::Screen => cb + cs - (cb * cs),
            Self::Overlay => {
                if cb <= 0.5 {
                    2.0 * cb * cs
                } else {
                    1.0 - 2.0 * (1.0 - cb) * (1.0 - cs)
                }
            }
            Self::Darken => cb.min(cs),
            Self::Lighten => cb.max(cs),
            Self::Difference => (cb - cs).abs(),
            Self::Exclusion => cb + cs - 2.0 * cb * cs,
            _ => cs,
        }
    }
}

/// CSS Filter effect operations.
#[derive(Debug, Clone, PartialEq)]
pub enum FilterEffect {
    Blur(f32),
    Brightness(f32),
    Contrast(f32),
    DropShadow {
        dx: f32,
        dy: f32,
        std_dev: f32,
        color: [f32; 4],
    },
    Grayscale(f32),
    HueRotate(f32),
    Invert(f32),
    Opacity(f32),
    Saturate(f32),
    Sepia(f32),
}

impl FilterEffect {
    /// Applies color filter transformation to an [r, g, b, a] color (normalized 0.0 .. 1.0).
    pub fn apply_color(&self, c: [f32; 4]) -> [f32; 4] {
        let (r, g, b, a) = (c[0], c[1], c[2], c[3]);
        match self {
            Self::Brightness(amount) => [r * amount, g * amount, b * amount, a],
            Self::Contrast(amount) => {
                let adjust = |val: f32| ((val - 0.5) * amount + 0.5).clamp(0.0, 1.0);
                [adjust(r), adjust(g), adjust(b), a]
            }
            Self::Grayscale(amount) => {
                let gray = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                let t = amount.clamp(0.0, 1.0);
                [
                    r * (1.0 - t) + gray * t,
                    g * (1.0 - t) + gray * t,
                    b * (1.0 - t) + gray * t,
                    a,
                ]
            }
            Self::Invert(amount) => {
                let t = amount.clamp(0.0, 1.0);
                [
                    r * (1.0 - t) + (1.0 - r) * t,
                    g * (1.0 - t) + (1.0 - g) * t,
                    b * (1.0 - t) + (1.0 - b) * t,
                    a,
                ]
            }
            Self::Opacity(amount) => [r, g, b, a * amount.clamp(0.0, 1.0)],
            Self::Sepia(amount) => {
                let t = amount.clamp(0.0, 1.0);
                let sr = (0.393 * r + 0.769 * g + 0.189 * b).min(1.0);
                let sg = (0.349 * r + 0.686 * g + 0.168 * b).min(1.0);
                let sb = (0.272 * r + 0.534 * g + 0.131 * b).min(1.0);
                [
                    r * (1.0 - t) + sr * t,
                    g * (1.0 - t) + sg * t,
                    b * (1.0 - t) + sb * t,
                    a,
                ]
            }
            _ => c,
        }
    }
}
