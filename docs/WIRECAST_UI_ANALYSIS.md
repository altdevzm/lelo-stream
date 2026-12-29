# Wirecast 16.5.6 — UI Layout, Visual Hierarchy & Design Specification

All values below are extracted directly from `wirecast-16-5-6.exe` -> `Wirecast.msi` -> `rsrc/colors.xml`, `rsrc/fonts.xml`, `rsrc/styles.xml`, `rsrc/wirecast.xml`, `rsrc/audio_mixer_gui.xml`, `rsrc/output_settings_gui.xml`, `rsrc/addsource.xml`, `rsrc/prefs_gui.xml`, and `rsrc/icons.xml`.

---

## 1. Exact Wirecast Color Palette (`rsrc/colors.xml`)

| Token (`color_id`) | RGB / RGBA | Hex | UI Usage |
|---|---|---|---|
| `main_window_background` | `34, 37, 44` | `#22252C` | Main canvas area, Preview/Live surround, toolbar background |
| `main_window_title_bar` | `30, 33, 36` | `#1E2124` | Window title bar / HUD chrome |
| `main_window_status_background` | `34, 36, 48` | `#222430` | Bottom 30px status bar |
| `main_shot_bin_background_color` | `45, 48, 57` | `#2D3039` | Bottom 5-layer Shot Bin & Playlist Editor |
| `main_panel_control_bg_color` | `55, 58, 67` | `#373A43` | Left Shot Editor Inspector panel & Audio Mixer outer chrome |
| `main_textfield_bg_color` | `34, 37, 44` | `#22252C` | Inspector dark text/numeric inputs |
| `main_window_textfield_border_color` | `65, 68, 72` | `#414448` | Input borders & Preview/Live video viewport outlines |
| `main_shot_bin_divider_color` | `43, 45, 49` | `#2B2D31` | Horizontal dividers between Main Layers 1–5 |
| `main_window_divider_color` | `0, 0, 0` | `#000000` | Primary splitter/panel dividers |
| `main_window_text_color` | `224, 224, 229` | `#E0E0E5` | Primary light UI text |
| `main_window_text_color_darker` | `140, 140, 140` | `#8C8C8C` | Secondary/muted labels & telemetry |
| `main_bin_layer_text_color` | `177, 177, 183` | `#B1B1B7` | Shot layer labels in Shot Bin |
| `main_panel_control_tab_selected_color` | `223, 155, 8` | `#DF9B08` | Active Inspector tab highlight, Gold accent |
| `live_preview_border` / `gold` | `223, 155, 8` | `#DF9B08` | Active Preview selection border, active headphone/mute highlight |
| `red` | `228, 53, 6` | `#E43506` | Active Live/Program tally border, Record/Stream active dot |
| `green` | `61, 178, 139` | `#3DB28B` | Stream healthy/online indicator, audio meter nominal |
| `playlist_shot_progress_color` | `86, 0, 207` | `#5600CF` | Active playlist playback progress bar |
| `mixer_channel_bg` | `40, 39, 44` | `#28272C` | Audio Mixer channel strip card |
| `mixer_bg` | `60, 60, 60` | `#3C3C3C` | Audio Mixer scrollbar/divider region |
| `addsource_scrollview_background` | `30, 31, 34` | `#1E1F22` | Add Source right-pane list background |
| `win_menu_background` | `30, 30, 30` | `#1E1E1E` | Dark menu bar & popup menu background |
| `win_menu_selected` | `60, 60, 60` | `#3C3C3C` | Hovered/selected menu item |
| `scroll_normal` / `hover` / `pressed` | `77` / `102` / `128` | `#4D4D4D`–`#808080` | Subtle dark scrollbars |
| `os_native_selection_color` | `17, 108, 214` | `#116CD6` | List/grid row selection highlight |

---

## 2. Exact Typography Scale (`rsrc/fonts.xml`)

Wirecast uses clean sans-serif typography (Tahoma on Win32 / system sans on macOS) mapped to explicit logical point sizes:
- `tiny`: 9.5–10 px (audio meter dB tick labels `+6, 0, -6, ..., -60`, micro badges)
- `small` / `gui_default`: 11.5–12 px (inspector labels, text fields, shot titles, menu items, buttons)
- `medium`: 13 px (toolbar timecodes `00:00:00`, transition button names, playlist tabs)
- `large` / `large_bold`: 14.5–15 px (inspector section headings `Shot Layers`, `Shot Layer Properties`, playback timecode)
- `bin_number_font`: 16 px bold (master layer index numbers `1`..`5`)
- `monospaced_small`: 11 px monospace (timecodes, numeric telemetry, bitrates)

---

## 3. Main Window Geometry & Layout Proportions (`rsrc/wirecast.xml`)

- **Default Window Size:** `min_width = 1281` (1300 recommended), `height = 760+` (XML specifies `min_width="1281" height="670"`).
- **Top-to-Bottom Vertical Split (`vam_main_splitter`, default ratio `0.60` top / `0.40` bottom):**

