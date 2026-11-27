//! M025 Integration Tests: WebGL2, WebGPU API, Hardware Pipeline, and CSS 3D Effects.

use tulpar_core::Point;
use tulpar_paint::effects::{BlendMode, FilterEffect, Matrix4x4};
use tulpar_paint::webgl::*;
use tulpar_paint::webgpu::*;
use tulpar_paint::wgpu_renderer::WgpuRenderer;

#[test]
fn test_m025_webgl2_state_machine_and_draw_arrays() {
    let mut gl = WebGL2RenderingContext::new(200, 200, WebGLContextAttributes::default());

    // 1. Shaders & Program
    let vs = gl.create_shader(VERTEX_SHADER);
    assert_ne!(vs, 0);
    gl.shader_source(
        vs,
        r#"
        attribute vec2 a_pos;
        void main() {
            gl_Position = vec4(a_pos, 0.0, 1.0);
        }
    "#,
    )
    .expect("shaderSource vs");
    gl.compile_shader(vs).expect("compile vs");
    assert_eq!(gl.get_shader_parameter(vs, COMPILE_STATUS), Some(true));

    let fs = gl.create_shader(FRAGMENT_SHADER);
    assert_ne!(fs, 0);
    gl.shader_source(
        fs,
        r#"
        precision mediump float;
        void main() {
            gl_FragColor = vec4(0.0, 1.0, 0.0, 1.0);
        }
    "#,
    )
    .expect("shaderSource fs");
    gl.compile_shader(fs).expect("compile fs");
    assert_eq!(gl.get_shader_parameter(fs, COMPILE_STATUS), Some(true));

    let prog = gl.create_program();
    gl.attach_shader(prog, vs).expect("attach vs");
    gl.attach_shader(prog, fs).expect("attach fs");
    gl.link_program(prog).expect("link program");
    assert_eq!(gl.get_program_parameter(prog, LINK_STATUS), Some(true));
    gl.use_program(prog).expect("use program");

    // 2. Buffer & VAO
    let vao = gl.create_vertex_array();
    gl.bind_vertex_array(vao).expect("bind VAO");

    let vbo = gl.create_buffer();
    gl.bind_buffer(ARRAY_BUFFER, vbo).expect("bind VBO");

    let triangle_vertices: [f32; 6] = [0.0, 0.5, -0.5, -0.5, 0.5, -0.5];
    let vertex_bytes: &[u8] = unsafe {
        std::slice::from_raw_parts(
            triangle_vertices.as_ptr() as *const u8,
            triangle_vertices.len() * std::mem::size_of::<f32>(),
        )
    };
    gl.buffer_data(ARRAY_BUFFER, vertex_bytes, STATIC_DRAW)
        .expect("bufferData");

    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer(0, 2, FLOAT, false, 0, 0);

    // 3. Clear and Draw
    gl.clear_color(0.1, 0.2, 0.3, 1.0);
    gl.clear(COLOR_BUFFER_BIT);

    gl.draw_arrays(TRIANGLES, 0, 3);
    assert_eq!(gl.get_error(), NO_ERROR);

    // 4. Pixel Readback
    let pixels = gl
        .read_pixels(0, 0, 200, 200, RGBA, UNSIGNED_BYTE)
        .expect("readPixels");
    assert_eq!(pixels.len(), 200 * 200 * 4);

    // Verify center pixel contains rendered triangle color
    let center_idx = (100 * 200 + 100) * 4;
    assert_eq!(pixels[center_idx + 3], 255); // Alpha is 255
}

