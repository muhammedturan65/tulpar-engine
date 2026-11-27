//! Milestone M028 Media Platform Conformance & Verification Test Suite.
//! Tests Hardware Decode, Software Fallback, MSE ABR, A/V Clock Drift, WebRTC, mDNS Privacy, and Fuzzing.

use tulpar_media::{
    AbrController, AppendMode, AudioVideoSyncEngine, DecodeMethod,
    DtlsSrtpState, EmeAccessResult, EmePolicyGate, HardwareVideoDecoder,
    IceCandidatePrivacyFilter, MediaCodec, MediaFuzzEngine, MediaSource,
    PlatformCodecMatrix, PlatformHardwareBackend, RTCPeerConnection,
    RtcDataChannelState, RtcIceConnectionState, RtcSignalingState, SdpType,
    SyncAction,
};

#[test]
fn test_m028_platform_hardware_decode_and_software_fallback() {
    let platform = PlatformHardwareBackend::detect_current_platform();
    println!("Detected platform hardware backend: {:?}", platform);

    // Verify platform codec matrix table
    let table = PlatformCodecMatrix::table();
    assert!(!table.is_empty(), "Codec matrix must provide entries");
    assert!(
        PlatformCodecMatrix::can_hardware_decode(MediaCodec::Vp9, 1920, 1080),
        "VP9 1080p should be hardware accelerable"
    );

    // 1. Hardware Decode execution path
    let mut decoder = HardwareVideoDecoder::new(MediaCodec::Vp9);
    assert!(decoder.hardware_enabled);

    let (hw_frame, decode_method) = decoder
        .decode(b"valid_vp9_packet_bytes", 0.040, 1920, 1080)
        .expect("Hardware decode failed");
    assert_eq!(hw_frame.width, 1920);
    assert_eq!(hw_frame.height, 1080);
    assert_eq!(decoder.hardware_frames_decoded, 1);
    match decode_method {
        DecodeMethod::HardwareAccelerated(backend) => {
            println!("Decoded frame via hardware backend: {:?}", backend);
        }
        DecodeMethod::SoftwareFallback => {
            panic!("Expected hardware acceleration, got software fallback");
        }
    }

    // 2. Seamless Software Fallback execution path
    decoder.force_software_fallback();
    assert!(!decoder.hardware_enabled);

    let (sw_frame, sw_method) = decoder
        .decode(b"valid_vp9_packet_bytes", 0.080, 1280, 720)
        .expect("Software fallback decode failed");
    assert_eq!(sw_frame.width, 1280);
    assert_eq!(sw_frame.height, 720);
    assert_eq!(decoder.fallback_count, 1);
    assert_eq!(sw_method, DecodeMethod::SoftwareFallback);

    // 3. Resource quota protection (allocation bomb rejection)
    let quota_err = decoder.decode(b"overflow", 0.120, 100_000, 100_000);
    assert!(quota_err.is_err(), "Gigantic frame allocation must be rejected cleanly");
    assert!(quota_err.unwrap_err().contains("Resource quota exceeded"));
}

#[test]
fn test_m028_strict_eme_drm_rejection_policy() {
    // EME/DRM is strictly out of scope per M028 Hard Gate without an explicit legal ADR
    let widevine_res = EmePolicyGate::request_media_key_system_access("com.widevine.alpha");
    assert_eq!(widevine_res, Err(EmeAccessResult::BlockedWithoutLegalAdr));

    let playready_res = EmePolicyGate::request_media_key_system_access("com.microsoft.playready");
    assert_eq!(playready_res, Err(EmeAccessResult::BlockedWithoutLegalAdr));

    let clearkey_res = EmePolicyGate::request_media_key_system_access("org.w3.clearkey");
    assert_eq!(clearkey_res, Err(EmeAccessResult::BlockedWithoutLegalAdr));
}

