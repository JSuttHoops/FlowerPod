//! One decoder worker. Replacing an episode invalidates the old session
//! immediately, including a pending network read. Position is measured at
//! the PCM sink, never inferred from wall time while buffering.
use crate::{
    model::Chapter,
    source::{Peek, Remote},
    stretch::Converter,
};
use std::{
    fs::File,
    io,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU16, AtomicU64, AtomicU8, Ordering::Relaxed},
        mpsc, Arc, Mutex, OnceLock,
    },
    thread,
    time::Duration,
};
use symphonia::core::{
    audio::SampleBuffer,
    codecs::DecoderOptions,
    errors::Error as SymError,
    formats::{FormatOptions, SeekMode, SeekTo},
    io::{MediaSource, MediaSourceStream},
    meta::MetadataOptions,
    probe::Hint,
    units::Time,
};
pub const BUFFERING: u8 = 1;
pub const PLAYING: u8 = 2;
pub const ENDED: u8 = 3;
pub const ERROR: u8 = 4;
const NONE: u64 = u64::MAX;
pub struct Track {
    pub url: String,
    pub local: Option<PathBuf>,
    pub position: u64,
    pub duration: u64,
    pub speed: u16,
}
pub struct Control {
    pub stop: Arc<AtomicBool>,
    pub paused: AtomicBool,
    pub position: AtomicU64,
    pub duration: AtomicU64,
    pub phase: AtomicU8,
    pub speed: AtomicU16,
    pub error: Mutex<String>,
    pub chapters: Mutex<Option<Vec<Chapter>>>,
    seek: AtomicU64,
    sleeping: OnceLock<thread::Thread>,
    pub can_seek: AtomicBool,
    pub stop_at: AtomicU64,
}
impl Control {
    pub(crate) fn new(t: &Track) -> Self {
        Self {
            stop: Arc::new(AtomicBool::new(false)),
            paused: AtomicBool::new(false),
            position: AtomicU64::new(t.position),
            speed: AtomicU16::new(t.speed),
            duration: AtomicU64::new(t.duration),
            phase: AtomicU8::new(BUFFERING),
            error: Mutex::default(),
            chapters: Mutex::default(),
            sleeping: OnceLock::new(),
            seek: AtomicU64::new(if t.position > 0 { t.position } else { NONE }),
            can_seek: AtomicBool::new(true),
            stop_at: AtomicU64::new(NONE),
        }
    }
    pub fn seek(&self, pos: u64) {
        self.position.store(pos, Relaxed);
        self.seek.store(pos, Relaxed);
        self.wake();
    }
    pub fn resume(&self) {
        self.paused.store(false, Relaxed);
        self.wake();
    }
    fn wake(&self) {
        if let Some(worker) = self.sleeping.get() {
            worker.unpark();
        }
    }
    fn wait_for_play(&self) {
        // Register first, then recheck in case Play arrived during release.
        self.sleeping.get_or_init(thread::current);
        while self.paused.load(Relaxed) && !self.cancel() && self.seek.load(Relaxed) == NONE {
            thread::park_timeout(Duration::from_secs(1));
        }
    }
    pub fn playing(&self) -> bool {
        !self.paused.load(Relaxed) && self.phase.load(Relaxed) < ENDED
    }
    pub fn until(&self, ms: Option<u64>) {
        self.stop_at.store(ms.unwrap_or(NONE), Relaxed)
    }
    fn cancel(&self) -> bool {
        self.stop.load(Relaxed)
    }
}
mod speaker;
use speaker::Speaker;

