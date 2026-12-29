use crate::theme;
use crossbeam_channel::Receiver;
use egui::{Color32, ColorImage, RichText, Stroke, TextureHandle, TextureOptions, Ui, Vec2};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;
use uuid::Uuid;
use wc_core::{
    BIBLE_BOOKS, BibleVerse, ChurchLibrary, ChurchSlideContent, ChurchTheme, ChurchThemeLayout,
    ServiceItemKind, ServicePlaylistItem, SolidFillKind, SongCategory, SongSection,
    SongSectionKind, Testament, WorshipSong, book_chapter_count,
};
use wc_media::{
    ChurchRemoteCommand, ChurchRemoteServer, PresentationImportEvent, StageDisplayState,
    spawn_presentation_import,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChurchLeftTab {
    Bible,
    Songs,
    Presentations,
    CustomSlides,
    ServicePlaylist,
}

/// Complete live runtime state for the integrated Church Presentation & Worship Management Module.
pub struct ChurchStudioState {
    pub library: ChurchLibrary,
    pub left_tab: ChurchLeftTab,

    // Bible Navigator state
    pub selected_translation: String,
    pub compare_translation: Option<String>,
    pub testament_filter: Option<Testament>,
    pub selected_book: String,
    pub selected_chapter: u16,
    pub bible_search: String,
    pub bible_multi_select: Vec<u16>,
    pub bible_fetch_status: String,

    // Song Library & Editor state
    pub song_search: String,
    pub song_category_filter: Option<SongCategory>,
    pub editing_song: Option<WorshipSong>,
    pub song_edit_dirty: bool,
    pub selected_song_id: Option<Uuid>,

    // Custom Slide / Sermon Graphic draft
    pub custom_title: String,
    pub custom_body: String,
    pub custom_ref: String,
    pub custom_notes: String,

    // Active Slide Sequence (Centre Navigator)
    pub active_slides: Vec<ChurchSlideContent>,
    pub preview_index: usize,
    pub live_slide: Option<ChurchSlideContent>,
    pub previous_live_slide: Option<ChurchSlideContent>,
    pub next_slide: Option<ChurchSlideContent>,
    pub live_index: Option<usize>,

    // Independent Outputs
    pub show_workspace_window: bool,
    pub show_projector_window: bool,
    pub show_stage_window: bool,
    pub show_theme_editor: bool,
    pub projector_enabled: bool,
    pub livestream_overlay_enabled: bool,
    pub recording_graphics_enabled: bool,
    pub blank_projector: bool,
    pub clear_livestream: bool,
    pub auto_advance_enabled: bool,
    pub auto_advance_secs: f32,
    pub last_auto_advance: Instant,

    // Background PPTX/PDF import receiver & status
    pub import_rx: Option<Receiver<PresentationImportEvent>>,
    pub import_status: String,

    // Embedded LAN Stage Display & Remote Control server
    pub remote_server: Option<ChurchRemoteServer>,

    // Cached rendered textures for Preview / Next / Projector windows + slide image cache
    pub slide_image_cache: HashMap<String, (Vec<u8>, u32, u32)>,
    pub preview_tex: Option<TextureHandle>,
    pub projector_tex: Option<TextureHandle>,
    pub target_master_layer: usize,
    pub pending_layer_shots: Vec<(usize, wc_core::Shot)>,
    pub last_status: String,
}

impl Default for ChurchStudioState {
    fn default() -> Self {
        Self::new()
    }
}

impl ChurchStudioState {
    pub fn new() -> Self {
        let library = ChurchLibrary::load_or_default();
        let initial_slides = library
            .songs
            .first()
            .map(|s| s.build_slides())
            .unwrap_or_default();
        let first_song_id = library.songs.first().map(|s| s.id);
        Self {
            library,
            left_tab: ChurchLeftTab::Bible,
            selected_translation: "WEB".into(),
            compare_translation: None,
            testament_filter: None,
            selected_book: "Psalms".into(),
            selected_chapter: 23,
            bible_search: String::new(),
            bible_multi_select: Vec::new(),
            bible_fetch_status: String::new(),
            song_search: String::new(),
            song_category_filter: None,
            editing_song: None,
            song_edit_dirty: false,
            selected_song_id: first_song_id,
            custom_title: "SUNDAY SERMON".into(),
            custom_body: "Walking in Faith, Hope & Love".into(),
            custom_ref: "Pastor David Banda · Senior Pastor".into(),
            custom_notes: "Introduce theme, welcome online viewers.".into(),
            active_slides: initial_slides,
            preview_index: 0,
            live_slide: None,
            previous_live_slide: None,
            next_slide: None,
            live_index: None,
            show_workspace_window: false,
            show_projector_window: false,
            show_stage_window: false,
            show_theme_editor: false,
            projector_enabled: true,
            livestream_overlay_enabled: true,
            recording_graphics_enabled: true,
            blank_projector: false,
            clear_livestream: false,
            auto_advance_enabled: false,
            auto_advance_secs: 8.0,
            last_auto_advance: Instant::now(),
            import_rx: None,
            import_status: String::new(),
            remote_server: None,
            slide_image_cache: HashMap::new(),
            preview_tex: None,
            projector_tex: None,
            target_master_layer: 0,
            pending_layer_shots: Vec::new(),
            last_status: "Offline-first Church Library ready".into(),
        }
    }

    /// Tick background PPTX/PDF import, LAN Remote Control commands, Auto-Advance, and Stage Display sync.
    pub fn tick(&mut self) {
        // 1. Poll background presentation import
        let mut import_events = Vec::new();
        if let Some(rx) = &self.import_rx {
            while let Ok(ev) = rx.try_recv() {
                import_events.push(ev);
            }
        }
        let mut import_done = false;
        for ev in import_events {
            match ev {
                PresentationImportEvent::Progress { deck_name, message } => {
                    self.import_status = format!("{deck_name}: {message}");
                }
                PresentationImportEvent::Complete(deck) => {
                    let count = deck.slide_image_paths.len();
                    let name = deck.name.clone();
                    self.load_presentation_deck(&deck);
                    self.library.presentations.push(deck);
                    let _ = self.library.save();
                    self.import_status = format!("Imported '{name}' ({count} slides)");
                    self.last_status = self.import_status.clone();
                    import_done = true;
                }
                PresentationImportEvent::Failed { deck_name, error } => {
                    self.import_status = format!("Import failed ({deck_name}): {error}");
                    self.last_status = self.import_status.clone();
                    import_done = true;
                }
            }
        }
        if import_done {
            self.import_rx = None;
        }

        // 2. Poll LAN remote control commands
        let cmds = self
            .remote_server
            .as_ref()
            .map(|s| s.poll_commands())
            .unwrap_or_default();
        for cmd in cmds {
            match cmd {
                ChurchRemoteCommand::PrevSlide => self.prev_slide_and_live(),
                ChurchRemoteCommand::NextSlide => self.next_slide_and_live(),
                ChurchRemoteCommand::SendPreviewLive => self.send_preview_to_live(),
                ChurchRemoteCommand::ToggleBlank => self.blank_projector = !self.blank_projector,
                ChurchRemoteCommand::ClearOutput => self.clear_live_output(),
                ChurchRemoteCommand::RestoreOutput => self.restore_previous_live(),
            }
        }

        // 3. Optional auto-advance when LIVE
        if self.auto_advance_enabled
            && self.live_slide.is_some()
            && self.last_auto_advance.elapsed().as_secs_f32() >= self.auto_advance_secs.max(2.0)
        {
            self.last_auto_advance = Instant::now();
            self.next_slide_and_live();
        }

        // 4. Sync Stage Display (isolated from public livestream!)
        if let Some(srv) = &self.remote_server {
            srv.update_stage(self.build_stage_snapshot());
        }
    }

    pub fn build_stage_snapshot(&self) -> StageDisplayState {
        let cur = self
            .live_slide
            .as_ref()
            .or_else(|| self.active_slides.get(self.preview_index));
        let nxt = self.next_slide.as_ref().or_else(|| {
            let idx = self.live_index.unwrap_or(self.preview_index);
            self.active_slides.get(idx + 1)
        });
        let upcoming = self
            .library
            .playlists
            .first()
            .and_then(|p| p.items.first())
            .map(|i| i.label.clone())
            .unwrap_or_default();
        StageDisplayState {
            current_title: cur.map(|c| c.title.clone()).unwrap_or_default(),
            current_section: cur.map(|c| c.section_label.clone()).unwrap_or_default(),
            current_body: cur.map(|c| c.body.clone()).unwrap_or_default(),
            current_reference: cur.map(|c| c.reference.clone()).unwrap_or_default(),
            next_label: nxt.map(|n| n.section_label.clone()).unwrap_or_default(),
            next_body: nxt.map(|n| n.body.clone()).unwrap_or_default(),
            upcoming_service_item: upcoming,
            speaker_notes: cur
                .map(|c| c.speaker_notes.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| self.custom_notes.clone()),
            live_active: self.live_slide.is_some(),
            blanked: self.blank_projector,
        }
    }

    /// Render the transparent Livestream Graphics Overlay RGBA frame (`w x h`) if active.
    /// Completely independent from Projector theme & blank state!
    pub fn render_livestream_overlay_rgba(&mut self, w: u32, h: u32, time_secs: f64) -> Option<Vec<u8>> {
        if !self.livestream_overlay_enabled || self.clear_livestream {
            return None;
        }
        let slide = self.live_slide.clone()?;
        let theme = self.library.livestream_theme();
        let img = slide
            .image_path
            .as_deref()
            .and_then(|p| self.get_or_load_slide_image(p));
        let img_ref = img.as_ref().map(|(d, iw, ih)| (d.as_slice(), *iw, *ih));
        Some(wc_render::render_church_slide(w, h, &slide, &theme, time_secs, img_ref))
    }

    pub fn get_or_load_slide_image(&mut self, path: &str) -> Option<(Vec<u8>, u32, u32)> {
        if let Some(cached) = self.slide_image_cache.get(path) {
            return Some(cached.clone());
        }
        let img = image::open(path).ok()?;
        // Downscale cached presentation slides to max 1280x720 to save RAM
        let img = if img.width() > 1280 || img.height() > 720 {
            img.resize(1280, 720, image::imageops::FilterType::Triangle)
        } else {
            img
        };
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        let val = (rgba.into_raw(), w, h);
        if self.slide_image_cache.len() >= 16 {
            self.slide_image_cache.clear();
        }
        self.slide_image_cache.insert(path.to_string(), val.clone());
        Some(val)
    }

    pub fn send_preview_to_live(&mut self) {
        if let Some(slide) = self.active_slides.get(self.preview_index).cloned() {
            if let Some(prev) = self.live_slide.clone() {
                self.previous_live_slide = Some(prev);
            }
            self.live_slide = Some(slide);
            self.live_index = Some(self.preview_index);
            self.next_slide = self.active_slides.get(self.preview_index + 1).cloned();
            self.clear_livestream = false;
            self.blank_projector = false;
            self.last_auto_advance = Instant::now();
        }
    }

    pub fn next_slide_and_live(&mut self) {
        if self.active_slides.is_empty() {
            return;
        }
        let cur = self.live_index.unwrap_or(self.preview_index);
        let next = (cur + 1).min(self.active_slides.len().saturating_sub(1));
        self.preview_index = next;
        self.send_preview_to_live();
    }

    pub fn prev_slide_and_live(&mut self) {
        if self.active_slides.is_empty() {
            return;
        }
        let cur = self.live_index.unwrap_or(self.preview_index);
        let prev = cur.saturating_sub(1);
        self.preview_index = prev;
        self.send_preview_to_live();
    }

    pub fn clear_live_output(&mut self) {
        if let Some(cur) = self.live_slide.take() {
            self.previous_live_slide = Some(cur);
        }
        self.clear_livestream = true;
    }

    pub fn restore_previous_live(&mut self) {
        if let Some(prev) = self.previous_live_slide.clone() {
            self.live_slide = Some(prev);
            self.clear_livestream = false;
            self.blank_projector = false;
        }
    }

    pub fn load_song_slides(&mut self, song: &WorshipSong) {
        self.active_slides = song.build_slides();
        self.preview_index = 0;
        self.next_slide = self.active_slides.get(1).cloned();
        self.selected_song_id = Some(song.id);
    }

    pub fn load_presentation_deck(&mut self, deck: &wc_core::PresentationDeck) {
        self.active_slides = deck
            .slide_image_paths
            .iter()
            .enumerate()
            .map(|(i, p)| ChurchSlideContent {
                title: deck.name.clone(),
                section_label: format!("Slide {}", i + 1),
                body: format!("{} — Slide {}", deck.name, i + 1),
                reference: format!("{}/{}", i + 1, deck.slide_image_paths.len()),
                image_path: Some(p.clone()),
                is_scripture: false,
                speaker_notes: String::new(),
            })
            .collect();
        self.preview_index = 0;
        self.next_slide = self.active_slides.get(1).cloned();
    }

    pub fn load_bible_verses_as_slides(&mut self, verses: &[BibleVerse], combine_together: bool) {
        if verses.is_empty() {
            return;
        }
        let tr = self.selected_translation.clone();
        if combine_together && verses.len() > 1 {
            let first = &verses[0];
            let last = verses.last().unwrap();
            let reference = format!("{} {}:{}-{} ({tr})", first.book, first.chapter, first.verse, last.verse);
            let body = verses
                .iter()
                .map(|v| format!("{} {}", v.verse, v.text))
                .collect::<Vec<_>>()
                .join(" ");
            self.active_slides = vec![ChurchSlideContent {
                title: format!("{} {}", first.book, first.chapter),
                section_label: format!("v{}-{}", first.verse, last.verse),
                body,
                reference: reference.clone(),
                image_path: None,
                is_scripture: true,
                speaker_notes: String::new(),
            }];
            self.record_recent_scripture(&reference);
        } else {
            self.active_slides = verses
                .iter()
                .map(|v| ChurchSlideContent {
                    title: format!("{} {}", v.book, v.chapter),
                    section_label: format!("v{}", v.verse),
                    body: v.text.clone(),
                    reference: format!("{} ({tr})", v.reference()),
                    image_path: None,
                    is_scripture: true,
                    speaker_notes: String::new(),
                })
                .collect();
            self.record_recent_scripture(&verses[0].reference());
        }
        self.preview_index = 0;
        self.next_slide = self.active_slides.get(1).cloned();
    }

    fn record_recent_scripture(&mut self, reference: &str) {
        let r = reference.to_string();
        self.library.recent_scriptures.retain(|x| x != &r);
        self.library.recent_scriptures.insert(0, r);
        self.library.recent_scriptures.truncate(20);
    }

    /// Convert the selected Bible verse, worship song, custom slide, or PPTX deck into
    /// a single interactive `SourceSpec::ChurchWidget` shot that pulls the EXACT active
    /// lower-third / broadcast theme from Church Studio. Double-clicking it in the Master Layer
    /// opens the Left Side Panel directly to change verses, songs, PPTX slides, and themes!
    pub fn queue_slide_as_editable_shot(&mut self, slide: &ChurchSlideContent) {
        let li = self.target_master_layer;
        let role = if slide.is_scripture {
            wc_core::ChurchWidgetRole::Bible
        } else if slide.image_path.is_some() {
            wc_core::ChurchWidgetRole::Presentation
        } else if self.left_tab == ChurchLeftTab::Songs {
            wc_core::ChurchWidgetRole::Songs
        } else {
            wc_core::ChurchWidgetRole::Announcement
        };

        let mut cfg = wc_core::ChurchWidgetConfig::default_for(role);
        // Pull the EXACT active theme from the Church Studio (Livestream Lower Third / Broadcast Scripture Overlay)
        let studio_theme = if role == wc_core::ChurchWidgetRole::Presentation {
            self.library.projector_theme()
        } else {
            self.library.livestream_theme()
        };
        cfg.apply_theme(&studio_theme);
        cfg.title = slide.title.clone();
        cfg.section_label = slide.section_label.clone();
        cfg.body = slide.body.clone();
        cfg.reference = slide.reference.clone();
        cfg.image_path = slide.image_path.clone();
        cfg.speaker_notes = slide.speaker_notes.clone();

        let shot_name = if slide.is_scripture && !slide.reference.is_empty() {
            slide.reference.clone()
        } else if !slide.title.is_empty() {
            slide.title.clone()
        } else {
            role.label().to_string()
        };

        let layer = wc_core::ShotLayer::new(
            role.label(),
            wc_core::SourceSpec::ChurchWidget(cfg),
        );
        let shot = wc_core::Shot::new(shot_name, vec![layer]);
        self.pending_layer_shots.push((li, shot));
        self.last_status = format!(
            "Added '{}' to Main Layer {} (double-click it to change verse/song/theme in Left Panel)",
            if slide.reference.is_empty() { &slide.title } else { &slide.reference },
            li + 1
        );
    }

    pub fn queue_slides_as_separate_shots(&mut self, slides: &[ChurchSlideContent]) {
        if let Some(first) = slides.first() {
            self.queue_slide_as_editable_shot(first);
        }
    }

    pub fn load_service_item(&mut self, item: &ServicePlaylistItem) {
        match &item.kind {
            ServiceItemKind::BiblePassage {
                translation,
                book,
                chapter,
                start_verse,
                end_verse,
                ..
            } => {
                self.selected_translation = translation.clone();
                self.selected_book = book.clone();
                self.selected_chapter = *chapter;
                let vs: Vec<BibleVerse> = self
                    .library
                    .get_chapter_verses(translation, book, *chapter)
                    .into_iter()
                    .filter(|v| v.verse >= *start_verse && v.verse <= *end_verse)
                    .collect();
                self.load_bible_verses_as_slides(&vs, false);
            }
            ServiceItemKind::Song { song_id } => {
                if let Some(song) = self.library.songs.iter().find(|s| s.id == *song_id).cloned() {
                    self.load_song_slides(&song);
                }
            }
            ServiceItemKind::Presentation { deck_id } => {
                if let Some(deck) = self
                    .library
                    .presentations
                    .iter()
                    .find(|d| d.id == *deck_id)
                    .cloned()
                {
                    self.load_presentation_deck(&deck);
                }
            }
            ServiceItemKind::CustomSlide {
                title,
                body,
                subtitle,
                notes,
            } => {
                self.active_slides = vec![ChurchSlideContent {
                    title: title.clone(),
                    section_label: "Slide".into(),
                    body: body.clone(),
                    reference: subtitle.clone(),
                    image_path: None,
                    is_scripture: false,
                    speaker_notes: notes.clone(),
                }];
                self.preview_index = 0;
            }
            ServiceItemKind::Announcement { headline, details } => {
                self.active_slides = vec![ChurchSlideContent {
                    title: "ANNOUNCEMENT".into(),
                    section_label: "Notice".into(),
                    body: format!("{headline}\n{details}"),
                    reference: self.library.church_name.clone(),
                    image_path: None,
                    is_scripture: false,
                    speaker_notes: String::new(),
                }];
                self.preview_index = 0;
            }
            ServiceItemKind::SermonGraphic {
                sermon_title,
                speaker_name,
                speaker_role,
            } => {
                self.active_slides = vec![ChurchSlideContent {
                    title: "SERMON".into(),
                    section_label: "Title".into(),
                    body: sermon_title.clone(),
                    reference: format!("{speaker_name} · {speaker_role}"),
                    image_path: None,
                    is_scripture: false,
                    speaker_notes: String::new(),
                }];
                self.preview_index = 0;
            }
        }
    }
}

/// Draw the main 3-Panel Church Presentation & Worship Management Workspace + Secondary Projector & Stage Windows.
pub fn draw_church_windows(state: &mut ChurchStudioState, ctx: &egui::Context, time_secs: f64) {
    if state.show_workspace_window {
        let mut open = state.show_workspace_window;
        egui::Window::new("Church Presentation & Worship Management Studio")
            .open(&mut open)
            .default_size([1180.0, 660.0])
            .resizable(true)
            .show(ctx, |ui| {
                draw_three_panel_workspace(state, ctx, ui, time_secs);
            });
        state.show_workspace_window = open;
    }

    // Independent Full-Screen / Secondary Display Projector Window (NEVER shows stage notes!)
    if state.show_projector_window {
        let mut open = state.show_projector_window;
        egui::Window::new("Church Projector Output (Move to 2nd Display / Fullscreen)")
            .open(&mut open)
            .default_size([960.0, 540.0])
            .resizable(true)
            .show(ctx, |ui| {
                let avail = ui.available_size();
                if state.blank_projector || !state.projector_enabled {
                    let (r, _) = ui.allocate_exact_size(avail, egui::Sense::hover());
                    ui.painter().rect_filled(r, 0.0, Color32::BLACK);
                } else if let Some(slide) = state.live_slide.clone() {
                    let proj_theme = state.library.projector_theme();
                    let img = slide
                        .image_path
                        .as_deref()
                        .and_then(|p| state.get_or_load_slide_image(p));
                    let img_ref = img.as_ref().map(|(d, iw, ih)| (d.as_slice(), *iw, *ih));
                    let rgba = wc_render::render_church_slide(640, 360, &slide, &proj_theme, time_secs, img_ref);
                    let tex = state.projector_tex.get_or_insert_with(|| {
                        ctx.load_texture("church_proj_tex", ColorImage::from_rgba_unmultiplied([640, 360], &rgba), TextureOptions::LINEAR)
                    });
                    tex.set(ColorImage::from_rgba_unmultiplied([640, 360], &rgba), TextureOptions::LINEAR);
                    ui.image((tex.id(), avail));
                } else {
                    let (r, _) = ui.allocate_exact_size(avail, egui::Sense::hover());
                    ui.painter().rect_filled(r, 0.0, Color32::BLACK);
                }
            });
        state.show_projector_window = open;
    }

    // Isolated Stage Display Window (Current + Next + Notes + Clock — NEVER routed to public livestream!)
    if state.show_stage_window {
        let mut open = state.show_stage_window;
        egui::Window::new("Church Stage Display (Isolated — Never Sent to Public Stream)")
            .open(&mut open)
            .default_size([720.0, 440.0])
            .resizable(true)
            .show(ctx, |ui| {
                let snap = state.build_stage_snapshot();
                egui::Frame::NONE
                    .fill(Color32::from_rgb(8, 10, 15))
                    .inner_margin(egui::Margin::same(16))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} · {}",
                                    if snap.live_active { "LIVE" } else { "STANDBY" },
                                    snap.current_title
                                ))
                                .strong()
                                .size(16.0)
                                .color(theme::gold()),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    RichText::new(chrono::Local::now().format("%H:%M:%S").to_string())
                                        .monospace()
                                        .size(18.0)
                                        .color(Color32::WHITE),
                                );
                            });
                        });
                        ui.separator();
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new(if snap.blanked {
                                "[PROJECTOR BLANKED]"
                            } else if snap.current_body.is_empty() {
                                "Waiting for live slide..."
                            } else {
                                &snap.current_body
                            })
                            .size(26.0)
                            .strong()
                            .color(Color32::WHITE),
                        );
                        ui.add_space(18.0);
                        ui.separator();
                        ui.label(
                            RichText::new(format!(
                                "NEXT ({}): {}",
                                snap.next_label,
                                if snap.next_body.is_empty() {
                                    &snap.upcoming_service_item
                                } else {
                                    &snap.next_body
                                }
                            ))
                            .size(15.0)
                            .color(Color32::from_rgb(160, 170, 195)),
                        );
                        if !snap.speaker_notes.is_empty() {
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(format!("SPEAKER NOTES: {}", snap.speaker_notes))
                                    .size(14.0)
                                    .color(Color32::from_rgb(245, 200, 76)),
                            );
                        }
                    });
            });
        state.show_stage_window = open;
    }
}

