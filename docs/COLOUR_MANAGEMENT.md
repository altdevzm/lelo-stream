# Colour Management Architecture

## 1. Supported Colour Spaces & Transfer Functions
- **Working Space (Default):** Rec.709 / sRGB 8-bit & internal `f32` linear processing inside the grading shader/CPU pipeline to prevent banding and clipping across stacked corrections.
- **Input Transforms:**
  - Rec.709 (Broadcast HD standard, default)
  - sRGB (Screen capture, web graphics, stills)
  - Generic Log / S-Log / C-Log / V-Log via explicit **Technical Input LUTs** (`.cube` 1D/3D) cleanly separated from **Creative Look LUTs** in the UI.
- **Output Colour Tagging:** FFmpeg output streams explicitly tag `-colorspace bt709 -color_primaries bt709 -color_trc bt709` for consistent playback across YouTube, Facebook, VLC, and browsers.

## 2. Honest HDR Boundary
- Per project rules, **HDR10 / HLG 10-bit output is NOT advertised as active** until the full 10-bit capture → 16-bit float `wgpu` surface → 10-bit HEVC/AV1 PQ/HLG encode & metadata pipeline is implemented and validated end-to-end.
- Current verified pipeline: **8-bit SDR Rec.709 / sRGB with internal 32-bit floating-point grading precision** (zero mid-chain quantization loss).

## 3. LUT Management
- Distinguishes **Technical LUT** (camera log conversion, applied first before primaries) from **Creative Look LUT** (applied after primaries/secondaries with adjustable `intensity` 0–100%).
- Supports Adobe `.cube` 3D LUTs (`LUT_3D_SIZE`, already implemented and unit-tested with trilinear interpolation in `wc-render/src/effects.rs`) and `.cube` 1D LUTs (`LUT_1D_SIZE`, added in Phase 4) plus `.cube` LUT export of the current grade!
