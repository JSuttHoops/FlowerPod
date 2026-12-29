//! VioletOS presentation, lifecycle and keyboard. Only this module depends
//! on the real screen and input devices. Background playback has no UI timer.
use crate::{
    app::{
        headset::{Button, Output},
        Action as A, App, Page,
    },
    app_icon,
    gesture::Input,
    paint::Paint,
    storage::Store,
    transition::Slide,
    ui,
};
use std::{
    io,
    sync::mpsc::RecvTimeoutError,
    time::{Duration, Instant},
};
use violet::{
    device::*,
    keyboard::{self, Key, Keyboard},
    Fonts, Screen,
};

struct Tray {
    keys: Keyboard,
    fonts: Fonts,
    captured: bool,
}
impl Tray {
    fn new(address: bool, motion: bool) -> Self {
        let mut keys = if address {
            Keyboard::address()
        } else {
            Keyboard::with_action("search")
        }
        .without_emoji();
        keys.exact = address;
        if motion {
            keys.show()
        } else {
            keys.stand()
        }
        Self {
            keys,
            fonts: Fonts::load(),
            captured: false,
        }
    }
    fn accept(&mut self, a: &mut App, keys: Vec<Key>) {
        for k in keys {
            match k {
                Key::Go => {
                    a.act(A::Submit);
                    break;
                }
                Key::Shift | Key::Page(_) | Key::Next | Key::Mod => {
                    self.keys.press(k, &mut String::new(), 0);
                    a.dirty = true;
                }
                _ => a.edit_input(|text, max| self.keys.press(k, text, max)),
            }
        }
    }
    fn send(&mut self, e: Event, a: &mut App) -> bool {
        if e.kind == TOUCH_DOWN {
            self.captured = self.keys.reaches_over()
                || e.y >= (self.keys.top() * violet::faceplate::SCALE) as i32
        }
        if self.captured && matches!(e.kind, TOUCH_DOWN | TOUCH_MOVE | TOUCH_UP) {
            if e.kind == TOUCH_UP {
                self.captured = false
            }
            let keys = self.keys.touch(e.kind, e.x, e.y, a.input());
            self.accept(a, keys);
            a.dirty = true;
            return true;
        }
        if let Some(key) = keyboard::from_event(&e) {
            self.accept(a, vec![key]);
            return true;
        }
        false
    }
}
fn audio_status(a: &mut App) {
    let status = sys("audio");
    if let Some(output) = Output::from_status(&status) {
        a.headset.supported = status
            .split_whitespace()
            .any(|f| f.starts_with("bluetooth="));
        a.output_changed(output);
    }
}

fn media_event(a: &mut App, e: Event) {
    a.headset.supported = true;
    match e.code {
        MEDIA_PLAY => a.headset_button(Button::Play),
        MEDIA_PAUSE => a.headset_button(Button::Pause),
        MEDIA_NEXT => a.headset_button(Button::Next),
        MEDIA_PREVIOUS => a.headset_button(Button::Previous),
        MEDIA_LOST => a.output_lost(Some(e.value)),
        MEDIA_OUTPUT => match e.value {
            0 => a.output_changed(Output::Speaker),
            1 => a.output_changed(Output::Wired),
            2 => a.output_changed(Output::Bluetooth),
            _ => {}
        },
        // The system mixer handles volume for every output.
        _ => {}
    }
}

