# Professional Colour Grading Engine (`wc-render` + `wgpu`)

## 1. Non-Destructive Node / Layer Grade Pipeline (`ColorGradeStack`)

Every Live Shot Layer, NLE Timeline Clip, and Adjustment Layer holds a non-destructive `ColorGradeStack` evaluated in real time via a `wgpu` WGSL fragment/compute shader with an exact matching `rayon` CPU fallback:

```text
Input RGBA (Linearised or Rec.709/sRGB per Input Space)
  │
  ▼ Stage 1 — Technical Input Transform (Technical 1D/3D LUT / Log-to-Rec.709)
  ▼ Stage 2 — Primary Correction
       • Exposure (2^ev), Temperature (warm/cool matrix), Tint (green/magenta)
       • Lift (shadows), Gamma (midtones), Gain (highlights), Offset (global)
       • Contrast (pivot 0.435), Brightness, Whites, Blacks, Highlights, Shadows
       • Saturation & Skin-Safe Vibrance
  ▼ Stage 3 — 4 Interactive Colour Wheels (Shadows / Midtones / Highlights / Global)
       • Per-wheel (dx, dy) chromaticity offset + luminance ring slider + reset
  ▼ Stage 4 — Curves
       • Master RGB, Red, Green, Blue spline LUTs (256-entry evaluated from control points)
       • Hue vs Saturation, Hue vs Hue, Hue vs Luminance, Luminance vs Saturation (360-entry tables)
  ▼ Stage 5 — Secondary Grading (Nodes / Masks)
       • HSL Qualifier (Hue center/width, Sat range, Lum range, Softness + Skin-Tone preset)
       • Power Windows (Ellipse / Rectangle / Linear Gradient mask with feather & invert)
       • Independent secondary Lift/Gamma/Gain/Sat applied inside matte
  ▼ Stage 6 — Creative Look LUT (.cube 3D/1D LUT + Intensity blend 0..100%)
  ▼ Stage 7 — Output Colour Space & Legal Range Clamp + Before/After Split-Screen Wipe
```

## 2. Live Real-Pixel Scopes (`wc-render/src/scopes.rs` — Phase 4)
Computed strictly from **actual rendered framebuffer pixels** (never fabricated):
- **Luma Waveform:** Column-by-column vertical luminance distribution (`0–100 IRE`), showing clipping & exposure balance.
- **RGB Parade:** Side-by-side Red, Green, and Blue channel waveforms for instant white-balance alignment.
- **Vectorscope:** Real `Cb/Cr` chromaticity plot with Rec.709 color target boxes (`R, Mg, B, Cy, G, Yl`) and the **I-line skin-tone indicator line**.
- **RGB/Luma Histogram:** 256-bin tonal distribution for Red, Green, Blue, and Luminance.

## 3. Grading Workflow Tools
- Interactive **Before / After toggle** and draggable **Split-Screen Wipe** directly on the monitor.
- **Still-Frame Reference** grab & side-by-side comparison.
- **Copy / Paste Grade**, reusable **Grade Presets**, **Adjustment Layers**, and full Undo/Redo history.
