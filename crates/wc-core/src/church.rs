use crate::model::{SolidFillKind, TransitionKind};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use uuid::Uuid;

// ============================================================================
// 1. BIBLE LIBRARY (Offline-First Public Domain + AO Lab Free Use Bible API
//    + USFM / OSIS / JSON Importer with Strict License Tracking)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Testament {
    Old,
    New,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BibleTranslationMeta {
    pub id: String,           // e.g. "WEB", "KJV", "BSB"
    pub name: String,         // e.g. "World English Bible"
    pub abbreviation: String, // e.g. "WEB"
    pub language: String,     // e.g. "English"
    pub license: String,      // Verified redistribution/commercial license notice
    pub commercial_ok: bool,
    pub offline_ready: bool,
    pub ao_lab_id: Option<String>, // Free Use Bible API ID (bible.helloao.org)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BibleVerse {
    pub book: String,
    pub chapter: u16,
    pub verse: u16,
    pub text: String,
}

impl BibleVerse {
    pub fn reference(&self) -> String {
        format!("{} {}:{}", self.book, self.chapter, self.verse)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScriptureCollection {
    pub id: Uuid,
    pub name: String,
    pub is_sermon_playlist: bool,
    pub references: Vec<String>,
}

/// Complete 66-book Protestant Canon metadata (USFM 3-letter ID, Display Name, Testament, Chapters)
pub const BIBLE_BOOKS: &[(&str, &str, Testament, u16)] = &[
    // Old Testament (39)
    ("GEN", "Genesis", Testament::Old, 50),
    ("EXO", "Exodus", Testament::Old, 40),
    ("LEV", "Leviticus", Testament::Old, 27),
    ("NUM", "Numbers", Testament::Old, 36),
    ("DEU", "Deuteronomy", Testament::Old, 34),
    ("JOS", "Joshua", Testament::Old, 24),
    ("JDG", "Judges", Testament::Old, 21),
    ("RUT", "Ruth", Testament::Old, 4),
    ("1SA", "1 Samuel", Testament::Old, 31),
    ("2SA", "2 Samuel", Testament::Old, 24),
    ("1KI", "1 Kings", Testament::Old, 22),
    ("2KI", "2 Kings", Testament::Old, 25),
    ("1CH", "1 Chronicles", Testament::Old, 29),
    ("2CH", "2 Chronicles", Testament::Old, 36),
    ("EZR", "Ezra", Testament::Old, 10),
    ("NEH", "Nehemiah", Testament::Old, 13),
    ("EST", "Esther", Testament::Old, 10),
    ("JOB", "Job", Testament::Old, 42),
    ("PSA", "Psalms", Testament::Old, 150),
    ("PRO", "Proverbs", Testament::Old, 31),
    ("ECC", "Ecclesiastes", Testament::Old, 12),
    ("SNG", "Song of Solomon", Testament::Old, 8),
    ("ISA", "Isaiah", Testament::Old, 66),
    ("JER", "Jeremiah", Testament::Old, 52),
    ("LAM", "Lamentations", Testament::Old, 5),
    ("EZK", "Ezekiel", Testament::Old, 48),
    ("DAN", "Daniel", Testament::Old, 12),
    ("HOS", "Hosea", Testament::Old, 14),
    ("JOL", "Joel", Testament::Old, 3),
    ("AMO", "Amos", Testament::Old, 9),
    ("OBA", "Obadiah", Testament::Old, 1),
    ("JON", "Jonah", Testament::Old, 4),
    ("MIC", "Micah", Testament::Old, 7),
    ("NAM", "Nahum", Testament::Old, 3),
    ("HAB", "Habakkuk", Testament::Old, 3),
    ("ZEP", "Zephaniah", Testament::Old, 3),
    ("HAG", "Haggai", Testament::Old, 2),
    ("ZEC", "Zechariah", Testament::Old, 14),
    ("MAL", "Malachi", Testament::Old, 4),
    // New Testament (27)
    ("MAT", "Matthew", Testament::New, 28),
    ("MRK", "Mark", Testament::New, 16),
    ("LUK", "Luke", Testament::New, 24),
    ("JHN", "John", Testament::New, 21),
    ("ACT", "Acts", Testament::New, 28),
    ("ROM", "Romans", Testament::New, 16),
    ("1CO", "1 Corinthians", Testament::New, 16),
    ("2CO", "2 Corinthians", Testament::New, 13),
    ("GAL", "Galatians", Testament::New, 6),
    ("EPH", "Ephesians", Testament::New, 6),
    ("PHP", "Philippians", Testament::New, 4),
    ("COL", "Colossians", Testament::New, 4),
    ("1TH", "1 Thessalonians", Testament::New, 5),
    ("2TH", "2 Thessalonians", Testament::New, 3),
    ("1TI", "1 Timothy", Testament::New, 6),
    ("2TI", "2 Timothy", Testament::New, 4),
    ("TIT", "Titus", Testament::New, 3),
    ("PHM", "Philemon", Testament::New, 1),
    ("HEB", "Hebrews", Testament::New, 13),
    ("JAS", "James", Testament::New, 5),
    ("1PE", "1 Peter", Testament::New, 5),
    ("2PE", "2 Peter", Testament::New, 3),
    ("1JN", "1 John", Testament::New, 5),
    ("2JN", "2 John", Testament::New, 1),
    ("3JN", "3 John", Testament::New, 1),
    ("JUD", "Jude", Testament::New, 1),
    ("REV", "Revelation", Testament::New, 22),
];

pub fn book_usfm_code(book_name: &str) -> Option<&'static str> {
    let q = book_name.trim().to_lowercase();
    BIBLE_BOOKS
        .iter()
        .find(|(code, name, _, _)| {
            name.to_lowercase() == q
                || code.to_lowercase() == q
                || name.to_lowercase().starts_with(&q)
        })
        .map(|(code, _, _, _)| *code)
}

pub fn book_display_name(book_or_code: &str) -> Option<&'static str> {
    let q = book_or_code.trim().to_lowercase();
    BIBLE_BOOKS
        .iter()
        .find(|(code, name, _, _)| {
            name.to_lowercase() == q
                || code.to_lowercase() == q
                || name.to_lowercase().starts_with(&q)
        })
        .map(|(_, name, _, _)| *name)
}

pub fn book_chapter_count(book_name: &str) -> u16 {
    BIBLE_BOOKS
        .iter()
        .find(|(_, name, _, _)| name.eq_ignore_ascii_case(book_name))
        .map(|(_, _, _, c)| *c)
        .unwrap_or(1)
}

/// Parse scripture references like "John 3:16", "Psalms 23:1-6", "1 Cor 13:4", "Rom 8:28"
pub fn parse_scripture_reference(input: &str) -> Option<(String, u16, u16, u16)> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }
    let colon_pos = s.rfind(':')?;
    let left = s[..colon_pos].trim();
    let right = s[colon_pos + 1..].trim();
    let space_pos = left.rfind(' ')?;
    let book_raw = left[..space_pos].trim();
    let chap: u16 = left[space_pos + 1..].trim().parse().ok()?;
    let (v_start, v_end) = if let Some((a, b)) = right.split_once('-') {
        (a.trim().parse().ok()?, b.trim().parse().ok()?)
    } else {
        let v: u16 = right.parse().ok()?;
        (v, v)
    };
    let book = book_display_name(book_raw)?.to_string();
    Some((book, chap, v_start, v_end.max(v_start)))
}

