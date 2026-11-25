//! WHATWG compliant state-machine based HTML Tokenizer.

use crate::entities::{decode_named_entity, decode_numeric_entity};
use crate::token::{DoctypeToken, TagToken, Token};
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenizerState {
    Data,
    Rcdata,
    Rawtext,
    ScriptData,
    TagOpen,
    EndTagOpen,
    TagName,
    RcdataLessThanSign,
    RcdataEndTagOpen,
    RcdataEndTagName,
    RawtextLessThanSign,
    RawtextEndTagOpen,
    RawtextEndTagName,
    ScriptDataLessThanSign,
    ScriptDataEndTagOpen,
    ScriptDataEndTagName,
    BeforeAttributeName,
    AttributeName,
    AfterAttributeName,
    BeforeAttributeValue,
    AttributeValueDoubleQuoted,
    AttributeValueSingleQuoted,
    AttributeValueUnquoted,
    AfterAttributeValueQuoted,
    SelfClosingStartTag,
    BogusComment,
    MarkupDeclarationOpen,
    CommentStart,
    Comment,
    CommentEndDash,
    CommentEnd,
    Doctype,
    BeforeDoctypeName,
    DoctypeName,
    AfterDoctypeName,
    BogusDoctype,
}

pub struct Tokenizer<'a> {
    chars: std::str::Chars<'a>,
    state: TokenizerState,
    reconsume: Vec<char>,
    emitted_tokens: VecDeque<Token>,
    // Working buffers
    current_tag: Option<TagToken>,
    current_attr_name: String,
    current_attr_val: String,
    current_comment: String,
    current_doctype: DoctypeToken,
    appropriate_end_tag: String,
    temp_buffer: String,
}

impl<'a> Tokenizer<'a> {
    pub fn new(input: &'a str) -> Self {
        Self {
            chars: input.chars(),
            state: TokenizerState::Data,
            reconsume: Vec::with_capacity(8),
            emitted_tokens: VecDeque::new(),
            current_tag: None,
            current_attr_name: String::new(),
            current_attr_val: String::new(),
            current_comment: String::new(),
            current_doctype: DoctypeToken::default(),
            appropriate_end_tag: String::new(),
            temp_buffer: String::new(),
        }
    }

    pub fn set_state(&mut self, state: TokenizerState) {
        self.state = state;
    }

    pub fn set_appropriate_end_tag(&mut self, tag_name: &str) {
        self.appropriate_end_tag = tag_name.to_ascii_lowercase();
    }

    fn next_char(&mut self) -> Option<char> {
        if let Some(c) = self.reconsume.pop() {
            Some(c)
        } else {
            self.chars.next()
        }
    }

    fn reconsume(&mut self, c: char) {
        self.reconsume.push(c);
    }

    fn emit(&mut self, token: Token) {
        self.emitted_tokens.push_back(token);
    }

    fn emit_current_tag(&mut self) {
        if let Some(mut tag) = self.current_tag.take() {
            // Save last attribute if any pending
            if !self.current_attr_name.is_empty() {
                tag.attributes
                    .entry(self.current_attr_name.clone())
                    .or_insert_with(|| self.current_attr_val.clone());
                self.current_attr_name.clear();
                self.current_attr_val.clear();
            }

            if tag.is_end_tag {
                self.emit(Token::EndTag(tag));
            } else {
                self.appropriate_end_tag = tag.name.clone();
                self.emit(Token::StartTag(tag));
            }
        }
    }

    fn flush_attribute(&mut self) {
        if let Some(tag) = self.current_tag.as_mut() {
            if !self.current_attr_name.is_empty() {
                tag.attributes
                    .entry(self.current_attr_name.clone())
                    .or_insert_with(|| self.current_attr_val.clone());
                self.current_attr_name.clear();
                self.current_attr_val.clear();
            }
        }
    }

