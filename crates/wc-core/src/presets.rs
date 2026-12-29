use crate::model::*;
use uuid::Uuid;

pub fn default_encoder_presets() -> Vec<EncoderPreset> {
    vec![
        EncoderPreset {
            id: "x264_1080p60_6000".into(),
            name: "Default: 1080p60 (6Mbps) x264 H.264".into(),
            group: "Flash".into(),
            width: 1920,
            height: 1080,
            fps: 60,
            video_codec: "libx264".into(),
            video_bitrate_kbps: 6000,
            keyframe_interval_frames: 120,
            profile: "high".into(),
            audio_codec: "aac".into(),
            audio_bitrate_kbps: 192,
            audio_sample_rate: 48000,
            audio_channels: 2,
            container: "mp4".into(),
            ..Default::default()
        },
        EncoderPreset {
            id: "x264_1080p30_4500".into(),
            name: "Default: 1080p30 (4.5Mbps) x264 H.264".into(),
            group: "Flash".into(),
            width: 1920,
            height: 1080,
            fps: 30,
            video_codec: "libx264".into(),
            video_bitrate_kbps: 4500,
            keyframe_interval_frames: 60,
            profile: "main".into(),
            audio_codec: "aac".into(),
            audio_bitrate_kbps: 192,
            audio_sample_rate: 48000,
            audio_channels: 2,
            container: "mp4".into(),
            ..Default::default()
        },
        EncoderPreset {
            id: "x264_720p30_4000".into(),
            name: "Default: 720p30 (4Mbps) x264 H.264".into(),
            group: "Flash".into(),
            width: 1280,
            height: 720,
            fps: 30,
            video_codec: "libx264".into(),
            video_bitrate_kbps: 4000,
            keyframe_interval_frames: 60,
            profile: "main".into(),
            audio_codec: "aac".into(),
            audio_bitrate_kbps: 192,
            audio_sample_rate: 48000,
            audio_channels: 2,
            container: "mp4".into(),
            ..Default::default()
        },
        EncoderPreset {
            id: "x264_720p30_2250".into(),
            name: "Default: 720p30 (2.25Mbps) x264 H.264".into(),
            group: "Flash".into(),
            width: 1280,
            height: 720,
            fps: 30,
            video_codec: "libx264".into(),
            video_bitrate_kbps: 2250,
            keyframe_interval_frames: 60,
            profile: "main".into(),
            audio_codec: "aac".into(),
            audio_bitrate_kbps: 128,
            audio_sample_rate: 48000,
            audio_channels: 2,
            container: "mp4".into(),
            ..Default::default()
        },
        EncoderPreset {
            id: "x264_480p30_1000".into(),
            name: "Default: 480p30 (1Mbps) x264 H.264".into(),
            group: "Flash".into(),
            width: 854,
            height: 480,
            fps: 30,
            video_codec: "libx264".into(),
            video_bitrate_kbps: 1000,
            keyframe_interval_frames: 60,
            profile: "baseline".into(),
            audio_codec: "aac".into(),
            audio_bitrate_kbps: 128,
            audio_sample_rate: 48000,
            audio_channels: 2,
            container: "mp4".into(),
            ..Default::default()
        },
        EncoderPreset {
            id: "srt_1080p30_4000".into(),
            name: "SRT Default: 1080p30 (4Mbps) x264 H.264".into(),
            group: "SRT".into(),
            width: 1920,
            height: 1080,
            fps: 30,
            video_codec: "libx264".into(),
            video_bitrate_kbps: 4000,
            keyframe_interval_frames: 60,
            profile: "main".into(),
            audio_codec: "aac".into(),
            audio_bitrate_kbps: 192,
            audio_sample_rate: 48000,
            audio_channels: 2,
            container: "mpegts".into(),
            ..Default::default()
        },
        EncoderPreset {
            id: "srt_720p30_4000".into(),
            name: "SRT Default: 720p30 (4Mbps) x264 H.264".into(),
            group: "SRT".into(),
            width: 1280,
            height: 720,
            fps: 30,
            video_codec: "libx264".into(),
            video_bitrate_kbps: 4000,
            keyframe_interval_frames: 60,
            profile: "main".into(),
            audio_codec: "aac".into(),
            audio_bitrate_kbps: 192,
            audio_sample_rate: 48000,
            audio_channels: 2,
            container: "mpegts".into(),
            ..Default::default()
        },
        EncoderPreset {
            id: "yt_1080p60_9000".into(),
            name: "YouTube: 1080p60 (9Mbps) x264 H.264".into(),
            group: "YouTube".into(),
            width: 1920,
            height: 1080,
            fps: 60,
            video_codec: "libx264".into(),
            video_bitrate_kbps: 9000,
            keyframe_interval_frames: 120,
            profile: "high".into(),
            audio_codec: "aac".into(),
            audio_bitrate_kbps: 192,
            audio_sample_rate: 48000,
            audio_channels: 2,
            container: "flv".into(),
            ..Default::default()
        },
        EncoderPreset {
            id: "yt_2160p30_24000".into(),
            name: "YouTube: 4K / 2160p30 (24Mbps) x264 H.264".into(),
            group: "YouTube".into(),
            width: 3840,
            height: 2160,
            fps: 30,
            video_codec: "libx264".into(),
            video_bitrate_kbps: 24000,
            keyframe_interval_frames: 60,
            profile: "high".into(),
            audio_codec: "aac".into(),
            audio_bitrate_kbps: 192,
            audio_sample_rate: 48000,
            audio_channels: 2,
            container: "flv".into(),
            ..Default::default()
        },
        EncoderPreset {
            id: "twitch_1080p60_6000".into(),
            name: "Twitch: 1080p60 (6000 Kbps) x264".into(),
            group: "Twitch".into(),
            width: 1920,
            height: 1080,
            fps: 60,
            video_codec: "libx264".into(),
            video_bitrate_kbps: 6000,
            keyframe_interval_frames: 120,
            profile: "high".into(),
            audio_codec: "aac".into(),
            audio_bitrate_kbps: 160,
            audio_sample_rate: 48000,
            audio_channels: 2,
            container: "flv".into(),
            ..Default::default()
        },
        EncoderPreset {
            id: "fb_1080p30_4000".into(),
            name: "Facebook: 1080p30 (4Mbps) x264 H.264".into(),
            group: "Facebook".into(),
            width: 1920,
            height: 1080,
            fps: 30,
            video_codec: "libx264".into(),
            video_bitrate_kbps: 4000,
            keyframe_interval_frames: 60,
            profile: "main".into(),
            audio_codec: "aac".into(),
            audio_bitrate_kbps: 128,
            audio_sample_rate: 48000,
            audio_channels: 2,
            container: "flv".into(),
            ..Default::default()
        },
        EncoderPreset {
            id: "nvenc_1080p30_6000".into(),
            name: "NVIDIA NVENC: 1080p30 (6Mbps) H.264".into(),
            group: "Hardware".into(),
            width: 1920,
            height: 1080,
            fps: 30,
            video_codec: "h264_nvenc".into(),
            video_bitrate_kbps: 6000,
            keyframe_interval_frames: 60,
            profile: "high".into(),
            audio_codec: "aac".into(),
            audio_bitrate_kbps: 192,
            audio_sample_rate: 48000,
            audio_channels: 2,
            container: "mp4".into(),
            ..Default::default()
        },
        EncoderPreset {
            id: "hevc_1080p30_3500".into(),
            name: "HEVC / H.265: 1080p30 (3.5Mbps)".into(),
            group: "Record".into(),
            width: 1920,
            height: 1080,
            fps: 30,
            video_codec: "libx265".into(),
            video_bitrate_kbps: 3500,
            keyframe_interval_frames: 60,
            profile: "main".into(),
            audio_codec: "aac".into(),
            audio_bitrate_kbps: 192,
            audio_sample_rate: 48000,
            audio_channels: 2,
            container: "mkv".into(),
            ..Default::default()
        },
        EncoderPreset {
            id: "prores_1080p30".into(),
            name: "ProRes 422 1080p 16:9 (1920x1080)".into(),
            group: "MezzanineMOV".into(),
            width: 1920,
            height: 1080,
            fps: 30,
            video_codec: "prores_ks".into(),
            video_bitrate_kbps: 45000,
            keyframe_interval_frames: 1,
            profile: "standard".into(),
            audio_codec: "pcm_s16le".into(),
            audio_bitrate_kbps: 1536,
            audio_sample_rate: 48000,
            audio_channels: 2,
            container: "mov".into(),
            ..Default::default()
        },
    ]
}

