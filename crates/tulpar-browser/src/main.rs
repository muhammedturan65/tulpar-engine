//! Tulpar Engine CLI & Browser entry point.

use std::cell::RefCell;
use std::env;
use std::rc::Rc;
use tulpar_core::{get_engine_capabilities, Size};
use tulpar_css::{CssParser, OriginKind};
use tulpar_devtools::{UiShell, CDP_PRODUCT_NAME, CDP_PROTOCOL_VERSION};
use tulpar_html::HtmlParser;
use tulpar_js::{BoaRuntimeAdapter, DomBridge, EventLoop, JsRuntime, TimerManager};
use tulpar_layout::LayoutEngine;
use tulpar_net::{FetchEngine, FetchRequest, NavigationController, RequestMode, TulparUrl};
use tulpar_paint::{
    CanvasRenderingContext2D, GpuDeviceManager, ImageFormatMatrix, ImageSecurityLimits,
    MediaCodecMatrix, PaintEngine, SoftwareSurface,
};
use tulpar_process::{BrowserCoordinator, ProcessExecutionMode, SiteIsolationPool, TaskScheduler};
use tulpar_security::{get_schemeful_site, PublicSuffixList};
use tulpar_storage::{ClearDataMask, StorageEngine, StoragePartitionKey};
use tulpar_style::{Color, StyleResolver};

pub mod benchmark;
use benchmark::BenchmarkSuite;

