# Professional Audio Mixer — Feature Tracking Matrix

Status vocabulary: `Not inspected` | `Designed` | `Interface implemented` | `Functionality implemented` | `Tested` | `Verified` | `Complete`

| Feature | Target Crate | Current Status | Notes |
|---|---|---|---|
| Microphone / System Audio capture (Linux/macOS/Win) | `wc-audio`, `wc-media` | Functionality implemented | `parec`, `avfoundation`, `dshow` |
| Video/Audio file & Network Stream audio decoding | `wc-audio` | Tested | Real FFmpeg 48kHz f32le + Play/Pause/Seek/Speed (`media_file_audio_decodes_and_drives_live_meters`) |
| Deduplicated Preview & Master Speaker Monitoring | `wc-audio` | Tested | `paplay` → `pw-cat` → `ffplay` |
| Input Gain, Phase Invert (`Ø`), HPF & LPF | `wc-audio`, `wc-app` | Designed | Phase 2 upgrade |
| 6-Band Parametric Biquad EQ + Interactive Draggable Graph | `wc-audio`, `wc-app` | Designed | Currently 3-band EQ exists; upgrading to full 6-band biquad + live frequency curve graph |
| Dynamics: Compressor, Expander, Noise Gate, Limiter, De-Esser + GR Meter | `wc-audio`, `wc-app` | Functionality implemented | Limiter/Dynamics/De-Esser/MultiBand exist; adding Expander, Noise Gate, Knee & live GR meter |
| Sidechain Audio Ducking | `wc-audio`, `wc-app` | Functionality implemented | Real envelope follower attenuating media on speech |
| Subgroups, Aux Sends (Pre/Post-Fader), Stream/Record/Monitor Buses | `wc-audio`, `wc-app` | Designed | Currently 8-track bus flags; expanding to full named Subgroups & Aux Sends in Phase 2 |
| Native Rust FX (Reverb, Delay, Echo, Chorus, Flanger, Phaser, Saturation, Widener, Exciter, NR) | `wc-audio` | Functionality implemented | Delay, DubDelay, NR exist; adding Schroeder Reverb, Chorus, Flanger, Phaser, Saturation, Widener, Exciter |
| EBU R128 LUFS (Momentary / Short-Term / Integrated) + True Peak + Clip Indicator | `wc-audio`, `wc-app` | Designed | Phase 2 real K-weighted BS.1770-4 meter |
| Multitrack / Isolated Channel Stem Recording (WAV / FLAC / AAC) | `wc-audio`, `wc-output` | Designed | Phase 2 stem recorder |
| Device Disconnect Detection & Auto-Restore | `wc-audio` | Functionality implemented | Worker reconnect loop + missing-device status |
| Compact & Expanded Vertical Console Mixer UI + Reorderable Strips | `wc-app` | Interface implemented | Upgrading existing Audio Mixer window to full DAW channel strips in Phase 2 |
| External LV2 / VST3 Plugin Host | `wc-audio` | Designed | Explorer scans system plugin dirs; real plugin audio host scheduled for Phase 6 |
