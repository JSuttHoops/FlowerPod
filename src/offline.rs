//! Local, streaming Ogg Opus encoding for offline episodes. A single 20 ms
//! packet and one Ogg page are enough. No large PCM or source file is kept.
use crate::{
    audio::{self, Output},
    model::*,
};
use ogg::{PacketWriteEndInfo as End, PacketWriter};
use rusty_opus::{Application, OpusEncoder};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, BufWriter, Write},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        Arc,
    },
};
use symphonia::core::io::MediaSource;

pub const MAX: u64 = 512 << 20;
const FRAME: usize = 960;
const DELAY: usize = 312;
const SERIAL: u32 = 0x46504f44;

#[derive(Default, Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quality {
    #[default]
    Original,
    Balanced,
    Efficiency,
}
#[derive(Default, Copy, Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub source: usize,
    pub quality: Quality,
}
impl Quality {
    pub fn name(self) -> &'static str {
        match self {
            Self::Original => "Original",
            Self::Balanced => "Balanced",
            Self::Efficiency => "Efficiency",
        }
    }
    pub fn rate(self) -> u32 {
        match self {
            Self::Original => 0,
            Self::Balanced => 64000,
            Self::Efficiency => 32000,
        }
    }
    pub fn estimate(self, media: &Media, ms: u64) -> Option<u64> {
        if self == Self::Original && media.bytes > 0 {
            return Some(media.bytes);
        }
        if ms == 0 {
            return None;
        }
        if self == Self::Original {
            let bps = media.bps();
            return (bps > 0).then(|| ms.saturating_mul(bps as u64) / 8000);
        }
        let packets = ms
            .saturating_mul(48)
            .saturating_add(DELAY as u64)
            .div_ceil(FRAME as u64);
        // One lacing byte per packet and a page header every second.
        Some(
            packets
                .saturating_mul(self.rate() as u64 / 400 + 1)
                .saturating_add(packets.div_ceil(50) * 27)
                .saturating_add(100),
        )
    }
}
impl Media {
    pub fn bps(&self) -> u32 {
        if self.bitrate < 1000 {
            self.bitrate * 1000
        } else {
            self.bitrate
        }
    }
    pub fn label_for_download(&self, ms: u64) -> String {
        let mime = self
            .mime
            .split(';')
            .next()
            .unwrap_or("")
            .trim_start_matches("audio/");
        let ext = match mime {
            "mpeg" | "mp3" => "MP3".to_owned(),
            "x-m4a" | "mp4" => "M4A".to_owned(),
            "" | "application/octet-stream" => "Publisher file".to_owned(),
            v => v.to_ascii_uppercase(),
        };
        let mut parts = vec![ext];
        if self.bps() > 0 {
            parts.push(format!("{} kbps", self.bps() / 1000))
        } else if self.bytes > 0 && ms > 0 {
            parts.push(format!("~{} kbps", self.bytes.saturating_mul(8) / ms))
        }
        if !self.language.is_empty() {
            parts.push(self.language.clone())
        }
        parts.join("  ·  ")
    }
}
pub fn size(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.2} GB", n as f64 / 1e9)
    } else if n >= 1_000_000 {
        format!("{:.1} MB", n as f64 / 1e6)
    } else {
        format!("{} KB", n.div_ceil(1000))
    }
}
pub fn estimate_label(q: Quality, media: &Media, duration: u64) -> String {
    match q.estimate(media, duration) {
        None => "Size unknown".to_owned(),
        Some(bytes) if q == Quality::Original && media.bytes != 0 => size(bytes),
        Some(bytes) => format!("~{}", size(bytes)),
    }
}
/// Count only bytes accepted by the sink. This also caps a file whose
/// duration is unknown, without trusting an enclosure's declared length.
struct Counting<'a, W> {
    dest: W,
    bytes: &'a AtomicU64,
}
impl<W: Write> Write for Counting<'_, W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if self.bytes.load(Relaxed) + b.len() as u64 > MAX {
            return Err(io::Error::other("Download exceeds 512 MB."));
        }
        let n = self.dest.write(b)?;
        self.bytes.fetch_add(n as u64, Relaxed);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.dest.flush()
    }
}
struct Encoder<W: Write> {
    encoder: OpusEncoder,
    writer: PacketWriter<'static, W>,
    channels: usize,
    pending: Vec<f32>,
    frames: u64,
    input: u64,
}
fn encode_error() -> io::Error {
    io::Error::other("Could not convert this episode. Try Original.")
}
impl<W: Write> Encoder<W> {
    fn new(w: W, quality: Quality) -> io::Result<Self> {
        if quality == Quality::Original {
            return Err(encode_error());
        }
        let channels = if quality == Quality::Efficiency { 1 } else { 2 };
        let mut encoder =
            OpusEncoder::new(48000, channels, Application::Audio).map_err(|_| encode_error())?;
        encoder.bitrate_bps = quality.rate() as i32;
        encoder.use_cbr = true;
        encoder.complexity = 4;
        let mut writer = PacketWriter::new(w);
        let mut header = b"OpusHead".to_vec();
        header.extend([1, channels as u8]);
        header.extend((DELAY as u16).to_le_bytes());
        header.extend(48000u32.to_le_bytes());
        header.extend([0, 0, 0]);
        writer.write_packet(header, SERIAL, End::EndPage, 0)?;
        let mut tags = b"OpusTags".to_vec();
        tags.extend(9u32.to_le_bytes());
        tags.extend(b"FlowerPod");
        tags.extend(0u32.to_le_bytes());
        writer.write_packet(tags, SERIAL, End::EndPage, 0)?;
        Ok(Self {
            encoder,
            writer,
            channels,
            pending: Vec::with_capacity(FRAME * channels),
            frames: 0,
            input: 0,
        })
    }
    fn packet(&mut self, last: bool) -> io::Result<()> {
        let mut buf = [0; 1275];
        let n = self
            .encoder
            .encode(&self.pending, FRAME, &mut buf)
            .map_err(|_| encode_error())?;
        if n == 0 {
            return Err(encode_error());
        }
        self.frames += 1;
        let end = if last {
            End::EndStream
        } else if self.frames.is_multiple_of(50) {
            End::EndPage
        } else {
            End::NormalPacket
        };
        let pos = if last {
            self.input + DELAY as u64
        } else {
            self.frames * FRAME as u64
        };
        self.writer
            .write_packet(buf[..n].to_vec(), SERIAL, end, pos)?;
        self.pending.clear();
        Ok(())
    }
    fn finish(mut self) -> io::Result<()> {
        if self.input == 0 {
            return Err(encode_error());
        }
        if self.pending.len() / self.channels + DELAY > FRAME {
            self.pending.resize(FRAME * self.channels, 0.);
            self.packet(false)?;
        }
        self.pending.resize(FRAME * self.channels, 0.);
        self.packet(true)?;
        self.writer.inner_mut().flush()
    }
}
impl<W: Write> Output for Encoder<W> {
    fn release(&mut self) {}
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        for fr in data.as_chunks::<4>().0 {
            let left = i16::from_le_bytes([fr[0], fr[1]]) as f32 / 32768.;
            let right = i16::from_le_bytes([fr[2], fr[3]]) as f32 / 32768.;
            if self.channels == 1 {
                self.pending.push((left + right) * 0.5)
            } else {
                self.pending.extend([left, right])
            }
            self.input += 1;
            if self.pending.len() == FRAME * self.channels {
                self.packet(false)?;
            }
        }
        Ok(data.len())
    }
}

