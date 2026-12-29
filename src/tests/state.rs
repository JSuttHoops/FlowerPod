use super::*;
use crate::{
    app::{Action as A, App, Flag, Page},
    offline::{Choice, Quality},
    paint::Paint,
    storage::Store,
};
use std::fs;
mod headset;
mod keyboard;
fn store(name: &str) -> Store {
    let run = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::path::Path::new("build/test-runs").join(format!("{name}-{run}"));
    fs::create_dir_all(&dir).unwrap();
    Store(dir)
}
fn archive(label: &str, count: usize) -> Show {
    let info = Listing::at(&format!("https://example.org/{label}.rss"), label);
    let episodes = (1..=count)
        .rev()
        .map(|i| Episode {
            id: i as u64,
            title: format!("Episode {i}"),
            guid: i.to_string(),
            published: i as i64,
            duration: 3600000,
            media: vec![Media {
                url: format!("https://example.org/{i}.mp3"),
                mime: "audio/mpeg".into(),
                bytes: 60000000,
                ..Default::default()
            }],
            ..Default::default()
        })
        .collect();
    Show {
        info,
        episodes,
        checked: now(),
        ..Default::default()
    }
}
fn settle(a: &mut App) {
    let start = std::time::Instant::now();
    for step in 1..=2500 {
        a.tick(a.now + 10);
        if !a.startup_pending() {
            return;
        }
        assert!(
            start.elapsed().as_secs() < 8,
            "Library restore stalled at {step}"
        );
        std::thread::sleep(std::time::Duration::from_millis(3))
    }
    panic!("Failed to restore");
}
#[test]
fn welcome_motion_only_redraws_the_art_and_respects_reduced_motion() {
    let mut a = App::open(store("orbit")).unwrap();
    assert!(a.animate_welcome());
    a.first_error = Some("Save failed".into());
    assert!(!a.animate_welcome());
    a.first_error = None;
    let mut p = Paint::new();
    a.now = 1000;
    ui::draw(&mut p, &mut a);
    assert_eq!(a.page(), Page::Welcome);
    let before = p.c.px.to_vec();
    let controls = p.hits.len();
    a.now += 830;
    let area = ui::orbit_frame(&mut p, &mut a);
    let updated = p.c.px.to_vec();
    assert!(updated != before);
    assert!(updated[..area.y0 as usize * 720] == before[..area.y0 as usize * 720]);
    assert!(updated[area.y1 as usize * 720..] == before[area.y1 as usize * 720..]);
    assert_eq!(p.hits.len(), controls);
    assert_eq!(p.at(360, 1328), A::Start);
    ui::draw(&mut p, &mut a);
    assert!(p.c.px[..] == updated);

    a.lib.reduced_motion = true;
    assert!(!a.animate_welcome());
    ui::draw(&mut p, &mut a);
    let still = p.c.px.to_vec();
    a.now += 4200;
    ui::draw(&mut p, &mut a);
    assert!(p.c.px[..] == still);
    assert_eq!(p.at(360, 1328), A::Start);
    a.lib.reduced_motion = false;
    a.act(A::Start);
    assert!(!a.animate_welcome());
}
#[test]
#[cfg(feature = "store")]
fn store_tour_queues_each_cover_once_and_handles_an_offline_publisher() {
    let mut a = App::open(store("tour-art")).unwrap();
    let mut p = Paint::new();
    ui::draw(&mut p, &mut a);
    let initial = a.art.requests.clone();
    assert_eq!(initial.len(), 6);
    assert!(initial
        .iter()
        .all(|(url, size)| { url.starts_with("https://") && *size == crate::art::THUMB }));
    ui::orbit_frame(&mut p, &mut a);
    assert_eq!(a.art.requests, initial);

    let key = initial[0].clone();
    a.art.started(key.clone());
    ui::draw(&mut p, &mut a);
    assert!(!a.art.requests.contains(&key));
    a.art
        .put(key.clone(), Err(std::io::ErrorKind::NotConnected.into()));
    ui::draw(&mut p, &mut a);
    assert!(!a.art.requests.contains(&key));
    assert!(a.lib.follows.is_empty());
    assert_eq!(p.at(360, 1328), A::Start);
}

