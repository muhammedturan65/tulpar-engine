//! Typography, Font Management, Shaping, and Text Selection Subsystem.

pub mod font_cache;
pub mod selection;
pub mod shaping;

pub use font_cache::{FontCache, FontFace, FontFormat};
pub use selection::{CaretCalculator, CaretGeometry, TextSelection};
pub use shaping::{
    ArabicJoiningForm, ArabicShaper, BidiSegmenter, Direction, FontShaper, Glyph, GlyphRun, Script,
};
