use super::*;
pub fn draw(p: &mut Paint, a: &mut App, bottom: i32) {
    match a.page() {
        P::Show(id) => archive(p, a, id, bottom),
        P::About(id) => about(p, a, id, bottom),
        P::Episode(key) => episode(p, a, key, bottom),
        _ => (),
    }
}
fn archive(p: &mut Paint, a: &mut App, id: Id, bottom: i32) {
    let Some(info) = a.known.get(&id) else {
        title(p, "Podcast");
        return;
    };
    let show = a.catalog.shows.get(&id);
    title(p, if a.nav.y > 364 { &info.title } else { "Show" });
    p.tool(I::More, 646, 128, 37, INK, A::Go(P::Manage(id)));
    p.clip(184, bottom);
    let mut y = 207 - a.nav.y;
    if !a.archive.searching {
        p.cover(&mut a.art, &info.art, &info.title, 217, y, 286, 32);
        y += 351;
        let name = p.wrap(&info.title, 637, 48, BOLD, 2);
        for l in &name {
            p.center(l, 360, y, 48, BOLD, INK);
            y += 56
        }
        let name = p.fit(&info.author, 626, 28, MED);
        p.center(&name, 360, y + 5, 28, MED, LILAC);
        y += 64;
        if show.is_some() || a.lib.follows(id) {
            let on = a.lib.follows(id);
            p.pill(
                rect(39, y, 308, 80),
                if on { "Following" } else { "+ Follow" },
                !on,
                A::Follow(info.clone()),
            );
            p.pill(rect(365, y, 316, 80), "About", false, A::Go(P::About(id)));
            y += 116;
        }
        if let Some(msg) = a.fetch_errors.get(&id) {
            y = p.paragraph(msg, 40, y + 33, 636, 27, REG, WARN, 3);
            p.pill(rect(169, y + 14, 380, 75), "Try again", false, A::Fetch(id));
            y += 117;
        }
        if let Some(s) = show {
            if !s.details.description.is_empty() {
                let before = y;
                y = p.paragraph(&s.details.description, 39, y + 20, 637, 27, REG, SOFT, 3);
                p.hit(
                    rect(28, before - 6, 671, y - before + 6),
                    A::Go(P::About(id)),
                );
            }
        } else {
            if !a.fetch_errors.contains_key(&id) {
                p.center("Opening the feed…", 360, y + 68, 30, REG, SOFT)
            }
            end(a, y + 102, bottom);
            return;
        }
    }
    let Some(show) = show else { return };
    let heading = if a.archive.season.is_empty() {
        "Episodes".to_string()
    } else {
        format!("Season {}", a.archive.season)
    };
    p.label(&heading, 39, y + 70, 450, 44, BOLD, INK);
    p.tool(
        if a.archive.searching {
            I::Close
        } else {
            I::Find
        },
        548,
        y + 55,
        35,
        if a.archive.searching { LILAC } else { INK },
        A::TextSearch,
    );
    p.tool(
        I::Sliders,
        644,
        y + 55,
        39,
        if a.archive.only_unplayed || !a.archive.season.is_empty() {
            LILAC
        } else {
            INK
        },
        A::Go(P::Filters(id)),
    );
    y += 106;
    if a.archive.searching {
        query(p, a, y, "Search this show");
        y += 113;
    }
    let filter = a.archive.filter.trim().to_lowercase();
    let mut list = show
        .episodes
        .iter()
        .filter(|e| {
            (a.archive.season.is_empty() || e.season == a.archive.season)
                && (!a.archive.only_unplayed
                    || !a
                        .lib
                        .get(Key { show: id, ep: e.id })
                        .is_some_and(|h| h.played))
                && (filter.is_empty()
                    || e.title.to_lowercase().contains(&filter)
                    || e.summary.to_lowercase().contains(&filter)
                    || e.notes().to_lowercase().contains(&filter))
        })
        .map(|e| Key { show: id, ep: e.id })
        .collect::<Vec<_>>();
    if !a.lib.by_date {
        list.reverse()
    }
    if list.is_empty() {
        p.text("No matching episodes.", 39, y + 83, 28, REG, SOFT);
        if !show.details.related.is_empty() {
            p.pill(
                rect(39, y + 136, 640, 84),
                "Explore catalog",
                true,
                A::Go(P::About(id)),
            )
        }
        y += 249;
    }
    let n = list.len();
    for (i, k) in list.into_iter().enumerate() {
        if y >= bottom {
            y += (n - i) as i32 * 164;
            break;
        }
        y = episode_line(p, a, k, y, true)
    }
    end(a, y, bottom)
}
pub fn people(p: &mut Paint, art: &mut Art, list: &[Person], mut y: i32) -> i32 {
    if !list.is_empty() {
        p.text("People", 39, y + 63, 41, BOLD, INK);
        y += 94;
        for person in list {
            if y + 148 > p.c.clip().y0 && y < p.c.clip().y1 {
                p.cover(art, &person.image, &person.name, 39, y + 11, 124, 62);
                p.label(&person.name, 191, y + 66, 405, 32, BOLD, INK);
                let group = if person.group.is_empty() {
                    String::new()
                } else {
                    format!("  ·  {}", person.group)
                };
                let role = if person.role.is_empty() {
                    "Host"
                } else {
                    &person.role
                };
                p.label(&format!("{role}{group}"), 191, y + 108, 412, 26, REG, SOFT);
                if !person.href.is_empty() {
                    p.icon(I::Next, 648, y + 75, 29, DIM);
                    p.hit(rect(36, y, 645, 146), A::OpenLink(person.href.clone()));
                }
            }
            y += 148;
        }
        p.rule(39, y + 21);
        y += 42;
    }
    y
}
fn about(p: &mut Paint, a: &mut App, id: Id, bottom: i32) {
    let Some(show) = a.catalog.shows.get(&id) else {
        title(p, "About");
        return;
    };
    title(p, &show.info.title);
    p.tool(I::More, 644, 128, 36, INK, A::Go(P::Manage(id)));
    p.clip(183, bottom);
    let mut y = 200 - a.nav.y;
    let meta = &show.details;
    if !show.info.author.is_empty() {
        p.text("Publisher", 39, y + 65, 42, BOLD, INK);
        y += 101;
        let publisher = meta
            .related
            .iter()
            .find(|v| v.source == "Publisher")
            .and_then(|r| a.catalog.related(r));
        p.cover(&mut a.art, &show.info.art, &show.info.title, 39, y, 108, 20);
        p.label(&show.info.author, 177, y + 44, 429, 32, BOLD, INK);
        p.label(
            if publisher.is_some() {
                "Publisher catalog"
            } else {
                "Find more shows"
            },
            177,
            y + 89,
            444,
            26,
            REG,
            SOFT,
        );
        p.icon(I::Next, 647, y + 56, 34, INK);
        p.hit(
            rect(35, y - 5, 650, 123),
            publisher
                .map(A::Show)
                .unwrap_or_else(|| A::Topic(show.info.author.clone())),
        );
        y += 139;
        p.rule(39, y);
    }
    y = people(p, &mut a.art, &meta.people, y);
    let by_author =
        |p: &Listing| p.id() != id && !show.info.author.is_empty() && p.author == show.info.author;
    let peers: Vec<_> = a.picks.iter().filter(|p| by_author(p)).collect();
    if !peers.is_empty() {
        p.label(
            &format!("More from {}", show.info.author),
            39,
            y + 68,
            637,
            40,
            BOLD,
            INK,
        );
        y += 105;
        a.max_x = (peers.len() as i32 * 245 - 673).max(0);
        for (i, item) in peers.iter().enumerate() {
            let x = 39 + i as i32 * 245 - a.nav.x;
            if !(-235..720).contains(&x) {
                continue;
            }
            p.cover(&mut a.art, &item.art, &item.title, x, y, 229, 20);
            p.hit(rect(x, y, 229, 229), A::Show((*item).clone()));
        }
        y += 264;
    }
    y = related(p, &a.catalog, meta, y);
    p.text("About", 39, y + 63, 40, BOLD, INK);
    y = p.paragraph(&meta.description, 39, y + 134, 630, 31, REG, SOFT, 150);
    if let Some(e) = show
        .episodes
        .iter()
        .find(|e| e.kind == "Trailer" && e.playable().is_some())
    {
        y = row(
            p,
            y + 25,
            I::Play,
            "Play trailer",
            &e.title,
            A::Play(show.key(e)),
        );
    }
    y = fields(p, meta, y + 24);
    end(a, y, bottom)
}
fn related(p: &mut Paint, db: &Catalog, d: &Details, mut y: i32) -> i32 {
    for r in &d.related {
        let info = db.related(r);
        let label = match r.source.as_str() {
            "Podroll" => "Recommended by the show",
            "Publisher" => "Publisher catalog",
            _ => "Related show",
        };
        let title = if r.title.is_empty() {
            info.as_ref()
                .map(|i| i.title.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(label)
        } else {
            &r.title
        };
        if let Some(i) = &info {
            y = row(
                p,
                y,
                I::Flower,
                title,
                label,
                A::Related(i.clone(), r.item_guid.clone()),
            );
        } else if !r.title.is_empty() {
            y = row(
                p,
                y,
                I::Find,
                title,
                "Search Apple Podcasts",
                A::Topic(r.title.clone()),
            );
        } else {
            p.label(title, 40, y + 49, 635, 29, MED, INK);
            p.text("No feed address available", 40, y + 89, 25, REG, DIM);
            y += 114;
        }
    }
    y
}
fn fields(p: &mut Paint, d: &Details, mut y: i32) -> i32 {
    for (label, value) in &d.fields {
        p.label(label, 40, y + 51, 224, 26, REG, DIM);
        p.label(value, 274, y + 51, 404, 26, MED, INK);
        p.rule(39, y + 79);
        y += 82;
    }
    if !d.site.is_empty() {
        y = row(
            p,
            y,
            I::Arrow,
            "Website",
            "View address",
            A::OpenLink(d.site.clone()),
        )
    }
    for link in &d.links {
        y = row(
            p,
            y,
            I::Arrow,
            if link.label.is_empty() {
                "Publisher link"
            } else {
                &link.label
            },
            "View address",
            A::OpenLink(link.url.clone()),
        )
    }
    y
}
fn episode(p: &mut Paint, a: &mut App, k: Key, bottom: i32) {
    title(p, "Episode");
    let Some((s, e)) = a.catalog.pair(k) else {
        return;
    };
    p.tool(I::More, 642, 129, 39, INK, A::Go(P::More(k)));
    p.clip(180, bottom);
    let mut y = 211 - a.nav.y;
    p.episode_cover(&mut a.art, s, e, 39, y, 184, 23);
    p.label(&s.info.title, 250, y + 48, 421, 32, BOLD, LILAC);
    p.label(&date(e.published), 250, y + 94, 412, 26, REG, SOFT);
    let info = [
        if !e.season.is_empty() {
            format!("S{}", e.season)
        } else {
            String::new()
        },
        if !e.number.is_empty() {
            format!("E{}", e.number)
        } else {
            String::new()
        },
        e.kind.clone(),
        length(e.duration),
    ];
    p.label(
        &info
            .into_iter()
            .filter(|v| !v.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
        250,
        y + 143,
        430,
        26,
        REG,
        SOFT,
    );
    p.hit(rect(31, y, 649, 184), A::Show(s.info.clone()));
    y += 266;
    y = p.paragraph(&e.title, 38, y, 646, 48, BOLD, INK, 5) + 11;
    let active = a.lib.current == Some(k);
    let can = a.media(k).is_some() && e.kind != "Scheduled";
    if can {
        let label = if active && a.playing() {
            "Pause"
        } else if active && a.position() > 1500 || a.lib.resume(k) > 1500 {
            "Resume"
        } else {
            "Play"
        };
        p.pill(
            rect(38, y, 304, 85),
            label,
            true,
            if active { A::TogglePlay } else { A::Play(k) },
        );
        for (i, (icon, act, on)) in [
            (I::Add, A::Queue(k, false), a.lib.queue.contains(&k)),
            (
                I::Mark(a.lib.get(k).is_some_and(|h| h.saved)),
                A::Save(k),
                a.lib.get(k).is_some_and(|h| h.saved),
            ),
            (
                I::Download,
                A::Download(k),
                a.lib.get(k).is_some_and(|h| h.offline != 0),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            if i == 2 && e.kind == "Live" {
                continue;
            }
            let x = 423 + i as i32 * 106;
            p.disk(x, y + 42, 42, TILE);
            if i == 2 && a.download.as_ref().is_some_and(|d| d.key == k) {
                p.tool(I::Close, x, y + 42, 36, LILAC, A::Cancel)
            } else if i == 0 && active {
                p.tool(I::Bars, x, y + 42, 37, LILAC, A::Mini)
            } else if i == 0 && on {
                p.tool(I::Check, x, y + 42, 37, LILAC, A::Dequeue(k))
            } else {
                p.tool(icon, x, y + 42, 38, if on { LILAC } else { INK }, act)
            }
        }
        y += 107;
        if let Some(h) = a.lib.get(k).filter(|h| h.offline > 0) {
            p.icon(I::Check, 54, y + 21, 31, LILAC);
            p.text(
                &format!(
                    "Downloaded  ·  {}  ·  {}",
                    h.quality.name(),
                    crate::offline::size(h.offline)
                ),
                85,
                y + 31,
                25,
                MED,
                SOFT,
            );
            y += 55;
        }
        if let Some(d) = a.download.as_ref().filter(|d| d.key == k) {
            let n = d.bytes.load(Relaxed);
            let total = d.expected.unwrap_or_default();
            if total > 0 {
                p.progress(rect(40, y, 638, 7), n as f32 / total as f32, LINE, LILAC)
            }
            p.text(
                &format!("{}  ·  {} saved", d.quality.name(), crate::offline::size(n)),
                40,
                y + 49,
                26,
                REG,
                SOFT,
            );
            y += 80;
        }
    } else {
        y = p.paragraph(
            if e.kind == "Scheduled" {
                "Scheduled by the publisher."
            } else {
                "This episode has no supported audio source."
            },
            38,
            y + 31,
            632,
            28,
            MED,
            SOFT,
            3,
        );
    }
    if !e.transcripts.is_empty() {
        y = row(
            p,
            y,
            I::Text,
            "Transcript",
            if e.transcripts.len() > 1 {
                "Multiple formats available"
            } else {
                ""
            },
            A::Read(k, 0),
        );
    }
    for ch in &e.soundbites {
        if can {
            y = row(
                p,
                y,
                I::Play,
                &ch.title,
                &format!("Preview at {}", clock(ch.start)),
                A::Excerpt(k, ch.start, ch.end.unwrap_or(ch.start + 15000)),
            )
        }
    }
    if !e.chapters.is_empty() && can {
        p.text("Chapters", 39, y + 71, 39, BOLD, INK);
        y += 105;
        for ch in e.chapters.iter().filter(|ch| !ch.hidden) {
            let h = if ch.art.is_empty() { 108 } else { 122 };
            if y + h >= p.c.clip().y0 && y < bottom {
                let x = if ch.art.is_empty() {
                    40
                } else {
                    p.cover(&mut a.art, &ch.art, &ch.title, 39, y + 15, 92, 14);
                    153
                };
                chapter_name(p, &ch.title, x, y + h / 2, 517 - x, 29, MED);
                p.right(&clock(ch.start), 672, y + h / 2 + 9, 26, REG, DIM);
                p.hit(rect(29, y, 661, h), A::PlayAt(k, ch.start));
                p.rule(39, y + h - 1);
            }
            y += h;
        }
    } else if a.chapter_loading.contains(&k) {
        p.text("Checking chapters…", 40, y + 58, 26, REG, SOFT);
        y += 86
    }
    if !e.notes().is_empty() {
        p.text("Show notes", 39, y + 74, 39, BOLD, INK);
        y = p.paragraph(e.notes(), 39, y + 140, 632, 30, REG, SOFT, 560);
    }
    y = people(p, &mut a.art, e.credits(s), y + 15);
    y = related(p, &a.catalog, &e.details, y);
    y = fields(p, &e.details, y);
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
    end(a, y, bottom)
}
