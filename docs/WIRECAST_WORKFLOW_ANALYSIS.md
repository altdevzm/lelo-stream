# Wirecast 16.5.6 — Production Workflows Analysis

This document records the verified user workflows and feature interdependencies derived from Wirecast 16.5.6's XML command graph (`rsrc/wirecast.xml`, `rsrc/output_settings_gui.xml`, `rsrc/audio_mixer_gui.xml`, `rsrc/iso_replay_settings_gui.xml`, `rsrc/playlist_editor_gui.xml`, `rsrc/addsource.xml`).

---

## 1. Dual-Bus Preview / Program Switching Workflow

1. **Master Layer Compositing Model**:
   - Wirecast does NOT use a flat single-scene list like OBS. It uses **5 stacked Master Layers** (`Main Layer 1` = top-most overlay/titles down to `Main Layer 5` = background/audio).
   - Exactly **one shot per Master Layer** is active in **Preview**, and independently **one shot per Master Layer** is active in **Program (Live)**.
   - Selecting `Clear Layer` on a Master Layer clears that layer's contribution without disturbing the other 4 Master Layers.
2. **Standard (AutoLive OFF) Workflow**:
   - Clicking a shot in any Master Layer loads it into **Preview** (gold tally indicator `#DF9B08`) on that Master Layer without changing **Program**.
   - Operators can inspect, resize, reposition, adjust chroma key, or scrub media in Preview while Program continues outputting uninterrupted.
   - Pressing **Go** (`Ctrl+G`) executes the selected transition (`trans_pop_0..2`) at the chosen Transition Speed (`Slowest`..`Fastest`) from current Program state to current Preview state across all changed Master Layers simultaneously.
   - When **Live/Preview Swap (Flip-Flop)** (`Ctrl+Alt+W`) is enabled, completing `Go` swaps the previous Live shots back into Preview for rapid A/B back-and-forth switching.
3. **AutoLive ON (`Ctrl+L`) Workflow**:
   - Clicking any shot in the Shot Bin immediately triggers the active transition to Program.
   - Holding `Shift+Ctrl` temporarily inverts AutoLive for a single click (verified in `patois_common_en.xml: autolive_alert2`).
4. **Layer Visibility Override (`Alt+1`..`Alt+5`)**:
   - Clicking the Eye icon on any Master Layer immediately hides/shows that Master Layer in the composite output.

---

## 2. Adding Sources & Building Multi-Layer Shots

1. Click `+` on any Master Layer (or inside the Shot Layers inspector tab) -> opens the **Add Source** dialog (`addsource.xml`) filtered by 10 categories (Video Capture, Audio Capture, Screen Capture, Network, Overlays, Backgrounds, Media Files, Templates, Shots, Favorites) plus instant search and direct `Add Media File...` browser.
2. Selecting a source and clicking **Add** creates a new Shot on that Master Layer (or adds a new sub-layer inside the currently edited Shot).
3. Double-clicking a shot or pressing `Ctrl+E` opens/focuses the **Left Inspector Panel (`vam_preview_edit_panel`)** with its 6 tabs:
   - Compose multiple sources inside a single shot (e.g., PiP camera over screen capture + lower third) using the **Shot Layers** tab (`+`/`-`/Up/Down).
   - Adjust transform, scale, crop, border/matte, color correction, drop shadow, or apply a **Shot Template** (2-Up, Side-by-Side, PiP LR/LL, 3-Up, 4-Up, 8-Up, 9-Up).
   - Direct canvas manipulation in the Preview viewport lets the operator drag to move and drag corner handles to scale selected layers with optional snap-to-canvas / snap-to-layer guides.

---

## 3. Audio Mixing & Routing Workflow

