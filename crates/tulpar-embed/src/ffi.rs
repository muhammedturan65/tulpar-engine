//! C-ABI implementation for Tulpar Engine Embeddable SDK.
//! Strictly conforms to include/tulpar.h and ADR-0014:
//! 1. All functions wrapped in catch_unwind (Zero-Panic across FFI).
//! 2. No Rust types cross the boundary; only C primitives and opaque handles.
//! 3. Explicit ownership and release contracts.

#![allow(
    non_camel_case_types,
    clippy::missing_safety_doc,
    clippy::manual_c_str_literals
)]

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};

use crate::{BrowserContext, NavigationDelegate, TulparEngine, WebView, TULPAR_ABI_VERSION};

pub const TULPAR_OK: i32 = 0;
pub const TULPAR_ERROR_INVALID_ARGUMENT: i32 = -1;
pub const TULPAR_ERROR_NULL_POINTER: i32 = -2;
pub const TULPAR_ERROR_NAVIGATION_FAILED: i32 = -3;
pub const TULPAR_ERROR_BUFFER_TOO_SMALL: i32 = -4;
pub const TULPAR_ERROR_PANIC: i32 = -99;

// Opaque struct definitions matching C header
#[repr(C)]
pub struct tulpar_engine_t {
    inner: TulparEngine,
}

#[repr(C)]
pub struct tulpar_context_t {
    inner: BrowserContext,
}

#[repr(C)]
pub struct tulpar_webview_t {
    inner: WebView,
}

// C callback function pointer types
pub type tulpar_on_navigate_start_fn = Option<
    unsafe extern "C" fn(
        view: *mut tulpar_webview_t,
        url: *const c_char,
        user_data: *mut std::ffi::c_void,
    ),
>;

pub type tulpar_on_navigate_complete_fn = Option<
    unsafe extern "C" fn(
        view: *mut tulpar_webview_t,
        url: *const c_char,
        success: bool,
        user_data: *mut std::ffi::c_void,
    ),
>;

pub type tulpar_on_title_change_fn = Option<
    unsafe extern "C" fn(
        view: *mut tulpar_webview_t,
        new_title: *const c_char,
        user_data: *mut std::ffi::c_void,
    ),
>;

pub type tulpar_on_render_frame_fn = Option<
    unsafe extern "C" fn(
        view: *mut tulpar_webview_t,
        width: u32,
        height: u32,
        user_data: *mut std::ffi::c_void,
    ),
>;

#[repr(C)]
pub struct tulpar_navigation_callbacks_t {
    pub user_data: *mut std::ffi::c_void,
    pub on_navigate_start: tulpar_on_navigate_start_fn,
    pub on_navigate_complete: tulpar_on_navigate_complete_fn,
    pub on_title_change: tulpar_on_title_change_fn,
    pub on_render_frame: tulpar_on_render_frame_fn,
}

struct CNavigationDelegateBridge {
    raw_view: *mut tulpar_webview_t,
    callbacks: tulpar_navigation_callbacks_t,
}

// SAFETY: Pointer is used only synchronously during engine callbacks on the main thread.
unsafe impl Send for CNavigationDelegateBridge {}

impl NavigationDelegate for CNavigationDelegateBridge {
    fn on_navigate_start(&mut self, url: &str) {
        if let Some(cb) = self.callbacks.on_navigate_start {
            if let Ok(c_url) = CString::new(url) {
                unsafe {
                    cb(self.raw_view, c_url.as_ptr(), self.callbacks.user_data);
                }
            }
        }
    }

    fn on_navigate_complete(&mut self, url: &str, success: bool) {
        if let Some(cb) = self.callbacks.on_navigate_complete {
            if let Ok(c_url) = CString::new(url) {
                unsafe {
                    cb(
                        self.raw_view,
                        c_url.as_ptr(),
                        success,
                        self.callbacks.user_data,
                    );
                }
            }
        }
    }

    fn on_title_change(&mut self, title: &str) {
        if let Some(cb) = self.callbacks.on_title_change {
            if let Ok(c_title) = CString::new(title) {
                unsafe {
                    cb(self.raw_view, c_title.as_ptr(), self.callbacks.user_data);
                }
            }
        }
    }

