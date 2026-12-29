# Modular Video Effects & Compositing System

## 1. Architecture
Every Shot Layer and Timeline Clip supports an ordered, non-destructive `Vec<VideoFilter>` stack where each effect can be toggled (`enabled`), reordered, parameter-edited, and keyframed (in the NLE).

## 2. Effects Inventory & Verification Status

| Effect | Processing Backend | Status |
|---|---|---|
| Chroma Key (Green/Blue Screen + Eyedropper + Spill + Solidify + Alpha Clip) | `wc-render` (`effects.rs`) | Tested |
| Luma Key (Threshold + Softness + Invert) | `wc-render` (`effects.rs`) | Functionality implemented |
| 10 Shape Mattes + Border + Corner Radius + Feather | `wc-render` (`compositor.rs`) | Functionality implemented |
| Drop Shadow & Reflection | `wc-render` (`compositor.rs`) | Functionality implemented |
| Gaussian / Box Blur & Background Blur | `wc-render` (`effects.rs`) | Functionality implemented |
| Vignette, Grayscale, Sepia, Invert | `wc-render` (`effects.rs`) | Functionality implemented |
| 3D LUT (`.cube` Trilinear Interpolation) | `wc-render` (`effects.rs`) | Tested |
| Sharpen (Unsharp Mask), Glow / Bloom, Film Grain, Denoise, Lens Distortion | `wc-render` (`wgpu` + CPU) | Designed (Phase 4) |
| Power Window Masks (Ellipse/Rect/Linear + Feather + Invert) | `wc-render` | Designed (Phase 4) |
| Keyframed Effect Parameters | `wc-core`, `wc-render` | Designed (Phase 3–4) |

## 3. GPU & CPU Execution
- `wgpu` WGSL pipeline (`crates/wc-render/src/gpu.rs`) handles GPU-accelerated compositing and colour grading passes on Vulkan/Metal/DX12, with automatic `rayon`-parallelized CPU fallback when running headless or on systems without a discrete/integrated GPU adapter.
