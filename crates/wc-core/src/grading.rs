use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColorSpaceTransfer {
    Rec709,
    Srgb,
    LogToRec709,
}

impl Default for ColorSpaceTransfer {
    fn default() -> Self {
        Self::Rec709
    }
}

impl ColorSpaceTransfer {
    pub fn all() -> &'static [Self] {
        &[Self::Rec709, Self::Srgb, Self::LogToRec709]
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Rec709 => "Rec.709 (Broadcast)",
            Self::Srgb => "sRGB (Web)",
            Self::LogToRec709 => "Log → Rec.709",
        }
    }
}

/// Interactive colour wheel state (2D tint puck + luma wheel)
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ColorWheelParams {
    pub tint_x: f32, // -1.0 (Cyan/Blue) .. +1.0 (Red/Orange)
    pub tint_y: f32, // -1.0 (Magenta) .. +1.0 (Green/Yellow)
    pub luma: f32,   // -1.0 .. +1.0
}

impl Default for ColorWheelParams {
    fn default() -> Self {
        Self {
            tint_x: 0.0,
            tint_y: 0.0,
            luma: 0.0,
        }
    }
}

impl ColorWheelParams {
    /// Convert wheel polar position (tint_x, tint_y) into balanced RGB offsets summing near 0
    pub fn rgb_offset(&self, strength: f32) -> [f32; 3] {
        let r = self.tint_x * strength;
        let g = (self.tint_y * 0.866 - self.tint_x * 0.5) * strength;
        let b = (-self.tint_y * 0.866 - self.tint_x * 0.5) * strength;
        [r + self.luma * strength, g + self.luma * strength, b + self.luma * strength]
    }

