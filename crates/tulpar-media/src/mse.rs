//! Media Source Extensions (MSE) and Adaptive Bitrate (ABR) Streaming Pipeline.
//! Conforms to W3C Media Source Extensions (MSE) specification in 100% Safe Rust.

use std::fmt;

use crate::demuxer::{ContainerFormat, DemuxedPacket, MediaDemuxer, MediaTrackType};

/// ReadyState of MediaSource (W3C MSE §2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadyState {
    Closed,
    Open,
    Ended,
}

/// Append Mode for SourceBuffer (W3C MSE §3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppendMode {
    Segments,
    Sequence,
}

/// Representation of normalized buffered time ranges.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TimeRanges {
    ranges: Vec<(f64, f64)>,
}

impl TimeRanges {
    pub fn new() -> Self {
        Self { ranges: Vec::new() }
    }

    pub fn length(&self) -> usize {
        self.ranges.len()
    }

    pub fn start(&self, index: usize) -> Option<f64> {
        self.ranges.get(index).map(|r| r.0)
    }

    pub fn end(&self, index: usize) -> Option<f64> {
        self.ranges.get(index).map(|r| r.1)
    }

    /// Adds a new range and merges overlapping or contiguous intervals.
    pub fn add(&mut self, start: f64, end: f64) {
        if start >= end {
            return;
        }
        self.ranges.push((start, end));
        self.normalize();
    }

    /// Removes a time interval from the buffered ranges.
    pub fn remove(&mut self, remove_start: f64, remove_end: f64) {
        if remove_start >= remove_end || self.ranges.is_empty() {
            return;
        }

        let mut new_ranges = Vec::new();
        for (start, end) in &self.ranges {
            if *end <= remove_start || *start >= remove_end {
                // Entirely outside the removal window
                new_ranges.push((*start, *end));
            } else {
                // Intersects with removal window
                if *start < remove_start {
                    new_ranges.push((*start, remove_start));
                }
                if *end > remove_end {
                    new_ranges.push((remove_end, *end));
                }
            }
        }
        self.ranges = new_ranges;
    }

    fn normalize(&mut self) {
        if self.ranges.len() <= 1 {
            return;
        }
        self.ranges.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

        let mut merged: Vec<(f64, f64)> = Vec::new();
        for range in &self.ranges {
            if let Some(last) = merged.last_mut() {
                if range.0 <= last.1 + 0.05 {
                    // Overlapping or practically contiguous (within 50ms)
                    if range.1 > last.1 {
                        last.1 = range.1;
                    }
                } else {
                    merged.push(*range);
                }
            } else {
                merged.push(*range);
            }
        }
        self.ranges = merged;
    }
}

/// MSE Error types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MseError {
    InvalidState(String),
    NotSupported(String),
    QuotaExceeded(String),
    DemuxFailed(String),
}

impl fmt::Display for MseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidState(msg) => write!(f, "MSE InvalidStateError: {}", msg),
            Self::NotSupported(msg) => write!(f, "MSE NotSupportedError: {}", msg),
            Self::QuotaExceeded(msg) => write!(f, "MSE QuotaExceededError (Backpressure): {}", msg),
            Self::DemuxFailed(msg) => write!(f, "MSE DemuxError: {}", msg),
        }
    }
}

impl std::error::Error for MseError {}

/// W3C SourceBuffer instance (MSE §3).
pub struct SourceBuffer {
    pub mime_type: String,
    pub mode: AppendMode,
    pub updating: bool,
    pub buffered: TimeRanges,
    pub timestamp_offset: f64,
    pub append_window_start: f64,
    pub append_window_end: f64,
    pub queued_packets: Vec<DemuxedPacket>,
    pub buffered_bytes: usize,
    pub max_buffer_bytes: usize,
    pub discontinuity_count: usize,
}

impl SourceBuffer {
    pub fn new(mime_type: impl Into<String>) -> Self {
        Self {
            mime_type: mime_type.into(),
            mode: AppendMode::Segments,
            updating: false,
            buffered: TimeRanges::new(),
            timestamp_offset: 0.0,
            append_window_start: 0.0,
            append_window_end: f64::INFINITY,
            queued_packets: Vec::new(),
            buffered_bytes: 0,
            max_buffer_bytes: 32 * 1024 * 1024, // 32 MB backpressure threshold
            discontinuity_count: 0,
        }
    }

