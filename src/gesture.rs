//! Drag intent is decided from the original touch, never a moving row.
use crate::{
    app::{Action as A, App, Page, Sheet},
    model::Key,
    paint::Paint,
};
struct Finger {
    origin: (i32, i32),
    last: i32,
    at: u64,
    moved: bool,
    x_axis: bool,
    act: A,
    x_scroll: i32,
    grip: Option<(Key, usize)>,
}
#[derive(Default)]
pub struct Input {
    finger: Option<Finger>,
    velocity: f32,
    last: u64,
}
impl Input {
    pub fn moving(&self) -> bool {
        self.velocity.abs() > 0.08
    }
    pub fn step(&mut self, a: &mut App) {
        if self.finger.is_none() && self.moving() {
            let dt = a.now.saturating_sub(self.last).min(48) as f32;
            self.last = a.now;
            let delta = (self.velocity * dt).round() as i32;
            a.scroll(delta);
            self.velocity *= (-dt / 216.).exp();
            if a.nav.y <= 0 || a.nav.y >= a.max_scroll || a.lib.reduced_motion {
                self.velocity = 0.
            }
        }
    }
    pub fn event(&mut self, a: &mut App, p: &mut Paint, kind: u16, x: i32, y: i32, stamp_us: u64) {
        let sampled = if stamp_us == 0 {
            a.now
        } else {
            stamp_us / 1000
        };
        a.dirty = true;
        if kind == 1 {
            self.velocity = 0.;
            let act = p.at(x, y);
            let grip = if let A::Grip(k) = act {
                a.lib.queue.iter().position(|q| *q == k).map(|i| (k, i))
            } else {
                None
            };
            p.pressed = Some(act.clone());
            self.finger = Some(Finger {
                origin: (x, y),
                last: y,
                at: sampled,
                moved: false,
                x_axis: false,
                act,
                x_scroll: a.nav.x,
                grip,
            });
            return;
        }
        let Some(f) = &mut self.finger else { return };
        let (xx, yy) = f.origin;
        let (dx, dy) = (x - xx, y - yy);
        if !f.moved && (dx.abs() > 16 || dy.abs() > 16) {
            f.moved = true;
            f.x_axis = dx.abs() > dy.abs();
            p.pressed = None;
        }
        if let A::Slide(d) = f.act {
            let (l, w) = if matches!(a.page(), Page::Sheet(_) | Page::Reader(_)) {
                (195, 483)
            } else {
                (40, 640)
            };
            let to = d * (x - l).clamp(0, w) as u64 / w as u64;
            a.preview_position = Some(to);
            if kind == 3 {
                a.act(A::Seek(to));
                a.preview_position = None;
            }
        } else if let Some((key, index)) = f.grip {
            let to = (index as i32 + (dy as f32 / 154.).round() as i32).max(0) as usize;
            a.lib.shift(key, to);
            if kind == 3 {
                a.flush()
            }
        } else if f.moved {
            if f.x_axis {
                if xx < 44 && dx > 98 && kind == 3 {
                    a.act(A::Back)
                } else {
                    a.nav.x = (f.x_scroll - dx).clamp(0, a.max_x)
                }
            } else if a.page() == Page::Player {
                if kind == 3 {
                    if dy > 90 {
                        a.act(A::Back)
                    }
                    if dy < -90 {
                        let has = a
                            .current()
                            .is_some_and(|(_, e)| e.chapters.iter().any(|c| !c.hidden));
                        a.act(A::Go(Page::Sheet(if has {
                            Sheet::Chapters
                        } else {
                            Sheet::Notes
                        })));
                    }
                }
            } else if matches!(a.page(), Page::Sheet(_) | Page::Reader(_)) && yy < 350 && dy > 0 {
                if kind == 3 && dy > 83 {
                    a.act(A::Back)
                }
            } else if matches!(f.act, A::Mini) && dy < -50 {
                if kind == 3 {
                    a.act(A::Mini)
                }
            } else if a.page() == Page::Home && a.nav.y == 0 && dy >= 145 {
                if kind == 3 {
                    a.act(A::Refresh)
                }
            } else {
                let dt = sampled.saturating_sub(f.at).max(12) as f32;
                let dist = f.last - y;
                if dist != 0 {
                    self.velocity = (self.velocity * 0.4 + 0.6 * dist as f32 / dt).clamp(-5.4, 5.4)
                }
                a.scroll(dist);
                f.last = y;
                f.at = sampled;
                if kind == 3 {
                    if dt > 120. {
                        self.velocity = 0.
                    }
                    self.last = a.now;
                }
            }
        } else if kind == 3 {
            let act = if sampled.saturating_sub(f.at) > 495 {
                match f.act {
                    A::Go(Page::Episode(k)) | A::Queue(k, _) | A::Dequeue(k) => {
                        A::Go(Page::More(k))
                    }
                    _ => f.act.clone(),
                }
            } else {
                f.act.clone()
            };
            if a.keyboard && matches!(act, A::None) {
                a.keyboard = false
            } else {
                a.act(act)
            }
        }
        if kind == 3 {
            self.finger = None;
            p.pressed = None;
        } else if self.finger.is_some() {
            self.last = a.now
        }
    }
    pub fn cancel(&mut self, p: &mut Paint) {
        *self = Self::default();
        p.pressed = None
    }
}
