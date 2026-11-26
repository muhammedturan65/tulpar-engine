//! WHATWG compliant HTML Tree Builder and Insertion Mode state transitions.

use crate::token::{TagToken, Token};
use crate::tokenizer::{Tokenizer, TokenizerState};
use tulpar_core::NodeId;
use tulpar_dom::{DocumentTree, Namespace};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsertionMode {
    Initial,
    BeforeHtml,
    BeforeHead,
    InHead,
    AfterHead,
    InBody,
    Text,
    InTable,
    InTableBody,
    InRow,
    InCell,
    AfterBody,
    AfterAfterBody,
}

pub struct TreeBuilder {
    pub tree: DocumentTree,
    pub mode: InsertionMode,
    original_mode: InsertionMode,
    pub open_elements: Vec<NodeId>,
    pub active_formatting: Vec<Option<NodeId>>, // None represents a marker
    head_element: Option<NodeId>,
    foster_parenting: bool,
}

impl Default for TreeBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl TreeBuilder {
    pub fn new() -> Self {
        let tree = DocumentTree::new();
        Self {
            tree,
            mode: InsertionMode::Initial,
            original_mode: InsertionMode::Initial,
            open_elements: Vec::new(),
            active_formatting: Vec::new(),
            head_element: None,
            foster_parenting: false,
        }
    }

    pub fn current_node(&self) -> NodeId {
        *self
            .open_elements
            .last()
            .unwrap_or(&self.tree.document_id())
    }

    pub fn is_current_tag(&self, tag_name: &str) -> bool {
        let curr_id = self.current_node();
        if let Some(node) = self.tree.get(curr_id) {
            if let Some(elem) = node.data.as_element() {
                return elem.tag_name == tag_name;
            }
        }
        false
    }

    pub fn insert_element(&mut self, tag: &TagToken, namespace: Namespace) -> NodeId {
        let target_parent = if self.foster_parenting {
            self.find_foster_parent()
        } else {
            self.current_node()
        };

        let elem_id = self.tree.create_element(&tag.name, namespace);
        if let Some(elem_node) = self.tree.get_mut(elem_id) {
            if let Some(elem_data) = elem_node.data.as_element_mut() {
                for (k, v) in &tag.attributes {
                    elem_data.set_attribute(k.clone(), v.clone());
                }
            }
        }

        let _ = self.tree.append_child(target_parent, elem_id);
        self.open_elements.push(elem_id);
        elem_id
    }

    pub fn insert_comment(&mut self, comment: &str) {
        let target = self.current_node();
        let comment_id = self.tree.create_comment(comment);
        let _ = self.tree.append_child(target, comment_id);
    }

    pub fn insert_text(&mut self, text: &str) {
        let target = if self.foster_parenting {
            self.find_foster_parent()
        } else {
            self.current_node()
        };

        // Coalesce text if last child is already a text node
        if let Some(last_child_id) = self.tree.get(target).and_then(|n| n.last_child) {
            if let Some(last_node) = self.tree.get_mut(last_child_id) {
                if let Some(existing_text) = last_node.data.as_text_mut() {
                    existing_text.push_str(text);
                    return;
                }
            }
        }

        let text_id = self.tree.create_text(text);
        let _ = self.tree.append_child(target, text_id);
    }

    fn find_foster_parent(&self) -> NodeId {
        // Iterate down open elements to find the last table
        for &id in self.open_elements.iter().rev() {
            if let Some(node) = self.tree.get(id) {
                if let Some(elem) = node.data.as_element() {
                    if elem.tag_name == "table" {
                        if let Some(parent) = node.parent {
                            return parent;
                        }
                    }
                }
            }
        }
        self.open_elements
            .first()
            .copied()
            .unwrap_or(self.tree.document_id())
    }

    pub fn pop_current(&mut self) -> Option<NodeId> {
        self.open_elements.pop()
    }

    pub fn pop_until(&mut self, tag_name: &str) {
        while let Some(&id) = self.open_elements.last() {
            if let Some(node) = self.tree.get(id) {
                if let Some(elem) = node.data.as_element() {
                    if elem.tag_name == tag_name {
                        self.open_elements.pop();
                        break;
                    }
                }
            }
            self.open_elements.pop();
        }
    }

