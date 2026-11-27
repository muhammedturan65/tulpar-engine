//! CSS Cascade and property application according to CSS Cascading and Inheritance Level 4.

use crate::computed::ComputedStyle;
use crate::values::{
    AlignContent, AlignItems, AlignSelf, BoxShadow, BoxSizing, BreakValue, Clear, Color,
    ContainerType, Display, FlexDirection, FlexWrap, Float, GridAutoFlow, GridPlacement, GridTrack,
    JustifyContent, Length, Overflow, Position, RectLengths, TextShadow, WritingMode,
};
use std::collections::HashMap;
use tulpar_core::NodeId;
use tulpar_css::{OriginKind, Rule, Specificity, StyleSheet};
use tulpar_dom::DocumentTree;

#[derive(Debug, Clone, PartialEq)]
pub struct MatchedProperty {
    pub name: String,
    pub value_str: String,
    pub origin_weight: u8,
    pub specificity: Specificity,
    pub source_order: usize,
}

impl MatchedProperty {
    pub fn is_higher_precedence(&self, other: &Self) -> bool {
        if self.origin_weight != other.origin_weight {
            return self.origin_weight > other.origin_weight;
        }
        if self.specificity != other.specificity {
            return self.specificity > other.specificity;
        }
        self.source_order > other.source_order
    }
}

#[derive(Debug, Clone)]
pub struct CompiledRule {
    pub selectors: Vec<tulpar_css::ComplexSelector>,
    pub declarations: Vec<tulpar_css::Declaration>,
    pub origin: OriginKind,
}

pub struct Cascade;

impl Cascade {
    /// Compiles stylesheets into pre-parsed selector rules for fast resolution across multiple elements.
    pub fn compile_stylesheets(stylesheets: &[StyleSheet]) -> Vec<CompiledRule> {
        let mut compiled = Vec::new();
        for sheet in stylesheets {
            if sheet.disabled {
                continue;
            }
            for rule in &sheet.rules {
                if let Rule::Qualified(q) = rule {
                    let selectors = tulpar_css::CssParser::parse_selectors(&q.selector_str);
                    compiled.push(CompiledRule {
                        selectors,
                        declarations: q.declarations.clone(),
                        origin: sheet.origin,
                    });
                }
            }
        }
        compiled
    }

    /// Collects and cascades all applicable stylesheet rules for a DOM element.
    pub fn resolve_for_element(
        node_id: NodeId,
        tree: &DocumentTree,
        stylesheets: &[StyleSheet],
        parent_style: Option<&ComputedStyle>,
    ) -> ComputedStyle {
        let compiled = Self::compile_stylesheets(stylesheets);
        Self::resolve_for_element_compiled(node_id, tree, &compiled, parent_style)
    }