fn draw_three_panel_workspace(
    state: &mut ChurchStudioState,
    ctx: &egui::Context,
    ui: &mut Ui,
    time_secs: f64,
) {
    // Top Quick Status Bar
    ui.horizontal(|ui| {
        let live_col = if state.live_slide.is_some() && !state.clear_livestream {
            theme::live_red()
        } else {
            theme::text_muted()
        };
        ui.label(
            RichText::new(if state.live_slide.is_some() { "● LIVE PRESENTATION" } else { "○ STANDBY" })
                .strong()
                .color(live_col),
        );
        ui.separator();
        ui.label(RichText::new(&state.last_status).size(11.0).color(theme::text_muted()));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("Save Library").clicked() {
                match state.library.save() {
                    Ok(()) => state.last_status = "Saved offline Church Library to disk".into(),
                    Err(e) => state.last_status = format!("Save failed: {e}"),
                }
            }
            egui::ComboBox::from_id_salt("church_target_layer_cb")
                .selected_text(format!("Target: Layer {}", state.target_master_layer + 1))
                .width(105.0)
                .show_ui(ui, |ui| {
                    for li in 0..12 {
                        ui.selectable_value(
                            &mut state.target_master_layer,
                            li,
                            format!("Main Layer {}", li + 1),
                        );
                    }
                });
            ui.add(egui::TextEdit::singleline(&mut state.library.church_name).desired_width(130.0));
            ui.label(RichText::new("Church:").size(11.0));
        });
    });
    ui.separator();

    // 3-Column Professional Church Operator Layout
    ui.columns(3, |cols| {
        // ============================================================
        // LEFT PANEL: Bible, Songs/Hymns, Presentations, Custom, Playlist
        // ============================================================
        draw_left_library_panel(state, &mut cols[0]);

        // ============================================================
        // CENTRE PANEL: Current/Next Preview, Slide Navigator, Live Controls
        // ============================================================
        draw_centre_operator_panel(state, ctx, &mut cols[1], time_secs);

        // ============================================================
        // RIGHT PANEL: Dual Outputs, Independent Themes, Stage & Remote
        // ============================================================
        draw_right_outputs_panel(state, &mut cols[2]);
    });
}

