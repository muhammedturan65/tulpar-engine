//! WPT Test Suite for Milestone M016: Typography, Images, Forms, and Accessibility.
//! Covers Multilingual Text Shaping, Font Cache, Caret/Selection, Image Decompression Defense,
//! EXIF Orientation, Form Controls, Caret/IME lifecycle, and Three-OS Accessibility Bridges.

use tulpar_core::Point;
use tulpar_devtools::{
    AccessibilitySupportMatrix, AxRole, AxState, AxTree, ButtonType, FormControl, FormManager,
    LinuxAtSpiBridge, MacOsAccessibilityBridge, PlatformAccessibilityBridge, TextInputType,
    WindowsUiaBridge,
};
use tulpar_html::HtmlParser;
use tulpar_layout::{
    ArabicJoiningForm, ArabicShaper, BidiSegmenter, CaretCalculator, Direction, FontCache,
    FontFace, FontFormat, FontShaper, Script, TextSelection,
};
use tulpar_paint::{
    apply_exif_orientation, parse_exif_orientation, sniff_image_format, ExifOrientation,
    ImageDecodeError, ImageFormat, ImageFormatMatrix, ImageSecurityLimits, SoftwareSurface,
};
use tulpar_style::Color;

#[test]
fn test_m016_multilingual_shaping_corpus() {
    // 1. Latin LTR text
    let latin_runs = FontShaper::shape_text("Hello World", 16.0);
    assert_eq!(latin_runs.len(), 1);
    assert_eq!(latin_runs[0].direction, Direction::Ltr);
    assert_eq!(latin_runs[0].script, Script::Latin);
    assert!(latin_runs[0].width > 0.0);

    // 2. Arabic RTL cursive text
    let arabic_text = "مرحبا"; // "Marhaban"
    let arabic_runs = FontShaper::shape_text(arabic_text, 16.0);
    assert_eq!(arabic_runs.len(), 1);
    assert_eq!(arabic_runs[0].direction, Direction::Rtl);
    assert_eq!(arabic_runs[0].script, Script::Arabic);

    // Contextual joins for "مرحبا": first letter 'م' joins following -> Initial form
    let form_first = ArabicShaper::get_joining_form(None, 'م', Some('ر'));
    assert_eq!(form_first, ArabicJoiningForm::Initial);

    // 3. Mixed English and Arabic (Bidi Segmentation)
    let mixed_text = "Welcome مرحبا to Tulpar";
    let bidi_segments = BidiSegmenter::segment(mixed_text);
    assert_eq!(bidi_segments.len(), 3);
    assert_eq!(bidi_segments[0].1, Direction::Ltr);
    assert_eq!(bidi_segments[1].1, Direction::Rtl);
    assert_eq!(bidi_segments[2].1, Direction::Ltr);

    // 4. CJK Ideographs and Emoji
    let cjk_runs = FontShaper::shape_text("你好世界", 16.0);
    assert_eq!(cjk_runs[0].script, Script::Cjk);
    // CJK full-width ideographs (1.0em per char) -> 4 * 16.0 = 64.0
    assert_eq!(cjk_runs[0].width, 64.0);
}

#[test]
fn test_m016_font_cache_and_system_fallbacks() {
    let mut cache = FontCache::new();

    // 1. Fallback chain resolution
    let sans_fallbacks = FontCache::resolve_family_fallback("sans-serif");
    assert!(sans_fallbacks.contains(&"Segoe UI") || sans_fallbacks.contains(&"Arial"));

    let mono_fallbacks = FontCache::resolve_family_fallback("monospace");
    assert!(mono_fallbacks.contains(&"Consolas") || mono_fallbacks.contains(&"monospace"));

    let cjk_fallbacks = FontCache::resolve_family_fallback("cjk");
    assert!(cjk_fallbacks.contains(&"Microsoft YaHei") || cjk_fallbacks.contains(&"Meiryo"));

    // 2. Format sniffing
    let woff2_header = b"wOF2\x00\x01\x00\x00";
    assert_eq!(FontFormat::sniff(woff2_header), FontFormat::Woff2);

    let ttf_header = &[0x00, 0x01, 0x00, 0x00];
    assert_eq!(FontFormat::sniff(ttf_header), FontFormat::TrueType);

    // 3. Custom @font-face registration
    let custom_face = FontFace {
        family: "TulparCustomSans".to_string(),
        src_url: "fonts/tulpar.woff2".to_string(),
        weight: 400,
        style: "normal".to_string(),
        format: FontFormat::Woff2,
        data: None,
    };
    cache.register_font_face(custom_face);
    assert!(cache.has_custom_font("TulparCustomSans"));
    assert!(cache.has_custom_font("tulparcustomsans")); // Case-insensitive
}