fn main() {
    let args: Vec<String> = env::args().collect();

    if let Some(pos) = args.iter().position(|arg| arg == "--gui" || arg == "-g") {
        let initial_url = args.get(pos + 1).cloned();
        tulpar_browser::run_desktop_browser(initial_url);
        return;
    }

    if args.iter().any(|arg| arg == "--benchmark" || arg == "-b") {
        run_benchmarks();
        return;
    }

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

            println!(
                "--- RETAINED DISPLAY LIST (Items: {}) ---",
                display_list.len()
            );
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

            let mut total_steps = event_loop
                .borrow_mut()
                .run_until_idle(&mut adapter)
                .unwrap_or(0);

            // Connect timer scheduling: advance timer simulated time if timers were registered
            if timers.borrow().active_timers_count() > 0 {
                timers.borrow_mut().tick(1000, &mut event_loop.borrow_mut());
                total_steps += event_loop
                    .borrow_mut()
                    .run_until_idle(&mut adapter)
                    .unwrap_or(0);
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

    if let Some(pos) = args.iter().position(|arg| arg == "--fetch") {
        if let Some(url_str) = args.get(pos + 1) {
            println!("Tulpar Network Fetch: {}", url_str);
            let target_url = match TulparUrl::parse(url_str) {
                Ok(u) => u,
                Err(e) => {
                    eprintln!("Invalid URL '{}': {}", url_str, e);
                    return;
                }
            };

            let client_origin = target_url.origin();
            let mut req = FetchRequest::new(target_url, client_origin);
            req.mode = RequestMode::Navigate;
            let engine = FetchEngine::new();

            match engine.fetch(&req) {
                Ok(resp) => {
                    println!("=> Status: {} {}", resp.status, resp.status_text);
                    println!("=> Redirected: {}", resp.redirected);
                    println!("--- HEADERS ---");
                    for (k, v) in resp.headers.iter() {
                        println!("{}: {}", k, v.join(", "));
                    }
                    println!("--- BODY ({} bytes) ---", resp.body.len());
                    println!("{}", resp.text());
                }
                Err(err) => eprintln!("Fetch failed: {}", err),
            }
            return;
        }
    }

    if let Some(pos) = args.iter().position(|arg| arg == "--navigate") {
        if let Some(url_str) = args.get(pos + 1) {
            println!(
                "Tulpar Full Navigation Pipeline: Fetch -> Parse HTML -> Style -> Layout -> Paint"
            );
            println!("Navigating to: {}", url_str);

            let target_url = match TulparUrl::parse(url_str) {
                Ok(u) => u,
                Err(e) => {
                    eprintln!("Invalid URL '{}': {}", url_str, e);
                    return;
                }
            };

            let mut nav = NavigationController::new();
            nav.navigate_to(target_url.clone(), "Tulpar Document");

            let client_origin = target_url.origin();
            let mut req = FetchRequest::new(target_url, client_origin);
            req.mode = RequestMode::Navigate;
            let engine = FetchEngine::new();

            match engine.fetch(&req) {
                Ok(resp) => {
                    println!("=> Fetched {} ({} bytes)", resp.status, resp.body.len());
                    let html_source = resp.text();

                    // Parse HTML
                    let tree = HtmlParser::parse(&html_source);
                    let empty_sheets = vec![];
                    let styles = StyleResolver::resolve_document(&tree, &empty_sheets);
                    let viewport = Size::new(800.0, 600.0);
                    let fragment_tree = LayoutEngine::layout_document(&tree, &styles, viewport);
                    let display_list = PaintEngine::build_display_list(&fragment_tree);

                    println!("--- NAVIGATION COMMITTED ---");
                    println!(
                        "Current URL: {}",
                        nav.current_url().map(|u| u.to_string()).unwrap_or_default()
                    );
                    println!("Session History Stack Length: {}", nav.history_length());
                    println!("DOM Nodes: {}", tree.len());
                    println!("Computed Styles: {}", styles.len());
                    println!("Layout Fragments: {}", fragment_tree.len());
                    println!("Retained Display Items: {}", display_list.len());
                }
                Err(err) => {
                    nav.abort();
                    eprintln!("Navigation failed: {}", err);
                }
            }
            return;
        }
    }

    if let Some(pos) = args.iter().position(|arg| arg == "--storage-dump") {
        if let Some(origin_str) = args.get(pos + 1) {
            println!("Tulpar SQLite Storage Dump for Origin: {}", origin_str);
            let profile_db = std::env::var("TULPAR_STORAGE_DB")
                .unwrap_or_else(|_| "tulpar_storage.db".to_string());
            println!("Storage Database: {}", profile_db);
            let engine = match StorageEngine::open(&profile_db) {
                Ok(e) => e,
                Err(err) => {
                    eprintln!("Failed to open storage database '{}': {}", profile_db, err);
                    return;
                }
            };
            let part = StoragePartitionKey::for_origin(origin_str);
            let count = engine.get_local_storage_len(&part).unwrap_or(0);
            println!("LocalStorage Keys (Count: {}):", count);
            for k in engine.get_all_local_storage_keys(&part).unwrap_or_default() {
                let v = engine
                    .get_local_storage(&part, &k)
                    .unwrap_or_default()
                    .unwrap_or_default();
                println!("  {} = {}", k, v);
            }
            return;
        }
    }

    if let Some(pos) = args.iter().position(|arg| arg == "--clear-data") {
        if let Some(origin_str) = args.get(pos + 1) {
            println!("Tulpar Clear Site Data for Origin: {}", origin_str);
            let profile_db = std::env::var("TULPAR_STORAGE_DB")
                .unwrap_or_else(|_| "tulpar_storage.db".to_string());
            let engine = match StorageEngine::open(&profile_db) {
                Ok(e) => e,
                Err(err) => {
                    eprintln!("Failed to open storage database '{}': {}", profile_db, err);
                    return;
                }
            };
            engine
                .clear_origin_data(origin_str, ClearDataMask::ALL)
                .unwrap();
            println!(
                "All data (Cookies, LocalStorage, SessionStorage, Cache) cleared for {}",
                origin_str
            );
            return;
        }
    }

    if args.iter().any(|arg| arg == "--security-status") {
        println!("Tulpar Engine M008 Security & Platform Sandbox Status:");
        let report = tulpar_security::PlatformSandboxReport::probe(
            tulpar_security::SandboxTier::ProcessCapabilityBrokered,
        );
        println!("Platform        : {}", report.platform);
        println!("Sandbox Tier    : {}", report.tier);
        println!("Mechanism       : {}", report.mechanism_name);
        println!("Is Sandboxed    : {}", report.is_sandboxed);
        println!("Honest Claim    : {}", report.is_honest());
        println!("Active Guards   :");
        for r in &report.active_restrictions {
            println!("  - {}", r);
        }
        if !report.missing_protections.is_empty() {
            println!("Missing (Honest Fallback):");
            for m in &report.missing_protections {
                println!("  - {}", m);
            }
        }
        let inv = tulpar_security::AttackSurfaceInventory::current_inventory();
        println!(
            "Threat Inventory: {} threats (All Critical/High Mitigated: {})",
            inv.threats.len(),
            inv.are_all_critical_and_high_mitigated()
        );
        return;
    }

    if let Some(pos) = args.iter().position(|arg| arg == "--permissions-dump") {
        let origin_filter = args.get(pos + 1).map(|s| s.as_str());
        println!(
            "Tulpar W3C Permissions Store (Origin filter: {:?}):",
            origin_filter
        );
        let mgr = tulpar_security::PermissionManager::new();
        // Sample baseline records for query display
        let desc = tulpar_security::PermissionDescriptor {
            permission: tulpar_security::PermissionType::Geolocation,
            origin: origin_filter.unwrap_or("https://example.com").to_string(),
            top_level_origin: None,
        };
        let state = mgr.query(&desc);
        println!(
            "  {} for {}: {}",
            desc.permission.as_str(),
            desc.origin,
            state.as_str()
        );
        return;
    }

    if args.iter().any(|arg| arg == "--graphics-diagnostics") {
        println!("============================================================");
        println!("       TULPAR ENGINE GRAPHICS, CANVAS & MEDIA DIAGNOSTICS    ");
        println!("============================================================");
        println!("1. Supported Image Format Matrix:");
        for entry in ImageFormatMatrix::entries() {
            println!(
                "  - {:<6} ({:<24}): Alpha={} Anim={} | {}",
                entry.format.extension(),
                entry.mime_type,
                entry.supports_alpha,
                entry.supports_animation,
                entry.license_notes
            );
        }
        println!("\n2. Image Decompression Bomb Security Limits:");
        let limits = ImageSecurityLimits::default();
        println!(
            "  - Max Dimensions      : {}x{} px",
            limits.max_width, limits.max_height
        );
        println!(
            "  - Max Memory Cap      : {} MB per image",
            limits.max_decoded_bytes / (1024 * 1024)
        );
        println!(
            "  - Max Expansion Ratio : {}:1",
            limits.max_compression_ratio
        );

        println!("\n3. Audio/Video Codec & Patent Licensing Matrix:");
        for codec in MediaCodecMatrix::entries() {
            println!(
                "  - {:<10} ({:<5} / {:<4}) : {:<35} | {}",
                codec.name,
                codec.media_type,
                codec.container,
                codec.licensing_tier.to_string(),
                codec.patent_pool_notes
            );
        }

        println!("\n4. GPU Abstraction & Software Fallback (ADR-0003):");
        let gpu = GpuDeviceManager::default();
        println!("  - Active Backend      : {}", gpu.backend());
        println!(
            "  - Fallback Status     : {}",
            if gpu.is_fallback_active() {
                "Active (Headless / CPU Rasterizer)"
            } else {
                "Hardware Accelerated"
            }
        );
        println!("============================================================");
        return;
    }

    if let Some(_pos) = args.iter().position(|arg| arg == "--render-canvas") {
        let width = 400;
        let height = 300;
        let mut ctx = CanvasRenderingContext2D::new(width, height);
        ctx.set_fill_style(tulpar_style::Color::rgb(240, 240, 245));
        ctx.fill_rect(0.0, 0.0, width as f32, height as f32);

        // Draw sample canvas primitives
        ctx.set_fill_style(tulpar_style::Color::rgb(220, 50, 40));
        ctx.fill_rect(50.0, 50.0, 100.0, 100.0);

        ctx.set_stroke_style(tulpar_style::Color::rgb(30, 80, 220));
        ctx.set_line_width(4.0);
        ctx.stroke_rect(180.0, 50.0, 100.0, 100.0);

        let out_path = if let Some(out_pos) = args.iter().position(|arg| arg == "--output") {
            args.get(out_pos + 1)
                .map(|s| s.as_str())
                .unwrap_or("canvas_render.ppm")
        } else {
            "canvas_render.ppm"
        };

        match ctx.surface().save_ppm(out_path) {
            Ok(_) => println!("Canvas rendering successfully saved to '{}'", out_path),
            Err(e) => eprintln!("Failed to save canvas rendering: {}", e),
        }
        return;
    }

    if args.iter().any(|arg| arg == "--process-diagnostics") {
        println!("============================================================");
        println!("      TULPAR ENGINE MULTIPROCESS & IPC ARCHITECTURE (M010)  ");
        println!("============================================================");
        let mut coord = BrowserCoordinator::default();
        coord.assign_renderer_for_site(1, "https://example.com", 1000);
        println!("1. Authoritative Coordinator (PID 1):");
        println!("  - Execution Mode      : {}", coord.execution_mode());
        println!("  - Active Processes    : {}", coord.active_process_count());
        println!("  - Known Endpoints     : {}", coord.list_processes().len());
        for p in coord.list_processes() {
            println!(
                "    * PID {:<3} [{:<10}] : Site={:<20} State={}",
                p.pid,
                format!("{:?}", p.kind),
                p.assigned_site.as_deref().unwrap_or("none"),
                p.state
            );
        }

        println!("\n2. Site Isolation Pool & Schemeful Separation:");
        let mut pool = SiteIsolationPool::default();
        let (pid_a, _) = pool.get_or_create_renderer_for_site(
            "https://example.com",
            1000,
            ProcessExecutionMode::MultiProcess,
        );
        let (pid_b, _) = pool.get_or_create_renderer_for_site(
            "https://evil.org",
            1001,
            ProcessExecutionMode::MultiProcess,
        );
        let (pid_a2, reused) = pool.get_or_create_renderer_for_site(
            "https://example.com",
            1002,
            ProcessExecutionMode::MultiProcess,
        );
        println!("  - https://example.com -> Assigned PID {}", pid_a);
        println!(
            "  - https://evil.org    -> Assigned PID {} (Isolated cross-site: {})",
            pid_b,
            pid_a != pid_b
        );
        println!(
            "  - https://example.com -> Reused PID {} (Reused: {})",
            pid_a2,
            reused && pid_a == pid_a2
        );
        println!("  - Max Renderers Cap   : {}", pool.max_renderers());

        println!("\n3. Task Scheduler & Worker Pool:");
        let scheduler = TaskScheduler::new(4);
        println!("  - Worker Threads      : {}", scheduler.worker_count());
        println!("  - Prioritization      : InputAndNavigation (Highest) > CompositingAndAnimation > DefaultExecution > IdleAndGarbageCollection");

        println!("\n4. Honest Platform Process Claims:");
        if coord.execution_mode() == ProcessExecutionMode::SingleProcessFallback {
            println!("  [HONEST REPORTING] SingleProcessFallback active. No real OS process separation; capability-based sandbox emulation.");
        } else {
            println!("  [HONEST REPORTING] Real OS process isolation active.");
        }
        println!("============================================================");
        return;
    }

    if args.iter().any(|arg| arg == "--cdp-diagnostics") {
        println!("============================================================");
        println!("       TULPAR ENGINE CHROME DEVTOOLS PROTOCOL (CDP 1.3)     ");
        println!("============================================================");
        println!("Protocol Version : {}", CDP_PROTOCOL_VERSION);
        println!("Product Identity : {}", CDP_PRODUCT_NAME);
        println!("\nSupported Domain Subset (M011):");
        println!("  - Browser : getVersion, close");
        println!(
            "  - Target  : getTargets, createTarget, attachToTarget, detachFromTarget, closeTarget"
        );
        println!("  - Page    : enable, navigate, reload, getNavigationHistory");
        println!("  - Runtime : enable, evaluate, getProperties");
        println!(
            "  - DOM     : enable, getDocument, querySelector, querySelectorAll, getOuterHTML"
        );
        println!("  - CSS     : enable, getComputedStyleForNode, getMatchedStylesForNode");
        println!("  - Network : enable, getCookies, setUserAgentOverride");
        println!("  - Log     : enable, clear, entryAdded");
        println!("  - Input   : dispatchKeyEvent, dispatchMouseEvent");
        println!("\nSecurity & Unsupported Fallback:");
        println!("  - Unsupported methods produce explicit -32601 'Method not found' error.");
        println!("  - Runtime.evaluate strictly rejects host access (fs, child_process, process.binding).");
        println!("============================================================");
        return;
    }

    if args.iter().any(|arg| arg == "--ui-shell-diagnostics") {
        println!("============================================================");
        println!("      TULPAR ENGINE UI SHELL, TAB STRIP & WINDOW MANAGER    ");
        println!("============================================================");
        let mut shell = UiShell::new();
        let _tab1 = shell.open_new_tab("https://example.com", 100).unwrap();
        let _tab2 = shell.open_new_tab("https://tulpar.org", 101).unwrap();
        println!("1. Active Window State:");
        if let Some(win) = shell.window_manager.active_window() {
            println!("  - Window ID    : {}", win.id);
            println!("  - Title        : {}", win.title);
            println!("  - Geometry     : {}x{}", win.width, win.height);
            println!("  - Window State : {:?}", win.state);
            println!("  - Tab Count    : {}", win.tab_strip.tab_count());
        }

        println!("\n2. Tab Strip & Navigation Stacks:");
        if let Some(win) = shell.window_manager.active_window() {
            for tab in win.tab_strip.tabs() {
                let is_active = Some(tab.id) == shell.active_tab_id();
                println!(
                    "  - Tab #{:<2} [{:<20}] Active={:<5} Loading={:<5} History={}",
                    tab.id,
                    tab.url,
                    is_active,
                    tab.is_loading,
                    tab.history.entries.len()
                );
            }
        }

        println!("\n3. Omnibox Resolution Sample:");
        let action1 = shell.omnibox.parse_input("example.com");
        let action2 = shell.omnibox.parse_input("how to build a browser engine");
        println!("  - 'example.com'                -> {:?}", action1);
        println!("  - 'how to build a browser'     -> {:?}", action2);
        println!("============================================================");
        return;
    }

    if args.iter().any(|arg| arg == "--version" || arg == "-v") {
        println!("Tulpar Engine v0.1.0 (Independent Rust Web Browser Engine)");
        return;
    }

    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        println!("Tulpar Engine v0.1.0 (Independent Rust Web Browser Engine)");
        println!("Usage: tulpar-browser [--gui [url]] [--benchmark | -b] [--diagnose | -d] [--cdp-diagnostics] [--ui-shell-diagnostics] [--process-diagnostics] [--graphics-diagnostics] [--render-canvas] [--output \"<out.ppm>\"] [--security-status] [--permissions-dump [origin]] [--fetch \"<url>\"] [--navigate \"<url>\"] [--storage-dump \"<origin>\"] [--clear-data \"<origin>\"] [--parse-html \"<html...>\"] [--parse-css \"<css...>\"] [--layout \"<html...>\" [--css \"<css...>\"]] [--paint \"<html...>\" [--css \"<css...>\"]] [--eval \"<js...>\"] [--eval-dom \"<html...>\" \"<js...>\"] [--version | -v] [url]");
        println!("\nRun with '--diagnose' to view the subsystem capability and conformance matrix.");
        println!("Run with no arguments or '--gui' to launch the interactive desktop browser window.");
        return;
    }

    // Default entry point: When double-clicked or launched with URL / no flags -> Open Desktop GUI Window!
    let initial_url = if args.len() > 1 && !args[1].starts_with('-') {
        Some(args[1].clone())
    } else {
        None
    };

    tulpar_browser::run_desktop_browser(initial_url);
}

