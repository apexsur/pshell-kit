// SPDX-License-Identifier: AGPL-3.0-or-later
//! Measures and draws the items of a [`View`](crate::app::View), and says where they can be touched.

use crate::app::{Cell, End, Item, Look, Msg, Row, View};
use crate::draw::icons;
use crate::draw::steel;
use crate::draw::surface::{Rect, Surface};
use crate::draw::text::{Text, Weight};
use crate::draw::theme::Theme;

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Tap(Msg),
    Slide(Msg),
    Field(u16),
    Back,
    /// Nothing, but keeps what is below from being touched.
    Wall,
    Leave,
}

#[derive(Clone, Debug)]
pub struct Hit {
    pub r: Rect,
    pub what: What,
    /// On the body, which scrolls.
    pub body: bool,
    pub radius: f32,
}

pub const PAD: f32 = 18.0;
/// Between two items, and between rows of one card, which have a line between them instead.
pub const GAP: f32 = 10.0;
/// How round a card is.
pub const ROUND: f32 = 24.0;

/// How tall the title is, for a page `high` dp tall: the first page of an app has a large one, where there
/// is room.
pub fn head(v: &View, high: f32) -> f32 {
    if large(v, high) { 96.0 } else { 64.0 }
}
fn large(v: &View, high: f32) -> bool {
    !v.back && v.picture.is_none() && high >= 480.0
}

/// Draws items. Measures first, so that both can't disagree.
pub struct Pen<'a> {
    /// The device's own logo, for [`Item::Art`] named "logo".
    pub logo: Option<fn(&str, i32) -> Surface>,
    pub text: &'a mut Text,
    pub t: &'a Theme,
    pub k: f32,
    pub f: f32,
    pub focus: Option<u16>,
    pub cursor: usize,
    /// How far on the next switch is drawn, while it is on its way.
    pub knob: Option<f32>,
}

/// The plate a row's symbol lies on.
const BADGE: f32 = 38.0;

pub fn solid(c: u32) -> u32 {
    0xff00_0000 | c
}

