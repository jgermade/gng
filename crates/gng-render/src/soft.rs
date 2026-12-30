//! Soft edges, with the method of nativemd: each element of the picture (a layer of tiles, a
//! sprite, the text) is drawn three times larger with its corners rounded, and that is averaged
//! back to its size. Outlines and contours lose their steps, and nothing gets blurred, because
//! only shapes of the same element count.
//!
//! A pixel is a color and, in its high byte, its element. Zero is empty.

/// What is done with the outlines.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Edges {
    /// As they are.
    #[default]
    Hard,
    Soft,
    /// Soft, but mixing the light of the colors and not their numbers. Mixed numbers give tones
    /// that are too dark, which is seen around everything bright.
    Bright,
}

/// The corners of a pixel become those of its neighbors where they make a diagonal (Scale3x).
/// `n` is the neighborhood, row by row. A corner is only one if the pixel of the diagonal is
/// another one, so that crossings stay square.
fn enlarge(n: &[u32; 9]) -> [u32; 9] {
    let [a, b, c, d, e, f, g, h, i] = *n;
    let mut out = [e; 9];
    if b == h || d == f {
        return out;
    }
    let (up_left, up_right) = (d == b && e != a, b == f && e != c);
    let (down_left, down_right) = (d == h && e != g, h == f && e != i);
    let mut set = |at: usize, when: bool, color| {
        if when {
            out[at] = color;
        }
    };
    set(0, up_left, d);
    set(1, up_left && e != c || up_right && e != a, b);
    set(2, up_right, f);
    set(3, up_left && e != g || down_left && e != a, d);
    set(5, up_right && e != i || down_right && e != c, f);
    set(6, down_left, d);
    set(7, down_left && e != i || down_right && e != g, h);
    set(8, down_right, f);
    out
}

/// A pixel with another color of the same element on three or four of its sides, as a highlight,
/// is rounded towards that color. Its outline stays.
fn round_detail(n: &[u32; 9], out: &mut [u32; 9]) {
    let e = n[4];
    // Clockwise from the top.
    let sides = [n[1], n[5], n[7], n[3]];
    for color in [sides[0], sides[1]] {
        let detail = e != 0 && color != 0 && color >> 24 == e >> 24 && color != e;
        if detail && sides.iter().filter(|s| **s == color).count() >= 3 {
            for (i, corner) in [2, 8, 6, 0].into_iter().enumerate() {
                if sides[i] == color && sides[(i + 1) % 4] == color {
                    out[corner] = color;
                }
            }
            return;
        }
    }
}

/// Working space, kept from one frame to the next one.
#[derive(Default)]
pub(crate) struct Softener {
    /// For each pixel, one bit for each layer that has a different one at a side.
    marks: Vec<u8>,
    /// Pixels of each layer where a long step of an outline passes: the color, and in the high
    /// byte how much of the pixel it covers, of 255. Others are zero.
    steps: Vec<Vec<u32>>,
}

struct Plane<'a> {
    pixels: &'a [u32],
    width: usize,
    height: usize,
}

