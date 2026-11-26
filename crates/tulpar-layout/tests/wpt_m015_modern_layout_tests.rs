//! WPT Modern CSS Layout Test Suite (Milestone M015)
//! Validates Flexbox (grow/shrink/basis/wrap/order/alignment/gaps),
//! CSS Grid (fr tracks/auto-placement/spans/gaps), Tables, Calc/Clamp, and Sticky positioning.

use tulpar_core::Size;
use tulpar_css::{CssParser, OriginKind};
use tulpar_html::HtmlParser;
use tulpar_layout::LayoutEngine;
use tulpar_style::StyleResolver;

fn layout_html_with_css(html: &str, css: &str, viewport: Size<f32>) -> tulpar_layout::FragmentTree {
    let tree = HtmlParser::parse(html);
    let full_css = format!("body {{ margin: 0; padding: 0; }} {}", css);
    let sheet = CssParser::parse_stylesheet(&full_css, OriginKind::Author);
    let styles = StyleResolver::resolve_document(&tree, &[sheet]);

    LayoutEngine::layout_document(&tree, &styles, viewport)
}

#[test]
fn test_wpt_m015_flexbox_row_grow_and_gap() {
    let html = r#"
        <div id="container">
            <div id="c1"></div>
            <div id="c2"></div>
        </div>
    "#;
    let css = r#"
        #container {
            display: flex;
            flex-direction: row;
            width: 310px;
            height: 100px;
            column-gap: 10px;
            margin: 0;
            padding: 0;
        }
        #c1 {
            flex-grow: 1;
            height: 50px;
            margin: 0;
            padding: 0;
        }
        #c2 {
            flex-grow: 2;
            height: 50px;
            margin: 0;
            padding: 0;
        }
    "#;

    let tree = layout_html_with_css(html, css, Size::new(800.0, 600.0));
    let c1 = tree.find_by_id("c1").expect("c1 must exist");
    let c2 = tree.find_by_id("c2").expect("c2 must exist");

    // Total width = 310, gap = 10, free = 300
    // c1 (grow 1) -> 100px, c2 (grow 2) -> 200px
    assert!(
        (c1.bounds.size.width - 100.0).abs() < 1.0,
        "c1 width was {}",
        c1.bounds.size.width
    );
    assert!(
        (c2.bounds.size.width - 200.0).abs() < 1.0,
        "c2 width was {}",
        c2.bounds.size.width
    );

    // Origin: c1 at 0, c2 at 100 + 10 = 110
    assert!((c1.bounds.origin.x - 0.0).abs() < 1.0);
    assert!((c2.bounds.origin.x - 110.0).abs() < 1.0);
}

#[test]
fn test_wpt_m015_flexbox_justify_content_and_align_items() {
    let html = r#"
        <div id="container">
            <div id="box"></div>
        </div>
    "#;
    let css = r#"
        #container {
            display: flex;
            width: 400px;
            height: 200px;
            justify-content: center;
            align-items: center;
            margin: 0;
            padding: 0;
        }
        #box {
            width: 100px;
            height: 60px;
            margin: 0;
            padding: 0;
        }
    "#;

    let tree = layout_html_with_css(html, css, Size::new(800.0, 600.0));
    let box_frag = tree.find_by_id("box").expect("box must exist");

    // Horizontally centered: (400 - 100) / 2 = 150
    assert!(
        (box_frag.bounds.origin.x - 150.0).abs() < 1.0,
        "x was {}",
        box_frag.bounds.origin.x
    );
    // Vertically centered: (200 - 60) / 2 = 70
    assert!(
        (box_frag.bounds.origin.y - 70.0).abs() < 1.0,
        "y was {}",
        box_frag.bounds.origin.y
    );
    assert_eq!(box_frag.bounds.size.width, 100.0);
    assert_eq!(box_frag.bounds.size.height, 60.0);
}

