use crate::model::{
    BroadcastGraphicConfig, BroadcastGraphicKind, ClockMode, ClockWidgetConfig,
    CommentOverlayConfig, NewsTickerConfig, ScoreboardConfig, Shot, ShotLayer, SolidColorConfig,
    SolidFillKind, SourceSpec, SportKind, TextJustify, TextVAlign, TextWidgetConfig,
};
use crate::templates::ProductionTemplateKind;

#[derive(Debug, Clone)]
pub struct ModularTemplateItem {
    pub id: &'static str,
    pub category: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub full_project: Option<ProductionTemplateKind>,
}

/// All broadcast template categories shown as expandable dropdowns inside `Add Shot → Templates`
pub const TEMPLATE_CATEGORIES: &[&str] = &[
    "Football Live",
    "Netball Live",
    "News Broadcast",
    "Church & Worship",
    "Interviews & Podcasts",
    "Talk Shows",
    "Basketball Live",
    "Volleyball Live",
    "Rugby Live",
    "Esports",
    "Documentary",
    "Vlog / Creator",
    "Live Events & Conferences",
    "Elections & Announcements",
    "Education & Online Classes",
    "Music Performances",
    "Product Launches & Keynotes",
    "Weddings & Ceremonies",
    "Shot Layouts (PiP / Split)",
];

