// SPDX-License-Identifier: AGPL-3.0-or-later
//! Frosted glass: what is behind it is only soft light, but the light keeps its colours.
//!
//! In this order: a wide Gauss, more saturation, a tint. Everything is worked out on a small copy, with
//! fractions, and only rounded at the very end, with a grain finer than one step of a colour. So neither
//! squares nor bands show, however little there is to see.

use super::surface::{Rect, Surface};

/// What the glass does with the light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// How far it is spread: one sigma, in pixels.
    pub spread: f32,
    /// 1 leaves the colours alone, 0 is grey.
    pub saturate: f32,
    /// Its own colour, and how much of that there is.
    pub tint: u32,
    pub cover: f32,
    /// How much more of it there is where the light is far from it, so that text can be read on any picture.
    pub calm: f32,
}

/// Red, green, blue and opacity, as light: with fractions, from 0 to 255.
type Light = [f32; 4];

/// The order in which a pixel is rounded up, on a square of 8 by 8. Neighbours are far apart in it.
fn grain(x: usize, y: usize) -> u32 {
    let (mut v, a) = (0, (x ^ y) as u32);
    for bit in 0..3 {
        v = v << 2 | (a >> bit & 1) << 1 | (y as u32 >> bit & 1);
    }
    v
}

impl Surface {
    /// What a part of this picture is behind frosted glass. The light from around the part counts too.
    pub fn frosted(&self, part: Rect, look: &Look) -> Surface {
        let mut out = Surface::new(part.w.max(0), part.h.max(0));
        let spread = look.spread.max(1.0);
        let around = (spread * 3.0).ceil() as i32;
        let from = Rect::new(
            part.x - around,
            part.y - around,
            part.w + 2 * around,
            part.h + 2 * around,
        )
        .clip(&self.bounds());
        if part.empty() || from.empty() {
            return out;
        }
        // So small that the spread is still six pixels wide: that is smooth enough to be drawn with straight
        // lines between them.
        let n = ((spread / 6.0) as i32).max(1);
        let (w, h) = ((from.w + n - 1) / n, (from.h + n - 1) / n);
        let small = self.averaged(from, n, w, h);
        let small = gauss(&small, w as usize, h as usize, spread / n as f32);
        let small: Vec<Light> = small.into_iter().map(|p| tinted(p, look)).collect();

        // Large again. Counted in 65536ths, from one pixel to the next by adding.
        let one = |p: Light| p.map(|v| (v * 65536.0) as i32);
        let place = |i: i32, most: i32| {
            // In which gap of the small picture it falls, and how far into that.
            let at = (2 * i + 1 - n) as f32 / (2 * n) as f32;
            let at = at.clamp(0.0, (most - 1) as f32);
            let a = (at as i32).min((most - 2).max(0));
            (a as usize, at - a as f32)
        };
        let xs: Vec<_> = (0..part.w)
            .map(|x| {
                let (a, t) = place(part.x + x - from.x, w);
                (a, (t * 256.0) as i32)
            })
            .collect();
        let sw = w as usize;
        let wide = part.w as usize;
        shared(&mut out.px, wide, |first, px| {
            let mut line = vec![[0i32; 4]; sw + 1];
            for (y, out) in px.chunks_exact_mut(wide).enumerate() {
                let y = first + y;
                let (a, t) = place(part.y + y as i32 - from.y, h);
                let b = (a + 1).min(h as usize - 1);
                for (x, l) in line[..sw].iter_mut().enumerate() {
                    let (p, q) = (small[a * sw + x], small[b * sw + x]);
                    *l = one([0, 1, 2, 3].map(|c| p[c] + (q[c] - p[c]) * t));
                }
                line[sw] = line[sw - 1];
                let grains: [i32; 8] =
                    std::array::from_fn(|x| (grain(x, y & 7) * 1024 + 512) as i32);
                for (x, (o, &(a, t))) in out.iter_mut().zip(&xs).enumerate() {
                    let (p, q, g) = (&line[a], &line[a + 1], grains[x & 7]);
                    // At most 255.x · 65536 and a grain: that fits.
                    let c = |i: usize| {
                        let v = p[i] + ((q[i] - p[i]) >> 8) * t + g;
                        (v >> 16).clamp(0, 255) as u32
                    };
                    *o = c(3) << 24 | c(0) << 16 | c(1) << 8 | c(2);
                }
            }
        });
        out
    }