fn draw_left_library_panel(state: &mut ChurchStudioState, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut state.left_tab, ChurchLeftTab::Bible, "Bible");
        ui.selectable_value(&mut state.left_tab, ChurchLeftTab::Songs, "Songs & Hymns");
        ui.selectable_value(&mut state.left_tab, ChurchLeftTab::Presentations, "PPTX / PDF");
        ui.selectable_value(&mut state.left_tab, ChurchLeftTab::CustomSlides, "Custom");
        ui.selectable_value(&mut state.left_tab, ChurchLeftTab::ServicePlaylist, "Playlist");
    });
    ui.separator();

    match state.left_tab {
        ChurchLeftTab::Bible => draw_bible_tab(state, ui),
        ChurchLeftTab::Songs => draw_songs_tab(state, ui),
        ChurchLeftTab::Presentations => draw_presentations_tab(state, ui),
        ChurchLeftTab::CustomSlides => draw_custom_slides_tab(state, ui),
        ChurchLeftTab::ServicePlaylist => draw_service_playlist_tab(state, ui),
    }
}

fn draw_bible_tab(state: &mut ChurchStudioState, ui: &mut Ui) {
    // Translation selector + Compare + Offline Import
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("bible_tr_cb")
            .selected_text(&state.selected_translation)
            .width(72.0)
            .show_ui(ui, |ui| {
                for t in &state.library.translations {
                    ui.selectable_value(&mut state.selected_translation, t.id.clone(), format!("{} — {}", t.abbreviation, t.name));
                }
            });
        egui::ComboBox::from_id_salt("bible_cmp_cb")
            .selected_text(state.compare_translation.as_deref().unwrap_or("Compare..."))
            .width(88.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut state.compare_translation, None, "None");
                for t in &state.library.translations {
                    if t.id != state.selected_translation {
                        ui.selectable_value(&mut state.compare_translation, Some(t.id.clone()), &t.abbreviation);
                    }
                }
            });
        if ui.small_button("Import USFM/OSIS").clicked() {
            if let Some(p) = rfd::FileDialog::new()
                .add_filter("Bible Files", &["usfm", "sfm", "xml", "json"])
                .pick_file()
            {
                match wc_core::import_local_bible_file(&p) {
                    Ok(vs) => {
                        let cnt = vs.len();
                        let tr = state.selected_translation.clone();
                        state.library.upsert_verses(&tr, vs);
                        let _ = state.library.save();
                        state.bible_fetch_status = format!("Imported {cnt} verses into {tr} (offline)");
                    }
                    Err(e) => state.bible_fetch_status = e,
                }
            }
        }
    });

    // License compliance notice
    if let Some(meta) = state.library.translations.iter().find(|t| t.id == state.selected_translation) {
        ui.label(RichText::new(&meta.license).size(9.5).color(theme::live_green()));
    }

    // Search by reference or keyword
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut state.bible_search)
                .hint_text("Search 'John 3:16', 'Ps 23:1-6' or keyword...")
                .desired_width(240.0),
        );
        if !state.bible_search.is_empty() && ui.small_button("✕").clicked() {
            state.bible_search.clear();
        }
    });

    // OT / NT + Book + Chapter + Fetch Chapter from Free Use Bible API (AO Lab)
    ui.horizontal(|ui| {
        ui.selectable_value(&mut state.testament_filter, None, "All");
        ui.selectable_value(&mut state.testament_filter, Some(Testament::Old), "OT");
        ui.selectable_value(&mut state.testament_filter, Some(Testament::New), "NT");
        egui::ComboBox::from_id_salt("bible_book_cb")
            .selected_text(&state.selected_book)
            .width(115.0)
            .show_ui(ui, |ui| {
                for &(_, name, test, _) in BIBLE_BOOKS {
                    if state.testament_filter.map(|f| f == test).unwrap_or(true) {
                        if ui.selectable_value(&mut state.selected_book, name.to_string(), name).clicked() {
                            state.selected_chapter = 1;
                        }
                    }
                }
            });
        let max_ch = book_chapter_count(&state.selected_book);
        ui.add(egui::DragValue::new(&mut state.selected_chapter).range(1..=max_ch).prefix("Ch "));
    });

    ui.horizontal(|ui| {
        if ui.small_button("◀ Ch").clicked() && state.selected_chapter > 1 {
            state.selected_chapter -= 1;
        }
        let max_ch = book_chapter_count(&state.selected_book);
        if ui.small_button("Ch ▶").clicked() && state.selected_chapter < max_ch {
            state.selected_chapter += 1;
        }
        if ui.small_button("Download Ch Offline (AO Lab)").clicked() {
            let ao_id = state
                .library
                .translations
                .iter()
                .find(|t| t.id == state.selected_translation)
                .and_then(|t| t.ao_lab_id.clone())
                .unwrap_or_else(|| "ENGWEBP".into());
            match wc_core::fetch_chapter_from_ao_lab(&ao_id, &state.selected_book, state.selected_chapter) {
                Ok(vs) => {
                    let cnt = vs.len();
                    let tr = state.selected_translation.clone();
                    state.library.upsert_verses(&tr, vs);
                    let _ = state.library.save();
                    state.bible_fetch_status = format!("Cached {} {} ({cnt} verses) offline!", state.selected_book, state.selected_chapter);
                }
                Err(e) => state.bible_fetch_status = e,
            }
        }
    });
    if !state.bible_fetch_status.is_empty() {
        ui.label(RichText::new(&state.bible_fetch_status).size(10.0).color(theme::gold()));
    }

    // Verse list (either search results or current chapter)
    let verses: Vec<BibleVerse> = if !state.bible_search.trim().is_empty() {
        state.library.search_bible(&state.selected_translation, &state.bible_search)
    } else {
        state.library.get_chapter_verses(&state.selected_translation, &state.selected_book, state.selected_chapter)
    };

    if !verses.is_empty() {
        ui.horizontal_wrapped(|ui| {
            if ui.small_button("Load Chapter / Results").clicked() {
                state.load_bible_verses_as_slides(&verses, false);
            }
            if !state.bible_multi_select.is_empty() && ui.small_button("Display Selected Together").clicked() {
                let sel: Vec<BibleVerse> = verses
                    .iter()
                    .filter(|v| state.bible_multi_select.contains(&v.verse))
                    .cloned()
                    .collect();
                state.load_bible_verses_as_slides(&sel, true);
            }
        });
    }

    egui::ScrollArea::vertical().id_salt("bible_verses_scroll").max_height(310.0).show(ui, |ui| {
        if verses.is_empty() {
            ui.label(
                RichText::new("Chapter not yet cached offline. Click 'Download Ch Offline (AO Lab)' or import USFM/OSIS.")
                    .size(11.0)
                    .color(theme::text_muted()),
            );
        }
        for v in &verses {
            let mut checked = state.bible_multi_select.contains(&v.verse);
            ui.horizontal(|ui| {
                if ui.checkbox(&mut checked, "").changed() {
                    if checked {
                        state.bible_multi_select.push(v.verse);
                    } else {
                        state.bible_multi_select.retain(|&x| x != v.verse);
                    }
                }
                if ui
                    .add(egui::Button::new(RichText::new(v.reference()).strong().color(theme::gold())).frame(false))
                    .clicked()
                {
                    state.load_bible_verses_as_slides(std::slice::from_ref(v), false);
                }
                if ui.small_button("LIVE").clicked() {
                    state.load_bible_verses_as_slides(std::slice::from_ref(v), false);
                    state.send_preview_to_live();
                }
                if ui
                    .small_button("+Layer")
                    .on_hover_text("Send this individual verse as its own editable shot to the selected Master Layer")
                    .clicked()
                {
                    let tr = state.selected_translation.clone();
                    let sl = ChurchSlideContent {
                        title: format!("{} {}", v.book, v.chapter),
                        section_label: format!("v{}", v.verse),
                        body: v.text.clone(),
                        reference: format!("{} ({tr})", v.reference()),
                        image_path: None,
                        is_scripture: true,
                        speaker_notes: String::new(),
                    };
                    state.queue_slides_as_separate_shots(&[sl]);
                }
                if ui.small_button("★").on_hover_text("Save Favourite").clicked() {
                    let r = v.reference();
                    if !state.library.favourite_verses.contains(&r) {
                        state.library.favourite_verses.push(r);
                        let _ = state.library.save();
                    }
                }
                if ui.small_button("+Svc").on_hover_text("Add to Service Playlist").clicked() {
                    if let Some(pl) = state.library.playlists.first_mut() {
                        pl.items.push(ServicePlaylistItem {
                            id: Uuid::new_v4(),
                            label: format!("Scripture: {}", v.reference()),
                            kind: ServiceItemKind::BiblePassage {
                                translation: state.selected_translation.clone(),
                                reference: v.reference(),
                                book: v.book.clone(),
                                chapter: v.chapter,
                                start_verse: v.verse,
                                end_verse: v.verse,
                            },
                        });
                    }
                }
            });
            ui.label(RichText::new(&v.text).size(11.5));
            if let Some(cmp_tr) = &state.compare_translation {
                if let Some(cv) = state
                    .library
                    .get_chapter_verses(cmp_tr, &v.book, v.chapter)
                    .into_iter()
                    .find(|x| x.verse == v.verse)
                {
                    ui.label(
                        RichText::new(format!("[{cmp_tr}] {}", cv.text))
                            .size(10.5)
                            .italics()
                            .color(Color32::from_rgb(165, 190, 230)),
                    );
                }
            }
            ui.separator();
        }
    });

    // Favourites quick bar
    if !state.library.favourite_verses.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Favourites:").size(10.0).color(theme::gold()));
            let favs = state.library.favourite_verses.clone();
            for f in favs.iter().take(6) {
                if ui.small_button(f).clicked() {
                    state.bible_search = f.clone();
                }
            }
        });
    }
}

