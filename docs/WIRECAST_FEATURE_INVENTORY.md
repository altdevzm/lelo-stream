# Wirecast 16.5.6 — Complete Feature Inventory

**Reference Artifact:** `wirecast-16-5-6.exe` (SHA-256: `2689d8ba6abd388f143b35ea1bbc8fa12a79ae26c3f04559a3eebea83ded4a1a`, 476,610,696 bytes, NSIS-2 installer containing `Wirecast.msi` -> `product.cab`, 2,209 reconstructed files).  
**Primary Binary:** `Wirecast.exe` (SHA-256: `48de528ab7ffc993d9f9201eea3e05df012fa9b889697be161c1c9fcaa2dec90`, PE32+ x86_64, 13,259,920 bytes).  
**REA MCP Evidence Chain:**
- `ev_53abf2ce4d690dade9397156fa7032924d1d26fd641f401286a570756389a766` (`inspect_pe_overlay` on `wirecast-16-5-6.exe`)
- `ev_5c43e03f13ca2e00652627ef237dd7dbeda3ee3e70b00fc7c2da16dd8f152438` (`inspect_pe_resources` on `wirecast-16-5-6.exe`)
- `ev_dd00a544cba18bd637a5051db02dbfbf199cfc3f1d303524d8929731db56f071` (`inspect_desktop_application` on extracted `wirecast_app`, 2,341 entries)
- `ev_9a1e345eb7d32eaca8877da7b18967adfe646b0e99af31924563481bafeca0eb` (`inspect_pe_imports` on `Wirecast.exe`, 55 DLLs, 3,533 imports)
- `ev_bbd1648f04b14be1f1d53b1da1f195e7f44199720119543cd534a68775508e5d` (`inspect_binary_hardening` on `Wirecast.exe`)
- `ev_94c4dc8ac4accb7bdfb291bdf49bc5d5fca1cb5baf9867ebc4ed4761c25b3ea2` (`inspect_native_exports` on `eva.dll`, 3,167 exports)
- `ev_71f7755c2ac1159fa0e9f250b9b5576ac9628250019e914ecdd87cb5df7551de` (`inspect_native_exports` on `rosa.dll`, 2,775 exports)
- `ev_43be4ac657948e050595e7bf1c93b3ca7896a15442e20ac77b717537245a5798` (`inspect_native_exports` on `mona.dll`, 1,025 exports)

---

## 1. Core Application Architecture (Observed in Shipped Binaries)

| Wirecast Binary / Module | Role Observed via REA MCP & XML |
|---|---|
| `Wirecast.exe` | Main desktop application shell, command routing, document/shot management |
| `eva.dll` (3,167 exports) | Declarative XML GUI framework (`eColorView`, `eFlow`, `eSplitter`, `eScrollView`, `eAudioMeter`, `eRangeSlider`, `eTransport`, `eJogWheel`, `eGridList`) |
| `rosa.dll` (2,775 exports) | GPU video compositing, D3D11/D3D12 shader rasterizers, Chroma Key, Matte, Blur, 3D LUT, Background Removal, Drop Shadow, Transitions, Stingers |
| `mona.dll` (1,025 exports) | Media/audio graph, audio mixer, master clock, A/V sync, delay buffers |
| `Dib.dll` (142 MB) | Codec, demuxer, muxer, encoding & streaming backend (`libx264`, MainConcept AVC/HEVC/AAC, ProRes, RTMP, SRT, MP4/MOV/MKV) |
| `keel.dll` | Core runtime, XML serialization, `patois` localization (12 languages), undo/redo |
| `tsskottie.dll` | Animated Lottie/Skottie vector titles |
| `whisper.dll` | Live speech-to-text CEA-608/708 closed captioning |
| `Processing.NDI.Lib.x64.dll` | NDI network video/audio input and output |
| `ONVIF*.dll` | ONVIF network camera discovery and PTZ control |
| `webrtc_d.dll` | Rendezvous WebRTC remote guest conferencing & audio mixer |
| `audio_plugins/*.dll` | 9 built-in audio DSP plugins (`DeEss`, `Delay`, `DubDelay`, `Dynamics`, `EQ`, `Limiter`, `Loudness`, `MultiBand`, `Noisereduction`) + VST3 plugin scanner |
| `controller_plugins/` | MIDI (`APCmini`, `APC40 mkII`, etc.) and X-Keys hardware control surfaces |
| `sqlite3.dll` | Local persistence for settings, presets, asset metadata, and logs |

