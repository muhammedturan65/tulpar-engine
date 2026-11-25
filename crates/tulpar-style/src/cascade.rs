//! CSS Cascade and property application according to CSS Cascading and Inheritance Level 4.

use crate::computed::ComputedStyle;
use crate::values::{BoxSizing, Color, Display, Length, Overflow, Position, RectLengths};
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
        _ => {}
    }
}
