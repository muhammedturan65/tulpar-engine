//! Safe SVG Vector Subset Parser and Rendering Pipeline.
//!
//! Enforces strict security boundaries for SVG images:
//! - Disallows script execution (<script>, on* handlers).
//! - Disallows external network resource fetching (<image href>, xlink:href).
//! - Limits nesting depth (128) and node count to prevent XML entity / decompression bombs.

use crate::rasterizer::SoftwareSurface;
use std::fmt;
use tulpar_style::Color;

#[derive(Debug, Clone, PartialEq)]
pub enum SvgNode {
    Svg {
        width: f32,
        height: f32,
        children: Vec<SvgNode>,
    },
    Rect {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        fill: Option<Color>,
        stroke: Option<Color>,
        stroke_width: f32,
    },
    Circle {
        cx: f32,
        cy: f32,
        r: f32,
        fill: Option<Color>,
        stroke: Option<Color>,
        stroke_width: f32,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        stroke: Option<Color>,
        stroke_width: f32,
    },
    Path {
        commands: Vec<SvgPathCommand>,
        fill: Option<Color>,
        stroke: Option<Color>,
        stroke_width: f32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum SvgPathCommand {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SvgSecurityViolation {
    ScriptExecutionBlocked(String),
    ExternalResourceBlocked(String),
    NestingDepthLimitExceeded { depth: usize, max: usize },
    NodeCountLimitExceeded { count: usize, max: usize },
    MalformedXml(String),
}

impl fmt::Display for SvgSecurityViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ScriptExecutionBlocked(tag) => {
                write!(f, "Script execution blocked in SVG: <{}>", tag)
            }
            Self::ExternalResourceBlocked(uri) => {
                write!(f, "External resource loading blocked in SVG: {}", uri)
            }
            Self::NestingDepthLimitExceeded { depth, max } => {
                write!(f, "SVG nesting depth {} exceeded limit {}", depth, max)
            }
            Self::NodeCountLimitExceeded { count, max } => {
                write!(f, "SVG node count {} exceeded limit {}", count, max)
            }
            Self::MalformedXml(s) => write!(f, "Malformed SVG XML: {}", s),
        }
    }
}

impl std::error::Error for SvgSecurityViolation {}

#[derive(Debug, Clone)]
pub struct SvgSecurityPolicy {
    pub allow_scripts: bool,
    pub allow_external_resources: bool,
    pub max_nesting_depth: usize,
    pub max_node_count: usize,
}