    /// Consumes and decodes a character reference (&amp;, &#123;, &#x1F;)
    fn consume_character_reference(&mut self, additional_allowed: Option<char>) -> Vec<char> {
        let mut buf = String::new();
        let mut chars_peek = self.chars.clone();

        match chars_peek.next() {
            None => return vec!['&'],
            Some('\t') | Some('\n') | Some('\u{000C}') | Some(' ') | Some('<') | Some('&') => {
                return vec!['&']
            }
            Some(c) if Some(c) == additional_allowed => return vec!['&'],
            Some('#') => {
                // Numeric entity
                self.next_char(); // Consume '#'
                let mut is_hex = false;
                let mut num_str = String::new();

                if let Some(c2) = self.chars.clone().next() {
                    if c2 == 'x' || c2 == 'X' {
                        is_hex = true;
                        self.next_char(); // Consume 'x'
                    }
                }

                while let Some(c_num) = self.chars.clone().next() {
                    if (is_hex && c_num.is_ascii_hexdigit()) || (!is_hex && c_num.is_ascii_digit())
                    {
                        self.next_char();
                        num_str.push(c_num);
                    } else {
                        break;
                    }
                }

                if self.chars.clone().next() == Some(';') {
                    self.next_char(); // Consume ';'
                }

                if let Some(decoded) = decode_numeric_entity(&num_str, is_hex) {
                    return vec![decoded];
                }
                return vec!['&', '#'];
            }
            Some(_) => {}
        }

        // Named entity
        while let Some(c) = self.chars.clone().next() {
            if c.is_alphanumeric() {
                self.next_char();
                buf.push(c);
                if let Some(decoded) = decode_named_entity(&buf) {
                    if self.chars.clone().next() == Some(';') {
                        self.next_char();
                    }
                    return vec![decoded];
                }
            } else {
                if c == ';' {
                    self.next_char();
                }
                break;
            }
        }

        let mut out = vec!['&'];
        out.extend(buf.chars());
        out
    }

