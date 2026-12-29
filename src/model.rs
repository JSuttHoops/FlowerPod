//! Persistent identities are local to a subscription. A paid feed and a free
//! feed may intentionally use the same GUIDs, titles and publisher.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

pub type Id = u64;
pub fn id(s: &str) -> Id {
    u64::from_le_bytes(Sha256::digest(s.as_bytes())[..8].try_into().unwrap())
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Listing {
    pub title: String,
    pub url: String,
    pub art: String,
    pub author: String,
    pub topics: Vec<String>,
}
impl Listing {
    pub fn id(&self) -> Id {
        id(&self.url)
    }
    pub fn at(url: &str, title: &str) -> Self {
        Self {
            url: url.into(),
            title: title.into(),
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Person {
    pub name: String,
    pub role: String,
    pub group: String,
    pub image: String,
    pub href: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Resource {
    pub url: String,
    pub kind: String,
    pub lang: String,
    pub label: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Related {
    pub title: String,
    pub url: String,
    pub feed_guid: String,
    pub item_guid: String,
    pub medium: String,
    pub source: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Details {
    pub description: String,
    pub site: String,
    pub people: Vec<Person>,
    pub links: Vec<Resource>,
    pub related: Vec<Related>,
    pub portrait: String,
    pub fields: Vec<(String, String)>,
}
impl Details {
    pub fn field(&mut self, label: &str, value: &str) {
        if !value.is_empty() && self.fields.len() < 50 {
            self.fields.push((label.into(), limit(value, 512)));
        }
    }
    pub fn credit(&mut self, person: Person) {
        if self.people.len() < 64 && !person.name.is_empty() && !self.people.contains(&person) {
            self.people.push(person)
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Media {
    pub url: String,
    pub mime: String,
    pub bytes: u64,
    pub label: String,
    pub bitrate: u32,
    pub language: String,
    pub integrity: Option<(String, String)>,
}
impl Media {
    pub fn playable(&self) -> bool {
        let mime = self
            .mime
            .split(';')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let ext = self
            .url
            .split(['?', '#'])
            .next()
            .unwrap_or("")
            .rsplit('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        !self.url.is_empty()
            && (matches!(
                mime.as_str(),
                "audio/mpeg"
                    | "audio/mp3"
                    | "audio/aac"
                    | "audio/aacp"
                    | "audio/x-m4a"
                    | "audio/mp4"
                    | "audio/m4a"
                    | "audio/ogg"
                    | "audio/vorbis"
                    | "audio/opus"
                    | "audio/flac"
                    | "audio/wav"
                    | "audio/x-wav"
            ) || (!mime.starts_with("video/")
                && matches!(
                    ext.as_str(),
                    "mp3" | "m4a" | "aac" | "ogg" | "oga" | "opus" | "flac" | "wav"
                )))
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Chapter {
    pub start: u64,
    pub end: Option<u64>,
    pub title: String,
    pub art: String,
    pub link: String,
    pub hidden: bool,
    // ID3 pictures move to the artwork worker before chapters reach the catalog.
    #[serde(skip)]
    pub picture: Vec<u8>,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Episode {
    pub id: Id,
    pub guid: String,
    pub title: String,
    pub summary: String,
    pub published: i64,
    pub duration: u64,
    pub art: String,
    pub season: String,
    pub number: String,
    pub kind: String,
    pub explicit: bool,
    pub details: Details,
    pub media: Vec<Media>,
    pub transcripts: Vec<Resource>,
    pub chapter_url: String,
    pub chapters: Vec<Chapter>,
    pub soundbites: Vec<Chapter>,
}
impl Episode {
    pub fn playable(&self) -> Option<&Media> {
        self.media.iter().find(|m| m.playable())
    }
    pub fn cover<'a>(&'a self, show: &'a Show) -> &'a str {
        if self.art.is_empty() {
            &show.info.art
        } else {
            &self.art
        }
    }
    pub fn notes(&self) -> &str {
        if self.details.description.is_empty() {
            &self.summary
        } else {
            &self.details.description
        }
    }
    pub fn credits<'a>(&'a self, show: &'a Show) -> &'a [Person] {
        if self.details.people.is_empty() {
            &show.details.people
        } else {
            &self.details.people
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Show {
    pub info: Listing,
    pub guid: String,
    pub details: Details,
    pub episodes: Vec<Episode>,
    pub etag: String,
    pub modified: String,
    pub checked: i64,
    pub medium: String,
}
impl Show {
    pub fn id(&self) -> Id {
        self.info.id()
    }
    pub fn episode(&self, e: Id) -> Option<&Episode> {
        self.episodes.iter().find(|x| x.id == e)
    }
    pub fn latest(&self) -> impl Iterator<Item = &Episode> {
        self.episodes
            .iter()
            .filter(|e| e.kind != "Trailer" && e.kind != "Scheduled" && e.playable().is_some())
    }
    pub fn key(&self, e: &Episode) -> Key {
        Key {
            show: self.id(),
            ep: e.id,
        }
    }
}
#[derive(
    Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct Key {
    pub show: Id,
    pub ep: Id,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct History {
    pub key: Key,
    pub position: u64,
    pub duration: u64,
    pub played: bool,
    pub saved: bool,
    pub marks: Vec<u64>,
    pub heard: i64,
    pub offline: u64,
    pub quality: crate::offline::Quality,
    pub alternate: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub onboarded: bool,
    // The actual icon lives in VioletOS. Never reapply it after an owner edit.
    pub icon_initialized: bool,
    pub interests: Vec<String>,
    pub follows: Vec<Listing>,
    pub queue: Vec<Key>,
    pub current: Option<Key>,
    pub records: Vec<History>,
    pub auto_queue: BTreeSet<Id>,
    pub speed: u16,
    pub region: String,
    pub reduced_motion: bool,
    pub refresh: bool,
    pub chapter_art: bool,
    pub headset_episodes: bool,
    pub hide_played: bool,
    pub by_date: bool,
}
impl Default for Library {
    fn default() -> Self {
        Self {
            onboarded: false,
            icon_initialized: false,
            interests: vec![],
            follows: vec![],
            queue: vec![],
            current: None,
            records: vec![],
            auto_queue: BTreeSet::new(),
            speed: 100,
            region: "US".into(),
            reduced_motion: false,
            refresh: true,
            chapter_art: true,
            headset_episodes: false,
            hide_played: false,
            by_date: true,
        }
    }
}

impl Library {
    pub fn follows(&self, key: Id) -> bool {
        self.follows.iter().any(|p| p.id() == key)
    }
    pub fn follow(&mut self, info: Listing) -> bool {
        if self.follows(info.id()) {
            return false;
        }
        self.follows.push(info);
        true
    }
    pub fn unfollow(&mut self, k: Id) {
        self.follows.retain(|p| p.id() != k);
        self.auto_queue.remove(&k);
    }
    pub fn get(&self, key: Key) -> Option<&History> {
        self.records.iter().find(|h| h.key == key)
    }
    pub fn edit(&mut self, key: Key) -> &mut History {
        let idx = self
            .records
            .iter()
            .position(|h| h.key == key)
            .unwrap_or_else(|| {
                self.records.push(History {
                    key,
                    ..Default::default()
                });
                self.records.len() - 1
            });
        &mut self.records[idx]
    }
    pub fn enqueue(&mut self, key: Key, first: bool) -> bool {
        if self.current == Some(key) {
            return false;
        }
        if !first && self.queue.contains(&key) {
            return false;
        }
        self.queue.retain(|q| *q != key);
        if first {
            self.queue.insert(0, key)
        } else {
            self.queue.push(key)
        }
        true
    }
    pub fn shift(&mut self, key: Key, to: usize) -> bool {
        if let Some(i) = self.queue.iter().position(|k| *k == key) {
            let k = self.queue.remove(i);
            self.queue.insert(to.min(self.queue.len()), k);
            true
        } else {
            false
        }
    }
    pub fn resume(&self, key: Key) -> u64 {
        self.get(key)
            .filter(|h| !h.played)
            .map(|h| h.position)
            .unwrap_or(0)
    }
    pub fn keep(&self, key: Key) -> bool {
        self.queue.contains(&key) || self.current == Some(key) || self.get(key).is_some()
    }
    /// Preserve played and queued items even when a publisher rotates a feed.
    pub fn reconcile(&mut self, new: &mut Show, old: &Show) -> usize {
        let sid = new.id();
        let ids: BTreeSet<_> = new.episodes.iter().map(|e| e.id).collect();
        let mut added = 0;
        if self.auto_queue.contains(&sid) && self.follows(sid) {
            if let Some(last) = old.latest().next() {
                let seen: BTreeSet<_> = old.episodes.iter().map(|e| e.id).collect();
                let fresh: Vec<_> = new
                    .latest()
                    .filter(|e| e.published > last.published && !seen.contains(&e.id))
                    .take(25)
                    .map(|e| new.key(e))
                    .collect();
                for k in fresh.into_iter().rev() {
                    if !self.get(k).is_some_and(|h| h.played) && self.enqueue(k, false) {
                        added += 1
                    }
                }
            }
        }
        for ep in &old.episodes {
            if !ids.contains(&ep.id) && self.keep(old.key(ep)) {
                new.episodes.push(ep.clone());
            }
        }
        added
    }
    pub fn show_ids(&self) -> BTreeSet<Id> {
        self.follows
            .iter()
            .map(Listing::id)
            .chain(self.queue.iter().map(|k| k.show))
            .chain(self.current.iter().map(|k| k.show))
            .chain(self.records.iter().map(|r| r.key.show))
            .collect()
    }
}
#[derive(Default)]
pub struct Catalog {
    pub shows: BTreeMap<Id, Arc<Show>>,
}
impl Catalog {
    pub fn show_mut(&mut self, sid: Id) -> Option<&mut Show> {
        self.shows.get_mut(&sid).map(Arc::make_mut)
    }
    pub fn pair(&self, k: Key) -> Option<(&Show, &Episode)> {
        let s = self.shows.get(&k.show)?;
        Some((s, s.episode(k.ep)?))
    }
    pub fn episode(&self, k: Key) -> Option<&Episode> {
        self.pair(k).map(|(_, e)| e)
    }
    pub fn related(&self, r: &Related) -> Option<Listing> {
        let matched = self
            .shows
            .values()
            .find(|s| !r.feed_guid.is_empty() && s.guid.eq_ignore_ascii_case(&r.feed_guid));
        matched
            .map(|s| s.info.clone())
            .or_else(|| (!r.url.is_empty()).then(|| Listing::at(&r.url, &r.title)))
    }
}
pub fn limit(s: &str, n: usize) -> String {
    if s.len() <= n {
        s.to_string()
    } else {
        s[..s.floor_char_boundary(n)].to_owned()
    }
}
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
pub fn clock(ms: u64) -> String {
    let secs = ms / 1000;
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
    } else {
        format!("{:02}:{:02}", secs / 60, secs % 60)
    }
}
pub fn length(ms: u64) -> String {
    let m = ms.div_ceil(60000);
    if ms == 0 {
        "".into()
    } else if m >= 60 {
        format!("{} hr {} min", m / 60, m % 60)
    } else {
        format!("{m} min")
    }
}
pub fn date(stamp: i64) -> String {
    if stamp <= 0 {
        return String::new();
    }
    chrono::DateTime::from_timestamp(stamp, 0)
        .map(|dt| dt.format("%b %-d, %Y").to_string())
        .unwrap_or_default()
}