#[test]
fn test_m016_caret_and_text_selection_geometry() {
    let text = "Hello Tulpar";
    let origin = Point::new(100.0, 50.0);
    let font_size = 16.0;
    let line_height = 20.0;

    // Caret at offset 0
    let caret_start = CaretCalculator::caret_at_offset(text, 0, origin, font_size, line_height);
    assert_eq!(caret_start.position.x, 100.0);
    assert_eq!(caret_start.position.y, 50.0);
    assert_eq!(caret_start.height, 20.0);

    // Caret at offset 5
    let caret_5 = CaretCalculator::caret_at_offset(text, 5, origin, font_size, line_height);
    let avg_w = font_size * 0.55;
    assert!((caret_5.position.x - (100.0 + 5.0 * avg_w)).abs() < 0.1);

    // Hit-testing point to char offset
    let hit_offset = CaretCalculator::offset_at_point(text, 100.0, 100.0 + 3.0 * avg_w, font_size);
    assert_eq!(hit_offset, 3);

    // Selection range
    let selection = TextSelection::new(None, 2, 7);
    assert!(!selection.is_collapsed());
    assert_eq!(selection.start(), 2);
    assert_eq!(selection.end(), 7);
    assert!(selection.contains(4));
    assert!(!selection.contains(8));
}

#[test]
fn test_m016_image_format_matrix_and_sniffing() {
    // 1. Format Matrix entries verification
    let entries = ImageFormatMatrix::entries();
    let formats: Vec<ImageFormat> = entries.iter().map(|e| e.format).collect();
    assert!(formats.contains(&ImageFormat::Png));
    assert!(formats.contains(&ImageFormat::Jpeg));
    assert!(formats.contains(&ImageFormat::Gif));
    assert!(formats.contains(&ImageFormat::WebP));
    assert!(formats.contains(&ImageFormat::Avif));
    assert!(formats.contains(&ImageFormat::Bmp));
    assert!(formats.contains(&ImageFormat::Svg));

    // 2. MIME types & extensions
    assert_eq!(ImageFormat::Avif.mime_type(), "image/avif");
    assert_eq!(ImageFormat::Avif.extension(), "avif");

    // 3. Sniffing magic bytes
    let png_magic = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR";
    assert_eq!(sniff_image_format(png_magic), ImageFormat::Png);

    let jpeg_magic = b"\xff\xd8\xff\xe0\x00\x10JFIF";
    assert_eq!(sniff_image_format(jpeg_magic), ImageFormat::Jpeg);

    let avif_magic = b"\x00\x00\x00\x1cftypavif\x00\x00\x00\x00";
    assert_eq!(sniff_image_format(avif_magic), ImageFormat::Avif);

    let webp_magic = b"RIFF\x20\x00\x00\x00WEBPVP8 ";
    assert_eq!(sniff_image_format(webp_magic), ImageFormat::WebP);
}

