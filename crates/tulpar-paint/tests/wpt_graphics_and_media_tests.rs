use tulpar_paint::{
    decode_image, linear_to_srgb, sniff_image_format, srgb_to_linear, AccessibleImageDescriptor,
    AccessibleMediaControlDescriptor, CanvasRenderingContext2D, CodecLicensingTier, ColorSpace,
    DeviceLostReason, GpuBackendType, GpuDeviceManager, HighDpiManager, ImageDecodeError,
    ImageFormat, ImageFormatMatrix, ImageSecurityLimits, MediaCodecMatrix, MediaContainerFormat,
    MediaElement, SvgDocument, SvgSecurityPolicy, SvgSecurityViolation,
};
use tulpar_style::Color;

#[test]
fn test_image_format_matrix_and_sniffing() {
    let matrix = ImageFormatMatrix::entries();
    assert!(
        matrix.len() >= 6,
        "Expected at least 6 image formats documented in matrix"
    );

    let png_entry = matrix
        .iter()
        .find(|e| e.format == ImageFormat::Png)
        .unwrap();
    assert!(png_entry.supports_alpha);
    assert_eq!(png_entry.mime_type, "image/png");

    let bmp_entry = matrix
        .iter()
        .find(|e| e.format == ImageFormat::Bmp)
        .unwrap();
    assert_eq!(bmp_entry.mime_type, "image/bmp");

    // Magic bytes sniffing
    assert_eq!(
        sniff_image_format(b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR"),
        ImageFormat::Png
    );
    assert_eq!(
        sniff_image_format(b"\xff\xd8\xff\xe0\x00\x10JFIF"),
        ImageFormat::Jpeg
    );
    assert_eq!(
        sniff_image_format(b"GIF89a\x01\x00\x01\x00"),
        ImageFormat::Gif
    );
    assert_eq!(
        sniff_image_format(b"RIFF\x20\x00\x00\x00WEBPVP8 "),
        ImageFormat::WebP
    );
    assert_eq!(
        sniff_image_format(b"BM\x36\x00\x00\x00\x00\x00"),
        ImageFormat::Bmp
    );
    assert_eq!(sniff_image_format(b"P6\n2 2\n255\n"), ImageFormat::Ppm);
    assert_eq!(
        sniff_image_format(b"<svg width=\"100\" height=\"100\"></svg>"),
        ImageFormat::Svg
    );
    assert_eq!(
        sniff_image_format(b"RANDOM_UNKNOWN_BYTES"),
        ImageFormat::Unknown
    );
}

#[test]
fn test_bmp_decoder_24bit_rgb_and_dimensions() {
    // Construct a valid minimal 2x2 24-bit BMP in memory
    // Header (14 bytes) + DIB Header (40 bytes) + Pixel Data (2x2 * 3 bytes + padding = 8 bytes per row)
    let mut bmp_data = Vec::new();
    // 1. BMP File Header
    bmp_data.extend_from_slice(b"BM");
    bmp_data.extend_from_slice(&(70u32).to_le_bytes()); // File size: 14 + 40 + 16 = 70 bytes
    bmp_data.extend_from_slice(&[0, 0, 0, 0]); // Reserved
    bmp_data.extend_from_slice(&(54u32).to_le_bytes()); // Pixel data offset: 54

    // 2. DIB Header (BITMAPINFOHEADER - 40 bytes)
    bmp_data.extend_from_slice(&(40u32).to_le_bytes()); // Header size
    bmp_data.extend_from_slice(&(2i32).to_le_bytes()); // Width: 2
    bmp_data.extend_from_slice(&(2i32).to_le_bytes()); // Height: 2 (bottom-up)
    bmp_data.extend_from_slice(&(1u16).to_le_bytes()); // Color planes: 1
    bmp_data.extend_from_slice(&(24u16).to_le_bytes()); // Bits per pixel: 24
    bmp_data.extend_from_slice(&(0u32).to_le_bytes()); // Compression: BI_RGB (0)
    bmp_data.extend_from_slice(&(16u32).to_le_bytes()); // Image size: 16 bytes
    bmp_data.extend_from_slice(&(2835u32).to_le_bytes()); // H-res
    bmp_data.extend_from_slice(&(2835u32).to_le_bytes()); // V-res
    bmp_data.extend_from_slice(&(0u32).to_le_bytes()); // Colors in palette
    bmp_data.extend_from_slice(&(0u32).to_le_bytes()); // Important colors

    // 3. Pixel data: Bottom-up 2 rows, each row has 2 pixels (BGR) + 2 bytes padding to align to 4 bytes
    // Bottom row (y=1): Pixel (0,1)=Red (BGR: 0, 0, 255), Pixel (1,1)=Green (BGR: 0, 255, 0) + 2 padding
    bmp_data.extend_from_slice(&[0, 0, 255, 0, 255, 0, 0, 0]);
    // Top row (y=0): Pixel (0,0)=Blue (BGR: 255, 0, 0), Pixel (1,0)=White (BGR: 255, 255, 255) + 2 padding
    bmp_data.extend_from_slice(&[255, 0, 0, 255, 255, 255, 0, 0]);

    let limits = ImageSecurityLimits::default();
    let surface = decode_image(&bmp_data, &limits).expect("BMP decoding must succeed");
    assert_eq!(surface.width, 2);
    assert_eq!(surface.height, 2);

    // Verify pixels decoded correctly
    assert_eq!(surface.get_pixel(0, 0), Some(Color::rgb(0, 0, 255))); // Blue (top row)
    assert_eq!(surface.get_pixel(1, 0), Some(Color::rgb(255, 255, 255))); // White (top row)
    assert_eq!(surface.get_pixel(0, 1), Some(Color::rgb(255, 0, 0))); // Red (bottom row)
    assert_eq!(surface.get_pixel(1, 1), Some(Color::rgb(0, 255, 0))); // Green (bottom row)
}

#[test]
fn test_ppm_decoder_p6_binary_and_p3_ascii() {
    let limits = ImageSecurityLimits::default();

    // 1. Binary P6
    let p6_data = b"P6\n# Minimal PPM\n2 2\n255\n\xff\x00\x00\x00\xff\x00\x00\x00\xff\xff\xff\x00";
    let surf_p6 = decode_image(p6_data, &limits).expect("P6 binary PPM must decode");
    assert_eq!(surf_p6.width, 2);
    assert_eq!(surf_p6.height, 2);
    assert_eq!(surf_p6.get_pixel(0, 0), Some(Color::rgb(255, 0, 0)));
    assert_eq!(surf_p6.get_pixel(1, 0), Some(Color::rgb(0, 255, 0)));
    assert_eq!(surf_p6.get_pixel(0, 1), Some(Color::rgb(0, 0, 255)));
    assert_eq!(surf_p6.get_pixel(1, 1), Some(Color::rgb(255, 255, 0)));

    // 2. ASCII P3
    let p3_data = b"P3\n# ASCII PPM\n1 1\n255\n128 64 32\n";
    let surf_p3 = decode_image(p3_data, &limits).expect("P3 ASCII PPM must decode");
    assert_eq!(surf_p3.width, 1);
    assert_eq!(surf_p3.height, 1);
    assert_eq!(surf_p3.get_pixel(0, 0), Some(Color::rgb(128, 64, 32)));
}

#[test]
fn test_decompression_bomb_and_memory_cap_rejection() {
    let limits = ImageSecurityLimits {
        max_width: 1000,
        max_height: 1000,
        max_decoded_bytes: 4 * 1024 * 1024, // 4 MB cap
        max_compression_ratio: 100,
    };

    // 1. Extreme dimension bomb (PPM header claiming 50,000 x 50,000)
    let huge_dim_ppm = b"P6\n50000 50000\n255\n";
    let res = decode_image(huge_dim_ppm, &limits);
    assert!(res.is_err());
    match res.unwrap_err() {
        ImageDecodeError::DimensionLimitExceeded { width, height, max } => {
            assert_eq!(width, 50000);
            assert_eq!(height, 50000);
            assert_eq!(max, 1000);
        }
        other => panic!("Expected DimensionLimitExceeded, got {:?}", other),
    }

    // 2. Memory cap exceeded (500x500x4 = 1MB OK, but 2000x2000x4 = 16MB > 4MB cap)
    let wide_limits = ImageSecurityLimits {
        max_width: 5000,
        max_height: 5000,
        max_decoded_bytes: 1024 * 1024, // 1 MB cap
        max_compression_ratio: 10000,
    };
    let oom_ppm = b"P6\n2000 2000\n255\n";
    let res_mem = decode_image(oom_ppm, &wide_limits);
    assert!(res_mem.is_err());
    match res_mem.unwrap_err() {
        ImageDecodeError::MemoryCapExceeded {
            requested_bytes,
            max_bytes,
        } => {
            assert_eq!(requested_bytes, 2000 * 2000 * 4);
            assert_eq!(max_bytes, 1024 * 1024);
        }
        other => panic!("Expected MemoryCapExceeded, got {:?}", other),
    }

    // 3. Decompression bomb ratio rejection (tiny file expanding massively)
    let ratio_limits = ImageSecurityLimits {
        max_width: 2000,
        max_height: 2000,
        max_decoded_bytes: 64 * 1024 * 1024,
        max_compression_ratio: 50, // tight ratio cap
    };
    let ratio_bomb = b"P6\n1000 1000\n255\n"; // 19 bytes compressed expanding to 4MB uncompressed (>200,000:1 ratio)
    let res_ratio = decode_image(ratio_bomb, &ratio_limits);
    assert!(res_ratio.is_err());
    match res_ratio.unwrap_err() {
        ImageDecodeError::DecompressionBombDetected { ratio, max_ratio } => {
            assert!(ratio > max_ratio);
        }
        other => panic!("Expected DecompressionBombDetected, got {:?}", other),
    }
}

#[test]
fn test_image_corpus_fuzzing_and_malformed_inputs() {
    let limits = ImageSecurityLimits::default();

    // 1. Empty buffer
    assert_eq!(
        decode_image(&[], &limits),
        Err(ImageDecodeError::TruncatedData)
    );

    // 2. Corrupted BMP header
    assert!(decode_image(b"BM\x00\x00", &limits).is_err());

    // 3. Random junk bytes
    let junk = vec![0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF];
    assert!(decode_image(&junk, &limits).is_err());
}

#[test]
fn test_canvas_2d_api_state_stack_and_primitives() {
    let mut ctx = CanvasRenderingContext2D::new(100, 100);
    assert_eq!(ctx.width(), 100);
    assert_eq!(ctx.height(), 100);

    // 1. Initial State
    assert_eq!(ctx.fill_style(), Color::BLACK);
    assert_eq!(ctx.global_alpha(), 1.0);

    // 2. Save & Restore state stack
    ctx.set_fill_style(Color::rgb(255, 0, 0));
    ctx.set_global_alpha(0.5);
    ctx.save();

    ctx.set_fill_style(Color::rgb(0, 0, 255));
    ctx.set_global_alpha(1.0);
    assert_eq!(ctx.fill_style(), Color::rgb(0, 0, 255));
    assert_eq!(ctx.global_alpha(), 1.0);

    ctx.restore();
    assert_eq!(ctx.fill_style(), Color::rgb(255, 0, 0));
    assert_eq!(ctx.global_alpha(), 0.5);

    // 3. Draw fill_rect and clear_rect
    ctx.set_global_alpha(1.0);
    ctx.set_fill_style(Color::rgb(0, 255, 0));
    ctx.fill_rect(10.0, 10.0, 20.0, 20.0);

    assert_eq!(ctx.surface().get_pixel(15, 15), Some(Color::rgb(0, 255, 0)));
    assert_eq!(ctx.surface().get_pixel(5, 5), Some(Color::TRANSPARENT));

    ctx.clear_rect(12.0, 12.0, 10.0, 10.0);
    assert_eq!(ctx.surface().get_pixel(15, 15), Some(Color::TRANSPARENT));
    assert_eq!(ctx.surface().get_pixel(11, 11), Some(Color::rgb(0, 255, 0))); // Preserved edge
}

#[test]
fn test_canvas_2d_paths_transform_and_image_data() {
    let mut ctx = CanvasRenderingContext2D::new(50, 50);

    // 1. 2D Affine Transformation (translate & scale)
    ctx.translate(10.0, 10.0);
    ctx.scale(2.0, 2.0);

    // Draw a 5x5 rectangle at (0,0) -> after transform should map to (10..20, 10..20)
    ctx.set_fill_style(Color::rgb(100, 200, 50));
    ctx.fill_rect(0.0, 0.0, 5.0, 5.0);

    assert_eq!(
        ctx.surface().get_pixel(15, 15),
        Some(Color::rgb(100, 200, 50))
    );
    assert_eq!(ctx.surface().get_pixel(5, 5), Some(Color::TRANSPARENT));

    // 2. ImageData roundtrip (getImageData / putImageData)
    let img_data = ctx.get_image_data(10, 10, 10, 10);
    assert_eq!(img_data.width, 10);
    assert_eq!(img_data.height, 10);
    assert_eq!(img_data.data.len(), 400);

    // Put image data into another location (30, 30)
    ctx.reset_transform();
    ctx.put_image_data(&img_data, 30, 30);
    assert_eq!(
        ctx.surface().get_pixel(35, 35),
        Some(Color::rgb(100, 200, 50))
    );

    // 3. Path construction (beginPath, moveTo, lineTo, stroke)
    ctx.begin_path();
    ctx.set_stroke_style(Color::rgb(255, 255, 255));
    ctx.move_to(0.0, 0.0);
    ctx.line_to(10.0, 0.0);
    ctx.stroke();
    assert_eq!(
        ctx.surface().get_pixel(5, 0),
        Some(Color::rgb(255, 255, 255))
    );
}

#[test]
fn test_svg_vector_rendering_and_security_policy() {
    let policy = SvgSecurityPolicy::default();

    // 1. Safe valid SVG renders properly
    let safe_svg = r#"
        <svg width="100" height="100">
            <rect x="10" y="10" width="30" height="30" fill="red" />
            <circle cx="60" cy="60" r="20" fill="blue" />
        </svg>
    "#;
    let doc = SvgDocument::parse(safe_svg, &policy).expect("Safe SVG must parse successfully");
    assert_eq!(doc.width, 100);
    assert_eq!(doc.height, 100);
    let surface = doc.render();
    assert_eq!(surface.get_pixel(15, 15), Some(Color::rgb(255, 0, 0)));
    assert_eq!(surface.get_pixel(60, 60), Some(Color::rgb(0, 0, 255)));

    // 2. Malicious SVG with embedded script must be BLOCKED
    let script_svg = r#"
        <svg width="100" height="100">
            <script>alert(document.cookie);</script>
            <rect x="0" y="0" width="10" height="10" fill="green" />
        </svg>
    "#;
    let res_script = SvgDocument::parse(script_svg, &policy);
    assert!(res_script.is_err());
    match res_script.unwrap_err() {
        SvgSecurityViolation::ScriptExecutionBlocked(_) => {}
        other => panic!("Expected ScriptExecutionBlocked, got {:?}", other),
    }

    // 3. Malicious SVG with external network image reference must be BLOCKED
    let external_svg = r#"
        <svg width="100" height="100">
            <image href="https://attacker.com/tracking-pixel.png" width="1" height="1" />
        </svg>
    "#;
    let res_ext = SvgDocument::parse(external_svg, &policy);
    assert!(res_ext.is_err());
    match res_ext.unwrap_err() {
        SvgSecurityViolation::ExternalResourceBlocked(_) => {}
        other => panic!("Expected ExternalResourceBlocked, got {:?}", other),
    }

    // 4. Nesting depth limit exceeded
    let shallow_policy = SvgSecurityPolicy {
        max_nesting_depth: 3,
        ..Default::default()
    };
    let deep_svg = "<svg><g><g><g><g><rect width=\"10\" height=\"10\" /></g></g></g></g></svg>";
    let res_depth = SvgDocument::parse(deep_svg, &shallow_policy);
    assert!(res_depth.is_err());
    match res_depth.unwrap_err() {
        SvgSecurityViolation::NestingDepthLimitExceeded { depth, max } => {
            assert!(depth > max);
        }
        other => panic!("Expected NestingDepthLimitExceeded, got {:?}", other),
    }
}

#[test]
fn test_media_codec_matrix_and_licensing_assessment() {
    let entries = MediaCodecMatrix::entries();
    assert!(
        entries.len() >= 8,
        "Expected at least 8 codec entries documented in matrix"
    );

    // Open & Royalty-Free codecs
    let vp9 = entries.iter().find(|e| e.name == "VP9").unwrap();
    assert_eq!(vp9.licensing_tier, CodecLicensingTier::OpenAndRoyaltyFree);
    assert_eq!(vp9.container, "WebM");

    let opus = entries.iter().find(|e| e.name == "Opus").unwrap();
    assert_eq!(opus.licensing_tier, CodecLicensingTier::OpenAndRoyaltyFree);

    // Patent-encumbered codecs documented with platform delegation
    let h264 = entries.iter().find(|e| e.name == "H.264 (AVC)").unwrap();
    assert_eq!(h264.licensing_tier, CodecLicensingTier::PatentEncumbered);
    assert!(h264.status.contains("OS platform decoders"));

    // Container MIME verification
    assert_eq!(MediaContainerFormat::Mp4.mime_type(), "video/mp4");
    assert_eq!(MediaContainerFormat::WebM.mime_type(), "video/webm");
}

#[test]
fn test_media_element_lifecycle_and_clock_synchronization() {
    let mut video = MediaElement::new_video("https://tulpar.local/video.webm", 60.0, 1920, 1080);
    assert!(video.is_paused());
    assert_eq!(video.current_time(), 0.0);
    assert_eq!(video.duration, 60.0);

    // 1. Playback transition
    video.play();
    assert!(!video.is_paused());

    // 2. Clock advance
    video.tick(5.0); // 5 seconds elapsed
    assert_eq!(video.current_time(), 5.0);

    // 3. Playback rate 2x
    video.clock.set_playback_rate(2.0);
    video.tick(5.0); // 5 * 2.0 = 10 seconds elapsed -> current = 15.0
    assert_eq!(video.current_time(), 15.0);

    // 4. Seek operation
    video.seek(50.0);
    assert_eq!(video.current_time(), 50.0);

    // 5. Play to end of media (duration cap & auto-pause)
    video.tick(20.0);
    assert_eq!(video.current_time(), 60.0);
    assert!(
        video.is_paused(),
        "Media must automatically pause at end of stream"
    );
}

#[test]
fn test_gpu_device_loss_and_cpu_fallback() {
    // 1. Hardware simulated device
    let mut gpu_mgr = GpuDeviceManager::new_hardware(GpuBackendType::Vulkan);
    assert_eq!(gpu_mgr.backend(), GpuBackendType::Vulkan);
    assert!(!gpu_mgr.is_fallback_active());
    assert!(!gpu_mgr.is_device_lost());

    // 2. Trigger Device Loss (driver crash)
    gpu_mgr.trigger_device_loss(DeviceLostReason::DriverCrash);
    assert!(gpu_mgr.is_device_lost());
    assert_eq!(
        gpu_mgr.device_lost_reason(),
        Some(DeviceLostReason::DriverCrash)
    );

    // 3. Seamless fallback to CPU Software Rasterizer (ADR-0003 compliance)
    assert!(gpu_mgr.is_fallback_active());
    assert_eq!(gpu_mgr.backend(), GpuBackendType::CpuFallback);

    let target_surf = gpu_mgr.create_target_surface(100, 100);
    assert_eq!(target_surf.width, 100);
    assert_eq!(target_surf.height, 100);
}

#[test]
fn test_color_management_and_hidpi_scaling() {
    // 1. sRGB <-> Linear gamma conversions
    let orig_byte = 128u8;
    let linear = srgb_to_linear(orig_byte);
    let roundtrip_byte = linear_to_srgb(linear);
    assert_eq!(
        orig_byte, roundtrip_byte,
        "Gamma roundtrip conversion must be lossless for midpoint"
    );

    assert_eq!(ColorSpace::Srgb.name(), "srgb");
    assert_eq!(ColorSpace::DisplayP3.name(), "display-p3");

    // 2. High-DPI DPR conversions
    let hidpi_2x = HighDpiManager::new(2.0);
    assert_eq!(hidpi_2x.device_pixel_ratio(), 2.0);
    assert_eq!(hidpi_2x.css_to_physical_px(50.0), 100);
    assert_eq!(hidpi_2x.physical_to_css_px(100), 50.0);

    let hidpi_1_5x = HighDpiManager::new(1.5);
    assert_eq!(hidpi_1_5x.css_to_physical_px(100.0), 150);
}

#[test]
fn test_accessibility_image_and_media_descriptors() {
    // 1. Informative image with alt text
    let info_img = AccessibleImageDescriptor::new(Some("Tulpar Engine Logo".to_string()), None);
    assert!(!info_img.is_decorative);
    assert_eq!(info_img.accessible_name(), Some("Tulpar Engine Logo"));

    // 2. Decorative image with empty alt text
    let decor_img = AccessibleImageDescriptor::new(Some("   ".to_string()), None);
    assert!(decor_img.is_decorative);
    assert_eq!(decor_img.accessible_name(), None);

    // 3. Media control accessibility labels
    let controls_playing = AccessibleMediaControlDescriptor::for_state(false, false, 0.85);
    assert_eq!(controls_playing.play_pause_label, "Pause");
    assert_eq!(controls_playing.mute_label, "Mute");
    assert_eq!(controls_playing.volume_level_label, "Volume 85%");

    let controls_paused = AccessibleMediaControlDescriptor::for_state(true, true, 0.0);
    assert_eq!(controls_paused.play_pause_label, "Play");
    assert_eq!(controls_paused.mute_label, "Unmute");
    assert_eq!(controls_paused.volume_level_label, "Volume 0%");
}
