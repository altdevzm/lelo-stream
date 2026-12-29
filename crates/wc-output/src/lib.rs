pub mod distributor;
pub mod manager;
pub mod oauth;
pub mod protocol_manager;
pub mod render_queue;
pub mod replay;
pub mod testing;

pub use distributor::{
    DIST_QUEUE_CAPACITY, EncoderProfileKey, SharedEncoderHub, SharedHubStats,
};
pub use manager::{
    DestinationTelemetry, OutputEngine, OutputStateKind, detect_available_hw_encoders,
    detect_v4l2loopback_devices, v4l2loopback_setup_command,
};
pub use oauth::{OAuthProvider, OAuthResult, run_loopback_oauth_flow};
pub use protocol_manager::{
    ConnectionDiagnostic, HostProtocolCapability, ProtocolAdapter, ProtocolConnectionManager,
    probe_host_protocol_capabilities, test_protocol_connection,
};
pub use render_queue::{
    ExportAspectPreset, ExportContainer, ExportVideoCodec, RenderClipSpec, RenderJobSpec,
    RenderJobState, RenderJobStatus, RenderQueueEngine,
};
pub use replay::ReplayBufferEngine;
pub use testing::{
    ChecklistItem, ChecklistStatus, DestinationHealthStatus, DestinationTestReport,
    PreBroadcastChecklist, StageOutcome, evaluate_pre_broadcast_checklist,
    probe_internet_connection, run_destination_test_sync, spawn_destination_test,
};
