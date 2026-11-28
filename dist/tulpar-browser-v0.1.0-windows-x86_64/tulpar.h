/**
 * @file tulpar.h
 * @brief Stable C-ABI header for the Tulpar Browser Engine (M020).
 *
 * Provides opaque handles, offscreen rendering (OSR), navigation delegates,
 * and memory lifetime contracts.
 * Strictly adheres to ADR-0014:
 * 1. No Rust types cross the FFI boundary.
 * 2. Zero-panic guarantee (all panics caught at the boundary).
 * 3. Explicit ownership and release functions.
 */

#ifndef TULPAR_H
#define TULPAR_H

#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>

#ifdef __cplusplus
extern "C" {
#endif

/**
 * @brief Current C-ABI Version (v2.0.0 represented as 0x00020000).
 */
#define TULPAR_ABI_VERSION 0x00020000

/* ========================================================================= */
/* Status and Error Codes                                                    */
/* ========================================================================= */

typedef enum tulpar_status {
    TULPAR_OK = 0,
    TULPAR_ERROR_INVALID_ARGUMENT = -1,
    TULPAR_ERROR_NULL_POINTER = -2,
    TULPAR_ERROR_NAVIGATION_FAILED = -3,
    TULPAR_ERROR_BUFFER_TOO_SMALL = -4,
    TULPAR_ERROR_PANIC = -99
} tulpar_status_t;

/* ========================================================================= */
/* Opaque Type Handles                                                       */
/* ========================================================================= */

typedef struct tulpar_engine tulpar_engine_t;
typedef struct tulpar_context tulpar_context_t;
typedef struct tulpar_webview tulpar_webview_t;

/* ========================================================================= */
/* Navigation Delegate Callbacks                                             */
/* ========================================================================= */

typedef void (*tulpar_on_navigate_start_fn)(tulpar_webview_t* view, const char* url, void* user_data);
typedef void (*tulpar_on_navigate_complete_fn)(tulpar_webview_t* view, const char* url, bool success, void* user_data);
typedef void (*tulpar_on_title_change_fn)(tulpar_webview_t* view, const char* new_title, void* user_data);
typedef void (*tulpar_on_render_frame_fn)(tulpar_webview_t* view, uint32_t width, uint32_t height, void* user_data);

typedef struct tulpar_navigation_callbacks {
    void* user_data;
    tulpar_on_navigate_start_fn on_navigate_start;
    tulpar_on_navigate_complete_fn on_navigate_complete;
    tulpar_on_title_change_fn on_title_change;
    tulpar_on_render_frame_fn on_render_frame;
} tulpar_navigation_callbacks_t;

/* ========================================================================= */
/* ABI Version and Error Reporting                                           */
/* ========================================================================= */

/**
 * @brief Returns the compiled ABI version integer.
 */
uint32_t tulpar_get_abi_version(void);

/**
 * @brief Returns a static descriptive string for an error code.
 */
const char* tulpar_error_message(int32_t err_code);

/**
 * @brief Frees a string allocated by the Tulpar SDK.
 */
void tulpar_string_free(char* s);

/* ========================================================================= */
/* Engine and Context Lifecycle                                              */
/* ========================================================================= */

/**
 * @brief Initializes a new root Tulpar Engine instance.
 */
int32_t tulpar_engine_new(tulpar_engine_t** out_engine);

/**
 * @brief Destroys and cleans up a Tulpar Engine instance.
 */
void tulpar_engine_destroy(tulpar_engine_t* engine);

/**
 * @brief Creates an isolated browser session context with its own storage and cookies.
 */
int32_t tulpar_context_new(tulpar_engine_t* engine, tulpar_context_t** out_context);

/**
 * @brief Destroys a browser session context.
 */
void tulpar_context_destroy(tulpar_context_t* context);

/* ========================================================================= */
/* WebView and Offscreen Rendering (OSR)                                     */
/* ========================================================================= */

/**
 * @brief Creates a new WebView instance for offscreen rendering.
 */
int32_t tulpar_webview_new(
    tulpar_context_t* context,
    uint32_t width,
    uint32_t height,
    tulpar_webview_t** out_view
);

/**
 * @brief Destroys a WebView instance and frees its surface buffers.
 */
void tulpar_webview_destroy(tulpar_webview_t* view);

/**
 * @brief Resizes the WebView viewport and re-allocates offscreen rendering surfaces.
 */
int32_t tulpar_webview_resize(tulpar_webview_t* view, uint32_t width, uint32_t height);

/**
 * @brief Loads an HTML string into the WebView and triggers DOM construction & layout.
 */
int32_t tulpar_webview_load_html(
    tulpar_webview_t* view,
    const char* html,
    const char* base_url
);

/**
 * @brief Retrieves the current document title. The caller MUST free `*out_title` using `tulpar_string_free`.
 */
int32_t tulpar_webview_get_title(tulpar_webview_t* view, char** out_title);

/**
 * @brief Renders the current layout into an offscreen 32-bit RGBA pixel buffer.
 */
int32_t tulpar_webview_render_to_buffer(
    tulpar_webview_t* view,
    uint8_t* dst_buffer,
    size_t buffer_len,
    size_t stride,
    uint32_t* out_width,
    uint32_t* out_height
);

/**
 * @brief Registers host navigation and render frame callbacks on the WebView.
 */
int32_t tulpar_webview_set_navigation_callbacks(
    tulpar_webview_t* view,
    const tulpar_navigation_callbacks_t* callbacks
);

#ifdef __cplusplus
}
#endif

#endif /* TULPAR_H */
