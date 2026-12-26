//! Device and README recordings use the same transition at any frame rate.
use crate::{app::Page, paint::Paint};
pub struct Slide {
    from: Vec<u32>,
    vertical: bool,
    back: bool,
}
impl Slide {
    pub fn start(p: &Paint, old: Page, to: Page, back: bool) -> Self {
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
            vertical,
            back,
        }
    }
    pub fn paint(&self, p: &mut Paint, ms: u64) -> bool {
        let t = (ms as f32 / if self.vertical { 240. } else { 180. }).min(1.);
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
            for (line, old) in px
                .as_chunks_mut::<720>()
                .0
                .iter_mut()
                .zip(self.from.as_chunks::<720>().0)
            {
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
