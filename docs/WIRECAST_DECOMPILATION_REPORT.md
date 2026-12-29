# Wirecast 16.5.6 — Deep Decompilation Analysis Report (Kuna 1.1025 & Ghidra 12.2)

**Target Installer:** `wirecast-16-5-6.exe` (SHA-256: `2689d8ba6abd388f143b35ea1bbc8fa12a79ae26c3f04559a3eebea83ded4a1a`)  
**Extracted Payloads:** `Wirecast.msi` -> `product.cab` (`2,209 / 2,209` files reconstructed)  
**Deep Decompilers Installed & Configured in `~/.local/share/rea-tools/` + `~/.gemini/config/mcp_config.json`:**
- **Kuna v1.1025** (`REA_KUNA_COMMAND=/home/jex/.local/share/rea-tools/kuna/kuna-v1.1025-linux-x86_64/kuna`) — `available=True`
- **Ghidra 12.2** (`GHIDRA_INSTALL_DIR=/home/jex/.local/share/rea-tools/ghidra/ghidra_12.2_PUBLIC`) + **Temurin OpenJDK 25 Full JDK** (`JAVA_HOME=/home/jex/.local/share/rea-tools/jdk25/jdk-25.0.5.1+2`) — `available=True`

---

## 1. Whole-Binary Function Recovery Summary (Kuna 1.1025)

| Binary | Architecture | Total Native Functions Recovered | Key Production Classes Identified |
|---|---|---|---|
| `Wirecast.exe` | PE32+ x86_64 | **34,629** | `bShot`, `bShot::Layer`, `vaMSDShot`, `bPreviewShow`, `vaSoxTransitions`, `vaChromaKeyFilterGui`, `RecordToDiskDestinationGlass`, `bEncoderFormatReplay`, `bEncoderFormatAudioFlash`, `vaWebRtcAudioSourceMixerGlass`, `vaPrefsHotkeysEntity` |
| `rosa.dll` | PE32+ x86_64 | **9,623** | `soD3D12ClockWipeTransition`, `soD3D123DPerspectiveTransition`, `soD3D12BandsTransition`, `soD3D12BaseTransition`, `ckChromaKey` (`Param_Defaults`, `Lookup_Fill`, `Lookup_ParametersChanged`), `roAudioMixer`, `roAudioShotBackgroundRenderer`, `roDelayedBufferQueue`, `roMonaRenderer` |
| `eva.dll` | PE32+ x86_64 | **5,977** | `eAppInfo::AutoLiveFollowsPreview`, `eRootView::Snapshot`, `eMenuRecord`, `eResources::SetRecordingsDirectory`, `eAudioOutputInfo` |
| `mona.dll` | PE32+ x86_64 | **3,095** | `moISOAccessor` (`ReplayReady`, `IsShotRecording`, `ShotID`, `CreateReplayHotKeyUUID`), `moMediaRecord` (`IsVideo`, `IsAudio`, `IsInterlaced`, `AudioFormat`), `moAudioCompressor2` |
| **Total Core Engine** | **x86_64** | **53,324 functions** | Full structural map of UI, GPU compositor, audio mixer, encoder, and ISO/Replay subsystems |

---

## 2. Subsystem Decompilation Findings Applied to Wirecast-RS

1. **Dual-Bus Preview/Program & AutoLive Architecture (`Wirecast.exe` + `eva.dll`)**:
   - Confirmed `bShot` owns an ordered collection of `bShot::Layer` entries, while `vaMSDShot` renders shot bin cards across the 5 Master Layers.
   - `eAppInfo::AutoLiveFollowsPreview` and `bPreviewShow` confirm independent Preview and Program show graphs with single-click AutoLive override.
2. **GPU Compositor, Transitions & Chroma Key (`rosa.dll`)**:
   - Confirmed 146 transition methods across D3D11/D3D12 (`soD3D12ClockWipeTransition`, `soD3D12BandsTransition`, `soD3D123DPerspectiveTransition`, `soD3D12BaseTransition`).
   - Confirmed 59 Chroma Key methods (`ckChromaKey::Param_Defaults`, `ckChromaKey::Lookup_Fill`, `roChromaKeyAccessor`) operating in YCbCr space (`ckUtils::YCbCr_from_RGB`) with exact decompiled float/int default constants (`0x3e19999a` = `0.15f`, `0x3f4ccccd` = `0.80f`, `0x3e4ccccd` = `0.20f`, `0x42700000` = `60.0f`, `0x42c80000` = `100.0f`, `0x43480000` = `200.0f`, `0x1e` = `30`, `0xf` = `15`, `0xff` = `255`).
   - Confirmed premultiplied vs. non-premultiplied alpha blend state management (`soD3D12Device::PremultipledBlendState` / `NonPremultipledBlendState`).
3. **Audio Mixer & DSP Routing (`rosa.dll` + `mona.dll`)**:
   - Confirmed `roAudioMixer` (42 methods), `IAudioPluginAccessor`, `roDelayedBufferQueue` (lip-sync delay ring buffer), and `moAudioCompressor2` feeding multi-track `bEncoderFormatAudio` sinks.
4. **Instant Replay & ISO Recording (`mona.dll` + `Wirecast.exe`)**:
   - Confirmed `moISOAccessor` manages per-shot and per-source ISO recording readiness (`ReplayReady`, `IsShotRecording`), dedicated replay hotkey bindings (`CreateReplayHotKeyUUID`, `UpdateReplayHotKeyUUID`), and `bEncoderFormatReplay` / `bEncoderFormatAudioReplay` output pipelines.
