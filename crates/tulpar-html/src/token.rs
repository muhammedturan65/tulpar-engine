//! HTML tokens emitted by the tokenizer according to WHATWG HTML specification.

use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DoctypeToken {
    pub name: Option<String>,
    pub public_id: Option<String>,
    pub system_id: Option<String>,
    pub force_quirks: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagToken {
    pub name: String,
    pub is_end_tag: bool,
    pub self_closing: bool,
    pub attributes: HashMap<String, String>,
}

impl TagToken {
    pub fn new_start(name: impl Into<String>) -> Self {
        Self {
            name: name.into().to_ascii_lowercase(),
            is_end_tag: false,
            self_closing: false,
            attributes: HashMap::new(),
        }
    }

    pub fn new_end(name: impl Into<String>) -> Self {
        Self {
            name: name.into().to_ascii_lowercase(),
            is_end_tag: true,
            self_closing: false,
            attributes: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    Doctype(DoctypeToken),
    StartTag(TagToken),
    EndTag(TagToken),
    Comment(String),
    Character(char),
    EndOfFile,
}
