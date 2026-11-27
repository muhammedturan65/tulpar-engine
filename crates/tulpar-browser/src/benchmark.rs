//! Tulpar Engine Deterministic Performance & Optimization Benchmark Suite (M012).
//!
//! Measures exact execution time (µs / ms) and memory allocation across:
//! 1. HTML Tokenizer & Tree Construction (WHATWG parser).
//! 2. CSS Syntax Parser & Cascade Resolution.
//! 3. Box Model & Fragment Tree Layout.
//! 4. Retained Display List & 2D Software Rasterizer.
//! 5. IPC Message Queue Throughput (tulpar-process).
//! 6. CDP JSON-RPC Protocol Dispatching (tulpar-devtools).

use std::time::{Duration, Instant};
use tulpar_core::{Point, Rect, Size};
use tulpar_css::{CssParser, OriginKind};
use tulpar_devtools::cdp::tracing::PerformanceTracer;
use tulpar_devtools::compat::{
    StandardDomain, StandardsCapabilityMatrix, TriageCategory, VendorPrefixResolver,
    WptTriageDashboard,
};
use tulpar_devtools::extensions::declarative_net::{
    DeclarativeNetRequestEngine, DnrAction, DnrActionType, DnrCondition, DnrRule,
};
use tulpar_devtools::performance::{
    DiscardCandidate, PercentileMetrics, PerformanceBudget, PerformanceBudgetEvaluator,
    TabDiscardState, TabDiscarder,
};
use tulpar_devtools::reliability::HungRendererWatchdog;
use tulpar_devtools::shell::{SessionRecoveryManager, TabCheckpoint};
use tulpar_devtools::{AxTree, CdpDispatcher, CdpRequest};
use tulpar_embed::TulparEngine;
use tulpar_html::HtmlParser;
use tulpar_js::wasm::{WasmInstance, WasmModule, WasmValue};
use tulpar_js::web_apis::{ReadableStream, StreamChunk, WritableStream};
use tulpar_layout::typography::shaping::FontShaper;
use tulpar_media::demuxer::MediaDemuxer;
use tulpar_media::sync::AudioVideoSyncEngine;
use tulpar_net::cache::{CachePartitionKey, CacheResponseData, HttpCache};
use tulpar_net::h2::{flags, FrameType, H2Frame};
use tulpar_net::HeaderMap;
use tulpar_paint::SoftwareSurface;
use tulpar_process::{
    ChildFrameParams, FrameTree, IpcChannel, ProcessExecutionMode, ProcessIpcEnvelope,
    ProcessIpcPayload, SiteIsolationPool, BROWSER_COORDINATOR_PID,
};
use tulpar_security::fingerprinting::FingerprintingDefenses;
use tulpar_security::tracking_protection::TrackingProtectionEngine;
use tulpar_security::CorbEngine;
use tulpar_style::{Color, StyleResolver};

#[derive(Debug, Clone)]
pub struct BenchmarkResult {
    pub name: String,
    pub iterations: usize,
    pub total_duration: Duration,
    pub avg_duration_us: f64,
    pub min_duration_us: f64,
    pub max_duration_us: f64,
    pub throughput_ops_per_sec: f64,
    pub memory_metric: String,
}

pub struct BenchmarkSuite;

impl BenchmarkSuite {
    pub fn run_all() -> Vec<BenchmarkResult> {
        vec![
            Self::bench_html_parser(),
            Self::bench_css_parser_and_cascade(),
            Self::bench_layout_engine(),
            Self::bench_flexbox_layout(),
            Self::bench_grid_layout(),
            Self::bench_paint_rasterizer(),
            Self::bench_gpu_compositor(),
            Self::bench_hit_testing(),
            Self::bench_text_shaping(),
            Self::bench_ax_tree_generation(),
            Self::bench_h2_frame_processing(),
            Self::bench_double_keyed_cache_lookup(),
            Self::bench_oopif_frame_tree_navigation_swap(),
            Self::bench_corb_security_inspection(),
            Self::bench_wasm_compilation_and_execution(),
            Self::bench_streams_piping_throughput(),
            Self::bench_media_demux_and_av_sync(),
            Self::bench_embed_osr_render_pipeline(),
            Self::bench_cdp_tracing_flamegraph(),
            Self::bench_shell_session_recovery(),
            Self::bench_standards_matrix_and_quirks_resolution(),
            Self::bench_wpt_triage_dashboard_categorization(),
            Self::bench_fingerprinting_and_tracking_protection(),
            Self::bench_declarative_net_request_matching(),
            Self::bench_performance_percentiles_and_budgets(),
            Self::bench_tab_discarding_and_watchdog(),
            Self::bench_ipc_channel_throughput(),
            Self::bench_cdp_dispatcher(),
        ]
    }

