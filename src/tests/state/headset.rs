use super::*;
use crate::app::headset::{Button, Output};
use std::sync::{atomic::Ordering::Relaxed, Arc};

fn control(position: u64) -> Arc<audio::Control> {
    let c = Arc::new(audio::Control::new(&audio::Track {
        url: String::new(),
        local: None,
        position,
        duration: 100_000,
        speed: 100,
    }));
    c.phase.store(audio::PLAYING, Relaxed);
    c
}

fn session() -> (App, [Key; 3]) {
    let disk = store("headset");
    let show = archive("headset", 3);
    let keys = std::array::from_fn(|i| show.key(&show.episodes[i]));
    let mut a = App::open(disk.clone()).unwrap();
    a.act(A::Skip);
    for k in keys {
        let bytes = include_bytes!("../../../assets/test/pulse.mp3");
        fs::write(disk.audio(k), bytes).unwrap();
        a.lib.edit(k).offline = bytes.len() as u64;
    }
    a.catalog.shows.insert(show.id(), show.into());
    a.lib.current = Some(keys[0]);
    a.lib.queue = keys[1..].to_vec();
    a.player.ctrl = Some(control(20_000));
    (a, keys)
}

#[test]
fn route_reports_include_v21_and_prefer_the_active_wireless_route() {
    use Output::*;
    for (s, output) in [
        ("volume=7 headphones=0 speaker=1", Some(Speaker)),
        ("volume=7 headphones=1", Some(Wired)),
        ("headphones=1 bluetooth=0", Some(Wired)),
        ("headphones=1 bluetooth=1", Some(Bluetooth)),
        ("bluetooth=1 headphones=0", Some(Bluetooth)),
        ("headphones=10", None),
        ("output unavailable", None),
    ] {
        assert_eq!(Output::from_status(s), output);
    }
}

#[test]
fn repeats_are_idempotent_and_seeks_respect_pause_limits_and_unseekable_audio() {
    let (mut a, [first, b, c]) = session();
    for _ in 0..2 {
        a.headset_button(Button::Pause);
    }
    assert!(!a.playing());
    assert_eq!(a.store.library().unwrap().resume(first), 20_000);
    a.headset_button(Button::Next);
    assert_eq!(a.position(), 50_000);
    a.headset_button(Button::Previous);
    assert_eq!(a.position(), 35_000);
    for _ in 0..3 {
        a.headset_button(Button::Previous);
    }
    assert_eq!(a.position(), 0);
    for _ in 0..4 {
        a.headset_button(Button::Next);
    }
    assert_eq!(a.position(), 99_900);
    assert!(!a.playing());
    for _ in 0..2 {
        a.headset_button(Button::Play);
    }
    assert!(a.playing());
    a.player
        .ctrl
        .as_ref()
        .unwrap()
        .can_seek
        .store(false, Relaxed);
    a.headset_button(Button::Previous);
    assert_eq!(a.position(), 99_900);
    assert_eq!(a.lib.queue, [b, c]);
}

#[test]
fn only_an_unplanned_loss_pauses_and_reconnection_never_resumes() {
    let (mut a, [first, ..]) = session();
    a.output_changed(Output::Bluetooth);
    a.output_changed(Output::Speaker);
    assert!(a.playing());
    a.output_changed(Output::Wired);
    a.output_changed(Output::Wired);
    assert!(a.playing());
    a.preview_position = Some(30_000);
    a.output_changed(Output::Speaker);
    assert!(a.headset.interrupted());
    assert_eq!(a.preview_position, None);
    assert_eq!(a.store.library().unwrap().resume(first), 20_000);
    a.output_changed(Output::Wired);
    a.headset_button(Button::Next);
    assert!(!a.playing());
    assert_eq!(a.position(), 20_000);
    a.act(A::TogglePlay);
    assert!(a.playing() && !a.headset.interrupted());
    a.headset_button(Button::Pause);
    a.output_changed(Output::Speaker);
    assert!(!a.playing() && !a.headset.interrupted());
}