    /// Advances the tokenizer state machine and returns the next token.
    pub fn next_token(&mut self) -> Token {
        loop {
            if let Some(t) = self.emitted_tokens.pop_front() {
                return t;
            }

            let c = match self.next_char() {
                Some(ch) => ch,
                None => {
                    // EOF handling
                    match self.state {
                        TokenizerState::Data
                        | TokenizerState::Rcdata
                        | TokenizerState::Rawtext
                        | TokenizerState::ScriptData => return Token::EndOfFile,
                        TokenizerState::TagOpen => {
                            self.emit(Token::Character('<'));
                            return Token::EndOfFile;
                        }
                        TokenizerState::EndTagOpen => {
                            self.emit(Token::Character('<'));
                            self.emit(Token::Character('/'));
                            return Token::EndOfFile;
                        }
                        TokenizerState::TagName => {
                            self.emit_current_tag();
                            return Token::EndOfFile;
                        }
                        TokenizerState::Comment | TokenizerState::CommentEndDash => {
                            let comment = std::mem::take(&mut self.current_comment);
                            self.emit(Token::Comment(comment));
                            return Token::EndOfFile;
                        }
                        TokenizerState::DoctypeName | TokenizerState::AfterDoctypeName => {
                            let doctype = std::mem::take(&mut self.current_doctype);
                            self.emit(Token::Doctype(doctype));
                            return Token::EndOfFile;
                        }
                        _ => return Token::EndOfFile,
                    }
                }
            };

            match self.state {
                TokenizerState::Data => match c {
                    '&' => {
                        let chars = self.consume_character_reference(None);
                        for ch in chars {
                            self.emit(Token::Character(ch));
                        }
                    }
                    '<' => self.state = TokenizerState::TagOpen,
                    ch => self.emit(Token::Character(ch)),
                },

                TokenizerState::Rcdata => match c {
                    '&' => {
                        let chars = self.consume_character_reference(None);
                        for ch in chars {
                            self.emit(Token::Character(ch));
                        }
                    }
                    '<' => self.state = TokenizerState::RcdataLessThanSign,
                    ch => self.emit(Token::Character(ch)),
                },

                TokenizerState::Rawtext => match c {
                    '<' => self.state = TokenizerState::RawtextLessThanSign,
                    ch => self.emit(Token::Character(ch)),
                },

                TokenizerState::ScriptData => match c {
                    '<' => self.state = TokenizerState::ScriptDataLessThanSign,
                    ch => self.emit(Token::Character(ch)),
                },

                TokenizerState::TagOpen => match c {
                    '!' => self.state = TokenizerState::MarkupDeclarationOpen,
                    '/' => self.state = TokenizerState::EndTagOpen,
                    '?' => {
                        self.state = TokenizerState::BogusComment;
                        self.current_comment.clear();
                        self.reconsume(c);
                    }
                    ch if ch.is_ascii_alphabetic() => {
                        self.current_tag = Some(TagToken::new_start(ch.to_string()));
                        self.state = TokenizerState::TagName;
                    }
                    ch => {
                        self.emit(Token::Character('<'));
                        self.reconsume(ch);
                        self.state = TokenizerState::Data;
                    }
                },

                TokenizerState::EndTagOpen => match c {
                    ch if ch.is_ascii_alphabetic() => {
                        self.current_tag = Some(TagToken::new_end(ch.to_string()));
                        self.state = TokenizerState::TagName;
                    }
                    '>' => self.state = TokenizerState::Data,
                    ch => {
                        self.state = TokenizerState::BogusComment;
                        self.current_comment.clear();
                        self.reconsume(ch);
                    }
                },

                TokenizerState::TagName => match c {
                    '\t' | '\n' | '\u{000C}' | ' ' => {
                        self.state = TokenizerState::BeforeAttributeName;
                    }
                    '/' => self.state = TokenizerState::SelfClosingStartTag,
                    '>' => {
                        self.state = TokenizerState::Data;
                        self.emit_current_tag();
                    }
                    ch => {
                        if let Some(tag) = self.current_tag.as_mut() {
                            tag.name.push(ch.to_ascii_lowercase());
                        }
                    }
                },

                TokenizerState::BeforeAttributeName => match c {
                    '\t' | '\n' | '\u{000C}' | ' ' => {}
                    '/' => self.state = TokenizerState::SelfClosingStartTag,
                    '>' => {
                        self.state = TokenizerState::Data;
                        self.emit_current_tag();
                    }
                    ch => {
                        self.current_attr_name.clear();
                        self.current_attr_val.clear();
                        self.current_attr_name.push(ch.to_ascii_lowercase());
                        self.state = TokenizerState::AttributeName;
                    }
                },

                TokenizerState::AttributeName => match c {
                    '\t' | '\n' | '\u{000C}' | ' ' => {
                        self.state = TokenizerState::AfterAttributeName;
                    }
                    '=' => self.state = TokenizerState::BeforeAttributeValue,
                    '/' => {
                        self.flush_attribute();
                        self.state = TokenizerState::SelfClosingStartTag;
                    }
                    '>' => {
                        self.flush_attribute();
                        self.state = TokenizerState::Data;
                        self.emit_current_tag();
                    }
                    ch => self.current_attr_name.push(ch.to_ascii_lowercase()),
                },

                TokenizerState::AfterAttributeName => match c {
                    '\t' | '\n' | '\u{000C}' | ' ' => {}
                    '=' => self.state = TokenizerState::BeforeAttributeValue,
                    '/' => {
                        self.flush_attribute();
                        self.state = TokenizerState::SelfClosingStartTag;
                    }
                    '>' => {
                        self.flush_attribute();
                        self.state = TokenizerState::Data;
                        self.emit_current_tag();
                    }
                    ch => {
                        self.flush_attribute();
                        self.current_attr_name.clear();
                        self.current_attr_val.clear();
                        self.current_attr_name.push(ch.to_ascii_lowercase());
                        self.state = TokenizerState::AttributeName;
                    }
                },

                TokenizerState::BeforeAttributeValue => match c {
                    '\t' | '\n' | '\u{000C}' | ' ' => {}
                    '"' => self.state = TokenizerState::AttributeValueDoubleQuoted,
                    '\'' => self.state = TokenizerState::AttributeValueSingleQuoted,
                    '>' => {
                        self.flush_attribute();
                        self.state = TokenizerState::Data;
                        self.emit_current_tag();
                    }
                    ch => {
                        self.current_attr_val.push(ch);
                        self.state = TokenizerState::AttributeValueUnquoted;
                    }
                },

                TokenizerState::AttributeValueDoubleQuoted => match c {
                    '"' => self.state = TokenizerState::AfterAttributeValueQuoted,
                    '&' => {
                        let chars = self.consume_character_reference(Some('"'));
                        for ch in chars {
                            self.current_attr_val.push(ch);
                        }
                    }
                    ch => self.current_attr_val.push(ch),
                },

                TokenizerState::AttributeValueSingleQuoted => match c {
                    '\'' => self.state = TokenizerState::AfterAttributeValueQuoted,
                    '&' => {
                        let chars = self.consume_character_reference(Some('\''));
                        for ch in chars {
                            self.current_attr_val.push(ch);
                        }
                    }
                    ch => self.current_attr_val.push(ch),
                },

                TokenizerState::AttributeValueUnquoted => match c {
                    '\t' | '\n' | '\u{000C}' | ' ' => {
                        self.flush_attribute();
                        self.state = TokenizerState::BeforeAttributeName;
                    }
                    '&' => {
                        let chars = self.consume_character_reference(Some('>'));
                        for ch in chars {
                            self.current_attr_val.push(ch);
                        }
                    }
                    '>' => {
                        self.flush_attribute();
                        self.state = TokenizerState::Data;
                        self.emit_current_tag();
                    }
                    ch => self.current_attr_val.push(ch),
                },

                TokenizerState::AfterAttributeValueQuoted => match c {
                    '\t' | '\n' | '\u{000C}' | ' ' => {
                        self.flush_attribute();
                        self.state = TokenizerState::BeforeAttributeName;
                    }
                    '/' => {
                        self.flush_attribute();
                        self.state = TokenizerState::SelfClosingStartTag;
                    }
                    '>' => {
                        self.flush_attribute();
                        self.state = TokenizerState::Data;
                        self.emit_current_tag();
                    }
                    ch => {
                        self.flush_attribute();
                        self.reconsume(ch);
                        self.state = TokenizerState::BeforeAttributeName;
                    }
                },

                TokenizerState::SelfClosingStartTag => match c {
                    '>' => {
                        if let Some(tag) = self.current_tag.as_mut() {
                            tag.self_closing = true;
                        }
                        self.state = TokenizerState::Data;
                        self.emit_current_tag();
                    }
                    ch => {
                        self.reconsume(ch);
                        self.state = TokenizerState::BeforeAttributeName;
                    }
                },

                TokenizerState::MarkupDeclarationOpen => {
                    let mut lookahead = String::new();
                    lookahead.push(c);
                    while lookahead.len() < 7 {
                        if let Some(next_c) = self.chars.next() {
                            lookahead.push(next_c);
                        } else {
                            break;
                        }
                    }

                    if let Some(rest) = lookahead.strip_prefix("--") {
                        self.current_comment.clear();
                        self.state = TokenizerState::Comment;
                        // Put back extra chars if any
                        for ch in rest.chars().rev() {
                            self.reconsume(ch);
                        }
                    } else if lookahead.to_ascii_uppercase().starts_with("DOCTYPE") {
                        self.current_doctype = DoctypeToken::default();
                        self.state = TokenizerState::BeforeDoctypeName;
                        for ch in lookahead[7..].chars().rev() {
                            self.reconsume(ch);
                        }
                    } else {
                        // Bogus comment
                        self.current_comment.clear();
                        self.current_comment.push_str(&lookahead);
                        self.state = TokenizerState::BogusComment;
                    }
                }

                TokenizerState::Comment => match c {
                    '-' => self.state = TokenizerState::CommentEndDash,
                    ch => self.current_comment.push(ch),
                },

                TokenizerState::CommentEndDash => match c {
                    '-' => self.state = TokenizerState::CommentEnd,
                    ch => {
                        self.current_comment.push('-');
                        self.current_comment.push(ch);
                        self.state = TokenizerState::Comment;
                    }
                },

                TokenizerState::CommentEnd => match c {
                    '>' => {
                        self.state = TokenizerState::Data;
                        let comment = std::mem::take(&mut self.current_comment);
                        self.emit(Token::Comment(comment));
                    }
                    '-' => self.current_comment.push('-'),
                    ch => {
                        self.current_comment.push_str("--");
                        self.current_comment.push(ch);
                        self.state = TokenizerState::Comment;
                    }
                },

                TokenizerState::BogusComment => match c {
                    '>' => {
                        self.state = TokenizerState::Data;
                        let comment = std::mem::take(&mut self.current_comment);
                        self.emit(Token::Comment(comment));
                    }
                    ch => self.current_comment.push(ch),
                },

                TokenizerState::BeforeDoctypeName => match c {
                    '\t' | '\n' | '\u{000C}' | ' ' => {}
                    '>' => {
                        self.current_doctype.force_quirks = true;
                        self.state = TokenizerState::Data;
                        let doctype = std::mem::take(&mut self.current_doctype);
                        self.emit(Token::Doctype(doctype));
                    }
                    ch => {
                        self.current_doctype.name = Some(ch.to_ascii_lowercase().to_string());
                        self.state = TokenizerState::DoctypeName;
                    }
                },

                TokenizerState::DoctypeName => match c {
                    '\t' | '\n' | '\u{000C}' | ' ' => self.state = TokenizerState::AfterDoctypeName,
                    '>' => {
                        self.state = TokenizerState::Data;
                        let doctype = std::mem::take(&mut self.current_doctype);
                        self.emit(Token::Doctype(doctype));
                    }
                    ch => {
                        if let Some(name) = self.current_doctype.name.as_mut() {
                            name.push(ch.to_ascii_lowercase());
                        }
                    }
                },

                TokenizerState::AfterDoctypeName => match c {
                    '\t' | '\n' | '\u{000C}' | ' ' => {}
                    '>' => {
                        self.state = TokenizerState::Data;
                        let doctype = std::mem::take(&mut self.current_doctype);
                        self.emit(Token::Doctype(doctype));
                    }
                    _ => self.state = TokenizerState::BogusDoctype,
                },

                TokenizerState::BogusDoctype => {
                    if c == '>' {
                        self.state = TokenizerState::Data;
                        let doctype = std::mem::take(&mut self.current_doctype);
                        self.emit(Token::Doctype(doctype));
                    }
                }

                // Rawtext/Rcdata/Script end tag matching
                TokenizerState::RawtextLessThanSign
                | TokenizerState::RcdataLessThanSign
                | TokenizerState::ScriptDataLessThanSign => {
                    if c == '/' {
                        self.temp_buffer.clear();
                        self.state = match self.state {
                            TokenizerState::RawtextLessThanSign => {
                                TokenizerState::RawtextEndTagOpen
                            }
                            TokenizerState::RcdataLessThanSign => TokenizerState::RcdataEndTagOpen,
                            _ => TokenizerState::ScriptDataEndTagOpen,
                        };
                    } else {
                        self.emit(Token::Character('<'));
                        self.reconsume(c);
                        self.state = TokenizerState::Data;
                    }
                }

                TokenizerState::RawtextEndTagOpen
                | TokenizerState::RcdataEndTagOpen
                | TokenizerState::ScriptDataEndTagOpen => {
                    if c.is_ascii_alphabetic() {
                        self.current_tag = Some(TagToken::new_end(c.to_string()));
                        self.temp_buffer.push(c.to_ascii_lowercase());
                        self.state = match self.state {
                            TokenizerState::RawtextEndTagOpen => TokenizerState::RawtextEndTagName,
                            TokenizerState::RcdataEndTagOpen => TokenizerState::RcdataEndTagName,
                            _ => TokenizerState::ScriptDataEndTagName,
                        };
                    } else {
                        self.emit(Token::Character('<'));
                        self.emit(Token::Character('/'));
                        self.reconsume(c);
                        self.state = TokenizerState::Data;
                    }
                }

                TokenizerState::RawtextEndTagName
                | TokenizerState::RcdataEndTagName
                | TokenizerState::ScriptDataEndTagName => {
                    if c == '>' && self.temp_buffer == self.appropriate_end_tag {
                        self.state = TokenizerState::Data;
                        self.emit_current_tag();
                    } else if c.is_ascii_alphabetic() {
                        self.temp_buffer.push(c.to_ascii_lowercase());
                        if let Some(tag) = self.current_tag.as_mut() {
                            tag.name.push(c.to_ascii_lowercase());
                        }
                    } else {
                        self.emit(Token::Character('<'));
                        self.emit(Token::Character('/'));
                        let temp_chars: Vec<char> = self.temp_buffer.chars().collect();
                        for ch in temp_chars {
                            self.emit(Token::Character(ch));
                        }
                        self.reconsume(c);
                        self.state = TokenizerState::Data;
                    }
                }
                _ => {}
            }
        }
    }

