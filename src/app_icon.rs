//! VioletOS Faceplate owns the icon. FlowerPod supplies one default and
//! remembers that it has done so, even if the owner later restores System.
use crate::app::App;

pub const ID: &str = "flowerpod";
pub type Picture = [u16; 16];

// Bit zero is the left edge. The petals are symmetric, so these rows also
// read as a drawing. Check the sampled search result before editing.
pub const FLOWER: Picture = [
    0b0000000110000000,
    0b0000001111000000,
    0b0000011111100000,
    0b0000011111100000,
    0b0010001111000100,
    0b0111001111001110,
    0b1111100000011111,
    0b1111100110011111,
    0b1111100110011111,
    0b0111100000011110,
    0b0011011001101100,
    0b0000111001110000,
    0b0001111001111000,
    0b0011111001111100,
    0b0011110000111100,
    0b0001100000011000,
];

/// The same centre samples as Faceplate's own_small, for our Settings preview.
pub fn small() -> [u16; 9] {
    let at = |i| (2 * i + 1) * 16 / 18;
    std::array::from_fn(|y| (0..9).fold(0, |row, x| row | (((FLOWER[at(y)] >> at(x)) & 1) << x)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    System,
    Flower,
    Personal,
    Full,
}

impl State {
    pub fn from_slots(slots: &[(String, Picture)], limit: usize) -> Self {
        match slots.iter().find(|(id, _)| id == ID) {
            Some((_, picture)) if *picture == FLOWER => Self::Flower,
            Some(_) => Self::Personal,
            None if slots.len() >= limit => Self::Full,
            None => Self::System,
        }
    }
}

impl App {
    /// Read just before a change. A drawing made elsewhere since Settings
    /// opened always wins, even over an outstanding tap to remove our flower.
    pub fn sync_icon(
        &mut self,
        read: impl Fn() -> State,
        write: impl FnOnce(Option<Picture>) -> bool,
    ) {
        if self.blocked {
            return;
        }
        let requested = self.icon_request.take();
        let first = !self.lib.icon_initialized;
        if first {
            self.lib.icon_initialized = true;
            self.dirty_library();
        }
        self.dirty = true;
        self.icon = read();
        let desired = requested.or(first.then_some(true));
        let (target, picture) = match (self.icon, desired) {
            (State::System, Some(true)) => (State::Flower, Some(FLOWER)),
            (State::Flower, Some(false)) => (State::System, None),
            _ => return,
        };
        let written = write(picture);
        // Some SDK versions return true after sending the writes even if
        // the system couldn't keep them. Show the actual setting.
        self.icon = read();
        if (!written || self.icon != target) && requested.is_some() {
            self.notice("Could not change the icon. Try again.");
        }
    }
}
