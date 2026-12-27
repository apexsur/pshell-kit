// SPDX-License-Identifier: AGPL-3.0-or-later
//! Metal: the page and the light on it, plates that lie on it, and the bright steel of whatever is on.
//!
//! One light, above and a little to the left, for everything. Each piece is drawn once, onto a layer that is
//! only moved afterwards, so its shading costs nothing while something scrolls.

use super::frost::Look;
use crate::draw::surface::{Rect, Surface, color, over, scale};
use crate::draw::theme::Theme;

/// Towards the light.
const LIGHT: (f32, f32) = (-0.42, -0.907);

/// A colour as metal: where the light hits it, itself, and its far end.
pub fn tint(c: u32) -> [u32; 3] {
    [mix(c, 0xffffff, 0.24), c, mix(c, 0x000000, 0.26)]
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = (t.clamp(0.0, 1.0) * 256.0) as u32;
    let lo = ((a & 0xff_00ff) * (256 - t) + (b & 0xff_00ff) * t) >> 8 & 0xff_00ff;
    let hi = ((a >> 8 & 0xff) * (256 - t) + (b >> 8 & 0xff) * t) & 0xff00;
    lo | hi
}

/// A colour between three: at the start, at `at`, and at the end.
fn along(c: &[u32; 3], at: f32, t: f32) -> u32 {
    if t < at {
        mix(c[0], c[1], t / at)
    } else {
        mix(c[1], c[2], (t - at) / (1.0 - at))
    }
}

/// The edge of a piece: how wide it is, how bright where it faces the light, and what the other side gets.
#[derive(Clone, Copy)]
pub struct Rim {
    pub width: f32,
    pub light: u32,
    pub lit: f32,
    pub shade: u32,
    pub dark: f32,
}
impl Rim {
    pub const NONE: Rim = Rim {
        width: 0.0,
        light: 0,
        lit: 0.0,
        shade: 0,
        dark: 0.0,
    };
}

impl Surface {
    /// A rounded shape whose face has a colour for each place, 0 to 1 across and down, with an edge that
    /// catches the light. Radii as in [`Surface::round_corners`].
    pub fn piece(&mut self, r: Rect, radii: [f32; 4], face: impl Fn(f32, f32) -> u32, rim: Rim) {
        if r.empty() {
            return;
        }
        let most = r.w.min(r.h) as f32 / 2.0;
        let radii = radii.map(|v| v.clamp(0.0, most));
        let clip = r.clip(&self.bounds());
        let (w, h) = (r.w as f32, r.h as f32);
        // Further in than this there is neither an edge nor a corner.
        let far = radii.iter().fold(rim.width + 1.0, |a, b| a.max(*b)).ceil() as i32;
        for y in clip.y..clip.y + clip.h {
            let py = (y - r.y) as f32 + 0.5;
            let deep = y - r.y > rim.width as i32 + 1 && r.y + r.h - y > rim.width as i32 + 2;
            for x in clip.x..clip.x + clip.w {
                let px = (x - r.x) as f32 + 0.5;
                let c = face(px / w, py / h);
                let i = (y * self.w + x) as usize;
                if deep && x - r.x >= far && r.x + r.w - x > far {
                    let d = &mut self.px[i];
                    *d = if c >> 24 == 255 { c } else { over(c, *d) };
                    continue;
                }
                // How far inside, and which way the edge there looks.
                let (left, up) = (px < w / 2.0, py < h / 2.0);
                let rad = radii[match (left, up) {
                    (true, true) => 0,
                    (false, true) => 1,
                    (false, false) => 2,
                    (true, false) => 3,
                }];
                let (ex, ey) = (px.min(w - px), py.min(h - py));
                let (sx, sy) = (if left { -1.0 } else { 1.0 }, if up { -1.0 } else { 1.0 });
                let (inside, nx, ny) = if ex < rad && ey < rad {
                    let (dx, dy) = (rad - ex, rad - ey);
                    let d = dx.hypot(dy).max(0.001);
                    (rad - d, sx * dx / d, sy * dy / d)
                } else if ex < ey {
                    (ex, sx, 0.0)
                } else {
                    (ey, 0.0, sy)
                };
                let cover = (inside + 0.5).clamp(0.0, 1.0);
                if cover <= 0.0 {
                    continue;
                }
                let mut c = c;
                let edge = (rim.width - inside + 0.5).clamp(0.0, 1.0);
                if edge > 0.0 {
                    let to = nx * LIGHT.0 + ny * LIGHT.1;
                    c = if to > 0.0 {
                        over(color(rim.light, rim.lit * to * edge), c)
                    } else {
                        over(color(rim.shade, rim.dark * -to * edge), c)
                    };
                }
                let d = &mut self.px[i];
                *d = over(scale(c, (cover * 256.0) as u32), *d);
            }
        }
    }
}

