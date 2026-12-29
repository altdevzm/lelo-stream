pub mod church_remote;
pub mod devices;
pub mod frame;
pub mod manager;
pub mod pool;
pub mod presentation;
pub mod probe;
pub mod rendezvous;

pub use church_remote::{ChurchRemoteCommand, ChurchRemoteServer, StageDisplayState};
pub use devices::{
    AudioDeviceInfo, CameraDeviceInfo, ScreenDisplayInfo, enumerate_audio_inputs,
    enumerate_audio_outputs, enumerate_cameras, enumerate_screens, probe_media_duration,
};
pub use frame::{SourceStatus, VideoFrame};
pub use manager::{MediaEngine, PlaybackCommand};
pub use pool::FramePool;
pub use presentation::{PresentationImportEvent, import_presentation_sync, spawn_presentation_import};
pub use probe::{
    ProbedMediaInfo, build_media_bin_item, extract_waveform_peaks, generate_proxy_media,
    probe_media_file,
};
pub use rendezvous::RendezvousServer;
