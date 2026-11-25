//! Text measurement, font metrics, and deterministic line breaking.

use tulpar_core::Size;

/// Font metrics configuration for text measurement and layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FontMetrics {
    pub font_size: f32,
    pub line_height: f32,
    pub avg_char_width: f32,
}

impl Default for FontMetrics {
    fn default() -> Self {
        Self::from_font_size(16.0)
    }
}

impl FontMetrics {
    /// Constructs font metrics derived from a given CSS font-size in pixels.
    pub fn from_font_size(font_size: f32) -> Self {
        let fs = if font_size <= 0.0 { 16.0 } else { font_size };
        Self {
            font_size: fs,
            line_height: fs * 1.2,
            avg_char_width: fs * 0.55,
        }
    }

    /// Measures the dimensions of a single-line string.
    pub fn measure_str(&self, s: &str) -> Size<f32> {
        let char_count = s.chars().count();
        Size::new(char_count as f32 * self.avg_char_width, self.line_height)
    }

    /// Breaks a text into lines such that each line does not exceed `max_width` (if max_width > 0).
    pub fn break_lines(&self, text: &str, max_width: f32) -> Vec<TextLine> {
        if text.trim().is_empty() {
            return Vec::new();
        }

        let words: Vec<&str> = text.split_whitespace().collect();
        if words.is_empty() {
            return Vec::new();
        }

        // If unbounded width or zero, return single line
        if max_width <= 0.0 {
            let line_str = words.join(" ");
            let width = self.measure_str(&line_str).width;
            return vec![TextLine {
                text: line_str,
                width,
                height: self.line_height,
            }];
        }

        let space_width = self.avg_char_width * 0.5;
        let mut lines = Vec::new();
        let mut current_words = Vec::new();
        let mut current_width = 0.0;

        for word in words {
            let word_w = word.chars().count() as f32 * self.avg_char_width;
            let added_w = if current_words.is_empty() {
                word_w
            } else {
                space_width + word_w
            };

            if current_width + added_w > max_width && !current_words.is_empty() {
                // Emit current line
                let line_str = current_words.join(" ");
                lines.push(TextLine {
                    text: line_str,
                    width: current_width,
                    height: self.line_height,
                });
                current_words.clear();
                current_words.push(word);
                current_width = word_w;
            } else {
                current_words.push(word);
                current_width += added_w;
            }
        }

        if !current_words.is_empty() {
            let line_str = current_words.join(" ");
            lines.push(TextLine {
                text: line_str,
                width: current_width,
                height: self.line_height,
            });
        }

        lines
    }
}

/// A formatted line of text resulting from line breaking.
#[derive(Debug, Clone, PartialEq)]
pub struct TextLine {
    pub text: String,
    pub width: f32,
    pub height: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_font_metrics_and_line_breaking() {
        let metrics = FontMetrics::from_font_size(10.0);
        // avg_char_width = 5.5, line_height = 12.0
        assert_eq!(metrics.avg_char_width, 5.5);
        assert_eq!(metrics.line_height, 12.0);

        let sz = metrics.measure_str("Hello");
        assert_eq!(sz.width, 5.0 * 5.5);
        assert_eq!(sz.height, 12.0);

        // Break lines with 50px max width
        let lines = metrics.break_lines("Hello world this is a test", 50.0);
        assert!(lines.len() > 1);
        for line in &lines {
            assert!(line.width <= 50.0 || line.text.split_whitespace().count() == 1);
        }
    }
}
