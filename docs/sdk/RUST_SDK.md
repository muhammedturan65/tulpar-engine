# Tulpar Engine Embedded SDK (Rust API Reference)

The `tulpar-embed` crate provides a high-level, idiomatic, and memory-safe embedding interface for integrating Tulpar Engine into Rust desktop, mobile, game engine, and kiosk applications.

---

## 1. Getting Started

Add `tulpar-embed` to your application's `Cargo.toml`:

```toml
[dependencies]
tulpar-embed = { version = "0.1.0" }
```

---

## 2. Core Architecture

The Rust SDK is organized around four central abstractions:

1. **`TulparEngine`**: The root singleton managing the browser engine process lifecycle, thread pools, and shared networking caches.
2. **`BrowserContext`**: Encapsulates partition isolation, cookie stores, custom user agents, and incognito (in-memory) modes.
3. **`WebView`**: Represents a single visual web view browsing instance, hosting the navigation history stack and frame tree.
4. **`NavigationDelegate`**: Trait for intercepting navigation requests, load lifecycle events, and title/URL updates.

---

## 3. Usage Example: Basic Navigation

```rust
use tulpar_embed::{BrowserContext, NavigationDelegate, TulparEngine, WebView};

struct AppNavigationHandler;

impl NavigationDelegate for AppNavigationHandler {
    fn on_navigation_start(&mut self, url: &str) -> bool {
        println!("Navigating to: {}", url);
        true // Allow navigation
    }

    fn on_title_changed(&mut self, new_title: &str) {
        println!("Page Title: {}", new_title);
    }

    fn on_load_completed(&mut self, url: &str, http_status: u16) {
        println!("Loaded {} with status {}", url, http_status);
    }
}

fn main() {
    // 1. Initialize engine
    let engine = TulparEngine::init().expect("Failed to initialize Tulpar Engine");

    // 2. Create an isolated browser context
    let context = BrowserContext::new(&engine, false /* is_incognito */);

    // 3. Create a WebView with width 1024, height 768
    let mut webview = WebView::create(&context, 1024, 768)
        .expect("Failed to create WebView");

    // 4. Attach navigation delegate
    webview.set_navigation_delegate(Box::new(AppNavigationHandler));

    // 5. Navigate to a target URL
    webview.navigate("https://example.com");

    // 6. Execute JavaScript
    let js_result = webview.evaluate_javascript("document.title");
    println!("JS Result: {:?}", js_result);
}
```

---

## 4. Offscreen Rendering (OSR)

For game engines and headless renderers, `tulpar-embed` provides high-performance zero-copy offscreen pixel buffer readback:

```rust
// Render current frame to an offscreen RGBA pixel buffer
let mut pixel_buffer = vec![0u8; 1024 * 768 * 4];
webview.render_offscreen(&mut pixel_buffer, 1024, 768)
    .expect("OSR render failed");

// Forward pixel_buffer to your DirectX / Vulkan / Metal / OpenGL texture upload
```

---

## 5. Thread Safety and Panics

- **Panic Boundary:** The Rust API will never panic across foreign boundaries. All fallible operations return standard Rust `Result<T, EmbedError>`.
- **Thread Affinity:** UI-facing `WebView` operations must be dispatched from the designated UI coordinator thread. Networking, layout, and JavaScript execution run asynchronously on isolated worker threads.