pub fn default_shot_templates() -> Vec<ShotTemplate> {
    vec![
        ShotTemplate {
            id: "fullscreen".into(),
            name: "Fullscreen View".into(),
            description: "Single source filling canvas".into(),
            slots: vec![ShotTemplateLayerSpec {
                pos_x: 0.0,
                pos_y: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rot_y: 0.0,
            }],
        },
        ShotTemplate {
            id: "side_by_side".into(),
            name: "Side by Side".into(),
            description: "Two sources spaced horizontally".into(),
            slots: vec![
                ShotTemplateLayerSpec {
                    pos_x: -0.48,
                    pos_y: 0.0,
                    scale_x: 0.46,
                    scale_y: 0.46,
                    rot_y: 0.0,
                },
                ShotTemplateLayerSpec {
                    pos_x: 0.48,
                    pos_y: 0.0,
                    scale_x: 0.46,
                    scale_y: 0.46,
                    rot_y: 0.0,
                },
            ],
        },
        ShotTemplate {
            id: "pip_lr".into(),
            name: "PiP Lower Right".into(),
            description: "Fullscreen A + Lower-Right Inset B".into(),
            slots: vec![
                ShotTemplateLayerSpec {
                    pos_x: 0.0,
                    pos_y: 0.0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                    rot_y: 0.0,
                },
                ShotTemplateLayerSpec {
                    pos_x: 0.54,
                    pos_y: 0.50,
                    scale_x: 0.36,
                    scale_y: 0.36,
                    rot_y: 0.0,
                },
            ],
        },
        ShotTemplate {
            id: "pip_ll".into(),
            name: "PiP Lower Left".into(),
            description: "Fullscreen A + Lower-Left Inset B".into(),
            slots: vec![
                ShotTemplateLayerSpec {
                    pos_x: 0.0,
                    pos_y: 0.0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                    rot_y: 0.0,
                },
                ShotTemplateLayerSpec {
                    pos_x: -0.54,
                    pos_y: 0.50,
                    scale_x: 0.36,
                    scale_y: 0.36,
                    rot_y: 0.0,
                },
            ],
        },
        ShotTemplate {
            id: "stacked".into(),
            name: "Stacked (2-Up Vertical)".into(),
            description: "Two sources stacked vertically".into(),
            slots: vec![
                ShotTemplateLayerSpec {
                    pos_x: 0.0,
                    pos_y: -0.48,
                    scale_x: 0.46,
                    scale_y: 0.46,
                    rot_y: 0.0,
                },
                ShotTemplateLayerSpec {
                    pos_x: 0.0,
                    pos_y: 0.48,
                    scale_x: 0.46,
                    scale_y: 0.46,
                    rot_y: 0.0,
                },
            ],
        },
        ShotTemplate {
            id: "three_panes".into(),
            name: "3-Up Broadcast Grid".into(),
            description: "Two stacked left + tall right presenter".into(),
            slots: vec![
                ShotTemplateLayerSpec {
                    pos_x: -0.50,
                    pos_y: -0.46,
                    scale_x: 0.44,
                    scale_y: 0.44,
                    rot_y: 0.0,
                },
                ShotTemplateLayerSpec {
                    pos_x: -0.50,
                    pos_y: 0.46,
                    scale_x: 0.44,
                    scale_y: 0.44,
                    rot_y: 0.0,
                },
                ShotTemplateLayerSpec {
                    pos_x: 0.48,
                    pos_y: 0.0,
                    scale_x: 0.48,
                    scale_y: 0.92,
                    rot_y: 0.0,
                },
            ],
        },
        ShotTemplate {
            id: "four_up".into(),
            name: "4-Up Quad Grid".into(),
            description: "2x2 balanced multi-camera grid".into(),
            slots: vec![
                ShotTemplateLayerSpec {
                    pos_x: -0.49,
                    pos_y: -0.49,
                    scale_x: 0.47,
                    scale_y: 0.47,
                    rot_y: 0.0,
                },
                ShotTemplateLayerSpec {
                    pos_x: 0.49,
                    pos_y: -0.49,
                    scale_x: 0.47,
                    scale_y: 0.47,
                    rot_y: 0.0,
                },
                ShotTemplateLayerSpec {
                    pos_x: -0.49,
                    pos_y: 0.49,
                    scale_x: 0.47,
                    scale_y: 0.47,
                    rot_y: 0.0,
                },
                ShotTemplateLayerSpec {
                    pos_x: 0.49,
                    pos_y: 0.49,
                    scale_x: 0.47,
                    scale_y: 0.47,
                    rot_y: 0.0,
                },
            ],
        },
    ]
}

