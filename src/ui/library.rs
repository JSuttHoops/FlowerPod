use super::*;
use crate::app::{Snooze, REGIONS, SPEEDS};
use crate::app_icon::{self, State};

fn icon_setting(p: &mut Paint, a: &App, y: i32) -> i32 {
    if y + 122 < p.c.clip().y0 || y >= p.c.clip().y1 {
        return y + 122;
    }
    for (row, bits) in app_icon::small().iter().enumerate() {
        for col in 0..9 {
            if bits & (1 << col) != 0 {
                p.disk(41 + 6 * col, y + 37 + 6 * row as i32, 2, INK);
            }
        }
    }
    let detail = match a.icon {
        State::Personal => "Your custom drawing is in use",
        State::Full => "No free icon slots in VioletOS",
        State::System | State::Flower => {
            let on = a.icon == State::Flower;
            switch(p, y + 61, on);
            p.hit(rect(22, y, 674, 122), A::SetFlowerIcon(!on));
            "Home and Store · One icon slot"
        }
    };
    p.text("Flower icon", 112, y + 52, 31, MED, INK);
    p.label(detail, 112, y + 90, 456, 24, REG, DIM);
    p.rule(112, y + 121);
    y + 122
}

fn heading(p: &mut Paint, name: &str) {
    p.text(name, 39, 172, 60, BOLD, INK)
}
fn options(p: &mut Paint, y: i32, label: &str, selected: bool, act: A) -> i32 {
    p.label(
        label,
        42,
        y + 61,
        546,
        31,
        MED,
        if selected { LILAC } else { INK },
    );
    if selected {
        p.icon(I::Check, 634, y + 49, 37, LILAC)
    }
    p.hit(rect(24, y, 672, 98), act);
    p.rule(39, y + 97);
    y + 98
}
pub fn draw(p: &mut Paint, a: &mut App, bottom: i32) {
    let page = a.page();
    let mut y = 209 - a.nav.y;
    if !matches!(page, P::Queue | P::Library) {
        y -= 11
    }
    let name = match page {
        P::Library => {
            heading(p, "Library");
            p.tool(I::Sliders, 643, 151, 46, INK, A::Go(P::Settings));
            ""
        }
        P::Queue => {
            heading(p, "Queue");
            p.tool(I::Find, 643, 149, 41, INK, A::Search);
            ""
        }
        P::Settings => "Settings",
        P::Collection(c) => match c {
            Collection::Saved => "Saved",
            Collection::Bookmarks => "Bookmarks",
            Collection::History => "Listening history",
            Collection::Finished => "Played",
            Collection::Offline => "Downloads",
        },
        P::Timer => "Sleep timer",
        P::Speed => "Playback speed",
        P::Regions => "Search region",
        P::Languages(_) => "Transcripts",
        P::Download(_) => "Download quality",
        P::Sources(_) => "Audio sources",
        P::Link => "Publisher link",
        P::Import => "Review import",
        P::Backup => "Subscriptions",
        P::Delete(_) => "Remove download",
        P::Unfollow(_) => "Unfollow",
        P::Manage(_) => "Show settings",
        P::More(_) => "Episode actions",
        P::Filters(_) => "Episodes",
        _ => "",
    };
    if !name.is_empty() {
        title(p, name)
    }
    p.clip(192, bottom);
    match page {
        P::Library => {
            for (icon, label, c) in [
                (I::Download, "Downloads", Collection::Offline),
                (I::Mark(true), "Saved episodes", Collection::Saved),
                (I::Clock, "Listening history", Collection::History),
                (I::Mark(false), "Bookmarks", Collection::Bookmarks),
            ] {
                y = row(p, y, icon, label, "", A::Go(P::Collection(c)));
            }
            p.text("Following", 39, y + 89, 44, BOLD, INK);
            p.tool(I::Redo, 548, y + 71, 35, DIM, A::Refresh);
            p.tool(I::Plus, 640, y + 71, 43, LILAC, A::Search);
            y += 116;
            if a.lib.follows.is_empty() {
                y = row(
                    p,
                    y,
                    I::Plus,
                    "Find a show",
                    "Search, import or add RSS",
                    A::Search,
                )
            }
            for info in &a.lib.follows {
                if a.fetch_errors.contains_key(&info.id()) {
                    let mut v = info.clone();
                    v.author = "Could not refresh".into();
                    y = show_row(p, &mut a.art, &v, true, y)
                } else {
                    y = show_row(p, &mut a.art, info, true, y)
                }
            }
        }
        P::Queue => {
            if let Some(k) = a.lib.current {
                p.text("Now playing", 39, y + 47, 35, BOLD, INK);
                y = episode_line(p, a, k, y + 70, false) + 32;
            }
            if a.lib.queue.is_empty() {
                blank(
                    p,
                    y + 157,
                    I::Queue,
                    "Your queue is empty",
                    &["Tap the list plus beside an episode", "to add it here."],
                );
                p.pill(
                    rect(148, y + 473, 424, 83),
                    "Find a podcast",
                    false,
                    A::Search,
                );
                y += 612
            } else {
                p.text("Up next", 38, y + 48, 39, BOLD, INK);
                p.right("Drag to reorder", 675, y + 46, 25, REG, DIM);
                y = queue_rows(p, a, y + 74, bottom)
            }
        }
        P::Collection(c) => {
            let mut list: Vec<_> = a
                .lib
                .records
                .iter()
                .filter(|h| match c {
                    Collection::Saved => h.saved,
                    Collection::History => h.heard > 0,
                    Collection::Offline => h.offline != 0,
                    Collection::Finished => h.played,
                    Collection::Bookmarks => !h.marks.is_empty(),
                })
                .map(|h| (h.heard, h.key))
                .collect();
            list.sort_by_key(|v| std::cmp::Reverse(v.0));
            if c == Collection::Offline {
                let bytes: u64 = a.lib.records.iter().map(|h| h.offline).sum();
                p.text(
                    &format!(
                        "{} on this phone",
                        if bytes == 0 {
                            "0 MB".to_owned()
                        } else {
                            crate::offline::size(bytes)
                        }
                    ),
                    40,
                    y + 48,
                    27,
                    REG,
                    DIM,
                );
                y += 75;
                if let Some(d) = &a.download {
                    y = row(
                        p,
                        y,
                        I::Close,
                        &format!("Downloading · {:.1} MB", d.bytes.load(Relaxed) as f64 / 1e6),
                        "Cancel download",
                        A::Cancel,
                    )
                }
            }
            if c == Collection::History {
                y = row(
                    p,
                    y,
                    I::Check,
                    "Played episodes",
                    "",
                    A::Go(P::Collection(Collection::Finished)),
                )
            }
            if list.is_empty() && (c != Collection::Offline || a.download.is_none()) {
                let description = match c {
                    Collection::Saved => "Save an episode from its details.",
                    Collection::Bookmarks => "Tap the bookmark during playback.",
                    Collection::Offline => "Download from an episode’s details.",
                    _ => "Listen to an episode to see it here.",
                };
                blank(p, y + 256, I::Flower, "Nothing here yet", &[description]);
            }
            for (_, k) in list {
                y = episode_line(p, a, k, y, false);
                if c == Collection::Bookmarks {
                    if let Some(h) = a.lib.get(k) {
                        for &t in &h.marks {
                            p.text(&clock(t), 95, y + 56, 30, MED, LILAC);
                            p.icon(I::Play, 55, y + 45, 29, LILAC);
                            p.hit(rect(26, y, 500, 88), A::PlayAt(k, t));
                            p.tool(I::Close, 638, y + 43, 30, DIM, A::Unmark(k, t));
                            y += 88;
                        }
                    }
                }
                if c == Collection::Offline {
                    if let Some(h) = a.lib.get(k) {
                        y = row(
                            p,
                            y,
                            I::Trash,
                            "Remove download",
                            &format!(
                                "{}  ·  {}",
                                h.quality.name(),
                                crate::offline::size(h.offline)
                            ),
                            A::Go(P::Delete(k)),
                        )
                    }
                }
            }
        }
        P::Settings => {
            y = icon_setting(p, a, y);
            y = row(
                p,
                y,
                I::Flower,
                "Your topics",
                &if a.lib.interests.is_empty() {
                    "Choose your interests".into()
                } else {
                    a.lib.interests.join(", ")
                },
                A::Go(P::Topics),
            );
            y = row(
                p,
                y,
                I::Find,
                "Apple search region",
                &a.lib.region,
                A::Go(P::Regions),
            );
            y = row(
                p,
                y,
                I::Library,
                "Import or export OPML",
                "Move subscriptions between apps",
                A::Go(P::Backup),
            );
            y = toggle(
                p,
                y,
                "Refresh on launch",
                a.lib.refresh,
                A::Toggle(Flag::Refresh),
            );
            y = toggle(
                p,
                y,
                "Chapter artwork",
                a.lib.chapter_art,
                A::Toggle(Flag::Art),
            );
            y = toggle(
                p,
                y,
                "Reduce motion",
                a.lib.reduced_motion,
                A::Toggle(Flag::Motion),
            );
            y = row(
                p,
                y,
                I::Clock,
                "Playback speed",
                &speed(a.lib.speed),
                A::Go(P::Speed),
            );
            if a.headset.supported {
                let episodes = a.lib.headset_episodes;
                p.icon(I::Headphones, 65, y + 61, 38, LILAC);
                p.label("Skip whole episodes", 112, y + 52, 456, 31, MED, INK);
                let detail = if episodes {
                    "Headset · Next and previous"
                } else {
                    "Headset · Forward 30 s, back 15 s"
                };
                p.label(detail, 112, y + 90, 456, 24, REG, DIM);
                switch(p, y + 61, episodes);
                p.hit(rect(22, y, 674, 122), A::Toggle(Flag::Headset));
                p.rule(112, y + 121);
                y += 122;
            }
            y = row(
                p,
                y,
                I::Trash,
                "Clear artwork cache",
                "Your downloads stay on this phone",
                A::ClearArt,
            );
            y = row(
                p,
                y,
                I::Flower,
                "Replay introduction",
                "Explore starter shows again",
                A::Go(P::Welcome),
            );
            p.text("Privacy", 40, y + 76, 38, BOLD, INK);
            y=p.paragraph("Your queue, topics and listening history stay on this phone. Only submitted searches go to Apple. Shows, artwork and audio load from publishers and their hosting services.",40,y+131,634,26,REG,SOFT,9);
            p.text(
                concat!("FlowerPod  ·  ", env!("CARGO_PKG_VERSION")),
                40,
                y + 63,
                25,
                MED,
                DIM,
            );
            y += 100;
        }
        P::Regions => {
            for &region in REGIONS {
                y = options(
                    p,
                    y,
                    region,
                    a.lib.region == region,
                    A::Region(region.into()),
                )
            }
        }
        P::Backup => {
            p.text("Move your shows", 39, y + 72, 45, BOLD, INK);
            y=p.paragraph("To import, copy an OPML file to /data/flowerpod.opml with Violet Agent or the emulator. Review the list before following.",40,y+156,635,30,REG,SOFT,8);
            y = row(
                p,
                y + 45,
                I::Download,
                "Import OPML",
                "Add shows to this library",
                A::Import,
            );
            if !a.import_error.is_empty() {
                y = p.paragraph(&a.import_error, 42, y + 47, 634, 27, REG, WARN, 3)
            }
            if !a.lib.follows.is_empty() {
                y=p.paragraph("Export replaces flowerpod.opml with your current feed URLs, including private links. Keep it somewhere safe.",40,y+94,636,29,REG,SOFT,8);
                y = row(
                    p,
                    y + 20,
                    I::Library,
                    "Export OPML",
                    "Replace flowerpod.opml",
                    A::Export,
                );
            }
        }
        P::Import => {
            let n = a.pending.len();
            let label = if n == 1 {
                "1 new show".to_string()
            } else {
                format!("{n} new shows")
            };
            p.text(&label, 40, y + 64, 42, BOLD, INK);
            y = p.paragraph(
                "Following will contact these publishers to refresh your library.",
                40,
                y + 129,
                635,
                28,
                REG,
                SOFT,
                4,
            );
            p.pill(
                rect(39, y + 30, 640, 84),
                "Import subscriptions",
                true,
                A::ImportNow,
            );
            y += 146;
            for info in &a.pending {
                p.label(&info.title, 40, y + 47, 620, 29, MED, INK);
                let host = url::Url::parse(&info.url)
                    .ok()
                    .and_then(|u| u.host_str().map(str::to_owned))
                    .unwrap_or_default();
                p.label(&host, 40, y + 85, 620, 25, REG, DIM);
                y += 107;
            }
        }
        P::More(k) => {
            if let Some((s, e)) = a.catalog.pair(k) {
                p.episode_cover(&mut a.art, s, e, 40, y + 18, 143, 21);
                p.paragraph(&e.title, 209, y + 65, 459, 33, BOLD, INK, 2);
                p.label(&s.info.title, 209, y + 151, 456, 24, MED, SOFT);
                y += 208;
                y = row(p, y, I::Library, "Go to show", "", A::Show(s.info.clone()));
                y = row(p, y, I::Text, "Episode details", "", A::Go(P::Episode(k)));
                let h = a.lib.get(k);
                let saved = h.is_some_and(|h| h.saved);
                y = row(
                    p,
                    y,
                    I::Mark(saved),
                    if saved {
                        "Remove from Saved"
                    } else {
                        "Save episode"
                    },
                    "",
                    A::Save(k),
                );
                if let Some(d) = a.download.as_ref().filter(|d| d.key == k) {
                    y = row(
                        p,
                        y,
                        I::Close,
                        "Cancel download",
                        &format!("{:.1} MB received", d.bytes.load(Relaxed) as f64 / 1e6),
                        A::Cancel,
                    )
                } else {
                    y = row(
                        p,
                        y,
                        I::Download,
                        if h.is_some_and(|h| h.offline > 0) {
                            "Remove download"
                        } else {
                            "Download"
                        },
                        "",
                        A::Download(k),
                    )
                }
                if a.lib.current != Some(k) {
                    if let Some(i) = a.lib.queue.iter().position(|v| *v == k) {
                        if i > 0 {
                            y = row(p, y, I::Up, "Move up", "", A::Move(k, i - 1))
                        }
                        if i + 1 < a.lib.queue.len() {
                            y = row(p, y, I::Down, "Move down", "", A::Move(k, i + 1))
                        }
                    } else {
                        y = row(p, y, I::Queue, "Play next", "", A::Queue(k, true));
                    }
                    y = row(
                        p,
                        y,
                        I::Add,
                        if a.lib.queue.contains(&k) {
                            "Remove from queue"
                        } else {
                            "Play last"
                        },
                        "",
                        if a.lib.queue.contains(&k) {
                            A::Dequeue(k)
                        } else {
                            A::Queue(k, false)
                        },
                    );
                } else {
                    y = row(
                        p,
                        y,
                        I::Mark(false),
                        "Bookmark here",
                        &clock(a.position()),
                        A::Bookmark(k),
                    )
                }
                y = row(
                    p,
                    y,
                    I::Check,
                    if h.is_some_and(|h| h.played) {
                        "Mark unplayed"
                    } else {
                        "Mark played"
                    },
                    "",
                    A::Played(k),
                );
                if !e.transcripts.is_empty() {
                    y = row(p, y, I::Text, "Transcript", "", A::Read(k, 0))
                }
                if e.media.len() > 1 {
                    y = row(
                        p,
                        y,
                        I::Headphones,
                        "Audio sources",
                        "",
                        A::Go(P::Sources(k)),
                    )
                }
            }
        }
        P::Manage(sid) => {
            if let Some(list) = a.known.get(&sid) {
                y = row(p, y, I::Redo, "Refresh show", "", A::Fetch(sid));
                y = row(
                    p,
                    y,
                    I::Mic,
                    "About this show",
                    "Credits and recommendations",
                    A::Go(P::About(sid)),
                );
                if a.lib.follows(sid) {
                    y = toggle(
                        p,
                        y,
                        "Queue new releases",
                        a.lib.auto_queue.contains(&sid),
                        A::Toggle(Flag::Auto(sid)),
                    );
                    y = row(
                        p,
                        y,
                        I::Close,
                        "Unfollow",
                        &list.title,
                        A::Go(P::Unfollow(sid)),
                    );
                } else {
                    y = row(
                        p,
                        y,
                        I::Plus,
                        "Follow",
                        &list.title,
                        A::Follow(list.clone()),
                    )
                }
            }
        }
        P::Filters(id) => {
            y = toggle(
                p,
                y,
                "Unplayed only",
                a.archive.only_unplayed,
                A::ToggleUnplayed,
            );
            y = toggle(p, y, "Newest first", a.lib.by_date, A::Toggle(Flag::Sort));
            if let Some(s) = a.catalog.shows.get(&id) {
                let seasons: std::collections::BTreeSet<_> = s
                    .episodes
                    .iter()
                    .map(|e| &e.season)
                    .filter(|s| !s.is_empty())
                    .collect();
                if !seasons.is_empty() {
                    p.text("Seasons", 39, y + 77, 42, BOLD, INK);
                    y += 107;
                    y = options(
                        p,
                        y,
                        "All seasons",
                        a.archive.season.is_empty(),
                        A::Season(id, String::new()),
                    );
                    let mut seasons = seasons.into_iter().collect::<Vec<_>>();
                    seasons.sort_by_key(|q| std::cmp::Reverse(q.parse::<u32>().unwrap_or(0)));
                    for season in seasons {
                        y = options(
                            p,
                            y,
                            &format!("Season {season}"),
                            *season == a.archive.season,
                            A::Season(id, season.clone()),
                        )
                    }
                }
            }
        }
        P::Languages(k) => {
            if let Some(e) = a.catalog.episode(k) {
                for (i, t) in e.transcripts.iter().enumerate() {
                    let label = if t.lang.is_empty() {
                        "Original"
                    } else {
                        &t.lang
                    };
                    y = options(
                        p,
                        y,
                        &format!("{label}  ·  {}", t.kind),
                        a.reading.as_ref().is_some_and(|r| r.source == t.url),
                        A::Read(k, i),
                    )
                }
            }
        }
        P::Download(k) => {
            super::quality::draw(p, a, k, bottom);
            return;
        }
        P::Sources(k) => {
            if let Some(e) = a.catalog.episode(k) {
                for (i, m) in e.media.iter().enumerate().filter(|(_, m)| m.playable()) {
                    let rate = if m.bitrate > 0 {
                        format!("{} kbps", m.bitrate / 1000)
                    } else {
                        String::new()
                    };
                    y = options(
                        p,
                        y,
                        &format!("{}  {}  {}  {}", m.label, m.mime, m.language, rate),
                        Some(m) == a.media(k),
                        A::Source(k, i),
                    );
                }
            }
        }
        P::Link => {
            p.text("Publisher address", 39, y + 71, 43, BOLD, INK);
            y = p.paragraph(&a.link, 40, y + 157, 631, 28, REG, SOFT, 150);
        }
        P::Timer => {
            for min in [5, 10, 15, 30, 45, 60, 90] {
                y = options(p, y, &format!("{min} minutes"), false, A::SetTimer(min));
            }
            if a.next_boundary() > a.position() {
                y = options(
                    p,
                    y,
                    if a.next_boundary() == a.duration() {
                        "End of episode"
                    } else {
                        "End of chapter"
                    },
                    matches!(a.timer, Some(Snooze::Boundary(_))),
                    A::UntilChapter,
                );
            }
            y = options(p, y, "Off", a.timer.is_none(), A::SetTimer(0));
        }
        P::Speed => {
            for &v in SPEEDS {
                y = options(p, y, &speed(v), a.lib.speed == v, A::SetSpeed(v))
            }
        }
        P::Unfollow(_) | P::Delete(_) => {
            let (name,msg,action)=match page{
                P::Unfollow(id)=>("Unfollow show","New episodes will stop appearing on Home. Your queue, bookmarks and downloads will stay.",A::Remove(id)),
                P::Delete(k)=>("Remove download","This deletes the offline audio file. You can still stream the episode.",A::Delete(k)),
                _=>unreachable!()
            };
            y = p.paragraph(msg, 42, y + 155, 622, 36, REG, SOFT, 6);
            p.pill(rect(39, y + 122, 642, 89), name, true, action);
            p.pill(rect(39, y + 237, 642, 89), "Cancel", false, A::Back);
            y += 361;
        }
        _ => {}
    }
    end(a, y, bottom);
}
pub fn speed(n: u16) -> String {
    format!(
        "{}×",
        format!("{:.2}", n as f32 / 100.)
            .trim_end_matches('0')
            .trim_end_matches('.')
    )
}