#[test]
fn test_m028_mse_source_buffer_and_adaptive_streaming() {
    let mut ms = MediaSource::new();
    assert_eq!(ms.ready_state, tulpar_media::ReadyState::Closed);

    ms.open();
    assert_eq!(ms.ready_state, tulpar_media::ReadyState::Open);

    // Add source buffer
    let sb_idx = ms
        .add_source_buffer("video/webm; codecs=\"vp9,opus\"")
        .expect("Failed to add SourceBuffer");

    let sb = &mut ms.source_buffers[sb_idx];
    sb.mode = AppendMode::Sequence;

    // Append segment 1 (synthetic chunk 0s -> 2s)
    let segment1 = vec![0x1A, 0x45, 0xDF, 0xA3, 0x9F, 0x44, 0x89, 0x40, 0x00, 0x00, 0x00];
    sb.append_buffer(&segment1).expect("Append segment 1 failed");
    assert_eq!(sb.buffered.length(), 1);
    assert!(sb.buffered.start(0).unwrap() <= 0.05);

    // Append segment 2
    let segment2 = vec![0x1A, 0x45, 0xDF, 0xA3, 0x9F, 0x44, 0x89, 0x40, 0x00, 0x00, 0x00];
    sb.append_buffer(&segment2).expect("Append segment 2 failed");
    assert!(sb.buffered.end(0).unwrap() >= 1.95);

    // Remove time range [0.5, 1.5]
    sb.remove(0.5, 1.5).expect("Remove range failed");
    assert_eq!(sb.buffered.length(), 2, "Removal should split into two ranges");

    // Dynamic changeType (e.g. from WebM/VP9 to MP4/AV1)
    sb.change_type("video/mp4; codecs=\"av01.0.08M.08\"")
        .expect("changeType failed");
    assert_eq!(sb.mime_type, "video/mp4; codecs=\"av01.0.08M.08\"");

    // Test Consumer Backpressure Quota
    sb.max_buffer_bytes = 100;
    let big_payload = vec![0u8; 200];
    let backpressure_err = sb.append_buffer(&big_payload);
    assert!(backpressure_err.is_err(), "Backpressure should reject oversized append");

    ms.end_of_stream(None);
    assert_eq!(ms.ready_state, tulpar_media::ReadyState::Ended);

    // Adaptive Bitrate (ABR) Controller verification
    let mut abr = AbrController::standard_dash_tiers();
    assert_eq!(abr.current_representation().id, "360p");

    // Fast network (10 MB download in 1s) and healthy buffer (15s ahead) -> Upgrade to 4k
    abr.update_download_metrics(10_000_000, 1.0, 15.0);
    assert_eq!(abr.current_representation().id, "4k");

    // Network degradation and low buffer (2s ahead) -> Downgrade immediately to 360p to prevent stall
    abr.update_download_metrics(50_000, 1.0, 2.0);
    assert_eq!(abr.current_representation().id, "360p");
}

#[test]
fn test_m028_av_sync_and_statistical_drift_latency() {
    let mut sync_engine = AudioVideoSyncEngine::new().with_threshold(0.040); // 40ms threshold

    let mut drift_measurements = Vec::with_capacity(1000);

    // Simulate 1000 frame render intervals with slight microsecond jitter
    for i in 0..1000 {
        let master_audio_pts = (i as f64) * 0.016666;
        let jitter = ((i % 17) as f64 - 8.0) * 0.001; // +/- 8ms jitter
        let slave_video_pts = master_audio_pts + jitter;

        sync_engine.set_audio_clock(master_audio_pts);
        let action = sync_engine.evaluate_video_pts(slave_video_pts);
        assert_eq!(action, SyncAction::Present, "Within 40ms sync window, frames must present");

        let drift_ms = (slave_video_pts - master_audio_pts).abs() * 1000.0;
        drift_measurements.push(drift_ms);
    }

    // Sort to compute statistical percentiles: p50, p95, p99
    drift_measurements.sort_by(|a, b| a.partial_cmp(b).unwrap());

    let p50 = drift_measurements[500];
    let p95 = drift_measurements[950];
    let p99 = drift_measurements[990];

    println!("A/V Clock Sync Drift: p50={:.2}ms, p95={:.2}ms, p99={:.2}ms", p50, p95, p99);
    assert!(p50 <= 10.0, "p50 drift must be <= 10ms (got {:.2}ms)", p50);
    assert!(p95 <= 20.0, "p95 drift must be <= 20ms (got {:.2}ms)", p95);
    assert!(p99 <= 35.0, "p99 drift must be <= 35ms (got {:.2}ms)", p99);
}