fn draw_songs_tab(state: &mut ChurchStudioState, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut state.song_search).hint_text("Search title, lyrics, author...").desired_width(165.0));
        if ui.small_button("+ New Song").clicked() {
            state.editing_song = Some(WorshipSong {
                id: Uuid::new_v4(),
                title: "New Worship Song".into(),
                author: String::new(),
                composer: String::new(),
                category: SongCategory::ContemporaryWorship,
                language: "English".into(),
                copyright_notice: "Church Authorised".into(),
                license_info: String::new(),
                collection: "Sunday Worship".into(),
                lines_per_slide: 4,
                arrangement: vec![0, 1],
                sections: vec![
                    SongSection { kind: SongSectionKind::Verse(1), lyrics: "Line 1\nLine 2".into() },
                    SongSection { kind: SongSectionKind::Chorus, lyrics: "Chorus line 1\nChorus line 2".into() },
                ],
            });
            state.song_edit_dirty = true;
        }
        if ui.small_button("Export").clicked() {
            if let Some(p) = rfd::FileDialog::new().set_file_name("church_songs.json").save_file() {
                if let Ok(json) = serde_json::to_string_pretty(&state.library.songs) {
                    let _ = std::fs::write(&p, json);
                    state.last_status = format!("Exported {} songs", state.library.songs.len());
                }
            }
        }
        if ui.small_button("Import").clicked() {
            if let Some(p) = rfd::FileDialog::new().add_filter("Song Library JSON", &["json"]).pick_file() {
                if let Ok(raw) = std::fs::read_to_string(&p) {
                    if let Ok(imported) = serde_json::from_str::<Vec<WorshipSong>>(&raw) {
                        let c = imported.len();
                        state.library.songs.extend(imported);
                        let _ = state.library.save();
                        state.last_status = format!("Imported {c} songs");
                    }
                }
            }
        }
    });

    // Category filter
    egui::ComboBox::from_id_salt("song_cat_filter")
        .selected_text(state.song_category_filter.map(|c| c.label()).unwrap_or("All Categories"))
        .width(210.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut state.song_category_filter, None, "All Categories");
            for &c in SongCategory::all() {
                ui.selectable_value(&mut state.song_category_filter, Some(c), c.label());
            }
        });

    // Structured Song Editor (never auto-publishes edited lyrics to LIVE without operator confirmation!)
    if let Some(mut song) = state.editing_song.clone() {
        ui.separator();
        ui.label(RichText::new("Song Editor (Edits stay draft until confirmed)").strong().color(theme::gold()));
        ui.horizontal(|ui| {
            ui.label("Title:");
            if ui.text_edit_singleline(&mut song.title).changed() { state.song_edit_dirty = true; }
        });
        ui.horizontal(|ui| {
            ui.label("Author:");
            if ui.add(egui::TextEdit::singleline(&mut song.author).desired_width(110.0)).changed() { state.song_edit_dirty = true; }
            ui.label("License:");
            if ui.add(egui::TextEdit::singleline(&mut song.copyright_notice).desired_width(110.0)).changed() { state.song_edit_dirty = true; }
        });
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut song.lines_per_slide).range(1..=8).prefix("Lines/Slide: "));
            if ui.small_button("+ Verse").clicked() {
                let n = song.sections.len() as u8 + 1;
                song.sections.push(SongSection { kind: SongSectionKind::Verse(n), lyrics: String::new() });
                song.arrangement.push(song.sections.len() - 1);
                state.song_edit_dirty = true;
            }
            if ui.small_button("+ Chorus").clicked() {
                song.sections.push(SongSection { kind: SongSectionKind::Chorus, lyrics: String::new() });
                song.arrangement.push(song.sections.len() - 1);
                state.song_edit_dirty = true;
            }
            if ui.small_button("+ Bridge").clicked() {
                song.sections.push(SongSection { kind: SongSectionKind::Bridge, lyrics: String::new() });
                song.arrangement.push(song.sections.len() - 1);
                state.song_edit_dirty = true;
            }
        });
        egui::ScrollArea::vertical().id_salt("song_ed_scroll").max_height(190.0).show(ui, |ui| {
            let mut rm = None;
            for (idx, sec) in song.sections.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(sec.kind.label()).strong().color(theme::gold()));
                    if ui.small_button("✕").clicked() { rm = Some(idx); }
                });
                if ui.add(egui::TextEdit::multiline(&mut sec.lyrics).desired_rows(3).desired_width(f32::INFINITY)).changed() {
                    state.song_edit_dirty = true;
                }
            }
            if let Some(i) = rm {
                song.sections.remove(i);
                song.arrangement.retain(|&x| x != i);
            }
        });
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new("Confirm & Save Song").fill(theme::gold())).clicked() {
                if let Some(pos) = state.library.songs.iter().position(|s| s.id == song.id) {
                    state.library.songs[pos] = song.clone();
                } else {
                    state.library.songs.push(song.clone());
                }
                let _ = state.library.save();
                state.load_song_slides(&song);
                state.editing_song = None;
                state.song_edit_dirty = false;
                state.last_status = format!("Confirmed & saved '{}'", song.title);
                return;
            }
            if ui.button("Cancel").clicked() {
                state.editing_song = None;
                state.song_edit_dirty = false;
                return;
            }
        });
        state.editing_song = Some(song);
        return;
    }

    let q = state.song_search.to_lowercase();
    let songs_clone = state.library.songs.clone();
    egui::ScrollArea::vertical().id_salt("songs_list_scroll").max_height(380.0).show(ui, |ui| {
        for song in &songs_clone {
            if let Some(cat) = state.song_category_filter {
                if song.category != cat {
                    continue;
                }
            }
            if !q.is_empty()
                && !song.title.to_lowercase().contains(&q)
                && !song.author.to_lowercase().contains(&q)
                && !song.sections.iter().any(|s| s.lyrics.to_lowercase().contains(&q))
            {
                continue;
            }
            let selected = state.selected_song_id == Some(song.id);
            ui.horizontal(|ui| {
                if ui.selectable_label(selected, RichText::new(&song.title).strong()).clicked() {
                    state.load_song_slides(song);
                }
                if ui.small_button("Edit").clicked() {
                    state.editing_song = Some(song.clone());
                    state.song_edit_dirty = false;
                }
                if ui
                    .small_button("+Layer")
                    .on_hover_text("Send every verse/chorus slide of this song as separate shots to the selected Master Layer")
                    .clicked()
                {
                    let slides = song.build_slides();
                    state.queue_slides_as_separate_shots(&slides);
                }
                if ui.small_button("+Svc").clicked() {
                    if let Some(pl) = state.library.playlists.first_mut() {
                        pl.items.push(ServicePlaylistItem {
                            id: Uuid::new_v4(),
                            label: format!("Song: {}", song.title),
                            kind: ServiceItemKind::Song { song_id: song.id },
                        });
                    }
                }
            });
            ui.label(
                RichText::new(format!("{} · {} · {}", song.category.label(), song.author, song.copyright_notice))
                    .size(9.5)
                    .color(theme::text_muted()),
            );
            ui.separator();
        }
    });
}

