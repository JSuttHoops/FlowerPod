//! Three independent lanes so decoding a cover or downloading an episode
//! never makes the user wait to pause, search or open a transcript.
use crate::{
    art::{self, Image},
    model::*,
    net,
    offline::Quality,
    storage::{self, Store},
    timeline::{self, Cue},
};
use std::{
    io,
    sync::{
        atomic::{AtomicBool, AtomicU64},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
};

pub enum Job {
    Size(Key, String),
    Search(String, String),
    Feed(Listing, String, String),
    Restore(Id),
    SaveShow(Arc<Show>),
    RemoveShow(Id),
    Chapters(Key, String),
    Embedded(Key),
    Transcript(Key, Resource),
    Cover(String, usize),
    Pictures(Vec<(u64, Vec<u8>)>),
    Download(Key, Media, Quality, Arc<AtomicU64>, Arc<AtomicBool>),
    ClearArt,
}
pub enum Message {
    Size(Key, Id, Option<u64>),
    Search(String, io::Result<Vec<Listing>>),
    Feed(Id, io::Result<Option<Show>>),
    Restore(Id, io::Result<Show>),
    StorageError(Option<Id>),
    Saved(Id),
    Chapters(Key, io::Result<Vec<Chapter>>),
    Transcript(Key, String, io::Result<Vec<Cue>>),
    Cover((String, usize), io::Result<Image>),
    Download(Key, Quality, io::Result<u64>),
    Cleared,
}
pub struct Jobs {
    data: Sender<Job>,
    art: Sender<Job>,
    download: Sender<Job>,
    pub events: Receiver<Message>,
}
fn run(task: Job, store: &Store) -> Option<Message> {
    Some(match task {
        Job::Size(key, url) => Message::Size(key, id(&url), net::file_size(&url)),
        Job::Search(q, region) => Message::Search(q.clone(), net::search(&q, &region)),
        Job::Feed(info, tag, last) => {
            Message::Feed(info.id(), net::fetch_feed(&info.url, &tag, &last))
        }
        Job::Restore(sid) => Message::Restore(sid, store.read_show(sid)),
        Job::SaveShow(s) => {
            let id = s.id();
            let result = store.cache(&s);
            drop(s);
            if result.is_err() {
                Message::StorageError(Some(id))
            } else {
                Message::Saved(id)
            }
        }
        Job::RemoveShow(id) => {
            store.remove_cache(id);
            return None;
        }
        Job::Pictures(pictures) => {
            art::cache_pictures(store, pictures);
            return None;
        }
        Job::Cover(address, size) => {
            let image = art::fetch(store, &address, size);
            Message::Cover((address, size), image)
        }
        Job::Embedded(key) => Message::Chapters(
            key,
            Ok(storage::load(&store.embedded(key), 5 << 20).unwrap_or_default()),
        ),
        Job::Chapters(key, url) => {
            let path = store.path(&format!("ch.{:016x}", id(&url)));
            let get = || {
                let ch = timeline::chapters(&net::bytes(&url, 2 << 20)?)?;
                let _ = storage::save(&path, &ch, 2 << 20);
                Ok(ch)
            };
            Message::Chapters(
                key,
                storage::load(&path, 2 << 20).or_else(|_: io::Error| get()),
            )
        }
        Job::Transcript(key, r) => {
            let path = store.path(&format!("tx.{:016x}", id(&r.url)));
            let get = || {
                let cues = timeline::transcript(&net::bytes(&r.url, 6 << 20)?, &r.kind)?;
                let _ = storage::save(&path, &cues, 8 << 20);
                Ok(cues)
            };
            Message::Transcript(
                key,
                r.url.clone(),
                storage::load(&path, 8 << 20).or_else(|_: io::Error| get()),
            )
        }
        Job::Download(key, media, quality, count, cancel) => Message::Download(
            key,
            quality,
            store.download(key, &media, quality, &count, &cancel),
        ),
        Job::ClearArt => {
            if art::trim_disk(store, 0).is_ok() {
                Message::Cleared
            } else {
                Message::StorageError(None)
            }
        }
    })
}
impl Jobs {
    pub fn start(store: &Store) -> io::Result<Self> {
        let (tx, events) = mpsc::channel();
        let worker = |name: &str| -> io::Result<Sender<Job>> {
            let tx = tx.clone();
            let store = store.clone();
            let (input, rx) = mpsc::channel();
            thread::Builder::new()
                .name(name.into())
                .stack_size(2 << 20)
                .spawn(move || {
                    while let Ok(task) = rx.recv() {
                        if let Some(result) = run(task, &store) {
                            if tx.send(result).is_err() {
                                break;
                            }
                        }
                    }
                })?;
            Ok(input)
        };
        Ok(Self {
            data: worker("feeds")?,
            art: worker("art")?,
            download: worker("offline")?,
            events,
        })
    }
    pub fn send(&self, job: Job) {
        let sender = match job {
            Job::Cover(..) | Job::Pictures(_) | Job::ClearArt => &self.art,
            Job::Download(..) => &self.download,
            _ => &self.data,
        };
        let _ = sender.send(job);
    }
}
