pub mod church;
pub mod grading;
pub mod history;
pub mod model;
pub mod presets;
pub mod protocols;
pub mod storage;
pub mod system;
pub mod template_catalog;
pub mod templates;
pub mod timeline;

pub use church::{
    BIBLE_BOOKS, BibleTranslationMeta, BibleVerse, ChurchLibrary, ChurchOutputKind,
    ChurchSlideContent, ChurchTheme, ChurchThemeLayout, PresentationDeck, ScriptureCollection,
    ServiceItemKind, ServicePlaylist, ServicePlaylistItem, SongCategory, SongSection,
    SongSectionKind, Testament, WorshipSong, book_chapter_count, book_display_name, book_usfm_code,
    default_bible_translations, default_church_themes, default_public_domain_songs,
    fetch_chapter_from_ao_lab, import_local_bible_file, parse_scripture_reference,
};

pub use grading::{
    ColorCurves, ColorGradeConfig, ColorSpaceTransfer, ColorWheelParams, CurvePoint,
    HslQualifierConfig, PowerWindowConfig, PowerWindowShape,
};
pub use history::UndoStack;
pub use model::*;
pub use presets::{
    blank_project_document, default_encoder_presets, default_project_document, default_shortcuts,
    default_shot_templates,
};
pub use protocols::{
    ConnectionDirection, ConnectionProfile, ConnectionState, ConnectionStats, IpVersion,
    ProtocolKind, RistProfile, SrtMode, TransportSecurity,
};
pub use storage::{
    AppDatabase, autosave_path, check_autosave_recovery, clear_autosave_recovery, load_document,
    save_document, write_autosave_snapshot,
};
pub use system::{
    HardwareProfile, QualityRecommendation, ResourceSnapshot, SystemResourceMonitor,
    detect_hardware_profile, pick_best_encoder, quality_tiers_for_hardware,
    recommend_quality_for_hardware,
};
pub use template_catalog::{
    ModularTemplateItem, TEMPLATE_CATEGORIES, build_modular_template_shot,
    modular_template_catalog,
};
pub use templates::{ProductionTemplateKind, build_production_template};
pub use timeline::{
    AnimatableProperty, ClipTransition, EditTool, Keyframe, KeyframeInterpolation, KeyframeTrack,
    MediaBinItem, TimelineClip, TimelineSequence, TimelineTrack, TimelineTrackKind,
    format_smpte_timecode,
};
