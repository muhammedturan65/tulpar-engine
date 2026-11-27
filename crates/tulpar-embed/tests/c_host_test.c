/*
 * Tulpar Engine Embeddable SDK — External C Host Program (V2.1 Gate 4).
 * Compiled and executed with native MinGW GCC.
 */

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "../include/tulpar.h"

int main(void) {
    printf("[C Host] Initializing Tulpar Engine C-ABI test...\n");

    // 1. Check ABI Version
    uint32_t abi_version = tulpar_get_abi_version();
    printf("[C Host] ABI Version: %u\n", abi_version);
    if (abi_version != TULPAR_ABI_VERSION) {
        fprintf(stderr, "FATAL: ABI Version mismatch! Expected %u, got %u\n", TULPAR_ABI_VERSION, abi_version);
        return 1;
    }

    // 2. Initialize Engine
    tulpar_engine_t* engine = NULL;
    int32_t res = tulpar_engine_new(&engine);
    if (res != TULPAR_OK || engine == NULL) {
        fprintf(stderr, "FATAL: tulpar_engine_new failed: %s (%d)\n", tulpar_error_message(res), res);
        return 2;
    }
    printf("[C Host] Engine created successfully.\n");

    // 3. Create Browser Context
    tulpar_context_t* context = NULL;
    res = tulpar_context_new(engine, &context);
    if (res != TULPAR_OK || context == NULL) {
        fprintf(stderr, "FATAL: tulpar_context_new failed: %s (%d)\n", tulpar_error_message(res), res);
        tulpar_engine_destroy(engine);
        return 3;
    }
    printf("[C Host] Context created successfully.\n");

    // 4. Create WebView (Offscreen 400x300)
    tulpar_webview_t* view = NULL;
    res = tulpar_webview_new(context, 400, 300, &view);
    if (res != TULPAR_OK || view == NULL) {
        fprintf(stderr, "FATAL: tulpar_webview_new failed: %s (%d)\n", tulpar_error_message(res), res);
        tulpar_context_destroy(context);
        tulpar_engine_destroy(engine);
        return 4;
    }
    printf("[C Host] WebView created (400x300).\n");

    // 5. Load HTML page
    const char* html_content = 
        "<!DOCTYPE html>"
        "<html>"
        "<head><title>Tulpar C-ABI Live Host</title></head>"
        "<body style='background-color: rgb(255, 0, 0);'>"
        "<h1>Rendered via Tulpar C-ABI</h1>"
        "</body>"
        "</html>";

    res = tulpar_webview_load_html(view, html_content, "https://tulpar.host.test/");
    if (res != TULPAR_OK) {
        fprintf(stderr, "FATAL: tulpar_webview_load_html failed: %s (%d)\n", tulpar_error_message(res), res);
        tulpar_webview_destroy(view);
        tulpar_context_destroy(context);
        tulpar_engine_destroy(engine);
        return 5;
    }
    printf("[C Host] HTML document loaded.\n");

    // 6. Query Title
    char* title = NULL;
    res = tulpar_webview_get_title(view, &title);
    if (res != TULPAR_OK || title == NULL) {
        fprintf(stderr, "FATAL: tulpar_webview_get_title failed: %s (%d)\n", tulpar_error_message(res), res);
        tulpar_webview_destroy(view);
        tulpar_context_destroy(context);
        tulpar_engine_destroy(engine);
        return 6;
    }
    printf("[C Host] Document title: '%s'\n", title);
    if (strcmp(title, "Tulpar C-ABI Live Host") != 0) {
        fprintf(stderr, "FATAL: Title mismatch! Got '%s'\n", title);
        tulpar_string_free(title);
        tulpar_webview_destroy(view);
        tulpar_context_destroy(context);
        tulpar_engine_destroy(engine);
        return 7;
    }
    tulpar_string_free(title);

    // 7. Render Offscreen Frame (OSR) to Buffer
    size_t buffer_len = 400 * 300 * 4;
    uint8_t* frame_buffer = (uint8_t*)malloc(buffer_len);
    if (!frame_buffer) {
        fprintf(stderr, "FATAL: Out of memory allocating frame buffer\n");
        tulpar_webview_destroy(view);
        tulpar_context_destroy(context);
        tulpar_engine_destroy(engine);
        return 8;
    }
    memset(frame_buffer, 0, buffer_len);

    uint32_t out_w = 0, out_h = 0;
    res = tulpar_webview_render_to_buffer(view, frame_buffer, buffer_len, 400 * 4, &out_w, &out_h);
    if (res != TULPAR_OK) {
        fprintf(stderr, "FATAL: tulpar_webview_render_to_buffer failed: %s (%d)\n", tulpar_error_message(res), res);
        free(frame_buffer);
        tulpar_webview_destroy(view);
        tulpar_context_destroy(context);
        tulpar_engine_destroy(engine);
        return 9;
    }
    printf("[C Host] Rendered frame dimensions: %ux%u (buffer bytes: %zu)\n", out_w, out_h, buffer_len);
    if (out_w != 400 || out_h != 300) {
        fprintf(stderr, "FATAL: Dimension mismatch! Expected 400x300, got %ux%u\n", out_w, out_h);
        free(frame_buffer);
        tulpar_webview_destroy(view);
        tulpar_context_destroy(context);
        tulpar_engine_destroy(engine);
        return 10;
    }
    free(frame_buffer);

    // 8. Graceful Shutdown & Release
    tulpar_webview_destroy(view);
    tulpar_context_destroy(context);
    tulpar_engine_destroy(engine);

    printf("[C Host] All resources released cleanly. Test PASSED.\n");
    return 0;
}