1. Every active source with audio appears automatically in the **Audio Mixer (`Ctrl+U`)** under **Live Sources**.
2. Operators can adjust per-source Volume, Pan, Audio Delay (ms/s for lip-sync alignment), Mute, Monitor (cue to headphones), and stack built-in DSP effects (EQ, Dynamics, Limiter, Loudness, MultiBand, De-Esser, Noise Reduction, Delay, Dub Delay) in the collapsible `FX` rack.
3. The **Final Mix** section provides independent **Preview Canvas** monitoring and **Live Output** master volume/mute/monitor controls, plus **8-track Audio Bus Mapping** so different output destinations (e.g., Stream vs. Archive Recording vs. Multi-language tracks) can receive distinct audio mixes.
4. **Audio Feedback Detection** automatically mutes local speaker monitoring if feedback is detected without affecting the live broadcast output.

---

## 4. Graphics, Titles, Lower Thirds & Scoreboard Workflow

1. Add a **Title / Text**, **Lower Third**, **Clock**, **Solid Color / Gradient**, **Image Carousel**, or **Scoreboard** source onto Main Layer 1 or 2.
2. Edit content live in the **Source Properties** tab of the Inspector:
   - Text supports static text, live-watched text files, or RSS feeds, with font/size/alignment/shadow/background/crawl controls.
   - Clock supports Wall Clock, Countdown (From duration or To target date/time), and Stopwatch with Start/Stop/Reset & auto-start on Live.
   - Scoreboard updates Home/Visitor names and scores in real time via UI buttons (`+1`, `+2`, `+3`) or global hotkeys (`+`/`-`, `]`/`[`).
3. Motion Build In / Build Out animates graphics cleanly onto and off the canvas during transitions.

---

## 5. Playlist & Media Playback Workflow

1. Dragging media onto a shot or selecting `New Playlist Shot` creates a **Playlist Shot**.
2. Double-clicking a Playlist Shot opens the **Playlist Tab** in the bottom Shot Bin with the inline `playlist_editor_gui` toolbar: shot count, total duration, Resume playback position, Shuffle (`Ctrl+Alt+S`), Prev (`,`) / Next (`.`), Completion mode (Loop / Hold / Remove / Transition to Shot), and Playlist-specific transition.
3. Any video/audio shot in Preview exposes the **Media Playback Bar** directly beneath the Preview canvas: Play/Pause, Mark In (`I`) / Mark Out (`O`) range selection, Jump In (`Y`) / Jump Out (`U`), Magnify zoom, and `0.25x` / `0.5x` / `1x` / `2x` playback speed.

---

## 6. Recording & Multi-Destination Streaming Workflow

1. Open **Output -> Output Settings... (`Ctrl+Y`)**.
2. Click **Add...** to create one or more destinations:
   - **RTMP Server** (Custom RTMP / YouTube Live / Facebook Live / Twitch / Vimeo / LinkedIn / Wowza)
   - **SRT** (Caller or Listener with address, port, passphrase, stream ID)
   - **Record to Disk** (MP4 / MOV / MKV / FLV with Filename Only, Auto-Increment, or Timestamp naming)
   - **NDI Output** / **Virtual Camera Out**
3. Select an **Encoder Preset** (or customize resolution, fps, codec, bitrate, keyframe interval, audio AAC settings) and Audio Track selection.
4. Click **Stream** (`Ctrl+B`) in the top toolbar to start/stop all enabled streaming destinations simultaneously with live elapsed timer, bitrate telemetry, and auto-reconnection on network drop.
5. Click **Record** (`Ctrl+K`) independently to start/stop local disk recording with live elapsed timer and file size tracking.
6. Click the **Snapshot** camera button (`Alt+C`) beneath Program to capture an instant PNG frame of Live output.

---

## 7. Instant Replay & ISO Recording Workflow

1. Configure **Replay+ISO -> Configure...** (`iso_replay_settings_gui.xml`): set replay folder, maximum buffer duration (unlimited or limited), default clip duration (e.g. 15s), default slow-mo speed (`0.25x`/`0.5x`/`1x`/`2x`), target Master Layer, mute option, and activation trigger (Manual / On Record / On Broadcast).
2. Click the **ISO** button in the top toolbar to begin continuous rolling capture of Program (and configured ISO sources).
3. During live action, click **Mark In** in the Replay bar (starts the elapsed timer) and click **Create Replay Shot (`R`)** to instantly slice the buffered recording into a new Replay Shot ready in Preview at slow-motion speed!