#[test]
fn test_m016_image_decompression_bomb_defense() {
    let limits = ImageSecurityLimits {
        max_width: 1000,
        max_height: 1000,
        max_decoded_bytes: 4 * 1024 * 1024, // 4MB
        max_compression_ratio: 100,
    };

    // Craft a malformed BMP claiming 20,000 x 20,000 dimensions in 54 bytes (bomb)
    let mut fake_bmp = vec![0u8; 54];
    fake_bmp[0] = b'B';
    fake_bmp[1] = b'M';
    // Pixel offset = 54
    fake_bmp[10] = 54;
    // DIB header size = 40
    fake_bmp[14] = 40;
    // Width = 20,000
    let w_bytes = 20000i32.to_le_bytes();
    fake_bmp[18..22].copy_from_slice(&w_bytes);
    // Height = 20,000
    let h_bytes = 20000i32.to_le_bytes();
    fake_bmp[22..26].copy_from_slice(&h_bytes);
    // Planes = 1
    fake_bmp[26] = 1;
    // BPP = 24
    fake_bmp[28] = 24;

    let res = tulpar_paint::decode_image(&fake_bmp, &limits);
    assert!(res.is_err());
    match res.unwrap_err() {
        ImageDecodeError::DimensionLimitExceeded { width, height, max } => {
            assert_eq!(width, 20000);
            assert_eq!(height, 20000);
            assert_eq!(max, 1000);
        }
        err => panic!("Expected DimensionLimitExceeded, got {:?}", err),
    }
}

#[test]
fn test_m016_exif_orientation_parsing_and_transformation() {
    // 1. Build a mock TIFF stream containing Orientation = 6 (Rotate 90 CW)
    let mut tiff_data = vec![0u8; 32];
    // Little-endian "II", magic 42
    tiff_data[0] = b'I';
    tiff_data[1] = b'I';
    tiff_data[2] = 42;
    tiff_data[3] = 0;
    // IFD0 offset = 8
    tiff_data[4] = 8;
    // 1 entry
    tiff_data[8] = 1;
    // Entry 0: tag 0x0112 (Orientation), type 3 (SHORT), count 1, value 6
    tiff_data[10] = 0x12;
    tiff_data[11] = 0x01;
    tiff_data[12] = 3; // SHORT
    tiff_data[14] = 1; // count 1
    tiff_data[18] = 6; // value 6 = RightTop (Rotate 90 CW)

    let orientation = parse_exif_orientation(&tiff_data);
    assert_eq!(orientation, Some(ExifOrientation::RightTop));

    // 2. Test rotation transformation on SoftwareSurface
    let mut src = SoftwareSurface::new(2, 3);
    src.set_pixel(0, 0, Color::RED);
    src.set_pixel(1, 0, Color::GREEN);

    let rotated_90 = apply_exif_orientation(&src, ExifOrientation::RightTop);
    // After 90 deg CW rotation: width becomes 3, height becomes 2
    assert_eq!(rotated_90.width, 3);
    assert_eq!(rotated_90.height, 2);
    // Top-left pixel of src (0, 0) maps to top-right of rotated: (h - 1 - y, x) = (3 - 1 - 0, 0) = (2, 0)
    assert_eq!(rotated_90.get_pixel(2, 0), Some(Color::RED));
}

#[test]
fn test_m016_form_controls_lifecycle_and_validation() {
    let mut form = FormManager::new();

    let email_input = FormControl::new_text_input("email-field", "email", TextInputType::Email);
    let mut required_cb = FormControl::new_checkbox("terms-field", "terms", false);
    required_cb.required = true;

    form.add_control(email_input);
    form.add_control(required_cb);

    // Initial validation fails because terms is unchecked
    assert!(!form.validate_all());
    assert!(form
        .get_control("terms-field")
        .unwrap()
        .validation_error
        .is_some());

    // Check terms
    form.get_control_mut("terms-field").unwrap().checked = true;

    // Fill invalid email
    let email = form.get_control_mut("email-field").unwrap();
    email.insert_text("tulpar-invalid");
    assert!(!form.validate_all());
    assert!(form
        .get_control("email-field")
        .unwrap()
        .validation_error
        .is_some());

    // Fix email
    let email = form.get_control_mut("email-field").unwrap();
    email.insert_text("@tulpar.org");
    assert!(form.validate_all());
    assert!(form
        .get_control("email-field")
        .unwrap()
        .validation_error
        .is_none());
}

