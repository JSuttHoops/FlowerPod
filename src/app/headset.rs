//! Headset policy is independent of the OS event numbers and the decoder.
use super::{Action, App, Key};
use std::sync::atomic::Ordering::Relaxed;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    Speaker,
    Wired,
    Bluetooth,
}
impl Output {
    pub fn from_status(status: &str) -> Option<Self> {
        let mut wired = None;
        for field in status.split_whitespace() {
            match field {
                "bluetooth=1" => return Some(Self::Bluetooth),
                "headphones=1" => wired = Some(Self::Wired),
                "headphones=0" => wired = Some(Self::Speaker),
                _ => {}
            }
        }
        wired
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Play,
    Pause,
    Next,
    Previous,
}

pub(super) const PAUSED: &str = "Headphones disconnected. Playback paused.";

#[derive(Clone, Copy)]
enum Interruption {
    Wired,
    Bluetooth(i32),
}

#[derive(Default)]
pub struct Headset {
    pub output: Option<Output>,
    pub supported: bool,
    // A wired unplug only needs a Play gesture. A Bluetooth interruption
    // additionally needs permission from the exact interrupted descriptor.
    loss: Option<Interruption>,
    previous: Vec<Key>,
}

impl Headset {
    pub fn interrupted(&self) -> bool {
        self.loss.is_some()
    }
    pub(super) fn needs_controls(&self) -> bool {
        matches!(self.output, Some(Output::Bluetooth) | None)
            || matches!(self.loss, Some(Interruption::Bluetooth(_)))
    }
    pub(super) fn allow_play(&mut self, acknowledge: impl FnOnce(i32) -> bool) -> bool {
        if let Some(Interruption::Bluetooth(token)) = self.loss {
            if !acknowledge(token) {
                return false;
            }
        }
        self.loss = None;
        true
    }
    pub(super) fn changed_episode(&mut self, from: Key, to: Key) {
        if from == to {
            return;
        }
        if self.previous.last() == Some(&to) {
            self.previous.pop();
        } else {
            if self.previous.len() == 32 {
                self.previous.remove(0);
            }
            self.previous.push(from);
        }
    }
}

impl App {
    pub(super) fn stop_playback(&mut self) {
        self.player.stop();
        self.headset.loss = None;
        self.headset.previous.clear();
    }

    pub fn output_changed(&mut self, output: Output) {
        let was = self.headset.output.replace(output);
        if self.headset.interrupted() && was != Some(output) {
            self.dirty = true;
        }
        // Switching from Bluetooth to the phone is an explicit choice.
        // A dropped Bluetooth link has a separate, token-bearing event.
        if was == Some(Output::Wired)
            && output == Output::Speaker
            && self
                .player
                .ctrl
                .as_ref()
                .is_some_and(|c| !c.paused.load(Relaxed))
        {
            self.output_lost(None);
        }
    }

    pub fn output_lost(&mut self, token: Option<i32>) {
        if self.player.ctrl.is_none() {
            return;
        }
        // A later Bluetooth loss supersedes the old token. An unrelated
        // jack change cannot remove the need to acknowledge Bluetooth.
        if let Some(token) = token {
            self.headset.loss = Some(Interruption::Bluetooth(token));
        } else {
            self.headset.loss.get_or_insert(Interruption::Wired);
        }
        self.preview_position = None;
        self.dirty = true;
        if self.pause() {
            self.notice(PAUSED);
        }
    }

    pub fn headset_button(&mut self, button: Button) {
        let Some(current) = self.lib.current else {
            return;
        };
        let Some(c) = self.player.ctrl.as_ref() else {
            return;
        };
        match button {
            Button::Pause => {
                self.pause();
            }
            _ if c.phase.load(Relaxed) >= crate::audio::ENDED => {}
            Button::Play => self.resume(),
            _ if self.headset.interrupted() => {}
            Button::Next | Button::Previous if !self.lib.headset_episodes => {
                let delta = if button == Button::Next {
                    30_000
                } else {
                    -15_000
                };
                self.act(Action::Jump(delta));
            }
            // A track change would start audio. Never do that on a paused stream.
            _ if !self.playing() => {}
            Button::Next => {
                if let Some(&next) = self.lib.queue.first() {
                    self.play(next, self.lib.resume(next), false);
                } else {
                    self.notice("No more episodes in the queue.");
                }
            }
            Button::Previous => {
                if let Some(&previous) = self.headset.previous.last() {
                    if self.media(previous).is_none() {
                        self.notice("Previous episode unavailable.");
                        return;
                    }
                    // Return to the interrupted episode after the previous one.
                    self.lib.queue.retain(|&key| key != current);
                    self.lib.queue.insert(0, current);
                    self.play(previous, self.lib.resume(previous), false);
                } else {
                    self.act(Action::Seek(0));
                }
            }
        }
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keep_a_paused_subscription_only_for_remote_play_or_acknowledgement() {
        let mut headset = Headset {
            output: Some(Output::Wired),
            ..Default::default()
        };
        assert!(!headset.needs_controls());
        headset.output = Some(Output::Speaker);
        assert!(!headset.needs_controls());
        headset.loss = Some(Interruption::Wired);
        assert!(!headset.needs_controls());
        headset.loss = Some(Interruption::Bluetooth(5));
        assert!(headset.needs_controls());
        headset.output = Some(Output::Bluetooth);
        headset.loss = None;
        assert!(headset.needs_controls());
    }

    #[test]
    fn stale_acknowledgement_never_clears_a_newer_interruption() {
        let mut headset = Headset {
            loss: Some(Interruption::Bluetooth(9)),
            ..Default::default()
        };
        assert!(!headset.allow_play(|t| t == 5));
        assert!(headset.interrupted());
        assert!(headset.allow_play(|t| t == 9));
        assert!(!headset.interrupted());
        assert!(headset.allow_play(|_| panic!("The token must be used once")));
    }
}
