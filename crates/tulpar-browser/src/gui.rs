//! Live Desktop Browser GUI Window (winit + wgpu).
//!
//! Provides an interactive desktop web browser window featuring:
//! - Address bar / Omnibox URL navigation with keyboard focus and input.
//! - Navigation controls (Back, Forward, Reload, Go).
//! - Built-in start page ("about:start" / "tulpar://start") and diagnostics ("about:diagnose").
//! - Real-time HTML/CSS parsing, style resolution, BFC/IFC layout, and retained display list rendering.
//! - Hardware-accelerated GPU surface presentation via wgpu (with automatic CPU fallback).
//! - Interactive mouse click hit-testing (HitTester) and smooth mouse wheel scrolling.

use tulpar_core::{NodeId, Point, Rect, Size};
use tulpar_css::{CssParser, OriginKind};
use tulpar_html::HtmlParser;
use tulpar_layout::{EdgeDimensions, FragmentTree, LayoutEngine};
use tulpar_net::{FetchEngine, FetchRequest, RequestMode, TulparUrl};
use tulpar_paint::display_list::{DisplayItem, DisplayList};
use tulpar_paint::gpu::{GpuBackendType, GpuDeviceManager};
use tulpar_paint::gpu_compositor::GpuCompositor;
use tulpar_paint::hit_test::{HitTestOptions, HitTester};
use tulpar_paint::window::LiveWinitWindow;
use tulpar_paint::PaintEngine;
use tulpar_paint::winit::{
    event::{ElementState, Event, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::ControlFlow,
    keyboard::{Key, NamedKey},
};
use tulpar_style::{Color, StyleResolver};

pub struct BrowserGuiState {
    pub current_url: String,
    pub input_url: String,
    pub input_focused: bool,
    pub history: Vec<String>,
    pub history_index: usize,
    pub current_html: String,
    pub status_message: String,
    pub scroll_y: f32,
    pub width: u32,
    pub height: u32,
    pub cursor_pos: (f64, f64),
    pub fragment_tree: Option<FragmentTree>,
    pub cached_content_list: Option<DisplayList>,
    pub content_height: f32,
}

impl BrowserGuiState {
    pub fn new(initial_url: &str, width: u32, height: u32) -> Self {
        let mut state = Self {
            current_url: String::new(),
            input_url: String::new(),
            input_focused: false,
            history: Vec::new(),
            history_index: 0,
            current_html: String::new(),
            status_message: "Hazır".to_string(),
            scroll_y: 0.0,
            width,
            height,
            cursor_pos: (0.0, 0.0),
            fragment_tree: None,
            cached_content_list: None,
            content_height: 0.0,
        };
        state.navigate_to(initial_url);
        state
    }

    pub fn navigate_to(&mut self, target: &str) {
        let clean_target = target.trim();
        let url_to_load = if clean_target.is_empty() || clean_target == "about:start" || clean_target == "tulpar://start" {
            "about:start".to_string()
        } else {
            clean_target.to_string()
        };

        if self.history.is_empty() || self.history[self.history_index] != url_to_load {
            if !self.history.is_empty() && self.history_index + 1 < self.history.len() {
                self.history.truncate(self.history_index + 1);
            }
            self.history.push(url_to_load.clone());
            self.history_index = self.history.len() - 1;
        }

        self.current_url = url_to_load.clone();
        self.input_url = url_to_load.clone();
        self.scroll_y = 0.0;

        self.current_html = match url_to_load.as_str() {
            "about:start" | "tulpar://start" => Self::default_start_page(),
            "about:diagnose" => Self::diagnostics_page(),
            "about:blank" => "<html><body style='background-color:#ffffff;'></body></html>".to_string(),
            other => {
                if other.starts_with("http://") || other.starts_with("https://") {
                    self.fetch_network_page(other)
                } else if other.starts_with("<html>") || other.starts_with("<!DOCTYPE") || other.contains("<html") {
                    other.to_string()
                } else {
                    Self::error_page("Bilinmeyen URL Şeması", &format!("Desteklenmeyen protokol veya URL: {}", other))
                }
            }
        };

        self.recompute_layout();
        self.status_message = format!("Yüklendi: {}", self.current_url);
    }

    pub fn navigate_back(&mut self) {
        if self.history_index > 0 {
            self.history_index -= 1;
            let target = self.history[self.history_index].clone();
            self.navigate_to(&target);
        }
    }

    pub fn navigate_forward(&mut self) {
        if self.history_index + 1 < self.history.len() {
            self.history_index += 1;
            let target = self.history[self.history_index].clone();
            self.navigate_to(&target);
        }
    }

    pub fn reload(&mut self) {
        let target = self.current_url.clone();
        self.navigate_to(&target);
    }

    fn fetch_network_page(&self, url_str: &str) -> String {
        let target_url = match TulparUrl::parse(url_str) {
            Ok(u) => u,
            Err(e) => return Self::error_page("Geçersiz URL", &format!("URL çözümlenemedi: {e}")),
        };

        let client_origin = target_url.origin();
        let mut req = FetchRequest::new(target_url, client_origin);
        req.mode = RequestMode::Navigate;
        let engine = FetchEngine::new();

        match engine.fetch(&req) {
            Ok(resp) => {
                if resp.status >= 200 && resp.status < 400 {
                    resp.text()
                } else {
                    Self::error_page(
                        &format!("HTTP Hatası {}", resp.status),
                        &format!("Sunucu yanıtı: {} {}", resp.status, resp.status_text),
                    )
                }
            }
            Err(err) => Self::error_page("Ağ Hatası", &format!("Sayfa getirilemedi: {err}")),
        }
    }

    pub fn recompute_layout(&mut self) {
        let tree = HtmlParser::parse(&self.current_html);

        // Extract style content or use base stylesheet
        let mut sheets = Vec::new();
        let mut base_css = r#"
            body { margin: 0; padding: 24px; font-family: sans-serif; background-color: #0f172a; color: #f8fafc; }
            h1 { font-size: 28px; margin: 0 0 12px 0; color: #38bdf8; }
            h2 { font-size: 20px; margin: 0 0 10px 0; color: #94a3b8; }
            h3 { font-size: 16px; margin: 0 0 8px 0; color: #34d399; }
            p { margin: 0 0 12px 0; line-height: 1.5; color: #cbd5e1; font-size: 14px; }
            .card { background-color: #1e293b; padding: 18px; margin-bottom: 16px; border-left: 4px solid #38bdf8; }
            .badge { background-color: #0284c7; color: #ffffff; padding: 4px 8px; font-size: 11px; display: inline-block; }
            .btn { background-color: #0369a1; color: #ffffff; padding: 8px 16px; display: inline-block; }
            a { color: #38bdf8; text-decoration: none; }
        "#.to_string();

        let doc_id = tree.document_id();
        let mut style_contents = Vec::new();
        Self::collect_styles(&tree, doc_id, &mut style_contents);
        for s in style_contents {
            base_css.push_str("\n");
            base_css.push_str(&s);
        }

        sheets.push(CssParser::parse_stylesheet(&base_css, OriginKind::Author));

        let styles = StyleResolver::resolve_document(&tree, &sheets);
        let viewport_w = (self.width as f32).max(400.0);
        let viewport_h = (self.height.saturating_sub(72) as f32).max(200.0);
        let fragment_tree = LayoutEngine::layout_document(&tree, &styles, Size::new(viewport_w, viewport_h));

        let display_list = PaintEngine::build_display_list(&fragment_tree);

        // Estimate total content height
        let mut max_y: f32 = 0.0;
        for i in 0..fragment_tree.len() {
            if let Some(frag) = fragment_tree.get(tulpar_layout::FragmentId(i)) {
                let bottom = frag.bounds.origin.y + frag.bounds.size.height;
                if bottom > max_y {
                    max_y = bottom;
                }
            }
        }
        self.content_height = max_y.max(viewport_h);
        self.fragment_tree = Some(fragment_tree);
        self.cached_content_list = Some(display_list);
    }

    fn collect_styles(tree: &tulpar_dom::DocumentTree, node_id: NodeId, out: &mut Vec<String>) {
        if let Some(node) = tree.get(node_id) {
            if let tulpar_dom::NodeData::Element(ref el) = node.data {
                if el.tag_name.eq_ignore_ascii_case("style") {
                    let mut text_acc = String::new();
                    for child_id in tree.children(node_id) {
                        if let Some(child) = tree.get(child_id) {
                            if let tulpar_dom::NodeData::Text(ref txt) = child.data {
                                text_acc.push_str(txt);
                            }
                        }
                    }
                    if !text_acc.is_empty() {
                        out.push(text_acc);
                    }
                }
            }
            for child_id in tree.children(node_id) {
                Self::collect_styles(tree, child_id, out);
            }
        }
    }

    pub fn build_full_display_list(&self) -> DisplayList {
        let mut list = DisplayList::new();
        let w = self.width as f32;
        let h = self.height as f32;

        // 1. Toolbar Background (Height: 72px)
        list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(0.0, 0.0), Size::new(w, 72.0)),
            color: Color::rgb(30, 41, 59), // #1e293b Slate 800
        });

        // Toolbar bottom divider
        list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(0.0, 71.0), Size::new(w, 1.0)),
            color: Color::rgb(51, 65, 85), // #334155 Slate 700
        });

        // 2. Navigation Buttons
        // Back Button [ < ]
        let back_enabled = self.history_index > 0;
        let back_bg = if back_enabled { Color::rgb(51, 65, 85) } else { Color::rgb(30, 41, 59) };
        let back_fg = if back_enabled { Color::rgb(56, 189, 248) } else { Color::rgb(100, 116, 139) };
        list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(12.0, 12.0), Size::new(32.0, 32.0)),
            color: back_bg,
        });
        list.push(DisplayItem::DrawText {
            rect: Rect::new(Point::new(22.0, 20.0), Size::new(12.0, 16.0)),
            text: "<".to_string(),
            font_size: 16.0,
            color: back_fg,
        });

        // Forward Button [ > ]
        let fwd_enabled = self.history_index + 1 < self.history.len();
        let fwd_bg = if fwd_enabled { Color::rgb(51, 65, 85) } else { Color::rgb(30, 41, 59) };
        let fwd_fg = if fwd_enabled { Color::rgb(56, 189, 248) } else { Color::rgb(100, 116, 139) };
        list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(52.0, 12.0), Size::new(32.0, 32.0)),
            color: fwd_bg,
        });
        list.push(DisplayItem::DrawText {
            rect: Rect::new(Point::new(62.0, 20.0), Size::new(12.0, 16.0)),
            text: ">".to_string(),
            font_size: 16.0,
            color: fwd_fg,
        });

        // Reload Button [ R ]
        list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(92.0, 12.0), Size::new(32.0, 32.0)),
            color: Color::rgb(51, 65, 85),
        });
        list.push(DisplayItem::DrawText {
            rect: Rect::new(Point::new(102.0, 20.0), Size::new(12.0, 16.0)),
            text: "R".to_string(),
            font_size: 16.0,
            color: Color::rgb(56, 189, 248),
        });

        // 3. Omnibox / Address Bar Input Field
        let omni_w = (w - 236.0).max(120.0);
        let omni_border = if self.input_focused {
            Color::rgb(56, 189, 248) // Active cyan border
        } else {
            Color::rgb(71, 85, 105) // Inactive slate border
        };

        list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(132.0, 12.0), Size::new(omni_w, 32.0)),
            color: Color::rgb(15, 23, 42), // Dark input background
        });
        list.push(DisplayItem::DrawBorder {
            rect: Rect::new(Point::new(132.0, 12.0), Size::new(omni_w, 32.0)),
            widths: EdgeDimensions::uniform(1.0),
            color: omni_border,
        });

        // Address bar text
        let display_text = if self.input_focused {
            format!("{}_", self.input_url)
        } else if self.input_url.is_empty() {
            "URL girin veya 'about:start' yazin...".to_string()
        } else {
            self.input_url.clone()
        };
        let text_color = if self.input_focused {
            Color::rgb(248, 250, 252)
        } else {
            Color::rgb(203, 213, 225)
        };
        list.push(DisplayItem::PushClip {
            rect: Rect::new(Point::new(140.0, 14.0), Size::new(omni_w - 16.0, 28.0)),
        });
        list.push(DisplayItem::DrawText {
            rect: Rect::new(Point::new(142.0, 20.0), Size::new(omni_w - 20.0, 20.0)),
            text: display_text,
            font_size: 14.0,
            color: text_color,
        });
        list.push(DisplayItem::PopClip);

        // 4. Go Button [ GIT ]
        let go_x = w - 92.0;
        list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(go_x, 12.0), Size::new(80.0, 32.0)),
            color: Color::rgb(2, 132, 199), // Ocean Blue
        });
        list.push(DisplayItem::DrawText {
            rect: Rect::new(Point::new(go_x + 24.0, 20.0), Size::new(32.0, 16.0)),
            text: "GIT".to_string(),
            font_size: 14.0,
            color: Color::WHITE,
        });

        // 5. Status Sub-strip (y: 48 to 70)
        list.push(DisplayItem::FillRect {
            rect: Rect::new(Point::new(0.0, 48.0), Size::new(w, 23.0)),
            color: Color::rgb(15, 23, 42),
        });
        let status_str = format!("Tulpar Engine v0.1.0 | {}", self.status_message);
        list.push(DisplayItem::DrawText {
            rect: Rect::new(Point::new(16.0, 52.0), Size::new(w - 32.0, 16.0)),
            text: status_str,
            font_size: 11.0,
            color: Color::rgb(148, 163, 184),
        });

        // 6. Web Page Viewport Content (y from 72 to height)
        let content_clip = Rect::new(Point::new(0.0, 72.0), Size::new(w, (h - 72.0).max(10.0)));
        list.push(DisplayItem::PushClip { rect: content_clip });

        // Background of viewport
        list.push(DisplayItem::FillRect {
            rect: content_clip,
            color: Color::rgb(15, 23, 42),
        });

        // Render document fragments with scroll translation
        if let Some(ref cached_list) = self.cached_content_list {
            for item in cached_list.items() {
                match item {
                    DisplayItem::FillRect { rect, color } => {
                        let mut r = *rect;
                        r.origin.y = r.origin.y + 72.0 - self.scroll_y;
                        list.push(DisplayItem::FillRect { rect: r, color: *color });
                    }
                    DisplayItem::DrawBorder { rect, widths, color } => {
                        let mut r = *rect;
                        r.origin.y = r.origin.y + 72.0 - self.scroll_y;
                        list.push(DisplayItem::DrawBorder { rect: r, widths: *widths, color: *color });
                    }
                    DisplayItem::DrawText { rect, text, font_size, color } => {
                        let mut r = *rect;
                        r.origin.y = r.origin.y + 72.0 - self.scroll_y;
                        list.push(DisplayItem::DrawText { rect: r, text: text.clone(), font_size: *font_size, color: *color });
                    }
                    DisplayItem::PushClip { rect } => {
                        let mut r = *rect;
                        r.origin.y = r.origin.y + 72.0 - self.scroll_y;
                        list.push(DisplayItem::PushClip { rect: r });
                    }
                    DisplayItem::PopClip => {
                        list.push(DisplayItem::PopClip);
                    }
                    DisplayItem::PushOpacity { opacity } => {
                        list.push(DisplayItem::PushOpacity { opacity: *opacity });
                    }
                    DisplayItem::PopOpacity => {
                        list.push(DisplayItem::PopOpacity);
                    }
                }
            }
        }

        list.push(DisplayItem::PopClip);

        // 7. Scrollbar indicator if content exceeds viewport
        let viewport_h = (h - 72.0).max(10.0);
        if self.content_height > viewport_h {
            let bar_h = (viewport_h * (viewport_h / self.content_height)).max(24.0);
            let max_scroll = (self.content_height - viewport_h).max(1.0);
            let bar_y = 72.0 + (self.scroll_y / max_scroll) * (viewport_h - bar_h);
            list.push(DisplayItem::FillRect {
                rect: Rect::new(Point::new(w - 8.0, bar_y), Size::new(6.0, bar_h)),
                color: Color::rgba(255, 255, 255, 120),
            });
        }

        list
    }

    pub fn handle_click(&mut self, x: f64, y: f64) -> bool {
        let fx = x as f32;
        let fy = y as f32;
        let w = self.width as f32;

        // Toolbar Clicks
        if fy <= 72.0 {
            // Back button
            if fx >= 12.0 && fx <= 44.0 && fy >= 12.0 && fy <= 44.0 {
                self.navigate_back();
                return true;
            }
            // Forward button
            if fx >= 52.0 && fx <= 84.0 && fy >= 12.0 && fy <= 44.0 {
                self.navigate_forward();
                return true;
            }
            // Reload button
            if fx >= 92.0 && fx <= 124.0 && fy >= 12.0 && fy <= 44.0 {
                self.reload();
                return true;
            }
            // Omnibox
            let omni_w = (w - 236.0).max(120.0);
            if fx >= 132.0 && fx <= (132.0 + omni_w) && fy >= 12.0 && fy <= 44.0 {
                self.input_focused = true;
                return true;
            }
            // Go Button
            let go_x = w - 92.0;
            if fx >= go_x && fx <= (go_x + 80.0) && fy >= 12.0 && fy <= 44.0 {
                let target = self.input_url.clone();
                self.navigate_to(&target);
                self.input_focused = false;
                return true;
            }

            self.input_focused = false;
            return true;
        }

        // Viewport click -> Unfocus Omnibox & check HitTester
        self.input_focused = false;
        let content_x = fx;
        let content_y = fy - 72.0 + self.scroll_y;

        if let Some(ref tree) = self.fragment_tree {
            let hit = HitTester::hit_test(tree, Point::new(content_x, content_y), &HitTestOptions::default());
            if let Some(res) = hit {
                if let Some(node_id) = res.node_id {
                    self.status_message = format!("Tiklandi: Node #{node_id}");
                } else {
                    self.status_message = "Tiklandi: Element".to_string();
                }
            }
        }

        true
    }

    pub fn handle_scroll(&mut self, delta_y: f32) {
        let viewport_h = (self.height.saturating_sub(72) as f32).max(10.0);
        let max_scroll = (self.content_height - viewport_h).max(0.0);
        self.scroll_y = (self.scroll_y - delta_y).clamp(0.0, max_scroll);
    }

    pub fn handle_key_input(&mut self, key: &Key, text: Option<&str>) -> bool {
        if !self.input_focused {
            return false;
        }

        match key {
            Key::Named(NamedKey::Enter) => {
                let target = self.input_url.clone();
                self.navigate_to(&target);
                self.input_focused = false;
                true
            }
            Key::Named(NamedKey::Backspace) => {
                self.input_url.pop();
                true
            }
            Key::Named(NamedKey::Escape) => {
                self.input_focused = false;
                true
            }
            _ => {
                if let Some(txt) = text {
                    for ch in txt.chars() {
                        if !ch.is_control() {
                            self.input_url.push(ch);
                        }
                    }
                    true
                } else {
                    false
                }
            }
        }
    }

    fn default_start_page() -> String {
        r#"<!DOCTYPE html>
<html>
<head>
<title>Tulpar Browser</title>
<style>
  body { margin: 0; padding: 24px; font-family: sans-serif; background-color: #0f172a; color: #f8fafc; }
  .header { background-color: #1e293b; padding: 24px; border-left: 6px solid #38bdf8; margin-bottom: 20px; }
  h1 { color: #38bdf8; font-size: 30px; margin-bottom: 6px; }
  h2 { color: #94a3b8; font-size: 16px; font-weight: normal; margin-bottom: 14px; }
  .grid { display: block; margin-bottom: 16px; }
  .card { background-color: #1e293b; padding: 18px; margin-bottom: 14px; border-left: 4px solid #10b981; }
  .badge { background-color: #0284c7; color: #ffffff; padding: 4px 8px; font-size: 11px; display: inline-block; }
  p { line-height: 1.6; color: #cbd5e1; font-size: 14px; margin-bottom: 10px; }
  code { background-color: #334155; padding: 2px 6px; color: #38bdf8; }
</style>
</head>
<body>
  <div class="header">
    <span class="badge">TULPAR ENGINE V3</span>
    <h1>Tulpar Web Tarayıcısı</h1>
    <h2>Türkiye'nin Bağımsız, Bellek Güvenli, %100 Safe Rust Web Motoru</h2>
    <p>Tulpar Browser masaüstü sürümüne hoş geldiniz! Motorumuz WHATWG HTML5 tokenization & DOM, CSS3 Cascade, BFC/IFC box model layout ve wgpu donanım kompozitörü ile doğrudan bu pencerede çizilmektedir.</p>
  </div>

  <div class="card">
    <h3 style="color: #34d399; margin: 0 0 8px 0;">Hızlı Başlangıç ve Örnek Siteler</h3>
    <p>Adres çubuğuna aşağıdaki dahili veya harici sayfaları yazıp GIT butonuna basabilirsiniz:</p>
    <p>- <code>about:diagnose</code> : Motor alt sistem yetenek ve test matrisi</p>
    <p>- <code>about:start</code> : Bu başlangıç sayfasına dönüş</p>
    <p>- <code>https://example.com</code> : Canlı WHATWG URL & TLS 1.3 web sayfası yükleme</p>
    <p>- <code>http://neverssl.com</code> : Canlı açık web HTTP testi</p>
  </div>

  <div class="card" style="border-left: 4px solid #f59e0b;">
    <h3 style="color: #fbbf24; margin: 0 0 8px 0;">Etkileşim Kılavuzu</h3>
    <p>1. <b>Adres Çubuğu:</b> Adres kutusuna tıklayarak klavyeden URL yazabilir, <code>Enter</code> ile sayfaya gidebilirsiniz.</p>
    <p>2. <b>Gezinme:</b> Sol üstteki <code>&lt;</code> (Geri), <code>&gt;</code> (İleri) ve <code>R</code> (Yenile) butonları çalışmaktadır.</p>
    <p>3. <b>Kaydırma:</b> Fare tekerleği ile sayfayı aşağı-yukarı kaydırabilirsiniz.</p>
  </div>
</body>
</html>"#
        .to_string()
    }

    fn diagnostics_page() -> String {
        r#"<!DOCTYPE html>
<html>
<head>
<title>Tulpar Tehis</title>
<style>
  body { margin: 0; padding: 24px; font-family: sans-serif; background-color: #0f172a; color: #f8fafc; }
  .card { background-color: #1e293b; padding: 20px; border-left: 4px solid #38bdf8; margin-bottom: 16px; }
  h1 { color: #38bdf8; font-size: 26px; margin-bottom: 8px; }
  p { line-height: 1.6; color: #cbd5e1; font-size: 14px; }
</style>
</head>
<body>
  <div class="card">
    <h1>Tulpar Engine v0.1.0 Alt Sistem Durumu</h1>
    <p><b>Grafik Kompozitoru:</b> wgpu Hardware Accelerated Surface (D3D11/Vulkan/Metal)</p>
    <p><b>Yazilim Geri Cekilme:</b> CPU SoftwareSurface 2D Rasterizer Active</p>
    <p><b>HTML & DOM Motoru:</b> WHATWG HTML Living Standard & DOM Arena</p>
    <p><b>CSS Motoru:</b> CSS3 Syntax, Selectors L4, Cascade L4 & Custom Properties</p>
    <p><b>Layout Motoru:</b> Block & Inline Formatting Contexts (BFC / IFC)</p>
    <p><b>Guvenlik & Kriptografi:</b> ring v0.17 WebCrypto, CSP L3, Windows RestrictedToken</p>
    <p><b>Surec Izolasyonu:</b> Site Isolation (OOPIF) & HungRendererWatchdog</p>
  </div>
</body>
</html>"#
        .to_string()
    }

    fn error_page(title: &str, details: &str) -> String {
        format!(
            r#"<!DOCTYPE html>
<html>
<head>
<title>Hata: {}</title>
<style>
  body {{ margin: 0; padding: 24px; font-family: sans-serif; background-color: #0f172a; color: #f8fafc; }}
  .card {{ background-color: #1e293b; padding: 20px; border-left: 4px solid #ef4444; margin-bottom: 16px; }}
  h1 {{ color: #f87171; font-size: 24px; margin-bottom: 8px; }}
  p {{ color: #cbd5e1; font-size: 14px; }}
</style>
</head>
<body>
  <div class="card">
    <h1>{}</h1>
    <p>{}</p>
    <p><a href="about:start" style="color: #38bdf8;">Baslangic Sayfasina Don</a></p>
  </div>
</body>
</html>"#,
            title, title, details
        )
    }
}

/// Launches the interactive desktop browser window.
pub fn run_desktop_browser(initial_url: Option<String>) {
    let url = initial_url.unwrap_or_else(|| "about:start".to_string());
    println!("Launching Tulpar Desktop Browser GUI [URL: {}]...", url);

    #[cfg(target_os = "windows")]
    use tulpar_paint::winit::platform::windows::EventLoopBuilderExtWindows;

    #[cfg(target_os = "windows")]
    let event_loop = tulpar_paint::winit::event_loop::EventLoopBuilder::new()
        .with_any_thread(true)
        .build()
        .expect("Failed to build Windows OS event loop");

    #[cfg(not(target_os = "windows"))]
    let event_loop = tulpar_paint::winit::event_loop::EventLoop::new()
        .expect("Failed to build OS event loop");

    let initial_w = 1100u32;
    let initial_h = 750u32;

    let mut window = match LiveWinitWindow::new(
        &event_loop,
        "Tulpar Browser — Bagimsiz Turk Web Tarayicisi Motoru",
        initial_w,
        initial_h,
    ) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("Failed to initialize wgpu surface window: {e}");
            return;
        }
    };

    window.set_visible(true);

    let dev_mgr = GpuDeviceManager::new_hardware(GpuBackendType::Dx12);
    let mut compositor = GpuCompositor::new(initial_w, initial_h, dev_mgr);
    let mut state = BrowserGuiState::new(&url, initial_w, initial_h);

    let _ = event_loop.run(move |event, elwt| {
        elwt.set_control_flow(ControlFlow::Wait);

        match event {
            Event::WindowEvent { event: win_event, window_id } if window_id == window.id() => {
                window.handle_window_event(&win_event);

                match win_event {
                    WindowEvent::CloseRequested => {
                        println!("Tulpar Desktop Browser closed cleanly by user.");
                        elwt.exit();
                    }
                    WindowEvent::Resized(new_size) => {
                        if new_size.width > 0 && new_size.height > 0 {
                            state.width = new_size.width;
                            state.height = new_size.height;
                            compositor.resize(state.width, state.height);
                            state.recompute_layout();
                            window.request_redraw();
                        }
                    }
                    WindowEvent::CursorMoved { position, .. } => {
                        state.cursor_pos = (position.x, position.y);
                    }
                    WindowEvent::MouseInput { state: elem_state, button: MouseButton::Left, .. } => {
                        if elem_state == ElementState::Pressed {
                            let (cx, cy) = state.cursor_pos;
                            if state.handle_click(cx, cy) {
                                window.request_redraw();
                            }
                        }
                    }
                    WindowEvent::MouseWheel { delta, .. } => {
                        let scroll_delta = match delta {
                            MouseScrollDelta::LineDelta(_x, y) => y * 35.0,
                            MouseScrollDelta::PixelDelta(pos) => pos.y as f32,
                        };
                        state.handle_scroll(scroll_delta);
                        window.request_redraw();
                    }
                    WindowEvent::KeyboardInput {
                        event: KeyEvent { state: elem_state, logical_key, text, .. },
                        ..
                    } => {
                        if elem_state == ElementState::Pressed {
                            if state.handle_key_input(&logical_key, text.as_deref()) {
                                window.request_redraw();
                            }
                        }
                    }
                    WindowEvent::RedrawRequested => {
                        let display_list = state.build_full_display_list();
                        let cmd = compositor.build_command_buffer(&display_list);
                        if let Err(e) = window.render_frame(&cmd) {
                            eprintln!("Render error: {e:?}");
                        }
                    }
                    _ => {}
                }
            }
            Event::AboutToWait => {
                if window.is_redraw_requested() {
                    window.window().request_redraw();
                }
            }
            _ => {}
        }
    });
}