fn thin(k: f32) -> f32 {
    (k * 0.75).max(1.0)
}

/// The edge of a plate on this theme.
fn edge(t: &Theme, k: f32) -> Rim {
    if t.dark {
        Rim {
            width: thin(k),
            light: 0xffffff,
            lit: 0.24,
            shade: 0xffffff,
            dark: 0.07,
        }
    } else {
        Rim {
            width: thin(k),
            light: 0xffffff,
            lit: 1.0,
            shade: 0x33424f,
            dark: 0.20,
        }
    }
}

/// The page itself: light from above that fades into the colour of `surface` over the first `fade` pixels of
/// the picture; `r` is the part of it to draw. A fine pattern keeps the slow change from showing as bands.
pub fn page(s: &mut Surface, r: Rect, fade: i32, t: &Theme) {
    const D: [[u32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    let r = r.clip(&s.bounds());
    let below = fade.clamp(r.y, r.y + r.h);
    s.clear(
        Rect::new(r.x, below, r.w, r.y + r.h - below),
        0xff00_0000 | t.surface,
    );
    for y in r.y..below {
        // Quickly at first, and without a visible end.
        let left = 1.0 - (y as f32 + 0.5) / fade as f32;
        let k = left * left;
        // In 256ths of a step, so that the pattern has something to choose from.
        let [cr, cg, cb] = [16, 8, 0].map(|s| {
            let (p, q) = ((t.sky[0] >> s & 255) as f32, (t.surface >> s & 255) as f32);
            ((q + (p - q) * k) * 256.0) as u32
        });
        let line = D[(y & 3) as usize].map(|d| {
            let up = |v: u32| ((v + d * 16) >> 8).min(255);
            0xff00_0000 | up(cr) << 16 | up(cg) << 8 | up(cb)
        });
        let i = (y * s.w) as usize;
        for x in r.x..r.x + r.w {
            s.px[i + x as usize] = line[(x & 3) as usize];
        }
    }
}

/// A plate in one colour. Radii as in [`Surface::round_corners`], so that rows can join to one.
pub fn plate(s: &mut Surface, r: Rect, radii: [f32; 4], face: u32, t: &Theme, k: f32) {
    let face = 0xff00_0000 | face;
    s.piece(r, radii, |_, _| face, edge(t, k));
}

/// The same with rows of it above and below: the edges between them are left out.
pub fn row(
    s: &mut Surface,
    r: Rect,
    radius: f32,
    ends: (bool, bool),
    face: u32,
    t: &Theme,
    k: f32,
) {
    let more = radius.ceil() as i32 + thin(k).ceil() as i32 + 1;
    let (up, down) = (if ends.0 { 0 } else { more }, if ends.1 { 0 } else { more });
    let (a, b) = (
        if ends.0 { radius } else { 0.0 },
        if ends.1 { radius } else { 0.0 },
    );
    if (up, down) == (0, 0) || r.empty() {
        return plate(s, r, [radius; 4], face, t, k);
    }
    // Drawn taller than it is, and only the part between is kept.
    let mut p = Surface::new(r.w, r.h);
    plate(
        &mut p,
        Rect::new(0, -up, r.w, r.h + up + down),
        [a, a, b, b],
        face,
        t,
        k,
    );
    s.draw(&p, p.bounds(), r.x, r.y, 1.0);
}

/// Only the edge of a plate, around something already drawn.
pub fn frame(s: &mut Surface, r: Rect, radius: f32, t: &Theme, k: f32) {
    s.piece(r, [radius; 4], |_, _| 0, edge(t, k));
}

/// A see-through plate, for what lies on the wallpaper.
pub fn glass(s: &mut Surface, r: Rect, radii: [f32; 4], t: &Theme, k: f32) {
    let (face, rim) = if t.dark {
        (color(0x1a2026, 0.62), edge(t, k))
    } else {
        (color(0xf6f8fa, 0.72), edge(t, k))
    };
    s.piece(r, radii, |_, _| face, rim);
}

/// The kinds of frosted glass, from the one that hides most.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pane {
    /// A whole page of text lies on it: the app list, the PIN pad.
    Page,
    /// Only a few plates lie on it, which have a colour of their own: the quick settings, recent apps.
    Back,
    /// A bar or a card on a picture: the dock, the keyboard, a notification.
    Bar,
}

/// How the light looks behind it. `k` pixels are one dp.
pub fn look(pane: Pane, t: &Theme, k: f32) -> Look {
    let (dark, light) = match pane {
        Pane::Page => (0.60, 0.62),
        Pane::Back => (0.46, 0.50),
        Pane::Bar => (0.50, 0.52),
    };
    Look {
        spread: 28.0 * k,
        saturate: 1.8,
        tint: if t.dark { 0x12161b } else { 0xf7f9fb },
        cover: if t.dark { dark } else { light },
        calm: 0.42,
    }
}

/// A plate of frosted glass on a picture that is there already.
pub fn frosted(s: &mut Surface, r: Rect, radius: f32, t: &Theme, k: f32) {
    let seen = r.clip(&s.bounds());
    let mut back = s.frosted(seen, &look(Pane::Bar, t, k));
    if seen == r {
        back.cut_corners(back.bounds(), radius);
    }
    s.draw(&back, back.bounds(), seen.x, seen.y, 1.0);
    s.piece(r, [radius; 4], |_, _| 0, edge(t, k));
}

/// A see-through plate for what lies on a blurred picture: it only takes some of the dark away.
pub fn frost(s: &mut Surface, r: Rect, radii: [f32; 4], t: &Theme, k: f32) {
    let face = if t.dark {
        color(0xdeeaf6, 0.13)
    } else {
        color(0xffffff, 0.66)
    };
    s.piece(r, radii, |_, _| face, edge(t, k));
}

/// Something pressed into a plate: the groove of a slider, a switch that is off, a text field.
pub fn groove(s: &mut Surface, r: Rect, radius: f32, t: &Theme, k: f32) {
    let (face, rim) = if t.dark {
        (
            t.container_highest,
            Rim {
                width: thin(k),
                light: 0x000000,
                lit: 0.28,
                shade: 0xffffff,
                dark: 0.12,
            },
        )
    } else {
        (
            t.container_highest,
            Rim {
                width: thin(k),
                light: 0x2a3640,
                lit: 0.16,
                shade: 0xffffff,
                dark: 0.9,
            },
        )
    };
    let face = 0xff00_0000 | face;
    s.piece(r, [radius; 4], |_, _| face, rim);
}

/// Three colours across a piece as the light falls on it, from the upper left to the lower right.
fn slant(c: [u32; 3], r: Rect, at: f32) -> impl Fn(f32, f32) -> u32 {
    let (w, h) = (r.w.max(1) as f32 * 0.375, r.h.max(1) as f32 * 0.927);
    let all = w + h;
    move |u, v| 0xff00_0000 | along(&c, at, (u * w + v * h) / all)
}

/// Bright steel: what is on, chosen or comes first. Its text is `on_primary`.
pub fn lit(s: &mut Surface, r: Rect, radii: [f32; 4], t: &Theme, k: f32) {
    metal(s, r, radii, t.lit, t.dark, k);
}
/// Metal in other colours, lightest first.
pub fn metal(s: &mut Surface, r: Rect, radii: [f32; 4], c: [u32; 3], bright: bool, k: f32) {
    s.piece(
        r,
        radii,
        slant(c, r, 0.48),
        Rim {
            width: thin(k),
            light: 0xffffff,
            lit: if bright { 0.95 } else { 0.42 },
            shade: 0x263646,
            dark: if bright { 0.30 } else { 0.0 },
        },
    );
}
/// The same, standing a little off what is below. Its shadow needs a few pixels of room around it.
pub fn raised(s: &mut Surface, r: Rect, radius: f32, t: &Theme, k: f32) {
    s.shadow(
        r,
        radius,
        5.0 * k,
        (2.0 * k) as i32,
        if t.dark { 0.42 } else { 0.22 },
    );
    lit(s, r, [radius; 4], t, k);
}

/// How far something is: a groove filled with light, brightest where it has got to.
pub fn meter(s: &mut Surface, r: Rect, v: f32, t: &Theme, k: f32) {
    let radius = r.h as f32 / 2.0;
    groove(s, r, radius, t, k);
    let w = ((r.w as f32 * v.clamp(0.0, 1.0)) as i32).max(r.h);
    let c = if t.dark {
        [
            mix(t.container_highest, t.tertiary, 0.35),
            t.tertiary,
            t.lit[0],
        ]
    } else {
        [
            mix(t.container_highest, t.tertiary, 0.45),
            t.tertiary,
            t.lit[1],
        ]
    };
    let bar = Rect::new(r.x, r.y, w, r.h);
    s.piece(
        bar,
        [radius; 4],
        |u, _| 0xff00_0000 | along(&c, 0.6, u),
        Rim::NONE,
    );
}

/// A bar to drag, as wide or as tall as it likes, filled from the left or from below.
pub fn slider(s: &mut Surface, r: Rect, radius: f32, v: f32, t: &Theme, k: f32) {
    if !r.empty() {
        groove(s, r, radius, t, k);
        filled(s, r, radius, v, t, k);
    }
}
/// Only the filled part of one.
pub fn filled(s: &mut Surface, r: Rect, radius: f32, v: f32, t: &Theme, k: f32) {
    if r.empty() {
        return;
    }
    let v = v.clamp(0.0, 1.0);
    let across = r.w >= r.h;
    // The filled part is the whole bar again, cut where it ends.
    let mut full = Surface::new(r.w, r.h);
    let c = t.lit;
    full.piece(
        full.bounds(),
        [radius; 4],
        |_, y| 0xff00_0000 | along(&c, 0.55, y),
        Rim {
            width: thin(k),
            light: 0xffffff,
            lit: if t.dark { 0.9 } else { 0.4 },
            shade: 0,
            dark: 0.0,
        },
    );
    if across {
        let w = r.h + ((r.w - r.h) as f32 * v) as i32;
        let mut part = Surface::new(w, r.h);
        part.draw(&full, Rect::new(r.w - w, 0, w, r.h), 0, 0, 1.0);
        // Its left end is the bar's.
        let n = radius.ceil() as i32;
        part.clear(Rect::new(0, 0, n, r.h), 0);
        part.draw(&full, Rect::new(0, 0, n, r.h), 0, 0, 1.0);
        s.draw(&part, part.bounds(), r.x, r.y, 1.0);
    } else {
        let h = (r.h as f32 * v) as i32;
        s.draw(
            &full,
            Rect::new(0, r.h - h, r.w, h),
            r.x,
            r.y + r.h - h,
            1.0,
        );
    }
}

/// A switch, bright when it is on.
pub fn switch(s: &mut Surface, r: Rect, on: bool, t: &Theme, k: f32) {
    switch_at(s, r, on as u8 as f32, t, k);
}
/// One on its way: 0 is off, 1 is on. In between, the knob is longer, as if it were pushed.
pub fn switch_at(s: &mut Surface, r: Rect, v: f32, t: &Theme, k: f32) {
    let radius = r.h as f32 / 2.0;
    let m = (4.0 * k).round() as i32;
    let d = r.h - 2 * m;
    let part = v.clamp(0.0, 1.0);
    if part < 1.0 {
        groove(s, r, radius, t, k);
    }
    if part >= 1.0 {
        lit(s, r, [radius; 4], t, k);
    } else if part > 0.0 {
        let mut on = Surface::new(r.w, r.h);
        let all = on.bounds();
        lit(&mut on, all, [radius; 4], t, k);
        s.draw(&on, all, r.x, r.y, part);
    }
    let long = (d as f32 * 0.32 * 4.0 * part * (1.0 - part)) as i32;
    let way = (r.w - 2 * m - d - long) as f32;
    let knob = Rect::new(r.x + m + (way * part).round() as i32, r.y + m, d + long, d);
    let ink = mix(t.text_dim, t.on_primary, part);
    s.round(knob, d as f32 / 2.0, 0xff00_0000 | ink);
}

/// Steel blades one over another, folded down the middle as a harpy eagle's crest is: the wallpaper, and the
/// large card that starts About. `from` is where the first begins at the sides, and `step` how far apart they
/// are, both parts of the width that a phone held upright has.
pub fn blades(s: &mut Surface, t: &Theme, from: f32, step: f32) {
    let (w, h) = (s.w as f32, s.h as f32);
    let unit = blade_unit(w, h);
    let step = step * unit;
    let mid = w / 2.0;
    let fold = (unit * 0.022).max(1.0);
    let line = (unit * 0.0045).max(1.0);
    let c = |a: u32| [16, 8, 0].map(|s| (a >> s & 255) as f32);
    let (sky, left, right) = if t.dark {
        let tint = t.tertiary;
        (
            [
                c(mix(0x000000, t.sky[2], 0.75)),
                c(mix(0x000000, t.sky[2], 0.25)),
            ],
            [c(mix(t.sky[1], tint, 0.13)), c(mix(t.sky[1], tint, 0.05))],
            [c(mix(t.sky[1], tint, 0.50)), c(mix(t.sky[1], tint, 0.34))],
        )
    } else {
        (
            [c(t.sky[0]), c(t.sky[2])],
            [
                c(mix(t.sky[2], t.tertiary, 0.30)),
                c(mix(t.sky[2], t.tertiary, 0.18)),
            ],
            [c(t.sky[0]), c(mix(t.sky[0], t.tertiary_container, 0.6))],
        )
    };
    let deep = if t.dark { 0.04 } else { 0.58 };
    let smooth = |v: f32| {
        let v = v.clamp(0.0, 1.0);
        v * v * (3.0 - 2.0 * v)
    };
    let lay = |a: &[f32; 3], b: &[f32; 3], t: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t);
    let mut seed = 0x9e37_79b9u32;
    // Grain, as cast metal has; it also hides the steps of the shading.
    let mut grain = move |p: [f32; 3]| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let n = (seed >> 24) as f32 / 255.0 - 0.5;
        let v = p.map(|v| (v + n * 3.2 + 0.5).clamp(0.0, 255.0) as u32);
        0xff00_0000 | v[0] << 16 | v[1] << 8 | v[2]
    };
    let begins = |fx: f32| blade_top(w, h, from, fx + mid);
    let lowest = (begins(0.0).ceil() as i32 + 1).clamp(0, s.h);
    for y in 0..lowest {
        let above = lay(&sky[0], &sky[1], smooth((y as f32 + 0.5) / h * 1.6));
        for x in 0..s.w {
            s.px[(y * s.w + x) as usize] = grain(above);
        }
    }
    for y in 0..s.h {
        let fy = y as f32 + 0.5;
        for x in 0..s.w {
            let fx = x as f32 + 0.5 - mid;
            // How far down the fold this is: the edges run up towards the sides.
            let down = fy - begins(fx);
            if down <= 0.0 {
                continue;
            }
            let i = (y * s.w + x) as usize;
            let mut p = c(s.px[i]);
            // The first one is taller, since nothing lies on it.
            let tall = step * 1.38;
            let edge = down.clamp(0.0, 1.0);
            if edge > 0.0 {
                let (at, len) = if down < tall {
                    (down, tall)
                } else {
                    ((down - tall) % step, step)
                };
                let first = down < tall;
                let side = smooth(fx / fold * 0.5 + 0.5);
                let across = (fx.abs() / (w / 2.0)).min(1.0);
                let face = lay(
                    &lay(&left[0], &left[1], across),
                    &lay(&right[0], &right[1], across * 0.7),
                    side,
                );
                // Dark under the one above, more so on the side away from the light.
                let reach = len * (0.78 - 0.16 * side);
                let light = if first {
                    0.90 + 0.10 * smooth(at / len)
                } else {
                    deep + (1.0 - deep) * smooth(at / reach)
                };
                let mut q = face.map(|v| v * light);
                // The lower edge shines, and below it is a gap.
                let left_over = len - at;
                if left_over < line * 4.0 {
                    let shine = 1.0 - ((left_over - line * 3.0) / line).abs().min(1.0);
                    q = q.map(|v| v + (if t.dark { 15.0 } else { 40.0 }) * shine);
                    let gap = 1.0 - smooth(left_over / (line * 2.2));
                    q = q.map(|v| v * (1.0 - gap * if t.dark { 0.86 } else { 0.34 }));
                }
                p = lay(&p, &q, edge);
            }
            s.px[i] = grain(p);
        }
    }
}