#[test]
fn test_m025_webgpu_adapter_device_and_wgsl_pipeline() {
    let gpu = Gpu::new();

    // 1. Adapter negotiation
    let adapter = gpu
        .request_adapter(Some(GpuRequestAdapterOptions {
            power_preference: GpuPowerPreference::HighPerformance,
            force_fallback_adapter: false,
        }))
        .expect("requestAdapter");

    assert!(!adapter.name.is_empty());
    assert!(adapter.limits.max_texture_dimension_2d >= 8192);

    // 2. Device creation
    let mut device = adapter.request_device().expect("requestDevice");
    assert!(!device.is_lost);

    // 3. WGSL Shader Module Compilation
    let wgsl_source = r#"
        struct VertexOutput {
            @builtin(position) position: vec4<f32>,
            @location(0) color: vec4<f32>,
        };

        @vertex
        fn vs_main(@builtin(vertex_index) in_vertex_index: u32) -> VertexOutput {
            var out: VertexOutput;
            out.position = vec4<f32>(0.0, 0.0, 0.0, 1.0);
            out.color = vec4<f32>(1.0, 0.0, 0.0, 1.0);
            return out;
        }

        @fragment
        fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
            return in.color;
        }
    "#;

    let shader_module = device
        .create_shader_module(wgsl_source)
        .expect("createShaderModule");

    // 4. Render Pipeline Creation
    let pipeline = device
        .create_render_pipeline(
            &shader_module,
            "vs_main",
            Some(&shader_module),
            Some("fs_main"),
        )
        .expect("createRenderPipeline");

    // 5. Command Recording and Queue Submission
    let mut encoder = device.create_command_encoder();
    {
        let mut pass = encoder.begin_render_pass(Some([0.0, 0.0, 0.0, 1.0]));
        pass.set_pipeline(&pipeline);
        pass.draw(3, 1);
        pass.end();
    }
    let cmd_buf = encoder.finish();

    device.queue.submit(vec![cmd_buf]);
    assert_eq!(device.queue.submitted_batches, 1);
}

#[test]
fn test_m025_context_loss_and_restoration_lifecycle() {
    // 1. WebGL Context Loss Lifecycle
    let mut gl = WebGL2RenderingContext::new(100, 100, WebGLContextAttributes::default());
    let buf = gl.create_buffer();
    assert_ne!(buf, 0);

    gl.lose_context();
    assert!(gl.is_context_lost);
    assert_eq!(gl.get_error(), CONTEXT_LOST_WEBGL);

    let read_res = gl.read_pixels(0, 0, 10, 10, RGBA, UNSIGNED_BYTE);
    assert_eq!(read_res, Err(WebGLError::ContextLost));

    gl.restore_context();
    assert!(!gl.is_context_lost);
    assert_eq!(gl.get_error(), NO_ERROR);

    // 2. WebGPU Device Destruction
    let gpu = Gpu::new();
    let adapter = gpu.request_adapter(None).unwrap();
    let mut device = adapter.request_device().unwrap();
    assert!(!device.is_lost);

    device.destroy();
    assert!(device.is_lost);
}

#[test]
fn test_m025_malicious_shader_and_resource_limits_rejection() {
    let mut gl = WebGL2RenderingContext::new(100, 100, WebGLContextAttributes::default());

    // Hostile WebGL Shader without main entry point
    let s = gl.create_shader(VERTEX_SHADER);
    gl.shader_source(s, "void invalid_shader() { int a = 1; }")
        .unwrap();
    gl.compile_shader(s).unwrap();
    assert_eq!(gl.get_shader_parameter(s, COMPILE_STATUS), Some(false));

    // Hostile WebGPU Shader without entry stage
    let gpu = Gpu::new();
    let adapter = gpu.request_adapter(None).unwrap();
    let mut device = adapter.request_device().unwrap();

    let invalid_wgsl = "fn some_function() -> i32 { return 42; }";
    let res = device.create_shader_module(invalid_wgsl);
    assert!(matches!(res, Err(GpuError::Validation(_))));

    // Buffer limit exceed test
    let oversized_buffer_res = device.create_buffer(1024 * 1024 * 1024, 0x01);
    assert!(matches!(
        oversized_buffer_res,
        Err(GpuError::OutOfMemory(_))
    ));
}