#[test]
fn onboarding_never_follows_by_itself_and_reopens_locally() {
    let storage = store("open");
    let mut a = App::open(storage.clone()).unwrap();
    assert_eq!(a.page(), Page::Welcome);
    a.act(A::Start);
    a.act(A::Choose("Business".into()));
    assert!(a.ordered_picks()[0].topics.contains(&"Business".into()));
    a.act(A::Go(Page::Picks));
    assert!(a.lib.follows.is_empty());
    a.act(A::Finish);
    let copy = App::open(storage).unwrap();
    assert_eq!(copy.page(), Page::Home);
    assert_eq!(copy.lib.interests, vec!["Business"]);
    assert!(copy.lib.follows.is_empty());
    let mut replay = copy;
    replay.act(A::Go(Page::Settings));
    replay.act(A::Go(Page::Welcome));
    replay.act(A::Start);
    assert!(replay.touring());
    replay.act(A::Go(Page::Picks));
    replay.act(A::Finish);
    assert_eq!(replay.page(), Page::Home);
    assert!(!replay.touring());
    assert_eq!(replay.lib.interests, vec!["Business"]);
}
#[test]
fn library_actions_survive_restart_and_unfollow() {
    let store = store("restore");
    let s = archive("demo", 5);
    let sid = s.id();
    store.cache(&s).unwrap();
    let k1 = s.key(&s.episodes[0]);
    let k2 = s.key(&s.episodes[1]);
    let mut lib = Library {
        onboarded: true,
        refresh: false,
        ..Default::default()
    };
    lib.follow(s.info.clone());
    store.save(&lib).unwrap();
    let mut a = App::open(store.clone()).unwrap();
    settle(&mut a);
    a.act(A::Queue(k1, false));
    a.act(A::Queue(k2, false));
    a.act(A::Move(k2, 0));
    a.act(A::Save(k1));
    a.act(A::Bookmark(k2));
    a.act(A::Toggle(Flag::Auto(sid)));
    a.act(A::Follow(s.info));
    assert_eq!(a.page(), Page::Unfollow(sid));
    a.act(A::Remove(sid));
    drop(a);
    let mut b = App::open(store).unwrap();
    settle(&mut b);
    assert!(b.lib.follows.is_empty());
    assert!(!b.lib.auto_queue.contains(&sid));
    assert_eq!(b.lib.queue, vec![k2, k1]);
    assert_eq!(b.lib.get(k2).unwrap().marks, vec![0]);
    assert!(b.lib.get(k1).unwrap().saved);
    assert!(b.catalog.episode(k2).is_some());
    b.act(A::Queue(k1, true));
    assert_eq!(b.lib.queue, vec![k1, k2]);
    b.act(A::Undo);
    assert_eq!(b.lib.queue, vec![k2, k1]);
    b.act(A::Played(k2));
    assert_eq!(b.lib.queue, vec![k1]);
    b.act(A::Dequeue(k1));
    b.act(A::Queue(k2, true));
    b.act(A::Undo);
    assert!(b.lib.queue.is_empty())
}
#[test]
fn bounded_archives_restore_on_demand_and_keep_old_pins() {
    let store = store("lots");
    let mut lib = Library {
        onboarded: true,
        refresh: false,
        ..Default::default()
    };
    let mut first = None;
    for i in 0..14 {
        let s = archive(&format!("feed-{i}"), 460);
        if i == 0 {
            let pinned = s.key(s.episodes.last().unwrap());
            lib.edit(pinned).saved = true;
            first = Some((pinned, s.info.clone()));
        }
        store.cache(&s).unwrap();
        lib.follow(s.info);
    }
    store.save(&lib).unwrap();
    let mut a = App::open(store).unwrap();
    settle(&mut a);
    let (k, info) = first.unwrap();
    assert!(a.catalog.episode(k).is_some());
    assert!(
        a.catalog
            .shows
            .values()
            .map(|s| s.episodes.len())
            .sum::<usize>()
            < 500
    );
    a.act(A::Show(info));
    settle(&mut a);
    assert_eq!(a.catalog.shows[&k.show].episodes.len(), 460);
    a.act(A::Tab(Page::Home));
    a.shrink(true);
    assert!(a.catalog.episode(k).is_some());
    a.act(A::Related(a.known[&k.show].clone(), "100".to_string()));
    settle(&mut a);
    assert_eq!(
        a.page(),
        Page::Episode(Key {
            show: k.show,
            ep: 100
        })
    );
}
#[test]
fn rotating_feed_preserves_history_and_queues_newest_in_listening_order() {
    let mut lib = Library::default();
    let old = archive("a", 8);
    let mut fresh = archive("a", 12);
    let pinned = old.key(old.episodes.last().unwrap());
    lib.follow(old.info.clone());
    lib.auto_queue.insert(old.id());
    lib.edit(pinned).position = 4200;
    fresh.episodes.truncate(7);
    assert_eq!(lib.reconcile(&mut fresh, &old), 4);
    assert!(fresh.episode(pinned.ep).is_some());
    assert_eq!(
        lib.queue.iter().map(|k| k.ep).collect::<Vec<_>>(),
        [9, 10, 11, 12]
    );
    assert_eq!(lib.reconcile(&mut fresh, &old), 0);
    assert_eq!(lib.resume(pinned), 4200);
    let b = archive("private", 2);
    assert_eq!(lib.resume(b.key(&b.episodes[1])), 0);
}
#[test]
fn the_store_flower_keeps_five_petals_and_a_centre_at_nine_dots() {
    use crate::app_icon::{small, FLOWER};
    assert!(FLOWER.iter().all(|row| row.reverse_bits() == *row));
    let reduced = small().map(|row| {
        (0..9)
            .map(|x| if row & (1 << x) != 0 { '#' } else { '.' })
            .collect::<String>()
    });
    assert_eq!(
        reduced,
        [
            "....#....",
            "...###...",
            ".#.###.#.",
            "###...###",
            "###.#.###",
            ".##...##.",
            "..##.##..",
            ".###.###.",
            "..#...#..",
        ]
    );
}

