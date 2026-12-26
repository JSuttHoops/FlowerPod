//! Logical layout and hit regions share the 720 x 1600 device coordinate system.
use crate::{
    app::Action as A,
    art::{Art, Image},
    canvas::{mix, Canvas, Rect},
};
use fontdue::{Font, FontSettings, Metrics};
use std::collections::HashMap;
pub const W: i32 = 720;
pub const H: i32 = 1600;
pub const BG: u32 = 0xff131416;
pub const TILE: u32 = 0xff222326;
pub const FLOAT: u32 = 0xff2d2e32;
pub const LINE: u32 = 0xff3a3a3f;
pub const INK: u32 = 0xfffaf9fc;
pub const SOFT: u32 = 0xffc5c3ca;
pub const DIM: u32 = 0xffa5a4ae;
pub const LILAC: u32 = 0xffd2a1ff;
pub const GLOW: u32 = 0xffecd3ff;
pub const DARK: u32 = 0xff181022;
pub const WARN: u32 = 0xffffaca5;
pub const REG: usize = 0;
pub const MED: usize = 1;
pub const BOLD: usize = 2;
pub fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect::new(x, y, x + w, y + h)
}
#[derive(Clone, Copy)]
pub enum I {
    Flower,
    Find,
    Library,
    Queue,
    Add,
    Plus,
    Back,
    Down,
    Next,
    Close,
    Check,
    Sliders,
    Play,
    Pause,
    More,
    Mark(bool),
    Clock,
    Timer,
    Download,
    Trash,
    Headphones,
    Mic,
    Text,
    Bars,
    Grip,
    Up,
    Redo,
    Arrow,
}
pub fn flower(c: &mut Canvas, x: i32, y: i32, size: i32, col: u32) {
    crate::bloom::Bloom::at(None).mark(c, x, y, size, col)
}
pub struct Paint {
    pub c: Canvas,
    pub hits: Vec<(Rect, A)>,
    fonts: [Font; 3],
    glyphs: HashMap<(usize, i32, char), (Metrics, Vec<u8>)>,
    adv: HashMap<(usize, i32, char), f32>,
    pub now: u64,
    pub moving: bool,
    pub pressed: Option<A>,
    pub background: Option<(u64, Vec<u32>)>,
}
impl Paint {
    #[cfg(test)]
    pub fn new() -> Self {
        Self::from_canvas(Canvas::new(720, 1600))
    }
    pub fn from_canvas(c: Canvas) -> Self {
        let font = |b: &'static [u8]| Font::from_bytes(b, FontSettings::default()).unwrap();
        Self {
            c,
            hits: vec![],
            fonts: [
                font(include_bytes!("../vendor/Inter-Regular.ttf")),
                font(include_bytes!("../vendor/Inter-Medium.ttf")),
                font(include_bytes!("../vendor/Inter-Display.ttf")),
            ],
            glyphs: HashMap::new(),
            adv: HashMap::new(),
            now: 0,
            moving: true,
            pressed: None,
            background: None,
        }
    }
    pub fn clear(&mut self) {
        self.c.reset_clip();
        self.hits.clear();
        self.c.fill(self.c.bounds(), BG)
    }
    pub fn trim(&mut self) {
        self.glyphs.clear();
        self.adv.clear();
        self.background = None;
    }
    pub fn hit(&mut self, r: Rect, act: A) {
        let r = r.intersect(self.c.clip());
        if !r.is_empty() {
            self.hits.push((r, act))
        }
    }
    pub fn at(&self, x: i32, y: i32) -> A {
        self.hits
            .iter()
            .rev()
            .find(|(r, _)| r.contains(x, y))
            .map(|v| v.1.clone())
            .unwrap_or(A::None)
    }
    pub fn clip(&mut self, top: i32, bottom: i32) {
        self.c
            .set_clip(Rect::new(0, top, W, bottom).intersect(self.c.bounds()))
    }
    fn advance(&mut self, ch: char, sz: i32, font: usize) -> f32 {
        if self.adv.len() > 12000 {
            self.adv.clear()
        }
        *self.adv.entry((font, sz, ch)).or_insert_with(|| {
            self.fonts[font].metrics(ch, sz as f32).advance_width
                - if sz >= 34 && font == BOLD { 0.65 } else { 0. }
        })
    }
    pub fn width(&mut self, s: &str, sz: i32, font: usize) -> i32 {
        s.chars()
            .map(|c| self.advance(c, sz, font))
            .sum::<f32>()
            .ceil() as i32
    }
    /// Visible top and bottom relative to the baseline, excluding whitespace.
    pub fn ink_y(&self, s: &str, sz: i32, font: usize) -> (i32, i32) {
        s.chars()
            .filter(|c| !c.is_whitespace())
            .map(|ch| {
                let m = self
                    .glyphs
                    .get(&(font, sz, ch))
                    .map_or_else(|| self.fonts[font].metrics(ch, sz as f32), |(m, _)| *m);
                (-m.ymin - m.height as i32, -m.ymin)
            })
            .reduce(|(top, bottom), (t, b)| (top.min(t), bottom.max(b)))
            .unwrap_or_default()
    }
    pub fn text(&mut self, s: &str, x: i32, baseline: i32, sz: i32, font: usize, col: u32) {
        let clip = self.c.clip();
        if baseline + sz / 2 < clip.y0 || baseline - sz > clip.y1 {
            return;
        }
        let mut xx = x as f32;
        for mut ch in s.chars() {
            if xx as i32 >= clip.x1 {
                break;
            }
            if ch.is_control() {
                ch = ' '
            }
            if self.glyphs.len() > 2300 {
                self.glyphs.clear()
            }
            let step = self.advance(ch, sz, font);
            let (m, mask) = self
                .glyphs
                .entry((font, sz, ch))
                .or_insert_with(|| self.fonts[font].rasterize(ch, sz as f32));
            if m.width > 0 {
                let x = xx.round() as i32 + m.xmin;
                let y = baseline - m.ymin - m.height as i32;
                for (i, row) in mask.chunks_exact(m.width).enumerate() {
                    self.c.blend_row(x, y + i as i32, row, col)
                }
            }
            xx += step;
        }
    }
    pub fn center(&mut self, s: &str, x: i32, y: i32, sz: i32, font: usize, col: u32) {
        let w = self.width(s, sz, font);
        self.text(s, x - w / 2, y + sz * 35 / 100, sz, font, col)
    }
    pub fn right(&mut self, s: &str, x: i32, y: i32, sz: i32, font: usize, col: u32) {
        let w = self.width(s, sz, font);
        self.text(s, x - w, y, sz, font, col)
    }
    pub fn fit(&mut self, s: &str, w: i32, sz: i32, font: usize) -> String {
        let mut used = 0.;
        let mut before = 0;
        let dots = self.advance('…', sz, font);
        for (at, ch) in s.char_indices() {
            used += self.advance(ch, sz, font);
            if used > w as f32 {
                return format!("{}…", s[..before].trim_end());
            }
            if used + dots <= w as f32 {
                before = at + ch.len_utf8()
            }
        }
        s.to_owned()
    }
    #[allow(clippy::too_many_arguments)]
    pub fn label(&mut self, s: &str, x: i32, base: i32, w: i32, sz: i32, font: usize, col: u32) {
        let msg = self.fit(s, w, sz, font);
        self.text(&msg, x, base, sz, font, col)
    }
    pub fn wrap(&mut self, s: &str, width: i32, sz: i32, font: usize, rows: usize) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = s.trim();
        while !rest.is_empty() && out.len() < rows {
            if out.len() + 1 == rows {
                out.push(self.fit(rest, width, sz, font));
                break;
            }
            let (mut end, mut space, mut w) = (0, 0, 0.);
            for (offset, ch) in rest.char_indices() {
                if ch == '\n' {
                    break;
                }
                w += self.advance(ch, sz, font);
                if w > width as f32 && end > 0 {
                    if space > 0 {
                        end = space
                    }
                    break;
                }
                if ch.is_whitespace() {
                    space = offset
                }
                end = offset + ch.len_utf8();
            }
            if end == 0 {
                break;
            }
            out.push(rest[..end].trim_end().to_owned());
            rest = rest[end..].trim_start();
        }
        out
    }
    #[allow(clippy::too_many_arguments)]
    pub fn paragraph(
        &mut self,
        s: &str,
        x: i32,
        y: i32,
        w: i32,
        sz: i32,
        font: usize,
        color: u32,
        rows: usize,
    ) -> i32 {
        let lines = self.wrap(s, w, sz, font, rows);
        let step = sz * 129 / 100;
        for (i, line) in lines.iter().enumerate() {
            self.text(line, x, y + i as i32 * step, sz, font, color)
        }
        y + step * lines.len() as i32
    }
    pub fn rule(&mut self, x: i32, y: i32) {
        self.c.fill(rect(x, y, 682 - x, 1), LINE)
    }
    pub fn round(&mut self, r: Rect, radius: i32, col: u32) {
        self.c.round_rect(r, radius as f32, col)
    }
    pub fn disk(&mut self, x: i32, y: i32, r: i32, col: u32) {
        self.c.circle(x as f32, y as f32, r as f32, col)
    }
    pub fn line(&mut self, a: (i32, i32), b: (i32, i32), w: i32, col: u32) {
        self.c.line(
            a.0 as f32, a.1 as f32, b.0 as f32, b.1 as f32, w as f32, col,
        );
    }
    pub fn icon(&mut self, i: I, x: i32, y: i32, size: i32, col: u32) {
        let v = |a: i32| (a as f32 * size as f32 / 40.).round() as i32;
        let w = v(3).max(2);
        let point = |(a, b): (i32, i32)| (x + v(a), y + v(b));
        let path = |p: &mut Self, vertices: &[(i32, i32)]| {
            for s in vertices.windows(2) {
                p.line(point(s[0]), point(s[1]), w, col)
            }
        };
        let ring = |p: &mut Self, a: i32, b: i32, r: i32| {
            p.c.ring(
                (x + v(a)) as f32,
                (y + v(b)) as f32,
                v(r) as f32,
                w as f32,
                col,
            )
        };
        match i {
            I::Flower => {
                flower(&mut self.c, x, y, size, col);
            }
            I::Find => {
                ring(self, -3, -3, 13);
                path(self, &[(7, 7), (17, 17)])
            }
            I::Library => {
                for a in [-17, -5] {
                    path(
                        self,
                        &[(a, -16), (a + 7, -16), (a + 7, 16), (a, 16), (a, -16)],
                    )
                }
                path(self, &[(6, -14), (12, -16), (19, 14), (13, 16), (6, -14)])
            }
            I::Add | I::Queue => {
                for (j, l) in [(0, 14), (1, 6), (2, -3)] {
                    path(self, &[(-17, -12 + j * 12), (l, -12 + j * 12)])
                }
                if matches!(i, I::Add) {
                    path(self, &[(5, 10), (19, 10)]);
                    path(self, &[(12, 3), (12, 17)])
                } else {
                    path(self, &[(8, 4), (18, 10), (8, 16), (8, 4)])
                }
            }
            I::Plus => {
                path(self, &[(-13, 0), (13, 0)]);
                path(self, &[(0, -13), (0, 13)])
            }
            I::Back => path(self, &[(6, -15), (-8, 0), (6, 15)]),
            I::Next => path(self, &[(-6, -14), (8, 0), (-6, 14)]),
            I::Down => path(self, &[(-14, -6), (0, 7), (14, -6)]),
            I::Up => path(self, &[(-14, 6), (0, -7), (14, 6)]),
            I::Arrow => path(self, &[(-12, 12), (12, -12), (-6, -12), (12, -12), (12, 6)]),
            I::Check => path(self, &[(-14, 0), (-5, 9), (14, -10)]),
            I::Close => {
                path(self, &[(-11, -11), (11, 11)]);
                path(self, &[(11, -11), (-11, 11)])
            }
            I::Sliders => {
                for (a, b) in [(-6, -8), (6, 9)] {
                    path(self, &[(-18, b), (a - 5, b)]);
                    path(self, &[(a + 5, b), (18, b)]);
                    ring(self, a, b, 5)
                }
            }
            I::Play => {
                self.c.triangle(
                    [
                        [x as f32 - v(11) as f32, y as f32 - v(16) as f32],
                        [(x + v(16)) as f32, y as f32],
                        [(x - v(11)) as f32, (y + v(16)) as f32],
                    ],
                    col,
                );
            }
            I::Pause => {
                for a in [-12, 4] {
                    self.round(rect(x + v(a), y - v(15), v(8), v(30)), v(3), col)
                }
            }
            I::More => {
                for a in [-13, 0, 13] {
                    self.disk(x + v(a), y, v(3), col)
                }
            }
            I::Grip => {
                for a in [-6, 6] {
                    path(self, &[(-13, a), (13, a)])
                }
            }
            I::Mark(on) => {
                let points = [
                    (-12, 15),
                    (-12, -15),
                    (12, -15),
                    (12, 15),
                    (0, 6),
                    (-12, 15),
                ];
                path(self, &points);
                if on {
                    self.c.fill(rect(x - v(12), y - v(15), v(24), v(21)), col);
                    for j in 0..9 {
                        self.line(
                            (x - v(12), y + v(6 + j)),
                            (x - v(12) + v(12 - j), y + v(6 + j)),
                            w,
                            col,
                        );
                        self.line(
                            (x + v(12), y + v(6 + j)),
                            (x + v(12) - v(12 - j), y + v(6 + j)),
                            w,
                            col,
                        );
                    }
                }
            }
            I::Clock => {
                ring(self, 0, 0, 16);
                path(self, &[(0, -10), (0, 0), (8, 4)])
            }
            I::Timer => {
                // Two circles meet at the tips of the crescent. The canvas
                // represents a full turn in the interval [-pi, pi].
                for (cx, cy, r, top, bottom) in [
                    (x, y, v(16), 1.94, -0.37),
                    (x + v(9), y - v(9), v(16), 2.78, -1.21),
                ] {
                    self.c.arc(
                        cx as f32,
                        cy as f32,
                        r as f32,
                        w as f32,
                        top,
                        std::f32::consts::PI,
                        col,
                    );
                    self.c.arc(
                        cx as f32,
                        cy as f32,
                        r as f32,
                        w as f32,
                        -std::f32::consts::PI,
                        bottom,
                        col,
                    );
                }
            }
            I::Download => {
                path(self, &[(0, -17), (0, 7)]);
                path(self, &[(-10, -2), (0, 8), (10, -2)]);
                path(self, &[(-16, 8), (-16, 16), (16, 16), (16, 8)])
            }
            I::Trash => {
                path(self, &[(-12, -8), (-9, 15), (9, 15), (12, -8)]);
                path(self, &[(-16, -11), (16, -11)]);
                path(self, &[(-6, -16), (6, -16)])
            }
            I::Headphones => {
                self.c.arc(
                    x as f32,
                    y as f32,
                    v(16) as f32,
                    w as f32,
                    0.,
                    std::f32::consts::PI,
                    col,
                );
                for a in [-17, 11] {
                    self.round(rect(x + v(a), y - v(1), v(7), v(15)), v(3), col)
                }
            }
            I::Mic => {
                self.round(rect(x - v(6), y - v(17), v(12), v(22)), v(6), col);
                path(
                    self,
                    &[(-12, -2), (-12, 5), (-6, 10), (6, 10), (12, 5), (12, -2)],
                );
                path(self, &[(0, 10), (0, 17)])
            }
            I::Text => {
                for (j, l) in [16, 16, 6].iter().enumerate() {
                    path(self, &[(-16, j as i32 * 11 - 11), (*l, j as i32 * 11 - 11)])
                }
            }
            I::Bars => {
                for j in 0..5 {
                    let t = if self.moving {
                        self.now as f32 / 180.
                    } else {
                        0.25
                    };
                    let h = v(9 + (22. * (t + j as f32 * 1.4).sin().abs()) as i32);
                    self.round(rect(x + v(j * 8 - 18), y - h / 2, v(4), h), v(2), col);
                }
            }
            I::Redo => {
                self.c.arc(
                    x as f32,
                    y as f32,
                    v(15) as f32,
                    w as f32,
                    -std::f32::consts::PI,
                    0.04,
                    col,
                );
                self.c.arc(
                    x as f32,
                    y as f32,
                    v(15) as f32,
                    w as f32,
                    0.54,
                    std::f32::consts::PI,
                    col,
                );
                path(self, &[(12, -17), (12, -7), (2, -7)])
            }
        }
    }
    pub fn tool(&mut self, i: I, x: i32, y: i32, s: i32, col: u32, a: A) {
        let pressed = self.pressed.as_ref() == Some(&a);
        if pressed {
            self.disk(x, y, 35, FLOAT)
        }
        self.icon(i, x, y, s - i32::from(pressed) * 3, col);
        self.hit(rect(x - 40, y - 40, 80, 80), a)
    }
    pub fn pill(&mut self, r: Rect, title: &str, on: bool, a: A) {
        let down = self.pressed.as_ref() == Some(&a);
        let b = if down { r.inset(3) } else { r };
        self.round(
            b,
            b.height() / 2,
            if on {
                if down {
                    GLOW
                } else {
                    LILAC
                }
            } else if down {
                LINE
            } else {
                FLOAT
            },
        );
        let sz = if r.height() >= 78 { 31 } else { 26 };
        self.center(
            title,
            (r.x0 + r.x1) / 2,
            (r.y0 + r.y1) / 2,
            sz,
            if on { BOLD } else { MED },
            if on { DARK } else { INK },
        );
        self.hit(r, a);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn cover(
        &mut self,
        art: &mut Art,
        url: &str,
        name: &str,
        x: i32,
        y: i32,
        size: i32,
        rad: i32,
    ) {
        let r = rect(x, y, size, size);
        if r.intersect(self.c.clip()).is_empty() {
            return;
        }
        if let Some(img) = art.get(url, size as usize) {
            img.draw(&mut self.c, r, rad)
        } else {
            self.placeholder(r, rad, name)
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn episode_cover(
        &mut self,
        art: &mut Art,
        s: &crate::model::Show,
        e: &crate::model::Episode,
        x: i32,
        y: i32,
        size: i32,
        rad: i32,
    ) {
        let r = rect(x, y, size, size);
        if r.intersect(self.c.clip()).is_empty() {
            return;
        }
        if let Some(img) = art
            .get(e.cover(s), size as usize)
            .or_else(|| art.get(&s.info.art, size as usize))
        {
            img.draw(&mut self.c, r, rad)
        } else {
            self.placeholder(r, rad, &s.info.title)
        }
    }
    pub fn placeholder(&mut self, r: Rect, rad: i32, name: &str) {
        let code = name
            .bytes()
            .fold(0usize, |sum, b| sum.wrapping_mul(31) + b as usize);
        let base = [
            0xff58325e, 0xff293f5a, 0xff683e33, 0xff2e4b47, 0xff553a69, 0xff304075,
        ][code % 6];
        self.round(r, rad, base);
        let initial = name
            .chars()
            .find(|c| c.is_alphanumeric())
            .unwrap_or('•')
            .to_uppercase()
            .collect::<String>();
        self.center(
            &initial,
            (r.x0 + r.x1) / 2,
            (r.y0 + r.y1) / 2,
            (r.width() / 2).min(110),
            BOLD,
            mix(base, INK, 0.85),
        );
    }
    pub fn progress(&mut self, r: Rect, frac: f32, base: u32, color: u32) {
        self.round(r, r.height() / 2, base);
        let fill = rect(
            r.x0,
            r.y0,
            (frac.clamp(0., 1.) * r.width() as f32) as i32,
            r.height(),
        );
        if fill.width() > 1 {
            self.round(fill, (fill.height() / 2).min(fill.width() / 2), color)
        }
    }
    pub fn background(&mut self, key: u64, img: Option<&Image>, tint: u32) {
        if self.background.as_ref().is_some_and(|(k, _)| *k == key) {
            self.c
                .px
                .copy_from_slice(&self.background.as_ref().unwrap().1);
            return;
        }
        self.c.fill(self.c.bounds(), tint);
        if let Some(img) = img {
            let portrait = img.h > img.w * 13 / 10;
            if portrait {
                img.draw(&mut self.c, rect(0, 0, W, H), 0);
            } else {
                // The cover stays square. A low-frequency color field extends it
                // to the edges without cropping titles or stretching faces.
                let step = img.h / 5;
                let color = |band: usize| {
                    let mut total = [0u64; 3];
                    let mut count = 0;
                    for x in img
                        .px
                        .iter()
                        .skip(band * step * img.w)
                        .take(step * img.w)
                        .step_by(47)
                    {
                        for (i, t) in total.iter_mut().enumerate() {
                            *t += ((x >> (i * 8)) & 255) as u64;
                        }
                        count += 1;
                    }
                    let mut out = 0xff000000;
                    for (i, t) in total.iter().enumerate() {
                        out |= (t.checked_div(count).unwrap_or_default() as u32) << (i * 8)
                    }
                    mix(out, BG, 0.34)
                };
                let (top, base) = (color(0), color(4));
                self.c.gradient(self.c.bounds(), top, base);
                img.draw(&mut self.c, rect(0, 164, 720, 720), 0);
                for y in 0..80 {
                    let q = 1. - y as f32 / 80.;
                    self.c
                        .blend_span_weight(164 + y, 0, W, top, (q * q * 255.) as u32);
                    self.c
                        .blend_span_weight(883 - y, 0, W, base, (q * q * 255.) as u32);
                }
            }
        }
        for y in 0..H {
            let opacity = if y < 210 {
                (210 - y) as f32 / 210. * 0.36
            } else {
                ((y - 624) as f32 / 419.).clamp(0., 1.) * 0.76
                    + ((y - 1110) as f32 / 490.).clamp(0., 1.) * 0.09
            };
            if opacity > 0. {
                self.c
                    .blend_span_weight(y, 0, W, 0xff090a0d, (opacity * 255.) as u32)
            }
        }
        self.background = Some((key, self.c.px.to_vec()))
    }
}
