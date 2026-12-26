//! Bounded, seekable Symphonia input. A range is reopened on the *final*
//! media host first, avoiding repeated tracking redirect chains. Reject changed
//! lengths and mismatched ranges. Never restart audio at zero for a failed seek.
use crate::net::{open_media, OpenMedia};
use std::{
    io::{self, Read, Seek, SeekFrom},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
use symphonia::core::io::MediaSource;
pub struct Remote {
    origin: String,
    response: OpenMedia,
    offset: u64,
    cancelled: Arc<AtomicBool>,
    retries: u8,
}
impl Remote {
    pub fn new(url: &str, stop: Arc<AtomicBool>) -> io::Result<Self> {
        Ok(Self {
            origin: url.into(),
            response: open_media(url, 0, "", None)?,
            offset: 0,
            cancelled: stop,
            retries: 0,
        })
    }
    fn restart(&mut self, at: u64) -> io::Result<()> {
        if !self.response.seekable && at != 0 {
            return Err(io::Error::other("Stream is not seekable."));
        }
        if self.cancelled.load(Ordering::Relaxed) {
            return Err(io::Error::other("Stopped"));
        }
        let open = |url| open_media(url, at, &self.response.validator, self.response.total);
        let resp = open(&self.response.final_url).or_else(|err| {
            if self.response.final_url == self.origin {
                Err(err)
            } else {
                open(&self.origin)
            }
        })?;
        self.response = resp;
        self.offset = at;
        Ok(())
    }
}
impl Read for Remote {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() || self.response.total.is_some_and(|size| self.offset >= size) {
            return Ok(0);
        }
        loop {
            if self.cancelled.load(Ordering::Relaxed) {
                return Err(io::Error::other("Stopped"));
            }
            match self.response.body.read(out) {
                Ok(n) if n > 0 || self.response.total.is_none() => {
                    self.offset += n as u64;
                    if n > 0 {
                        self.retries = 0
                    }
                    return Ok(n);
                }
                result => {
                    if self.retries >= 2 || !self.response.seekable {
                        return Err(result
                            .err()
                            .unwrap_or_else(|| io::Error::other("Stream ended early.")));
                    }
                    self.retries += 1;
                    self.restart(self.offset)?;
                }
            }
        }
    }
}
impl Seek for Remote {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let at = match from {
            SeekFrom::Current(n) => self.offset.checked_add_signed(n),
            SeekFrom::End(n) => self.response.total.and_then(|s| s.checked_add_signed(n)),
            SeekFrom::Start(n) => Some(n),
        }
        .filter(|p| self.response.total.is_none_or(|size| *p <= size))
        .ok_or_else(|| io::Error::other("Invalid stream offset"))?;
        if at == self.offset {
            return Ok(at);
        }
        if self.response.total == Some(at) {
            self.offset = at;
            return Ok(at);
        }
        if at > self.offset && at - self.offset < 65536 {
            let n = at - self.offset;
            if io::copy(&mut self.take(n), &mut io::sink())? != n {
                return Err(io::Error::other("Stream stopped early."));
            }
        } else {
            self.restart(at)?
        }
        Ok(self.offset)
    }
}
impl MediaSource for Remote {
    fn byte_len(&self) -> Option<u64> {
        self.response.total
    }
    fn is_seekable(&self) -> bool {
        self.response.seekable
    }
}

pub struct Peek {
    input: Box<dyn MediaSource>,
    prefix: Vec<u8>,
    pos: u64,
}
impl Peek {
    pub fn inspect(
        mut input: Box<dyn MediaSource>,
    ) -> io::Result<(Self, Vec<crate::model::Chapter>)> {
        let mut prefix = Vec::new();
        input.by_ref().take(10).read_to_end(&mut prefix)?;
        if prefix.starts_with(b"ID3")
            && prefix.len() == 10
            && prefix[6..10].iter().all(|b| *b < 128)
        {
            let n = prefix[6..10].iter().fold(0, |a, &b| (a << 7) | b as u64);
            if n <= 3 << 20 {
                input.by_ref().take(n).read_to_end(&mut prefix)?;
            }
        }
        let ch = crate::timeline::id3(&prefix);
        Ok((
            Self {
                input,
                prefix,
                pos: 0,
            },
            ch,
        ))
    }
}
impl Read for Peek {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = if self.pos < self.prefix.len() as u64 {
            (&self.prefix[self.pos as usize..]).read(buf)?
        } else {
            self.input.read(buf)?
        };
        self.pos += n as u64;
        Ok(n)
    }
}
impl Seek for Peek {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let pos = match pos {
            SeekFrom::Current(n) => SeekFrom::Start(
                self.pos
                    .checked_add_signed(n)
                    .ok_or_else(|| io::Error::other("Invalid offset"))?,
            ),
            f => f,
        };
        if let SeekFrom::Start(n) = pos {
            if n == self.pos {
                return Ok(n);
            }
            if n < self.prefix.len() as u64 {
                if self.pos > self.prefix.len() as u64 {
                    self.input.seek(SeekFrom::Start(self.prefix.len() as u64))?;
                }
                self.pos = n;
                return Ok(n);
            }
        }
        self.pos = self.input.seek(pos)?;
        Ok(self.pos)
    }
}
impl MediaSource for Peek {
    fn byte_len(&self) -> Option<u64> {
        self.input.byte_len()
    }
    fn is_seekable(&self) -> bool {
        self.input.is_seekable()
    }
}
