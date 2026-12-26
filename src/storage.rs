//! Application data is confined to /data/flowerpod.*. Only replace a
//! previous version after the complete write has reached the storage service.
use crate::{model::*, net};
use crate::{
    offline::{self, Quality, MAX},
    verification::Verification,
};
use miniz_oxide::{deflate::compress_to_vec_zlib, inflate::decompress_to_vec_zlib_with_limit};
use serde::{de::DeserializeOwned, Serialize};
use std::sync::{atomic::AtomicBool, Arc};
use std::{
    fs::{self, File},
    io::{self, BufWriter, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
use symphonia::core::io::MediaSource;

#[derive(Clone)]
pub struct Store(pub PathBuf);
impl Store {
    pub fn path(&self, key: &str) -> PathBuf {
        self.0.join(format!("flowerpod.{key}"))
    }
    pub fn audio(&self, k: Key) -> PathBuf {
        self.path(&format!("audio.{:016x}.{:016x}", k.show, k.ep))
    }
    fn show(&self, k: Id) -> PathBuf {
        self.path(&format!("rss.{k:016x}"))
    }
    pub fn library(&self) -> io::Result<Library> {
        match load(&self.path("library"), 8 << 20) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Library::default()),
            result => result,
        }
    }
    pub fn save(&self, lib: &Library) -> io::Result<()> {
        save(&self.path("library"), lib, 8 << 20)
    }
    pub fn cache(&self, s: &Show) -> io::Result<()> {
        save(&self.show(s.id()), s, 28 << 20)
    }
    pub fn read_show(&self, key: Id) -> io::Result<Show> {
        let s: Show = load(&self.show(key), 28 << 20)?;
        if s.id() != key {
            return Err(io::Error::other("Invalid feed cache"));
        }
        Ok(s)
    }
    pub fn remove_cache(&self, k: Id) {
        let _ = fs::remove_file(self.show(k));
    }
    pub fn embedded(&self, k: Key) -> PathBuf {
        self.path(&format!("embedded.{:016x}.{:016x}", k.show, k.ep))
    }
    pub fn delete_download(&self, k: Key) -> io::Result<()> {
        let _ = fs::remove_file(self.embedded(k));
        match fs::remove_file(self.audio(k)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            r => r,
        }
    }
    pub fn export(&self, follows: &[Listing]) -> io::Result<()> {
        atomic(&self.path("opml"), export(follows).as_bytes())
    }
    pub fn import(&self) -> io::Result<Vec<Listing>> {
        let bytes = net::bounded(File::open(self.path("opml"))?, 2 << 20)?;
        import(&bytes)
    }
    pub fn clean_temp(&self) {
        let _ = fs::remove_file(self.path("partial"));
    }
    pub fn download(
        &self,
        key: Key,
        m: &Media,
        quality: Quality,
        progress: &AtomicU64,
        cancelled: &Arc<AtomicBool>,
    ) -> io::Result<u64> {
        if cancelled.load(Ordering::Relaxed) {
            return Err(cancelled_error());
        }
        let temp = self.path("partial");
        let result = (|| {
            let file = File::create(&temp)?;
            let mut chapters = vec![];
            let size = if quality == Quality::Original {
                let response = net::open_media(&m.url, 0, "", None)?;
                copy_media(
                    response.body,
                    &file,
                    response.total,
                    m.integrity.as_ref(),
                    progress,
                    cancelled,
                )?
            } else {
                // Most podcast containers can be decoded in one forward pass.
                // MP4 files can keep their sample table at EOF, so allow ranges
                // for those when no sequential integrity check was requested.
                let random_access = m.integrity.is_none()
                    && (m.mime.contains("mp4")
                        || m.mime.contains("m4a")
                        || m.url.split('?').next().is_some_and(|s| s.ends_with(".m4a")));
                if random_access {
                    let input = crate::source::Remote::new(&m.url, cancelled.clone())?;
                    chapters =
                        offline::encode(Box::new(input), &file, m, quality, progress, cancelled)?;
                } else {
                    let response = net::open_media(&m.url, 0, "", None)?;
                    let stream =
                        Checked::new(response.body, response.total, m.integrity.as_ref(), 2 << 30)?;
                    let finished = stream.done.clone();
                    chapters =
                        offline::encode(Box::new(stream), &file, m, quality, progress, cancelled)?;
                    if !finished.load(Ordering::Relaxed) {
                        return Err(io::Error::other(
                            "Could not verify the full episode. Try Original.",
                        ));
                    }
                }
                progress.load(Ordering::Relaxed)
            };
            if cancelled.load(Ordering::Relaxed) {
                return Err(cancelled_error());
            }
            file.sync_all()?;
            drop(file);
            if size == 0 || fs::metadata(&temp)?.len() != size {
                return Err(incomplete());
            }
            fs::rename(&temp, self.audio(key))?;
            if !chapters.is_empty() {
                crate::art::cache_pictures(self, crate::art::pictures(&mut chapters));
                let _ = save(&self.embedded(key), &chapters, 5 << 20);
            } else {
                let _ = fs::remove_file(self.embedded(key));
            }
            Ok(size)
        })();
        if result.is_err() {
            self.clean_temp()
        }
        result
    }
}