    fn on_render_frame(&mut self, width: u32, height: u32) {
        if let Some(cb) = self.callbacks.on_render_frame {
            unsafe {
                cb(self.raw_view, width, height, self.callbacks.user_data);
            }
        }
    }
}

/* ========================================================================= */
/* ABI Version and Error Reporting                                           */
/* ========================================================================= */

#[no_mangle]
pub extern "C" fn tulpar_get_abi_version() -> u32 {
    TULPAR_ABI_VERSION
}

#[no_mangle]
pub extern "C" fn tulpar_error_message(err_code: i32) -> *const c_char {
    match err_code {
        TULPAR_OK => b"Success\0".as_ptr() as *const c_char,
        TULPAR_ERROR_INVALID_ARGUMENT => b"Invalid argument\0".as_ptr() as *const c_char,
        TULPAR_ERROR_NULL_POINTER => b"Null pointer argument\0".as_ptr() as *const c_char,
        TULPAR_ERROR_NAVIGATION_FAILED => b"Navigation failed\0".as_ptr() as *const c_char,
        TULPAR_ERROR_BUFFER_TOO_SMALL => b"Buffer too small\0".as_ptr() as *const c_char,
        TULPAR_ERROR_PANIC => b"Internal panic caught\0".as_ptr() as *const c_char,
        _ => b"Unknown error\0".as_ptr() as *const c_char,
    }
}

#[no_mangle]
pub unsafe extern "C" fn tulpar_string_free(s: *mut c_char) {
    if !s.is_null() {
        let _ = CString::from_raw(s);
    }
}

/* ========================================================================= */
/* Engine and Context Lifecycle                                              */
/* ========================================================================= */

#[no_mangle]
pub unsafe extern "C" fn tulpar_engine_new(out_engine: *mut *mut tulpar_engine_t) -> i32 {
    let result = catch_unwind(AssertUnwindSafe(|| {
        if out_engine.is_null() {
            return TULPAR_ERROR_NULL_POINTER;
        }

        let engine = Box::new(tulpar_engine_t {
            inner: TulparEngine::new(),
        });
        *out_engine = Box::into_raw(engine);
        TULPAR_OK
    }));

    result.unwrap_or(TULPAR_ERROR_PANIC)
}

#[no_mangle]
pub unsafe extern "C" fn tulpar_engine_destroy(engine: *mut tulpar_engine_t) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if !engine.is_null() {
            drop(Box::from_raw(engine));
        }
    }));
}

#[no_mangle]
pub unsafe extern "C" fn tulpar_context_new(
    engine: *mut tulpar_engine_t,
    out_context: *mut *mut tulpar_context_t,
) -> i32 {
    let result = catch_unwind(AssertUnwindSafe(|| {
        if engine.is_null() || out_context.is_null() {
            return TULPAR_ERROR_NULL_POINTER;
        }

        let ctx = Box::new(tulpar_context_t {
            inner: (*engine).inner.create_context(),
        });
        *out_context = Box::into_raw(ctx);
        TULPAR_OK
    }));

    result.unwrap_or(TULPAR_ERROR_PANIC)
}

#[no_mangle]
pub unsafe extern "C" fn tulpar_context_destroy(context: *mut tulpar_context_t) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if !context.is_null() {
            drop(Box::from_raw(context));
        }
    }));
}

/* ========================================================================= */
/* WebView and Offscreen Rendering                                           */
/* ========================================================================= */

#[no_mangle]
pub unsafe extern "C" fn tulpar_webview_new(
    context: *mut tulpar_context_t,
    width: u32,
    height: u32,
    out_view: *mut *mut tulpar_webview_t,
) -> i32 {
    let result = catch_unwind(AssertUnwindSafe(|| {
        if context.is_null() || out_view.is_null() {
            return TULPAR_ERROR_NULL_POINTER;
        }

        let view = Box::new(tulpar_webview_t {
            inner: (*context).inner.create_webview(width, height),
        });
        *out_view = Box::into_raw(view);
        TULPAR_OK
    }));

    result.unwrap_or(TULPAR_ERROR_PANIC)
}

#[no_mangle]
pub unsafe extern "C" fn tulpar_webview_destroy(view: *mut tulpar_webview_t) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if !view.is_null() {
            drop(Box::from_raw(view));
        }
    }));
}