pub fn encode(
    input: Box<dyn MediaSource>,
    dest: impl Write,
    media: &Media,
    quality: Quality,
    counter: &AtomicU64,
    cancel: &Arc<AtomicBool>,
) -> io::Result<Vec<Chapter>> {
    let w = Counting {
        dest: BufWriter::with_capacity(65536, dest),
        bytes: counter,
    };
    let mut sink = Encoder::new(w, quality)?;
    let chapters = audio::convert(input, &media.url, cancel.clone(), &mut sink)?;
    if cancel.load(Relaxed) {
        return Err(io::Error::other("Download cancelled."));
    }
    sink.finish()?;
    Ok(chapters)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    #[derive(Default)]
    struct Samples {
        frames: u64,
        peak: u16,
    }
    impl Output for Samples {
        fn release(&mut self) {}
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.frames += (bytes.len() / 4) as u64;
            for s in bytes.as_chunks::<4>().0 {
                self.peak = self
                    .peak
                    .max(i16::from_le_bytes([s[0], s[1]]).unsigned_abs())
            }
            Ok(bytes.len())
        }
    }
    #[test]
    fn original_uses_feed_size_and_estimates_include_container() {
        let file = Media {
            bytes: 110_000_000,
            bitrate: 128_000,
            ..Default::default()
        };
        assert_eq!(estimate_label(Quality::Original, &file, 0), "110.0 MB");
        assert_eq!(Quality::Efficiency.estimate(&file, 0), None);
        let balanced = Quality::Balanced.estimate(&file, 3600000).unwrap();
        let compact = Quality::Efficiency.estimate(&file, 3600000).unwrap();
        assert!((29_000_000..29_150_000).contains(&balanced));
        assert!((14_600_000..14_800_000).contains(&compact));
    }
    #[test]
    fn both_offline_options_play_through_the_normal_decoder() {
        let src = include_bytes!("../assets/test/pulse.mp3");
        let cancel = Arc::new(AtomicBool::new(false));
        let media = Media {
            url: "tone.mp3".into(),
            ..Media::default()
        };
        for quality in [Quality::Efficiency, Quality::Balanced] {
            let mut bytes = vec![];
            let n = AtomicU64::new(0);
            encode(
                Box::new(Cursor::new(&src[..])),
                &mut bytes,
                &media,
                quality,
                &n,
                &cancel,
            )
            .unwrap();
            assert!(bytes.starts_with(b"OggS"));
            assert_eq!(bytes.len() as u64, n.load(Relaxed));
            assert_eq!(&bytes[28..36], b"OpusHead");
            assert_eq!(
                bytes[37],
                if quality == Quality::Efficiency { 1 } else { 2 }
            );
            let mut samples = Samples::default();
            let stored = bytes.len();
            let dir = std::path::Path::new("build/codec-test");
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join(format!("{}.opus", quality.name())), &bytes).unwrap();
            audio::convert(
                Box::new(Cursor::new(bytes)),
                &media.url,
                cancel.clone(),
                &mut samples,
            )
            .unwrap();
            println!(
                "{}: {} bytes, {} frames, peak {}",
                quality.name(),
                stored,
                samples.frames,
                samples.peak
            );
            assert!(samples.frames.abs_diff(192000) < 5200);
            assert!(samples.peak > 90);
            assert!(
                quality
                    .estimate(&media, 4000)
                    .unwrap()
                    .abs_diff(stored as u64)
                    < 900
            );
        }
    }
}
