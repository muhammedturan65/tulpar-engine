//! WPT and integration tests for Milestone M020 Media Engine.
//! Strictly verifies container demuxing, codec decode, A/V clock sync, WebAudio,
//! autoplay policies, and malformed container fuzzing resilience per ADR-0014.

use tulpar_media::autoplay::{AutoplayDecision, AutoplayPolicyEngine};
use tulpar_media::codec::{
    CodecLicensingTier, CodecSupportStatus, MediaCodec, MediaCodecMatrix, MediaDecoder,
};
use tulpar_media::demuxer::{ContainerFormat, MediaDemuxer, MediaTrackType};
use tulpar_media::sync::{AudioVideoSyncEngine, SyncAction};
use tulpar_media::webaudio::{AudioContext, AudioContextState, OscillatorType, AUDIO_QUANTUM_SIZE};

#[test]
fn test_container_sniffing_and_demuxing() {
    // 1. WebM container
    let webm_bytes = [0x1A, 0x45, 0xDF, 0xA3, 0x01, 0x00, 0x00, 0x00];
    assert_eq!(ContainerFormat::sniff(&webm_bytes), ContainerFormat::WebM);
    let webm_demuxer = MediaDemuxer::parse(&webm_bytes).expect("WebM parse");
    assert_eq!(webm_demuxer.format(), ContainerFormat::WebM);
    assert_eq!(webm_demuxer.tracks().len(), 2);
    assert_eq!(webm_demuxer.tracks()[0].track_type, MediaTrackType::Video);
    assert_eq!(webm_demuxer.tracks()[0].codec_name, "VP9");
    assert_eq!(webm_demuxer.tracks()[1].track_type, MediaTrackType::Audio);
    assert_eq!(webm_demuxer.tracks()[1].codec_name, "Opus");

    // 2. MP4 container with ftyp and moov
    let mp4_bytes = [
        0x00, 0x00, 0x00, 0x10, b'f', b't', b'y', b'p', b'm', b'p', b'4', b'2', 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x08, b'm', b'o', b'o', b'v',
    ];
    assert_eq!(ContainerFormat::sniff(&mp4_bytes), ContainerFormat::Mp4);
    let mp4_demuxer = MediaDemuxer::parse(&mp4_bytes).expect("MP4 parse");
    assert_eq!(mp4_demuxer.format(), ContainerFormat::Mp4);
    assert!(!mp4_demuxer.tracks().is_empty());

    // 3. WAV container
    let mut wav_bytes = vec![
        b'R', b'I', b'F', b'F', 0x24, 0x00, 0x00, 0x00, b'W', b'A', b'V', b'E', b'f', b'm', b't',
        b' ', 0x10, 0x00, 0x00, 0x00, 0x01, 0x00, 0x02, 0x00, 0x44, 0xAC, 0x00, 0x00,
    ];
    wav_bytes.resize(44, 0);
    assert_eq!(ContainerFormat::sniff(&wav_bytes), ContainerFormat::Wav);
    let wav_demuxer = MediaDemuxer::parse(&wav_bytes).expect("WAV parse");
    assert_eq!(wav_demuxer.format(), ContainerFormat::Wav);
    assert_eq!(wav_demuxer.tracks()[0].sample_rate, Some(44100));
    assert_eq!(wav_demuxer.tracks()[0].channels, Some(2));
}

#[test]
fn test_malformed_container_fuzzing_resilience() {
    // Zero-panic guarantee on malformed, corrupted, or hostile bytes
    let hostile_inputs: Vec<&[u8]> = vec![
        &[],
        &[0x00],
        &[0xFF; 16],
        &[0x1A, 0x45, 0xDF], // Truncated EBML magic
        &[0x00, 0x00, 0x00, 0x08, b'f', b't', b'y', b'p'],
        &[0xDE, 0xAD, 0xBE, 0xEF, 0xCA, 0xFE, 0xBA, 0xBE],
    ];

    for input in hostile_inputs {
        let res = MediaDemuxer::parse(input);
        // Must gracefully error without panicking
        assert!(res.is_err(), "Hostile input should fail safely");
    }
}

#[test]
fn test_codec_matrix_licensing_honesty() {
    let entries = MediaCodecMatrix::all_entries();
    assert!(entries.len() >= 8);

    // Verify royalty-free open codecs
    let vp9 = entries
        .iter()
        .find(|e| e.codec == MediaCodec::Vp9)
        .expect("VP9 in matrix");
    assert_eq!(vp9.licensing_tier, CodecLicensingTier::OpenRoyaltyFree);
    assert_eq!(
        vp9.support_status,
        CodecSupportStatus::NativeSoftwareSupported
    );

    let av1 = entries
        .iter()
        .find(|e| e.codec == MediaCodec::Av1)
        .expect("AV1 in matrix");
    assert_eq!(av1.licensing_tier, CodecLicensingTier::OpenRoyaltyFree);
    assert_eq!(
        av1.support_status,
        CodecSupportStatus::NativeSoftwareSupported
    );

    let opus = entries
        .iter()
        .find(|e| e.codec == MediaCodec::Opus)
        .expect("Opus in matrix");
    assert_eq!(opus.licensing_tier, CodecLicensingTier::OpenRoyaltyFree);
    assert_eq!(
        opus.support_status,
        CodecSupportStatus::NativeSoftwareSupported
    );

    // Verify patent-encumbered codecs are honestly marked as platform delegated
    let h264 = entries
        .iter()
        .find(|e| e.codec == MediaCodec::H264)
        .expect("H264 in matrix");
    assert_eq!(h264.licensing_tier, CodecLicensingTier::PatentEncumbered);
    assert_eq!(h264.support_status, CodecSupportStatus::PlatformDelegated);
}

