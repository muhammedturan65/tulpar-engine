//! CSS Selectors AST, Specificity calculation, and DOM Element matching.

use tulpar_core::NodeId;
use tulpar_dom::DocumentTree;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Specificity {
    pub a: u32, // ID selectors
    pub b: u32, // Class, attribute, and pseudo-class selectors
    pub c: u32, // Type selectors and pseudo-elements
}

impl Specificity {
    pub const fn new(a: u32, b: u32, c: u32) -> Self {
        Self { a, b, c }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttributeOperator {
    Exists,
    Exact,
    Includes,
    DashMatch,
    Prefix,
    Suffix,
    Substring,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributeSelector {
    pub name: String,
    pub operator: AttributeOperator,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Combinator {
    Descendant,        // ' '
    Child,             // '>'
    NextSibling,       // '+'
    SubsequentSibling, // '~'
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CompoundSelector {
    pub tag_name: Option<String>,
    pub universal: bool,
    pub id: Option<String>,
    pub classes: Vec<String>,
    pub attributes: Vec<AttributeSelector>,
    pub pseudo_classes: Vec<String>,
}

impl CompoundSelector {
    pub fn specificity(&self) -> Specificity {
        let a = if self.id.is_some() { 1 } else { 0 };
        let b = (self.classes.len() + self.attributes.len() + self.pseudo_classes.len()) as u32;
        let c = if self.tag_name.is_some() && !self.universal {
            1
        } else {
            0
        };
        Specificity::new(a, b, c)
    }

    /// Evaluates if a single DOM element satisfies this compound selector.
    pub fn matches_element(&self, node_id: NodeId, tree: &DocumentTree) -> bool {
        let node = match tree.get(node_id) {
            Some(n) => n,
            None => return false,
        };

        let elem = match node.data.as_element() {
            Some(e) => e,
            None => return false,
        };

        // 1. Tag name check
        if let Some(ref required_tag) = self.tag_name {
            if !self.universal && !elem.tag_name.eq_ignore_ascii_case(required_tag) {
                return false;
            }
        }

        // 2. ID check
        if let Some(ref required_id) = self.id {
            match elem.get_attribute("id") {
                Some(id_val) if id_val == required_id => {}
                _ => return false,
            }
        }

        // 3. Class check
        if !self.classes.is_empty() {
            let class_attr = elem.get_attribute("class").unwrap_or("");
            let element_classes: Vec<&str> = class_attr.split_whitespace().collect();
            for req_class in &self.classes {
                if !element_classes.contains(&req_class.as_str()) {
                    return false;
                }
            }
        }

        // 4. Attribute checks
        for attr_sel in &self.attributes {
            let attr_val = match elem.get_attribute(&attr_sel.name) {
                Some(val) => val,
                None => return false,
            };

            match attr_sel.operator {
                AttributeOperator::Exists => {}
                AttributeOperator::Exact => {
                    if attr_val != attr_sel.value {
                        return false;
                    }
                }
                AttributeOperator::Includes => {
                    let words: Vec<&str> = attr_val.split_whitespace().collect();
                    if !words.contains(&attr_sel.value.as_str()) {
                        return false;
                    }
                }
                AttributeOperator::Prefix => {
                    if !attr_val.starts_with(&attr_sel.value) {
                        return false;
                    }
                }
                AttributeOperator::Suffix => {
                    if !attr_val.ends_with(&attr_sel.value) {
                        return false;
                    }
                }
                AttributeOperator::Substring => {
                    if !attr_val.contains(&attr_sel.value) {
                        return false;
                    }
                }
                AttributeOperator::DashMatch => {
                    if !(attr_val == attr_sel.value
                        || attr_val.starts_with(&format!("{}-", attr_sel.value)))
                    {
                        return false;
                    }
                }
            }
        }

        // 5. Pseudo-class checks
        for pseudo in &self.pseudo_classes {
            match pseudo.as_str() {
                "root" => {
                    if let Some(parent_id) = node.parent {
                        if let Some(parent_node) = tree.get(parent_id) {
                            if !parent_node.data.is_document() {
                                return false;
                            }
                        }
                    } else {
                        return false;
                    }
                }
                "first-child" => {
                    if let Some(prev) = node.previous_sibling {
                        // Check if previous sibling is an element
                        let mut curr_prev = Some(prev);
                        let mut has_prev_elem = false;
                        while let Some(pid) = curr_prev {
                            if let Some(pnode) = tree.get(pid) {
                                if pnode.data.is_element() {
                                    has_prev_elem = true;
                                    break;
                                }
                                curr_prev = pnode.previous_sibling;
                            } else {
                                break;
                            }
                        }
                        if has_prev_elem {
                            return false;
                        }
                    }
                }
                "last-child" => {
                    if let Some(next) = node.next_sibling {
                        let mut curr_next = Some(next);
                        let mut has_next_elem = false;
                        while let Some(nid) = curr_next {
                            if let Some(nnode) = tree.get(nid) {
                                if nnode.data.is_element() {
                                    has_next_elem = true;
                                    break;
                                }
                                curr_next = nnode.next_sibling;
                            } else {
                                break;
                            }
                        }
                        if has_next_elem {
                            return false;
                        }
                    }
                }
                _ => {} // Other unsupported pseudo classes are handled safely
            }
        }

        true
    }
}

/// A complex selector represented as a sequence of compound selectors joined by combinators.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComplexSelector {
    pub compound: CompoundSelector,
    pub next: Option<(Combinator, Box<ComplexSelector>)>,
}

impl ComplexSelector {
    pub fn new(compound: CompoundSelector) -> Self {
        Self {
            compound,
            next: None,
        }
    }

    pub fn specificity(&self) -> Specificity {
        let mut total = self.compound.specificity();
        let mut curr = &self.next;
        while let Some((_, next_sel)) = curr {
            let s = next_sel.compound.specificity();
            total.a += s.a;
            total.b += s.b;
            total.c += s.c;
            curr = &next_sel.next;
        }
        total
    }

    /// Evaluates if `target_node` matches this complex selector (evaluating from right to left).
    pub fn matches(&self, target_node: NodeId, tree: &DocumentTree) -> bool {
        if !self.compound.matches_element(target_node, tree) {
            return false;
        }

        let (combinator, next_sel) = match &self.next {
            Some(pair) => pair,
            None => return true, // Matched simple selector!
        };

        match combinator {
            Combinator::Child => {
                let parent_id = match tree.get(target_node).and_then(|n| n.parent) {
                    Some(p) => p,
                    None => return false,
                };
                next_sel.matches(parent_id, tree)
            }
            Combinator::Descendant => {
                let mut curr_parent = tree.get(target_node).and_then(|n| n.parent);
                while let Some(parent_id) = curr_parent {
                    if next_sel.matches(parent_id, tree) {
                        return true;
                    }
                    curr_parent = tree.get(parent_id).and_then(|n| n.parent);
                }
                false
            }
            Combinator::NextSibling => {
                let mut curr_sibling = tree.get(target_node).and_then(|n| n.previous_sibling);
                while let Some(sib_id) = curr_sibling {
                    if let Some(sib_node) = tree.get(sib_id) {
                        if sib_node.data.is_element() {
                            return next_sel.matches(sib_id, tree);
                        }
                        curr_sibling = sib_node.previous_sibling;
                    } else {
                        break;
                    }
                }
                false
            }
            Combinator::SubsequentSibling => {
                let mut curr_sibling = tree.get(target_node).and_then(|n| n.previous_sibling);
                while let Some(sib_id) = curr_sibling {
                    if let Some(sib_node) = tree.get(sib_id) {
                        if sib_node.data.is_element() && next_sel.matches(sib_id, tree) {
                            return true;
                        }
                        curr_sibling = sib_node.previous_sibling;
                    } else {
                        break;
                    }
                }
                false
            }
        }
    }
}
