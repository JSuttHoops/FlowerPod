use super::library::speed;
use super::*;
use crate::app::Snooze;
use crate::canvas::Rect;

pub fn draw(p: &mut Paint, a: &mut App) {
    if let P::Reader(k) = a.page() {
        reader(p, a, k);
        return;
    }
    let Some(k) = a.lib.current else {
        title(p, "Player");
        p.center("No episode selected", 360, 652, 38, BOLD, INK);
        return;
    };
    let Some((s, e)) = a.catalog.pair(k) else {
        title(p, "Restoring episode");
        return;
    };
    let pos = a.preview_position.unwrap_or_else(|| a.position());
    let dur = a.duration();
    let level = timeline::active(&e.chapters, pos, false);
    let marker = level.and_then(|i| e.chapters.get(i));
    let art = if a.lib.chapter_art {
        timeline::active(&e.chapters, pos, true)
            .map(|i| e.chapters[i].art.as_str())
            .filter(|s| !s.is_empty())
    } else {
        None
    };
    let episode = if !e.details.portrait.is_empty() {
        &e.details.portrait
    } else if !s.details.portrait.is_empty() && e.art.is_empty() {
        &s.details.portrait
    } else {
        e.cover(s)
    };
    let url = art.unwrap_or(episode);
    let mut src = url;
    let mut image = a.art.get(src, 720);
    if image.is_none() && src != episode {
        image = a.art.get(episode, 720);
        src = episode
    }
    if image.is_none() && src != s.info.art {
        image = a.art.get(&s.info.art, 720);
        src = &s.info.art
    }
    let tint = image.as_ref().map(|v| v.color()).unwrap_or(0xff332840);
    let unique = id(src)
        ^ image
            .as_ref()
            .map(|v| (v.px.len() as u64).rotate_left(12))
            .unwrap_or_default();
    p.background(unique, image.as_deref(), tint);
    if let P::Sheet(sheet) = a.page() {
        panel(p, a, k, sheet, tint);
        return;
    }
    if image.is_none() {
        p.icon(I::Flower, 360, 481, 179, LILAC);
        let t = p.fit(&s.info.title, 590, 40, BOLD);
        p.center(&t, 360, 635, 40, BOLD, GLOW);
    }
    for (x, icon, act) in [(66, I::Down, A::Back), (652, I::More, A::Go(P::More(k)))] {
        p.c.round_rect_alpha(rect(x - 35, 88, 70, 70), 35., 0xff0b0c0f, 0.58);
        p.tool(icon, x, 123, 39, INK, act)
    }
    let lines = p.wrap(&e.title, 555, 48, BOLD, 2);
    for (i, line) in lines.iter().rev().enumerate() {
        p.text(line, 39, 991 - i as i32 * 55, 48, BOLD, INK)
    }
    p.hit(rect(35, 894, 555, 110), A::Go(P::Episode(k)));
    let marked = a
        .lib
        .get(k)
        .is_some_and(|h| h.marks.iter().any(|m| m.abs_diff(pos) < 1000));
    p.tool(
        I::Mark(marked),
        647,
        974,
        51,
        if marked { LILAC } else { INK },
        A::Bookmark(k),
    );
    let name = p.fit(&s.info.title, 499, 33, MED);
    let width = p.width(&name, 33, MED);
    p.text(&name, 40, 1047, 33, MED, LILAC);
    p.icon(I::Next, 60 + width, 1035, 23, LILAC);
    p.hit(rect(28, 1006, 549, 65), A::Show(s.info.clone()));
    if !e.transcripts.is_empty() {
        p.tool(I::Text, 646, 1041, 37, INK, A::Read(k, 0))
    }
    scrub(p, e, pos, dur, 1107);
    if let Some((error, offer_restart)) = &a.failed_audio {
        if *offer_restart {
            let r = rect(157, 1139, 406, 55);
            p.round(r, 26, 0xff34283f);
            p.center("Can’t seek · Play from start", 360, 1168, 25, MED, LILAC);
            p.hit(r, A::PlayAt(k, 0))
        } else {
            let s = p.fit(error, 625, 25, MED);
            p.center(&s, 360, 1190, 25, MED, WARN)
        }
    } else if a.headset.interrupted() {
        p.center("Press Play to resume", 360, 1160, 23, MED, SOFT)
    } else if a.buffering() {
        p.center("Buffering…", 360, 1160, 25, MED, SOFT)
    } else if let Some(timer) = a.timer {
        let remain = match timer {
            Snooze::At(at) => at.saturating_sub(a.now),
            Snooze::Boundary(end) => end.saturating_sub(pos),
        };
        p.center(
            &format!("Sleep in {}", clock(remain)),
            360,
            1160,
            24,
            MED,
            LILAC,
        )
    }
    transport(p, a, 1272, true);
    let has = e.chapters.iter().any(|c| !c.hidden);
    let tab = if has { Sheet::Chapters } else { Sheet::Notes };
    let boxr = rect(24, 1395, 672, 140);
    let cy = (boxr.y0 + boxr.y1) / 2;
    p.c.round_rect_alpha(boxr, 29., 0xffa7a4b3, 0.27);
    p.c.round_rect_alpha(boxr.inset(2), 27., 0xff212326, 0.92);
    let mut lx = 124;
    if let Some(ch) = marker.filter(|ch| !ch.art.is_empty()) {
        p.cover(&mut a.art, &ch.art, &ch.title, 44, cy - 50, 100, 16);
        lx = 166;
    } else {
        p.icon(if has { I::Bars } else { I::Text }, 76, cy, 45, LILAC)
    }
    let caption = if let Some(i) = level {
        let index = e.chapters[..=i].iter().filter(|c| !c.hidden).count();
        format!(
            "Chapter {index} of {}",
            e.chapters.iter().filter(|c| !c.hidden).count()
        )
    } else if has {
        "Chapters".to_owned()
    } else if a.chapter_loading.contains(&k) {
        "Checking chapters…".into()
    } else {
        "Episode".to_owned()
    };
    let name = marker
        .map(|c| c.title.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or(if has {
            "All chapters"
        } else {
            "Notes and queue"
        });
    chapter_summary(p, &caption, name, lx, cy);
    p.icon(I::Next, 645, cy, 31, INK);
    p.hit(boxr, A::Go(P::Sheet(tab)));
}

fn chapter_summary(p: &mut Paint, caption: &str, title: &str, x: i32, cy: i32) {
    let width = 596 - x;
    let lines = p.wrap(title, width, 29, BOLD, 2);
    let Some(first) = lines.first() else { return };
    let size = if lines.len() == 1 && p.width(first, 33, BOLD) <= width {
        33
    } else {
        29
    };

    // Center the visible text as one block, including the descenders on the last line.
    let (top, bottom) = p.ink_y(caption, 27, REG);
    let (first_top, mut last_bottom) = p.ink_y(first, size, BOLD);
    if let Some(second) = lines.get(1) {
        last_bottom = 35 + p.ink_y(second, size, BOLD).1;
    }
    let title_base = bottom + 9 - first_top;
    let base = cy - (top + title_base + last_bottom) / 2;
    p.text(caption, x, base, 27, REG, SOFT);
    for (i, line) in lines.iter().enumerate() {
        p.text(line, x, base + title_base + i as i32 * 35, size, BOLD, INK);
    }
}

fn scrub(p: &mut Paint, e: &Episode, pos: u64, dur: u64, y: i32) {
    let f = if dur > 0 {
        (pos as f32 / dur as f32).min(1.)
    } else {
        0.
    };
    let r = rect(40, y - 5, 640, 10);
    p.progress(r, f, 0xff77757e, LILAC);
    if dur > 0 {
        for marker in e.chapters.iter().filter(|c| !c.hidden && c.start < dur) {
            let x = 40 + (640. * marker.start as f32 / dur as f32) as i32;
            p.round(rect(x - 1, y - 10, 3, 20), 1, SOFT);
        }
        p.disk(40 + (640. * f) as i32, y, 14, LILAC);
        p.hit(rect(25, y - 31, 670, 63), A::Slide(dur));
    }
    p.text(&clock(pos), 39, y + 59, 26, MED, INK);
    p.right(
        &if dur > 0 {
            clock(dur)
        } else {
            "–:––".into()
        },
        681,
        y + 59,
        26,
        MED,
        SOFT,
    );
}
fn skip(p: &mut Paint, x: i32, y: i32, back: bool) {
    let w = 4.;
    let dir = if back { -1 } else { 1 };
    let rad = 29.;
    p.c.arc(
        x as f32,
        y as f32,
        rad,
        w,
        -std::f32::consts::PI,
        if back { 1.65 } else { 0.91 },
        INK,
    );
    p.c.arc(
        x as f32,
        y as f32,
        rad,
        w,
        if back { 2.27 } else { 1.49 },
        std::f32::consts::PI,
        INK,
    );
    p.line((x - dir * 3, y - 29), (x - dir * 14, y - 39), 4, INK);
    p.line((x - dir * 3, y - 29), (x - dir * 14, y - 19), 4, INK);
    p.center(if back { "15" } else { "30" }, x, y + 2, 22, BOLD, INK);
    p.hit(
        rect(x - 54, y - 54, 108, 108),
        if back {
            A::Jump(-15000)
        } else {
            A::Jump(30000)
        },
    )
}
fn transport(p: &mut Paint, a: &App, y: i32, big: bool) {
    let label = speed(a.lib.speed);
    p.center(
        &label,
        79,
        y,
        if label.len() > 5 { 29 } else { 35 },
        BOLD,
        INK,
    );
    p.hit(rect(15, y - 60, 125, 122), A::Go(P::Speed));
    skip(p, 201, y, true);
    skip(p, 520, y, false);
    p.icon(
        I::Timer,
        641,
        y,
        55,
        if a.timer.is_some() { LILAC } else { INK },
    );
    p.hit(rect(585, y - 60, 120, 120), A::Go(P::Timer));
    let radius = if big { 68 } else { 58 }
        - if p.pressed == Some(A::TogglePlay) {
            5
        } else {
            0
        };
    p.disk(360, y, radius, LILAC);
    p.icon(
        if a.playing() { I::Pause } else { I::Play },
        360,
        y,
        if big { 60 } else { 54 },
        DARK,
    );
    p.hit(rect(282, y - 75, 156, 150), A::TogglePlay)
}
fn panel_header(p: &mut Paint, a: &mut App, k: Key, tint: u32) {
    let Some((s, e)) = a.catalog.pair(k) else {
        return;
    };
    let active = a.lib.current == Some(k);
    let base = mix(TILE, tint, 0.14);
    p.c.round_rect(rect(0, 122, 720, 1600), 55., base);
    p.c.gradient(rect(0, 206, 720, 930), base, BG);
    p.c.fill(rect(0, 1136, 720, 465), BG);
    p.round(rect(326, 152, 68, 8), 4, 0xff99989c);
    p.hit(rect(0, 0, 720, 205), A::Back);
    p.episode_cover(&mut a.art, s, e, 37, 216, 134, 19);
    p.label(&e.title, 195, 254, 387, 33, BOLD, INK);
    p.label(&s.info.title, 195, 301, 390, 28, MED, LILAC);
    p.hit(rect(22, 197, 545, 167), A::Back);
    let action = if active { A::TogglePlay } else { A::Play(k) };
    p.tool(
        if active && a.playing() {
            I::Pause
        } else {
            I::Play
        },
        643,
        257,
        52,
        INK,
        action,
    );
    let f = if active && a.duration() > 0 {
        a.preview_position.unwrap_or_else(|| a.position()) as f32 / a.duration() as f32
    } else {
        0.
    };
    p.progress(rect(195, 330, 483, 9), f, 0xff66666b, LILAC);
    if active && a.duration() > 0 {
        p.disk(195 + (483. * f.min(1.)) as i32, 334, 12, LILAC);
        p.hit(rect(185, 304, 509, 65), A::Slide(a.duration()));
    }
}
fn panel(p: &mut Paint, a: &mut App, k: Key, sheet: Sheet, tint: u32) {
    panel_header(p, a, k, tint);
    let Some((s, e)) = a.catalog.pair(k) else {
        return;
    };
    let pos = a.preview_position.unwrap_or_else(|| a.position());
    let dur = a.duration();
    let mut tabs = vec![(Sheet::Notes, "Notes"), (Sheet::Queue, "Queue")];
    let has = e.chapters.iter().any(|ch| !ch.hidden);
    if has {
        tabs.insert(0, (Sheet::Chapters, "Chapters"))
    }
    let selected = if sheet == Sheet::Chapters && !has {
        Sheet::Notes
    } else {
        sheet
    };
    let width = 672 / tabs.len() as i32;
    p.c.fill(rect(24, 481, 672, 2), LINE);
    for (i, (tab, name)) in tabs.into_iter().enumerate() {
        let x = 24 + i as i32 * width;
        let on = selected == tab;
        p.center(
            name,
            x + width / 2,
            428,
            33,
            if on { BOLD } else { REG },
            if on { INK } else { SOFT },
        );
        if on {
            p.round(rect(x, 477, width, 6), 3, LILAC)
        }
        p.hit(rect(x, 389, width, 94), A::Go(P::Sheet(tab)))
    }
    p.clip(486, 1379);
    let mut y = 505 - a.nav.y;
    match selected {
        Sheet::Chapters => {
            let active = timeline::active(&e.chapters, pos, false);
            for (i, c) in e.chapters.iter().enumerate().filter(|(_, c)| !c.hidden) {
                let on = Some(i) == active;
                let h = if c.art.is_empty() { 123 } else { 134 };
                if y + h > 486 && y < 1380 {
                    if on {
                        p.round(rect(21, y, 678, h - 4), 18, 0xff333337)
                    }
                    let mut x = 48;
                    if !c.art.is_empty() {
                        p.cover(&mut a.art, &c.art, &c.title, 39, y + 17, 94, 16);
                        x = 156;
                    }
                    if on && x == 48 {
                        p.icon(I::Bars, 68, y + h / 2 - 4, 39, LILAC);
                        x = 111;
                    }
                    chapter_name(
                        p,
                        &c.title,
                        x,
                        y + h / 2 - if on { 6 } else { 1 },
                        524 - x,
                        30,
                        if on { BOLD } else { MED },
                    );
                    p.right(
                        &clock(c.start),
                        675,
                        y + h / 2 + 8,
                        27,
                        MED,
                        if on { LILAC } else { SOFT },
                    );
                    if on {
                        let next = c
                            .end
                            .or_else(|| {
                                e.chapters[i + 1..]
                                    .iter()
                                    .find(|m| !m.hidden)
                                    .map(|m| m.start)
                            })
                            .unwrap_or(dur);
                        if next > c.start {
                            p.progress(
                                rect(x, y + h - 17, 513 - x, 6),
                                (pos - c.start) as f32 / (next - c.start) as f32,
                                0xff63626a,
                                LILAC,
                            )
                        }
                    } else {
                        p.rule(40, y + h - 1)
                    }
                    p.hit(rect(23, y, 676, h), A::Seek(c.start));
                }
                y += h;
                if on && !c.link.is_empty() {
                    y = row(
                        p,
                        y,
                        I::Arrow,
                        "Chapter link",
                        "",
                        A::OpenLink(c.link.clone()),
                    )
                }
            }
        }
        Sheet::Notes => {
            if !e.transcripts.is_empty() {
                y = row(
                    p,
                    y,
                    I::Text,
                    "Transcript",
                    "Read along or search",
                    A::Read(k, 0),
                )
            }
            y = row(
                p,
                y,
                I::Mic,
                "Episode details",
                &s.info.title,
                A::Go(P::Episode(k)),
            );
            if !e.notes().is_empty() {
                y = p.paragraph(e.notes(), 44, y + 74, 622, 32, REG, SOFT, 550)
            }
            y = detail::people(p, &mut a.art, e.credits(s), y + 20);
        }
        Sheet::Queue => {
            if a.lib.queue.is_empty() {
                blank(
                    p,
                    740,
                    I::Queue,
                    "Nothing queued",
                    &["Choose another episode to play next."],
                );
                p.pill(
                    rect(149, 1020, 422, 84),
                    "Browse shows",
                    false,
                    A::Tab(P::Home),
                );
            } else {
                y = queue_rows(p, a, y, 1380)
            }
        }
    }
    end(a, y, 1380);
    p.c.reset_clip();
    p.rule(38, 1381);
    transport(p, a, 1485, false)
}
fn reader(p: &mut Paint, a: &mut App, k: Key) {
    panel_header(p, a, k, 0xff343032);
    let active = a.lib.current == Some(k);
    let pos = a.preview_position.unwrap_or_else(|| a.position());
    let Some(r) = a.reading.as_ref().filter(|r| r.key == k) else {
        title(p, "Transcript");
        return;
    };
    p.text("Transcript", 38, 469, 52, BOLD, INK);
    if a.catalog
        .episode(k)
        .is_some_and(|e| e.transcripts.len() > 1)
    {
        p.tool(I::More, 542, 449, 38, SOFT, A::Go(P::Languages(k)))
    }
    p.tool(
        if r.find { I::Close } else { I::Find },
        644,
        449,
        40,
        INK,
        A::TextSearch,
    );
    if r.busy {
        p.center("Loading transcript…", 360, 790, 33, MED, SOFT);
        return;
    }
    if !r.error.is_empty() {
        p.center(&r.error, 360, 724, 29, MED, WARN);
        p.pill(rect(178, 820, 360, 85), "Retry", false, A::Read(k, 0));
        return;
    }
    if r.find {
        query(p, a, 510, "Search transcript")
    }
    let top = if r.find { 624 } else { 516 };
    let synced = r.cues.iter().any(|q| q.start.is_some());
    let bottom = if a.keyboard {
        KEYBOARD_TOP
    } else if synced {
        1362
    } else {
        1548
    };
    let focus = active.then(|| timeline::cue_at(&r.cues, pos)).flatten();
    let term = r.query.trim().to_lowercase();
    // Use measured line breaks for both the highlighted and inactive cue.
    // The layout stays still as the playhead advances and long cues remain readable.
    let heights = r.heights.get_or_init(|| {
        r.cues
            .iter()
            .map(|c| {
                let n = p.wrap(&c.words, 631, 39, BOLD, usize::MAX).len().max(1) as i32;
                (if synced { 107 } else { 58 }) + n * 51
            })
            .collect()
    });
    let mut rows = Vec::new();
    let mut total = 0;
    let mut focus_y = 0;
    for (i, cue) in r.cues.iter().enumerate() {
        if !term.is_empty()
            && !cue.words.to_lowercase().contains(&term)
            && !cue.person.to_lowercase().contains(&term)
        {
            continue;
        }
        let h = heights[i];
        if focus == Some(i) {
            focus_y = total
        }
        rows.push((i, total, h));
        total += h;
    }
    a.max_scroll = (total + top - bottom + 45).max(0);
    if r.follow && focus.is_some() {
        a.nav.y = (focus_y - 190).clamp(0, a.max_scroll)
    }
    p.clip(top, bottom);
    if rows.is_empty() {
        p.center("No matching text", 360, top + 130, 30, MED, DIM)
    }
    for (i, off, h) in rows {
        let y = top + off - a.nav.y;
        if y + h <= top {
            continue;
        }
        if y >= bottom {
            break;
        }
        let cue = &r.cues[i];
        let on = Some(i) == focus;
        if let Some(t) = cue.start {
            let mut caption = clock(t);
            if !cue.person.is_empty() {
                caption.push_str("  ·  ");
                caption.push_str(&cue.person)
            }
            p.label(
                &caption,
                41,
                y + 50,
                622,
                28,
                if on { BOLD } else { MED },
                if on { LILAC } else { SOFT },
            );
            p.hit(rect(23, y, 670, h), A::PlayAt(k, t));
        }
        for (j, line) in p
            .wrap(&cue.words, 631, 39, BOLD, usize::MAX)
            .iter()
            .enumerate()
        {
            p.text(
                line,
                40,
                y + if synced { 111 } else { 53 } + 51 * j as i32,
                if on { 39 } else { 38 },
                if on { BOLD } else { REG },
                if on { INK } else { SOFT },
            );
        }
        p.rule(39, y + h - 1)
    }
    p.c.reset_clip();
    if !a.keyboard && synced {
        let (label, action) = if !active {
            ("Play episode", A::PlayAt(k, a.lib.resume(k)))
        } else if r.follow {
            ("Stop following", A::TrackText)
        } else {
            ("Follow audio", A::TrackText)
        };
        p.pill(Rect::new(125, 1420, 595, 1516), label, true, action);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chapter_caption_and_title_share_the_card_center() {
        let mut p = Paint::new();
        for x in [124, 166] {
            // Leading icon or chapter artwork.
            for (caption, title, rows) in [
                ("Episode", "Notes and queue", 2),
                ("Checking chapters…", "Notes and queue", 2),
                ("Chapter 1 of 5", "Opening", 2),
                ("Chapter 3 of 22", "Patent Medicines & the Birth of an Industry", 3),
                ("Chapter 11 of 28", "Éléphants, typography and the history of publishing in a very long chapter title", 3),
            ] {
                p.clear();
                chapter_summary(&mut p, caption, title, x, 1465);
                let mut bands: Vec<(i32, i32)> = Vec::new();
                for (y, row) in p.c.px.as_chunks::<{ W as usize }>().0.iter().enumerate() {
                    if row.iter().all(|&c| c == BG) { continue }
                    assert!(row[..x as usize].iter().chain(&row[598..]).all(|&c| c == BG));
                    let y = y as i32;
                    match bands.last_mut() {
                        // Accent marks can sit one blank scanline above a capital.
                        Some((_, end)) if y <= *end + 1 => *end = y + 1,
                        _ => bands.push((y, y + 1)),
                    }
                }
                assert_eq!(bands.len(), rows, "{title}: {bands:?}");
                let above = bands[0].0 - 1395;
                let below = 1535 - bands.last().unwrap().1;
                assert!(above >= 16 && (above - below).abs() <= 2, "{title}: {bands:?}");
            }
        }
    }
}