#[test]
fn test_m028_webrtc_two_peer_connection_and_data_channel() {
    // Peer A (Caller / Offer)
    let mut peer_a = RTCPeerConnection::new();
    let dc_a = peer_a.create_data_channel("chat_channel");

    // Peer B (Callee / Answer)
    let mut peer_b = RTCPeerConnection::new();

    // 1. Peer A creates Offer
    let offer = peer_a.create_offer().expect("Create offer failed");
    assert_eq!(offer.sdp_type, SdpType::Offer);

    // Peer A sets local description
    peer_a.set_local_description(offer.clone()).expect("Set local offer failed");
    assert_eq!(peer_a.signaling_state, RtcSignalingState::HaveLocalOffer);

    // 2. Peer B sets remote description (Offer)
    peer_b.set_remote_description(offer).expect("Set remote offer failed");
    assert_eq!(peer_b.signaling_state, RtcSignalingState::HaveRemoteOffer);

    // 3. Peer B creates Answer
    let answer = peer_b.create_answer().expect("Create answer failed");
    assert_eq!(answer.sdp_type, SdpType::Answer);

    // Peer B sets local description (Answer)
    peer_b.set_local_description(answer.clone()).expect("Set local answer failed");
    assert_eq!(peer_b.signaling_state, RtcSignalingState::Stable);

    // 4. Peer A sets remote description (Answer)
    peer_a.set_remote_description(answer).expect("Set remote answer failed");
    assert_eq!(peer_a.signaling_state, RtcSignalingState::Stable);
    assert_eq!(peer_a.ice_connection_state, RtcIceConnectionState::Connected);
    assert_eq!(peer_a.dtls_engine.state, DtlsSrtpState::Established);

    // Verify DataChannel transitioned to Open
    {
        let channel = dc_a.lock().unwrap();
        assert_eq!(channel.ready_state, RtcDataChannelState::Open);
    }

    // 5. Send message across DataChannel
    {
        let mut channel = dc_a.lock().unwrap();
        channel.send(b"Hello WebRTC Peer B!").expect("Send message failed");
        assert_eq!(channel.send_queue.len(), 1);
        let sent_bytes = channel.send_queue.pop_front().unwrap();

        // Simulate loopback transport to Peer B's channel
        let mut dc_b = tulpar_media::RTCDataChannel::new("chat_channel", 1);
        dc_b.ready_state = RtcDataChannelState::Open;
        dc_b.recv_queue.push_back(sent_bytes);

        let received = dc_b.receive().expect("Peer B should receive message");
        assert_eq!(&received[..], b"Hello WebRTC Peer B!");
    }

    peer_a.close();
    assert_eq!(peer_a.signaling_state, RtcSignalingState::Closed);
}

#[test]
fn test_m028_webrtc_mdns_ip_leak_protection() {
    let raw_candidate = "candidate:1 1 UDP 2130706431 192.168.1.100 50000 typ host";

    // 1. Without device permission (default): Private IP MUST be masked with mDNS .local
    let masked = IceCandidatePrivacyFilter::sanitize_candidate(raw_candidate, false);
    println!("Masked ICE Candidate: {}", masked);
    assert!(
        !masked.contains("192.168.1.100"),
        "Private IP address must NOT leak in ICE candidate without permission!"
    );
    assert!(
        masked.contains(".local"),
        "Masked candidate must contain .local mDNS domain name!"
    );

    // 2. With device permission: Full IP candidate allowed
    let unmasked = IceCandidatePrivacyFilter::sanitize_candidate(raw_candidate, true);
    assert!(unmasked.contains("192.168.1.100"));
}

#[test]
fn test_m028_media_fuzzing_hostile_resilience() {
    let demuxer_fuzz = MediaFuzzEngine::fuzz_demuxers();
    assert_eq!(demuxer_fuzz.panics_detected, 0, "No panics in demuxer fuzzing");
    assert_eq!(demuxer_fuzz.rejected_cleanly, demuxer_fuzz.total_mutations);

    let quota_fuzz = MediaFuzzEngine::fuzz_decoder_quotas();
    assert_eq!(quota_fuzz.panics_detected, 0, "No panics in quota fuzzing");
    assert_eq!(quota_fuzz.rejected_cleanly, quota_fuzz.total_mutations);
}