#[test]
fn test_m016_form_keystrokes_and_ime_composition() {
    let mut form = FormManager::new();
    let mut input = FormControl::new_text_input("user", "username", TextInputType::Text);
    input.tabindex = 1;
    let mut submit_btn = FormControl::new_button("sub", "Submit", ButtonType::Submit);
    submit_btn.tabindex = 2;

    form.add_control(input);
    form.add_control(submit_btn);

    // Focus input
    assert!(form.set_focus("user"));
    assert!(form.focused_control().unwrap().focused);

    // Keystrokes: type "Tulpar"
    for c in "Tulpar".chars() {
        form.handle_key(&c.to_string(), false, false);
    }
    assert_eq!(form.focused_control().unwrap().value, "Tulpar");
    assert_eq!(form.focused_control().unwrap().caret_position, 6);

    // Backspace: deletes 'r' -> "Tulpa"
    form.handle_key("Backspace", false, false);
    assert_eq!(form.focused_control().unwrap().value, "Tulpa");
    assert_eq!(form.focused_control().unwrap().caret_position, 5);

    // IME Composition: composing "東京" (Tokyo)
    form.update_ime_composition("とうきょう", 5);
    form.commit_ime_composition("東京");
    assert_eq!(form.focused_control().unwrap().value, "Tulpa東京");

    // Tab key navigation: moves focus to button
    assert!(form.focus_next());
    assert_eq!(form.focused_control().unwrap().id, "sub");
}

#[test]
fn test_m016_accessibility_tree_generation_and_snapshot() {
    let html = r##"
        <div role="main">
            <h1>Tulpar Engine v2</h1>
            <a href="#" aria-label="Documentation link">Docs</a>
            <input type="text" value="Tulpar Search" />
            <input type="checkbox" checked />
            <button disabled>Submit</button>
        </div>
    "##;

    let dom = HtmlParser::parse(html);
    let ax_tree = AxTree::build_from_dom(&dom);

    assert!(ax_tree.len() >= 6);
    let root = ax_tree
        .get(ax_tree.root_id.unwrap())
        .expect("Root AX node must exist");
    assert_eq!(root.role, AxRole::WebArea);

    let snapshot = ax_tree.snapshot();
    assert!(snapshot.contains("[Heading] \"Tulpar Engine v2\""));
    assert!(snapshot.contains("[Link] \"Documentation link\""));
    assert!(snapshot.contains("[TextInput]"));
    assert!(snapshot.contains("[Checkbox]"));
    assert!(snapshot.contains("Checked"));
    assert!(snapshot.contains("[Button]"));
    assert!(snapshot.contains("Disabled"));
}

#[test]
fn test_m016_three_os_accessibility_support_matrix_honesty() {
    let mut win_bridge = WindowsUiaBridge::default();
    let mut linux_bridge = LinuxAtSpiBridge::default();
    let mut mac_bridge = MacOsAccessibilityBridge::default();

    let mut ax_tree = AxTree::new();
    let sample_node = tulpar_devtools::AxNode {
        id: 1,
        role: AxRole::Button,
        name: Some("Action".to_string()),
        description: None,
        value: None,
        bounds: tulpar_core::Rect::new(
            tulpar_core::Point::new(0.0, 0.0),
            tulpar_core::Size::new(100.0, 30.0),
        ),
        states: vec![AxState::Focusable],
        children: Vec::new(),
        parent: None,
        dom_node_id: None,
    };
    ax_tree.add_node(sample_node);

    win_bridge.sync_tree(&ax_tree);
    win_bridge.notify_focus_change(1);
    win_bridge.notify_alert("Download Complete");
    assert_eq!(win_bridge.synced_node_count, 1);
    assert_eq!(win_bridge.last_focused_node, Some(1));

    linux_bridge.sync_tree(&ax_tree);
    mac_bridge.sync_tree(&ax_tree);

    let matrix = AccessibilitySupportMatrix::current();
    if cfg!(target_os = "windows") {
        assert!(win_bridge.is_native_supported());
        assert!(!linux_bridge.is_native_supported());
        assert!(!mac_bridge.is_native_supported());
        assert!(matrix.windows_uia.contains("Native Verified"));
        assert!(matrix.linux_atspi.contains("CI Ready / Mock"));
        assert!(matrix.macos_nsaccessibility.contains("CI Ready / Mock"));
    }
}
