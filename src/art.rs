//! Decode only visible artwork. Keep a small LRU of ready-to-draw sRGB
//! surfaces and a separate byte budget on disk. Never store API previews.
use crate::{
    canvas::{mix, Canvas, Rect},
    model::id,
    net,
    storage::Store,
};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{self, Cursor},
    sync::Arc,
    time::{Duration, SystemTime},
};
pub const THUMB: usize = 224;
pub const FULL: usize = 720;
const MAX_PIXELS: usize = 12_600_000;
const MAX_BYTES: usize = 9 << 20;
const BUDGET: usize = 18 << 20;

#[derive(Clone)]
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
}
impl Image {
    pub fn color(&self) -> u32 {
        let mut sum = [0; 3];
        let mut n = 0;
        for &color in self.px.iter().step_by((self.px.len() / 256).max(1)) {
            for (i, v) in sum.iter_mut().enumerate() {
                *v += (color >> (8 * i)) & 255;
            }
            n += 1;
        }
        0xff000000 | ((sum[2] / n) << 16) | ((sum[1] / n) << 8) | (sum[0] / n)
    }
    /// Center crop with a rounded mask. Keep the native proportions even
    /// when the frame is taller than the source.
    pub fn draw(&self, c: &mut Canvas, r: Rect, radius: i32) {
        let clip = r.intersect(c.clip()).intersect(c.bounds());
        if clip.is_empty() {
            return;
        }
        let (tw, th) = (r.width() as usize, r.height() as usize);
        let (sw, sh) = if self.w * th > self.h * tw {
            ((self.h * tw / th).max(1), self.h)
        } else {
            (self.w, (self.w * th / tw).max(1))
        };
        let (left, top) = ((self.w - sw) / 2, (self.h - sh) / 2);
        let rad = radius.min(r.width() / 2).min(r.height() / 2);
        let xs: Vec<_> = (clip.x0..clip.x1)
            .map(|x| left + (x - r.x0) as usize * sw / tw)
            .collect();
        for y in clip.y0..clip.y1 {
            let delta = (rad - (y - r.y0).min(r.y1 - 1 - y)).max(0);
            let inset = if delta == 0 {
                0
            } else {
                rad - ((rad * rad - delta * delta) as f32).sqrt() as i32
            };
            let a = clip.x0.max(r.x0 + inset);
            let b = clip.x1.min(r.x1 - inset);
            if a >= b {
                continue;
            }
            let start = (top + (y - r.y0) as usize * sh / th) * self.w;
            let row = &self.px[start..start + self.w];
            let at = y as usize * c.w + a as usize;
            let dest = &mut c.px[at..at + (b - a) as usize];
            if sw == tw {
                let x = left + (a - r.x0) as usize;
                dest.copy_from_slice(&row[x..x + dest.len()]);
            } else {
                let xs = &xs[(a - clip.x0) as usize..];
                for (v, &x) in dest.iter_mut().zip(xs) {
                    *v = row[x]
                }
            }
        }
    }
}
fn invalid() -> io::Error {
    io::Error::other("Unsupported or oversized artwork.")
}
fn dimensions(w: usize, h: usize) -> io::Result<()> {
    if w == 0 || h == 0 || w > 8192 || h > 8192 || w * h > MAX_PIXELS {
        return Err(invalid());
    }
    Ok(())
}
struct Resize {
    w: usize,
    h: usize,
    row: usize,
    nx: Vec<usize>,
    img: Image,
}
impl Resize {
    fn new(w: usize, h: usize, size: usize) -> io::Result<Self> {
        dimensions(w, h)?;
        let divisor = (w as f32 / size as f32)
            .max(h as f32 / (size * 2) as f32)
            .max(1.);
        let (tw, th) = (
            ((w as f32 / divisor) as usize).max(1),
            ((h as f32 / divisor) as usize).max(1),
        );
        Ok(Self {
            w,
            h,
            row: 0,
            nx: (0..tw).map(|x| (2 * x + 1) * w / (2 * tw)).collect(),
            img: Image {
                w: tw,
                h: th,
                px: Vec::with_capacity(tw * th),
            },
        })
    }
    fn line(&mut self, y: usize, data: &[u8], ch: usize) -> io::Result<()> {
        if data.len() < self.w * ch || !(1..=4).contains(&ch) {
            return Err(invalid());
        }
        if self.row == self.img.h || (2 * self.row + 1) * self.h / (2 * self.img.h) != y {
            return Ok(());
        }
        for &x in &self.nx {
            let p = &data[x * ch..];
            let color = if ch <= 2 {
                0xff000000 | (p[0] as u32 * 0x010101)
            } else {
                u32::from_be_bytes([255, p[0], p[1], p[2]])
            };
            self.img
                .px
                .push(if ch.is_multiple_of(2) && p[ch - 1] != 255 {
                    mix(0xff27262a, color, p[ch - 1] as f32 / 255.)
                } else {
                    color
                })
        }
        self.row += 1;
        Ok(())
    }
    fn finish(self) -> io::Result<Image> {
        if self.row != self.img.h {
            return Err(invalid());
        }
        Ok(self.img)
    }
    fn all(mut self, bytes: &[u8], ch: usize) -> io::Result<Image> {
        for (y, row) in bytes.chunks(self.w * ch).enumerate() {
            self.line(y, row, ch)?
        }
        self.finish()
    }
}
pub fn decode(data: &[u8], size: usize) -> io::Result<Image> {
    if data.starts_with(b"\xff\xd8") {
        use jpeg_decoder::{Decoder, PixelFormat};
        let mut d = Decoder::new(data);
        d.set_max_decoding_buffer_size(32 << 20);
        d.read_info().map_err(|_| invalid())?;
        let info = d.info().ok_or_else(invalid)?;
        dimensions(info.width as usize, info.height as usize)?;
        let channels = match info.pixel_format {
            PixelFormat::L8 => 1,
            PixelFormat::RGB24 => 3,
            _ => return Err(invalid()),
        };
        let (w, h) = d.scale(size as u16, size as u16).map_err(|_| invalid())?;
        return Resize::new(w as usize, h as usize, size)?
            .all(&d.decode().map_err(|_| invalid())?, channels);
    }
    if data.starts_with(b"\x89PNG") {
        let mut d = png::Decoder::new(Cursor::new(data));
        d.set_limits(png::Limits { bytes: 24 << 20 });
        d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut r = d.read_info().map_err(|_| invalid())?;
        let mut out = Resize::new(r.info().width as usize, r.info().height as usize, size)?;
        let channels = r.output_color_type().0.samples();
        if r.info().interlaced {
            let n = r
                .output_buffer_size()
                .filter(|n| *n < 24 << 20)
                .ok_or_else(invalid)?;
            let mut buf = vec![0; n];
            r.next_frame(&mut buf).map_err(|_| invalid())?;
            return out.all(&buf, channels);
        }
        let mut y = 0;
        while let Some(row) = r.next_row().map_err(|_| invalid())? {
            out.line(y, row.data(), channels)?;
            y += 1;
        }
        return out.finish();
    }
    if data.starts_with(b"GIF8") {
        let mut opts = gif::DecodeOptions::new();
        opts.set_color_output(gif::ColorOutput::RGBA);
        opts.set_memory_limit(gif::MemoryLimit::Bytes(
            std::num::NonZeroU64::new(24 << 20).unwrap(),
        ));
        let mut reader = opts.read_info(data).map_err(|_| invalid())?;
        let frame = reader
            .read_next_frame()
            .map_err(|_| invalid())?
            .ok_or_else(invalid)?;
        return Resize::new(frame.width as usize, frame.height as usize, size)?
            .all(&frame.buffer, 4);
    }
    if data.starts_with(b"RIFF") {
        let mut r = image_webp::WebPDecoder::new(Cursor::new(data)).map_err(|_| invalid())?;
        r.set_memory_limit(32 << 20);
        let (w, h) = r.dimensions();
        let out = Resize::new(w as usize, h as usize, size)?;
        let ch = if r.has_alpha() { 4 } else { 3 };
        let mut buf = vec![
            0;
            r.output_buffer_size()
                .filter(|n| *n < 32 << 20)
                .ok_or_else(invalid)?
        ];
        r.read_image(&mut buf).map_err(|_| invalid())?;
        return out.all(&buf, ch);
    }
    Err(invalid())
}