#[test]
fn wireless_loss_requires_an_ack_even_after_reconnection_or_a_new_selection() {
    let (mut a, [first, b, c]) = session();
    a.output_changed(Output::Bluetooth);
    a.output_lost(Some(5));
    a.output_changed(Output::Speaker);
    a.output_changed(Output::Bluetooth);
    a.output_lost(Some(9));
    a.headset_button(Button::Play); // Host has no descriptor to acknowledge.
    a.act(A::Excerpt(b, 10_000, 15_000));
    assert_eq!(a.excerpt, None);
    assert_eq!(a.lib.current, Some(first));
    assert_eq!(a.lib.queue, [b, c]);
    assert!(!a.playing() && a.headset.interrupted());
}

#[test]
fn pause_or_output_loss_at_episode_end_does_not_consume_the_queue() {
    for lost in [true, false] {
        let (mut a, [first, b, c]) = session();
        a.player
            .ctrl
            .as_ref()
            .unwrap()
            .phase
            .store(audio::ENDED, Relaxed);
        if lost {
            a.output_lost(Some(5));
        } else {
            a.headset_button(Button::Pause);
        }
        a.tick(500);
        assert_eq!(a.lib.current, None);
        assert_eq!(a.lib.queue, [b, c]);
        assert!(a.lib.get(first).unwrap().played);
        assert!(!a.headset.interrupted());
        a.headset_button(Button::Play);
        assert!(a.player.ctrl.is_none());
    }
}

#[test]
fn whole_episode_mode_restores_progress_queue_and_navigation() {
    let (mut a, [first, b, c]) = session();
    a.act(A::Go(Page::Settings));
    a.act(A::Toggle(Flag::Headset));
    assert!(a.store.library().unwrap().headset_episodes);
    a.headset_button(Button::Pause);
    a.headset_button(Button::Next);
    assert_eq!(a.lib.current, Some(first));
    a.headset_button(Button::Play);
    a.headset_button(Button::Next);
    assert_eq!(a.lib.current, Some(b));
    assert_eq!(a.lib.queue, [c]);
    assert_eq!(a.lib.resume(first), 20_000);
    assert!(!a.lib.get(first).unwrap().played);
    // Stand in for the audio device between the two episode changes.
    a.player.stop();
    a.player.ctrl = Some(control(5_000));
    a.headset_button(Button::Previous);
    assert_eq!(a.page(), Page::Settings);
    assert_eq!(a.lib.current, Some(first));
    assert_eq!(a.lib.queue, [b, c]);
    assert_eq!(a.lib.resume(first), 20_000);
    assert_eq!(a.lib.resume(b), 5_000);
    assert_eq!(a.store.library().unwrap().queue, [b, c]);
}

#[test]
fn next_does_not_drop_a_missing_episode_and_previous_can_restart() {
    let (mut a, [first, ..]) = session();
    a.lib.headset_episodes = true;
    a.lib.queue.clear();
    a.headset_button(Button::Next);
    assert_eq!(a.position(), 20_000);
    a.headset_button(Button::Previous);
    assert_eq!(a.position(), 0);
    let missing = Key { show: 99, ep: 101 };
    a.lib.queue.push(missing);
    a.headset_button(Button::Next);
    assert_eq!(a.lib.current, Some(first));
    assert_eq!(a.lib.queue, [missing]);
    assert!(a.playing());
}

#[test]
fn older_libraries_default_to_short_skips_and_v21_hides_the_setting() {
    let lib: Library = serde_json::from_str(r#"{"onboarded":true,"speed":125}"#).unwrap();
    assert_eq!(lib.speed, 125);
    assert!(!lib.headset_episodes);
    let (mut a, _) = session();
    a.act(A::Go(Page::Settings));
    let mut p = Paint::new();
    let visible = |p: &Paint| {
        p.hits
            .iter()
            .any(|(_, action)| *action == A::Toggle(Flag::Headset))
    };
    ui::draw(&mut p, &mut a);
    assert!(!visible(&p));
    a.headset.supported = true;
    ui::draw(&mut p, &mut a);
    assert!(visible(&p));
    assert_eq!(p.at(628, 1168), A::Toggle(Flag::Headset));
}