#[no_mangle]
pub unsafe extern "C" fn tulpar_webview_resize(
    view: *mut tulpar_webview_t,
    width: u32,
    height: u32,
) -> i32 {
    let result = catch_unwind(AssertUnwindSafe(|| {
        if view.is_null() {
            return TULPAR_ERROR_NULL_POINTER;
        }

        (*view).inner.resize(width, height);
        TULPAR_OK
    }));

    result.unwrap_or(TULPAR_ERROR_PANIC)
}

#[no_mangle]
pub unsafe extern "C" fn tulpar_webview_load_html(
    view: *mut tulpar_webview_t,
    html: *const c_char,
    base_url: *const c_char,
) -> i32 {
    let result = catch_unwind(AssertUnwindSafe(|| {
        if view.is_null() || html.is_null() {
            return TULPAR_ERROR_NULL_POINTER;
        }

        let html_str = match CStr::from_ptr(html).to_str() {
            Ok(s) => s,
            Err(_) => return TULPAR_ERROR_INVALID_ARGUMENT,
        };

        let base_url_str = if !base_url.is_null() {
            CStr::from_ptr(base_url).to_str().ok()
        } else {
            None
        };

        match (*view).inner.load_html(html_str, base_url_str) {
            Ok(()) => TULPAR_OK,
            Err(_) => TULPAR_ERROR_NAVIGATION_FAILED,
        }
    }));

    result.unwrap_or(TULPAR_ERROR_PANIC)
}

#[no_mangle]
pub unsafe extern "C" fn tulpar_webview_get_title(
    view: *mut tulpar_webview_t,
    out_title: *mut *mut c_char,
) -> i32 {
    let result = catch_unwind(AssertUnwindSafe(|| {
        if view.is_null() || out_title.is_null() {
            return TULPAR_ERROR_NULL_POINTER;
        }

        let title = (*view).inner.title();
        match CString::new(title) {
            Ok(cs) => {
                *out_title = cs.into_raw();
                TULPAR_OK
            }
            Err(_) => TULPAR_ERROR_INVALID_ARGUMENT,
        }
    }));

    result.unwrap_or(TULPAR_ERROR_PANIC)
}

#[no_mangle]
pub unsafe extern "C" fn tulpar_webview_render_to_buffer(
    view: *mut tulpar_webview_t,
    dst_buffer: *mut u8,
    buffer_len: usize,
    stride: usize,
    out_width: *mut u32,
    out_height: *mut u32,
) -> i32 {
    let result = catch_unwind(AssertUnwindSafe(|| {
        if view.is_null() || dst_buffer.is_null() {
            return TULPAR_ERROR_NULL_POINTER;
        }

        let slice = std::slice::from_raw_parts_mut(dst_buffer, buffer_len);
        match (*view).inner.render_to_buffer(slice, stride) {
            Ok((w, h)) => {
                if !out_width.is_null() {
                    *out_width = w;
                }
                if !out_height.is_null() {
                    *out_height = h;
                }
                TULPAR_OK
            }
            Err(crate::EmbedError::BufferTooSmall { .. }) => TULPAR_ERROR_BUFFER_TOO_SMALL,
            Err(_) => TULPAR_ERROR_INVALID_ARGUMENT,
        }
    }));

    result.unwrap_or(TULPAR_ERROR_PANIC)
}

#[no_mangle]
pub unsafe extern "C" fn tulpar_webview_set_navigation_callbacks(
    view: *mut tulpar_webview_t,
    callbacks: *const tulpar_navigation_callbacks_t,
) -> i32 {
    let result = catch_unwind(AssertUnwindSafe(|| {
        if view.is_null() || callbacks.is_null() {
            return TULPAR_ERROR_NULL_POINTER;
        }

        let bridge = CNavigationDelegateBridge {
            raw_view: view,
            callbacks: tulpar_navigation_callbacks_t {
                user_data: (*callbacks).user_data,
                on_navigate_start: (*callbacks).on_navigate_start,
                on_navigate_complete: (*callbacks).on_navigate_complete,
                on_title_change: (*callbacks).on_title_change,
                on_render_frame: (*callbacks).on_render_frame,
            },
        };

        (*view).inner.set_delegate(Box::new(bridge));
        TULPAR_OK
    }));

    result.unwrap_or(TULPAR_ERROR_PANIC)
}
