//! WPT and integration tests for Milestone M020 Embeddable SDK and C-ABI.
//! Strictly tests Rust embedding API, C-ABI FFI lifecycles, OSR pixel rasterization,
//! error contracts, and memory ownership release per ADR-0014 and include/tulpar.h.

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::ptr;

use tulpar_embed::ffi::*;
use tulpar_embed::{TulparEngine, TULPAR_ABI_VERSION};

#[test]
fn test_rust_embed_engine_and_context_lifecycle() {
    let engine = TulparEngine::new();
    assert_eq!(engine.version(), TULPAR_ABI_VERSION);

    let context = engine.create_context();
    let mut webview = context.create_webview(800, 600);
    assert_eq!(webview.width(), 800);
    assert_eq!(webview.height(), 600);

    // Load HTML
    let html = r#"
        <!DOCTYPE html>
        <html>
        <head><title>Embedded Title Test</title></head>
        <body>
            <h1>Tulpar Embedded SDK</h1>
            <p>Testing Rust native embedding interface.</p>
        </body>
        </html>
    "#;

    webview
        .load_html(html, Some("https://tulpar.local/"))
        .expect("Load HTML");
    assert_eq!(webview.title(), "Embedded Title Test");

    // Render to offscreen RGBA buffer
    let mut buffer = vec![0u8; 800 * 600 * 4];
    let (w, h) = webview
        .render_to_buffer(&mut buffer, 800 * 4)
        .expect("Render to buffer");
    assert_eq!(w, 800);
    assert_eq!(h, 600);

    // Verify buffer has non-zero pixel data (rendered white background with text)
    let non_zero_pixels = buffer.iter().any(|&b| b != 0);
    assert!(
        non_zero_pixels,
        "Offscreen buffer must contain rasterized pixels"
    );
}

#[test]
fn test_c_abi_version_and_error_messages() {
    let version = tulpar_get_abi_version();
    assert_eq!(version, TULPAR_ABI_VERSION);

    unsafe {
        let msg_ok = CStr::from_ptr(tulpar_error_message(TULPAR_OK))
            .to_str()
            .unwrap();
        assert_eq!(msg_ok, "Success");

        let msg_null = CStr::from_ptr(tulpar_error_message(TULPAR_ERROR_NULL_POINTER))
            .to_str()
            .unwrap();
        assert_eq!(msg_null, "Null pointer argument");

        let msg_buf = CStr::from_ptr(tulpar_error_message(TULPAR_ERROR_BUFFER_TOO_SMALL))
            .to_str()
            .unwrap();
        assert_eq!(msg_buf, "Buffer too small");

        let msg_panic = CStr::from_ptr(tulpar_error_message(TULPAR_ERROR_PANIC))
            .to_str()
            .unwrap();
        assert_eq!(msg_panic, "Internal panic caught");
    }
}

#[test]
fn test_c_abi_null_pointer_contracts() {
    unsafe {
        // Passing null pointer targets must cleanly return TULPAR_ERROR_NULL_POINTER without crashing
        assert_eq!(
            tulpar_engine_new(ptr::null_mut()),
            TULPAR_ERROR_NULL_POINTER
        );
        assert_eq!(
            tulpar_context_new(ptr::null_mut(), ptr::null_mut()),
            TULPAR_ERROR_NULL_POINTER
        );
        assert_eq!(
            tulpar_webview_new(ptr::null_mut(), 800, 600, ptr::null_mut()),
            TULPAR_ERROR_NULL_POINTER
        );
        assert_eq!(
            tulpar_webview_resize(ptr::null_mut(), 100, 100),
            TULPAR_ERROR_NULL_POINTER
        );
        assert_eq!(
            tulpar_webview_load_html(ptr::null_mut(), ptr::null(), ptr::null()),
            TULPAR_ERROR_NULL_POINTER
        );
        assert_eq!(
            tulpar_webview_get_title(ptr::null_mut(), ptr::null_mut()),
            TULPAR_ERROR_NULL_POINTER
        );
        assert_eq!(
            tulpar_webview_render_to_buffer(
                ptr::null_mut(),
                ptr::null_mut(),
                0,
                0,
                ptr::null_mut(),
                ptr::null_mut()
            ),
            TULPAR_ERROR_NULL_POINTER
        );
        assert_eq!(
            tulpar_webview_set_navigation_callbacks(ptr::null_mut(), ptr::null()),
            TULPAR_ERROR_NULL_POINTER
        );

        // Freeing null pointer must be safe no-op
        tulpar_string_free(ptr::null_mut());
        tulpar_webview_destroy(ptr::null_mut());
        tulpar_context_destroy(ptr::null_mut());
        tulpar_engine_destroy(ptr::null_mut());
    }
}

// C-ABI Navigation callbacks tracker for testing
#[derive(Default)]
struct CallbackRecord {
    nav_started: bool,
    nav_completed: bool,
    title: String,
    frames_rendered: u32,
}

unsafe extern "C" fn on_nav_start(
    _view: *mut tulpar_webview_t,
    _url: *const c_char,
    user_data: *mut std::ffi::c_void,
) {
    let record = &mut *(user_data as *mut CallbackRecord);
    record.nav_started = true;
}

