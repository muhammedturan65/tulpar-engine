//! Tulpar Engine Embeddable SDK and Offscreen Rendering (OSR) Engine.
//! Provides high-level Rust embedding API and stable C-ABI (tulpar.h) per ADR-0014.

pub mod ffi;
pub use tulpar_media as media;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use tulpar_core::Size;
use tulpar_css::{CssParser, OriginKind};
use tulpar_dom::DocumentTree;
use tulpar_html::HtmlParser;
use tulpar_layout::{FragmentTree, LayoutEngine};
use tulpar_paint::{PaintEngine, SoftwareSurface};
use tulpar_storage::StorageEngine;
use tulpar_style::{Color, StyleResolver};

/// Current ABI version (v2.0.0 represented as 0x00020000).
pub const TULPAR_ABI_VERSION: u32 = 0x00020000;

/// Error types returned by the embedding SDK.
#[derive(Debug, Clone, PartialEq)]
pub enum EmbedError {
    InvalidArgument(String),
    NullPointer,
    NavigationFailed(String),
    BufferTooSmall { required: usize, provided: usize },
    InternalPanic,
}

impl std::fmt::Display for EmbedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidArgument(msg) => write!(f, "Invalid argument: {}", msg),
            Self::NullPointer => write!(f, "Null pointer argument"),
            Self::NavigationFailed(msg) => write!(f, "Navigation failed: {}", msg),
            Self::BufferTooSmall { required, provided } => {
                write!(
                    f,
                    "Buffer too small: required {} bytes, provided {}",
                    required, provided
                )
            }
            Self::InternalPanic => write!(f, "Internal panic caught at FFI boundary"),
        }
    }
}

impl std::error::Error for EmbedError {}

/// Navigation delegate trait for embedding hosts.
pub trait NavigationDelegate {
    fn on_navigate_start(&mut self, url: &str);
    fn on_navigate_complete(&mut self, url: &str, success: bool);
    fn on_title_change(&mut self, title: &str);
    fn on_render_frame(&mut self, width: u32, height: u32);
}

/// Root Tulpar Engine lifecycle manager.
pub struct TulparEngine {
    version: u32,
}

impl Default for TulparEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl TulparEngine {
    pub fn new() -> Self {
        Self {
            version: TULPAR_ABI_VERSION,
        }
    }

    pub fn version(&self) -> u32 {
        self.version
    }

    pub fn create_context(&self) -> BrowserContext {
        BrowserContext::new()
    }
}

/// Isolated browsing context holding session storage, cookies, and cache partitions.
pub struct BrowserContext {
    storage_engine: Arc<StorageEngine>,
}

impl Default for BrowserContext {
    fn default() -> Self {
        Self::new()
    }
}

impl BrowserContext {
    pub fn new() -> Self {
        Self {
            storage_engine: Arc::new(StorageEngine::in_memory().unwrap_or_else(|_| {
                // In-memory sqlite fallback
                StorageEngine::open(std::path::Path::new(":memory:")).unwrap()
            })),
        }
    }

    pub fn storage_engine(&self) -> Arc<StorageEngine> {
        self.storage_engine.clone()
    }

    pub fn create_webview(&self, width: u32, height: u32) -> WebView {
        WebView::new(width, height)
    }
}

/// Embedded visual browser view with complete layout, DOM, and offscreen rasterization.
pub struct WebView {
    width: u32,
    height: u32,
    title: String,
    tree: Rc<RefCell<DocumentTree>>,
    layout_root: Option<FragmentTree>,
    surface: SoftwareSurface,
    delegate: Option<Box<dyn NavigationDelegate>>,
}