/// On a wide screen the blades stay the size they have on a tall one.
fn blade_unit(w: f32, h: f32) -> f32 {
    w.min(h * 0.62).max(1.0)
}
/// How far down the first of the `blades` begins at `x`, on a picture of this size: for what stands behind it.
pub fn blade_top(w: f32, h: f32, from: f32, x: f32) -> f32 {
    let (unit, slope, x) = (blade_unit(w, h), 0.447, x - w / 2.0);
    let fold = (unit * 0.022).max(1.0);
    from * unit + (w.min(unit) / 2.0 - (x * x + fold * fold).sqrt()) * slope
}

/// How far a point is from the line that draws a numeral, in a box `w` wide and `h` high.
fn numeral(c: char, x: f32, y: f32, w: f32, h: f32) -> f32 {
    let (r, m) = (w / 2.0, h * 0.48);
    let line = |ax: f32, ay: f32, bx: f32, by: f32| {
        let (dx, dy, px, py) = (bx - ax, by - ay, x - ax, y - ay);
        let t = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        (px - dx * t).hypot(py - dy * t)
    };
    // Half a circle, open below (or above), around a point.
    let half = |cy: f32, up: f32| {
        let (px, py) = (x - r, (y - cy) * up);
        if py >= 0.0 {
            (px.hypot(py) - r).abs()
        } else {
            (px.abs() - r).hypot(py)
        }
    };
    let quarter = |cy: f32, sx: f32, sy: f32| {
        let (px, py) = ((x - r) * sx, (y - cy) * sy);
        if px >= 0.0 && py >= 0.0 {
            (px.hypot(py) - r).abs()
        } else {
            (px - r).hypot(py).min(px.hypot(py - r))
        }
    };
    let ring = |a: f32, b: f32| {
        let qx = (x - r).abs();
        let qy = (y - (a + b) / 2.0).abs() - ((b - a) / 2.0 - r);
        (qx.hypot(qy.max(0.0)) - r).abs()
    };
    let least = |d: &[f32]| d.iter().fold(f32::MAX, |a, b| a.min(*b));
    match c {
        '0' => ring(0.0, h),
        '1' => line(w * 0.62, h, w * 0.62, 0.0).min(line(w * 0.62, 0.0, w * 0.16, w * 0.46)),
        '2' => least(&[
            half(r, -1.0),
            line(w, r, w, m - r),
            quarter(m - r, 1.0, 1.0),
            quarter(m + r, -1.0, -1.0),
            line(0.0, m + r, 0.0, h),
            line(0.0, h, w, h),
        ]),
        '3' => least(&[
            half(r, -1.0),
            line(w, r, w, m - r),
            quarter(m - r, 1.0, 1.0),
            quarter(m + r, 1.0, -1.0),
            line(w, m + r, w, h - r),
            half(h - r, 1.0),
        ]),
        '4' => least(&[
            line(0.0, 0.0, 0.0, h * 0.70),
            line(0.0, h * 0.70, w, h * 0.70),
            line(w * 0.78, h * 0.40, w * 0.78, h),
        ]),
        '5' => least(&[
            line(w, 0.0, 0.0, 0.0),
            line(0.0, 0.0, 0.0, m),
            line(0.0, m, r, m),
            quarter(m + r, 1.0, -1.0),
            line(w, m + r, w, h - r),
            half(h - r, 1.0),
        ]),
        '6' => least(&[half(r, -1.0), line(0.0, r, 0.0, m + r), ring(m, h)]),
        '7' => line(0.0, 0.0, w, 0.0).min(line(w, 0.0, w * 0.34, h)),
        '8' => ring(0.0, m).min(ring(m, h)),
        '9' => least(&[half(h - r, 1.0), line(w, r, w, h - r), ring(0.0, h - m)]),
        ':' => (x - w * 0.24)
            .hypot(y - h * 0.29)
            .min((x - w * 0.24).hypot(y - h * 0.45)),
        '.' => (x - w * 0.24).hypot(y - h),
        _ => f32::MAX,
    }
}
/// Where a numeral starts and how much room it takes, in parts of its box.
fn numeral_room(c: char) -> (f32, f32) {
    const PEN: f32 = 0.212;
    match c {
        '1' => (PEN - 0.16, 0.46 + 2.0 * PEN),
        ':' | '.' => (0.0, 0.48),
        _ => (PEN, 1.0 + 2.0 * PEN),
    }
}
fn tight(c: char) -> bool {
    matches!(c, ':' | '.')
}
/// How wide a time is in the tall numerals, where one is `w` wide without its line's thickness.
pub fn digits_width(text: &str, w: f32) -> f32 {
    let mut all = 0.0;
    let mut last = None;
    for c in text.chars() {
        if let Some(l) = last {
            all += if tight(l) || tight(c) { 0.12 } else { 0.40 };
        }
        all += numeral_room(c).1;
        last = Some(c);
    }
    all * w
}
/// Tall numerals of round bar, cut from metal: the time. `x` and `y` are the upper left corner of what is
/// seen, `h` how high that is, `c` its colours and `drop` how dark the shadow is.
pub fn digits(s: &mut Surface, text: &str, at: (f32, f32), w: f32, h: f32, c: [u32; 3], drop: f32) {
    let pen = w * 0.212;
    let (bevel, side, blur) = ((pen * 0.5).max(1.2), pen * 0.30, pen * 1.5);
    let inner = h - 2.0 * pen;
    if w < 1.0 || inner < 3.0 * w {
        return;
    }
    let mut x = at.0;
    let mut last = None;
    for n in text.chars() {
        if let Some(l) = last {
            x += w * if tight(l) || tight(n) { 0.12 } else { 0.40 };
        }
        last = Some(n);
        let (from, room) = numeral_room(n);
        let (ox, oy) = (x + from * w, at.1 + pen);
        let far = |px: f32, py: f32| {
            numeral(n, px - ox, py - oy, w, inner) - pen * if tight(n) { 1.12 } else { 1.0 }
        };
        let r = Rect::new(
            (x - blur) as i32,
            (at.1 - blur) as i32,
            (room * w + 2.0 * blur) as i32 + 2,
            (h + 2.0 * blur + side) as i32 + 3,
        )
        .clip(&s.bounds());
        for y in r.y..r.y + r.h {
            let fy = y as f32 + 0.5;
            let down = ((fy - at.1) / h).clamp(0.0, 1.0);
            let face = along(&c, 0.45, down);
            let row = (y * s.w) as usize;
            for x in r.x..r.x + r.w {
                let fx = x as f32 + 0.5;
                let d = far(fx, fy);
                if d > blur + side {
                    continue;
                }
                let mut under = s.px[row + x as usize];
                let cover = (0.5 - d).clamp(0.0, 1.0);
                if cover < 1.0 {
                    // The shadow, then the side of the bar that shows below it.
                    let e = far(fx, fy - side);
                    let a = 1.0 - (e / blur).clamp(0.0, 1.0);
                    if a > 0.0 && drop > 0.0 {
                        under = over(color(0, drop * a * a), under);
                    }
                    let a = (0.5 - e).clamp(0.0, 1.0);
                    if a > 0.0 {
                        under = over(color(mix(c[2], 0x0b1016, 0.55), a), under);
                    }
                }
                if cover > 0.0 {
                    let mut f = face;
                    if d > -bevel {
                        // Which way the edge looks here.
                        let (gx, gy) = (
                            far(fx + 0.6, fy) - far(fx - 0.6, fy),
                            far(fx, fy + 0.6) - far(fx, fy - 0.6),
                        );
                        let long = gx.hypot(gy).max(1e-4);
                        let l = (gx * LIGHT.0 + gy * LIGHT.1) / long;
                        let a = ((d + bevel) / bevel).clamp(0.0, 1.0);
                        f = if l > 0.0 {
                            mix(f, 0xffffff, l * a * 0.62)
                        } else {
                            mix(f, 0x1b2632, -l * a * 0.55)
                        };
                    }
                    under = over(color(f, cover), under);
                }
                s.px[row + x as usize] = under;
            }
        }
        x += room * w;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bright(c: u32) -> u32 {
        (c >> 16 & 255) + (c >> 8 & 255) + (c & 255)
    }

    #[test]
    fn light_comes_from_above() {
        for dark in [true, false] {
            let t = Theme::new(0, dark, "harpia");
            let mut s = Surface::new(80, 60);
            page(&mut s, Rect::new(0, 0, 80, 60), 60, &t);
            assert!(bright(s.at(40, 0)) > bright(s.at(40, 59)));
            // The end can't be seen: what scrolls below it has that colour too.
            page(&mut s, Rect::new(0, 0, 80, 60), 30, &t);
            assert_eq!(s.at(7, 30), 0xff00_0000 | t.surface);
            assert!(bright(s.at(7, 29)).abs_diff(bright(s.at(7, 30))) <= 6);
            let r = Rect::new(10, 10, 60, 40);
            plate(&mut s, r, [12.0; 4], t.plate, &t, 1.0);
            assert_eq!(
                s.at(40, 30),
                0xff00_0000 | t.plate,
                "the face is one colour"
            );
            assert!(
                bright(s.at(40, 10)) > bright(s.at(40, 49)),
                "the upper edge shines"
            );
            assert!(s.px.iter().all(|p| p >> 24 == 255));
            lit(&mut s, r, [12.0; 4], &t, 1.0);
            assert!(bright(s.at(22, 14)) > bright(s.at(60, 44)));
        }
    }

    #[test]
    fn joined_rows_look_like_one_plate() {
        let t = Theme::new(0, true, "harpia");
        let mut one = Surface::new(60, 90);
        plate(
            &mut one,
            Rect::new(0, 0, 60, 90),
            [14.0; 4],
            t.plate,
            &t,
            1.0,
        );
        let mut three = Surface::new(60, 90);
        for i in 0..3 {
            row(
                &mut three,
                Rect::new(0, i * 30, 60, 30),
                14.0,
                (i == 0, i == 2),
                t.plate,
                &t,
                1.0,
            );
        }
        let apart = one.px.iter().zip(&three.px).filter(|(a, b)| a != b).count();
        assert_eq!(apart, 0);
    }

    #[test]
    fn digits_fill_their_place() {
        let (w, h) = (20.0, 120.0);
        for text in ["12:34", "56:78", "09:00", "1"] {
            let all = digits_width(text, w);
            let mut s = Surface::new(all.ceil() as i32 + 20, h as i32 + 20);
            digits(&mut s, text, (10.0, 10.0), w, h, [0xffffff; 3], 0.0);
            let solid = |x: i32| (0..s.h).any(|y| s.at(x, y) >> 24 > 128);
            assert!(solid(11) && solid(10 + all as i32 - 2), "{text}");
            assert!(!solid(8) && !solid(12 + all as i32), "{text}");
        }
    }

    #[test]
    fn nothing_is_drawn_outside() {
        let t = Theme::new(0, true, "harpia");
        let mut s = Surface::new(12, 12);
        for r in [
            Rect::new(-6, -6, 40, 40),
            Rect::new(8, 8, 1, 1),
            Rect::new(3, 3, 0, 5),
            Rect::new(40, 40, 9, 9),
        ] {
            digits(
                &mut s,
                "08:39",
                (r.x as f32, r.y as f32),
                9.0,
                60.0,
                t.lit,
                0.4,
            );
            lit(&mut s, r, [9.0; 4], &t, 2.0);
            slider(&mut s, r, 5.0, 0.4, &t, 2.0);
            meter(&mut s, r, 0.4, &t, 2.0);
            switch(&mut s, r, true, &t, 2.0);
            row(&mut s, r, 5.0, (true, false), t.plate, &t, 2.0);
        }
        blades(&mut s, &t, 0.4, 0.2);
        assert!(s.px.iter().all(|p| p >> 24 == 255));
    }

    #[test]
    fn a_slider_is_as_full_as_it_says() {
        let t = Theme::new(0, true, "harpia");
        let count = |r: Rect, v: f32| {
            let mut s = Surface::new(r.w, r.h);
            slider(&mut s, r, 10.0, v, &t, 1.0);
            s.px.iter().filter(|p| bright(**p) > 420).count() as f32 / (r.w * r.h) as f32
        };
        for r in [Rect::new(0, 0, 200, 20), Rect::new(0, 0, 40, 160)] {
            let [a, b, c] = [0.0, 0.5, 1.0].map(|v| count(r, v));
            assert!(a < b && b < c, "{a} {b} {c}");
            assert!((b - 0.5).abs() < 0.08, "{b}");
        }
    }

    #[test]
    fn text_on_glass_can_be_read_on_any_picture() {
        let light = |c: u32| {
            let f = |v: u32| {
                let v = (v & 255) as f32 / 255.0;
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * f(c >> 16) + 0.7152 * f(c >> 8) + 0.0722 * f(c)
        };
        for dark in [true, false] {
            let t = Theme::new(0, dark, "harpia");
            for pane in [Pane::Page, Pane::Bar] {
                for c in [
                    0, 0xffffff, 0x808080, 0xff0000, 0x00ff00, 0x0000ff, 0xffff00, 0x00ffff,
                ] {
                    let mut s = Surface::new(40, 40);
                    s.clear(s.bounds(), 0xff00_0000 | c);
                    let p = s
                        .frosted(Rect::new(0, 0, 8, 8), &look(pane, &t, 1.0))
                        .at(4, 4);
                    let (a, b) = (light(p), light(t.text));
                    let far = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                    assert!(far >= 4.5, "{pane:?} dark {dark} on {c:06x}: {far:.1}");
                }
            }
        }
    }
}