```text
+---------------------------------------------------------------------------------------------------+
| MENU BAR: File | Edit | Switch | Media | Output | Layout | Replay+ISO | Social | Window | Help    |
+------------------------+--------------------------------------------------------------------------+
| LEFT INSPECTOR PANEL   | TOP PRODUCTION TOOLBAR (height: 36px, bg: #22252C)                       |
| (collapsible, 350px)   | [Stream] 00:00:00 | [Record] 00:00:00 | [ISO] 00:00:00 | [Mon] | [P+L|P|L]|
|                        +--------------------------------------------------------------------------+
| 6 Icon Tabs (54x43px): | [Prev]  +------------------------+ || +------------------------+  [Mstr] |
| [Layers][Video][Audio] | [Audio] |    PREVIEW MONITOR     | || |    PROGRAM (LIVE)      |  [Audio]|
| [Filter][Motion][Src]  | [Meter] |  (Gold #DF9B08 border) | || |  (Red #E43506 border)  |  [Meter]|
|                        | [+6..-60|   16:9 wgpu Canvas     | || |   16:9 wgpu Canvas     |  [+6..-60|
| Scrollable Inspector   | [Slider]|                        | || |                        |  [Slider]|
| Content for Selected   | [Headph]+------------------------+ || +------------------------+  [M][Hp]|
| Shot / Layer:          |         | [>|] [===In==Out===] 1x| || | [Snap]     [--:--:--]  |         |
|  - Shot Name           +--------------------------------------------------------------------------+
|  - Layer +/- Up/Down   | TRANSITION & REPLAY BAR (height: 40px)                                   |
|  - Position/Size/Scale |      [Cut] [Smooth] [Dissolve]   [ GO -> ]   [MarkIn][00:00:00][x][*][+] |
|  - 3D Rot/Opacity/Crop +--------------------------------------------------------------------------+
|  - Color/Shadow/Border |                                                                          |
|  - Chroma Key/Filters  | (Horizontal Splitter Bar - height 3px, ratio 0.60 / 0.40)                |
+------------------------+--------------------------------------------------------------------------+
| SHOT BIN / MASTER LAYERS (bg: #2D3039) + Optional Playlist Tab Bar (height: 35px)                 |
| [1][Eye][+] [Clear] [Title Shot 1] [Lower Third] [Scoreboard] ...                                 |
| [2][Eye][+] [Clear] [Logo Bug] [PiP Overlay] ...                                                  |
| [3][Eye][+] [Clear] [Camera 1] [Screen Capture] [Media Clip] [2-Up Shot] ...                      |
| [4][Eye][+] [Clear] [Background Gradient] [Virtual Set] ...                                       |
| [5][Eye][+] [Clear] [Mic Input] [Background Music] ...                                            |
+---------------------------------------------------------------------------------------------------+
| STATUS BAR (height: 30px, bg: #222430): Canvas 1920x1080 @ 30fps | CPU: 12% | FPS: 30.0 | kbps    |
+---------------------------------------------------------------------------------------------------+
```

---

## 4. Detailed Component Specifications

### A. Collapsible Shot Editor / Preview Edit Panel (`vam_preview_edit_panel`)
- **Width:** `350px` open, collapses via `20px` vertical splitter toggle (`vam_preview_edit_splitter_bar`) with chevron icon.
- **Background:** `#373A43` (`main_panel_control_bg_color`).
- **6 Top Icon Tabs (`54x43px` each)** with active gold underline/tint (`#DF9B08`):
  1. **Shot Layers (`pep_shot_tab`)**: Shot Name input, `+` / `-` / `Up` / `Down` layer buttons, layer stack list with visibility Eye & type icon, Small/Medium/Large zoom buttons.
  2. **Shot Layer Properties (`pep_vid_prop_tab`)**: Position X/Y, Size W/H (px or % + aspect lock + gear menu), Scale slider/jog, Fit & Reset buttons, Fill Mode dropdown, X/Y/Z Rotation sliders, Opacity, Reflection, plus collapsible disclosures: **Border & Matte**, **Crop**, **Color Correction**, **Drop Shadow**, **PTZ Preset**.
  3. **Audio Properties (`pep_audio_tab`)**: Volume slider + dB readout, Pan slider (-100%..+100%), Stereo L/R live meters, Mute button, Channel Selection dropdown, Multi-channel bus matrix + Map button + Apply to All / Set as Default / Reset.
  4. **Video Filters (`pep_filter_tab`)**: Header with `+` Add Filter menu (Chroma Key, Luma Key, Color Key, Blur, Sharpen, Vignette, Grayscale, Sepia, Background Blur/Removal, 3D LUT) and full inline filter parameter cards (exact Chroma Key controls from `chroma_key_gui.xml`).
  5. **Motion (`pep_motion_tab`)**: Build In direction dropdown (9 options) + Fade/Spin/Scale checkboxes; Build Out direction dropdown (9 options) + Fade/Spin/Scale checkboxes; Apply to All / Set as Default.
  6. **Source Properties (`pep_misc_tab`)**: Source Name, Audio Delay (s), Video Delay (s), Source-specific settings panel (Camera device/resolution/fps, Screen capture target, Media file path/loop/when-finished, Text/Clock/SolidColor/Carousel/Scoreboard widget controls, Network URL/SRT/RTMP/NDI settings), Deinterlace (None/Blend), Color Space (Default/601/709/JPEG), Nominal Range (Default/Full/Limited), Audio Channel Selection, Audio Monitor toggle.

