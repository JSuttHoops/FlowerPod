//! All timeline positions use source milliseconds, including at 2x speed.
use crate::{
    feed::plain,
    model::{limit, Chapter},
    net::secure,
};
use serde_json::Value;
use std::io;
const MAX_TIME: u64 = 365 * 24 * 3600 * 1000;
pub fn ms(s: &str) -> Option<u64> {
    let mut seconds = 0f64;
    let mut count = 0;
    for field in s.trim().split(':') {
        count += 1;
        if count > 3 {
            return None;
        }
        let n = field.replace(',', ".").parse::<f64>().ok()?;
        if !n.is_finite() || n < 0.0 {
            return None;
        }
        seconds = seconds * 60.0 + n;
    }
    let value = (seconds * 1000.0).round() as u64;
    (value <= MAX_TIME).then_some(value)
}
fn seconds(v: &Value) -> Option<u64> {
    v.as_f64()
        .filter(|n| n.is_finite() && *n >= 0.0 && *n < MAX_TIME as f64 / 1000.)
        .map(|n| (n * 1000.).round() as u64)
        .or_else(|| v.as_str().and_then(ms))
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
pub fn normalize(ch: &mut Vec<Chapter>) {
    ch.retain(|c| c.start <= MAX_TIME && c.end.is_none_or(|v| v > c.start));
    ch.sort_by_key(|c| c.start);
    ch.dedup_by(|b, a| {
        if a.start != b.start {
            return false;
        }
        if a.art.is_empty() {
            a.art = std::mem::take(&mut b.art);
            a.picture = std::mem::take(&mut b.picture)
        }
        if a.title.is_empty() {
            a.title = std::mem::take(&mut b.title)
        }
        a.hidden &= b.hidden;
        true
    });
}
pub fn active(ch: &[Chapter], pos: u64, art: bool) -> Option<usize> {
    let end = ch.partition_point(|c| c.start <= pos);
    let i = ch[..end].iter().rposition(|c| {
        if art {
            !c.art.is_empty() || !c.hidden
        } else {
            !c.hidden
        }
    })?;
    ch[i].end.is_none_or(|v| pos < v).then_some(i)
}
pub fn chapters(data: &[u8]) -> io::Result<Vec<Chapter>> {
    let doc: Value = serde_json::from_slice(data)?;
    let rows = doc["chapters"]
        .as_array()
        .ok_or_else(|| io::Error::other("Missing chapters"))?;
    let mut out: Vec<_> = rows
        .iter()
        .take(4096)
        .filter_map(|v| {
            let start = seconds(&v["startTime"])?;
            Some(Chapter {
                start,
                end: seconds(&v["endTime"]),
                title: plain(text(&v["title"]), 512),
                art: secure(text(&v["img"])).unwrap_or_default(),
                link: secure(text(&v["url"])).unwrap_or_default(),
                hidden: v["toc"] == false,
                picture: vec![],
            })
        })
        .collect();
    normalize(&mut out);
    if out.is_empty() {
        return Err(io::Error::other("No valid chapters"));
    }
    Ok(out)
}
#[derive(Default, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Cue {
    pub start: Option<u64>,
    pub end: Option<u64>,
    pub person: String,
    pub words: String,
}
pub fn cue_at(cues: &[Cue], pos: u64) -> Option<usize> {
    let i = cues
        .partition_point(|c| c.start.is_some_and(|t| t <= pos))
        .checked_sub(1)?;
    cues[i].end.is_none_or(|v| pos < v).then_some(i)
}
pub fn transcript(data: &[u8], mime: &str) -> io::Result<Vec<Cue>> {
    let mut cues = vec![];
    let raw = String::from_utf8_lossy(data);
    let raw = raw.trim_start_matches('\u{feff}').trim();
    if mime.contains("json")
        || raw.starts_with('{')
        || raw
            .strip_prefix('[')
            .is_some_and(|v| v.trim_start().starts_with('{'))
    {
        let doc: Value = serde_json::from_str(raw)?;
        let rows = doc
            .get("segments")
            .or_else(|| doc.get("results"))
            .unwrap_or(&doc)
            .as_array()
            .ok_or_else(|| io::Error::other("Unknown transcript format"))?;
        for row in rows.iter().take(20000) {
            let value = |a: &str, b: &str| row.get(a).unwrap_or(&row[b]);
            let words = plain(text(value("body", "text")), 2500);
            if !words.is_empty() {
                cues.push(Cue {
                    start: seconds(value("startTime", "start")),
                    end: seconds(value("endTime", "end")),
                    person: plain(text(value("speaker", "speakerName")), 110),
                    words,
                });
            }
        }
    } else if raw.starts_with("WEBVTT") || raw.contains("-->") {
        let cleaned = raw.replace("\r\n", "\n").replace('\r', "\n");
        for block in cleaned.split("\n\n").take(25000) {
            let mut lines = block.lines();
            let Some(timing) = lines.find(|line| line.contains("-->")) else {
                continue;
            };
            let Some((from, to)) = timing.split_once("-->") else {
                continue;
            };
            let Some(start) = ms(from) else { continue };
            let end = to.split_whitespace().next().and_then(ms);
            let body = lines.collect::<Vec<_>>().join(" ");
            let mut person = body
                .strip_prefix("<v ")
                .and_then(|s| s.split_once('>'))
                .map(|(p, _)| plain(p, 110))
                .unwrap_or_default();
            let mut words = plain(&body, 2400);
            if person.is_empty() {
                if let Some((who, what)) = words.split_once(": ").filter(|(p, _)| {
                    p.len() < 36
                        && !p.contains(['.', '?', '!'])
                        && p.chars().any(char::is_alphabetic)
                }) {
                    person = who.to_owned();
                    words = what.to_owned();
                }
            }
            if !words.is_empty() && end.is_none_or(|t| t > start) {
                cues.push(Cue {
                    start: Some(start),
                    end,
                    person,
                    words,
                })
            }
        }
    } else {
        let split = raw
            .replace("</p>", "\n")
            .replace("<br>", "\n")
            .replace("<br/>", "\n");
        for line in split.lines() {
            let line = plain(line, 65536);
            let mut rest = line.as_str();
            while !rest.is_empty() && cues.len() < 20000 {
                let mut cut = rest.floor_char_boundary(360);
                if cut < rest.len() {
                    cut = rest[..cut].rfind(' ').filter(|p| *p > 150).unwrap_or(cut);
                }
                let words = rest[..cut].to_string();
                let mut start = None;
                let mut content = words.as_str();
                if let Some((prefix, tail)) = words.split_once(' ') {
                    if prefix.contains(':') {
                        start = ms(prefix.trim_matches(['[', ']', '(', ')']));
                        if start.is_some() {
                            content = tail;
                        }
                    }
                }
                cues.push(Cue {
                    start,
                    words: content.into(),
                    ..Default::default()
                });
                rest = rest[cut..].trim();
            }
            if cues.len() >= 20000 {
                break;
            }
        }
    }
    if cues.is_empty() {
        return Err(io::Error::other("No readable transcript"));
    }
    if cues.iter().all(|c| c.start.is_some()) {
        cues.sort_by_key(|c| c.start)
    } else {
        // Keep the original order of untimed prose.
        let mut at = None;
        for cue in &mut cues {
            at = cue.start.or(at);
            cue.start = at
        }
        if !cues.is_sorted_by_key(|c| c.start) {
            for cue in &mut cues {
                cue.start = None;
                cue.end = None
            }
        }
    }
    Ok(cues)
}