fn draw_presentations_tab(state: &mut ChurchStudioState, ui: &mut Ui) {
    if ui
        .add(egui::Button::new("+ Import PPTX / PPT / ODP / PDF / Image...").fill(theme::gold()))
        .clicked()
    {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Presentations & Images", &["pptx", "ppt", "odp", "pdf", "png", "jpg", "jpeg"])
            .pick_file()
        {
            state.import_rx = Some(spawn_presentation_import(PathBuf::from(path)));
            state.import_status = "Starting background LibreOffice / pdftoppm import...".into();
        }
    }
    if !state.import_status.is_empty() {
        ui.label(RichText::new(&state.import_status).size(10.5).color(theme::gold()));
    }
    ui.separator();
    let decks = state.library.presentations.clone();
    egui::ScrollArea::vertical().id_salt("decks_scroll").max_height(380.0).show(ui, |ui| {
        if decks.is_empty() {
            ui.label(
                RichText::new("No presentations imported yet.\nSupports PowerPoint (.pptx/.ppt), LibreOffice (.odp), PDF, and slide images without Microsoft PowerPoint.")
                    .size(11.0)
                    .color(theme::text_muted()),
            );
        }
        for deck in &decks {
            ui.horizontal(|ui| {
                if ui.button(format!("{} ({} slides)", deck.name, deck.slide_image_paths.len())).clicked() {
                    state.load_presentation_deck(deck);
                }
                if ui
                    .small_button("+Layer")
                    .on_hover_text("Send every slide of this presentation as separate shots to the selected Master Layer")
                    .clicked()
                {
                    state.load_presentation_deck(deck);
                    let slides = state.active_slides.clone();
                    state.queue_slides_as_separate_shots(&slides);
                }
                if ui.small_button("+Svc").clicked() {
                    if let Some(pl) = state.library.playlists.first_mut() {
                        pl.items.push(ServicePlaylistItem {
                            id: Uuid::new_v4(),
                            label: format!("Slides: {}", deck.name),
                            kind: ServiceItemKind::Presentation { deck_id: deck.id },
                        });
                    }
                }
            });
        }
    });
}

fn draw_custom_slides_tab(state: &mut ChurchStudioState, ui: &mut Ui) {
    ui.label(RichText::new("Custom Slide / Sermon / Announcement Builder").strong().color(theme::gold()));
    ui.label("Title / Header:");
    ui.text_edit_singleline(&mut state.custom_title);
    ui.label("Main Text:");
    ui.add(egui::TextEdit::multiline(&mut state.custom_body).desired_rows(4).desired_width(f32::INFINITY));
    ui.label("Reference / Speaker / Subtitle:");
    ui.text_edit_singleline(&mut state.custom_ref);
    ui.label("Speaker Notes (Stage Display ONLY):");
    ui.text_edit_singleline(&mut state.custom_notes);
    ui.horizontal_wrapped(|ui| {
        if ui.button("Load to Preview").clicked() {
            state.active_slides = vec![ChurchSlideContent {
                title: state.custom_title.clone(),
                section_label: "Custom".into(),
                body: state.custom_body.clone(),
                reference: state.custom_ref.clone(),
                image_path: None,
                is_scripture: false,
                speaker_notes: state.custom_notes.clone(),
            }];
            state.preview_index = 0;
        }
        if ui.button("+ Send to Layer").clicked() {
            let sl = ChurchSlideContent {
                title: state.custom_title.clone(),
                section_label: "Custom".into(),
                body: state.custom_body.clone(),
                reference: state.custom_ref.clone(),
                image_path: None,
                is_scripture: false,
                speaker_notes: state.custom_notes.clone(),
            };
            state.queue_slides_as_separate_shots(&[sl]);
        }
        if ui.button("+ Add to Service Playlist").clicked() {
            if let Some(pl) = state.library.playlists.first_mut() {
                pl.items.push(ServicePlaylistItem {
                    id: Uuid::new_v4(),
                    label: state.custom_title.clone(),
                    kind: ServiceItemKind::CustomSlide {
                        title: state.custom_title.clone(),
                        body: state.custom_body.clone(),
                        subtitle: state.custom_ref.clone(),
                        notes: state.custom_notes.clone(),
                    },
                });
                let _ = state.library.save();
            }
        }
    });
}

