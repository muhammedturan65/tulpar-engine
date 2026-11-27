//! Media Autoplay Policy and User Activation Enforcement.
//! Conforms to WHATWG and W3C Autoplay policy guidelines in 100% Safe Rust.

use std::time::{Duration, Instant};

/// Autoplay permission result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoplayDecision {
    /// Playback is allowed immediately.
    Allowed,
    /// Playback is rejected because audible autoplay requires user activation.
    BlockedRequiresUserGesture,
}

/// User activation state tracking transient user gestures (clicks, taps, keypresses).
#[derive(Debug, Clone)]
pub struct UserActivationTracker {
    last_activation: Option<Instant>,
    transient_window: Duration,
}

impl Default for UserActivationTracker {
    fn default() -> Self {
        Self::new(Duration::from_secs(5))
    }
}

impl UserActivationTracker {
    pub fn new(transient_window: Duration) -> Self {
        Self {
            last_activation: None,
            transient_window,
        }
    }

    /// Records a new user gesture event (click, keydown, touch).
    pub fn trigger_user_gesture(&mut self) {
        self.last_activation = Some(Instant::now());
    }

    /// Checks if a transient user activation is currently active.
    pub fn has_transient_activation(&self) -> bool {
        if let Some(t) = self.last_activation {
            t.elapsed() <= self.transient_window
        } else {
            false
        }
    }

    /// Consumes the transient activation (one-shot activation).
    pub fn consume_transient_activation(&mut self) -> bool {
        if self.has_transient_activation() {
            self.last_activation = None;
            true
        } else {
            false
        }
    }
}

/// Autoplay policy engine determining whether a media playback request can proceed.
#[derive(Debug, Clone, Default)]
pub struct AutoplayPolicyEngine {
    activation_tracker: UserActivationTracker,
}

impl AutoplayPolicyEngine {
    pub fn new() -> Self {
        Self {
            activation_tracker: UserActivationTracker::default(),
        }
    }

    pub fn tracker_mut(&mut self) -> &mut UserActivationTracker {
        &mut self.activation_tracker
    }

    /// Evaluates whether an audio/video element is permitted to autoplay.
    pub fn can_autoplay(&self, is_muted: bool, volume: f32) -> AutoplayDecision {
        // 1. Muted playback is ALWAYS permitted per WHATWG autoplay specification
        if is_muted || volume <= 0.0 {
            return AutoplayDecision::Allowed;
        }

        // 2. Audible playback requires transient user activation
        if self.activation_tracker.has_transient_activation() {
            AutoplayDecision::Allowed
        } else {
            AutoplayDecision::BlockedRequiresUserGesture
        }
    }
}
