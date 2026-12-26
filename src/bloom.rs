//! Native, time-based motion for the welcome screen. The same geometry is
//! used for the launch mark, small icons, reduced motion and preview frames.
use crate::canvas::{mix, Canvas, Rect};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const TURN: u64 = 32_000;
pub const CENTER: (i32, i32) = (360, 450);
const PETALS: [u32; 5] = [0xffb456ff, 0xffd79aff, 0xffc47aff, 0xff8342eb, 0xff9742f7];
// A petal is symmetric about its axis. Each row gives the lateral offset,
// distance along that axis and radius in the mark's 1140-unit design space.
const DOTS: &[(f32, f32, f32)] = &[
    (0., 374., 56.),
    (63., 278., 40.),
    (0., 198., 39.),
    (124., 362., 39.),
    (87., 444., 32.),
    (40., 505., 26.),
    (0., 560., 22.),
    (138., 279., 19.),
    (108., 210., 20.),
    (71., 162., 18.),
    (39., 122., 15.),
];
#[derive(Clone, Copy)]
pub struct Bloom {
    intro: f32,
    phase: f32,
    orbit: f32,
    still: bool,
}
fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
impl Bloom {
    pub fn at(ms: Option<u64>) -> Self {
        let t = ms.unwrap_or(0);
        let orbit = TAU * (t % TURN) as f32 / TURN as f32;
        Self {
            intro: if ms.is_none() {
                1.
            } else {
                (t as f32 / 940.).min(1.)
            },
            phase: orbit * 10.,
            orbit,
            still: ms.is_none(),
        }
    }
    pub fn cover(self, i: usize) -> Rect {
        let enter = ease((self.intro - 0.045 * i as f32) / 0.77);
        let angle = TAU * i as f32 / 6. - FRAC_PI_2 + self.orbit - 0.26 * (1. - enter);
        let (dy, dx) = angle.sin_cos();
        let x = CENTER.0 + (dx * (217. + 41. * enter)).round() as i32;
        let y = CENTER.1 + (dy * (211. + 39. * enter)).round() as i32;
        let half = (43. + 24. * enter).round() as i32;
        Rect::new(x - half, y - half, x + half, y + half)
    }
    pub fn mark(self, c: &mut Canvas, x: i32, y: i32, width: i32, tint: u32) {
        let (x, y) = (x as f32, y as f32);
        let scale = width as f32 / 1140.;
        let mini = width < 96;
        for (j, &tone) in PETALS.iter().enumerate() {
            let a = j as f32 * TAU / 5.;
            let (sn, cs) = a.sin_cos();
            let breathe = if self.still {
                0.
            } else {
                (self.phase - a).sin()
            };
            // Keep the broadcast center stable while a slow wave of light
            // travels around the five pointed petals.
            let color = if mini {
                tint
            } else {
                mix(tone, 0xffffe6ff, 0.075 + 0.075 * breathe)
            };
            if mini {
                for (d, r) in [(301., 109.), (505., 54.)] {
                    c.circle(x + d * scale * sn, y - d * scale * cs, r * scale, color)
                }
                continue;
            }
            for &(u, v, r) in DOTS {
                let enter = ease((self.intro - 0.19 * v / 560. - 0.037 * j as f32) / 0.61);
                let radial = (0.64 + 0.36 * enter) * (1. + 0.021 * breathe);
                let size = r * scale * (0.1 + 0.9 * enter) * (1. + 0.035 * breathe);
                if size < 0.5 {
                    continue;
                }
                for side in [-1., 1.] {
                    let across = u * side * (0.55 + 0.45 * enter);
                    let out = v * radial;
                    c.circle(
                        x + (across * cs + out * sn) * scale,
                        y + (across * sn - out * cs) * scale,
                        size,
                        color,
                    );
                    if u == 0. {
                        break;
                    }
                }
            }
        }
        if mini {
            c.circle(x, y, scale * 92., tint);
            return;
        }
        let shine = if self.still {
            0.5
        } else {
            0.5 - 0.5 * (self.phase * 2.).cos()
        };
        for n in 0..2 {
            let wave = if n == 0 { shine } else { 1. - shine };
            let radius = (89. + 51. * n as f32 + 6. * wave) * scale;
            let color = mix(0xffa54bfc, 0xffefcfff, 0.26 + 0.69 * wave);
            let w = 29. * scale;
            let arc = 0.76;
            c.arc(x, y, radius, w, -arc, arc, color);
            c.arc(x, y, radius, w, -PI, -PI + arc, color);
            c.arc(x, y, radius, w, PI - arc, PI, color);
            for dx in [-1., 1.] {
                for dy in [-1., 1.] {
                    c.circle(
                        x + dx * radius * arc.cos(),
                        y + dy * radius * arc.sin(),
                        w / 2.,
                        color,
                    )
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn covers_clear_one_another_the_mark_and_controls_for_the_whole_turn() {
        for t in (0..=TURN).step_by(20) {
            let frame = Bloom::at(Some(t));
            for i in 0..6 {
                let a = frame.cover(i);
                assert!(a.x0 >= 22 && a.x1 <= 698 && a.y0 > 95 && a.y1 <= 780);
                let x = CENTER.0.clamp(a.x0, a.x1) - CENTER.0;
                let y = CENTER.1.clamp(a.y0, a.y1) - CENTER.1;
                assert!(x * x + y * y > 140 * 140, "mark occluded at {t} ms");
                for j in 0..i {
                    assert!(a.inset(-5).intersect(frame.cover(j)).is_empty())
                }
            }
        }
    }
    #[test]
    fn loop_rejoins_and_the_dot_cluster_animates() {
        let draw = |time| {
            let mut c = Canvas::new(320, 320);
            Bloom::at(time).mark(&mut c, 160, 160, 264, 0xffd2a1ff);
            c.px.to_vec()
        };
        let running = draw(Some(1200));
        assert!(running == draw(Some(TURN + 1200)));
        assert!(running != draw(Some(2100)));
        assert!(draw(None) != draw(Some(0)));
        assert_ne!(
            Bloom::at(Some(1000)).cover(0).x0,
            Bloom::at(Some(9000)).cover(0).x0
        );
    }
}
