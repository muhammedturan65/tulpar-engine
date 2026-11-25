//! Accessibility Integration for Graphics and Media.
//!
//! Provides accessible alternative text descriptors for image elements and ARIA
//! accessibility properties for video/audio controls.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessibleImageDescriptor {
    pub alt_text: Option<String>,
    pub is_decorative: bool,
    pub title: Option<String>,
}

impl AccessibleImageDescriptor {
    pub fn new(alt_text: Option<String>, title: Option<String>) -> Self {
        let is_decorative = alt_text
            .as_ref()
            .map(|s| s.trim().is_empty())
            .unwrap_or(false);
        Self {
            alt_text,
            is_decorative,
            title,
        }
    }

    /// Returns the accessible name according to W3C Accessible Name and Description Computation.
    pub fn accessible_name(&self) -> Option<&str> {
        if self.is_decorative {
            None
        } else if let Some(ref alt) = self.alt_text {
            Some(alt.as_str())
        } else if let Some(ref title) = self.title {
            Some(title.as_str())
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessibleMediaControlDescriptor {
    pub play_pause_label: &'static str,
    pub mute_label: &'static str,
    pub seek_slider_label: &'static str,
    pub volume_level_label: String,
}

impl AccessibleMediaControlDescriptor {
    pub fn for_state(is_paused: bool, is_muted: bool, volume: f32) -> Self {
        Self {
            play_pause_label: if is_paused { "Play" } else { "Pause" },
            mute_label: if is_muted { "Unmute" } else { "Mute" },
            seek_slider_label: "Seek slider",
            volume_level_label: format!("Volume {}%", (volume * 100.0).round()),
        }
    }
}