    pub fn has_element_in_scope(&self, tag_name: &str) -> bool {
        for &id in self.open_elements.iter().rev() {
            if let Some(node) = self.tree.get(id) {
                if let Some(elem) = node.data.as_element() {
                    if elem.tag_name == tag_name {
                        return true;
                    }
                    if matches!(
                        elem.tag_name.as_str(),
                        "applet"
                            | "caption"
                            | "html"
                            | "table"
                            | "td"
                            | "th"
                            | "marquee"
                            | "object"
                            | "template"
                    ) {
                        return false;
                    }
                }
            }
        }
        false
    }

    pub fn close_p_element(&mut self) {
        if self.has_element_in_scope("p") {
            self.pop_until("p");
        }
    }

    pub fn is_void_element(tag: &str) -> bool {
        matches!(
            tag,
            "area"
                | "base"
                | "br"
                | "col"
                | "embed"
                | "hr"
                | "img"
                | "input"
                | "link"
                | "meta"
                | "source"
                | "track"
                | "wbr"
        )
    }

    pub fn process_token(&mut self, token: Token, tokenizer: &mut Tokenizer) {
        match self.mode {
            InsertionMode::Initial => match token {
                Token::Character(c) if c.is_whitespace() => {}
                Token::Comment(comment) => self.insert_comment(&comment),
                Token::Doctype(doctype) => {
                    let doc_id = self.tree.document_id();
                    let dt_id = self.tree.create_doctype(
                        doctype.name.unwrap_or_default(),
                        doctype.public_id.unwrap_or_default(),
                        doctype.system_id.unwrap_or_default(),
                    );
                    let _ = self.tree.append_child(doc_id, dt_id);
                    self.mode = InsertionMode::BeforeHtml;
                }
                tok => {
                    // Quirks doctype synthesized if missing
                    self.mode = InsertionMode::BeforeHtml;
                    self.process_token(tok, tokenizer);
                }
            },

            InsertionMode::BeforeHtml => match token {
                Token::Character(c) if c.is_whitespace() => {}
                Token::Comment(c) => self.insert_comment(&c),
                Token::StartTag(ref tag) if tag.name == "html" => {
                    let html_id = self.insert_element(tag, Namespace::Html);
                    let doc_id = self.tree.document_id();
                    let _ = self.tree.append_child(doc_id, html_id);
                    self.mode = InsertionMode::BeforeHead;
                }
                tok => {
                    let synthetic_html = TagToken::new_start("html");
                    let html_id = self.insert_element(&synthetic_html, Namespace::Html);
                    let doc_id = self.tree.document_id();
                    let _ = self.tree.append_child(doc_id, html_id);
                    self.mode = InsertionMode::BeforeHead;
                    self.process_token(tok, tokenizer);
                }
            },

            InsertionMode::BeforeHead => match token {
                Token::Character(c) if c.is_whitespace() => {}
                Token::Comment(c) => self.insert_comment(&c),
                Token::StartTag(ref tag) if tag.name == "head" => {
                    let head_id = self.insert_element(tag, Namespace::Html);
                    self.head_element = Some(head_id);
                    self.mode = InsertionMode::InHead;
                }
                tok => {
                    let synthetic_head = TagToken::new_start("head");
                    let head_id = self.insert_element(&synthetic_head, Namespace::Html);
                    self.head_element = Some(head_id);
                    self.mode = InsertionMode::InHead;
                    self.process_token(tok, tokenizer);
                }
            },

            InsertionMode::InHead => match token {
                Token::Character(c) if c.is_whitespace() => {}
                Token::Comment(c) => self.insert_comment(&c),
                Token::StartTag(ref tag) if tag.name == "title" => {
                    self.insert_element(tag, Namespace::Html);
                    self.original_mode = self.mode;
                    self.mode = InsertionMode::Text;
                    tokenizer.set_state(TokenizerState::Rcdata);
                }
                Token::StartTag(ref tag) if tag.name == "style" => {
                    self.insert_element(tag, Namespace::Html);
                    self.original_mode = self.mode;
                    self.mode = InsertionMode::Text;
                    tokenizer.set_state(TokenizerState::Rawtext);
                }
                Token::StartTag(ref tag) if tag.name == "script" => {
                    self.insert_element(tag, Namespace::Html);
                    self.original_mode = self.mode;
                    self.mode = InsertionMode::Text;
                    tokenizer.set_state(TokenizerState::ScriptData);
                }
                Token::StartTag(ref tag) if Self::is_void_element(&tag.name) => {
                    let id = self.insert_element(tag, Namespace::Html);
                    self.open_elements.retain(|&x| x != id);
                }
                Token::EndTag(ref tag) if tag.name == "head" => {
                    self.pop_until("head");
                    self.mode = InsertionMode::AfterHead;
                }
                tok => {
                    self.pop_until("head");
                    self.mode = InsertionMode::AfterHead;
                    self.process_token(tok, tokenizer);
                }
            },

            InsertionMode::AfterHead => match token {
                Token::Character(c) if c.is_whitespace() => {}
                Token::Comment(c) => self.insert_comment(&c),
                Token::StartTag(ref tag) if tag.name == "body" => {
                    self.insert_element(tag, Namespace::Html);
                    self.mode = InsertionMode::InBody;
                }
                tok => {
                    let synthetic_body = TagToken::new_start("body");
                    self.insert_element(&synthetic_body, Namespace::Html);
                    self.mode = InsertionMode::InBody;
                    self.process_token(tok, tokenizer);
                }
            },

            InsertionMode::InBody => match token {
                Token::Character(c) => {
                    let s = c.to_string();
                    self.insert_text(&s);
                }
                Token::Comment(c) => self.insert_comment(&c),

                Token::StartTag(ref tag) => match tag.name.as_str() {
                    "p" => {
                        self.close_p_element();
                        self.insert_element(tag, Namespace::Html);
                    }
                    "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "ul" | "ol" | "li"
                    | "section" | "article" | "nav" | "header" | "footer" | "main" => {
                        self.close_p_element();
                        self.insert_element(tag, Namespace::Html);
                    }
                    "table" => {
                        self.close_p_element();
                        self.insert_element(tag, Namespace::Html);
                        self.mode = InsertionMode::InTable;
                    }
                    "a" | "b" | "strong" | "i" | "em" | "code" | "span" => {
                        let elem_id = self.insert_element(tag, Namespace::Html);
                        self.active_formatting.push(Some(elem_id));
                    }
                    tag_name if Self::is_void_element(tag_name) => {
                        let id = self.insert_element(tag, Namespace::Html);
                        self.open_elements.retain(|&x| x != id);
                    }
                    _ => {
                        self.insert_element(tag, Namespace::Html);
                    }
                },

                Token::EndTag(ref tag) => {
                    match tag.name.as_str() {
                        "body" => {
                            self.mode = InsertionMode::AfterBody;
                        }
                        "html" => {
                            self.mode = InsertionMode::AfterBody;
                        }
                        "p" => {
                            if !self.has_element_in_scope("p") {
                                // Error recovery: synthesize p start then close
                                let p_tag = TagToken::new_start("p");
                                self.insert_element(&p_tag, Namespace::Html);
                            }
                            self.close_p_element();
                        }
                        "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "ul" | "ol" | "li"
                        | "section" | "article" | "nav" | "header" | "footer" | "main" => {
                            if self.has_element_in_scope(&tag.name) {
                                self.pop_until(&tag.name);
                            }
                        }
                        "a" | "b" | "strong" | "i" | "em" | "code" | "span" => {
                            // Adoption agency simplified
                            self.pop_until(&tag.name);
                            self.active_formatting.retain(|opt| {
                                opt.is_none_or(|id| self.open_elements.contains(&id))
                            });
                        }
                        _ => {
                            if self.has_element_in_scope(&tag.name) {
                                self.pop_until(&tag.name);
                            }
                        }
                    }
                }

                Token::EndOfFile => {
                    // Finish parsing
                }
                Token::Doctype(_) => {}
            },

            InsertionMode::Text => match token {
                Token::Character(c) => {
                    let s = c.to_string();
                    self.insert_text(&s);
                }
                Token::EndTag(_) => {
                    self.pop_current();
                    self.mode = self.original_mode;
                }
                Token::EndOfFile => {
                    self.pop_current();
                    self.mode = self.original_mode;
                }
                _ => {}
            },

            InsertionMode::InTable => match token {
                Token::Character(_) => {
                    // Foster parenting text in table
                    self.foster_parenting = true;
                    let prev_mode = self.mode;
                    self.mode = InsertionMode::InBody;
                    self.process_token(token, tokenizer);
                    self.mode = prev_mode;
                    self.foster_parenting = false;
                }
                Token::StartTag(ref tag)
                    if tag.name == "tbody" || tag.name == "thead" || tag.name == "tfoot" =>
                {
                    self.insert_element(tag, Namespace::Html);
                    self.mode = InsertionMode::InTableBody;
                }
                Token::StartTag(ref tag) if tag.name == "tr" => {
                    // Synthesize tbody
                    let tbody = TagToken::new_start("tbody");
                    self.insert_element(&tbody, Namespace::Html);
                    self.mode = InsertionMode::InTableBody;
                    self.process_token(token, tokenizer);
                }
                Token::EndTag(ref tag) if tag.name == "table" => {
                    self.pop_until("table");
                    self.mode = InsertionMode::InBody;
                }
                tok => {
                    // Foster parenting anything else in table
                    self.foster_parenting = true;
                    let prev_mode = self.mode;
                    self.mode = InsertionMode::InBody;
                    self.process_token(tok, tokenizer);
                    self.mode = prev_mode;
                    self.foster_parenting = false;
                }
            },

            InsertionMode::InTableBody => match token {
                Token::Character(c) if c.is_ascii_whitespace() => {}
                Token::StartTag(ref tag) if tag.name == "tr" => {
                    self.insert_element(tag, Namespace::Html);
                    self.mode = InsertionMode::InRow;
                }
                Token::EndTag(ref tag)
                    if tag.name == "tbody" || tag.name == "thead" || tag.name == "tfoot" =>
                {
                    self.pop_until(&tag.name);
                    self.mode = InsertionMode::InTable;
                }
                tok => {
                    self.mode = InsertionMode::InTable;
                    self.process_token(tok, tokenizer);
                }
            },

            InsertionMode::InRow => match token {
                Token::Character(c) if c.is_ascii_whitespace() => {}
                Token::StartTag(ref tag) if tag.name == "td" || tag.name == "th" => {
                    self.insert_element(tag, Namespace::Html);
                    self.mode = InsertionMode::InCell;
                }
                Token::EndTag(ref tag) if tag.name == "tr" => {
                    self.pop_until("tr");
                    self.mode = InsertionMode::InTableBody;
                }
                tok => {
                    self.mode = InsertionMode::InTableBody;
                    self.process_token(tok, tokenizer);
                }
            },

            InsertionMode::InCell => match token {
                Token::EndTag(ref tag) if tag.name == "td" || tag.name == "th" => {
                    self.pop_until(&tag.name);
                    self.mode = InsertionMode::InRow;
                }
                tok => {
                    // Parse cell contents using InBody rules
                    let prev_mode = self.mode;
                    self.mode = InsertionMode::InBody;
                    self.process_token(tok, tokenizer);
                    if self.mode == InsertionMode::InBody {
                        self.mode = prev_mode;
                    }
                }
            },

            InsertionMode::AfterBody => match token {
                Token::Character(c) if c.is_whitespace() => {}
                Token::Comment(c) => self.insert_comment(&c),
                Token::EndTag(ref tag) if tag.name == "html" => {
                    self.mode = InsertionMode::AfterAfterBody;
                }
                Token::EndOfFile => {}
                tok => {
                    self.mode = InsertionMode::InBody;
                    self.process_token(tok, tokenizer);
                }
            },

            InsertionMode::AfterAfterBody => match token {
                Token::Comment(c) => self.insert_comment(&c),
                Token::EndOfFile => {}
                tok => {
                    self.mode = InsertionMode::InBody;
                    self.process_token(tok, tokenizer);
                }
            },
        }
    }
}
