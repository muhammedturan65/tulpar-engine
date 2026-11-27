/*
 * Tulpar Engine Embeddable SDK — C-ABI Header (tulpar.h)
 * Conforms to Milestone M020 & V2.1 Gate 4.
 *
 * All functions are guaranteed zero-panic across FFI boundary.
 * Caller owns memory allocated by tulpar_*_new and must release via matching tulpar_*_destroy.
 * Strings returned via out pointers must be released via tulpar_string_free.
 */

#ifndef TULPAR_H
#define TULPAR_H

#include <stddef.h>
#include <stdint.h>
#include <stdbool.h>

#ifdef __cplusplus
extern "C" {
#endif

/* ========================================================================= */
/* ABI Version and Status Codes                                              */
/* ========================================================================= */

#define TULPAR_ABI_VERSION 0x00020000

#define TULPAR_OK                          0
#define TULPAR_ERROR_INVALID_ARGUMENT     -1
#define TULPAR_ERROR_NULL_POINTER         -2
#define TULPAR_ERROR_NAVIGATION_FAILED    -3
#define TULPAR_ERROR_BUFFER_TOO_SMALL     -4
#define TULPAR_ERROR_PANIC               -99

/* ========================================================================= */
/* Opaque Handle Types                                                       */
/* ========================================================================= */

typedef struct tulpar_engine_t tulpar_engine_t;
typedef struct tulpar_context_t tulpar_context_t;
typedef struct tulpar_webview_t tulpar_webview_t;

/* ========================================================================= */
/* Callback Signatures & Navigation Struct                                   */
/* ========================================================================= */

typedef void (*tulpar_on_navigate_start_fn)(
    tulpar_webview_t* view,
    const char* url,
    void* user_data
);

typedef void (*tulpar_on_navigate_complete_fn)(
    tulpar_webview_t* view,
    const char* url,
    bool success,
    void* user_data
);

typedef void (*tulpar_on_title_change_fn)(
    tulpar_webview_t* view,
    const char* new_title,
    void* user_data
);

typedef void (*tulpar_on_render_frame_fn)(
    tulpar_webview_t* view,
    uint32_t width,
    uint32_t height,
    void* user_data
);

typedef struct tulpar_navigation_callbacks_t {
    void* user_data;
    tulpar_on_navigate_start_fn on_navigate_start;
    tulpar_on_navigate_complete_fn on_navigate_complete;
    tulpar_on_title_change_fn on_title_change;
    tulpar_on_render_frame_fn on_render_frame;
} tulpar_navigation_callbacks_t;

/* ========================================================================= */
/* Library Version and Utility Functions                                     */
/* ========================================================================= */

uint32_t tulpar_get_abi_version(void);
const char* tulpar_error_message(int32_t err_code);
void tulpar_string_free(char* s);

/* ========================================================================= */
/* Engine and Context Lifecycle                                              */
/* ========================================================================= */

int32_t tulpar_engine_new(tulpar_engine_t** out_engine);
void tulpar_engine_destroy(tulpar_engine_t* engine);

int32_t tulpar_context_new(tulpar_engine_t* engine, tulpar_context_t** out_context);
void tulpar_context_destroy(tulpar_context_t* context);

/* ========================================================================= */
/* WebView Management and Offscreen Rendering                                */
/* ========================================================================= */

int32_t tulpar_webview_new(
    tulpar_context_t* context,
    uint32_t width,
    uint32_t height,
    tulpar_webview_t** out_view
);

void tulpar_webview_destroy(tulpar_webview_t* view);

int32_t tulpar_webview_resize(
    tulpar_webview_t* view,
    uint32_t width,
    uint32_t height
);

int32_t tulpar_webview_load_html(
    tulpar_webview_t* view,
    const char* html,
    const char* base_url
);

int32_t tulpar_webview_get_title(
    tulpar_webview_t* view,
    char** out_title
);

int32_t tulpar_webview_render_to_buffer(
    tulpar_webview_t* view,
    uint8_t* dst_buffer,
    size_t buffer_len,
    size_t stride,
    uint32_t* out_width,
    uint32_t* out_height
);

int32_t tulpar_webview_set_navigation_callbacks(
    tulpar_webview_t* view,
    const tulpar_navigation_callbacks_t* callbacks
);

#ifdef __cplusplus
}
#endif

#endif /* TULPAR_H */