#[test]
fn test_wpt_m015_flexbox_wrap_multiline() {
    let html = r#"
        <div id="container">
            <div id="i1"></div>
            <div id="i2"></div>
        </div>
    "#;
    let css = r#"
        #container {
            display: flex;
            flex-wrap: wrap;
            width: 200px;
            margin: 0;
            padding: 0;
        }
        #i1 {
            width: 150px;
            height: 40px;
            margin: 0;
            padding: 0;
        }
        #i2 {
            width: 150px;
            height: 50px;
            margin: 0;
            padding: 0;
        }
    "#;

    let tree = layout_html_with_css(html, css, Size::new(800.0, 600.0));
    let i1 = tree.find_by_id("i1").expect("i1 must exist");
    let i2 = tree.find_by_id("i2").expect("i2 must exist");

    // Line 1: i1 at y = 0
    assert_eq!(i1.bounds.origin.y, 0.0);
    // Line 2: i2 wrapped to y = 40
    assert_eq!(i2.bounds.origin.y, 40.0);
    assert_eq!(i2.bounds.origin.x, 0.0);
}

#[test]
fn test_wpt_m015_flexbox_order_reordering() {
    let html = r#"
        <div id="container">
            <div id="first-dom"></div>
            <div id="second-dom"></div>
        </div>
    "#;
    let css = r#"
        #container {
            display: flex;
            width: 300px;
            margin: 0;
            padding: 0;
        }
        #first-dom {
            order: 2;
            width: 100px;
            height: 50px;
            margin: 0;
            padding: 0;
        }
        #second-dom {
            order: 1;
            width: 100px;
            height: 50px;
            margin: 0;
            padding: 0;
        }
    "#;

    let tree = layout_html_with_css(html, css, Size::new(800.0, 600.0));
    let first = tree.find_by_id("first-dom").expect("first must exist");
    let second = tree.find_by_id("second-dom").expect("second must exist");

    // Visual order: second-dom (order 1) comes before first-dom (order 2)
    assert_eq!(second.bounds.origin.x, 0.0);
    assert_eq!(first.bounds.origin.x, 100.0);
}

#[test]
fn test_wpt_m015_grid_fr_tracks_and_gaps() {
    let html = r#"
        <div id="grid">
            <div id="g1"></div>
            <div id="g2"></div>
            <div id="g3"></div>
        </div>
    "#;
    let css = r#"
        #grid {
            display: grid;
            grid-template-columns: 100px 1fr 2fr;
            width: 430px;
            column-gap: 15px;
            margin: 0;
            padding: 0;
        }
        #g1 { height: 40px; margin: 0; padding: 0; }
        #g2 { height: 40px; margin: 0; padding: 0; }
        #g3 { height: 40px; margin: 0; padding: 0; }
    "#;

    let tree = layout_html_with_css(html, css, Size::new(800.0, 600.0));
    let g1 = tree.find_by_id("g1").expect("g1 must exist");
    let g2 = tree.find_by_id("g2").expect("g2 must exist");
    let g3 = tree.find_by_id("g3").expect("g3 must exist");

    // Total width = 430. Gaps = 2 * 15 = 30. Fixed col 1 = 100. Remaining = 300.
    // Col 1: 100px (x = 0)
    assert_eq!(g1.bounds.size.width, 100.0);
    assert_eq!(g1.bounds.origin.x, 0.0);

    // Col 2: 1fr = 100px (x = 100 + 15 = 115)
    assert_eq!(g2.bounds.size.width, 100.0);
    assert_eq!(g2.bounds.origin.x, 115.0);

    // Col 3: 2fr = 200px (x = 115 + 100 + 15 = 230)
    assert_eq!(g3.bounds.size.width, 200.0);
    assert_eq!(g3.bounds.origin.x, 230.0);
}

