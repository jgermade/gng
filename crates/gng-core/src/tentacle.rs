//! The bone tentacles that come out of the ground in the hills. A wave runs along their
//! segments; only the red joints can be hurt.

use gng_rom::{sprite::Bounds, Rom};

/// Sprite table and length of each kind of segment.
type Segment = (u32, i32);

const ROOT: Segment = (0x3_A746, 9);
const THICK_NECK: Segment = (0x3_A732, 8);
const THICK_JOINT: Segment = (0x3_A73C, 8);
const THICK: Segment = (0x3_A728, 10);
const TAPER: Segment = (0x3_A71E, 9);
const THIN: Segment = (0x3_A700, 9);
const NECK: Segment = (0x3_A70A, 7);
const JOINT: Segment = (0x3_A714, 7);
const BONE: Segment = (0x3_A6F6, 8);
const TIP: Segment = (0x3_A6EC, 8);

const SMALL: [Segment; 7] = [THIN, NECK, JOINT, NECK, THIN, BONE, TIP];
const BIG: [Segment; 19] = [
    ROOT,
    THICK_NECK,
    THICK_JOINT,
    THICK_NECK,
    THICK,
    THICK,
    THICK,
    THICK_NECK,
    THICK_JOINT,
    THICK_NECK,
    THICK,
    TAPER,
    THIN,
    NECK,
    JOINT,
    NECK,
    THIN,
    BONE,
    TIP,
];
/// Segments between joints, and position of the first one.
const JOINT_GAP: usize = 6;
const FIRST_JOINT: usize = 2;
const JOINT_HEALTH: u8 = 3;

/// The ground opens for this long before the tip comes out.
const OPENING: u32 = 28;
/// Frames that the mound of earth stays.
const MOUND: u32 = 190;
/// Most it bends to each side, in degrees.
const BEND: f64 = 80.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tentacle {
    big: bool,
    /// Segments left; the tip side is lost when a joint breaks.
    length: usize,
    joints: [u8; 3],
}

/// Where a segment is and how it looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    pub index: usize,
    pub x: i32,
    pub y: i32,
    pub table: u32,
    pub frame: u16,
    pub left: bool,
}

impl Tentacle {
    pub fn new(big: bool) -> Self {
        Self {
            big,
            length: if big { BIG.len() } else { SMALL.len() },
            joints: [JOINT_HEALTH; 3],
        }
    }

    fn segments(&self) -> &'static [Segment] {
        if self.big {
            &BIG
        } else {
            &SMALL
        }
    }

    /// Frame in which it starts going back into the ground.
    fn leaves_at(&self) -> u32 {
        if self.big {
            420
        } else {
            310
        }
    }

    /// Segments out of the ground. It takes 9 frames for every two.
    fn visible(&self, time: u32) -> usize {
        let out = time.saturating_sub(OPENING) * 2 / 9;
        let back = time.saturating_sub(self.leaves_at()) * 2 / 9;
        (out as usize)
            .min(self.length)
            .saturating_sub(back as usize)
    }

    pub fn gone(&self, time: u32) -> bool {
        time > self.leaves_at() && self.visible(time) == 0
    }

    pub fn mound_frame(time: u32) -> Option<u16> {
        (time < MOUND).then_some((time / 7).min(3) as u16)
    }

    /// Segments out of the ground, from the root, given the opening's position.
    pub fn placed(&self, time: u32, (x, y): (i32, i32)) -> impl Iterator<Item = Placed> {
        let segments = self.segments();
        let first = self.length - self.visible(time);
        // Degrees per frame and between segments.
        let (speed, lag) = if self.big { (1.0, 13.0) } else { (1.5, 26.0) };
        let (mut x, mut y) = (x, y + 5);
        (first..self.length).map(move |index| {
            let (table, size) = segments[index];
            let phase = f64::from(time) * speed + index as f64 * lag;
            // There are pictures for every 22.5 degrees.
            let step = (BEND * phase.to_radians().sin() / 22.5).round();
            let angle = (step * 22.5).to_radians();
            let placed = Placed {
                index,
                x,
                y,
                table,
                frame: step.abs() as u16,
                left: step < 0.0,
            };
            x += (f64::from(size) * angle.sin()).round() as i32;
            y += (f64::from(size) * angle.cos()).round() as i32;
            placed
        })
    }

    fn joint(index: usize) -> Option<usize> {
        let from = index.checked_sub(FIRST_JOINT)?;
        from.is_multiple_of(JOINT_GAP).then_some(from / JOINT_GAP)
    }

    pub fn harm(rom: &Rom, segment: &Placed) -> Bounds {
        rom.contact_boxes(Self::boxes(segment)).arthur
    }

    pub fn target(rom: &Rom, segment: &Placed) -> Bounds {
        rom.contact_boxes(Self::boxes(segment)).weapon
    }

    fn boxes(segment: &Placed) -> u32 {
        7 - u32::from(Self::joint(segment.index).is_some())
    }

    /// Hits a segment. Returns the number of the first segment lost, if any.
    pub fn damage(&mut self, index: usize, power: u8) -> Option<usize> {
        let health = &mut self.joints[Self::joint(index)?];
        *health = health.saturating_sub(power);
        if *health > 0 {
            return None;
        }
        self.length = index;
        Some(index)
    }

    /// Without its first joint nothing is left.
    pub fn dead(&self) -> bool {
        self.length <= FIRST_JOINT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_comes_out_sways_and_goes_back() {
        for big in [false, true] {
            let t = Tentacle::new(big);
            assert_eq!(t.placed(20, (0, 0)).count(), 0);
            assert_eq!(t.placed(150, (0, 0)).count(), t.length);
            assert!(!t.gone(20) && !t.gone(300) && t.gone(600));
            // Every segment follows the previous one.
            let all: Vec<_> = t.placed(200, (100, 50)).collect();
            assert_eq!((all[0].x, all[0].y), (100, 55));
            for pair in all.windows(2) {
                let (dx, dy) = (pair[1].x - pair[0].x, pair[1].y - pair[0].y);
                assert!((36..=121).contains(&(dx * dx + dy * dy)), "{dx},{dy}");
                assert!(pair[0].frame <= 4);
            }
        }
    }

    #[test]
    fn only_joints_break_and_the_tip_side_is_lost() {
        let mut t = Tentacle::new(true);
        assert_eq!(t.damage(5, 9), None);
        assert_eq!((t.damage(8, 1), t.damage(8, 1)), (None, None));
        assert_eq!(t.damage(8, 1), Some(8));
        assert!(!t.dead());
        assert_eq!(t.placed(200, (0, 0)).count(), 8);
        assert_eq!(t.damage(2, 3), Some(2));
        assert!(t.dead());
    }
}
