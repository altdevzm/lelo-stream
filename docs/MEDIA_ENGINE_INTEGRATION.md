# Shared Media Engine & Workspace Integration Architecture

## 1. Unified Media Engine Across All 6 Workspaces

All workspaces—**Live | Sports | News | Edit | Design | Audience**—share a single coordinated set of Rust crates with zero duplicated decoding or rendering engines:

| Crate | Shared Responsibility |
|---|---|
| `wc-core` | Project document (`.wcst` v2), Live Shots, NLE Timeline/Tracks/Clips/Keyframes, Pro Audio Bus/EQ/Dynamics models, Colour Grading GradeStack, Templates, SQLite settings, System Resource telemetry |
| `wc-media` | Device enumeration, lazy-decoded capture/playback workers, reusable `FramePool`, Media Bin metadata probe (`ffprobe`), background Proxy generator, Waveform & Thumbnail cache |
| `wc-render` | Shared `wgpu` WGSL GPU + `rayon` CPU compositor, Colour Grading GPU shader pass, real-pixel Scopes (Waveform/Parade/Vectorscope/Histogram), 21+ transitions, Stinger decoder, Sports/News/Comment/Title renderers |
| `wc-audio` | Real-time 48 kHz lock-free-bounded Audio Mixer, Parametric Biquad EQ, Dynamics (Comp/Exp/Gate/Lim/DeEss/Sidechain), Subgroups/Aux/Monitor/Stream/Record buses, EBU R128 LUFS metering, multitrack WAV/FLAC stem recorder |
| `wc-output` | Shared Encode-Once Hub (`SharedEncoderWorker`), Independent Distribution Manager (RTMP/RTMPS/SRT/Recording/VirtualCam), 3-Stage Connection Tester, Pre-Broadcast Checklist, Instant Replay buffer, NLE Background Export Queue |
| `wc-app` | `eframe` + `egui` desktop studio housing all 6 persistent workspaces, dockable panels, Inspector, and dialogs—zero heavy decoding/encoding/network work on UI thread |

## 2. Live Broadcast ↔ Non-Linear Editor Integration
1. **Auto-Import Recordings:** When a live recording or Instant Replay clip finishes finalizing, `wc-output` emits a `RecordingFinalized { path, duration_secs, audio_tracks }` event that automatically registers the asset in the project Media Bin.
2. **Edit Without Interrupting Live:** Switching from `Live` to `Edit` keeps Program compositing, audio mixing, shared encoding, and multi-destination streaming running uninterrupted on their P0/P1 worker threads.
3. **Resource-Coordinated Background Exports:** While `output.is_streaming()` is true, the NLE Render Queue runs at reduced thread priority (`nice` / throttled frame pacing) or prompts to pause heavy offline renders if CPU > 80%.
4. **Shared Graphics & Grades:** Lower thirds, scoreboards, tickers, `.cube` LUTs, and colour grades authored in `Design` or `Edit` are stored in the same non-destructive `ProjectDocument` and reusable in `Live`.

## 3. Memory & Buffer Reuse Policy
- `FramePool` recycles fixed-size RGBA buffers (`Arc<Vec<u8>>` / pooled slabs) per resolution instead of heap-allocating 4–8 MB per frame at 30–60 fps.
- Inactive Shot Bin shots and off-playhead NLE clips do **not** run active FFmpeg decoder processes—only visible Preview/Program sources and clips near the NLE playhead are decoded.
