//! HTML5 Audio/Video Element Lifecycle, Media Clock, and Codec/Container Matrix.
//!
//! Provides codec and patent licensing risk assessment, HTMLMediaElement state machine,
//! and playback synchronization timeline (MediaClock).

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaContainerFormat {
    Mp4,
    WebM,
    Ogg,
    Wav,
    Mp3,
    Unknown,
}

impl MediaContainerFormat {
    pub fn mime_type(&self) -> &'static str {
        match self {
            Self::Mp4 => "video/mp4",
            Self::WebM => "video/webm",
            Self::Ogg => "video/ogg",
            Self::Wav => "audio/wav",
            Self::Mp3 => "audio/mpeg",
            Self::Unknown => "application/octet-stream",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodecLicensingTier {
    /// Fully open standard, royalty-free, unencumbered (preferred by Tulpar Engine).
    OpenAndRoyaltyFree,
    /// Standardized with expired historical patents (unencumbered in modern practice).
    PatentsExpired,
    /// Patent-encumbered; requires MPEG LA / Via Licensing or platform decoder delegation.
    PatentEncumbered,
}

impl fmt::Display for CodecLicensingTier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OpenAndRoyaltyFree => write!(f, "Open & Royalty-Free"),
            Self::PatentsExpired => write!(f, "Patents Expired"),
            Self::PatentEncumbered => write!(f, "Patent-Encumbered (Platform Delegated)"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct MediaCodecEntry {
    pub name: &'static str,
    pub media_type: &'static str, // Video or Audio
    pub licensing_tier: CodecLicensingTier,
    pub container: &'static str,
    pub status: &'static str,
    pub patent_pool_notes: &'static str,
}

pub struct MediaCodecMatrix;

impl MediaCodecMatrix {
    pub fn entries() -> Vec<MediaCodecEntry> {
        vec![
            MediaCodecEntry {
                name: "VP8",
                media_type: "Video",
                licensing_tier: CodecLicensingTier::OpenAndRoyaltyFree,
                container: "WebM",
                status: "Standard open video codec",
                patent_pool_notes: "Google royalty-free grant; RFC 6386",
            },
            MediaCodecEntry {
                name: "VP9",
                media_type: "Video",
                licensing_tier: CodecLicensingTier::OpenAndRoyaltyFree,
                container: "WebM",
                status: "High-efficiency open video codec",
                patent_pool_notes: "Google royalty-free grant",
            },
            MediaCodecEntry {
                name: "AV1",
                media_type: "Video",
                licensing_tier: CodecLicensingTier::OpenAndRoyaltyFree,
                container: "WebM / MP4",
                status: "Next-gen open video codec",
                patent_pool_notes: "Alliance for Open Media (AOMedia) royalty-free patent license",
            },
            MediaCodecEntry {
                name: "Opus",
                media_type: "Audio",
                licensing_tier: CodecLicensingTier::OpenAndRoyaltyFree,
                container: "WebM / Ogg",
                status: "Primary high-fidelity audio codec",
                patent_pool_notes: "IETF RFC 6716; royalty-free Xiph.Org/Skype/Mozilla",
            },
            MediaCodecEntry {
                name: "Vorbis",
                media_type: "Audio",
                licensing_tier: CodecLicensingTier::OpenAndRoyaltyFree,
                container: "Ogg / WebM",
                status: "Legacy open audio codec",
                patent_pool_notes: "Xiph.Org unencumbered license",
            },
            MediaCodecEntry {
                name: "PCM / WAV",
                media_type: "Audio",
                licensing_tier: CodecLicensingTier::OpenAndRoyaltyFree,
                container: "WAV",
                status: "Uncompressed raw audio",
                patent_pool_notes: "Unencumbered public standard",
            },
            MediaCodecEntry {
                name: "FLAC",
                media_type: "Audio",
                licensing_tier: CodecLicensingTier::OpenAndRoyaltyFree,
                container: "Ogg / FLAC",
                status: "Lossless open audio codec",
                patent_pool_notes: "Xiph.Org Foundation royalty-free standard",
            },
            MediaCodecEntry {
                name: "MP3",
                media_type: "Audio",
                licensing_tier: CodecLicensingTier::PatentsExpired,
                container: "MP3",
                status: "Standard audio playback",
                patent_pool_notes: "Fraunhofer patents expired globally (April 2017)",
            },
            MediaCodecEntry {
                name: "H.264 (AVC)",
                media_type: "Video",
                licensing_tier: CodecLicensingTier::PatentEncumbered,
                container: "MP4",
                status: "Supported via OS platform decoders or Cisco OpenH264 binary",
                patent_pool_notes:
                    "MPEG LA patent pool; royalty obligations for commercial software dist",
            },
            MediaCodecEntry {
                name: "AAC",
                media_type: "Audio",
                licensing_tier: CodecLicensingTier::PatentEncumbered,
                container: "MP4",
                status: "Supported via OS platform audio decoders",
                patent_pool_notes: "Via Licensing / MPEG LA patent pool",
            },
        ]
    }
}

/// WHATWG HTMLMediaElement NetworkState.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkState {
    Empty = 0,
    Idle = 1,
    Loading = 2,
    NoSource = 3,
}

/// WHATWG HTMLMediaElement ReadyState.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadyState {
    HaveNothing = 0,
    HaveMetadata = 1,
    HaveCurrentData = 2,
    HaveFutureData = 3,
    HaveEnoughData = 4,
}

/// Playback synchronization clock for audio/video presentation timestamps.
#[derive(Debug, Clone)]
pub struct MediaClock {
    current_time_secs: f64,
    playback_rate: f64,
    is_paused: bool,
}

impl Default for MediaClock {
    fn default() -> Self {
        Self {
            current_time_secs: 0.0,
            playback_rate: 1.0,
            is_paused: true,
        }
    }
}

impl MediaClock {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn current_time(&self) -> f64 {
        self.current_time_secs
    }

