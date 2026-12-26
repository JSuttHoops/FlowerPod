use super::*;
use crate::bloom::{Bloom, CENTER};
pub(super) fn welcome_art(p: &mut Paint, a: &mut App) {
    let frame = Bloom::at(a.animate_welcome().then(|| a.now.saturating_sub(a.changed)));
    p.c.gradient(rect(0, 0, W, 900), 0xff272033, BG);
    let (x, y) = CENTER;
    // An understated guide behind the covers keeps the orbit legible.
    for n in 0..132 {
        let (s, c) = (std::f32::consts::TAU * n as f32 / 132.).sin_cos();
        p.c.circle(x as f32 + 258. * c, y as f32 + 250. * s, 1.55, 0xff504358)
    }
    frame.mark(&mut p.c, x, y, 263, LILAC);
    for (i, &index) in [0, 2, 4, 1, 3, 5].iter().enumerate() {
        let Some(item) = a.picks.get(index) else {
            continue;
        };
        let r = frame.cover(i);
        let radius = r.width() / 5;
        let band = r.inset(-3);
        p.c.round_rect_alpha(
            rect(
                band.x0 - 3,
                band.y0 + 3,
                band.width() + 6,
                band.height() + 4,
            ),
            (radius + 6) as f32,
            0xff090710,
            0.36,
        );
        p.round(band, radius + 3, 0xff473c53);
        if let Some(img) = a.art.get(&item.art, crate::art::THUMB) {
            img.draw(&mut p.c, r, radius)
        } else {
            p.placeholder(r, radius, &item.title)
        }
    }
    if a.lib.onboarded {
        if p.pressed == Some(A::Back) {
            p.disk(648, 128, 35, FLOAT);
        }
        p.icon(I::Close, 648, 128, 36, SOFT);
    }
}
pub fn tour(p: &mut Paint, a: &mut App) {
    let welcome = a.page() == P::Welcome;
    if welcome {
        welcome_art(p, a);
        if a.lib.onboarded {
            p.hit(rect(608, 88, 80, 80), A::Back);
        }
        p.center("FlowerPod", 360, 861, 82, BOLD, INK);
        p.center("Follow your favorite shows.", 360, 965, 36, MED, SOFT);
        p.center("Pick up where you left off.", 360, 1016, 36, MED, SOFT);
        p.center("Your library stays on this phone.", 360, 1156, 26, REG, DIM);
        p.pill(rect(53, 1280, 614, 96), "Get started", true, A::Start);
        p.center("Import subscriptions", 360, 1459, 30, MED, LILAC);
        p.hit(rect(48, 1407, 624, 97), A::Go(P::Backup));
        return;
    }
    let topics = a.page() == P::Topics;
    let touring = a.touring();
    p.tool(I::Back, 60, 128, 38, INK, A::Back);
    if touring {
        p.right("Skip", 675, 140, 30, MED, SOFT);
        p.hit(rect(552, 88, 144, 82), A::Skip);
        for j in 0..2 {
            p.round(
                rect(284 + j * 83, 122, 70, 8),
                4,
                if j == 0 || !topics { LILAC } else { LINE },
            )
        }
    }
    if topics {
        p.text("What sounds", 42, 299, 70, BOLD, INK);
        p.text("good to you?", 42, 379, 70, BOLD, INK);
        p.text("Pick as many topics as you like.", 43, 468, 31, REG, SOFT);
        p.text("You can change these anytime.", 43, 513, 31, REG, SOFT);
        for (i, t) in TOPICS.iter().enumerate() {
            let (x, y) = (42 + i as i32 % 2 * 325, 605 + i as i32 / 2 * 110);
            let on = a.lib.interests.iter().any(|s| s == t);
            let act = A::Choose(t.to_string());
            let r = rect(x, y, 307, 88);
            let bump = if p.pressed.as_ref() == Some(&act) {
                3
            } else {
                0
            };
            p.round(r.inset(bump), 40, if on { LILAC } else { TILE });
            p.text(
                t,
                x + 27,
                y + 55,
                29,
                if on { BOLD } else { MED },
                if on { DARK } else { INK },
            );
            p.icon(
                if on { I::Check } else { I::Plus },
                x + 259,
                y + 44,
                30,
                if on { DARK } else { DIM },
            );
            p.hit(r, act);
        }
        p.pill(
            rect(42, 1290, 636, 96),
            if touring { "Choose shows" } else { "Done" },
            true,
            if touring { A::Go(P::Picks) } else { A::Finish },
        );
        p.center("Your choices stay on this phone.", 360, 1460, 25, REG, DIM);
    } else {
        p.text(
            if touring {
                "Find your shows"
            } else {
                "Starter picks"
            },
            38,
            265,
            55,
            BOLD,
            INK,
        );
        p.text(
            "Tap + to follow or open a show to explore.",
            40,
            327,
            29,
            REG,
            SOFT,
        );
        let picks: Vec<_> = a.ordered_picks().into_iter().cloned().collect();
        p.clip(373, 1360);
        let mut y = 382 - a.nav.y;
        for item in picks {
            y = show_row(p, &mut a.art, &item, a.lib.follows(item.id()), y)
        }
        end(a, y, 1360);
        p.c.reset_clip();
        let n = a.lib.follows.len();
        let text = if !touring {
            "Done".into()
        } else if n == 0 {
            "Continue".into()
        } else {
            format!("Continue  ·  {n} following")
        };
        p.pill(rect(38, 1398, 644, 96), &text, true, A::Finish);
        p.center(
            "Covers and episodes come from publishers.",
            360,
            1547,
            24,
            REG,
            DIM,
        );
    }
}
pub fn draw(p: &mut Paint, a: &mut App, bottom: i32) {
    if a.page() != P::Home {
        search(p, a, bottom);
        return;
    }
    p.icon(I::Flower, 65, 145, 53, LILAC);
    p.text("FlowerPod", 113, 163, 53, BOLD, INK);
    p.tool(I::Find, 645, 144, 44, INK, A::Search);
    p.clip(210, bottom);
    let mut y = 292 - a.nav.y;
    if a.lib.follows.is_empty() {
        p.text("Start listening", 38, y, 46, BOLD, INK);
        y += 44;
        p.pill(rect(39, y, 374, 78), "Find a podcast", true, A::Search);
        p.pill(
            rect(430, y, 250, 78),
            "Add RSS",
            false,
            A::Go(P::SearchFeed),
        );
        y += 192;
        p.text("Starter picks", 39, y, 43, BOLD, INK);
        p.right("See all", 676, y, 28, MED, LILAC);
        p.hit(rect(526, y - 52, 170, 82), A::Go(P::Picks));
        y += 27;
        let picks = a
            .ordered_picks()
            .into_iter()
            .take(5)
            .cloned()
            .collect::<Vec<_>>();
        for item in &picks {
            y = show_row(p, &mut a.art, item, false, y)
        }
        p.rule(38, y + 17);
        y += 61;
        y = row(
            p,
            y,
            I::Library,
            "Import subscriptions",
            "Move shows from another podcast app",
            A::Go(P::Backup),
        );
        end(a, y, bottom);
        return;
    }
    p.text("Following", 38, y, 47, BOLD, INK);
    a.max_x = (a.lib.follows.len() as i32 * 225 - 666).max(0);
    y += 39;
    for (i, show) in a.lib.follows.iter().enumerate() {
        let x = 38 + i as i32 * 225 - a.nav.x;
        if x > W {
            break;
        }
        if x + 212 < 0 {
            continue;
        }
        p.cover(&mut a.art, &show.art, &show.title, x, y, 211, 18);
        p.hit(rect(x, y, 211, 211), A::Show(show.clone()));
    }
    y += 310;
    p.text(
        if a.lib.hide_played {
            "Unplayed"
        } else {
            "New episodes"
        },
        38,
        y,
        46,
        BOLD,
        INK,
    );
    p.tool(
        I::Sliders,
        644,
        y - 15,
        43,
        if a.lib.hide_played { LILAC } else { INK },
        A::Toggle(Flag::Played),
    );
    y += 27;
    let listened: std::collections::HashSet<_> = a
        .lib
        .records
        .iter()
        .filter(|q| q.played)
        .map(|q| q.key)
        .collect();
    let mut newest = Vec::new();
    for info in &a.lib.follows {
        if let Some(show) = a.catalog.shows.get(&info.id()) {
            let sid = show.id();
            newest.extend(
                show.latest()
                    .map(|e| {
                        (
                            e.published,
                            Key {
                                show: sid,
                                ep: e.id,
                            },
                        )
                    })
                    .filter(|(_, key)| !a.lib.hide_played || !listened.contains(key))
                    .take(75),
            )
        }
    }
    newest.sort_by_key(|v| std::cmp::Reverse(v.0));
    newest.truncate(250);
    if newest.is_empty() {
        let waiting = a.startup_pending();
        p.center(
            if waiting {
                "Checking for episodes…"
            } else if a.lib.hide_played {
                "You’re caught up."
            } else {
                "No episodes available."
            },
            360,
            y + 110,
            32,
            MED,
            SOFT,
        );
        if !waiting {
            p.pill(
                rect(162, y + 181, 396, 82),
                "Refresh all",
                false,
                A::Refresh,
            )
        }
        y += 309;
    } else {
        let n = newest.len();
        for (i, (_, k)) in newest.into_iter().enumerate() {
            if y >= bottom {
                y += (n - i) as i32 * 184;
                break;
            }
            y = episode_line(p, a, k, y, false);
        }
    }
    end(a, y, bottom)
}
fn search(p: &mut Paint, a: &mut App, bottom: i32) {
    let rss = a.page() == P::SearchFeed;
    title(p, if rss { "Add RSS feed" } else { "Search" });
    query(
        p,
        a,
        195,
        if rss {
            "Paste a feed URL"
        } else {
            "Show, topic or RSS link"
        },
    );
    let q = a.input().trim().to_owned();
    p.clip(300, bottom);
    let mut y = 316 - a.nav.y;
    if rss {
        y = p.paragraph(
            "Enter the publisher’s feed address. Private feed links go directly to the publisher.",
            42,
            y + 48,
            619,
            32,
            REG,
            SOFT,
            5,
        );
        p.pill(rect(39, y + 53, 642, 90), "Preview feed", true, A::Submit);
        y += 201;
    } else if q.is_empty() {
        y = row(
            p,
            y,
            I::Plus,
            "Add RSS feed",
            "For public or private shows",
            A::Go(P::SearchFeed),
        );
        y = row(
            p,
            y,
            I::Library,
            "Starter picks",
            "Acquired, Upgrade, Cortex and more",
            A::Go(P::Picks),
        );
        p.text("Explore topics", 40, y + 91, 40, BOLD, INK);
        y += 128;
        let mut tags = TOPICS.to_vec();
        tags.sort_by_key(|s| !a.lib.interests.iter().any(|v| v == s));
        for (i, t) in tags.iter().enumerate() {
            let x = 38 + (i as i32 % 2) * 328;
            let r = rect(x, y + i as i32 / 2 * 103, 313, 87);
            p.round(r, 23, TILE);
            p.text(t, x + 24, r.y0 + 55, 30, MED, INK);
            p.icon(
                I::Arrow,
                x + 275,
                r.y0 + 44,
                24,
                if a.lib.interests.iter().any(|s| s == t) {
                    LILAC
                } else {
                    DIM
                },
            );
            p.hit(r, A::Topic(t.to_string()));
        }
        y += 566;
        p.text("Search uses Apple’s directory.", 42, y, 26, REG, DIM);
    } else {
        let ql = q.to_lowercase();
        let mut shown = std::collections::HashSet::new();
        let local: Vec<_> = a
            .lib
            .follows
            .iter()
            .chain(a.picks.iter())
            .filter(|s| s.title.to_lowercase().contains(&ql) && shown.insert(s.id()))
            .cloned()
            .collect();
        if !local.is_empty() {
            p.text("On this phone", 40, y + 47, 32, BOLD, INK);
            y += 80;
            for info in &local {
                y = show_row(p, &mut a.art, info, a.lib.follows(info.id()), y)
            }
            y += 29;
        }
        if a.search.submitted.is_empty() {
            let label = if crate::net::looks_like_feed(&q) {
                "Preview feed"
            } else {
                "Search Apple Podcasts"
            };
            p.pill(rect(39, y + 12, 642, 84), label, true, A::Submit);
            y += 120;
        } else if a.search.busy {
            p.text("Searching Apple Podcasts…", 40, y + 57, 31, MED, SOFT);
            y += 96
        } else if !a.search.error.is_empty() {
            y = p.paragraph(&a.search.error, 39, y + 43, 635, 30, REG, SOFT, 4);
            p.pill(rect(39, y + 40, 260, 76), "Retry", false, A::Submit);
            y += 136
        } else {
            p.text("Apple Podcasts", 40, y + 49, 34, BOLD, INK);
            y += 82;
            let mut count = 0;
            for info in &a.search.results {
                if shown.insert(info.id()) {
                    count += 1;
                    y = show_row(p, &mut a.art, info, a.lib.follows(info.id()), y)
                }
            }
            if count == 0 {
                p.text(
                    if local.is_empty() {
                        "No shows found."
                    } else {
                        "No other results."
                    },
                    43,
                    y + 45,
                    29,
                    REG,
                    DIM,
                );
                y += 81
            }
        }
    }
    end(a, y, bottom);
}
