# Non-Linear Video Editor — Feature Tracking Matrix

Status vocabulary: `Not inspected` | `Designed` | `Interface implemented` | `Functionality implemented` | `Tested` | `Verified` | `Complete`

| Feature | Target Crate | Current Status | Notes |
|---|---|---|---|
| Persistent `Edit` Workspace in Bottom Navigation (`Live \| Sports \| News \| Edit \| Design \| Audience`) | `wc-core`, `wc-app` | Designed | Phase 3 |
| Multi-track Timeline (Scalable Video, Audio, Graphics, Adjustment tracks) | `wc-core`, `wc-app` | Designed | Phase 3 |
| Track Controls (Resize, Reorder, Lock, Hide, Mute, Solo) | `wc-core`, `wc-app` | Designed | Phase 3 |
| Timeline Navigation (Zoom, Scroll, Frame-Accurate `HH:MM:SS:FF`, Snapping, Undo/Redo) | `wc-core`, `wc-app` | Designed | Phase 3 |
| Editing Tools (Select, Blade/Split, Trim, Ripple, Roll, Slip, Slide, Duplicate, Delete) | `wc-core`, `wc-app` | Designed | Phase 3 |
| Speed Control (Slow/Fast Motion, Reverse, Freeze Frame / Frame Hold) | `wc-core`, `wc-media`, `wc-output` | Designed | Phase 3 |
| Media Bin (Folders, Search, `ffprobe` Metadata, Missing Relink, Proxy Toggle) | `wc-media`, `wc-app` | Designed | Asset Manager relinking exists; expanding to full Media Bin |
| Background Filmstrip Thumbnails & Audio Waveform Cache | `wc-media`, `wc-app` | Designed | Phase 3 |
| Dual Source Monitor & Timeline Program Monitor (`J/K/L`, Frame Step, In/Out) | `wc-render`, `wc-app` | Designed | Phase 3 |
| Keyframe Animation Engine (Linear, Ease In/Out, Ease In-Out, Bezier Curves + Curve Editor) | `wc-core`, `wc-render`, `wc-app` | Designed | Phase 3 |
| Editable Clip Transitions (Cut, Cross Dissolve, Fade to/from Black, Wipe, Slide, Push, Zoom) + Audio Crossfade | `wc-render`, `wc-app` | Functionality implemented | All 21 transitions exist in `wc-render`; wiring to timeline clip joins in Phase 3 |
| Titles, Lower Thirds, Tickers, Logos, Captions & Templates on Timeline | `wc-render`, `wc-app` | Functionality implemented | Existing broadcast renderers reused directly on Graphics tracks |
| Auto-Import Live Recordings & Replay Highlights into Timeline | `wc-output`, `wc-app` | Designed | Phase 3 |
