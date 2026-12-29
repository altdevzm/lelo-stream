pub mod church_render;
pub mod compositor;
pub mod effects;
pub mod gpu;
pub mod grading;
pub mod scopes;
pub mod transitions;
pub mod widgets;

pub use church_render::render_church_slide;
pub use compositor::{CompositorEngine, TransitionProgress};
pub use gpu::GpuCompositor;
pub use grading::{apply_color_grade_rgba, export_grade_to_cube_lut, grade_rgb_pixel};
pub use scopes::{PARADE_W, ScopeData, VEC_SIZE, WAVE_H, WAVE_W};

/// WGSL GPU shader source for Wirecast viewport compositing & chroma-key preview
pub const COMPOSITOR_WGSL: &str = include_str!("shaders/compositor.wgsl");
