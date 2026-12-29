use super::*;
impl App {
    pub fn media(&self, k: Key) -> Option<&Media> {
        let e = self.catalog.episode(k)?;
        self.lib
            .get(k)
            .and_then(|h| h.alternate.as_deref())
            .and_then(|v| e.media.iter().find(|m| m.url == v && m.playable()))
            .or_else(|| e.playable())
    }
    pub fn position(&self) -> u64 {
        self.player
            .ctrl
            .as_ref()
            .map(|c| c.position.load(Relaxed))
            .or_else(|| self.lib.current.map(|k| self.lib.resume(k)))
            .unwrap_or(0)
    }
    pub fn duration(&self) -> u64 {
        self.player
            .ctrl
            .as_ref()
            .map(|c| c.duration.load(Relaxed))
            .filter(|v| *v > 0)
            .or_else(|| {
                self.lib
                    .current
                    .and_then(|k| self.lib.get(k))
                    .map(|h| h.duration)
                    .filter(|v| *v > 0)
            })
            .or_else(|| {
                self.lib
                    .current
                    .and_then(|k| self.catalog.episode(k))
                    .map(|e| e.duration)
            })
            .unwrap_or(0)
    }
    pub fn playing(&self) -> bool {
        self.player.ctrl.as_ref().is_some_and(|c| c.playing())
    }
    pub fn buffering(&self) -> bool {
        self.player
            .ctrl
            .as_ref()
            .is_some_and(|c| c.playing() && c.phase.load(Relaxed) == audio::BUFFERING)
    }
    pub fn current(&self) -> Option<(&Show, &Episode)> {
        self.catalog.pair(self.lib.current?)
    }
    pub fn next_boundary(&self) -> u64 {
        let pos = self.position();
        if let Some((_, e)) = self.current() {
            if let Some(i) = timeline::active(&e.chapters, pos, false) {
                if let Some(end) = e.chapters[i].end {
                    return end;
                }
            }
            if let Some(ch) = e.chapters.iter().find(|c| !c.hidden && c.start > pos) {
                return ch.start;
            }
        }
        self.duration()
    }
    pub fn remember(&mut self) {
        if let Some(k) = self.lib.current {
            let pos = self.position();
            let dur = self.duration();
            if self.player.ctrl.is_some() {
                let h = self.lib.edit(k);
                h.position = pos;
                h.duration = dur;
                h.heard = now()
            }
        }
    }
    pub(super) fn chapters(&mut self, k: Key) {
        if self.chapter_done.contains(&k) || self.chapter_loading.contains(&k) {
            return;
        }
        if let Some(ep) = self
            .catalog
            .episode(k)
            .filter(|e| !e.chapter_url.is_empty())
        {
            self.chapter_loading.insert(k);
            self.tasks.send(Job::Chapters(k, ep.chapter_url.clone()))
        } else if self
            .lib
            .get(k)
            .is_some_and(|h| h.offline != 0 && h.quality != Quality::Original)
            && self
                .catalog
                .episode(k)
                .is_some_and(|e| e.chapters.is_empty())
        {
            self.chapter_loading.insert(k);
            self.tasks.send(Job::Embedded(k))
        }
    }
    pub(super) fn play(&mut self, k: Key, position: u64, open: bool) {
        let Some(url) = self.media(k).map(|m| m.url.clone()) else {
            self.notice("No supported audio for this episode.");
            return;
        };
        if !self.allow_play() {
            return;
        }
        self.remember();
        if let Some(from) = self.lib.current {
            self.headset.changed_episode(from, k);
        }
        self.excerpt = None;
        let duration = self.catalog.episode(k).unwrap().duration;
        let h = self.lib.edit(k);
        let local = (h.offline > 0)
            .then(|| self.store.audio(k))
            .filter(|f| f.metadata().is_ok_and(|meta| meta.len() == h.offline));
        if local.is_none() && h.offline != 0 {
            h.offline = 0;
        }
        h.position = position;
        h.played = false;
        h.heard = now();
        if self.lib.current != Some(k) && matches!(self.timer, Some(Snooze::Boundary(_))) {
            self.timer = None;
        }
        self.lib.current = Some(k);
        self.lib.queue.retain(|q| *q != k);
        self.failed_audio = None;
        self.player.start(audio::Track {
            url,
            local,
            position,
            duration,
            speed: self.lib.speed,
        });
        self.arm_timer();
        self.chapters(k);
        self.cache(k.show);
        self.flush();
        if open {
            self.go(Page::Player)
        }
    }
    pub(super) fn seek(&mut self, t: u64) {
        let end = self.duration();
        let to = if end > 0 {
            t.min(end.saturating_sub(100))
        } else {
            t
        };
        if let Some(c) = &self.player.ctrl {
            if !c.can_seek.load(Relaxed) {
                self.notice("Download this episode to seek.");
                return;
            }
            // Seeking leaves the soundbite and any chapter that has already ended.
            self.excerpt = None;
            if matches!(self.timer,Some(Snooze::Boundary(t)) if t<=to) {
                self.timer = None
            }
            self.arm_timer();
            c.seek(to);
        }
        if let Some(k) = self.lib.current {
            self.lib.edit(k).position = to;
            self.dirty_library();
        }
    }
    pub(super) fn arm_timer(&self) {
        if let Some(c) = &self.player.ctrl {
            let end = match self.timer {
                Some(Snooze::Boundary(ms)) => Some(ms),
                _ => None,
            };
            c.until(end.into_iter().chain(self.excerpt).min())
        }
    }
    fn allow_play(&mut self) -> bool {
        if !self
            .headset
            .allow_play(|token| self.player.acknowledge(token))
        {
            self.notice("Audio output changed. Press Play to retry.");
            return false;
        }
        if self.toast == headset::PAUSED {
            self.toast.clear();
        }
        true
    }
    // A button with an explicit state must never toggle back on a repeat,
    // even when a sleep timer stops the decoder at the same time.
    pub(super) fn pause(&mut self) -> bool {
        let Some(c) = &self.player.ctrl else {
            return false;
        };
        if c.paused.swap(true, Relaxed) {
            return false;
        }
        self.remember();
        self.flush();
        self.dirty = true;
        true
    }
    pub(super) fn resume(&mut self) {
        let Some(c) = self.player.ctrl.clone() else {
            return;
        };
        if c.paused.load(Relaxed) && c.phase.load(Relaxed) < audio::ENDED && self.allow_play() {
            c.resume();
            self.dirty = true;
        }
    }
    pub(super) fn toggle_play(&mut self) {
        if self.playing() {
            self.pause();
        } else if self
            .player
            .ctrl
            .as_ref()
            .is_some_and(|c| c.phase.load(Relaxed) < audio::ENDED)
        {
            self.resume();
        } else if let Some(k) = self.lib.current {
            self.play(k, self.lib.resume(k), false);
        }
    }
    pub(super) fn poll_audio(&mut self) {
        let Some(k) = self.lib.current else { return };
        let Some(c) = self.player.ctrl.clone() else {
            return;
        };
        if let Some(mut ch) = c.chapters.lock().unwrap().take().filter(|v| !v.is_empty()) {
            if let Some(e) = self
                .catalog
                .show_mut(k.show)
                .and_then(|s| s.episodes.iter_mut().find(|e| e.id == k.ep))
                .filter(|e| e.chapters.is_empty())
            {
                let pictures = crate::art::pictures(&mut ch);
                if !pictures.is_empty() {
                    self.tasks.send(Job::Pictures(pictures))
                }
                e.chapters = ch;
                self.dirty = true;
            }
        }
        let pos = c.position.load(Relaxed);
        if matches!(self.timer,Some(Snooze::At(t)) if t<=self.now)
            || matches!(self.timer,Some(Snooze::Boundary(end)) if end<=pos)
        {
            self.timer = None;
            c.paused.store(true, Relaxed);
            c.until(None);
            self.remember();
            self.flush();
            self.notice("Sleep timer finished.");
        }
        if self.excerpt.is_some_and(|t| pos >= t) {
            self.excerpt = None;
            self.remember();
            self.flush();
            self.dirty = true;
        }
        match c.phase.load(Relaxed) {
            audio::ENDED => {
                let record = self.lib.edit(k);
                record.played = true;
                record.position = 0;
                record.heard = now();
                self.lib.current = None;
                let stop = c.paused.load(Relaxed)
                    || self.headset.interrupted()
                    || matches!(self.timer, Some(Snooze::Boundary(_)));
                if let Some(&next) = self.lib.queue.first().filter(|_| !stop) {
                    if self.media(next).is_some() {
                        self.headset.changed_episode(k, next);
                        self.play(next, self.lib.resume(next), false);
                        self.dirty = true;
                        return;
                    }
                }
                self.stop_playback();
                self.timer = None;
                if matches!(
                    self.page(),
                    Page::Player | Page::Sheet(_) | Page::Speed | Page::Timer | Page::More(_)
                ) {
                    self.tab(Page::Home)
                }
                self.flush();
                self.notice("Episode finished.");
            }
            audio::ERROR => {
                let err = c.error.lock().unwrap().clone();
                self.remember();
                self.stop_playback();
                self.flush();
                self.failed_audio = Some((err.clone(), !c.can_seek.load(Relaxed) && pos > 0));
                self.notice(err);
            }
            _ => {
                if c.paused.load(Relaxed) && !self.headset.needs_controls() {
                    // An open audio descriptor keeps a background app running.
                    // Local Play reopens it on the next PCM write.
                    self.player.release_output();
                } else if c.playing() {
                    self.dirty = true;
                    if self.now.saturating_sub(self.last_save) >= 15000 {
                        self.remember();
                        self.flush()
                    }
                }
            }
        }
    }
}