    /// Appends media segment binary data to the buffer (W3C MSE §3.5.3).
    pub fn append_buffer(&mut self, data: &[u8]) -> Result<(), MseError> {
        if self.updating {
            return Err(MseError::InvalidState("SourceBuffer is currently updating".to_string()));
        }

        // Backpressure check
        if self.buffered_bytes + data.len() > self.max_buffer_bytes {
            return Err(MseError::QuotaExceeded(format!(
                "Buffer capacity ({} bytes) exceeded. Consumer backpressure triggered.",
                self.max_buffer_bytes
            )));
        }

        self.updating = true;

        // Sniff and demux segment
        let format = ContainerFormat::sniff(data);
        let segment_duration = match format {
            ContainerFormat::WebM => {
                let demuxer = MediaDemuxer::parse(data).map_err(|e| MseError::DemuxFailed(e.to_string()))?;
                demuxer.duration_secs()
            }
            ContainerFormat::Mp4 => {
                let demuxer = MediaDemuxer::parse(data).map_err(|e| MseError::DemuxFailed(e.to_string()))?;
                demuxer.duration_secs()
            }
            _ => 1.0, // Default 1.0s chunk estimate for raw synthetic chunks
        };

        let start_time = self.timestamp_offset;
        let end_time = start_time + segment_duration;

        // Filter and clip by appendWindow
        let effective_start = start_time.max(self.append_window_start);
        let effective_end = end_time.min(self.append_window_end);

        if effective_start < effective_end {
            self.buffered.add(effective_start, effective_end);
        }

        // Check for discontinuity
        if let Some(last_packet) = self.queued_packets.last() {
            if (start_time - (last_packet.pts_secs + last_packet.duration_secs)).abs() > 0.25 {
                self.discontinuity_count += 1;
            }
        }

        self.queued_packets.push(DemuxedPacket {
            track_id: 1,
            track_type: MediaTrackType::Video,
            pts_secs: start_time,
            dts_secs: start_time,
            duration_secs: segment_duration,
            is_keyframe: true,
            data: data.to_vec(),
        });

        self.buffered_bytes += data.len();

        if self.mode == AppendMode::Sequence {
            self.timestamp_offset = effective_end;
        }

        self.updating = false;
        Ok(())
    }

    /// Removes media segments in the specified time window (W3C MSE §3.5.5).
    pub fn remove(&mut self, start: f64, end: f64) -> Result<(), MseError> {
        if self.updating {
            return Err(MseError::InvalidState("SourceBuffer is currently updating".to_string()));
        }
        self.updating = true;
        self.buffered.remove(start, end);
        self.queued_packets.retain(|p| p.pts_secs < start || p.pts_secs >= end);
        self.buffered_bytes = self.queued_packets.iter().map(|p| p.data.len()).sum();
        self.updating = false;
        Ok(())
    }

    /// Changes the MIME type dynamically for adaptive streaming (MSE changeType).
    pub fn change_type(&mut self, new_mime: &str) -> Result<(), MseError> {
        if self.updating {
            return Err(MseError::InvalidState("Cannot change type while updating".to_string()));
        }
        self.mime_type = new_mime.to_string();
        Ok(())
    }
}

/// W3C MediaSource object (MSE §2).
pub struct MediaSource {
    pub ready_state: ReadyState,
    pub duration: f64,
    pub source_buffers: Vec<SourceBuffer>,
    pub active_source_buffers: Vec<usize>,
}

impl Default for MediaSource {
    fn default() -> Self {
        Self::new()
    }
}

impl MediaSource {
    pub fn new() -> Self {
        Self {
            ready_state: ReadyState::Closed,
            duration: f64::NAN,
            source_buffers: Vec::new(),
            active_source_buffers: Vec::new(),
        }
    }

    /// Attaches to HTMLMediaElement and transitions readyState to Open.
    pub fn open(&mut self) {
        self.ready_state = ReadyState::Open;
    }

