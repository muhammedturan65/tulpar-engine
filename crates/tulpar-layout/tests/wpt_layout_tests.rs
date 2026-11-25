//! WPT Layout Conformance & Golden Reference Tests.
//! Pinned Baseline: WPT CSS 2.1 Box Model, Visual Formatting Model, and Normal Flow.
//! Reference Commit: WPT SHA 65f24dc

use tulpar_core::{NodeId, Size};
use tulpar_css::{CssParser, OriginKind};
use tulpar_dom::{DocumentTree, Namespace};
use tulpar_layout::{FragmentTree, LayoutEngine};
use tulpar_style::StyleResolver;

#[test]
fn test_wpt_box_model_content_and_border_box() {
    let mut tree = DocumentTree::new();
    let doc_id = tree.document_id();
    let html = tree.create_element("html", Namespace::Html);
    let body = tree.create_element("body", Namespace::Html);
    let box1 = tree.create_element("div", Namespace::Html);
    let box2 = tree.create_element("div", Namespace::Html);

    if let Some(e) = tree.get_mut(box1).and_then(|n| n.data.as_element_mut()) {
        e.set_attribute("id", "box1");
    }
    if let Some(e) = tree.get_mut(box2).and_then(|n| n.data.as_element_mut()) {
        e.set_attribute("id", "box2");
    }

    tree.append_child(doc_id, html).unwrap();
    tree.append_child(html, body).unwrap();
    tree.append_child(body, box1).unwrap();
    tree.append_child(body, box2).unwrap();

    let css = r#"
        body { margin: 0; }
        #box1 {
            box-sizing: content-box;
            width: 200px;
            height: 100px;
            padding: 10px;
            border-width: 5px;
            margin: 20px;
        }
        #box2 {
            box-sizing: border-box;
            width: 200px;
            height: 100px;
            padding: 10px;
            border-width: 5px;
            margin: 20px;
        }
    "#;

    let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
    let styles = StyleResolver::resolve_document(&tree, &[sheet]);
    let layout = LayoutEngine::layout_document(&tree, &styles, Size::new(800.0, 600.0));

    // Box 1 (content-box):
    // content = 200x100
    // border-box = 200 + 2*10 (pad) + 2*5 (border) = 230 x 130
    let f_box1 = find_fragment_by_tag_or_id(&layout, layout.root().unwrap(), "box1")
        .expect("box1 fragment must exist");

    assert_eq!(f_box1.content_bounds.size.width, 200.0);
    assert_eq!(f_box1.content_bounds.size.height, 100.0);
    assert_eq!(f_box1.bounds.size.width, 230.0);
    assert_eq!(f_box1.bounds.size.height, 130.0);

    // Box 2 (border-box):
    // border-box = 200x100
    // content = 200 - 20 (pad) - 10 (border) = 170 x 70
    let f_box2 = find_fragment_by_tag_or_id(&layout, layout.root().unwrap(), "box2")
        .expect("box2 fragment must exist");

    assert_eq!(f_box2.bounds.size.width, 200.0);
    assert_eq!(f_box2.bounds.size.height, 100.0);
    assert_eq!(f_box2.content_bounds.size.width, 170.0);
    assert_eq!(f_box2.content_bounds.size.height, 70.0);
}