    /// Tokenizes the entire input into a vector of tokens.
    pub fn tokenize_all(&mut self) -> Vec<Token> {
        let mut tokens = Vec::new();
        loop {
            let tok = self.next_token();
            if tok == Token::EndOfFile {
                tokens.push(tok);
                break;
            }
            tokens.push(tok);
        }
        tokens
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tokenize_simple_tags_and_attributes() {
        let mut tokenizer =
            Tokenizer::new(r#"<div id="main" class='hero' hidden>Hello &amp; World</div>"#);
        let tokens = tokenizer.tokenize_all();

        match &tokens[0] {
            Token::StartTag(tag) => {
                assert_eq!(tag.name, "div");
                assert_eq!(tag.attributes.get("id").unwrap(), "main");
                assert_eq!(tag.attributes.get("class").unwrap(), "hero");
                assert_eq!(tag.attributes.get("hidden").unwrap(), "");
            }
            _ => panic!("Expected StartTag"),
        }

        // Characters
        let text: String = tokens
            .iter()
            .filter_map(|t| match t {
                Token::Character(c) => Some(*c),
                _ => None,
            })
            .collect();
        assert_eq!(text, "Hello & World");

        let last_tag = tokens
            .iter()
            .find(|t| matches!(t, Token::EndTag(_)))
            .unwrap();
        match last_tag {
            Token::EndTag(tag) => assert_eq!(tag.name, "div"),
            _ => panic!("Expected EndTag"),
        }
        assert_eq!(tokens.last(), Some(&Token::EndOfFile));
    }

    #[test]
    fn test_tokenize_doctype_and_comment() {
        let mut tokenizer = Tokenizer::new("<!DOCTYPE html><!-- Tulpar Comment --><p>");
        let tokens = tokenizer.tokenize_all();

        match &tokens[0] {
            Token::Doctype(doc) => assert_eq!(doc.name.as_deref(), Some("html")),
            _ => panic!("Expected Doctype"),
        }

        match &tokens[1] {
            Token::Comment(c) => assert_eq!(c, " Tulpar Comment "),
            _ => panic!("Expected Comment"),
        }

        match &tokens[2] {
            Token::StartTag(tag) => assert_eq!(tag.name, "p"),
            _ => panic!("Expected StartTag"),
        }
    }
}
