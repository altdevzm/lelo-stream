# Export & Background Rendering Engine (`wc-output`)

## 1. Architecture
Offline NLE exports run on a dedicated background **Render Queue** (`RenderQueueEngine`) completely decoupled from the `egui` UI thread and live broadcast pipelines:

- **Input:** Renders frame-accurate RGBA video frames from `CompositorEngine` (evaluating Timeline Tracks, Transitions, Keyframes, Colour Grades, Effects, and Graphics) + synchronized 48 kHz stereo/multitrack PCM audio from `AudioEngine` offline mixdown.
- **Containers:** `MP4`, `MOV`, `MKV`, `WebM`, `WAV`, `FLAC`.
- **Video Codecs:** `libx264` / `h264_vaapi` / `h264_qsv` / `h264_nvenc` / `h264_videotoolbox`, `libx265` / `hevc_vaapi`, `libsvtav1` / `libaom-av1` (when present in host FFmpeg), `prores_ks` (Mezzanine MOV).
- **Audio Codecs:** `aac`, `pcm_s16le` / `pcm_s24le` (WAV), `flac`, `libopus`, `libmp3lame`.
- **Export Scopes:** Full Timeline, In/Out Selected Range, Individual Clip, Audio-Only Mixdown, Isolated Audio Stems, Social Media Aspect Ratio Presets (`16:9 1080p/4K`, `9:16 Vertical`, `1:1 Square`, `4:5 Portrait`).

## 2. Queue Controls & Reliability
- Supports **Queued / Rendering / Paused / Completed / Failed / Cancelled** states.
- Real progress percentage, rendered frames/total frames, live encoding FPS, and ETA calculation.
- **Broadcast Protection:** Automatically yields CPU priority (or pauses on request) if a live broadcast is active.
- **Output Validation:** Runs `ffprobe` post-export check verifying valid container streams, resolution, codec, and non-zero duration before marking a job `Completed`.
- **Logs & Recovery:** Captures FFmpeg stderr diagnostics per job and supports 1-click Retry.
