# Wirecast 16.5.6 — Feature Parity Tracking Matrix

Status vocabulary (Section 11):
`Not inspected` | `Inspected` | `Designed` | `Interface implemented` | `Functionality implemented` | `Tested` | `Verified against reference` | `Complete`

---

## 1. Main Application & User Interface

| Feature | Wirecast Reference | Status |
|---|---|---|
| Dark theme exact palette (`colors.xml`) | `rsrc/colors.xml` | Verified against reference |
| Typography scale (`fonts.xml`) | `rsrc/fonts.xml` | Verified against reference |
| Complete 10-Menu Menubar (`File`..`Help`) | `rsrc/wirecast.xml` | Functionality implemented |
| Keyboard shortcut routing (`map_main`) | `rsrc/wirecast.xml` | Functionality implemented |
| Top Production Toolbar (Stream/Record/ISO/Monitor + timecodes + Display Mode) | `rsrc/wirecast.xml` | Functionality implemented |
| Collapsible Left Shot Editor Panel (350px, 6 icon tabs) | `rsrc/wirecast.xml` | Functionality implemented |
| Dual Preview & Program monitors with draggable splitter & snap points | `rsrc/wirecast.xml` | Functionality implemented |
| Preview Audio Meter (+6 to -60 dB, fader, headphone cue) | `rsrc/wirecast.xml` | Functionality implemented |
| Master Audio Meter (+6 to -60 dB, fader, mute, headphone monitor) | `rsrc/wirecast.xml` | Functionality implemented |
| Preview Media Playback Transport Bar (Play/Pause, Scrubber, Speed, Timecode) | `rsrc/wirecast.xml` | Functionality implemented |
| Live Snapshot button & Program Clock | `rsrc/wirecast.xml` | Functionality implemented |
| Center Transition Bar (3 slots, Go button, AutoLive, Flip-Flop, Replay cluster) | `rsrc/wirecast.xml` | Functionality implemented |
| Bottom 5-Master-Layer Shot Bin (`Main Layer 1..5`, Clear Layer, `+`, Eye, Zoom, Drag-and-Drop Reorder & Cross-Layer Move) | `rsrc/wirecast.xml` | Tested |
| OS External File Drag-and-Drop Media Import (`.mp4/.mkv/.mov/.png/.jpg/.wav/.mp3`) | `rsrc/wirecast.xml` | Functionality implemented |
| Bottom Status Bar (Canvas, FPS, Bitrate, Log, Stats) | `rsrc/wirecast.xml` | Functionality implemented |
| Right-click Context Menus & Tooltips | `rsrc/wirecast.xml` | Functionality implemented |
| Undo / Redo Stack (`Ctrl+Z` / `Ctrl+Shift+Z`) | `rsrc/wirecast.xml` | Functionality implemented |
| Project Document Save/Open (`.wcst`) + SQLite Settings DB | `keel.dll`, `sqlite3.dll` | Tested |

---

## 2. Video Production & Compositing

| Feature | Wirecast Reference | Status |
|---|---|---|
| Independent Preview & Program Compositing Pipelines (`wgpu` + `rayon`) | `rosa.dll` | Tested |
| 5 Master Layers stacked compositing + Clear Layer + Layer Visibility | `rsrc/wirecast.xml` | Tested |
| Multi-layer Shot Composition (Add/Remove/Reorder/Visibility/Templates) | `rsrc/wirecast.xml` | Functionality implemented |
| Real Camera Capture (Linux V4L2, macOS AVFoundation, Windows DirectShow) | `eva_plugins/Sources` | Functionality implemented |
| Real Screen Capture (Linux X11 + Wayland PipeWire `gst-launch-1.0`, macOS AVFoundation, Windows GDI) | `SourceSDK/LDP` | Functionality implemented |
| Real Live Web Page Source (`WebPage` headless browser capture + Properties UI) | `rsrc/addsource.xml` | Functionality implemented |
| Real Media File Video/Image Playback (FFmpeg decoder + `image` crate) | `Dib.dll` | Functionality implemented |
| Real Network Video Sources (RTSP/RTMP/SRT/HLS) with Auto-Reconnect | `Dib.dll` | Functionality implemented |
| Shot Transform (Pos, Size, Scale, Aspect Lock, Fill Mode, 3D X/Y/Z Rot) | `rsrc/wirecast.xml` | Functionality implemented |
| Interactive Preview Canvas 8-Handle Resize, Center `(x)--o` Rotation Handle, Drag-to-Move + Center Snapping | `rsrc/prefs_gui.xml`, `vamPreviewEditPanelGlass` | Verified against reference |
| Cropping (Left/Right/Top/Bottom + Reset) | `rsrc/wirecast.xml` | Functionality implemented |
| Color Correction (Brightness, Contrast, Gamma, Hue, Saturation + Reset) | `rsrc/wirecast.xml` | Functionality implemented |
| Border, Corner Radius, Feather & 10 Shape Mattes | `rsrc/matte_list.xml` | Functionality implemented |
| Drop Shadow (Color, Angle, Offset, Opacity, Blur) & Reflection | `rsrc/wirecast.xml` | Functionality implemented |
| Chroma Key, Luma Key (Live Preview Eyedropper, Dual-Thumb Alpha Clip Slider, Spill, Solidify, View Modes) | `rsrc/chroma_key_gui.xml` | Tested |
| Video Filters (Blur, Vignette, Grayscale, Sepia, Invert, Background Blur, 3D LUT `.cube` Trilinear) | `rosa.dll` | Tested |
| Motion Build In / Build Out (9 directions + Fade/Spin/Scale animated smoothstep transitions) | `rsrc/wirecast.xml` | Tested |
| All 21 Built-in Transitions + Real FFmpeg Alpha Stinger Video Decoder + 5 Speeds | `rsrc/transitions.xml` | Tested |
| Shot Templates (Fullscreen, Side-by-Side, PiP LR/LL, Stacked, 3-Up, 4-Up) | `rsrc/shot_templates.xml` | Functionality implemented |