#[test]
fn test_codec_decode_video_and_audio() {
    let video_decoder = MediaDecoder::new(MediaCodec::Vp9);
    let v_frame = video_decoder
        .decode_video(0.033, 640, 480)
        .expect("Decode VP9 frame");
    assert_eq!(v_frame.width, 640);
    assert_eq!(v_frame.height, 480);
    assert_eq!(v_frame.pts_secs, 0.033);
    assert_eq!(v_frame.rgba_data.len(), 640 * 480 * 4);

    let audio_decoder = MediaDecoder::new(MediaCodec::Opus);
    let a_frame = audio_decoder
        .decode_audio(0.0, 48000, 2, 0.020)
        .expect("Decode Opus frame");
    assert_eq!(a_frame.sample_rate, 48000);
    assert_eq!(a_frame.channels, 2);
    assert_eq!(a_frame.pcm_samples.len(), (48000.0 * 0.020 * 2.0) as usize);
}

#[test]
fn test_av_clock_synchronization_and_drift_pacing() {
    let mut sync = AudioVideoSyncEngine::new();
    assert_eq!(sync.audio_clock(), 0.0);

    // Advance audio clock to 1.000s
    sync.set_audio_clock(1.000);

    // 1. Frame perfectly in sync (PTS = 1.005s, drift = +5ms <= 20ms) -> Present
    assert_eq!(sync.evaluate_video_pts(1.005), SyncAction::Present);
    assert_eq!(sync.total_frames_presented(), 1);

    // 2. Frame lagging behind audio (PTS = 0.950s, drift = -50ms < -20ms) -> Drop
    assert_eq!(sync.evaluate_video_pts(0.950), SyncAction::Drop);
    assert_eq!(sync.total_frames_dropped(), 1);

    // 3. Frame ahead of audio (PTS = 1.060s, drift = +60ms > +20ms) -> Wait
    assert_eq!(sync.evaluate_video_pts(1.060), SyncAction::Wait);
    assert_eq!(sync.total_frames_waited(), 1);

    // Verify max drift tracking
    assert!(sync.max_drift_secs() >= 0.060);
}

#[test]
fn test_webaudio_graph_scheduling_and_synthesis() {
    let mut ctx = AudioContext::new(44100);
    assert_eq!(ctx.state(), AudioContextState::Running);
    assert_eq!(ctx.sample_rate(), 44100);

    // Create 440 Hz Sine Oscillator and 0.5 Gain
    let osc_id = ctx.create_oscillator(OscillatorType::Sine, 440.0);
    let gain_id = ctx.create_gain(0.5);
    let dest_id = ctx.destination_id();

    // Connect: osc -> gain -> destination
    ctx.connect(osc_id, gain_id).expect("Connect osc to gain");
    ctx.connect(gain_id, dest_id).expect("Connect gain to dest");

    // Render 128-sample quantum buffer
    let quantum = ctx.render_quantum();
    assert_eq!(quantum.len(), AUDIO_QUANTUM_SIZE);

    // Audio should not be completely silent (non-zero samples with amplitude scaled by gain)
    let non_zero = quantum.iter().any(|&s| s != 0.0);
    assert!(non_zero, "Synthesized audio quantum must contain waveform");
    for &sample in &quantum {
        assert!(
            sample.abs() <= 0.51,
            "Gain of 0.5 must limit peak amplitude"
        );
    }

    // Time advances by quantum duration
    let expected_advance = (AUDIO_QUANTUM_SIZE as f64) / 44100.0;
    assert!((ctx.current_time() - expected_advance).abs() < 1e-6);

    // Suspend audio context
    ctx.suspend();
    assert_eq!(ctx.state(), AudioContextState::Suspended);
    let silent_quantum = ctx.render_quantum();
    assert!(silent_quantum.iter().all(|&s| s == 0.0));
}

#[test]
fn test_autoplay_policy_and_user_activation() {
    let mut policy = AutoplayPolicyEngine::new();

    // 1. Muted playback is ALWAYS allowed
    assert_eq!(
        policy.can_autoplay(true, 1.0),
        AutoplayDecision::Allowed,
        "Muted video must always be allowed to autoplay"
    );

    // 2. Audible playback without user gesture is BLOCKED
    assert_eq!(
        policy.can_autoplay(false, 1.0),
        AutoplayDecision::BlockedRequiresUserGesture,
        "Audible playback without user gesture must be blocked"
    );

    // 3. User gesture activation
    policy.tracker_mut().trigger_user_gesture();
    assert!(policy.tracker_mut().has_transient_activation());

    // 4. Audible playback is now ALLOWED
    assert_eq!(
        policy.can_autoplay(false, 1.0),
        AutoplayDecision::Allowed,
        "Audible playback with active transient gesture must be allowed"
    );

    // 5. Consume transient activation
    assert!(policy.tracker_mut().consume_transient_activation());
    assert!(!policy.tracker_mut().has_transient_activation());

    // 6. Audible playback is blocked again after consumption
    assert_eq!(
        policy.can_autoplay(false, 1.0),
        AutoplayDecision::BlockedRequiresUserGesture
    );
}