---

## 2. Complete Menu Bar Inventory (`rsrc/wirecast.xml` + `rsrc/patois_common_en.xml`)

1. **File**
   - New... (`Ctrl+N`), Open... (`Ctrl+O`), Open Recent
   - Import Media... (`Ctrl+Shift+I`)
   - Save (`Ctrl+S`), Save As... (`Ctrl+Shift+S`)
   - Close Window, Close Tab
   - Preferences (`Ctrl+,`), Always On Top
   - Account/License actions, Exit (`Ctrl+Q`)
2. **Edit**
   - Undo (`Ctrl+Z`), Redo (`Ctrl+Shift+Z`)
   - Cut (`Ctrl+X`), Copy (`Ctrl+C`), Paste (`Ctrl+V`), Paste as New Consolidated Shot (`Ctrl+Alt+V`), Select All (`Ctrl+A`)
   - Edit Shot (`Ctrl+E`), Rename Shot... (`Ctrl+R`), Duplicate Shot (`Ctrl+D`), Duplicate Shot Options..., Delete Shot (`Ctrl+Backspace`)
   - Lock -> Lock All (`Ctrl+Alt+L`), Unlock All (`Ctrl+Alt+U`), Lock Main Layers, Lock Preview, Lock Shot Editing
   - Move to Layer -> Main Layer 1..5 (Title, Foreground, Normal, Background, Audio)
3. **Switch**
   - Go (`Ctrl+G`)
   - Transition Slots 1..3 (`Ctrl+1` Cut, `Ctrl+2` Smooth, `Ctrl+3` Transition 3)
   - Transition Speed -> Slowest, Slow, Normal, Faster, Fastest
   - Manage Stinger Transitions...
   - AutoLive (`Ctrl+L`), Live/Preview Swap (`Ctrl+Alt+W`)
   - Layer Visibility -> Main Layer 1..5 (`Alt+1` .. `Alt+5`)
4. **Media**
   - Start Playing All Movies (`Ctrl+P`), Pause All Movies (`Ctrl+Shift+P`)
   - Shuffle Playlist (`Ctrl+Alt+S`)
   - Assign Placeholder / Reset Placeholder
   - Show Asset Manager
5. **Output**
   - Output Settings... (`Ctrl+Y`)
   - Network Broadcast (`Ctrl+B`), Record To Disk (`Ctrl+K`)
   - Show Recordings (`Ctrl+Shift+R`), Create Snapshot (`Alt+C`)
   - Multi-Viewer Output (`Ctrl+Alt+M`, Configure Displays..., Hide on Deactivate)
   - Secondary Display Live Output (Enable/Configure)
   - Virtual Camera Out (Toggle, Flip Horizontally, Match Canvas / 320x240 / 640x360 / 640x480 / 960x540 / 1280x720 / 1920x1080, Virtual Microphone Toggle)
   - Canvas Size -> 360p (640x360), 480p (854x480), 720p (1280x720), 1080p (1920x1080), UHD (3840x2160), VGA 4:3 (640x480), NTSC 3:2 (720x480), PAL 5:4 (720x576), PAL Anamorphic (1024x576), Vertical 9:16 (720x1280), Custom...
   - Show Statistics...
6. **Layout**
   - Final Mix (Master Audio Meters Toggle)
   - Show Live and Preview, Show Preview Only, Show Live Only
   - Zoom Layers In (`Ctrl+=`), Zoom Layers Out (`Ctrl+-`), Zoom Layers To (50%, 100%, 200%)
   - Go to Layer -> Main Layer 1..5 (`Ctrl+Shift+T/F/N/B/A`)
7. **Replay+ISO**
   - Start/Stop All ISO & Replay Recording
   - Replay Mark In All, Create All Replay Shots (`R`), Save All Replay Shots
   - Configure Replay+ISO Settings...
8. **Social**
   - Facebook -> Create New Poll...
   - Comments (Social Media Message Feed & Comment Overlays)
   - Zoom -> Join Zoom Meeting
9. **Window**
   - Welcome Window
   - Encoder Presets (`Ctrl+Shift+E`)
   - Audio Mixer (`Ctrl+U`)
   - Audio Plugin Explorer
   - PTZ Controller
   - USB Devices
   - Rendezvous Dashboard, Rendezvous Audio Mixer
   - Download Manager, Notifications (User Log)
   - New Layer Window -> Main Layer 1..5 (`Ctrl+T` for Layer 1)
   - Sync Test