impl Plane<'_> {
    /// The pixels around one. Those out of the picture are like it.
    fn around(&self, at: usize) -> [u32; 9] {
        let (w, x) = (self.width, at % self.width);
        if x > 0 && x + 1 < w && at >= w && at + w < self.pixels.len() {
            let row = |from: usize| -> &[u32; 3] {
                self.pixels[from - 1..].first_chunk().expect("it is inside")
            };
            let ([a, b, c], [d, e, f], [g, h, i]) = (row(at - w), row(at), row(at + w));
            return [*a, *b, *c, *d, *e, *f, *g, *h, *i];
        }
        let y = at / w;
        std::array::from_fn(|i| {
            let (x, y) = (x + i % 3, y + i / 3);
            let inside = (1..=w).contains(&x) && (1..=self.height).contains(&y);
            self.pixels[if inside { (y - 1) * w + x - 1 } else { at }]
        })
    }

    /// Position of the pixel that is `along` a run and `across` it.
    fn at(&self, flat: bool, along: i32, across: i32) -> Option<usize> {
        let (x, y) = if flat {
            (along, across)
        } else {
            (across, along)
        };
        let inside = (0..self.width as i32).contains(&x) && (0..self.height as i32).contains(&y);
        inside.then(|| y as usize * self.width + x as usize)
    }

    /// The element whose outline passes between a pixel and the empty one at `side` of it.
    fn outline(&self, flat: bool, along: i32, across: i32, side: i32) -> Option<u32> {
        let inner = self.pixels[self.at(flat, along, across)?];
        let outer = self.pixels[self.at(flat, along, across + side)?];
        (inner != 0 && outer == 0).then_some(inner >> 24)
    }

    /// Marks the pixels that have a different one at a side.
    fn mark_edges(&self, bit: u8, marks: &mut [u8]) {
        for (row, marks) in self
            .pixels
            .chunks_exact(self.width)
            .zip(marks.chunks_exact_mut(self.width))
        {
            for x in 1..row.len() {
                let edge = if row[x] == row[x - 1] { 0 } else { bit };
                marks[x] |= edge;
                marks[x - 1] |= edge;
            }
        }
        for at in self.width..self.pixels.len() {
            if self.pixels[at] != self.pixels[at - self.width] {
                marks[at] |= bit;
                marks[at - self.width] |= bit;
            }
        }
    }

    /// An outline that is not at 45 degrees has steps of several pixels. A line through the
    /// middle of both ends of each one says how much of its pixels is covered.
    fn find_steps(&self, bit: u8, marks: &[u8], steps: &mut [u32]) {
        for (at, _) in marks.iter().enumerate().filter(|m| m.1 & bit != 0) {
            if self.pixels[at] == 0 {
                continue;
            }
            let (x, y) = ((at % self.width) as i32, (at / self.width) as i32);
            for flat in [true, false] {
                let (along, across) = if flat { (x, y) } else { (y, x) };
                for side in [-1, 1] {
                    let element = self.outline(flat, along, across, side);
                    if element.is_some() && self.outline(flat, along - 1, across, side) != element {
                        self.cover_step((flat, across, side), along, element, steps);
                    }
                }
            }
        }
    }

    /// A step that begins at `from`: whether it is flat, its line, and the side of the outline.
    fn cover_step(
        &self,
        (flat, across, side): (bool, i32, i32),
        from: i32,
        element: Option<u32>,
        steps: &mut [u32],
    ) {
        let mut end = from + 1;
        while self.outline(flat, end, across, side) == element {
            end += 1;
        }
        let length = end - from;
        // Whether the outline goes on outwards, inwards, or does not, past an end.
        let goes = |along| {
            if self.outline(flat, along, across + side, side) == element {
                1
            } else if self.outline(flat, along, across - side, side) == element {
                -1
            } else {
                0
            }
        };
        if length < 2 {
            return;
        }
        let before = goes(from - 1);
        if before == 0 || before != -goes(end) {
            return;
        }
        for i in 0..length {
            // Of 255, from half a pixel at one end to minus half at the other one.
            let grows = before * 255 * (length - 2 * i - 1) / (2 * length);
            let (Some(inner), Some(outer)) = (
                self.at(flat, from + i, across),
                self.at(flat, from + i, across + side),
            ) else {
                continue;
            };
            let color = self.pixels[inner] & 0xFF_FFFF;
            if grows < 0 {
                let part = (255 + grows) as u32;
                if steps[inner] == 0 || part < steps[inner] >> 24 {
                    steps[inner] = part << 24 | color;
                }
            } else if grows > 0 && grows as u32 > steps[outer] >> 24 {
                steps[outer] = (grows as u32) << 24 | color;
            }
        }
    }
}

impl Softener {
    /// Puts the layers together, the last one in front.
    pub fn compose(&mut self, layers: &[Vec<u32>], width: usize, bright: bool, out: &mut [u8]) {
        // Each one with its own code: this is done for every pixel of every outline.
        if bright {
            self.mix(layers, width, out, blend_light, average_light);
        } else {
            self.mix(layers, width, out, blend, average);
        }
    }

    fn mix(
        &mut self,
        layers: &[Vec<u32>],
        width: usize,
        out: &mut [u8],
        blend: impl Fn(u32, u32) -> u32,
        average: impl Fn(&[u32; 9]) -> [u8; 4],
    ) {
        let planes: Vec<_> = layers
            .iter()
            .filter(|l| l.iter().any(|p| *p != 0))
            .map(|pixels| Plane {
                pixels,
                width,
                height: pixels.len() / width,
            })
            .collect();
        debug_assert!(planes.len() <= 8, "there is a bit for each layer");
        self.marks.clear();
        self.marks.resize(out.len() / 4, 0);
        self.steps
            .resize_with(planes.len().max(self.steps.len()), Vec::new);
        for (i, plane) in planes.iter().enumerate() {
            plane.mark_edges(1 << i, &mut self.marks);
            self.steps[i].clear();
            self.steps[i].resize(plane.pixels.len(), 0);
            plane.find_steps(1 << i, &self.marks, &mut self.steps[i]);
        }
        for (at, out) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let marks = self.marks[at];
            // Below the first one that covers everything nothing is seen.
            let base = (0..planes.len())
                .rev()
                .find(|i| marks >> i & 1 == 0 && planes[*i].pixels[at] != 0);
            let (first, color) = base.map_or((0, 0), |i| (i + 1, planes[i].pixels[at]));
            let seen = marks >> first;
            if seen == 0 {
                let [_, r, g, b] = color.to_be_bytes();
                *out = [r, g, b, 0xFF];
                continue;
            }
            let mut parts = [color; 9];
            for i in (first..planes.len()).filter(|i| marks >> i & 1 != 0) {
                let step = self.steps[i][at];
                if step != 0 {
                    for below in &mut parts {
                        *below = blend(step, *below);
                    }
                    continue;
                }
                let around = planes[i].around(at);
                let mut large = enlarge(&around);
                round_detail(&around, &mut large);
                for (below, color) in parts.iter_mut().zip(large) {
                    if color != 0 {
                        *below = color;
                    }
                }
            }
            *out = average(&parts);
        }
    }
}