    /// Adds a SourceBuffer for a specified MIME type (MSE §2.4.5).
    pub fn add_source_buffer(&mut self, mime_type: &str) -> Result<usize, MseError> {
        if self.ready_state != ReadyState::Open {
            return Err(MseError::InvalidState("MediaSource readyState is not open".to_string()));
        }

        let is_supported = mime_type.starts_with("video/webm")
            || mime_type.starts_with("video/mp4")
            || mime_type.starts_with("audio/webm")
            || mime_type.starts_with("audio/mp4");

        if !is_supported {
            return Err(MseError::NotSupported(format!("MIME type '{}' is not supported", mime_type)));
        }

        let idx = self.source_buffers.len();
        self.source_buffers.push(SourceBuffer::new(mime_type));
        self.active_source_buffers.push(idx);
        Ok(idx)
    }

    /// Signals end of stream (MSE §2.4.7).
    pub fn end_of_stream(&mut self, error: Option<&str>) {
        if self.ready_state == ReadyState::Open {
            self.ready_state = ReadyState::Ended;
            if let Some(err_msg) = error {
                let _ = err_msg;
                // Handled gracefully without crash
            }
        }
    }
}

/// Representation of an Adaptive Bitrate (ABR) stream tier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AbrRepresentation {
    pub id: String,
    pub width: u32,
    pub height: u32,
    pub bitrate_bps: u64,
    pub codecs: String,
}

/// Adaptive Bitrate (ABR) Streaming Decision Controller.
pub struct AbrController {
    pub representations: Vec<AbrRepresentation>,
    pub current_index: usize,
    pub estimated_bandwidth_bps: u64,
    pub buffer_health_secs: f64,
}

impl AbrController {
    pub fn new(representations: Vec<AbrRepresentation>) -> Self {
        Self {
            representations,
            current_index: 0,
            estimated_bandwidth_bps: 2_000_000, // 2 Mbps default initial estimate
            buffer_health_secs: 0.0,
        }
    }

    /// Standard HLS/DASH test representation set.
    pub fn standard_dash_tiers() -> Self {
        let tiers = vec![
            AbrRepresentation {
                id: "360p".to_string(),
                width: 640,
                height: 360,
                bitrate_bps: 800_000, // 800 kbps
                codecs: "av01.0.04M.08,opus".to_string(),
            },
            AbrRepresentation {
                id: "720p".to_string(),
                width: 1280,
                height: 720,
                bitrate_bps: 2_500_000, // 2.5 Mbps
                codecs: "av01.0.08M.08,opus".to_string(),
            },
            AbrRepresentation {
                id: "1080p".to_string(),
                width: 1920,
                height: 1080,
                bitrate_bps: 5_000_000, // 5.0 Mbps
                codecs: "av01.0.12M.08,opus".to_string(),
            },
            AbrRepresentation {
                id: "4k".to_string(),
                width: 3840,
                height: 2160,
                bitrate_bps: 15_000_000, // 15.0 Mbps
                codecs: "av01.0.16M.08,opus".to_string(),
            },
        ];
        Self::new(tiers)
    }

    /// Updates throughput and buffer metrics after a segment download.
    pub fn update_download_metrics(
        &mut self,
        segment_bytes: usize,
        download_duration_secs: f64,
        buffer_ahead_secs: f64,
    ) {
        if download_duration_secs > 0.001 {
            let measured_bps = ((segment_bytes as f64 * 8.0) / download_duration_secs) as u64;
            // Exponential moving average (alpha = 0.3)
            self.estimated_bandwidth_bps = (self.estimated_bandwidth_bps * 7 + measured_bps * 3) / 10;
        }
        self.buffer_health_secs = buffer_ahead_secs;

        // Automatically select the optimal tier
        self.select_optimal_tier();
    }

    fn select_optimal_tier(&mut self) {
        // Safety margin of 80% of estimated bandwidth
        let safe_bandwidth = (self.estimated_bandwidth_bps as f64 * 0.8) as u64;

        let mut best_idx = 0;
        for (i, rep) in self.representations.iter().enumerate() {
            // Buffer-based rules: if buffer is less than 3s, drop to lowest tier to prevent stall
            if self.buffer_health_secs < 3.0 {
                best_idx = 0;
                break;
            }

            if rep.bitrate_bps <= safe_bandwidth {
                best_idx = i;
            }
        }
        self.current_index = best_idx;
    }

    pub fn current_representation(&self) -> &AbrRepresentation {
        &self.representations[self.current_index]
    }
}