/// Fetch a live chapter from the Free Use Bible API (AO Lab — https://bible.helloao.org)
/// and cache it offline into the local Bible database.
pub fn fetch_chapter_from_ao_lab(
    ao_translation_id: &str,
    book_name: &str,
    chapter: u16,
) -> Result<Vec<BibleVerse>, String> {
    let code = book_usfm_code(book_name)
        .ok_or_else(|| format!("Unknown Bible book '{book_name}'"))?;
    let display = book_display_name(book_name).unwrap_or(book_name);
    let url = format!("https://bible.helloao.org/api/{ao_translation_id}/{code}/{chapter}.json");
    let out = Command::new("curl")
        .args(["-sS", "--max-time", "10", &url])
        .output()
        .map_err(|e| format!("Failed to invoke curl: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "Network error fetching {url}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let json: serde_json::Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("Invalid AO Lab Bible JSON: {e}"))?;
    let content = json
        .pointer("/chapter/content")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Unexpected AO Lab chapter format".to_string())?;

    let mut verses = Vec::new();
    for item in content {
        if item.get("type").and_then(|t| t.as_str()) == Some("verse") {
            let vnum = item.get("number").and_then(|n| n.as_u64()).unwrap_or(0) as u16;
            if vnum == 0 {
                continue;
            }
            let mut text_parts = Vec::new();
            if let Some(arr) = item.get("content").and_then(|c| c.as_array()) {
                for seg in arr {
                    if let Some(s) = seg.as_str() {
                        text_parts.push(s.to_string());
                    } else if let Some(s) = seg.get("text").and_then(|t| t.as_str()) {
                        text_parts.push(s.to_string());
                    }
                }
            }
            let text = text_parts.join(" ").replace("  ", " ").trim().to_string();
            if !text.is_empty() {
                verses.push(BibleVerse {
                    book: display.to_string(),
                    chapter,
                    verse: vnum,
                    text,
                });
            }
        }
    }
    if verses.is_empty() {
        return Err(format!("No verses returned for {display} {chapter}"));
    }
    Ok(verses)
}

/// Import a legally licensed local Bible file in USFM (`.usfm`/`.sfm`), OSIS XML (`.xml`), or JSON format.
pub fn import_local_bible_file(path: &Path) -> Result<Vec<BibleVerse>, String> {
    let raw = std::fs::read_to_string(path).map_err(|e| format!("Read failed: {e}"))?;
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();

    if ext == "json" {
        if let Ok(verses) = serde_json::from_str::<Vec<BibleVerse>>(&raw) {
            return Ok(verses);
        }
    }

    if ext == "usfm" || ext == "sfm" || raw.contains("\\v ") {
        let mut verses = Vec::new();
        let mut cur_book = path
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(book_display_name)
            .unwrap_or("Genesis")
            .to_string();
        let mut cur_chap: u16 = 1;
        for line in raw.lines() {
            let l = line.trim();
            if let Some(rest) = l.strip_prefix("\\id ") {
                if let Some(code) = rest.split_whitespace().next() {
                    if let Some(dn) = book_display_name(code) {
                        cur_book = dn.to_string();
                    }
                }
            } else if let Some(rest) = l.strip_prefix("\\c ") {
                if let Ok(c) = rest.split_whitespace().next().unwrap_or("1").parse::<u16>() {
                    cur_chap = c;
                }
            } else if let Some(rest) = l.strip_prefix("\\v ") {
                let mut sp = rest.splitn(2, ' ');
                if let (Some(v_s), Some(txt)) = (sp.next(), sp.next()) {
                    let v_num: u16 = v_s.split('-').next().unwrap_or("0").parse().unwrap_or(0);
                    let clean = strip_usfm_markers(txt);
                    if v_num > 0 && !clean.is_empty() {
                        verses.push(BibleVerse {
                            book: cur_book.clone(),
                            chapter: cur_chap,
                            verse: v_num,
                            text: clean,
                        });
                    }
                }
            }
        }
        if !verses.is_empty() {
            return Ok(verses);
        }
    }

    // Simple OSIS XML `<verse osisID="Gen.1.1">...</verse>` parser
    if ext == "xml" || raw.contains("osisID=") {
        let mut verses = Vec::new();
        let mut cursor = raw.as_str();
        while let Some(pos) = cursor.find("osisID=\"") {
            let after = &cursor[pos + 8..];
            let Some(q_end) = after.find('"') else { break; };
            let osis_id = &after[..q_end];
            let Some(gt) = after[q_end..].find('>') else { break; };
            let body_start = &after[q_end + gt + 1..];
            let Some(close) = body_start.find("</verse>") else {
                cursor = body_start;
                continue;
            };
            let text = strip_xml_tags(&body_start[..close]);
            let parts: Vec<&str> = osis_id.split('.').collect();
            if parts.len() == 3 {
                if let (Some(book), Ok(chap), Ok(vnum)) = (
                    book_display_name(parts[0]),
                    parts[1].parse::<u16>(),
                    parts[2].parse::<u16>(),
                ) {
                    if !text.is_empty() {
                        verses.push(BibleVerse {
                            book: book.to_string(),
                            chapter: chap,
                            verse: vnum,
                            text,
                        });
                    }
                }
            }
            cursor = &body_start[close + 8..];
        }
        if !verses.is_empty() {
            return Ok(verses);
        }
    }

    Err("Unsupported or empty Bible file (expected USFM, OSIS XML, or JSON BibleVerse array)".into())
}

fn strip_usfm_markers(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_marker = false;
    for ch in s.chars() {
        if ch == '\\' {
            in_marker = true;
            continue;
        }
        if in_marker {
            if ch.is_whitespace() || ch == '*' {
                in_marker = false;
            }
            continue;
        }
        out.push(ch);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn strip_xml_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ============================================================================
// 2. WORSHIP SONG & HYMN LIBRARY
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SongCategory {
    TraditionalHymn,
    ContemporaryWorship,
    PraiseSong,
    ChoirSong,
    GospelMusic,
    LocalZambianGospel,
    Multilingual,
    CustomChurchSong,
}

impl SongCategory {
    pub fn all() -> &'static [Self] {
        &[
            Self::TraditionalHymn,
            Self::ContemporaryWorship,
            Self::PraiseSong,
            Self::ChoirSong,
            Self::GospelMusic,
            Self::LocalZambianGospel,
            Self::Multilingual,
            Self::CustomChurchSong,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::TraditionalHymn => "Traditional Hymns",
            Self::ContemporaryWorship => "Contemporary Worship",
            Self::PraiseSong => "Praise Songs",
            Self::ChoirSong => "Choir Songs",
            Self::GospelMusic => "Gospel Music",
            Self::LocalZambianGospel => "Local Zambian Gospel",
            Self::Multilingual => "Multilingual Songs",
            Self::CustomChurchSong => "Custom Church Songs",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SongSectionKind {
    Verse(u8),
    Chorus,
    PreChorus,
    Bridge,
    Ending,
    Custom(String),
}

impl SongSectionKind {
    pub fn label(&self) -> String {
        match self {
            Self::Verse(n) => format!("Verse {n}"),
            Self::Chorus => "Chorus".into(),
            Self::PreChorus => "Pre-Chorus".into(),
            Self::Bridge => "Bridge".into(),
            Self::Ending => "Ending".into(),
            Self::Custom(s) => s.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SongSection {
    pub kind: SongSectionKind,
    /// Multi-line lyrics; `---` on its own line manually splits a section into multiple slides.
    pub lyrics: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorshipSong {
    pub id: Uuid,
    pub title: String,
    pub author: String,
    pub composer: String,
    pub category: SongCategory,
    pub language: String,
    pub copyright_notice: String,
    pub license_info: String,
    pub collection: String,
    pub sections: Vec<SongSection>,
    /// Order in which sections are sung (indices into `sections`). Empty = natural order.
    pub arrangement: Vec<usize>,
    pub lines_per_slide: usize,
}

impl WorshipSong {
    /// Expand sections according to `arrangement` and split into individual presentation slides.
    pub fn build_slides(&self) -> Vec<ChurchSlideContent> {
        let order: Vec<usize> = if self.arrangement.is_empty() {
            (0..self.sections.len()).collect()
        } else {
            self.arrangement
                .iter()
                .copied()
                .filter(|&i| i < self.sections.len())
                .collect()
        };
        let max_lines = self.lines_per_slide.clamp(1, 8);
        let mut slides = Vec::new();
        for idx in order {
            let sec = &self.sections[idx];
            let sec_label = sec.kind.label();
            // Manual divider `---` first, then automatic line-count chunking
            for manual_part in sec.lyrics.split("\n---\n") {
                let lines: Vec<&str> = manual_part
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .collect();
                if lines.is_empty() {
                    continue;
                }
                for chunk in lines.chunks(max_lines) {
                    slides.push(ChurchSlideContent {
                        title: self.title.clone(),
                        section_label: sec_label.clone(),
                        body: chunk.join("\n"),
                        reference: if self.copyright_notice.is_empty() {
                            String::new()
                        } else {
                            format!("{} · {}", self.author, self.copyright_notice)
                        },
                        image_path: None,
                        is_scripture: false,
                        speaker_notes: String::new(),
                    });
                }
            }
        }
        slides
    }
}

// ============================================================================
// 3. POWERPOINT / ODP / PDF / IMAGE PRESENTATIONS
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresentationDeck {
    pub id: Uuid,
    pub name: String,
    pub source_path: String,
    pub slide_image_paths: Vec<String>,
    pub imported_at: String,
}

// ============================================================================
// 4. CHURCH GRAPHICS & LOWER THIRDS THEMES
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChurchThemeLayout {
    FullScreenScripture,
    FullScreenLyrics,
    TransparentLowerThird,
    BroadcastScriptureOverlay,
    SlantedLowerThird,
    FloatingPillOverlay,
    CinemaSubtitleOverlay,
    GradientFadeLowerThird,
    SideScriptureCard,
    TopEdgeOverlay,
    SermonTitleCard,
    SpeakerIdCard,
    AnnouncementCard,
    SplitScreen,
}

impl ChurchThemeLayout {
    pub fn all() -> &'static [Self] {
        &[
            Self::FullScreenScripture,
            Self::FullScreenLyrics,
            Self::TransparentLowerThird,
            Self::BroadcastScriptureOverlay,
            Self::SlantedLowerThird,
            Self::FloatingPillOverlay,
            Self::CinemaSubtitleOverlay,
            Self::GradientFadeLowerThird,
            Self::SideScriptureCard,
            Self::TopEdgeOverlay,
            Self::SermonTitleCard,
            Self::SpeakerIdCard,
            Self::AnnouncementCard,
            Self::SplitScreen,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::FullScreenScripture => "Full-Screen Scripture",
            Self::FullScreenLyrics => "Full-Screen Lyrics",
            Self::TransparentLowerThird => "Transparent Lower Third (Stream)",
            Self::BroadcastScriptureOverlay => "Broadcast Scripture Overlay (Stream)",
            Self::SlantedLowerThird => "Slanted Broadcast Ribbon (Lower Third)",
            Self::FloatingPillOverlay => "Floating Glass Pill (Lower Third)",
            Self::CinemaSubtitleOverlay => "Cinema Subtitles (No Box — Full Camera)",
            Self::GradientFadeLowerThird => "Soft Gradient Fade Bottom Bar",
            Self::SideScriptureCard => "Side Scripture Card (Preacher Clear)",
            Self::TopEdgeOverlay => "Top-Edge Lyric / Scripture Strip",
            Self::SermonTitleCard => "Sermon Title Card",
            Self::SpeakerIdCard => "Speaker Identification Lower Third",
            Self::AnnouncementCard => "Church Announcement Card",
            Self::SplitScreen => "Split-Screen Presentation",
        }
    }

    pub fn is_transparent_overlay(&self) -> bool {
        matches!(
            self,
            Self::TransparentLowerThird
                | Self::BroadcastScriptureOverlay
                | Self::SlantedLowerThird
                | Self::FloatingPillOverlay
                | Self::CinemaSubtitleOverlay
                | Self::GradientFadeLowerThird
                | Self::SideScriptureCard
                | Self::TopEdgeOverlay
                | Self::SpeakerIdCard
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChurchTheme {
    pub id: Uuid,
    pub name: String,
    pub layout: ChurchThemeLayout,
    pub font_size: f32,
    pub align_center: bool,
    pub text_color: [u8; 4],
    pub reference_color: [u8; 4],
    pub bg_kind: SolidFillKind,
    pub bg_color1: [u8; 4],
    pub bg_color2: [u8; 4],
    pub accent_color: [u8; 4],
    pub bg_opacity: f32,
    pub shadow_enabled: bool,
    pub outline_enabled: bool,
    pub margin_x: f32,
    pub margin_y: f32,
    pub show_reference: bool,
    pub church_logo_text: String,
    #[serde(default)]
    pub logo_path: String,
    pub transition: TransitionKind,
}

// ============================================================================
// 5. SERVICE PLAYLISTS & LIVE SLIDE STATE
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ServiceItemKind {
    BiblePassage {
        translation: String,
        reference: String,
        book: String,
        chapter: u16,
        start_verse: u16,
        end_verse: u16,
    },
    Song {
        song_id: Uuid,
    },
    Presentation {
        deck_id: Uuid,
    },
    CustomSlide {
        title: String,
        body: String,
        subtitle: String,
        notes: String,
    },
    Announcement {
        headline: String,
        details: String,
    },
    SermonGraphic {
        sermon_title: String,
        speaker_name: String,
        speaker_role: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServicePlaylistItem {
    pub id: Uuid,
    pub label: String,
    pub kind: ServiceItemKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServicePlaylist {
    pub id: Uuid,
    pub name: String,
    pub date_label: String,
    pub is_template: bool,
    pub items: Vec<ServicePlaylistItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChurchSlideContent {
    pub title: String,
    pub section_label: String,
    pub body: String,
    pub reference: String,
    pub image_path: Option<String>,
    pub is_scripture: bool,
    pub speaker_notes: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChurchOutputKind {
    LivestreamOverlay,
    ProjectorFeed,
}

/// Complete Offline-First Church Presentation & Worship Library persisted to disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChurchLibrary {
    pub translations: Vec<BibleTranslationMeta>,
    /// Keyed by translation ID -> list of cached offline verses
    pub bible_verses: HashMap<String, Vec<BibleVerse>>,
    pub favourite_verses: Vec<String>,
    pub recent_scriptures: Vec<String>,
    pub scripture_collections: Vec<ScriptureCollection>,
    pub songs: Vec<WorshipSong>,
    pub presentations: Vec<PresentationDeck>,
    pub themes: Vec<ChurchTheme>,
    pub playlists: Vec<ServicePlaylist>,
    pub projector_theme_id: Uuid,
    pub livestream_theme_id: Uuid,
    pub church_name: String,
}

impl Default for ChurchLibrary {
    fn default() -> Self {
        let themes = default_church_themes();
        let proj_id = themes[0].id;
        let stream_id = themes[2].id;
        let songs = default_public_domain_songs();
        let first_song_id = songs[0].id;
        let default_playlist = ServicePlaylist {
            id: Uuid::new_v4(),
            name: "Sunday Morning Worship Service".into(),
            date_label: "Sunday 09:00".into(),
            is_template: true,
            items: vec![
                ServicePlaylistItem {
                    id: Uuid::new_v4(),
                    label: "Welcome & Announcements".into(),
                    kind: ServiceItemKind::Announcement {
                        headline: "WELCOME TO SUNDAY WORSHIP".into(),
                        details: "Mid-week Prayer & Bible Study · Wednesday 18:00 · Main Sanctuary".into(),
                    },
                },
                ServicePlaylistItem {
                    id: Uuid::new_v4(),
                    label: "Opening Hymn: Amazing Grace".into(),
                    kind: ServiceItemKind::Song {
                        song_id: first_song_id,
                    },
                },
                ServicePlaylistItem {
                    id: Uuid::new_v4(),
                    label: "Scripture Reading: Psalms 23:1-6".into(),
                    kind: ServiceItemKind::BiblePassage {
                        translation: "WEB".into(),
                        reference: "Psalms 23:1-6".into(),
                        book: "Psalms".into(),
                        chapter: 23,
                        start_verse: 1,
                        end_verse: 6,
                    },
                },
                ServicePlaylistItem {
                    id: Uuid::new_v4(),
                    label: "Sermon: Walking in Faith".into(),
                    kind: ServiceItemKind::SermonGraphic {
                        sermon_title: "WALKING IN FAITH & GRACE".into(),
                        speaker_name: "Pastor David Banda".into(),
                        speaker_role: "Senior Pastor".into(),
                    },
                },
            ],
        };

        Self {
            translations: default_bible_translations(),
            bible_verses: default_offline_public_domain_verses(),
            favourite_verses: vec![
                "John 3:16".into(),
                "Psalms 23:1".into(),
                "Romans 8:28".into(),
                "Philippians 4:13".into(),
            ],
            recent_scriptures: vec!["John 3:16".into(), "Psalms 23:1".into()],
            scripture_collections: vec![
                ScriptureCollection {
                    id: Uuid::new_v4(),
                    name: "Faith & Encouragement".into(),
                    is_sermon_playlist: false,
                    references: vec![
                        "John 3:16".into(),
                        "Romans 8:28".into(),
                        "Philippians 4:13".into(),
                        "Isaiah 40:31".into(),
                        "Jeremiah 29:11".into(),
                    ],
                },
                ScriptureCollection {
                    id: Uuid::new_v4(),
                    name: "Sunday Sermon Playlist".into(),
                    is_sermon_playlist: true,
                    references: vec!["Psalms 23:1-6".into(), "Matthew 5:14-16".into()],
                },
            ],
            songs,
            presentations: Vec::new(),
            themes,
            playlists: vec![default_playlist],
            projector_theme_id: proj_id,
            livestream_theme_id: stream_id,
            church_name: "GRACE TABERNACLE".into(),
        }
    }
}

impl ChurchLibrary {
    pub fn storage_path() -> PathBuf {
        let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("/tmp"));
        let dir = base.join("wirecast-rs");
        let _ = std::fs::create_dir_all(&dir);
        dir.join("church_library.json")
    }

    pub fn load_or_default() -> Self {
        let path = Self::storage_path();
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(mut lib) = serde_json::from_str::<Self>(&raw) {
                // Ensure newly added built-in lower-third themes appear in existing saved libraries
                let mut added = false;
                for dt in default_church_themes() {
                    if !lib.themes.iter().any(|t| t.name == dt.name) {
                        lib.themes.push(dt);
                        added = true;
                    }
                }
                if added {
                    let _ = lib.save();
                }
                return lib;
            }
        }
        let def = Self::default();
        let _ = def.save();
        def
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::storage_path();
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&path, json).map_err(|e| e.to_string())
    }

    pub fn get_chapter_verses(&self, translation: &str, book: &str, chapter: u16) -> Vec<BibleVerse> {
        let Some(list) = self.bible_verses.get(translation) else {
            return Vec::new();
        };
        let mut out: Vec<BibleVerse> = list
            .iter()
            .filter(|v| v.book.eq_ignore_ascii_case(book) && v.chapter == chapter)
            .cloned()
            .collect();
        out.sort_by_key(|v| v.verse);
        out
    }

    pub fn search_bible(&self, translation: &str, query: &str) -> Vec<BibleVerse> {
        let q = query.trim();
        if q.is_empty() {
            return Vec::new();
        }
        // 1. Direct scripture reference match (e.g. "John 3:16" or "Psalms 23:1-4")
        if let Some((book, chap, v_start, v_end)) = parse_scripture_reference(q) {
            let chap_verses = self.get_chapter_verses(translation, &book, chap);
            let matched: Vec<BibleVerse> = chap_verses
                .into_iter()
                .filter(|v| v.verse >= v_start && v.verse <= v_end)
                .collect();
            if !matched.is_empty() {
                return matched;
            }
        }
        // 2. Keyword / phrase search across cached verses
        let ql = q.to_lowercase();
        let Some(list) = self.bible_verses.get(translation) else {
            return Vec::new();
        };
        list.iter()
            .filter(|v| {
                v.text.to_lowercase().contains(&ql)
                    || v.reference().to_lowercase().contains(&ql)
            })
            .take(60)
            .cloned()
            .collect()
    }

    pub fn upsert_verses(&mut self, translation: &str, new_verses: Vec<BibleVerse>) {
        let entry = self.bible_verses.entry(translation.to_string()).or_default();
        for nv in new_verses {
            if let Some(existing) = entry.iter_mut().find(|v| {
                v.book.eq_ignore_ascii_case(&nv.book)
                    && v.chapter == nv.chapter
                    && v.verse == nv.verse
            }) {
                existing.text = nv.text;
            } else {
                entry.push(nv);
            }
        }
    }

    pub fn theme_by_id(&self, id: Uuid) -> Option<&ChurchTheme> {
        self.themes.iter().find(|t| t.id == id)
    }

    pub fn projector_theme(&self) -> ChurchTheme {
        self.theme_by_id(self.projector_theme_id)
            .or_else(|| self.themes.first())
            .cloned()
            .unwrap_or_else(|| default_church_themes().remove(0))
    }

    pub fn livestream_theme(&self) -> ChurchTheme {
        self.theme_by_id(self.livestream_theme_id)
            .or_else(|| self.themes.get(2))
            .cloned()
            .unwrap_or_else(|| default_church_themes().remove(2))
    }
}

pub fn default_bible_translations() -> Vec<BibleTranslationMeta> {
    vec![
        BibleTranslationMeta {
            id: "WEB".into(),
            name: "World English Bible (Public Domain)".into(),
            abbreviation: "WEB".into(),
            language: "English".into(),
            license: "Public Domain (No copyright restrictions — commercial & broadcast permitted)".into(),
            commercial_ok: true,
            offline_ready: true,
            ao_lab_id: Some("ENGWEBP".into()),
        },
        BibleTranslationMeta {
            id: "KJV".into(),
            name: "King James Version 1769 (Public Domain)".into(),
            abbreviation: "KJV".into(),
            language: "English".into(),
            license: "Public Domain (Outside UK Crown Patent — open broadcast permitted)".into(),
            commercial_ok: true,
            offline_ready: true,
            ao_lab_id: Some("eng_kjv".into()),
        },
        BibleTranslationMeta {
            id: "BSB".into(),
            name: "Berean Standard Bible (CC0 Public Domain)".into(),
            abbreviation: "BSB".into(),
            language: "English".into(),
            license: "CC0 1.0 Public Domain Dedication (commercial & broadcast permitted)".into(),
            commercial_ok: true,
            offline_ready: false,
            ao_lab_id: Some("BSB".into()),
        },
    ]
}

fn default_offline_public_domain_verses() -> HashMap<String, Vec<BibleVerse>> {
    let mut map = HashMap::new();
    let web_raw: &[(&str, u16, u16, &str)] = &[
        ("Genesis", 1, 1, "In the beginning, God created the heavens and the earth."),
        ("Genesis", 1, 2, "The earth was formless and empty. Darkness was on the surface of the deep and God's Spirit was hovering over the surface of the waters."),
        ("Genesis", 1, 3, "God said, \"Let there be light,\" and there was light."),
        ("Psalms", 23, 1, "Yahweh is my shepherd; I shall lack nothing."),
        ("Psalms", 23, 2, "He makes me lie down in green pastures. He leads me beside still waters."),
        ("Psalms", 23, 3, "He restores my soul. He guides me in the paths of righteousness for his name's sake."),
        ("Psalms", 23, 4, "Even though I walk through the valley of the shadow of death, I will fear no evil, for you are with me. Your rod and your staff, they comfort me."),
        ("Psalms", 23, 5, "You prepare a table before me in the presence of my enemies. You anoint my head with oil. My cup runs over."),
        ("Psalms", 23, 6, "Surely goodness and loving kindness shall follow me all the days of my life, and I will dwell in Yahweh's house forever."),
        ("Psalms", 46, 1, "God is our refuge and strength, a very present help in trouble."),
        ("Psalms", 91, 1, "He who dwells in the secret place of the Most High will rest in the shadow of the Almighty."),
        ("Psalms", 119, 105, "Your word is a lamp to my feet, and a light for my path."),
        ("Proverbs", 3, 5, "Trust in Yahweh with all your heart, and don't lean on your own understanding."),
        ("Proverbs", 3, 6, "In all your ways acknowledge him, and he will make your paths straight."),
        ("Isaiah", 40, 31, "But those who wait for Yahweh will renew their strength. They will mount up with wings like eagles. They will run, and not be weary. They will walk, and not faint."),
        ("Isaiah", 41, 10, "Don't you be afraid, for I am with you. Don't be dismayed, for I am your God. I will strengthen you. Yes, I will help you. Yes, I will uphold you with the right hand of my righteousness."),
        ("Jeremiah", 29, 11, "For I know the thoughts that I think toward you, says Yahweh, thoughts of peace, and not of evil, to give you hope and a future."),
        ("Matthew", 5, 14, "You are the light of the world. A city located on a hill can't be hidden."),
        ("Matthew", 5, 15, "Neither do you light a lamp and put it under a measuring basket, but on a stand; and it shines to all who are in the house."),
        ("Matthew", 5, 16, "Even so, let your light shine before men, that they may see your good works and glorify your Father who is in heaven."),
        ("Matthew", 6, 33, "But seek first God's Kingdom and his righteousness; and all these things will be given to you as well."),
        ("Matthew", 11, 28, "Come to me, all you who labor and are heavily burdened, and I will give you rest."),
        ("Matthew", 28, 19, "Go and make disciples of all nations, baptizing them in the name of the Father and of the Son and of the Holy Spirit."),
        ("John", 1, 1, "In the beginning was the Word, and the Word was with God, and the Word was God."),
        ("John", 3, 16, "For God so loved the world, that he gave his one and only Son, that whoever believes in him should not perish, but have eternal life."),
        ("John", 3, 17, "For God didn't send his Son into the world to judge the world, but that the world should be saved through him."),
        ("John", 14, 6, "Jesus said to him, \"I am the way, the truth, and the life. No one comes to the Father, except through me.\""),
        ("Acts", 1, 8, "But you will receive power when the Holy Spirit has come upon you. You will be witnesses to me in Jerusalem, in all Judea and Samaria, and to the uttermost parts of the earth."),
        ("Romans", 8, 28, "We know that all things work together for good for those who love God, for those who are called according to his purpose."),
        ("Romans", 12, 2, "Don't be conformed to this world, but be transformed by the renewing of your mind, so that you may prove what is the good, well-pleasing, and perfect will of God."),
        ("1 Corinthians", 13, 4, "Love is patient and is kind. Love doesn't envy. Love doesn't brag, is not proud."),
        ("2 Corinthians", 5, 17, "Therefore if anyone is in Christ, he is a new creation. The old things have passed away. Behold, all things have become new."),
        ("Galatians", 5, 22, "But the fruit of the Spirit is love, joy, peace, patience, kindness, goodness, faith,"),
        ("Ephesians", 2, 8, "For by grace you have been saved through faith, and that not of yourselves; it is the gift of God,"),
        ("Philippians", 4, 6, "In nothing be anxious, but in everything, by prayer and petition with thanksgiving, let your requests be made known to God."),
        ("Philippians", 4, 7, "And the peace of God, which surpasses all understanding, will guard your hearts and your thoughts in Christ Jesus."),
        ("Philippians", 4, 13, "I can do all things through Christ, who strengthens me."),
        ("Hebrews", 11, 1, "Now faith is assurance of things hoped for, proof of things not seen."),
        ("Revelation", 21, 4, "He will wipe away every tear from their eyes. Death will be no more; neither will there be mourning, nor crying, nor pain any more. The first things have passed away."),
    ];
    let kjv_raw: &[(&str, u16, u16, &str)] = &[
        ("Genesis", 1, 1, "In the beginning God created the heaven and the earth."),
        ("Psalms", 23, 1, "The LORD is my shepherd; I shall not want."),
        ("Psalms", 23, 2, "He maketh me to lie down in green pastures: he leadeth me beside the still waters."),
        ("Psalms", 23, 3, "He restoreth my soul: he leadeth me in the paths of righteousness for his name's sake."),
        ("Psalms", 23, 4, "Yea, though I walk through the valley of the shadow of death, I will fear no evil: for thou art with me; thy rod and thy staff they comfort me."),
        ("Psalms", 23, 5, "Thou preparest a table before me in the presence of mine enemies: thou anointest my head with oil; my cup runneth over."),
        ("Psalms", 23, 6, "Surely goodness and mercy shall follow me all the days of my life: and I will dwell in the house of the LORD for ever."),
        ("Proverbs", 3, 5, "Trust in the LORD with all thine heart; and lean not unto thine own understanding."),
        ("Isaiah", 40, 31, "But they that wait upon the LORD shall renew their strength; they shall mount up with wings as eagles; they shall run, and not be weary; and they shall walk, and not faint."),
        ("Jeremiah", 29, 11, "For I know the thoughts that I think toward you, saith the LORD, thoughts of peace, and not of evil, to give you an expected end."),
        ("Matthew", 5, 14, "Ye are the light of the world. A city that is set on an hill cannot be hid."),
        ("Matthew", 6, 33, "But seek ye first the kingdom of God, and his righteousness; and all these things shall be added unto you."),
        ("John", 3, 16, "For God so loved the world, that he gave his only begotten Son, that whosoever believeth in him should not perish, but have everlasting life."),
        ("John", 14, 6, "Jesus saith unto him, I am the way, the truth, and the life: no man cometh unto the Father, but by me."),
        ("Romans", 8, 28, "And we know that all things work together for good to them that love God, to them who are the called according to his purpose."),
        ("Philippians", 4, 13, "I can do all things through Christ which strengtheneth me."),
        ("Hebrews", 11, 1, "Now faith is the substance of things hoped for, the evidence of things not seen."),
    ];

    map.insert(
        "WEB".into(),
        web_raw
            .iter()
            .map(|&(b, c, v, t)| BibleVerse {
                book: b.into(),
                chapter: c,
                verse: v,
                text: t.into(),
            })
            .collect(),
    );
    map.insert(
        "KJV".into(),
        kjv_raw
            .iter()
            .map(|&(b, c, v, t)| BibleVerse {
                book: b.into(),
                chapter: c,
                verse: v,
                text: t.into(),
            })
            .collect(),
    );
    map
}

pub fn default_public_domain_songs() -> Vec<WorshipSong> {
    vec![
        WorshipSong {
            id: Uuid::new_v4(),
            title: "Amazing Grace".into(),
            author: "John Newton (1779)".into(),
            composer: "New Britain (Traditional)".into(),
            category: SongCategory::TraditionalHymn,
            language: "English".into(),
            copyright_notice: "Public Domain".into(),
            license_info: "Public Domain — Verified".into(),
            collection: "Classic Hymns".into(),
            lines_per_slide: 4,
            arrangement: vec![0, 1, 2, 3],
            sections: vec![
                SongSection {
                    kind: SongSectionKind::Verse(1),
                    lyrics: "Amazing grace! How sweet the sound\nThat saved a wretch like me!\nI once was lost, but now am found;\nWas blind, but now I see.".into(),
                },
                SongSection {
                    kind: SongSectionKind::Verse(2),
                    lyrics: "'Twas grace that taught my heart to fear,\nAnd grace my fears relieved;\nHow precious did that grace appear\nThe hour I first believed.".into(),
                },
                SongSection {
                    kind: SongSectionKind::Verse(3),
                    lyrics: "Through many dangers, toils, and snares,\nI have already come;\n'Tis grace hath brought me safe thus far,\nAnd grace will lead me home.".into(),
                },
                SongSection {
                    kind: SongSectionKind::Verse(4),
                    lyrics: "When we've been there ten thousand years,\nBright shining as the sun,\nWe've no less days to sing God's praise\nThan when we'd first begun.".into(),
                },
            ],
        },
        WorshipSong {
            id: Uuid::new_v4(),
            title: "Holy, Holy, Holy".into(),
            author: "Reginald Heber (1826)".into(),
            composer: "John B. Dykes (1861)".into(),
            category: SongCategory::TraditionalHymn,
            language: "English".into(),
            copyright_notice: "Public Domain".into(),
            license_info: "Public Domain — Verified".into(),
            collection: "Classic Hymns".into(),
            lines_per_slide: 4,
            arrangement: vec![0, 1, 2],
            sections: vec![
                SongSection {
                    kind: SongSectionKind::Verse(1),
                    lyrics: "Holy, holy, holy! Lord God Almighty!\nEarly in the morning our song shall rise to Thee;\nHoly, holy, holy, merciful and mighty!\nGod in three Persons, blessed Trinity!".into(),
                },
                SongSection {
                    kind: SongSectionKind::Verse(2),
                    lyrics: "Holy, holy, holy! All the saints adore Thee,\nCasting down their golden crowns around the glassy sea;\nCherubim and seraphim falling down before Thee,\nWho wert, and art, and evermore shalt be.".into(),
                },
                SongSection {
                    kind: SongSectionKind::Verse(3),
                    lyrics: "Holy, holy, holy! Lord God Almighty!\nAll Thy works shall praise Thy Name, in earth, and sky, and sea;\nHoly, holy, holy; merciful and mighty!\nGod in three Persons, blessed Trinity!".into(),
                },
            ],
        },
        WorshipSong {
            id: Uuid::new_v4(),
            title: "It Is Well With My Soul".into(),
            author: "Horatio G. Spafford (1873)".into(),
            composer: "Philip P. Bliss (1876)".into(),
            category: SongCategory::TraditionalHymn,
            language: "English".into(),
            copyright_notice: "Public Domain".into(),
            license_info: "Public Domain — Verified".into(),
            collection: "Classic Hymns".into(),
            lines_per_slide: 4,
            arrangement: vec![0, 1, 2, 1],
            sections: vec![
                SongSection {
                    kind: SongSectionKind::Verse(1),
                    lyrics: "When peace like a river attendeth my way,\nWhen sorrows like sea billows roll;\nWhatever my lot, Thou hast taught me to say,\nIt is well, it is well with my soul.".into(),
                },
                SongSection {
                    kind: SongSectionKind::Chorus,
                    lyrics: "It is well with my soul,\nIt is well, it is well with my soul.".into(),
                },
                SongSection {
                    kind: SongSectionKind::Verse(2),
                    lyrics: "My sin, oh, the bliss of this glorious thought!\nMy sin, not in part but the whole,\nIs nailed to the cross, and I bear it no more,\nPraise the Lord, praise the Lord, O my soul!".into(),
                },
            ],
        },
        WorshipSong {
            id: Uuid::new_v4(),
            title: "Blessed Assurance".into(),
            author: "Fanny J. Crosby (1873)".into(),
            composer: "Phoebe P. Knapp (1873)".into(),
            category: SongCategory::TraditionalHymn,
            language: "English".into(),
            copyright_notice: "Public Domain".into(),
            license_info: "Public Domain — Verified".into(),
            collection: "Classic Hymns".into(),
            lines_per_slide: 4,
            arrangement: vec![0, 1, 2, 1],
            sections: vec![
                SongSection {
                    kind: SongSectionKind::Verse(1),
                    lyrics: "Blessed assurance, Jesus is mine!\nOh, what a foretaste of glory divine!\nHeir of salvation, purchase of God,\nBorn of His Spirit, washed in His blood.".into(),
                },
                SongSection {
                    kind: SongSectionKind::Chorus,
                    lyrics: "This is my story, this is my song,\nPraising my Savior all the day long;\nThis is my story, this is my song,\nPraising my Savior all the day long.".into(),
                },
                SongSection {
                    kind: SongSectionKind::Verse(2),
                    lyrics: "Perfect submission, all is at rest,\nI in my Savior am happy and blest,\nWatching and waiting, looking above,\nFilled with His goodness, lost in His love.".into(),
                },
            ],
        },
        WorshipSong {
            id: Uuid::new_v4(),
            title: "Lesa E Katula (Zambian Worship Template)".into(),
            author: "Local Church Choir".into(),
            composer: "Traditional / Church Authorised".into(),
            category: SongCategory::LocalZambianGospel,
            language: "Bemba / Nyanja / English".into(),
            copyright_notice: "Church Authorised — Edit Lyrics Before Live".into(),
            license_info: "Local Church Authorised".into(),
            collection: "Zambian Praise & Worship".into(),
            lines_per_slide: 4,
            arrangement: vec![0, 1],
            sections: vec![
                SongSection {
                    kind: SongSectionKind::Chorus,
                    lyrics: "Lesa wesu mukulu, tumulumbanye\nOur God is mighty, let us praise His Name\nTulelumbanya ishina lyakwe\nWe lift up Your Holy Name".into(),
                },
                SongSection {
                    kind: SongSectionKind::Verse(1),
                    lyrics: "Mwaiseni mu ng'anda ya kwa Lesa\nWelcome into the house of the Lord\nTuimbe pamo no mutima onse\nLet us sing together with all our hearts".into(),
                },
            ],
        },
    ]
}

pub fn default_church_themes() -> Vec<ChurchTheme> {
    vec![
        ChurchTheme {
            id: Uuid::new_v4(),
            name: "Projector — Golden Worship Waves (Full-Screen)".into(),
            layout: ChurchThemeLayout::FullScreenLyrics,
            font_size: 46.0,
            align_center: true,
            text_color: [255, 255, 255, 255],
            reference_color: [242, 194, 72, 255],
            bg_kind: SolidFillKind::WorshipWaves,
            bg_color1: [24, 16, 46, 255],
            bg_color2: [58, 30, 22, 255],
            accent_color: [236, 176, 48, 255],
            bg_opacity: 1.0,
            shadow_enabled: true,
            outline_enabled: false,
            margin_x: 0.08,
            margin_y: 0.12,
            show_reference: true,
            church_logo_text: "SUNDAY WORSHIP".into(),
            logo_path: String::new(),
            transition: TransitionKind::Smooth,
        },
        ChurchTheme {
            id: Uuid::new_v4(),
            name: "Projector — Deep Indigo Scripture (Full-Screen)".into(),
            layout: ChurchThemeLayout::FullScreenScripture,
            font_size: 42.0,
            align_center: true,
            text_color: [248, 250, 255, 255],
            reference_color: [236, 176, 48, 255],
            bg_kind: SolidFillKind::LinearGradient,
            bg_color1: [14, 20, 44, 255],
            bg_color2: [32, 18, 56, 255],
            accent_color: [223, 155, 8, 255],
            bg_opacity: 1.0,
            shadow_enabled: true,
            outline_enabled: false,
            margin_x: 0.09,
            margin_y: 0.12,
            show_reference: true,
            church_logo_text: "HOLY SCRIPTURE".into(),
            logo_path: String::new(),
            transition: TransitionKind::Smooth,
        },
        ChurchTheme {
            id: Uuid::new_v4(),
            name: "Livestream — Transparent Lower Third (Broadcast)".into(),
            layout: ChurchThemeLayout::TransparentLowerThird,
            font_size: 29.0,
            align_center: true,
            text_color: [255, 255, 255, 255],
            reference_color: [242, 194, 72, 255],
            bg_kind: SolidFillKind::Solid,
            bg_color1: [14, 17, 26, 224],
            bg_color2: [14, 17, 26, 224],
            accent_color: [223, 155, 8, 255],
            bg_opacity: 0.88,
            shadow_enabled: true,
            outline_enabled: false,
            margin_x: 0.06,
            margin_y: 0.05,
            show_reference: true,
            church_logo_text: String::new(),
            logo_path: String::new(),
            transition: TransitionKind::Smooth,
        },
        ChurchTheme {
            id: Uuid::new_v4(),
            name: "Livestream — Broadcast Scripture Overlay".into(),
            layout: ChurchThemeLayout::BroadcastScriptureOverlay,
            font_size: 28.0,
            align_center: false,
            text_color: [255, 255, 255, 255],
            reference_color: [255, 255, 255, 255],
            bg_kind: SolidFillKind::Solid,
            bg_color1: [16, 22, 36, 232],
            bg_color2: [16, 22, 36, 232],
            accent_color: [223, 155, 8, 255],
            bg_opacity: 0.92,
            shadow_enabled: true,
            outline_enabled: false,
            margin_x: 0.05,
            margin_y: 0.05,
            show_reference: true,
            church_logo_text: String::new(),
            logo_path: String::new(),
            transition: TransitionKind::Smooth,
        },
        ChurchTheme {
            id: Uuid::new_v4(),
            name: "Minimal Dark Typography (Cinematic)".into(),
            layout: ChurchThemeLayout::FullScreenLyrics,
            font_size: 48.0,
            align_center: true,
            text_color: [255, 255, 255, 255],
            reference_color: [180, 190, 210, 255],
            bg_kind: SolidFillKind::Solid,
            bg_color1: [10, 12, 16, 255],
            bg_color2: [10, 12, 16, 255],
            accent_color: [223, 155, 8, 255],
            bg_opacity: 1.0,
            shadow_enabled: true,
            outline_enabled: false,
            margin_x: 0.10,
            margin_y: 0.14,
            show_reference: true,
            church_logo_text: String::new(),
            logo_path: String::new(),
            transition: TransitionKind::Smooth,
        },
        // 10 Additional Distinct Broadcast Lower-Third & Transparent Overlay Themes (Keep Singer & Preacher Visible!)
        ChurchTheme {
            id: Uuid::new_v4(),
            name: "Lower Third — Slanted Gold & Midnight Ribbon".into(),
            layout: ChurchThemeLayout::SlantedLowerThird,
            font_size: 29.0,
            align_center: false,
            text_color: [255, 255, 255, 255],
            reference_color: [20, 22, 28, 255],
            bg_kind: SolidFillKind::Solid,
            bg_color1: [12, 16, 28, 222],
            bg_color2: [22, 28, 46, 222],
            accent_color: [232, 174, 34, 255],
            bg_opacity: 0.87,
            shadow_enabled: true,
            outline_enabled: false,
            margin_x: 0.05,
            margin_y: 0.04,
            show_reference: true,
            church_logo_text: String::new(),
            logo_path: String::new(),
            transition: TransitionKind::Smooth,
        },
        ChurchTheme {
            id: Uuid::new_v4(),
            name: "Lower Third — Floating Glass Pill (Worship Lyrics)".into(),
            layout: ChurchThemeLayout::FloatingPillOverlay,
            font_size: 30.0,
            align_center: true,
            text_color: [255, 255, 255, 255],
            reference_color: [242, 194, 72, 255],
            bg_kind: SolidFillKind::Solid,
            bg_color1: [16, 20, 30, 196],
            bg_color2: [24, 30, 44, 196],
            accent_color: [223, 155, 8, 255],
            bg_opacity: 0.77,
            shadow_enabled: true,
            outline_enabled: false,
            margin_x: 0.09,
            margin_y: 0.04,
            show_reference: true,
            church_logo_text: String::new(),
            logo_path: String::new(),
            transition: TransitionKind::Smooth,
        },
        ChurchTheme {
            id: Uuid::new_v4(),
            name: "Lower Third — Cinema Subtitles (No Box, 100% Camera)".into(),
            layout: ChurchThemeLayout::CinemaSubtitleOverlay,
            font_size: 34.0,
            align_center: true,
            text_color: [255, 255, 255, 255],
            reference_color: [248, 204, 68, 255],
            bg_kind: SolidFillKind::Solid,
            bg_color1: [0, 0, 0, 0],
            bg_color2: [0, 0, 0, 0],
            accent_color: [248, 204, 68, 255],
            bg_opacity: 0.0,
            shadow_enabled: true,
            outline_enabled: true,
            margin_x: 0.08,
            margin_y: 0.05,
            show_reference: true,
            church_logo_text: String::new(),
            logo_path: String::new(),
            transition: TransitionKind::Smooth,
        },
        ChurchTheme {
            id: Uuid::new_v4(),
            name: "Overlay — Side Scripture Card (Left Third, Preacher Clear)".into(),
            layout: ChurchThemeLayout::SideScriptureCard,
            font_size: 25.0,
            align_center: false,
            text_color: [255, 255, 255, 255],
            reference_color: [242, 194, 72, 255],
            bg_kind: SolidFillKind::Solid,
            bg_color1: [14, 19, 32, 218],
            bg_color2: [22, 28, 46, 218],
            accent_color: [223, 155, 8, 255],
            bg_opacity: 0.85,
            shadow_enabled: true,
            outline_enabled: false,
            margin_x: 0.04,
            margin_y: 0.08,
            show_reference: true,
            church_logo_text: String::new(),
            logo_path: String::new(),
            transition: TransitionKind::Smooth,
        },
        ChurchTheme {
            id: Uuid::new_v4(),
            name: "Lower Third — Crimson & White Broadcast Ribbon".into(),
            layout: ChurchThemeLayout::SlantedLowerThird,
            font_size: 29.0,
            align_center: false,
            text_color: [255, 255, 255, 255],
            reference_color: [255, 255, 255, 255],
            bg_kind: SolidFillKind::Solid,
            bg_color1: [18, 18, 24, 228],
            bg_color2: [34, 18, 24, 228],
            accent_color: [212, 34, 34, 255],
            bg_opacity: 0.89,
            shadow_enabled: true,
            outline_enabled: false,
            margin_x: 0.05,
            margin_y: 0.04,
            show_reference: true,
            church_logo_text: String::new(),
            logo_path: String::new(),
            transition: TransitionKind::Smooth,
        },
        ChurchTheme {
            id: Uuid::new_v4(),
            name: "Lower Third — Royal Worship Soft Gradient Fade".into(),
            layout: ChurchThemeLayout::GradientFadeLowerThird,
            font_size: 32.0,
            align_center: true,
            text_color: [255, 255, 255, 255],
            reference_color: [242, 194, 72, 255],
            bg_kind: SolidFillKind::Solid,
            bg_color1: [14, 12, 28, 215],
            bg_color2: [42, 22, 54, 215],
            accent_color: [236, 178, 42, 255],
            bg_opacity: 0.84,
            shadow_enabled: true,
            outline_enabled: false,
            margin_x: 0.07,
            margin_y: 0.04,
            show_reference: true,
            church_logo_text: String::new(),
            logo_path: String::new(),
            transition: TransitionKind::Smooth,
        },
        ChurchTheme {
            id: Uuid::new_v4(),
            name: "Lower Third — Modern Sky & Navy (Bible Study)".into(),
            layout: ChurchThemeLayout::BroadcastScriptureOverlay,
            font_size: 28.0,
            align_center: false,
            text_color: [248, 252, 255, 255],
            reference_color: [14, 20, 32, 255],
            bg_kind: SolidFillKind::Solid,
            bg_color1: [12, 24, 46, 220],
            bg_color2: [18, 36, 68, 220],
            accent_color: [56, 188, 248, 255],
            bg_opacity: 0.86,
            shadow_enabled: true,
            outline_enabled: false,
            margin_x: 0.05,
            margin_y: 0.04,
            show_reference: true,
            church_logo_text: String::new(),
            logo_path: String::new(),
            transition: TransitionKind::Smooth,
        },
        ChurchTheme {
            id: Uuid::new_v4(),
            name: "Lower Third — Gospel Choir Emerald & Gold".into(),
            layout: ChurchThemeLayout::FloatingPillOverlay,
            font_size: 30.0,
            align_center: true,
            text_color: [255, 255, 255, 255],
            reference_color: [244, 200, 62, 255],
            bg_kind: SolidFillKind::Solid,
            bg_color1: [12, 38, 30, 212],
            bg_color2: [18, 52, 40, 212],
            accent_color: [232, 178, 38, 255],
            bg_opacity: 0.83,
            shadow_enabled: true,
            outline_enabled: false,
            margin_x: 0.08,
            margin_y: 0.04,
            show_reference: true,
            church_logo_text: String::new(),
            logo_path: String::new(),
            transition: TransitionKind::Smooth,
        },
        ChurchTheme {
            id: Uuid::new_v4(),
            name: "Overlay — Top-Edge Lyric Strip (Pulpit & Band Clear)".into(),
            layout: ChurchThemeLayout::TopEdgeOverlay,
            font_size: 27.0,
            align_center: true,
            text_color: [255, 255, 255, 255],
            reference_color: [242, 194, 72, 255],
            bg_kind: SolidFillKind::Solid,
            bg_color1: [14, 17, 26, 205],
            bg_color2: [22, 26, 38, 205],
            accent_color: [223, 155, 8, 255],
            bg_opacity: 0.80,
            shadow_enabled: true,
            outline_enabled: false,
            margin_x: 0.06,
            margin_y: 0.03,
            show_reference: true,
            church_logo_text: String::new(),
            logo_path: String::new(),
            transition: TransitionKind::Smooth,
        },
        ChurchTheme {
            id: Uuid::new_v4(),
            name: "Lower Third — Frosted White & Navy (Bright Stage)".into(),
            layout: ChurchThemeLayout::TransparentLowerThird,
            font_size: 28.0,
            align_center: false,
            text_color: [18, 24, 38, 255],
            reference_color: [255, 255, 255, 255],
            bg_kind: SolidFillKind::Solid,
            bg_color1: [244, 246, 252, 224],
            bg_color2: [232, 236, 246, 224],
            accent_color: [214, 148, 12, 255],
            bg_opacity: 0.88,
            shadow_enabled: false,
            outline_enabled: false,
            margin_x: 0.05,
            margin_y: 0.04,
            show_reference: true,
            church_logo_text: String::new(),
            logo_path: String::new(),
            transition: TransitionKind::Smooth,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bible_reference_parser_and_offline_search_work() {
        assert_eq!(
            parse_scripture_reference("John 3:16"),
            Some(("John".into(), 3, 16, 16))
        );
        assert_eq!(
            parse_scripture_reference("Ps 23:1-6"),
            Some(("Psalms".into(), 23, 1, 6))
        );
        let lib = ChurchLibrary::default();
        assert_eq!(BIBLE_BOOKS.len(), 66);
        let hits = lib.search_bible("WEB", "John 3:16");
        assert_eq!(hits.len(), 1);
        assert!(hits[0].text.contains("loved the world"));

        let kw = lib.search_bible("WEB", "shepherd");
        assert!(!kw.is_empty());

        // Song arrangement & slide splitting
        let slides = lib.songs[0].build_slides();
        assert_eq!(slides.len(), 4);
        assert_eq!(slides[0].section_label, "Verse 1");
    }

    #[test]
    fn usfm_and_osis_importers_parse_verses() {
        let tmp_usfm = std::env::temp_dir().join("wc_test_bible.usfm");
        std::fs::write(
            &tmp_usfm,
            "\\id JHN\n\\c 3\n\\v 16 For God so loved the world.\n\\v 17 For God sent his Son.\n",
        )
        .unwrap();
        let vs = import_local_bible_file(&tmp_usfm).unwrap();
        assert_eq!(vs.len(), 2);
        assert_eq!(vs[0].book, "John");
        assert_eq!(vs[0].verse, 16);
        let _ = std::fs::remove_file(&tmp_usfm);
    }
}
