# Wirecast Clone — Technical Architecture (Rust + egui + eframe + wgpu)

This document maps Wirecast 16.5.6's native C++ architecture (`eva`, `rosa`, `mona`, `keel`, `Dib`, `audio_plugins`) into a clean, modular, high-performance **Rust + egui + eframe + wgpu** workspace.

---

## 1. Workspace & Crate Architecture

To maintain strict module boundaries and compile-time isolation between UI, state, GPU compositing, audio DSP, media I/O, and streaming/recording, the project is structured as a modular Cargo workspace:

```text
wirecast-rs/
├── Cargo.toml                  # Workspace manifest
├── crates/
│   ├── wc-core/                # Document model, 5 Master Layers, Shots, Layers, Transitions,
│   │                           # Presets, Undo/Redo, Shortcuts, SQLite persistence, Serialization
│   ├── wc-media/               # Real video/audio capture (V4L2 cameras, X11/PipeWire screen,
│   │                           # FFmpeg media file & network stream decoding, image loader,
│   │                           # frame ring buffers, playback speed/mark-in-out)
│   ├── wc-render/              # Real-time wgpu GPU compositor & software fallback pipeline:
│   │                           # independent Preview & Program framebuffers, WGSL shaders for
│   │                           # transform/crop/color/chroma-key/luma-key/blur/sharpen/border/
│   │                           # shadow/mattes/widgets/22 transitions/stingers + Multi-Viewer
│   ├── wc-audio/               # Real-time audio engine (cpal capture & monitor output),
│   │                           # multi-source mixer, 8-bus routing matrix, per-channel delay,
│   │                           # peak/RMS dB metering, feedback detector, 9 real-time DSP FX
│   │                           # (EQ, Dynamics, Limiter, Loudness, MultiBand, DeEss, NR, Delay, DubDelay)
│   ├── wc-output/              # Real encoding, recording & streaming engine (FFmpeg pipeline
│   │                           # with libx264/libx265/NVENC/VAAPI + AAC): simultaneous RTMP,
│   │                           # SRT, YouTube/Facebook/Twitch/Vimeo/Custom, MP4/MOV/MKV disk
│   │                           # recording, Snapshot PNG export, Virtual Camera (v4l2loopback),
│   │                           # Instant Replay ring buffer + ISO recorder, live telemetry
│   └── wc-app/                 # eframe + egui + wgpu desktop application reproducing 100% of
│                               # Wirecast 16.5.6 UI, colors, typography, menus, toolbars,
│                               # 6-tab Inspector, Preview/Program monitors, Audio Mixer,
│                               # Output Settings, Add Source, Preferences, Multi-Viewer,
│                               # PTZ Controller, Stinger Manager, Asset Manager, Statistics
└── docs/                       # Reference research, parity tracking, roadmap, test reports
```

---

## 2. Threading & Real-Time Execution Model

The egui render loop NEVER blocks on capture, decoding, encoding, audio DSP, or network I/O:

1. **UI / Main Thread (`eframe` / `egui` / `wgpu`):**
   - Renders the Wirecast UI at display refresh rate.
   - Uploads latest Preview & Program compositor textures directly to GPU (`egui::TextureHandle` / `wgpu::Texture`).
   - Sends lightweight typed commands (`ProductionCommand`) to engine threads and reads atomic/lock-free telemetry snapshots (`EngineTelemetry`).
2. **Production Compositor Clock Thread (`wc-render`):**
   - Runs at exact target canvas frame rate (`24 / 25 / 29.97 / 30 / 50 / 59.94 / 60 fps`).
   - Evaluates active **Preview** layer stack (5 Master Layers) and **Program** layer stack independently.
   - Drives active Transition interpolation (`t ∈ [0.0, 1.0]` across all 22 transition algorithms + Stingers + Motion Build In/Out).
   - Renders graphics widgets (Text, Lower Thirds, Clock, Solid/Gradient, Carousel, Scoreboard) and video effects (Chroma Key, Luma Key, Color Correction, Crop, Border, Matte, Drop Shadow, Blur, Sharpen, 3D LUT).
   - Pushes completed Program RGBA frames via bounded non-blocking broadcast channels to: (a) UI Program viewport, (b) Recording encoder(s), (c) Streaming encoder(s), (d) Replay ring buffer, (e) Virtual Camera / Multi-Viewer.
3. **Media & Capture Worker Pool (`wc-media`):**
   - One dedicated non-blocking thread per live source:
     - **V4L2 Camera Capture**: Direct Linux `/dev/video*` enumeration and real MJPEG/YUYV/H264 capture (with automatic hot-plug detection & reconnect).
     - **Screen / Window Capture**: Native X11/XShm or PipeWire/FFmpeg `x11grab` real desktop/region capture.
     - **Media File Decoder**: FFmpeg-backed real video/image/audio decoding with seeking, Mark In/Out looping, variable speed (`0.25x`–`2x`), and frame-accurate PTS pacing.
     - **Network Source Decoder**: Real RTSP / RTMP / SRT / HLS / HTTP-MJPEG stream ingestion via FFmpeg with auto-reconnect.
4. **Real-Time Audio Engine (`wc-audio`):**
   - `cpal` audio capture (microphones / line inputs) and monitor output (headphones / speakers).
   - Lock-free ring buffers carry interleaved `f32` 48 kHz stereo PCM frames into the central Audio Mixer.
   - Runs the 9 real-time DSP FX processors per channel and on the Final Mix bus, computes ITU/peak dB meters (`-60` to `+6 dB`), applies per-channel lip-sync delay lines, routes across 8 output tracks/buses, and feeds synchronized PCM directly into `wc-output` encoders.
5. **Output / Encoder Pipeline (`wc-output`):**
   - Each active output destination (RTMP, SRT, Record-to-Disk, ISO, Virtual Camera) runs its own independent `ffmpeg` encoder/muxer process fed via raw RGBA video + f32le/s16le PCM pipes (zero UI blocking, automatic hardware encoder selection with `libx264` fallback, full bitrate/fps/dropped-frame parsing, and automatic stream reconnect on network drop).
   - **Instant Replay Engine**: Maintains a segmented rolling circular buffer on disk/RAM of the Program (and ISO) feed; `Create Replay Shot` slices `[now - duration, now]` or `[mark_in, now]` into a real MP4 clip and immediately registers it as a playable Replay Shot on the configured Master Layer.

---

## 3. Storage & Persistence (`wc-core`)

- **Project Documents (`.wcst` JSON/ZIP archive)**: Full serialization of Master Layers, Shots, Shot Layers, Effects, Audio Mixer settings, Destinations, Playlists, Templates, and Shortcuts.
- **SQLite Database (`rusqlite`)**: Persists user preferences, recent documents, custom encoder presets, saved streaming destinations, hotkey profiles, asset library index, and structured user event logs.

---

## 4. Platform Strategy (Linux Primary + Windows Portability)

- **GUI & GPU**: `eframe` + `egui` + `wgpu` compile natively on both Linux (Vulkan/OpenGL/Wayland/X11) and Windows (DX12/Vulkan).
- **Audio**: `cpal` supports ALSA/PulseAudio/PipeWire on Linux and WASAPI on Windows.
- **Capture**: Trait-based `VideoCaptureBackend` (`v4l2` + `x11grab` on Linux; ready for MediaFoundation/DirectShow/DXGI Desktop Duplication on Windows).
- **Encoding & Streaming**: FFmpeg-based encoder/muxer abstraction runs identically on Linux and Windows with hardware acceleration (`NVENC`, `VAAPI`, `QSV`, `AMF`, `x264`).
