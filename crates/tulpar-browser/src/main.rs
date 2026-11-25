//! Tulpar Engine CLI & Browser entry point.

use std::cell::RefCell;
use std::env;
use std::rc::Rc;
use tulpar_core::{get_engine_capabilities, Size};
use tulpar_css::{CssParser, OriginKind};
use tulpar_html::HtmlParser;
use tulpar_js::{BoaRuntimeAdapter, DomBridge, EventLoop, JsRuntime, TimerManager};
use tulpar_layout::LayoutEngine;
use tulpar_paint::{PaintEngine, SoftwareSurface};
use tulpar_security::{get_schemeful_site, PublicSuffixList};
use tulpar_style::{Color, StyleResolver};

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

    if let Some(pos) = args.iter().position(|arg| arg == "--paint") {
        if let Some(html_input) = args.get(pos + 1) {
            println!("Tulpar Engine Rendering Pipeline (HTML -> Styles -> Layout -> Paint):");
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
            let display_list = PaintEngine::build_display_list(&fragment_tree);

            println!("--- RETAINED DISPLAY LIST (Items: {}) ---", display_list.len());
            print!("{}", display_list.to_debug_string());

            let mut surface = SoftwareSurface::new(800, 600);
            surface.clear(Color::WHITE);
            surface.rasterize(&display_list);
            println!("Software 2D rasterization complete (800x600 RGBA).");

            if let Some(out_pos) = args.iter().position(|arg| arg == "--output") {
                if let Some(out_path) = args.get(out_pos + 1) {
                    if let Err(e) = surface.save_ppm(out_path) {
                        eprintln!("Failed to save output PPM image: {}", e);
                    } else {
                        println!("Rasterized golden PPM image saved to: {}", out_path);
                    }
                }
            }

            return;
        }
    }

    if let Some(pos) = args.iter().position(|arg| arg == "--eval") {
        if let Some(script) = args.get(pos + 1) {
            println!("Executing script in Tulpar Boa Runtime Adapter:");
            let mut adapter = BoaRuntimeAdapter::new();
            match adapter.execute_script(script) {
                Ok(val) => println!("=> Result: {}", val),
                Err(err) => eprintln!("=> Exception: {}", err),
            }
            return;
        }
    }

    if let Some(pos) = args.iter().position(|arg| arg == "--eval-dom") {
        if let Some(html_input) = args.get(pos + 1) {
            let script = args.get(pos + 2).map(|s| s.as_str()).unwrap_or("");
            println!("Tulpar Full Pipeline: DOM Tree + JS Runtime + Event Loop:");
            let tree = Rc::new(RefCell::new(HtmlParser::parse(html_input)));
            let event_loop = Rc::new(RefCell::new(EventLoop::new()));
            let timers = Rc::new(RefCell::new(TimerManager::new()));

            let bridge = DomBridge::new(tree.clone(), event_loop.clone(), timers.clone());
            let mut adapter = BoaRuntimeAdapter::new();
            if let Err(e) = bridge.install(&mut adapter) {
                eprintln!("Failed to install DOM bindings: {}", e);
                return;
            }

            println!("Executing script: {}", script);
            match adapter.execute_script(script) {
                Ok(val) => println!("=> Result: {}", val),
                Err(err) => eprintln!("=> Exception: {}", err),
            }

            let mut total_steps = event_loop.borrow_mut().run_until_idle(&mut adapter).unwrap_or(0);

            // Connect timer scheduling: advance timer simulated time if timers were registered
            if timers.borrow().active_timers_count() > 0 {
                timers.borrow_mut().tick(1000, &mut event_loop.borrow_mut());
                total_steps += event_loop.borrow_mut().run_until_idle(&mut adapter).unwrap_or(0);
            }

            println!("Event loop ran {} turn(s) to idle.", total_steps);

            let logs = bridge.console_logs();
            if !logs.is_empty() {
                println!("--- CONSOLE LOGS ---");
                for line in logs {
                    println!("[console.log] {}", line);
                }
            }

            println!("--- MUTATED DOM TREE ---");
            let t = tree.borrow();
            print!("{}", t.to_debug_string(t.document_id(), 0));
            return;
        }
    }

    if args.iter().any(|arg| arg == "--version" || arg == "-v") {
        println!("Tulpar Engine v0.1.0 (Independent Rust Web Browser Engine)");
        return;
    }

    println!("Tulpar Engine v0.1.0");
    println!("Usage: tulpar-browser [--diagnose | -d] [--parse-html \"<html...>\"] [--parse-css \"<css...>\"] [--layout \"<html...>\" [--css \"<css...>\"]] [--paint \"<html...>\" [--css \"<css...>\"] [--output \"<out.ppm>\"]] [--eval \"<js...>\"] [--eval-dom \"<html...>\" \"<js...>\"] [--version | -v]");
    println!("\nRun with '--diagnose' to view the subsystem capability and conformance matrix.");
}

fn print_diagnostics() {
    println!("============================================================");
    println!("               TULPAR ENGINE DIAGNOSTICS                    ");
    println!("============================================================");
    println!("Engine Identity : Independent Rust Web Browser Engine");
    println!("Milestone Phase : M005 (JavaScript Runtime Adapter, Event Loop & DOM Bindings)");
    println!("License         : Apache-2.0");
    println!("Target OS       : Windows, Linux, macOS\n");

    let psl = PublicSuffixList::default();
    let sample_site = get_schemeful_site(&psl, "https", "sub.example.co.uk");
    println!("Security R-005  : Active PSL (e.g. 'sub.example.co.uk' -> '{}')", sample_site);
    println!("HTML Parser     : Active WHATWG Tokenizer + Tree Construction Engine");
    println!("CSS & Cascade   : Active CSS3 Syntax, Selectors L4 & Cascade L4 Engine");
    println!("Layout Engine   : Active BFC + IFC Box Model & Fragment Tree Engine");
    println!("Paint Engine    : Active Retained Display List, Stacking Contexts & 2D Rasterizer");
    println!("JS & DOM Runtime: Active Boa Adapter (ADR-0002), HTML Event Loop & WebIDL Bindings");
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
