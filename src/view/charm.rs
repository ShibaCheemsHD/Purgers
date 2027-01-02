//! La luce fra le mani di chi prega, vista dai propri occhi. Niente oggetti (Marco, 02/01/2027): la Grazia si accende sui
//! polpastrelli e fra i palmi, del colore del miracolo scelto, e parte col gesto. Le pose stanno in `prayer.rs`, i gesti in
//! `own.rs`; qui si legge solo dove sono le mani.
use super::burst::{Card, Cloud, Kind, Lay, Mote};
use super::motion::span;
use super::own::{Charm, Sight};
use super::suit::PALM;
use super::{Look, View};
use crate::sim::deck::Wonder;
use bevy::prelude::*;
use std::f32::consts::PI;

/// Le mani e il miracolo, da dare a chi disegna; le mani nello spazio di chi guarda, `root` le porta nel mondo.
#[derive(Clone)]
pub struct Held {
    pub charm: Charm,
    pub root: Transform,
    pub hand: [Transform; 2],
    pub tips: [[Vec3; 5]; 2],
    pub fore: Transform,
}
impl Held {
    pub fn of(o: &Sight, root: Transform) -> Option<Held> {
        Some(Held { charm: o.charm.clone()?, root, hand: o.hand, tips: o.tips, fore: o.fore[1] })
    }
}

const HOLY: Vec4 = vec4(4.6, 2.9, 0.85, 1.0);
const WHITE: Vec4 = vec4(6.0, 5.2, 3.8, 1.0);
const GILT: Vec4 = vec4(2.7, 1.15, 0.10, 1.0);
const OMEN: Vec4 = vec4(4.6, 0.34, 0.12, 1.0);

/// Il colore della Grazia per quel miracolo: oro, e chi ha un elemento lo tinge.
fn tint(w: Wonder) -> Vec4 {
    match w {
        Wonder::Star | Wonder::Pillar | Wonder::Chariot => vec4(4.8, 1.55, 0.22, 1.0),
        Wonder::Wire | Wonder::Swap | Wonder::Rush | Wonder::Dive => vec4(1.5, 2.6, 4.8, 1.0),
        Wonder::Spill | Wonder::Locusts | Wonder::Tares => vec4(1.9, 2.9, 0.30, 1.0),
        Wonder::Blood | Wonder::Stigmata | Wonder::Crows => OMEN,
        Wonder::Lazarus | Wonder::Shield | Wonder::Ray => WHITE * 0.8,
        _ => HOLY,
    }
}

struct Pen<'a> {
    root: Transform,
    cloud: &'a mut Cloud,
}
impl Pen<'_> {
    fn strip(&mut self, kind: Kind, a: Vec3, b: Vec3, r: f32, color: Vec4, age: f32, seed: f32) {
        // una riga di luce che si spegne si assottiglia: scurendosi e basta diventerebbe un segno nero
        let dim = if kind == Kind::Beam { (color.truncate().max_element() / 1.8).min(1.0) } else { 1.0 };
        if dim < 0.02 {
            return;
        }
        let (r, color) = (r * dim, (color.truncate() / dim).extend(color.w));
        let (d, at) = (b - a, (a + b) * 0.5);
        if d.length() < 0.002 || r < 0.0003 || !d.is_finite() || at.z > -0.05 {
            return;
        }
        let side = d.cross(at).normalize_or(d.any_orthonormal_vector());
        self.card(kind, at, d * 0.5, side * r, color, age, d.length() / r, seed);
    }
    fn card(&mut self, kind: Kind, at: Vec3, x: Vec3, y: Vec3, color: Vec4, age: f32, heat: f32, seed: f32) {
        let turn = |v: Vec3| self.root.rotation * (v * self.root.scale);
        self.cloud.cards.push(Card { kind, at: self.root.transform_point(at), x: turn(x), y: turn(y), color, age: age.clamp(0.0, 1.0), heat, seed: seed.fract().abs() });
    }
    fn face(&mut self, kind: Kind, at: Vec3, r: f32, color: Vec4, age: f32, seed: f32) {
        if r > 0.0005 && at.z < -0.05 {
            self.card(kind, at, Vec3::X * r, Vec3::Y * r, color, age, 0.0, seed);
        }
    }
    fn glow(&mut self, at: Vec3, r: f32, color: Vec4) {
        self.face(Kind::Glow, at, r, color, 0.3, 0.5);
    }
    /// Una linea spezzata di luce che passa per tutti i punti.
    fn line(&mut self, kind: Kind, path: &[Vec3], r: impl Fn(f32) -> f32, color: Vec4) {
        let n = path.len().max(2) - 1;
        for (k, p) in path.windows(2).enumerate() {
            let u = (k as f32 + 0.5) / n as f32;
            // un poco sovrapposti, o alle giunture si vede il taglio
            let over = (p[1] - p[0]) * 0.12;
            self.strip(kind, p[0] - over, p[1] + over, r(u), color, 0.0, 0.37 + 0.1 * k as f32);
        }
    }
    /// Un granello che vola via da solo.
    fn fly(&mut self, kind: Kind, at: Vec3, vel: Vec3, size: f32, life: f32, fall: f32, color: Vec4) {
        let m = Cloud::plain(kind, self.root.transform_point(at), self.root.rotation * (vel * self.root.scale), (size * 0.6, size * 0.35), life, color);
        self.cloud.add(Mote { lay: Lay::Along(if kind == Kind::Quill { 0.0 } else { 0.018 }), drag: 1.4, fall, ..m });
    }
    fn odds(&mut self, k: f32) -> bool {
        self.cloud.r() < k
    }
}