pub struct Player {
    speaker: Arc<Mutex<Speaker>>,
    tx: mpsc::Sender<(Track, Arc<Control>)>,
    pub ctrl: Option<Arc<Control>>,
}
impl Player {
    pub fn new() -> io::Result<Self> {
        let (tx, rx) = mpsc::channel::<(Track, Arc<Control>)>();
        let speaker = Arc::new(Mutex::new(Speaker::default()));
        let sink = speaker.clone();
        thread::Builder::new()
            .name("audio".into())
            .stack_size(2 << 20)
            .spawn(move || {
                while let Ok((t, ctl)) = rx.recv() {
                    if ctl.cancel() {
                        continue;
                    }
                    let result = play(&t, &ctl, &sink);
                    if ctl.cancel() {
                        continue;
                    }
                    match result {
                        Ok(()) => ctl.phase.store(ENDED, Relaxed),
                        Err(e) => {
                            *ctl.error.lock().unwrap() = e.to_string();
                            ctl.phase.store(ERROR, Relaxed);
                        }
                    }
                }
            })?;
        Ok(Self {
            tx,
            ctrl: None,
            speaker,
        })
    }
    pub fn acknowledge(&self, token: i32) -> bool {
        self.speaker.lock().unwrap().acknowledge(token)
    }
    pub fn start(&mut self, track: Track) {
        // The subscription belongs to the listening session, across queue transitions.
        self.cancel();
        let ctl = Arc::new(Control::new(&track));
        if self.tx.send((track, ctl.clone())).is_err() {
            ctl.phase.store(ERROR, Relaxed)
        }
        self.ctrl = Some(ctl);
    }
    pub fn release_output(&self) {
        self.speaker.lock().unwrap().close();
    }
    pub fn stop(&mut self) {
        self.cancel();
        self.release_output();
    }
    fn cancel(&mut self) {
        if let Some(c) = self.ctrl.take() {
            c.stop.store(true, Relaxed);
            c.wake();
        }
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.stop()
    }
}
fn play(t: &Track, c: &Control, speaker: &Mutex<Speaker>) -> io::Result<()> {
    let mut output = speaker::Sink::new(speaker, c);
    output.connect()?;
    let stream: Box<dyn MediaSource> = match &t.local {
        Some(p) => Box::new(File::open(p)?),
        None => Box::new(Remote::new(&t.url, c.stop.clone())?),
    };
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    violet::log(if t.local.is_some() {
        "FlowerPod using offline audio"
    } else {
        "FlowerPod streaming audio"
    });
    decode(stream, &t.url, c, &mut output)
}
pub(crate) trait Output {
    fn release(&mut self);
    fn write(&mut self, data: &[u8]) -> io::Result<usize>;
}
fn write_pcm(
    c: &Control,
    out: &mut impl Output,
    bytes: &[u8],
    start: u64,
    end: u64,
) -> io::Result<()> {
    let mut done = 0;
    while done < bytes.len() {
        if c.cancel() || c.seek.load(Relaxed) != NONE {
            return Ok(());
        }
        if c.paused.load(Relaxed) {
            out.release();
            c.wait_for_play();
            continue;
        }
        match out.write(&bytes[done..]) {
            Ok(0) => thread::sleep(Duration::from_millis(6)),
            Ok(n) => {
                done += n;
                let pos = start + (end - start).saturating_mul(done as u64) / bytes.len() as u64;
                c.phase.store(PLAYING, Relaxed);
                if c.seek.load(Relaxed) == NONE {
                    c.position.store(pos, Relaxed)
                }
                if pos >= c.stop_at.load(Relaxed) {
                    c.stop_at.store(NONE, Relaxed);
                    c.paused.store(true, Relaxed);
                    out.release();
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(6))
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return Err(io::Error::other("Audio output is unavailable.")),
        }
    }
    Ok(())
}
fn time_ms(t: Time) -> u64 {
    t.seconds
        .saturating_mul(1000)
        .saturating_add((t.frac * 1000.) as u64)
}
/// Run the same decoder and sample conversion as playback, at 1x, without
/// opening the phone speaker or altering the listener's current session.
pub(crate) fn convert(
    input: Box<dyn MediaSource>,
    url: &str,
    cancel: Arc<AtomicBool>,
    out: &mut impl Output,
) -> io::Result<Vec<Chapter>> {
    let t = Track {
        url: url.into(),
        local: None,
        position: 0,
        duration: 0,
        speed: 100,
    };
    let mut c = Control::new(&t);
    c.stop = cancel;
    decode(input, url, &c, out)?;
    Ok(c.chapters.into_inner().unwrap().unwrap_or_default())
}

fn unsupported() -> io::Error {
    io::Error::other("Can't decode this audio. Try another source.")
}
enum Decoder {
    Native(
        Box<dyn symphonia::core::codecs::Decoder>,
        Option<SampleBuffer<f32>>,
    ),
    Opus {
        codec: Box<rusty_opus::OpusDecoder>,
        channels: usize,
        buffer: Vec<f32>,
        gain: f32,
    },
}
impl Decoder {
    fn open(p: &symphonia::core::codecs::CodecParameters) -> io::Result<Self> {
        if p.codec == symphonia::core::codecs::CODEC_TYPE_OPUS {
            let channels = p
                .channels
                .map(|c| c.count())
                .filter(|n| matches!(n, 1 | 2))
                .ok_or_else(unsupported)?;
            let codec =
                Box::new(rusty_opus::OpusDecoder::new(48000, channels).map_err(|_| unsupported())?);
            let gain = p
                .extra_data
                .as_ref()
                .and_then(|d| d.get(16..18))
                .map(|g| 10f32.powf(i16::from_le_bytes([g[0], g[1]]) as f32 / 5120.))
                .unwrap_or(1.);
            Ok(Self::Opus {
                codec,
                channels,
                buffer: vec![0.; 5760 * channels],
                gain,
            })
        } else {
            let codec = symphonia::default::get_codecs()
                .make(p, &DecoderOptions::default())
                .map_err(|_| unsupported())?;
            Ok(Self::Native(codec, None))
        }
    }
    fn reset(&mut self) -> io::Result<()> {
        match self {
            Decoder::Native(d, _) => d.reset(),
            Decoder::Opus {
                codec, channels, ..
            } => {
                **codec =
                    rusty_opus::OpusDecoder::new(48000, *channels).map_err(|_| unsupported())?
            }
        }
        Ok(())
    }
    fn samples(
        &mut self,
        p: &symphonia::core::formats::Packet,
    ) -> Result<(&[f32], usize, u32), SymError> {
        match self {
            Self::Opus {
                codec,
                channels,
                buffer,
                gain,
            } => {
                if p.buf().is_empty() || p.buf().len() > 65536 {
                    return Err(SymError::DecodeError("Invalid Opus packet"));
                }
                let frames = codec
                    .decode(p.buf(), 5760, buffer)
                    .map_err(|_| SymError::DecodeError("Invalid Opus stream"))?;
                let samples = buffer
                    .get_mut(..frames * *channels)
                    .ok_or(SymError::DecodeError("Invalid frame count"))?;
                if *gain != 1. {
                    for sample in samples.iter_mut() {
                        *sample *= *gain
                    }
                }
                Ok((samples, *channels, 48000))
            }
            Self::Native(codec, buf) => {
                let audio = codec.decode(p)?;
                let spec = *audio.spec();
                let ch = spec.channels.count();
                if ch == 0
                    || ch > 8
                    || spec.rate < 4000
                    || spec.rate > 384000
                    || audio.capacity() > 1 << 18
                {
                    return Err(SymError::Unsupported("Invalid audio format"));
                }
                if buf
                    .as_ref()
                    .is_none_or(|b| b.capacity() < audio.capacity() * ch)
                {
                    *buf = Some(SampleBuffer::new(audio.capacity() as u64, spec))
                }
                let samples = buf.as_mut().unwrap();
                samples.copy_interleaved_ref(audio);
                Ok((samples.samples(), ch, spec.rate))
            }
        }
    }
}
fn decode(
    input: Box<dyn MediaSource>,
    url: &str,
    c: &Control,
    out: &mut impl Output,
) -> io::Result<()> {
    let seekable = input.is_seekable();
    c.can_seek.store(seekable, Relaxed);
    let (stream, metadata) = Peek::inspect(input)?;
    *c.chapters.lock().unwrap() = Some(metadata);
    let mss = MediaSourceStream::new(Box::new(stream), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = url
        .split(['?', '#'])
        .next()
        .and_then(|s| s.rsplit_once('.'))
        .map(|p| p.1)
        .filter(|s| s.len() < 9)
    {
        hint.with_extension(ext);
    }

    let mut format = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|_| unsupported())?
        .format;
    let track = format
        .tracks()
        .iter()
        .find(|t| {
            t.codec_params.codec == symphonia::core::codecs::CODEC_TYPE_OPUS
                || symphonia::default::get_codecs()
                    .get_codec(t.codec_params.codec)
                    .is_some()
        })
        .ok_or_else(unsupported)?;
    let id = track.id;
    let base = track.codec_params.time_base;
    if let (Some(b), Some(n)) = (base, track.codec_params.n_frames) {
        let d = time_ms(b.calc_time(n));
        if d > 0 && d < 365 * 86400000u64 {
            c.duration.store(d, Relaxed)
        }
    }
    let mut decoder = Decoder::open(&track.codec_params)?;
    let mut converter = Converter::default();
    let mut pcm = Vec::with_capacity(32768);

    let mut bad_frames = 0;
    let mut played = false;
    let mut wanted = 0;
    let mut fallback = 0u64;
    let mut last_output = 0u64;
    loop {
        if c.cancel() {
            return Ok(());
        }
        let pos = c.seek.swap(NONE, Relaxed);
        if pos != NONE {
            out.release();
            if !seekable {
                return Err(io::Error::other("Seeking needs an offline copy."));
            }
            c.phase.store(BUFFERING, Relaxed);
            let target = Time::new(pos / 1000, (pos % 1000) as f64 / 1000.);
            let jump = format
                .seek(
                    SeekMode::Coarse,
                    SeekTo::Time {
                        time: target,
                        track_id: Some(id),
                    },
                )
                .map_err(|_| {
                    c.can_seek.store(false, Relaxed);
                    io::Error::other("Cannot seek this stream. Try downloading it.")
                })?;
            decoder.reset()?;
            converter = Converter::default();
            wanted = pos;
            fallback = base
                .map(|b| time_ms(b.calc_time(jump.actual_ts)))
                .unwrap_or(pos);
            last_output = pos;
            c.position.store(pos, Relaxed);
        }
        if c.paused.load(Relaxed) {
            out.release();
            c.wait_for_play();
            continue;
        }
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymError::IoError(e)) if e.kind() == io::ErrorKind::UnexpectedEof && played => {
                if c.seek.load(Relaxed) != NONE {
                    continue;
                }
                pcm.clear();
                converter.finish(&mut pcm);
                write_pcm(c, out, &pcm, last_output, last_output.max(fallback))?;
                let duration = c.duration.load(Relaxed);
                if duration > 0 && fallback + 15000 < duration.saturating_mul(97) / 100 {
                    return Err(io::Error::other("Stream interrupted. Tap play to resume."));
                }
                return Ok(());
            }
            Err(SymError::IoError(_)) => {
                return Err(io::Error::other("Stream interrupted. Tap play to resume."))
            }
            Err(_) => return Err(unsupported()),
        };
        if packet.track_id() != id {
            continue;
        }
        let (samples, ch, rate) = match decoder.samples(&packet) {
            Ok(a) => {
                bad_frames = 0;
                a
            }
            Err(SymError::DecodeError(_)) if bad_frames < 16 => {
                bad_frames += 1;
                continue;
            }
            Err(_) => return Err(unsupported()),
        };
        let start = base.map_or(fallback, |b| time_ms(b.calc_time(packet.ts())));
        let end = start.saturating_add((samples.len() / ch) as u64 * 1000 / rate as u64);
        fallback = end;
        if end <= wanted {
            continue;
        }
        let offset =
            (wanted.saturating_sub(start).saturating_mul(rate as u64) / 1000) as usize * ch;
        if offset >= samples.len() {
            continue;
        }
        pcm.clear();
        let speed = c.speed.load(Relaxed);
        converter.push(&samples[offset..], ch, rate, speed, &mut pcm);
        if !pcm.is_empty() {
            let t = end.max(last_output);
            write_pcm(c, out, &pcm, last_output, t)?;
            last_output = t;
            played = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    struct Probe<'a> {
        ctl: &'a Control,
        count: usize,
        bytes: usize,
        released: usize,
    }
    impl Output for Probe<'_> {
        fn release(&mut self) {
            self.released += 1
        }
        fn write(&mut self, data: &[u8]) -> io::Result<usize> {
            self.count += 1;
            if self.count == 2 {
                self.ctl.seek(2400)
            }
            if self.count == 5 {
                self.ctl.seek(1100)
            }
            if self.count.is_multiple_of(21) {
                return Err(io::ErrorKind::WouldBlock.into());
            }
            let n = data.len().min(3072);
            self.bytes += n;
            Ok(n)
        }
    }
    fn input() -> Track {
        Track {
            url: "probe.mp3".into(),
            local: None,
            position: 0,
            duration: 0,
            speed: 100,
        }
    }
    #[test]
    fn audio_writes_track_pause_seek_and_partial_device_writes() {
        let c = Control::new(&input());
        let mut p = Probe {
            ctl: &c,
            count: 0,
            bytes: 0,
            released: 0,
        };
        c.paused.store(true, Relaxed);
        std::thread::scope(|s| {
            s.spawn(|| {
                thread::sleep(Duration::from_millis(40));
                c.seek(5000);
                c.resume()
            });
            write_pcm(&c, &mut p, &[1; 8192], 0, 100).unwrap();
        });
        assert_eq!(p.bytes, 0);
        assert_eq!(c.position.load(Relaxed), 5000);
        c.seek.store(NONE, Relaxed);
        write_pcm(&c, &mut p, &[1; 8192], 5000, 5100).unwrap();
        assert_eq!(p.bytes, 6144);
        assert_eq!(c.position.load(Relaxed), 2400);
    }
    #[test]
    fn decodes_and_seeks_real_packets() {
        let raw = include_bytes!("../assets/test/pulse.mp3");
        let c = Control::new(&input());
        let mut p = Probe {
            ctl: &c,
            count: 0,
            bytes: 0,
            released: 0,
        };
        decode(Box::new(Cursor::new(&raw[..])), "test.mp3", &c, &mut p).unwrap();
        assert!(p.released >= 2);
        assert!(p.bytes > 300000);
        assert!(c.position.load(Relaxed) > 3500);
    }
}