unsafe extern "C" fn on_nav_complete(
    _view: *mut tulpar_webview_t,
    _url: *const c_char,
    _success: bool,
    user_data: *mut std::ffi::c_void,
) {
    let record = &mut *(user_data as *mut CallbackRecord);
    record.nav_completed = true;
}

unsafe extern "C" fn on_title(
    _view: *mut tulpar_webview_t,
    title: *const c_char,
    user_data: *mut std::ffi::c_void,
) {
    let record = &mut *(user_data as *mut CallbackRecord);
    if !title.is_null() {
        record.title = CStr::from_ptr(title).to_string_lossy().into_owned();
    }
}

unsafe extern "C" fn on_render(
    _view: *mut tulpar_webview_t,
    _w: u32,
    _h: u32,
    user_data: *mut std::ffi::c_void,
) {
    let record = &mut *(user_data as *mut CallbackRecord);
    record.frames_rendered += 1;
}

#[test]
fn test_c_abi_full_lifecycle_and_osr_render() {
    unsafe {
        // 1. Create Engine
        let mut engine: *mut tulpar_engine_t = ptr::null_mut();
        let res = tulpar_engine_new(&mut engine);
        assert_eq!(res, TULPAR_OK);
        assert!(!engine.is_null());

        // 2. Create Context
        let mut context: *mut tulpar_context_t = ptr::null_mut();
        let res = tulpar_context_new(engine, &mut context);
        assert_eq!(res, TULPAR_OK);
        assert!(!context.is_null());

        // 3. Create WebView
        let mut view: *mut tulpar_webview_t = ptr::null_mut();
        let res = tulpar_webview_new(context, 400, 300, &mut view);
        assert_eq!(res, TULPAR_OK);
        assert!(!view.is_null());

        // 4. Set Navigation callbacks
        let mut record = CallbackRecord::default();
        let callbacks = tulpar_navigation_callbacks_t {
            user_data: &mut record as *mut CallbackRecord as *mut std::ffi::c_void,
            on_navigate_start: Some(on_nav_start),
            on_navigate_complete: Some(on_nav_complete),
            on_title_change: Some(on_title),
            on_render_frame: Some(on_render),
        };
        let res = tulpar_webview_set_navigation_callbacks(view, &callbacks);
        assert_eq!(res, TULPAR_OK);

        // 5. Load HTML
        let html_c = CString::new(
            r#"
            <!DOCTYPE html>
            <html>
            <head><title>Host App Window</title></head>
            <body>
                <h1>Native Host Application</h1>
                <p>Rendered offscreen inside Tulpar Engine.</p>
            </body>
            </html>
        "#,
        )
        .unwrap();

        let base_c = CString::new("https://app.tulpar/").unwrap();
        let res = tulpar_webview_load_html(view, html_c.as_ptr(), base_c.as_ptr());
        assert_eq!(res, TULPAR_OK);

        // Verify callbacks were dispatched
        assert!(record.nav_started);
        assert!(record.nav_completed);
        assert_eq!(record.title, "Host App Window");
        assert!(record.frames_rendered >= 1);

        // 6. Get Title via C-ABI
        let mut title_ptr: *mut c_char = ptr::null_mut();
        let res = tulpar_webview_get_title(view, &mut title_ptr);
        assert_eq!(res, TULPAR_OK);
        assert!(!title_ptr.is_null());
        let title_str = CStr::from_ptr(title_ptr).to_str().unwrap();
        assert_eq!(title_str, "Host App Window");
        // Must free string using tulpar_string_free per contract
        tulpar_string_free(title_ptr);

        // 7. Render to Offscreen Buffer
        let mut dst_buffer = vec![0u8; 400 * 300 * 4];
        let mut out_w = 0u32;
        let mut out_h = 0u32;
        let res = tulpar_webview_render_to_buffer(
            view,
            dst_buffer.as_mut_ptr(),
            dst_buffer.len(),
            400 * 4,
            &mut out_w,
            &mut out_h,
        );
        assert_eq!(res, TULPAR_OK);
        assert_eq!(out_w, 400);
        assert_eq!(out_h, 300);

        // Verify pixel buffer contains non-zero data
        assert!(dst_buffer.iter().any(|&b| b != 0));

        // 8. Test buffer too small rejection
        let mut small_buffer = vec![0u8; 100];
        let res_small = tulpar_webview_render_to_buffer(
            view,
            small_buffer.as_mut_ptr(),
            small_buffer.len(),
            400 * 4,
            &mut out_w,
            &mut out_h,
        );
        assert_eq!(res_small, TULPAR_ERROR_BUFFER_TOO_SMALL);

        // 9. Resize WebView
        let res_resize = tulpar_webview_resize(view, 640, 480);
        assert_eq!(res_resize, TULPAR_OK);

        // 10. Clean up instances
        tulpar_webview_destroy(view);
        tulpar_context_destroy(context);
        tulpar_engine_destroy(engine);
    }
}
