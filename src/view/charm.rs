//! Ciò che le mani tengono mentre si chiama un miracolo, visto dai propri occhi: ogni miracolo ha la sua cosa, che nasce fra le
//! dita, vive finché si mira e parte col gesto. Le pose stanno in `own.rs` (`gesture`); qui si legge solo dove sono le mani, così
//! il filo resta attaccato ai polpastrelli e il corvo alle nocche qualunque cosa facciano.
use super::burst::{Card, Cloud, Kind, Lay, Mote};
use super::flock::{Model, Poise, Wings};
use super::motion::span;
use super::own::{Charm, Sight};
use super::suit::PALM;
use super::{Look, View};
use crate::sim::deck::Wonder;
use crate::sim::hand::CALL;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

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
const FLAME: Vec4 = vec4(2.4, 0.62, 0.06, 1.0);
const CORE: Vec4 = vec4(5.2, 2.5, 0.50, 1.0);
const STORM: Vec4 = vec4(1.1, 2.3, 4.6, 1.0);
const TOXIN: Vec4 = vec4(0.92, 1.70, 0.02, 1.0);
const BILE: Vec4 = vec4(0.36, 0.92, 0.05, 1.0);
const GORE: Vec4 = vec4(0.40, 0.012, 0.018, 1.0);
const OMEN: Vec4 = vec4(4.6, 0.34, 0.12, 1.0);
const BRIAR: Vec4 = vec4(0.085, 0.040, 0.046, 1.0);
const PENNA: Vec4 = vec4(0.92, 0.88, 0.78, 1.0);
const AIR: Vec4 = vec4(0.80, 0.80, 0.74, 0.62);

/// Un numero da 0 a 1 che per `n` è sempre lo stesso.
fn h(n: usize, k: f32) -> f32 {
    ((n as f32 * 12.9898 + k * 78.233).sin() * 43758.547).rem_euclid(1.0)
}
/// Va oltre e torna: come nasce ciò che spunta.
fn pop(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.7 * x * x * x + 1.7 * x * x
}

struct Pen<'a> {
    root: Transform,
    cloud: &'a mut Cloud,
    near: &'a mut Vec<(Model, Transform)>,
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
    fn put(&mut self, m: Model, t: Transform) {
        if t.scale.min_element() > 0.002 {
            self.near.push((m, self.root * t));
        }
    }
    fn odds(&mut self, k: f32) -> bool {
        self.cloud.r() < k
    }
}