    /// Fast-path resolution using pre-compiled stylesheet rules.
    pub fn resolve_for_element_compiled(
        node_id: NodeId,
        tree: &DocumentTree,
        rules: &[CompiledRule],
        parent_style: Option<&ComputedStyle>,
    ) -> ComputedStyle {
        let tag_name = tree
            .get(node_id)
            .and_then(|n| n.data.as_element())
            .map(|e| e.tag_name.as_str())
            .unwrap_or("div");

        let mut computed = ComputedStyle::default_for_tag(tag_name);
        if let Some(parent) = parent_style {
            computed.inherit_from(parent);
        }

        let mut matched_props: HashMap<String, MatchedProperty> = HashMap::new();
        let mut source_order = 0;

        for rule in rules {
            for sel in &rule.selectors {
                if sel.matches(node_id, tree) {
                    let spec = sel.specificity();
                    for decl in &rule.declarations {
                        source_order += 1;
                        let origin_weight = compute_origin_weight(rule.origin, decl.important);
                        let candidate = MatchedProperty {
                            name: decl.name.clone(),
                            value_str: decl.value_str.clone(),
                            origin_weight,
                            specificity: spec,
                            source_order,
                        };

                        let should_replace = match matched_props.get(&decl.name) {
                            Some(existing) => candidate.is_higher_precedence(existing),
                            None => true,
                        };

                        if should_replace {
                            matched_props.insert(decl.name.clone(), candidate);
                        }
                    }
                }
            }
        }

        // Also check inline style attribute if any
        if let Some(elem) = tree.get(node_id).and_then(|n| n.data.as_element()) {
            if let Some(inline_style) = elem.get_attribute("style") {
                let inline_css = format!("* {{ {} }}", inline_style);
                let inline_sheet =
                    tulpar_css::CssParser::parse_stylesheet(&inline_css, OriginKind::Author);
                for rule in &inline_sheet.rules {
                    if let Rule::Qualified(q) = rule {
                        for decl in &q.declarations {
                            source_order += 1;
                            let origin_weight = if decl.important { 45 } else { 35 }; // Inline styles have higher specificity
                            let candidate = MatchedProperty {
                                name: decl.name.clone(),
                                value_str: decl.value_str.clone(),
                                origin_weight,
                                specificity: Specificity::new(1, 0, 0),
                                source_order,
                            };
                            let should_replace = match matched_props.get(&decl.name) {
                                Some(existing) => candidate.is_higher_precedence(existing),
                                None => true,
                            };
                            if should_replace {
                                matched_props.insert(decl.name.clone(), candidate);
                            }
                        }
                    }
                }
            }
        }

        // Apply custom properties first (for var() resolution)
        for (name, prop) in &matched_props {
            if name.starts_with("--") {
                computed
                    .custom_properties
                    .insert(name.clone(), prop.value_str.clone());
            }
        }

        // Apply standard properties with var() resolution
        for (name, prop) in matched_props {
            let resolved_val = resolve_var_syntax(&prop.value_str, &computed.custom_properties);
            apply_property(&mut computed, &name, &resolved_val, parent_style);
        }

        computed
    }
}

fn compute_origin_weight(origin: OriginKind, important: bool) -> u8 {
    match (origin, important) {
        (OriginKind::UserAgent, true) => 60,
        (OriginKind::User, true) => 50,
        (OriginKind::Author, true) => 40,
        (OriginKind::Author, false) => 30,
        (OriginKind::User, false) => 20,
        (OriginKind::UserAgent, false) => 10,
    }
}

/// Resolves CSS `var(--custom-prop, fallback)` expressions safely with cycle detection and recursion depth guard.
pub fn resolve_var_syntax(input: &str, vars: &HashMap<String, String>) -> String {
    if !input.contains("var(") {
        return input.to_string();
    }

    let mut expanding = std::collections::HashSet::new();
    resolve_vars_in_str(input, vars, &mut expanding, 0).unwrap_or_default()
}

fn resolve_vars_in_str(
    input: &str,
    vars: &HashMap<String, String>,
    expanding: &mut std::collections::HashSet<String>,
    depth: usize,
) -> Option<String> {
    if depth > 32 {
        return None;
    }
    if !input.contains("var(") {
        return Some(input.to_string());
    }

    let mut result = input.to_string();
    let mut iterations = 0;

    while let Some(start_idx) = result.find("var(") {
        iterations += 1;
        if iterations > 32 {
            return None;
        }

        if let Some(end_idx) = result[start_idx..].find(')') {
            let full_var_expr = &result[start_idx..start_idx + end_idx + 1];
            let inner = full_var_expr[4..full_var_expr.len() - 1].trim();

            let (var_name, fallback) = if let Some(comma_idx) = inner.find(',') {
                let name = inner[..comma_idx].trim();
                let fb = inner[comma_idx + 1..].trim();
                (name, Some(fb))
            } else {
                (inner, None)
            };

            let resolved_val = resolve_single_var(var_name, fallback, vars, expanding, depth + 1)?;
            result = result.replace(full_var_expr, &resolved_val);
        } else {
            break;
        }
    }

    Some(result)
}

