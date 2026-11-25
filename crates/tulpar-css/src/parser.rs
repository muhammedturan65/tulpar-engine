//! CSS Parser implementing standard error recovery and selector parsing.

use crate::ast::{AtRule, Declaration, OriginKind, QualifiedRule, Rule, StyleSheet};
use crate::selector::{
    AttributeOperator, AttributeSelector, Combinator, ComplexSelector, CompoundSelector,
};
use crate::token::CssToken;
use crate::tokenizer::CssTokenizer;

pub struct CssParser;

impl CssParser {
    pub fn parse_stylesheet(css: &str, origin: OriginKind) -> StyleSheet {
        let mut tokenizer = CssTokenizer::new(css);
        let tokens = tokenizer.tokenize_all();
        let mut stylesheet = StyleSheet::new(origin);

        let mut i = 0;
        while i < tokens.len() {
            // Skip leading whitespace & comments
            while i < tokens.len()
                && matches!(tokens[i], CssToken::Whitespace | CssToken::Comment(_))
            {
                i += 1;
            }
            if i >= tokens.len() || tokens[i] == CssToken::EndOfFile {
                break;
            }

            match &tokens[i] {
                CssToken::AtKeyword(name) => {
                    let at_name = name.clone();
                    i += 1;
                    let mut prelude = String::new();
                    while i < tokens.len()
                        && tokens[i] != CssToken::OpenCurly
                        && tokens[i] != CssToken::Semicolon
                    {
                        append_token_str(&tokens[i], &mut prelude);
                        i += 1;
                    }

                    if i < tokens.len() && tokens[i] == CssToken::OpenCurly {
                        i += 1; // consume '{'
                        let (decls, next_i) = Self::consume_declaration_block(&tokens, i);
                        i = next_i;
                        stylesheet.rules.push(Rule::At(AtRule {
                            name: at_name,
                            prelude: prelude.trim().to_string(),
                            declarations: decls,
                        }));
                    } else {
                        if i < tokens.len() && tokens[i] == CssToken::Semicolon {
                            i += 1;
                        }
                        stylesheet.rules.push(Rule::At(AtRule {
                            name: at_name,
                            prelude: prelude.trim().to_string(),
                            declarations: Vec::new(),
                        }));
                    }
                }
                _ => {
                    // Qualified rule (selectors + block)
                    let mut selector_str = String::new();
                    while i < tokens.len()
                        && tokens[i] != CssToken::OpenCurly
                        && tokens[i] != CssToken::EndOfFile
                    {
                        append_token_str(&tokens[i], &mut selector_str);
                        i += 1;
                    }

                    if i < tokens.len() && tokens[i] == CssToken::OpenCurly {
                        i += 1; // consume '{'
                        let (decls, next_i) = Self::consume_declaration_block(&tokens, i);
                        i = next_i;
                        stylesheet.rules.push(Rule::Qualified(QualifiedRule {
                            selector_str: selector_str.trim().to_string(),
                            declarations: decls,
                        }));
                    } else {
                        // Error recovery: skip to next rule
                        i += 1;
                    }
                }
            }
        }

        stylesheet
    }

    fn consume_declaration_block(tokens: &[CssToken], mut i: usize) -> (Vec<Declaration>, usize) {
        let mut declarations = Vec::new();
        let mut curr_name = String::new();
        let mut curr_val_tokens = Vec::new();
        let mut in_value = false;
        let mut is_important = false;

        while i < tokens.len() {
            match &tokens[i] {
                CssToken::CloseCurly => {
                    if !curr_name.is_empty() {
                        declarations.push(Declaration::new(
                            curr_name,
                            curr_val_tokens,
                            is_important,
                        ));
                    }
                    i += 1;
                    break;
                }
                CssToken::Semicolon => {
                    if !curr_name.is_empty() {
                        declarations.push(Declaration::new(
                            curr_name,
                            curr_val_tokens,
                            is_important,
                        ));
                        curr_name = String::new();
                        curr_val_tokens = Vec::new();
                        in_value = false;
                        is_important = false;
                    }
                    i += 1;
                }
                CssToken::Colon if !in_value => {
                    in_value = true;
                    i += 1;
                }
                CssToken::Delim('!') if in_value => {
                    // Check for !important
                    if i + 1 < tokens.len() {
                        if let CssToken::Ident(ref s) = tokens[i + 1] {
                            if s.eq_ignore_ascii_case("important") {
                                is_important = true;
                                i += 2;
                                continue;
                            }
                        }
                    }
                    curr_val_tokens.push(tokens[i].clone());
                    i += 1;
                }
                CssToken::Whitespace | CssToken::Comment(_) => {
                    if in_value && !curr_val_tokens.is_empty() {
                        curr_val_tokens.push(tokens[i].clone());
                    }
                    i += 1;
                }
                tok => {
                    if !in_value {
                        if let CssToken::Ident(ref s) = tok {
                            curr_name.push_str(s);
                        }
                    } else {
                        curr_val_tokens.push(tok.clone());
                    }
                    i += 1;
                }
            }
        }

        (declarations, i)
    }