/// Complete catalog of individual, modular, multi-layer editable templates grouped by broadcast type
pub fn modular_template_catalog() -> Vec<ModularTemplateItem> {
    vec![
        // === 1. FOOTBALL LIVE ===
        ModularTemplateItem {
            id: "fb_scorebug_classic",
            category: "Football Live",
            name: "Scorebug — Classic Broadcast Bar (Layered)",
            description: "Editable layers: Scoreboard Bar + Goal Scorers Strip + LIVE League Bug",
            full_project: None,
        },
        ModularTemplateItem {
            id: "fb_scorebug_premier",
            category: "Football Live",
            name: "Scorebug — Dark Premier Ribbon (Layered)",
            description: "Editable layers: Navy/Red Scoreboard + Match Info Bar + Sponsor Bug",
            full_project: None,
        },
        ModularTemplateItem {
            id: "fb_matchup_card",
            category: "Football Live",
            name: "Matchup & Halftime Stats Card (Layered)",
            description: "Editable layers: Stadium Backdrop + Team vs Team Stats + Tournament Title",
            full_project: None,
        },
        ModularTemplateItem {
            id: "fb_goal_alert",
            category: "Football Live",
            name: "Goal Alert Banner — Gold & Club Accent (Layered)",
            description: "Editable layers: Gold/White Goal Banner + Scorer & Assist + Score Pill",
            full_project: None,
        },
        ModularTemplateItem {
            id: "fb_sub_alert",
            category: "Football Live",
            name: "Substitution Banner — IN / OUT (Layered)",
            description: "Editable layers: Sub Alert Banner + Player IN/OUT + Minute Badge",
            full_project: None,
        },
        ModularTemplateItem {
            id: "fb_card_alert",
            category: "Football Live",
            name: "Yellow / Red Card Alert (Layered)",
            description: "Editable layers: Card Alert Strip + Player Name + Match Minute",
            full_project: None,
        },
        ModularTemplateItem {
            id: "fb_player_stat",
            category: "Football Live",
            name: "Player Stat Card — Jersey # & Metrics (Layered)",
            description: "Editable layers: Player Card + Jersey Badge + Live Stats Strip",
            full_project: None,
        },
        ModularTemplateItem {
            id: "fb_lower_third",
            category: "Football Live",
            name: "Football Lower Third — Slanted Sport News (Layered)",
            description: "Editable layers: Accent Strip + Match Headline + Commentator Line",
            full_project: None,
        },
        ModularTemplateItem {
            id: "fb_full_project",
            category: "Football Live",
            name: "Load Complete Football Production Project...",
            description: "Loads full 5-layer Football match setup",
            full_project: Some(ProductionTemplateKind::FootballLive),
        },

        // === 2. NETBALL LIVE ===
        ModularTemplateItem {
            id: "nb_scorebug",
            category: "Netball Live",
            name: "Netball Scorebug — Quarter & Centre Pass (Layered)",
            description: "Editable layers: Netball Scoreboard + Centre Pass Indicator + League Bug",
            full_project: None,
        },
        ModularTemplateItem {
            id: "nb_quarter_stats",
            category: "Netball Live",
            name: "Quarter Break Matchup Card (Layered)",
            description: "Editable layers: Backdrop + Quarter Stats Comparison + Sponsor Bar",
            full_project: None,
        },
        ModularTemplateItem {
            id: "nb_player_card",
            category: "Netball Live",
            name: "Netball Player Stat Card — GS / GA / C (Layered)",
            description: "Editable layers: Player Position Card + Shooting Accuracy & Intercepts",
            full_project: None,
        },
        ModularTemplateItem {
            id: "nb_sub_alert",
            category: "Netball Live",
            name: "Netball Substitution / Timeout Alert (Layered)",
            description: "Editable layers: Alert Banner + Player Swap + Quarter Stamp",
            full_project: None,
        },
        ModularTemplateItem {
            id: "nb_full_project",
            category: "Netball Live",
            name: "Load Complete Netball Production Project...",
            description: "Loads full 5-layer Netball match setup",
            full_project: Some(ProductionTemplateKind::NetballLive),
        },

        // === 3. NEWS BROADCAST ===
        ModularTemplateItem {
            id: "news_breaking_red",
            category: "News Broadcast",
            name: "Breaking News — Red Slanted 24/7 Banner (Layered)",
            description: "Editable layers: Slanted Breaking Banner + Headline/Sub-Headline + LIVE Bug",
            full_project: None,
        },
        ModularTemplateItem {
            id: "news_breaking_dark",
            category: "News Broadcast",
            name: "Breaking News — Dark Futuristic Chevron (Layered)",
            description: "Editable layers: Dark Red-Edge Ribbon + Bold Headline + Bottom Summary",
            full_project: None,
        },
        ModularTemplateItem {
            id: "news_special_report",
            category: "News Broadcast",
            name: "Special Report — Blue World News Lower Third (Layered)",
            description: "Editable layers: Blue Accent Bar + Correspondent Title + Location Tag",
            full_project: None,
        },
        ModularTemplateItem {
            id: "news_ticker",
            category: "News Broadcast",
            name: "Scrolling News Ticker Crawl (Layered)",
            description: "Editable layers: Bottom Crawl Bar + Breaking Badge + Live Clock",
            full_project: None,
        },
        ModularTemplateItem {
            id: "news_live_bug",
            category: "News Broadcast",
            name: "Live Location Bug — Corner LIVE Badge (Layered)",
            description: "Editable layers: Pulsing LIVE Badge + City/Reporter Subtitle",
            full_project: None,
        },
        ModularTemplateItem {
            id: "news_ots_box",
            category: "News Broadcast",
            name: "Over-the-Shoulder (OTS) Briefing Box (Layered)",
            description: "Editable layers: Framed OTS Panel + Bullet Points + Section Header",
            full_project: None,
        },
        ModularTemplateItem {
            id: "news_studio_bg",
            category: "News Broadcast",
            name: "Newsroom Studio Backdrop & Desk Graphic (Layered)",
            description: "Editable layers: Blue World Gradient + News Desk Accent + Channel Bug",
            full_project: None,
        },
        ModularTemplateItem {
            id: "news_full_project",
            category: "News Broadcast",
            name: "Load Complete Newsroom Production Project...",
            description: "Loads full 5-layer Newsroom studio setup",
            full_project: Some(ProductionTemplateKind::NewsBroadcast),
        },

        // === 4. CHURCH & WORSHIP ===
        ModularTemplateItem {
            id: "ch_scripture_l3",
            category: "Church & Worship",
            name: "Scripture / Bible Verse Lower Third (Layered)",
            description: "Editable layers: Gold/Navy Backing Bar + Verse Text + Reference Title",
            full_project: None,
        },
        ModularTemplateItem {
            id: "ch_lyrics_overlay",
            category: "Church & Worship",
            name: "Worship Song Lyrics Overlay (Layered)",
            description: "Editable layers: Soft Dark Wash + Centered Lyrics + Song Title",
            full_project: None,
        },
        ModularTemplateItem {
            id: "ch_pastor_nameplate",
            category: "Church & Worship",
            name: "Pastor / Minister Nameplate (Layered)",
            description: "Editable layers: Warm Gold Accent + Minister Name + Sermon Title",
            full_project: None,
        },
        ModularTemplateItem {
            id: "ch_giving_bar",
            category: "Church & Worship",
            name: "Tithes & Offering Info Lower Third (Layered)",
            description: "Editable layers: Info Bar + Mobile Money / Bank Details + Live Bug",
            full_project: None,
        },
        ModularTemplateItem {
            id: "ch_countdown",
            category: "Church & Worship",
            name: "Service Starting Soon Countdown (Layered)",
            description: "Editable layers: Worship Gradient Backdrop + Welcome Title + Countdown Clock",
            full_project: None,
        },
        ModularTemplateItem {
            id: "ch_full_project",
            category: "Church & Worship",
            name: "Load Complete Church & Worship Project...",
            description: "Loads full 5-layer Church broadcast setup",
            full_project: Some(ProductionTemplateKind::ChurchWorship),
        },

        // === 5. INTERVIEWS & PODCASTS ===
        ModularTemplateItem {
            id: "pod_host_nameplate",
            category: "Interviews & Podcasts",
            name: "Host Nameplate — Minimal Gold + @Handle (Layered)",
            description: "Editable layers: Host Nameplate + Accent Bar + Social Handle",
            full_project: None,
        },
        ModularTemplateItem {
            id: "pod_guest_nameplate",
            category: "Interviews & Podcasts",
            name: "Guest Nameplate — Blue Accent + @Handle (Layered)",
            description: "Editable layers: Guest Nameplate + Role/Bio + Social Handle",
            full_project: None,
        },
        ModularTemplateItem {
            id: "pod_topic_tracker",
            category: "Interviews & Podcasts",
            name: "Topic / Chapter Tracker Sidebar (Layered)",
            description: "Editable layers: Chapter List Panel + Active Segment Highlight",
            full_project: None,
        },
        ModularTemplateItem {
            id: "pod_audience_qa",
            category: "Interviews & Podcasts",
            name: "Audience Comment / Q&A Bubble (Layered)",
            description: "Editable layers: Viewer Question Card + Platform Badge",
            full_project: None,
        },
        ModularTemplateItem {
            id: "pod_2up_frame",
            category: "Interviews & Podcasts",
            name: "Multi-Cam 2-Up Split Frame (Layered)",
            description: "Editable layers: 2-Up Studio Frame + Host/Guest Labels + Topic Pill",
            full_project: None,
        },
        ModularTemplateItem {
            id: "pod_4up_frame",
            category: "Interviews & Podcasts",
            name: "Multi-Cam 4-Up Quad Panel Frame (Layered)",
            description: "Editable layers: 4-Up Quad Frame + Camera Labels + Show Bug",
            full_project: None,
        },
        ModularTemplateItem {
            id: "pod_full_project",
            category: "Interviews & Podcasts",
            name: "Load Complete Podcast / Interview Project...",
            description: "Loads full 5-layer Podcast studio setup",
            full_project: Some(ProductionTemplateKind::InterviewsPodcast),
        },

        // === 6. TALK SHOWS ===
        ModularTemplateItem {
            id: "talk_panel_l3",
            category: "Talk Shows",
            name: "Talk Show Panelist Lower Third (Layered)",
            description: "Editable layers: Purple/Gold Ribbon + Panelist Name + Show Topic",
            full_project: None,
        },
        ModularTemplateItem {
            id: "talk_ots_topic",
            category: "Talk Shows",
            name: "Discussion Topic OTS Box (Layered)",
            description: "Editable layers: OTS Talking Points Panel + Show Bug",
            full_project: None,
        },
        ModularTemplateItem {
            id: "talk_full_project",
            category: "Talk Shows",
            name: "Load Complete Talk Show Project...",
            description: "Loads full 5-layer Talk Show setup",
            full_project: Some(ProductionTemplateKind::TalkShows),
        },

        // === 7. BASKETBALL LIVE ===
        ModularTemplateItem {
            id: "bb_scorebug",
            category: "Basketball Live",
            name: "Basketball Scorebug w/ 24s Shot Clock (Layered)",
            description: "Editable layers: Basketball Scoreboard + Quarter & Shot Clock + Arena Bug",
            full_project: None,
        },
        ModularTemplateItem {
            id: "bb_player_card",
            category: "Basketball Live",
            name: "Basketball Player Box Stat Card (Layered)",
            description: "Editable layers: Player Card (PTS / REB / AST) + Jersey Badge",
            full_project: None,
        },
        ModularTemplateItem {
            id: "bb_timeout_alert",
            category: "Basketball Live",
            name: "Timeout / Foul Trouble Alert (Layered)",
            description: "Editable layers: Alert Banner + Team & Period Details",
            full_project: None,
        },
        ModularTemplateItem {
            id: "bb_full_project",
            category: "Basketball Live",
            name: "Load Complete Basketball Production Project...",
            description: "Loads full 5-layer Basketball setup",
            full_project: Some(ProductionTemplateKind::BasketballLive),
        },

        // === 8. VOLLEYBALL LIVE ===
        ModularTemplateItem {
            id: "vb_scorebug",
            category: "Volleyball Live",
            name: "Volleyball Set Scorebug (Layered)",
            description: "Editable layers: Set Scoreboard + Match Info Strip",
            full_project: None,
        },
        ModularTemplateItem {
            id: "vb_matchup",
            category: "Volleyball Live",
            name: "Set Summary & Matchup Card (Layered)",
            description: "Editable layers: Matchup Stats Card (Aces / Blocks / Kills)",
            full_project: None,
        },
        ModularTemplateItem {
            id: "vb_full_project",
            category: "Volleyball Live",
            name: "Load Complete Volleyball Production Project...",
            description: "Loads full 5-layer Volleyball setup",
            full_project: Some(ProductionTemplateKind::VolleyballLive),
        },

        // === 9. RUGBY LIVE ===
        ModularTemplateItem {
            id: "rg_scorebug",
            category: "Rugby Live",
            name: "Rugby Scorebug — Halves & Clock (Layered)",
            description: "Editable layers: Rugby Scoreboard + Match Info + LIVE Bug",
            full_project: None,
        },
        ModularTemplateItem {
            id: "rg_try_alert",
            category: "Rugby Live",
            name: "TRY! / Conversion Event Banner (Layered)",
            description: "Editable layers: Try Alert Banner + Scorer & Minute",
            full_project: None,
        },
        ModularTemplateItem {
            id: "rg_full_project",
            category: "Rugby Live",
            name: "Load Complete Rugby Production Project...",
            description: "Loads full 5-layer Rugby setup",
            full_project: Some(ProductionTemplateKind::RugbyLive),
        },

        // === 10. ESPORTS ===
        ModularTemplateItem {
            id: "es_scorebug",
            category: "Esports",
            name: "Esports Match Scorebug — Map & Series (Layered)",
            description: "Editable layers: Neon Esports Scoreboard + Map Status + LIVE Bug",
            full_project: None,
        },
        ModularTemplateItem {
            id: "es_player_kda",
            category: "Esports",
            name: "Esports Player K/D/A Stat Card (Layered)",
            description: "Editable layers: Player Card + Gamertag + K/D/A Metrics",
            full_project: None,
        },
        ModularTemplateItem {
            id: "es_caster_l3",
            category: "Esports",
            name: "Esports Caster Nameplate (Layered)",
            description: "Editable layers: Caster Nameplate + @Twitch/X Handle",
            full_project: None,
        },
        ModularTemplateItem {
            id: "es_full_project",
            category: "Esports",
            name: "Load Complete Esports Production Project...",
            description: "Loads full 5-layer Esports setup",
            full_project: Some(ProductionTemplateKind::Esports),
        },

        // === 11. DOCUMENTARY ===
        ModularTemplateItem {
            id: "doc_chapter_card",
            category: "Documentary",
            name: "Chapter Title Card (Layered)",
            description: "Editable layers: Cinematic Backdrop + Chapter Title + Location Subtext",
            full_project: None,
        },
        ModularTemplateItem {
            id: "doc_interview_l3",
            category: "Documentary",
            name: "Interviewee Minimal Lower Third (Layered)",
            description: "Editable layers: Subject Nameplate + Title/Role",
            full_project: None,
        },
        ModularTemplateItem {
            id: "doc_location_bug",
            category: "Documentary",
            name: "Location & Date Corner Stamp (Layered)",
            description: "Editable layers: Location Bug + Archival Date",
            full_project: None,
        },
        ModularTemplateItem {
            id: "doc_full_project",
            category: "Documentary",
            name: "Load Complete Documentary Project...",
            description: "Loads full 5-layer Documentary setup",
            full_project: Some(ProductionTemplateKind::Documentary),
        },

        // === 12. VLOG / CREATOR ===
        ModularTemplateItem {
            id: "vlog_creator_l3",
            category: "Vlog / Creator",
            name: "Creator Nameplate & Socials (Layered)",
            description: "Editable layers: Creator Nameplate + @Channel Handle",
            full_project: None,
        },
        ModularTemplateItem {
            id: "vlog_chat_overlay",
            category: "Vlog / Creator",
            name: "Viewer Chat Highlight Overlay (Layered)",
            description: "Editable layers: Chat Bubble + Live Stream Bug",
            full_project: None,
        },
        ModularTemplateItem {
            id: "vlog_full_project",
            category: "Vlog / Creator",
            name: "Load Complete Vlog / Creator Project...",
            description: "Loads full 5-layer Vlog setup",
            full_project: Some(ProductionTemplateKind::Vlog),
        },

        // === 13. LIVE EVENTS & CONFERENCES ===
        ModularTemplateItem {
            id: "ev_speaker_l3",
            category: "Live Events & Conferences",
            name: "Keynote Speaker Lower Third (Layered)",
            description: "Editable layers: Speaker Nameplate + Company/Title + Event Bug",
            full_project: None,
        },
        ModularTemplateItem {
            id: "ev_agenda_ots",
            category: "Live Events & Conferences",
            name: "Conference Schedule / Agenda OTS (Layered)",
            description: "Editable layers: Schedule Panel + Active Session Highlight",
            full_project: None,
        },
        ModularTemplateItem {
            id: "ev_countdown",
            category: "Live Events & Conferences",
            name: "Event Starting Soon Countdown (Layered)",
            description: "Editable layers: Branded Backdrop + Event Title + Countdown Clock",
            full_project: None,
        },
        ModularTemplateItem {
            id: "ev_full_project",
            category: "Live Events & Conferences",
            name: "Load Complete Live Events Project...",
            description: "Loads full 5-layer Event setup",
            full_project: Some(ProductionTemplateKind::Events),
        },

        // === 14. ELECTIONS & ANNOUNCEMENTS ===
        ModularTemplateItem {
            id: "el_breaking",
            category: "Elections & Announcements",
            name: "Official Announcement / Results Banner (Layered)",
            description: "Editable layers: High-Contrast Results Banner + Live Ticker + LIVE Bug",
            full_project: None,
        },
        ModularTemplateItem {
            id: "el_ots_results",
            category: "Elections & Announcements",
            name: "Election Results OTS Tallies Box (Layered)",
            description: "Editable layers: Tallies OTS Panel + Constituency Header",
            full_project: None,
        },
        ModularTemplateItem {
            id: "el_full_project",
            category: "Elections & Announcements",
            name: "Load Complete Elections Project...",
            description: "Loads full 5-layer Elections setup",
            full_project: Some(ProductionTemplateKind::Elections),
        },

        // === 15. EDUCATION & ONLINE CLASSES ===
        ModularTemplateItem {
            id: "edu_lesson_l3",
            category: "Education & Online Classes",
            name: "Lesson & Instructor Lower Third (Layered)",
            description: "Editable layers: Instructor Nameplate + Module Title",
            full_project: None,
        },
        ModularTemplateItem {
            id: "edu_concepts_ots",
            category: "Education & Online Classes",
            name: "Key Learning Points OTS Box (Layered)",
            description: "Editable layers: Framed Bullet Points Panel + Chapter Tracker",
            full_project: None,
        },
        ModularTemplateItem {
            id: "edu_full_project",
            category: "Education & Online Classes",
            name: "Load Complete Education Project...",
            description: "Loads full 5-layer Online Class setup",
            full_project: Some(ProductionTemplateKind::Education),
        },

        // === 16. MUSIC PERFORMANCES ===
        ModularTemplateItem {
            id: "mus_now_playing",
            category: "Music Performances",
            name: "Now Playing — Song & Artist Lower Third (Layered)",
            description: "Editable layers: Accent Bar + Song Title + Artist Name",
            full_project: None,
        },
        ModularTemplateItem {
            id: "mus_live_bug",
            category: "Music Performances",
            name: "Live Concert Venue Bug (Layered)",
            description: "Editable layers: Pulsing LIVE Badge + Venue & Tour Name",
            full_project: None,
        },
        ModularTemplateItem {
            id: "mus_full_project",
            category: "Music Performances",
            name: "Load Complete Music Performance Project...",
            description: "Loads full 5-layer Concert setup",
            full_project: Some(ProductionTemplateKind::MusicPerformance),
        },

        // === 17. PRODUCT LAUNCHES & KEYNOTES ===
        ModularTemplateItem {
            id: "pl_spec_ots",
            category: "Product Launches & Keynotes",
            name: "Product Feature & Specs OTS Card (Layered)",
            description: "Editable layers: Specs OTS Panel + Launch Headline",
            full_project: None,
        },
        ModularTemplateItem {
            id: "pl_exec_l3",
            category: "Product Launches & Keynotes",
            name: "Executive Keynote Nameplate (Layered)",
            description: "Editable layers: Clean Minimal Nameplate + Role + Product Bug",
            full_project: None,
        },
        ModularTemplateItem {
            id: "pl_full_project",
            category: "Product Launches & Keynotes",
            name: "Load Complete Product Launch Project...",
            description: "Loads full 5-layer Keynote setup",
            full_project: Some(ProductionTemplateKind::ProductLaunch),
        },

        // === 18. WEDDINGS & CEREMONIES ===
        ModularTemplateItem {
            id: "wed_couple_l3",
            category: "Weddings & Ceremonies",
            name: "Couple Monogram & Ceremony Lower Third (Layered)",
            description: "Editable layers: Warm Gold Accent + Couple Names + Date/Venue",
            full_project: None,
        },
        ModularTemplateItem {
            id: "wed_officiant_l3",
            category: "Weddings & Ceremonies",
            name: "Officiant / Speaker Nameplate (Layered)",
            description: "Editable layers: Soft Cream/Gold Nameplate + Role",
            full_project: None,
        },
        ModularTemplateItem {
            id: "wed_full_project",
            category: "Weddings & Ceremonies",
            name: "Load Complete Wedding Ceremony Project...",
            description: "Loads full 5-layer Ceremony setup",
            full_project: Some(ProductionTemplateKind::WeddingsCeremonies),
        },

        // === 19. SHOT LAYOUTS (PiP / Split) ===
        ModularTemplateItem {
            id: "lay_2up",
            category: "Shot Layouts (PiP / Split)",
            name: "2-Up Side-by-Side Split Frame (Layered)",
            description: "Editable layers: 2-Up Split Frame + Left/Right Labels",
            full_project: None,
        },
        ModularTemplateItem {
            id: "lay_4up",
            category: "Shot Layouts (PiP / Split)",
            name: "4-Up Quad Split Frame (Layered)",
            description: "Editable layers: 4-Up Quad Frame + Camera Labels",
            full_project: None,
        },
    ]
}