#[test]
fn the_icon_is_automatic_once_even_on_an_upgrade_and_can_be_turned_off() {
    use crate::app_icon::{State, FLOWER, ID};
    use std::cell::Cell;
    let dir = store("first-icon");
    // The previous app version has no icon preference.
    let old: Library = serde_json::from_str(r#"{"onboarded":true,"region":"GB"}"#).unwrap();
    dir.save(&old).unwrap();
    let mut a = App::open(dir.clone()).unwrap();
    assert!(!a.lib.icon_initialized);
    let slots = Cell::new(State::System);
    let change = |rows| {
        match rows {
            Some(pic) => {
                assert_eq!(pic, FLOWER);
                slots.set(State::from_slots(&[(ID.into(), pic)], 1));
            }
            None => slots.set(State::System),
        }
        true
    };
    a.sync_icon(|| slots.get(), change);
    assert_eq!(a.icon, State::Flower);
    a.tick(751);
    assert!(dir.library().unwrap().icon_initialized);
    assert_eq!(a.lib.region, "GB");
    a.act(A::Go(Page::Settings));
    let mut p = Paint::new();
    ui::draw(&mut p, &mut a);
    assert_eq!(p.at(631, 259), A::SetFlowerIcon(false));
    a.act(p.at(631, 259));
    a.sync_icon(|| slots.get(), change);
    assert_eq!(slots.get(), State::System);
    drop(a);
    let mut again = App::open(dir).unwrap();
    again.sync_icon(|| slots.get(), |_| panic!("must respect a reset"));
    assert_eq!(again.icon, State::System);
    again.act(A::SetFlowerIcon(true));
    again.sync_icon(|| slots.get(), change);
    assert_eq!(slots.get(), State::Flower);
}

#[test]
fn never_displace_owner_drawings_or_another_apps_icon() {
    use crate::app_icon::{State, FLOWER, ID};
    let other = ("another".into(), FLOWER);
    let full = State::from_slots(std::slice::from_ref(&other), 1);
    let custom = State::from_slots(&[other, (ID.into(), [0x5555; 16])], 2);
    assert_eq!(full, State::Full);
    assert_eq!(custom, State::Personal);
    for state in [custom, full, State::Flower] {
        let mut a = App::open(store("owner")).unwrap();
        a.sync_icon(|| state, |_| panic!("no slot should change"));
        assert_eq!(a.icon, state);
        assert!(a.lib.icon_initialized);
        if state != State::Flower {
            a.act(A::Skip);
            a.act(A::Go(Page::Settings));
            let mut p = Paint::new();
            ui::draw(&mut p, &mut a);
            assert_eq!(p.at(631, 259), A::None);
        }
        // The owner can edit the picture elsewhere while Settings is open.
        for want in [false, true] {
            a.act(A::SetFlowerIcon(want));
            a.sync_icon(|| custom, |_| panic!("stale tap replaced a drawing"));
            assert_eq!(a.icon, State::Personal);
        }
    }
}

#[test]
fn an_unconfirmed_icon_write_stays_off_and_can_be_retried() {
    use crate::app_icon::State;
    let mut a = App::open(store("icon-readback")).unwrap();
    a.sync_icon(|| State::System, |_| false);
    assert_eq!(a.icon, State::System);
    a.act(A::SetFlowerIcon(true));
    a.sync_icon(|| State::System, |_| true);
    assert_eq!(a.icon, State::System);
    assert!(a.toast.contains("Could not change"));
    assert!(a.icon_request.is_none());
}

#[test]
fn a_failed_save_retries_once_and_clears_the_warning_on_recovery() {
    let dir = store("retry");
    let mut a = App::open(dir.clone()).unwrap();
    let staging = dir.path("library.new");
    fs::create_dir(&staging).unwrap();
    a.act(A::Skip);
    assert!(a.first_error.is_some());
    assert!(!dir.library().unwrap().onboarded);
    fs::remove_dir(&staging).unwrap();
    a.tick(749);
    assert!(a.first_error.is_some());
    a.dirty = false;
    a.tick(750);
    assert!(a.first_error.is_none() && a.dirty);
    assert!(dir.library().unwrap().onboarded);

    // Keep failing through the scheduled retry. Leave the previous file
    // readable and hold the new state for the manual retry button.
    fs::create_dir(&staging).unwrap();
    a.lib.reduced_motion = true;
    a.flush();
    a.tick(1500);
    fs::remove_dir(&staging).unwrap();
    a.tick(5000);
    assert!(a.first_error.is_some());
    assert!(!dir.library().unwrap().reduced_motion);
    let mut p = Paint::new();
    ui::draw(&mut p, &mut a);
    assert_eq!(p.at(360, 120), A::Retry);
    a.act(A::Retry);
    assert!(a.first_error.is_none());
    assert!(dir.library().unwrap().reduced_motion);
}
#[test]
fn a_corrupt_library_is_not_overwritten() {
    let store = store("bad");
    fs::write(store.path("library"), b"bad index").unwrap();
    let mut a = App::open(store.clone()).unwrap();
    assert!(a.blocked);
    assert!(!a.animate_welcome());
    a.act(A::Skip);
    a.flush();
    assert_eq!(fs::read(store.path("library")).unwrap(), b"bad index");
    let mut p = Paint::new();
    ui::draw(&mut p, &mut a);
    assert_eq!(p.at(325, 980), A::Retry);
    store.save(&Library::default()).unwrap();
    a.act(A::Retry);
    assert!(!a.blocked);
}
#[test]
fn import_reviews_only_missing_subscriptions_and_never_changes_them_on_back() {
    let dir = store("import");
    let existing = archive("a", 1).info;
    let extra = archive("b", 1).info;
    dir.export(&[existing.clone(), extra.clone(), extra.clone()])
        .unwrap();
    let mut a = App::open(dir.clone()).unwrap();
    a.lib.follow(existing.clone());
    a.act(A::Go(Page::Backup));
    a.act(A::Import);
    assert_eq!(a.pending, vec![extra]);
    a.act(A::Back);
    assert_eq!(a.lib.follows.len(), 1);
    dir.export(&[existing]).unwrap();
    a.act(A::Import);
    assert_eq!(a.page(), Page::Backup);
    assert!(a.pending.is_empty());
    assert!(a.toast.contains("already follow"));
}
#[test]
fn id3_chapter_pictures_use_the_art_cache_and_stay_out_of_saved_metadata() {
    let mut png = vec![];
    {
        let mut enc = png::Encoder::new(&mut png, 1, 1);
        enc.set_color(png::ColorType::Rgb);
        enc.write_header()
            .unwrap()
            .write_image_data(&[64, 130, 72])
            .unwrap();
    }
    let frame = |tag: &[u8], b: &[u8]| [tag, &(b.len() as u32).to_be_bytes(), &[0, 0], b].concat();
    let dir = store("apic");
    for descr in [
        &b"\x03image/png\x00\x03Cover\x00"[..],
        b"\x01image/png\x00\x03\xff\xfeA\0\0\0",
    ] {
        let art = frame(b"APIC", &[descr, png.as_slice()].concat());
        let data = frame(b"CHAP", &[&b"one\0"[..], &[0; 16], &art].concat());
        let n = data.len();
        let raw = [
            &b"ID3\x03\0\0\0\0"[..],
            &[(n >> 7) as u8, (n & 127) as u8],
            &data,
        ]
        .concat();
        let mut chapters = timeline::id3(&raw);
        assert_eq!(chapters[0].picture, png);
        assert!(!serde_json::to_string(&chapters)
            .unwrap()
            .contains("picture"));
        let pictures = art::pictures(&mut chapters);
        assert!(chapters[0].picture.is_empty());
        art::cache_pictures(&dir, pictures);
        let key = &chapters[0].art;
        let img = art::fetch(&dir, key, art::FULL).unwrap();
        assert_eq!(img.px[0], 0xff408248);
        art::trim_disk(&dir, 0).unwrap();
        assert!(art::fetch(&dir, key, art::THUMB).is_err());
    }
}
#[test]
fn opml_roundtrip_keeps_query_strings_and_deduplicates_private_feeds() {
    let mut info = Listing::at("https://example.org/special?t=a&x=2", "A & \"B\" <Shows>");
    let text = storage::export(&[info.clone(), info.clone()]);
    assert!(text.contains("amp;"));
    assert_eq!(storage::import(text.as_bytes()).unwrap(), [info.clone()]);
    info.url = "file:///bad".into();
    assert!(storage::import(storage::export(&[info]).as_bytes()).is_err());
    assert!(storage::import(b"<!DOCTYPE opml><opml/>").is_err());
    let feed=br#"<opml><body><outline text="List"><outline XMLURL="https://example.org/b"/></outline></body></opml>"#;
    assert_eq!(storage::import(feed).unwrap().len(), 1);
}
#[test]
fn picker_shows_all_three_qualities_without_downloading_on_tap() {
    let s = archive("podcast", 1);
    let k = s.key(&s.episodes[0]);
    let mut a = App::open(store("quality")).unwrap();
    a.catalog.shows.insert(s.id(), s.into());
    a.act(A::Skip);
    a.act(A::Go(Page::Episode(k)));
    a.act(A::Download(k));
    let mut p = Paint::new();
    for (i, quality) in [Quality::Original, Quality::Balanced, Quality::Efficiency]
        .into_iter()
        .enumerate()
    {
        ui::draw(&mut p, &mut a);
        let hit = p.at(370, 452 + i as i32 * 141);
        assert_eq!(hit, A::SelectDownload(Choice { source: 0, quality }));
        a.act(hit);
        assert_eq!(a.choice.quality, quality);
        assert!(a.download.is_none());
    }
    assert!(p.hits.iter().any(|(_, a)| a == &A::ConfirmDownload(k)));
    a.act(A::Back);
    assert_eq!(a.page(), Page::Episode(k));
    a.act(A::Download(k));
    assert_eq!(a.choice.quality, Quality::Original);
}
#[test]
fn episode_end_respects_timer_and_queue_and_never_replays_a_completed_episode() {
    use std::sync::atomic::Ordering::Relaxed;
    for snooze in [true, false] {
        let dir = store("boundary");
        let mut a = App::open(dir.clone()).unwrap();
        let s = archive("episodes", 2);
        let first = s.key(&s.episodes[0]);
        let next = s.key(&s.episodes[1]);
        let bytes = include_bytes!("../../assets/test/pulse.mp3");
        fs::write(dir.audio(next), bytes).unwrap();
        a.lib.edit(next).offline = bytes.len() as u64;
        a.catalog.shows.insert(s.id(), s.into());
        a.lib.current = Some(first);
        a.lib.queue.push(next);
        a.lib.onboarded = true;
        let control = std::sync::Arc::new(audio::Control::new(&audio::Track {
            url: String::new(),
            local: None,
            position: 99999,
            duration: 100000,
            speed: 100,
        }));
        control.phase.store(audio::ENDED, Relaxed);
        a.player.ctrl = Some(control);
        if snooze {
            a.timer = Some(app::Snooze::Boundary(100000))
        }
        a.tick(350);
        assert!(a.lib.get(first).unwrap().played);
        assert_eq!(a.lib.resume(first), 0);
        assert_eq!(a.lib.current, (!snooze).then_some(next));
        assert_eq!(a.lib.queue.contains(&next), snooze);
        assert_eq!(dir.library().unwrap().current, a.lib.current);
        a.player.stop();
    }
}
#[test]
fn a_timed_pause_keeps_the_current_episode_and_does_not_consume_the_queue() {
    use std::sync::atomic::Ordering::Relaxed;
    let dir = store("sleep");
    let mut a = App::open(dir.clone()).unwrap();
    let s = archive("sleep", 2);
    let k = s.key(&s.episodes[0]);
    let next = s.key(&s.episodes[1]);
    a.catalog.shows.insert(s.id(), s.into());
    a.lib.current = Some(k);
    a.lib.queue.push(next);
    let control = std::sync::Arc::new(audio::Control::new(&audio::Track {
        url: String::new(),
        local: None,
        position: 9300,
        duration: 100000,
        speed: 100,
    }));
    control.phase.store(audio::PLAYING, Relaxed);
    a.player.ctrl = Some(control.clone());
    a.act(A::SetTimer(5));
    a.tick(299000);
    assert!(a.playing());
    a.tick(300000);
    assert!(control.paused.load(Relaxed));
    assert!(a.timer.is_none());
    assert_eq!(a.lib.queue, vec![next]);
    assert_eq!(dir.library().unwrap().resume(k), 9300);
    a.act(A::TogglePlay);
    assert!(a.playing());
    a.excerpt = Some(19800);
    a.timer = Some(app::Snooze::Boundary(20000));
    a.act(A::Seek(32000));
    assert!(a.timer.is_none() && a.excerpt.is_none());
    assert_eq!(a.position(), 32000);
}
#[test]
fn gestures_distinguish_scroll_tap_hold_and_scrubbing() {
    let show = archive("list", 9);
    let k = show.key(&show.episodes[0]);
    let mut a = App::open(store("touch")).unwrap();
    let mut g = gesture::Input::default();
    let mut p = Paint::new();
    a.catalog.shows.insert(show.id(), show.into());
    a.act(A::Skip);
    a.max_scroll = 900;
    p.hit(p.c.bounds(), A::Go(Page::Episode(k)));
    g.event(&mut a, &mut p, 1, 240, 550, 1_000_000);
    g.event(&mut a, &mut p, 2, 240, 405, 1_028_000);
    assert_eq!(a.nav.y, 145);
    a.now = 3000;
    g.step(&mut a);
    assert_eq!(a.nav.y, 145);
    g.event(&mut a, &mut p, 3, 240, 405, 1_300_000);
    assert_eq!(a.page(), Page::Home);
    g.event(&mut a, &mut p, 1, 180, 470, 2_000_000);
    g.event(&mut a, &mut p, 3, 180, 470, 2_700_000);
    assert_eq!(a.page(), Page::More(k));
    a.act(A::Back);
    a.lib.current = Some(k);
    a.act(A::Mini);
    ui::draw(&mut p, &mut a);
    g.event(&mut a, &mut p, 1, 180, 1107, 3_000_000);
    g.event(&mut a, &mut p, 2, 360, 1106, 3_040_000);
    assert_eq!(a.position(), 0);
    assert_eq!(a.preview_position, Some(1800000));
    g.event(&mut a, &mut p, 3, 360, 1106, 3_087_000);
    assert_eq!(a.position(), 1800000);
    assert!(a.preview_position.is_none());
}
