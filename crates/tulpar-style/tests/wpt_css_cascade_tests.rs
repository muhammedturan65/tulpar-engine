//! Conformance tests based on WPT CSS Syntax, Selectors Level 4, and Cascade Level 4.
//! Reference Commit: WPT SHA 65f24dc (Pinned conformance baseline)

use tulpar_css::{CssParser, OriginKind};
use tulpar_dom::{DocumentTree, Namespace};
use tulpar_style::{Color, Display, Length, StyleResolver};

#[test]
fn test_wpt_css_syntax_error_recovery() {
    let css = r#"
        p { color: red; invalid_property:::;;; background-color: blue; }
        @unknown-at-rule with prelude { color: yellow; }
        div { font-size: 20px; }
    "#;

    let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
    assert_eq!(sheet.rules.len(), 3);

    // Ensure parser recovered and parsed background-color and div font-size
    let mut tree = DocumentTree::new();
    let doc_id = tree.document_id();
    let html = tree.create_element("html", Namespace::Html);
    let body = tree.create_element("body", Namespace::Html);
    let p = tree.create_element("p", Namespace::Html);
    let div = tree.create_element("div", Namespace::Html);
    tree.append_child(doc_id, html).unwrap();
    tree.append_child(html, body).unwrap();
    tree.append_child(body, p).unwrap();
    tree.append_child(body, div).unwrap();

    let styles = StyleResolver::resolve_document(&tree, &[sheet]);
    let p_style = styles.get(&p).unwrap();
    let div_style = styles.get(&div).unwrap();

    assert_eq!(p_style.color, Color::RED);
    assert_eq!(p_style.background_color, Color::BLUE);
    assert_eq!(div_style.font_size, 20.0);
}

#[test]
fn test_wpt_selector_combinators_and_attributes() {
    let mut tree = DocumentTree::new();
    let doc_id = tree.document_id();

    let html = tree.create_element("html", Namespace::Html);
    let body = tree.create_element("body", Namespace::Html);
    let header = tree.create_element("header", Namespace::Html);
    let nav = tree.create_element("nav", Namespace::Html);
    let ul = tree.create_element("ul", Namespace::Html);
    let li1 = tree.create_element("li", Namespace::Html);
    let li2 = tree.create_element("li", Namespace::Html);
    let a1 = tree.create_element("a", Namespace::Html);
    let a2 = tree.create_element("a", Namespace::Html);

    tree.append_child(doc_id, html).unwrap();
    tree.append_child(html, body).unwrap();
    tree.append_child(body, header).unwrap();
    tree.append_child(header, nav).unwrap();
    tree.append_child(nav, ul).unwrap();
    tree.append_child(ul, li1).unwrap();
    tree.append_child(ul, li2).unwrap();
    tree.append_child(li1, a1).unwrap();
    tree.append_child(li2, a2).unwrap();

    if let Some(elem) = tree.get_mut(a1).and_then(|n| n.data.as_element_mut()) {
        elem.set_attribute("href", "https://example.com/download.png");
        elem.set_attribute("data-type", "secure-link");
    }
    if let Some(elem) = tree.get_mut(a2).and_then(|n| n.data.as_element_mut()) {
        elem.set_attribute("href", "http://insecure.org/page.html");
    }

    let css = r#"
        /* Child combinator */
        header > nav {
            display: flex;
        }
        /* Descendant combinator with attribute prefix selector */
        nav a[href^="https"] {
            color: green;
        }
        /* Attribute suffix selector */
        a[href$=".png"] {
            background-color: white;
        }
        /* Substring attribute selector */
        a[data-type*="secure"] {
            font-size: 18px;
        }
        /* Sibling combinator: li + li (matches li2, not li1) */
        li + li {
            margin-top: 10px;
        }
    "#;

    let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
    let styles = StyleResolver::resolve_document(&tree, &[sheet]);

    let nav_style = styles.get(&nav).unwrap();
    let a1_style = styles.get(&a1).unwrap();
    let a2_style = styles.get(&a2).unwrap();
    let li1_style = styles.get(&li1).unwrap();
    let li2_style = styles.get(&li2).unwrap();

    assert_eq!(nav_style.display, Display::Flex);
    assert_eq!(a1_style.color, Color::GREEN);
    assert_eq!(a1_style.background_color, Color::WHITE);
    assert_eq!(a1_style.font_size, 18.0);
    // a2 should not match https or png or secure
    assert_ne!(a2_style.color, Color::GREEN);
    // Adjacent sibling check
    assert_eq!(li1_style.margin.top, Length::Px(0.0));
    assert_eq!(li2_style.margin.top, Length::Px(10.0));
}

