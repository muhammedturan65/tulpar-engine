//! Tulpar Engine Media Pipeline, Codecs, A/V Clock Sync, and WebAudio.
//! Implements Milestone M020 in 100% Safe Rust per ADR-0014.

pub mod autoplay;
pub mod codec;
pub mod demuxer;
pub mod fuzz;
pub mod hardware;
pub mod mse;
pub mod sync;
pub mod webaudio;
pub mod webrtc;

pub use autoplay::{AutoplayDecision, AutoplayPolicyEngine, UserActivationTracker};
pub use codec::{
    AudioFrame, CodecLicensingTier, CodecMatrixEntry, CodecSupportStatus, MediaCodec,
    MediaCodecMatrix, MediaDecoder, VideoFrame,
};
pub use demuxer::{
    ContainerFormat, DemuxedPacket, DemuxedTrack, DemuxerError, MediaDemuxer, MediaTrackType,
};
pub use fuzz::{FuzzOutcome, MediaFuzzEngine};
pub use hardware::{
    CodecProfile, DecodeMethod, EmeAccessResult, EmePolicyGate, HardwareVideoDecoder,
    MediaResourceQuota, PlatformCodecDescriptor, PlatformCodecMatrix, PlatformHardwareBackend,
};
pub use mse::{
    AbrController, AbrRepresentation, AppendMode, MediaSource, MseError, ReadyState, SourceBuffer,
    TimeRanges,
};
pub use sync::{AudioVideoSyncEngine, SyncAction};
pub use webaudio::{
    AudioContext, AudioContextState, AudioNode, AudioNodeKind, OscillatorType, AUDIO_QUANTUM_SIZE,
};
pub use webrtc::{
    DtlsSrtpEngine, DtlsSrtpState, IceCandidatePrivacyFilter, JitterBuffer, RTCDataChannel,
    RTCPeerConnection, RtcDataChannelState, RtcIceCandidate, RtcIceConnectionState,
    RtcIceGatheringState, RtcSessionDescription, RtcSignalingState, RtpPacket, SdpType,
    StunMessage, WebRtcError,
};