    pub fn set_current_time(&mut self, time_secs: f64) {
        if time_secs >= 0.0 {
            self.current_time_secs = time_secs;
        }
    }

    pub fn playback_rate(&self) -> f64 {
        self.playback_rate
    }

    pub fn set_playback_rate(&mut self, rate: f64) {
        if rate > 0.0 && rate <= 16.0 {
            self.playback_rate = rate;
        }
    }

    pub fn is_paused(&self) -> bool {
        self.is_paused
    }

    pub fn play(&mut self) {
        self.is_paused = false;
    }

    pub fn pause(&mut self) {
        self.is_paused = true;
    }

    pub fn advance_time(&mut self, delta_secs: f64, duration: f64) {
        if !self.is_paused {
            self.current_time_secs =
                (self.current_time_secs + delta_secs * self.playback_rate).min(duration);
            if self.current_time_secs >= duration {
                self.is_paused = true;
            }
        }
    }
}

/// Representation of an HTMLMediaElement (audio or video).
#[derive(Debug, Clone)]
pub struct MediaElement {
    pub src: String,
    pub is_video: bool,
    pub duration: f64,
    pub clock: MediaClock,
    pub network_state: NetworkState,
    pub ready_state: ReadyState,
    pub volume: f32,
    pub muted: bool,
    pub width: usize,
    pub height: usize,
    pub has_controls: bool,
}

impl MediaElement {
    pub fn new_video(src: impl Into<String>, duration: f64, width: usize, height: usize) -> Self {
        Self {
            src: src.into(),
            is_video: true,
            duration: duration.max(0.0),
            clock: MediaClock::new(),
            network_state: NetworkState::Idle,
            ready_state: ReadyState::HaveMetadata,
            volume: 1.0,
            muted: false,
            width,
            height,
            has_controls: true,
        }
    }

    pub fn new_audio(src: impl Into<String>, duration: f64) -> Self {
        Self {
            src: src.into(),
            is_video: false,
            duration: duration.max(0.0),
            clock: MediaClock::new(),
            network_state: NetworkState::Idle,
            ready_state: ReadyState::HaveMetadata,
            volume: 1.0,
            muted: false,
            width: 300,
            height: 32,
            has_controls: true,
        }
    }

    pub fn play(&mut self) {
        self.clock.play();
        self.ready_state = ReadyState::HaveEnoughData;
    }

    pub fn pause(&mut self) {
        self.clock.pause();
    }

    pub fn is_paused(&self) -> bool {
        self.clock.is_paused()
    }

    pub fn current_time(&self) -> f64 {
        self.clock.current_time()
    }

    pub fn seek(&mut self, time_secs: f64) {
        self.clock.set_current_time(time_secs.min(self.duration));
    }

    pub fn set_volume(&mut self, vol: f32) {
        self.volume = vol.clamp(0.0, 1.0);
    }

    pub fn tick(&mut self, delta_secs: f64) {
        self.clock.advance_time(delta_secs, self.duration);
    }
}