/// A color over another one, as much as its high byte says.
fn blend(over: u32, below: u32) -> u32 {
    let part = over >> 24;
    [16, 8, 0].into_iter().fold(0, |color, shift| {
        let (a, b) = (over >> shift & 0xFF, below >> shift & 0xFF);
        color | ((a * part + b * (255 - part)) / 255) << shift
    })
}

/// The light of a color is near the square of its number.
fn root(light: u32) -> u32 {
    (light as f32).sqrt() as u32
}

/// As `blend`, with the light.
fn blend_light(over: u32, below: u32) -> u32 {
    let part = over >> 24;
    [16, 8, 0].into_iter().fold(0, |color, shift| {
        let (a, b) = (over >> shift & 0xFF, below >> shift & 0xFF);
        color | root((a * a * part + b * b * (255 - part)) / 255) << shift
    })
}

/// As `average`, with the light.
fn average_light(parts: &[u32; 9]) -> [u8; 4] {
    if parts.iter().all(|p| *p == parts[0]) {
        let [_, r, g, b] = parts[0].to_be_bytes();
        return [r, g, b, 0xFF];
    }
    let [red, green, blue] = [16, 8, 0].map(|shift| {
        let light = |p: &u32| (p >> shift & 0xFF).pow(2);
        root(parts.iter().map(light).sum::<u32>() / 9) as u8
    });
    [red, green, blue, 0xFF]
}

fn average(parts: &[u32; 9]) -> [u8; 4] {
    // Two channels at once: the sum of nine needs twelve bits.
    let (red_blue, green) = parts.iter().fold((0, 0), |(rb, g), p| {
        (rb + (p & 0xFF_00FF), g + (p >> 8 & 0xFF))
    });
    let [red, blue] = [red_blue >> 16, red_blue & 0xFFFF].map(|sum| (sum / 9) as u8);
    [red, (green / 9) as u8, blue, 0xFF]
}

#[cfg(test)]
mod tests {
    use super::*;

    const INK: u32 = 0x01FF_FFFF;

    /// Red channel of a picture of one layer.
    fn soft(rows: &[&str]) -> Vec<Vec<u8>> {
        draw(rows, false)
    }

    fn draw(rows: &[&str], bright: bool) -> Vec<Vec<u8>> {
        let pixels = |c| match c {
            '#' => INK,
            // Another color of the same element, and the same color of another one.
            'o' => 0x0164_0000,
            '2' => 0x02FF_FFFF,
            _ => 0,
        };
        let layer: Vec<u32> = rows.iter().flat_map(|r| r.chars().map(pixels)).collect();
        let mut out = vec![0; layer.len() * 4];
        Softener::default().compose(&[layer], rows[0].len(), bright, &mut out);
        let reds: Vec<_> = out.iter().step_by(4).copied().collect();
        reds.chunks(rows[0].len()).map(<[u8]>::to_vec).collect()
    }

    #[test]
    fn straight_shapes_do_not_change() {
        assert_eq!(
            soft(&["....", "####", "####"]),
            [[0; 4], [255; 4], [255; 4]]
        );
    }

    #[test]
    fn a_diagonal_gets_half_tones() {
        let out = soft(&["#....", "##...", "###..", "####.", "#####"]);
        assert_eq!((out[3][0], out[0][4]), (255, 0));
        assert!((1..255).contains(&out[2][3]), "{out:?}");
    }

    #[test]
    fn bright_edges_only_change_the_half_tones() {
        let rows = [
            "............",
            "........####",
            "....##oo####",
            "############",
            "##..########",
        ];
        let (dark, light) = (draw(&rows, false), draw(&rows, true));
        let mut brighter = 0;
        for (dark, light) in dark.iter().flatten().zip(light.iter().flatten()) {
            if matches!(dark, 0 | 100 | 255) {
                assert_eq!(dark, light);
            } else {
                assert!(light > dark, "{light} instead of {dark}");
                brighter += 1;
            }
        }
        assert!(brighter > 5);
    }

    #[test]
    fn a_long_step_becomes_a_slope() {
        let out = soft(&[
            "............",
            "........####",
            "....########",
            "############",
        ]);
        let slope = &out[1][4..8];
        assert!(
            slope.is_sorted() && slope[0] == 0 && slope[3] > 60,
            "{out:?}"
        );
        let slope = &out[2][4..8];
        assert!(
            slope.is_sorted() && slope[0] < 200 && slope[3] == 255,
            "{out:?}"
        );
    }

    #[test]
    fn a_highlight_gets_smaller_but_stays() {
        let out = soft(&["ooo", "o#o", "ooo"]);
        assert_eq!(out[0], [100; 3]);
        assert!((150..200).contains(&out[1][1]), "{out:?}");
    }

    #[test]
    fn elements_do_not_mix() {
        // It would be a diagonal if both were the same.
        let out = soft(&["2##", "22#", "222"]);
        assert_eq!(out, [[255; 3]; 3]);
    }
}