fn draw_service_playlist_tab(state: &mut ChurchStudioState, ui: &mut Ui) {
    if let Some(pl) = state.library.playlists.first().cloned() {
        ui.horizontal(|ui| {
            ui.label(RichText::new(&pl.name).strong().color(theme::gold()));
            if ui.small_button("Duplicate").clicked() {
                let mut dup = pl.clone();
                dup.id = Uuid::new_v4();
                dup.name = format!("{} (Copy)", pl.name);
                state.library.playlists.push(dup);
                let _ = state.library.save();
            }
        });
        ui.separator();
        let mut move_up = None;
        let mut remove_idx = None;
        let mut load_item = None;
        egui::ScrollArea::vertical().id_salt("svc_pl_scroll").max_height(380.0).show(ui, |ui| {
            for (idx, item) in pl.items.iter().enumerate() {
                ui.horizontal(|ui| {
                    if ui.button(format!("{}. {}", idx + 1, item.label)).clicked() {
                        load_item = Some(item.clone());
                    }
                    if idx > 0 && ui.small_button("Up").clicked() {
                        move_up = Some(idx);
                    }
                    if ui.small_button("✕").clicked() {
                        remove_idx = Some(idx);
                    }
                });
            }
        });
        if let Some(item) = load_item {
            state.load_service_item(&item);
        }
        if let Some(i) = move_up {
            if let Some(p) = state.library.playlists.first_mut() {
                p.items.swap(i, i - 1);
            }
        }
        if let Some(i) = remove_idx {
            if let Some(p) = state.library.playlists.first_mut() {
                p.items.remove(i);
            }
        }
    }
}

fn draw_centre_operator_panel(
    state: &mut ChurchStudioState,
    ctx: &egui::Context,
    ui: &mut Ui,
    time_secs: f64,
) {
    ui.label(RichText::new("LIVE & PREVIEW PRESENTATION DECK").strong().color(theme::gold()));

    // Render Live / Preview Slide Monitor (320x180)
    let preview_slide = state.active_slides.get(state.preview_index).cloned();
    let theme_proj = state.library.projector_theme();
    if let Some(slide) = &preview_slide {
        let img = slide
            .image_path
            .as_deref()
            .and_then(|p| state.get_or_load_slide_image(p));
        let img_ref = img.as_ref().map(|(d, iw, ih)| (d.as_slice(), *iw, *ih));
        let rgba = wc_render::render_church_slide(320, 180, slide, &theme_proj, time_secs, img_ref);
        let tex = state.preview_tex.get_or_insert_with(|| {
            ctx.load_texture("church_prev_tex", ColorImage::from_rgba_unmultiplied([320, 180], &rgba), TextureOptions::LINEAR)
        });
        tex.set(ColorImage::from_rgba_unmultiplied([320, 180], &rgba), TextureOptions::LINEAR);
        ui.image((tex.id(), Vec2::new(340.0, 191.0)));
    } else {
        let (r, _) = ui.allocate_exact_size(Vec2::new(340.0, 191.0), egui::Sense::hover());
        ui.painter().rect_filled(r, 3.0, Color32::from_rgb(16, 18, 24));
        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "Select a Scripture, Song or Slide", egui::FontId::proportional(13.0), theme::text_muted());
    }

    // Large Touchscreen-Friendly Live Presentation Controls
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui.add(egui::Button::new("◀ Prev").min_size(Vec2::new(68.0, 32.0))).clicked() {
            state.prev_slide_and_live();
        }
        if ui
            .add(
                egui::Button::new(RichText::new("SEND LIVE").strong().color(Color32::from_rgb(18, 20, 26)))
                    .fill(theme::gold())
                    .min_size(Vec2::new(98.0, 32.0)),
            )
            .clicked()
        {
            state.send_preview_to_live();
        }
        if ui.add(egui::Button::new("Next ▶").min_size(Vec2::new(68.0, 32.0))).clicked() {
            state.next_slide_and_live();
        }
        if ui
            .add(
                egui::Button::new(if state.blank_projector { "Unblank" } else { "Blank" })
                    .min_size(Vec2::new(66.0, 32.0)),
            )
            .clicked()
        {
            state.blank_projector = !state.blank_projector;
        }
    });
    ui.horizontal_wrapped(|ui| {
        if ui.add(egui::Button::new("Clear Output").fill(Color32::from_rgb(156, 38, 32))).clicked() {
            state.clear_live_output();
        }
        if ui
            .add_enabled(state.previous_live_slide.is_some(), egui::Button::new("Restore Previous"))
            .clicked()
        {
            state.restore_previous_live();
        }
        if !state.active_slides.is_empty()
            && ui
                .add(egui::Button::new(format!("+ Add to Layer {}", state.target_master_layer + 1)))
                .on_hover_text("Add ONE interactive shot to the Master Layer (double-click it to switch verses, songs, PPTX slides & themes in the Left Panel)")
                .clicked()
        {
            if let Some(sl) = state.active_slides.get(state.preview_index).cloned() {
                state.queue_slide_as_editable_shot(&sl);
            }
        }
        ui.checkbox(&mut state.auto_advance_enabled, "Auto");
        if state.auto_advance_enabled {
            ui.add(egui::DragValue::new(&mut state.auto_advance_secs).range(2.0..=60.0).suffix("s"));
        }
    });

    // Quick Section Jump bar (Chorus / Verses)
    if state.active_slides.len() > 1 {
        let mut jump_preview = None;
        let mut jump_live = None;
        ui.horizontal_wrapped(|ui| {
            for (idx, sl) in state.active_slides.iter().enumerate() {
                let is_live = state.live_index == Some(idx) && state.live_slide.is_some();
                let is_prev = state.preview_index == idx;
                let btn = egui::Button::new(
                    RichText::new(format!("{}. {}", idx + 1, sl.section_label))
                        .size(10.5)
                        .color(if is_live { Color32::WHITE } else { theme::text_primary() }),
                )
                .fill(if is_live {
                    theme::live_red()
                } else if is_prev {
                    Color32::from_rgb(56, 62, 78)
                } else {
                    Color32::from_rgb(34, 37, 45)
                });
                let resp = ui.add(btn);
                if resp.clicked() {
                    jump_preview = Some(idx);
                }
                if resp.double_clicked() {
                    jump_live = Some(idx);
                }
            }
        });
        if let Some(idx) = jump_live {
            state.preview_index = idx;
            state.send_preview_to_live();
        } else if let Some(idx) = jump_preview {
            state.preview_index = idx;
            state.next_slide = state.active_slides.get(idx + 1).cloned();
        }
    }

    ui.separator();
    // Slide Navigator Cards (Click to Preview, Double-Click to Send Live)
    egui::ScrollArea::vertical().id_salt("church_slides_nav").max_height(225.0).show(ui, |ui| {
        for (idx, sl) in state.active_slides.clone().iter().enumerate() {
            let is_live = state.live_index == Some(idx) && state.live_slide.is_some();
            let is_prev = state.preview_index == idx;
            let border = if is_live {
                theme::live_red()
            } else if is_prev {
                theme::gold()
            } else {
                theme::border_color()
            };
            let resp = egui::Frame::NONE
                .fill(Color32::from_rgb(30, 33, 40))
                .stroke(Stroke::new(if is_live || is_prev { 1.8_f32 } else { 1.0_f32 }, border))
                .corner_radius(3.0)
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{} · {}", sl.section_label, sl.reference)).size(10.0).strong().color(theme::gold()));
                        if is_live {
                            ui.label(RichText::new("LIVE").size(9.5).strong().color(theme::live_red()));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("+Layer").clicked() {
                                state.queue_slides_as_separate_shots(std::slice::from_ref(sl));
                            }
                        });
                    });
                    ui.label(RichText::new(&sl.body).size(11.0));
                })
                .response
                .interact(egui::Sense::click());
            if resp.clicked() {
                state.preview_index = idx;
                state.next_slide = state.active_slides.get(idx + 1).cloned();
            }
            if resp.double_clicked() {
                state.preview_index = idx;
                state.send_preview_to_live();
            }
            ui.add_space(3.0);
        }
    });
}