    /// Squares of `n` by `n` pixels, each as one, and nothing rounded.
    fn averaged(&self, from: Rect, n: i32, w: i32, h: i32) -> Vec<Light> {
        let mut out = vec![[0.0; 4]; (w * h) as usize];
        shared(&mut out, w as usize, |first, cells| {
            let mut sums = vec![[0u32; 4]; w as usize];
            for (y, out) in cells.chunks_exact_mut(w as usize).enumerate() {
                let y = (first + y) as i32;
                sums.fill([0; 4]);
                let rows = n.min(from.h - y * n);
                for j in y * n..y * n + rows {
                    let i = ((from.y + j) * self.w + from.x) as usize;
                    let line = &self.px[i..i + from.w as usize];
                    for (sum, cell) in sums.iter_mut().zip(line.chunks(n as usize)) {
                        // Two colours at a time, each with room for 256 pixels.
                        for some in cell.chunks(256) {
                            let (mut rb, mut ag) = (0u32, 0u32);
                            for p in some {
                                rb += p & 0xff_00ff;
                                ag += p >> 8 & 0xff_00ff;
                            }
                            sum[0] += rb >> 16;
                            sum[1] += ag & 0xffff;
                            sum[2] += rb & 0xffff;
                            sum[3] += ag >> 16;
                        }
                    }
                }
                for (x, (out, sum)) in out.iter_mut().zip(&sums).enumerate() {
                    let wide = n.min(from.w - x as i32 * n);
                    let all = (wide * rows) as f32;
                    *out = sum.map(|v| v as f32 / all);
                }
            }
        });
        out
    }
}

/// Rows of `wide`, shared among the cores of the processor. `work` is told which row is the first of its part.
/// It is done once, as something opens, and a finger is waiting for it.
fn shared<T: Send>(all: &mut [T], wide: usize, work: impl Fn(usize, &mut [T]) + Sync) {
    let rows = all.len() / wide.max(1);
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    let each = rows.div_ceil(cores).max(24);
    if each >= rows {
        return work(0, all);
    }
    std::thread::scope(|s| {
        for (i, part) in all.chunks_mut(each * wide).enumerate() {
            let work = &work;
            s.spawn(move || work(i * each, part));
        }
    });
}

/// Every pixel mixed with those around it. Beyond the edge there is nothing, and nothing counts.
fn gauss(p: &[Light], w: usize, h: usize, sigma: f32) -> Vec<Light> {
    let far = (sigma * 3.0).ceil() as usize;
    let part: Vec<f32> = (0..=far)
        .map(|i| (-((i * i) as f32) / (2.0 * sigma * sigma)).exp())
        .collect();
    let along = |p: &[Light], n: usize, lines: usize, step: usize, next: usize| {
        let mut out = vec![[0.0; 4]; p.len()];
        for l in 0..lines {
            for i in 0..n {
                let (mut sum, mut all) = ([0.0f32; 4], 0.0);
                for j in i.saturating_sub(far)..(i + far + 1).min(n) {
                    let k = part[i.abs_diff(j)];
                    let q = &p[l * next + j * step];
                    for c in 0..4 {
                        sum[c] += q[c] * k;
                    }
                    all += k;
                }
                out[l * next + i * step] = sum.map(|v| v / all);
            }
        }
        out
    };
    let across = along(p, w, h, 1, w);
    along(&across, h, w, w, 1)
}

