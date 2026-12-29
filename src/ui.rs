//! Mobile views. The content clip, scroll extent and hit regions always agree.
use crate::{
    app::{Action as A, App, Collection, Flag, Page as P, Sheet, TOPICS},
    art::Art,
    canvas::mix,
    model::*,
    paint::*,
    timeline,
};
use std::sync::atomic::Ordering::Relaxed;
mod browse;
mod detail;
mod library;
mod player;
mod quality;

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const KEYBOARD_TOP: i32 = violet::keyboard::TOP;
#[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
const KEYBOARD_TOP: i32 = 1012; // Host preview of the pinned 720 × 1600 keyboard.

/// Pure idle animation. Preserve the controls, glyphs and hit areas below it.
pub fn orbit_frame(p: &mut Paint, a: &mut App) -> crate::canvas::Rect {
    let area = rect(0, 84, W, 705);
    p.c.set_clip(area);
    browse::welcome_art(p, a);
    p.c.reset_clip();
    area
}
pub fn draw(p: &mut Paint, a: &mut App) {
    p.now = a.now;
    p.moving = !a.lib.reduced_motion;
    p.clear();
    a.art.begin();
    let has_player = a.current().is_some();
    let bottom = if a.keyboard {
        KEYBOARD_TOP
    } else if has_player {
        1284
    } else {
        1434
    };
    let page = a.page();
    a.max_scroll = 0;
    a.max_x = 0;
    if a.blocked {
        p.icon(I::Flower, 360, 540, 114, LILAC);
        p.center("Library unavailable", 360, 730, 46, BOLD, INK);
        p.center(
            "Your existing data has been left untouched.",
            360,
            815,
            27,
            REG,
            SOFT,
        );
        p.pill(rect(80, 950, 560, 86), "Try again", true, A::Retry);
        return;
    }
    match page {
        P::Welcome | P::Topics | P::Picks => browse::tour(p, a),
        P::Player | P::Sheet(_) | P::Reader(_) => player::draw(p, a),
        P::Home | P::Search | P::SearchFeed => browse::draw(p, a, bottom),
        P::Show(_) | P::Episode(_) | P::About(_) => detail::draw(p, a, bottom),
        _ => library::draw(p, a, bottom),
    }
    p.c.reset_clip();
    if !a.keyboard
        && !matches!(
            page,
            P::Player | P::Reader(_) | P::Sheet(_) | P::Welcome | P::Topics | P::Picks
        )
    {
        if has_player {
            mini(p, a)
        }
        if a.lib.onboarded {
            tabs(p, a)
        }
    }
    if let Some(problem) = &a.first_error {
        p.pill(rect(26, 85, 668, 72), problem, false, A::Retry)
    }
    if !a.toast.is_empty() {
        let y = if matches!(page, P::Player | P::Sheet(_) | P::Reader(_)) {
            1148
        } else {
            bottom - 100
        };
        p.round(rect(28, y, 664, 82), 30, 0xff39373e);
        p.label(
            &a.toast,
            56,
            y + 51,
            if a.undo.is_some() { 463 } else { 606 },
            26,
            MED,
            INK,
        );
        if a.undo.is_some() {
            p.right("Undo", 660, y + 51, 26, BOLD, LILAC);
            p.hit(rect(532, y, 155, 80), A::Undo);
        }
    }
    a.nav.y = a.nav.y.min(a.max_scroll);
    a.nav.x = a.nav.x.min(a.max_x);
}
pub fn title(p: &mut Paint, name: &str) {
    p.c.fill(rect(0, 0, W, 184), BG);
    p.tool(I::Back, 60, 129, 39, INK, A::Back);
    let text = p.fit(name, 486, 37, BOLD);
    p.center(&text, 360, 128, 37, BOLD, INK)
}
fn mini(p: &mut Paint, a: &mut App) {
    let Some(k) = a.lib.current else { return };
    let Some((show, e)) = a.catalog.pair(k) else {
        return;
    };
    let y = 1294;
    p.c.fill(rect(0, y - 7, W, 159), BG);
    p.round(rect(22, y, 676, 142), 28, 0xff414145);
    p.round(rect(23, y + 1, 674, 140), 27, FLOAT);
    p.episode_cover(&mut a.art, show, e, 43, y + 19, 104, 16);
    p.label(&e.title, 170, y + 60, 400, 31, BOLD, INK);
    let pos = a.position() as f32 / a.duration().max(1) as f32;
    if a.buffering() {
        p.text("Buffering…", 170, y + 105, 24, REG, LILAC)
    } else if a.failed_audio.is_some() {
        p.text("Tap play to retry", 170, y + 105, 24, REG, WARN)
    } else {
        p.progress(rect(171, y + 92, 384, 8), pos, 0xff65636d, LILAC)
    }
    p.hit(rect(22, y, 676, 142), A::Mini);
    p.icon(
        if a.playing() { I::Pause } else { I::Play },
        631,
        y + 70,
        52,
        INK,
    );
    p.hit(rect(568, y, 130, 142), A::TogglePlay);
}
fn tabs(p: &mut Paint, a: &App) {
    let active = match a.page() {
        P::Queue => P::Queue,
        P::Library | P::Collection(_) | P::Settings | P::Regions | P::Backup | P::Import => {
            P::Library
        }
        _ => a
            .stack
            .first()
            .map(|n| n.page)
            .filter(|p| matches!(p, P::Library | P::Queue))
            .unwrap_or(P::Home),
    };
    p.c.fill(rect(0, 1440, 720, 160), BG);
    for (i, (name, icon, page)) in [
        ("Home", I::Flower, P::Home),
        ("Queue", I::Queue, P::Queue),
        ("Library", I::Library, P::Library),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 120 + i as i32 * 240;
        let color = if active == page { LILAC } else { INK };
        let bounce = if active == page && p.moving {
            (4. * ((a.now.saturating_sub(a.changed).min(190) as f32 / 190.) * std::f32::consts::PI)
                .sin()) as i32
        } else {
            0
        };
        p.icon(icon, x, 1499 - bounce, 49, color);
        p.center(
            name,
            x,
            1550,
            26,
            if active == page { BOLD } else { MED },
            color,
        );
        p.hit(rect(x - 119, 1440, 238, 144), A::Tab(page));
    }
}
fn end(a: &mut App, y: i32, bottom: i32) {
    a.max_scroll = (y + a.nav.y - bottom + 28).max(0);
}
fn row(p: &mut Paint, y: i32, icon: I, label: &str, detail: &str, act: A) -> i32 {
    let h = if detail.is_empty() { 98 } else { 122 };
    if y + h >= p.c.clip().y0 && y < p.c.clip().y1 {
        p.icon(icon, 65, y + h / 2, 38, LILAC);
        p.label(
            label,
            112,
            y + if detail.is_empty() { 60 } else { 52 },
            492,
            31,
            MED,
            INK,
        );
        if !detail.is_empty() {
            p.label(detail, 112, y + 90, 488, 24, REG, DIM)
        }
        p.icon(I::Next, 650, y + h / 2, 25, DIM);
        p.hit(rect(22, y, 674, h), act);
        p.rule(112, y + h - 1);
    }
    y + h
}
fn toggle(p: &mut Paint, y: i32, name: &str, value: bool, action: A) -> i32 {
    p.label(name, 40, y + 59, 498, 30, MED, INK);
    switch(p, y + 50, value);
    p.hit(rect(22, y, 674, 100), action);
    p.rule(40, y + 98);
    y + 100
}
fn switch(p: &mut Paint, cy: i32, value: bool) {
    p.round(
        rect(579, cy - 27, 98, 54),
        27,
        if value { LILAC } else { LINE },
    );
    p.disk(
        if value { 649 } else { 606 },
        cy,
        21,
        if value { DARK } else { SOFT },
    );
}
fn chapter_name(p: &mut Paint, name: &str, x: i32, cy: i32, width: i32, size: i32, font: usize) {
    let title = if name.is_empty() {
        "Untitled chapter"
    } else {
        name
    };
    let lines = p.wrap(title, width, size, font, 2);
    let start = cy + size / 3 - if lines.len() > 1 { size * 3 / 5 } else { 0 };
    for (i, line) in lines.iter().enumerate() {
        p.text(line, x, start + i as i32 * size * 6 / 5, size, font, INK)
    }
}
fn blank(p: &mut Paint, y: i32, icon: I, name: &str, lines: &[&str]) {
    p.icon(icon, 360, y, 75, LILAC);
    p.center(name, 360, y + 108, 40, BOLD, INK);
    for (i, s) in lines.iter().enumerate() {
        p.center(s, 360, y + 180 + 44 * i as i32, 28, REG, SOFT)
    }
}
fn query(p: &mut Paint, a: &App, y: i32, hint: &str) {
    p.round(rect(37, y, 646, 86), 30, TILE);
    p.icon(I::Find, 80, y + 43, 34, SOFT);
    let text = a.input();
    let mut s = text;
    if s.is_empty() {
        p.label(hint, 117, y + 53, 477, 28, REG, DIM)
    } else {
        let mut length = 0.;
        for (i, ch) in text.char_indices().rev() {
            length += p.width(&ch.to_string(), 29, REG) as f32;
            if length > 468. {
                s = &text[i + ch.len_utf8()..];
                break;
            }
        }
        p.text(s, 117, y + 54, 29, REG, INK);
        p.tool(I::Close, 638, y + 43, 31, DIM, A::Clear);
    }
    if a.keyboard {
        let x = 119 + p.width(s, 29, REG);
        p.round(rect(x, y + 23, 3, 40), 1, LILAC)
    }
    p.hit(rect(37, y, 560, 86), A::Focus);
}
fn show_row(p: &mut Paint, art: &mut Art, info: &Listing, followed: bool, y: i32) -> i32 {
    if y + 150 > p.c.clip().y0 && y < p.c.clip().y1 {
        p.cover(art, &info.art, &info.title, 39, y + 18, 112, 19);
        p.label(&info.title, 176, y + 62, 396, 32, BOLD, INK);
        let sub = if info.author.is_empty() {
            info.topics
                .first()
                .map(String::as_str)
                .unwrap_or("RSS feed")
        } else {
            &info.author
        };
        p.label(sub, 176, y + 103, 389, 26, REG, SOFT);
        p.hit(rect(25, y, 544, 148), A::Show(info.clone()));
        p.disk(633, y + 73, 35, if followed { LILAC } else { FLOAT });
        p.tool(
            if followed { I::Check } else { I::Plus },
            633,
            y + 73,
            39,
            if followed { DARK } else { LILAC },
            A::Follow(info.clone()),
        );
        p.rule(176, y + 148);
    }
    y + 150
}
fn episode_line(p: &mut Paint, a: &mut App, k: Key, y: i32, archive: bool) -> i32 {
    let h = if archive { 164 } else { 184 };
    if y + h <= p.c.clip().y0 || y >= p.c.clip().y1 {
        return y + h;
    }
    let Some((s, e)) = a.catalog.pair(k) else {
        return y;
    };
    let size = if archive { 118 } else { 148 };
    let x = 38 + size + 26;
    p.episode_cover(&mut a.art, s, e, 38, y + (h - size) / 2, size, 16);
    let history = a.lib.get(k);
    let played = history.is_some_and(|h| h.played);
    let stamp = if archive {
        date(e.published)
    } else {
        s.info.title.clone()
    };
    let mut sub = if e.kind == "Scheduled" {
        "Scheduled".into()
    } else if played {
        "Played".into()
    } else if let Some(v) = history.filter(|v| v.position > 1000 && e.duration > v.position) {
        format!("{} left", length(e.duration - v.position))
    } else if e.duration == 0 {
        date(e.published)
    } else {
        length(e.duration)
    };
    if history.is_some_and(|h| h.offline != 0) {
        sub = format!("{sub}  ·  Downloaded")
    }
    let center = y + h / 2;
    let size = if archive { 30 } else { 32 };
    let lines = p.wrap(&e.title, 589 - x, size, BOLD, 2);
    let dy = if lines.len() > 1 { 18 } else { 0 };
    p.label(&stamp, x, center - 32 - dy, 578 - x, 24, REG, SOFT);
    for (i, line) in lines.iter().enumerate() {
        p.text(
            line,
            x,
            center + 9 - dy + 36 * i as i32,
            size,
            BOLD,
            if played { DIM } else { INK },
        )
    }
    p.label(
        &sub,
        x,
        center + 49 + dy,
        592 - x,
        24,
        REG,
        if played { DIM } else { SOFT },
    );
    p.hit(rect(24, y, 553, h), A::Go(P::Episode(k)));
    if e.playable().is_some() {
        let (icon, act) = if a.lib.current == Some(k) {
            (if a.playing() { I::Bars } else { I::Play }, A::Mini)
        } else if a.lib.queue.contains(&k) {
            (I::Check, A::Dequeue(k))
        } else {
            (I::Add, A::Queue(k, false))
        };
        p.tool(
            icon,
            641,
            center,
            42,
            if matches!(icon, I::Add) { INK } else { LILAC },
            act,
        );
    }
    p.rule(38, y + h - 1);
    y + h
}
pub fn queue_rows(p: &mut Paint, a: &mut App, mut y: i32, bottom: i32) -> i32 {
    let n = a.lib.queue.len();
    for (i, &k) in a.lib.queue.iter().enumerate() {
        if y >= bottom {
            y += (n - i) as i32 * 154;
            break;
        }
        if y + 154 > p.c.clip().y0 {
            if let Some((s, e)) = a.catalog.pair(k) {
                p.episode_cover(&mut a.art, s, e, 38, y + 18, 114, 16);
                let lines = p.wrap(&e.title, 329, 28, BOLD, 2);
                let dy = if lines.len() > 1 { 15 } else { 0 };
                p.label(&s.info.title, 176, y + 48 - dy, 312, 23, REG, SOFT);
                for (i, line) in lines.iter().enumerate() {
                    p.text(line, 176, y + 85 - dy + 32 * i as i32, 28, BOLD, INK)
                }
                p.text(&length(e.duration), 176, y + 120 + dy, 22, REG, DIM);
                p.hit(rect(20, y, 484, 154), A::Go(P::Episode(k)));
            } else {
                p.text("Restoring episode…", 45, y + 88, 28, REG, SOFT)
            }
            p.tool(I::Close, 549, y + 77, 32, DIM, A::Dequeue(k));
            p.tool(I::Grip, 645, y + 77, 43, SOFT, A::Grip(k));
            p.rule(38, y + 152);
        }
        y += 154;
    }
    y
}
