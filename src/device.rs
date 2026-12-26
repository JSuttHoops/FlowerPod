//! VioletOS presentation, lifecycle and keyboard. Only this module depends
//! on the real screen and input devices. Background playback has no UI timer.
use crate::{
    app::{Action as A, App, Page},
    gesture::Input,
    paint::Paint,
    storage::Store,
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
                Key::Back => a.act(A::Erase),
                Key::BackWord => {
                    let count = a
                        .input()
                        .chars()
                        .rev()
                        .take_while(|c| !c.is_whitespace())
                        .count()
                        .max(1);
                    for _ in 0..count {
                        a.act(A::Erase)
                    }
                }
                _ => {
                    let mut addition = String::new();
                    if self.keys.press(k, &mut addition, 12) {
                        for c in addition.chars() {
                            a.act(A::Key(c))
                        }
                    }
                }
            }
        }
    }
    fn send(&mut self, e: Event, a: &mut App) -> bool {
        if e.kind == TOUCH_DOWN {
            self.captured = e.y >= (self.keys.top() * violet::faceplate::SCALE) as i32
        }
        if self.captured && matches!(e.kind, TOUCH_DOWN | TOUCH_MOVE | TOUCH_UP) {
            if e.kind == TOUCH_UP {
                self.captured = false
            }
            let keys = self.keys.touch(e.kind, e.x, e.y, "");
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
struct Slide {
    from: Vec<u32>,
    at: Instant,
    vertical: bool,
    back: bool,
}
impl Slide {
    fn start(p: &Paint, old: Page, to: Page, back: bool) -> Self {
        let vertical = matches!(
            if back { old } else { to },
            Page::Sheet(_)
                | Page::Reader(_)
                | Page::Player
                | Page::More(_)
                | Page::Download(_)
                | Page::Speed
                | Page::Timer
        );
        Self {
            from: p.c.px.to_vec(),
            at: Instant::now(),
            vertical,
            back,
        }
    }
    fn paint(&self, p: &mut Paint) -> bool {
        let t = (self.at.elapsed().as_secs_f32() / if self.vertical { 0.24 } else { 0.18 }).min(1.);
        if t >= 1. {
            return false;
        }
        let q = (1. - t).powi(3);
        let px = &mut p.c.px;
        if self.vertical {
            let offset = (q * 1600.) as usize * 720;
            if self.back {
                px[offset.abs_diff(720 * 1600)..].copy_from_slice(&self.from[..offset]);
            } else {
                px.copy_within(..720 * 1600 - offset, offset);
                px[..offset].copy_from_slice(&self.from[..offset]);
            }
        } else {
            let offset = (q * 720.) as usize;
            for (line, old) in px.chunks_exact_mut(720).zip(self.from.chunks_exact(720)) {
                if self.back {
                    line[720 - offset..].copy_from_slice(&old[..offset])
                } else {
                    line.copy_within(..720 - offset, offset);
                    line[..offset].copy_from_slice(&old[..offset])
                }
            }
        }
        true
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
    loop {
        let ts = clock.elapsed().as_millis() as u64;
        a.tick(ts);
        if active {
            gesture.step(&mut a)
        }
        while let Some(e) = input.take().or_else(|| events.try_recv().ok()) {
            if e.kind == LIFECYCLE {
                match e.value {
                    FOCUS_GAINED => {
                        active = true;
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
                        a.keyboard = false;
                        tray = None;
                        slide = None;
                        a.shrink(true);
                        p.trim();
                        gesture.cancel(&mut p);
                        // Leave the /dev/violet/audio stream open only while it plays.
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
        let mut moving = false;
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
                let (keys, changed) = t.keys.tick_at(now);
                t.accept(&mut a, keys);
                t.keys.advance(now);
                moving = t.keys.moving() || t.keys.next_tick().is_some();
                a.dirty |= changed;
            } else {
                tray = None;
            }
            moving |= gesture.moving()
                || slide.is_some()
                || (!a.lib.reduced_motion
                    && ((ts.saturating_sub(a.changed) < 800 && a.page() == Page::Welcome)
                        || ts.saturating_sub(a.changed) < 200));
            if a.dirty || animate || moving {
                a.dirty = false;
                ui::draw(&mut p, &mut a);
                a.cover_work();
                if let Some(t) = &mut tray {
                    t.keys.draw_dark(&mut p.c, &t.fonts);
                }
                if slide.as_ref().is_some_and(|s| !s.paint(&mut p)) {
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
            if !was_playing {
                violet::log("FlowerPod playback stopped")
            }
        }
        animate = moving;
        let busy = a.startup_pending()
            || a.search.busy
            || a.reading.as_ref().is_some_and(|r| r.busy)
            || a.cover_busy();
        let ms = if active && moving {
            15
        } else if active && busy {
            72
        } else if a.playing() || a.download.is_some() {
            170
        } else {
            420
        };
        input = match events.recv_timeout(Duration::from_millis(ms)) {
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