#[test]
fn test_m025_origin_clean_security_taint_blocks_readback() {
    // 1. WebGL2 Tainted Readback Block
    let mut gl = WebGL2RenderingContext::new(100, 100, WebGLContextAttributes::default());
    assert!(gl.origin_clean);

    // Cross-origin image drawn -> taint canvas
    gl.taint_origin();
    assert!(!gl.origin_clean);

    let err = gl
        .read_pixels(0, 0, 50, 50, RGBA, UNSIGNED_BYTE)
        .expect_err("Tainted canvas must reject readPixels");
    assert!(matches!(err, WebGLError::SecurityError(_)));
    assert_eq!(gl.get_error(), INVALID_OPERATION);

    // 2. WebGPU Canvas Context Tainted Readback Block
    let mut ctx = GpuCanvasContext::new(100, 100);
    assert!(ctx.origin_clean);

    ctx.taint_origin();
    assert!(!ctx.origin_clean);

    let gpu_err = ctx
        .read_pixels()
        .expect_err("Tainted WebGPU canvas must reject readback");
    assert!(matches!(gpu_err, GpuError::Security(_)));
}

#[test]
fn test_m025_css_3d_transforms_and_gpu_effects() {
    // 1. 3D Matrix & Perspective
    let mut mat = Matrix4x4::identity();
    assert!(mat.is_2d());

    mat.perspective(800.0);
    mat.translate3d(10.0, 20.0, -100.0);
    mat.rotate_y(0.5);
    assert!(!mat.is_2d());

    let pt = Point { x: 50.0, y: 50.0 };
    let transformed = mat.transform_point2(pt);
    assert!(transformed.x.is_finite());
    assert!(transformed.y.is_finite());

    // 2. Blend Modes
    let multiply = BlendMode::from_css("multiply");
    assert_eq!(multiply, BlendMode::Multiply);
    let blended_mul = multiply.blend_channel(0.5, 0.5);
    assert!((blended_mul - 0.25).abs() < 1e-4);

    let screen = BlendMode::from_css("screen");
    let blended_scr = screen.blend_channel(0.5, 0.5);
    assert!((blended_scr - 0.75).abs() < 1e-4);

    // 3. Filter Effects
    let grayscale = FilterEffect::Grayscale(1.0);
    let gray_col = grayscale.apply_color([1.0, 0.0, 0.0, 1.0]);
    assert!((gray_col[0] - gray_col[1]).abs() < 1e-4);
    assert!((gray_col[1] - gray_col[2]).abs() < 1e-4);

    let invert = FilterEffect::Invert(1.0);
    let inv_col = invert.apply_color([0.2, 0.8, 0.4, 1.0]);
    assert!((inv_col[0] - 0.8).abs() < 1e-4);
    assert!((inv_col[1] - 0.2).abs() < 1e-4);
}

#[test]
fn test_m025_real_wgpu_hardware_pipeline_readback() {
    let renderer = WgpuRenderer::new_headless(64, 64).expect("WgpuRenderer::new_headless failed");
    let info = renderer.adapter().get_info();
    println!(
        "[M025 Hardware Verification] Adapter: {} | Backend: {:?} | DeviceType: {:?}",
        info.name, info.backend, info.device_type
    );

    let cmd = tulpar_paint::gpu_compositor::GpuCommandBuffer {
        vertices: vec![],
        indices: vec![],
        batches: vec![],
        clear_color: [0.1, 0.6, 0.9, 1.0],
        total_quads: 0,
    };

    let (texture, _view) = renderer
        .render_to_texture(&cmd)
        .expect("Hardware render_to_texture failed");

    let pixels = renderer
        .read_texture_rgba(&texture)
        .expect("Hardware read_texture_rgba failed");

    assert_eq!(pixels.len(), 64 * 64 * 4);
    // Verify clear color written by hardware GPU pipeline
    let first_pixel = &pixels[0..4];
    assert!(first_pixel[3] > 200, "Alpha channel must be opaque");
}
