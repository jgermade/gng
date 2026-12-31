//! The pots that some enemies carry. Nothing in them is by chance: the game counts the enemies
//! that could carry one, and the pots, during the whole game.

use crate::{Rng, Weapon};

/// One of so many enemies carries a pot, if there is no other around.
const CARRIER: u32 = 4;
/// One of so many pots has a weapon, and one of so many the large figure.
const WEAPON: u32 = 3;
const KNIGHT: u32 = 10;
/// Pots before the first extra life. After each one, so many more are needed.
const LIFE: u32 = 32;

/// Of 16 pots after a long count, those that would have points instead of an extra life. The
/// original forgets them at once, and always leaves the extra life.
const FORTUNE: u32 = 11;

/// So that the counts fit when the game is saved.
const LONGEST: u32 = 63 * LIFE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prize {
    /// A figure of Arthur, worth points.
    Statue,
    /// The same with his armor, worth more.
    Knight,
    /// Many points, that the original never gives.
    Fortune,
    /// An extra life.
    Life,
    Weapon,
}

impl Prize {
    /// Points it gives.
    pub fn points(self) -> u32 {
        match self {
            Self::Statue => 200,
            Self::Knight => 500,
            Self::Fortune => 10_000,
            Self::Life | Self::Weapon => 0,
        }
    }

    /// First of the two pictures of a prize that is not a weapon, which change with the stage.
    pub fn look(self, level: usize) -> u16 {
        let stage = 19 + 4 * level.min(6) as u16;
        match self {
            Self::Statue | Self::Weapon => stage,
            Self::Knight => stage + 2,
            Self::Fortune => 47,
            Self::Life => 49,
        }
    }

