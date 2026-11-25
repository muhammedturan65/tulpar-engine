//! Document-wide style resolution traversing the DOM and resolving computed styles.

use crate::cascade::{Cascade, CompiledRule};
use crate::computed::ComputedStyle;
use std::collections::HashMap;
use tulpar_core::NodeId;
use tulpar_css::StyleSheet;
use tulpar_dom::DocumentTree;

pub struct StyleResolver;

impl StyleResolver {
    /// Traverses the entire DocumentTree and resolves ComputedStyle for every element.
    pub fn resolve_document(
        tree: &DocumentTree,
        stylesheets: &[StyleSheet],
    ) -> HashMap<NodeId, ComputedStyle> {
        let compiled_rules = Cascade::compile_stylesheets(stylesheets);
        let mut styles = HashMap::new();
        let doc_id = tree.document_id();

        // Recursively resolve starting from document root children
        for root_child in tree.children(doc_id) {
            Self::resolve_subtree(root_child, tree, &compiled_rules, None, &mut styles);
        }

        styles
    }

    fn resolve_subtree(
        node_id: NodeId,
        tree: &DocumentTree,
        rules: &[CompiledRule],
        parent_style: Option<&ComputedStyle>,
        styles: &mut HashMap<NodeId, ComputedStyle>,
    ) {
        let node = match tree.get(node_id) {
            Some(n) => n,
            None => return,
        };

        if node.data.is_element() {
            let computed =
                Cascade::resolve_for_element_compiled(node_id, tree, rules, parent_style);
            styles.insert(node_id, computed.clone());

            for child_id in tree.children(node_id) {
                Self::resolve_subtree(child_id, tree, rules, Some(&computed), styles);
            }
        } else {
            for child_id in tree.children(node_id) {
                Self::resolve_subtree(child_id, tree, rules, parent_style, styles);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::values::{Color, Display};
    use tulpar_css::{CssParser, OriginKind};
    use tulpar_dom::Namespace;

    #[test]
    fn test_cascade_specificity_and_inheritance() {
        let mut tree = DocumentTree::new();
        let doc_id = tree.document_id();
        let html = tree.create_element("html", Namespace::Html);
        let body = tree.create_element("body", Namespace::Html);
        let div = tree.create_element("div", Namespace::Html);
        let p = tree.create_element("p", Namespace::Html);

        tree.append_child(doc_id, html).unwrap();
        tree.append_child(html, body).unwrap();
        tree.append_child(body, div).unwrap();
        tree.append_child(div, p).unwrap();

        if let Some(elem) = tree.get_mut(p).and_then(|n| n.data.as_element_mut()) {
            elem.set_attribute("id", "special");
            elem.set_attribute("class", "text-box alert");
        }

        let css = r#"
            body {
                color: red;
                font-size: 20px;
            }
            p {
                color: green;
                font-size: 14px;
            }
            .text-box {
                color: blue;
            }
            #special {
                color: #ffffff;
            }
        "#;

        let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
        let styles = StyleResolver::resolve_document(&tree, &[sheet]);

        let p_style = styles.get(&p).expect("p must have resolved style");

        // Specificity: #special (1,0,0) beats .text-box (0,1,0) beats p (0,0,1) beats body (inherited)
        assert_eq!(p_style.color, Color::WHITE);
        assert_eq!(p_style.font_size, 14.0);
        assert_eq!(p_style.display, Display::Block);
    }

    #[test]
    fn test_important_overrides_specificity() {
        let mut tree = DocumentTree::new();
        let doc_id = tree.document_id();
        let p = tree.create_element("p", Namespace::Html);
        tree.append_child(doc_id, p).unwrap();

        if let Some(elem) = tree.get_mut(p).and_then(|n| n.data.as_element_mut()) {
            elem.set_attribute("id", "target");
        }

        let css = r#"
            #target {
                color: blue;
            }
            p {
                color: red !important;
            }
        "#;

        let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
        let styles = StyleResolver::resolve_document(&tree, &[sheet]);

        let p_style = styles.get(&p).expect("p must have resolved style");
        assert_eq!(p_style.color, Color::RED);
    }

    #[test]
    fn test_css_variables_resolution() {
        let mut tree = DocumentTree::new();
        let doc_id = tree.document_id();
        let div = tree.create_element("div", Namespace::Html);
        let span = tree.create_element("span", Namespace::Html);
        tree.append_child(doc_id, div).unwrap();
        tree.append_child(div, span).unwrap();

        let css = r#"
            div {
                --theme-color: #00ff00;
            }
            span {
                color: var(--theme-color, red);
            }
        "#;

        let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
        let styles = StyleResolver::resolve_document(&tree, &[sheet]);

        let span_style = styles.get(&span).expect("span must have resolved style");
        assert_eq!(span_style.color, Color::rgb(0, 255, 0));
    }
}
