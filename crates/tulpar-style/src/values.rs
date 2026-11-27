//! Strongly-typed CSS values for computed styles.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Display {
    None,
    #[default]
    Inline,
    Block,
    InlineBlock,
    Flex,
    Grid,
    Table,
    TableRow,
    TableCell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Position {
    #[default]
    Static,
    Relative,
    Absolute,
    Fixed,
    Sticky,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BoxSizing {
    #[default]
    ContentBox,
    BorderBox,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Overflow {
    #[default]
    Visible,
    Hidden,
    Scroll,
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlexDirection {
    #[default]
    Row,
    RowReverse,
    Column,
    ColumnReverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlexWrap {
    #[default]
    NoWrap,
    Wrap,
    WrapReverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JustifyContent {
    #[default]
    FlexStart,
    FlexEnd,
    Center,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlignItems {
    #[default]
    Stretch,
    FlexStart,
    FlexEnd,
    Center,
    Baseline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlignSelf {
    #[default]
    Auto,
    Stretch,
    FlexStart,
    FlexEnd,
    Center,
    Baseline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlignContent {
    #[default]
    Stretch,
    FlexStart,
    FlexEnd,
    Center,
    SpaceBetween,
    SpaceAround,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GridAutoFlow {
    #[default]
    Row,
    Column,
    RowDense,
    ColumnDense,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WritingMode {
    #[default]
    HorizontalTb,
    VerticalRl,
    VerticalLr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ContainerType {
    #[default]
    Normal,
    Size,
    InlineSize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BreakValue {
    #[default]
    Auto,
    Avoid,
    Column,
    Page,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoxShadow {
    pub inset: bool,
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur_radius: f32,
    pub spread_radius: f32,
    pub color: Color,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextShadow {
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur_radius: f32,
    pub color: Color,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GridTrack {
    Px(f32),
    Percent(f32),
    Fr(f32),
    Auto,
    MinMax(Box<GridTrack>, Box<GridTrack>),
    Subgrid,
}

impl GridTrack {
    pub fn parse_tracks(s: &str) -> Vec<Self> {
        let mut tracks = Vec::new();
        let s = s.trim();
        if s.is_empty() || s.eq_ignore_ascii_case("none") {
            return tracks;
        }
        if s.eq_ignore_ascii_case("subgrid") {
            return vec![Self::Subgrid];
        }

        // Handle repeat(count, ...) and tokens
        let mut idx = 0;
        let bytes = s.as_bytes();
        while idx < bytes.len() {
            while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
                idx += 1;
            }
            if idx >= bytes.len() {
                break;
            }

            if s[idx..].starts_with("repeat(") {
                if let Some(close_paren) = s[idx..].find(')') {
                    let repeat_body = &s[idx + 7..idx + close_paren];
                    idx += close_paren + 1;
                    if let Some(comma) = repeat_body.find(',') {
                        let count_str = repeat_body[..comma].trim();
                        let pattern = repeat_body[comma + 1..].trim();
                        if let Ok(count) = count_str.parse::<usize>() {
                            let sub_tracks = Self::parse_tracks(pattern);
                            for _ in 0..count {
                                tracks.extend(sub_tracks.clone());
                            }
                        }
                    }
                    continue;
                }
            }

            if s[idx..].starts_with("minmax(") {
                if let Some(close_paren) = s[idx..].find(')') {
                    let minmax_body = &s[idx + 7..idx + close_paren];
                    idx += close_paren + 1;
                    if let Some(comma) = minmax_body.find(',') {
                        let min_part = Self::parse_single(minmax_body[..comma].trim());
                        let max_part = Self::parse_single(minmax_body[comma + 1..].trim());
                        if let (Some(mn), Some(mx)) = (min_part, max_part) {
                            tracks.push(GridTrack::MinMax(Box::new(mn), Box::new(mx)));
                        }
                    }
                    continue;
                }
            }

            // Normal token
            let start = idx;
            while idx < bytes.len() && !bytes[idx].is_ascii_whitespace() {
                idx += 1;
            }
            let token = &s[start..idx];
            if let Some(t) = Self::parse_single(token) {
                tracks.push(t);
            }
        }

        tracks
    }

    pub fn parse_single(token: &str) -> Option<Self> {
        let t = token.trim();
        if t.eq_ignore_ascii_case("auto") {
            return Some(Self::Auto);
        }
        if let Some(num) = t.strip_suffix("fr") {
            return num.trim().parse::<f32>().ok().map(Self::Fr);
        }
        if let Some(num) = t.strip_suffix("px") {
            return num.trim().parse::<f32>().ok().map(Self::Px);
        }
        if let Some(num) = t.strip_suffix('%') {
            return num.trim().parse::<f32>().ok().map(Self::Percent);
        }
        if t == "0" {
            return Some(Self::Px(0.0));
        }
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GridPlacement {
    #[default]
    Auto,
    Line(i32),
    Span(u32),
}

impl GridPlacement {
    pub fn parse(s: &str) -> Self {
        let s = s.trim();
        if s.eq_ignore_ascii_case("auto") || s.is_empty() {
            return Self::Auto;
        }
        if let Some(rest) = s.strip_prefix("span") {
            if let Ok(n) = rest.trim().parse::<u32>() {
                return Self::Span(n);
            }
        }
        if let Ok(line) = s.parse::<i32>() {
            return Self::Line(line);
        }
        Self::Auto
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Float {
    #[default]
    None,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Clear {
    #[default]
    None,
    Left,
    Right,
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Default for Color {
    fn default() -> Self {
        Self::BLACK
    }
}

impl Color {
    pub const BLACK: Self = Self::rgb(0, 0, 0);
    pub const WHITE: Self = Self::rgb(255, 255, 255);
    pub const TRANSPARENT: Self = Self::rgba(0, 0, 0, 0);
    pub const RED: Self = Self::rgb(255, 0, 0);
    pub const GREEN: Self = Self::rgb(0, 128, 0);
    pub const BLUE: Self = Self::rgb(0, 0, 255);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        if let Some(hex) = s.strip_prefix('#') {
            if hex.len() == 3 {
                let r = u8::from_str_radix(&hex[0..1].repeat(2), 16).ok()?;
                let g = u8::from_str_radix(&hex[1..2].repeat(2), 16).ok()?;
                let b = u8::from_str_radix(&hex[2..3].repeat(2), 16).ok()?;
                return Some(Self::rgb(r, g, b));
            } else if hex.len() == 6 {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                return Some(Self::rgb(r, g, b));
            } else if hex.len() == 8 {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                return Some(Self::rgba(r, g, b, a));
            }
        }

        match s.to_ascii_lowercase().as_str() {
            "transparent" => Some(Self::TRANSPARENT),
            "black" => Some(Self::BLACK),
            "white" => Some(Self::WHITE),
            "red" => Some(Self::RED),
            "green" => Some(Self::GREEN),
            "blue" => Some(Self::BLUE),
            _ => None,
        }
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.a == 255 {
            write!(f, "rgb({}, {}, {})", self.r, self.g, self.b)
        } else {
            write!(
                f,
                "rgba({}, {}, {}, {:.2})",
                self.r,
                self.g,
                self.b,
                self.a as f32 / 255.0
            )
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Length {
    #[default]
    Auto,
    Px(f32),
    Em(f32),
    Rem(f32),
    Percent(f32),
    CalcMixed {
        percent: f32,
        px: f32,
    },
    MinContent,
    MaxContent,
    FitContent,
}

impl Length {
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        if s.eq_ignore_ascii_case("auto") {
            return Some(Self::Auto);
        }
        if s.eq_ignore_ascii_case("min-content") {
            return Some(Self::MinContent);
        }
        if s.eq_ignore_ascii_case("max-content") {
            return Some(Self::MaxContent);
        }
        if s.eq_ignore_ascii_case("fit-content") {
            return Some(Self::FitContent);
        }
        if s == "0" {
            return Some(Self::Px(0.0));
        }

        // Modern CSS math functions: calc(), min(), max(), clamp()
        if s.starts_with("calc(") && s.ends_with(')') {
            return Self::parse_calc(&s[5..s.len() - 1]);
        }
        if s.starts_with("min(") && s.ends_with(')') {
            return Self::parse_min(&s[4..s.len() - 1]);
        }
        if s.starts_with("max(") && s.ends_with(')') {
            return Self::parse_max(&s[4..s.len() - 1]);
        }
        if s.starts_with("clamp(") && s.ends_with(')') {
            return Self::parse_clamp(&s[6..s.len() - 1]);
        }

        if let Some(num) = s.strip_suffix("px") {
            return num.trim().parse::<f32>().ok().map(Self::Px);
        }
        if let Some(num) = s.strip_suffix("em") {
            return num.trim().parse::<f32>().ok().map(Self::Em);
        }
        if let Some(num) = s.strip_suffix("rem") {
            return num.trim().parse::<f32>().ok().map(Self::Rem);
        }
        if let Some(num) = s.strip_suffix('%') {
            return num.trim().parse::<f32>().ok().map(Self::Percent);
        }
        None
    }

    /// Evaluates basic `calc(...)` expressions supporting mixed percentages and pixels.
    fn parse_calc(expr: &str) -> Option<Self> {
        let expr = expr.trim();
        // Check for binary operator '+' or '-'
        // CSS calc requires whitespace around '+' and '-'
        if let Some((left, right)) = expr.split_once(" + ") {
            let l = Self::parse(left)?;
            let r = Self::parse(right)?;
            return Self::combine_add(&l, &r);
        }
        if let Some((left, right)) = expr.split_once(" - ") {
            let l = Self::parse(left)?;
            let r = Self::parse(right)?;
            return Self::combine_sub(&l, &r);
        }
        if let Some((left, right)) = expr.split_once(" * ") {
            if let Ok(factor) = right.trim().parse::<f32>() {
                let l = Self::parse(left)?;
                return Self::combine_mul(&l, factor);
            } else if let Ok(factor) = left.trim().parse::<f32>() {
                let r = Self::parse(right)?;
                return Self::combine_mul(&r, factor);
            }
        }
        if let Some((left, right)) = expr.split_once(" / ") {
            if let Ok(divisor) = right.trim().parse::<f32>() {
                if divisor != 0.0 {
                    let l = Self::parse(left)?;
                    return Self::combine_mul(&l, 1.0 / divisor);
                }
            }
        }

        Self::parse(expr)
    }

    fn combine_add(a: &Self, b: &Self) -> Option<Self> {
        match (a, b) {
            (Self::Px(p1), Self::Px(p2)) => Some(Self::Px(p1 + p2)),
            (Self::Percent(pc1), Self::Percent(pc2)) => Some(Self::Percent(pc1 + pc2)),
            (Self::Percent(pc), Self::Px(px)) | (Self::Px(px), Self::Percent(pc)) => {
                Some(Self::CalcMixed {
                    percent: *pc,
                    px: *px,
                })
            }
            (Self::CalcMixed { percent, px }, Self::Px(p2)) => Some(Self::CalcMixed {
                percent: *percent,
                px: px + p2,
            }),
            (Self::CalcMixed { percent, px }, Self::Percent(pc2)) => Some(Self::CalcMixed {
                percent: percent + pc2,
                px: *px,
            }),
            _ => None,
        }
    }

    fn combine_sub(a: &Self, b: &Self) -> Option<Self> {
        match (a, b) {
            (Self::Px(p1), Self::Px(p2)) => Some(Self::Px(p1 - p2)),
            (Self::Percent(pc1), Self::Percent(pc2)) => Some(Self::Percent(pc1 - pc2)),
            (Self::Percent(pc), Self::Px(px)) => Some(Self::CalcMixed {
                percent: *pc,
                px: -px,
            }),
            (Self::Px(px), Self::Percent(pc)) => Some(Self::CalcMixed {
                percent: -pc,
                px: *px,
            }),
            (Self::CalcMixed { percent, px }, Self::Px(p2)) => Some(Self::CalcMixed {
                percent: *percent,
                px: px - p2,
            }),
            (Self::CalcMixed { percent, px }, Self::Percent(pc2)) => Some(Self::CalcMixed {
                percent: percent - pc2,
                px: *px,
            }),
            _ => None,
        }
    }

    fn combine_mul(a: &Self, factor: f32) -> Option<Self> {
        match a {
            Self::Px(p) => Some(Self::Px(p * factor)),
            Self::Percent(pc) => Some(Self::Percent(pc * factor)),
            Self::CalcMixed { percent, px } => Some(Self::CalcMixed {
                percent: percent * factor,
                px: px * factor,
            }),
            _ => None,
        }
    }

    fn parse_min(expr: &str) -> Option<Self> {
        let parts: Vec<&str> = expr.split(',').collect();
        let mut min_px: Option<f32> = None;
        for part in parts {
            if let Some(Length::Px(px)) = Self::parse(part) {
                min_px = Some(min_px.map_or(px, |m| m.min(px)));
            }
        }
        min_px.map(Self::Px)
    }

    fn parse_max(expr: &str) -> Option<Self> {
        let parts: Vec<&str> = expr.split(',').collect();
        let mut max_px: Option<f32> = None;
        for part in parts {
            if let Some(Length::Px(px)) = Self::parse(part) {
                max_px = Some(max_px.map_or(px, |m| m.max(px)));
            }
        }
        max_px.map(Self::Px)
    }

    fn parse_clamp(expr: &str) -> Option<Self> {
        let parts: Vec<&str> = expr.split(',').collect();
        if parts.len() == 3 {
            if let (Some(Length::Px(min)), Some(Length::Px(val)), Some(Length::Px(max))) = (
                Self::parse(parts[0]),
                Self::parse(parts[1]),
                Self::parse(parts[2]),
            ) {
                return Some(Self::Px(val.clamp(min, max)));
            }
        }
        None
    }

    pub fn to_px(
        &self,
        font_size: f32,
        root_font_size: f32,
        parent_px: Option<f32>,
    ) -> Option<f32> {
        match self {
            Self::Auto | Self::MinContent | Self::MaxContent | Self::FitContent => None,
            Self::Px(val) => Some(*val),
            Self::Em(val) => Some(val * font_size),
            Self::Rem(val) => Some(val * root_font_size),
            Self::Percent(val) => parent_px.map(|p| p * (val / 100.0)),
            Self::CalcMixed { percent, px } => parent_px.map(|p| p * (percent / 100.0) + px),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RectLengths {
    pub top: Length,
    pub right: Length,
    pub bottom: Length,
    pub left: Length,
}

impl RectLengths {
    pub const ZERO: Self = Self {
        top: Length::Px(0.0),
        right: Length::Px(0.0),
        bottom: Length::Px(0.0),
        left: Length::Px(0.0),
    };

    pub fn uniform(l: Length) -> Self {
        Self {
            top: l,
            right: l,
            bottom: l,
            left: l,
        }
    }
}
