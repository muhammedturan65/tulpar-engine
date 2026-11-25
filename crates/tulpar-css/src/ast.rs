//! CSS AST and Stylesheet representation.

use crate::token::CssToken;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum OriginKind {
    UserAgent,
    User,
    #[default]
    Author,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Declaration {
    pub name: String,
    pub value_tokens: Vec<CssToken>,
    pub value_str: String,
    pub important: bool,
}

impl Declaration {
    pub fn new(name: impl Into<String>, value_tokens: Vec<CssToken>, important: bool) -> Self {
        let n = name.into();
        let mut val_str = String::new();
        for (i, t) in value_tokens.iter().enumerate() {
            if i > 0 {
                val_str.push(' ');
            }
            match t {
                CssToken::Ident(s) | CssToken::String(s) => val_str.push_str(s),
                CssToken::Number { value, .. } => val_str.push_str(&value.to_string()),
                CssToken::Percentage(p) => val_str.push_str(&format!("{}%", p)),
                CssToken::Dimension { value, unit } => {
                    val_str.push_str(&format!("{}{}", value, unit))
                }
                CssToken::Hash { value, .. } => val_str.push_str(&format!("#{}", value)),
                CssToken::Url(u) => val_str.push_str(&format!("url({})", u)),
                CssToken::Function(f) => val_str.push_str(&format!("{}(", f)),
                CssToken::Delim(c) => val_str.push(*c),
                CssToken::Comma => val_str.push(','),
                CssToken::Colon => val_str.push(':'),
                CssToken::OpenParen => val_str.push('('),
                CssToken::CloseParen => val_str.push(')'),
                CssToken::OpenSquare => val_str.push('['),
                CssToken::CloseSquare => val_str.push(']'),
                _ => {}
            }
        }
        Self {
            name: n.to_ascii_lowercase(),
            value_tokens,
            value_str: val_str.trim().to_string(),
            important,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QualifiedRule {
    pub selector_str: String,
    pub declarations: Vec<Declaration>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AtRule {
    pub name: String,
    pub prelude: String,
    pub declarations: Vec<Declaration>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Rule {
    Qualified(QualifiedRule),
    At(AtRule),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StyleSheet {
    pub origin: OriginKind,
    pub rules: Vec<Rule>,
    pub disabled: bool,
}

impl StyleSheet {
    pub fn new(origin: OriginKind) -> Self {
        Self {
            origin,
            rules: Vec::new(),
            disabled: false,
        }
    }
}
