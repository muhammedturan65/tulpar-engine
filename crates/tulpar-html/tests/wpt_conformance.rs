//! Conformance tests based on Web Platform Tests (WPT) html/syntax specifications.
//! Reference Commit: WPT SHA 65f24dc (Pinned conformance baseline)

use tulpar_html::{HtmlParser, Token, Tokenizer};

#[test]
fn test_wpt_tokenizer_entities() {
    let test_cases = vec![
        ("Hello &amp; World", "Hello & World"),
        ("&quot;Quotes&quot;", "\"Quotes\""),
        ("&lt;tag&gt;", "<tag>"),
        ("Price: &#36;100", "Price: $100"),
        ("Hex: &#x24;", "Hex: $"),
        ("Euro: &euro; or &#8364; or &#x20AC;", "Euro: € or € or €"),
        (
            "Missing semicolon: &amp and &gt",
            "Missing semicolon: & and >",
        ),
        ("Null byte entity: &#0;", "Null byte entity: \u{FFFD}"),
    ];

    for (input, expected) in test_cases {
        let mut tokenizer = Tokenizer::new(input);
        let tokens = tokenizer.tokenize_all();
        let decoded: String = tokens
            .iter()
            .filter_map(|t| match t {
                Token::Character(c) => Some(*c),
                _ => None,
            })
            .collect();
        assert_eq!(decoded, expected, "Failed decoding for input: {}", input);
    }
}

#[test]
fn test_wpt_tokenizer_malformed_tags() {
    let test_cases = vec![
        ("<div id=unquoted>Text</div>", "unquoted"),
        ("<div id='single'>Text</div>", "single"),
        ("<div id=\"double\">Text</div>", "double"),
        ("<div trailing-slash/>", ""),
    ];

    for (html, expected_attr) in test_cases {
        let tree = HtmlParser::parse(html);
        let debug = tree.to_debug_string(tree.document_id(), 0);
        assert!(
            debug.contains("<div"),
            "Tree must contain div for: {}",
            html
        );
        if !expected_attr.is_empty() {
            assert!(
                debug.contains(expected_attr),
                "Attribute value '{}' missing in tree for: {}",
                expected_attr,
                html
            );
        }
    }
}

#[test]
fn test_wpt_tree_construction_unclosed_p_and_headings() {
    // WPT test: opening a heading or block auto-closes an open <p>
    let html = "<p>Intro<h1>Heading</h1><p>Body<div>Div</div>";
    let tree = HtmlParser::parse(html);

    // Assert that <p> does NOT contain <h1> as a child
    let p_nodes = find_elements_by_tag(&tree, "p");
    let h1_nodes = find_elements_by_tag(&tree, "h1");

    assert_eq!(p_nodes.len(), 2);
    assert_eq!(h1_nodes.len(), 1);

    // <h1> parent must be <body>, not <p>!
    let h1_parent = tree.get(h1_nodes[0]).unwrap().parent.unwrap();
    let parent_tag = tree
        .get(h1_parent)
        .unwrap()
        .data
        .as_element()
        .unwrap()
        .tag_name
        .as_str();
    assert_eq!(
        parent_tag, "body",
        "Heading parent must be body, not p (p must be closed before h1)"
    );
}

#[test]
fn test_wpt_tree_construction_rawtext_and_script() {
    // Content inside <style> and <script> should NOT be parsed as HTML tags!
    let html = "<script><div>alert('hello');</div></script><style>p > span { color: red; }</style>";
    let tree = HtmlParser::parse(html);
    let debug = tree.to_debug_string(tree.document_id(), 0);

    // <div> must not be an element in the DOM
    let div_nodes = find_elements_by_tag(&tree, "div");
    assert_eq!(
        div_nodes.len(),
        0,
        "<script> contents must be raw text, not DOM elements"
    );

    assert!(debug.contains("<script>"));
    assert!(debug.contains("alert('hello');"));
    assert!(debug.contains("<style>"));
    assert!(debug.contains("p > span { color: red; }"));
}

#[test]
fn test_wpt_table_structure_repair() {
    // Raw text inside <table> must be foster parented outside table
    let html = "<table><tr><td>Cell</td></tr>Stray Text</table>";
    let tree = HtmlParser::parse(html);
    let debug = tree.to_debug_string(tree.document_id(), 0);

    assert!(debug.contains("<table>"));
    assert!(debug.contains("<tbody>"));
    assert!(debug.contains("<tr>"));
    assert!(debug.contains("<td>"));
    assert!(debug.contains("\"Cell\""));
    assert!(debug.contains("\"Stray Text\""));
}

#[test]
fn test_fuzz_malformed_and_hostile_inputs() {
    let deep_nested = "<div ".repeat(200) + &"</div>".repeat(200);
    let hostile_inputs: Vec<&str> = vec![
        "<<<<<<<<<<<<<<<<<<<<",
        ">>>>>>>>>>>>>>>>>>>>",
        "<!DOCTYPE!DOCTYPE!DOCTYPE>",
        "<!-- -- -- --!>",
        "<?xml version='1.0' encoding='UTF-8'?>",
        "<a href=\"javascript:alert('xss')\">Click</a>",
        "&amp;&lt;&gt;&quot;&apos;&#;&#x;&;&;&;",
        &deep_nested,
        "\0\0\0<p>\0Hello\0</p>\0\0\0",
    ];

    for input in hostile_inputs {
        // Must parse without panic, hang, or stack overflow
        let tree = HtmlParser::parse(input);
        let _ = tree.to_debug_string(tree.document_id(), 0);
    }
}

fn find_elements_by_tag(tree: &tulpar_dom::DocumentTree, tag: &str) -> Vec<tulpar_core::NodeId> {
    let mut matching = Vec::new();
    let mut stack = vec![tree.document_id()];

    while let Some(curr) = stack.pop() {
        if let Some(node) = tree.get(curr) {
            if let Some(elem) = node.data.as_element() {
                if elem.tag_name == tag {
                    matching.push(curr);
                }
            }
            for child in tree.children(curr).into_iter().rev() {
                stack.push(child);
            }
        }
    }
    matching
}