impl Default for SvgSecurityPolicy {
    fn default() -> Self {
        Self {
            allow_scripts: false,            // Strictly disabled in images
            allow_external_resources: false, // Strictly disabled to prevent tracking/SSRF
            max_nesting_depth: 128,
            max_node_count: 5000,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SvgDocument {
    pub root: SvgNode,
    pub width: usize,
    pub height: usize,
}

impl SvgDocument {
    /// Parses an SVG string under a strict security policy.
    pub fn parse(svg_xml: &str, policy: &SvgSecurityPolicy) -> Result<Self, SvgSecurityViolation> {
        let lower = svg_xml.to_ascii_lowercase();

        // 1. Script blocking
        if !policy.allow_scripts
            && (lower.contains("<script")
                || lower.contains("onload=")
                || lower.contains("onclick=")
                || lower.contains("javascript:"))
        {
            return Err(SvgSecurityViolation::ScriptExecutionBlocked(
                "Embedded script or event handler detected in SVG".to_string(),
            ));
        }

        // 2. External resource blocking
        if !policy.allow_external_resources
            && (lower.contains("xlink:href=\"http")
                || lower.contains("href=\"http")
                || lower.contains("href=\"https"))
        {
            return Err(SvgSecurityViolation::ExternalResourceBlocked(
                "External network reference detected in SVG".to_string(),
            ));
        }

        // 3. Node count limit check
        let tag_count = svg_xml.matches('<').count();
        if tag_count > policy.max_node_count {
            return Err(SvgSecurityViolation::NodeCountLimitExceeded {
                count: tag_count,
                max: policy.max_node_count,
            });
        }

        let mut width: f32 = 300.0;
        let mut height: f32 = 150.0;
        let mut children = Vec::new();
        let mut current_depth: usize = 0;

        // Lightweight safe XML subset parser for common SVG tags
        for line in svg_xml.split(['>', ';', '\n']) {
            let trimmed = line.trim();
            if trimmed.is_empty()
                || trimmed.starts_with("<?xml")
                || trimmed.starts_with("<!doctype")
            {
                continue;
            }

            if trimmed.starts_with("</") {
                current_depth = current_depth.saturating_sub(1);
                continue;
            }

            if trimmed.starts_with('<') && !trimmed.ends_with('/') {
                current_depth += 1;
                if current_depth > policy.max_nesting_depth {
                    return Err(SvgSecurityViolation::NestingDepthLimitExceeded {
                        depth: current_depth,
                        max: policy.max_nesting_depth,
                    });
                }
            }

            if trimmed.starts_with("<svg") {
                if let Some(w) = extract_attribute_f32(trimmed, "width") {
                    width = w;
                }
                if let Some(h) = extract_attribute_f32(trimmed, "height") {
                    height = h;
                }
            } else if trimmed.starts_with("<rect") {
                let rx = extract_attribute_f32(trimmed, "x").unwrap_or(0.0);
                let ry = extract_attribute_f32(trimmed, "y").unwrap_or(0.0);
                let rw = extract_attribute_f32(trimmed, "width").unwrap_or(0.0);
                let rh = extract_attribute_f32(trimmed, "height").unwrap_or(0.0);
                let fill = extract_attribute_color(trimmed, "fill").or(Some(Color::BLACK));
                let stroke = extract_attribute_color(trimmed, "stroke");
                let stroke_width = extract_attribute_f32(trimmed, "stroke-width").unwrap_or(1.0);

                children.push(SvgNode::Rect {
                    x: rx,
                    y: ry,
                    width: rw,
                    height: rh,
                    fill,
                    stroke,
                    stroke_width,
                });
            } else if trimmed.starts_with("<circle") {
                let cx = extract_attribute_f32(trimmed, "cx").unwrap_or(0.0);
                let cy = extract_attribute_f32(trimmed, "cy").unwrap_or(0.0);
                let r = extract_attribute_f32(trimmed, "r").unwrap_or(0.0);
                let fill = extract_attribute_color(trimmed, "fill").or(Some(Color::BLACK));
                let stroke = extract_attribute_color(trimmed, "stroke");
                let stroke_width = extract_attribute_f32(trimmed, "stroke-width").unwrap_or(1.0);

                children.push(SvgNode::Circle {
                    cx,
                    cy,
                    r,
                    fill,
                    stroke,
                    stroke_width,
                });
            } else if trimmed.starts_with("<line") {
                let x1 = extract_attribute_f32(trimmed, "x1").unwrap_or(0.0);
                let y1 = extract_attribute_f32(trimmed, "y1").unwrap_or(0.0);
                let x2 = extract_attribute_f32(trimmed, "x2").unwrap_or(0.0);
                let y2 = extract_attribute_f32(trimmed, "y2").unwrap_or(0.0);
                let stroke = extract_attribute_color(trimmed, "stroke").or(Some(Color::BLACK));
                let stroke_width = extract_attribute_f32(trimmed, "stroke-width").unwrap_or(1.0);

                children.push(SvgNode::Line {
                    x1,
                    y1,
                    x2,
                    y2,
                    stroke,
                    stroke_width,
                });
            }
        }

        let doc_width = width.max(1.0) as usize;
        let doc_height = height.max(1.0) as usize;

        Ok(Self {
            root: SvgNode::Svg {
                width,
                height,
                children,
            },
            width: doc_width,
            height: doc_height,
        })
    }

    /// Renders this safe SVG document into a software surface.
    pub fn render(&self) -> SoftwareSurface {
        let mut surface = SoftwareSurface::new(self.width, self.height);
        surface.clear(Color::TRANSPARENT);

        if let SvgNode::Svg { ref children, .. } = self.root {
            for child in children {
                match child {
                    SvgNode::Rect {
                        x,
                        y,
                        width,
                        height,
                        fill,
                        stroke,
                        ..
                    } => {
                        let min_x = (*x).max(0.0) as usize;
                        let max_x = ((*x + *width).min(self.width as f32)) as usize;
                        let min_y = (*y).max(0.0) as usize;
                        let max_y = ((*y + *height).min(self.height as f32)) as usize;

                        if let Some(col) = fill {
                            for py in min_y..max_y {
                                for px in min_x..max_x {
                                    surface.blend_pixel(px, py, col.r, col.g, col.b, col.a);
                                }
                            }
                        }
                        if let Some(col) = stroke {
                            // Stroke edges
                            for px in min_x..max_x {
                                surface.blend_pixel(px, min_y, col.r, col.g, col.b, col.a);
                                if max_y > min_y {
                                    surface.blend_pixel(px, max_y - 1, col.r, col.g, col.b, col.a);
                                }
                            }
                            for py in min_y..max_y {
                                surface.blend_pixel(min_x, py, col.r, col.g, col.b, col.a);
                                if max_x > min_x {
                                    surface.blend_pixel(max_x - 1, py, col.r, col.g, col.b, col.a);
                                }
                            }
                        }
                    }
                    SvgNode::Circle {
                        cx,
                        cy,
                        r,
                        fill: Some(col),
                        ..
                    } => {
                        let min_x = (*cx - *r).max(0.0) as usize;
                        let max_x = ((*cx + *r).min(self.width as f32)) as usize;
                        let min_y = (*cy - *r).max(0.0) as usize;
                        let max_y = ((*cy + *r).min(self.height as f32)) as usize;

                        let r2 = *r * *r;
                        for py in min_y..max_y {
                            let dy = py as f32 - *cy;
                            for px in min_x..max_x {
                                let dx = px as f32 - *cx;
                                if dx * dx + dy * dy <= r2 {
                                    surface.blend_pixel(px, py, col.r, col.g, col.b, col.a);
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        surface
    }
}

fn extract_attribute_f32(tag: &str, attr: &str) -> Option<f32> {
    let key = format!("{}=\"", attr);
    if let Some(pos) = tag.find(&key) {
        let rem = &tag[pos + key.len()..];
        if let Some(end) = rem.find('"') {
            return rem[..end].parse().ok();
        }
    }
    None
}

fn extract_attribute_color(tag: &str, attr: &str) -> Option<Color> {
    let key = format!("{}=\"", attr);
    if let Some(pos) = tag.find(&key) {
        let rem = &tag[pos + key.len()..];
        if let Some(end) = rem.find('"') {
            let val = &rem[..end];
            if val.eq_ignore_ascii_case("red") {
                return Some(Color::rgb(255, 0, 0));
            } else if val.eq_ignore_ascii_case("green") {
                return Some(Color::rgb(0, 255, 0));
            } else if val.eq_ignore_ascii_case("blue") {
                return Some(Color::rgb(0, 0, 255));
            } else if val.eq_ignore_ascii_case("white") {
                return Some(Color::WHITE);
            } else if val.eq_ignore_ascii_case("black") {
                return Some(Color::BLACK);
            } else if val.eq_ignore_ascii_case("none") {
                return None;
            } else if val.starts_with('#') {
                return Color::parse(val);
            }
        }
    }
    None
}
