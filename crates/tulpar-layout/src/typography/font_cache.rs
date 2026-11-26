//! Font Discovery, System Fallback Chains, and @font-face Cache.

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontFormat {
    TrueType,
    OpenType,
    Woff,
    Woff2,
    Unknown,
}

impl FontFormat {
    pub fn from_mime_or_ext(s: &str) -> Self {
        let lower = s.to_ascii_lowercase();
        if lower.contains("woff2") || lower.ends_with(".woff2") {
            Self::Woff2
        } else if lower.contains("woff") || lower.ends_with(".woff") {
            Self::Woff
        } else if lower.contains("opentype") || lower.ends_with(".otf") {
            Self::OpenType
        } else if lower.contains("truetype") || lower.ends_with(".ttf") {
            Self::TrueType
        } else {
            Self::Unknown
        }
    }

    /// Sniffs magic bytes of font buffer.
    pub fn sniff(bytes: &[u8]) -> Self {
        if bytes.len() >= 4 {
            if &bytes[0..4] == b"wOF2" {
                return Self::Woff2;
            }
            if &bytes[0..4] == b"wOFF" {
                return Self::Woff;
            }
            if &bytes[0..4] == b"OTTO" {
                return Self::OpenType;
            }
            if bytes[0..4] == [0x00, 0x01, 0x00, 0x00] {
                return Self::TrueType;
            }
        }
        Self::Unknown
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FontFace {
    pub family: String,
    pub src_url: String,
    pub weight: u16,
    pub style: String,
    pub format: FontFormat,
    pub data: Option<Vec<u8>>,
}

/// Font cache and platform font discovery fallback manager.
#[derive(Debug, Clone, Default)]
pub struct FontCache {
    custom_fonts: HashMap<String, Vec<FontFace>>,
}

impl FontCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a `@font-face` definition into the font cache.
    pub fn register_font_face(&mut self, face: FontFace) {
        let key = face.family.to_ascii_lowercase();
        self.custom_fonts.entry(key).or_default().push(face);
    }

    /// Resolves font fallback chain for a requested family or generic font name.
    pub fn resolve_family_fallback(family: &str) -> Vec<&'static str> {
        let norm = family.trim().to_ascii_lowercase();
        match norm.as_str() {
            "sans-serif" => vec![
                "Segoe UI",
                "Helvetica Neue",
                "Arial",
                "Noto Sans",
                "sans-serif",
            ],
            "serif" => vec![
                "Times New Roman",
                "Georgia",
                "Cambria",
                "Noto Serif",
                "serif",
            ],
            "monospace" => vec![
                "Consolas",
                "Courier New",
                "SF Mono",
                "Fira Code",
                "monospace",
            ],
            "cursive" => vec!["Comic Sans MS", "Segoe Script", "cursive"],
            "fantasy" => vec!["Impact", "fantasy"],
            "emoji" => vec![
                "Segoe UI Emoji",
                "Apple Color Emoji",
                "Noto Color Emoji",
                "Twemoji",
            ],
            "arabic" => vec!["Segoe UI", "Tahoma", "Arial", "Geeza Pro", "sans-serif"],
            "cjk" => vec![
                "Microsoft YaHei",
                "Meiryo",
                "Malgun Gothic",
                "PingFang SC",
                "sans-serif",
            ],
            _ => vec!["Segoe UI", "Arial", "Helvetica", "sans-serif"],
        }
    }

    /// Checks if a font family is loaded in the cache.
    pub fn has_custom_font(&self, family: &str) -> bool {
        self.custom_fonts.contains_key(&family.to_ascii_lowercase())
    }

    /// Retrieves registered font faces for a custom font family.
    pub fn get_custom_font(&self, family: &str) -> Option<&[FontFace]> {
        self.custom_fonts
            .get(&family.to_ascii_lowercase())
            .map(|v| v.as_slice())
    }
}