    pub fn is_neutral(&self) -> bool {
        self.tint_x.abs() < 1e-4 && self.tint_y.abs() < 1e-4 && self.luma.abs() < 1e-4
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CurvePoint {
    pub x: f32, // 0.0..1.0
    pub y: f32, // 0.0..1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColorCurves {
    pub master: Vec<CurvePoint>,
    pub red: Vec<CurvePoint>,
    pub green: Vec<CurvePoint>,
    pub blue: Vec<CurvePoint>,
    /// 6 hue anchors: Red(0°), Yellow(60°), Green(120°), Cyan(180°), Blue(240°), Magenta(300°)
    pub hue_vs_sat: [f32; 6], // 0.0..2.0 (1.0 neutral)
    pub hue_vs_hue: [f32; 6], // -60.0..+60.0 deg
    pub hue_vs_lum: [f32; 6], // -0.5..+0.5
    pub lum_vs_sat: [f32; 3], // [Shadows, Midtones, Highlights] 0.0..2.0 (1.0 neutral)
}

impl Default for ColorCurves {
    fn default() -> Self {
        let linear = vec![
            CurvePoint { x: 0.0, y: 0.0 },
            CurvePoint { x: 0.25, y: 0.25 },
            CurvePoint { x: 0.5, y: 0.5 },
            CurvePoint { x: 0.75, y: 0.75 },
            CurvePoint { x: 1.0, y: 1.0 },
        ];
        Self {
            master: linear.clone(),
            red: linear.clone(),
            green: linear.clone(),
            blue: linear,
            hue_vs_sat: [1.0; 6],
            hue_vs_hue: [0.0; 6],
            hue_vs_lum: [0.0; 6],
            lum_vs_sat: [1.0; 3],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HslQualifierConfig {
    pub enabled: bool,
    pub hue_center_deg: f32, // 0..360 (skin tone ~ 24°)
    pub hue_width_deg: f32,  // 5..180
    pub sat_min: f32,        // 0..1
    pub sat_max: f32,        // 0..1
    pub luma_min: f32,       // 0..1
    pub luma_max: f32,       // 0..1
    pub softness: f32,       // 0.01..0.5
    pub invert: bool,
    pub highlight_matte: bool,
    pub sec_exposure_ev: f32,
    pub sec_saturation: f32, // 0..2 (1.0 neutral)
    pub sec_hue_shift_deg: f32,
    pub sec_temperature: f32,
}

impl Default for HslQualifierConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            hue_center_deg: 24.0, // Skin-tone default
            hue_width_deg: 36.0,
            sat_min: 0.12,
            sat_max: 0.85,
            luma_min: 0.15,
            luma_max: 0.88,
            softness: 0.12,
            invert: false,
            highlight_matte: false,
            sec_exposure_ev: 0.0,
            sec_saturation: 1.0,
            sec_hue_shift_deg: 0.0,
            sec_temperature: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PowerWindowShape {
    Circle,
    Rectangle,
}

impl Default for PowerWindowShape {
    fn default() -> Self {
        Self::Circle
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PowerWindowConfig {
    pub enabled: bool,
    pub shape: PowerWindowShape,
    pub center_x: f32, // 0..1
    pub center_y: f32, // 0..1
    pub radius_x: f32, // 0.05..1.0
    pub radius_y: f32, // 0.05..1.0
    pub feather: f32,  // 0.01..0.5
    pub invert: bool,
}

impl Default for PowerWindowConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            shape: PowerWindowShape::Circle,
            center_x: 0.5,
            center_y: 0.5,
            radius_x: 0.35,
            radius_y: 0.35,
            feather: 0.12,
            invert: false,
        }
    }
}

/// Complete Non-Destructive Primary + Secondary + LUT Colour Grade
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColorGradeConfig {
    pub enabled: bool,
    pub input_space: ColorSpaceTransfer,

    // Basic Primary Corrections
    pub exposure_ev: f32, // -4.0..+4.0
    pub contrast: f32,    // 0.2..2.5 (1.0 neutral)
    pub brightness: f32,  // -0.5..+0.5
    pub highlights: f32,  // -1.0..+1.0
    pub shadows: f32,     // -1.0..+1.0
    pub whites: f32,      // -1.0..+1.0
    pub blacks: f32,      // -1.0..+1.0
    pub temperature: f32, // -1.0 (Cool) .. +1.0 (Warm)
    pub tint: f32,        // -1.0 (Green) .. +1.0 (Magenta)
    pub saturation: f32,  // 0.0..2.5 (1.0 neutral)
    pub vibrance: f32,    // -1.0..+1.0

    // 4 Professional Colour Wheels
    pub lift: ColorWheelParams,   // Shadows
    pub gamma: ColorWheelParams,  // Midtones
    pub gain: ColorWheelParams,   // Highlights
    pub offset: ColorWheelParams, // Global

    // Curves
    pub curves: ColorCurves,

    // Technical Conversion LUT vs Creative Look LUT
    pub tech_lut_path: String,
    pub tech_lut_intensity: f32,
    pub creative_lut_path: String,
    pub creative_lut_intensity: f32,

    // Secondary Grading (HSL Qualifier + Power Window)
    pub qualifier: HslQualifierConfig,
    pub power_window: PowerWindowConfig,

    // Before/After Split-Screen Comparison
    pub split_screen_enabled: bool,
    pub split_screen_pos: f32, // 0.0..1.0
}

impl Default for ColorGradeConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            input_space: ColorSpaceTransfer::Rec709,
            exposure_ev: 0.0,
            contrast: 1.0,
            brightness: 0.0,
            highlights: 0.0,
            shadows: 0.0,
            whites: 0.0,
            blacks: 0.0,
            temperature: 0.0,
            tint: 0.0,
            saturation: 1.0,
            vibrance: 0.0,
            lift: ColorWheelParams::default(),
            gamma: ColorWheelParams::default(),
            gain: ColorWheelParams::default(),
            offset: ColorWheelParams::default(),
            curves: ColorCurves::default(),
            tech_lut_path: String::new(),
            tech_lut_intensity: 1.0,
            creative_lut_path: String::new(),
            creative_lut_intensity: 1.0,
            qualifier: HslQualifierConfig::default(),
            power_window: PowerWindowConfig::default(),
            split_screen_enabled: false,
            split_screen_pos: 0.5,
        }
    }
}

impl ColorGradeConfig {
    pub fn is_active_non_identity(&self) -> bool {
        if !self.enabled {
            return false;
        }
        self.input_space != ColorSpaceTransfer::Rec709
            || self.exposure_ev.abs() > 1e-4
            || (self.contrast - 1.0).abs() > 1e-4
            || self.brightness.abs() > 1e-4
            || self.highlights.abs() > 1e-4
            || self.shadows.abs() > 1e-4
            || self.whites.abs() > 1e-4
            || self.blacks.abs() > 1e-4
            || self.temperature.abs() > 1e-4
            || self.tint.abs() > 1e-4
            || (self.saturation - 1.0).abs() > 1e-4
            || self.vibrance.abs() > 1e-4
            || !self.lift.is_neutral()
            || !self.gamma.is_neutral()
            || !self.gain.is_neutral()
            || !self.offset.is_neutral()
            || !self.tech_lut_path.is_empty()
            || !self.creative_lut_path.is_empty()
            || self.qualifier.enabled
            || self.power_window.enabled
            || self.curves.hue_vs_sat.iter().any(|&v| (v - 1.0).abs() > 1e-3)
            || self.curves.hue_vs_hue.iter().any(|&v| v.abs() > 1e-3)
            || self.curves.hue_vs_lum.iter().any(|&v| v.abs() > 1e-3)
            || self.curves.lum_vs_sat.iter().any(|&v| (v - 1.0).abs() > 1e-3)
            || curve_is_modified(&self.curves.master)
            || curve_is_modified(&self.curves.red)
            || curve_is_modified(&self.curves.green)
            || curve_is_modified(&self.curves.blue)
    }
}

fn curve_is_modified(pts: &[CurvePoint]) -> bool {
    pts.iter().any(|p| (p.x - p.y).abs() > 1e-3)
}
