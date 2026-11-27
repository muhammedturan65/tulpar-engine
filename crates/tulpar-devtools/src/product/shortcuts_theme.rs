//! Keyboard Shortcuts Dispatcher, Theme Settings, and Localization Dictionaries.
//! Conforms to M023 user product specifications.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    SystemDefault,
    Light,
    Dark,
    HighContrast,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeSettings {
    pub mode: ThemeMode,
    pub high_contrast_borders: bool,
    pub font_size_scale: f32, // 1.0 standard
}

impl Default for ThemeSettings {
    fn default() -> Self {
        Self {
            mode: ThemeMode::SystemDefault,
            high_contrast_borders: false,
            font_size_scale: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionCommand {
    NewTab,
    CloseTab,
    NewIncognitoWindow,
    OpenHistory,
    ClearBrowsingData,
    ReloadPage,
    OpenDevTools,
}

pub struct KeyboardShortcutManager {
    shortcuts: HashMap<String, ActionCommand>,
}

impl Default for KeyboardShortcutManager {
    fn default() -> Self {
        Self::new()
    }
}

impl KeyboardShortcutManager {
    pub fn new() -> Self {
        let mut map = HashMap::new();
        map.insert("Ctrl+T".to_string(), ActionCommand::NewTab);
        map.insert("Ctrl+W".to_string(), ActionCommand::CloseTab);
        map.insert(
            "Ctrl+Shift+N".to_string(),
            ActionCommand::NewIncognitoWindow,
        );
        map.insert("Ctrl+H".to_string(), ActionCommand::OpenHistory);
        map.insert(
            "Ctrl+Shift+Delete".to_string(),
            ActionCommand::ClearBrowsingData,
        );
        map.insert("Ctrl+R".to_string(), ActionCommand::ReloadPage);
        map.insert("F12".to_string(), ActionCommand::OpenDevTools);

        Self { shortcuts: map }
    }

    /// Resolves an incoming key combination to a command action.
    pub fn resolve_shortcut(&self, key_combo: &str) -> Option<ActionCommand> {
        self.shortcuts.get(key_combo).copied()
    }
}

#[derive(Debug, Clone)]
pub struct LocalizationDictionary {
    active_locale: String,
    strings: HashMap<String, HashMap<String, String>>, // locale -> (key -> translation)
}

impl Default for LocalizationDictionary {
    fn default() -> Self {
        Self::new("en-US")
    }
}

impl LocalizationDictionary {
    pub fn new(locale: &str) -> Self {
        let mut strings = HashMap::new();

        // en-US strings
        let mut en = HashMap::new();
        en.insert("new_tab".to_string(), "New Tab".to_string());
        en.insert(
            "incognito_window".to_string(),
            "New Incognito Window".to_string(),
        );
        en.insert("clear_data".to_string(), "Clear Browsing Data".to_string());
        en.insert(
            "clear_data_title".to_string(),
            "Clear Browsing Data".to_string(),
        );
        en.insert("settings".to_string(), "Settings".to_string());
        en.insert("bookmarks".to_string(), "Bookmarks".to_string());
        strings.insert("en-US".to_string(), en);

        // tr-TR strings
        let mut tr = HashMap::new();
        tr.insert("new_tab".to_string(), "Yeni Sekme".to_string());
        tr.insert(
            "incognito_window".to_string(),
            "Yeni Gizli Pencere".to_string(),
        );
        tr.insert(
            "clear_data".to_string(),
            "Tarama Verilerini Temizle".to_string(),
        );
        tr.insert(
            "clear_data_title".to_string(),
            "Tarama Verilerini Temizle".to_string(),
        );
        tr.insert("settings".to_string(), "Ayarlar".to_string());
        tr.insert("bookmarks".to_string(), "Yer İmleri".to_string());
        strings.insert("tr-TR".to_string(), tr);

        Self {
            active_locale: locale.to_string(),
            strings,
        }
    }

    pub fn set_locale(&mut self, locale: &str) {
        self.active_locale = locale.to_string();
    }

    pub fn active_locale(&self) -> &str {
        &self.active_locale
    }

    pub fn translate<'a>(&'a self, key: &'a str) -> &'a str {
        self.get_text(&self.active_locale, key)
    }

    pub fn get_text<'a>(&'a self, locale: &str, key: &'a str) -> &'a str {
        self.strings
            .get(locale)
            .and_then(|map| map.get(key))
            .map(|s| s.as_str())
            .unwrap_or(key)
    }
}
