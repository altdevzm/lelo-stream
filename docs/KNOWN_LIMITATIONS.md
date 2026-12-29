# Known Limitations & Platform Notes

In accordance with Sections 2, 11, and 13 of the project specification, all inspection and platform boundaries are documented transparently without fabrication.

## 1. REA MCP Host Inspection Status & Deep Decompilers
- **Deep Native Decompilers Installed & Verified (`~/.local/share/rea-tools/`):**
  - **Kuna v1.1025** (`/home/jex/.local/share/rea-tools/kuna/kuna-v1.1025-linux-x86_64/kuna`): Installed, symlinked to `~/.local/bin/kuna`, configured via `REA_KUNA_COMMAND` in `~/.gemini/config/mcp_config.json`, verified `available=True` in `rea doctor`, and verified live on `rosa.dll` (`9,623` native functions discovered and decompiled to C pseudocode).
  - **Ghidra 12.2** (`/home/jex/.local/share/rea-tools/ghidra/ghidra_12.2_PUBLIC`) + **Temurin OpenJDK 25 Full JDK** (`/home/jex/.local/share/rea-tools/jdk25/jdk-25.0.5.1+2`): Installed, configured via `GHIDRA_INSTALL_DIR` and `JAVA_HOME` in `~/.gemini/config/mcp_config.json`, and verified `available=True` in `rea doctor`.
  - *(Note: Restarting the Antigravity/MCP host reloads the live `rea` MCP server process with the newly added `GHIDRA_INSTALL_DIR`, `JAVA_HOME`, and `REA_KUNA_COMMAND` env vars; until restart, both tools are also immediately usable via `rea` CLI and direct CLI invocation.)*
- **Commercial / Root-Gated Decompilers Not Auto-Installed:**
  - **Hopper Disassembler (Linux Demo):** Installing the Hopper RPM via `rea setup --yes --install-hopper` invokes `pkexec dnf install` (requires interactive root elevation). Run `rea setup --yes --install-hopper` from a terminal when desired.
  - **IDA Pro / IDA Free:** Commercial Hex-Rays software requiring user-licensed binaries + `mrexodia/ida-pro-mcp` registration JSON pointed to by `REA_IDA_MCP_CONFIG`.
- **Live Native UI Observation Unavailable on Linux:** `native-ui` (`capture_native_ui_scenario`, `observe_native_ui`) and `sample_windows_process` require macOS or Windows; `wine` is not installed on this host. Because Telestream Wirecast 16.5.6 is built on its declarative XML GUI engine (`eva.dll`), extracting `wirecast-16-5-6.exe` -> `Wirecast.msi` -> `product.cab` (2,209/2,209 files) combined with REA MCP static inspection + Kuna 1.1025 deep decompilation gave us direct, exact access to every RGB color, font, style, window geometry, menu item, shortcut, toolbar, inspector tab, dialog, preset, template, icon, and native rendering function.

## 2. Cross-Platform Compatibility (macOS, Linux, Windows)
- **GUI & GPU (`eframe` + `egui` + `wgpu`):** Compiles natively on Linux (Vulkan/OpenGL/Wayland/X11), macOS (Metal), and Windows (DX12/Vulkan).
- **Video & Screen Capture (`wc-media`):** Platform-dispatched via `#[cfg(target_os = ...)]`:
  - Linux: V4L2 (`/dev/video*`) + X11 (`x11grab` / `xrandr`)
  - macOS: AVFoundation (`-f avfoundation`) camera & display capture
  - Windows: DirectShow (`-f dshow`) cameras + GDI (`-f gdigrab`) desktop capture
- **Audio Capture & Monitoring (`wc-audio`):** Platform-dispatched:
  - Linux: PulseAudio/PipeWire (`pactl` / `parec` / `paplay`)
  - macOS: AVFoundation audio capture + `ffplay` monitor playback
  - Windows: DirectShow audio capture + `ffplay` monitor playback
- **System Fonts & Folder Openers (`wc-render`, `wc-app`):** Automatically locates system TrueType fonts on Linux, macOS, and Windows and uses `xdg-open` / `open` / `explorer`.

## 3. Recently Closed Gaps & Remaining Proprietary Boundaries
- **Implemented Open / Native Solutions (Now Live in `wirecast-rs`):**
  - **Native Wayland Screen Capture:** PipeWire (`pipewire://wayland` via GStreamer `pipewiresrc` / `xdg-desktop-portal`) with automatic X11 `x11grab` fallback (`wc-media`).
  - **Animated Broadcast Backgrounds Library:** 11 procedural real-time animated and static studio backdrops (*News Grid*, *World Horizon*, *Sports Arena Floodlights*, *Worship Ambient Waves*, *Podcast Bokeh*, *Keynote Slate*, *Virtual Studio Desk Wall*, *Broadcast Safe Guides*, plus custom image/video backdrop import) with live color & motion speed controls (`wc-core`, `wc-render`, `wc-app`).
  - **Local Whisper AI Live Captions (`wc-audio/src/captions.rs`):** Background `whisper-cli` + GGML `.bin` model worker that processes Program audio off the real-time thread, displays live captions, and appends timed `.srt` cues; gracefully reports binary/model availability if not yet installed on the host.
  - **Local Loopback OAuth2 Sign-In (`wc-output/src/oauth.rs`):** Real `127.0.0.1` loopback OAuth2 browser sign-in flow for YouTube Live & Facebook Live (using user-supplied Client ID/Secret) that automatically fetches stream keys, RTMP URLs, and Live Chat IDs.
  - **Browser-to-Studio Rendezvous Guest Ingest (`wc-media/src/rendezvous.rs`):** Embedded LAN HTTP camera ingest server (`http://<LAN-IP>:<port>/guest/<session_id>`) allowing remote guests to join from any phone/desktop browser.
  - **LV2 Audio Plugin Discovery & Virtual Camera (`v4l2loopback`) Helper (`wc-audio/src/lv2_host.rs`, `wc-output/src/manager.rs`):** Discovers real system LV2 plugins via `lv2ls` / LV2 bundle paths, detects GStreamer LV2 host availability, auto-detects loaded `/dev/video*` `v4l2loopback` virtual cameras, and provides a one-click copyable `modprobe v4l2loopback` setup command.
- **Proprietary Third-Party Commercial SDKs (Legally Non-Redistributable):**
  - *Zoom Meeting SDK*, *Blackmagic DeckLink proprietary SDK*, *NewTek NDI proprietary binary SDK*, *MainConcept / Apple commercial ProRes encoders*: Cannot be bundled without vendor commercial licenses; open standards (`RTMP/RTMPS/SRT/RTSP/HLS`, FFmpeg `libx264`/`libx265`/`prores_ks`, VISCA-over-IP/ONVIF PTZ) are implemented with clean Rust traits for optional licensed SDK attachment.