---

## 3. Audio Production

| Feature | Wirecast Reference | Status |
|---|---|---|
| Real Microphone / System Audio Capture (Linux PA/PW, macOS AVF, Windows DShow) | `mona.dll` | Functionality implemented |
| Multi-Source Real-Time Audio Mixer (`Ctrl+U`) | `rsrc/audio_mixer_gui.xml` | Functionality implemented |
| Per-Source Volume, Pan, Mute, Solo, Monitor, Lip-Sync Delay, Channel Mode | `rsrc/audio_mixer_gui.xml` | Functionality implemented |
| Live Stereo Peak/RMS dB Meters (+6 to -60 / -48 dB) | `rsrc/audio_mixer_gui.xml` | Tested |
| All 9 Built-in Real-Time Audio DSP Effects (EQ, Dynamics, Limiter, Loudness, MultiBand, DeEss, NR, Delay, DubDelay) | `audio_plugins/*.dll` | Tested |
| 8-Track Audio Bus Matrix & Audio Playback Device Selection | `rsrc/audio_bus_mapping_gui.xml` | Functionality implemented |
| Real Audio Monitoring Output & Automatic Feedback Detection | `rsrc/prefs_gui.xml` | Functionality implemented |

---

## 4. Graphics, Titles & Widgets

| Feature | Wirecast Reference | Status |
|---|---|---|
| Text / Lower Third Widget (Static/File/RSS, Font, Size, Align, Bg, Shadow, Crawl) | `WidgetGlassText.xml` | Tested |
| Clock Widget (Wall Clock / Countdown / Stopwatch) | `WidgetGlassClock.xml` | Functionality implemented |
| Solid Color / Linear Gradient / Radial Gradient Widget | `WidgetGlassSolidColor.xml` | Tested |
| Image Carousel Slideshow Widget | `WidgetGlassCarousel.xml` | Functionality implemented |
| Live Scoreboard Widget (+1/+2/+3 buttons & `-`/`=`/`[`/`]` hotkeys) | `scoreboard_gui.xml` | Functionality implemented |

---

## 5. Recording, Broadcasting & Advanced Production

| Feature | Wirecast Reference | Status |
|---|---|---|
| Output Settings Dialog (Multi-Destination Manager matching `output_settings_gui.xml`) | `rsrc/output_settings_gui.xml` | Verified against reference |
| Encoder Presets Library & Custom Editor (`Ctrl+Shift+E`, live HW encoder detection badges + VAAPI/QSV/NVENC/VT) | `rsrc/encoder_presets.xml`, `eva_plugins/flash_gui.xml` | Tested |
| Real Local Disk Recording (MP4/MOV/MKV, H.264/HEVC/ProRes, AAC) | `rsrc/record_to_disk_flash_gui.xml` | Tested |
| Real RTMP & SRT Multi-Destination Streaming + Auto-Reconnect | `rsrc/rtmp_flash_gui.xml`, `rsrc/srt_gui.xml` | Functionality implemented |
| Live Program Snapshot PNG Export (`Alt+C`) | `rsrc/wirecast.xml` | Functionality implemented |
| Playlist Shots & Inline Playlist Editor Tab | `rsrc/playlist_editor_gui.xml` | Functionality implemented |
| Asset Manager (Missing Media Detection & Relinking) | `rsrc/asset_manager_gui.xml` | Functionality implemented |
| Instant Replay + ISO Rolling Buffer & Real MP4 Replay Shot Creation (`R`) | `rsrc/iso_replay_settings_gui.xml` | Tested |
| Multi-Viewer Window (1, 2H, 2V, 4, 10H, 10V, 17 tiles + tally) | `rsrc/multimonitor_gui.xml` | Functionality implemented |
| Virtual Camera Output (`v4l2loopback`) | `rsrc/wirecast.xml` | Functionality implemented |
| PTZ Camera Controller (VISCA UDP packet sender, D-Pad, Zoom/Focus, Presets) | `rsrc/ptz_controller_gui.xml` | Functionality implemented |
| Live Statistics & Telemetry Window + Notifications Event Log | `rsrc/statistics_gui.xml` | Functionality implemented |
| Preferences Dialog (8 tabs persisted to SQLite, live UDP/OSC Remote Controller listener on `:9800`) + Social Comments Overlay | `rsrc/prefs_gui.xml`, `ControllerSDKManager` | Tested |
| Cross-Platform Desktop Packaging (Linux `.desktop`/installer, macOS `.app` bundle, Windows Inno Setup, GitHub CI) | Cross-platform delivery | Complete |
