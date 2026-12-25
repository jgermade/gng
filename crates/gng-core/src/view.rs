//! What a screen wider than the original shows. The camera, and all that follows it, stays as it
//! was: the view has more of the stage at its sides, and never goes past the ends that the camera
//! has. Enemies come in from its edges.

use crate::SCREEN_W;

/// Width of a phone of 20:9 when the pixels have the shape of the original monitor.
pub const WIDEST: i32 = 640;
/// It comes back to its place at this speed when an end moves, as a door that opens.
const CATCHES_UP: i32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View {
    left: i32,
    width: i32,
}

impl Default for View {
    fn default() -> Self {
        Self {
            left: 0,
            width: SCREEN_W,
        }
    }
}

impl View {
    /// `width` is taken to an even number that is possible.
    pub fn new(width: i32) -> Self {
        Self {
            left: 0,
            width: width.clamp(SCREEN_W, WIDEST) & !1,
        }
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    /// Left and right edges, in world pixels.
    pub fn edges(&self) -> (i32, i32) {
        (self.left, self.left + self.width)
    }

    /// Where it has to be for a camera that goes from 0 to `end`. If the stage is narrower, it is
    /// in the middle.
    fn goal(&self, camera: i32, end: i32) -> i32 {
        let last = end + SCREEN_W - self.width;
        if last < 0 {
            last / 2
        } else {
            (camera - (self.width - SCREEN_W) / 2).clamp(0, last)
        }
    }

    pub fn place(&mut self, camera: i32, end: i32) {
        self.left = self.goal(camera, end);
    }

    /// Goes with a camera that has moved from `before` to `camera`.
    pub fn follow(&mut self, before: i32, camera: i32, end: i32) {
        let left = self.left + camera - before;
        let far = self.goal(camera, end) - left;
        self.left = left + far.clamp(-CATCHES_UP, CATCHES_UP);
        if self.width == SCREEN_W {
            self.left = camera;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_original_width_is_the_camera() {
        let mut view = View::new(0);
        view.place(700, 1000);
        assert_eq!(view.edges(), (700, 1084));
        view.follow(700, 100, 1000);
        assert_eq!(view.edges(), (100, 484));
    }

    #[test]
    fn a_wide_one_stops_at_the_ends() {
        let mut view = View::new(641);
        let mut at = |camera| {
            view.place(camera, 1000);
            view.edges()
        };
        assert_eq!(at(0), (0, 640));
        assert_eq!(at(500), (372, 1012));
        assert_eq!(at(1000), (744, 1384));
        // A stage of one screen is in the middle.
        view.place(0, 0);
        assert_eq!(view.edges(), (-128, 512));
    }

    #[test]
    fn it_does_not_jump_when_an_end_moves() {
        let mut view = View::new(640);
        view.place(1000, 1000);
        let mut last = view.edges().0;
        for camera in 1001..1100 {
            view.follow(camera - 1, camera, 5000);
            assert!((0..=5).contains(&(view.edges().0 - last)));
            last = view.edges().0;
        }
        assert_eq!(last, 1099 - 128);
    }
}