pub fn default_shortcuts() -> Vec<ShortcutBinding> {
    vec![
        ShortcutBinding { category: "File".into(), action: "New Document".into(), command_id: "cmd_new".into(), keys: "Ctrl+N".into() },
        ShortcutBinding { category: "File".into(), action: "Open Document".into(), command_id: "cmd_open".into(), keys: "Ctrl+O".into() },
        ShortcutBinding { category: "File".into(), action: "Import Media".into(), command_id: "cmd_import".into(), keys: "Ctrl+Shift+I".into() },
        ShortcutBinding { category: "File".into(), action: "Save".into(), command_id: "cmd_save".into(), keys: "Ctrl+S".into() },
        ShortcutBinding { category: "File".into(), action: "Save As".into(), command_id: "cmd_save_as".into(), keys: "Ctrl+Shift+S".into() },
        ShortcutBinding { category: "File".into(), action: "Preferences".into(), command_id: "cmd_eva_preferences".into(), keys: "Ctrl+,".into() },
        ShortcutBinding { category: "Edit".into(), action: "Undo".into(), command_id: "cmd_undo".into(), keys: "Ctrl+Z".into() },
        ShortcutBinding { category: "Edit".into(), action: "Redo".into(), command_id: "cmd_redo".into(), keys: "Ctrl+Shift+Z".into() },
        ShortcutBinding { category: "Edit".into(), action: "Edit Shot".into(), command_id: "cmd_shot_edit".into(), keys: "Ctrl+E".into() },
        ShortcutBinding { category: "Edit".into(), action: "Rename Shot".into(), command_id: "cmd_shot_rename".into(), keys: "Ctrl+R".into() },
        ShortcutBinding { category: "Edit".into(), action: "Duplicate Shot".into(), command_id: "cmd_shot_duplicate".into(), keys: "Ctrl+D".into() },
        ShortcutBinding { category: "Edit".into(), action: "Delete Shot".into(), command_id: "cmd_shot_delete".into(), keys: "Ctrl+Backspace".into() },
        ShortcutBinding { category: "Edit".into(), action: "Lock All".into(), command_id: "cmd_lock_all".into(), keys: "Ctrl+Alt+L".into() },
        ShortcutBinding { category: "Edit".into(), action: "Unlock All".into(), command_id: "cmd_unlock_all".into(), keys: "Ctrl+Alt+U".into() },
        ShortcutBinding { category: "Switch".into(), action: "Go (Transition)".into(), command_id: "cmd_switch_go".into(), keys: "Ctrl+G".into() },
        ShortcutBinding { category: "Switch".into(), action: "Transition 1 (Cut)".into(), command_id: "cmd_switch_1".into(), keys: "Ctrl+1".into() },
        ShortcutBinding { category: "Switch".into(), action: "Transition 2 (Smooth)".into(), command_id: "cmd_switch_2".into(), keys: "Ctrl+2".into() },
        ShortcutBinding { category: "Switch".into(), action: "Transition 3".into(), command_id: "cmd_switch_3".into(), keys: "Ctrl+3".into() },
        ShortcutBinding { category: "Switch".into(), action: "AutoLive".into(), command_id: "cmd_toggle_autolive".into(), keys: "Ctrl+L".into() },
        ShortcutBinding { category: "Switch".into(), action: "Live/Preview Swap".into(), command_id: "cmd_toggle_flipflop".into(), keys: "Ctrl+Alt+W".into() },
        ShortcutBinding { category: "Switch".into(), action: "Toggle Main Layer 1..5 Visibility".into(), command_id: "cmd_toggle_visibility_masterlayer".into(), keys: "Alt+1..5".into() },
        ShortcutBinding { category: "Output".into(), action: "Output Settings".into(), command_id: "cmd_open_broadcast_settings".into(), keys: "Ctrl+Y".into() },
        ShortcutBinding { category: "Output".into(), action: "Start/Stop Stream".into(), command_id: "cmd_broadcast_toggle".into(), keys: "Ctrl+B".into() },
        ShortcutBinding { category: "Output".into(), action: "Start/Stop Record".into(), command_id: "cmd_save_to_disk_toggle".into(), keys: "Ctrl+K".into() },
        ShortcutBinding { category: "Output".into(), action: "Create Live Snapshot".into(), command_id: "cmd_take_live_screenshot".into(), keys: "Alt+C".into() },
        ShortcutBinding { category: "Output".into(), action: "Toggle Multi-Viewer".into(), command_id: "cmd_multimon_toggle_all".into(), keys: "Ctrl+Alt+M".into() },
        ShortcutBinding { category: "Layout".into(), action: "Zoom Layers In / Out".into(), command_id: "cmd_zoom_msd".into(), keys: "Ctrl+= / Ctrl+-".into() },
        ShortcutBinding { category: "Replay+ISO".into(), action: "Create Replay Shot".into(), command_id: "cmd_create_all_replay_shots".into(), keys: "R".into() },
        ShortcutBinding { category: "Window".into(), action: "Audio Mixer".into(), command_id: "cmd_open_audio_inspector".into(), keys: "Ctrl+U".into() },
        ShortcutBinding { category: "Window".into(), action: "Encoder Presets".into(), command_id: "cmd_edit_encoder".into(), keys: "Ctrl+Shift+E".into() },
        ShortcutBinding { category: "Playback".into(), action: "Mark In / Out / Jump In / Out".into(), command_id: "cmd_playback_marks".into(), keys: "I / O / Y / U".into() },
        ShortcutBinding { category: "Scoreboard".into(), action: "Home +1 / -1 | Visitors +1 / -1".into(), command_id: "cmd_scoreboard_keys".into(), keys: "+ / - | ] / [".into() },
    ]
}