impl Pen<'_> {
    pub fn px(&self, v: f32) -> i32 {
        (v * self.k).round() as i32
    }
    /// Draws what something with this look lies on, and says which colour its text has. `card` is for what is
    /// as light as other cards when it is neither on nor first.
    pub fn face(&self, s: &mut Surface, r: Rect, radius: f32, l: Look, on: bool) -> u32 {
        let (t, k) = (self.t, self.k);
        match l {
            _ if on => {
                steel::raised(s, r, radius, t, k);
                t.on_primary
            }
            Look::Plain => t.text,
            Look::Quiet => t.primary,
            Look::Tonal => {
                steel::plate(s, r, [radius; 4], t.container_high, t, k);
                t.text
            }
            Look::Filled => {
                steel::raised(s, r, radius, t, k);
                t.on_primary
            }
            Look::Danger => {
                let red = [0xe8584c, 0xc93a30, 0x9d231c];
                steel::metal(s, r, [radius; 4], red, false, k);
                0xffffff
            }
            Look::Faint => mix(t.surface, t.text_dim, 0.62),
        }
    }

    /// The title of a page and the buttons beside it. Says where those can be touched; `paint` as in
    /// [`Pen::draw`]. `more` is a button of the window's own, at the far right.
    pub fn bar(
        &mut self,
        s: &mut Surface,
        v: &View,
        area: Rect,
        pad: i32,
        more: Option<&str>,
        paint: bool,
    ) -> (Vec<Hit>, Option<Rect>) {
        let large = large(v, area.h as f32 / self.k);
        let dark = v.picture.is_some();
        let ink = if dark { 0xffffff } else { self.t.text };
        // Large, the buttons are above and beside it; small, all in one line.
        let mid = area.y + self.px(if large { 44.0 } else { 32.0 });
        let (d, gap) = (self.px(40.0), self.px(8.0));
        let mut hits = vec![];
        // Easier to hit than they look.
        let place = |x: i32| Rect::new(x - gap / 2, mid - d / 2 - gap / 2, d + gap, d + gap);
        let mut hit = |x: i32, what: What| {
            hits.push(Hit {
                r: place(x),
                what,
                body: false,
                radius: (d + gap) as f32 / 2.0,
            })
        };
        let mut x = area.x + pad;
        if v.back {
            if paint {
                self.round_button(s, "arrow_back", x + d / 2, mid, ink, dark);
            }
            hit(x, What::Back);
            x += d + self.px(14.0);
        }
        let mut right = area.x + area.w - pad;
        let mut own = None;
        if let Some(g) = more {
            right -= d;
            if paint {
                self.round_button(s, g, right + d / 2, mid, ink, dark);
            }
            own = Some(place(right));
            right -= gap;
        }
        for (g, m) in v.actions.iter().rev() {
            right -= d;
            if paint {
                self.round_button(s, g, right + d / 2, mid, ink, dark);
            }
            hit(right, What::Tap(*m));
            right -= gap;
        }
        if paint {
            let (size, base) = if large {
                (34.0, area.y + self.px(46.0) + (12.0 * self.f) as i32)
            } else {
                (22.0, mid + (8.0 * self.f) as i32)
            };
            let x = if large { x + self.px(4.0) } else { x };
            self.say(
                s,
                x,
                base,
                right - x - self.px(4.0),
                size,
                &v.title,
                ink,
                Weight::Strong,
                false,
            );
        }
        (hits, own)
    }

    fn round_button(&self, s: &mut Surface, glyph: &str, x: i32, y: i32, ink: u32, dark: bool) {
        let d = self.px(40.0);
        let r = Rect::new(x - d / 2, y - d / 2, d, d);
        if !dark {
            let face = self.t.container_high;
            steel::plate(s, r, [d as f32 / 2.0; 4], face, self.t, self.k);
        }
        self.glyph(s, glyph, if dark { 24.0 } else { 20.0 }, x, y, ink);
    }

    /// A symbol and a line where there is nothing to list.
    pub fn nothing(&mut self, s: &mut Surface, glyph: &str, text: &str, r: Rect) {
        let (cx, cy) = (r.x + r.w / 2, r.y + r.h * 2 / 5);
        let d = self.px(92.0);
        let at = Rect::new(cx - d / 2, cy - self.px(68.0), d, d);
        let face = self.t.container_high;
        steel::plate(s, at, [d as f32 * 0.32; 4], face, self.t, self.k);
        self.glyph(s, glyph, 42.0, cx, at.y + d / 2, self.t.text);
        let (y, ink) = (cy + self.px(56.0), self.t.text_dim);
        self.say(s, r.x, y, r.w, 16.0, text, ink, Weight::Regular, true);
    }

    /// The button that floats over a page. Its shadow needs 8 dp around it.
    pub fn floating(&self, s: &mut Surface, glyph: &str, r: Rect) {
        let (k, t) = (self.k, self.t);
        let radius = r.h as f32 / 2.0;
        s.shadow(r, radius, 8.0 * k, (3.0 * k) as i32, 0.45);
        steel::lit(s, r, [radius; 4], t, k);
        self.glyph(s, glyph, 26.0, r.x + r.w / 2, r.y + r.h / 2, t.on_primary);
    }

    /// The card that asks something, over a page that has gone dark behind it.
    pub fn sheet(&self, s: &mut Surface, r: Rect) {
        let (k, t) = (self.k, self.t);
        s.shadow(r, 30.0 * k, 24.0 * k, (10.0 * k) as i32, 0.5);
        let face = if t.dark { t.container_high } else { t.plate };
        steel::plate(s, r, [30.0 * k; 4], face, t, k);
    }

    /// A symbol on a small plate of its own, as rows start with.
    pub fn badge(&self, s: &mut Surface, glyph: &str, r: Rect, on: bool) {
        let (k, t) = (self.k, self.t);
        let radius = r.h as f32 * 0.32;
        let ink = if on {
            steel::lit(s, r, [radius; 4], t, k);
            t.on_primary
        } else {
            steel::plate(s, r, [radius; 4], t.container_highest, t, k);
            t.text
        };
        let size = r.h as f32 / k * 0.54;
        self.glyph(s, glyph, size, r.x + r.w / 2, r.y + r.h / 2, ink);
    }

    pub fn say(
        &mut self,
        s: &mut Surface,
        x: i32,
        base: i32,
        w: i32,
        size: f32,
        text: &str,
        ink: u32,
        weight: Weight,
        middle: bool,
    ) -> f32 {
        let l = self.text.line(text, size * self.f, weight, w.max(1) as f32);
        let x = x as f32
            + if middle {
                (w as f32 - l.width) / 2.0
            } else {
                0.0
            };
        self.text.draw(s, &l, x, base as f32, solid(ink));
        l.width
    }
    pub fn glyph(&self, s: &mut Surface, name: &str, size: f32, mx: i32, my: i32, ink: u32) {
        debug_assert!(icons::path(name).is_some(), "no glyph {name}");
        let g = icons::glyph(name, self.px(size), ink);
        s.draw(&g, g.bounds(), mx - g.w / 2, my - g.h / 2, 1.0);
    }
    pub fn picture(&self, s: &mut Surface, p: &Surface, r: Rect, radius: f32) {
        let mut c = if (p.w, p.h) == (r.w, r.h) {
            p.clone()
        } else {
            p.covering(r.w, r.h)
        };
        if radius > 0.0 {
            c.cut_corners(c.bounds(), radius);
        }
        s.draw(&c, c.bounds(), r.x, r.y, 1.0);
    }

    pub fn chips(&mut self, list: &[(String, bool, Msg)], w: i32) -> (Vec<Rect>, i32) {
        let (h, gap) = (self.px(40.0), self.px(8.0));
        let (mut x, mut y, mut out) = (0, 0, vec![]);
        for (name, ..) in list {
            let cw = (self
                .text
                .line(name, 14.0 * self.f, Weight::Medium, w as f32)
                .width as i32
                + self.px(34.0))
            .min(w);
            if x > 0 && x + cw > w {
                (x, y) = (0, y + h + gap);
            }
            out.push(Rect::new(x, y, cw, h));
            x += cw + gap;
        }
        (out, y + h)
    }

    pub fn field(&mut self, w: i32, text: &str, lines: u16) -> (Vec<(usize, usize)>, i32, i32) {
        let step = (24.0 * self.f) as i32;
        if lines <= 1 {
            return (
                vec![(0, text.len())],
                step,
                self.px(54.0).max(step + self.px(20.0)),
            );
        }
        let l = self
            .text
            .wrap(text, 17.0 * self.f, Weight::Regular, w as f32);
        let h = (l.len() as i32).max(lines as i32) * step + self.px(24.0);
        (l, step, h)
    }

    pub fn height(&mut self, it: &Item, w: i32) -> i32 {
        match it {
            Item::Head(_) => self.px(20.0) + (28.0 * self.f) as i32,
            Item::Text { text, size, .. } => {
                self.text
                    .wrap(text, size * self.f, big(*size), w as f32)
                    .len() as i32
                    * (size * 1.4 * self.f) as i32
                    + self.px(12.0)
            }
            Item::Row(r) if r.tall && !r.sub.is_empty() => {
                let side = if r.glyph.is_empty() {
                    0.0
                } else {
                    BADGE + 10.0
                } + if matches!(r.end, End::None) {
                    0.0
                } else {
                    60.0
                };
                let n = self
                    .text
                    .wrap(
                        &r.sub,
                        13.0 * self.f,
                        Weight::Regular,
                        (w - 2 * self.px(PAD) - self.px(side)) as f32,
                    )
                    .len() as i32;
                self.px(72.0).max((48.0 * self.f) as i32 + self.px(20.0))
                    + (n - 1) * (18.0 * self.f) as i32
            }
            Item::Row(r) => {
                let lines = if r.sub.is_empty() { 30.0 } else { 48.0 };
                self.px(if r.sub.is_empty() { 60.0 } else { 72.0 })
                    .max((lines * self.f) as i32 + self.px(20.0))
            }
            Item::Slide { title, .. } if title.is_empty() => self.px(74.0),
            Item::Slide { .. } => self.px(100.0).max((24.0 * self.f) as i32 + self.px(72.0)),
            Item::Chips { title, list } => {
                if title.is_empty() {
                    self.chips(list, w).1 + self.px(8.0)
                } else {
                    self.chips(list, w - 2 * self.px(PAD)).1
                        + self.px(28.0)
                        + (28.0 * self.f) as i32
                }
            }
            Item::Field { text, lines, .. } => {
                self.field(
                    w - if *lines > 1 { 0 } else { self.px(104.0) },
                    text,
                    *lines,
                )
                .2
            }
            Item::Cells {
                cols,
                high,
                gap,
                list,
            } => {
                let g = self.px(*gap);
                let cw = (w - (cols - 1) * g) / cols;
                let h = if *high == 0.0 { cw } else { self.px(*high) };
                let rows = (list.len() as i32 + cols - 1) / cols;
                (rows * (h + g) - g).max(0)
            }
            Item::Buttons(_) => self.px(56.0),
            Item::Meter(_) => self.px(26.0),
            Item::Bubble { text, .. } => {
                let max = w * 3 / 4 - self.px(32.0);
                self.text
                    .wrap(text, 15.0 * self.f, Weight::Regular, max as f32)
                    .len() as i32
                    * (21.0 * self.f) as i32
                    + (18.0 * self.f) as i32
                    + self.px(26.0)
            }
            Item::Gap(h) => self.px(*h),
            Item::Art { big: false, .. } => self.px(76.0),
            Item::Art { big: true, .. } => self.px(220.0),
            Item::Hero { .. } => self.px(232.0),
            Item::Tiles(l) => (l.len() as i32 + 1) / 2 * self.px(124.0),
        }
    }

    /// `ends`: whether it is the first or last of rows that belong together.
    pub fn draw(
        &mut self,
        s: &mut Surface,
        it: &Item,
        r: Rect,
        ends: (bool, bool),
        hits: &mut Vec<Hit>,
        body: bool,
        paint: bool,
    ) {
        let t = self.t;
        let k = self.k;
        let round = ROUND * k;
        let pad = self.px(PAD);
        // The line between two rows of a card.
        let thin = (k * 0.6).round().max(1.0) as i32;
        let line = crate::draw::surface::color(t.text, if t.dark { 0.075 } else { 0.10 });
        let mut hit = |r: Rect, what: What, radius: f32| {
            hits.push(Hit {
                r,
                what,
                body,
                radius,
            })
        };
        // A nothing to draw on, when only the places are wanted.
        let mut none = Surface::default();
        let s = if paint { s } else { &mut none };
        match it {
            Item::Gap(_) => {}
            Item::Tiles(list) => {
                let (gap, high) = (self.px(8.0), self.px(116.0));
                let w = (r.w - gap) / 2;
                for (i, tile) in list.iter().enumerate() {
                    let i = i as i32;
                    let c = Rect::new(r.x + i % 2 * (w + gap), r.y + i / 2 * (high + gap), w, high);
                    let pad = self.px(16.0);
                    steel::plate(s, c, [round; 4], t.plate, t, k);
                    let room = c.w - 2 * pad;
                    if let Some(v) = tile.meter {
                        let m = Rect::new(c.x + pad, c.y + pad + self.px(8.0), room, self.px(10.0));
                        steel::meter(s, m, v, t, k);
                    } else {
                        let d = self.px(36.0);
                        self.badge(
                            s,
                            tile.glyph,
                            Rect::new(c.x + pad, c.y + self.px(14.0), d, d),
                            false,
                        );
                    }
                    self.say(
                        s,
                        c.x + pad,
                        c.y + self.px(74.0),
                        room,
                        13.5,
                        &tile.title,
                        t.text_dim,
                        Weight::Regular,
                        false,
                    );
                    self.say(
                        s,
                        c.x + pad,
                        c.y + self.px(98.0),
                        room,
                        19.0,
                        &tile.value,
                        t.text,
                        Weight::Strong,
                        false,
                    );
                }
            }
            Item::Hero { top, name, sub } => {
                // The wallpaper's blades in a card, the names above them.
                let mut c = Surface::new(r.w, r.h);
                steel::blades(&mut c, t, 0.72, 0.17);
                let (x, w) = (self.px(24.0), r.w - 2 * self.px(24.0));
                for (y, size, text, ink, weight) in [
                    (40.0, 15.0, top, t.text_dim, Weight::Medium),
                    (78.0, 36.0, name, t.text, Weight::Strong),
                    (104.0, 15.0, sub, t.text_dim, Weight::Regular),
                ] {
                    self.say(&mut c, x, self.px(y), w, size, text, ink, weight, false);
                }
                c.cut_corners(c.bounds(), round);
                s.draw(&c, c.bounds(), r.x, r.y, 1.0);
                steel::frame(s, r, round, t, k);
            }
            Item::Art { glyph, big } => {
                let (cx, cy) = (r.x + r.w / 2, r.y + r.h / 2);
                let d = if *big {
                    // The blades again, with the badge lying on them.
                    let mut c = Surface::new(r.w, r.h);
                    steel::blades(&mut c, t, 0.42, 0.17);
                    c.cut_corners(c.bounds(), round);
                    s.draw(&c, c.bounds(), r.x, r.y, 1.0);
                    steel::frame(s, r, round, t, k);
                    self.px(104.0)
                } else {
                    self.px(60.0)
                };
                let at = Rect::new(
                    if *big { cx - d / 2 } else { r.x + self.px(8.0) },
                    cy - d / 2,
                    d,
                    d,
                );
                let radius = d as f32 * 0.30;
                s.shadow(at, radius, 8.0 * k, self.px(4.0), 0.45);
                steel::lit(s, at, [radius; 4], t, k);
                let (cx, cy) = (at.x + d / 2, at.y + d / 2);
                if *glyph == "logo" {
                    let form = if r.w > self.px(560.0) {
                        "tablet"
                    } else {
                        "phone"
                    };
                    if let Some(logo) = self.logo {
                        let l = logo(form, d * 70 / 100);
                        s.draw(&l, l.bounds(), cx - l.w / 2, cy - l.h / 2, 1.0);
                    }
                } else {
                    self.glyph(s, glyph, d as f32 / k * 0.52, cx, cy, t.on_primary);
                }
            }
            Item::Head(h) => {
                self.say(
                    s,
                    r.x + self.px(4.0),
                    r.y + r.h - self.px(11.0),
                    r.w,
                    18.0,
                    h,
                    t.text,
                    Weight::Strong,
                    false,
                );
            }
            Item::Text {
                text,
                size,
                dim,
                middle,
            } => {
                if !paint {
                    return;
                }
                let step = (size * 1.4 * self.f) as i32;
                let ink = if *dim { t.text_dim } else { t.text };
                for (i, (a, b)) in self
                    .text
                    .wrap(text, size * self.f, big(*size), r.w as f32)
                    .into_iter()
                    .enumerate()
                {
                    self.say(
                        s,
                        r.x,
                        r.y + self.px(4.0) + step * i as i32 + (size * self.f) as i32,
                        r.w,
                        *size,
                        text[a..b].trim_end(),
                        ink,
                        big(*size),
                        *middle,
                    );
                }
            }
            Item::Row(row) => {
                let Row {
                    glyph,
                    pic,
                    title,
                    sub,
                    end,
                    msg,
                    on,
                    ..
                } = row;
                let mid = r.y + r.h / 2;
                let mut right = r.x + r.w - pad;
                let from = if pic.is_some() {
                    self.px(72.0)
                } else if glyph.is_empty() {
                    pad
                } else {
                    self.px(PAD + BADGE + 10.0)
                };
                if paint {
                    let face = if *on { t.secondary_container } else { t.plate };
                    steel::row(s, r, round, ends, face, t, k);
                    if !ends.0 {
                        s.fill(Rect::new(r.x + from, r.y, r.w - from - pad, thin), line);
                    }
                }
                if let Some(m) = msg {
                    hit(r, What::Tap(*m), 0.0);
                }
                match end {
                    End::None => {}
                    End::More => {
                        if paint {
                            self.glyph(
                                s,
                                "chevron_right",
                                20.0,
                                right - self.px(8.0),
                                mid,
                                t.text_dim,
                            );
                        }
                        right -= self.px(28.0);
                    }
                    End::Check(on) => {
                        if paint && *on {
                            let d = self.px(24.0);
                            let c = Rect::new(right - d, mid - d / 2, d, d);
                            steel::lit(s, c, [d as f32 / 2.0; 4], t, k);
                            self.glyph(s, "check", 16.0, c.x + d / 2, mid, t.on_primary);
                        }
                        right -= self.px(32.0);
                    }
                    End::Switch(on) => {
                        let (w, h) = (self.px(50.0), self.px(30.0));
                        if paint {
                            let v = self.knob.unwrap_or(*on as u8 as f32);
                            steel::switch_at(s, Rect::new(right - w, mid - h / 2, w, h), v, t, k);
                        }
                        right -= self.px(60.0);
                    }
                    End::Text(v) => {
                        let l = self
                            .text
                            .line(v, 14.0 * self.f, Weight::Regular, r.w as f32 / 2.0);
                        right -= l.width.ceil() as i32;
                        self.text.draw(
                            s,
                            &l,
                            right as f32,
                            mid as f32 + 5.0 * self.f,
                            solid(t.text_dim),
                        );
                        right -= self.px(12.0);
                    }
                    End::Buttons(list) => {
                        let d = self.px(48.0);
                        right += self.px(10.0);
                        for (g, m) in list.iter().rev() {
                            right -= d;
                            if paint {
                                self.glyph(s, g, 22.0, right + d / 2, mid, t.text_dim);
                            }
                            hit(
                                Rect::new(right, mid - d / 2, d, d),
                                What::Tap(*m),
                                d as f32 / 2.0,
                            );
                        }
                    }
                }
                let mut x = r.x + pad;
                if let Some(p) = pic {
                    let d = self.px(44.0);
                    if paint {
                        self.picture(
                            s,
                            &p.0,
                            Rect::new(r.x + self.px(14.0), mid - d / 2, d, d),
                            self.px(13.0) as f32,
                        );
                    }
                } else if !glyph.is_empty() && paint {
                    let d = self.px(BADGE);
                    self.badge(
                        s,
                        glyph,
                        Rect::new(r.x + self.px(14.0), mid - d / 2, d, d),
                        *on,
                    );
                }
                x += from - pad;
                if paint {
                    let step = (18.0 * self.f) as i32;
                    let lines = if row.tall && !sub.is_empty() {
                        self.text
                            .wrap(sub, 13.0 * self.f, Weight::Regular, (right - x) as f32)
                    } else {
                        vec![(0, sub.len())]
                    };
                    let mid = mid - (lines.len() as i32 - 1) * step / 2;
                    let up = if sub.is_empty() {
                        5.5 * self.f
                    } else {
                        -3.0 * self.f
                    } as i32;
                    self.say(
                        s,
                        x,
                        mid + up,
                        right - x,
                        16.0,
                        title,
                        t.text,
                        Weight::Medium,
                        false,
                    );
                    for (i, (a, b)) in lines.into_iter().enumerate().filter(|_| !sub.is_empty()) {
                        self.say(
                            s,
                            x,
                            mid + (17.0 * self.f) as i32 + i as i32 * step,
                            right - x,
                            13.0,
                            sub[a..b].trim_end(),
                            t.text_dim,
                            Weight::Regular,
                            false,
                        );
                    }
                }
            }
            Item::Slide {
                glyph,
                title,
                shown,
                value,
                msg,
            } => {
                let bar = Rect::new(
                    r.x + pad,
                    r.y + r.h - self.px(58.0),
                    r.w - 2 * pad,
                    self.px(42.0),
                );
                if paint {
                    steel::row(s, r, round, ends, t.plate, t, k);
                    if !ends.0 {
                        s.fill(Rect::new(r.x + pad, r.y, r.w - 2 * pad, thin), line);
                    }
                    let l =
                        self.text
                            .line(shown, 14.0 * self.f, Weight::Regular, bar.w as f32 / 2.0);
                    let base = r.y + self.px(13.0) + (16.0 * self.f) as i32;
                    self.text.draw(
                        s,
                        &l,
                        (bar.x + bar.w) as f32 - l.width,
                        base as f32,
                        solid(t.text_dim),
                    );
                    self.say(
                        s,
                        bar.x,
                        base,
                        bar.w - l.width as i32 - self.px(8.0),
                        16.0,
                        title,
                        t.text,
                        Weight::Medium,
                        false,
                    );
                    slider(s, bar, *value, glyph, t, k);
                }
                hit(bar, What::Slide(*msg), 0.0);
            }
            Item::Chips { title, list } => {
                // Without a title they are tabs and need no card.
                let pad = if title.is_empty() { 0 } else { pad };
                let mut y = r.y;
                if !title.is_empty() {
                    if paint {
                        steel::row(s, r, round, ends, t.plate, t, k);
                        if !ends.0 {
                            s.fill(Rect::new(r.x + pad, r.y, r.w - 2 * pad, thin), line);
                        }
                    }
                    y += self.px(14.0);
                    self.say(
                        s,
                        r.x + pad,
                        y + (15.0 * self.f) as i32,
                        r.w - 2 * pad,
                        16.0,
                        title,
                        t.text,
                        Weight::Medium,
                        false,
                    );
                    y += (28.0 * self.f) as i32;
                }
                let (places, _) = self.chips(list, r.w - 2 * pad);
                for ((name, on, m), c) in list.iter().zip(places) {
                    let c = Rect::new(r.x + pad + c.x, y + c.y, c.w, c.h);
                    if paint {
                        let radii = [c.h as f32 / 2.0; 4];
                        let ink = if *on {
                            steel::lit(s, c, radii, t, k);
                            t.on_primary
                        } else {
                            let face = if title.is_empty() {
                                t.plate
                            } else {
                                t.container_highest
                            };
                            steel::plate(s, c, radii, face, t, k);
                            t.text
                        };
                        self.say(
                            s,
                            c.x,
                            c.y + c.h / 2 + (5.0 * self.f) as i32,
                            c.w,
                            14.0,
                            name,
                            ink,
                            Weight::Medium,
                            true,
                        );
                    }
                    hit(c, What::Tap(*m), c.h as f32 / 2.0);
                }
            }
            Item::Field {
                id,
                hint,
                text,
                secret,
                lines,
                ..
            } => {
                hit(
                    r,
                    What::Field(*id),
                    if *lines > 1 { -1.0 } else { r.h as f32 / 2.0 },
                );
                if !paint {
                    return;
                }
                let one = *lines <= 1;
                let lit = self.focus == Some(*id);
                if one {
                    let radius = r.h as f32 / 2.0;
                    if lit {
                        // A bright ring while it is being typed in.
                        let m = (1.6 * k).round().max(1.0) as i32;
                        steel::lit(s, r, [radius; 4], t, k);
                        let i = Rect::new(r.x + m, r.y + m, r.w - 2 * m, r.h - 2 * m);
                        s.round(i, radius - m as f32, solid(t.container_high));
                    } else {
                        steel::groove(s, r, radius, t, k);
                    }
                }
                let shown = if *secret {
                    "•".repeat(text.chars().count())
                } else {
                    text.clone()
                };
                let (inset, top) = if one {
                    (self.px(22.0), 0)
                } else {
                    (0, self.px(8.0))
                };
                let (rows, step, _) = self.field(r.w - 2 * inset, &shown, *lines);
                let cursor = if *secret {
                    text.get(..self.cursor)
                        .map_or(0, |a| a.chars().count() * "•".len())
                } else {
                    self.cursor
                };
                if text.is_empty() {
                    let base = if one {
                        r.y + r.h / 2 + (6.0 * self.f) as i32
                    } else {
                        r.y + top + (17.0 * self.f) as i32
                    };
                    self.say(
                        s,
                        r.x + inset,
                        base,
                        r.w - 2 * inset,
                        if one { 16.0 } else { 17.0 },
                        hint,
                        t.text_dim,
                        Weight::Regular,
                        false,
                    );
                }
                for (i, (a, b)) in rows.iter().enumerate() {
                    let base = if one {
                        r.y + r.h / 2 + (6.0 * self.f) as i32
                    } else {
                        r.y + top + i as i32 * step + (17.0 * self.f) as i32
                    };
                    let size = if one { 16.0 } else { 17.0 };
                    let mut part = &shown[*a..*b];
                    let mut from = *a;
                    // Only the end of a long line fits: show where the cursor is.
                    while one
                        && self
                            .text
                            .line(part, size * self.f, Weight::Regular, f32::MAX)
                            .width
                            > (r.w - 2 * inset) as f32
                        && from < cursor
                    {
                        let n = part.chars().next().map_or(0, char::len_utf8);
                        (part, from) = (&part[n..], from + n);
                    }
                    self.say(
                        s,
                        r.x + inset,
                        base,
                        r.w - 2 * inset,
                        size,
                        part,
                        t.text,
                        Weight::Regular,
                        false,
                    );
                    let last = i + 1 == rows.len();
                    if lit
                        && cursor >= from
                        && (cursor < *b || cursor == *b && (last || rows[i + 1].0 > *b))
                    {
                        let x = r.x
                            + inset
                            + self
                                .text
                                .line(
                                    &shown[from..cursor],
                                    size * self.f,
                                    Weight::Regular,
                                    f32::MAX,
                                )
                                .width as i32;
                        s.fill(
                            Rect::new(
                                x,
                                base - (16.0 * self.f) as i32,
                                self.px(2.0).max(2),
                                (21.0 * self.f) as i32,
                            ),
                            solid(t.primary),
                        );
                    }
                }
            }
            Item::Cells {
                cols,
                high,
                gap,
                list,
            } => {
                let g = self.px(*gap);
                let w = (r.w - (cols - 1) * g) / cols;
                let h = if *high == 0.0 { w } else { self.px(*high) };
                for (i, c) in list.iter().enumerate() {
                    let i = i as i32;
                    let c_at = Rect::new(r.x + i % cols * (w + g), r.y + i / cols * (h + g), w, h);
                    if paint {
                        self.cell(s, c, c_at);
                    }
                    if let Some(m) = c.msg {
                        hit(c_at, What::Tap(m), self.px(16.0).min(h / 2) as f32);
                    }
                }
            }
            Item::Buttons(list) => {
                let (h, gap) = (self.px(46.0), self.px(10.0));
                let mut x = r.x + r.w;
                for (name, look, m) in list.iter().rev() {
                    let w = self
                        .text
                        .line(name, 15.0 * self.f, Weight::Medium, r.w as f32)
                        .width as i32
                        + self.px(44.0);
                    x -= w;
                    let b = Rect::new(x, r.y + self.px(4.0), w, h);
                    if paint {
                        self.button(s, name, *look, b);
                    }
                    hit(b, What::Tap(*m), h as f32 / 2.0);
                    x -= gap;
                }
            }
            Item::Meter(v) => {
                // At the foot of the row it belongs to, without a line between them.
                let h = self.px(8.0);
                if paint {
                    steel::row(s, r, round, ends, t.plate, t, k);
                    let y = r.y + if ends.0 { (r.h - h) / 2 } else { 0 };
                    steel::meter(s, Rect::new(r.x + pad, y, r.w - 2 * pad, h), *v, t, k);
                }
            }
            Item::Bubble { text, mine, foot } => {
                if !paint {
                    return;
                }
                let max = r.w * 3 / 4 - self.px(32.0);
                let rows = self
                    .text
                    .wrap(text, 15.0 * self.f, Weight::Regular, max as f32);
                let widest = rows
                    .iter()
                    .map(|(a, b)| {
                        self.text
                            .line(&text[*a..*b], 15.0 * self.f, Weight::Regular, f32::MAX)
                            .width as i32
                    })
                    .max()
                    .unwrap_or(0);
                let step = (21.0 * self.f) as i32;
                let w = widest.max(self.px(24.0)) + self.px(32.0);
                let b = Rect::new(
                    if *mine { r.x + r.w - w } else { r.x },
                    r.y,
                    w,
                    rows.len() as i32 * step + self.px(20.0),
                );
                let (o, i) = (self.px(20.0) as f32, self.px(6.0) as f32);
                let ink = if *mine {
                    steel::lit(s, b, [o, o, i, o], t, k);
                    t.on_primary
                } else {
                    steel::plate(s, b, [o, o, o, i], t.container_high, t, k);
                    t.text
                };
                for (n, (a, z)) in rows.iter().enumerate() {
                    self.say(
                        s,
                        b.x + self.px(16.0),
                        b.y + self.px(10.0) + n as i32 * step + (15.5 * self.f) as i32,
                        b.w,
                        15.0,
                        text[*a..*z].trim_end(),
                        ink,
                        Weight::Regular,
                        false,
                    );
                }
                let l = self
                    .text
                    .line(foot, 12.0 * self.f, Weight::Regular, r.w as f32);
                let x = if *mine {
                    (r.x + r.w) as f32 - l.width - 8.0 * self.k
                } else {
                    r.x as f32 + 8.0 * self.k
                };
                self.text.draw(
                    s,
                    &l,
                    x,
                    (b.y + b.h) as f32 + 14.0 * self.f,
                    solid(t.text_dim),
                );
            }
        }
    }

    pub fn button(&mut self, s: &mut Surface, name: &str, look: Look, b: Rect) {
        let ink = self.face(s, b, b.h as f32 / 2.0, look, false);
        self.say(
            s,
            b.x,
            b.y + b.h / 2 + (5.3 * self.f) as i32,
            b.w,
            15.0,
            name,
            ink,
            Weight::Medium,
            true,
        );
    }

    pub fn cell(&mut self, s: &mut Surface, c: &Cell, r: Rect) {
        let t = self.t;
        let k = self.k;
        let radius = (self.px(20.0) as f32).min(r.h as f32 / 2.0);
        let seen = !c.glyph.is_empty() || c.pic.is_some();
        if let Some(p) = &c.pic {
            let foot = if c.label.is_empty() {
                0
            } else {
                self.px(6.0) + (20.0 * self.f) as i32
            };
            // A shape with nothing at its corners, such as a colour's: whole, and with a ring when it is chosen.
            if p.0.px.first().is_some_and(|p| p >> 24 == 0) {
                let room = r.w.min(r.h - foot);
                let d = room.min(self.px(48.0));
                let at = Rect::new(r.x + (r.w - d) / 2, r.y + (r.h - foot - d) / 2, d, d);
                let m = if c.on { self.px(5.0) } else { 0 };
                if c.on {
                    let hole = Rect::new(at.x + m / 2, at.y + m / 2, d - m, d - m);
                    s.round(at, d as f32 / 2.0, solid(t.text));
                    s.round(hole, hole.w as f32 / 2.0, solid(t.surface));
                }
                self.picture(
                    s,
                    &p.0,
                    Rect::new(at.x + m, at.y + m, d - 2 * m, d - 2 * m),
                    0.0,
                );
                if foot > 0 {
                    let (y, ink) = (
                        r.y + r.h - self.px(6.0),
                        if c.on { t.text } else { t.text_dim },
                    );
                    self.say(s, r.x, y, r.w, 13.0, &c.label, ink, Weight::Medium, true);
                }
                return;
            }
            let m = if c.on { self.px(8.0) } else { 0 };
            self.picture(
                s,
                &p.0,
                Rect::new(r.x + m, r.y + m, r.w - 2 * m, r.h - foot - 2 * m),
                if foot > 0 || m > 0 {
                    self.px(16.0) as f32
                } else {
                    self.px(8.0) as f32
                },
            );
            if foot > 0 {
                self.say(
                    s,
                    r.x,
                    r.y + r.h - self.px(6.0),
                    r.w,
                    13.0,
                    &c.label,
                    t.text,
                    Weight::Regular,
                    true,
                );
            }
            if c.on {
                let d = self.px(26.0);
                let at = Rect::new(r.x + self.px(4.0), r.y + self.px(4.0), d, d);
                steel::raised(s, at, d as f32 / 2.0, t, k);
                self.glyph(
                    s,
                    "check",
                    18.0,
                    r.x + self.px(4.0) + d / 2,
                    r.y + self.px(4.0) + d / 2,
                    t.on_primary,
                );
            }
            return;
        }
        if seen && !c.label.is_empty() {
            // A file: its kind on a plate and its name below.
            let foot = self.px(6.0) + (20.0 * self.f) as i32;
            let p = Rect::new(r.x, r.y, r.w, r.h - foot);
            let round = [self.px(20.0) as f32; 4];
            let ink = if c.on {
                steel::lit(s, p, round, t, k);
                t.on_primary
            } else {
                steel::plate(s, p, round, t.plate, t, k);
                t.text
            };
            self.glyph(
                s,
                if c.on { "check" } else { c.glyph },
                32.0,
                p.x + p.w / 2,
                p.y + p.h / 2,
                ink,
            );
            self.say(
                s,
                r.x,
                r.y + r.h - self.px(6.0),
                r.w,
                13.0,
                &c.label,
                t.text,
                Weight::Regular,
                true,
            );
            return;
        }
        // Single characters and days sit on a circle or pill, longer texts on a card.
        let card = c.text.is_empty() && !seen;
        let p = if card || r.w < r.h || r.h >= self.px(56.0) && !c.text.is_empty() || seen {
            r
        } else {
            let d = r.h.min(r.w);
            Rect::new(r.x + (r.w - d) / 2, r.y, d, d)
        };
        let round = if card {
            radius
        } else {
            p.h.min(p.w) as f32 / 2.0
        };
        let ink = self.face(s, p, round, c.look, c.on && c.pic.is_none());
        if seen {
            return self.glyph(s, c.glyph, 26.0, r.x + r.w / 2, r.y + r.h / 2, ink);
        }
        if card {
            let (m, step) = (self.px(14.0), (20.0 * self.f) as i32);
            let most = ((r.h - 2 * m) / step).max(1) as usize;
            for (i, (a, b)) in self
                .text
                .wrap(
                    &c.label,
                    14.5 * self.f,
                    Weight::Regular,
                    (r.w - 2 * m) as f32,
                )
                .into_iter()
                .take(most)
                .enumerate()
            {
                self.say(
                    s,
                    r.x + m,
                    r.y + m + i as i32 * step + (14.0 * self.f) as i32,
                    r.w - 2 * m,
                    14.5,
                    c.label[a..b].trim_end(),
                    ink,
                    Weight::Regular,
                    false,
                );
            }
            return;
        }
        let size = if r.h >= self.px(56.0) { 24.0 } else { 15.0 };
        let up = if c.label.is_empty() {
            size * 0.36
        } else {
            size * 0.1
        };
        self.say(
            s,
            r.x,
            r.y + r.h / 2 + (up * self.f) as i32,
            r.w,
            size,
            &c.text,
            ink,
            match c.look {
                Look::Faint => Weight::Regular,
                _ if size > 20.0 => Weight::Strong,
                _ => Weight::Medium,
            },
            true,
        );
        if !c.label.is_empty() {
            self.say(
                s,
                r.x,
                r.y + r.h / 2 + (size * 0.1 + 15.0) as i32 * self.f as i32,
                r.w,
                11.0,
                &c.label,
                if c.on { t.on_primary } else { t.text_dim },
                Weight::Regular,
                true,
            );
        }
        let (d, n) = (self.px(4.0), c.dots.min(3) as i32);
        for i in 0..n {
            let x = r.x + (r.w - n * d - (n - 1) * d / 2) / 2 + i * d * 3 / 2;
            s.round(
                Rect::new(x, p.y + p.h - d * 2, d, d),
                d as f32 / 2.0,
                solid(if c.on { t.on_primary } else { t.primary }),
            );
        }
    }
}

