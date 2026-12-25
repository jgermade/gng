//! Vertical movement of the camera, with the rules of the original: on the ground it catches up
//! with Arthur gaining speed, in the air it waits until he leaves the middle of the screen.

use crate::px;

/// Within this distance it follows exactly.
const NEAR: i32 = 2;
/// How far up Arthur can be in the air before the camera moves.
const SLACK: i32 = 48;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Height {
    /// In 1/256 of a pixel, like all positions.
    y: i32,
    speed: i32,
    rising: bool,
}

impl Height {
    pub fn at(y: i32) -> Self {
        Self {
            y: px(y),
            ..Self::default()
        }
    }

    pub fn px(&self) -> i32 {
        self.y >> 8
    }

    /// Moves one frame towards `goal`, between 0 and `top`.
    pub fn follow(&mut self, goal: i32, top: i32, grounded: bool) {
        let distance = goal - self.px();
        let rising = distance > 0;
        if distance.abs() <= NEAR {
            self.speed = 0;
            if grounded {
                self.y += px(distance);
            }
        } else {
            if self.rising != rising {
                self.speed = 0;
            }
            self.rising = rising;
            if !rising {
                self.speed = (self.speed + 0x100).min(0x800);
                self.y -= self.speed;
            } else if grounded {
                self.speed = (self.speed + 0x50).min(0x400);
                self.y += self.speed;
            } else if distance >= SLACK {
                self.y += px(1);
            }
        }
        self.y = self.y.clamp(0, px(top));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(from: i32, goal: i32, grounded: bool, n: usize) -> Vec<i32> {
        let mut h = Height::at(from);
        (0..n)
            .map(|_| {
                h.follow(goal, 1000, grounded);
                h.px()
            })
            .collect()
    }

    #[test]
    fn waits_for_arthur_in_the_air() {
        assert_eq!(steps(0, 47, false, 3), [0, 0, 0]);
        assert_eq!(steps(0, 50, false, 5), [1, 2, 3, 3, 3]);
    }

    #[test]
    fn falls_faster_and_faster() {
        // Measured in the original: 78, 76, 73, 69...
        assert_eq!(steps(79, 0, false, 6), [78, 76, 73, 69, 64, 58]);
        assert_eq!(*steps(79, 0, false, 40).last().unwrap(), 0);
    }

    #[test]
    fn catches_up_on_the_ground() {
        let path = steps(0, 100, true, 80);
        assert!(path.windows(2).all(|w| (0..=4).contains(&(w[1] - w[0]))));
        assert_eq!(*path.last().unwrap(), 100);
    }

    #[test]
    fn stays_within_limits() {
        let mut h = Height::at(0);
        for _ in 0..100 {
            h.follow(300, 0, true);
        }
        assert_eq!(h.px(), 0);
    }
}