type Request = (String, usize);
#[derive(Default)]
pub struct Art {
    items: HashMap<Request, (u64, Arc<Image>)>,
    busy: HashSet<Request>,
    failed: HashMap<Request, std::time::Instant>,
    pub requests: Vec<Request>,
    frame: u64,
}
impl Art {
    pub fn begin(&mut self) {
        self.frame += 1;
        self.requests.clear();
        self.failed
            .retain(|_, v| v.elapsed() < Duration::from_secs(50));
    }
    fn starter(&mut self, url: &str) -> Option<Arc<Image>> {
        let key = (url.to_owned(), THUMB);
        if let Some((used, img)) = self.items.get_mut(&key) {
            *used = self.frame;
            return Some(img.clone());
        }
        // Locally prepared thumbnails keep onboarding offline. These URLs
        // identify public artwork in the starter list, never Apple previews.
        #[cfg(feature = "store")]
        let mut pack: &[u8] = &[];
        #[cfg(not(feature = "store"))]
        let mut pack: &[u8] = include_bytes!("../build/picks.dat");
        if pack.is_empty() {
            return None;
        }
        let tag = id(url);
        while pack.len() >= 12 {
            let k = u64::from_le_bytes(pack[..8].try_into().ok()?);
            let size = u32::from_le_bytes(pack[8..12].try_into().ok()?) as usize;
            let bytes = pack.get(12..12 + size)?;
            if k == tag {
                let img = Arc::new(decode(bytes, THUMB).ok()?);
                self.items.insert(key, (self.frame, img.clone()));
                self.trim(16 << 20);
                return Some(img);
            }
            pack = &pack[12 + size..];
        }
        None
    }
    pub fn get(&mut self, url: &str, size: usize) -> Option<Arc<Image>> {
        if url.is_empty() {
            return None;
        }
        let key = (url.to_string(), if size > THUMB { FULL } else { THUMB });
        if key.1 == THUMB {
            if let Some((used, img)) = self.items.get_mut(&(url.to_string(), FULL)) {
                *used = self.frame;
                return Some(img.clone());
            }
        }
        if let Some((used, img)) = self.items.get_mut(&key) {
            *used = self.frame;
            return Some(img.clone());
        }
        let starter = self.starter(url);
        if key.1 == THUMB && starter.is_some() {
            return starter;
        }
        if !self.busy.contains(&key)
            && !self.failed.contains_key(&key)
            && !self.requests.contains(&key)
        {
            self.requests.push(key.clone());
        }
        starter
    }
    pub fn started(&mut self, k: Request) {
        self.busy.insert(k);
    }
    pub fn put(&mut self, key: Request, result: io::Result<Image>) {
        self.busy.remove(&key);
        match result {
            Ok(img) => {
                self.items.insert(key, (self.frame, Arc::new(img)));
                self.trim(16 << 20);
            }
            Err(_) => {
                self.failed.insert(key, std::time::Instant::now());
            }
        }
    }
    pub fn trim(&mut self, budget: usize) {
        let mut size: usize = self.items.values().map(|(_, i)| i.px.len() * 4).sum();
        while size > budget {
            let Some(k) = self
                .items
                .iter()
                .min_by_key(|p| p.1 .0)
                .map(|p| p.0.clone())
            else {
                break;
            };
            if let Some((_, i)) = self.items.remove(&k) {
                size -= i.px.len() * 4
            }
        }
    }
}
pub fn pictures(ch: &mut [crate::model::Chapter]) -> Vec<(u64, Vec<u8>)> {
    ch.iter_mut()
        .filter(|c| !c.picture.is_empty())
        .map(|c| (id(&c.art), std::mem::take(&mut c.picture)))
        .collect()
}
pub fn cache_pictures(store: &Store, pictures: Vec<(u64, Vec<u8>)>) {
    if pictures.is_empty() {
        return;
    }
    for (key, data) in pictures {
        let path = store.path(&format!("art.{key:016x}"));
        if !path.metadata().is_ok_and(|m| m.len() == data.len() as u64) {
            let _ = fs::write(path, data);
        }
    }
    let _ = trim_disk(store, BUDGET);
}
pub fn fetch(store: &Store, url: &str, size: usize) -> io::Result<Image> {
    let path = store.path(&format!("art.{:016x}", id(url)));
    let cached = fs::File::open(&path)
        .and_then(|f| net::bounded(f, MAX_BYTES))
        .ok();
    if let Some(bytes) = &cached {
        if let Ok(image) = decode(bytes, size) {
            return Ok(image);
        }
    }
    if url.starts_with("embedded:") {
        return Err(invalid());
    }
    let bytes = net::bytes(url, MAX_BYTES)?;
    let image = decode(&bytes, size)?;
    if bytes.len() <= 2 << 20 {
        let _ = fs::write(path, &bytes);
        let _ = trim_disk(store, BUDGET);
    }
    Ok(image)
}
pub fn trim_disk(store: &Store, budget: usize) -> io::Result<()> {
    let mut list = vec![];
    let mut total = 0usize;
    for entry in fs::read_dir(&store.0)?.flatten() {
        let name = entry.file_name();
        let Some(key) = name.to_str().and_then(|n| n.strip_prefix("flowerpod.art.")) else {
            continue;
        };
        if key.len() != 16 || !key.bytes().all(|v| v.is_ascii_hexdigit()) {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        list.push((
            meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            meta.len() as usize,
            entry.path(),
        ));
        total += meta.len() as usize;
    }
    list.sort();
    for (_, n, p) in list {
        if total <= budget {
            break;
        }
        if fs::remove_file(p).is_ok() {
            total -= n
        }
    }
    Ok(())
}
