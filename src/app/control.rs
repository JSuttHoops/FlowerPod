use super::*;
use crate::net;
impl App {
    /// The system keyboard can replace a whole word, including its trailing
    /// space. Apply that edit to the actual field in a single operation.
    pub fn edit_input(&mut self, edit: impl FnOnce(&mut String, usize) -> bool) {
        let limit = if self.page() == Page::SearchFeed {
            4096
        } else {
            320
        };
        if self.blocked || !edit(self.input_mut(), limit) {
            return;
        }
        if matches!(self.page(), Page::Search | Page::SearchFeed) {
            self.search.error.clear();
            self.search.submitted.clear();
            self.search.results.clear();
            self.search.busy = false;
        }
        self.nav.y = 0;
        self.last_input = self.now;
        self.dirty = true;
    }
    fn add(&mut self, p: Listing) {
        let k = p.id();
        let info = self
            .catalog
            .shows
            .get(&k)
            .map(|s| s.info.clone())
            .unwrap_or(p);
        if self.lib.follow(info.clone()) {
            self.known.insert(k, info);
            if self.catalog.shows.contains_key(&k) {
                self.cache(k)
            } else if !self.archive_work.contains(&k) && !self.loading.contains(&k) {
                self.archive_work.push_back(k)
            }
        }
    }
    fn submit(&mut self) {
        self.keyboard = false;
        if !matches!(self.page(), Page::SearchFeed | Page::Search) {
            return;
        }
        let q = self.search.query.trim().to_owned();
        if q.is_empty() {
            return;
        }
        if self.page() == Page::SearchFeed || net::looks_like_feed(&q) {
            match net::entered(&q) {
                Some(url) => self.act(Action::Show(Listing::at(&url, "RSS feed"))),
                None => self.notice("Enter a valid HTTPS feed address."),
            }
            return;
        }
        if self.search.busy {
            return;
        }
        self.search.results.clear();
        self.search.submitted = q.clone();
        self.search.error.clear();
        self.nav.y = 0;
        if let Some((_, _, rows)) = self
            .search
            .recent
            .iter()
            .find(|(s, r, _)| s == &q && *r == self.lib.region)
        {
            self.search.results = rows.clone();
            return;
        }
        self.search
            .requests
            .retain(|&t| self.now.saturating_sub(t) < 60000);
        if self.search.requests.len() >= 16 {
            self.search.error = "Please wait a moment before searching again.".into();
            return;
        }
        self.search.requests.push_back(self.now);
        self.search.busy = true;
        self.tasks.send(Job::Search(q, self.lib.region.clone()));
    }
    fn enter(&mut self, p: Page) {
        match p {
            Page::Search | Page::SearchFeed => {
                self.search.query.clear();
                self.search.error.clear();
                self.search.results.clear();
                self.search.submitted.clear();
                self.search.busy = false;
                self.go(p);
                self.keyboard = true;
            }
            Page::Sheet(_) if matches!(self.page(), Page::Sheet(_)) => self.replace(p),
            _ => self.go(p),
        }
    }
    pub fn act(&mut self, a: Action) {
        use Action::*;
        self.last_input = self.now;
        self.dirty = true;
        if self.blocked {
            if a == Retry {
                if let Ok(v) = Self::open(self.store.clone()) {
                    *self = v
                }
            }
            return;
        }
        match a {
            None | Grip(_) => {}
            Back => self.back(),
            Go(p) => self.enter(p),
            Tab(p) => self.tab(p),
            Start => self.go(Page::Topics),
            Choose(topic) => {
                let v = &mut self.lib.interests;
                if v.contains(&topic) {
                    v.retain(|s| s != &topic)
                } else {
                    v.push(topic)
                }
                if self.lib.onboarded {
                    self.dirty_library()
                }
            }
            Skip | Finish => {
                if self.touring() {
                    self.lib.onboarded = true;
                    self.tab(Page::Home)
                } else {
                    self.back()
                }
                self.flush();
            }
            Show(p) => {
                let id = p.id();
                self.known.entry(id).or_insert(p);
                self.archive = Archive::default();
                self.go(Page::Show(id));
                if !self.catalog.shows.contains_key(&id) {
                    self.fetch(id)
                }
            }
            Related(info, guid) => {
                let id = info.id();
                self.act(Show(info));
                if !guid.is_empty() {
                    self.pending_item = Some((id, guid));
                    self.resolve_item()
                }
            }
            Follow(p) => {
                if self.lib.follows(p.id()) {
                    self.go(Page::Unfollow(p.id()))
                } else {
                    self.add(p);
                    self.flush();
                    if self.lib.onboarded {
                        self.notice("Following. New episodes will appear on Home.")
                    }
                }
            }
            Remove(id) => {
                self.lib.unfollow(id);
                self.archive_work.retain(|&k| k != id);
                if !self.lib.show_ids().contains(&id) {
                    self.saved_shows.remove(&id);
                    self.tasks.send(Job::RemoveShow(id))
                }
                self.flush();
                self.back();
                if self.page() == Page::Manage(id) {
                    self.back()
                }
                self.notice("Unfollowed. Your listening history is intact.")
            }
            Fetch(k) => {
                self.fetch(k);
                if self.page() == Page::Manage(k) {
                    self.back()
                }
            }
            Refresh => {
                if self.lib.follows.is_empty() {
                    return;
                }
                self.refreshing = true;
                self.refresh_done = 0;
                self.archive_work = self
                    .lib
                    .follows
                    .iter()
                    .map(Listing::id)
                    .filter(|id| !self.loading.contains(id))
                    .collect();
                self.notice("Refreshing your shows…")
            }
            Topic(s) => {
                self.enter(Page::Search);
                self.search.query = s;
                self.submit()
            }
            SetFlowerIcon(enabled) => self.icon_request = Some(enabled),
            Toggle(flag) => {
                match flag {
                    Flag::Refresh => self.lib.refresh = !self.lib.refresh,
                    Flag::Motion => self.lib.reduced_motion = !self.lib.reduced_motion,
                    Flag::Headset => self.lib.headset_episodes = !self.lib.headset_episodes,
                    Flag::Art => self.lib.chapter_art = !self.lib.chapter_art,
                    Flag::Auto(id) => {
                        if !self.lib.auto_queue.remove(&id) {
                            self.lib.auto_queue.insert(id);
                        }
                    }
                    Flag::Played => {
                        self.lib.hide_played = !self.lib.hide_played;
                        self.nav.y = 0
                    }
                    Flag::Sort => {
                        self.lib.by_date = !self.lib.by_date;
                        self.nav.y = 0
                    }
                }
                self.flush();
            }
            Region(s) => {
                self.lib.region = s;
                self.search.submitted.clear();
                self.search.results.clear();
                self.search.busy = false;
                self.flush();
                self.back()
            }
            Search => self.enter(Page::Search),
            Focus => self.keyboard = true,
            Erase | Clear | Key(_) => self.edit_input(|input, limit| {
                match a {
                    Erase => {
                        input.pop();
                    }
                    Clear => input.clear(),
                    Key(c) if input.len() + c.len_utf8() <= limit && !c.is_control() => {
                        input.push(c)
                    }
                    _ => return false,
                }
                true
            }),
            Submit => self.submit(),
            OpenLink(s) => {
                self.link = s;
                self.go(Page::Link)
            }
            TogglePlay => self.toggle_play(),
            Play(k) => self.play(k, self.lib.resume(k), true),
            Excerpt(k, t, end) => {
                self.play(k, t, true);
                if self.lib.current == Some(k) && self.playing() {
                    self.excerpt = Some(end);
                    self.arm_timer();
                }
            }
            PlayAt(k, t) => {
                if self.lib.current == Some(k) && self.player.ctrl.is_some() {
                    self.seek(t)
                } else {
                    self.play(k, t, false)
                }
            }
            Seek(t) | Slide(t) => self.seek(t),
            Jump(by) => self.seek(self.position().saturating_add_signed(by)),
            Mini => {
                if self.lib.current.is_some() {
                    self.go(Page::Player)
                }
            }
            SetSpeed(speed) => {
                self.lib.speed = speed;
                if let Some(c) = &self.player.ctrl {
                    c.speed.store(speed, Relaxed)
                }
                self.flush();
                self.back()
            }
            SetTimer(min) => {
                self.timer = (min > 0).then_some(Snooze::At(self.now + min as u64 * 60000));
                self.arm_timer();
                self.back();
                self.notice(if min == 0 {
                    "Sleep timer off.".into()
                } else {
                    format!("Pausing in {min} minutes.")
                })
            }
            UntilChapter => {
                let end = self.next_boundary();
                if end > self.position() {
                    self.timer = Some(Snooze::Boundary(end));
                    self.arm_timer();
                    self.back();
                    self.notice("Timer set.")
                } else {
                    self.notice("No known end time.")
                }
            }
            Queue(k, next) => {
                let before = self.lib.queue.iter().position(|entry| *entry == k);
                if self.lib.enqueue(k, next) {
                    self.cache(k.show);
                    self.flush();
                    self.notice(if next {
                        "Playing next."
                    } else {
                        "Added to queue."
                    });
                    self.undo = Some((k, before));
                } else {
                    self.notice("Already playing or queued.")
                }
            }
            Undo => {
                if let Some((k, before)) = self.undo.take() {
                    if let Some(i) = before {
                        self.lib.shift(k, i);
                    } else {
                        self.lib.queue.retain(|&v| v != k)
                    }
                    self.flush();
                    self.toast.clear()
                }
            }
            Dequeue(k) => {
                self.lib.queue.retain(|q| *q != k);
                self.flush();
                self.notice("Removed from queue.")
            }
            Move(k, i) => {
                self.lib.shift(k, i);
                self.flush();
                self.back()
            }
            Save(k) => {
                let h = self.lib.edit(k);
                h.saved = !h.saved;
                let saved = h.saved;
                self.cache(k.show);
                self.flush();
                self.notice(if saved {
                    "Episode saved."
                } else {
                    "Removed from Saved."
                })
            }
            Played(k) => {
                let h = self.lib.edit(k);
                h.played = !h.played;
                h.position = 0;
                h.heard = now();
                let played = h.played;
                if played {
                    self.lib.queue.retain(|q| *q != k);
                    if self.lib.current == Some(k) {
                        self.stop_playback();
                        self.lib.current = Option::None;
                        self.timer = Option::None;
                        self.tab(Page::Home)
                    }
                }
                self.cache(k.show);
                self.flush();
                self.notice(if played {
                    "Marked played."
                } else {
                    "Marked unplayed."
                })
            }
            Bookmark(k) => {
                let t = if self.lib.current == Some(k) {
                    self.position()
                } else {
                    self.lib.resume(k)
                };
                let marks = &mut self.lib.edit(k).marks;
                if !marks.iter().any(|&m| m.abs_diff(t) < 1000) {
                    marks.push(t);
                    marks.sort_unstable();
                }
                self.cache(k.show);
                self.flush();
                self.notice(format!("Bookmark at {}", clock(t)))
            }
            Unmark(k, t) => {
                self.lib.edit(k).marks.retain(|m| *m != t);
                self.flush()
            }
            Download(k) => {
                if self.lib.get(k).is_some_and(|h| h.offline != 0) {
                    self.go(Page::Delete(k));
                    return;
                }
                if self.download.is_some() {
                    self.notice("One download at a time.");
                    return;
                }
                if let Some(source) = self.selected_source(k) {
                    self.choice = Choice {
                        source,
                        quality: Quality::Original,
                    };
                    self.go(Page::Download(k));
                    self.check_size(k, source);
                } else {
                    self.notice("No supported audio for this episode.")
                }
            }
            SelectDownload(opt) => {
                self.choice = opt;
                if let Page::Download(k) = self.page() {
                    self.check_size(k, opt.source)
                }
            }
            ConfirmDownload(k) => self.download_episode(k),
            Delete(k) => {
                self.use_new_file(k);
                if self.store.delete_download(k).is_ok() {
                    self.lib.edit(k).offline = 0;
                    self.lib.edit(k).quality = Quality::Original;
                    self.flush();
                    self.back();
                    self.notice("Download removed.")
                } else {
                    self.notice("Could not delete this file.")
                }
            }
            Cancel => {
                if let Some(d) = &self.download {
                    d.cancel.store(true, Relaxed);
                    self.notice("Stopping download…")
                }
            }
            Source(k, i) => {
                if let Some(m) = self
                    .catalog
                    .episode(k)
                    .and_then(|e| e.media.get(i))
                    .filter(|m| m.playable())
                {
                    if self.lib.get(k).is_some_and(|h| h.offline > 0) {
                        self.notice("Remove the offline copy before switching.");
                        return;
                    }
                    self.lib.edit(k).alternate = Some(m.url.clone());
                    self.cache(k.show);
                    self.flush();
                    self.back();
                    if self.lib.current == Some(k) && self.playing() {
                        self.play(k, self.position(), false)
                    }
                }
            }
            Read(k, i) => self.read(k, i),
            TrackText => {
                self.keyboard = false;
                if let Some(r) = &mut self.reading {
                    r.follow = !r.follow;
                    r.query.clear();
                    r.find = false
                }
            }
            TextSearch => {
                if let Some(r) = &mut self.reading {
                    r.follow = false;
                    r.find = !r.find;
                    self.keyboard = r.find;
                    r.query.clear();
                    self.nav.y = 0
                }
                if let Page::Show(_) = self.page() {
                    self.archive.searching = !self.archive.searching;
                    self.archive.filter.clear();
                    self.keyboard = self.archive.searching;
                    self.nav.y = 0
                }
            }
            Season(_, v) => {
                self.archive.season = v;
                self.back();
                self.nav.y = 0
            }
            ToggleUnplayed => {
                self.archive.only_unplayed = !self.archive.only_unplayed;
                self.back();
                self.nav.y = 0
            }
            Export => match self.store.export(&self.lib.follows) {
                Ok(()) => self.notice("Saved flowerpod.opml"),
                Err(e) => self.notify_error(e),
            },
            Import => {
                self.import_error.clear();
                match self.store.import() {
                    Ok(mut list) => {
                        list.retain(|p| !self.lib.follows(p.id()));
                        self.pending = list;
                        if self.pending.is_empty() {
                            self.notice("You already follow every show in this file.")
                        } else {
                            self.go(Page::Import)
                        }
                    }
                    Err(_) => {
                        self.import_error = "Place a valid flowerpod.opml in /data first.".into()
                    }
                }
            }
            ImportNow => {
                let n = self.lib.follows.len();
                for p in std::mem::take(&mut self.pending) {
                    self.add(p)
                }
                let count = self.lib.follows.len() - n;
                self.lib.onboarded = true;
                self.flush();
                self.tab(Page::Library);
                self.notice(if count == 1 {
                    "Imported 1 show.".to_string()
                } else {
                    format!("Imported {count} shows.")
                })
            }
            ClearArt => self.tasks.send(Job::ClearArt),
            Retry => self.flush(),
        }
    }
    fn read(&mut self, k: Key, i: usize) {
        let Some(resource) = self
            .catalog
            .episode(k)
            .and_then(|e| e.transcripts.get(i))
            .cloned()
        else {
            return;
        };
        if matches!(self.page(), Page::Languages(_)) {
            self.back()
        }
        if !self
            .reading
            .as_ref()
            .is_some_and(|r| r.key == k && r.source == resource.url && r.error.is_empty())
        {
            self.reading = Some(Reading {
                key: k,
                source: resource.url.clone(),
                cues: vec![],
                heights: Default::default(),
                busy: true,
                follow: true,
                find: false,
                query: String::new(),
                error: String::new(),
            });
            self.tasks.send(Job::Transcript(k, resource));
        }
        self.go(Page::Reader(k))
    }
    pub(super) fn use_new_file(&mut self, k: Key) {
        if self.lib.current == Some(k) && !self.playing() {
            self.remember();
            self.stop_playback();
            self.failed_audio = None;
        }
    }
    fn check_size(&mut self, k: Key, i: usize) {
        if let Some(m) = self.catalog.episode(k).and_then(|e| e.media.get(i)) {
            if m.bytes == 0
                && self.sizing.is_empty()
                && m.playable()
                && self.sizing.insert(id(&m.url))
            {
                self.tasks.send(Job::Size(k, m.url.clone()))
            }
        }
    }
    pub fn selected_source(&self, k: Key) -> Option<usize> {
        let m = self.media(k)?;
        self.catalog
            .episode(k)?
            .media
            .iter()
            .position(|v| v.url == m.url && v.playable())
    }
    pub fn offline_duration(&self, k: Key) -> u64 {
        if self.lib.current == Some(k) {
            self.duration()
        } else {
            self.lib
                .get(k)
                .map(|h| h.duration)
                .filter(|d| *d > 0)
                .or_else(|| self.catalog.episode(k).map(|e| e.duration))
                .unwrap_or(0)
        }
    }
    fn download_episode(&mut self, k: Key) {
        if self.page() != Page::Download(k) {
            return;
        }
        if self.lib.get(k).is_some_and(|h| h.offline != 0) {
            self.go(Page::Delete(k));
            return;
        }
        if self.download.is_some() {
            self.notice("One download at a time.");
            return;
        }
        let Some(e) = self
            .catalog
            .episode(k)
            .filter(|e| !matches!(e.kind.as_str(), "Live" | "Scheduled"))
        else {
            self.notice("Only published recordings can be saved.");
            return;
        };
        let Some(m) = e
            .media
            .get(self.choice.source)
            .filter(|m| m.playable())
            .cloned()
        else {
            self.notice("No supported audio source.");
            return;
        };
        let quality = self.choice.quality;
        let expected = quality.estimate(&m, self.offline_duration(k));
        if expected.is_some_and(|v| v > crate::offline::MAX) {
            self.notice("Choose a smaller download.");
            return;
        }
        self.cache(k.show);
        let bytes = Arc::new(AtomicU64::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        self.tasks
            .send(Job::Download(k, m, quality, bytes.clone(), cancel.clone()));
        self.download = Some(Download {
            key: k,
            expected,
            quality,
            bytes,
            cancel,
        });
        self.back();
        self.notice("Downloading. Keep FlowerPod open.");
    }
}