fn incomplete() -> io::Error {
    io::Error::other("Incomplete download.")
}
fn cancelled_error() -> io::Error {
    io::Error::other("Download cancelled.")
}
struct Checked<R> {
    reader: R,
    expected: Option<u64>,
    read: u64,
    limit: u64,
    check: Verification,
    done: Arc<AtomicBool>,
}
impl<R> Checked<R> {
    fn new(
        reader: R,
        expected: Option<u64>,
        integrity: Option<&(String, String)>,
        limit: u64,
    ) -> io::Result<Self> {
        if expected.is_some_and(|n| n > limit) {
            return Err(io::Error::other(
                "This file is too large for offline storage.",
            ));
        }
        Ok(Self {
            reader,
            expected,
            read: 0,
            limit,
            check: Verification::new(integrity)?,
            done: Arc::new(AtomicBool::new(false)),
        })
    }
}
impl<R: Read> Read for Checked<R> {
    fn read(&mut self, dest: &mut [u8]) -> io::Result<usize> {
        if dest.is_empty() {
            return Ok(0);
        }
        let n = self.reader.read(dest)?;
        if self.read == 0 && n > 0 && dest[0] == b'<' {
            return Err(io::Error::other("The publisher returned a web page."));
        }
        self.read += n as u64;
        if self.read > self.limit || self.expected.is_some_and(|v| self.read > v) {
            return Err(incomplete());
        }
        self.check.update(&dest[..n]);
        if n == 0 || self.expected == Some(self.read) {
            if self.read == 0 || self.expected.is_some_and(|v| v != self.read) {
                return Err(incomplete());
            }
            self.check.finish()?;
            self.done.store(true, Ordering::Relaxed);
        }
        Ok(n)
    }
}
impl<R> io::Seek for Checked<R> {
    fn seek(&mut self, _: io::SeekFrom) -> io::Result<u64> {
        Err(io::ErrorKind::Unsupported.into())
    }
}
impl<R: Read + Send + Sync> MediaSource for Checked<R> {
    fn is_seekable(&self) -> bool {
        false
    }
    fn byte_len(&self) -> Option<u64> {
        self.expected
    }
}
fn copy_media(
    src: impl Read,
    dest: impl Write,
    expected: Option<u64>,
    integrity: Option<&(String, String)>,
    progress: &AtomicU64,
    cancel: &AtomicBool,
) -> io::Result<u64> {
    let mut src = Checked::new(src, expected, integrity, MAX)?;
    let mut out = BufWriter::with_capacity(64 << 10, dest);
    let mut buf = vec![0; 32768];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(cancelled_error());
        }
        let n = src.read(&mut buf)?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
        progress.store(src.read, Ordering::Relaxed);
    }
    out.flush()?;
    Ok(src.read)
}
fn atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut name = path.as_os_str().to_owned();
    name.push(".new");
    let temp = PathBuf::from(name);
    let result = (|| {
        let mut f = File::create(&temp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
pub fn save(path: &Path, item: &impl Serialize, cap: usize) -> io::Result<()> {
    let raw = serde_json::to_vec(item)?;
    if raw.len() > cap {
        return Err(io::Error::other("Library is too large to save."));
    }
    let mut bytes = b"FP01".to_vec();
    bytes.extend(compress_to_vec_zlib(&raw, 2));
    atomic(path, &bytes)
}
pub fn load<T: DeserializeOwned>(path: &Path, max: usize) -> io::Result<T> {
    let bytes = net::bounded(File::open(path)?, max + 8192)?;
    let bad = || io::Error::new(io::ErrorKind::InvalidData, "Could not read FlowerPod data.");
    let buf = decompress_to_vec_zlib_with_limit(bytes.strip_prefix(b"FP01").ok_or_else(bad)?, max)
        .map_err(|_| bad())?;
    serde_json::from_slice(&buf).map_err(|_| bad())
}

pub fn export(items: &[Listing]) -> String {
    let mut xml=String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<opml version=\"2.0\"><head><title>FlowerPod</title></head><body>\n");
    for p in items {
        let title = html_escape::encode_double_quoted_attribute(&p.title);
        let addr = html_escape::encode_double_quoted_attribute(&p.url);
        xml.push_str(&format!(
            "<outline type=\"rss\" text=\"{title}\" title=\"{title}\" xmlUrl=\"{addr}\"/>\n"
        ));
    }
    xml.push_str("</body></opml>\n");
    xml
}
pub fn import(data: &[u8]) -> io::Result<Vec<Listing>> {
    use quick_xml::events::Event;
    let bad = || io::Error::other("Check the OPML file and try again.");
    let mut r = quick_xml::Reader::from_reader(data);
    let mut out = vec![];
    let mut seen = std::collections::HashSet::new();
    let mut depth = 0u32;
    loop {
        let event = r.read_event().map_err(|_| bad())?;
        if matches!(event, Event::Start(_)) {
            depth += 1;
            if depth > 64 {
                return Err(bad());
            }
        }
        match event {
            Event::Start(n) | Event::Empty(n)
                if n.name().as_ref().eq_ignore_ascii_case(b"outline") =>
            {
                let mut url = None;
                let mut title = None;
                for a in n.attributes().take(32).flatten() {
                    if let Ok(v) = a.decode_and_unescape_value(r.decoder()) {
                        let k = a.key.as_ref();
                        if k.eq_ignore_ascii_case(b"xmlurl") {
                            url = net::secure(&v)
                        }
                        if k == b"title" || k == b"text" && title.is_none() {
                            title = Some(limit(&v, 240))
                        }
                    }
                }
                if let Some(u) = url.filter(|u| seen.insert(u.clone())) {
                    if out.len() >= 500 {
                        return Err(io::Error::other("Import up to 500 feeds at a time."));
                    }
                    out.push(Listing::at(&u, &title.unwrap_or_else(|| "Podcast".into())))
                }
            }
            Event::End(_) => depth = depth.checked_sub(1).ok_or_else(bad)?,
            Event::DocType(_) => return Err(bad()),
            Event::Eof => break,
            _ => {}
        }
    }
    if out.is_empty() || depth != 0 {
        return Err(bad());
    }
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    #[test]
    fn rejects_truncated_cancelled_and_damaged_media() {
        let src = &b"hello"[..];
        let n = AtomicU64::new(0);
        let stop = AtomicBool::new(false);
        let run = |len, hash: Option<&(String, String)>| {
            copy_media(src, Vec::new(), Some(len), hash, &n, &stop)
        };
        assert_eq!(run(5, None).unwrap(), 5);
        assert!(run(6, None).is_err());
        assert!(run(5, Some(&("sha256".into(), "wrong".into()))).is_err());
        assert!(run(
            5,
            Some(&("sha256".into(), format!("{:x}", Sha256::digest(src))))
        )
        .is_ok());
        stop.store(true, Ordering::Relaxed);
        assert!(run(5, None).is_err());
    }
}