#[test]
fn test_wpt_bfc_vertical_stacking_and_margin_collapse() {
    let mut tree = DocumentTree::new();
    let doc_id = tree.document_id();
    let html = tree.create_element("html", Namespace::Html);
    let body = tree.create_element("body", Namespace::Html);
    let top_box = tree.create_element("div", Namespace::Html);
    let bottom_box = tree.create_element("div", Namespace::Html);

    if let Some(e) = tree.get_mut(top_box).and_then(|n| n.data.as_element_mut()) {
        e.set_attribute("id", "top");
    }
    if let Some(e) = tree
        .get_mut(bottom_box)
        .and_then(|n| n.data.as_element_mut())
    {
        e.set_attribute("id", "bottom");
    }

    tree.append_child(doc_id, html).unwrap();
    tree.append_child(html, body).unwrap();
    tree.append_child(body, top_box).unwrap();
    tree.append_child(body, bottom_box).unwrap();

    let css = r#"
        body { margin: 0; }
        #top {
            width: 300px;
            height: 100px;
            margin-bottom: 30px;
        }
        #bottom {
            width: 300px;
            height: 100px;
            margin-top: 20px;
        }
    "#;

    let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
    let styles = StyleResolver::resolve_document(&tree, &[sheet]);
    let layout = LayoutEngine::layout_document(&tree, &styles, Size::new(800.0, 600.0));

    let f_top = find_fragment_by_tag_or_id(&layout, layout.root().unwrap(), "top").unwrap();
    let f_bottom = find_fragment_by_tag_or_id(&layout, layout.root().unwrap(), "bottom").unwrap();

    // Top box starts at y = 0, height = 100
    assert_eq!(f_top.bounds.origin.y, 0.0);
    assert_eq!(f_top.bounds.size.height, 100.0);

    // Collapsed margin between top (mb=30) and bottom (mt=20) is max(30, 20) = 30px!
    // Bottom box must start at y = 100 + 30 = 130!
    assert_eq!(f_bottom.bounds.origin.y, 130.0);
}

#[test]
fn test_wpt_ifc_text_measurement_and_line_wrapping() {
    let mut tree = DocumentTree::new();
    let doc_id = tree.document_id();
    let html = tree.create_element("html", Namespace::Html);
    let body = tree.create_element("body", Namespace::Html);
    let p = tree.create_element("p", Namespace::Html);
    let text = tree.create_text("The quick brown fox jumps over the lazy dog");

    tree.append_child(doc_id, html).unwrap();
    tree.append_child(html, body).unwrap();
    tree.append_child(body, p).unwrap();
    tree.append_child(p, text).unwrap();

    // With a narrow container width, text must wrap into multiple lines
    let css = r#"
        body { margin: 0; }
        p {
            width: 120px;
            font-size: 16px;
            margin: 0;
            padding: 0;
        }
    "#;

    let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
    let styles = StyleResolver::resolve_document(&tree, &[sheet]);
    let layout = LayoutEngine::layout_document(&tree, &styles, Size::new(800.0, 600.0));

    let f_p = find_fragment_by_node_id(&layout, layout.root().unwrap(), p)
        .expect("p fragment must exist");

    // The paragraph has multiple text child lines
    assert!(f_p.children.len() >= 2);
    // Height must be multiple lines (line height = 16 * 1.2 = 19.2)
    assert!(f_p.bounds.size.height >= 38.0);
}

#[test]
fn test_wpt_positioning_relative_and_absolute() {
    let mut tree = DocumentTree::new();
    let doc_id = tree.document_id();
    let html = tree.create_element("html", Namespace::Html);
    let body = tree.create_element("body", Namespace::Html);
    let container = tree.create_element("div", Namespace::Html);
    let rel_box = tree.create_element("div", Namespace::Html);
    let abs_box = tree.create_element("div", Namespace::Html);

    if let Some(e) = tree
        .get_mut(container)
        .and_then(|n| n.data.as_element_mut())
    {
        e.set_attribute("id", "container");
    }
    if let Some(e) = tree.get_mut(rel_box).and_then(|n| n.data.as_element_mut()) {
        e.set_attribute("id", "rel");
    }
    if let Some(e) = tree.get_mut(abs_box).and_then(|n| n.data.as_element_mut()) {
        e.set_attribute("id", "abs");
    }

    tree.append_child(doc_id, html).unwrap();
    tree.append_child(html, body).unwrap();
    tree.append_child(body, container).unwrap();
    tree.append_child(container, rel_box).unwrap();
    tree.append_child(container, abs_box).unwrap();

    let css = r#"
        body { margin: 0; }
        #container {
            width: 400px;
            height: 300px;
            margin: 10px;
        }
        #rel {
            position: relative;
            top: 15px;
            left: 25px;
            width: 100px;
            height: 50px;
        }
        #abs {
            position: absolute;
            top: 80px;
            left: 120px;
            width: 80px;
            height: 40px;
        }
    "#;

    let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
    let styles = StyleResolver::resolve_document(&tree, &[sheet]);
    let layout = LayoutEngine::layout_document(&tree, &styles, Size::new(800.0, 600.0));

    let f_rel = find_fragment_by_tag_or_id(&layout, layout.root().unwrap(), "rel").unwrap();
    let f_abs = find_fragment_by_tag_or_id(&layout, layout.root().unwrap(), "abs").unwrap();

    // Container content starts at x=10, y=10
    // Relative box normal flow would be at (10, 10), but with top:15, left:25 it is at (35, 25)
    assert_eq!(f_rel.bounds.origin.x, 35.0);
    assert_eq!(f_rel.bounds.origin.y, 25.0);

    // Absolute box is placed relative to container at (10 + 120 = 130, 10 + 80 = 90)
    assert_eq!(f_abs.bounds.origin.x, 130.0);
    assert_eq!(f_abs.bounds.origin.y, 90.0);
}

