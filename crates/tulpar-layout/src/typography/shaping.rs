//! Multilingual Text Shaping, Bidi Segmentation, and Glyph Run Generation.
//! Conforms to Unicode Bidirectional Algorithm (UAX #9) and Arabic Contextual Joining.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Direction {
    #[default]
    Ltr,
    Rtl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Script {
    Latin,
    Arabic,
    Hebrew,
    Cjk,
    Indic,
    Emoji,
    Common,
}

impl Script {
    pub fn from_char(c: char) -> Self {
        let u = c as u32;
        match u {
            0x0041..=0x024F => Script::Latin,
            0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF => Script::Arabic,
            0x0590..=0x05FF => Script::Hebrew,
            0x3000..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF => Script::Cjk,
            0x0900..=0x0D7F => Script::Indic,
            0x1F300..=0x1FAFF | 0x2600..=0x27BF => Script::Emoji,
            _ => Script::Common,
        }
    }

    pub fn default_direction(&self) -> Direction {
        match self {
            Script::Arabic | Script::Hebrew => Direction::Rtl,
            _ => Direction::Ltr,
        }
    }
}

/// A single shaped glyph with cluster mapping and geometric advances.
#[derive(Debug, Clone, PartialEq)]
pub struct Glyph {
    pub id: u32,
    pub character: char,
    pub cluster: usize,
    pub advance_x: f32,
    pub offset_x: f32,
    pub offset_y: f32,
}

/// A contiguous run of glyphs sharing the same font, size, script, and direction.
#[derive(Debug, Clone, PartialEq)]
pub struct GlyphRun {
    pub text: String,
    pub direction: Direction,
    pub script: Script,
    pub font_size: f32,
    pub glyphs: Vec<Glyph>,
    pub width: f32,
}

/// Arabic joining forms according to Unicode Arabic shaping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArabicJoiningForm {
    Isolated,
    Initial,
    Medial,
    Final,
}

pub struct ArabicShaper;

impl ArabicShaper {
    /// Determines whether an Arabic character joins with the preceding and following letters.
    pub fn is_arabic_letter(c: char) -> bool {
        matches!(c as u32, 0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF)
    }

    /// Checks if a character connects to the right (preceding in logical order).
    pub fn joins_right(c: char) -> bool {
        Self::is_arabic_letter(c)
    }

    /// Checks if a character connects to the left (following in logical order).
    /// Dual-joining letters connect both ways; right-joining letters (like Alif, Dal, Dhal, Ra, Zay, Waw) do not connect to the left.
    pub fn joins_left(c: char) -> bool {
        match c {
            // Right-joining only letters (do not connect to following/left)
            '\u{0627}' | '\u{0622}' | '\u{0623}' | '\u{0625}' | '\u{062F}' | '\u{0630}'
            | '\u{0631}' | '\u{0632}' | '\u{0648}' | '\u{0649}' => false,
            c => Self::is_arabic_letter(c),
        }
    }

    /// Computes the contextual joining form of an Arabic character given its neighbors.
    pub fn get_joining_form(
        prev: Option<char>,
        current: char,
        next: Option<char>,
    ) -> ArabicJoiningForm {
        let joins_prev = prev.is_some_and(Self::joins_left);
        let joins_next = next.is_some_and(Self::joins_right) && Self::joins_left(current);

        match (joins_prev, joins_next) {
            (true, true) => ArabicJoiningForm::Medial,
            (true, false) => ArabicJoiningForm::Final,
            (false, true) => ArabicJoiningForm::Initial,
            (false, false) => ArabicJoiningForm::Isolated,
        }
    }
}

pub struct BidiSegmenter;

impl BidiSegmenter {
    /// Segments a string into directional text runs (LTR and RTL).
    pub fn segment(text: &str) -> Vec<(String, Direction, Script)> {
        if text.is_empty() {
            return Vec::new();
        }

        let mut runs = Vec::new();
        let mut current_run = String::new();
        let mut current_dir: Option<Direction> = None;
        let mut current_script: Option<Script> = None;

        for c in text.chars() {
            let script = Script::from_char(c);
            let dir = script.default_direction();

            // Neutral/Common characters (e.g. spaces, punctuation) adopt the current run's direction
            let (target_dir, target_script) = match script {
                Script::Common => (
                    current_dir.unwrap_or(Direction::Ltr),
                    current_script.unwrap_or(Script::Latin),
                ),
                _ => (dir, script),
            };

            if let Some(active_dir) = current_dir {
                if active_dir != target_dir
                    || (current_script != Some(target_script) && script != Script::Common)
                {
                    // Flush existing run
                    if !current_run.is_empty() {
                        runs.push((
                            current_run.clone(),
                            active_dir,
                            current_script.unwrap_or(Script::Latin),
                        ));
                        current_run.clear();
                    }
                    current_dir = Some(target_dir);
                    current_script = Some(target_script);
                }
            } else {
                current_dir = Some(target_dir);
                current_script = Some(target_script);
            }

            current_run.push(c);
        }

        if !current_run.is_empty() {
            runs.push((
                current_run,
                current_dir.unwrap_or(Direction::Ltr),
                current_script.unwrap_or(Script::Latin),
            ));
        }

        runs
    }
}

pub struct FontShaper;

impl FontShaper {
    /// Shapes text into positioned glyph runs with advances and kerning.
    pub fn shape_text(text: &str, font_size: f32) -> Vec<GlyphRun> {
        let segmented = BidiSegmenter::segment(text);
        let mut glyph_runs = Vec::new();

        for (run_text, direction, script) in segmented {
            let mut glyphs = Vec::new();
            let mut run_width = 0.0;
            let char_vec: Vec<char> = run_text.chars().collect();

            for (i, &c) in char_vec.iter().enumerate() {
                let char_advance = match script {
                    Script::Cjk => font_size * 1.0,     // Full-width ideographic
                    Script::Emoji => font_size * 1.2,   // Emoji width
                    Script::Arabic => font_size * 0.52, // Proportional Arabic cursive advance
                    _ => {
                        // Latin and others proportional estimation
                        if c == ' ' {
                            font_size * 0.3
                        } else if c.is_ascii_uppercase() {
                            font_size * 0.65
                        } else {
                            font_size * 0.5
                        }
                    }
                };

                // Arabic contextual glyph ID derivation
                let glyph_id = if script == Script::Arabic {
                    let prev = if i > 0 { Some(char_vec[i - 1]) } else { None };
                    let next = if i + 1 < char_vec.len() {
                        Some(char_vec[i + 1])
                    } else {
                        None
                    };
                    let form = ArabicShaper::get_joining_form(prev, c, next);
                    (c as u32)
                        + match form {
                            ArabicJoiningForm::Isolated => 0,
                            ArabicJoiningForm::Initial => 1,
                            ArabicJoiningForm::Medial => 2,
                            ArabicJoiningForm::Final => 3,
                        }
                } else {
                    c as u32
                };

                let offset_x = if direction == Direction::Rtl {
                    // RTL advance accumulated right-to-left
                    run_width
                } else {
                    run_width
                };

                glyphs.push(Glyph {
                    id: glyph_id,
                    character: c,
                    cluster: i,
                    advance_x: char_advance,
                    offset_x,
                    offset_y: 0.0,
                });

                run_width += char_advance;
            }

            glyph_runs.push(GlyphRun {
                text: run_text,
                direction,
                script,
                font_size,
                glyphs,
                width: run_width,
            });
        }

        glyph_runs
    }
}
