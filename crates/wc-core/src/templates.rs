use crate::model::*;
use crate::presets::blank_project_document;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProductionTemplateKind {
    Blank,
    FootballLive,
    NetballLive,
    NewsBroadcast,
    Documentary,
    Vlog,
    Events,
    BasketballLive,
    VolleyballLive,
    RugbyLive,
    Esports,
    ChurchWorship,
    InterviewsPodcast,
    Elections,
    Education,
    MusicPerformance,
    ProductLaunch,
    WeddingsCeremonies,
    TalkShows,
}

impl ProductionTemplateKind {
    pub fn all() -> &'static [Self] {
        &[
            Self::FootballLive,
            Self::NetballLive,
            Self::NewsBroadcast,
            Self::Documentary,
            Self::Vlog,
            Self::Events,
            Self::BasketballLive,
            Self::VolleyballLive,
            Self::RugbyLive,
            Self::Esports,
            Self::ChurchWorship,
            Self::InterviewsPodcast,
            Self::Elections,
            Self::Education,
            Self::MusicPerformance,
            Self::ProductLaunch,
            Self::WeddingsCeremonies,
            Self::TalkShows,
            Self::Blank,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Blank => "Blank Project",
            Self::FootballLive => "Football Live",
            Self::NetballLive => "Netball Live",
            Self::NewsBroadcast => "News Broadcast",
            Self::Documentary => "Documentary",
            Self::Vlog => "Vlog & Creator",
            Self::Events => "Live Events & Conferences",
            Self::BasketballLive => "Basketball Live",
            Self::VolleyballLive => "Volleyball Live",
            Self::RugbyLive => "Rugby Live",
            Self::Esports => "Esports Broadcast",
            Self::ChurchWorship => "Church & Worship",
            Self::InterviewsPodcast => "Interviews & Podcasts",
            Self::Elections => "Elections & Public Announcements",
            Self::Education => "Education & Online Classes",
            Self::MusicPerformance => "Music Performance",
            Self::ProductLaunch => "Product Launch Keynote",
            Self::WeddingsCeremonies => "Weddings & Ceremonies",
            Self::TalkShows => "Talk Show Studio",
        }
    }

    pub fn category(&self) -> &'static str {
        match self {
            Self::FootballLive
            | Self::NetballLive
            | Self::BasketballLive
            | Self::VolleyballLive
            | Self::RugbyLive
            | Self::Esports => "Sports",
            Self::NewsBroadcast | Self::Elections => "News",
            Self::Documentary | Self::Vlog | Self::InterviewsPodcast | Self::TalkShows => "Studio & Media",
            Self::Events
            | Self::ChurchWorship
            | Self::Education
            | Self::MusicPerformance
            | Self::ProductLaunch
            | Self::WeddingsCeremonies => "Events",
            Self::Blank => "General",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            Self::Blank => "Clean 5-layer Wirecast workspace ready for custom sources.",
            Self::FootballLive => "Match scoreboard, home/away teams, match clock, goals, cards, substitutions & sponsor bug.",
            Self::NetballLive => "Quarter scoreboard, centre pass indicator, penalties, substitutions & 15-min countdown clock.",
            Self::NewsBroadcast => "Breaking news banner, presenter lower third, live scrolling news ticker & studio clock.",
            Self::Documentary => "Chapter title card, location stamp, interview lower third & closing credits.",
            Self::Vlog => "Main camera framing, guest PiP window, live viewer chat overlay & channel branding.",
            Self::Events => "Event welcome countdown, speaker lower third, schedule ticker & stage backdrop.",
            Self::BasketballLive => "Q1-Q4 basketball scoreboard, countdown clock, team colors & quick +1/+2/+3 scoring.",
            Self::VolleyballLive => "Set-by-set volleyball scoreboard with live point tracking & sponsor strip.",
            Self::RugbyLive => "1st/2nd half rugby scoreboard with match clock, tries/penalties & cards.",
            Self::Esports => "Esports map/round scoreboard, caster lower third & live tournament ticker.",
            Self::ChurchWorship => "Scripture/lyrics overlay, pastor lower third, service countdown & announcement bar.",
            Self::InterviewsPodcast => "Host & guest lower thirds, discussion topic banner & viewer Q&A comment overlay.",
            Self::Elections => "Live results bar, breaking announcement banner, scrolling news ticker & broadcast clock.",
            Self::Education => "Lesson title card, instructor lower third, live Q&A prompt & studio clock.",
            Self::MusicPerformance => "Now Playing track/artist lower third, venue watermark & live audience overlay.",
            Self::ProductLaunch => "Keynote countdown timer, feature callout lower third, presenter title & sponsor bug.",
            Self::WeddingsCeremonies => "Couple welcome title card, ceremony lower thirds & live guest wishes overlay.",
            Self::TalkShows => "Show bug, host & guest lower thirds, live topic ticker & audience comment card.",
        }
    }
}

