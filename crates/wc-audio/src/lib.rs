pub mod captions;
pub mod dsp;
pub mod engine;
pub mod lv2_host;
pub mod stems;

pub use captions::{LiveCaptionCue, LiveCaptionsEngine, WhisperRuntimeStatus, detect_whisper_runtime};
pub use dsp::{
    BiquadCoeffs, ChannelMeter, DspChain, EbuR128Meter, LoudnessTelemetry, SAMPLE_RATE,
    StereoSample, db_to_linear, evaluate_eq_response_db, linear_to_db,
};
pub use engine::{AudioEngine, AudioMetersSnapshot, AudioSourceSpec, ChannelMixRequest};
pub use lv2_host::{DiscoveredLv2Plugin, discover_lv2_plugins, is_gst_lv2_host_available};
pub use stems::MultitrackStemRecorder;