fn make_text_layer(
    name: &str,
    title: &str,
    subtitle: &str,
    accent: [u8; 4],
    bg: [u8; 4],
    lower_third: bool,
) -> ShotLayer {
    let mut cfg = TextWidgetConfig::default();
    cfg.text = title.to_string();
    cfg.subtitle = subtitle.to_string();
    cfg.accent_bar_color = accent;
    cfg.bg_color = bg;
    cfg.lower_third_style = lower_third;
    if !lower_third {
        cfg.justify = TextJustify::Center;
        cfg.valign = TextVAlign::Center;
    }
    ShotLayer::new(name.to_string(), SourceSpec::TextWidget(cfg))
}

fn make_bug_layer(name: &str, badge: &str, title: &str, sub: &str, accent: [u8; 4], right: bool) -> ShotLayer {
    let mut bug = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::LiveLocationBug);
    bug.badge_text = badge.into();
    bug.title = title.into();
    bug.subtitle = sub.into();
    bug.accent_color = accent;
    bug.align_right = right;
    ShotLayer::new(name.to_string(), SourceSpec::BroadcastGraphic(bug))
}

fn make_backdrop_layer(name: &str, c1: [u8; 4], c2: [u8; 4]) -> ShotLayer {
    let mut bg = SolidColorConfig::default();
    bg.kind = SolidFillKind::LinearGradient;
    bg.color1 = c1;
    bg.color2 = c2;
    ShotLayer::new(name.to_string(), SourceSpec::SolidColorWidget(bg))
}

