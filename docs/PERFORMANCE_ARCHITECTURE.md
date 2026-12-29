# Performance, Shared Encoding & Multi-Destination Distribution Architecture

## 1. Core Principle: Encode Once, Distribute Independently

Instead of spawning N independent FFmpeg video encoders when streaming to YouTube, Facebook, Twitch, and Custom RTMP simultaneously, the engine separates **production**, **encoding**, and **network delivery** into four decoupled stages connected by bounded queues:

```text
[1. Capture & Decode Workers]  (V4L2 / PipeWire / FFmpeg / GStreamer / Audio)
              │  (reused Arc<FrameBuffer> pools, bounded capacity=3)
              ▼
[2. Production & GPU Compositor] (wgpu WGSL + rayon: Preview & Program)
              │  (single Program RGBA stream + 48kHz stereo/multibus PCM)
              ▼
[3. Shared Encoder Hub]         (ONE encode per unique EncoderProfileKey!)
              │  (produces reusable Arc<EncodedPacket> / MPEG-TS/FLV chunks)
              ▼
[4. Distribution Manager]       (Zero-copy Arc fan-out into independent bounded queues)
    ├──► YouTube Worker   (bounded queue=128, independent reconnect & telemetry)
    ├──► Facebook Worker  (bounded queue=128, independent reconnect & telemetry)
    ├──► Custom RTMP/SRT  (bounded queue=128, independent reconnect & telemetry)
    └──► Local Recording  (bounded queue=256, remuxes encoded packets with ~0% extra CPU!)
```

### Encoder Grouping Rule (`EncoderProfileKey`)
Destinations sharing identical `(codec, width, height, fps, video_bitrate_kbps, rate_control, keyframe_interval, audio_bitrate_kbps)` share **one** `SharedEncoderWorker`. If a destination requires a distinct profile (e.g., 9:16 vertical or lower bitrate), a second `SharedEncoderWorker` is spawned only for that profile group.

### Bandwidth Reality
Encoding once cuts CPU/GPU encoding load by up to `(N - 1) / N`, **not** upload bandwidth: 3 destinations at 6 Mbps each still require ~18 Mbps + ~10% audio/protocol overhead. The Resource Monitor explicitly displays **Aggregate Outgoing Upload Bandwidth (Mbps)** alongside per-destination bitrate and dropped packets.

## 2. Fault Isolation & Backpressure
- Each destination worker owns a bounded `crossbeam_channel::bounded::<Arc<EncodedChunk>>(128)` queue.
- **Slow/disconnected destination protection:** If Facebook's network stalls and its queue fills, the fan-out drops packets **only** for Facebook (`try_send`), increments Facebook's `dropped_packets`, marks Facebook `Unstable` (Yellow) → `Disconnected` (Red), and runs exponential-backoff reconnection on Facebook's own worker thread.
- YouTube, local recording, the shared encoder, the compositor, and the `egui` UI thread **never block**.

## 3. CPU, RAM, GPU & Broadcast Priority Protection

| Priority Tier | Subsystem | Protection Policy |
|---|---|---|
| **P0 (Protected)** | Program Compositor + Audio Mixer | Real-time thread scheduling; never blocks on disk/network/UI |
| **P1 (Critical)** | Shared Encoder + Active Broadcast Delivery | Hardware VAAPI/QSV/NVENC/VT with automatic `libx264` fallback |
| **P2 (High)** | Local Recording + Instant Replay Ring Buffer | Bounded frame pool reuse (`FramePool`) to prevent heap churn |
| **P3 (Normal)** | Preview Monitor + Multi-Viewer | Throttled to 15–30 fps under CPU > 85% load |
| **P4 (Background)** | NLE Render Queue, Proxy Generation, Waveform/Thumbnail Cache | Automatically pauses/throttles when `is_streaming()` is active |

## 4. Real Hardware & Resource Monitoring (`wc-core/src/system.rs` — Phase 1)
- **CPU:** Per-core & aggregate utilization via Linux `/proc/stat` (macOS `host_processor_info`, Windows PDH/Win32).
- **RAM:** Process RSS + system available/total RAM via `/proc/meminfo` & `/proc/self/status`.
- **GPU & Encoders:** `wgpu::AdapterInfo` + `/dev/dri/renderD128` + FFmpeg encoder probe (`h264_vaapi`, `hevc_vaapi`, `h264_qsv`, `h264_nvenc`, `h264_videotoolbox`, `libx264`, `libx265`, `libsvtav1`).
- **Pipeline Metrics:** Render frame time (ms), audio buffer fill, encoder FPS, per-destination queue depth, bitrate, latency, dropped frames, and disk free space on recording volumes.
- **Actionable Diagnostics:** Recommends lowering preview FPS, switching to VAAPI/QSV hardware encoding, or pausing background NLE exports when pressure exceeds thresholds.

## 5. Reference Host Hardware (Verified)
- **CPU:** 11th Gen Intel Core i5-1135G7 @ 2.40 GHz (4 cores / 8 threads)
- **RAM:** 35 GiB total
- **GPU:** Intel Iris Xe Graphics (TGL GT2) — Vulkan + VAAPI (`/dev/dri/renderD128`)
- **Toolchains:** FFmpeg 9.0.3, GStreamer 1.28.10, PipeWire/PulseAudio