/// Rows, sliders and chips next to each other look like one card.
pub fn joins(i: &Item) -> bool {
    matches!(i, Item::Row(_) | Item::Slide { .. } | Item::Meter(_))
        || matches!(i, Item::Chips { title, .. } if !title.is_empty())
}

/// Large text is a title.
fn big(size: f32) -> Weight {
    if size >= 20.0 {
        Weight::Strong
    } else {
        Weight::Regular
    }
}

/// How far below an item the next one starts, in dp: `last` when the card ends with it.
pub fn gap(i: &Item, last: bool) -> f32 {
    if joins(i) && !last { 0.0 } else { GAP }
}

pub fn ends_of(body: &[Item], i: usize) -> (bool, bool) {
    (
        i == 0 || body.get(i - 1).is_none_or(|b| !joins(b)),
        body.get(i + 1).is_none_or(|n| !joins(n)),
    )
}

pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    [16, 8, 0].iter().fold(0, |o, s| {
        let (x, y) = ((a >> s & 255) as f32, (b >> s & 255) as f32);
        o | ((x + (y - x) * t) as u32) << s
    })
}

/// A rounded bar, filled as far as `v`, with a glyph at its start.
pub fn slider(s: &mut Surface, r: Rect, v: f32, glyph: &str, t: &Theme, k: f32) {
    steel::slider(s, r, r.h as f32 / 2.0, v, t, k);
    if !glyph.is_empty() {
        let g = icons::glyph(glyph, (22.0 * k) as i32, t.on_primary);
        s.draw(
            &g,
            g.bounds(),
            r.x + (r.h - g.w) / 2,
            r.y + (r.h - g.h) / 2,
            1.0,
        );
    }
}
