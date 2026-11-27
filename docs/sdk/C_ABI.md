# Tulpar Engine C-ABI Reference (`tulpar.h`)

Tulpar Engine provides a stable, opaque C-ABI for embedding into C, C++, C#, Python, Swift, Go, and other native environments. The header file is located at `crates/tulpar-embed/include/tulpar.h`.

---

## 1. Principles of the C-ABI

1. **Opaque Handles:** All internal engine types (`TulparEngine`, `BrowserContext`, `WebView`) are represented as opaque pointers. Internal Rust structs and layouts are never exposed to C.
2. **Strict Panic Catching:** No Rust panic can ever unwind across the FFI boundary (`catch_unwind` is enforced on every exported symbol).
3. **Explicit Memory Ownership:** Any memory allocated by Tulpar (strings, buffers, handles) must be freed using designated `tulpar_*_free()` or `tulpar_*_destroy()` functions.
4. **Standard Error Codes:** Every non-allocating API function returns an integer status code (`tulpar_result_t`), where `TULPAR_OK = 0`.

---

## 2. Types and Status Codes

```c
typedef enum {
    TULPAR_OK = 0,
    TULPAR_ERR_NULL_POINTER = -1,
    TULPAR_ERR_INVALID_PARAM = -2,
    TULPAR_ERR_INITIALIZATION_FAILED = -3,
    TULPAR_ERR_OUT_OF_MEMORY = -4,
    TULPAR_ERR_PANIC = -99
} tulpar_result_t;

typedef struct tulpar_engine_t tulpar_engine_t;
typedef struct tulpar_context_t tulpar_context_t;
typedef struct tulpar_webview_t tulpar_webview_t;
```

---

## 3. Core Functions

### Engine Lifecycle
```c
tulpar_result_t tulpar_engine_create(tulpar_engine_t** out_engine);
void tulpar_engine_destroy(tulpar_engine_t* engine);
```

### Context Lifecycle
```c
tulpar_result_t tulpar_context_create(
    tulpar_engine_t* engine, 
    bool is_incognito, 
    tulpar_context_t** out_context
);
void tulpar_context_destroy(tulpar_context_t* context);
```

### WebView Lifecycle & Navigation
```c
tulpar_result_t tulpar_webview_create(
    tulpar_context_t* context, 
    uint32_t width, 
    uint32_t height, 
    tulpar_webview_t** out_webview
);
void tulpar_webview_destroy(tulpar_webview_t* webview);

tulpar_result_t tulpar_webview_navigate(tulpar_webview_t* webview, const char* url);
```

### Offscreen Rendering (OSR)
```c
tulpar_result_t tulpar_webview_render_osr(
    tulpar_webview_t* webview,
    uint8_t* out_rgba_pixels,
    size_t buffer_len,
    uint32_t width,
    uint32_t height
);
```

---

## 4. Complete C Example

```c
#include "tulpar.h"
#include <stdio.h>
#include <stdlib.h>

int main(void) {
    tulpar_engine_t* engine = NULL;
    tulpar_context_t* context = NULL;
    tulpar_webview_t* webview = NULL;

    // 1. Create engine
    if (tulpar_engine_create(&engine) != TULPAR_OK) {
        fprintf(stderr, "Failed to create engine\n");
        return 1;
    }

    // 2. Create browser context
    tulpar_context_create(engine, false, &context);

    // 3. Create webview (800x600)
    tulpar_webview_create(context, 800, 600, &webview);

    // 4. Navigate
    tulpar_webview_navigate(webview, "https://example.com");

    // 5. Cleanup
    tulpar_webview_destroy(webview);
    tulpar_context_destroy(context);
    tulpar_engine_destroy(engine);

    printf("Tulpar embedded execution completed successfully.\n");
    return 0;
}
```