### B. Top Production Toolbar (`height: 36px`)
- Left cluster:
  - **Stream Button (`wb_broadcast`)**: Wi-Fi/broadcast icon; gray off, glowing green/red on + `Stream: 00:00:00`
  - **Record Button (`wb_save_to_disk`)**: Circle record icon; gray off, pulsing red (`#E43506`) on + `Record: 00:00:00`
  - **ISO Button (`wb_iso`)**: ISO badge button + `ISO: 00:00:00`
  - **Monitor Button (`wb_monitor`)**: External / Multi-viewer monitor output toggle
  - Optional live social viewership/reaction counters when streaming
- Right cluster:
  - 3-way segmented display mode buttons (`40x30px` each): **Live & Preview**, **Preview Only**, **Live Only**.

### C. Dual Preview & Program Stage (`min_height: 250px`)
- **Left Vertical Strip (`60px` wide)**: Preview Audio Meter (`+6` to `-60 dB` scale every 6 dB, dual vertical L/R peak/RMS bars with green/yellow/red segments, vertical volume slider, Preview headphone cue button).
- **Center Dual Canvases**:
  - **Preview Canvas** (gold `#DF9B08` outline when active, interactive drag/resize handles for selected shot layers!). Directly below: `28px` Media Playback Transport bar (Play/Pause, Mark In/Out yellow range scrubber, Magnifier zoom, `0.25x`/`0.5x`/`1x`/`2x` speed popup, `00:00` timecode).
  - **Center Splitter (`22px` wide)**: Draggable splitter bar snapping to `0.33`, `0.50`, `0.66`.
  - **Program / Live Canvas** (red `#E43506` outline when live). Directly below: `28px` Live Indicator bar with Snapshot camera button on left and Shot/Playlist Countdown clock (`--:--:-- | --:--:--`) + gear menu on right.
- **Right Vertical Strip (`60px` wide)**: Master Audio Meter (`+6` to `-60 dB`, dual L/R bars, master volume fader, Master Mute speaker icon, Master Headphone monitor toggle).

### D. Transition & Replay Control Bar (`height: 40px`)
- Centered cluster:
  - **3 Transition Buttons (`trans_pop_0..2`)**: Click to select active transition; right-click or dropdown arrow to pick from all 22 Wirecast transitions + Stingers.
  - **Go Button (`vam_go`)**: Iconic Wirecast right-arrow (`->`) button (`102px` wide), lights up gold/green in AutoLive or swaps icon in Live/Preview Swap (Flip-Flop) mode.
  - **AutoLive** & **Swap** quick indicators + Transition Speed selector.
  - **Replay Mark Cluster (`replay_mark_group`)**: Mark-In button, `00:00:00` elapsed replay timer pill with Clear `x` button, Replay Source Gear selector, Create Replay Shot button.

### E. Bottom Shot Bin (5 Master Layers, `bg: #2D3039`)
- Optional **Tab Bar (`35px`)**: `Main Shot List` tab + open Playlist tabs with close buttons.
- **5 Horizontal Layer Rows** separated by `#2B2D31` dividers:
  - Left Layer Header (`~72px` wide): Layer number (`1`–`5`, 16px bold), Layer Visibility Eye button (`Eye.svg` / `EyeStrike.svg`), Layer Name (`Main Layer 1`..`5` or custom), and `+` Add Shot button (`bin_button_plus.svg`).
  - Horizontal scrollable row of **Shot Cards** (zoomable 50% / 100% / 200%, default ~`128x86px`):
    - **Clear Layer** card always first (checkerboard/clear icon).
    - **Shot Cards**: Live thumbnail preview, bottom title strip, top-left **Tally Dot** (Red = Live, Gold = Preview), audio indicator icon, gear context button (Edit, Rename, Duplicate, Delete, Move to Layer, Assign Hotkey, Save as Template).
    - Right-click context menu on every shot card and empty layer area.

### F. Secondary Windows & Dialogs
- **Audio Mixer** (`Window -> Audio Mixer`, `Ctrl+U`): Horizontal scrollable Live Source strips + pinned Final Mix panel (Preview + Live) + Add Audio Output + Bus Mapping Matrix.
- **Output Settings** (`Output -> Output Settings...`, `Ctrl+Y`): 2-pane dialog (`230px` destination list + `Add`/`Remove` on left, full Destination/Encoder/Audio/Protocol/Delay/Captions config on right).
- **Add Source Dialog**: Dark 2-pane modal (`200px` category sidebar + `480px` searchable source list + `Add Media File...`, `Add`, `Add Copy`, `Cancel`).
- **Preferences**: 8-tab settings window (General, Canvas, Shot Display, Licenses, Updates, Shortcuts & Hotkeys, Controllers, Advanced).
- **Multi-Viewer**, **Replay+ISO Settings**, **PTZ Controller**, **Stinger Manager**, **Asset Manager**, **Statistics**, **Encoder Presets**, **Custom Canvas Size**.
