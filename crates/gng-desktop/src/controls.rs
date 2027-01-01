//! The keys, and what the game is given in each frame.

use gng_core::Input;
use sdl3::keyboard::Scancode;

/// Bits of the input, in the order of the page of the controls.
pub const ACTIONS: [u8; 7] = [
    Input::UP,
    Input::DOWN,
    Input::LEFT,
    Input::RIGHT,
    Input::FIRE,
    Input::JUMP,
    Input::START,
];
/// Those that do something when they are pressed, and not while they are held.
const PRESSES: u8 = Input::FIRE | Input::JUMP | Input::START;

/// Up to two keys for each action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keys(pub [[Option<Scancode>; 2]; 7]);

impl Default for Keys {
    fn default() -> Self {
        use Scancode::{Down, LCtrl, Left, Return, Right, Space, Up, X, Z};
        Self([
            [Some(Up), None],
            [Some(Down), None],
            [Some(Left), None],
            [Some(Right), None],
            [Some(X), Some(LCtrl)],
            [Some(Z), Some(Space)],
            [Some(Return), None],
        ])
    }
}

impl Keys {
    /// What a key does, if anything.
    pub fn of(&self, key: Scancode) -> u8 {
        let has = |keys: &[Option<Scancode>; 2]| keys.contains(&Some(key));
        let found = self.0.iter().zip(ACTIONS).filter(|(keys, _)| has(keys));
        found.fold(0, |held, (_, bit)| held | bit)
    }

    /// What is held, with what says whether a key is.
    pub fn held(&self, is_down: impl Fn(Scancode) -> bool) -> u8 {
        let any = |keys: &[Option<Scancode>; 2]| keys.iter().flatten().any(|key| is_down(*key));
        let held = self.0.iter().zip(ACTIONS).filter(|(keys, _)| any(keys));
        held.fold(0, |held, (_, bit)| held | bit)
    }

    /// Gives a key to an action. The one that had it takes the one that is left.
    pub fn set(&mut self, (action, place): (usize, usize), key: Scancode) {
        let old = self.0[action][place];
        for one in self.0.iter_mut().flatten() {
            if *one == Some(key) {
                *one = old;
            }
        }
        self.0[action][place] = Some(key);
    }

    pub fn write(&self) -> String {
        let number = |key: &Option<Scancode>| key.map_or(-1, |key| key as i32).to_string();
        let all: Vec<_> = self.0.iter().flatten().map(number).collect();
        all.join(" ")
    }

    /// None if it is not what [`Self::write`] gives.
    pub fn read(text: &str) -> Option<Self> {
        let key = |text: &str| match text.parse().ok()? {
            -1 => Some(None),
            number => Scancode::from_i32(number).map(Some),
        };
        let all: Vec<_> = text.split(' ').map(key).collect::<Option<_>>()?;
        if all.len() != 2 * ACTIONS.len() {
            return None;
        }
        Some(Self(std::array::from_fn(|i| [all[2 * i], all[2 * i + 1]])))
    }
}

/// Makes one input of all that is held and pressed, so that the game notices each press.
#[derive(Debug, Default)]
pub struct Hands {
    /// Pressed since the last frame, even if it is not held any more.
    tapped: u8,
    /// What was held in the last frame, and what the game was given.
    before: u8,
    given: u8,
    /// Held since before the menu was closed: it does nothing until it is released.
    stale: u8,
}

impl Hands {
    /// Something was pressed.
    pub fn press(&mut self, buttons: u8) {
        self.tapped |= buttons;
        self.stale &= !buttons;
    }

    /// The input for the next frame, with what is held now.
    pub fn read(&mut self, held: u8) -> Input {
        self.stale &= held;
        let held = held & !self.stale;
        self.tapped |= held & !self.before;
        self.before = held;
        let mask = self.tapped | held;
        // Pressed again before the game saw it up: it goes up for a frame, or it would not notice.
        let again = self.tapped & self.given & PRESSES;
        self.tapped = again;
        self.given = mask & !again;
        Input(self.given)
    }

    /// Forgets what is held, when the game goes on after a pause.
    pub fn release(&mut self, held: u8) {
        (self.tapped, self.before, self.stale) = (0, 0, held);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRE: u8 = Input::FIRE;

    #[test]
    fn a_tap_between_two_frames_counts_once() {
        let mut hands = Hands::default();
        hands.press(FIRE);
        assert_eq!([0, 0].map(|held| hands.read(held).0), [FIRE, 0]);
    }

    #[test]
    fn two_fast_taps_are_two() {
        let mut hands = Hands::default();
        hands.press(FIRE);
        assert_eq!(hands.read(FIRE).0, FIRE);
        // Released and pressed again between two frames.
        hands.press(FIRE);
        assert_eq!(
            [FIRE, FIRE, FIRE].map(|held| hands.read(held).0),
            [0, FIRE, FIRE]
        );
    }

    #[test]
    fn what_closed_the_menu_is_not_for_the_game() {
        let mut hands = Hands::default();
        hands.release(Input::JUMP);
        assert_eq!(hands.read(Input::JUMP).0, 0);
        assert_eq!(hands.read(Input::JUMP | FIRE).0, FIRE);
        assert_eq!(
            [0, Input::JUMP].map(|held| hands.read(held).0),
            [0, Input::JUMP]
        );
    }

    #[test]
    fn a_key_that_was_taken_is_exchanged() {
        let mut keys = Keys::default();
        keys.set((4, 0), Scancode::Z);
        assert_eq!(
            (keys.of(Scancode::Z), keys.of(Scancode::X)),
            (FIRE, Input::JUMP)
        );
        // In an empty place, the other one is left without that key.
        keys.set((0, 1), Scancode::Z);
        assert_eq!((keys.0[4][0], keys.of(Scancode::Z)), (None, Input::UP));
        assert_eq!(keys.held(|key| key == Scancode::LCtrl), FIRE);
    }

    #[test]
    fn keys_are_kept() {
        let mut keys = Keys::default();
        keys.set((0, 1), Scancode::W);
        assert_eq!(Keys::read(&keys.write()), Some(keys));
        for wrong in ["", "4 5", "a", &"99999 ".repeat(14)] {
            assert_eq!(Keys::read(wrong), None);
        }
    }
}