10. **Help**
    - Virtual Assistant, User Guide, Tutorial, Feedback, Support Info, Scripting Docs, Acknowledgments, About

---

## 3. Production Feature Domains

### A. Video Production & Compositing
- **5 Master Layers** (`Main Layer 1` [top/Title] through `Main Layer 5` [bottom/Audio]), each holding unlimited shots plus a built-in **Clear Layer** shot and **Add Shot (`+`)** button.
- **Multi-layer Shot Composition**: Each shot contains an ordered stack of visual/audio layers (`Shot Layers` tab) with add/remove/reorder, visibility, lock, and grouping.
- **10 Source Categories (`addsource.xml`)**: All, Favorites, Video Capture (V4L2 cameras, capture cards), Audio Capture (microphones, system audio), Screen Capture (display/window), Network (RTSP/RTMP/SRT/HLS/NDI/Web Display/Rendezvous), Overlays (Titles, Lower Thirds, Scoreboard, Clock, Social Comments, QR Code), Backgrounds (Solid Color / Linear & Radial Gradient, Virtual Sets), Media Files (Video/Image/Audio/Image Carousel), Templates (Fullscreen, Side-by-Side, PiP LR/LL, Stacked, 2-Up, 3-Up, 4-Up, 8-Up, 9-Up, Virtual Sets), Shots (New Blank Shot, New Playlist Shot, Replay Shot).
- **Per-Layer Video Properties (`wirecast.xml`)**: X/Y Position, Width/Height (px or % with aspect-ratio lock), Scale jog wheel, Scale to Fit, Reset Position, Fill Mode (Lock Aspect Ratio, Fill Width, Fill Height, Stretch to Fill), 3D X/Y/Z Rotation, Opacity, Reflection, Border (Width, Inner/Center/Outer Alignment, Color, Corner Radius, Feather, 10 Mattes), Crop (Left/Right/Top/Bottom in px or %), Color Correction (Brightness, Contrast, Gamma, Hue Shift, Saturation), Drop Shadow (Color, Angle, Offset, Opacity, Blur Size), PTZ Preset recall.
- **Video Filters (`chroma_key_gui.xml` & `rosa.dll`)**: Chroma Key (Color swatch, hex, eyedropper, Key Threshold, Black Clip range, White Clip range, Spill Suppression, Solidify, Alpha Clip range, Edge Coloring, Display mode: Result / Alpha White / Alpha Black), Luma Key, Color Key, Blur, Sharpen, 3D LUT, Background Removal / Blur, Matte Filter.
- **Motion Build In / Build Out**: 9 directions (Left, Top, Right, Bottom, Middle, Top-Left, Top-Right, Bottom-Left, Bottom-Right) + Fade, Spin, Scale toggles + Apply to All / Set as Default.
- **22 Transitions (`transitions.xml` + `stinger_transitions_gui.xml`)**: Cut, Smooth, Dissolve, Bars Swipe, Blur Fade, Bowstring, Copy Machine, Cube, Disintegrate With Mask, Flash, Long Slide, Mod, Page Curl, Page Curl With Shadow, Ripple, Side Away, Slide Left, Squash, Swing Door, Swipe, Swoop, plus custom Stinger Transitions (video + alpha + audio + A/B swap mark point).
- **Transition Speeds**: Slowest (2.0s), Slow (1.2s), Normal (0.6s), Faster (0.3s), Fastest (0.15s).

### B. Audio Production (`audio_mixer_gui.xml`)
- **Main Window Meters**: Dual vertical stereo meters (+6 dB to -60 dB) for Preview (left of canvas) and Master/Live (right of canvas) with faders, Mute, and Headphone Monitor toggle.
- **Audio Mixer Window**: Per-source channel strips (Title, Audio Delay in seconds, collapsible FX Plugin rack, L/R meter +6 to -48 dB, vertical fader, L-R Pan slider, Mute, Monitor/Solo) + Final Mix section (Preview Canvas & Live Output meters/faders/mute/monitor, Audio Playback device selector, 8-track Audio Bus Selection & Channel Mapping Matrix, up to 4 additional audio monitor outputs).
- **9 Built-in Audio DSP Effects**: EQ, Dynamics (Compressor/Gate), Limiter, Loudness, MultiBand, De-Esser, Noise Reduction, Delay, Dub Delay.
- **Per-Source Audio Properties**: Volume, Pan, Stereo L/R meters, Mute, Channel Selection (Inherit/Stereo/Left/Right), Multi-channel bus matrix, Audio Delay, Monitor toggle, Feedback Detection.