    /// First of the two pictures of what it gave.
    pub fn sum(self) -> u16 {
        match self {
            Self::Statue | Self::Weapon => 51,
            Self::Knight => 53,
            Self::Fortune => 55,
            Self::Life => 57,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Pots {
    /// A pot, or what was in it, is still around.
    pub busy: bool,
    /// Several pots can be around here.
    pub many: bool,
    /// Prizes that the original forgets are given.
    pub fixed: bool,
    /// The last weapon that was found: the next one is another.
    pub last: Weapon,
    carrier: u32,
    weapon: u32,
    knight: u32,
    life: u32,
    lives: u32,
}

impl Pots {
    pub fn new() -> Self {
        Self {
            busy: false,
            many: false,
            fixed: false,
            last: Weapon::Lance,
            carrier: CARRIER,
            weapon: WEAPON,
            knight: KNIGHT,
            life: LIFE,
            lives: LIFE,
        }
    }

    /// The counts, to save the game.
    pub fn to_word(&self) -> u32 {
        self.carrier
            | self.weapon << 3
            | self.knight << 5
            | (self.last as u32) << 9
            | self.life << 12
            | (self.lives / LIFE) << 23
    }

    /// The same counts again, or those of a new game if there are none.
    pub fn from_word(word: u32) -> Self {
        let part = |at: u32, bits: u32| word >> at & ((1 << bits) - 1);
        let new = Self::new();
        if part(0, 3) == 0 || part(3, 2) == 0 || part(5, 4) == 0 || part(12, 11) == 0 {
            return new;
        }
        Self {
            carrier: part(0, 3),
            weapon: part(3, 2),
            knight: part(5, 4),
            last: Weapon::ALL
                .get(part(9, 3) as usize)
                .copied()
                .unwrap_or(new.last),
            life: part(12, 11),
            lives: (word >> 23).max(1) * LIFE,
            ..new
        }
    }

    /// Called for each enemy that could carry a pot. Returns what is in the one that it carries.
    pub fn next(&mut self, rng: &mut Rng) -> Option<Prize> {
        if self.busy && !self.many {
            return None;
        }
        self.carrier -= 1;
        if self.carrier > 0 {
            return None;
        }
        self.carrier = CARRIER;
        self.busy = true;
        // The counts that come after the one that ends do not go on.
        self.life -= 1;
        if self.life == 0 {
            self.lives = (self.lives + LIFE).min(LONGEST);
            self.life = self.lives;
            return Some(if self.fixed && rng.below(16) < FORTUNE {
                Prize::Fortune
            } else {
                Prize::Life
            });
        }
        self.knight -= 1;
        if self.knight == 0 {
            self.knight = KNIGHT;
            return Some(Prize::Knight);
        }
        self.weapon -= 1;
        if self.weapon == 0 {
            self.weapon = WEAPON;
            return Some(Prize::Weapon);
        }
        Some(Prize::Statue)
    }

    /// The weapon at a place of a list, or the first one after it that is not the last found.
    pub fn draw(&mut self, list: &[Weapon; 16], place: usize) -> Weapon {
        let from_there = list.iter().cycle().skip(place).take(list.len());
        let other = from_there.copied().find(|w| *w != self.last);
        self.last = other.unwrap_or(self.last);
        self.last
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is in the pots, if each one disappears before the next enemy comes.
    fn prizes(pots: &mut Pots, enemies: u32) -> Vec<Option<Prize>> {
        let mut rng = Rng::new(1);
        (0..enemies)
            .map(|_| {
                pots.busy = false;
                pots.next(&mut rng)
            })
            .collect()
    }

    #[test]
    fn one_of_four_enemies_carries_a_pot() {
        let all = prizes(&mut Pots::new(), 12);
        let carriers: Vec<_> = (1..).zip(&all).filter(|(_, p)| p.is_some()).collect();
        assert_eq!(
            carriers.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
            [4, 8, 12]
        );
    }

    #[test]
    fn enemies_do_not_count_while_a_pot_is_around() {
        let (mut pots, mut rng) = (Pots::new(), Rng::new(1));
        assert!((0..4).any(|_| pots.next(&mut rng).is_some()));
        assert!((0..40).all(|_| pots.next(&mut rng).is_none()));
        pots.many = true;
        assert_eq!(
            (0..40).filter(|_| pots.next(&mut rng).is_some()).count(),
            10
        );
    }

    #[test]
    fn prizes_follow_a_count() {
        use Prize::{Knight, Life, Statue, Weapon};
        let all: Vec<_> = prizes(&mut Pots::new(), 4 * 100)
            .into_iter()
            .flatten()
            .collect();
        assert_eq!(
            all[..12],
            [
                Statue, Statue, Weapon, Statue, Statue, Weapon, Statue, Statue, Weapon, Knight,
                Statue, Statue
            ]
        );
        let lives: Vec<_> = (1..)
            .zip(&all)
            .filter(|(_, p)| **p == Life)
            .map(|(i, _)| i)
            .collect();
        assert_eq!(lives, [32, 96]);
    }

    #[test]
    fn counts_go_on_after_saving() {
        let mut pots = Pots::new();
        pots.last = Weapon::Disc;
        for _ in 0..1000 {
            let mut other = Pots::from_word(pots.to_word());
            assert_eq!(other.last, pots.last);
            assert_eq!(prizes(&mut other, 9), prizes(&mut pots, 9));
        }
        assert_eq!(Pots::from_word(0).to_word(), Pots::new().to_word());
    }

    #[test]
    fn the_same_weapon_does_not_come_twice() {
        let mut list = [Weapon::Dagger; 16];
        list[3] = Weapon::Axe;
        let mut pots = Pots::new();
        assert_eq!(pots.draw(&list, 15), Weapon::Dagger);
        assert_eq!(pots.draw(&list, 15), Weapon::Axe);
        assert_eq!(pots.draw(&list, 3), Weapon::Dagger);
    }

    /// Of the prizes after a long count, how many are points.
    fn fortunes(fixed: bool) -> (usize, usize) {
        let mut pots = Pots::new();
        let mut all = Vec::new();
        for seed in 1..200 {
            (pots.life, pots.carrier, pots.busy, pots.fixed) = (1, 1, false, fixed);
            all.extend(pots.next(&mut Rng::new(seed * 7919)));
        }
        let count = |prize| all.iter().filter(|p| **p == prize).count();
        (count(Prize::Fortune), count(Prize::Life))
    }

    #[test]
    fn the_original_forgets_a_prize() {
        assert_eq!(fortunes(false), (0, 199));
        let (points, lives) = fortunes(true);
        assert_eq!(points + lives, 199);
        assert!(points > lives && lives > 30, "{points} and {lives}");
    }
}