fn resolve_single_var(
    var_name: &str,
    fallback: Option<&str>,
    vars: &HashMap<String, String>,
    expanding: &mut std::collections::HashSet<String>,
    depth: usize,
) -> Option<String> {
    if depth > 32 || expanding.contains(var_name) {
        // Cycle or depth limit detected
        return fallback.map(|s| s.to_string());
    }

    if let Some(raw_val) = vars.get(var_name) {
        expanding.insert(var_name.to_string());
        let res = resolve_vars_in_str(raw_val, vars, expanding, depth + 1);
        expanding.remove(var_name);

        match res {
            Some(resolved) => Some(resolved),
            None => fallback.map(|s| s.to_string()),
        }
    } else {
        fallback.map(|s| s.to_string())
    }
}

fn apply_property(
    style: &mut ComputedStyle,
    name: &str,
    val: &str,
    parent_style: Option<&ComputedStyle>,
) {
    if val.eq_ignore_ascii_case("inherit") {
        if let Some(parent) = parent_style {
            match name {
                "color" => style.color = parent.color,
                "font-size" => style.font_size = parent.font_size,
                "display" => style.display = parent.display,
                "width" => style.width = parent.width,
                "height" => style.height = parent.height,
                _ => {}
            }
        }
        return;
    }

    match name {
        "color" => {
            if let Some(c) = Color::parse(val) {
                style.color = c;
            }
        }
        "background-color" => {
            if let Some(c) = Color::parse(val) {
                style.background_color = c;
            }
        }
        "display" => match val.trim().to_ascii_lowercase().as_str() {
            "none" => style.display = Display::None,
            "block" => style.display = Display::Block,
            "inline" => style.display = Display::Inline,
            "inline-block" => style.display = Display::InlineBlock,
            "flex" => style.display = Display::Flex,
            "grid" => style.display = Display::Grid,
            "table" => style.display = Display::Table,
            "table-row" => style.display = Display::TableRow,
            "table-cell" => style.display = Display::TableCell,
            _ => {}
        },
        "position" => match val.trim().to_ascii_lowercase().as_str() {
            "static" => style.position = Position::Static,
            "relative" => style.position = Position::Relative,
            "absolute" => style.position = Position::Absolute,
            "fixed" => style.position = Position::Fixed,
            "sticky" => style.position = Position::Sticky,
            _ => {}
        },
        "font-size" => {
            if let Some(l) = Length::parse(val) {
                if let Some(px) = l.to_px(style.font_size, 16.0, None) {
                    style.font_size = px;
                }
            }
        }
        "width" => {
            if let Some(l) = Length::parse(val) {
                style.width = l;
            }
        }
        "height" => {
            if let Some(l) = Length::parse(val) {
                style.height = l;
            }
        }
        "margin" => {
            if let Some(l) = Length::parse(val) {
                style.margin = RectLengths::uniform(l);
            }
        }
        "margin-top" => {
            if let Some(l) = Length::parse(val) {
                style.margin.top = l;
            }
        }
        "margin-bottom" => {
            if let Some(l) = Length::parse(val) {
                style.margin.bottom = l;
            }
        }
        "margin-left" => {
            if let Some(l) = Length::parse(val) {
                style.margin.left = l;
            }
        }
        "margin-right" => {
            if let Some(l) = Length::parse(val) {
                style.margin.right = l;
            }
        }
        "padding" => {
            if let Some(l) = Length::parse(val) {
                style.padding = RectLengths::uniform(l);
            }
        }
        "padding-top" => {
            if let Some(l) = Length::parse(val) {
                style.padding.top = l;
            }
        }
        "padding-bottom" => {
            if let Some(l) = Length::parse(val) {
                style.padding.bottom = l;
            }
        }
        "padding-left" => {
            if let Some(l) = Length::parse(val) {
                style.padding.left = l;
            }
        }
        "padding-right" => {
            if let Some(l) = Length::parse(val) {
                style.padding.right = l;
            }
        }
        "border-width" => {
            if let Some(l) = Length::parse(val) {
                style.border = RectLengths::uniform(l);
            }
        }
        "border-top-width" => {
            if let Some(l) = Length::parse(val) {
                style.border.top = l;
            }
        }
        "border-bottom-width" => {
            if let Some(l) = Length::parse(val) {
                style.border.bottom = l;
            }
        }
        "border-left-width" => {
            if let Some(l) = Length::parse(val) {
                style.border.left = l;
            }
        }
        "border-right-width" => {
            if let Some(l) = Length::parse(val) {
                style.border.right = l;
            }
        }
        "top" => {
            if let Some(l) = Length::parse(val) {
                style.top = l;
            }
        }
        "bottom" => {
            if let Some(l) = Length::parse(val) {
                style.bottom = l;
            }
        }
        "left" => {
            if let Some(l) = Length::parse(val) {
                style.left = l;
            }
        }
        "right" => {
            if let Some(l) = Length::parse(val) {
                style.right = l;
            }
        }
        "min-width" => {
            if let Some(l) = Length::parse(val) {
                style.min_width = l;
            }
        }
        "max-width" => {
            if let Some(l) = Length::parse(val) {
                style.max_width = l;
            }
        }
        "min-height" => {
            if let Some(l) = Length::parse(val) {
                style.min_height = l;
            }
        }
        "max-height" => {
            if let Some(l) = Length::parse(val) {
                style.max_height = l;
            }
        }
        "box-sizing" => match val.trim().to_ascii_lowercase().as_str() {
            "border-box" => style.box_sizing = BoxSizing::BorderBox,
            "content-box" => style.box_sizing = BoxSizing::ContentBox,
            _ => {}
        },
        "overflow" => match val.trim().to_ascii_lowercase().as_str() {
            "visible" => style.overflow = Overflow::Visible,
            "hidden" => style.overflow = Overflow::Hidden,
            "scroll" => style.overflow = Overflow::Scroll,
            "auto" => style.overflow = Overflow::Auto,
            _ => {}
        },
        "opacity" => {
            if let Ok(v) = val.trim().parse::<f32>() {
                style.opacity = v.clamp(0.0, 1.0);
            }
        }
        "z-index" => {
            style.z_index = val.trim().parse::<i32>().ok();
        }
        "flex-direction" => match val.trim().to_ascii_lowercase().as_str() {
            "row" => style.flex_direction = FlexDirection::Row,
            "row-reverse" => style.flex_direction = FlexDirection::RowReverse,
            "column" => style.flex_direction = FlexDirection::Column,
            "column-reverse" => style.flex_direction = FlexDirection::ColumnReverse,
            _ => {}
        },
        "flex-wrap" => match val.trim().to_ascii_lowercase().as_str() {
            "nowrap" => style.flex_wrap = FlexWrap::NoWrap,
            "wrap" => style.flex_wrap = FlexWrap::Wrap,
            "wrap-reverse" => style.flex_wrap = FlexWrap::WrapReverse,
            _ => {}
        },
        "justify-content" => match val.trim().to_ascii_lowercase().as_str() {
            "flex-start" | "start" => style.justify_content = JustifyContent::FlexStart,
            "flex-end" | "end" => style.justify_content = JustifyContent::FlexEnd,
            "center" => style.justify_content = JustifyContent::Center,
            "space-between" => style.justify_content = JustifyContent::SpaceBetween,
            "space-around" => style.justify_content = JustifyContent::SpaceAround,
            "space-evenly" => style.justify_content = JustifyContent::SpaceEvenly,
            _ => {}
        },
        "align-items" => match val.trim().to_ascii_lowercase().as_str() {
            "stretch" => style.align_items = AlignItems::Stretch,
            "flex-start" | "start" => style.align_items = AlignItems::FlexStart,
            "flex-end" | "end" => style.align_items = AlignItems::FlexEnd,
            "center" => style.align_items = AlignItems::Center,
            "baseline" => style.align_items = AlignItems::Baseline,
            _ => {}
        },
        "align-self" => match val.trim().to_ascii_lowercase().as_str() {
            "auto" => style.align_self = AlignSelf::Auto,
            "stretch" => style.align_self = AlignSelf::Stretch,
            "flex-start" | "start" => style.align_self = AlignSelf::FlexStart,
            "flex-end" | "end" => style.align_self = AlignSelf::FlexEnd,
            "center" => style.align_self = AlignSelf::Center,
            "baseline" => style.align_self = AlignSelf::Baseline,
            _ => {}
        },
        "align-content" => match val.trim().to_ascii_lowercase().as_str() {
            "stretch" => style.align_content = AlignContent::Stretch,
            "flex-start" | "start" => style.align_content = AlignContent::FlexStart,
            "flex-end" | "end" => style.align_content = AlignContent::FlexEnd,
            "center" => style.align_content = AlignContent::Center,
            "space-between" => style.align_content = AlignContent::SpaceBetween,
            "space-around" => style.align_content = AlignContent::SpaceAround,
            _ => {}
        },
        "flex-grow" => {
            if let Ok(v) = val.trim().parse::<f32>() {
                if v >= 0.0 {
                    style.flex_grow = v;
                }
            }
        }
        "flex-shrink" => {
            if let Ok(v) = val.trim().parse::<f32>() {
                if v >= 0.0 {
                    style.flex_shrink = v;
                }
            }
        }
        "flex-basis" => {
            if let Some(l) = Length::parse(val) {
                style.flex_basis = l;
            }
        }
        "flex" => {
            let tokens: Vec<&str> = val.split_whitespace().collect();
            if tokens.len() == 1 {
                if let Ok(g) = tokens[0].parse::<f32>() {
                    style.flex_grow = g;
                    style.flex_shrink = 1.0;
                    style.flex_basis = Length::Px(0.0);
                } else if let Some(b) = Length::parse(tokens[0]) {
                    style.flex_basis = b;
                }
            } else if tokens.len() == 2 {
                if let Ok(g) = tokens[0].parse::<f32>() {
                    style.flex_grow = g;
                }
                if let Ok(s) = tokens[1].parse::<f32>() {
                    style.flex_shrink = s;
                } else if let Some(b) = Length::parse(tokens[1]) {
                    style.flex_basis = b;
                }
            } else if tokens.len() >= 3 {
                if let Ok(g) = tokens[0].parse::<f32>() {
                    style.flex_grow = g;
                }
                if let Ok(s) = tokens[1].parse::<f32>() {
                    style.flex_shrink = s;
                }
                if let Some(b) = Length::parse(tokens[2]) {
                    style.flex_basis = b;
                }
            }
        }
        "gap" | "grid-gap" => {
            let tokens: Vec<&str> = val.split_whitespace().collect();
            if tokens.len() == 1 {
                if let Some(l) = Length::parse(tokens[0]) {
                    style.row_gap = l;
                    style.column_gap = l;
                }
            } else if tokens.len() >= 2 {
                if let Some(r) = Length::parse(tokens[0]) {
                    style.row_gap = r;
                }
                if let Some(c) = Length::parse(tokens[1]) {
                    style.column_gap = c;
                }
            }
        }
        "row-gap" => {
            if let Some(l) = Length::parse(val) {
                style.row_gap = l;
            }
        }
        "column-gap" => {
            if let Some(l) = Length::parse(val) {
                style.column_gap = l;
            }
        }
        "order" => {
            if let Ok(o) = val.trim().parse::<i32>() {
                style.order = o;
            }
        }
        "grid-template-columns" => {
            style.grid_template_columns = GridTrack::parse_tracks(val);
        }
        "grid-template-rows" => {
            style.grid_template_rows = GridTrack::parse_tracks(val);
        }
        "grid-auto-flow" => match val.trim().to_ascii_lowercase().as_str() {
            "row" => style.grid_auto_flow = GridAutoFlow::Row,
            "column" => style.grid_auto_flow = GridAutoFlow::Column,
            "row dense" | "dense" => style.grid_auto_flow = GridAutoFlow::RowDense,
            "column dense" => style.grid_auto_flow = GridAutoFlow::ColumnDense,
            _ => {}
        },
        "grid-column-start" => {
            style.grid_column_start = GridPlacement::parse(val);
        }
        "grid-column-end" => {
            style.grid_column_end = GridPlacement::parse(val);
        }
        "grid-row-start" => {
            style.grid_row_start = GridPlacement::parse(val);
        }
        "grid-row-end" => {
            style.grid_row_end = GridPlacement::parse(val);
        }
        "grid-column" => {
            if let Some((s, e)) = val.split_once('/') {
                style.grid_column_start = GridPlacement::parse(s);
                style.grid_column_end = GridPlacement::parse(e);
            } else {
                style.grid_column_start = GridPlacement::parse(val);
            }
        }
        "grid-row" => {
            if let Some((s, e)) = val.split_once('/') {
                style.grid_row_start = GridPlacement::parse(s);
                style.grid_row_end = GridPlacement::parse(e);
            } else {
                style.grid_row_start = GridPlacement::parse(val);
            }
        }
        "float" => match val.trim().to_ascii_lowercase().as_str() {
            "none" => style.float = Float::None,
            "left" => style.float = Float::Left,
            "right" => style.float = Float::Right,
            _ => {}
        },
        "clear" => match val.trim().to_ascii_lowercase().as_str() {
            "none" => style.clear = Clear::None,
            "left" => style.clear = Clear::Left,
            "right" => style.clear = Clear::Right,
            "both" => style.clear = Clear::Both,
            _ => {}
        },
        // --- Writing Modes & Logical Properties (M026) ---
        "writing-mode" => match val.trim().to_ascii_lowercase().as_str() {
            "vertical-rl" => style.writing_mode = WritingMode::VerticalRl,
            "vertical-lr" => style.writing_mode = WritingMode::VerticalLr,
            _ => style.writing_mode = WritingMode::HorizontalTb,
        },
        "inline-size" => {
            if let Some(l) = Length::parse(val) {
                match style.writing_mode {
                    WritingMode::HorizontalTb => style.width = l,
                    WritingMode::VerticalRl | WritingMode::VerticalLr => style.height = l,
                }
            }
        }
        "block-size" => {
            if let Some(l) = Length::parse(val) {
                match style.writing_mode {
                    WritingMode::HorizontalTb => style.height = l,
                    WritingMode::VerticalRl | WritingMode::VerticalLr => style.width = l,
                }
            }
        }
        "min-inline-size" => {
            if let Some(l) = Length::parse(val) {
                match style.writing_mode {
                    WritingMode::HorizontalTb => style.min_width = l,
                    WritingMode::VerticalRl | WritingMode::VerticalLr => style.min_height = l,
                }
            }
        }
        "max-inline-size" => {
            if let Some(l) = Length::parse(val) {
                match style.writing_mode {
                    WritingMode::HorizontalTb => style.max_width = l,
                    WritingMode::VerticalRl | WritingMode::VerticalLr => style.max_height = l,
                }
            }
        }
        "margin-inline" => {
            if let Some(l) = Length::parse(val) {
                match style.writing_mode {
                    WritingMode::HorizontalTb => {
                        style.margin.left = l;
                        style.margin.right = l;
                    }
                    WritingMode::VerticalRl | WritingMode::VerticalLr => {
                        style.margin.top = l;
                        style.margin.bottom = l;
                    }
                }
            }
        }
        "margin-inline-start" => {
            if let Some(l) = Length::parse(val) {
                match style.writing_mode {
                    WritingMode::HorizontalTb => style.margin.left = l,
                    WritingMode::VerticalRl | WritingMode::VerticalLr => style.margin.top = l,
                }
            }
        }
        "margin-inline-end" => {
            if let Some(l) = Length::parse(val) {
                match style.writing_mode {
                    WritingMode::HorizontalTb => style.margin.right = l,
                    WritingMode::VerticalRl | WritingMode::VerticalLr => style.margin.bottom = l,
                }
            }
        }
        "margin-block" => {
            if let Some(l) = Length::parse(val) {
                match style.writing_mode {
                    WritingMode::HorizontalTb => {
                        style.margin.top = l;
                        style.margin.bottom = l;
                    }
                    WritingMode::VerticalRl | WritingMode::VerticalLr => {
                        style.margin.left = l;
                        style.margin.right = l;
                    }
                }
            }
        }
        "margin-block-start" => {
            if let Some(l) = Length::parse(val) {
                match style.writing_mode {
                    WritingMode::HorizontalTb => style.margin.top = l,
                    WritingMode::VerticalRl | WritingMode::VerticalLr => style.margin.left = l,
                }
            }
        }
        "margin-block-end" => {
            if let Some(l) = Length::parse(val) {
                match style.writing_mode {
                    WritingMode::HorizontalTb => style.margin.bottom = l,
                    WritingMode::VerticalRl | WritingMode::VerticalLr => style.margin.right = l,
                }
            }
        }
        "padding-inline" => {
            if let Some(l) = Length::parse(val) {
                match style.writing_mode {
                    WritingMode::HorizontalTb => {
                        style.padding.left = l;
                        style.padding.right = l;
                    }
                    WritingMode::VerticalRl | WritingMode::VerticalLr => {
                        style.padding.top = l;
                        style.padding.bottom = l;
                    }
                }
            }
        }
        "padding-inline-start" => {
            if let Some(l) = Length::parse(val) {
                match style.writing_mode {
                    WritingMode::HorizontalTb => style.padding.left = l,
                    WritingMode::VerticalRl | WritingMode::VerticalLr => style.padding.top = l,
                }
            }
        }
        "padding-inline-end" => {
            if let Some(l) = Length::parse(val) {
                match style.writing_mode {
                    WritingMode::HorizontalTb => style.padding.right = l,
                    WritingMode::VerticalRl | WritingMode::VerticalLr => style.padding.bottom = l,
                }
            }
        }
        "padding-block" => {
            if let Some(l) = Length::parse(val) {
                match style.writing_mode {
                    WritingMode::HorizontalTb => {
                        style.padding.top = l;
                        style.padding.bottom = l;
                    }
                    WritingMode::VerticalRl | WritingMode::VerticalLr => {
                        style.padding.left = l;
                        style.padding.right = l;
                    }
                }
            }
        }
        "padding-block-start" => {
            if let Some(l) = Length::parse(val) {
                match style.writing_mode {
                    WritingMode::HorizontalTb => style.padding.top = l,
                    WritingMode::VerticalRl | WritingMode::VerticalLr => style.padding.left = l,
                }
            }
        }
        "padding-block-end" => {
            if let Some(l) = Length::parse(val) {
                match style.writing_mode {
                    WritingMode::HorizontalTb => style.padding.bottom = l,
                    WritingMode::VerticalRl | WritingMode::VerticalLr => style.padding.right = l,
                }
            }
        }
        // --- Container Queries (M026) ---
        "container-type" => match val.trim().to_ascii_lowercase().as_str() {
            "size" => style.container_type = ContainerType::Size,
            "inline-size" => style.container_type = ContainerType::InlineSize,
            _ => style.container_type = ContainerType::Normal,
        },
        "container-name" => {
            let name = val.trim();
            if !name.is_empty() && !name.eq_ignore_ascii_case("none") {
                style.container_name = Some(name.to_string());
            } else {
                style.container_name = None;
            }
        }
        "container" => {
            let parts: Vec<&str> = val.split('/').collect();
            if let Some(name) = parts.first() {
                let name = name.trim();
                if !name.is_empty() && !name.eq_ignore_ascii_case("none") {
                    style.container_name = Some(name.to_string());
                }
            }
            if let Some(type_str) = parts.get(1) {
                match type_str.trim().to_ascii_lowercase().as_str() {
                    "size" => style.container_type = ContainerType::Size,
                    "inline-size" => style.container_type = ContainerType::InlineSize,
                    _ => style.container_type = ContainerType::Normal,
                }
            }
        }
        // --- Fragmentation (M026) ---
        "break-before" => match val.trim().to_ascii_lowercase().as_str() {
            "avoid" => style.break_before = BreakValue::Avoid,
            "column" => style.break_before = BreakValue::Column,
            "page" => style.break_before = BreakValue::Page,
            _ => style.break_before = BreakValue::Auto,
        },
        "break-after" => match val.trim().to_ascii_lowercase().as_str() {
            "avoid" => style.break_after = BreakValue::Avoid,
            "column" => style.break_after = BreakValue::Column,
            "page" => style.break_after = BreakValue::Page,
            _ => style.break_after = BreakValue::Auto,
        },
        "break-inside" => match val.trim().to_ascii_lowercase().as_str() {
            "avoid" => style.break_inside = BreakValue::Avoid,
            _ => style.break_inside = BreakValue::Auto,
        },
        // --- Box & Text Shadows (M026) ---
        "box-shadow" => {
            let s = val.trim();
            if !s.eq_ignore_ascii_case("none") && !s.is_empty() {
                let tokens: Vec<&str> = s.split_whitespace().collect();
                if tokens.len() >= 2 {
                    let ox = Length::parse(tokens[0])
                        .and_then(|l| l.to_px(style.font_size, 16.0, None))
                        .unwrap_or(0.0);
                    let oy = Length::parse(tokens[1])
                        .and_then(|l| l.to_px(style.font_size, 16.0, None))
                        .unwrap_or(0.0);
                    let blur = if tokens.len() >= 3 {
                        Length::parse(tokens[2])
                            .and_then(|l| l.to_px(style.font_size, 16.0, None))
                            .unwrap_or(0.0)
                    } else {
                        0.0
                    };
                    let color = if tokens.len() >= 4 {
                        Color::parse(tokens[3]).unwrap_or(Color::BLACK)
                    } else {
                        Color::BLACK
                    };
                    style.box_shadow.push(BoxShadow {
                        inset: s.contains("inset"),
                        offset_x: ox,
                        offset_y: oy,
                        blur_radius: blur,
                        spread_radius: 0.0,
                        color,
                    });
                }
            }
        }
        "text-shadow" => {
            let s = val.trim();
            if !s.eq_ignore_ascii_case("none") && !s.is_empty() {
                let tokens: Vec<&str> = s.split_whitespace().collect();
                if tokens.len() >= 2 {
                    let ox = Length::parse(tokens[0])
                        .and_then(|l| l.to_px(style.font_size, 16.0, None))
                        .unwrap_or(0.0);
                    let oy = Length::parse(tokens[1])
                        .and_then(|l| l.to_px(style.font_size, 16.0, None))
                        .unwrap_or(0.0);
                    let blur = if tokens.len() >= 3 {
                        Length::parse(tokens[2])
                            .and_then(|l| l.to_px(style.font_size, 16.0, None))
                            .unwrap_or(0.0)
                    } else {
                        0.0
                    };
                    let color = if tokens.len() >= 4 {
                        Color::parse(tokens[3]).unwrap_or(Color::BLACK)
                    } else {
                        Color::BLACK
                    };
                    style.text_shadow.push(TextShadow {
                        offset_x: ox,
                        offset_y: oy,
                        blur_radius: blur,
                        color,
                    });
                }
            }
        }
        _ => {}
    }
}
