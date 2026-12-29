use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

/// Exact Wirecast 16.5.6 color palette tokens extracted from rsrc/colors.xml
pub mod colors {
    pub const MAIN_WINDOW_BG: [u8; 3] = [34, 37, 44];
    pub const MAIN_WINDOW_TITLE_BAR: [u8; 3] = [30, 33, 36];
    pub const MAIN_WINDOW_STATUS_BG: [u8; 3] = [34, 36, 48];
    pub const SHOT_BIN_BG: [u8; 3] = [45, 48, 57];
    pub const INSPECTOR_PANEL_BG: [u8; 3] = [55, 58, 67];
    pub const TEXTFIELD_BG: [u8; 3] = [34, 37, 44];
    pub const TEXTFIELD_BORDER: [u8; 3] = [65, 68, 72];
    pub const SHOT_BIN_DIVIDER: [u8; 3] = [43, 45, 49];
    pub const DIVIDER_BLACK: [u8; 3] = [0, 0, 0];
    pub const TEXT_PRIMARY: [u8; 3] = [224, 224, 229];
    pub const TEXT_DARKER: [u8; 3] = [140, 140, 140];
    pub const BIN_LAYER_TEXT: [u8; 3] = [177, 177, 183];
    pub const WIRECAST_GOLD: [u8; 3] = [223, 155, 8];
    pub const WIRECAST_RED: [u8; 3] = [228, 53, 6];
    pub const WIRECAST_GREEN: [u8; 3] = [61, 178, 139];
    pub const PLAYLIST_PROGRESS_PURPLE: [u8; 3] = [86, 0, 207];
    pub const MIXER_CHANNEL_BG: [u8; 3] = [40, 39, 44];
    pub const MIXER_BG: [u8; 3] = [60, 60, 60];
    pub const ADDSOURCE_LIST_BG: [u8; 3] = [30, 31, 34];
    pub const MENU_BG: [u8; 3] = [30, 30, 30];
    pub const MENU_SELECTED: [u8; 3] = [60, 60, 60];
    pub const SELECTION_BLUE: [u8; 3] = [17, 108, 214];
    pub const LINK_BLUE: [u8; 3] = [110, 170, 255];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanvasSize {
    pub width: u32,
    pub height: u32,
}

impl Default for CanvasSize {
    fn default() -> Self {
        Self {
            width: 1280,
            height: 720,
        }
    }
}

impl CanvasSize {
    pub fn presets() -> &'static [(&'static str, u32, u32)] {
        &[
            ("360p (640x360)", 640, 360),
            ("480p (854x480)", 854, 480),
            ("720p (1280x720)", 1280, 720),
            ("1080p (1920x1080)", 1920, 1080),
            ("UHD (3840x2160)", 3840, 2160),
            ("VGA 4:3 (640x480)", 640, 480),
            ("NTSC 3:2 (720x480)", 720, 480),
            ("PAL 5:4 (720x576)", 720, 576),
            ("PAL Anamorphic (1024x576)", 1024, 576),
            ("Vertical 9:16 (720x1280)", 720, 1280),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisplayMode {
    PreviewAndLive,
    PreviewOnly,
    LiveOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShotBinZoom {
    Small,  // 50%
    Medium, // 100%
    Large,  // 200%
}

impl ShotBinZoom {
    pub fn card_size(self) -> (f32, f32) {
        match self {
            Self::Small => (96.0, 64.0),
            Self::Medium => (134.0, 88.0),
            Self::Large => (184.0, 118.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InspectorTab {
    ShotLayers,
    VideoProperties,
    AudioProperties,
    VideoFilters,
    Motion,
    SourceProperties,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FillMode {
    LockAspectRatio,
    FillWidth,
    FillHeight,
    StretchToFill,
}

impl FillMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::LockAspectRatio => "Lock Aspect Ratio",
            Self::FillWidth => "Fill Width",
            Self::FillHeight => "Fill Height",
            Self::StretchToFill => "Stretch to Fill",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BorderAlign {
    Inner,
    Center,
    Outer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatteShape {
    None,
    Rounded,
    Oval,
    Heart,
    Star,
    Cloud,
    Rough,
    DropShadow,
    SqueezeBox,
    SawtoothBadge,
    Wobbly,
}

impl MatteShape {
    pub fn all() -> &'static [MatteShape] {
        &[
            Self::None,
            Self::Rounded,
            Self::Oval,
            Self::Heart,
            Self::Star,
            Self::Cloud,
            Self::Rough,
            Self::DropShadow,
            Self::SqueezeBox,
            Self::SawtoothBadge,
            Self::Wobbly,
        ]
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Rounded => "Rounded",
            Self::Oval => "Oval",
            Self::Heart => "Heart",
            Self::Star => "Star",
            Self::Cloud => "Cloud",
            Self::Rough => "Rough",
            Self::DropShadow => "Drop Shadow",
            Self::SqueezeBox => "Squeeze Box",
            Self::SawtoothBadge => "Sawtooth Badge",
            Self::Wobbly => "Wobbly",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BorderProperties {
    pub width: f32,
    pub align: BorderAlign,
    pub color: [u8; 4],
    pub corner_radius: f32,
    pub feather: f32,
    pub matte: MatteShape,
}

impl Default for BorderProperties {
    fn default() -> Self {
        Self {
            width: 0.0,
            align: BorderAlign::Inner,
            color: [255, 255, 255, 255],
            corner_radius: 0.0,
            feather: 0.0,
            matte: MatteShape::None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CropProperties {
    pub left: f32,   // 0.0..0.49 normalized fraction (or converted from px)
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
    pub adjust_by_pixels: bool,
}

impl Default for CropProperties {
    fn default() -> Self {
        Self {
            left: 0.0,
            right: 0.0,
            top: 0.0,
            bottom: 0.0,
            adjust_by_pixels: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColorCorrection {
    pub brightness: f32, // -1.0..1.0 (0 = neutral)
    pub contrast: f32,   // 0.0..2.0 (1 = neutral)
    pub gamma: f32,      // 0.2..3.0 (1 = neutral)
    pub hue_shift: f32,  // -180.0..180.0 degrees
    pub saturation: f32, // 0.0..2.0 (1 = neutral)
}

impl Default for ColorCorrection {
    fn default() -> Self {
        Self {
            brightness: 0.0,
            contrast: 1.0,
            gamma: 1.0,
            hue_shift: 0.0,
            saturation: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DropShadowProperties {
    pub enabled: bool,
    pub color: [u8; 4],
    pub angle: f32,     // degrees 0..360
    pub offset: f32,    // pixels 0..100
    pub opacity: f32,   // 0..1
    pub blur_size: f32, // 0..50
}

impl Default for DropShadowProperties {
    fn default() -> Self {
        Self {
            enabled: false,
            color: [0, 0, 0, 220],
            angle: 135.0,
            offset: 8.0,
            opacity: 0.7,
            blur_size: 8.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeinterlaceMode {
    None,
    Blend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColorSpaceMode {
    Default,
    Rec601,
    Rec709,
    Jpeg,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoProperties {
    /// Center position in normalized canvas coordinates (-1.0..1.0, 0=center)
    pub pos_x: f32,
    pub pos_y: f32,
    /// Size relative to canvas (1.0 = full canvas width/height)
    pub scale_x: f32,
    pub scale_y: f32,
    pub uniform_scale: f32,
    pub aspect_locked: bool,
    pub adjust_by_pixels: bool,
    pub fill_mode: FillMode,
    pub rot_x: f32, // degrees
    pub rot_y: f32,
    pub rot_z: f32,
    pub opacity: f32,    // 0.0..1.0
    pub reflection: f32, // 0.0..1.0
    pub border: BorderProperties,
    pub crop: CropProperties,
    pub color: ColorCorrection,
    pub drop_shadow: DropShadowProperties,
    pub ptz_preset_enabled: bool,
    pub ptz_preset_index: u32,
    pub deinterlace: DeinterlaceMode,
    pub color_space: ColorSpaceMode,
    pub video_delay_secs: f32,
}

impl Default for VideoProperties {
    fn default() -> Self {
        Self {
            pos_x: 0.0,
            pos_y: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            uniform_scale: 1.0,
            aspect_locked: true,
            adjust_by_pixels: false,
            fill_mode: FillMode::LockAspectRatio,
            rot_x: 0.0,
            rot_y: 0.0,
            rot_z: 0.0,
            opacity: 1.0,
            reflection: 0.0,
            border: BorderProperties::default(),
            crop: CropProperties::default(),
            color: ColorCorrection::default(),
            drop_shadow: DropShadowProperties::default(),
            ptz_preset_enabled: false,
            ptz_preset_index: 0,
            deinterlace: DeinterlaceMode::None,
            color_space: ColorSpaceMode::Default,
            video_delay_secs: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChromaDisplayMode {
    Result,
    AlphaWhite,
    AlphaBlack,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChromaKeyConfig {
    pub enabled: bool,
    pub key_color: [u8; 3], // Default Wirecast green [0, 177, 64]
    pub threshold: f32,     // 0.0..1.0
    pub black_clip_min: u8, // 0..255
    pub black_clip_max: u8,
    pub white_clip_min: u8,
    pub white_clip_max: u8,
    pub spill_suppression: f32, // 0.0..1.0
    pub solidify: f32,          // 0.0..1.0
    pub alpha_clip_min: u8,
    pub alpha_clip_max: u8,
    pub edge_coloring: f32, // 0.0..1.0
    pub display_mode: ChromaDisplayMode,
}

impl Default for ChromaKeyConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            key_color: [0, 177, 64],
            threshold: 0.42,
            black_clip_min: 10,
            black_clip_max: 60,
            white_clip_min: 200,
            white_clip_max: 255,
            spill_suppression: 0.5,
            solidify: 0.15,
            alpha_clip_min: 15,
            alpha_clip_max: 240,
            edge_coloring: 0.25,
            display_mode: ChromaDisplayMode::Result,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LumaKeyConfig {
    pub enabled: bool,
    pub min_luma: f32,
    pub max_luma: f32,
    pub softness: f32,
    pub invert: bool,
}

impl Default for LumaKeyConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            min_luma: 0.0,
            max_luma: 0.15,
            softness: 0.05,
            invert: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum VideoFilter {
    ChromaKey(ChromaKeyConfig),
    LumaKey(LumaKeyConfig),
    Blur { enabled: bool, radius: f32 },
    Sharpen { enabled: bool, amount: f32 },
    Vignette { enabled: bool, strength: f32 },
    Grayscale { enabled: bool, amount: f32 },
    Sepia { enabled: bool, amount: f32 },
    Invert { enabled: bool },
    BackgroundBlur { enabled: bool, strength: f32 },
    Lut3D { enabled: bool, path: String, intensity: f32 },
}

impl VideoFilter {
    pub fn name(&self) -> &'static str {
        match self {
            Self::ChromaKey(_) => "Chroma Key",
            Self::LumaKey(_) => "Luma Key",
            Self::Blur { .. } => "Gaussian Blur",
            Self::Sharpen { .. } => "Sharpen",
            Self::Vignette { .. } => "Vignette",
            Self::Grayscale { .. } => "Grayscale",
            Self::Sepia { .. } => "Sepia",
            Self::Invert { .. } => "Invert Colors",
            Self::BackgroundBlur { .. } => "Background Blur",
            Self::Lut3D { .. } => "3D LUT (.cube)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MotionDirection {
    Middle,
    Left,
    Top,
    Right,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl MotionDirection {
    pub fn all() -> &'static [Self] {
        &[
            Self::Middle,
            Self::Left,
            Self::Top,
            Self::Right,
            Self::Bottom,
            Self::TopLeft,
            Self::TopRight,
            Self::BottomLeft,
            Self::BottomRight,
        ]
    }
    pub fn label_in(self) -> &'static str {
        match self {
            Self::Middle => "From Middle",
            Self::Left => "From Left",
            Self::Top => "From Top",
            Self::Right => "From Right",
            Self::Bottom => "From Bottom",
            Self::TopLeft => "From Top Left",
            Self::TopRight => "From Top Right",
            Self::BottomLeft => "From Bottom Left",
            Self::BottomRight => "From Bottom Right",
        }
    }
    pub fn label_out(self) -> &'static str {
        match self {
            Self::Middle => "To Middle",
            Self::Left => "To Left",
            Self::Top => "To Top",
            Self::Right => "To Right",
            Self::Bottom => "To Bottom",
            Self::TopLeft => "To Top Left",
            Self::TopRight => "To Top Right",
            Self::BottomLeft => "To Bottom Left",
            Self::BottomRight => "To Bottom Right",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MotionBuild {
    pub in_direction: MotionDirection,
    pub fade_in: bool,
    pub spin_in: bool,
    pub scale_in: bool,
    pub out_direction: MotionDirection,
    pub fade_out: bool,
    pub spin_out: bool,
    pub scale_out: bool,
}

impl Default for MotionBuild {
    fn default() -> Self {
        Self {
            in_direction: MotionDirection::Middle,
            fade_in: true,
            spin_in: false,
            scale_in: false,
            out_direction: MotionDirection::Middle,
            fade_out: true,
            spin_out: false,
            scale_out: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioChannelSelection {
    Inherit,
    Stereo,
    LeftOnly,
    RightOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EqFilterType {
    LowShelf,
    Bell,
    HighShelf,
    HighPass,
    LowPass,
}

impl EqFilterType {
    pub fn label(self) -> &'static str {
        match self {
            Self::LowShelf => "Low Shelf",
            Self::Bell => "Bell",
            Self::HighShelf => "High Shelf",
            Self::HighPass => "HPF",
            Self::LowPass => "LPF",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParametricEqBand {
    pub enabled: bool,
    pub filter_type: EqFilterType,
    pub freq_hz: f32,
    pub gain_db: f32,
    pub q: f32,
}

pub fn default_parametric_eq_bands() -> Vec<ParametricEqBand> {
    vec![
        ParametricEqBand {
            enabled: true,
            filter_type: EqFilterType::LowShelf,
            freq_hz: 100.0,
            gain_db: 0.0,
            q: 0.707,
        },
        ParametricEqBand {
            enabled: true,
            filter_type: EqFilterType::Bell,
            freq_hz: 250.0,
            gain_db: 0.0,
            q: 1.2,
        },
        ParametricEqBand {
            enabled: true,
            filter_type: EqFilterType::Bell,
            freq_hz: 800.0,
            gain_db: 0.0,
            q: 1.2,
        },
        ParametricEqBand {
            enabled: true,
            filter_type: EqFilterType::Bell,
            freq_hz: 2500.0,
            gain_db: 0.0,
            q: 1.2,
        },
        ParametricEqBand {
            enabled: true,
            filter_type: EqFilterType::Bell,
            freq_hz: 6000.0,
            gain_db: 0.0,
            q: 1.4,
        },
        ParametricEqBand {
            enabled: true,
            filter_type: EqFilterType::HighShelf,
            freq_hz: 12000.0,
            gain_db: 0.0,
            q: 0.707,
        },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuxSendConfig {
    pub aux_index: usize,
    pub enabled: bool,
    pub pre_fader: bool,
    pub level_db: f32, // -60.0..+6.0
}

pub fn default_aux_sends() -> Vec<AuxSendConfig> {
    vec![
        AuxSendConfig {
            aux_index: 0,
            enabled: false,
            pre_fader: true,
            level_db: 0.0,
        },
        AuxSendConfig {
            aux_index: 1,
            enabled: false,
            pre_fader: false,
            level_db: -6.0,
        },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioBusConfig {
    pub id: Uuid,
    pub name: String,
    pub volume: f32,
    pub muted: bool,
    pub solo: bool,
    pub color: [u8; 3],
    pub route_to_main: bool,
    pub route_to_stream: bool,
    pub route_to_record: bool,
}

impl AudioBusConfig {
    pub fn new(name: &str, color: [u8; 3]) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.to_string(),
            volume: 1.0,
            muted: false,
            solo: false,
            color,
            route_to_main: true,
            route_to_stream: true,
            route_to_record: true,
        }
    }
}

pub fn default_subgroups() -> Vec<AudioBusConfig> {
    vec![
        AudioBusConfig::new("Vocals / Mics", [72, 168, 240]),
        AudioBusConfig::new("Music / Media", [176, 112, 232]),
    ]
}

pub fn default_aux_buses() -> Vec<AudioBusConfig> {
    vec![
        AudioBusConfig::new("Aux 1 (Headphones)", [240, 178, 28]),
        AudioBusConfig::new("Aux 2 (FX / Reverb)", [64, 200, 148]),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioStemFormat {
    Wav16,
    Wav24,
    Flac,
    Mp3,
    Aac,
}

impl Default for AudioStemFormat {
    fn default() -> Self {
        Self::Wav24
    }
}

impl AudioStemFormat {
    pub fn all() -> &'static [Self] {
        &[Self::Wav16, Self::Wav24, Self::Flac, Self::Mp3, Self::Aac]
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Wav16 => "WAV (16-bit PCM)",
            Self::Wav24 => "WAV (24-bit PCM)",
            Self::Flac => "FLAC (Lossless)",
            Self::Mp3 => "MP3 (320 kbps)",
            Self::Aac => "AAC (256 kbps)",
        }
    }
    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav16 | Self::Wav24 => "wav",
            Self::Flac => "flac",
            Self::Mp3 => "mp3",
            Self::Aac => "m4a",
        }
    }
}

fn default_hpf_freq() -> f32 {
    80.0
}
fn default_lpf_freq() -> f32 {
    18000.0
}
fn default_gate_thresh() -> f32 {
    -48.0
}
fn default_gate_ratio() -> f32 {
    4.0
}
fn default_gate_attack() -> f32 {
    5.0
}
fn default_gate_release() -> f32 {
    120.0
}
fn default_comp_thresh() -> f32 {
    -18.0
}
fn default_comp_ratio() -> f32 {
    3.5
}
fn default_comp_knee() -> f32 {
    6.0
}
fn default_comp_attack() -> f32 {
    10.0
}
fn default_comp_release() -> f32 {
    120.0
}
fn default_deess_freq() -> f32 {
    6500.0
}
fn default_deess_thresh() -> f32 {
    -22.0
}
fn default_deess_red() -> f32 {
    6.0
}
fn default_lim_ceil() -> f32 {
    -1.0
}
fn default_chan_color() -> [u8; 3] {
    [76, 152, 230]
}
fn default_target_lufs() -> f32 {
    -14.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioLayerProperties {
    pub volume: f32, // linear 0.0..2.0 (1.0 = 0 dB)
    pub pan: f32,    // -1.0 (L) .. 0.0 (C) .. 1.0 (R)
    pub muted: bool,
    pub monitor: bool,
    pub solo: bool,
    pub delay_secs: f32,
    pub channel_selection: AudioChannelSelection,
    pub bus_routing: [bool; 8], // 8 Wirecast audio tracks
    pub fx_rack: Vec<AudioEffectConfig>,
    /// Automatic sidechain audio ducking: true on speech/mic layers that trigger ducking
    #[serde(default)]
    pub ducking_trigger: bool,
    /// True on background music/bed layers that automatically attenuate when a trigger layer speaks
    #[serde(default)]
    pub duck_on_speech: bool,

    // === Pro DAW Channel Strip DSP Parameters ===
    #[serde(default)]
    pub input_gain_db: f32, // -24.0..+24.0 dB
    #[serde(default)]
    pub phase_invert: bool, // Ø 180° polarity invert
    #[serde(default)]
    pub hpf_enabled: bool,
    #[serde(default = "default_hpf_freq")]
    pub hpf_freq_hz: f32, // 20..500 Hz
    #[serde(default)]
    pub lpf_enabled: bool,
    #[serde(default = "default_lpf_freq")]
    pub lpf_freq_hz: f32, // 2000..20000 Hz
    #[serde(default)]
    pub eq_enabled: bool,
    #[serde(default = "default_parametric_eq_bands")]
    pub eq_bands: Vec<ParametricEqBand>,
    #[serde(default)]
    pub gate_enabled: bool,
    #[serde(default = "default_gate_thresh")]
    pub gate_threshold_db: f32,
    #[serde(default = "default_gate_ratio")]
    pub gate_ratio: f32, // 1.0 (off) .. 20.0 (hard gate)
    #[serde(default = "default_gate_attack")]
    pub gate_attack_ms: f32,
    #[serde(default = "default_gate_release")]
    pub gate_release_ms: f32,
    #[serde(default)]
    pub comp_enabled: bool,
    #[serde(default = "default_comp_thresh")]
    pub comp_threshold_db: f32,
    #[serde(default = "default_comp_ratio")]
    pub comp_ratio: f32,
    #[serde(default = "default_comp_knee")]
    pub comp_knee_db: f32,
    #[serde(default = "default_comp_attack")]
    pub comp_attack_ms: f32,
    #[serde(default = "default_comp_release")]
    pub comp_release_ms: f32,
    #[serde(default)]
    pub comp_makeup_db: f32,
    #[serde(default)]
    pub deesser_enabled: bool,
    #[serde(default = "default_deess_freq")]
    pub deesser_freq_hz: f32,
    #[serde(default = "default_deess_thresh")]
    pub deesser_threshold_db: f32,
    #[serde(default = "default_deess_red")]
    pub deesser_reduction_db: f32,
    #[serde(default)]
    pub limiter_enabled: bool,
    #[serde(default = "default_lim_ceil")]
    pub limiter_ceiling_db: f32,
    #[serde(default)]
    pub pfl_solo: bool, // true = Pre-Fader Listen, false = Post-Fader Listen (AFL)
    #[serde(default = "default_true")]
    pub stereo_link: bool,
    #[serde(default = "default_chan_color")]
    pub channel_color: [u8; 3],
    #[serde(default = "default_true")]
    pub route_main: bool,
    #[serde(default = "default_true")]
    pub route_stream: bool,
    #[serde(default = "default_true")]
    pub route_record: bool,
    #[serde(default)]
    pub subgroup_index: Option<usize>,
    #[serde(default = "default_aux_sends")]
    pub aux_sends: Vec<AuxSendConfig>,
}

impl Default for AudioLayerProperties {
    fn default() -> Self {
        let mut bus = [false; 8];
        bus[0] = true;
        Self {
            volume: 1.0,
            pan: 0.0,
            muted: false,
            monitor: false,
            solo: false,
            delay_secs: 0.0,
            channel_selection: AudioChannelSelection::Stereo,
            bus_routing: bus,
            fx_rack: Vec::new(),
            ducking_trigger: false,
            duck_on_speech: false,
            input_gain_db: 0.0,
            phase_invert: false,
            hpf_enabled: false,
            hpf_freq_hz: 80.0,
            lpf_enabled: false,
            lpf_freq_hz: 18000.0,
            eq_enabled: false,
            eq_bands: default_parametric_eq_bands(),
            gate_enabled: false,
            gate_threshold_db: -48.0,
            gate_ratio: 4.0,
            gate_attack_ms: 5.0,
            gate_release_ms: 120.0,
            comp_enabled: false,
            comp_threshold_db: -18.0,
            comp_ratio: 3.5,
            comp_knee_db: 6.0,
            comp_attack_ms: 10.0,
            comp_release_ms: 120.0,
            comp_makeup_db: 0.0,
            deesser_enabled: false,
            deesser_freq_hz: 6500.0,
            deesser_threshold_db: -22.0,
            deesser_reduction_db: 6.0,
            limiter_enabled: false,
            limiter_ceiling_db: -1.0,
            pfl_solo: false,
            stereo_link: true,
            channel_color: [76, 152, 230],
            route_main: true,
            route_stream: true,
            route_record: true,
            subgroup_index: None,
            aux_sends: default_aux_sends(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AudioEffectKind {
    Eq {
        low_gain_db: f32,
        mid_gain_db: f32,
        high_gain_db: f32,
    },
    Dynamics {
        threshold_db: f32,
        ratio: f32,
        attack_ms: f32,
        release_ms: f32,
        makeup_db: f32,
    },
    Limiter {
        ceiling_db: f32,
        release_ms: f32,
    },
    Loudness {
        target_lufs: f32,
    },
    MultiBand {
        low_thresh_db: f32,
        mid_thresh_db: f32,
        high_thresh_db: f32,
    },
    DeEss {
        frequency_hz: f32,
        threshold_db: f32,
        reduction_db: f32,
    },
    NoiseReduction {
        gate_threshold_db: f32,
        attenuation_db: f32,
    },
    Delay {
        delay_ms: f32,
        feedback: f32,
        mix: f32,
    },
    DubDelay {
        delay_ms: f32,
        feedback: f32,
        tone_hz: f32,
        mix: f32,
    },
    Reverb {
        room_size: f32,
        damping: f32,
        mix: f32,
    },
    Chorus {
        rate_hz: f32,
        depth_ms: f32,
        mix: f32,
    },
    Flanger {
        rate_hz: f32,
        depth_ms: f32,
        feedback: f32,
        mix: f32,
    },
    Phaser {
        rate_hz: f32,
        depth: f32,
        feedback: f32,
        mix: f32,
    },
    Saturation {
        drive: f32,
        mix: f32,
    },
    StereoWidener {
        width: f32,
    },
    Exciter {
        drive: f32,
        freq_hz: f32,
        mix: f32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioEffectConfig {
    pub id: Uuid,
    pub enabled: bool,
    pub kind: AudioEffectKind,
}

impl AudioEffectConfig {
    pub fn all_builtin_names() -> &'static [&'static str] {
        &[
            "EQ",
            "Dynamics",
            "Limiter",
            "Loudness",
            "MultiBand",
            "De-Esser",
            "Noise Reduction",
            "Reverb",
            "Chorus",
            "Flanger",
            "Phaser",
            "Saturation",
            "Stereo Widener",
            "Exciter",
            "Delay",
            "Dub Delay",
        ]
    }

    pub fn name(&self) -> &'static str {
        match self.kind {
            AudioEffectKind::Eq { .. } => "EQ",
            AudioEffectKind::Dynamics { .. } => "Dynamics",
            AudioEffectKind::Limiter { .. } => "Limiter",
            AudioEffectKind::Loudness { .. } => "Loudness",
            AudioEffectKind::MultiBand { .. } => "MultiBand",
            AudioEffectKind::DeEss { .. } => "De-Esser",
            AudioEffectKind::NoiseReduction { .. } => "Noise Reduction",
            AudioEffectKind::Delay { .. } => "Delay",
            AudioEffectKind::DubDelay { .. } => "Dub Delay",
            AudioEffectKind::Reverb { .. } => "Reverb",
            AudioEffectKind::Chorus { .. } => "Chorus",
            AudioEffectKind::Flanger { .. } => "Flanger",
            AudioEffectKind::Phaser { .. } => "Phaser",
            AudioEffectKind::Saturation { .. } => "Saturation",
            AudioEffectKind::StereoWidener { .. } => "Stereo Widener",
            AudioEffectKind::Exciter { .. } => "Exciter",
        }
    }

    pub fn default_of(name: &str) -> Self {
        let kind = match name {
            "EQ" => AudioEffectKind::Eq {
                low_gain_db: 0.0,
                mid_gain_db: 0.0,
                high_gain_db: 0.0,
            },
            "Dynamics" => AudioEffectKind::Dynamics {
                threshold_db: -18.0,
                ratio: 4.0,
                attack_ms: 10.0,
                release_ms: 120.0,
                makeup_db: 2.0,
            },
            "Limiter" => AudioEffectKind::Limiter {
                ceiling_db: -1.0,
                release_ms: 60.0,
            },
            "Loudness" => AudioEffectKind::Loudness { target_lufs: -14.0 },
            "MultiBand" => AudioEffectKind::MultiBand {
                low_thresh_db: -18.0,
                mid_thresh_db: -16.0,
                high_thresh_db: -20.0,
            },
            "De-Esser" => AudioEffectKind::DeEss {
                frequency_hz: 6500.0,
                threshold_db: -24.0,
                reduction_db: 6.0,
            },
            "Noise Reduction" => AudioEffectKind::NoiseReduction {
                gate_threshold_db: -42.0,
                attenuation_db: 24.0,
            },
            "Reverb" => AudioEffectKind::Reverb {
                room_size: 0.55,
                damping: 0.45,
                mix: 0.22,
            },
            "Chorus" => AudioEffectKind::Chorus {
                rate_hz: 0.8,
                depth_ms: 4.0,
                mix: 0.30,
            },
            "Flanger" => AudioEffectKind::Flanger {
                rate_hz: 0.35,
                depth_ms: 2.5,
                feedback: 0.45,
                mix: 0.35,
            },
            "Phaser" => AudioEffectKind::Phaser {
                rate_hz: 0.5,
                depth: 0.7,
                feedback: 0.4,
                mix: 0.35,
            },
            "Saturation" => AudioEffectKind::Saturation {
                drive: 2.5,
                mix: 0.4,
            },
            "Stereo Widener" => AudioEffectKind::StereoWidener { width: 1.35 },
            "Exciter" => AudioEffectKind::Exciter {
                drive: 2.2,
                freq_hz: 3500.0,
                mix: 0.25,
            },
            "Delay" => AudioEffectKind::Delay {
                delay_ms: 250.0,
                feedback: 0.3,
                mix: 0.25,
            },
            _ => AudioEffectKind::DubDelay {
                delay_ms: 320.0,
                feedback: 0.45,
                tone_hz: 2400.0,
                mix: 0.3,
            },
        };
        Self {
            id: Uuid::new_v4(),
            enabled: true,
            kind,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextSourceMode {
    Text,
    File,
    Rss,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextJustify {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextVAlign {
    Top,
    Center,
    Bottom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextWidgetConfig {
    pub mode: TextSourceMode,
    pub text: String,
    pub subtitle: String,
    pub file_path: String,
    pub rss_url: String,
    pub rss_refresh_secs: u32,
    pub font_size: f32,
    pub justify: TextJustify,
    pub valign: TextVAlign,
    pub text_color: [u8; 4],
    pub bg_enabled: bool,
    pub bg_color: [u8; 4],
    pub accent_bar_color: [u8; 4],
    pub lower_third_style: bool,
    pub shadow_enabled: bool,
    pub crawl_speed_px_per_sec: f32,
    #[serde(default)]
    pub logo_path: String,
}

impl Default for TextWidgetConfig {
    fn default() -> Self {
        Self {
            mode: TextSourceMode::Text,
            text: "LIVE BROADCAST TITLE".to_string(),
            subtitle: "Breaking News / Guest Speaker".to_string(),
            file_path: String::new(),
            rss_url: String::new(),
            rss_refresh_secs: 60,
            font_size: 42.0,
            justify: TextJustify::Left,
            valign: TextVAlign::Bottom,
            text_color: [255, 255, 255, 255],
            bg_enabled: true,
            bg_color: [22, 26, 36, 220],
            accent_bar_color: [223, 155, 8, 255],
            lower_third_style: true,
            shadow_enabled: true,
            crawl_speed_px_per_sec: 0.0,
            logo_path: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClockMode {
    WallClock,
    Countdown,
    Stopwatch,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClockWidgetConfig {
    pub mode: ClockMode,
    pub countdown_start_secs: f64,
    pub elapsed_secs: f64,
    pub running: bool,
    pub autostart_on_live: bool,
    pub stop_at_zero: bool,
    pub font_size: f32,
    pub text_color: [u8; 4],
    pub bg_color: [u8; 4],
    pub show_date: bool,
}

impl Default for ClockWidgetConfig {
    fn default() -> Self {
        Self {
            mode: ClockMode::WallClock,
            countdown_start_secs: 300.0,
            elapsed_secs: 0.0,
            running: true,
            autostart_on_live: true,
            stop_at_zero: true,
            font_size: 54.0,
            text_color: [255, 255, 255, 255],
            bg_color: [20, 22, 28, 210],
            show_date: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SolidFillKind {
    Solid,
    LinearGradient,
    RadialGradient,
    NewsGrid,
    WorldHorizon,
    SportsArena,
    WorshipWaves,
    PodcastBokeh,
    TechSlate,
    VirtualStudioWall,
    BroadcastSafeGrid,
}

impl SolidFillKind {
    pub fn all() -> &'static [Self] {
        &[
            Self::Solid,
            Self::LinearGradient,
            Self::RadialGradient,
            Self::NewsGrid,
            Self::WorldHorizon,
            Self::SportsArena,
            Self::WorshipWaves,
            Self::PodcastBokeh,
            Self::TechSlate,
            Self::VirtualStudioWall,
            Self::BroadcastSafeGrid,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Solid => "Solid Color",
            Self::LinearGradient => "Linear Gradient",
            Self::RadialGradient => "Radial Gradient",
            Self::NewsGrid => "Animated Newsroom Grid",
            Self::WorldHorizon => "World News Horizon Glow",
            Self::SportsArena => "Sports Stadium Floodlights",
            Self::WorshipWaves => "Worship Ambient Waves",
            Self::PodcastBokeh => "Podcast Studio Bokeh",
            Self::TechSlate => "Keynote Geometric Sweep",
            Self::VirtualStudioWall => "Virtual Studio Desk Wall",
            Self::BroadcastSafeGrid => "Broadcast Safe Guides",
        }
    }
}

fn default_motion_speed() -> f32 {
    1.0
}

fn default_bg_accent() -> [u8; 4] {
    [223, 155, 8, 255]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolidColorConfig {
    pub kind: SolidFillKind,
    pub color1: [u8; 4],
    pub color2: [u8; 4],
    pub angle_deg: f32,
    #[serde(default = "default_motion_speed")]
    pub motion_speed: f32,
    #[serde(default = "default_bg_accent")]
    pub accent_color: [u8; 4],
}

impl Default for SolidColorConfig {
    fn default() -> Self {
        Self {
            kind: SolidFillKind::LinearGradient,
            color1: [18, 32, 62, 255],
            color2: [42, 18, 66, 255],
            angle_deg: 135.0,
            motion_speed: 1.0,
            accent_color: [223, 155, 8, 255],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageCarouselConfig {
    pub image_paths: Vec<String>,
    pub interval_secs: f32,
    pub fade_secs: f32,
    pub shuffle: bool,
    pub bg_color: [u8; 4],
}

impl Default for ImageCarouselConfig {
    fn default() -> Self {
        Self {
            image_paths: Vec::new(),
            interval_secs: 5.0,
            fade_secs: 0.5,
            shuffle: false,
            bg_color: [0, 0, 0, 0],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StudioWorkspace {
    Live,
    Audio,
    Edit,
    Color,
    Sports,
    News,
    Design,
    Audience,
}

impl StudioWorkspace {
    pub fn all() -> &'static [Self] {
        &[
            Self::Live,
            Self::Audio,
            Self::Edit,
            Self::Color,
            Self::Sports,
            Self::News,
            Self::Design,
            Self::Audience,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Live => "Live",
            Self::Audio => "Audio",
            Self::Edit => "Edit",
            Self::Color => "Color",
            Self::Sports => "Sports",
            Self::News => "News",
            Self::Design => "Design",
            Self::Audience => "Audience",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SportKind {
    Football,
    Netball,
    Basketball,
    Volleyball,
    Rugby,
    Esports,
}

impl Default for SportKind {
    fn default() -> Self {
        Self::Football
    }
}

impl SportKind {
    pub fn all() -> &'static [Self] {
        &[
            Self::Football,
            Self::Netball,
            Self::Basketball,
            Self::Volleyball,
            Self::Rugby,
            Self::Esports,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Football => "Football Live",
            Self::Netball => "Netball Live",
            Self::Basketball => "Basketball Live",
            Self::Volleyball => "Volleyball Live",
            Self::Rugby => "Rugby Live",
            Self::Esports => "Esports Live",
        }
    }

    pub fn default_periods(&self) -> &'static [&'static str] {
        match self {
            Self::Football => &["1ST HALF", "HALF TIME", "2ND HALF", "ET 1", "ET 2", "PENS", "FULL TIME"],
            Self::Netball => &["Q1", "Q2", "HALF TIME", "Q3", "Q4", "EXTRA TIME", "FINAL"],
            Self::Basketball => &["Q1", "Q2", "HALF", "Q3", "Q4", "OT", "FINAL"],
            Self::Volleyball => &["SET 1", "SET 2", "SET 3", "SET 4", "SET 5", "FINAL"],
            Self::Rugby => &["1ST HALF", "HALF TIME", "2ND HALF", "FULL TIME"],
            Self::Esports => &["MAP 1", "MAP 2", "MAP 3", "MAP 4", "MAP 5", "FINAL"],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchEvent {
    pub id: Uuid,
    pub minute_label: String,
    pub team_is_home: bool,
    pub kind: String, // "GOAL", "YELLOW", "RED", "SUB", "PENALTY", "TRY", "3PT"
    pub player_name: String,
    pub secondary_player: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreboardConfig {
    #[serde(default)]
    pub sport: SportKind,
    #[serde(default)]
    pub league_title: String,
    pub home_name: String,
    #[serde(default)]
    pub home_abbr: String,
    pub home_score: i32,
    pub home_color: [u8; 4],
    #[serde(default)]
    pub home_logo_path: String,
    #[serde(default)]
    pub home_yellow_cards: u32,
    #[serde(default)]
    pub home_red_cards: u32,
    #[serde(default)]
    pub home_penalties: u32,
    pub visitor_name: String,
    #[serde(default)]
    pub visitor_abbr: String,
    pub visitor_score: i32,
    pub visitor_color: [u8; 4],
    #[serde(default)]
    pub visitor_logo_path: String,
    #[serde(default)]
    pub visitor_yellow_cards: u32,
    #[serde(default)]
    pub visitor_red_cards: u32,
    #[serde(default)]
    pub visitor_penalties: u32,
    pub period_label: String,
    #[serde(default)]
    pub clock_secs: f64,
    #[serde(default)]
    pub clock_running: bool,
    #[serde(default)]
    pub clock_countdown: bool,
    #[serde(default)]
    pub stoppage_mins: u32,
    #[serde(default)]
    pub shot_clock_secs: Option<f32>,
    /// Netball centre pass indicator (true = Home, false = Away)
    #[serde(default = "default_true")]
    pub centre_pass_home: bool,
    #[serde(default)]
    pub sponsor_text: String,
    #[serde(default)]
    pub sponsor_logo_path: String,
    /// Animated live event banner text (e.g. "GOAL! M. BANDA 67'") + remaining secs
    #[serde(default)]
    pub event_banner_text: String,
    #[serde(default)]
    pub event_banner_color: [u8; 4],
    #[serde(default)]
    pub event_banner_remaining_secs: f32,
    #[serde(default)]
    pub events: Vec<MatchEvent>,
    pub bg_color: [u8; 4],
    pub text_color: [u8; 4],
}

impl Default for ScoreboardConfig {
    fn default() -> Self {
        Self {
            sport: SportKind::Football,
            league_title: "FOOTBALL LIVE".to_string(),
            home_name: "HOME".to_string(),
            home_abbr: "HOM".to_string(),
            home_score: 0,
            home_color: [22, 92, 180, 255],
            home_logo_path: String::new(),
            home_yellow_cards: 0,
            home_red_cards: 0,
            home_penalties: 0,
            visitor_name: "AWAY".to_string(),
            visitor_abbr: "AWY".to_string(),
            visitor_score: 0,
            visitor_color: [196, 40, 28, 255],
            visitor_logo_path: String::new(),
            visitor_yellow_cards: 0,
            visitor_red_cards: 0,
            visitor_penalties: 0,
            period_label: "1ST HALF".to_string(),
            clock_secs: 0.0,
            clock_running: false,
            clock_countdown: false,
            stoppage_mins: 0,
            shot_clock_secs: None,
            centre_pass_home: true,
            sponsor_text: String::new(),
            sponsor_logo_path: String::new(),
            event_banner_text: String::new(),
            event_banner_color: [223, 155, 8, 255],
            event_banner_remaining_secs: 0.0,
            events: Vec::new(),
            bg_color: [18, 21, 28, 240],
            text_color: [255, 255, 255, 255],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BroadcastGraphicKind {
    // Sports Broadcasts
    MatchupBanner,
    PlayerStatCard,
    EventAlert,
    // News Broadcasts
    BreakingNewsLowerThird,
    LiveLocationBug,
    OtsBox,
    // Podcasts & Talk Shows
    Nameplate,
    TopicTracker,
    MultiCamFrame,
}

impl BroadcastGraphicKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::MatchupBanner => "Matchup Banner (Pre-Game / Halftime)",
            Self::PlayerStatCard => "Player Stat Card",
            Self::EventAlert => "Substitution / Event Alert",
            Self::BreakingNewsLowerThird => "Breaking News Lower Third",
            Self::LiveLocationBug => "Live Location Bug",
            Self::OtsBox => "Over-the-Shoulder (OTS) Box",
            Self::Nameplate => "Guest & Host Nameplate",
            Self::TopicTracker => "Topic / Chapter Tracker",
            Self::MultiCamFrame => "Multi-Cam Split Frame (2-Up / 4-Up)",
        }
    }

    pub fn category(self) -> &'static str {
        match self {
            Self::MatchupBanner | Self::PlayerStatCard | Self::EventAlert => "Sports Broadcasts",
            Self::BreakingNewsLowerThird | Self::LiveLocationBug | Self::OtsBox => "News Broadcasts",
            Self::Nameplate | Self::TopicTracker | Self::MultiCamFrame => "Podcasts & Talk Shows",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BroadcastGraphicConfig {
    pub kind: BroadcastGraphicKind,
    pub badge_text: String,       // e.g. "BREAKING NEWS", "LIVE", "GOAL!", "HALFTIME", "HOST"
    pub title: String,            // Headline, Player Name, Speaker Name, Tournament Name, OTS Title
    pub subtitle: String,         // Sub-headline, Team & Position, Title/@handle, Location City
    pub secondary_text: String,   // Social handle, Player Out, Away Team Name
    pub jersey_number: String,    // e.g. "#10"
    pub stats: Vec<(String, String)>, // e.g. [("GOALS", "2"), ("ASSISTS", "1"), ("SHOTS", "5")] or OTS bullet points / chapters
    pub active_index: usize,      // Active chapter index for TopicTracker
    pub align_right: bool,        // Corner/side placement (Top-Right vs Top-Left, OTS Right vs Left)
    pub four_up_grid: bool,       // MultiCamFrame: false = 2-Up Split, true = 4-Up Quad
    pub accent_color: [u8; 4],
    pub secondary_color: [u8; 4],
    pub bg_color: [u8; 4],
    pub text_color: [u8; 4],
    #[serde(default)]
    pub primary_image_path: String,
    #[serde(default)]
    pub secondary_image_path: String,
}

impl BroadcastGraphicConfig {
    pub fn default_of(kind: BroadcastGraphicKind) -> Self {
        match kind {
            BroadcastGraphicKind::MatchupBanner => Self {
                kind,
                badge_text: "CHAMPIONSHIP MATCHUP · HALFTIME".into(),
                title: "LUSAKA FC".into(),
                subtitle: "2  -  1".into(),
                secondary_text: "KITWE UNITED".into(),
                jersey_number: String::new(),
                stats: vec![
                    ("POSSESSION".into(), "58%  |  42%".into()),
                    ("SHOTS ON TARGET".into(), "7  |  4".into()),
                    ("FOULS".into(), "6  |  9".into()),
                ],
                active_index: 0,
                align_right: false,
                four_up_grid: false,
                accent_color: [22, 92, 180, 255],
                secondary_color: [196, 40, 28, 255],
                bg_color: [16, 20, 30, 238],
                text_color: [255, 255, 255, 255],
                primary_image_path: String::new(),
                secondary_image_path: String::new(),
            },
            BroadcastGraphicKind::PlayerStatCard => Self {
                kind,
                badge_text: "PLAYER STATS".into(),
                title: "MWAPE BANDA".into(),
                subtitle: "FORWARD · LUSAKA FC".into(),
                secondary_text: String::new(),
                jersey_number: "10".into(),
                stats: vec![
                    ("GOALS".into(), "2".into()),
                    ("ASSISTS".into(), "1".into()),
                    ("SHOTS".into(), "5".into()),
                ],
                active_index: 0,
                align_right: false,
                four_up_grid: false,
                accent_color: [223, 155, 8, 255],
                secondary_color: [22, 92, 180, 255],
                bg_color: [18, 22, 32, 236],
                text_color: [255, 255, 255, 255],
                primary_image_path: String::new(),
                secondary_image_path: String::new(),
            },
            BroadcastGraphicKind::EventAlert => Self {
                kind,
                badge_text: "SUBSTITUTION".into(),
                title: "IN: #14 K. PHIRI".into(),
                subtitle: "OUT: #9 T. MULENGA".into(),
                secondary_text: "68' · LUSAKA FC".into(),
                jersey_number: "14".into(),
                stats: Vec::new(),
                active_index: 0,
                align_right: false,
                four_up_grid: false,
                accent_color: [34, 178, 86, 255],
                secondary_color: [212, 46, 42, 255],
                bg_color: [18, 22, 32, 240],
                text_color: [255, 255, 255, 255],
                primary_image_path: String::new(),
                secondary_image_path: String::new(),
            },
            BroadcastGraphicKind::BreakingNewsLowerThird => Self {
                kind,
                badge_text: "BREAKING NEWS".into(),
                title: "MAJOR DEVELOPMENTS UNFOLDING LIVE".into(),
                subtitle: "Correspondents reporting live with full studio analysis".into(),
                secondary_text: String::new(),
                jersey_number: String::new(),
                stats: Vec::new(),
                active_index: 0,
                align_right: false,
                four_up_grid: false,
                accent_color: [214, 32, 32, 255],
                secondary_color: [223, 155, 8, 255],
                bg_color: [16, 19, 26, 242],
                text_color: [255, 255, 255, 255],
                primary_image_path: String::new(),
                secondary_image_path: String::new(),
            },
            BroadcastGraphicKind::LiveLocationBug => Self {
                kind,
                badge_text: "LIVE".into(),
                title: "LUSAKA, ZAMBIA".into(),
                subtitle: "CITY CENTRE · FIELD REPORT".into(),
                secondary_text: String::new(),
                jersey_number: String::new(),
                stats: Vec::new(),
                active_index: 0,
                align_right: false,
                four_up_grid: false,
                accent_color: [214, 32, 32, 255],
                secondary_color: [255, 255, 255, 255],
                bg_color: [16, 19, 26, 224],
                text_color: [255, 255, 255, 255],
                primary_image_path: String::new(),
                secondary_image_path: String::new(),
            },
            BroadcastGraphicKind::OtsBox => Self {
                kind,
                badge_text: "KEY HIGHLIGHTS".into(),
                title: "MARKET & ECONOMIC BRIEFING".into(),
                subtitle: "STUDIO GRAPHICS".into(),
                secondary_text: String::new(),
                jersey_number: String::new(),
                stats: vec![
                    ("01".into(), "GDP growth projected at 4.8%".into()),
                    ("02".into(), "Energy investment expands".into()),
                    ("03".into(), "Live Q&A coming up next".into()),
                ],
                active_index: 0,
                align_right: true,
                four_up_grid: false,
                accent_color: [28, 118, 214, 255],
                secondary_color: [223, 155, 8, 255],
                bg_color: [16, 22, 36, 232],
                text_color: [255, 255, 255, 255],
                primary_image_path: String::new(),
                secondary_image_path: String::new(),
            },
            BroadcastGraphicKind::Nameplate => Self {
                kind,
                badge_text: "HOST".into(),
                title: "CHANDA MWALE".into(),
                subtitle: "Executive Producer & Host".into(),
                secondary_text: "@chandamwale".into(),
                jersey_number: String::new(),
                stats: Vec::new(),
                active_index: 0,
                align_right: false,
                four_up_grid: false,
                accent_color: [223, 155, 8, 255],
                secondary_color: [64, 168, 240, 255],
                bg_color: [18, 21, 28, 232],
                text_color: [255, 255, 255, 255],
                primary_image_path: String::new(),
                secondary_image_path: String::new(),
            },
            BroadcastGraphicKind::TopicTracker => Self {
                kind,
                badge_text: "NOW DISCUSSING".into(),
                title: "PODCAST CHAPTERS".into(),
                subtitle: String::new(),
                secondary_text: String::new(),
                jersey_number: String::new(),
                stats: vec![
                    ("01".into(), "Opening Headlines".into()),
                    ("02".into(), "Deep Dive Interview".into()),
                    ("03".into(), "Audience Q&A".into()),
                    ("04".into(), "Final Takeaways".into()),
                ],
                active_index: 1,
                align_right: true,
                four_up_grid: false,
                accent_color: [223, 155, 8, 255],
                secondary_color: [42, 162, 128, 255],
                bg_color: [18, 21, 28, 224],
                text_color: [255, 255, 255, 255],
                primary_image_path: String::new(),
                secondary_image_path: String::new(),
            },
            BroadcastGraphicKind::MultiCamFrame => Self {
                kind,
                badge_text: "LIVE PODCAST STUDIO".into(),
                title: "HOST CAM".into(),
                subtitle: "GUEST CAM".into(),
                secondary_text: "CAM 3 | CAM 4".into(),
                jersey_number: String::new(),
                stats: Vec::new(),
                active_index: 0,
                align_right: false,
                four_up_grid: false,
                accent_color: [223, 155, 8, 255],
                secondary_color: [42, 48, 64, 255],
                bg_color: [16, 19, 26, 255],
                text_color: [255, 255, 255, 255],
                primary_image_path: String::new(),
                secondary_image_path: String::new(),
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewsTickerConfig {
    pub badge_label: String,
    pub badge_color: [u8; 4],
    pub items: Vec<String>,
    pub scroll_speed_px: f32,
    pub bg_color: [u8; 4],
    pub text_color: [u8; 4],
    pub font_size: f32,
    pub running: bool,
}

impl Default for NewsTickerConfig {
    fn default() -> Self {
        Self {
            badge_label: "BREAKING".to_string(),
            badge_color: [212, 34, 24, 255],
            items: vec![
                "WELCOME TO LIVE BROADCAST COVERAGE".to_string(),
                "SEND YOUR COMMENTS AND QUESTIONS LIVE ON AIR".to_string(),
            ],
            scroll_speed_px: 85.0,
            bg_color: [16, 18, 24, 236],
            text_color: [244, 246, 250, 255],
            font_size: 22.0,
            running: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommentOverlayConfig {
    pub platform: String,
    pub author: String,
    pub message: String,
    pub pinned: bool,
    pub is_question: bool,
    pub accent_color: [u8; 4],
    pub bg_color: [u8; 4],
}

impl Default for CommentOverlayConfig {
    fn default() -> Self {
        Self {
            platform: "Facebook Live".to_string(),
            author: "Viewer".to_string(),
            message: "Great coverage! Greetings from Lusaka.".to_string(),
            pinned: true,
            is_question: false,
            accent_color: [24, 119, 242, 255],
            bg_color: [18, 21, 28, 238],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SponsorItem {
    pub id: Uuid,
    pub name: String,
    pub tagline: String,
    pub logo_path: String,
    pub duration_secs: f32,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmergencySlateConfig {
    pub active: bool,
    pub auto_on_source_loss: bool,
    pub headline: String,
    pub subtext: String,
    pub bg_color: [u8; 4],
}

impl Default for EmergencySlateConfig {
    fn default() -> Self {
        Self {
            active: false,
            auto_on_source_loss: false,
            headline: "STAND BY — TECHNICAL DIFFICULTIES".to_string(),
            subtext: "We will resume live coverage shortly. Thank you for watching.".to_string(),
            bg_color: [18, 22, 32, 255],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudienceConnectorConfig {
    pub youtube_api_key: String,
    pub youtube_live_chat_id: String,
    pub youtube_connected: bool,
    pub youtube_status: String,
    pub facebook_access_token: String,
    pub facebook_live_video_id: String,
    pub facebook_connected: bool,
    pub facebook_status: String,
    pub comments_enabled_on_output: bool,
}

impl Default for AudienceConnectorConfig {
    fn default() -> Self {
        Self {
            youtube_api_key: String::new(),
            youtube_live_chat_id: String::new(),
            youtube_connected: false,
            youtube_status: "Not connected — add YouTube Data API key & Live Chat ID".to_string(),
            facebook_access_token: String::new(),
            facebook_live_video_id: String::new(),
            facebook_connected: false,
            facebook_status: "Not connected — add Facebook Graph token & Live Video ID".to_string(),
            comments_enabled_on_output: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDuckingConfig {
    pub enabled: bool,
    pub threshold_db: f32,
    pub reduction_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
}

impl Default for AudioDuckingConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            threshold_db: -26.0,
            reduction_db: 12.0,
            attack_ms: 40.0,
            release_ms: 450.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaKind {
    Video,
    Image,
    Audio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChurchWidgetRole {
    Bible,
    Songs,
    Presentation,
    Announcement,
}

impl ChurchWidgetRole {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Bible => "Bible Scripture",
            Self::Songs => "Worship Songs & Hymns",
            Self::Presentation => "Presentation (PPTX / PDF)",
            Self::Announcement => "Announcement / Sermon Card",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChurchWidgetConfig {
    pub role: ChurchWidgetRole,
    pub title: String,
    pub section_label: String,
    pub body: String,
    pub reference: String,
    pub image_path: Option<String>,
    pub speaker_notes: String,
    pub use_projector_theme: bool,
    pub theme_name: String,
    pub layout: crate::church::ChurchThemeLayout,
    pub font_size: f32,
    pub align_center: bool,
    pub text_color: [u8; 4],
    pub reference_color: [u8; 4],
    pub bg_kind: SolidFillKind,
    pub bg_color1: [u8; 4],
    pub bg_color2: [u8; 4],
    pub accent_color: [u8; 4],
    pub bg_opacity: f32,
    pub shadow_enabled: bool,
    pub show_reference: bool,
    #[serde(default)]
    pub logo_path: String,
}

impl ChurchWidgetConfig {
    pub fn default_for(role: ChurchWidgetRole) -> Self {
        match role {
            ChurchWidgetRole::Bible => Self {
                role,
                title: "John 3".into(),
                section_label: "v16".into(),
                body: "For God so loved the world, that he gave his one and only Son, that whoever believes in him should not perish, but have eternal life.".into(),
                reference: "John 3:16 (WEB)".into(),
                image_path: None,
                speaker_notes: String::new(),
                use_projector_theme: false,
                theme_name: "Livestream — Broadcast Scripture Overlay".into(),
                layout: crate::church::ChurchThemeLayout::BroadcastScriptureOverlay,
                font_size: 28.0,
                align_center: false,
                text_color: [255, 255, 255, 255],
                reference_color: [242, 194, 72, 255],
                bg_kind: SolidFillKind::Solid,
                bg_color1: [16, 22, 36, 232],
                bg_color2: [16, 22, 36, 232],
                accent_color: [223, 155, 8, 255],
                bg_opacity: 0.90,
                shadow_enabled: true,
                show_reference: true,
                logo_path: String::new(),
            },
            ChurchWidgetRole::Songs => Self {
                role,
                title: "Amazing Grace".into(),
                section_label: "Verse 1".into(),
                body: "Amazing grace! How sweet the sound\nThat saved a wretch like me!\nI once was lost, but now am found;\nWas blind, but now I see.".into(),
                reference: "John Newton (1779) · Public Domain".into(),
                image_path: None,
                speaker_notes: String::new(),
                use_projector_theme: false,
                theme_name: "Livestream — Transparent Lower Third".into(),
                layout: crate::church::ChurchThemeLayout::TransparentLowerThird,
                font_size: 29.0,
                align_center: true,
                text_color: [255, 255, 255, 255],
                reference_color: [242, 194, 72, 255],
                bg_kind: SolidFillKind::WorshipWaves,
                bg_color1: [14, 17, 26, 224],
                bg_color2: [42, 22, 48, 224],
                accent_color: [223, 155, 8, 255],
                bg_opacity: 0.88,
                shadow_enabled: true,
                show_reference: true,
                logo_path: String::new(),
            },
            ChurchWidgetRole::Presentation => Self {
                role,
                title: "Presentation Deck".into(),
                section_label: "Slide 1".into(),
                body: "Double-click this shot to upload PowerPoint (.pptx/.ppt), ODP, PDF or Slide Images".into(),
                reference: "Lelo Stream Presentation".into(),
                image_path: None,
                speaker_notes: String::new(),
                use_projector_theme: true,
                theme_name: "Projector — Full-Screen Slides".into(),
                layout: crate::church::ChurchThemeLayout::FullScreenLyrics,
                font_size: 38.0,
                align_center: true,
                text_color: [255, 255, 255, 255],
                reference_color: [242, 194, 72, 255],
                bg_kind: SolidFillKind::LinearGradient,
                bg_color1: [16, 22, 38, 255],
                bg_color2: [28, 18, 46, 255],
                accent_color: [223, 155, 8, 255],
                bg_opacity: 1.0,
                shadow_enabled: true,
                show_reference: true,
                logo_path: String::new(),
            },
            ChurchWidgetRole::Announcement => Self {
                role,
                title: "CHURCH ANNOUNCEMENT".into(),
                section_label: "Notice".into(),
                body: "Mid-Week Prayer & Bible Study\nWednesday 18:00 · Main Sanctuary".into(),
                reference: "SUNDAY SERVICE ANNOUNCEMENTS".into(),
                image_path: None,
                speaker_notes: String::new(),
                use_projector_theme: false,
                theme_name: "Livestream — Announcement Lower Third".into(),
                layout: crate::church::ChurchThemeLayout::TransparentLowerThird,
                font_size: 28.0,
                align_center: true,
                text_color: [255, 255, 255, 255],
                reference_color: [242, 194, 72, 255],
                bg_kind: SolidFillKind::Solid,
                bg_color1: [16, 20, 32, 232],
                bg_color2: [24, 30, 48, 232],
                accent_color: [223, 155, 8, 255],
                bg_opacity: 0.90,
                shadow_enabled: true,
                show_reference: true,
                logo_path: String::new(),
            },
        }
    }

    pub fn apply_theme(&mut self, t: &crate::church::ChurchTheme) {
        self.theme_name = t.name.clone();
        self.layout = t.layout;
        self.font_size = t.font_size;
        self.align_center = t.align_center;
        self.text_color = t.text_color;
        self.reference_color = t.reference_color;
        self.bg_kind = t.bg_kind;
        self.bg_color1 = t.bg_color1;
        self.bg_color2 = t.bg_color2;
        self.accent_color = t.accent_color;
        self.bg_opacity = t.bg_opacity;
        self.shadow_enabled = t.shadow_enabled;
        self.show_reference = t.show_reference;
        self.use_projector_theme = !t.layout.is_transparent_overlay();
    }

    pub fn to_slide_and_theme(&self) -> (crate::church::ChurchSlideContent, crate::church::ChurchTheme) {
        let slide = crate::church::ChurchSlideContent {
            title: self.title.clone(),
            section_label: self.section_label.clone(),
            body: self.body.clone(),
            reference: self.reference.clone(),
            image_path: self.image_path.clone(),
            is_scripture: self.role == ChurchWidgetRole::Bible,
            speaker_notes: self.speaker_notes.clone(),
        };
        let theme = crate::church::ChurchTheme {
            id: Uuid::nil(),
            name: self.theme_name.clone(),
            layout: self.layout,
            font_size: self.font_size,
            align_center: self.align_center,
            text_color: self.text_color,
            reference_color: self.reference_color,
            bg_kind: self.bg_kind,
            bg_color1: self.bg_color1,
            bg_color2: self.bg_color2,
            accent_color: self.accent_color,
            bg_opacity: self.bg_opacity,
            shadow_enabled: self.shadow_enabled,
            outline_enabled: false,
            margin_x: 0.06,
            margin_y: 0.08,
            show_reference: self.show_reference,
            church_logo_text: if self.use_projector_theme { self.title.clone() } else { String::new() },
            logo_path: self.logo_path.clone(),
            transition: TransitionKind::Smooth,
        };
        (slide, theme)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SourceSpec {
    Camera {
        device_path: String,
        device_name: String,
        width: u32,
        height: u32,
        fps: u32,
    },
    ScreenCapture {
        display: String,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        fps: u32,
    },
    AudioInput {
        device_id: String,
        device_name: String,
        is_system_audio: bool,
    },
    MediaFile {
        path: String,
        kind: MediaKind,
    },
    NetworkStream {
        url: String,
        protocol: String,
        latency_ms: u32,
    },
    WebPage {
        url: String,
        width: u32,
        height: u32,
        transparent_bg: bool,
        custom_css: String,
        refresh_secs: u32,
    },
    TextWidget(TextWidgetConfig),
    ClockWidget(ClockWidgetConfig),
    SolidColorWidget(SolidColorConfig),
    ImageCarouselWidget(ImageCarouselConfig),
    ScoreboardWidget(ScoreboardConfig),
    TickerWidget(NewsTickerConfig),
    CommentOverlayWidget(CommentOverlayConfig),
    BroadcastGraphic(BroadcastGraphicConfig),
    ChurchWidget(ChurchWidgetConfig),
    TestSignalPattern {
        label: String,
    },
    TestTone {
        freq_hz: f32,
        level_dbfs: f32,
    },
}

impl SourceSpec {
    pub fn category_name(&self) -> &'static str {
        match self {
            Self::Camera { .. } => "Video Capture",
            Self::ScreenCapture { .. } => "Screen Capture",
            Self::AudioInput { .. } | Self::TestTone { .. } => "Audio Capture",
            Self::MediaFile { .. } => "Media Files",
            Self::NetworkStream { .. } | Self::WebPage { .. } => "Network",
            Self::TextWidget(_)
            | Self::ClockWidget(_)
            | Self::ScoreboardWidget(_)
            | Self::TickerWidget(_)
            | Self::CommentOverlayWidget(_)
            | Self::BroadcastGraphic(_)
            | Self::ChurchWidget(_) => "Overlays",
            Self::SolidColorWidget(_) | Self::TestSignalPattern { .. } => "Backgrounds",
            Self::ImageCarouselWidget(_) => "Media Files",
        }
    }

    pub fn has_video(&self) -> bool {
        !matches!(
            self,
            Self::AudioInput { .. }
                | Self::TestTone { .. }
                | Self::MediaFile {
                    kind: MediaKind::Audio,
                    ..
                }
        )
    }

    pub fn has_audio(&self) -> bool {
        matches!(
            self,
            Self::AudioInput { .. }
                | Self::TestTone { .. }
                | Self::MediaFile {
                    kind: MediaKind::Video | MediaKind::Audio,
                    ..
                }
                | Self::NetworkStream { .. }
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaybackEndAction {
    Loop,
    Hold,
    Remove,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaPlaybackState {
    pub playing: bool,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub mark_in_secs: f64,
    pub mark_out_secs: f64,
    pub speed: f32, // 0.25, 0.5, 1.0, 2.0
    pub when_finished: PlaybackEndAction,
    pub remember_position: bool,
    pub autoplay_on_live: bool,
}

impl Default for MediaPlaybackState {
    fn default() -> Self {
        Self {
            playing: true,
            position_secs: 0.0,
            duration_secs: 0.0,
            mark_in_secs: 0.0,
            mark_out_secs: 0.0,
            speed: 1.0,
            when_finished: PlaybackEndAction::Loop,
            remember_position: false,
            autoplay_on_live: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShotLayer {
    pub id: Uuid,
    pub name: String,
    pub source: SourceSpec,
    pub visible: bool,
    pub locked: bool,
    pub video: VideoProperties,
    pub audio: AudioLayerProperties,
    pub filters: Vec<VideoFilter>,
    pub motion: MotionBuild,
    pub playback: MediaPlaybackState,
}

impl ShotLayer {
    pub fn new(name: impl Into<String>, source: SourceSpec) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            source,
            visible: true,
            locked: false,
            video: VideoProperties::default(),
            audio: AudioLayerProperties::default(),
            filters: Vec::new(),
            motion: MotionBuild::default(),
            playback: MediaPlaybackState::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaylistCompletion {
    Loop,
    Hold,
    Remove,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistItem {
    pub id: Uuid,
    pub name: String,
    pub source: SourceSpec,
    pub duration_secs: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistConfig {
    pub items: Vec<PlaylistItem>,
    pub active_index: usize,
    pub shuffle: bool,
    pub remember_position: bool,
    pub completion: PlaylistCompletion,
    pub transition: TransitionKind,
    pub elapsed_in_item_secs: f64,
}

impl Default for PlaylistConfig {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            active_index: 0,
            shuffle: false,
            remember_position: false,
            completion: PlaylistCompletion::Loop,
            transition: TransitionKind::Smooth,
            elapsed_in_item_secs: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shot {
    pub id: Uuid,
    pub name: String,
    pub layers: Vec<ShotLayer>,
    pub hotkey: Option<String>,
    pub playlist: Option<PlaylistConfig>,
    pub is_replay: bool,
}

impl Shot {
    pub fn new(name: impl Into<String>, layers: Vec<ShotLayer>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            layers,
            hotkey: None,
            playlist: None,
            is_replay: false,
        }
    }

    pub fn is_playlist(&self) -> bool {
        self.playlist.is_some()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MasterLayer {
    pub index: usize, // 1..=5
    pub name: String,
    pub role_label: String,
    pub visible: bool,
    pub locked: bool,
    pub shots: Vec<Shot>,
    /// None means "Clear Layer" is selected
    pub preview_shot_id: Option<Uuid>,
    pub live_shot_id: Option<Uuid>,
}

impl MasterLayer {
    pub fn preview_shot(&self) -> Option<&Shot> {
        let id = self.preview_shot_id?;
        self.shots.iter().find(|s| s.id == id)
    }

    pub fn live_shot(&self) -> Option<&Shot> {
        let id = self.live_shot_id?;
        self.shots.iter().find(|s| s.id == id)
    }
}

/// All 22 Wirecast transitions from rsrc/patois_common_en.xml + Stingers
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransitionKind {
    Cut,
    Smooth,
    Wheel,
    Dissolve,
    BarsSwipe,
    BlurFade,
    Bowstring,
    CopyMachine,
    Cube,
    DisintegrateWithMask,
    Flash,
    LongSlide,
    Mod,
    PageCurl,
    PageCurlWithShadow,
    Ripple,
    SideAway,
    SlideLeft,
    Squash,
    SwingDoor,
    Swipe,
    Swoop,
    Stinger(Uuid),
}

impl TransitionKind {
    pub fn builtin_all() -> &'static [Self] {
        &[
            Self::Cut,
            Self::Smooth,
            Self::Wheel,
            Self::Dissolve,
            Self::BarsSwipe,
            Self::BlurFade,
            Self::Bowstring,
            Self::CopyMachine,
            Self::Cube,
            Self::DisintegrateWithMask,
            Self::Flash,
            Self::LongSlide,
            Self::Mod,
            Self::PageCurl,
            Self::PageCurlWithShadow,
            Self::Ripple,
            Self::SideAway,
            Self::SlideLeft,
            Self::Squash,
            Self::SwingDoor,
            Self::Swipe,
            Self::Swoop,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Cut => "Cut",
            Self::Smooth => "Smooth",
            Self::Wheel => "Wheel",
            Self::Dissolve => "Dissolve",
            Self::BarsSwipe => "Bars Swipe",
            Self::BlurFade => "Blur Fade",
            Self::Bowstring => "Bowstring",
            Self::CopyMachine => "Copy Machine",
            Self::Cube => "Cube",
            Self::DisintegrateWithMask => "Disintegrate",
            Self::Flash => "Flash",
            Self::LongSlide => "Long Slide",
            Self::Mod => "Mod",
            Self::PageCurl => "Page Curl",
            Self::PageCurlWithShadow => "Page Curl Shadow",
            Self::Ripple => "Ripple",
            Self::SideAway => "Side Away",
            Self::SlideLeft => "Slide Left",
            Self::Squash => "Squash",
            Self::SwingDoor => "Swing Door",
            Self::Swipe => "Swipe",
            Self::Swoop => "Swoop",
            Self::Stinger(_) => "Stinger",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransitionSpeed {
    Slowest, // 2.0s
    Slow,    // 1.2s
    Normal,  // 0.6s
    Faster,  // 0.3s
    Fastest, // 0.15s
}

impl TransitionSpeed {
    pub fn duration_secs(self) -> f32 {
        match self {
            Self::Slowest => 2.0,
            Self::Slow => 1.2,
            Self::Normal => 0.6,
            Self::Faster => 0.3,
            Self::Fastest => 0.15,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Slowest => "Slowest",
            Self::Slow => "Slow",
            Self::Normal => "Normal",
            Self::Faster => "Faster",
            Self::Fastest => "Fastest",
        }
    }
    pub fn all() -> &'static [Self] {
        &[
            Self::Slowest,
            Self::Slow,
            Self::Normal,
            Self::Faster,
            Self::Fastest,
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StingerTransition {
    pub id: Uuid,
    pub name: String,
    pub video_path: String,
    pub cut_point_fraction: f32, // 0.0..1.0 where A/B swap occurs
    pub duration_secs: f32,
    pub include_audio: bool,
    pub volume: f32,
}

fn default_true() -> bool {
    true
}
fn default_quality_preset() -> String {
    "veryfast".into()
}
fn default_rate_control() -> String {
    "CBR".into()
}
fn default_crf() -> u32 {
    23
}
fn default_tune() -> String {
    "zerolatency".into()
}
fn default_timecode_interval() -> u32 {
    30
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncoderPreset {
    pub id: String,
    pub name: String,
    pub group: String,
    #[serde(default = "default_true")]
    pub video_enabled: bool,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub video_codec: String, // "libx264", "libx265", "h264_nvenc", "h264_qsv", "h264_vaapi", "h264_videotoolbox", "prores_ks"
    pub video_bitrate_kbps: u32,
    #[serde(default = "default_rate_control")]
    pub rate_control: String, // "CBR", "VBR", "CRF"
    #[serde(default = "default_crf")]
    pub crf: u32,
    #[serde(default)]
    pub use_custom_buffer: bool,
    #[serde(default)]
    pub buffer_size_kbps: u32,
    #[serde(default = "default_quality_preset")]
    pub quality_preset: String, // "ultrafast".."slow"
    pub keyframe_interval_frames: u32,
    pub profile: String, // "baseline", "main", "high"
    #[serde(default = "default_tune")]
    pub tune: String, // "(None)", "zerolatency", "film", "animation", "stillimage"
    #[serde(default)]
    pub strict_cbr: bool,
    #[serde(default)]
    pub keyframe_aligned: bool,
    #[serde(default)]
    pub timecode_enabled: bool,
    #[serde(default = "default_timecode_interval")]
    pub timecode_interval_frames: u32,
    #[serde(default)]
    pub gpu_acceleration: bool,
    #[serde(default)]
    pub x264_options: String,
    #[serde(default = "default_true")]
    pub audio_enabled: bool,
    pub audio_codec: String, // "aac", "pcm_s16le"
    pub audio_bitrate_kbps: u32,
    pub audio_sample_rate: u32,
    pub audio_channels: u32,
    pub container: String, // "mp4", "mov", "mkv", "flv", "mpegts"
}

impl Default for EncoderPreset {
    fn default() -> Self {
        Self {
            id: "custom".into(),
            name: "Custom H.264".into(),
            group: "Flash".into(),
            video_enabled: true,
            width: 1280,
            height: 720,
            fps: 30,
            video_codec: "libx264".into(),
            video_bitrate_kbps: 4000,
            rate_control: "CBR".into(),
            crf: 23,
            use_custom_buffer: false,
            buffer_size_kbps: 8000,
            quality_preset: "veryfast".into(),
            keyframe_interval_frames: 60,
            profile: "high".into(),
            tune: "zerolatency".into(),
            strict_cbr: false,
            keyframe_aligned: true,
            timecode_enabled: false,
            timecode_interval_frames: 30,
            gpu_acceleration: false,
            x264_options: String::new(),
            audio_enabled: true,
            audio_codec: "aac".into(),
            audio_bitrate_kbps: 192,
            audio_sample_rate: 48000,
            audio_channels: 2,
            container: "mp4".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DestinationKind {
    RecordToDisk,
    RtmpServer,
    Srt,
    YouTubeLive,
    FacebookLive,
    Twitch,
    Vimeo,
    LinkedInLive,
    Wowza,
    VirtualCamera,
    NdiOutput,
}

impl DestinationKind {
    pub fn all() -> &'static [Self] {
        &[
            Self::RecordToDisk,
            Self::RtmpServer,
            Self::Srt,
            Self::YouTubeLive,
            Self::FacebookLive,
            Self::Twitch,
            Self::Vimeo,
            Self::LinkedInLive,
            Self::Wowza,
            Self::VirtualCamera,
            Self::NdiOutput,
        ]
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::RecordToDisk => "Record to Disk - MP4 / MOV / MKV",
            Self::RtmpServer => "RTMP Server",
            Self::Srt => "SRT (Caller / Listener)",
            Self::YouTubeLive => "YouTube Live",
            Self::FacebookLive => "Facebook Live",
            Self::Twitch => "Twitch",
            Self::Vimeo => "Vimeo Live",
            Self::LinkedInLive => "LinkedIn Live",
            Self::Wowza => "Wowza Streaming Engine",
            Self::VirtualCamera => "Virtual Camera (v4l2loopback)",
            Self::NdiOutput => "NDI Output",
        }
    }

    pub fn is_network_stream(self) -> bool {
        matches!(
            self,
            Self::RtmpServer
                | Self::Srt
                | Self::YouTubeLive
                | Self::FacebookLive
                | Self::Twitch
                | Self::Vimeo
                | Self::LinkedInLive
                | Self::Wowza
        )
    }

    pub fn default_rtmp_url(self) -> &'static str {
        match self {
            Self::YouTubeLive => "rtmp://a.rtmp.youtube.com/live2",
            Self::FacebookLive => "rtmps://live-api-s.facebook.com:443/rtmp/",
            Self::Twitch => "rtmp://live.twitch.tv/app",
            Self::Vimeo => "rtmps://rtmp-global.cloud.vimeo.com:443/live",
            Self::LinkedInLive => "rtmps://1.rtmp.linkedin.com:443/live",
            Self::Wowza => "rtmp://localhost:1935/live",
            _ => "rtmp://127.0.0.1:1935/live",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileNamingMode {
    FilenameOnly,
    AutoIncrement,
    Timestamp,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputDestination {
    pub id: Uuid,
    pub name: String,
    pub enabled: bool,
    pub kind: DestinationKind,
    pub encoder_preset_id: String,
    pub audio_track: usize, // 1..=8
    // Streaming fields
    pub address: String,
    pub stream_key: String,
    pub user_agent: String,
    pub username: String,
    pub password: String,
    // SRT fields
    pub srt_port: u16,
    pub srt_passphrase: String,
    pub srt_stream_id: String,
    pub srt_mode_listener: bool,
    // Recording fields
    pub file_path: String,
    pub file_naming: FileNamingMode,
    // Virtual Camera
    pub vcam_device: String,
    pub vcam_flip_h: bool,
    // Advanced
    pub stream_delay_secs: u32,
    pub live_captions: bool,
    pub auto_reconnect: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReplayActivationMode {
    Manual,
    OnRecord,
    OnBroadcast,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayIsoConfig {
    pub enabled_program_replay: bool,
    pub replay_folder: String,
    pub unlimited_duration: bool,
    pub max_duration_minutes: u32,
    pub default_clip_duration_secs: u32,
    pub default_speed: f32,
    pub target_master_layer: usize, // 1..=5
    pub show_in_preview_after_create: bool,
    pub mute_replay_audio: bool,
    pub activate_on: ReplayActivationMode,
    pub iso_sources: Vec<String>,
}

impl Default for ReplayIsoConfig {
    fn default() -> Self {
        let folder = dirs::video_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("/tmp"))
            .join("WirecastReplays")
            .to_string_lossy()
            .to_string();
        Self {
            enabled_program_replay: true,
            replay_folder: folder,
            unlimited_duration: false,
            max_duration_minutes: 15,
            default_clip_duration_secs: 15,
            default_speed: 0.5,
            target_master_layer: 3,
            show_in_preview_after_create: true,
            mute_replay_audio: true,
            activate_on: ReplayActivationMode::Manual,
            iso_sources: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultiViewerLayout {
    OneSlot,
    TwoHorizontal,
    TwoVertical,
    FourSlot,
    TenHorizontal,
    TenVertical,
    SeventeenSlot,
}

impl MultiViewerLayout {
    pub fn all() -> &'static [Self] {
        &[
            Self::OneSlot,
            Self::TwoHorizontal,
            Self::TwoVertical,
            Self::FourSlot,
            Self::TenHorizontal,
            Self::TenVertical,
            Self::SeventeenSlot,
        ]
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::OneSlot => "1 Slot (Live)",
            Self::TwoHorizontal => "2 Slots (Preview + Live Horizontal)",
            Self::TwoVertical => "2 Slots (Preview + Live Vertical)",
            Self::FourSlot => "4 Slots (2x2 Grid)",
            Self::TenHorizontal => "10 Slots (Horizontal)",
            Self::TenVertical => "10 Slots (Vertical)",
            Self::SeventeenSlot => "17 Slots (Broadcast Control Room)",
        }
    }
    pub fn slot_count(self) -> usize {
        match self {
            Self::OneSlot => 1,
            Self::TwoHorizontal | Self::TwoVertical => 2,
            Self::FourSlot => 4,
            Self::TenHorizontal | Self::TenVertical => 10,
            Self::SeventeenSlot => 17,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultiViewerLabelMode {
    Below,
    Superimposed,
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiViewerConfig {
    pub enabled: bool,
    pub layout: MultiViewerLayout,
    pub label_mode: MultiViewerLabelMode,
}

impl Default for MultiViewerConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            layout: MultiViewerLayout::FourSlot,
            label_mode: MultiViewerLabelMode::Superimposed,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PtzCameraConfig {
    pub id: Uuid,
    pub name: String,
    pub protocol: String, // "VISCA over IP (UDP)", "VISCA over IP (TCP)", "ONVIF"
    pub ip_address: String,
    pub port: u16,
    pub visca_address: u8,
    pub pan: f32,
    pub tilt: f32,
    pub zoom: f32,
    pub focus: f32,
    pub pan_speed: f32,
    pub presets: BTreeMap<u32, (f32, f32, f32)>,
}

impl Default for PtzCameraConfig {
    fn default() -> Self {
        Self {
            id: Uuid::new_v4(),
            name: "PTZ Camera 1".to_string(),
            protocol: "VISCA over IP (UDP)".to_string(),
            ip_address: "192.168.1.100".to_string(),
            port: 52381,
            visca_address: 1,
            pan: 0.0,
            tilt: 0.0,
            zoom: 0.0,
            focus: 0.5,
            pan_speed: 0.5,
            presets: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SocialComment {
    pub id: Uuid,
    pub platform: String,
    pub author: String,
    pub message: String,
    pub timestamp: DateTime<Utc>,
    pub queued_for_overlay: bool,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub is_question: bool,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub blocked_author: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MasterAudioState {
    pub preview_volume: f32,
    pub preview_monitor_on: bool,
    pub master_volume: f32,
    pub master_muted: bool,
    pub master_monitor_on: bool,
    pub playback_device: String,
    pub active_audio_track: usize, // 1..=8
    pub feedback_detection: bool,
    pub master_fx_rack: Vec<AudioEffectConfig>,
    #[serde(default = "default_subgroups")]
    pub subgroups: Vec<AudioBusConfig>,
    #[serde(default = "default_aux_buses")]
    pub aux_buses: Vec<AudioBusConfig>,
    #[serde(default = "default_target_lufs")]
    pub target_lufs: f32, // -14.0 Streaming, -16.0 Podcast, -23.0 EBU R128 Broadcast
    #[serde(default)]
    pub stem_format: AudioStemFormat,
}

impl Default for MasterAudioState {
    fn default() -> Self {
        Self {
            preview_volume: 1.0,
            preview_monitor_on: true,
            master_volume: 1.0,
            master_muted: false,
            master_monitor_on: true,
            playback_device: "Default Output".to_string(),
            active_audio_track: 1,
            feedback_detection: true,
            master_fx_rack: Vec::new(),
            subgroups: default_subgroups(),
            aux_buses: default_aux_buses(),
            target_lufs: -14.0,
            stem_format: AudioStemFormat::Wav24,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPreferences {
    pub open_last_document: bool,
    pub show_landing_page: bool,
    pub show_viewership: bool,
    pub transition_button_count: usize, // 1..=3
    pub default_canvas_size: CanvasSize,
    pub video_display_rate: u32, // 24, 25, 30, 50, 60
    pub lock_aspect_ratio_default: bool,
    pub snap_to_layers: bool,
    pub snap_to_canvas: bool,
    pub show_preview_border: bool,
    pub show_live_border: bool,
    pub live_audio_meters_on_shots: bool,
    pub snapshot_folder: String,
    pub recording_folder: String,
    pub fixed_source_latency_ms: u32,
    pub enable_onvif_discovery: bool,
    pub feedback_detection: bool,
    pub language: String,
    pub midi_controller_profile: String,
}

impl Default for AppPreferences {
    fn default() -> Self {
        let pictures = dirs::picture_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("/tmp"))
            .join("WirecastSnapshots")
            .to_string_lossy()
            .to_string();
        let videos = dirs::video_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("/tmp"))
            .join("WirecastRecordings")
            .to_string_lossy()
            .to_string();
        Self {
            open_last_document: true,
            show_landing_page: false,
            show_viewership: true,
            transition_button_count: 2,
            default_canvas_size: CanvasSize::default(),
            video_display_rate: 30,
            lock_aspect_ratio_default: true,
            snap_to_layers: true,
            snap_to_canvas: true,
            show_preview_border: true,
            show_live_border: true,
            live_audio_meters_on_shots: true,
            snapshot_folder: pictures,
            recording_folder: videos,
            fixed_source_latency_ms: 0,
            enable_onvif_discovery: true,
            feedback_detection: true,
            language: "en".to_string(),
            midi_controller_profile: "None".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShotTemplateLayerSpec {
    pub pos_x: f32,
    pub pos_y: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub rot_y: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShotTemplate {
    pub id: String,
    pub name: String,
    pub description: String,
    pub slots: Vec<ShotTemplateLayerSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortcutBinding {
    pub category: String,
    pub action: String,
    pub command_id: String,
    pub keys: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogLevel {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventLogEntry {
    pub timestamp: DateTime<Utc>,
    pub level: LogLevel,
    pub category: String,
    pub message: String,
}

fn default_transition_duration_secs() -> f32 {
    0.75
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectDocument {
    pub version: u32,
    pub name: String,
    pub canvas: CanvasSize,
    pub fps: u32,
    pub master_layers: Vec<MasterLayer>, // Always 5 Master Layers (1..=5)
    pub transition_slots: [TransitionKind; 3],
    pub active_transition_slot: usize, // 0..=2
    pub transition_speed: TransitionSpeed,
    #[serde(default = "default_transition_duration_secs")]
    pub transition_duration_secs: f32,
    pub auto_live: bool,
    pub flip_flop: bool,
    pub show_master_audio: bool,
    pub display_mode: DisplayMode,
    pub shot_bin_zoom: ShotBinZoom,
    pub lock_msd: bool,
    pub lock_preview: bool,
    pub lock_shot_edit: bool,
    pub master_audio: MasterAudioState,
    pub destinations: Vec<OutputDestination>,
    pub encoder_presets: Vec<EncoderPreset>,
    pub stingers: Vec<StingerTransition>,
    pub replay_iso: ReplayIsoConfig,
    pub multiviewer: MultiViewerConfig,
    pub ptz_cameras: Vec<PtzCameraConfig>,
    pub social_comments: Vec<SocialComment>,
    pub favorite_sources: Vec<String>,
    #[serde(default)]
    pub sponsors: Vec<SponsorItem>,
    #[serde(default)]
    pub emergency_slate: EmergencySlateConfig,
    #[serde(default)]
    pub audience_config: AudienceConnectorConfig,
    #[serde(default)]
    pub audio_ducking: AudioDuckingConfig,
    #[serde(default)]
    pub saved_scoreboard_presets: Vec<(String, ScoreboardConfig)>,
    #[serde(default)]
    pub media_bin: Vec<crate::timeline::MediaBinItem>,
    #[serde(default)]
    pub timeline: crate::timeline::TimelineSequence,
    #[serde(default)]
    pub color_grade: crate::grading::ColorGradeConfig,
    #[serde(default)]
    pub saved_grade_presets: Vec<(String, crate::grading::ColorGradeConfig)>,
}

impl ProjectDocument {
    pub fn find_shot(&self, shot_id: Uuid) -> Option<(usize, &Shot)> {
        for (li, layer) in self.master_layers.iter().enumerate() {
            if let Some(shot) = layer.shots.iter().find(|s| s.id == shot_id) {
                return Some((li, shot));
            }
        }
        None
    }

    pub fn find_shot_mut(&mut self, shot_id: Uuid) -> Option<(usize, &mut Shot)> {
        for (li, layer) in self.master_layers.iter_mut().enumerate() {
            if let Some(shot) = layer.shots.iter_mut().find(|s| s.id == shot_id) {
                return Some((li, shot));
            }
        }
        None
    }

    pub fn active_transition(&self) -> TransitionKind {
        self.transition_slots[self.active_transition_slot.min(2)]
    }

    pub fn encoder_preset_by_id(&self, id: &str) -> Option<&EncoderPreset> {
        self.encoder_presets.iter().find(|p| p.id == id)
    }
}
