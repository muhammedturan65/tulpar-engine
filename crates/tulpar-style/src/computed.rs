//! Computed style representation containing fully resolved CSS properties.

use crate::values::{
    AlignContent, AlignItems, AlignSelf, BoxShadow, BoxSizing, BreakValue, Clear, Color,
    ContainerType, Display, FlexDirection, FlexWrap, Float, GridAutoFlow, GridPlacement, GridTrack,
    JustifyContent, Length, Overflow, Position, RectLengths, TextShadow, WritingMode,
};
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
    pub min_width: Length,
    pub max_width: Length,
    pub min_height: Length,
    pub max_height: Length,
    pub margin: RectLengths,
    pub padding: RectLengths,
    pub border: RectLengths,
    pub top: Length,
    pub right: Length,
    pub bottom: Length,
    pub left: Length,
    pub box_sizing: BoxSizing,
    pub overflow: Overflow,
    pub opacity: f32,
    pub z_index: Option<i32>,
    pub custom_properties: HashMap<String, String>,

    // Flexbox
    pub flex_direction: FlexDirection,
    pub flex_wrap: FlexWrap,
    pub justify_content: JustifyContent,
    pub align_items: AlignItems,
    pub align_self: AlignSelf,
    pub align_content: AlignContent,
    pub flex_grow: f32,
    pub flex_shrink: f32,
    pub flex_basis: Length,
    pub row_gap: Length,
    pub column_gap: Length,
    pub order: i32,

    // Grid
    pub grid_template_columns: Vec<GridTrack>,
    pub grid_template_rows: Vec<GridTrack>,
    pub grid_auto_flow: GridAutoFlow,
    pub grid_column_start: GridPlacement,
    pub grid_column_end: GridPlacement,
    pub grid_row_start: GridPlacement,
    pub grid_row_end: GridPlacement,

    // Float & Clear
    pub float: Float,
    pub clear: Clear,

    // Writing Modes & Logical Properties
    pub writing_mode: WritingMode,

    // Container Queries
    pub container_type: ContainerType,
    pub container_name: Option<String>,

    // Fragmentation
    pub break_before: BreakValue,
    pub break_after: BreakValue,
    pub break_inside: BreakValue,

    // Shadows
    pub box_shadow: Vec<BoxShadow>,
    pub text_shadow: Vec<TextShadow>,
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
            min_width: Length::Auto,
            max_width: Length::Auto,
            min_height: Length::Auto,
            max_height: Length::Auto,
            margin: RectLengths::ZERO,
            padding: RectLengths::ZERO,
            border: RectLengths::ZERO,
            top: Length::Auto,
            right: Length::Auto,
            bottom: Length::Auto,
            left: Length::Auto,
            box_sizing: BoxSizing::ContentBox,
            overflow: Overflow::Visible,
            opacity: 1.0,
            z_index: None,
            custom_properties: HashMap::new(),

            // Flexbox defaults
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::NoWrap,
            justify_content: JustifyContent::FlexStart,
            align_items: AlignItems::Stretch,
            align_self: AlignSelf::Auto,
            align_content: AlignContent::Stretch,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            flex_basis: Length::Auto,
            row_gap: Length::Px(0.0),
            column_gap: Length::Px(0.0),
            order: 0,

            // Grid defaults
            grid_template_columns: Vec::new(),
            grid_template_rows: Vec::new(),
            grid_auto_flow: GridAutoFlow::Row,
            grid_column_start: GridPlacement::Auto,
            grid_column_end: GridPlacement::Auto,
            grid_row_start: GridPlacement::Auto,
            grid_row_end: GridPlacement::Auto,

            // Float & Clear defaults
            float: Float::None,
            clear: Clear::None,

            // Writing Modes & Logical Properties
            writing_mode: WritingMode::HorizontalTb,

            // Container Queries
            container_type: ContainerType::Normal,
            container_name: None,

            // Fragmentation
            break_before: BreakValue::Auto,
            break_after: BreakValue::Auto,
            break_inside: BreakValue::Auto,

            // Shadows
            box_shadow: Vec::new(),
            text_shadow: Vec::new(),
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
            | "section" | "article" | "nav" | "header" | "footer" | "main" => {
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
            "table" => {
                style.display = Display::Table;
            }
            "tr" => {
                style.display = Display::TableRow;
            }
            "td" | "th" => {
                style.display = Display::TableCell;
                style.padding = RectLengths::uniform(Length::Px(1.0));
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
            self.custom_properties
                .entry(k.clone())
                .or_insert_with(|| v.clone());
        }
    }
}
