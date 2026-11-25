//! CSS Token definitions according to W3C CSS Syntax Module Level 3.

#[derive(Debug, Clone, PartialEq)]
pub enum CssToken {
    Ident(String),
    Function(String),
    AtKeyword(String),
    Hash { value: String, is_id: bool },
    String(String),
    Url(String),
    Delim(char),
    Number { value: f32, is_integer: bool },
    Percentage(f32),
    Dimension { value: f32, unit: String },
    Whitespace,
    Colon,
    Semicolon,
    Comma,
    OpenSquare,
    CloseSquare,
    OpenParen,
    CloseParen,
    OpenCurly,
    CloseCurly,
    Comment(String),
    EndOfFile,
}