    /// Parses comma-separated selector string into a vector of ComplexSelectors.
    pub fn parse_selectors(selector_str: &str) -> Vec<ComplexSelector> {
        let mut selectors = Vec::new();
        for part in selector_str.split(',') {
            let trimmed = part.trim();
            if !trimmed.is_empty() {
                if let Some(sel) = Self::parse_single_complex_selector(trimmed) {
                    selectors.push(sel);
                }
            }
        }
        selectors
    }

    fn parse_single_complex_selector(input: &str) -> Option<ComplexSelector> {
        let mut tokenizer = CssTokenizer::new(input);
        let tokens = tokenizer.tokenize_all();

        // Parse right-to-left or decompose compound selectors with combinators
        let mut compounds = Vec::new();
        let mut combinators = Vec::new();
        let mut curr_compound = CompoundSelector::default();
        let mut has_token = false;

        let mut i = 0;
        while i < tokens.len() {
            match &tokens[i] {
                CssToken::Whitespace => {
                    // Could be descendant combinator if between compounds
                    if has_token
                        && i + 1 < tokens.len()
                        && !matches!(
                            tokens[i + 1],
                            CssToken::Delim('>')
                                | CssToken::Delim('+')
                                | CssToken::Delim('~')
                                | CssToken::EndOfFile
                        )
                    {
                        compounds.push(std::mem::take(&mut curr_compound));
                        combinators.push(Combinator::Descendant);
                        has_token = false;
                    }
                    i += 1;
                }
                CssToken::Delim('>') => {
                    if has_token {
                        compounds.push(std::mem::take(&mut curr_compound));
                        has_token = false;
                    }
                    combinators.push(Combinator::Child);
                    i += 1;
                }
                CssToken::Delim('+') => {
                    if has_token {
                        compounds.push(std::mem::take(&mut curr_compound));
                        has_token = false;
                    }
                    combinators.push(Combinator::NextSibling);
                    i += 1;
                }
                CssToken::Delim('~') => {
                    if has_token {
                        compounds.push(std::mem::take(&mut curr_compound));
                        has_token = false;
                    }
                    combinators.push(Combinator::SubsequentSibling);
                    i += 1;
                }
                CssToken::Ident(tag) => {
                    curr_compound.tag_name = Some(tag.to_ascii_lowercase());
                    has_token = true;
                    i += 1;
                }
                CssToken::Delim('*') => {
                    curr_compound.universal = true;
                    has_token = true;
                    i += 1;
                }
                CssToken::Hash { value, .. } => {
                    curr_compound.id = Some(value.clone());
                    has_token = true;
                    i += 1;
                }
                CssToken::Delim('.') => {
                    if i + 1 < tokens.len() {
                        if let CssToken::Ident(class_name) = &tokens[i + 1] {
                            curr_compound.classes.push(class_name.clone());
                            has_token = true;
                            i += 2;
                            continue;
                        }
                    }
                    i += 1;
                }
                CssToken::Colon => {
                    if i + 1 < tokens.len() {
                        if let CssToken::Ident(pseudo_name) = &tokens[i + 1] {
                            curr_compound
                                .pseudo_classes
                                .push(pseudo_name.to_ascii_lowercase());
                            has_token = true;
                            i += 2;
                            continue;
                        }
                    }
                    i += 1;
                }
                CssToken::OpenSquare => {
                    // Attribute selector [attr] or [attr=val]
                    i += 1;
                    let mut attr_name = String::new();
                    let mut op = AttributeOperator::Exists;
                    let mut attr_val = String::new();

                    while i < tokens.len() && tokens[i] != CssToken::CloseSquare {
                        match &tokens[i] {
                            CssToken::Ident(s) if attr_name.is_empty() => attr_name = s.clone(),
                            CssToken::Delim('=') => op = AttributeOperator::Exact,
                            CssToken::Delim('~')
                                if i + 1 < tokens.len()
                                    && tokens[i + 1] == CssToken::Delim('=') =>
                            {
                                op = AttributeOperator::Includes;
                                i += 1;
                            }
                            CssToken::Delim('^')
                                if i + 1 < tokens.len()
                                    && tokens[i + 1] == CssToken::Delim('=') =>
                            {
                                op = AttributeOperator::Prefix;
                                i += 1;
                            }
                            CssToken::Delim('$')
                                if i + 1 < tokens.len()
                                    && tokens[i + 1] == CssToken::Delim('=') =>
                            {
                                op = AttributeOperator::Suffix;
                                i += 1;
                            }
                            CssToken::Delim('*')
                                if i + 1 < tokens.len()
                                    && tokens[i + 1] == CssToken::Delim('=') =>
                            {
                                op = AttributeOperator::Substring;
                                i += 1;
                            }
                            CssToken::Ident(s) | CssToken::String(s) => attr_val = s.clone(),
                            _ => {}
                        }
                        i += 1;
                    }
                    if !attr_name.is_empty() {
                        curr_compound.attributes.push(AttributeSelector {
                            name: attr_name,
                            operator: op,
                            value: attr_val,
                        });
                        has_token = true;
                    }
                    if i < tokens.len() && tokens[i] == CssToken::CloseSquare {
                        i += 1;
                    }
                }
                _ => i += 1,
            }
        }

        if has_token {
            compounds.push(curr_compound);
        }

        if compounds.is_empty() {
            return None;
        }

        // Build right-to-left ComplexSelector chain:
        // Rightmost compound is the root of ComplexSelector!
        let mut curr_sel = ComplexSelector::new(compounds.pop().unwrap());
        let mut tail = &mut curr_sel;
        while let Some(prev_comp) = compounds.pop() {
            let comb = combinators.pop().unwrap_or(Combinator::Descendant);
            let prev_sel = ComplexSelector::new(prev_comp);
            tail.next = Some((comb, Box::new(prev_sel)));
            if let Some((_, ref mut next_box)) = tail.next {
                tail = next_box;
            }
        }

        Some(curr_sel)
    }
}