/// Disegna ciò che le mani tengono. `dt` serve a far partire i granelli allo stesso ritmo a qualunque velocità.
pub fn draw(d: &Held, dt: f32, cloud: &mut Cloud, near: &mut Vec<(Model, Transform)>) {
    let mut p = Pen { root: d.root, cloud, near };
    let Charm { wonder, grown, gone, hot, now, trail, ref ink } = d.charm;
    let r = gone.unwrap_or(0.0);
    let held = gone.is_none();
    // palmi, dove guardano e dove puntano le dita: 0 destra, 1 sinistra
    let palm = d.hand.map(|t| t.transform_point(PALM));
    let face = [d.hand[0].rotation * Vec3::NEG_X, d.hand[1].rotation * Vec3::X];
    let ahead = d.hand.map(|t| t.rotation * Vec3::NEG_Y);
    let (l, up, fore) = (palm[1], face[1], ahead[1]);
    let tips = d.tips[1];
    let grow = pop(span(grown, 0.45, 1.0));
    // senza Grazia ciò che si tiene è spento
    let lit = if hot { 1.0 } else { 0.25 };
    let rate = dt * 60.0;
    // dove finisce ciò che si lancia: davanti, lontano, sul mirino
    let away = |from: Vec3, u: f32, arc: f32| from.lerp(vec3(0.0, 0.05, -9.0), u) + Vec3::Y * arc * u * (1.0 - u) * 4.0;
    match wonder {
        Wonder::Hand => {
            // i fili: tesi finché le dita li tengono, poi strappati giù e molli
            let snap = span(r, CALL + 0.02, CALL + 0.16);
            if snap < 1.0 {
                for (n, tip) in tips.iter().enumerate() {
                    let high = vec3(tip.x * 1.9 - 0.05 + 0.10 * (n as f32 - 2.0), 1.35, -1.25);
                    let sag = 0.010 * (now * (17.0 + n as f32) + n as f32).sin() + 0.09 * snap * (now * 60.0 + n as f32 * 2.0).sin();
                    let path: Vec<Vec3> = (0..=10).map(|k| k as f32 / 10.0).map(|u| tip.lerp(high, u * grown) + vec3(sag, 0.0, 0.0) * (u * PI).sin()).collect();
                    p.line(Kind::Beam, &path, |u| 0.0045 * (1.0 - 0.4 * u), HOLY * 0.75 * lit * (1.0 - snap));
                    p.glow(*tip, 0.016, HOLY * 0.5 * lit * (1.0 - snap));
                    // una perla di luce che scende lungo il filo
                    let u = (1.0 - (now * 0.7 + h(n, 1.0)).fract()) * grown;
                    p.glow(tip.lerp(high, u), 0.018, HOLY * 0.8 * lit * (1.0 - snap));
                }
            }
            if (CALL..CALL + 0.10).contains(&r) {
                p.face(Kind::Flare, l + fore * 0.06, 0.32, HOLY, (r - CALL) / 0.10, 0.4);
            }
            if r > CALL && r < CALL + 0.4 && p.odds(0.7 * rate) {
                let v = p.cloud.any() * 0.5;
                p.fly(Kind::Spark, l, v + Vec3::Y * 0.4, 0.006, 0.5, 2.0, HOLY);
            }
        }
        Wonder::Star => {
            const GO: f32 = 0.41;
            let fist = span(r, 0.05, 0.11);
            let hover = l + up * (0.105 + 0.018 * (now * 4.6).sin()) * (1.0 - fist) + up * 0.02 * fist + fore * 0.02;
            let u = ((r - GO) / 0.22).clamp(0.0, 1.0);
            let at = away(hover, u * u * 0.6 + u * 0.4, 0.10);
            if u < 1.0 {
                let size = 0.043 * grow * (1.0 - 0.35 * fist * (1.0 - u));
                let spin = Quat::from_euler(EulerRot::YXZ, now * 2.6 + r * 30.0 * u, now * 1.7, 0.0);
                p.put(Model::Coal, Transform { translation: at, rotation: spin, scale: Vec3::splat(size) });
                p.glow(at, 0.16 * grow, FLAME * 0.55 * lit);
                // lingue di fuoco che lo avvolgono; in volo fanno la coda
                let back = if u > 0.0 { (hover - at).normalize_or(Vec3::Y) } else { Vec3::Y };
                for k in 0..4 {
                    let a = k as f32 * TAU / 4.0 + now * 1.3;
                    let off = vec3(a.cos(), 0.3 * a.sin(), a.sin()) * size * 0.7;
                    let tall = size * (2.0 + 1.1 * (now * 11.0 + k as f32 * 2.0).sin()) * (1.0 + 5.0 * u);
                    p.strip(Kind::Blaze, at + off - back * size * 0.4, at + off * 0.5 + back * tall, size * 0.75, FLAME * lit, 0.15, h(k, 3.0));
                }
                if p.odds(0.45 * rate * lit) {
                    let v = p.cloud.s() * 0.2 + Vec3::Y * 0.5 - fore * 0.6 * fist;
                    p.fly(Kind::Spark, at, v, 0.006, 0.6, -0.6, CORE);
                }
            }
            // nel pugno la luce scappa fra le dita
            if fist > 0.0 && r < GO {
                for t in &tips[..4] {
                    p.glow(l.lerp(*t, 0.8), 0.045, FLAME * 0.8 * fist);
                }
            }
            if (GO..GO + 0.09).contains(&r) {
                p.face(Kind::Star, l + fore * 0.12, 0.26, CORE, (r - GO) / 0.09, 0.2);
            }
        }
        Wonder::Pillar => {
            // fra i palmi: schiacciata, si fa bassa e bianca; aperta, sale fino a uscire dal quadro
            let mid = (palm[0] + l) * 0.5;
            let gap = palm[0].distance(l);
            let (tall, wide) = match r {
                _ if held => (0.16 + 0.03 * (now * 9.0).sin(), (gap * 0.34).min(0.075)),
                r if r < 0.14 => (0.16 - 0.09 * r / 0.14, 0.05),
                r => (0.07 + 1.30 * span(r, 0.14, 0.52), 0.05 + 0.10 * span(r, 0.30, 0.60)),
            };
            let out = span(r, 0.60, 0.92);
            let foot = mid - Vec3::Y * (0.075 + 0.12 * span(r, 0.2, 0.5));
            let force = lit * (1.0 - out);
            let k = grow * (1.0 - out);
            if k > 0.02 {
                p.strip(Kind::Blaze, foot, foot + Vec3::Y * tall * 1.5 * grow, wide * 1.5 * k, FLAME * force, 0.1 + 0.6 * out, 0.31);
                p.strip(Kind::Pyre, foot, foot + Vec3::Y * tall * grow, wide * k, vec4(2.5, 0.72, 0.10, 1.0) * force, out, 0.12);
                p.strip(Kind::Pyre, foot, foot + Vec3::Y * tall * 0.7 * grow, wide * 0.5 * k, vec4(3.6, 1.7, 0.40, 1.0) * force, out, 0.6);
                p.glow(foot + Vec3::Y * 0.06, 0.17 * k, FLAME * 0.6 * force);
            }
            if p.odds(if held { 0.35 } else { 0.9 } * rate * force) {
                let v = p.cloud.s() * 0.15 + Vec3::Y * if held { 0.5 } else { 1.8 };
                p.fly(Kind::Spark, foot + Vec3::Y * 0.04, v, 0.006, 0.6, -0.8, CORE);
            }
        }
        Wonder::Spill => {
            const GO: f32 = 0.34;
            let left = 1.0 - span(r, GO - 0.06, GO + 0.10);
            let slosh = Quat::from_rotation_z(0.16 * (now * 3.4).sin()) * Quat::from_rotation_x(0.16 * (now * 3.4).cos());
            if left > 0.02 {
                // la pozza sta in piano anche se la mano si inclina
                let at = l + up * 0.034 + fore * 0.012;
                p.put(Model::Ooze, Transform { translation: at, rotation: slosh, scale: vec3(0.056, 0.036, 0.064) * grow * left });
                p.glow(at + Vec3::Y * 0.03, 0.12, BILE * 0.45 * lit * grow);
                for k in 0..3 {
                    let t = (now * 1.1 + h(k, 5.0)).fract();
                    let off = vec3(h(k, 6.0) - 0.5, 0.0, h(k, 7.0) - 0.5) * 0.07;
                    p.face(Kind::Bubble, at + off + Vec3::Y * (0.022 + 0.02 * t), (0.006 + 0.016 * t) * left * grow, BILE * lit, t, h(k, 8.0));
                }
                // cola fra le dita
                if p.odds(0.16 * rate * grow) {
                    let n = (p.cloud.r() * 3.99) as usize;
                    p.fly(Kind::Drop, l.lerp(tips[n], 0.45) - up * 0.03, Vec3::NEG_Y * 0.1, 0.010, 0.7, 5.0, TOXIN);
                }
            }
            if (GO - 0.10..GO + 0.24).contains(&r) {
                // lo schizzo: un ventaglio che segue la mano
                let u = (r - GO + 0.10) / 0.34;
                for k in 0..5 {
                    let s = k as f32 / 4.0;
                    let to = vec3(0.30 - 1.5 * s, 0.10 + 0.14 * (s * PI).sin(), -1.9) * (0.35 + 1.1 * u);
                    let start = l.lerp(to, 0.10 + 0.5 * u);
                    p.strip(Kind::Flood, start, to, 0.075 * (1.0 - u * 0.6), TOXIN, 0.15 + 0.8 * u, h(k, 9.0));
                }
                for _ in 0..(2.0 * rate).ceil() as usize {
                    let v = vec3(-1.6 + 2.6 * p.cloud.r(), 0.4 + 0.8 * p.cloud.r(), -2.4);
                    p.fly(Kind::Drop, l + fore * 0.08, v, 0.014, 0.6, 5.0, TOXIN);
                }
            }
            if r > GO + 0.2 && p.odds(0.3 * rate) {
                p.fly(Kind::Drop, tips[1], vec3(0.0, -0.4, -0.2), 0.009, 0.5, 5.0, TOXIN);
            }
        }
        Wonder::Ray => {
            const GO: f32 = 0.22;
            let mid = (palm[0] + l) * 0.5 + fore * 0.03;
            let gap = palm[0].distance(l);
            if r < GO {
                // luce compressa: esce a lame dalle fessure
                let squeeze = span(r, 0.02, 0.18);
                let beat = 1.0 + 0.25 * (now * 13.0).sin();
                p.glow(mid, (0.11 + 0.10 * squeeze) * beat * grown, HOLY * (0.55 + 0.7 * squeeze) * lit);
                for k in 0..7 {
                    let a = PI * (0.08 + 0.84 * k as f32 / 6.0) + 0.07 * (now * 2.0 + k as f32).sin();
                    let long = (0.15 + 0.10 * h(k, 2.0) + 0.05 * (now * (5.0 + k as f32)).sin()) * grow * (1.0 + 0.9 * squeeze);
                    let d = vec3(a.cos(), a.sin(), 0.0);
                    p.strip(Kind::Beam, mid + d * 0.03, mid + d * long, 0.0055 + 0.004 * squeeze, HOLY * 0.8 * lit, 0.0, h(k, 4.0));
                }
                p.face(Kind::Glow, mid, gap * 0.6 * grow, CORE * lit, 0.2, 0.1);
            } else if r < 0.80 {
                let u = 1.0 - span(r, 0.52, 0.80);
                let from = mid + vec3(0.0, 0.02, -0.03);
                p.strip(Kind::Lance, from, vec3(0.0, 0.03, -14.0), 0.085 * u * (1.0 + 0.12 * (now * 70.0).sin()), vec4(1.75, 0.98, 0.22, 1.0), 1.0 - u, 0.31);
                p.glow(from, 0.26 * u, HOLY * 0.9 * u);
                if r < GO + 0.08 {
                    p.face(Kind::Flare, from, 0.42, HOLY, (r - GO) / 0.08, 0.7);
                }
                for side in 0..2 {
                    for t in &d.tips[side][..4] {
                        p.glow(*t, 0.022, HOLY * 0.6 * u);
                    }
                }
                if p.odds(0.8 * rate * u) {
                    let v = p.cloud.s() * 0.9 + Vec3::Z * 0.4;
                    p.fly(Kind::Spark, from, v, 0.006, 0.4, 0.0, HOLY);
                }
            }
        }
        Wonder::Rubble => {
            const GO: f32 = 0.79;
            let mid = (palm[0] + l) * 0.5;
            let u = ((r - GO) / 0.26).clamp(0.0, 1.0);
            let load = span(r, 0.0, 0.18) * (1.0 - span(r, 0.18, 0.40));
            for k in 0..7 {
                let a = now * (0.9 + 0.5 * h(k, 1.0)) + k as f32 * 0.9;
                let far = 0.05 + 0.13 * h(k, 2.0);
                let off = vec3(a.cos() * far * 1.5, 0.12 + 0.07 * h(k, 3.0) + 0.016 * (now * 2.2 + k as f32).sin() - 0.07 * load, a.sin() * far * 0.6);
                // salgono da sotto, uno dopo l'altro
                let born = pop(span(grown, 0.25 + 0.08 * k as f32, 0.55 + 0.07 * k as f32));
                let at = mid + off + Vec3::NEG_Y * 0.35 * (1.0 - born);
                let at = away(at, (u * (0.8 + 0.4 * h(k, 5.0))).min(1.0), 0.06);
                if born > 0.02 && u < 0.98 {
                    let spin = Quat::from_euler(EulerRot::YXZ, now * (1.0 + h(k, 4.0)) + u * 9.0, now * 0.8 + k as f32, 0.0);
                    p.put(Model::Stone(k as u8 % 3), Transform { translation: at, rotation: spin, scale: Vec3::splat((0.024 + 0.034 * h(k, 6.0)) * born) });
                }
            }
            if u == 0.0 {
                p.glow(mid + Vec3::Y * 0.10, 0.22 * grown, vec4(2.0, 1.1, 0.35, 1.0) * 0.30 * lit);
                if p.odds(0.5 * rate) {
                    let v = vec3(p.cloud.r() - 0.5, -0.5, 0.0) * 0.3;
                    let off = p.cloud.s() * vec3(0.16, 0.03, 0.08);
                    p.fly(Kind::Spark, mid + off + Vec3::Y * 0.08, v, 0.005, 0.5, 2.0, vec4(0.30, 0.20, 0.11, 1.0));
                }
            }
        }
        Wonder::Wire => {
            const GO: f32 = 0.66;
            let ends = [0, 1].map(|n| (d.tips[n][0] + d.tips[n][4]) * 0.5);
            let far = ends[0].distance(ends[1]);
            let hum = 1.0 + 0.5 * span(r, 0.24, 0.50);
            if r < GO && grown > 0.35 {
                // vibra come una corda pizzicata, e più è teso meno si piega
                let slack = 0.045 * (1.0 - (far / 0.8).min(1.0));
                let path: Vec<Vec3> = (0..=14)
                    .map(|k| k as f32 / 14.0)
                    .map(|u| {
                        let w = (u * PI).sin();
                        let buzz = (now * 83.0).sin() * (u * TAU).sin() * 0.006 + (now * 47.0).sin() * w * 0.005;
                        ends[1].lerp(ends[0], u) + vec3(0.0, buzz * hum - slack * w, 0.0)
                    })
                    .collect();
                p.line(Kind::Beam, &path, |_| 0.0055 * hum, STORM * 1.1 * lit);
                for k in 0..2 {
                    let seed = h((now * 22.0) as usize + k * 31, 1.0);
                    p.strip(Kind::Bolt, ends[1], ends[0], 0.030 * hum + 0.02 * far, STORM * 0.7 * lit, 0.2 + 0.4 * seed, seed);
                }
                for e in ends {
                    p.glow(e, 0.045 * hum, STORM * 0.7 * lit);
                }
                if p.odds(0.5 * rate * hum * lit) {
                    let u = p.cloud.r();
                    let v = p.cloud.any() * 0.8;
                    p.fly(Kind::Spark, ends[1].lerp(ends[0], u), v, 0.005, 0.25, 1.0, STORM * 1.4);
                }
            } else if r < GO + 0.20 && r >= GO {
                // frustato via: un arco che si allarga correndo avanti
                let u = (r - GO) / 0.20;
                let path: Vec<Vec3> = (0..=12)
                    .map(|k| k as f32 / 12.0 * 2.0 - 1.0)
                    .map(|x| vec3(x * (0.5 + 2.4 * u), 0.02 + 0.05 * (x * 9.0 + now * 50.0).sin(), -1.0 - 6.0 * u - 0.8 * u * (1.0 - x * x)))
                    .collect();
                p.line(Kind::Beam, &path, |_| 0.02 + 0.03 * u, STORM * (1.0 - u * 0.5));
                p.line(Kind::Bolt, &path, |_| 0.10 + 0.1 * u, STORM * (1.0 - u));
            }
        }
        Wonder::Crows => {
            const GO: f32 = 0.37;
            // le nocche: il dorso, verso le dita
            let back = d.hand[1].rotation * Vec3::NEG_X;
            let perch = l + back * 0.052 + fore * 0.035;
            let u = ((r - GO) / 0.55).clamp(0.0, 1.0);
            // arriva dall'alto e si posa
            let land = span(grown, 0.15, 0.62);
            let at = perch + vec3(-0.35, 0.45, 0.15) * (1.0 - land) * (1.0 - land);
            let at = at + vec3(0.35 * u, 0.12 * u + 0.50 * u * u, -5.5 * u * u - 0.4 * u);
            let fuss = ((now * 1.1).sin() * 4.0 - 3.0).max(0.0);
            let scare = span(r, 0.04, 0.16);
            let open = (1.0 - span(grown, 0.62, 0.95)).max(0.85 * fuss).max(scare);
            let flap = if u > 0.0 { (r - GO) * 26.0 } else { now * 24.0 };
            let beat = flap.sin();
            let w = Wings { arm: if open > 0.05 { 0.25 + 0.75 * beat * open } else { -0.50 }, hand: 0.35 * (flap - 0.9).sin() * open - 0.3 * (1.0 - open), fold: 1.0 - open };
            // guarda in giro a scatti, e accovacciandosi prima del lancio punta davanti
            let peek = (((now * 0.9).floor() * 7.3).sin() * 0.9) * (1.0 - scare) * land;
            let turn = Quat::from_rotation_y(0.55 * (1.0 - scare) + peek * 0.5 - 0.1 * u) * Quat::from_rotation_x(0.10 - 0.25 * scare + 0.5 * u) * Quat::from_rotation_z(-0.2 * u);
            if u < 1.0 {
                let size = 0.23 * (0.5 + 0.5 * land);
                super::flock::perched(p.near, p.root * Transform { translation: at - Vec3::Y * 0.02 * scare * (1.0 - span(r, GO - 0.05, GO)), rotation: turn, scale: Vec3::splat(size) }, w);
            }
            if (GO..GO + 0.12).contains(&r) || fuss > 0.5 && p.odds(0.05 * rate) {
                let v = p.cloud.s() * 0.6 + vec3(0.0, 0.3, -0.5);
                p.fly(Kind::Quill, at, v, 0.055, 1.1, 0.35, vec4(0.0055, 0.0060, 0.0100, 1.0));
            }
        }
        Wonder::Locusts => {
            const GO: f32 = 0.39;
            let u = r - GO;
            for k in 0..9 {
                // tre camminano sulla mano, gli altri spuntano solo quando partono
                let walk = k < 3;
                if walk && u < 0.05 * k as f32 {
                    let w = (now * 0.35 + h(k, 1.0)).fract();
                    let lane = [1usize, 2, 3][k];
                    let born = pop(span(grown, 0.62 + 0.08 * k as f32, 0.85 + 0.07 * k as f32));
                    let step = 0.5 + 0.5 * (w * TAU).sin();
                    let at = l.lerp(tips[lane], 0.10 + 0.62 * step) + up * 0.034;
                    let way = if (w * TAU).cos() > 0.0 { fore } else { -fore };
                    let turn = Transform::default().looking_to(way.reject_from(up).normalize_or(Vec3::NEG_Z), up).rotation;
                    let fuss = (now * 31.0 + k as f32).sin();
                    let poise = Poise { nod: 0.25 * fuss * ((now * 2.0 + k as f32).sin() > 0.5) as i32 as f32, kick: false, hip: 0.0, open: 0.35 * ((now * 1.7 + k as f32 * 2.0).sin() - 0.8).max(0.0) * 5.0, beat: 0.4 * fuss };
                    super::flock::settled(p.near, p.root * Transform { translation: at, rotation: turn, scale: Vec3::splat(0.21 * born) }, poise);
                } else if u > 0.0 && u < 0.9 {
                    let t = u - 0.035 * k as f32;
                    if !(0.0..0.55).contains(&t) {
                        continue;
                    }
                    let side = vec3(h(k, 2.0) - 0.5, 0.35 * h(k, 3.0), 0.0) * (1.8 * t);
                    let at = l + fore * 0.05 + up * 0.05 + vec3(0.0, 0.0, -9.0 * t * t - 1.2 * t) + side + vec3(0.03, 0.03, 0.0) * (now * 23.0 + k as f32).sin();
                    let turn = Quat::from_rotation_y(-side.x * 0.8) * Quat::from_rotation_x(0.25);
                    let poise = Poise { nod: 0.0, kick: true, hip: 0.2, open: 1.0, beat: 0.7 * (now * 95.0 + k as f32 * 2.0).sin() };
                    super::flock::settled(p.near, p.root * Transform { translation: at, rotation: turn, scale: Vec3::splat(0.23) }, poise);
                }
            }
            if (0.0..0.5).contains(&u) {
                p.strip(Kind::Swarm, l + fore * 0.10, l + fore * 0.3 + vec3(0.0, 0.1, -4.0) * (0.3 + u * 2.0), 0.20 + 0.7 * u, vec4(0.23, 0.19, 0.035, 1.0), u * 1.6, 0.4);
            }
        }
        Wonder::Wall => {
            // le pietre stanno sulle braccia e davanti: crescono coi pugni che salgono, e alla fine si chiudono a denti
            let mid = (palm[0] + l) * 0.5;
            let rise = span(r, 0.12, 0.54);
            let out = span(r, 0.62, 0.92);
            for k in 0..7 {
                let j = k as f32 - 3.0;
                let x = j * 0.088;
                let born = pop(span(grown, 0.62 + 0.04 * j.abs(), 0.95)) * (1.0 - out);
                let tall = (0.060 + 0.028 * h(k, 1.0)) * (1.0 + 1.7 * rise);
                let base = vec3(mid.x + x * (1.0 + 0.25 * rise), mid.y - 0.055 - 0.055 * rise - 0.2 * out, mid.z - 0.10);
                let jolt = 0.012 * (now * 60.0 + k as f32).sin() * rise * (1.0 - rise) * 4.0;
                let tilt = Quat::from_rotation_z(-0.09 * j + jolt) * Quat::from_rotation_y(h(k, 2.0) * 2.0);
                p.put(Model::Tooth, Transform { translation: base + Vec3::Y * tall * 0.6, rotation: tilt, scale: vec3(0.074 + 0.02 * h(k, 3.0), tall, 0.062) * born });
            }
            p.glow(mid + vec3(0.0, -0.05, -0.05), 0.16 * grow * (1.0 - out), GILT * 0.45 * lit);
            // scintille quando i pugni si toccano
            let bump = held && (0.52..0.68).contains(&grown) || (0.09..0.16).contains(&r) || (0.52..0.60).contains(&r);
            if bump {
                for _ in 0..(3.0 * rate).ceil() as usize {
                    let v = p.cloud.any() * 1.3 + Vec3::Y * 0.6;
                    p.fly(Kind::Spark, mid, v, 0.007, 0.35, 5.0, CORE);
                }
            }
        }
        Wonder::Circle => {
            let tip = tips[0];
            let done = span(r, 0.84, 1.00);
            p.glow(tip, 0.040 * grown, HOLY * lit);
            p.glow(tip, 0.012 * grown, CORE * 1.5 * lit);
            if held {
                // l'inchiostro di luce gocciola dal dito
                if p.odds(0.4 * rate * lit * grown) {
                    let v = p.cloud.s() * 0.08 + Vec3::NEG_Y * 0.15;
                    p.fly(Kind::Spark, tip, v, 0.005, 0.5, 0.6, HOLY);
                }
            }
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
        Wonder::Shield => {
            // un disco d'oro fra le braccia incrociate, che aprendosi diventa grande come chi lo porta
            let burst = span(r, 0.20, 0.34);
            let out = span(r, 0.55, 0.98);
            let mid = vec3(0.0, ((palm[0] + l) * 0.5).y + 0.02 - 0.0 * burst, -0.80 - 0.35 * burst);
            let size = (0.10 + 0.012 * (now * 6.0).sin()) * grow * (1.0 - 0.35 * span(r, 0.02, 0.15)) + 0.46 * burst;
            let k = lit * (1.0 - out);
            for ring in 0..3 {
                let s = size * [1.0, 0.72, 0.40][ring];
                let n = [6, 12, 6][ring];
                let turn = now * [0.5, -0.8, 1.2][ring] + r * [2.0, -4.0, 6.0][ring];
                let at = |j: usize| mid + vec3((j as f32 / n as f32 * TAU + turn).cos(), (j as f32 / n as f32 * TAU + turn).sin(), 0.0) * s;
                let path: Vec<Vec3> = (0..=n).map(at).collect();
                // l'arancio attorno e il bianco dentro: d'oro soltanto, sull'erba gialla sparirebbe
                p.line(Kind::Beam, &path, |_| 0.012 + 0.036 * s, GILT * 1.3 * k);
                p.line(Kind::Beam, &path, |_| 0.005 + 0.014 * s, WHITE * k);
                if ring == 0 {
                    for j in 0..n {
                        p.strip(Kind::Beam, mid + (at(j) - mid) * 0.40, at(j), 0.006 + 0.012 * s, HOLY * k, 0.0, 0.2);
                    }
                }
            }
            p.glow(mid, size * 1.5, GILT * 0.35 * k);
            if (0.18..0.40).contains(&r) {
                for _ in 0..(2.0 * rate).ceil() as usize {
                    let a = p.cloud.r() * TAU;
                    let d = vec3(a.cos(), a.sin(), -0.3);
                    p.fly(Kind::Spark, mid + d * size, d * 1.6, 0.008, 0.4, 0.0, HOLY);
                }
            }
        }
        Wonder::Lazarus => {
            // anime piccole che girano sul palmo; chiuso il pugno, un filo solo che tira su
            let grab = span(r, 0.44, 0.54);
            let out = span(r, 1.05, 1.30);
            let k = grown * lit * (1.0 - out);
            for n in 0..3 {
                let a = now * 2.4 + n as f32 * TAU / 3.0;
                let far = 0.055 * (1.0 - 0.7 * grab);
                let at = |b: f32, high: f32| l + up * high + vec3(b.cos(), 0.0, b.sin()) * far;
                let high = 0.07 + 0.030 * (now * 1.7 + n as f32 * 2.0).sin();
                let path: Vec<Vec3> = (0..8).map(|j| at(a - j as f32 * 0.22, high - 0.006 * j as f32)).collect();
                p.line(Kind::Beam, &path, |u| 0.0075 * (1.0 - u), HOLY * 0.9 * k);
                p.glow(path[0], 0.030, HOLY * k);
            }
            p.glow(l + up * 0.04, 0.13, GILT * 0.5 * k);
            if grab > 0.0 {
                // il polso che non c'è: un braccio di luce che viene su dalla terra con la mano
                let low = vec3(l.x * 0.4, l.y - 0.55 + 0.25 * span(r, 0.5, 0.9), l.z - 0.55);
                p.strip(Kind::Shaft, low, l, 0.055, HOLY * 0.8 * grab * k, 0.2, 0.3);
                p.strip(Kind::Beam, low, l, 0.014, HOLY * grab * k, 0.0, 0.3);
            }
            if p.odds(0.4 * rate * k) {
                let off = p.cloud.s() * vec3(0.07, 0.01, 0.07);
                p.fly(Kind::Spark, l + up * 0.03 + off, Vec3::Y * 0.45, 0.006, 0.8, -0.4, HOLY);
            }
        }
        Wonder::Blood => {
            const POP: f32 = 0.59;
            let mid = tips.iter().sum::<Vec3>() / 5.0;
            let at = l.lerp(mid, 0.45) + up * 0.045;
            if r < POP {
                let crush = span(r, 0.24, POP);
                // viva: batte come un cuore, e strizzata scappa da una parte e dall'altra
                let beat = 1.0 + 0.10 * (now * 5.0).sin().max(0.0).powi(4) + 0.03 * (now * 37.0).sin() * crush;
                let s = 0.050 * grow * beat;
                let size = vec3(s * (1.0 - 0.42 * crush), s * (1.0 + 0.45 * crush), s * (1.0 - 0.30 * crush));
                p.put(Model::Clot, Transform { translation: at, rotation: Quat::from_rotation_y(now * 1.4) * Quat::from_rotation_z(0.2 * (now * 2.0).sin()), scale: size });
                // un filo per dito
                for (n, t) in tips.iter().enumerate() {
                    p.strip(Kind::Vein, *t, at, 0.011 * grow, GORE * 1.6, 0.0, h(n, 1.0));
                }
                if p.odds((0.12 + 0.7 * crush) * rate * grow) {
                    p.fly(Kind::Drop, at - Vec3::Y * size.y, Vec3::NEG_Y * 0.2, 0.012, 0.7, 5.0, GORE);
                }
            } else if r < POP + 0.09 {
                for _ in 0..(9.0 * rate).ceil() as usize {
                    let v = p.cloud.any() * 1.6 + vec3(0.0, 0.7, -0.5);
                    p.fly(Kind::Drop, l, v, 0.020, 0.8, 5.0, GORE);
                }
            } else if p.odds(0.35 * rate) {
                // e gocciola dal pugno
                p.fly(Kind::Drop, l.lerp(tips[3], 0.6), Vec3::NEG_Y * 0.2, 0.012, 0.6, 5.0, GORE);
            }
        }
        Wonder::Organ => {
            // una fila di canne davanti alle mani: ogni dito fa salire la sua, l'accordo le fa salire tutte
            const HIT: f32 = 0.35;
            let chord = span(r, HIT - 0.02, HIT + 0.08);
            let out = span(r, 0.88, 1.14);
            let mid = (palm[0] + l) * 0.5;
            for k in 0..10 {
                let x = (k as f32 - 4.5) * 0.058;
                let born = pop(span(grown, 0.30 + 0.05 * k as f32, 0.60 + 0.04 * k as f32));
                let note = ((now * 7.0 - k as f32 * 0.95).sin() * 0.5 + 0.5).powi(3) * (1.0 - span(r, 0.0, 0.1));
                let tall = 0.150 + 0.110 * (k as f32 - 4.5).abs() / 4.5;
                let lift = 0.030 * note + 0.13 * chord * (1.0 + 0.25 * (now * 40.0 + k as f32).sin() * (1.0 - out)) - 0.60 * out - 0.42 * (1.0 - born);
                let foot = vec3(mid.x + x, mid.y.min(-0.20) - 0.05 + lift, -0.86);
                p.put(Model::Pipe, Transform { translation: foot, rotation: Quat::IDENTITY, scale: vec3(0.026, tall, 0.026) });
                let top = foot + Vec3::Y * tall * 1.04;
                p.glow(top, 0.030 + 0.05 * chord, HOLY * (0.7 * note + chord * (1.0 - out)) * lit);
                if chord > 0.0 {
                    p.strip(Kind::Shaft, top, top + Vec3::Y * (0.15 + 0.5 * chord), 0.020, HOLY * 0.8 * chord * (1.0 - out), 0.1, h(k, 1.0));
                }
            }
        }
        Wonder::Chariot => {
            // redini di fuoco, dai pugni a due cavalli che stanno più avanti e più in basso
            let whip = span(r, 0.12, 0.24) * (1.0 - span(r, 0.24, 0.50));
            let taut = span(r, 0.36, 0.62);
            for n in 0..2 {
                let side = 1.0 - 2.0 * n as f32;
                let from = palm[n] + face[n] * 0.01;
                let to = vec3(0.60 * side, -0.95, -7.0);
                let path: Vec<Vec3> = (0..=16)
                    .map(|k| k as f32 / 16.0)
                    .map(|u| {
                        let wave = (u * 9.0 - now * 13.0 + n as f32).sin() * (0.018 + 0.16 * whip) * (u * PI).sin() * (1.0 - 0.8 * taut);
                        from.lerp(to, u * u * grown) + vec3(0.0, wave - 0.10 * (u * PI).sin() * (1.0 - taut), 0.0)
                    })
                    .collect();
                p.line(Kind::Beam, &path, |u| 0.015 * (1.0 + 7.0 * u), FLAME * 1.3 * lit);
                p.line(Kind::Beam, &path, |u| 0.006 * (1.0 + 7.0 * u), CORE * lit);
                // due giri attorno al pugno, e la coda che pende
                let axis = ahead[n];
                for j in 0..2 {
                    let c = palm[n] + axis * (0.028 * j as f32 - 0.015);
                    let ring: Vec<Vec3> = (0..=10).map(|k| k as f32 / 10.0 * TAU * grown).map(|a| c + Quat::from_axis_angle(axis, a) * face[n] * 0.066).collect();
                    p.line(Kind::Beam, &ring, |_| 0.009, FLAME * 1.3 * lit);
                }
                if p.odds((0.35 + 1.2 * whip) * rate * lit * grown) {
                    let u = p.cloud.r();
                    let v = p.cloud.s() * 0.3 + Vec3::Y * 0.5;
                    p.fly(Kind::Spark, path[(u * 9.0) as usize], v, 0.007, 0.5, -0.5, CORE);
                }
            }
        }
        Wonder::Swap => {
            let cross = span(r, 0.16, 0.44);
            let out = span(r, 0.62, 0.95);
            for n in 0..2 {
                let at = palm[n] + face[n] * 0.075;
                let tall = 0.170 * grow * (1.0 + 0.35 * (cross * PI).sin()) * (1.0 - out);
                p.strip(Kind::Rift, at - Vec3::Y * tall, at + Vec3::Y * tall, 0.060 * grow, STORM * lit, out, 0.2 + 0.4 * n as f32);
                p.glow(at, 0.12 * grow, STORM * 0.40 * lit * (1.0 - out));
                if p.odds(0.4 * rate * lit * (1.0 - out)) {
                    let off = p.cloud.any() * 0.12;
                    p.fly(Kind::Shard, at + off, -off * 3.0, 0.012, 0.35, 0.0, STORM);
                }
            }
            // incrociandosi si toccano: un lampo
            if (0.26..0.36).contains(&r) {
                p.face(Kind::Flare, (palm[0] + l) * 0.5, 0.30, STORM, (r - 0.26) / 0.10, 0.6);
                p.strip(Kind::Bolt, palm[0], l, 0.06, STORM, 0.3, now.fract());
            }
        }
        Wonder::Rush => {
            // il vento si apre sulla punta delle dita, e le penne si gonfiano ai lati
            let nose = (tips[1] + d.tips[0][1]) * 0.5;
            let go = span(r, 0.10, 0.22);
            for k in 0..6 {
                let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                let t = (now * (2.4 + 2.0 * go) + h(k, 1.0)).fract();
                let high = 0.10 * (h(k, 2.0) - 0.4);
                let a = nose + vec3(0.04 * side, high * 0.3, -0.05);
                let b = nose + vec3((0.22 + 0.25 * go) * side, high, 0.32 + 0.1 * go);
                p.strip(Kind::Gust, a.lerp(b, t * 0.5), a.lerp(b, 0.35 + t * 0.65), 0.018 + 0.03 * go, AIR * vec4(1.3, 1.3, 1.3, 1.0) * grown, t, h(k, 3.0));
            }
            for k in 0..8 {
                let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                let n = (k % 2) as usize;
                let row = (k / 2) as f32;
                // un ventaglio sul dorso di ogni mano
                let root = palm[n] - face[n] * 0.045 + ahead[n] * (0.05 - 0.035 * row);
                let flutter = 0.12 * (now * 15.0 + k as f32).sin();
                let tip = root + vec3(side * (0.09 + 0.02 * row), 0.05 - 0.02 * row + 0.02 * flutter, 0.10) * grow * (1.0 + 0.4 * go);
                p.strip(Kind::Quill, root, tip, 0.024 * grow, PENNA, 0.0, h(k, 4.0));
            }
            if (0.16..0.42).contains(&r) && p.odds(0.9 * rate) {
                let v = vec3((p.cloud.r() - 0.5) * 3.0, 0.4, 2.0);
                p.fly(Kind::Quill, nose, v, 0.05, 0.7, 0.4, PENNA);
            }
        }
        Wonder::Dive => {
            // l'aria si schiaccia sotto i palmi
            let shove = span(r, 0.02, 0.10) * (1.0 - span(r, 0.18, 0.45));
            for n in 0..2 {
                let at = palm[n] + face[n] * (0.06 + 0.05 * shove);
                for k in 0..3 {
                    let t = (now * 1.6 + k as f32 / 3.0).fract();
                    let s = (0.08 + 0.13 * t) * (1.0 + 1.6 * shove) * grown;
                    let y = at + face[n] * 0.06 * t;
                    p.card(Kind::Ring, y, Vec3::X * s, Vec3::NEG_Z * s, HOLY * 0.45 * lit * (1.0 - t), 0.2 + 0.7 * t, 0.0, h(k, 1.0));
                }
                p.glow(at, 0.09 * grown, GILT * 0.4 * lit);
                if p.odds((0.25 + shove) * rate * grown) {
                    let off = p.cloud.s() * vec3(0.10, 0.0, 0.10);
                    let v = off * 3.0 + Vec3::NEG_Y * 0.4 * shove;
                    p.fly(Kind::Quill, at + off, v, 0.032, 0.7, -0.3, PENNA);
                }
            }
        }
        Wonder::Tares => {
            // dal pugno: una crepa verde fra le dita, poi un rovo per dito, che si arrampica e fa le spine
            p.glow(l + up * 0.02, 0.09 * grow, BILE * 0.35 * lit * (1.0 - span(r, 0.6, 1.0)));
            let wilt = span(r, 1.04, 1.24);
            for n in 0..5 {
                // spuntano appena mentre si mira, crescono nell'ordine in cui si aprono le dita
                let order = if n < 4 { 3 - n } else { 4 };
                let born = if held { 0.22 * grow } else { 0.22 + 0.78 * span(r, 0.18 + 0.12 * order as f32, 0.48 + 0.12 * order as f32) } * (1.0 - wilt);
                let tip = tips[n];
                let base = l + up * 0.01;
                let lean = vec3((n as f32 - 1.5) * 0.035, 0.0, 0.0);
                let a = l.lerp(tip, 0.55) + up * 0.022;
                let b = tip + up * 0.012 + lean * 0.4 + Vec3::Y * 0.02;
                let c = b + (tip - l).normalize_or(Vec3::Y) * 0.13 + lean * 1.6 + vec3(0.02 * (now * 1.7 + n as f32).sin(), 0.0, 0.0);
                let path = [base, a, b, c];
                for k in 0..3 {
                    let u = (born * 3.0 - k as f32).clamp(0.0, 1.0);
                    if u > 0.03 {
                        p.strip(Kind::Thorn, path[k], path[k + 1], [0.030, 0.026, 0.022][k], BRIAR * vec4(1.6, 1.5, 1.4, 1.0), 1.0 - u, h(n * 3 + k, 2.0));
                    }
                }
                if born > 0.95 && r > 0.6 {
                    p.glow(path[3], 0.018, OMEN * 0.5 * (1.0 - wilt));
                }
            }
        }
        Wonder::Stigmata => {
            let tip = (tips[0] + tips[1]) * 0.5;
            p.glow(tip, 0.035 * grown, OMEN * 0.9 * lit);
            p.glow(tip, 0.012 * grown, CORE * lit);
            if held && p.odds(0.25 * rate * grown) {
                p.fly(Kind::Drop, tip, Vec3::NEG_Y * 0.1, 0.007, 0.6, 3.0, GORE);
            }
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
            if (0.84..0.92).contains(&r) {
                p.face(Kind::Flare, l + face[1] * 0.08, 0.28, OMEN, (r - 0.84) / 0.08, 0.3);
            }
        }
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

pub fn show(look: Res<Look>, view: Res<View>, time: Res<Time>, mut cloud: ResMut<Cloud>, mut flock: ResMut<super::flock::Flock>) {
    let Some(d) = &look.charm else { return };
    if view.sim.players[0].hp > 0.0 {
        draw(d, time.delta_secs().min(0.05), &mut cloud, &mut flock.near);
    }
}
