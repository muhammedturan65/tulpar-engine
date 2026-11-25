//! Tulpar Engine CLI & Browser entry point.

use std::env;
use tulpar_core::{get_engine_capabilities, Size};
use tulpar_css::{CssParser, OriginKind};
use tulpar_html::HtmlParser;
use tulpar_layout::LayoutEngine;
use tulpar_security::{get_schemeful_site, PublicSuffixList};
use tulpar_style::StyleResolver;

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.iter().any(|arg| arg == "--diagnose" || arg == "-d") {
        print_diagnostics();
        return;
    }

    if let Some(pos) = args.iter().position(|arg| arg == "--parse-html") {
        if let Some(html_input) = args.get(pos + 1) {
            println!("Parsing HTML with Tulpar WHATWG Engine:\n{}", html_input);
            println!("--- DOM TREE ---");
            let tree = HtmlParser::parse(html_input);
            print!("{}", tree.to_debug_string(tree.document_id(), 0));

            // Also resolve styles if any
            let empty_sheets = vec![];
            let styles = StyleResolver::resolve_document(&tree, &empty_sheets);
            println!("Computed styles resolved for {} elements.", styles.len());
            return;
        }
    }

    if let Some(pos) = args.iter().position(|arg| arg == "--parse-css") {
        if let Some(css_input) = args.get(pos + 1) {
            println!("Parsing CSS with Tulpar CSS3 Engine:\n{}", css_input);
            let sheet = CssParser::parse_stylesheet(css_input, OriginKind::Author);
            println!("Parsed {} rules successfully.", sheet.rules.len());
            return;
        }
    }

    if let Some(pos) = args.iter().position(|arg| arg == "--layout") {
        if let Some(html_input) = args.get(pos + 1) {
            println!("Tulpar Engine Layout Pipeline (HTML -> Styles -> Fragment Tree):");
            let tree = HtmlParser::parse(html_input);

            let css_input = if let Some(css_pos) = args.iter().position(|arg| arg == "--css") {
                args.get(css_pos + 1).map(|s| s.as_str()).unwrap_or("")
            } else {
                ""
            };

            let sheets = if !css_input.is_empty() {
                vec![CssParser::parse_stylesheet(css_input, OriginKind::Author)]
            } else {
                vec![]
            };

            let styles = StyleResolver::resolve_document(&tree, &sheets);
            let viewport = Size::new(800.0, 600.0);
            let fragment_tree = LayoutEngine::layout_document(&tree, &styles, viewport);

            println!("--- FRAGMENT TREE (Viewport: 800x600) ---");
            if let Some(root_id) = fragment_tree.root() {
                print!("{}", fragment_tree.to_debug_string(root_id, 0));
            } else {
                println!("(Empty fragment tree)");
            }
            println!("Total fragments allocated: {}", fragment_tree.len());
            return;
        }
    }

    if args.iter().any(|arg| arg == "--version" || arg == "-v") {
        println!("Tulpar Engine v0.1.0 (Independent Rust Web Browser Engine)");
        return;
    }

    println!("Tulpar Engine v0.1.0");
    println!("Usage: tulpar-browser [--diagnose | -d] [--parse-html \"<html...>\"] [--parse-css \"<css...>\"] [--layout \"<html...>\" [--css \"<css...>\"]] [--version | -v]");
    println!("\nRun with '--diagnose' to view the subsystem capability and conformance matrix.");
}

fn print_diagnostics() {
    println!("============================================================");
    println!("               TULPAR ENGINE DIAGNOSTICS                    ");
    println!("============================================================");
    println!("Engine Identity : Independent Rust Web Browser Engine");
    println!("Milestone Phase : M003 (Layout, Box Model & Fragment Tree Foundation)");
    println!("License         : Apache-2.0");
    println!("Target OS       : Windows, Linux, macOS\n");

    let psl = PublicSuffixList::default();
    let sample_site = get_schemeful_site(&psl, "https", "sub.example.co.uk");
    println!("Security R-005  : Active PSL (e.g. 'sub.example.co.uk' -> '{}')", sample_site);
    println!("HTML Parser     : Active WHATWG Tokenizer + Tree Construction Engine");
    println!("CSS & Cascade   : Active CSS3 Syntax, Selectors L4 & Cascade L4 Engine");
    println!("Layout Engine   : Active BFC + IFC Box Model & Fragment Tree Engine");
    println!();

    println!("{:<14} | {:<32} | {:<30} | Notes", "Subsystem", "Feature", "Status");
    println!("{:-<14}-+-{:-<32}-+-{:-<30}-+-------------------------", "", "", "");

    for cap in get_engine_capabilities() {
        println!(
            "{:<14} | {:<32} | {:<30} | {}",
            cap.subsystem, cap.feature, cap.status.to_string(), cap.notes
        );
    }
    println!("============================================================");
}