fn append_token_str(tok: &CssToken, s: &mut String) {
    match tok {
        CssToken::Ident(val) | CssToken::String(val) => s.push_str(val),
        CssToken::Hash { value, .. } => {
            s.push('#');
            s.push_str(value);
        }
        CssToken::Delim(c) => s.push(*c),
        CssToken::Whitespace => s.push(' '),
        CssToken::Colon => s.push(':'),
        CssToken::Semicolon => s.push(';'),
        CssToken::Comma => s.push(','),
        CssToken::OpenSquare => s.push('['),
        CssToken::CloseSquare => s.push(']'),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_stylesheet_and_declarations() {
        let css = r#"
            h1, p.lead {
                color: #333333;
                font-size: 24px !important;
                margin: 0;
            }
            @media screen {
                body { background-color: white; }
            }
        "#;

        let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
        assert_eq!(sheet.rules.len(), 2);

        match &sheet.rules[0] {
            Rule::Qualified(q) => {
                assert_eq!(q.declarations.len(), 3);
                assert_eq!(q.declarations[0].name, "color");
                assert_eq!(q.declarations[1].name, "font-size");
                assert!(q.declarations[1].important);
            }
            _ => panic!("Expected qualified rule"),
        }
    }

    #[test]
    fn test_parse_complex_selector_specificity() {
        let selectors = CssParser::parse_selectors("header > nav#main ul li.active a");
        assert_eq!(selectors.len(), 1);
        let sel = &selectors[0];
        let spec = sel.specificity();
        assert_eq!(spec.a, 1);
        assert_eq!(spec.b, 1);
        assert_eq!(spec.c, 5);
    }
}