#[test]
fn test_wpt_m015_grid_spans_and_auto_placement() {
    let html = r#"
        <div id="grid">
            <div id="spanned"></div>
            <div id="auto-item"></div>
        </div>
    "#;
    let css = r#"
        #grid {
            display: grid;
            grid-template-columns: 100px 100px 100px;
            width: 300px;
            margin: 0;
            padding: 0;
        }
        #spanned {
            grid-column: span 2;
            height: 40px;
            margin: 0;
            padding: 0;
        }
        #auto-item {
            height: 40px;
            margin: 0;
            padding: 0;
        }
    "#;

    let tree = layout_html_with_css(html, css, Size::new(800.0, 600.0));
    let spanned = tree.find_by_id("spanned").expect("spanned must exist");
    let auto_item = tree.find_by_id("auto-item").expect("auto-item must exist");

    // spanned covers 2 columns -> width = 200
    assert_eq!(spanned.bounds.origin.x, 0.0);
    assert_eq!(spanned.bounds.size.width, 200.0);

    // auto_item placed in 3rd column -> x = 200, width = 100
    assert_eq!(auto_item.bounds.origin.x, 200.0);
    assert_eq!(auto_item.bounds.size.width, 100.0);
}

#[test]
fn test_wpt_m015_table_formatting_context() {
    let html = r#"
        <table id="tbl">
            <tr>
                <td id="c1">Cell 1</td>
                <td id="c2">Cell 2</td>
            </tr>
        </table>
    "#;
    let css = r#"
        #tbl {
            width: 400px;
            margin: 0;
            padding: 0;
        }
        td {
            margin: 0;
            padding: 0;
        }
    "#;

    let tree = layout_html_with_css(html, css, Size::new(800.0, 600.0));
    let c1 = tree.find_by_id("c1").expect("c1 must exist");
    let c2 = tree.find_by_id("c2").expect("c2 must exist");

    // Table width = 400, 2 cells -> each cell width = 200
    assert_eq!(c1.bounds.size.width, 200.0);
    assert_eq!(c1.bounds.origin.x, 0.0);

    assert_eq!(c2.bounds.size.width, 200.0);
    assert_eq!(c2.bounds.origin.x, 200.0);
}

#[test]
fn test_wpt_m015_calc_and_clamp_values() {
    let html = r#"
        <div id="parent">
            <div id="calc-box"></div>
            <div id="clamp-box"></div>
        </div>
    "#;
    let css = r#"
        #parent {
            width: 500px;
            margin: 0;
            padding: 0;
        }
        #calc-box {
            width: calc(100% - 60px);
            height: 50px;
            margin: 0;
            padding: 0;
        }
        #clamp-box {
            width: clamp(100px, 50px, 300px);
            height: 50px;
            margin: 0;
            padding: 0;
        }
    "#;

    let tree = layout_html_with_css(html, css, Size::new(800.0, 600.0));
    let calc_box = tree.find_by_id("calc-box").expect("calc-box must exist");
    let clamp_box = tree.find_by_id("clamp-box").expect("clamp-box must exist");

    // 500 - 60 = 440
    assert_eq!(calc_box.bounds.size.width, 440.0);
    // clamp(100, 50, 300) = 100
    assert_eq!(clamp_box.bounds.size.width, 100.0);
}

#[test]
fn test_wpt_m015_sticky_positioning() {
    let html = r#"
        <div id="container">
            <div id="sticky-item"></div>
        </div>
    "#;
    let css = r#"
        #container {
            width: 300px;
            height: 500px;
            margin: 0;
            padding: 0;
        }
        #sticky-item {
            position: sticky;
            top: 25px;
            left: 15px;
            width: 100px;
            height: 50px;
            margin: 0;
            padding: 0;
        }
    "#;

    let tree = layout_html_with_css(html, css, Size::new(800.0, 600.0));
    let sticky = tree
        .find_by_id("sticky-item")
        .expect("sticky-item must exist");

    // Sticky offsets bounds relative to flow
    assert_eq!(sticky.bounds.origin.x, 15.0);
    assert_eq!(sticky.bounds.origin.y, 25.0);
    assert_eq!(sticky.bounds.size.width, 100.0);
    assert_eq!(sticky.bounds.size.height, 50.0);
}
