# Lelo Stream

**Lelo Stream** is a lightweight, native **Rust + egui + eframe + wgpu** professional live video production, multi-platform broadcasting, DAW-grade audio mixing, non-linear video editing, colour grading, sports scoreboard, and offline-first church worship presentation studio.

## Highlights
- **Live Switching & Compositing**: Independent Preview & Program buses, unlimited dynamic Master Layers with inline renaming, Merge Shots, 22 transitions (Cut, Smooth, Wheel, Wipe, Cube, Stingers, etc.) with configurable duration, and Chroma Key.
- **Multi-Protocol Streaming & Shared Encoder**: Encode once and distribute independently to RTMP, RTMPS, SRT, RIST, WebRTC/WHIP, HLS, LL-HLS, MPEG-DASH, RTSP, RTP, AES67, Icecast, and NDI, with 3-stage connection testing and fault isolation.
- **Professional Audio Studio**: Per-layer 6-band parametric EQ, HPF/LPF, compressor, noise gate, de-esser, limiter, native FX, EBU R128 LUFS metering, ducking, and multitrack WAV stem recording.
- **Modular Broadcast Graphics & Mini Designer**: 19 template categories, animated backgrounds, logo & player photo uploads on lower thirds/scoreboards/substitutions, plus a built-in Mini Lower Third & Scoreboard Designer.
- **Offline-First Church Presentation & Worship Module**: 66-book Bible library (WEB/KJV/BSB + AO Lab API + USFM/OSIS), structured song/hymn manager, PPTX/PDF importer, 15 projector & camera-friendly transparent lower-third themes, and LAN Stage Display & Touchscreen Remote.
- **Non-Linear Video Editor & Colour Grading**: Multi-track timeline, keyframes, colour wheels, RGB curves, `.cube` 3D LUTs, live scopes, and background export queue.

## Downloads (v1.0.5)
Grab pre-built installers from the [GitHub Releases](https://github.com/altdevzm/lelo-stream/releases):
- **Ubuntu / Debian**: `sudo apt install ./lelo-stream_1.0.5_amd64.deb`
- **Fedora / RHEL / openSUSE**: `sudo dnf install ./lelo-stream-1.0.5-1.x86_64.rpm`
- **Flatpak (All Linux Distros)**: `flatpak install --user ./Lelo-Stream-1.0.5-x86_64.flatpak`
- **AppImage (Universal Linux)**: `chmod +x Lelo-Stream-1.0.5-x86_64.AppImage && ./Lelo-Stream-1.0.5-x86_64.AppImage`
- **Windows (x64)**: Run `Lelo-Stream-1.0.5-windows-x64-setup.exe` or extract `lelo-stream-1.0.5-windows-x64-portable.zip`
- **macOS**: Open `Lelo-Stream-1.0.5-macos-arm64.dmg` (Apple Silicon) or `Lelo-Stream-1.0.5-macos-x64.dmg` (Intel)

## Building from Source
```bash
cargo test --workspace
cargo build --release --bin lelo-stream
./target/release/lelo-stream
```