/// The colours apart from their grey, and the tint over them.
fn tinted(p: Light, look: &Look) -> Light {
    let grey = p[0] * 0.2126 + p[1] * 0.7152 + p[2] * 0.0722;
    let own = [look.tint >> 16, look.tint >> 8, look.tint].map(|c| (c & 255) as f32);
    // No colour is cut off at its end, or a ring would show where that begins: they all go less far instead,
    // and the nearer the end the less.
    let room = (0..3).fold(f32::MAX, |room, c| {
        let far = p[c] - grey;
        let most = if far > 0.0 { p[3] - grey } else { -grey };
        room.min(if far.abs() < 0.01 { 99.0 } else { most / far })
    });
    let more = look.saturate - 1.0;
    let left = (room - 1.0).max(0.0);
    let more = if more > 0.0 {
        more * left / (more.powi(3) + left.powi(3)).cbrt().max(0.001)
    } else {
        more
    };
    let own_grey = own[0] * 0.2126 + own[1] * 0.7152 + own[2] * 0.0722;
    let far = (grey - own_grey).abs() / 255.0;
    let cover = look.cover + (1.0 - look.cover) * look.calm * far * far;
    let mut out = p;
    for c in 0..3 {
        let v = grey + (p[c] - grey) * (1.0 + more);
        out[c] = v + (own[c] - v) * cover;
    }
    out[3] = p[3] + (255.0 - p[3]) * cover;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLEAR: Look = Look {
        spread: 24.0,
        saturate: 1.0,
        tint: 0,
        cover: 0.0,
        calm: 0.0,
    };
    fn of(w: i32, h: i32, f: impl Fn(i32, i32) -> u32) -> Surface {
        let mut s = Surface::new(w, h);
        for y in 0..h {
            for x in 0..w {
                s.px[(y * w + x) as usize] = 0xff00_0000 | f(x, y);
            }
        }
        s
    }
    /// The mean of 8 by 8 pixels, where the grain is gone.
    fn mean(s: &Surface, x: i32, y: i32) -> f32 {
        let mut sum = 0;
        for j in 0..8 {
            for i in 0..8 {
                sum += s.at(x + i, y + j) >> 8 & 255;
            }
        }
        sum as f32 / 64.0
    }

    #[test]
    fn one_colour_stays_that_colour() {
        let s = of(200, 130, |_, _| 0x4080c0);
        let f = s.frosted(s.bounds(), &CLEAR);
        assert_eq!((f.w, f.h), (200, 130));
        for p in &f.px {
            for at in [0, 8, 16, 24] {
                let d = (p >> at & 255) as i32 - (0xff4080c0u32 >> at & 255) as i32;
                assert!(d.abs() <= 1, "{p:x}");
            }
        }
    }

    #[test]
    fn an_edge_becomes_the_curve_of_a_gauss() {
        // Black beside white: after that, the light at a place is the integral of a bell.
        let s = of(480, 64, |x, _| if x < 240 { 0 } else { 0xffffff });
        let f = s.frosted(s.bounds(), &CLEAR);
        for (x, is) in [
            (240 - 48, 0.0228),
            (240 - 24, 0.1587),
            (240, 0.5),
            (240 + 24, 0.8413),
            (240 + 48, 0.9772),
        ] {
            let got = mean(&f, x - 4, 20) / 255.0;
            assert!((got - is).abs() < 0.012, "{x}: {got} not {is}");
        }
    }

    #[test]
    fn neither_squares_nor_bands() {
        // The worst there is: hardly any light, and a very slow change of it.
        let s = of(1024, 64, |x, _| {
            let v = 20 + (x / 256) as u32;
            v << 16 | v << 8 | v
        });
        let look = Look {
            tint: 0x101418,
            cover: 0.6,
            ..CLEAR
        };
        let f = s.frosted(s.bounds(), &look);
        let mut last = mean(&f, 0, 24);
        for x in 1..1016 {
            // Over eight pixels the grain is gone, and the light only grows, by less than a tenth of a step.
            let now = mean(&f, x, 24);
            assert!(now - last > -0.04 && now - last < 0.1, "{x}: {last} {now}");
            last = now;
        }
        assert!(last > mean(&f, 0, 24) + 0.9);
    }

    #[test]
    fn a_part_is_the_same_as_that_part_of_the_whole() {
        let s = of(300, 300, |x, y| {
            ((x * y) as u32).wrapping_mul(2654435761) >> 8
        });
        let all = s.frosted(s.bounds(), &CLEAR);
        let r = Rect::new(96, 120, 80, 64);
        let f = s.frosted(r, &CLEAR);
        for (x, y) in [(0, 0), (40, 30), (72, 56)] {
            let d = mean(&f, x, y) - mean(&all, r.x + x, r.y + y);
            assert!(d.abs() < 1.5, "{d}");
        }
        let none = s.frosted(Rect::new(10, 10, 0, 5), &CLEAR);
        assert!(none.px.iter().all(|p| *p == 0));
        assert_eq!(s.frosted(Rect::new(900, 10, 4, 4), &CLEAR).px, [0; 16]);
    }

    #[test]
    fn colours_get_stronger_and_grey_stays_grey() {
        let look = Look {
            saturate: 1.8,
            ..CLEAR
        };
        let f = |c: u32| of(64, 64, |_, _| c).frosted(Rect::new(0, 0, 64, 64), &look);
        let p = f(0x806050).at(20, 20);
        assert!(p >> 16 & 255 > 0x86 && p & 255 < 0x48, "{p:x}");
        let p = f(0x707070).at(20, 20);
        for at in [0, 8, 16] {
            assert!((p >> at & 255).abs_diff(0x70) <= 1, "{p:x}");
        }
    }

    #[test]
    fn the_brightest_colours_keep_their_hue() {
        let look = Look {
            saturate: 1.8,
            ..CLEAR
        };
        // From grey to a full colour the light changes evenly: nothing is cut off on the way.
        let at = |v: f32| tinted([128.0 - v, 128.0, 128.0 + v, 255.0], &look);
        let mut step = at(1.0)[2] - at(0.0)[2];
        for v in 1..126 {
            let now = at(v as f32 + 1.0)[2] - at(v as f32)[2];
            assert!((now - step).abs() < 0.1, "{v}: {step} {now}");
            step = now;
            assert!(at(v as f32).iter().all(|c| (0.0..=255.0).contains(c)));
        }
    }
}
