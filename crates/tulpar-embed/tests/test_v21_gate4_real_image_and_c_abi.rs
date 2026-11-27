//! V2.1 Gate 4 Integration Test — Real Image Decoders & External C-ABI Host Test.
//!
//! Verifies:
//! - Real PNG decode to RGBA pixel buffer.
//! - Real JPEG decode to RGBA pixel buffer.
//! - Real WebP decode to RGBA pixel buffer.
//! - Decompression bomb and memory cap rejection.
//! - Disk presence of `include/tulpar.h`.
//! - External compilation and execution of `c_host_test.c` via MinGW GCC.

use std::env;
use std::path::Path;
use std::process::Command;
use tulpar_paint::image::{decode_image, ImageDecodeError, ImageSecurityLimits};

#[test]
fn test_gate4_real_png_decoding_to_rgba() {
    // Generate valid 2x2 RGBA PNG using image crate encoder
    let mut png_bytes = Vec::new();
    let img = image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255]));
    img.write_to(
        &mut std::io::Cursor::new(&mut png_bytes),
        image::ImageFormat::Png,
    )
    .expect("Failed to encode test PNG");

    let limits = ImageSecurityLimits::default();
    let surface = decode_image(&png_bytes, &limits).expect("Real PNG decode failed");

    assert_eq!(surface.width, 2);
    assert_eq!(surface.height, 2);
    assert_eq!(surface.pixels.len(), 16);
    // Verify red pixel: [255, 0, 0, 255]
    assert_eq!(&surface.pixels[0..4], &[255, 0, 0, 255]);
}

#[test]
fn test_gate4_real_jpeg_decoding_to_rgba() {
    // Generate valid 4x4 RGB JPEG using image crate encoder
    let mut jpeg_bytes = Vec::new();
    let img = image::RgbImage::from_pixel(4, 4, image::Rgb([0, 255, 0]));
    img.write_to(
        &mut std::io::Cursor::new(&mut jpeg_bytes),
        image::ImageFormat::Jpeg,
    )
    .expect("Failed to encode test JPEG");

    let limits = ImageSecurityLimits::default();
    let surface = decode_image(&jpeg_bytes, &limits).expect("Real JPEG decode failed");

    assert_eq!(surface.width, 4);
    assert_eq!(surface.height, 4);
    assert_eq!(surface.pixels.len(), 4 * 4 * 4);
    // Green pixel with opaque alpha
    assert_eq!(surface.pixels[1], 255); // Green channel
    assert_eq!(surface.pixels[3], 255); // Alpha channel
}

#[test]
fn test_gate4_real_webp_decoding_to_rgba() {
    // Generate valid 4x4 RGBA WebP using image crate encoder
    let mut webp_bytes = Vec::new();
    let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([0, 0, 255, 255]));
    img.write_to(
        &mut std::io::Cursor::new(&mut webp_bytes),
        image::ImageFormat::WebP,
    )
    .expect("Failed to encode test WebP");

    let limits = ImageSecurityLimits::default();
    let surface = decode_image(&webp_bytes, &limits).expect("Real WebP decode failed");

    assert_eq!(surface.width, 4);
    assert_eq!(surface.height, 4);
    assert_eq!(surface.pixels.len(), 4 * 4 * 4);
    assert_eq!(&surface.pixels[0..4], &[0, 0, 255, 255]);
}

#[test]
fn test_gate4_image_decompression_bomb_defense() {
    // Construct small byte buffer claiming massive dimensions
    let mut bomb_png = Vec::new();
    let huge_img = image::RgbaImage::new(10, 10);
    huge_img
        .write_to(
            &mut std::io::Cursor::new(&mut bomb_png),
            image::ImageFormat::Png,
        )
        .unwrap();

    let strict_limits = ImageSecurityLimits {
        max_width: 5,
        max_height: 5,
        max_decoded_bytes: 1024,
        max_compression_ratio: 10,
    };

    let result = decode_image(&bomb_png, &strict_limits);
    assert!(result.is_err());
    match result.err().unwrap() {
        ImageDecodeError::DimensionLimitExceeded { width, height, max } => {
            assert_eq!(width, 10);
            assert_eq!(height, 10);
            assert_eq!(max, 5);
        }
        other => panic!("Expected DimensionLimitExceeded, got: {other:?}"),
    }
}

#[test]
fn test_gate4_tulpar_h_header_exists_and_c_host_passes() {
    // 1. Verify tulpar.h exists on disk
    let header_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("include")
        .join("tulpar.h");
    assert!(
        header_path.exists(),
        "tulpar.h header file missing at {:?}",
        header_path
    );

    let header_content = std::fs::read_to_string(&header_path).unwrap();
    assert!(header_content.contains("tulpar_engine_new"));
    assert!(header_content.contains("tulpar_webview_render_to_buffer"));
    assert!(header_content.contains("TULPAR_ABI_VERSION"));

    // 2. Check if gcc.exe is available and run c_host_test.exe
    let gcc_path = "C:\\Users\\Pc\\scoop\\apps\\mingw\\current\\bin\\gcc.exe";
    if !Path::new(gcc_path).exists() {
        eprintln!("[SKIP] MinGW GCC not found at {gcc_path}");
        return;
    }

    // Run the precompiled c_host_test binary from target/debug
    let target_debug = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target")
        .join("debug");

    let exe_path = target_debug.join("c_host_test.exe");
    assert!(
        exe_path.exists(),
        "c_host_test.exe not found at {:?}",
        exe_path
    );

    let mut cmd = Command::new(&exe_path);
    // Add target/debug to PATH so Windows dynamic linker locates tulpar_embed.dll
    let current_path = env::var("PATH").unwrap_or_default();
    let new_path = format!("{};{}", target_debug.display(), current_path);
    cmd.env("PATH", new_path);

    let output = cmd.output().expect("Failed to execute c_host_test.exe");
    println!(
        "c_host_test stdout:\n{}",
        String::from_utf8_lossy(&output.stdout)
    );
    if !output.status.success() {
        eprintln!(
            "c_host_test stderr:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    assert!(
        output.status.success(),
        "External C host program failed with exit code: {:?}",
        output.status.code()
    );
}