#[test]
fn test_wpt_display_none_generates_no_fragment() {
    let mut tree = DocumentTree::new();
    let doc_id = tree.document_id();
    let html = tree.create_element("html", Namespace::Html);
    let body = tree.create_element("body", Namespace::Html);
    let visible_div = tree.create_element("div", Namespace::Html);
    let hidden_div = tree.create_element("div", Namespace::Html);

    if let Some(e) = tree
        .get_mut(visible_div)
        .and_then(|n| n.data.as_element_mut())
    {
        e.set_attribute("id", "visible");
    }
    if let Some(e) = tree
        .get_mut(hidden_div)
        .and_then(|n| n.data.as_element_mut())
    {
        e.set_attribute("id", "hidden");
    }

    tree.append_child(doc_id, html).unwrap();
    tree.append_child(html, body).unwrap();
    tree.append_child(body, visible_div).unwrap();
    tree.append_child(body, hidden_div).unwrap();

    let css = r#"
        #visible { width: 100px; height: 50px; }
        #hidden { display: none; width: 500px; height: 500px; }
    "#;

    let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
    let styles = StyleResolver::resolve_document(&tree, &[sheet]);
    let layout = LayoutEngine::layout_document(&tree, &styles, Size::new(800.0, 600.0));

    assert!(find_fragment_by_tag_or_id(&layout, layout.root().unwrap(), "visible").is_some());
    assert!(find_fragment_by_tag_or_id(&layout, layout.root().unwrap(), "hidden").is_none());
}

#[test]
fn test_fuzz_pathological_and_deep_layout() {
    let mut tree = DocumentTree::new();
    let doc_id = tree.document_id();
    let html = tree.create_element("html", Namespace::Html);
    let body = tree.create_element("body", Namespace::Html);
    tree.append_child(doc_id, html).unwrap();
    tree.append_child(html, body).unwrap();

    // 100-level nested deep tree
    let mut curr = body;
    for _ in 0..100 {
        let child = tree.create_element("div", Namespace::Html);
        tree.append_child(curr, child).unwrap();
        curr = child;
    }

    let css = r#"
        div {
            width: 100%;
            height: auto;
            margin: 1px;
            padding: 1px;
        }
    "#;

    let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
    let styles = StyleResolver::resolve_document(&tree, &[sheet]);

    // Must layout cleanly without stack overflow or NaN coordinates
    let layout = LayoutEngine::layout_document(&tree, &styles, Size::new(1024.0, 768.0));
    assert!(!layout.is_empty());
}