fn run_benchmarks() {
    println!(
        "========================================================================================="
    );
    println!(
        "                   TULPAR ENGINE PERFORMANCE BENCHMARK SUITE (M012)                     "
    );
    println!(
        "========================================================================================="
    );
    println!(
        "Measuring deterministic runtime execution across core engine subsystems (safe Rust):\n"
    );
    println!(
        "{:<42} | {:<8} | {:<12} | {:<14} | Metric",
        "Benchmark Name", "Iters", "Avg Time", "Throughput"
    );
    println!(
        "{:-<42}-+-{:-<8}-+-{:-<12}-+-{:-<14}-+---------------------------------",
        "", "", "", ""
    );

    let results = BenchmarkSuite::run_all();
    for res in &results {
        let time_str = if res.avg_duration_us >= 1000.0 {
            format!("{:.2} ms", res.avg_duration_us / 1000.0)
        } else {
            format!("{:.1} µs", res.avg_duration_us)
        };
        let tput_str = format!("{:.0} ops/s", res.throughput_ops_per_sec);
        println!(
            "{:<42} | {:<8} | {:<12} | {:<14} | {}",
            res.name, res.iterations, time_str, tput_str, res.memory_metric
        );
    }
    println!(
        "========================================================================================="
    );
}

fn print_diagnostics() {
    println!("============================================================");
    println!("               TULPAR ENGINE DIAGNOSTICS                    ");
    println!("============================================================");
    println!("Engine Identity : Independent Rust Web Browser Engine");
    println!("Milestone Phase : M011 (Tab, Window, UI Shell, DevTools & CDP Subset)");
    println!("License         : Apache-2.0");
    println!("Target OS       : Windows, Linux, macOS\n");

    let psl = PublicSuffixList::default();
    let sample_site = get_schemeful_site(&psl, "https", "sub.example.co.uk");
    println!(
        "Security R-005  : Active PSL (e.g. 'sub.example.co.uk' -> '{}')",
        sample_site
    );
    println!(
        "DevTools M011   : Chrome DevTools Protocol 1.3 Subset (9 Domains) & UI Shell / TabStrip"
    );
    println!(
        "Process M010    : Multiprocess Coordinator, IPC Channels, Site Isolation Pool & Scheduler"
    );
    println!("OS Sandbox M008 : Broker & OS Isolation (Honest Platform Sandbox Reporting Active)");
    println!(
        "Graphics M009   : Canvas 2D, BMP/PPM Decoders, Decompression Bomb Defense & Media Matrix"
    );
    println!("HTML Parser     : Active WHATWG Tokenizer + Tree Construction Engine");
    println!("CSS & Cascade   : Active CSS3 Syntax, Selectors L4 & Cascade L4 Engine");
    println!("Layout Engine   : Active BFC + IFC Box Model & Fragment Tree Engine");
    println!("Paint Engine    : Active Retained Display List, Stacking Contexts & 2D Rasterizer");
    println!("JS & DOM Runtime: Active Boa Adapter (ADR-0002), HTML Event Loop & WebIDL Bindings");
    println!("Network Stack   : Active WHATWG URL, HTTP/1.1, Rustls TLS 1.3, CookieJar, Fetch API, CSP & Mixed Content");
    println!("Storage Engine  : Active SQLite Origin Partitioning, QuotaManager (5MB) & Cache (ADR-0006)");
    println!();

    println!(
        "{:<14} | {:<32} | {:<30} | Notes",
        "Subsystem", "Feature", "Status"
    );
    println!(
        "{:-<14}-+-{:-<32}-+-{:-<30}-+-------------------------",
        "", "", ""
    );

    for cap in get_engine_capabilities() {
        println!(
            "{:<14} | {:<32} | {:<30} | {}",
            cap.subsystem,
            cap.feature,
            cap.status.to_string(),
            cap.notes
        );
    }
    println!("============================================================");
}