    /// Benchmarks parsing a realistic nested HTML document (100 iterations).
    pub fn bench_html_parser() -> BenchmarkResult {
        let sample_html = r##"
            <!DOCTYPE html>
            <html>
            <head><title>Tulpar Benchmark</title></head>
            <body>
                <header class="main-header">
                    <nav><ul class="menu"><li class="item"><a href="#">Home</a></li><li class="item"><a href="#">Articles</a></li></ul></nav>
                </header>
                <main id="content">
                    <article class="post">
                        <h1>High Performance Web Architecture</h1>
                        <p class="summary">Independent browser engine written in safe Rust with modular subsystems.</p>
                        <div class="table-container">
                            <table>
                                <thead><tr><th>ID</th><th>Component</th><th>Status</th></tr></thead>
                                <tbody>
                                    <tr><td>1</td><td>HTML Parser</td><td>Verified</td></tr>
                                    <tr><td>2</td><td>CSS Cascade</td><td>Verified</td></tr>
                                    <tr><td>3</td><td>Layout Tree</td><td>Verified</td></tr>
                                    <tr><td>4</td><td>Paint Engine</td><td>Verified</td></tr>
                                </tbody>
                            </table>
                        </div>
                    </article>
                </main>
            </body>
            </html>
        "##.repeat(5); // Repeated to simulate multi-KB realistic document

        let iterations = 100;
        let mut times = Vec::with_capacity(iterations);
        let mut node_count = 0;

        for _ in 0..iterations {
            let start = Instant::now();
            let tree = HtmlParser::parse(&sample_html);
            times.push(start.elapsed());
            node_count = tree.len();
        }

        Self::calculate_stats(
            "HTML WHATWG Parser & Tree Construction",
            iterations,
            times,
            format!("{} DOM nodes allocated", node_count),
        )
    }