#[test]
fn test_wpt_pseudo_classes_root_and_child() {
    let mut tree = DocumentTree::new();
    let doc_id = tree.document_id();
    let html = tree.create_element("html", Namespace::Html);
    let body = tree.create_element("body", Namespace::Html);
    let p1 = tree.create_element("p", Namespace::Html);
    let p2 = tree.create_element("p", Namespace::Html);

    tree.append_child(doc_id, html).unwrap();
    tree.append_child(html, body).unwrap();
    tree.append_child(body, p1).unwrap();
    tree.append_child(body, p2).unwrap();

    let css = r#"
        :root {
            --global-bg: #000000;
        }
        p:first-child {
            color: blue;
        }
        p:last-child {
            color: red;
        }
    "#;

    let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
    let styles = StyleResolver::resolve_document(&tree, &[sheet]);

    let html_style = styles.get(&html).unwrap();
    let p1_style = styles.get(&p1).unwrap();
    let p2_style = styles.get(&p2).unwrap();

    assert_eq!(html_style.custom_properties.get("--global-bg").unwrap(), "#000000");
    assert_eq!(p1_style.color, Color::BLUE);
    assert_eq!(p2_style.color, Color::RED);
}

#[test]
fn test_wpt_cascade_origin_and_importance() {
    let mut tree = DocumentTree::new();
    let doc_id = tree.document_id();
    let p = tree.create_element("p", Namespace::Html);
    tree.append_child(doc_id, p).unwrap();

    // 1. User Agent style: p { color: black; }
    let ua_sheet = CssParser::parse_stylesheet("p { color: black; }", OriginKind::UserAgent);
    // 2. Author normal style: p { color: blue; }
    let author_sheet = CssParser::parse_stylesheet("p { color: blue; }", OriginKind::Author);
    // 3. User Agent !important: p { color: red !important; }
    let ua_important = CssParser::parse_stylesheet("p { color: red !important; }", OriginKind::UserAgent);

    // Author normal beats UA normal
    let styles1 = StyleResolver::resolve_document(&tree, &[ua_sheet.clone(), author_sheet.clone()]);
    assert_eq!(styles1.get(&p).unwrap().color, Color::BLUE);

    // UA !important beats Author normal
    let styles2 = StyleResolver::resolve_document(&tree, &[ua_sheet, author_sheet, ua_important]);
    assert_eq!(styles2.get(&p).unwrap().color, Color::RED);
}

#[test]
fn test_fuzz_hostile_css_inputs() {
    let hostile_inputs = vec![
        "{}{}{}{{{{{{{{}}}}}}}}",
        "p { color: url('//unclosed-url",
        "div { font-family: \"unclosed string; color: red; }",
        ":::::::::::::::::::::::::::::",
        "@media ((((((((((((())))))))))))) {}",
        "body { width: 99999999999999999999999999999999999999999px; }",
        "/* unclosed comment at EOF...",
        "\\0\\0\\0\\0\\0 { color: red; }",
        "div { --a: var(--b); --b: var(--a); color: var(--a, blue); }",
    ];

    for css in hostile_inputs {
        let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
        let mut tree = DocumentTree::new();
        let doc_id = tree.document_id();
        let p = tree.create_element("p", Namespace::Html);
        tree.append_child(doc_id, p).unwrap();

        // Must resolve without panic, hang, or stack overflow
        let _ = StyleResolver::resolve_document(&tree, &[sheet]);
    }
}