### C. Graphics, Titles & Widgets
- **Text Widget (`WidgetGlassText.xml`)**: Modes (Direct Text, Text File with live watch, RSS Feed with refresh interval), Font family/face/size presets (18..288), Justification (L/C/R), Vertical Align (T/C/B), Color, Drop Shadow, Background bar/box, Lower-third presets, Crawl/Scroll animation.
- **Clock Widget (`WidgetGlassClock.xml`)**: Wall Clock (date/time formats), Countdown (From duration or To date/time, Stop at Zero / Count Backwards, Auto-start, Start/Stop/Reset), Stopwatch (Auto-start, Start/Stop/Reset).
- **Solid Color Widget (`WidgetGlassSolidColor.xml`)**: Solid Color, Linear Gradient (2 colors + angle), Radial Gradient (2 colors).
- **Image Carousel Widget (`WidgetGlassCarousel.xml`)**: Multi-image slideshow, interval, fade duration, shuffle, add/remove/reorder.
- **Scoreboard Widget (`scoreboard_gui.xml`)**: Home & Visitor team names, scores, +1/+2/+3 quick buttons, live hotkeys (`+`/`-`, `]`/`[`), custom background/team colors & templates.

### D. Broadcasting, Streaming & Recording (`output_settings_gui.xml` & `encoder_presets.xml`)
- **Multi-Destination Simultaneous Output**: Add/remove unlimited destinations; toggle Stream (`Ctrl+B`) and Record (`Ctrl+K`) independently from toolbar or menu.
- **Supported Protocols & Destinations**: RTMP Server (with URL, Stream Key, User-Agent, Credentials), SRT (Caller/Listener, Address, Port, Passphrase, Stream ID), YouTube Live, Facebook Live, Twitch, Vimeo, LinkedIn Live, Wowza, Record to Disk (MP4 / MOV / MKV / FLV with Filename Only / Auto-Increment / Timestamp naming), NDI Output, Virtual Camera Out (v4l2loopback on Linux).
- **Encoder Presets (`encoder_presets.xml`, 280+ shipped presets)**: H.264 (`x264`, `NVENC`, `VAAPI`), H.265/HEVC, ProRes; resolutions from 360p to 4K UHD; 24/25/30/50/60 fps; configurable video bitrate, keyframe interval, profile, AAC audio sample rate/bitrate/channels; Stream Delay (seconds) + estimated RAM; Live Captions toggle.

### E. Media Management & Playlists (`playlist_editor_gui.xml`, `asset_manager_gui.xml`)
- **Media Playback Bar under Preview**: Play/Pause, Mark In / Mark Out range slider, Zoom magnifier, Speed selector (`0.25x`, `0.5x`, `1x`, `2x`), live timecode display, shortcuts (`Y`/`U`/`I`/`O`).
- **Playlist Shots**: Inline bottom playlist editor tab, shot count, total duration, Resume checkbox, Shuffle, Prev/Next (`,`/`.`), Completion mode (Loop / Hold / Remove / Transition to Shot), per-playlist Transition & Go button.
- **Asset Manager**: Inspect all document assets, detect missing/offline media (highlighted red), reassign/relink files, delete unused assets.

### F. Advanced Production Features
- **Instant Replay + ISO Recording**: Continuous ring-buffer / segmented ISO recording of Program or individual sources, Mark-In (`replay_mark_in`), live duration timer, Clear Mark, Create/Update Replay Shot (`R`) with configurable default duration (e.g. 15s), speed (0.25x/0.5x/1x/2x), target layer, and mute option.
- **Multi-Viewer Output**: 1, 2H, 2V, 4, 10H, 10V, and 17-slot layouts with Preview, Live, and Source tiles + tally borders + labels (Below / Superimposed / None).
- **PTZ Camera Controller**: Protocol/IP/Port/VISCA address configuration, D-Pad / Analog Pad / World Map pan-tilt, Zoom/Focus/Speed sliders, and recallable Presets per shot.
- **Statistics & Telemetry**: Live graphs and counters for Output Bitrate, Frame Rate, Dropped Frames, CPU %, Memory, Stream Health, and User Event Log / Notifications.
- **Hardware Controllers & Custom Shortcuts**: Customizable shortcut sets with conflict detection + MIDI / X-Keys controller mapping profiles.