    /// Benchmarks CSS stylesheet parsing and cascade style resolution (100 iterations).
    pub fn bench_css_parser_and_cascade() -> BenchmarkResult {
        let sample_css = r#"
            body { margin: 0; padding: 0; font-family: sans-serif; background-color: #f4f4f4; }
            .main-header { display: block; background: #333; color: white; padding: 10px; }
            .menu { list-style: none; display: flex; margin: 0; padding: 0; }
            .item { display: inline-block; margin-right: 15px; }
            .item a { color: #fff; text-decoration: none; font-weight: bold; }
            .item a:hover { text-decoration: underline; color: #ff9900; }
            #content { width: 800px; margin: 20px auto; background: #fff; padding: 20px; }
            .post h1 { color: #222; font-size: 24px; margin-bottom: 10px; }
            .summary { color: #666; font-size: 14px; line-height: 1.5; }
            table { width: 100%; border-collapse: collapse; margin-top: 15px; }
            th, td { border: 1px solid #ddd; padding: 8px; text-align: left; }
            th { background-color: #e9e9e9; font-weight: bold; }
            tr:nth-child(even) { background-color: #f9f9f9; }
        "#;

        let sample_html = "<html><body><header class=\"main-header\"><ul class=\"menu\"><li class=\"item\"><a href=\"#\">Link</a></li></ul></header><main id=\"content\"><h1 class=\"post\">Title</h1><p class=\"summary\">Text</p><table><tr><th>H</th></tr><tr><td>D</td></tr></table></main></body></html>";
        let tree = HtmlParser::parse(sample_html);

        let iterations = 100;
        let mut times = Vec::with_capacity(iterations);
        let mut resolved_count = 0;

        for _ in 0..iterations {
            let start = Instant::now();
            let sheet = CssParser::parse_stylesheet(sample_css, OriginKind::Author);
            let styles = StyleResolver::resolve_document(&tree, &[sheet]);
            times.push(start.elapsed());
            resolved_count = styles.len();
        }

        Self::calculate_stats(
            "CSS Parser & Cascade Resolution",
            iterations,
            times,
            format!("{} elements computed", resolved_count),
        )
    }

    /// Benchmarks Box Model & Fragment Tree layout (100 iterations).
    pub fn bench_layout_engine() -> BenchmarkResult {
        let sample_html = "<html><body><div><p>Paragraph 1 with inline text</p><div><p>Paragraph 2</p><div><span>Inline A</span><span>Inline B</span></div></div></div></body></html>";
        let tree = HtmlParser::parse(sample_html);
        let empty_sheets = vec![];
        let styles = StyleResolver::resolve_document(&tree, &empty_sheets);
        let viewport = Size::new(800.0, 600.0);

        let iterations = 100;
        let mut times = Vec::with_capacity(iterations);
        let mut fragments = 0;

        for _ in 0..iterations {
            let start = Instant::now();
            let fragment_tree =
                tulpar_layout::LayoutEngine::layout_document(&tree, &styles, viewport);
            times.push(start.elapsed());
            fragments = fragment_tree.len();
        }

        Self::calculate_stats(
            "Layout Box Model & Fragment Tree",
            iterations,
            times,
            format!("{} fragments allocated", fragments),
        )
    }

    /// Benchmarks Flexbox multi-line layout algorithm with 20 items (200 iterations).
    pub fn bench_flexbox_layout() -> BenchmarkResult {
        let mut html = String::from("<html><body><div id=\"flex-container\">");
        for i in 0..20 {
            html.push_str(&format!("<div class=\"item\" id=\"i{}\"></div>", i));
        }
        html.push_str("</div></body></html>");

        let tree = HtmlParser::parse(&html);
        let css = r#"
            body { margin: 0; }
            #flex-container {
                display: flex;
                flex-wrap: wrap;
                width: 400px;
                gap: 10px;
                justify-content: space-between;
                align-items: center;
            }
            .item {
                flex-grow: 1;
                flex-basis: 80px;
                height: 40px;
            }
        "#;
        let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
        let styles = StyleResolver::resolve_document(&tree, &[sheet]);
        let viewport = Size::new(800.0, 600.0);

        let iterations = 200;
        let mut times = Vec::with_capacity(iterations);
        let mut frags = 0;

        for _ in 0..iterations {
            let start = Instant::now();
            let fragment_tree =
                tulpar_layout::LayoutEngine::layout_document(&tree, &styles, viewport);
            std::hint::black_box(&fragment_tree);
            times.push(start.elapsed());
            frags = fragment_tree.len();
        }

        Self::calculate_stats(
            "Flexbox Multi-Line Layout Algorithm",
            iterations,
            times,
            format!("{} flex fragments allocated", frags),
        )
    }

    /// Benchmarks CSS Grid track resolution and item placement with 16 cells (200 iterations).
    pub fn bench_grid_layout() -> BenchmarkResult {
        let mut html = String::from("<html><body><div id=\"grid-container\">");
        for i in 0..16 {
            html.push_str(&format!("<div class=\"cell\" id=\"c{}\"></div>", i));
        }
        html.push_str("</div></body></html>");

        let tree = HtmlParser::parse(&html);
        let css = r#"
            body { margin: 0; }
            #grid-container {
                display: grid;
                grid-template-columns: 100px 1fr 2fr 1fr;
                grid-template-rows: repeat(4, 50px);
                gap: 8px;
                width: 600px;
            }
            .cell {
                height: 50px;
            }
        "#;
        let sheet = CssParser::parse_stylesheet(css, OriginKind::Author);
        let styles = StyleResolver::resolve_document(&tree, &[sheet]);
        let viewport = Size::new(800.0, 600.0);

        let iterations = 200;
        let mut times = Vec::with_capacity(iterations);
        let mut frags = 0;

        for _ in 0..iterations {
            let start = Instant::now();
            let fragment_tree =
                tulpar_layout::LayoutEngine::layout_document(&tree, &styles, viewport);
            std::hint::black_box(&fragment_tree);
            times.push(start.elapsed());
            frags = fragment_tree.len();
        }

        Self::calculate_stats(
            "CSS Grid Track & Auto-Placement Algorithm",
            iterations,
            times,
            format!("{} grid fragments allocated", frags),
        )
    }

    /// Benchmarks 2D software surface rasterization (50 iterations).
    pub fn bench_paint_rasterizer() -> BenchmarkResult {
        let iterations = 50;
        let mut times = Vec::with_capacity(iterations);

        for _ in 0..iterations {
            let start = Instant::now();
            let mut surface = SoftwareSurface::new(400, 300);
            surface.clear(Color::rgb(255, 255, 255));
            for i in 0..50 {
                let offset = (i * 4) as f32;
                surface.fill_rect(
                    Rect::new(Point::new(offset, offset), Size::new(80.0, 60.0)),
                    Color::rgb((i * 5) as u8, 120, 200),
                    None,
                    1.0,
                );
            }
            times.push(start.elapsed());
        }

        Self::calculate_stats(
            "Paint 2D Software Rasterizer (400x300, 50 rects)",
            iterations,
            times,
            "480 KB pixel buffer per surface".to_string(),
        )
    }

    /// Benchmarks IPC bounded channel message throughput (1,000 iterations).
    pub fn bench_ipc_channel_throughput() -> BenchmarkResult {
        let channel = IpcChannel::new(1000, 1024 * 1024);
        let iterations = 1000;
        let mut times = Vec::with_capacity(iterations);

        for i in 0..iterations {
            let start = Instant::now();
            let envelope = ProcessIpcEnvelope::new(
                i as u64,
                100,
                BROWSER_COORDINATOR_PID,
                ProcessIpcPayload::Heartbeat {
                    timestamp: i as u64,
                },
            );
            channel.send(envelope).unwrap();
            let _ = channel.receive();
            times.push(start.elapsed());
        }

        Self::calculate_stats(
            "IPC Bounded Channel Throughput",
            iterations,
            times,
            "Thread-safe FIFO queue with backpressure".to_string(),
        )
    }

    /// Benchmarks CDP JSON-RPC dispatcher command routing (500 iterations).
    pub fn bench_cdp_dispatcher() -> BenchmarkResult {
        let mut dispatcher = CdpDispatcher::new();
        let req = CdpRequest {
            id: 1,
            method: "Browser.getVersion".to_string(),
            params: None,
            session_id: None,
        };

        let iterations = 500;
        let mut times = Vec::with_capacity(iterations);

        for _ in 0..iterations {
            let start = Instant::now();
            let _ = dispatcher.dispatch_request(req.clone(), 1000);
            times.push(start.elapsed());
        }

        Self::calculate_stats(
            "CDP JSON-RPC Dispatcher Routing",
            iterations,
            times,
            "JSON-RPC 2.0 protocol dispatch".to_string(),
        )
    }

    /// Benchmarks GPU command buffer quad batching and WGSL vertex generation (200 iterations).
    pub fn bench_gpu_compositor() -> BenchmarkResult {
        let dev =
            tulpar_paint::GpuDeviceManager::new_hardware(tulpar_paint::GpuBackendType::Vulkan);
        let compositor = tulpar_paint::GpuCompositor::new(800, 600, dev);
        let mut list = tulpar_paint::DisplayList::new();
        for i in 0..50 {
            let offset = (i * 5) as f32;
            list.push(tulpar_paint::DisplayItem::FillRect {
                rect: tulpar_core::Rect::new(
                    tulpar_core::Point::new(offset, offset),
                    tulpar_core::Size::new(100.0, 50.0),
                ),
                color: tulpar_style::Color::rgb((i * 5) as u8, (i * 3) as u8, (i * 2) as u8),
            });
        }

        let iterations = 200;
        let mut times = Vec::with_capacity(iterations);
        for _ in 0..iterations {
            let start = Instant::now();
            let cmd = compositor.build_command_buffer(&list);
            std::hint::black_box(cmd);
            times.push(start.elapsed());
        }

        Self::calculate_stats(
            "GPU Compositor Command Buffer Generation",
            iterations,
            times,
            "50 quads, 200 vertices, 300 indices".to_string(),
        )
    }

    /// Benchmarks hit-testing point resolution through fragment hierarchy (500 iterations).
    pub fn bench_hit_testing() -> BenchmarkResult {
        let mut tree = tulpar_dom::DocumentTree::new();
        let doc_id = tree.document_id();
        let html = tree.create_element("html", tulpar_dom::Namespace::Html);
        let body = tree.create_element("body", tulpar_dom::Namespace::Html);
        tree.append_child(doc_id, html).unwrap();
        tree.append_child(html, body).unwrap();

        for _ in 0..20 {
            let div = tree.create_element("div", tulpar_dom::Namespace::Html);
            tree.append_child(body, div).unwrap();
        }

        let css = "body { margin: 0; } div { width: 100px; height: 30px; margin-bottom: 5px; }";
        let sheet = tulpar_css::CssParser::parse_stylesheet(css, tulpar_css::OriginKind::Author);
        let styles = tulpar_style::StyleResolver::resolve_document(&tree, &[sheet]);
        let fragment_tree = tulpar_layout::LayoutEngine::layout_document(
            &tree,
            &styles,
            tulpar_core::Size::new(800.0, 600.0),
        );

        let options = tulpar_paint::HitTestOptions::default();
        let target_pt = tulpar_core::Point::new(50.0, 150.0);

        let iterations = 500;
        let mut times = Vec::with_capacity(iterations);
        for _ in 0..iterations {
            let start = Instant::now();
            let res = tulpar_paint::HitTester::hit_test(&fragment_tree, target_pt, &options);
            std::hint::black_box(res);
            times.push(start.elapsed());
        }

        Self::calculate_stats(
            "Hit-Testing Geometry Traversal",
            iterations,
            times,
            "20 box fragments reverse z-index".to_string(),
        )
    }

    /// Benchmarks multilingual text shaping (LTR, RTL, Arabic contextual joins, CJK, Emoji) (100 iterations).
    pub fn bench_text_shaping() -> BenchmarkResult {
        let texts = [
            "Tulpar Engine v2 Fast Typography",
            "مرحبا بكم في محرك تولبار",
            "Tulpar Engine v2 は高速なレンダリングエンジンです。",
            "🚀 Firefox & Chrome compatibility mode 🔥",
        ];
        let iterations = 100;
        let mut times = Vec::with_capacity(iterations);
        let mut total_glyphs = 0;

        for _ in 0..iterations {
            let start = Instant::now();
            let mut glyph_count = 0;
            for text in &texts {
                let runs = FontShaper::shape_text(text, 16.0);
                for run in runs {
                    glyph_count += run.glyphs.len();
                }
            }
            times.push(start.elapsed());
            total_glyphs = glyph_count;
        }

        Self::calculate_stats(
            "Multilingual Text Shaping (BiDi/Arabic/CJK)",
            iterations,
            times,
            format!("{} glyphs across 4 scripts", total_glyphs),
        )
    }

    /// Benchmarks accessibility tree construction and deterministic snapshot generation (100 iterations).
    pub fn bench_ax_tree_generation() -> BenchmarkResult {
        let sample_html = r##"
            <main role="main">
                <header><h1>Accessibility Landmark</h1><nav><a href="#">Link 1</a><a href="#">Link 2</a></nav></header>
                <section>
                    <form>
                        <label>Username</label><input type="text" value="Tulpar User" />
                        <label>Remember</label><input type="checkbox" checked />
                        <button disabled>Submit</button>
                    </form>
                </section>
            </main>
        "##;
        let dom = HtmlParser::parse(sample_html);
        let iterations = 100;
        let mut times = Vec::with_capacity(iterations);
        let mut ax_nodes = 0;

        for _ in 0..iterations {
            let start = Instant::now();
            let ax_tree = AxTree::build_from_dom(&dom);
            let _snapshot = ax_tree.snapshot();
            times.push(start.elapsed());
            ax_nodes = ax_tree.len();
        }

        Self::calculate_stats(
            "Accessibility Tree Construction & Snapshot",
            iterations,
            times,
            format!("{} AX nodes generated", ax_nodes),
        )
    }

    /// Benchmarks HTTP/2 frame serialization and binary deserialization (100 iterations).
    pub fn bench_h2_frame_processing() -> BenchmarkResult {
        let payload = vec![0x42u8; 1024]; // 1KB frame payload
        let frame = H2Frame::new(FrameType::Data, flags::END_STREAM, 1, payload);
        let wire = frame.serialize();

        let iterations = 100;
        let mut times = Vec::with_capacity(iterations);

        for _ in 0..iterations {
            let start = Instant::now();
            let _parsed = H2Frame::parse(&wire).unwrap();
            times.push(start.elapsed());
        }

        Self::calculate_stats(
            "HTTP/2 Frame Serialization & Binary Parsing",
            iterations,
            times,
            "1 KB data frame wire parsing".to_string(),
        )
    }

    /// Benchmarks Double-Keyed HTTP Cache lookups and partitioning (100 iterations).
    pub fn bench_double_keyed_cache_lookup() -> BenchmarkResult {
        let mut cache = HttpCache::new();
        let partition =
            CachePartitionKey::new("https://benchmark.org", "https://cdn.benchmark.org");
        let url = "https://cdn.benchmark.org/asset.js".to_string();
        let mut headers = HeaderMap::new();
        headers.set("Cache-Control", "max-age=3600");
        let req_headers = HeaderMap::new();

        cache.put(
            partition.clone(),
            url.clone(),
            CacheResponseData::new(200, "OK", headers, vec![0xAAu8; 4096]),
            req_headers.clone(),
        );

        let iterations = 100;
        let mut times = Vec::with_capacity(iterations);

        for _ in 0..iterations {
            let start = Instant::now();
            let _hit = cache.get(&partition, &url, &req_headers);
            times.push(start.elapsed());
        }

        Self::calculate_stats(
            "Double-Keyed HTTP Cache Partition Lookup",
            iterations,
            times,
            "Partitioned 4KB cache hit query".to_string(),
        )
    }

    /// Benchmarks OOPIF FrameTree construction, child addition, and process swap (100 iterations).
    pub fn bench_oopif_frame_tree_navigation_swap() -> BenchmarkResult {
        let iterations = 100;
        let mut times = Vec::with_capacity(iterations);

        for i in 0..iterations {
            let start = Instant::now();
            let mut pool = SiteIsolationPool::new(16);
            let mut tree = FrameTree::new(
                "https://main-app.com",
                "https://main-app.com/",
                (0.0, 0.0, 1024.0, 768.0),
                &mut pool,
                i as u64,
                ProcessExecutionMode::MultiProcess,
            );
            let (child_id, _) = tree
                .add_child_frame(
                    ChildFrameParams::new(
                        tree.root_frame_id,
                        "https://plugin-service.org",
                        "https://plugin-service.org/embed",
                        (10.0, 10.0, 300.0, 200.0),
                    ),
                    &mut pool,
                    (i + 1) as u64,
                    ProcessExecutionMode::MultiProcess,
                )
                .unwrap();
            let _swap = tree.navigate_frame(
                child_id,
                "https://swapped-destination.net",
                "https://swapped-destination.net/page",
                &mut pool,
                (i + 2) as u64,
                ProcessExecutionMode::MultiProcess,
            );
            times.push(start.elapsed());
        }

        Self::calculate_stats(
            "OOPIF FrameTree Lifecycle & Process Swap",
            iterations,
            times,
            "Root + OOPIF FrameTree process allocation".to_string(),
        )
    }

    /// Benchmarks CORB (Cross-Origin Read Blocking) security inspection (1000 iterations).
    pub fn bench_corb_security_inspection() -> BenchmarkResult {
        let iterations = 1000;
        let mut times = Vec::with_capacity(iterations);

        let origins = [
            (
                "https://site-a.com",
                "https://site-b.com",
                "application/json",
                false,
            ),
            (
                "https://site-a.com",
                "https://site-a.com",
                "text/html",
                false,
            ),
            (
                "https://site-a.com",
                "https://site-c.org",
                "image/png",
                false,
            ),
            (
                "https://site-a.com",
                "https://site-d.net",
                "text/html",
                true,
            ),
        ];

        for _ in 0..iterations {
            let start = Instant::now();
            for &(req_o, resp_o, mime, cors) in &origins {
                let _blocked = CorbEngine::should_block_response(req_o, resp_o, mime, cors);
            }
            times.push(start.elapsed());
        }

        Self::calculate_stats(
            "CORB Cross-Origin Read Blocking Filter",
            iterations,
            times,
            "4 origin/MIME combinations inspected".to_string(),
        )
    }

    /// Benchmarks WebAssembly MVP module compilation and stack execution (1000 iterations).
    pub fn bench_wasm_compilation_and_execution() -> BenchmarkResult {
        // Minimal valid Wasm binary exporting "add(i32, i32) -> i32"
        let wasm_bytes = vec![
            0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00, // Magic & Version 1
            0x01, 0x07, 0x01, 0x60, 0x02, 0x7F, 0x7F, 0x01, 0x7F, // Type section
            0x03, 0x02, 0x01, 0x00, // Function section
            0x07, 0x07, 0x01, 0x03, 0x61, 0x64, 0x64, 0x00, 0x00, // Export section "add"
            0x0A, 0x09, 0x01, 0x07, 0x00, 0x20, 0x00, 0x20, 0x01, 0x6A, 0x0B, // Code section
        ];

        let iterations = 1000;
        let mut times = Vec::with_capacity(iterations);

        for _ in 0..iterations {
            let start = Instant::now();
            let module = WasmModule::compile(&wasm_bytes).expect("Wasm compile");
            let instance = WasmInstance::instantiate(module, None).expect("Wasm instantiate");
            let _res = instance
                .call_export("add", &[WasmValue::I32(19), WasmValue::I32(23)])
                .expect("Wasm call");
            times.push(start.elapsed());
        }

        Self::calculate_stats(
            "WebAssembly Module Compilation & Execution",
            iterations,
            times,
            "Wasm bytecode decode + stack machine dispatch".to_string(),
        )
    }

    /// Benchmarks WHATWG Streams API piping throughput (500 iterations).
    pub fn bench_streams_piping_throughput() -> BenchmarkResult {
        let iterations = 500;
        let mut times = Vec::with_capacity(iterations);

        for _ in 0..iterations {
            let start = Instant::now();
            let mut readable = ReadableStream::new();
            let mut writable = WritableStream::new();

            for i in 0..20 {
                let _ = readable.enqueue(StreamChunk::Text(format!("Chunk data packet #{}", i)));
            }
            readable.close();
            let _transferred = readable.pipe_to(&mut writable).expect("Pipe stream");
            times.push(start.elapsed());
        }

        Self::calculate_stats(
            "WHATWG Streams Pipeline & Backpressure",
            iterations,
            times,
            "20 chunks queued and piped to WritableStream".to_string(),
        )
    }

    /// Benchmarks WebM container demuxing and A/V clock synchronization (1,000 iterations).
    pub fn bench_media_demux_and_av_sync() -> BenchmarkResult {
        let webm_bytes = [0x1A, 0x45, 0xDF, 0xA3, 0x01, 0x00, 0x00, 0x00];
        let iterations = 1000;
        let mut times = Vec::with_capacity(iterations);

        for _ in 0..iterations {
            let start = Instant::now();
            let demuxer = MediaDemuxer::parse(&webm_bytes).expect("Demux WebM");
            let packets = demuxer.extract_packets(&webm_bytes, 10);
            let mut sync = AudioVideoSyncEngine::new();
            sync.set_audio_clock(0.150);
            for p in &packets {
                let _action = sync.evaluate_video_pts(p.pts_secs);
            }
            times.push(start.elapsed());
        }

        Self::calculate_stats(
            "Media Demuxing & A/V Clock Synchronization",
            iterations,
            times,
            "WebM demux + 10-frame PTS pacing".to_string(),
        )
    }

    /// Benchmarks Embedded SDK WebView HTML layout and OSR rasterization (50 iterations).
    pub fn bench_embed_osr_render_pipeline() -> BenchmarkResult {
        let html = r#"
            <!DOCTYPE html>
            <html>
            <head><title>OSR Benchmark</title></head>
            <body>
                <h1>Tulpar Embedded Engine</h1>
                <p>High performance offscreen software rendering into native memory buffer.</p>
            </body>
            </html>
        "#;

        let iterations = 50;
        let mut times = Vec::with_capacity(iterations);
        let mut buffer = vec![0u8; 400 * 300 * 4];

        for _ in 0..iterations {
            let start = Instant::now();
            let engine = TulparEngine::new();
            let ctx = engine.create_context();
            let mut webview = ctx.create_webview(400, 300);
            let _ = webview.load_html(html, None);
            let _ = webview.render_to_buffer(&mut buffer, 400 * 4);
            times.push(start.elapsed());
        }

        Self::calculate_stats(
            "Embedded SDK Offscreen Rendering (OSR)",
            iterations,
            times,
            "400x300 RGBA offscreen pixel rasterization".to_string(),
        )
    }

    /// Benchmarks CDP Performance Tracing & Flamegraph JSON serialization (500 iterations).
    pub fn bench_cdp_tracing_flamegraph() -> BenchmarkResult {
        let iterations = 500;
        let mut times = Vec::with_capacity(iterations);

        for _ in 0..iterations {
            let start = Instant::now();
            let mut tracer = PerformanceTracer::new();
            tracer.start(&["blink", "devtools.timeline"]);
            for i in 0..10 {
                tracer.record_complete(
                    "RenderPass",
                    "renderer",
                    i * 100,
                    50,
                    serde_json::json!({"pass": i}),
                );
            }
            let events = tracer.end();
            let _json = PerformanceTracer::export_flamegraph_json(&events);
            times.push(start.elapsed());
        }

        Self::calculate_stats(
            "CDP Tracing & Flamegraph Export",
            iterations,
            times,
            "10 timeline events exported to speedscope format".to_string(),
        )
    }

    /// Benchmarks Shell Multi-Profile & Session Recovery serialization (500 iterations).
    pub fn bench_shell_session_recovery() -> BenchmarkResult {
        let iterations = 500;
        let mut times = Vec::with_capacity(iterations);

        for _ in 0..iterations {
            let start = Instant::now();
            let mut recovery = SessionRecoveryManager::new();
            let tabs = vec![
                TabCheckpoint {
                    url: "https://tulpar.org".to_string(),
                    title: "Tulpar Engine".to_string(),
                    scroll_x: 0.0,
                    scroll_y: 200.0,
                },
                TabCheckpoint {
                    url: "https://wpt.fyi".to_string(),
                    title: "WPT Dashboard".to_string(),
                    scroll_x: 0.0,
                    scroll_y: 0.0,
                },
            ];
            recovery.checkpoint_session(0, tabs, 1234567);
            let serialized = recovery.serialize_state().unwrap();
            let mut new_session = SessionRecoveryManager::new();
            let _crashed = new_session.initialize_from_serialized(&serialized).unwrap();
            times.push(start.elapsed());
        }

        Self::calculate_stats(
            "Browser Shell Session Checkpoint & Recovery",
            iterations,
            times,
            "Tab states serialized and restored".to_string(),
        )
    }

    /// Benchmarks Standards Capability Matrix & Vendor Prefix resolution (1000 iterations).
    pub fn bench_standards_matrix_and_quirks_resolution() -> BenchmarkResult {
        let iterations = 1000;
        let mut times = Vec::with_capacity(iterations);
        let matrix = StandardsCapabilityMatrix::new();
        let resolver = VendorPrefixResolver::new();
        let properties = [
            "-webkit-box-sizing",
            "-webkit-border-radius",
            "-webkit-transform",
            "-webkit-user-select",
            "-webkit-justify-content",
            "display",
            "color",
            "font-size",
        ];

        for _ in 0..iterations {
            let start = Instant::now();
            let _entries = matrix.filter_by_domain(StandardDomain::Html);
            for prop in &properties {
                let _std = resolver.resolve_property(prop);
            }
            times.push(start.elapsed());
        }

        Self::calculate_stats(
            "Standards Matrix & Vendor Prefix Resolver",
            iterations,
            times,
            "13 domains queried + 8 CSS properties normalized".to_string(),
        )
    }

    /// Benchmarks WPT Triage Dashboard categorization and grouping (500 iterations).
    pub fn bench_wpt_triage_dashboard_categorization() -> BenchmarkResult {
        let iterations = 500;
        let mut times = Vec::with_capacity(iterations);

        for _ in 0..iterations {
            let start = Instant::now();
            let mut dashboard = WptTriageDashboard::new();
            for i in 0..20 {
                let cat = match i % 4 {
                    0 => TriageCategory::UpstreamRegression,
                    1 => TriageCategory::EngineBug,
                    2 => TriageCategory::HarnessIssue,
                    _ => TriageCategory::ExpectedFailure,
                };
                dashboard.record_triage(
                    format!("test/path/{}.html", i),
                    cat,
                    "Automated triage root cause",
                    "core-team",
                    format!("TULPAR-{}", 9000 + i),
                );
            }
            let _summary = dashboard.category_summary();
            times.push(start.elapsed());
        }

        Self::calculate_stats(
            "WPT Triage Dashboard Categorization",
            iterations,
            times,
            "20 WPT test failures categorized and grouped".to_string(),
        )
    }

    /// Benchmarks fingerprinting canvas noise perturbation and tracking protection request decisions (100 iterations).
    pub fn bench_fingerprinting_and_tracking_protection() -> BenchmarkResult {
        let defenses = FingerprintingDefenses::default();
        let mut engine = TrackingProtectionEngine::default();
        for i in 0..50 {
            engine.add_tracker(&format!("tracker-{}.adnetwork.com", i));
        }

        let width = 200;
        let height = 150;
        let mut buffer = vec![120u8; width * height * 4];

        let iterations = 100;
        let mut times = Vec::with_capacity(iterations);

        for i in 0..iterations {
            let start = Instant::now();
            defenses.inject_canvas_noise(&mut buffer, (i as u64) + 1);
            let _clamped = defenses.clamp_timing_micros(123456 + (i as u64) * 10);
            let _dec1 = engine.evaluate_request("tracker-10.adnetwork.com", "publisher.com", true);
            let _dec2 = engine.evaluate_request("cdn.example.org", "publisher.com", true);
            times.push(start.elapsed());
        }

        Self::calculate_stats(
            "Fingerprinting Defenses & Tracking Protection",
            iterations,
            times,
            format!(
                "{}x{} canvas noise + tracker blocklist lookup",
                width, height
            ),
        )
    }

    /// Benchmarks Declarative Net Request (DNR) rule evaluation (100 iterations across 50 rules).
    pub fn bench_declarative_net_request_matching() -> BenchmarkResult {
        let mut dnr = DeclarativeNetRequestEngine::new();
        for i in 0..50 {
            dnr.add_rule(DnrRule {
                id: i + 1,
                priority: (i % 10) + 1,
                action: if i % 5 == 0 {
                    DnrAction {
                        action_type: DnrActionType::Redirect,
                        redirect_url: Some(format!("https://safe.mirror.org/resource_{}", i)),
                    }
                } else {
                    DnrAction {
                        action_type: DnrActionType::Block,
                        redirect_url: None,
                    }
                },
                condition: DnrCondition {
                    url_filter: format!("rule_target_{}", i),
                    is_url_filter_case_sensitive: false,
                    domains: vec!["example.com".to_string()],
                    excluded_domains: vec![],
                    resource_types: vec!["script".to_string()],
                },
            });
        }

        let iterations = 100;
        let mut times = Vec::with_capacity(iterations);
        let mut matches = 0;

        for i in 0..iterations {
            let start = Instant::now();
            let target_url = format!("https://cdn.net/rule_target_{}/data.json", i % 50);
            if dnr
                .evaluate_request(&target_url, "example.com", "script")
                .is_some()
            {
                matches += 1;
            }
            times.push(start.elapsed());
        }

        Self::calculate_stats(
            "Declarative Net Request Engine Matching",
            iterations,
            times,
            format!("50 DNR rules evaluated, {} matches found", matches),
        )
    }

    /// Benchmarks statistical percentile distribution calculation and regression budget evaluation (200 iterations).
    pub fn bench_performance_percentiles_and_budgets() -> BenchmarkResult {
        let iterations = 200;
        let mut times = Vec::with_capacity(iterations);

        let sample_durations: Vec<Duration> = (1..=50)
            .map(|i| Duration::from_micros(100 + (i * 3) % 40))
            .collect();
        let budget = PerformanceBudget {
            benchmark_name: "synthetic_bench".to_string(),
            budget_mean_us: 150.0,
            budget_p95_us: 200.0,
            noise_tolerance_pct: 5.0,
        };

        for _ in 0..iterations {
            let start = Instant::now();
            if let Some(metrics) = PercentileMetrics::compute(&sample_durations) {
                let _res = PerformanceBudgetEvaluator::evaluate(&metrics, &budget);
            }
            times.push(start.elapsed());
        }

        Self::calculate_stats(
            "Statistical Percentiles & Budget Evaluation",
            iterations,
            times,
            "50 samples p50/p95/p99 + budget regression check".to_string(),
        )
    }

    /// Benchmarks smart tab discarding and hung renderer watchdog heartbeat checks (200 iterations).
    pub fn bench_tab_discarding_and_watchdog() -> BenchmarkResult {
        let iterations = 200;
        let mut times = Vec::with_capacity(iterations);

        for iter in 0..iterations {
            let start = Instant::now();
            let mut tabs = vec![
                DiscardCandidate {
                    tab_id: 1,
                    title: "Active Tab".to_string(),
                    is_active_tab: true,
                    is_audio_playing: false,
                    last_accessed_timestamp_secs: 100,
                    estimated_memory_bytes: 80 * 1024 * 1024,
                    discard_state: TabDiscardState::Active,
                },
                DiscardCandidate {
                    tab_id: 2,
                    title: "Background Music".to_string(),
                    is_active_tab: false,
                    is_audio_playing: true,
                    last_accessed_timestamp_secs: 50,
                    estimated_memory_bytes: 50 * 1024 * 1024,
                    discard_state: TabDiscardState::Background,
                },
                DiscardCandidate {
                    tab_id: 3,
                    title: "Old Inactive Tab".to_string(),
                    is_active_tab: false,
                    is_audio_playing: false,
                    last_accessed_timestamp_secs: 10,
                    estimated_memory_bytes: 120 * 1024 * 1024,
                    discard_state: TabDiscardState::Background,
                },
            ];

            if let Some(candidate) = TabDiscarder::select_discard_candidate(&mut tabs, 150) {
                let _released = TabDiscarder::discard_tab(candidate);
            }

            let mut watchdog = HungRendererWatchdog::new(10);
            watchdog.record_heartbeat(1001, 100);
            watchdog.record_heartbeat(1002, 100);
            let _hung = watchdog.check_health(105 + (iter as u64 % 10));

            times.push(start.elapsed());
        }

        Self::calculate_stats(
            "Tab Discarding & Hung Renderer Watchdog",
            iterations,
            times,
            "Tab candidate LRU sort + watchdog heartbeat sweep".to_string(),
        )
    }

    fn calculate_stats(
        name: &str,
        iterations: usize,
        times: Vec<Duration>,
        memory_metric: String,
    ) -> BenchmarkResult {
        let total: Duration = times.iter().sum();
        let total_us = total.as_micros() as f64;
        let avg_us = total_us / (iterations as f64);

        let mut sorted = times;
        sorted.sort();
        let min_us = sorted.first().unwrap().as_micros() as f64;
        let max_us = sorted.last().unwrap().as_micros() as f64;

        let throughput = if total.as_secs_f64() > 0.0 {
            (iterations as f64) / total.as_secs_f64()
        } else {
            0.0
        };

        BenchmarkResult {
            name: name.to_string(),
            iterations,
            total_duration: total,
            avg_duration_us: avg_us,
            min_duration_us: min_us,
            max_duration_us: max_us,
            throughput_ops_per_sec: throughput,
            memory_metric,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_benchmark_suite_runs() {
        let results = BenchmarkSuite::run_all();
        assert_eq!(results.len(), 28);
        for res in results {
            println!(
                "BENCHMARK: {:<42} | {:>8.1} µs | {:>10.0} ops/s | {}",
                res.name, res.avg_duration_us, res.throughput_ops_per_sec, res.memory_metric
            );
        }
    }
}
