//! W3C CSS Syntax Level 3 Tokenizer.

use crate::token::CssToken;
use std::iter::Peekable;
use std::str::Chars;

pub struct CssTokenizer<'a> {
    chars: Peekable<Chars<'a>>,
}

impl<'a> CssTokenizer<'a> {
    pub fn new(input: &'a str) -> Self {
        Self {
            chars: input.chars().peekable(),
        }
    }

    fn peek(&mut self) -> Option<char> {
        self.chars.peek().copied()
    }

    fn next_char(&mut self) -> Option<char> {
        self.chars.next()
    }

    fn consume_string(&mut self, quote: char) -> String {
        let mut s = String::new();
        while let Some(c) = self.next_char() {
            if c == quote {
                break;
            } else if c == '\\' {
                if let Some(escaped) = self.next_char() {
                    s.push(escaped);
                }
            } else {
                s.push(c);
            }
        }
        s
    }

    fn consume_ident(&mut self, first: char) -> String {
        let mut s = String::new();
        s.push(first);
        while let Some(c) = self.peek() {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                s.push(self.next_char().unwrap());
            } else if c == '\\' {
                self.next_char();
                if let Some(esc) = self.next_char() {
                    s.push(esc);
                }
            } else {
                break;
            }
        }
        s
    }

    fn consume_number(&mut self, first: char) -> (f32, bool) {
        let mut s = String::new();
        s.push(first);
        let mut has_dot = first == '.';

        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                s.push(self.next_char().unwrap());
            } else if c == '.' && !has_dot {
                has_dot = true;
                s.push(self.next_char().unwrap());
            } else {
                break;
            }
        }

        let val = s.parse::<f32>().unwrap_or(0.0);
        (val, !has_dot)
    }

    pub fn next_token(&mut self) -> CssToken {
        let c = match self.next_char() {
            Some(ch) => ch,
            None => return CssToken::EndOfFile,
        };

        match c {
            '\t' | '\n' | '\r' | ' ' => {
                while let Some(next) = self.peek() {
                    if next == '\t' || next == '\n' || next == '\r' || next == ' ' {
                        self.next_char();
                    } else {
                        break;
                    }
                }
                CssToken::Whitespace
            }
            ':' => CssToken::Colon,
            ';' => CssToken::Semicolon,
            ',' => CssToken::Comma,
            '{' => CssToken::OpenCurly,
            '}' => CssToken::CloseCurly,
            '[' => CssToken::OpenSquare,
            ']' => CssToken::CloseSquare,
            '(' => CssToken::OpenParen,
            ')' => CssToken::CloseParen,
            '"' | '\'' => CssToken::String(self.consume_string(c)),
            '#' => {
                if let Some(next) = self.peek() {
                    if next.is_alphanumeric() || next == '-' || next == '_' {
                        let ch = self.next_char().unwrap();
                        let id_name = self.consume_ident(ch);
                        return CssToken::Hash {
                            value: id_name,
                            is_id: true,
                        };
                    }
                }
                CssToken::Delim('#')
            }
            '@' => {
                if let Some(next) = self.peek() {
                    if next.is_ascii_alphabetic() || next == '-' {
                        let ch = self.next_char().unwrap();
                        let keyword = self.consume_ident(ch);
                        return CssToken::AtKeyword(keyword);
                    }
                }
                CssToken::Delim('@')
            }
            '/' => {
                if self.peek() == Some('*') {
                    self.next_char(); // consume '*'
                    let mut comment = String::new();
                    while let Some(ch) = self.next_char() {
                        if ch == '*' && self.peek() == Some('/') {
                            self.next_char(); // consume '/'
                            break;
                        }
                        comment.push(ch);
                    }
                    CssToken::Comment(comment)
                } else {
                    CssToken::Delim('/')
                }
            }
            '.' => {
                if let Some(next) = self.peek() {
                    if next.is_ascii_digit() {
                        let (val, is_int) = self.consume_number(c);
                        if self.peek() == Some('%') {
                            self.next_char();
                            CssToken::Percentage(val)
                        } else if let Some(n) = self.peek() {
                            if n.is_ascii_alphabetic() || n == '-' {
                                let unit_first = self.next_char().unwrap();
                                let unit = self.consume_ident(unit_first);
                                CssToken::Dimension { value: val, unit }
                            } else {
                                CssToken::Number {
                                    value: val,
                                    is_integer: is_int,
                                }
                            }
                        } else {
                            CssToken::Number {
                                value: val,
                                is_integer: is_int,
                            }
                        }
                    } else {
                        CssToken::Delim('.')
                    }
                } else {
                    CssToken::Delim('.')
                }
            }
            '0'..='9' => {
                let (val, is_int) = self.consume_number(c);
                if self.peek() == Some('%') {
                    self.next_char();
                    CssToken::Percentage(val)
                } else if let Some(next) = self.peek() {
                    if next.is_ascii_alphabetic() || next == '-' {
                        let unit_first = self.next_char().unwrap();
                        let unit = self.consume_ident(unit_first);
                        CssToken::Dimension { value: val, unit }
                    } else {
                        CssToken::Number {
                            value: val,
                            is_integer: is_int,
                        }
                    }
                } else {
                    CssToken::Number {
                        value: val,
                        is_integer: is_int,
                    }
                }
            }
            ch if ch.is_ascii_alphabetic() || ch == '-' || ch == '_' => {
                let ident = self.consume_ident(ch);
                if ident.eq_ignore_ascii_case("url") && self.peek() == Some('(') {
                    self.next_char(); // consume '('
                                      // Skip whitespace
                    while let Some(ws) = self.peek() {
                        if ws.is_whitespace() {
                            self.next_char();
                        } else {
                            break;
                        }
                    }
                    let mut url = String::new();
                    if self.peek() == Some('"') || self.peek() == Some('\'') {
                        let q = self.next_char().unwrap();
                        url = self.consume_string(q);
                        // Skip whitespace after closing quote
                        while let Some(ws) = self.peek() {
                            if ws.is_whitespace() {
                                self.next_char();
                            } else {
                                break;
                            }
                        }
                        if self.peek() == Some(')') {
                            self.next_char(); // consume ')'
                        }
                    } else {
                        while let Some(url_char) = self.next_char() {
                            if url_char == ')' {
                                break;
                            } else if !url_char.is_whitespace() {
                                url.push(url_char);
                            }
                        }
                    }
                    CssToken::Url(url)
                } else if self.peek() == Some('(') {
                    self.next_char(); // consume '('
                    CssToken::Function(ident)
                } else {
                    CssToken::Ident(ident)
                }
            }
            delim => CssToken::Delim(delim),
        }
    }

    pub fn tokenize_all(&mut self) -> Vec<CssToken> {
        let mut tokens = Vec::new();
        loop {
            let tok = self.next_token();
            if tok == CssToken::EndOfFile {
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
    fn test_tokenize_basic_css() {
        let css = r#"
            /* Main container style */
            #main-box.active {
                color: #ff0000;
                font-size: 16px;
                opacity: 0.85;
                width: 50%;
                background-image: url('img/bg.png');
            }
        "#;

        let mut tokenizer = CssTokenizer::new(css);
        let tokens = tokenizer.tokenize_all();

        assert!(tokens.iter().any(|t| matches!(t, CssToken::Comment(_))));
        assert!(tokens.iter().any(|t| match t {
            CssToken::Hash { value, is_id } => value == "main-box" && *is_id,
            _ => false,
        }));
        assert!(tokens.iter().any(|t| match t {
            CssToken::Dimension { value, unit } => *value == 16.0 && unit == "px",
            _ => false,
        }));
        assert!(tokens.iter().any(|t| match t {
            CssToken::Percentage(val) => *val == 50.0,
            _ => false,
        }));
        assert!(tokens.iter().any(|t| match t {
            CssToken::Url(u) => u == "img/bg.png",
            _ => false,
        }));
    }

    #[test]
    fn test_unquoted_url_does_not_swallow_subsequent_tokens() {
        let css = "div { background: url(http://example.com/logo.png); } p { color: blue; } h1 { font-size: 20px; }";
        let mut tokenizer = CssTokenizer::new(css);
        let tokens = tokenizer.tokenize_all();

        // Must tokenize url without corrupting p and h1
        assert!(tokens
            .iter()
            .any(|t| matches!(t, CssToken::Url(u) if u == "http://example.com/logo.png")));
        assert!(tokens
            .iter()
            .any(|t| matches!(t, CssToken::Ident(i) if i == "p")));
        assert!(tokens
            .iter()
            .any(|t| matches!(t, CssToken::Ident(i) if i == "h1")));
    }
}