fn draw_right_outputs_panel(state: &mut ChurchStudioState, ui: &mut Ui) {
    ui.label(RichText::new("DUAL OUTPUTS, THEMES & STAGE DISPLAY").strong().color(theme::gold()));
    ui.separator();

    // 1. Independent Projector Output
    ui.checkbox(&mut state.projector_enabled, "1. Full-Screen Projector Output");
    ui.horizontal(|ui| {
        ui.label("Projector Theme:");
        let cur_name = state.library.projector_theme().name;
        egui::ComboBox::from_id_salt("proj_theme_cb")
            .selected_text(cur_name)
            .width(190.0)
            .show_ui(ui, |ui| {
                for t in &state.library.themes {
                    ui.selectable_value(&mut state.library.projector_theme_id, t.id, &t.name);
                }
            });
    });
    if ui.button(if state.show_projector_window { "Hide Projector Window" } else { "Open Projector Window (2nd Display)" }).clicked() {
        state.show_projector_window = !state.show_projector_window;
    }

    ui.separator();

    // 2. Independent Transparent Livestream Overlay Output
    ui.checkbox(&mut state.livestream_overlay_enabled, "2. Transparent Livestream Graphics Overlay");
    ui.checkbox(&mut state.recording_graphics_enabled, "3. Include Graphics in Recording");
    ui.horizontal(|ui| {
        ui.label("Stream Theme:");
        let cur_name = state.library.livestream_theme().name;
        egui::ComboBox::from_id_salt("stream_theme_cb")
            .selected_text(cur_name)
            .width(190.0)
            .show_ui(ui, |ui| {
                for t in &state.library.themes {
                    ui.selectable_value(&mut state.library.livestream_theme_id, t.id, &t.name);
                }
            });
    });
    ui.label(
        RichText::new("Projector & Livestream themes operate independently — full-screen lyrics on projector + lower third on YouTube/Facebook simultaneously.")
            .size(10.0)
            .color(theme::text_muted()),
    );

    ui.separator();

    // 3. Stage Display & LAN Remote Control
    ui.label(RichText::new("4. Stage Display & LAN Remote Control").strong().color(theme::gold()));
    ui.horizontal(|ui| {
        if ui.button(if state.show_stage_window { "Hide Stage Display" } else { "Open Stage Display" }).clicked() {
            state.show_stage_window = !state.show_stage_window;
        }
        if ui
            .button(if state.remote_server.is_some() { "Stop LAN Server" } else { "Start LAN Stage/Remote" })
            .clicked()
        {
            if let Some(mut srv) = state.remote_server.take() {
                srv.stop();
                state.last_status = "LAN Stage Display & Remote Control stopped".into();
            } else {
                match ChurchRemoteServer::start() {
                    Ok(srv) => {
                        state.last_status = format!("Stage: {} | Remote: {}", srv.stage_url, srv.remote_url);
                        state.remote_server = Some(srv);
                    }
                    Err(e) => state.last_status = e,
                }
            }
        }
    });
    if let Some(srv) = &state.remote_server {
        ui.horizontal(|ui| {
            ui.label(RichText::new(&srv.stage_url).size(10.0).color(theme::live_green()));
            if ui.small_button("Copy Stage").clicked() {
                ui.ctx().copy_text(srv.stage_url.clone());
            }
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new(&srv.remote_url).size(10.0).color(theme::gold()));
            if ui.small_button("Copy Remote").clicked() {
                ui.ctx().copy_text(srv.remote_url.clone());
            }
        });
    }

    ui.separator();

    // 4. Visual Theme Editor (edits active Projector or Livestream theme live!)
    ui.checkbox(&mut state.show_theme_editor, "Open Visual Theme Editor");
    if state.show_theme_editor {
        let edit_id = state.library.projector_theme_id;
        if let Some(t) = state.library.themes.iter_mut().find(|x| x.id == edit_id) {
            ui.horizontal(|ui| {
                ui.label("Name:");
                ui.text_edit_singleline(&mut t.name);
            });
            egui::ComboBox::from_id_salt("ch_theme_layout")
                .selected_text(t.layout.label())
                .width(210.0)
                .show_ui(ui, |ui| {
                    for &l in ChurchThemeLayout::all() {
                        ui.selectable_value(&mut t.layout, l, l.label());
                    }
                });
            egui::ComboBox::from_id_salt("ch_theme_bgkind")
                .selected_text(t.bg_kind.label())
                .width(210.0)
                .show_ui(ui, |ui| {
                    for &k in SolidFillKind::all() {
                        ui.selectable_value(&mut t.bg_kind, k, k.label());
                    }
                });
            ui.add(egui::Slider::new(&mut t.font_size, 18.0..=72.0).text("Font Size"));
            ui.add(egui::Slider::new(&mut t.bg_opacity, 0.0..=1.0).text("BG Opacity"));
            ui.horizontal(|ui| {
                ui.label("Text:");
                ui.color_edit_button_srgba_unmultiplied(&mut t.text_color);
                ui.label("BG1:");
                ui.color_edit_button_srgba_unmultiplied(&mut t.bg_color1);
                ui.label("Accent:");
                ui.color_edit_button_srgba_unmultiplied(&mut t.accent_color);
            });
            ui.horizontal(|ui| {
                ui.checkbox(&mut t.align_center, "Center");
                ui.checkbox(&mut t.shadow_enabled, "Shadow");
                ui.checkbox(&mut t.show_reference, "Show Ref");
            });
            if ui.small_button("+ Duplicate as Custom Theme").clicked() {
                let mut cloned: ChurchTheme = t.clone();
                cloned.id = Uuid::new_v4();
                cloned.name = format!("{} (Custom)", cloned.name);
                let new_id = cloned.id;
                state.library.themes.push(cloned);
                state.library.projector_theme_id = new_id;
                let _ = state.library.save();
            }
        }
    }
}

