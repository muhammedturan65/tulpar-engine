//! Computed style representation containing fully resolved CSS properties.

use crate::values::{Color, Display, Length, Position, RectLengths};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub struct ComputedStyle {
    pub display: Display,
    pub position: Position,
    pub color: Color,
    pub background_color: Color,
    pub font_size: f32, // in px
    pub width: Length,
    pub height: Length,
    pub margin: RectLengths,
    pub padding: RectLengths,
    pub opacity: f32,
    pub z_index: Option<i32>,
    pub custom_properties: HashMap<String, String>,
}

impl Default for ComputedStyle {
    fn default() -> Self {
        Self {
            display: Display::Inline,
            position: Position::Static,
            color: Color::BLACK,
            background_color: Color::TRANSPARENT,
            font_size: 16.0,
            width: Length::Auto,
            height: Length::Auto,
            margin: RectLengths::ZERO,
            padding: RectLengths::ZERO,
            opacity: 1.0,
            z_index: None,
            custom_properties: HashMap::new(),
        }
    }
}

impl ComputedStyle {
    /// Constructs initial default style for an element based on its tag name (User Agent default).
    pub fn default_for_tag(tag: &str) -> Self {
        let mut style = Self::default();
        match tag {
            "html" => {
                style.display = Display::Block;
            }
            "body" => {
                style.display = Display::Block;
                style.margin = RectLengths::uniform(Length::Px(8.0));
            }
            "div" | "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "ul" | "ol" | "li"
            | "section" | "article" | "nav" | "header" | "footer" | "main" | "table" => {
                style.display = Display::Block;
                if tag == "h1" {
                    style.font_size = 32.0;
                    style.margin = RectLengths {
                        top: Length::Px(21.44),
                        bottom: Length::Px(21.44),
                        left: Length::Px(0.0),
                        right: Length::Px(0.0),
                    };
                } else if tag == "p" {
                    style.margin = RectLengths {
                        top: Length::Px(16.0),
                        bottom: Length::Px(16.0),
                        left: Length::Px(0.0),
                        right: Length::Px(0.0),
                    };
                }
            }
            "head" | "script" | "style" | "title" | "meta" | "link" => {
                style.display = Display::None;
            }
            _ => {
                style.display = Display::Inline;
            }
        }
        style
    }

    /// Inherits inheritable properties from parent computed style.
    pub fn inherit_from(&mut self, parent: &ComputedStyle) {
        self.color = parent.color;
        self.font_size = parent.font_size;
        // Inherit CSS variables
        for (k, v) in &parent.custom_properties {
            self.custom_properties.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }
}