pub fn default_project_document() -> ProjectDocument {
    let default_rec_path = dirs::video_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("/tmp"))
        .join("WirecastRecordings")
        .join("broadcast.mp4")
        .to_string_lossy()
        .to_string();

    // Starter production shots across Wirecast's 5 Master Layers so the workspace is immediately usable
    // while keeping real hardware capture sources ready to add or activate!
    let lower_third = Shot::new(
        "Lower Third",
        vec![ShotLayer::new(
            "Lower Third Title",
            SourceSpec::TextWidget(TextWidgetConfig {
                text: "LIVE PRODUCTION STUDIO".into(),
                subtitle: "Real-Time Switching & Broadcast Engine".into(),
                lower_third_style: true,
                ..Default::default()
            }),
        )],
    );

    let clock_shot = Shot::new(
        "Live Clock",
        vec![ShotLayer::new(
            "Wall Clock",
            SourceSpec::ClockWidget(ClockWidgetConfig::default()),
        )],
    );

    let scoreboard_shot = Shot::new(
        "Scoreboard",
        vec![ShotLayer::new(
            "Sports Scoreboard",
            SourceSpec::ScoreboardWidget(ScoreboardConfig::default()),
        )],
    );

    let mut studio_bg_layer = ShotLayer::new(
        "Studio Gradient",
        SourceSpec::SolidColorWidget(SolidColorConfig {
            kind: SolidFillKind::LinearGradient,
            color1: [16, 26, 48, 255],
            color2: [46, 22, 64, 255],
            angle_deg: 135.0,
            ..Default::default()
        }),
    );
    studio_bg_layer.video.opacity = 1.0;
    let studio_bg_shot = Shot::new("Studio Backdrop", vec![studio_bg_layer]);

    let bars_shot = Shot::new(
        "SMPTE Color Bars (Test)",
        vec![ShotLayer::new(
            "Color Bars Signal",
            SourceSpec::TestSignalPattern {
                label: "LIVE SIGNAL READY".into(),
            },
        )],
    );

    let bg_id = studio_bg_shot.id;
    let lt_id = lower_third.id;

    let master_layers = vec![
        MasterLayer {
            index: 1,
            name: "Main Layer 1".into(),
            role_label: "Title".into(),
            visible: true,
            locked: false,
            shots: vec![lower_third, clock_shot, scoreboard_shot],
            preview_shot_id: Some(lt_id),
            live_shot_id: None,
        },
        MasterLayer {
            index: 2,
            name: "Main Layer 2".into(),
            role_label: "Foreground".into(),
            visible: true,
            locked: false,
            shots: Vec::new(),
            preview_shot_id: None,
            live_shot_id: None,
        },
        MasterLayer {
            index: 3,
            name: "Main Layer 3".into(),
            role_label: "Normal".into(),
            visible: true,
            locked: false,
            shots: vec![bars_shot],
            preview_shot_id: None,
            live_shot_id: None,
        },
        MasterLayer {
            index: 4,
            name: "Main Layer 4".into(),
            role_label: "Background".into(),
            visible: true,
            locked: false,
            shots: vec![studio_bg_shot],
            preview_shot_id: Some(bg_id),
            live_shot_id: Some(bg_id),
        },
        MasterLayer {
            index: 5,
            name: "Main Layer 5".into(),
            role_label: "Audio".into(),
            visible: true,
            locked: false,
            shots: Vec::new(),
            preview_shot_id: None,
            live_shot_id: None,
        },
    ];

    let destinations = vec![
        OutputDestination {
            id: Uuid::new_v4(),
            name: "Record to Disk - MP4".into(),
            enabled: true,
            kind: DestinationKind::RecordToDisk,
            encoder_preset_id: "x264_720p30_4000".into(),
            audio_track: 1,
            address: String::new(),
            stream_key: String::new(),
            user_agent: "Wirecast/FM 1.0".into(),
            username: String::new(),
            password: String::new(),
            srt_port: 9000,
            srt_passphrase: String::new(),
            srt_stream_id: String::new(),
            srt_mode_listener: false,
            file_path: default_rec_path,
            file_naming: FileNamingMode::Timestamp,
            vcam_device: "/dev/video10".into(),
            vcam_flip_h: false,
            stream_delay_secs: 0,
            live_captions: false,
            auto_reconnect: true,
        },
        OutputDestination {
            id: Uuid::new_v4(),
            name: "RTMP Server".into(),
            enabled: false,
            kind: DestinationKind::RtmpServer,
            encoder_preset_id: "x264_720p30_4000".into(),
            audio_track: 1,
            address: "rtmp://127.0.0.1:1935/live".into(),
            stream_key: "stream".into(),
            user_agent: "Wirecast/FM 1.0".into(),
            username: String::new(),
            password: String::new(),
            srt_port: 9000,
            srt_passphrase: String::new(),
            srt_stream_id: String::new(),
            srt_mode_listener: false,
            file_path: String::new(),
            file_naming: FileNamingMode::FilenameOnly,
            vcam_device: "/dev/video10".into(),
            vcam_flip_h: false,
            stream_delay_secs: 0,
            live_captions: false,
            auto_reconnect: true,
        },
    ];

    ProjectDocument {
        version: 1,
        name: "Untitled Broadcast".into(),
        canvas: CanvasSize::default(),
        fps: 30,
        master_layers,
        transition_slots: [
            TransitionKind::Cut,
            TransitionKind::Smooth,
            TransitionKind::Dissolve,
        ],
        active_transition_slot: 1, // Smooth default
        transition_speed: TransitionSpeed::Normal,
        transition_duration_secs: 0.75,
        auto_live: false,
        flip_flop: false,
        show_master_audio: true,
        display_mode: DisplayMode::PreviewAndLive,
        shot_bin_zoom: ShotBinZoom::Medium,
        lock_msd: false,
        lock_preview: false,
        lock_shot_edit: false,
        master_audio: MasterAudioState::default(),
        destinations,
        encoder_presets: default_encoder_presets(),
        stingers: Vec::new(),
        replay_iso: ReplayIsoConfig::default(),
        multiviewer: MultiViewerConfig::default(),
        ptz_cameras: vec![PtzCameraConfig::default()],
        social_comments: Vec::new(),
        favorite_sources: Vec::new(),
        sponsors: Vec::new(),
        emergency_slate: EmergencySlateConfig::default(),
        audience_config: AudienceConnectorConfig::default(),
        audio_ducking: AudioDuckingConfig::default(),
        saved_scoreboard_presets: Vec::new(),
        media_bin: Vec::new(),
        timeline: crate::timeline::TimelineSequence::default(),
        color_grade: crate::grading::ColorGradeConfig::default(),
        saved_grade_presets: Vec::new(),
    }
}

/// Clean Wirecast 16.5.6 blank startup document ("Untitled 1") matching fresh launch screenshots:
/// 5 empty Master Layers (only Clear Layer + inline `(+)` button) and empty Preview/Program
/// displaying the iconic "Live Broadcast Area — This area represents application output" canvas.
pub fn blank_project_document() -> ProjectDocument {
    let mut doc = default_project_document();
    doc.name = "Untitled 1".into();
    for ml in &mut doc.master_layers {
        ml.shots.clear();
        ml.preview_shot_id = None;
        ml.live_shot_id = None;
    }
    doc
}