fn make_lower_third(name: &str, headline: &str, subtitle: &str, accent: [u8; 4]) -> Shot {
    let mut cfg = TextWidgetConfig::default();
    cfg.text = headline.to_string();
    cfg.subtitle = subtitle.to_string();
    cfg.font_size = 34.0;
    cfg.lower_third_style = true;
    cfg.bg_color = [18, 21, 28, 228];
    cfg.accent_bar_color = accent;
    cfg.justify = TextJustify::Left;
    cfg.valign = TextVAlign::Bottom;
    let layer = ShotLayer::new(name, SourceSpec::TextWidget(cfg));
    Shot::new(name, vec![layer])
}

fn make_title_card(name: &str, title: &str, bg: [u8; 4], accent: [u8; 4]) -> Shot {
    let mut cfg = TextWidgetConfig::default();
    cfg.text = title.to_string();
    cfg.subtitle = String::new();
    cfg.font_size = 44.0;
    cfg.lower_third_style = false;
    cfg.bg_color = bg;
    cfg.accent_bar_color = accent;
    cfg.justify = TextJustify::Center;
    cfg.valign = TextVAlign::Center;
    let layer = ShotLayer::new(name, SourceSpec::TextWidget(cfg));
    Shot::new(name, vec![layer])
}

fn make_ticker_shot(name: &str, badge: &str, badge_col: [u8; 4], items: Vec<&str>) -> Shot {
    let cfg = NewsTickerConfig {
        badge_label: badge.to_string(),
        badge_color: badge_col,
        items: items.into_iter().map(String::from).collect(),
        ..Default::default()
    };
    let mut layer = ShotLayer::new(name, SourceSpec::TickerWidget(cfg));
    layer.video.pos_y = 0.88;
    layer.video.scale_x = 1.0;
    layer.video.scale_y = 0.11;
    Shot::new(name, vec![layer])
}

fn make_comment_shot(name: &str, platform: &str, author: &str, msg: &str) -> Shot {
    let accent = if platform.to_lowercase().contains("youtube") {
        [230, 33, 23, 255]
    } else {
        [24, 119, 242, 255]
    };
    let cfg = CommentOverlayConfig {
        platform: platform.to_string(),
        author: author.to_string(),
        message: msg.to_string(),
        pinned: true,
        is_question: false,
        accent_color: accent,
        bg_color: [16, 19, 26, 240],
    };
    let mut layer = ShotLayer::new(name, SourceSpec::CommentOverlayWidget(cfg));
    layer.video.pos_y = 0.66;
    layer.video.scale_x = 0.72;
    layer.video.scale_y = 0.25;
    Shot::new(name, vec![layer])
}

fn make_countdown_shot(name: &str, secs: f64) -> Shot {
    let mut clk = ClockWidgetConfig::default();
    clk.mode = ClockMode::Countdown;
    clk.countdown_start_secs = secs;
    clk.font_size = 64.0;
    clk.running = true;
    let mut layer = ShotLayer::new(name, SourceSpec::ClockWidget(clk));
    layer.video.scale_x = 0.44;
    layer.video.scale_y = 0.24;
    Shot::new(name, vec![layer])
}

