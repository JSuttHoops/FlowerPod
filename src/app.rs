//! The app owns navigation, subscriptions and playback state. Views emit typed
//! actions. A fetch can update its show but never take over the current page.
use crate::{
    art::Art,
    audio::{self, Player},
    jobs::{Job, Jobs, Message},
    model::*,
    offline::{Choice, Quality},
    storage::Store,
    timeline::{self, Cue},
};
use std::{
    collections::{BTreeMap, HashSet, VecDeque},
    io,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        Arc,
    },
};
mod control;
pub mod headset;
mod playback;
pub const TOPICS: &[&str] = &[
    "Tech",
    "Business",
    "Design",
    "Creativity",
    "Culture",
    "News",
    "Science",
    "History",
    "Comedy",
    "Sports",
];
pub const REGIONS: &[&str] = &[
    "US", "GB", "CA", "AU", "DE", "FR", "ES", "IN", "JP", "BR", "MX", "NZ", "IT", "NL", "SE", "IE",
];
pub const SPEEDS: &[u16] = &[75, 90, 100, 110, 125, 150, 175, 200, 225, 250];
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Page {
    #[default]
    Welcome,
    Topics,
    Picks,
    Home,
    Queue,
    Library,
    Search,
    SearchFeed,
    Show(Id),
    About(Id),
    Episode(Key),
    Collection(Collection),
    Settings,
    Player,
    Sheet(Sheet),
    Reader(Key),
    Languages(Key),
    Sources(Key),
    Timer,
    Speed,
    More(Key),
    Download(Key),
    Manage(Id),
    Backup,
    Import,
    Unfollow(Id),
    Delete(Key),
    Regions,
    Link,
    Filters(Id),
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sheet {
    Chapters,
    Notes,
    Queue,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Collection {
    Saved,
    Finished,
    History,
    Offline,
    Bookmarks,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flag {
    Refresh,
    Motion,
    Headset,
    Art,
    Played,
    Sort,
    Auto(Id),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Nav {
    pub page: Page,
    pub y: i32,
    pub x: i32,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    None,
    Back,
    Go(Page),
    Tab(Page),
    Start,
    Choose(String),
    Finish,
    Skip,
    Show(Listing),
    Related(Listing, String),
    Follow(Listing),
    Remove(Id),
    Fetch(Id),
    Refresh,
    Topic(String),
    Toggle(Flag),
    SetFlowerIcon(bool),
    Search,
    Focus,
    Erase,
    Clear,
    Key(char),
    Submit,
    Region(String),
    OpenLink(String),
    Play(Key),
    Excerpt(Key, u64, u64),
    PlayAt(Key, u64),
    TogglePlay,
    Seek(u64),
    Slide(u64),
    Jump(i64),
    Mini,
    SetSpeed(u16),
    SetTimer(u32),
    UntilChapter,
    Queue(Key, bool),
    Dequeue(Key),
    Move(Key, usize),
    Grip(Key),
    Undo,
    Save(Key),
    Played(Key),
    Bookmark(Key),
    Unmark(Key, u64),
    Download(Key),
    SelectDownload(Choice),
    ConfirmDownload(Key),
    Delete(Key),
    Cancel,
    Source(Key, usize),
    Read(Key, usize),
    TrackText,
    TextSearch,
    Season(Id, String),
    Export,
    Import,
    ImportNow,
    ClearArt,
    Retry,
    ToggleUnplayed,
}
#[derive(Default)]
pub struct Search {
    pub query: String,
    pub submitted: String,
    pub results: Vec<Listing>,
    pub busy: bool,
    pub error: String,
    recent: VecDeque<(String, String, Vec<Listing>)>,
    requests: VecDeque<u64>,
}
pub struct Download {
    pub key: Key,
    pub quality: Quality,
    pub expected: Option<u64>,
    pub bytes: Arc<AtomicU64>,
    pub cancel: Arc<AtomicBool>,
}
pub struct Reading {
    pub key: Key,
    pub source: String,
    pub cues: Vec<Cue>,
    pub heights: std::cell::OnceCell<Vec<i32>>,
    pub busy: bool,
    pub follow: bool,
    pub find: bool,
    pub query: String,
    pub error: String,
}
#[derive(Default)]
pub struct Archive {
    pub filter: String,
    pub season: String,
    pub only_unplayed: bool,
    pub searching: bool,
}
#[derive(Clone, Copy, Debug)]
pub enum Snooze {
    At(u64),
    Boundary(u64),
}
pub struct App {
    pub store: Store,
    pub lib: Library,
    pub icon: crate::app_icon::State,
    pub icon_request: Option<bool>,
    pub catalog: Catalog,
    pub art: Art,
    pub nav: Nav,
    pub stack: Vec<Nav>,
    pub picks: Vec<Listing>,
    pub search: Search,
    pub keyboard: bool,
    pub archive: Archive,
    pub player: Player,
    pub headset: headset::Headset,
    pub reading: Option<Reading>,
    pub timer: Option<Snooze>,
    pub excerpt: Option<u64>,
    pub sizing: HashSet<Id>,
    pub choice: Choice,
    pub download: Option<Download>,
    pub pending: Vec<Listing>,
    pub link: String,
    pub tasks: Jobs,
    pub loading: HashSet<Id>,
    pub fetch_errors: BTreeMap<Id, String>,
    pub known: BTreeMap<Id, Listing>,
    pending_item: Option<(Id, String)>,
    pub failed_audio: Option<(String, bool)>,
    pub toast: String,
    pub toast_until: u64,
    pub undo: Option<(Key, Option<usize>)>,
    pub now: u64,
    pub changed: u64,
    pub last_input: u64,
    pub last_step: u64,
    pub last_save: u64,
    pub preview_position: Option<u64>,
    pub max_scroll: i32,
    pub max_x: i32,
    pub ready: bool,
    pub dirty: bool,
    pub blocked: bool,
    pub chapter_loading: HashSet<Key>,
    chapter_done: HashSet<Key>,
    archive_work: VecDeque<Id>,
    cover_busy: bool,
    saved_shows: HashSet<Id>,
    restored: HashSet<Id>,
    restore_work: VecDeque<Id>,
    compact: HashSet<Id>,
    pub import_error: String,
    pub first_error: Option<String>,
    pub refresh_done: usize,
    refreshing: bool,
    save_pending: bool,
}
impl App {
    pub fn open(store: Store) -> io::Result<Self> {
        let (lib, blocked) = match store.library() {
            Ok(v) => (v, false),
            Err(_) => (Library::default(), true),
        };
        store.clean_temp();
        let page = if lib.onboarded {
            Page::Home
        } else {
            Page::Welcome
        };
        let jobs = Jobs::start(&store)?;
        let mut ids = lib.show_ids();
        let mut restore_work = VecDeque::new();
        for k in lib.current.iter().chain(lib.queue.iter()) {
            if ids.remove(&k.show) {
                restore_work.push_back(k.show)
            }
        }
        restore_work.extend(ids);
        let picks: Vec<Listing> = serde_json::from_str(include_str!("../assets/picks.json"))?;
        let known = lib.follows.iter().cloned().map(|p| (p.id(), p)).collect();
        let restored = HashSet::new();
        let mut a = Self {
            lib,
            icon: crate::app_icon::State::System,
            icon_request: None,
            known,
            pending_item: None,
            store,
            catalog: Catalog::default(),
            art: Art::default(),
            tasks: jobs,
            player: Player::new()?,
            headset: headset::Headset::default(),
            nav: Nav {
                page,
                ..Default::default()
            },
            stack: vec![],
            picks,
            search: Search::default(),
            keyboard: false,
            archive: Archive::default(),
            reading: None,
            timer: None,
            excerpt: None,
            sizing: HashSet::new(),
            choice: Choice::default(),
            download: None,
            pending: vec![],
            link: String::new(),
            loading: HashSet::new(),
            fetch_errors: BTreeMap::new(),
            failed_audio: None,
            toast: String::new(),
            toast_until: 0,
            undo: None,
            now: 0,
            changed: 0,
            last_input: 0,
            last_step: 0,
            last_save: 0,
            preview_position: None,
            max_scroll: 0,
            max_x: 0,
            ready: false,
            dirty: true,
            blocked,
            chapter_loading: HashSet::new(),
            chapter_done: HashSet::new(),
            archive_work: VecDeque::new(),
            cover_busy: false,
            saved_shows: HashSet::new(),
            restored,
            restore_work,
            compact: HashSet::new(),
            import_error: String::new(),
            first_error: None,
            refresh_done: 0,
            refreshing: false,
            save_pending: false,
        };
        if a.lib.refresh {
            a.archive_work = a.lib.follows.iter().map(Listing::id).collect()
        }
        a.next_restore();
        Ok(a)
    }
    pub fn page(&self) -> Page {
        self.nav.page
    }
    pub fn animate_welcome(&self) -> bool {
        self.page() == Page::Welcome
            && !self.lib.reduced_motion
            && !self.blocked
            && self.first_error.is_none()
    }
    pub fn notice(&mut self, msg: impl Into<String>) {
        self.toast = msg.into();
        self.toast_until = self.now + 3100;
        self.undo = None;
        self.dirty = true
    }
    pub fn go(&mut self, p: Page) {
        if p == self.page() {
            return;
        }
        if self.stack.len() >= 32 {
            self.stack.remove(1);
        }
        self.stack.push(self.nav);
        self.replace(p)
    }
    fn replace(&mut self, p: Page) {
        if self
            .pending_item
            .as_ref()
            .is_some_and(|(id, _)| p != Page::Show(*id))
        {
            self.pending_item = None
        }
        let last = self.page();
        self.nav = Nav {
            page: p,
            ..Default::default()
        };
        if let Page::Show(id) = last {
            self.compact_archive(id, false)
        }
        self.preview_position = None;
        self.max_scroll = 0;
        self.max_x = 0;
        self.keyboard = false;
        self.changed = self.now;
        self.dirty = true;
        if let Page::Episode(k) = p {
            self.chapters(k)
        }
        if let Page::Show(id) = p {
            if self.compact.contains(&id) || self.restore_work.contains(&id) {
                self.restore_work.retain(|k| *k != id);
                if self.restored.insert(id) {
                    self.tasks.send(Job::Restore(id))
                }
            }
        }
    }
    fn tab(&mut self, p: Page) {
        let old = std::mem::take(&mut self.stack);
        self.replace(p);
        for nav in old {
            if let Page::Show(id) = nav.page {
                self.compact_archive(id, false)
            }
        }
    }
    fn back(&mut self) {
        if self.keyboard {
            self.keyboard = false;
            return;
        }
        if self.page() == Page::Link {
            self.link.clear()
        }
        if self.page() == Page::SearchFeed {
            self.search.query.clear()
        }
        if let Some(prev) = self.stack.pop() {
            self.replace(prev.page);
            self.nav = prev
        } else {
            self.tab(if self.lib.onboarded {
                Page::Home
            } else {
                Page::Welcome
            })
        }
    }
    pub fn scroll(&mut self, dy: i32) {
        self.nav.y = self
            .nav
            .y
            .saturating_add(dy)
            .clamp(0, self.max_scroll.max(0));
        if matches!(self.page(), Page::Reader(_)) {
            if let Some(r) = &mut self.reading {
                r.follow = false
            }
        }
        self.dirty = true;
    }
    pub fn notify_error(&mut self, e: io::Error) {
        let s = if e.kind() == io::ErrorKind::Other {
            e.to_string()
        } else {
            "Check your storage or connection.".to_owned()
        };
        self.notice(s)
    }
    pub fn flush(&mut self) {
        if self.blocked {
            return;
        }
        if self.store.save(&self.lib).is_err() {
            // Give storage one chance to recover on a later tick. A lasting
            // failure should wait for a tap or another edit, not spin on I/O.
            self.save_pending = self.first_error.is_none();
            self.first_error = Some("Library not saved. Tap to retry.".into());
            self.dirty = true
        } else {
            self.dirty |= self.first_error.take().is_some();
            self.save_pending = false
        }
        self.last_save = self.now;
    }
    pub fn dirty_library(&mut self) {
        self.save_pending = true
    }
    fn cache(&mut self, id: Id) {
        if let Some(s) = self.catalog.shows.get(&id) {
            // Queue changes and bookmarks only affect the small library index.
            if self.saved_shows.insert(id) {
                self.tasks.send(Job::SaveShow(s.clone()))
            }
        }
    }
    fn next_restore(&mut self) {
        // Limit queued snapshots. A large OPML import must not turn into
        // hundreds of simultaneous decoded archives on restart.
        if self.restored.is_empty() {
            if let Some(id) = self.restore_work.pop_front() {
                self.restored.insert(id);
                self.tasks.send(Job::Restore(id))
            }
        }
    }
    fn fetch(&mut self, id: Id) {
        if self.loading.contains(&id) || self.restored.contains(&id) {
            return;
        }
        let Some(info) = self.known.get(&id).cloned() else {
            return;
        };
        let (tag, last) = self
            .catalog
            .shows
            .get(&id)
            .map(|s| (s.etag.clone(), s.modified.clone()))
            .unwrap_or_default();
        self.loading.insert(id);
        self.fetch_errors.remove(&id);
        self.tasks.send(Job::Feed(info, tag, last));
    }
    fn resolve_item(&mut self) {
        let Some((sid, guid)) = &self.pending_item else {
            return;
        };
        if self.page() != Page::Show(*sid)
            || self.loading.contains(sid)
            || self.restored.contains(sid)
        {
            return;
        }
        if let Some(show) = self.catalog.shows.get(sid) {
            let key = show
                .episodes
                .iter()
                .find(|e| e.guid == *guid)
                .map(|e| show.key(e));
            self.pending_item = None;
            if let Some(k) = key {
                self.go(Page::Episode(k))
            } else {
                self.notice("This episode is no longer in the feed.")
            }
        }
    }
    fn received(&mut self, msg: Message) {
        self.dirty = true;
        match msg {
            Message::Cover(k, r) => {
                self.cover_busy = false;
                self.art.put(k, r)
            }
            Message::Saved(id) => self.compact_archive(id, false),
            Message::StorageError(id) => {
                if let Some(id) = id {
                    self.saved_shows.remove(&id);
                }
                self.notice("Could not save to storage.")
            }
            Message::Cleared => {
                self.art.trim(0);
                self.notice("Artwork cache cleared.")
            }
            Message::Restore(sid, result) => {
                self.restored.remove(&sid);
                if let Ok(s) = result {
                    self.saved_shows.insert(sid);
                    self.known.insert(sid, s.info.clone());
                    if self.lib.follows(sid) && now().saturating_sub(s.checked) < 1800 {
                        self.archive_work.retain(|v| *v != sid)
                    }
                    self.catalog.shows.insert(sid, Arc::new(s));
                    self.compact.remove(&sid);
                    self.chapter_done.retain(|k| k.show != sid);
                    self.compact_archive(sid, false);
                    if let Some(k) = self.lib.current.filter(|k| k.show == sid) {
                        self.chapters(k)
                    }
                } else if (self.page() == Page::Show(sid)
                    || self.lib.refresh && self.lib.follows(sid))
                    && !self.archive_work.contains(&sid)
                {
                    self.archive_work.push_back(sid)
                }
                if let Page::Episode(k) = self.page() {
                    if k.show == sid {
                        self.chapters(k)
                    }
                }
                self.next_restore();
            }
            Message::Size(k, source, size) => {
                self.sizing.remove(&source);
                if let Some(n) = size {
                    if let Some(m) = self
                        .catalog
                        .show_mut(k.show)
                        .and_then(|s| s.episodes.iter_mut().find(|e| e.id == k.ep))
                        .and_then(|e| {
                            e.media
                                .iter_mut()
                                .find(|m| id(&m.url) == source && m.bytes == 0)
                        })
                    {
                        m.bytes = n
                    }
                }
            }
            Message::Search(q, r) => {
                if q != self.search.submitted {
                    return;
                }
                self.search.busy = false;
                match r {
                    Ok(mut rows) => {
                        for entry in &mut rows {
                            if let Some(p) = self
                                .picks
                                .iter()
                                .chain(self.lib.follows.iter())
                                .find(|p| p.url == entry.url)
                            {
                                entry.art.clone_from(&p.art)
                            }
                        }
                        if self.search.recent.len() >= 8 {
                            self.search.recent.pop_front();
                        }
                        self.search
                            .recent
                            .push_back((q, self.lib.region.clone(), rows.clone()));
                        self.search.results = rows;
                    }
                    Err(_) => {
                        self.search.error =
                            "Apple search is unavailable. Try again or add RSS.".into()
                    }
                }
            }
            Message::Feed(id, r) => {
                self.loading.remove(&id);
                self.refresh_done += 1;
                match r {
                    Ok(Some(mut s)) => {
                        if let Some(old) = self.catalog.shows.get(&id) {
                            self.lib.reconcile(&mut s, old);
                        }
                        self.known.insert(id, s.info.clone());
                        if let Some(p) = self.lib.follows.iter_mut().find(|p| p.id() == id) {
                            p.clone_from(&s.info);
                            self.dirty_library();
                        }
                        self.compact.remove(&id);
                        self.catalog.shows.insert(id, Arc::new(s));
                        self.saved_shows.remove(&id);
                        self.chapter_done.retain(|k| k.show != id);
                        if self.lib.show_ids().contains(&id) {
                            self.cache(id)
                        }
                        if let Some(k) = self.lib.current.filter(|k| k.show == id) {
                            self.chapters(k)
                        }
                        if let Page::Episode(k) = self.page() {
                            if k.show == id {
                                self.chapters(k)
                            }
                        }
                        self.shrink(false);
                    }
                    Ok(None) => {
                        if let Some(show) = self.catalog.show_mut(id) {
                            show.checked = now()
                        }
                    }
                    Err(e) => {
                        let error = if e.kind() == io::ErrorKind::Other {
                            e.to_string()
                        } else {
                            "Could not read the RSS feed.".into()
                        };
                        self.fetch_errors.insert(id, error);
                        if self.catalog.shows.contains_key(&id) {
                            self.notice("Refresh failed. Kept the saved episodes.")
                        }
                    }
                }
            }
            Message::Chapters(k, r) => {
                self.chapter_loading.remove(&k);
                if let Ok(ch) = r {
                    if let Some(e) = self
                        .catalog
                        .show_mut(k.show)
                        .and_then(|s| s.episodes.iter_mut().find(|e| e.id == k.ep))
                    {
                        e.chapters = ch;
                        self.chapter_done.insert(k);
                    }
                } else if self.lib.current == Some(k) || self.page() == Page::Episode(k) {
                    self.notice("Publisher chapters are unavailable.");
                }
            }
            Message::Transcript(k, url, r) => {
                if let Some(read) = self
                    .reading
                    .as_mut()
                    .filter(|v| v.key == k && v.source == url)
                {
                    read.busy = false;
                    match r {
                        Ok(cues) => read.cues = cues,
                        Err(_) => read.error = "Cannot load this transcript.".into(),
                    }
                }
            }
            Message::Download(k, quality, result) => {
                self.download = None;
                match result {
                    Ok(n) => {
                        self.use_new_file(k);
                        let h = self.lib.edit(k);
                        h.offline = n;
                        h.quality = quality;
                        self.cache(k.show);
                        self.flush();
                        self.notice(format!("Downloaded  ·  {}", crate::offline::size(n)))
                    }
                    Err(e) => self.notify_error(e),
                }
            }
        }
    }
    fn compact_archive(&mut self, id: Id, pressure: bool) {
        // Full archives live on disk. Keep the home feed and every episode
        // the listener has interacted with. Opening a show restores its archive.
        if self.compact.contains(&id)
            || !self.saved_shows.contains(&id)
            || self.page() == Page::Show(id)
            || !pressure && self.stack.iter().any(|n| n.page == Page::Show(id))
        {
            return;
        }
        if !pressure
            && self.lib.follows.len() < 10
            && self
                .catalog
                .shows
                .values()
                .map(|s| s.episodes.len())
                .sum::<usize>()
                < 4000
        {
            return;
        }
        let limit = if pressure || self.lib.follows.len() > 120 {
            8
        } else {
            28
        };
        let Some(show) = self.catalog.shows.get_mut(&id).and_then(Arc::get_mut) else {
            return;
        };
        if show.episodes.len() <= limit {
            return;
        }
        let pins: HashSet<_> = self
            .lib
            .current
            .iter()
            .chain(&self.lib.queue)
            .chain(self.lib.records.iter().map(|r| &r.key))
            .filter(|k| k.show == id)
            .map(|k| k.ep)
            .collect();
        let mut previous = HashSet::new();
        for nav in self.stack.iter().chain([&self.nav]) {
            match nav.page {
                Page::Episode(k)
                | Page::More(k)
                | Page::Download(k)
                | Page::Reader(k)
                | Page::Languages(k)
                | Page::Sources(k)
                    if k.show == id =>
                {
                    previous.insert(k.ep);
                }
                _ => (),
            }
        }
        let mut n = 0;
        show.episodes.retain(|e| {
            n += 1;
            n <= limit || e.kind == "Trailer" || pins.contains(&e.id) || previous.contains(&e.id)
        });
        show.episodes.shrink_to_fit();
        self.compact.insert(id);
    }
    pub fn shrink(&mut self, urgent: bool) {
        let mut keep = self.lib.show_ids();
        for item in self.stack.iter().chain(std::iter::once(&self.nav)) {
            match item.page {
                Page::Show(id) | Page::About(id) | Page::Manage(id) => {
                    keep.insert(id);
                }
                Page::Episode(k) | Page::Reader(k) | Page::More(k) | Page::Download(k) => {
                    keep.insert(k.show);
                }
                _ => (),
            }
        }
        if let Some(d) = &self.download {
            keep.insert(d.key.show);
        }
        if self.catalog.shows.len() > keep.len() + 3 || urgent {
            self.catalog.shows.retain(|id, _| keep.contains(id));
            self.known
                .retain(|id, _| keep.contains(id) || self.loading.contains(id));
        }
        if urgent {
            for &id in &keep {
                self.compact_archive(id, true)
            }
            self.art.trim(0);
            self.search.recent.clear();
            if !matches!(self.page(), Page::Reader(_))
                && !self.stack.iter().any(|v| matches!(v.page, Page::Reader(_)))
            {
                self.reading = None;
            }
        }
    }
    pub fn cover_busy(&self) -> bool {
        self.cover_busy
    }
    pub fn cover_work(&mut self) {
        if self.cover_busy {
            return;
        }
        let Some(q) = self
            .art
            .requests
            .iter()
            .rev()
            .max_by_key(|(_, n)| *n)
            .cloned()
        else {
            return;
        };
        self.cover_busy = true;
        self.art.started(q.clone());
        self.tasks.send(Job::Cover(q.0, q.1));
    }
    pub fn startup_pending(&self) -> bool {
        !self.restore_work.is_empty()
            || !self.restored.is_empty()
            || !self.loading.is_empty()
            || !self.archive_work.is_empty()
    }
    pub fn tick(&mut self, ts: u64) {
        self.now = ts;
        for _ in 0..8 {
            let Ok(msg) = self.tasks.events.try_recv() else {
                break;
            };
            self.received(msg)
        }
        self.resolve_item();
        if self.restored.is_empty() && self.loading.is_empty() {
            if let Some(k) = self.archive_work.pop_front() {
                self.fetch(k)
            } else if self.refreshing {
                self.refreshing = false;
                self.notice(if self.fetch_errors.is_empty() {
                    "All shows refreshed.".into()
                } else {
                    format!("{} feeds unavailable.", self.fetch_errors.len())
                });
            }
        }
        if !self.toast.is_empty() && ts >= self.toast_until {
            self.toast.clear();
            self.undo = None;
            self.dirty = true;
        }
        if ts.saturating_sub(self.last_step) >= 250 {
            self.last_step = ts;
            self.poll_audio();
            if self.download.is_some() {
                self.dirty = true
            }
        }
        if self.save_pending && ts.saturating_sub(self.last_save) >= 750 {
            self.flush()
        }
    }
    pub fn touring(&self) -> bool {
        !self.lib.onboarded
            || self.page() == Page::Welcome
            || self.stack.iter().any(|item| item.page == Page::Welcome)
    }
    pub fn ordered_picks(&self) -> Vec<&Listing> {
        let mut picks = self.picks.iter().collect::<Vec<_>>();
        picks.sort_by_key(|p| {
            std::cmp::Reverse(
                p.topics
                    .iter()
                    .filter(|q| self.lib.interests.contains(q))
                    .count(),
            )
        });
        picks
    }
    pub fn input(&self) -> &str {
        match self.page() {
            Page::Reader(_) => self
                .reading
                .as_ref()
                .map(|r| r.query.as_str())
                .unwrap_or_default(),
            Page::Show(_) => &self.archive.filter,
            _ => &self.search.query,
        }
    }
    fn input_mut(&mut self) -> &mut String {
        match self.page() {
            Page::Reader(_) if self.reading.is_some() => &mut self.reading.as_mut().unwrap().query,
            Page::Show(_) => &mut self.archive.filter,
            _ => &mut self.search.query,
        }
    }
}
