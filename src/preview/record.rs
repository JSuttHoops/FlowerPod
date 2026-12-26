//! Short, deterministic UI demos. Never start transport or a download.
//! Samples the same layout, hit regions and page transition used on the phone.
use super::*;
use crate::{
    offline::{Choice, Quality},
    transition::Slide,
};
use Action as A;

struct Clip<'a> {
    paint: &'a mut Paint,
    app: &'a mut App,
    name: &'static str,
    holds: Vec<u64>,
}

impl<'a> Clip<'a> {
    fn new(p: &'a mut Paint, a: &'a mut App, name: &'static str, page: Page) -> Self {
        fs::create_dir_all(format!("build/screens/{name}")).unwrap();
        a.nav = Nav {
            page,
            ..Default::default()
        };
        a.stack.clear();
        a.changed = a.now.saturating_sub(1000);
        hydrate(p, a);
        Self {
            paint: p,
            app: a,
            name,
            holds: vec![],
        }
    }
    fn frame(&mut self, ms: u64) {
        save(
            self.paint,
            &format!("{}/f{:04}", self.name, self.holds.len()),
        );
        self.holds.push(ms);
        self.app.now += ms;
    }
    fn tap(&mut self, action: A, hold: u64) {
        let (r, _) = self
            .paint
            .hits
            .iter()
            .rev()
            .find(|(_, a)| a == &action)
            .unwrap_or_else(|| panic!("No hit for {action:?} on {:?}", self.app.page()));
        let x = (r.x0 + r.x1) / 2;
        let y = (r.y0 + r.y1) / 2;
        assert_eq!(self.paint.at(x, y), action);
        let old = self.app.page();
        let depth = self.app.stack.len();
        self.paint.pressed = Some(action.clone());
        for i in 0..4 {
            ui::draw(self.paint, self.app);
            // A short contact ring makes finger positions visible in the GIF.
            let radius = 18. + i as f32 * 5.;
            self.paint.c.round_rect_alpha(
                crate::paint::rect(x - 15, y - 15, 30, 30),
                15.,
                0xff120e1c,
                0.48,
            );
            self.paint
                .c
                .ring(x as f32, y as f32, radius, 3., 0xffedd9ff);
            self.frame(40);
        }
        self.paint.pressed = None;
        ui::draw(self.paint, self.app);
        self.app.act(action);
        let new = self.app.page();
        if new != old {
            let slide = Slide::start(self.paint, old, new, self.app.stack.len() < depth);
            for t in (20..260).step_by(40) {
                ui::draw(self.paint, self.app);
                if !slide.paint(self.paint, t) {
                    break;
                }
                self.frame(40);
            }
        }
        assert!(self.app.player.ctrl.is_none() && self.app.download.is_none());
        hydrate(self.paint, self.app);
        self.frame(hold);
    }
    fn finish(self) {
        fs::write(
            format!("build/screens/{}/frames.json", self.name),
            serde_json::to_vec(&self.holds).unwrap(),
        )
        .unwrap();
    }
}
pub fn introduction(p: &mut Paint, a: &mut App) {
    let mut clip = Clip::new(p, a, "intro", Page::Welcome);
    clip.app.changed = clip.app.now.saturating_sub(380);
    for _ in 0..92 {
        ui::orbit_frame(clip.paint, clip.app);
        clip.frame(40)
    }
    clip.tap(A::Start, 800);
    clip.tap(A::Choose("Tech".into()), 440);
    clip.tap(A::Choose("Business".into()), 600);
    clip.tap(A::Go(Page::Picks), 1640);
    clip.finish();
}
pub fn download(p: &mut Paint, a: &mut App, k: Key) {
    let mut clip = Clip::new(p, a, "download", Page::Episode(k));
    clip.frame(1080);
    clip.tap(A::Download(k), 1240);
    for quality in [Quality::Balanced, Quality::Efficiency] {
        let choice = Choice {
            quality,
            source: clip.app.choice.source,
        };
        clip.tap(A::SelectDownload(choice), 1480);
        assert_eq!(clip.app.choice, choice);
    }
    clip.tap(A::Back, 600);
    clip.finish()
}
pub fn chapters(p: &mut Paint, a: &mut App, k: Key) {
    let next = a
        .catalog
        .episode(k)
        .unwrap()
        .chapters
        .iter()
        .filter(|ch| !ch.hidden)
        .take(5)
        .last()
        .expect("The demo requires visible publisher chapters")
        .start;
    let mut clip = Clip::new(p, a, "navigate", Page::Player);
    clip.frame(1440);
    clip.tap(A::Go(Page::Sheet(Sheet::Chapters)), 1560);
    clip.tap(A::Seek(next), 1320);
    assert_eq!(clip.app.position(), next);
    clip.tap(A::Back, 1800);
    clip.finish()
}
