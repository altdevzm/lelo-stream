# Non-Linear Video Editor Architecture (`Edit` Workspace)

## 1. Data Model (`wc-core/src/timeline.rs` — Phase 3)

Non-destructive project timeline stored inside `ProjectDocument`:
- `TimelineSequence`: `id`, `name`, `fps`, `width`, `height`, `playhead_secs`, `in_point_secs`, `out_point_secs`, `snap_enabled`, `ripple_mode`, `zoom_px_per_sec`, `scroll_x_secs`, `tracks: Vec<TimelineTrack>`, `markers: Vec<TimelineMarker>`.
- `TimelineTrack`: `id`, `name`, `kind: TrackKind` (`Video`, `Audio`, `Graphics`, `Adjustment`), `height_px`, `visible`, `muted`, `solo`, `locked`, `volume`, `pan`, `clips: Vec<TimelineClip>`.
- `TimelineClip`: `id`, `asset_id`, `name`, `source: SourceSpec`, `timeline_start_secs`, `source_in_secs`, `duration_secs`, `speed` (supports slow/fast/reverse), `freeze_frame`, `video: VideoProperties`, `audio: AudioLayerProperties`, `grade: ColorGradeStack`, `effects: Vec<VideoFilter>`, `transition_in`, `transition_out`, `keyframes: KeyframeTrackSet`, `fade_in_secs`, `fade_out_secs`, `linked_clip_id`.
- `KeyframeTrackSet`: per-property sorted `Vec<Keyframe>` (`time_secs`, `value: f32`, `interp: InterpolationKind` = `Linear | EaseIn | EaseOut | EaseInOut | Bezier { cp1, cp2 }`) for `pos_x`, `pos_y`, `scale_x`, `scale_y`, `rotation_z`, `opacity`, `crop_*`, `volume`, `exposure`, `contrast`, `saturation`.

## 2. Editing Engine Operations (Undo/Redo Backed)
- **Tools:** Select/Move (`V`), Blade/Split (`B`), Trim In/Out, Ripple Delete/Trim, Roll Edit (adjacent edit point), Slip (shift `source_in` keeping duration), Slide (move clip between neighbors), Freeze Frame / Frame Hold, Reverse, Speed Ramp.
- **Frame-Accurate Timecode:** `HH:MM:SS:FF` derived strictly from `sequence.fps` (24 / 25 / 30 / 50 / 60); arrow keys step exact `1 / fps` frames; `J / K / L` shuttle transport; `I / O` set In/Out range.
- **Snapping:** Magnetic snapping to playhead, clip edges, markers, and In/Out points within 8 px threshold.

## 3. Playback, Media Bin & Proxy Pipeline
- **Source Monitor + Timeline Program Monitor:** Independent scrubbing of raw Media Bin clips (set In/Out → Insert/Overwrite to Timeline) alongside real-time Timeline Program playback.
- **Background Waveform & Thumbnail Cache:** Async worker extracts mono peak waveforms (`Vec<f32>`) and filmstrip thumbnails per clip without blocking UI.
- **Proxy Workflow:** Optional 1-click FFmpeg 540p/720p intra-frame proxy generation for 4K footage; export automatically renders from full-resolution originals.

## 4. Live ↔ Edit Bridge
- Any recorded live broadcast or Instant Replay clip can be imported onto Track V1/A1 with one click, trimmed, colour-graded, titled, and queued in the background Export Engine—without stopping an active stream.