fn make_backdrop_shot(name: &str, c1: [u8; 4], c2: [u8; 4]) -> Shot {
    let bg = SolidColorConfig {
        kind: SolidFillKind::LinearGradient,
        color1: c1,
        color2: c2,
        angle_deg: 135.0,
        ..Default::default()
    };
    Shot::new(name, vec![ShotLayer::new(name, SourceSpec::SolidColorWidget(bg))])
}

fn make_sports_scoreboard_shot(
    name: &str,
    sport: SportKind,
    league: &str,
    home: &str,
    home_abbr: &str,
    home_col: [u8; 4],
    away: &str,
    away_abbr: &str,
    away_col: [u8; 4],
    period: &str,
    countdown: bool,
    start_secs: f64,
) -> Shot {
    let sb = ScoreboardConfig {
        sport,
        league_title: league.to_string(),
        home_name: home.to_string(),
        home_abbr: home_abbr.to_string(),
        home_color: home_col,
        visitor_name: away.to_string(),
        visitor_abbr: away_abbr.to_string(),
        visitor_color: away_col,
        period_label: period.to_string(),
        clock_countdown: countdown,
        clock_secs: start_secs,
        clock_running: false,
        centre_pass_home: true,
        sponsor_text: "LIVE BROADCAST PARTNER".to_string(),
        ..Default::default()
    };
    let mut layer = ShotLayer::new(name, SourceSpec::ScoreboardWidget(sb));
    layer.video.pos_x = -0.34;
    layer.video.pos_y = -0.76;
    layer.video.scale_x = 0.58;
    layer.video.scale_y = 0.22;
    Shot::new(name, vec![layer])
}