// Read bounded ID3v2.3 and v2.4 chapter frames from the same leading bytes
// as the decoder. Bad optional metadata must never block the audio.
fn size(bytes: &[u8], sync: bool) -> Option<usize> {
    if sync && bytes.iter().any(|b| *b >= 128) {
        return None;
    }
    Some(
        bytes
            .iter()
            .fold(0usize, |v, b| (v << if sync { 7 } else { 8 }) + *b as usize),
    )
}
fn frames(mut bytes: &[u8], sync: bool) -> impl Iterator<Item = (&[u8], &[u8])> {
    std::iter::from_fn(move || {
        let name = bytes.get(..4)?;
        if !name.iter().all(|b| b.is_ascii_alphanumeric()) {
            return None;
        }
        let n = size(bytes.get(4..8)?, sync)?;
        let data = bytes.get(10..10 + n)?;
        bytes = &bytes[10 + n..];
        Some((name, data))
    })
    .take(4096)
}
fn decode_id3(s: &[u8]) -> String {
    let Some((&enc, text)) = s.split_first() else {
        return String::new();
    };
    match enc {
        0 => text.iter().take(480).map(|&c| c as char).collect(),
        1 | 2 => {
            let be = enc == 2 || text.starts_with(&[254, 255]);
            let v = text
                .as_chunks::<2>()
                .0
                .iter()
                .take(480)
                .map(|c| {
                    if be {
                        u16::from_be_bytes([c[0], c[1]])
                    } else {
                        u16::from_le_bytes([c[0], c[1]])
                    }
                })
                .collect::<Vec<_>>();
            String::from_utf16_lossy(&v)
        }
        _ => String::from_utf8_lossy(text).into_owned(),
    }
    .trim_matches(['\u{feff}', '\0'])
    .to_owned()
}
fn apic(data: &[u8]) -> Option<&[u8]> {
    let (&encoding, rest) = data.split_first()?;
    let mime_end = rest.iter().position(|&b| b == 0)?;
    // Skip the MIME terminator and picture type. Terminate the description
    // on a code-unit boundary, including for a UTF-16 description with a BOM.
    let desc = rest.get(mime_end + 2..)?;
    let width = match encoding {
        0 | 3 => 1,
        1 | 2 => 2,
        _ => return None,
    };
    let end = desc
        .chunks_exact(width)
        .position(|s| s.iter().all(|&b| b == 0))?;
    let image = desc.get((end + 1) * width..)?;
    (image.len() <= 1 << 20
        && (image.starts_with(b"\xff\xd8\xff") || image.starts_with(b"\x89PNG\r\n\x1a\n")))
    .then_some(image)
}
pub fn id3(raw: &[u8]) -> Vec<Chapter> {
    let mut out = vec![];
    if !raw.starts_with(b"ID3") || raw.len() < 10 || !matches!(raw[3], 3 | 4) {
        return out;
    }
    let sync = raw[3] == 4;
    let len = size(&raw[6..10], true).unwrap_or(0);
    let mut body = &raw[10..raw.len().min(10 + len)];
    if raw[5] & 64 != 0 && body.len() >= 4 {
        let skip = size(&body[..4], sync).unwrap_or(0) + if sync { 0 } else { 4 };
        body = body.get(skip..).unwrap_or_default()
    }
    let mut pictures = 0;
    for (name, data) in frames(body, sync) {
        if name != b"CHAP" {
            continue;
        }
        let Some(header) = data.iter().position(|b| *b == 0).map(|i| i + 1) else {
            continue;
        };
        let Some(rest) = data.get(header..).filter(|r| r.len() >= 16) else {
            continue;
        };
        let start = size(&rest[..4], false).unwrap_or(0) as u64;
        let end = size(&rest[4..8], false)
            .map(|n| n as u64)
            .filter(|n| *n > start && *n != u32::MAX as u64);
        let mut ch = Chapter {
            start,
            end,
            ..Default::default()
        };
        for (tag, frame) in frames(&rest[16..], sync).take(30) {
            if tag == b"TIT2" {
                ch.title = limit(&decode_id3(frame), 480)
            }
            if tag == b"APIC" && pictures < 64 && ch.art.is_empty() {
                if let Some(image) = apic(frame) {
                    use sha2::{Digest, Sha256};
                    ch.art = format!("embedded:{:x}", Sha256::digest(image));
                    ch.picture = image.to_vec();
                    pictures += 1
                }
            }
            if tag == b"WXXX" {
                ch.link = frame
                    .split(|b| *b == 0)
                    .rev()
                    .find_map(|v| secure(&String::from_utf8_lossy(v)))
                    .unwrap_or_default()
            }
        }
        out.push(ch)
    }
    normalize(&mut out);
    out
}
