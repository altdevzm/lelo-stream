# Professional Audio Engine Architecture (`wc-audio`)

## 1. Signal Flow Graph (48 kHz Stereo Floating-Point Internal Bus)

```text
[Inputs: Mics / USB Interfaces / System Audio / Video Files / Network / NLE Tracks]
   │  (Input Gain dB, Phase Invert Ø, Stereo/Mono/L/R, Delay ms)
   ▼
[Channel Strip DSP Chain]
   1. High-Pass Filter (20–500 Hz, 12 dB/oct biquad)
   2. Low-Pass Filter  (2–20 kHz, 12 dB/oct biquad)
   3. 6-Band Parametric EQ (Low Shelf, 4× Bell, High Shelf — freq/gain/Q biquads)
   4. Dynamics: Noise Gate / Expander → Compressor (threshold/ratio/knee/attack/release/makeup + GR dB) → De-Esser → Brickwall Limiter
   5. Modular Native FX Inserts (Reverb, Delay, Echo, Chorus, Flanger, Phaser, Saturation, Stereo Widener, Exciter, Noise Reduction)
   6. Sidechain Audio Ducking (smooth attack/release envelope from speech trigger channels)
   ▼
[Pre-Fader Tap] ──► PFL Solo Bus / Pre-Fader Aux Sends / Isolated Channel Stem Recorder (WAV/FLAC)
   ▼
[Channel Fader + Constant-Power Pan/Balance + Mute/Solo]
   ▼
[Bus Routing Matrix]
   ├──► Subgroups (e.g. Vocals, Music, Crowd, Guests)
   ├──► Main Mix Bus ──► Master DSP + True-Peak Limiter + EBU R128 LUFS Meter
   ├──► Stream Output Bus (fed to Shared Encoder Hub)
   ├──► Recording Bus (fed to Local Recording + Multitrack Stem Writer)
   └──► Monitor / Headphone Bus (PFL/AFL/Live/Preview deduplicated speaker output)
```

## 2. Real-Time Safety & Reliability
- Mixer loop runs on a dedicated audio thread at fixed 20 ms (`960` stereo frames @ 48 kHz) or configurable buffer sizes (`256 / 512 / 960 / 1024` samples).
- DSP biquad filter coefficients, dynamics envelopes, and ring buffers are pre-allocated per channel; parameter updates swap atomically or via lock-free snapshots without blocking on disk/network I/O.
- Disconnected capture devices automatically enter `DeviceMissing` state with silent zero-fill (preventing noise bursts or crashes) and auto-restore upon hot-plug reconnection.
- Multi-backend speaker output on Linux (`paplay` → `pw-cat` → `ffplay`), macOS (`ffplay`/CoreAudio), and Windows (`ffplay`/WASAPI).

## 3. Loudness & Analysis Engine (ITU-R BS.1770-4 / EBU R128)
- K-weighting biquad filter pair (pre-filter high shelf + RLB high-pass) applied on the Main Mix tap.
- Computes real **Momentary LUFS (400 ms)**, **Short-Term LUFS (3 s)**, **Integrated LUFS (gated)**, **Peak dBFS**, **RMS dBFS**, **True Peak (4× oversampled)**, and **Clipping counter** with configurable target (e.g., `-14 LUFS` streaming / `-23 LUFS` broadcast).

## 4. Plugin Architecture (Native Rust + Future LV2/VST3)
- Every DSP processor implements a uniform `AudioProcessor` trait (`process(&mut [StereoSample], sample_rate)` + `gain_reduction_db()`).
- Native Rust DSP suite ships built-in and fully tested.
- External **LV2** (via `lilv` / `lv2-host`) and **VST3** hosting will be marked `Designed` until an actual host implementation passes load/process tests (we never claim compatibility before verified).
