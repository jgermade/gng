/// Buttons held during a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Input(pub u8);

impl Input {
    pub const RIGHT: u8 = 1;
    pub const LEFT: u8 = 2;
    pub const DOWN: u8 = 4;
    pub const UP: u8 = 8;
    pub const FIRE: u8 = 16;
    pub const JUMP: u8 = 32;
    pub const START: u8 = 64;
    pub(crate) const ALL: u8 = 0x7F;

    pub fn held(self, button: u8) -> bool {
        self.0 & button != 0
    }

    /// Buttons down now that were up in `previous`.
    pub fn pressed(self, previous: Self) -> Self {
        Self(self.0 & !previous.0)
    }

    /// Horizontal direction: -1, 0 or 1. Opposite directions cancel out.
    pub fn dir(self) -> i32 {
        i32::from(self.held(Self::RIGHT)) - i32::from(self.held(Self::LEFT))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressed_only_reports_new_buttons() {
        let now = Input(Input::FIRE | Input::LEFT);
        assert_eq!(now.pressed(Input(Input::LEFT)), Input(Input::FIRE));
    }

    #[test]
    fn opposite_directions_cancel() {
        assert_eq!(Input(Input::LEFT | Input::RIGHT).dir(), 0);
        assert_eq!(Input(Input::LEFT).dir(), -1);
    }
}