pub fn run() -> io::Result<()> {
    let mut screen = Screen::open()?;
    let events = violet::events()?;
    // Paint before fetching fonts and restoring subscriptions on a cold start.
    let mut canvas = violet::canvas::Canvas::new(720, 1600);
    canvas.fill(canvas.bounds(), 0xff17161b);
    crate::paint::flower(&mut canvas, 360, 789, 128, crate::paint::LILAC);
    screen.show_all(&canvas);
    let mut p = Paint::from_canvas(canvas);
    let mut a = App::open(Store("/data".into()))?;
    let mut active = true;
    let mut tray: Option<Tray> = None;
    let mut gesture = Input::default();
    let mut slide: Option<Slide> = None;
    let clock = Instant::now();
    let mut input = None;
    let mut previous = a.page();
    let mut depth = 0;
    let mut animate = false;
    let mut was_playing = false;
    let mut refresh_icon = false;
    let mut next_jack_check = 0;
    audio_status(&mut a);
    loop {
        let ts = clock.elapsed().as_millis() as u64;
        a.now = ts;
        if active {
            gesture.step(&mut a)
        }
        while let Some(e) = input.take().or_else(|| events.try_recv().ok()) {
            if e.kind == LIFECYCLE {
                if violet::frame::refresh_appearance(&e) {
                    tray = None;
                    a.dirty = true;
                }
                match e.value {
                    FOCUS_GAINED => {
                        active = true;
                        refresh_icon = true;
                        a.dirty = true;
                    }
                    FOCUS_LOST | QUIT => {
                        a.remember();
                        a.flush();
                        if e.value == QUIT {
                            return Ok(());
                        }
                        active = false;
                        a.preview_position = None;
                        // Recreate the tray for the same field on return, including
                        // when a permission prompt briefly takes focus.
                        tray = None;
                        slide = None;
                        a.shrink(true);
                        p.trim();
                        gesture.cancel(&mut p);
                    }
                    LOW_MEMORY => {
                        a.shrink(true);
                        p.trim();
                        slide = None;
                        a.dirty = true
                    }
                    _ => {}
                }
                continue;
            }
            // Headset controls target the subscribed player even behind Home.
            if e.kind == MEDIA {
                if e.code == MEDIA_LOST {
                    gesture.cancel(&mut p);
                }
                media_event(&mut a, e);
                continue;
            }
            if e.kind == JACK {
                audio_status(&mut a);
                continue;
            }
            if !active {
                continue;
            }
            if let Some(t) = tray.as_mut().filter(|_| a.keyboard) {
                if t.send(e, &mut a) {
                    continue;
                }
            }
            match e.kind {
                TOUCH_DOWN | TOUCH_MOVE | TOUCH_UP => {
                    gesture.event(&mut a, &mut p, e.kind, e.x, e.y, e.t_us)
                }
                KEY_DOWN if e.code == 0x129 => a.act(A::Back),
                KEY_DOWN if e.code == KEY_ENTER && a.keyboard => a.act(A::Submit),
                KEY_DOWN if e.code == KEY_BACKSPACE && a.keyboard => a.act(A::Erase),
                TEXT if e.value == i32::from(b'/') && !a.keyboard => a.act(A::Search),
                TEXT if a.keyboard => {
                    if let Some(c) = char::from_u32(e.value as u32) {
                        a.act(A::Key(c))
                    }
                }
                _ => {}
            }
        }
        if active
            && !a.blocked
            && (!a.lib.icon_initialized
                || a.icon_request.is_some()
                || (a.page() == Page::Settings && (previous != Page::Settings || refresh_icon)))
        {
            use violet::faceplate::look;
            a.sync_icon(
                || app_icon::State::from_slots(&look::read().own_icons, look::OWN_ICONS),
                |rows| look::set_own_icon(app_icon::ID, rows),
            );
            refresh_icon = false;
        }
        // v21 has no media events. It does expose the jack through "audio".
        // Reuse the playback clock and do no polling while paused or idle.
        if a.playing() && (!was_playing || (!a.headset.supported && ts >= next_jack_check)) {
            if !was_playing {
                // A selection made while paused isn't an interruption.
                a.headset.output = None;
            }
            audio_status(&mut a);
            next_jack_check = ts
                + if a.headset.output == Some(Output::Wired) {
                    100
                } else {
                    850
                };
        }
        // Handle a pending loss or Pause before advancing a finished track.
        a.tick(ts);
        let orbit = active && a.animate_welcome();
        let mut moving = false;
        let mut keyboard_due = None;
        if active {
            if previous != a.page() {
                if a.page() == Page::Search {
                    violet::log("FlowerPod search opened")
                }
                if a.page() == Page::SearchFeed {
                    violet::log("FlowerPod RSS entry opened")
                }
                let back = depth > a.stack.len();
                if !a.lib.reduced_motion && a.ready {
                    slide = Some(Slide::start(&p, previous, a.page(), back))
                }
                depth = a.stack.len();
                previous = a.page();
                gesture.cancel(&mut p);
                p.hits.clear();
                a.dirty = true;
            }
            if a.keyboard {
                if tray
                    .as_ref()
                    .is_some_and(|t| t.keys.exact != (a.page() == Page::SearchFeed))
                {
                    tray = None;
                }
                let t = tray.get_or_insert_with(|| {
                    Tray::new(a.page() == Page::SearchFeed, !a.lib.reduced_motion)
                });
                let now = Instant::now();
                t.keys.sees(a.input(), None);
                let (keys, changed) = t.keys.tick_at(now);
                t.accept(&mut a, keys);
                t.keys.advance(now);
                moving = t.keys.moving();
                keyboard_due = t.keys.next_tick();
                a.dirty |= changed;
            } else {
                tray = None;
            }
            moving |= gesture.moving()
                || slide.is_some()
                || (!a.lib.reduced_motion && ts.saturating_sub(a.changed) < 200);
            if orbit && !a.dirty && !moving && !animate {
                let area = ui::orbit_frame(&mut p, &mut a);
                screen.show(&p.c, area);
            } else if a.dirty || animate || moving {
                a.dirty = false;
                ui::draw(&mut p, &mut a);
                a.cover_work();
                if let Some(t) = &mut tray {
                    t.keys.draw_dark(&mut p.c, &t.fonts);
                }
                if slide
                    .as_ref()
                    .is_some_and(|s| !s.paint(&mut p, ts.saturating_sub(a.changed)))
                {
                    slide = None
                }
                screen.show_all(&p.c);
                if !a.ready {
                    a.ready = true;
                    violet::log("FlowerPod ready");
                }
            }
        }
        if a.playing() != was_playing {
            was_playing = a.playing();
            violet::log(if was_playing {
                "FlowerPod playback started"
            } else if a.headset.interrupted() {
                "FlowerPod output lost, playback paused"
            } else {
                "FlowerPod playback stopped"
            });
        }
        animate = moving;
        let busy = a.startup_pending()
            || a.search.busy
            || a.reading.as_ref().is_some_and(|r| r.busy)
            || a.cover_busy();
        let ms = if orbit && !moving {
            // Target 30 Hz including raster time. Do not wake in the background.
            let spent = (clock.elapsed().as_millis() as u64).saturating_sub(ts);
            33_u64.saturating_sub(spent).max(1)
        } else if active && moving {
            15
        } else if active && busy {
            72
        } else if a.playing() || a.download.is_some() {
            170
        } else {
            420
        };
        let mut wait = Duration::from_millis(ms);
        if let Some(due) = keyboard_due {
            wait = wait.min(
                due.saturating_duration_since(Instant::now())
                    .max(Duration::from_millis(2)),
            );
        }
        if a.playing() && !a.headset.supported {
            let left = next_jack_check.saturating_sub(clock.elapsed().as_millis() as u64);
            wait = wait.min(Duration::from_millis(left.max(1)));
        }
        input = match events.recv_timeout(wait) {
            Ok(e) => Some(e),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => {
                a.remember();
                a.flush();
                return Ok(());
            }
        };
    }
}