impl WebView {
    pub fn new(width: u32, height: u32) -> Self {
        let w = width.max(1) as usize;
        let h = height.max(1) as usize;
        let surface = SoftwareSurface::new(w, h);
        let tree = Rc::new(RefCell::new(DocumentTree::new()));

        Self {
            width,
            height,
            title: String::new(),
            tree,
            layout_root: None,
            surface,
            delegate: None,
        }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn set_delegate(&mut self, delegate: Box<dyn NavigationDelegate>) {
        self.delegate = Some(delegate);
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.width = width.max(1);
        self.height = height.max(1);
        self.surface = SoftwareSurface::new(self.width as usize, self.height as usize);
        self.recompute_layout_and_render();
    }

    /// Loads an HTML string, builds the DOM tree, and executes layout & rasterization.
    pub fn load_html(&mut self, html: &str, base_url: Option<&str>) -> Result<(), EmbedError> {
        let url = base_url.unwrap_or("about:blank");
        if let Some(ref mut d) = self.delegate {
            d.on_navigate_start(url);
        }

        // 1. Parse HTML into DocumentTree
        let tree = HtmlParser::parse(html);

        // 2. Extract Document Title
        let doc_title = extract_title(&tree).unwrap_or_else(|| "Tulpar Embedded".to_string());
        self.title = doc_title;
        if let Some(ref mut d) = self.delegate {
            d.on_title_change(&self.title);
        }

        self.tree = Rc::new(RefCell::new(tree));

        // 3. Layout and Render
        self.recompute_layout_and_render();

        if let Some(ref mut d) = self.delegate {
            d.on_navigate_complete(url, true);
        }

        Ok(())
    }

    fn recompute_layout_and_render(&mut self) {
        let tree_ref = self.tree.borrow();

        // Style resolution
        let user_agent_css = r#"
            html, body { margin: 0; padding: 8px; background-color: #ffffff; color: #111111; }
            h1 { font-size: 24px; margin-bottom: 8px; }
            p { font-size: 14px; line-height: 20px; }
        "#;
        let sheet = CssParser::parse_stylesheet(user_agent_css, OriginKind::UserAgent);
        let computed_styles = StyleResolver::resolve_document(&tree_ref, &[sheet]);

        // Layout tree construction
        let viewport = Size::new(self.width as f32, self.height as f32);
        let fragment_tree = LayoutEngine::layout_document(&tree_ref, &computed_styles, viewport);

        // Display list generation & paint rasterizer
        let display_list = PaintEngine::build_display_list(&fragment_tree);

        // Clear surface to white
        self.surface.clear(Color::rgb(255, 255, 255));

        // Rasterize display list onto SoftwareSurface
        self.surface.rasterize(&display_list);
        self.layout_root = Some(fragment_tree);

        if let Some(ref mut d) = self.delegate {
            d.on_render_frame(self.width, self.height);
        }
    }

    /// Renders and copies the current offscreen frame into a caller-allocated buffer.
    pub fn render_to_buffer(
        &mut self,
        dst_buffer: &mut [u8],
        stride: usize,
    ) -> Result<(u32, u32), EmbedError> {
        let w = self.width as usize;
        let h = self.height as usize;
        let effective_stride = if stride == 0 { w * 4 } else { stride };
        let required_bytes = effective_stride * h;

        if dst_buffer.len() < required_bytes {
            return Err(EmbedError::BufferTooSmall {
                required: required_bytes,
                provided: dst_buffer.len(),
            });
        }

        let surface_pixels = &self.surface.pixels;
        for y in 0..h {
            let src_start = y * w * 4;
            let src_end = src_start + w * 4;
            let dst_start = y * effective_stride;
            let dst_end = dst_start + w * 4;

            if src_end <= surface_pixels.len() && dst_end <= dst_buffer.len() {
                dst_buffer[dst_start..dst_end].copy_from_slice(&surface_pixels[src_start..src_end]);
            }
        }

        Ok((self.width, self.height))
    }
}

fn extract_title(tree: &DocumentTree) -> Option<String> {
    let mut stack = vec![tree.document_id()];
    while let Some(node_id) = stack.pop() {
        if let Some(node) = tree.get(node_id) {
            if let Some(elem) = node.data.as_element() {
                if elem.tag_name.eq_ignore_ascii_case("title") {
                    let mut text = String::new();
                    let mut c = node.first_child;
                    while let Some(cid) = c {
                        if let Some(child_node) = tree.get(cid) {
                            if let Some(t) = child_node.data.as_text() {
                                text.push_str(t);
                            }
                            c = child_node.next_sibling;
                        } else {
                            break;
                        }
                    }
                    return Some(text.trim().to_string());
                }
            }
            let mut curr = node.first_child;
            while let Some(cid) = curr {
                stack.push(cid);
                curr = tree.get(cid).and_then(|n| n.next_sibling);
            }
        }
    }
    None
}