/// Disegna la luce. `dt` serve a far partire i granelli allo stesso ritmo a qualunque velocità.
pub fn draw(d: &Held, dt: f32, cloud: &mut Cloud) {
    let mut p = Pen { root: d.root, cloud };
    let Charm { wonder, grown, gone, hot, now, trail, ref ink } = d.charm;
    let r = gone.unwrap_or(0.0);
    // palmi e dove guardano: 0 destra, 1 sinistra
    let palm = d.hand.map(|t| t.transform_point(PALM));
    let face = [d.hand[0].rotation * Vec3::NEG_X, d.hand[1].rotation * Vec3::X];
    let tips = d.tips[1];
    // senza Grazia le mani restano spente; partito il miracolo, la luce se ne va con lui
    let lit = (if hot { 1.0 } else { 0.18 }) * span(grown, 0.35, 1.0) * (1.0 - span(r, 0.35, 1.0));
    let (hue, rate) = (tint(wonder), dt * 60.0);
    let beat = 1.0 + 0.14 * (now * 3.1).sin();
    for side in 0..2 {
        for (n, tip) in d.tips[side].iter().enumerate() {
            p.glow(*tip, 0.013 * (1.0 + 0.3 * (now * 4.0 + n as f32 * 1.3).sin()), hue * 0.55 * lit);
        }
        let at = palm[side] + face[side] * 0.045;
        p.glow(at, 0.070 * beat, hue * 0.30 * lit);
        if p.odds(0.22 * rate * lit) {
            let v = p.cloud.s() * 0.10 + Vec3::Y * 0.22 + face[side] * 0.10;
            p.fly(Kind::Spark, at, v, 0.0045, 0.7, -0.3, hue);
        }
    }
    // dove le mani si cercano, la luce passa dall'una all'altra
    let gap = palm[0].distance(palm[1]);
    let near = 1.0 - span(gap, 0.18, 0.55);
    if near > 0.0 {
        let mid = (palm[0] + palm[1]) * 0.5;
        p.glow(mid, (0.05 + 0.25 * gap) * beat, hue * 0.40 * lit * near);
        if gap > 0.13 {
            for n in 0..5 {
                let (a, b) = (d.tips[0][n], d.tips[1][n]);
                let bow = Vec3::Y * 0.02 * (now * (5.0 + n as f32) + n as f32).sin();
                p.line(Kind::Beam, &[a, (a + b) * 0.5 + bow, b], |_| 0.0022, hue * 0.5 * lit * near);
            }
        }
    }
    match wonder {
        Wonder::Circle => {
            let done = span(r, 0.84, 1.00);
            // il cerchio resta in aria dove il dito è passato, storto quanto l'ha fatto lui, e il palmo lo spinge via
            let path: Vec<Vec3> = ink.iter().filter(|i| (0.13..0.66).contains(&i.0)).map(|i| i.1).collect();
            if path.len() > 2 {
                let c = path.iter().sum::<Vec3>() / path.len() as f32;
                let u = ((r - 0.86) / 0.30).clamp(0.0, 1.0);
                let k = 1.0 + 1.8 * u;
                let on = |q: Vec3, k: f32| c + (q - c) * k + vec3(-c.x, 0.03, -5.0) * u * u;
                let ring: Vec<Vec3> = path.iter().map(|q| on(*q, k)).collect();
                p.line(Kind::Beam, &ring, |_| 0.022 * (1.0 + 2.0 * u), GILT * 1.3 * (1.0 - u));
                p.line(Kind::Beam, &ring, |_| 0.010 * (1.0 + 2.0 * u), WHITE * (1.0 - done * 0.4) * (1.0 - u));
                let seal = span(r, 0.63, 0.76);
                if seal > 0.0 {
                    let inner: Vec<Vec3> = path.iter().map(|q| on(*q, k * 0.70 * seal)).collect();
                    p.line(Kind::Beam, &inner, |_| 0.0045, HOLY * 0.6 * (1.0 - u));
                    for j in 0..8 {
                        let q = path[j * (path.len() - 1) / 8];
                        p.strip(Kind::Beam, on(q, k * 0.70 * seal), on(q, k), 0.0045, HOLY * 0.6 * (1.0 - u), 0.0, 0.2);
                    }
                }
            }
        }
        Wonder::Stigmata => {
            // la ferita resta nell'aria dove le dita sono passate: il taglio in giù, poi quello di traverso; il palmo la manda via
            let u = ((r - 0.84) / 0.26).clamp(0.0, 1.0);
            let hue = OMEN * (1.0 - u) * (1.0 + 0.2 * (now * 31.0).sin());
            for (from, to) in [(0.14, 0.31), (0.46, 0.63)] {
                let cut: Vec<Vec3> = ink.iter().filter(|i| (from..to).contains(&i.0)).map(|i| i.1).collect();
                if cut.len() < 2 || u >= 1.0 {
                    continue;
                }
                let c = vec3(-0.10, 0.03, -0.78);
                let cut: Vec<Vec3> = cut.iter().map(|q| c + (*q - c) * (1.0 + 1.6 * u) + vec3(0.10, 0.0, -6.0) * u * u).collect();
                p.line(Kind::Beam, &cut, |v| 0.024 * (1.0 + u) * (v * PI).sin().sqrt(), hue * 0.7);
                p.line(Kind::Beam, &cut, |v| 0.010 * (1.0 + u) * (v * PI).sin().sqrt(), vec4(6.0, 2.4, 1.2, 1.0) * (1.0 - u));
                if r < to && p.odds(0.9 * rate) {
                    let v = p.cloud.s() * 0.7;
                    p.fly(Kind::Spark, cut[cut.len() - 1], v, 0.006, 0.35, 2.0, OMEN);
                }
            }
        }
        _ => {}
    }
    // la scia delle dita quando corrono: senza, uno strappo di tre fotogrammi non si vede
    let fast = trail[0].zip(trail[3]).map_or(0.0, |(a, b)| a.distance(b));
    if gone.is_some() && fast > 0.07 && !matches!(wonder, Wonder::Circle | Wonder::Stigmata) {
        let path: Vec<Vec3> = trail.iter().take(9).map_while(|t| *t).collect();
        if path.len() > 2 {
            p.line(Kind::Beam, &path, |u| 0.012 * (1.0 - u), GILT * 0.35 * ((fast - 0.07) * 8.0).min(1.0));
        }
    }
}

pub fn show(look: Res<Look>, view: Res<View>, time: Res<Time>, mut cloud: ResMut<Cloud>) {
    let Some(d) = &look.charm else { return };
    if view.sim.players[0].hp > 0.0 {
        draw(d, time.delta_secs().min(0.05), &mut cloud);
    }
}
