//! A media subscription and its interruption token belong to one audio
//! descriptor. The worker and UI share it only for nonblocking writes and
//! control operations. Network reads, decoding and sleeps never hold the lock.
use super::{Control, Output};
use std::{
    fs::File,
    io::{self, Write},
    sync::{atomic::Ordering::Relaxed, Mutex},
    time::{Duration, Instant},
};

#[derive(Default)]
pub(super) struct Speaker {
    file: Option<File>,
    subscribed: bool,
    // Bound our part of the shared mix from the very first write, before
    // a route notification can arrive. Never flush another app's audio.
    queued_until: Option<Instant>,
}
impl Speaker {
    pub fn close(&mut self) {
        self.file = None;
        self.subscribed = false;
    }
    pub fn acknowledge(&self, token: i32) -> bool {
        self.subscribed && token != 0 && self.file.as_ref().is_some_and(|f| controls(f, token))
    }
    fn open(&mut self) -> io::Result<()> {
        if self.file.is_none() {
            let file = open_output()?;
            // Older firmware rejects this optional ioctl. PCM still works.
            self.subscribed = controls(&file, 0);
            self.file = Some(file);
        }
        Ok(())
    }
}

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
fn open_output() -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    File::options()
        .write(true)
        .custom_flags(libc::O_NONBLOCK)
        .open("/dev/violet/audio")
}
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
use violet::device::media_controls as controls;

#[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
fn open_output() -> io::Result<File> {
    Err(io::Error::other("No VioletOS audio device."))
}
#[cfg(not(all(target_os = "linux", target_arch = "aarch64")))]
fn controls(_: &File, _: i32) -> bool {
    false
}

pub(super) struct Sink<'a> {
    speaker: &'a Mutex<Speaker>,
    control: &'a Control,
}
impl<'a> Sink<'a> {
    pub fn new(speaker: &'a Mutex<Speaker>, control: &'a Control) -> Self {
        Self { speaker, control }
    }
    pub fn connect(&self) -> io::Result<()> {
        let mut speaker = self.speaker.lock().unwrap();
        if !self.control.cancel() && !self.control.paused.load(Relaxed) {
            speaker.open()?;
        }
        Ok(())
    }
}
impl Output for Sink<'_> {
    fn release(&mut self) {
        let mut speaker = self.speaker.lock().unwrap();
        // Closing a subscribed stream on pause would lose the headset's
        // Play command. Seeking must also preserve an outstanding loss token.
        if !speaker.subscribed {
            speaker.close()
        }
    }
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let mut speaker = self.speaker.lock().unwrap();
        if self.control.cancel() || self.control.paused.load(Relaxed) {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        speaker.open()?;
        let now = Instant::now();
        let until = speaker.queued_until.unwrap_or(now);
        let limit = budget(now, until).min(data.len());
        if limit == 0 {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let written = speaker.file.as_mut().unwrap().write(&data[..limit])?;
        speaker.queued_until = Some(
            now.max(until)
                + Duration::from_nanos(written as u64 * 1_000_000_000 / BYTES_PER_SECOND),
        );
        Ok(written)
    }
}

const BYTES_PER_SECOND: u64 = 48_000 * 4; // 16-bit stereo
fn budget(now: Instant, until: Instant) -> usize {
    let free = Duration::from_millis(110).saturating_sub(until.saturating_duration_since(now));
    // Offer complete frames only. The device can still accept a partial write.
    free.as_millis() as usize * (BYTES_PER_SECOND / 1000) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffer_refills_as_audio_plays_and_never_builds_up_credit() {
        let now = Instant::now();
        assert_eq!(budget(now, now), 110 * 192);
        assert_eq!(budget(now, now + Duration::from_millis(75)), 35 * 192);
        assert_eq!(budget(now, now + Duration::from_millis(130)), 0);
        assert_eq!(budget(now + Duration::from_secs(10), now), 110 * 192);
    }
}
