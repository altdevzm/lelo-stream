# Professional Streaming Protocols — Support Matrix & Engineering Notes

This document records the verified, direction-separated (**Ingest** vs **Output**) streaming protocol capabilities implemented in `wc-core/src/protocols.rs`, `wc-output/src/protocol_manager.rs`, and `wc-app/src/ui/protocol_manager_ui.rs`.

## 1. Protocol Support Matrix (Ingest vs Output)

| Protocol | Category | Ingest | Output | Primary Backend | Codecs / Notes |
|---|---|---|---|---|---|
| **RTMP** | Contribution | Yes | Yes | FFmpeg / GStreamer `rtmp2` | H.264 + AAC over FLV; auth + stream key + auto-reconnect |
| **RTMPS** | Contribution | Yes | Yes | FFmpeg TLS | Encrypted TLS RTMP (Facebook, YouTube, custom) |
| **SRT** | Contribution | Yes | Yes | FFmpeg `libsrt` | Caller, Listener, Rendezvous; StreamID; AES-128/256; Latency, `oheadbw`, `tlpktdrop` |
| **RIST** | Contribution | Yes | Yes | FFmpeg `librist` / GStreamer `rist` | Simple & Main Profile; ARQ packet recovery; AES-128/256 secret |
| **WHIP** | WebRTC | No (Output only) | Yes | FFmpeg/GStreamer `whip` + DTLS-SRTP | H.264 + Opus; Bearer Token, STUN/TURN, ICE |
| **WHEP** | WebRTC | Yes | No (Ingest only) | HTTP SDP / DTLS-SRTP | WebRTC low-latency egress playback |
| **WebRTC** | WebRTC | Yes | Yes | DTLS-SRTP / ICE / WHIP-WHEP | STUN/TURN server config + DTLS-SRTP encryption |
| **RTP / RTCP / SRTP** | Contribution | Yes | Yes | FFmpeg / GStreamer `rtp` | Unicast & multicast RTP + SRTP |
| **RTSP** | Contribution | Yes | Yes | FFmpeg / GStreamer `rtsp` | TCP/UDP transport, IP cameras & media servers |
| **HLS** | Delivery | Yes | Yes | FFmpeg `hls` / GStreamer `hlssink2` | Live `.m3u8` + `.ts` segments, configurable window & ABR |
| **Low-Latency HLS** | Delivery | Yes | Yes | FFmpeg `hls` (`independent_segments`) | Short-segment LL-HLS compatible playlists |
| **MPEG-DASH** | Delivery | Yes | Yes | FFmpeg `dash` (`-ldash 1`) / `dashsink` | Live `.mpd` + `.m4s` segments + low-latency DASH |
| **AES67** | Pro Audio | Yes | Yes | FFmpeg `pcm_s24be` over RTP | Uncompressed L24 48 kHz multicast RTP audio |
| **RTP Audio** | Pro Audio | Yes | Yes | FFmpeg / GStreamer `rtpL16` | Low-latency PCM / Opus RTP audio |
| **Icecast / SHOUTcast** | Pro Audio | No (Output only) | Yes | FFmpeg `icecast` | Live MP3/Opus audio broadcast streaming |
| **UDP / TCP / TLS** | Raw Transport | Yes | Yes | FFmpeg MPEG-TS | IPv4 & IPv6 unicast/multicast transport |
| **NDI / NDI\|HX** | Network Video | SDK Required | SDK Required | `libndi` Adapter | Probes `/usr/lib64/libndi.so`; requires Vizrt NDI Runtime SDK |
| **Spout** | Network Video | Windows Only | Windows Only | Spout2 Adapter | DirectX GPU texture sharing (Windows) |
| **Syphon** | Network Video | macOS Only | macOS Only | Syphon Adapter | Metal GPU texture sharing (macOS) |
| **Dante** | Pro Audio | SDK Required | SDK Required | Dante SDK Adapter | Requires commercial Audinate Dante Application Library license |

## 2. Licensing & Platform Requirements
- **Open-Source Backends:** FFmpeg (`libsrt`, `librist`, `libx264`, `libopus`, `libmp3lame`, `openssl`/`gnutls`), GStreamer (`gst-plugins-good`, `gst-plugins-bad`).
- **Proprietary SDKs (Not Bundled):** Vizrt NDI Runtime SDK (`libndi`), Audinate Dante SDK, Windows Spout2, and macOS Syphon are never faked; the host capability prober reports their exact runtime availability.

## 3. Verified Automated Tests (`wc-output/src/protocol_manager.rs`)
- `srt_and_rist_adapters_build_complete_uris_and_validate`: Verifies SRT Caller/Listener/Rendezvous, StreamID, AES passphrase, `oheadbw`, and RIST Main/Simple profile URI generation.
- `hls_and_mpeg_dash_live_outputs_generate_real_playlists_simultaneously`: Runs **simultaneous** live HLS + MPEG-DASH outputs and asserts real `.m3u8` and `.mpd` manifests are produced cleanly with graceful shutdown.
- `host_capability_probe_separates_ingest_and_output_honestly`: Confirms Ingest-only (`WHEP`) and Output-only (`WHIP`) protocols are strictly separated.
