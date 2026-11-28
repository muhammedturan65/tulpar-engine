//! Integration Tests for Tulpar Desktop Browser GUI State and Interactions.

use std::time::Instant;
use tulpar_browser::BrowserGuiState;
use tulpar_paint::winit::keyboard::{Key, NamedKey};

#[test]
fn test_gui_start_page_initialization_and_display_list() {
    let start = Instant::now();

    let state = BrowserGuiState::new("about:start", 1024, 768);
    assert_eq!(state.current_url, "about:start");
    assert_eq!(state.input_url, "about:start");
    assert!(!state.input_focused);
    assert_eq!(state.history.len(), 1);
    assert_eq!(state.history_index, 0);

    // Verify fragment tree and layout
    assert!(state.fragment_tree.is_some());
    assert!(state.cached_content_list.is_some());
    assert!(state.content_height > 100.0);

    // Verify display list generation
    let list = state.build_full_display_list();
    assert!(!list.is_empty());
    println!("Start page display list contains {} items", list.len());

    let elapsed = start.elapsed();
    println!("test_gui_start_page_initialization_and_display_list took {:?}", elapsed);
    assert!(elapsed.as_micros() > 0);
}

#[test]
fn test_gui_omnibox_input_and_navigation() {
    let start = Instant::now();

    let mut state = BrowserGuiState::new("about:start", 1024, 768);

    // Click on Omnibox (x=200, y=20)
    let handled = state.handle_click(200.0, 20.0);
    assert!(handled);
    assert!(state.input_focused, "Clicking Omnibox must focus input");

    // Clear and type URL
    state.input_url.clear();
    state.handle_key_input(&Key::Character("a".into()), Some("a"));
    state.handle_key_input(&Key::Character("b".into()), Some("b"));
    state.handle_key_input(&Key::Character("o".into()), Some("o"));
    state.handle_key_input(&Key::Character("u".into()), Some("u"));
    state.handle_key_input(&Key::Character("t".into()), Some("t"));
    state.handle_key_input(&Key::Character(":".into()), Some(":"));
    state.handle_key_input(&Key::Character("d".into()), Some("diagnose"));
    assert_eq!(state.input_url, "about:diagnose");

    // Press Enter to navigate
    let enter_handled = state.handle_key_input(&Key::Named(NamedKey::Enter), None);
    assert!(enter_handled);
    assert!(!state.input_focused);
    assert_eq!(state.current_url, "about:diagnose");
    assert_eq!(state.history.len(), 2);
    assert_eq!(state.history_index, 1);

    // Verify back navigation (Click back button at x=20, y=20)
    let back_clicked = state.handle_click(20.0, 20.0);
    assert!(back_clicked);
    assert_eq!(state.current_url, "about:start");
    assert_eq!(state.history_index, 0);

    // Verify forward navigation (Click forward button at x=60, y=20)
    let fwd_clicked = state.handle_click(60.0, 20.0);
    assert!(fwd_clicked);
    assert_eq!(state.current_url, "about:diagnose");
    assert_eq!(state.history_index, 1);

    // Verify reload (Click reload button at x=100, y=20)
    let reload_clicked = state.handle_click(100.0, 20.0);
    assert!(reload_clicked);
    assert_eq!(state.current_url, "about:diagnose");

    let elapsed = start.elapsed();
    println!("test_gui_omnibox_input_and_navigation took {:?}", elapsed);
    assert!(elapsed.as_micros() > 0);
}

#[test]
fn test_gui_scrolling_and_hit_testing() {
    let start = Instant::now();

    let mut state = BrowserGuiState::new("about:start", 1024, 768);
    assert_eq!(state.scroll_y, 0.0);

    // Scroll down
    state.handle_scroll(50.0);
    assert!(state.scroll_y >= 0.0);

    // Click in content area (x=100, y=150)
    let content_clicked = state.handle_click(100.0, 150.0);
    assert!(content_clicked);
    assert!(!state.input_focused);

    let elapsed = start.elapsed();
    println!("test_gui_scrolling_and_hit_testing took {:?}", elapsed);
    assert!(elapsed.as_micros() > 0);
}