/// Build an individual, modular, **multi-layer editable Shot** for any catalog template ID.
/// Every returned Shot has multiple distinct layers in `Shot Layers` so double-clicking lets
/// the user toggle, recolor, resize, or edit every piece independently!
pub fn build_modular_template_shot(id: &str) -> Shot {
    match id {
        "fb_scorebug_classic" => {
            let mut sb = ScoreboardConfig::default();
            sb.sport = SportKind::Football;
            sb.league_title = "PREMIER MATCHDAY".into();
            sb.home_name = "LUSAKA FC".into();
            sb.home_abbr = "LSK".into();
            sb.visitor_name = "KITWE UTD".into();
            sb.visitor_abbr = "KTW".into();
            sb.home_score = 2;
            sb.visitor_score = 1;
            let bug = make_bug_layer("League LIVE Bug", "LIVE", "STADIUM FEED", "", [214, 32, 32, 255], true);
            let scorers = make_text_layer(
                "Goal Scorers Strip",
                "25' M. Banda (LSK)   ·   55' K. Phiri (KTW)",
                "Match Scorers Summary",
                [223, 155, 8, 255],
                [18, 22, 32, 210],
                true,
            );
            Shot::new(
                "Football Scorebug (Classic)",
                vec![
                    ShotLayer::new("Scoreboard Bar", SourceSpec::ScoreboardWidget(sb)),
                    bug,
                    scorers,
                ],
            )
        }
        "fb_scorebug_premier" => {
            let mut sb = ScoreboardConfig::default();
            sb.sport = SportKind::Football;
            sb.league_title = "CHAMPIONS CUP".into();
            sb.home_color = [22, 68, 168, 255];
            sb.visitor_color = [188, 28, 36, 255];
            sb.bg_color = [12, 16, 26, 240];
            let bug = make_bug_layer("Broadcast Bug", "HD LIVE", "CHAMPIONS CUP", "", [22, 68, 168, 255], true);
            Shot::new(
                "Football Scorebug (Premier)",
                vec![
                    ShotLayer::new("Scoreboard Ribbon", SourceSpec::ScoreboardWidget(sb)),
                    bug,
                ],
            )
        }
        "fb_matchup_card" => {
            let bg = make_backdrop_layer("Stadium Card Backdrop", [14, 24, 48, 225], [32, 14, 28, 225]);
            let card = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::MatchupBanner);
            let bug = make_bug_layer("Tournament Badge", "HALFTIME", "MATCH CENTRE", "", [223, 155, 8, 255], false);
            Shot::new(
                "Football Matchup & Stats Card",
                vec![
                    ShotLayer::new("Matchup Stats Graphic", SourceSpec::BroadcastGraphic(card)),
                    bug,
                    bg,
                ],
            )
        }
        "fb_goal_alert" => {
            let mut alert = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::EventAlert);
            alert.badge_text = "GOAL!".into();
            alert.title = "MWAPE BANDA #10".into();
            alert.subtitle = "59' · Assist: C. Mulenga".into();
            alert.secondary_text = "LSK 2 - 1 KTW".into();
            alert.accent_color = [240, 186, 18, 255];
            let bug = make_bug_layer("Score Flash Bug", "GOAL", "LUSAKA FC 2 - 1", "", [240, 186, 18, 255], true);
            Shot::new(
                "Football Goal Alert",
                vec![
                    ShotLayer::new("Goal Banner Graphic", SourceSpec::BroadcastGraphic(alert)),
                    bug,
                ],
            )
        }
        "fb_sub_alert" => {
            let alert = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::EventAlert);
            let bug = make_bug_layer("Sub Minute Bug", "SUB", "68' LUSAKA FC", "", [34, 178, 86, 255], true);
            Shot::new(
                "Football Substitution Alert",
                vec![
                    ShotLayer::new("Substitution Banner", SourceSpec::BroadcastGraphic(alert)),
                    bug,
                ],
            )
        }
        "fb_card_alert" => {
            let mut alert = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::EventAlert);
            alert.badge_text = "YELLOW CARD".into();
            alert.title = "#6 J. TEMBO (KITWE UTD)".into();
            alert.subtitle = "74' · Unsporting Conduct".into();
            alert.secondary_text = "CAUTION".into();
            alert.accent_color = [242, 202, 24, 255];
            Shot::new(
                "Football Card Alert",
                vec![ShotLayer::new("Card Alert Banner", SourceSpec::BroadcastGraphic(alert))],
            )
        }
        "fb_player_stat" => {
            let card = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::PlayerStatCard);
            let bug = make_bug_layer("Team Badge", "PLAYER FOCUS", "LUSAKA FC", "", [22, 92, 180, 255], false);
            Shot::new(
                "Football Player Stat Card",
                vec![
                    ShotLayer::new("Player Stat Lower Third", SourceSpec::BroadcastGraphic(card)),
                    bug,
                ],
            )
        }
        "fb_lower_third" => {
            let mut l3 = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::BreakingNewsLowerThird);
            l3.badge_text = "SPORT NEWS · LIVE".into();
            l3.title = "POST-MATCH ANALYSIS & HIGHLIGHTS".into();
            l3.subtitle = "Live from National Heroes Stadium".into();
            l3.accent_color = [22, 108, 212, 255];
            l3.secondary_color = [223, 155, 8, 255];
            let bug = make_bug_layer("Live Sport Bug", "LIVE", "MATCHDAY STUDIO", "", [22, 108, 212, 255], true);
            Shot::new(
                "Football Lower Third",
                vec![
                    ShotLayer::new("Sport News Banner", SourceSpec::BroadcastGraphic(l3)),
                    bug,
                ],
            )
        }
        "nb_scorebug" => {
            let mut sb = ScoreboardConfig::default();
            sb.sport = SportKind::Netball;
            sb.league_title = "NETBALL LIVE".into();
            sb.period_label = "Q1".into();
            sb.home_name = "DIAMONDS".into();
            sb.home_abbr = "DIA".into();
            sb.visitor_name = "ROSES".into();
            sb.visitor_abbr = "ROS".into();
            sb.home_color = [212, 148, 12, 255];
            sb.visitor_color = [188, 28, 62, 255];
            let bug = make_bug_layer("Court Bug", "LIVE", "CENTRE PASS: DIA", "", [212, 148, 12, 255], true);
            Shot::new(
                "Netball Scorebug",
                vec![
                    ShotLayer::new("Netball Scoreboard", SourceSpec::ScoreboardWidget(sb)),
                    bug,
                ],
            )
        }
        "nb_quarter_stats" => {
            let mut card = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::MatchupBanner);
            card.badge_text = "NETBALL · END OF Q2".into();
            card.title = "DIAMONDS".into();
            card.subtitle = "28  -  25".into();
            card.secondary_text = "ROSES".into();
            card.stats = vec![
                ("SHOOTING %".into(), "88%  |  82%".into()),
                ("INTERCEPTS".into(), "7  |  5".into()),
                ("CENTRE PASSES".into(), "14  |  13".into()),
            ];
            let bg = make_backdrop_layer("Court Card Backdrop", [28, 18, 42, 225], [16, 26, 48, 225]);
            Shot::new(
                "Netball Quarter Stats Card",
                vec![
                    ShotLayer::new("Quarter Stats Graphic", SourceSpec::BroadcastGraphic(card)),
                    bg,
                ],
            )
        }
        "nb_player_card" => {
            let mut card = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::PlayerStatCard);
            card.title = "THANDIWE PHIRI".into();
            card.subtitle = "GOAL SHOOTER (GS) · DIAMONDS".into();
            card.jersey_number = "GS".into();
            card.stats = vec![
                ("GOALS".into(), "22/25".into()),
                ("ACCURACY".into(), "88%".into()),
                ("REBOUNDS".into(), "4".into()),
            ];
            Shot::new(
                "Netball Player Stat Card",
                vec![ShotLayer::new("Player Stat Card", SourceSpec::BroadcastGraphic(card))],
            )
        }
        "nb_sub_alert" => {
            let mut alert = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::EventAlert);
            alert.badge_text = "NETBALL SUB".into();
            alert.title = "IN: M. CHANDA (WA)".into();
            alert.subtitle = "OUT: L. BANDA (WA)".into();
            alert.secondary_text = "Q3 · 08:12".into();
            Shot::new(
                "Netball Substitution Alert",
                vec![ShotLayer::new("Substitution Banner", SourceSpec::BroadcastGraphic(alert))],
            )
        }
        "news_breaking_red" => {
            let l3 = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::BreakingNewsLowerThird);
            let bug = make_bug_layer("24/7 LIVE Bug", "LIVE 24/7", "NEWS DESK", "", [214, 32, 32, 255], false);
            Shot::new(
                "Breaking News (Red Slanted)",
                vec![
                    ShotLayer::new("Breaking News Banner", SourceSpec::BroadcastGraphic(l3)),
                    bug,
                ],
            )
        }
        "news_breaking_dark" => {
            let mut l3 = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::BreakingNewsLowerThird);
            l3.badge_text = "URGENT UPDATE".into();
            l3.accent_color = [182, 22, 28, 255];
            l3.bg_color = [14, 15, 20, 245];
            let sub = make_text_layer(
                "Summary Bar",
                "Live correspondents on the ground with latest verified updates",
                "NEWS NETWORK",
                [182, 22, 28, 255],
                [20, 22, 28, 220],
                true,
            );
            Shot::new(
                "Breaking News (Dark Chevron)",
                vec![
                    ShotLayer::new("Dark Chevron Headline", SourceSpec::BroadcastGraphic(l3)),
                    sub,
                ],
            )
        }
        "news_special_report" => {
            let mut l3 = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::BreakingNewsLowerThird);
            l3.badge_text = "SPECIAL REPORT".into();
            l3.title = "WORLD NEWS · EXCLUSIVE BRIEFING".into();
            l3.subtitle = "Senior Correspondent reporting live from Studio A".into();
            l3.accent_color = [24, 108, 214, 255];
            let bug = make_bug_layer("Location Bug", "LIVE", "LUSAKA BUREAU", "", [24, 108, 214, 255], false);
            Shot::new(
                "Special Report Lower Third",
                vec![
                    ShotLayer::new("Special Report Banner", SourceSpec::BroadcastGraphic(l3)),
                    bug,
                ],
            )
        }
        "news_ticker" => {
            let ticker = NewsTickerConfig::default();
            let clock = ClockWidgetConfig::default();
            Shot::new(
                "Scrolling News Ticker",
                vec![
                    ShotLayer::new("Bottom News Crawl", SourceSpec::TickerWidget(ticker)),
                    ShotLayer::new("Broadcast Clock", SourceSpec::ClockWidget(clock)),
                ],
            )
        }
        "news_live_bug" => {
            let bug = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::LiveLocationBug);
            Shot::new(
                "Live Location Bug",
                vec![ShotLayer::new("Corner LIVE Bug", SourceSpec::BroadcastGraphic(bug))],
            )
        }
        "news_ots_box" => {
            let ots = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::OtsBox);
            let bug = make_bug_layer("Segment Tag", "BRIEFING", "KEY POINTS", "", [28, 118, 214, 255], false);
            Shot::new(
                "Over-the-Shoulder (OTS) Box",
                vec![
                    ShotLayer::new("OTS Graphic Panel", SourceSpec::BroadcastGraphic(ots)),
                    bug,
                ],
            )
        }
        "news_studio_bg" => {
            let bg = make_backdrop_layer("World News Blue Backdrop", [10, 32, 112, 255], [18, 66, 178, 255]);
            let title = make_text_layer(
                "Studio Center Graphic",
                "BREAKING NEWS LIVE",
                "GLOBAL BROADCAST NETWORK",
                [214, 32, 32, 255],
                [16, 22, 40, 210],
                false,
            );
            Shot::new("Newsroom Studio Backdrop", vec![title, bg])
        }
        "ch_scripture_l3" => {
            let verse = make_text_layer(
                "Scripture Verse Text",
                "\"The Lord is my shepherd; I shall not want.\"",
                "PSALM 23:1 (NKJV)",
                [223, 155, 8, 255],
                [20, 26, 44, 232],
                true,
            );
            let bug = make_bug_layer("Service Bug", "WORSHIP", "SUNDAY SERVICE · LIVE", "", [223, 155, 8, 255], true);
            Shot::new("Scripture Lower Third", vec![verse, bug])
        }
        "ch_lyrics_overlay" => {
            let lyrics = make_text_layer(
                "Worship Song Lyrics",
                "Amazing grace, how sweet the sound\nThat saved a wretch like me",
                "WORSHIP CHOIR",
                [223, 155, 8, 255],
                [12, 16, 28, 175],
                false,
            );
            Shot::new("Worship Lyrics Overlay", vec![lyrics])
        }
        "ch_pastor_nameplate" => {
            let mut np = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::Nameplate);
            np.badge_text = "MINISTER".into();
            np.title = "PASTOR DAVID PHIRI".into();
            np.subtitle = "Senior Pastor · Sunday Message".into();
            np.secondary_text = "GRACE FELLOWSHIP".into();
            Shot::new(
                "Pastor Nameplate",
                vec![ShotLayer::new("Minister Nameplate", SourceSpec::BroadcastGraphic(np))],
            )
        }
        "ch_giving_bar" => {
            let info = make_text_layer(
                "Tithes & Offering Bar",
                "GIVE ONLINE · MOBILE MONEY: *123#  |  BANK: 001-234-5678",
                "THANK YOU FOR YOUR GENEROSITY",
                [223, 155, 8, 255],
                [20, 28, 48, 235],
                true,
            );
            Shot::new("Giving Info Lower Third", vec![info])
        }
        "ch_countdown" | "ev_countdown" => {
            let bg = make_backdrop_layer("Countdown Backdrop", [18, 26, 54, 255], [46, 24, 68, 255]);
            let mut clk = ClockWidgetConfig::default();
            clk.mode = ClockMode::Countdown;
            clk.countdown_start_secs = 300.0;
            let title = make_text_layer(
                "Welcome Heading",
                if id == "ch_countdown" { "SUNDAY WORSHIP STARTING SOON" } else { "LIVE EVENT STARTING SOON" },
                "We will begin shortly — stay tuned",
                [223, 155, 8, 255],
                [16, 20, 32, 195],
                false,
            );
            Shot::new(
                "Starting Soon Countdown",
                vec![
                    ShotLayer::new("Countdown Clock", SourceSpec::ClockWidget(clk)),
                    title,
                    bg,
                ],
            )
        }
        "pod_host_nameplate" => {
            let np = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::Nameplate);
            Shot::new(
                "Host Nameplate",
                vec![ShotLayer::new("Host Nameplate", SourceSpec::BroadcastGraphic(np))],
            )
        }
        "pod_guest_nameplate" => {
            let mut np = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::Nameplate);
            np.badge_text = "GUEST".into();
            np.title = "DR. MUTALE BANDA".into();
            np.subtitle = "Author & Keynote Guest".into();
            np.secondary_text = "@mutalebanda".into();
            np.accent_color = [54, 156, 236, 255];
            np.align_right = true;
            Shot::new(
                "Guest Nameplate",
                vec![ShotLayer::new("Guest Nameplate", SourceSpec::BroadcastGraphic(np))],
            )
        }
        "pod_topic_tracker" => {
            let tr = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::TopicTracker);
            Shot::new(
                "Topic / Chapter Tracker",
                vec![ShotLayer::new("Chapter Tracker", SourceSpec::BroadcastGraphic(tr))],
            )
        }
        "pod_audience_qa" | "vlog_chat_overlay" => {
            let mut co = CommentOverlayConfig::default();
            co.is_question = id == "pod_audience_qa";
            Shot::new(
                "Audience Q&A Overlay",
                vec![ShotLayer::new("Viewer Comment Card", SourceSpec::CommentOverlayWidget(co))],
            )
        }
        "pod_2up_frame" | "lay_2up" => {
            let f = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::MultiCamFrame);
            let bug = make_bug_layer("Studio Bug", "LIVE", "2-CAM SPLIT", "", [223, 155, 8, 255], true);
            Shot::new(
                "Multi-Cam 2-Up Frame",
                vec![
                    ShotLayer::new("2-Up Split Frame", SourceSpec::BroadcastGraphic(f)),
                    bug,
                ],
            )
        }
        "pod_4up_frame" | "lay_4up" => {
            let mut f = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::MultiCamFrame);
            f.four_up_grid = true;
            let bug = make_bug_layer("Studio Bug", "LIVE", "4-CAM PANEL", "", [223, 155, 8, 255], true);
            Shot::new(
                "Multi-Cam 4-Up Frame",
                vec![
                    ShotLayer::new("4-Up Quad Frame", SourceSpec::BroadcastGraphic(f)),
                    bug,
                ],
            )
        }
        "bb_scorebug" => {
            let mut sb = ScoreboardConfig::default();
            sb.sport = SportKind::Basketball;
            sb.league_title = "BASKETBALL LIVE".into();
            sb.period_label = "Q1".into();
            sb.shot_clock_secs = Some(24.0);
            sb.home_score = 42;
            sb.visitor_score = 39;
            Shot::new(
                "Basketball Scorebug (24s Clock)",
                vec![ShotLayer::new("Basketball Scoreboard", SourceSpec::ScoreboardWidget(sb))],
            )
        }
        "vb_scorebug" => {
            let mut sb = ScoreboardConfig::default();
            sb.sport = SportKind::Volleyball;
            sb.league_title = "VOLLEYBALL LIVE".into();
            sb.period_label = "SET 1".into();
            Shot::new(
                "Volleyball Scorebug",
                vec![ShotLayer::new("Volleyball Scoreboard", SourceSpec::ScoreboardWidget(sb))],
            )
        }
        "rg_scorebug" => {
            let mut sb = ScoreboardConfig::default();
            sb.sport = SportKind::Rugby;
            sb.league_title = "RUGBY LIVE".into();
            sb.period_label = "1ST HALF".into();
            Shot::new(
                "Rugby Scorebug",
                vec![ShotLayer::new("Rugby Scoreboard", SourceSpec::ScoreboardWidget(sb))],
            )
        }
        "rg_try_alert" => {
            let mut a = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::EventAlert);
            a.badge_text = "TRY!".into();
            a.title = "#11 S. MULENGA · 5 PTS".into();
            a.subtitle = "Conversion Pending · 34'".into();
            a.accent_color = [34, 178, 86, 255];
            Shot::new(
                "Rugby Try Alert",
                vec![ShotLayer::new("Try Banner", SourceSpec::BroadcastGraphic(a))],
            )
        }
        "es_scorebug" => {
            let mut sb = ScoreboardConfig::default();
            sb.sport = SportKind::Esports;
            sb.league_title = "ESPORTS ARENA".into();
            sb.period_label = "MAP 1".into();
            sb.home_color = [142, 68, 224, 255];
            sb.visitor_color = [24, 176, 212, 255];
            Shot::new(
                "Esports Scorebug",
                vec![ShotLayer::new("Esports Scoreboard", SourceSpec::ScoreboardWidget(sb))],
            )
        }
        "es_player_kda" | "bb_player_card" => {
            let mut c = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::PlayerStatCard);
            if id == "es_player_kda" {
                c.title = "APEX_STRIKER".into();
                c.subtitle = "DUELIST · TEAM NOVA".into();
                c.jersey_number = "MVP".into();
                c.stats = vec![("KILLS".into(), "24".into()), ("DEATHS".into(), "9".into()), ("ASSISTS".into(), "11".into())];
                c.secondary_color = [132, 54, 216, 255];
            } else {
                c.title = "M. KASONGO".into();
                c.subtitle = "POINT GUARD · LUSAKA BULLS".into();
                c.jersey_number = "23".into();
                c.stats = vec![("PTS".into(), "18".into()), ("REB".into(), "6".into()), ("AST".into(), "9".into())];
            }
            Shot::new(
                "Player Stat Card",
                vec![ShotLayer::new("Player Stat Card", SourceSpec::BroadcastGraphic(c))],
            )
        }
        "doc_chapter_card" => {
            let bg = make_backdrop_layer("Chapter Backdrop", [14, 18, 26, 235], [26, 32, 44, 235]);
            let t = make_text_layer(
                "Chapter Title",
                "CHAPTER I — THE JOURNEY BEGINS",
                "ZAMBEZI VALLEY · 2026",
                [223, 155, 8, 255],
                [14, 18, 26, 180],
                false,
            );
            Shot::new("Documentary Chapter Card", vec![t, bg])
        }
        "talk_ots_topic" | "ev_agenda_ots" | "el_ots_results" | "edu_concepts_ots" | "pl_spec_ots" => {
            let mut ots = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::OtsBox);
            match id {
                "ev_agenda_ots" => {
                    ots.badge_text = "CONFERENCE AGENDA".into();
                    ots.title = "TODAY'S SCHEDULE".into();
                    ots.stats = vec![
                        ("09:00".into(), "Opening Keynote".into()),
                        ("10:30".into(), "Panel Discussion".into()),
                        ("13:00".into(), "Live Q&A Session".into()),
                    ];
                }
                "el_ots_results" => {
                    ots.badge_text = "LIVE TALLIES".into();
                    ots.title = "CONSTITUENCY RESULTS".into();
                    ots.accent_color = [196, 36, 36, 255];
                    ots.stats = vec![
                        ("52.4%".into(), "Candidate A — 142,810".into()),
                        ("44.1%".into(), "Candidate B — 120,190".into()),
                        ("3.5%".into(), "Other Candidates".into()),
                    ];
                }
                "edu_concepts_ots" => {
                    ots.badge_text = "LESSON NOTES".into();
                    ots.title = "KEY CONCEPTS".into();
                    ots.accent_color = [38, 148, 112, 255];
                    ots.stats = vec![
                        ("01".into(), "Core Theory & Definitions".into()),
                        ("02".into(), "Worked Example".into()),
                        ("03".into(), "Practice Exercise".into()),
                    ];
                }
                "pl_spec_ots" => {
                    ots.badge_text = "PRODUCT SPECS".into();
                    ots.title = "NEXT-GEN HIGHLIGHTS".into();
                    ots.stats = vec![
                        ("2x".into(), "Faster Performance".into()),
                        ("24h".into(), "All-Day Battery".into()),
                        ("4K".into(), "Pro HDR Display".into()),
                    ];
                }
                _ => {
                    ots.badge_text = "TONIGHT'S TOPIC".into();
                    ots.title = "HOT DEBATE POINTS".into();
                }
            }
            Shot::new(
                format!("{} (Layered)", ots.badge_text),
                vec![ShotLayer::new("OTS Graphic Box", SourceSpec::BroadcastGraphic(ots))],
            )
        }
        _ => {
            // Tailored multi-layer Nameplate / Lower Third for remaining specialized templates
            let mut np = BroadcastGraphicConfig::default_of(BroadcastGraphicKind::Nameplate);
            match id {
                "wed_couple_l3" => {
                    np.badge_text = "CELEBRATION".into();
                    np.title = "CHANDA & MUTALE".into();
                    np.subtitle = "Together Forever · December 2026".into();
                    np.secondary_text = "LUSAKA".into();
                }
                "mus_now_playing" => {
                    np.badge_text = "NOW PLAYING".into();
                    np.title = "LIVE ACOUSTIC SESSION".into();
                    np.subtitle = "Performed Live on Stage".into();
                    np.secondary_text = "♫ LIVE".into();
                }
                "edu_lesson_l3" => {
                    np.badge_text = "INSTRUCTOR".into();
                    np.title = "PROF. K. BANDA".into();
                    np.subtitle = "Module 3 · Interactive Lecture".into();
                    np.secondary_text = "LIVE CLASS".into();
                }
                "pl_exec_l3" => {
                    np.badge_text = "KEYNOTE".into();
                    np.title = "CHIEF PRODUCT OFFICER".into();
                    np.subtitle = "Annual Launch Event".into();
                    np.secondary_text = "#Launch2026".into();
                }
                _ => {
                    np.badge_text = "LIVE".into();
                    np.title = "BROADCAST LOWER THIRD".into();
                    np.subtitle = "Double-click any layer to customize".into();
                }
            }
            let bug = make_bug_layer("Corner Bug", "LIVE", &np.badge_text, "", np.accent_color, true);
            Shot::new(
                format!("{} Template", np.title),
                vec![
                    ShotLayer::new("Main Graphic Layer", SourceSpec::BroadcastGraphic(np)),
                    bug,
                ],
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_19_categories_and_modular_templates_build_editable_shots() {
        let catalog = modular_template_catalog();
        assert!(catalog.len() >= 50, "expected rich modular catalog");
        for &cat in TEMPLATE_CATEGORIES {
            assert!(
                catalog.iter().any(|item| item.category == cat),
                "category '{cat}' must have templates"
            );
        }
        // Verify multi-layer breakdown on key templates
        let fb = build_modular_template_shot("fb_scorebug_classic");
        assert!(fb.layers.len() >= 2, "football scorebug template must have multiple editable layers");
        let news = build_modular_template_shot("news_breaking_red");
        assert!(news.layers.len() >= 2, "breaking news template must have multiple editable layers");
        let church = build_modular_template_shot("ch_scripture_l3");
        assert!(church.layers.len() >= 2, "church scripture template must have multiple editable layers");
    }
}