/// Inline Left Shot Editor Side Panel controller for any `SourceSpec::ChurchWidget` shot
/// (Bible Verses, Worship Songs & Hymns, Presentations PPTX/PDF, or Announcements).
/// Double-clicking the shot in the Master Layer opens this directly on the left panel!
pub fn draw_inline_church_inspector(
    state: &mut ChurchStudioState,
    cfg: &mut wc_core::ChurchWidgetConfig,
    ui: &mut Ui,
) {
    // 1. Role Switcher + Quick Prev / Next / Live / Blank controls right in the Left Side Panel
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut cfg.role, wc_core::ChurchWidgetRole::Bible, "Bible");
        ui.selectable_value(&mut cfg.role, wc_core::ChurchWidgetRole::Songs, "Songs");
        ui.selectable_value(&mut cfg.role, wc_core::ChurchWidgetRole::Presentation, "PPTX/PDF");
        ui.selectable_value(&mut cfg.role, wc_core::ChurchWidgetRole::Announcement, "Notice");
    });

    ui.horizontal(|ui| {
        if ui.add(egui::Button::new("◀ Prev").min_size(Vec2::new(62.0, 26.0))).clicked() {
            if !state.active_slides.is_empty() {
                state.preview_index = state.preview_index.saturating_sub(1);
                if let Some(sl) = state.active_slides.get(state.preview_index).cloned() {
                    apply_slide_to_widget(cfg, &sl);
                    state.live_slide = Some(sl);
                }
            }
        }
        if ui
            .add(
                egui::Button::new(RichText::new("Next ▶").strong().color(Color32::from_rgb(18, 20, 26)))
                    .fill(theme::gold())
                    .min_size(Vec2::new(64.0, 26.0)),
            )
            .clicked()
        {
            if !state.active_slides.is_empty() {
                state.preview_index = (state.preview_index + 1).min(state.active_slides.len().saturating_sub(1));
                if let Some(sl) = state.active_slides.get(state.preview_index).cloned() {
                    apply_slide_to_widget(cfg, &sl);
                    state.live_slide = Some(sl);
                }
            }
        }
        if ui.small_button(if state.blank_projector { "Unblank" } else { "Blank" }).clicked() {
            state.blank_projector = !state.blank_projector;
        }
        if ui.small_button("Projector").on_hover_text("Open 2nd Display Projector Window").clicked() {
            state.show_projector_window = !state.show_projector_window;
        }
    });

    ui.separator();

    // 2. Role-Specific Inline Controller (Bible / Songs / PPTX-PDF Upload / Announcements)
    match cfg.role {
        wc_core::ChurchWidgetRole::Bible => {
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("inl_bible_tr")
                    .selected_text(&state.selected_translation)
                    .width(64.0)
                    .show_ui(ui, |ui| {
                        for t in &state.library.translations {
                            ui.selectable_value(&mut state.selected_translation, t.id.clone(), &t.abbreviation);
                        }
                    });
                ui.add(
                    egui::TextEdit::singleline(&mut state.bible_search)
                        .hint_text("John 3:16 or keyword...")
                        .desired_width(145.0),
                );
            });
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("inl_bible_book")
                    .selected_text(&state.selected_book)
                    .width(104.0)
                    .show_ui(ui, |ui| {
                        for &(_, name, _, _) in BIBLE_BOOKS {
                            if ui.selectable_value(&mut state.selected_book, name.to_string(), name).clicked() {
                                state.selected_chapter = 1;
                            }
                        }
                    });
                let max_ch = book_chapter_count(&state.selected_book);
                ui.add(egui::DragValue::new(&mut state.selected_chapter).range(1..=max_ch).prefix("Ch "));
                if ui.small_button("Fetch").on_hover_text("Download chapter offline (AO Lab)").clicked() {
                    let ao_id = state
                        .library
                        .translations
                        .iter()
                        .find(|t| t.id == state.selected_translation)
                        .and_then(|t| t.ao_lab_id.clone())
                        .unwrap_or_else(|| "ENGWEBP".into());
                    match wc_core::fetch_chapter_from_ao_lab(&ao_id, &state.selected_book, state.selected_chapter) {
                        Ok(vs) => {
                            let tr = state.selected_translation.clone();
                            state.library.upsert_verses(&tr, vs);
                            let _ = state.library.save();
                            state.bible_fetch_status = format!("Cached {} {}", state.selected_book, state.selected_chapter);
                        }
                        Err(e) => state.bible_fetch_status = e,
                    }
                }
            });

            let verses: Vec<BibleVerse> = if !state.bible_search.trim().is_empty() {
                state.library.search_bible(&state.selected_translation, &state.bible_search)
            } else {
                state.library.get_chapter_verses(&state.selected_translation, &state.selected_book, state.selected_chapter)
            };

            egui::ScrollArea::vertical().id_salt("inl_bible_scroll").max_height(150.0).show(ui, |ui| {
                for (i, v) in verses.iter().enumerate() {
                    let tr = state.selected_translation.clone();
                    let label = format!("{} — {}", v.reference(), &v.text.chars().take(42).collect::<String>());
                    if ui.selectable_label(cfg.reference.starts_with(&v.reference()), label).clicked() {
                        state.load_bible_verses_as_slides(&verses, false);
                        state.preview_index = i;
                        if let Some(sl) = state.active_slides.get(i).cloned() {
                            apply_slide_to_widget(cfg, &sl);
                            state.live_slide = Some(sl);
                        } else {
                            cfg.title = format!("{} {}", v.book, v.chapter);
                            cfg.section_label = format!("v{}", v.verse);
                            cfg.body = v.text.clone();
                            cfg.reference = format!("{} ({tr})", v.reference());
                            cfg.image_path = None;
                        }
                    }
                }
            });
        }
        wc_core::ChurchWidgetRole::Songs => {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.song_search)
                        .hint_text("Search songs / hymns...")
                        .desired_width(145.0),
                );
                if ui.small_button("Full Editor").clicked() {
                    state.left_tab = ChurchLeftTab::Songs;
                    state.show_workspace_window = true;
                }
            });
            let q = state.song_search.to_lowercase();
            let songs = state.library.songs.clone();
            egui::ScrollArea::vertical().id_salt("inl_song_list").max_height(95.0).show(ui, |ui| {
                for s in &songs {
                    if !q.is_empty() && !s.title.to_lowercase().contains(&q) {
                        continue;
                    }
                    if ui.selectable_label(state.selected_song_id == Some(s.id), &s.title).clicked() {
                        state.load_song_slides(s);
                        if let Some(sl) = state.active_slides.first().cloned() {
                            apply_slide_to_widget(cfg, &sl);
                            state.live_slide = Some(sl);
                        }
                    }
                }
            });
            if !state.active_slides.is_empty() {
                ui.label(RichText::new("Jump to Verse / Chorus:").size(10.0).color(theme::gold()));
                ui.horizontal_wrapped(|ui| {
                    for (idx, sl) in state.active_slides.clone().iter().enumerate() {
                        if ui.selectable_label(state.preview_index == idx, &sl.section_label).clicked() {
                            state.preview_index = idx;
                            apply_slide_to_widget(cfg, sl);
                            state.live_slide = Some(sl.clone());
                        }
                    }
                });
            }
        }
        wc_core::ChurchWidgetRole::Presentation => {
            if ui
                .add(egui::Button::new("+ Upload PPTX / PPT / ODP / PDF / Image...").fill(theme::gold()))
                .clicked()
            {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Presentations & Images", &["pptx", "ppt", "odp", "pdf", "png", "jpg", "jpeg"])
                    .pick_file()
                {
                    state.import_rx = Some(spawn_presentation_import(PathBuf::from(path)));
                    state.import_status = "Importing presentation in background...".into();
                }
            }
            if !state.import_status.is_empty() {
                ui.label(RichText::new(&state.import_status).size(10.0).color(theme::gold()));
            }
            let decks = state.library.presentations.clone();
            for deck in &decks {
                if ui.small_button(format!("{} ({} slides)", deck.name, deck.slide_image_paths.len())).clicked() {
                    state.load_presentation_deck(deck);
                    if let Some(sl) = state.active_slides.first().cloned() {
                        apply_slide_to_widget(cfg, &sl);
                        state.live_slide = Some(sl);
                    }
                }
            }
            if !state.active_slides.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for (idx, sl) in state.active_slides.clone().iter().enumerate() {
                        if ui.selectable_label(state.preview_index == idx, format!("S{}", idx + 1)).clicked() {
                            state.preview_index = idx;
                            apply_slide_to_widget(cfg, sl);
                            state.live_slide = Some(sl.clone());
                        }
                    }
                });
            }
        }
        wc_core::ChurchWidgetRole::Announcement => {
            ui.label("Header / Title:");
            ui.text_edit_singleline(&mut cfg.title);
            ui.label("Announcement / Message:");
            ui.add(egui::TextEdit::multiline(&mut cfg.body).desired_rows(3).desired_width(f32::INFINITY));
            ui.label("Subtitle / Speaker / Reference:");
            ui.text_edit_singleline(&mut cfg.reference);
            ui.label("Speaker Notes (Stage Display Only):");
            ui.text_edit_singleline(&mut cfg.speaker_notes);
        }
    }

    // 3. Direct Editable Current Text + Broadcast / Projector Theme Switchers right in the Left Side Panel!
    ui.separator();
    ui.label(RichText::new("Edit Active Text & Reference").strong().size(11.0).color(theme::gold()));
    ui.add(egui::TextEdit::multiline(&mut cfg.body).desired_rows(2).desired_width(f32::INFINITY));
    ui.horizontal(|ui| {
        ui.label("Ref:");
        ui.text_edit_singleline(&mut cfg.reference);
    });

    ui.separator();
    ui.label(RichText::new("Broadcast / Projector & Stream Themes").strong().size(11.0).color(theme::gold()));

    // Apply Stream / Broadcast Overlay Theme directly to this shot
    let themes_clone = state.library.themes.clone();
    ui.horizontal(|ui| {
        ui.label("Shot Theme:");
        egui::ComboBox::from_id_salt("inl_shot_theme")
            .selected_text(&cfg.theme_name)
            .width(155.0)
            .show_ui(ui, |ui| {
                for t in &themes_clone {
                    if ui.selectable_label(cfg.theme_name == t.name, &t.name).clicked() {
                        cfg.apply_theme(t);
                    }
                }
            });
    });

    // Independent Projector Output Theme selector
    ui.horizontal(|ui| {
        ui.label("Projector:");
        let cur_proj = state.library.projector_theme().name;
        egui::ComboBox::from_id_salt("inl_proj_theme")
            .selected_text(cur_proj)
            .width(155.0)
            .show_ui(ui, |ui| {
                for t in &state.library.themes {
                    ui.selectable_value(&mut state.library.projector_theme_id, t.id, &t.name);
                }
            });
    });

    // Independent Stream Overlay Theme selector
    ui.horizontal(|ui| {
        ui.label("Stream:");
        let cur_str = state.library.livestream_theme().name;
        egui::ComboBox::from_id_salt("inl_stream_theme")
            .selected_text(cur_str)
            .width(155.0)
            .show_ui(ui, |ui| {
                for t in &state.library.themes {
                    ui.selectable_value(&mut state.library.livestream_theme_id, t.id, &t.name);
                }
            });
    });

    // Quick Layout & Color Customisation
    egui::ComboBox::from_id_salt("inl_layout_mode")
        .selected_text(cfg.layout.label())
        .width(215.0)
        .show_ui(ui, |ui| {
            for &l in ChurchThemeLayout::all() {
                if ui.selectable_value(&mut cfg.layout, l, l.label()).clicked() {
                    cfg.use_projector_theme = !l.is_transparent_overlay();
                }
            }
        });
    ui.add(egui::Slider::new(&mut cfg.font_size, 16.0..=64.0).text("Font Size"));
    ui.add(egui::Slider::new(&mut cfg.bg_opacity, 0.0..=1.0).text("BG Opacity"));
    ui.horizontal(|ui| {
        ui.label("Text:");
        ui.color_edit_button_srgba_unmultiplied(&mut cfg.text_color);
        ui.label("BG:");
        ui.color_edit_button_srgba_unmultiplied(&mut cfg.bg_color1);
        ui.label("Accent:");
        ui.color_edit_button_srgba_unmultiplied(&mut cfg.accent_color);
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut cfg.align_center, "Center");
        ui.checkbox(&mut cfg.show_reference, "Show Ref");
        if ui.small_button("Stage Display").clicked() {
            state.show_stage_window = !state.show_stage_window;
        }
    });
    ui.horizontal(|ui| {
        if ui.small_button("+ Add Church Logo...").clicked() {
            if let Some(p) = rfd::FileDialog::new()
                .add_filter("Church Logo", &["png", "jpg", "jpeg", "webp"])
                .pick_file()
            {
                cfg.logo_path = p.to_string_lossy().to_string();
            }
        }
        if !cfg.logo_path.is_empty() && ui.small_button("✕ Clear Logo").clicked() {
            cfg.logo_path.clear();
        }
    });
}

fn apply_slide_to_widget(cfg: &mut wc_core::ChurchWidgetConfig, sl: &ChurchSlideContent) {
    cfg.title = sl.title.clone();
    cfg.section_label = sl.section_label.clone();
    cfg.body = sl.body.clone();
    cfg.reference = sl.reference.clone();
    cfg.image_path = sl.image_path.clone();
    cfg.speaker_notes = sl.speaker_notes.clone();
}