#[test]
fn test_wpt_percentage_height_with_definite_parent() {
    let mut tree = DocumentTree::new();
    let doc_id = tree.document_id();
    let html = tree.create_element("html", Namespace::Html);
    let body = tree.create_element("body", Namespace::Html);
    let parent = tree.create_element("div", Namespace::Html);
    let child = tree.create_element("div", Namespace::Html);

    if let Some(e) = tree.get_mut(parent).and_then(|n| n.data.as_element_mut()) {
        e.set_attribute("id", "parent");
    }
    if let Some(e) = tree.get_mut(child).and_then(|n| n.data.as_element_mut()) {
        e.set_attribute("id", "child");
    }

    tree.append_child(doc_id, html).unwrap();
    tree.append_child(html, body).unwrap();
    tree.append_child(body, parent).unwrap();
    tree.append_child(parent, child).unwrap();

    let css = r#"
        body { margin: 0; }
        #parent { width: 400px; height: 300px; padding: 0; margin: 0; }
        #child { width: 100%; height: 50%; }
    "#;

    let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
    let styles = StyleResolver::resolve_document(&tree, &[sheet]);
    let layout = LayoutEngine::layout_document(&tree, &styles, Size::new(800.0, 600.0));

    let f_child = find_fragment_by_tag_or_id(&layout, layout.root().unwrap(), "child").unwrap();
    assert_eq!(f_child.bounds.size.width, 400.0);
    // 50% of parent 300px height = 150px!
    assert_eq!(f_child.bounds.size.height, 150.0);
}

#[test]
fn test_wpt_percentage_margins_relative_to_width() {
    let mut tree = DocumentTree::new();
    let doc_id = tree.document_id();
    let html = tree.create_element("html", Namespace::Html);
    let body = tree.create_element("body", Namespace::Html);
    let container = tree.create_element("div", Namespace::Html);
    let inner = tree.create_element("div", Namespace::Html);

    if let Some(e) = tree
        .get_mut(container)
        .and_then(|n| n.data.as_element_mut())
    {
        e.set_attribute("id", "container");
    }
    if let Some(e) = tree.get_mut(inner).and_then(|n| n.data.as_element_mut()) {
        e.set_attribute("id", "inner");
    }

    tree.append_child(doc_id, html).unwrap();
    tree.append_child(html, body).unwrap();
    tree.append_child(body, container).unwrap();
    tree.append_child(container, inner).unwrap();

    let css = r#"
        body { margin: 0; }
        #container { width: 500px; height: 200px; padding: 0; margin: 0; }
        #inner { width: 100px; height: 50px; margin-top: 10%; margin-left: 10%; }
    "#;

    let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
    let styles = StyleResolver::resolve_document(&tree, &[sheet]);
    let layout = LayoutEngine::layout_document(&tree, &styles, Size::new(800.0, 600.0));

    let f_inner = find_fragment_by_tag_or_id(&layout, layout.root().unwrap(), "inner").unwrap();
    // In CSS 2.1 §8.3, margin-top: 10% is 10% of container WIDTH (500px) = 50px (NOT 10% of height)!
    assert_eq!(f_inner.bounds.origin.x, 50.0);
    assert_eq!(f_inner.bounds.origin.y, 50.0);
}

// --- Helper search functions ---

fn find_fragment_by_tag_or_id<'a>(
    tree: &'a FragmentTree,
    current_id: tulpar_layout::FragmentId,
    target_id_attr: &str,
) -> Option<&'a tulpar_layout::FragmentNode> {
    let node = tree.get(current_id)?;

    if node.id_attr.as_deref() == Some(target_id_attr)
        || node.tag_name.as_deref() == Some(target_id_attr)
    {
        return Some(node);
    }

    for child_id in &node.children {
        if let Some(found) = find_fragment_by_tag_or_id(tree, *child_id, target_id_attr) {
            return Some(found);
        }
    }

    None
}

fn find_fragment_by_node_id(
    tree: &FragmentTree,
    current_id: tulpar_layout::FragmentId,
    target_node_id: NodeId,
) -> Option<&tulpar_layout::FragmentNode> {
    let node = tree.get(current_id)?;
    if node.node_id == Some(target_node_id) {
        return Some(node);
    }

    for child_id in &node.children {
        if let Some(found) = find_fragment_by_node_id(tree, *child_id, target_node_id) {
            return Some(found);
        }
    }

    None
}