/// Build a complete, ready-to-broadcast ProjectDocument for any of the 19 production templates.
pub fn build_production_template(kind: ProductionTemplateKind) -> ProjectDocument {
    let mut doc = blank_project_document();
    doc.name = format!("{} — Production", kind.label());

    if kind == ProductionTemplateKind::Blank {
        doc.name = "Untitled 1".into();
        return doc;
    }

    // Default sponsor example so Sponsor Manager is immediately ready
    doc.sponsors = vec![
        SponsorItem {
            id: Uuid::new_v4(),
            name: "Main Broadcast Partner".into(),
            tagline: "PROUDLY SUPPORTING LIVE COVERAGE".into(),
            logo_path: String::new(),
            duration_secs: 15.0,
            enabled: true,
        },
    ];

    match kind {
        ProductionTemplateKind::FootballLive => {
            let sb = make_sports_scoreboard_shot(
                "Football Scoreboard",
                SportKind::Football,
                "FOOTBALL LIVE",
                "HOME FC",
                "HOM",
                [18, 96, 198, 255],
                "AWAY UNITED",
                "AWY",
                [204, 34, 28, 255],
                "1ST HALF",
                false,
                0.0,
            );
            let sb_id = sb.id;
            let lt = make_lower_third(
                "Match Lower Third",
                "MATCHDAY LIVE COVERAGE",
                "Kick-Off · Live Stadium Commentary",
                [223, 155, 8, 255],
            );
            let ticker = make_ticker_shot(
                "Match Ticker",
                "FOOTBALL",
                [22, 134, 68, 255],
                vec![
                    "MATCHDAY LIVE: HOME FC vs AWAY UNITED",
                    "USE THE SPORTS WORKSPACE TO UPDATE GOALS, CARDS, SUBSTITUTIONS & CLOCK",
                ],
            );
            let comment = make_comment_shot(
                "Viewer Comment",
                "Facebook Live",
                "Fan in Lusaka",
                "Great coverage! Greetings from Lusaka.",
            );
            let bg = make_backdrop_shot("Pitch Studio Backdrop", [10, 38, 24, 255], [14, 20, 32, 255]);
            let bg_id = bg.id;
            doc.master_layers[0].shots = vec![sb, lt, ticker, comment];
            doc.master_layers[0].preview_shot_id = Some(sb_id);
            doc.master_layers[3].shots = vec![bg];
            doc.master_layers[3].preview_shot_id = Some(bg_id);
            doc.master_layers[3].live_shot_id = Some(bg_id);
        }
        ProductionTemplateKind::NetballLive => {
            let sb = make_sports_scoreboard_shot(
                "Netball Scoreboard",
                SportKind::Netball,
                "NETBALL LIVE",
                "DIAMONDS",
                "DIA",
                [224, 168, 16, 255],
                "ROSES",
                "ROS",
                [198, 24, 68, 255],
                "Q1",
                true,
                15.0 * 60.0,
            );
            let sb_id = sb.id;
            let lt = make_lower_third(
                "Netball Lower Third",
                "NETBALL CHAMPIONSHIP LIVE",
                "Quarter 1 · Centre Pass & Match Stats",
                [224, 168, 16, 255],
            );
            let ticker = make_ticker_shot(
                "Court Ticker",
                "NETBALL",
                [188, 24, 68, 255],
                vec![
                    "LIVE NETBALL COVERAGE · TRACK QUARTERS, CENTRE PASSES & PENALTIES",
                    "SEND YOUR MESSAGES LIVE IN THE AUDIENCE PANEL",
                ],
            );
            let bg = make_backdrop_shot("Netball Court Backdrop", [38, 16, 48, 255], [16, 28, 56, 255]);
            let bg_id = bg.id;
            doc.master_layers[0].shots = vec![sb, lt, ticker];
            doc.master_layers[0].preview_shot_id = Some(sb_id);
            doc.master_layers[3].shots = vec![bg];
            doc.master_layers[3].preview_shot_id = Some(bg_id);
            doc.master_layers[3].live_shot_id = Some(bg_id);
        }
        ProductionTemplateKind::NewsBroadcast | ProductionTemplateKind::Elections => {
            let is_elec = kind == ProductionTemplateKind::Elections;
            let lt = make_lower_third(
                if is_elec { "Election Anchor" } else { "News Presenter" },
                if is_elec { "ELECTION NIGHT SPECIAL" } else { "EVENING NEWS DESK" },
                "Anchor · Live Studio Coverage",
                [214, 34, 24, 255],
            );
            let lt_id = lt.id;
            let breaking = make_title_card(
                if is_elec { "Results Announcement" } else { "Breaking News Banner" },
                if is_elec { "LIVE ELECTION RESULTS UPDATE" } else { "BREAKING NEWS" },
                [180, 22, 20, 236],
                [255, 208, 40, 255],
            );
            let ticker = make_ticker_shot(
                "News Ticker",
                if is_elec { "RESULTS" } else { "BREAKING" },
                [212, 34, 24, 255],
                vec![
                    "LIVE STUDIO COVERAGE NOW ON AIR",
                    "DEVELOPING STORY: STAY TUNED FOR REAL-TIME UPDATES AND CORRESPONDENT REPORTS",
                    "JOIN THE CONVERSATION USING THE LIVE COMMENTS FEED",
                ],
            );
            let mut clk = ClockWidgetConfig::default();
            clk.font_size = 24.0;
            let mut clk_l = ShotLayer::new("News Clock", SourceSpec::ClockWidget(clk));
            clk_l.video.pos_x = 0.78;
            clk_l.video.pos_y = -0.82;
            clk_l.video.scale_x = 0.22;
            clk_l.video.scale_y = 0.12;
            let clk_shot = Shot::new("Live Clock", vec![clk_l]);

            let bg = make_backdrop_shot("Newsroom Backdrop", [14, 24, 52, 255], [42, 12, 24, 255]);
            let bg_id = bg.id;
            doc.master_layers[0].shots = vec![lt, breaking, ticker, clk_shot];
            doc.master_layers[0].preview_shot_id = Some(lt_id);
            doc.master_layers[3].shots = vec![bg];
            doc.master_layers[3].preview_shot_id = Some(bg_id);
            doc.master_layers[3].live_shot_id = Some(bg_id);
        }
        ProductionTemplateKind::BasketballLive
        | ProductionTemplateKind::VolleyballLive
        | ProductionTemplateKind::RugbyLive
        | ProductionTemplateKind::Esports => {
            let (sport, league, period, countdown, start_secs) = match kind {
                ProductionTemplateKind::BasketballLive => (SportKind::Basketball, "BASKETBALL LIVE", "Q1", true, 12.0 * 60.0),
                ProductionTemplateKind::VolleyballLive => (SportKind::Volleyball, "VOLLEYBALL LIVE", "SET 1", false, 0.0),
                ProductionTemplateKind::RugbyLive => (SportKind::Rugby, "RUGBY LIVE", "1ST HALF", false, 0.0),
                _ => (SportKind::Esports, "ESPORTS LIVE", "MAP 1", false, 0.0),
            };
            let sb = make_sports_scoreboard_shot(
                &format!("{} Scoreboard", sport.label()),
                sport,
                league,
                "TEAM A",
                "TMA",
                [24, 114, 210, 255],
                "TEAM B",
                "TMB",
                [214, 56, 32, 255],
                period,
                countdown,
                start_secs,
            );
            let sb_id = sb.id;
            let lt = make_lower_third("Match Lower Third", league, "Live Broadcast Coverage", [223, 155, 8, 255]);
            let bg = make_backdrop_shot("Arena Backdrop", [18, 24, 44, 255], [34, 18, 48, 255]);
            let bg_id = bg.id;
            doc.master_layers[0].shots = vec![sb, lt];
            doc.master_layers[0].preview_shot_id = Some(sb_id);
            doc.master_layers[3].shots = vec![bg];
            doc.master_layers[3].preview_shot_id = Some(bg_id);
            doc.master_layers[3].live_shot_id = Some(bg_id);
        }
        ProductionTemplateKind::Documentary => {
            let ch = make_title_card("Chapter Title", "CHAPTER 1\nTHE STORY BEGINS", [14, 16, 22, 232], [223, 155, 8, 255]);
            let ch_id = ch.id;
            let loc = make_lower_third("Location Label", "LUSAKA, ZAMBIA", "Field Documentary Unit", [223, 155, 8, 255]);
            let iv = make_lower_third("Interview Lower Third", "INTERVIEW GUEST NAME", "Title / Organization", [90, 168, 230, 255]);
            let cred = make_title_card("Closing Credits", "PRODUCED WITH WIRECAST STUDIO\nTHANK YOU FOR WATCHING", [10, 12, 16, 245], [223, 155, 8, 255]);
            let bg = make_backdrop_shot("Cinema Dark Backdrop", [14, 16, 22, 255], [28, 24, 20, 255]);
            let bg_id = bg.id;
            doc.master_layers[0].shots = vec![ch, loc, iv, cred];
            doc.master_layers[0].preview_shot_id = Some(ch_id);
            doc.master_layers[3].shots = vec![bg];
            doc.master_layers[3].preview_shot_id = Some(bg_id);
            doc.master_layers[3].live_shot_id = Some(bg_id);
        }
        _ => {
            // Vlog, Events, ChurchWorship, InterviewsPodcast, Education, MusicPerformance, ProductLaunch, Weddings, TalkShows
            let title = kind.label().to_uppercase();
            let lt = make_lower_third(
                "Main Lower Third",
                &title,
                kind.description(),
                [223, 155, 8, 255],
            );
            let lt_id = lt.id;
            let countdown = make_countdown_shot("Starting Soon Countdown", 300.0);
            let comment = make_comment_shot(
                "Viewer Comment",
                "YouTube Live",
                "Live Viewer",
                "Great stream! Excited to be watching live.",
            );
            let ticker = make_ticker_shot(
                "Info Ticker",
                "LIVE",
                [223, 155, 8, 255],
                vec![
                    &title,
                    "SUBSCRIBE AND DROP YOUR QUESTIONS IN LIVE CHAT",
                ],
            );
            let bg = make_backdrop_shot("Studio Backdrop", [18, 28, 54, 255], [40, 20, 58, 255]);
            let bg_id = bg.id;
            doc.master_layers[0].shots = vec![lt, countdown, comment, ticker];
            doc.master_layers[0].preview_shot_id = Some(lt_id);
            doc.master_layers[3].shots = vec![bg];
            doc.master_layers[3].preview_shot_id = Some(bg_id);
            doc.master_layers[3].live_shot_id = Some(bg_id);
        }
    }

    doc
}
