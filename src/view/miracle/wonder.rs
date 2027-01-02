//! Come si vede ogni miracolo: ognuno ha la sua sagoma e tre tempi, ciò che lo annuncia, il colpo, ciò che resta.
//! Niente cerchi colorati e tubi di luce uguali per tutti.
use super::*;
use crate::sim::crows::{Crow, Fly, GONE};
use crate::view::burst::{Lay, Mote};
use crate::sim::miracle::WIND;
use crate::sim::locusts::{AWAY, BITE, Bug, Hold, Locust, SNAP};
use crate::view::flock::{Model, Poise, Wings};

const SPARK: Vec4 = vec4(9.0, 4.2, 1.1, 1.0);
const SOOT: Vec4 = vec4(0.050, 0.042, 0.040, 0.92);
/// Rada: sopra 0,85 diventa piena e col contorno, e da vicino copre tutto.
const DUST: Vec4 = vec4(0.27, 0.200, 0.120, 0.82);
const ACID: Vec4 = vec4(0.33, 0.47, 0.03, 1.0);
const HOLY: Vec4 = vec4(4.6, 2.9, 0.85, 1.0);
const STORM: Vec4 = vec4(1.1, 2.3, 4.6, 1.0);
const AIR: Vec4 = vec4(0.80, 0.80, 0.74, 0.62);
const CROW: Vec4 = vec4(0.0055, 0.0060, 0.0100, 1.0);
const BUG: Vec4 = vec4(0.23, 0.19, 0.035, 1.0);
/// Il lampo dentro la nube delle Locuste.
const AMBER: Vec4 = vec4(3.4, 1.75, 0.16, 1.0);
const GORE: Vec4 = vec4(0.40, 0.012, 0.018, 1.0);
const BRIAR: Vec4 = vec4(0.085, 0.040, 0.046, 1.0);
const VENOM: Vec4 = vec4(0.34, 0.13, 0.46, 0.62);

/// Il cuore, il corpo e il lembo di una fiammata: rosso cupo fuori, che si stacchi anche dal cielo chiaro.
const CORE: Vec4 = vec4(5.2, 2.5, 0.50, 1.0);
const FLAME: Vec4 = vec4(2.4, 0.62, 0.06, 1.0);
const BLAZING: Vec4 = vec4(1.25, 0.15, 0.015, 1.0);
/// L'acido quando schizza: più acceso di quello che resta a terra.
const BILE: Vec4 = vec4(0.36, 0.92, 0.05, 1.0);
/// Lo stesso quando scoppia: verde acceso, un poco più freddo dell'erba e del cielo o ci si perde dentro.
const TOXIN: Vec4 = vec4(0.92, 1.70, 0.02, 1.0);
/// Le fiamme basse che la lancia lascia nel solco.
const GILT: Vec4 = vec4(2.7, 1.15, 0.10, 1.0);
/// Le penne dell'angelo.
const PENNA: Vec4 = vec4(0.92, 0.88, 0.78, 1.0);
/// Il rosso degli occhi e degli schianti dei Corvi.
const OMEN: Vec4 = vec4(4.6, 0.34, 0.12, 1.0);

/// Le stesse materie per le nuvole col volume: il colore vero, la luce la mettono il sole e gli scoppi.
const SMUT: Vec4 = vec4(0.19, 0.16, 0.14, 1.1);
const LOAM: Vec4 = vec4(0.20, 0.135, 0.075, 1.5);
const MURK: Vec4 = vec4(0.10, 0.24, 0.035, 1.1);
const PITCH: Vec4 = vec4(0.028, 0.024, 0.032, 1.5);

/// Di che cosa sono i pezzi scagliati in aria da `hurl`.
#[derive(Clone, Copy, PartialEq)]
enum Chunk {
    Fire,
    Acid,
    Rock,
    Bolt,
}

/// Da quanto un nemico ha addosso ogni Piaga, nell'ordine di `Plague::ALL`; negativo se non l'ha.
pub(super) type Since = [f32; 5];

/// Una luce che si spegne: dove, colore, quanta, per quanto.
pub(super) type Lamp = (Vec3, Color, f32, f32);

impl Canvas<'_> {
    // ------------------------------------------------------------------ attrezzi

    fn r(&mut self) -> f32 {
        self.cloud.r()
    }
    /// Un punto a caso in un cerchio.
    fn spot(&mut self, r: f32) -> Vec3 {
        let (a, d) = (self.r() * TAU, self.r().sqrt() * r);
        dir(a) * d
    }
    /// Quanti ne nascono in questo fotogramma, a tanti al secondo.
    fn few(&mut self, rate: f32) -> usize {
        (rate * self.dt + self.r()) as usize
    }
    /// Il momento `u` = 0 cade in questo fotogramma.
    fn just(&self, u: f32) -> bool {
        u >= 0.0 && u < self.dt
    }
    fn lamp(&mut self, at: Vec3, color: Color, power: f32, max: f32) {
        self.lamps.push((at, color, power, max));
    }
    fn puff(&mut self, at: Vec3, vel: Vec3, size: f32, life: f32, color: Vec4) {
        self.cloud.smoke(at, vel, size, life, color);
    }
    /// Polvere che corre via raso terra tutt'attorno.
    fn skirt(&mut self, at: Vec3, n: usize, speed: f32, size: f32, color: Vec4) {
        let from = self.r();
        for k in 0..n {
            let d = dir((k as f32 + from) / n as f32 * TAU);
            let v = (d + Vec3::Y * (0.08 + 0.16 * self.r())) * speed * (0.6 + 0.6 * self.r());
            let (size, life) = (size * (0.7 + 0.6 * self.r()), 0.7 + 0.9 * self.r());
            self.puff(at + v * 0.04 + Vec3::Y * 0.15, v, size, life, color);
        }
    }
    /// Una goccia grossa che non sporca di sangue.
    fn drop(&mut self, at: Vec3, vel: Vec3, size: f32, color: Vec4) {
        let m = Cloud::plain(Kind::Drop, at, vel, (size.min(0.0168), size), 1.4, color);
        self.cloud.add(Mote { lay: Lay::Along(0.030), drag: 0.6, fall: 13.0, ..m });
    }
    /// Una scintilla che va dove le si dice.
    fn mote(&mut self, at: Vec3, vel: Vec3, size: f32, life: f32, color: Vec4) {
        let m = Cloud::plain(Kind::Spark, at, vel, (size, size * 0.4), life, color);
        self.cloud.add(Mote { lay: Lay::Along(0.035), ..m });
    }
    /// Una penna che cade, o che sale se `fall` è negativo.
    fn plume(&mut self, at: Vec3, vel: Vec3, size: f32, life: f32, fall: f32, color: Vec4) {
        let m = Cloud::plain(Kind::Quill, at, vel, (size * 1.7, size * 1.7), life, color);
        self.cloud.add(Mote { lay: Lay::Along(0.0), drag: 1.6, fall, ..m });
    }
    fn halo_at(&mut self, at: Vec3, r: f32, color: Vec4) {
        let to = (self.eye - at).normalize_or(Vec3::Z);
        let x = to.cross(Vec3::Y).normalize_or(Vec3::X);
        let y = x.cross(to);
        self.cloud.cards.push(Card { kind: Kind::Glow, at, x: x * r, y: y * r, color, age: 0.0, heat: 0.0, seed: 0.0 });
    }
    /// Un foglietto girato verso chi guarda.
    fn face(&mut self, kind: Kind, at: Vec3, r: f32, color: Vec4, age: f32, heat: f32, seed: f32) {
        let to = (self.eye - at).normalize_or(Vec3::Z);
        let x = Vec3::Y.cross(to).normalize_or(Vec3::X);
        let y = to.cross(x);
        self.cloud.cards.push(Card { kind, at, x: x * r, y: y * r, color, age, heat, seed: seed.fract().abs() });
    }

    /// C'è ancora posto per nuvole col volume: ne reggono poche insieme, in mezzo al caos restano i foglietti.
    fn airy(&self) -> bool {
        self.cloud.air.full() < 0.55
    }
    /// Uno scossone per chi guarda.
    fn jolt(&mut self, at: Vec3, power: f32) {
        self.jolts.push((at, power));
    }
    /// L'aria spinta via da uno scoppio: due onde, una alta e una raso terra, e la polvere dietro.
    fn thump(&mut self, foot: Vec3, r: f32, color: Vec4, dirt: Vec4) {
        let n = self.soil.normal(foot);
        self.cloud.ring(foot + n * 0.25, n, r, 0.42, color);
        self.cloud.ring(foot + n * 0.9, n, r * 0.62, 0.30, color * 1.3);
        self.cloud.shock(foot + Vec3::Y, r * 1.5, 0.34, 0.9);
        if self.airy() {
            self.cloud.surge(foot, r * 1.15, 0.24 * r, 1.7, dirt.with_w(dirt.w * 0.75));
            self.skirt(foot, (r * 1.2) as usize, r * 2.6, 0.12 * r.min(6.0), dirt);
        } else {
            self.skirt(foot, (r * 3.5) as usize, r * 2.4, 0.18 * r.min(6.0), dirt);
        }
    }
    /// Pezzi scagliati ad arco tutt'attorno, ognuno con la sua coda, `u` secondi fa. Chi tocca terra scoppietta.
    fn hurl(&mut self, what: Chunk, at: Vec3, u: f32, n: i32, (out, up): (f32, f32), size: f32, seed: i32) {
        if u < 0.0 {
            return;
        }
        for k in 0..n {
            let h = |s: u32| h(k + seed * 41, 200 + s);
            let d = dir((k as f32 + 0.8 * h(0)) / n as f32 * TAU);
            let v = d * out * (0.35 + 0.85 * h(1)) + Vec3::Y * up * (0.55 + 0.65 * h(2));
            let on = |t: f32| at + v * t.max(0.0) - Vec3::Y * 8.0 * t.max(0.0).powi(2);
            let (p, size) = (on(u), size * (0.55 + 0.75 * h(3)));
            let foot = self.soil.on(p);
            if p.y < foot.y {
                if on(u - self.dt).y >= self.soil.on(on(u - self.dt)).y && self.dt > 0.0 {
                    self.pop(what, foot, size);
                }
                continue;
            }
            let go = (p - on(u - 0.02)).normalize_or(Vec3::Y);
            match what {
                Chunk::Fire => {
                    self.strip(Kind::Blaze, p + go * size * 0.8, on(u - 0.20), size, FLAME, 0.0, h(4));
                    self.halo_at(p, size * 3.0, FLAME * 0.5);
                    if self.few(26.0) > 0 {
                        let life = 0.5 + 0.5 * self.r();
                        self.cloud.soot(on(u - 0.12), v * 0.1, size * 1.3, life, SOOT, 0.9);
                    }
                }
                Chunk::Acid => self.strip(Kind::Drop, on(u - 0.10) - go * size, p + go * size, size * 0.8, TOXIN, 0.0, 0.0),
                Chunk::Rock => {
                    let turn = Quat::from_euler(EulerRot::XYZ, u * 9.0 * h(5) + h(6) * 6.0, u * 7.0, h(7) * 6.0);
                    // chi passa davanti agli occhi non deve riempire lo schermo
                    let size = size * ease((p.distance(self.eye) - 0.8) / 2.6);
                    self.inked(Shape::Rock, Paint::Stone, p, turn, vec3(1.15, 0.85, 1.4) * size, 0.018);
                    if self.few(22.0) > 0 {
                        self.puff(p, v * 0.08, size * 1.5, 0.7, DUST);
                    }
                }
                Chunk::Bolt => {
                    self.arc(el(Element::Bolt), on(u - 0.09), p, 0.05, k + seed);
                    self.halo_at(p, size * 3.0, STORM * 0.9);
                }
            }
        }
    }
    fn pop(&mut self, what: Chunk, foot: Vec3, size: f32) {
        let n = self.soil.normal(foot);
        match what {
            Chunk::Fire => {
                for _ in 0..3 {
                    let v = self.cloud.s() * 1.5 + Vec3::Y * 2.2;
                    self.cloud.fire(foot + Vec3::Y * 0.2, v, size * 2.4, 0.42, FLAME);
                }
                self.cloud.sparks(foot + Vec3::Y * 0.1, Vec3::Y, 9, 6.0, 5.0, SPARK);
                self.cloud.stamp(Kind::Scorch, foot, n, size * 3.0, 8.0, FLAME);
            }
            Chunk::Acid => {
                for _ in 0..5 {
                    let v = self.spot(2.6) + Vec3::Y * (1.5 + 2.5 * self.r());
                    self.drop(foot + Vec3::Y * 0.1, v, size * 0.35, BILE);
                }
                self.cloud.stamp(Kind::Slick, foot, n, size * 3.0, 3.5, ACID);
            }
            Chunk::Rock => self.skirt(foot, 4, 3.0, size * 2.0, DUST),
            Chunk::Bolt => {
                self.cloud.sparks(foot + Vec3::Y * 0.1, Vec3::Y, 12, 6.0, 7.0, STORM * 2.2);
                self.cloud.flare(foot + Vec3::Y * 0.2, size * 4.0, 0.08, STORM * 1.4);
            }
        }
    }
    /// Un poco più vicino a chi guarda, che i foglietti uno sull'altro stiano sempre nello stesso ordine.
    fn nearer(&self, at: Vec3, by: f32) -> Vec3 {
        at + (self.eye - at).with_y(0.0).normalize_or(Vec3::Z) * by
    }

    // ------------------------------------------------------------------ Colonna

    /// Il suolo si arroventa e tira l'aria, poi il fuoco cade dal cielo, scoppia e butta tutt'attorno pezzi in fiamme.
    pub(super) fn pyre(&mut self, at: Vec3, r: f32, u: f32, hit: f32) {
        let foot = self.soil.on(at);
        let up = Vec3::Y;
        if u < 0.0 {
            let k = 1.0 + u / hit;
            self.flat(Kind::Glow, foot, r * (1.2 + 1.4 * k), FLAME * (0.4 + 2.0 * k * k), 0.0, 0.0);
            // un filo rovente dal cielo dice dove
            self.strip(Kind::Beam, foot, foot + up * 34.0, 0.10 + 0.34 * k * k, FLAME * (0.6 + k), 0.0, 0.2);
            for _ in 0..self.few(260.0) {
                let d = dir(self.r() * TAU) * r * (1.6 + 2.0 * self.r());
                let v = -d * 3.6 + d.cross(up) * 2.4 + up * 3.5 * self.r();
                self.mote(self.soil.on(foot + d) + up * 0.2, v, 0.020, 0.28, SPARK);
            }
            for n in 0..7 {
                // lingue che girano strette attorno al punto
                let a = n as f32 * TAU / 7.0 + k * k * 5.0;
                let q = self.soil.on(foot + dir(a) * r * (1.9 - 1.1 * k));
                self.blaze(q, 0.5 + 1.5 * k, 0.40, Element::Fire, 0.55 - 0.5 * k, h(n, 58));
            }
            let far = -u / 0.13;
            if far < 1.0 {
                let low = foot + up * far * 40.0;
                self.strip(Kind::Pyre, low, low + up * 26.0, r * 1.2, BLAZING, 0.0, 0.3);
                let q = self.nearer(low, 0.4);
                self.strip(Kind::Pyre, q, q + up * 26.0, r * 0.7, FLAME * 1.3, 0.0, 0.3);
                self.halo_at(low, r * 3.0, FLAME * 1.6);
            }
            return;
        }
        if self.just(u) {
            self.lamp(foot + up * 2.5, Color::srgb(1.0, 0.50, 0.16), 1.6e7, 0.9);
            self.cloud.flare(foot + up * 1.6, r * 3.4, 0.10, CORE);
            self.thump(foot, r * 4.2, FLAME * 1.4, SOOT);
            self.jolt(foot, 0.9);
            for k in 0..26 {
                // la vampa che corre raso terra
                let d = dir((k as f32 + self.r()) / 26.0 * TAU);
                let (size, life) = (0.9 + 0.9 * self.r(), 0.34 + 0.36 * self.r());
                let v = (d + up * 0.14) * (12.0 + 9.0 * self.r());
                self.cloud.fire(foot + d * r * 0.6 + up * 0.5, v, size, life, FLAME);
            }
            // lo scoppio al piede: una palla grande, due lobi stretti a lei, la terra che schizza e la colonna di fumo che resta
            self.cloud.fireball(foot + up * 1.6, up * 5.0, r * 2.2, 5.2, SMUT);
            for w in [-1.0, 1.0] {
                let d = self.across(foot) * w + up * 0.3;
                self.cloud.fireball(foot + d * r * 0.75 + up, d * 1.6, r * 1.6, 3.8, SMUT);
            }
            self.cloud.eject(foot, 19.0, 0.35, 1.7, LOAM * vec4(0.6, 0.55, 0.5, 1.0));
            self.cloud.plume(foot, (r * 0.9, r * 1.7), 15.0, 5.5, SMUT, 1.0);
            self.cloud.shimmer(foot + up * 3.0, r * 2.4, 2.4);
            self.cloud.embers(foot, r * 1.6, 110, 9.0, SPARK);
            let n = self.soil.normal(at);
            self.cloud.stamp(Kind::Scorch, foot, n, r * 2.4, 18.0, FLAME * 1.5);
        }
        for k in 0..5 {
            // collari di fuoco che le salgono addosso uno dopo l'altro, e ognuno sbotta in fuori
            if self.just(u - 0.09 * k as f32) {
                let q = foot + up * (2.2 + 3.4 * k as f32);
                let wide = r * (2.5 - 0.22 * k as f32);
                self.cloud.ring(q, up, wide * 1.5, 0.34, FLAME * 1.3);
                for n in 0..12 {
                    let d = dir((n as f32 + self.r()) / 12.0 * TAU);
                    let (size, life) = (0.8 + 0.6 * self.r(), 0.26 + 0.22 * self.r());
                    let v = d * (9.0 + 5.0 * self.r()) + up * 2.0;
                    self.cloud.fire(q + d * r * 1.1, v, size, life, FLAME);
                }
            }
        }
        self.hurl(Chunk::Fire, foot + up * 0.8, u, 13, (8.5, 11.0), 0.34, 5);
        self.hurl(Chunk::Fire, foot + up * 3.0, u - 0.16, 8, (6.0, 9.0), 0.26, 6);
        let die = ease((u - 0.48) / 0.50);
        if die < 1.0 {
            let sway = Vec3::X * 0.4 * (self.now * 7.0).sin();
            // si gonfia quando arriva e poi si stringe
            let fat = 1.0 + 0.55 * (1.0 - ease(u / 0.30)) - 0.35 * die;
            let low = foot - up * 0.9;
            for (n, (wide, tall, c, by)) in
                [(2.25, 27.0, BLAZING, 0.0), (1.55, 24.0, FLAME, 0.5), (0.80, 20.0, CORE, 1.0)].into_iter().enumerate()
            {
                let q = self.nearer(low, by);
                self.strip(Kind::Pyre, q, q + up * tall + sway, r * wide * fat, c, die, 0.13 + 0.31 * n as f32);
            }
            self.halo_at(foot + up * 3.0, r * 4.4, FLAME * 0.7 * (1.0 - die));
            // vampe che le salgono attorno a vite
            for n in 0..8 {
                let on = |t: f32| {
                    let high = 1.0 + (t * 17.0 + 13.0 * h(n, 59)) % 15.0;
                    foot + dir(n as f32 * 0.785 + high * 0.75) * r * (1.25 + 0.05 * high) + up * high
                };
                let (p, q) = (on(u), on((u - 0.10).max(0.0)));
                if q.y < p.y {
                    self.strip(Kind::Blaze, q - up * 0.4, p, 0.42, FLAME, ease((u - 0.36) / 0.30), h(n, 60));
                }
            }
        }
        // le lingue corrono via in un cerchio e poi restano ad ardere
        let k = (u / 0.45).min(1.0);
        let far = r * 0.7 + 4.6 * (1.0 - (1.0 - k).powi(3));
        let out = ease((u - 0.75) / 0.55);
        for n in 0..38 {
            // a mucchi di quattro che si fondono: una lingua alta e tre basse attorno
            let (heap, in_heap) = (n / 4, n % 4);
            let c = dir(heap as f32 * 2.4) * far * (0.45 + 0.62 * h(heap, 52).sqrt());
            let d = dir(n as f32 * 2.1) * if in_heap == 0 { 0.0 } else { 0.35 + 0.45 * h(n, 51) };
            let q = self.soil.on(at + c + d);
            let tall = (3.4 - 1.5 * k) * if in_heap == 0 { 0.8 + 0.5 * h(n, 53) } else { 0.35 + 0.4 * h(n, 53) };
            self.blaze(q, tall, 0.55 + 0.35 * h(n, 51), Element::Fire, out, h(n, 54));
            if in_heap == 0 {
                self.flat(Kind::Glow, q, 1.7, FLAME * 0.9 * (1.0 - out), 0.0, 0.0);
            }
        }
        for n in 0..10 {
            let q = self.soil.on(at + dir(n as f32 * 2.4) * r * 1.35 * h(n, 55).sqrt());
            self.blaze(q, (1.0 + 1.3 * h(n, 56)) * (1.0 - 0.5 * out), 0.46, Element::Fire, out, h(n, 57));
        }
        if u < 1.2 {
            // il fumo sale con la brace dentro e in cima si allarga a fungo
            for _ in 0..self.few(14.0) {
                let cap = self.r() < 0.45;
                let high = if cap { 8.0 + 3.0 * self.r() } else { 1.0 + 7.0 * self.r() };
                let d = self.spot(r);
                let v = if cap { d * 2.6 + up * 2.0 } else { self.cloud.s() * 1.6 + up * (4.0 + 5.0 * self.r()) };
                let size = if cap { 2.0 } else { 1.2 } + 1.2 * self.r();
                let life = 1.6 + 1.6 * self.r();
                self.cloud.soot(foot + d * 1.2 + up * high, v, size, life, SOOT, 1.1 * (1.0 - die) + 0.15);
            }
            let n = self.few(110.0);
            self.cloud.embers(foot, r * 1.6, n, 9.0, SPARK);
        }
    }

    // ------------------------------------------------------------------ Colata

    /// Una fila di geyser d'acido che scoppiano uno dopo l'altro lungo il percorso, l'ultimo più alto di tutti.
    pub(super) fn surge(&mut self, path: &[Vec3], r: f32, u: f32) {
        let last = path.len() - 1;
        for (k, q) in path.iter().enumerate() {
            if self.just(u - 0.05 * k as f32) {
                let (n, size) = (self.soil.normal(*q), r * (1.05 + 0.35 * self.r()));
                let life = 5.0 + 1.5 * self.r();
                let off = self.spot(0.3);
                self.cloud.stamp(Kind::Slick, self.soil.on(*q + off), n, size, life, ACID);
            }
        }
        // uno ogni due passi, contati dal fondo così l'ultimo c'è sempre
        for k in (0..=last).rev().step_by(2) {
            let t = u - 0.05 * k as f32;
            let end = k == last;
            let big = if end { 2.2 } else { 0.72 + 0.42 * k as f32 / last.max(1) as f32 };
            let ahead = (path[(k + 1).min(last)] - path[k.saturating_sub(1)]).with_y(0.0).normalize_or(Vec3::X);
            let w = if k / 2 % 2 == 0 { 1.0 } else { -1.0 };
            let foot = self.soil.on(path[k] + ahead.cross(Vec3::Y) * w * if end { 0.0 } else { 1.15 * r });
            self.geyser(foot, ahead * 0.22, t, big, k as i32);
        }
        // la pozza continua a gonfiarsi e a scoppiare
        for n in 0..16 {
            let k = (h(n, 211) * last as f32) as usize;
            let t = u - 0.05 * k as f32 - 0.45 - 0.75 * h(n, 212);
            let q = self.soil.on(path[k] + dir(h(n, 213) * TAU) * r * 0.8 * h(n, 214));
            let size = 0.24 + 0.34 * h(n, 215);
            if (0.0..0.42).contains(&t) {
                let grow = size * ease(t / 0.42).sqrt();
                self.face(Kind::Bubble, q + Vec3::Y * grow * 0.45, grow, BILE, t / 0.42, 0.0, h(n, 216));
            } else if self.just(t - 0.42) {
                self.cloud.flare(q + Vec3::Y * size * 0.5, size * 2.2, 0.07, TOXIN * 1.3);
                self.pop(Chunk::Acid, q, size * 0.55);
            }
        }
        // ciò che ha toccato fuma
        if u > 0.0 && u < 0.05 * last as f32 + 1.1 {
            for _ in 0..self.few(34.0) {
                let k = ((u / 0.05).min(last as f32) * self.r()) as usize;
                let off = self.spot(r);
                let q = self.soil.on(path[k] + off);
                let (v, size) = (Vec3::Y * (0.9 + 1.6 * self.r()), 0.55 + 0.7 * self.r());
                self.cloud.soot(q + Vec3::Y * 0.2, v, size, 1.6, vec4(0.075, 0.12, 0.018, 0.60), -0.25);
            }
        }
    }
    /// Un getto che sfonda la terra `t` secondi fa: colonna, corona di schizzi, blocchi d'acido che volano via.
    fn geyser(&mut self, foot: Vec3, lean: Vec3, t: f32, big: f32, seed: i32) {
        if t < 0.0 {
            // un istante prima la terra si gonfia di luce
            if t > -0.16 {
                self.flat(Kind::Glow, foot, 1.5 * big, TOXIN * (1.0 + t / 0.16), 0.0, 0.0);
            }
            return;
        }
        if self.just(t) {
            self.lamp(foot + Vec3::Y * 1.6, hue(Element::Acid), 3.4e6 * big, 0.32);
            self.cloud.flare(foot + Vec3::Y * 0.6, 2.0 * big, 0.09, TOXIN * 1.5);
            let n = self.soil.normal(foot);
            self.cloud.ring(foot + n * 0.2, n, 3.4 * big, 0.34, TOXIN);
            for _ in 0..(11.0 * big) as usize {
                // la vampa verde che si apre al piede
                let v = self.spot(9.0) + Vec3::Y * (2.0 + 6.0 * self.r()) * big;
                let (size, life) = ((0.7 + 0.6 * self.r()) * big, 0.30 + 0.30 * self.r());
                self.cloud.fire(foot + Vec3::Y * 0.4, v, size, life, TOXIN);
            }
            self.skirt(foot, (9.0 * big) as usize, 6.5 * big, 0.6, vec4(0.26, 0.34, 0.06, 0.75));
            self.jolt(foot, 0.22 * big);
            if big > 2.0 || self.airy() {
                // spruzzi pesanti a punte, e ai più grossi la nube che gonfia accesa da dentro
                if big > 1.0 {
                    self.cloud.eject(foot, 10.0 * big.sqrt() + 3.0, 0.55, 1.1 + 0.2 * big, MURK * vec4(1.6, 2.0, 0.8, 1.2));
                }
                if big > 2.0 {
                    // una palla bassa e larga con due lobi: da sola saliva come un cubo
                    self.cloud.fireball(foot + Vec3::Y * 1.2, Vec3::Y * 2.6, 2.1 * big, 3.0, MURK);
                    for w in [-1.0, 1.0] {
                        let d = self.across(foot) * w;
                        let v = d * 6.5 + Vec3::Y * (3.6 + 1.6 * w);
                        self.cloud.fireball(foot + d * big + Vec3::Y * 0.8, v, (1.15 + 0.2 * w) * big, 2.4, MURK);
                    }
                    self.cloud.shock(foot + Vec3::Y, 9.0, 0.36, 0.9);
                } else {
                    self.cloud.fireball(foot + Vec3::Y * 0.9, Vec3::Y * 4.0, 1.9 * big, 1.7, MURK);
                }
            } else {
                for _ in 0..(5.0 * big) as usize {
                    let v = self.spot(3.4) + Vec3::Y * (4.0 + 7.0 * self.r()) * big;
                    let (size, life) = (0.7 + 0.7 * self.r(), 0.8 + 0.7 * self.r());
                    self.cloud.soot(foot + Vec3::Y * 0.5, v, size * big, life, vec4(0.045, 0.085, 0.012, 0.85), -0.35);
                }
            }
            self.cloud.embers(foot, 0.8, (22.0 * big) as usize, 9.0, TOXIN * 2.6);
        }
        let k = t / 0.72;
        if k < 1.0 {
            // il corpo del getto è fuoco verde che sale a ventaglio, poche lingue gli danno l'anima
            if t < 0.34 {
                let push = 1.0 - t / 0.45;
                for _ in 0..self.few(150.0 * big.sqrt()) {
                    let v = self.spot(3.2 * big.sqrt()) + (Vec3::Y + lean) * (7.0 + 9.0 * self.r()) * big.sqrt() * push;
                    let (size, life) = ((0.55 + 0.75 * self.r()) * big.sqrt(), 0.34 + 0.34 * self.r());
                    let off = self.spot(0.35 * big);
                    self.cloud.fire(foot + off + Vec3::Y * 0.3, v, size, life, TOXIN);
                }
            }
            let side = self.across(foot);
            let grow = 1.0 - (1.0 - (t / 0.20).min(1.0)).powi(3);
            for (n, (x, high)) in [(-0.40, 0.62), (0.44, 0.55), (0.04, 1.0)].into_iter().enumerate() {
                let seed = h(seed * 5 + n as i32, 217);
                let q = self.nearer(foot, 0.10 * n as f32) - Vec3::Y * 0.4;
                let tip = (Vec3::Y + lean + side * x) * 4.4 * big * high * (0.85 + 0.3 * seed) * grow;
                self.strip(Kind::Blaze, q, q + tip, 1.25 * big, TOXIN, (k * 1.5).min(1.0), seed);
            }
        }
        // schizzi di tre forze, così non salgono tutti alla stessa altezza
        for (n, k) in [0.55, 0.85, 1.2].into_iter().enumerate() {
            let size = 0.15 * big.sqrt() * (1.3 - 0.4 * k);
            let push = (5.5 * big.sqrt() * (1.5 - k), 10.5 * big.sqrt() * k);
            self.hurl(Chunk::Acid, foot + Vec3::Y * 0.6, t, (4.0 * big) as i32, push, size, 300 + seed + 50 * n as i32);
        }
    }

    /// Orizzontale, di traverso a chi guarda.
    fn across(&self, at: Vec3) -> Vec3 {
        (self.eye - at).cross(Vec3::Y).normalize_or(Vec3::X)
    }
    /// Un muro d'acido in piedi su `at`: `x` è mezza larghezza, `up` quanto si alza.
    fn splash(&mut self, at: Vec3, x: Vec3, up: Vec3, seed: f32) {
        let y = up * 0.5;
        let heat = x.length() / y.length().max(0.1);
        let at = at + y - Vec3::Y * 0.12;
        self.cloud.cards.push(Card { kind: Kind::Surge, at, x, y, color: ACID, age: 0.0, heat, seed });
    }

    // ------------------------------------------------------------------ Raggio

    /// La luce si raccoglie davanti alle mani, poi parte una lancia che spacca l'aria e solleva la terra ai lati.
    pub(super) fn lance(&mut self, a: Vec3, b: Vec3, r: f32, u: f32, hit: f32) {
        let d = (b - a).normalize_or(Vec3::X);
        if u < 0.0 {
            let k = 1.0 + u / hit;
            for n in 0..14 {
                // schegge di luce risucchiate
                let t = (k * 2.2 + h(n, 61)).fract();
                let q = (vec3(h(n, 62), h(n, 63), h(n, 64)) - 0.5).normalize_or(Vec3::Y) * 2.6;
                let (p, z) = (a + q * (1.0 - t).powi(2), a + q * (1.0 - (t - 0.16).max(0.0)).powi(2));
                self.strip(Kind::Beam, z, p, 0.05 + 0.05 * t, HOLY, 0.2, h(n, 65));
            }
            self.halo_at(a, 0.4 + 1.5 * k * k, HOLY * (0.4 + k));
            self.face(Kind::Star, a, 0.25 + 0.55 * k, HOLY * 1.4, 0.0, 0.0, (self.now * 20.0).floor() * 0.37);
            return;
        }
        let long = a.distance(b);
        let (run, live) = (u / 0.08, u / 0.62);
        if self.just(u) {
            self.lamp(a + d * 3.0, hue(Element::Light), 7.0e6, 0.5);
            self.lamp(a + d * 11.0, hue(Element::Light), 7.0e6, 0.5);
            self.cloud.flare(a, 1.5, 0.09, HOLY * 1.8);
            self.jolt(a, 0.55);
            for k in 1..5 {
                // anelli d'aria che la lancia si lascia dietro
                self.cloud.ring(a + d * 3.6 * k as f32, d, 1.5 + 0.5 * k as f32, 0.26 + 0.05 * k as f32, HOLY * 1.1);
            }
            let end = self.soil.on(b);
            if b.y - end.y < 3.0 {
                self.thump(end, 6.0, HOLY * 1.2, DUST);
                self.cloud.flare(b, 2.6, 0.11, HOLY * 1.8);
                for k in 0..11 {
                    // la lancia si spezza: schegge di luce dritte, più lunghe nel verso in cui andava
                    let out = (self.cloud.any() + d * 0.9 + Vec3::Y * 0.5).normalize_or(d);
                    let (from, long) = (0.5 + 0.7 * self.r(), 2.2 + 4.2 * self.r());
                    let life = 0.16 + 0.03 * k as f32;
                    self.cloud.trace(Kind::Beam, b + out * from, b + out * (from + long), 0.09, life, HOLY * 0.8);
                }
                if self.airy() {
                    self.cloud.gold = true;
                    self.cloud.fireball(b + Vec3::Y * 0.6, d * 6.0 + Vec3::Y * 4.5, 4.2, 2.6, SMUT);
                    self.cloud.eject(end, 14.0, 0.5, 1.3, LOAM);
                    self.cloud.gold = false;
                }
                self.cloud.sparks(b, Vec3::Y, 80, 7.0, 14.0, HOLY * 2.2);
                self.lamp(end + Vec3::Y * 2.0, hue(Element::Light), 7.0e6, 0.5);
            }
        }
        if live < 1.0 {
            // piena per metà del tempo, poi si assottiglia di colpo
            let to = a.lerp(b, run.min(1.0));
            let age = ease((live - 0.45) / 0.55);
            let beat = 1.0 + 0.10 * (self.now * 61.0).sin();
            self.strip(Kind::Lance, a - d * 0.5, to, r * 1.55 * beat, vec4(1.75, 0.98, 0.22, 1.0), age, 0.31);
            let q = self.soil.on(a.lerp(to, 0.5));
            for k in 0..5 {
                let g = self.soil.on(a.lerp(to, (k as f32 + 0.5) / 5.0));
                self.flat(Kind::Glow, g, 3.2, HOLY * 0.30 * (1.0 - age), 0.0, q.x);
            }
        }
        let side = d.cross(Vec3::Y).normalize_or(Vec3::X);
        for k in 0..(long / 0.75) as i32 {
            // il solco resta acceso: lingue basse d'oro che si spengono da chi l'ha lanciata verso il fondo
            let l = 1.2 + k as f32 * 0.75;
            let q = a + d * l;
            let g = self.soil.on(q + side * 0.5 * (h(k, 66) - 0.5));
            let t = u - l * 0.0045 - 0.05;
            let die = ease((t - 0.85 - 0.03 * l - 0.35 * h(k, 67)) / 0.55);
            if q.y - g.y < 2.6 && t > 0.0 && die < 1.0 {
                let tall = (0.7 + 1.1 * h(k, 68)) * (t / 0.08).min(1.0);
                self.strip(Kind::Blaze, g - Vec3::Y * 0.1, g + Vec3::Y * tall, 0.30, GILT, die, h(k, 69));
            }
        }
        for k in 0..(long / 0.9) as i32 {
            let l = 0.6 + k as f32 * 0.9;
            let q = a + d * l;
            let g = self.soil.on(q);
            // la terra si apre solo dove la luce passa bassa
            if q.y - g.y > 2.6 || !self.just(u - l * 0.0045) {
                continue;
            }
            for s in [-1.0, 1.0] {
                let v = side * s * (5.0 + 5.0 * self.r()) + d * 5.0 * self.r() + Vec3::Y * (0.8 + 2.4 * self.r());
                let (size, life) = (0.5 + 0.6 * self.r(), 0.7 + 0.8 * self.r());
                self.puff(g + side * s * 0.5 + Vec3::Y * 0.2, v, size, life, DUST);
            }
            let n = self.soil.normal(q);
            if k % 2 == 0 {
                self.cloud.stamp(Kind::Scorch, g, n, 1.05, 12.0, HOLY);
            }
            self.cloud.embers(g + Vec3::Y * 0.2, 0.7, 4, 3.2, HOLY * 1.7);
        }
        if live < 1.0 {
            for _ in 0..self.few(140.0) {
                let q = a + d * long * self.r();
                let out = self.cloud.any().reject_from(d).normalize_or(side);
                self.mote(q + out * r * 0.7, out * 2.0 + d * 14.0, 0.016, 0.35, HOLY * 1.6);
            }
        }
    }

    /// Il Raggio trasformato: un'onda che esce dalle mani. Ha un corpo vero, perché chi la tiene la guarda d'infilata e un
    /// foglietto girato verso di lui diventerebbe una macchia. `lit` da quanto esce, di `span`; `u` dal colpo.
    pub(super) fn wave(&mut self, a: Vec3, b: Vec3, lit: f32, span: f32, u: f32) {
        let d = (b - a).normalize_or(Vec3::X);
        let end = a.distance(b);
        // esce correndo, e alla fine si assottiglia
        let long = (lit * 110.0).min(end);
        let fat = ease(lit / 0.25) * (1.0 - ease((u - 0.24) / 0.35)) * (1.0 - 0.25 * ease((lit - span + 0.3) / 0.3));
        if fat < 0.02 {
            return;
        }
        let beat = 1.0 + 0.07 * (self.now * 47.0).sin() + 0.05 * (self.now * 31.0).sin();
        // stretta fra le mani, piena dopo qualche metro
        let wide = |l: f32| (0.12 + 1.25 * ease(l / 11.0)) * fat * beat;
        let side = d.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = side.cross(d);
        // un cuore bianco, e attorno la luce: da fuori la si vede per lungo, e i foglietti reggono. Le pulsazioni che le
        // corrono dentro la gonfiano a tratti: è quello che fa vedere che va
        let run = self.now * 9.0;
        let cut = |k: f32| 0.16 * k.max(0.0).powf(1.75);
        for k in 0..26 {
            let (p, q) = (cut(k as f32 - 1.0 + run.fract()).min(long), cut(k as f32 + run.fract()).min(long));
            if q - p < 0.01 {
                continue;
            }
            let swell = (k - run.floor() as i32).rem_euclid(4) == 0;
            let r = wide(0.5 * (p + q)) * if swell { 0.74 } else { 0.54 };
            self.rod(Paint::Solid(Hue::Pale), a + d * p, a + d * (q + 0.02), r);
        }
        for (p, q) in [(0.0, 0.10), (0.06, 0.28), (0.20, 1.0)].map(|(p, q)| (long * p, long * q)) {
            let r = wide(p + (q - p) * 0.6);
            let (x, y) = (a + d * p, a + d * q);
            self.strip(Kind::Lance, x, y, r * 2.1, vec4(2.6, 1.15, 0.14, 1.0), 0.15, 0.31);
            self.strip(Kind::Beam, x, y, r * 1.5, AMBER * 0.9, 0.05, 0.62);
        }
        // anelli che corrono via, e due nastri che le si avvitano attorno
        for k in 0..7 {
            let l = ((self.now * 26.0 + k as f32 * 6.5) % 45.5) + 1.2;
            if l < long {
                self.ring(Paint::Solid(el(Element::Fire)), a + d * l, side, up, wide(l) * 1.25, 0.018 + 0.05 * (l / 12.0).min(1.0), 0.0);
            }
        }
        let now = self.now;
        for s in 0..3 {
            let on = |l: f32| {
                let t = l * 0.9 - now * 21.0 + s as f32 * TAU / 3.0;
                a + d * l + (side * t.cos() + up * t.sin()) * wide(l) * 1.25
            };
            let n = (long.min(24.0) / 0.7) as i32;
            for k in 1..n {
                let l = k as f32 * 0.7;
                self.strip(Kind::Beam, on(l), on(l + 0.75), 0.03 + 0.05 * (l / 10.0).min(1.0), AMBER * 1.3, 0.1, 0.3);
            }
        }
        self.halo_at(a, 0.30 * fat * beat, HOLY * 0.5);
        for _ in 0..self.few(90.0) {
            // schegge risucchiate verso le mani
            let q = self.cloud.any() * (0.9 + 0.8 * self.r());
            self.mote(a + d * 0.6 + q, -q * 3.0 + d * 2.0, 0.010, 0.26, HOLY * 1.4);
        }
        if long < end {
            return;
        }
        // dove batte
        let low = self.soil.on(b);
        let far = b.distance(self.eye);
        self.halo_at(b, (1.6 + 0.05 * far) * beat * fat, HOLY * 0.6);
        self.face(Kind::Star, b - d * 0.6, 2.1 * beat * fat, HOLY * 1.3, 0.0, 0.0, (self.now * 20.0).floor() * 0.37);
        if b.y - low.y > 2.0 {
            return;
        }
        self.lamp(b + Vec3::Y * 1.5, hue(Element::Light), 3.0e6, 0.08);
        for _ in 0..self.few(70.0) {
            let v = (self.cloud.any() + Vec3::Y * 0.9) * (5.0 + 7.0 * self.r());
            self.mote(b, v, 0.04, 0.5, HOLY * 1.6);
        }
        for _ in 0..self.few(16.0) {
            let v = (self.cloud.s() - d * 0.5) * 3.0 + Vec3::Y * (3.0 + 4.0 * self.r());
            let size = 0.7 + 0.8 * self.r();
            self.puff(low + Vec3::Y * 0.3, v, size, 0.8, DUST);
        }
        if self.few(3.2) > 0 {
            if self.airy() {
                self.cloud.gold = true;
                self.cloud.fireball(b + Vec3::Y * 0.6, Vec3::Y * 4.0, 2.6, 1.3, SMUT);
                self.cloud.gold = false;
            }
            let n = self.soil.normal(low);
            self.cloud.stamp(Kind::Scorch, low, n, 1.6, 12.0, HOLY);
            self.jolt(low, 0.25);
        }
    }

    /// La Colonna trasformata: un tornado di fuoco che cammina. `lit` da quanto gira, `on` 1 finché c'è, poi si disfa.
    pub(super) fn twister(&mut self, at: Vec3, r: f32, lit: f32, on: f32) {
        if on <= 0.0 {
            return;
        }
        let up = Vec3::Y;
        let foot = self.soil.on(at);
        let grow = ease(0.35 + lit / 0.8);
        let tall = 21.0 * grow;
        let now = self.now;
        // il fusto non è dritto: si piega e si torce mentre cammina
        let spine = |y: f32| foot + up * y + vec3((now * 1.3 + y * 0.16).sin(), 0.0, (now * 1.05 + y * 0.13).cos()) * (0.012 * y * y).min(2.4);
        let wide = |y: f32| r * (0.42 + 0.055 * y + 0.0045 * y * y) * (0.4 + 0.6 * on);
        // tre imbuti uno dentro l'altro, a tratti perché seguano la piega
        for (n, (k, c, w)) in [(1.0, SOOT * vec4(1.5, 1.1, 0.9, 1.0), 0.85), (0.82, FLAME * 0.75, 1.0), (0.45, BLAZING, 1.0)].into_iter().enumerate() {
            let parts = 5;
            for p in 0..parts {
                let (y, z) = (tall * p as f32 / parts as f32, tall * (p as f32 + 1.25) / parts as f32);
                let (a, b) = (spine(y), spine(z));
                self.strip(Kind::Twist, a, b, wide(z) * k, c.with_w(w * on), 1.0 - on, 0.55 + 0.11 * n as f32 + 0.03 * p as f32);
            }
        }
        // il cuore di fuoco
        self.strip(Kind::Pyre, foot - up * 0.8, spine(tall * 0.75), r * 0.75 * on, BLAZING, 1.0 - on, 0.21);
        // lingue che gli salgono attorno a vite: sono loro a far vedere che gira
        for n in 0..16 {
            let run = now * (0.34 + 0.16 * h(n, 91)) + h(n, 92);
            let high = run.fract();
            let on_it = |k: f32| {
                let y = (high + k).max(0.0) * tall;
                let a = n as f32 * 2.4 - now * 7.5 - (high + k) * 7.0;
                spine(y) + dir(a) * wide(y) * 1.06
            };
            let thin = (high * 6.0).min(1.0) * ((1.0 - high) * 4.0).min(1.0) * on;
            for k in 0..4 {
                let (p, q) = (on_it(-0.045 * k as f32), on_it(-0.045 * (k + 1) as f32));
                let c = if n % 3 == 0 { CORE } else { FLAME * 1.2 };
                self.strip(Kind::Blaze, q, p, (0.50 - 0.09 * k as f32) * thin, c, 0.15 * k as f32, h(n, 93));
            }
        }
        // pezzi di terra e di brace presi nel giro
        for n in 0..30 {
            let high = (now * (0.22 + 0.2 * h(n, 94)) + h(n, 95)).fract();
            let y = high * tall * 0.9;
            let a = n as f32 * 1.9 - now * (5.0 + 2.5 * h(n, 96));
            let q = spine(y) + dir(a) * wide(y) * (1.1 + 0.5 * h(n, 97));
            let turn = Quat::from_euler(EulerRot::XYZ, a * 1.7, a, n as f32);
            let p = if n % 4 == 0 { Paint::Solid(Hue::El(Element::Fire as u8)) } else { Paint::Stone };
            self.put(Shape::Rock, p, q, turn, vec3(0.20, 0.15, 0.24) * (0.5 + 1.3 * h(n, 98)) * on);
        }
        // la gonna di fuoco e polvere ai piedi
        for n in 0..14 {
            let a = n as f32 * TAU / 14.0 - now * 4.0;
            let q = self.soil.on(foot + dir(a) * r * (0.9 + 0.35 * h(n, 99)));
            self.blaze(q, (1.3 + 1.2 * h(n, 88)) * on, 0.55, Element::Fire, 1.0 - on, h(n, 89));
        }
        self.flat(Kind::Glow, foot, r * 3.2, FLAME * 0.9 * on, 0.0, 0.0);
        self.halo_at(spine(4.0), r * 3.0, FLAME * 0.5 * on);
        if on < 0.5 {
            return;
        }
        self.lamp(foot + up * 3.0, Color::srgb(1.0, 0.50, 0.16), 5.0e6, 0.08);
        for _ in 0..self.few(26.0) {
            // la polvere gli corre incontro girando
            let d = dir(self.r() * TAU);
            let q = self.soil.on(foot + d * r * (1.8 + 1.4 * self.r()));
            let v = d.cross(up) * -6.0 - d * 3.5 + up * 1.5;
            let size = 0.7 + 0.7 * self.r();
            self.puff(q + up * 0.3, v, size, 0.7, DUST);
        }
        let n = self.few(80.0);
        self.cloud.embers(foot, r * 1.4, n, 9.0, SPARK);
        for _ in 0..self.few(9.0) {
            let q = spine(tall * (0.8 + 0.2 * self.r()));
            let d = dir(self.r() * TAU);
            self.cloud.soot(q + d * wide(tall) * 0.8, d.cross(up) * -5.0 + up * 3.0, 2.0, 1.3, SOOT, 0.5);
        }
        if self.few(2.5) > 0 {
            let n = self.soil.normal(foot);
            self.cloud.stamp(Kind::Scorch, foot, n, r * 1.3, 12.0, FLAME * 1.2);
            self.jolt(foot, 0.22);
        }
    }

    // ------------------------------------------------------------------ Macerie

    /// Un mulinello di polvere strappa i sassi da terra; ognuno ricade con la sua scia e apre la terra.
    pub(super) fn quarry(&mut self, mid: Vec3, at: &[Vec3], u: f32, s: f32, hit: f32) {
        let foot = self.soil.on(mid);
        if u < 0.0 {
            let k = s / hit;
            let (on, off) = (ease(k / 0.25), ease((k - 0.80) / 0.20));
            let c = (DUST * 0.85).with_w(1.1 * on);
            self.strip(Kind::Twist, foot - Vec3::Y * 0.2, foot + Vec3::Y * 9.0 * on, 4.2, c, off, 0.1);
            self.strip(Kind::Twist, foot - Vec3::Y * 0.2, foot + Vec3::Y * 6.5 * on, 2.4, c * 1.25, off, 0.33);
            for _ in 0..self.few(46.0 * (1.0 - off)) {
                let d = dir(self.r() * TAU) * (2.5 + 2.5 * self.r());
                let v = d.cross(Vec3::Y) * 1.6 - d * 0.9 + Vec3::Y * (2.0 + 5.0 * self.r());
                let (size, life) = (0.6 + 0.7 * self.r(), 0.6 + 0.6 * self.r());
                self.puff(self.soil.on(mid + d) + Vec3::Y * 0.2, v, size, life, DUST);
            }
            for n in 0..26 {
                // sassolini in orbita
                let a = self.now * (6.0 + 3.0 * h(n, 71)) + n as f32 * 1.3;
                let up = 0.5 + 6.5 * ((self.now * 0.7 + h(n, 72)).fract()) * on;
                let q = foot + dir(a) * (0.9 + up * 0.32) + Vec3::Y * up;
                let turn = Quat::from_euler(EulerRot::XYZ, a * 1.7, a, n as f32);
                self.put(Shape::Rock, Paint::Stone, q, turn, vec3(0.09, 0.07, 0.11) * (0.6 + 1.4 * h(n, 73)));
            }
        }
        if at.len() >= crate::sim::miracle::BALL {
            // trasformate non cadono: diventano la Valanga
            return;
        }
        for (k, q) in at.iter().enumerate() {
            // quando tocca terra il pezzo `k`
            let t = u - 0.45 * k as f32 / at.len() as f32;
            if (-0.14..0.10).contains(&t) {
                let fade = ease((t + 0.02) / 0.12);
                let top = *q + Vec3::Y * 8.5;
                self.strip(Kind::Gust, *q + Vec3::Y * 0.5, top, 0.8, DUST.with_w(0.8), fade, h(k as i32, 74));
            }
            if self.just(t) {
                let g = self.soil.on(*q);
                self.skirt(g, 9, 7.5, 0.75, DUST);
                for _ in 0..4 {
                    let v = self.cloud.s() * 1.2 + Vec3::Y * (4.0 + 4.0 * self.r());
                    let size = 0.6 + 0.6 * self.r();
                    self.puff(g + Vec3::Y * 0.3, v, size, 1.3, DUST);
                }
                self.cloud.flare(g + Vec3::Y * 0.3, 1.3, 0.07, vec4(4.0, 2.4, 1.0, 1.0));
                let n = self.soil.normal(g);
                self.cloud.ring(g + n * 0.2, n, 3.0, 0.30, vec4(1.5, 1.1, 0.65, 1.0));
                self.cloud.sparks(g + Vec3::Y * 0.2, Vec3::Y, 16, 8.0, 7.0, SPARK);
                self.jolt(g, 0.28);
                if k % 3 == 0 && self.airy() {
                    self.cloud.eject(g, 13.0, 0.40, 1.2, LOAM);
                    self.cloud.fallout(g, 1.8, DUST.with_w(0.7));
                }
            }
            self.hurl(Chunk::Rock, self.soil.on(*q) + Vec3::Y * 0.3, t, 4, (4.5, 7.5), 0.11, 160 + k as i32);
        }
    }

    /// La Valanga che rotola: la polvere che alza, i pezzi che perde, la terra che salta davanti.
    pub(super) fn avalanche(&mut self, b: &crate::sim::avalanche::Ball, at: Vec3) {
        let up = Vec3::Y;
        if !b.rolling() {
            for _ in 0..self.few(50.0) {
                let d = self.cloud.any();
                self.puff(at + d * b.r, d * 1.5, 0.7, 0.6, DUST);
            }
            return;
        }
        let (dir, r) = (b.dir, b.r);
        let side = dir.cross(up);
        let foot = self.soil.on(at);
        if let Some(h) = b.hop {
            use crate::sim::avalanche::{CROUCH, FLY};
            let u = (1.0 + h.t / CROUCH).clamp(0.0, 1.0);
            let gold = vec4(5.0, 3.1, 1.2, 1.0);
            self.lamp(at + up * r * 1.2, Color::srgb(1.0, 0.74, 0.36), 9.0e6 * u, 0.0);
            if h.t < 0.0 {
                // la luce cerca di uscire, e la polvere le corre sotto
                for _ in 0..self.few(30.0 + 60.0 * u) {
                    let d = self.cloud.any();
                    self.cloud.trace(Kind::Shaft, at + d * r * 0.95, at + d * r * (1.2 + 0.9 * u), 0.10 + 0.14 * u, 0.12, gold * 0.7 * u);
                }
                for _ in 0..self.few(60.0) {
                    let d = self.cloud.any().with_y(0.0).normalize_or(dir);
                    let far = 1.5 + 0.6 * self.r();
                    self.puff(foot + d * r * far + up * 0.3, -d * 5.0 + up * 0.5, 0.8, 0.5, DUST);
                }
                self.jolt(foot, 0.10 + 0.22 * u);
                return;
            }
            let fly = (h.t / FLY).min(1.0);
            if fly < 0.06 {
                self.skirt(self.soil.on(h.from), 10, 13.0, 1.9, DUST);
            }
            // la scia: polvere che le resta dietro, sassi che perde
            for _ in 0..self.few(60.0) {
                let d = self.cloud.any();
                let life = 0.9 + 0.5 * self.r();
                self.puff(at + d * r * 0.8, d * 1.2, 0.5 + 0.35 * r, life, DUST);
            }
            if self.few(40.0) > 0 {
                let d = self.cloud.any();
                self.cloud.sparks(at + d * r * 0.9, d, 3, 5.0, 4.0, SPARK);
            }
            // dove cade
            let k = ease(fly / 0.35);
            self.flat(Kind::Glow, self.soil.on(h.to), r * 1.7 * (0.6 + 0.4 * fly), vec4(0.9, 0.5, 0.18, 1.0) * k * (0.4 + 0.9 * fly), 0.0, 0.0);
            return;
        }
        // appena toccata terra
        let fresh = ease(1.0 - b.t / 0.25);
        if b.t < 0.05 {
            self.skirt(foot, 14, 9.0, 1.2, DUST);
        }
        for _ in 0..self.few(44.0 + 60.0 * fresh) {
            // due ali di polvere ai lati, e la scia dietro
            let s = if self.r() < 0.5 { -1.0 } else { 1.0 };
            let q = self.soil.on(foot + side * s * r * (0.5 + 0.4 * self.r()) - dir * r * 0.8 * self.r()) + up * 0.3;
            let v = side * s * (2.0 + 3.5 * self.r()) - dir * 1.0 + up * (1.0 + 2.5 * self.r());
            let (size, life) = ((0.5 + 0.5 * self.r()) * (0.5 + 0.35 * r), 0.9 + 0.8 * self.r());
            self.puff(q, v, size, life, DUST);
        }
        for _ in 0..self.few(5.0) {
            if self.airy() {
                let q = foot - dir * r * 1.2 + up * r * 0.5;
                self.cloud.fallout(q, r * 0.7, DUST.with_w(0.6));
            }
        }
        // sassi che le saltano davanti e attorno: sempre gli stessi, in giro continuo
        for n in 0..26 {
            let u = (self.now * (1.1 + 0.7 * h(n, 61)) + h(n, 62)).fract();
            let a = (h(n, 63) - 0.5) * 2.6;
            let d = dir * a.cos() + side * a.sin();
            let q = foot + d * r * (0.75 + 0.9 * u) + up * (4.0 * u * (1.0 - u) * (0.5 + 1.5 * h(n, 64)) * 0.5 * r);
            let turn = Quat::from_euler(EulerRot::XYZ, u * 9.0, n as f32, u * 6.0);
            self.put(Shape::Rock, Paint::Stone, q, turn, vec3(0.16, 0.12, 0.19) * (0.5 + 1.3 * h(n, 65)) * (0.6 + 0.2 * r));
        }
        if self.few(9.0) > 0 {
            self.cloud.sparks(foot + dir * r * 0.5 + up * 0.2, up, 8, 7.0, 6.0, SPARK);
            self.jolt(foot, 0.10 + 0.07 * r);
        }
    }

    // ------------------------------------------------------------------ Filo

    /// I due pali li pianta il cielo, una folgore per uno.
    pub(super) fn strike(&mut self, a: Vec3, b: Vec3, u: f32, hit: f32) {
        for (n, q) in [a, b].into_iter().enumerate() {
            if u < 0.0 {
                let k = 1.0 + u / hit;
                self.flat(Kind::Glow, q, 1.4 * k, STORM * k, 0.0, 0.0);
                if k > 0.3 {
                    let to = q + dir(self.now * 31.0 + n as f32) * 0.9 + Vec3::Y * 1.6 * k;
                    self.arc(el(Element::Bolt), q, to, 0.03 * k, n as i32 + (self.now * 20.0) as i32);
                }
                continue;
            }
            if self.just(u) {
                self.lamp(q + Vec3::Y * 2.0, hue(Element::Bolt), 6.0e6, 0.30);
                self.cloud.flare(q + Vec3::Y * 0.4, 1.7, 0.08, STORM * 1.6);
                self.cloud.sparks(q + Vec3::Y * 0.2, Vec3::Y, 46, 10.0, 9.0, STORM * 2.4);
                self.skirt(q, 12, 8.0, 0.6, DUST);
                let norm = self.soil.normal(q);
                self.cloud.stamp(Kind::Crack, q, norm, 1.7, 14.0, STORM * 1.4);
                self.cloud.ring(q + norm * 0.2, norm, 4.2, 0.34, STORM);
                self.jolt(q, 0.40);
            }
            self.hurl(Chunk::Bolt, q + Vec3::Y * 0.8, u, 6, (5.0, 7.0), 0.13, 180 + n as i32);
            let k = u / 0.42;
            if k < 1.0 {
                let loud = STORM.with_w(2.0);
                let lean = dir(n as f32 * 2.2 + 0.6) * 5.0;
                self.strip(Kind::Bolt, q + Vec3::Y * 26.0 + lean, q + Vec3::Y * 1.9, 2.6, loud, k, h(n as i32, 81));
                self.strip(Kind::Bolt, q + Vec3::Y * 24.0 - lean, q + Vec3::Y * 1.9, 1.7, loud, k, h(n as i32, 82));
            }
        }
    }
    /// Un palo di ferro nero con gli isolatori e la punta che sfrigola.
    fn post(&mut self, q: Vec3, seed: i32) {
        let turn = Quat::from_rotation_y(seed as f32);
        self.inked(Shape::Rod, Paint::Iron, q - Vec3::Y * 0.3, turn, vec3(0.060, 2.05, 0.060), 0.014);
        for (y, r) in [(0.42, 0.13), (0.92, 0.12), (1.42, 0.11)] {
            self.inked(Shape::Rod, Paint::Bone, q + Vec3::Y * y, turn, vec3(r, 0.09, r), 0.012);
        }
        self.inked(Shape::Cone, Paint::Iron, q + Vec3::Y * 1.75, turn, vec3(0.09, 0.40, 0.09), 0.014);
        let tip = q + Vec3::Y * 2.1;
        self.halo_at(tip, 0.38 + 0.10 * (self.now * 37.0 + seed as f32).sin(), STORM * 0.9);
    }
    pub(super) fn fence(&mut self, a: Vec3, b: Vec3, seed: i32) {
        self.post(a, seed);
        self.post(b, seed + 1);
        let p = el(Element::Bolt);
        for (k, y) in [0.46, 0.96, 1.46].into_iter().enumerate() {
            self.arc(p, a + Vec3::Y * y, b + Vec3::Y * y, 0.045, seed * 3 + k as i32);
        }
        // ogni tanto una scarica scappa verso terra
        let n = (self.now * 9.0) as i32 + seed * 13;
        if h(n, 83) > 0.35 {
            let q = a.lerp(b, 0.1 + 0.8 * h(n, 84));
            let to = self.soil.on(q + dir(h(n, 85) * TAU) * 0.9);
            self.arc(p, q + Vec3::Y * 0.9, to, 0.03, n);
            self.flat(Kind::Glow, to, 0.8, STORM * 0.8, 0.0, 0.0);
        }
        for _ in 0..self.few(26.0) {
            let q = a.lerp(b, self.r()) + Vec3::Y * (0.4 + self.r());
            self.cloud.sparks(q, Vec3::NEG_Y, 1, 1.5, 3.0, STORM * 2.2);
        }
        self.flat(Kind::Glow, a.lerp(b, 0.5), a.distance(b) * 0.55, STORM * 0.22, 0.0, 0.0);
    }

    // ------------------------------------------------------------------ Corvi

    /// Li chiama un segno rosso a terra e un vortice di penne: poi parlano loro, uno per uno.
    fn murder(&mut self, at: Vec3, r: f32, u: f32, hit: f32) {
        let foot = self.soil.on(at);
        if u < 0.0 {
            let k = 1.0 + u / hit;
            self.flat(Kind::Glow, foot, r * (0.6 + 1.2 * k), OMEN * 0.7 * k, 0.0, 0.0);
            return;
        }
        if self.just(u) {
            self.lamp(foot + Vec3::Y * 1.8, Color::srgb(1.0, 0.16, 0.08), 5.0e6, 0.40);
            self.thump(foot, r * 1.7, OMEN, DUST);
            self.jolt(foot, 0.40);
            for _ in 0..34 {
                let v = self.spot(5.0) + Vec3::NEG_Y * (2.0 + 5.0 * self.r());
                let (size, life) = (0.12 + 0.10 * self.r(), 1.6 + 1.4 * self.r());
                let q = foot + self.spot(r * 1.6) + Vec3::Y * (5.0 + 5.0 * self.r());
                self.plume(q, v, size, life, 2.0, CROW);
            }
        }
    }
    /// Ogni corvo nel gesto che sta facendo, e ciò che gli costa: penne, sangue, terra.
    pub(super) fn ravens(&mut self, all: &[Crow], alpha: f32) {
        self.flock.turns.retain(|id, _| all.iter().any(|c| c.id == *id));
        for c in all {
            let p = c.was.lerp(c.at, alpha);
            let t = c.t + alpha * DT;
            let go = c.vel.normalize_or(Vec3::X);
            let flat = go.with_y(0.0).normalize_or(Vec3::X);
            let seed = c.id as f32 * 1.7;
            let flap = |speed: f32, base: f32, wide: f32| {
                let a = c.age * speed + seed;
                // la mano arriva dopo il braccio, e risalendo si piega: è ciò che fa sembrare vivo il battito
                Wings { arm: base + wide * a.sin(), hand: -0.12 + 0.75 * wide * (a - 1.15).sin(), fold: 0.22 * a.cos().max(0.0) }
            };
            let (look, w) = match c.act {
                Fly::Wheel | Fly::Leave { .. } => (go, flap(11.0, 0.18, 0.50)),
                Fly::Stoop { dur, .. } => {
                    // ali chiuse, e all'ultimo si spalancano per frenare con gli artigli avanti
                    let open = ease((t / dur - 0.72) / 0.22);
                    let w = Wings { arm: 0.55 - 0.25 * (1.0 - open) + 0.35 * open, hand: -0.25 + 0.45 * open, fold: 0.95 * (1.0 - open) };
                    (go.lerp(flat * 0.5 + Vec3::Y * 0.9, open * 0.8), w)
                }
                Fly::Grip { dir, .. } => {
                    let out = dir.with_y(0.0).normalize_or(Vec3::X);
                    (out + Vec3::Y * (0.55 + 0.5 * c.strain()), flap(25.0, 0.30, 0.95))
                }
                Fly::Haul { .. } => (flat + Vec3::Y * 0.55, flap(19.0, 0.25, 0.85)),
            };
            let want = Transform::default().looking_to(look.normalize_or(Vec3::X), Vec3::Y).rotation;
            let k = 1.0 - (-14.0 * self.dt).exp();
            let turn = self.flock.turns.entry(c.id).or_insert(want);
            *turn = turn.slerp(want, k);
            let gone = if let Fly::Leave { .. } = c.act { ease((GONE - t) / 0.4) } else { 1.0 };
            let size = c.size * ease(c.age / 0.25) * gone;
            let root = Transform::from_translation(p).with_rotation(*turn).with_scale(Vec3::splat(size.max(0.01)));
            self.flock.crow(root, w);
            match c.act {
                Fly::Stoop { .. } if c.vel.y < -4.0 => {
                    let back = p + Vec3::Y * 0.4 - go * (c.vel.length() * 0.11);
                    self.strip(Kind::Beam, back, p + Vec3::Y * 0.4, 0.06, OMEN * 0.8, 0.2, 0.3);
                }
                Fly::Grip { dir, .. } => {
                    if self.just(t) {
                        self.cloud.blood(p, Vec3::Y, 10, 4.0, GORE);
                        self.skirt(self.soil.on(p), 6, 4.0, 0.5, DUST);
                        self.jolt(p, 0.18);
                    }
                    // a ogni strattone il sangue schizza dall'anca e volano penne
                    if self.few(34.0 * c.strain()) > 0 {
                        self.cloud.blood(p - dir * 0.75, dir, 5, 3.0 + 4.0 * c.strain(), GORE);
                    }
                    if self.few(9.0) > 0 {
                        let v = self.cloud.s() * 1.6;
                        self.plume(p + Vec3::Y * 0.5, v, 0.10, 1.4, 1.8, CROW);
                    }
                }
                Fly::Haul { .. } if c.held.is_some() && self.few(30.0) > 0 => {
                    self.cloud.blood(p - Vec3::Y * 0.4, Vec3::NEG_Y, 2, 2.5, GORE);
                }
                _ => {}
            }
        }
    }
    /// L'anca che cede: `a` dov'è il corvo, `b` chi ha perso il pezzo.
    fn torn(&mut self, a: Vec3, b: Vec3) {
        let d = (a - b).normalize_or(Vec3::Y);
        let hip = b.lerp(a, 0.35);
        self.cloud.blood(hip, d, 46, 9.0, GORE);
        self.cloud.blood(hip, Vec3::Y, 14, 5.0, GORE);
        self.cloud.flare(hip, 0.45, 0.06, OMEN);
        self.jolt(hip, 0.32);
        for _ in 0..6 {
            let v = d * 3.0 + self.cloud.s() * 2.6;
            self.plume(a, v, 0.13, 1.6, 2.0, CROW);
        }
    }

    // ------------------------------------------------------------------ Locuste

    /// Un pezzo di tappeto lontano o in ombra, sotto gli insetti veri.
    fn swarm(&mut self, at: Vec3, r: f32, seed: f32, age: f32) {
        let q = self.soil.on(at) + Vec3::Y * 0.05;
        let n = self.soil.normal(q);
        let x = n.any_orthonormal_vector() * r * 1.25;
        self.cloud.cards.push(Card { kind: Kind::Swarm, at: q, x, y: n.cross(x), color: BUG, age, heat: 3.0 + r * 3.2, seed });
    }
    /// Un insetto (o un mucchio) a terra o in un salto, col muso verso `go`.
    fn bug(&mut self, m: Model, at: Vec3, go: Vec3, up: Vec3, size: f32) {
        if size > 0.02 {
            let turn = Transform::default().looking_to(go.normalize_or(Vec3::X), up).rotation;
            self.flock.list.push((m, Transform::from_translation(at).with_rotation(turn).with_scale(Vec3::splat(size))));
        }
    }
    /// Una marea che parte dai piedi di chi lancia, corre a terra col fronte che salta, e si chiude sul bersaglio.
    fn plague(&mut self, from: Vec3, at: Vec3, r: f32, u: f32, hit: f32) {
        let foot = self.soil.on(at);
        let ahead = (at - from).with_y(0.0).normalize_or(Vec3::X);
        let side = ahead.cross(Vec3::Y);
        let start = from + ahead * 0.8;
        let s = u + hit;
        // arrivate, saltano addosso a chi c'è: qui a terra non resta niente che giri a vuoto
        let fade = ease((u - 0.02) / 0.30);
        if fade >= 1.0 {
            return;
        }
        // dove sta il numero `n` al tempo `s`: il goal è un posto nel cerchio, in viaggio stanno in una lingua larga
        let place = |n: i32, s: f32, lag: f32| {
            let t = ((s - lag) / hit).clamp(0.0, 1.0);
            let a = n as f32 * 2.4;
            let goal = foot + dir(a + 0.5 * (s * 2.0 + a).sin()) * r * 1.15 * h(n, 101).sqrt();
            let wide = (h(n, 102) - 0.5) * 3.4 * (0.35 + (t * PI).sin());
            (start.lerp(goal, t) + side * wide * (1.0 - t * t), t)
        };
        for n in 0..14 {
            let (q, t) = place(n * 3, s, 0.02 + 0.34 * h(n, 103));
            if t > 0.0 {
                self.swarm(q, (0.9 + 0.5 * h(n, 104)) * ease(t * 4.0) * (1.0 - fade), h(n, 105), 0.0);
            }
        }
        for n in 0..52 {
            let lag = 0.42 * h(n, 106);
            let (q, t) = place(n, s, lag);
            let (z, _) = place(n, s + 0.04, lag);
            if t <= 0.0 {
                continue;
            }
            let hop = (self.now * (13.0 + 4.0 * h(n, 107)) + n as f32).sin().abs() * 0.16;
            let g = self.soil.on(q);
            let size = (0.95 + 0.45 * h(n, 108)) * ease(t * 5.0) * (1.0 - fade);
            self.bug(Model::Heap, g + Vec3::Y * hop, z - q, self.soil.normal(g), size);
        }
        // il fronte salta: archi bassi, ali aperte
        for n in 0..40 {
            let lag = 0.30 * h(n, 109) - 0.05;
            let (q, t) = place(n + 70, s, lag);
            let (z, _) = place(n + 70, s + 0.04, lag);
            if t <= 0.0 {
                continue;
            }
            let k = (self.now * 2.4 + h(n, 110)).fract();
            let high = (0.5 + 1.3 * h(n, 111)) * 4.0 * k * (1.0 - k);
            let go = (z - q).normalize_or(ahead) + Vec3::Y * (0.9 - 1.8 * k);
            let size = (1.25 + 0.5 * h(n, 112)) * ease(t * 5.0) * (1.0 - fade);
            let m = if high > 0.25 { Model::Flying } else { Model::Locust };
            self.bug(m, self.soil.on(q) + Vec3::Y * high, go, Vec3::Y, size);
        }
        if u < 0.0 {
            // terra, paglia e scintille d'ottone sotto il fronte
            let front = self.soil.on(start.lerp(foot, (s / hit).clamp(0.0, 1.0)));
            for _ in 0..self.few(70.0) {
                let v = ahead * 5.0 + self.cloud.s() * 1.6 + Vec3::Y * (1.5 + 2.0 * self.r());
                let q = front + side * 1.6 * (self.r() * 2.0 - 1.0);
                let size = 0.45 + 0.40 * self.r();
                self.puff(q + Vec3::Y * 0.15, v, size, 0.7, DUST);
            }
            self.jolt(front, 0.05);
        } else if self.just(u) {
            self.thump(foot, r * 1.7, AMBER * 0.6, DUST);
            self.lamp(foot + Vec3::Y * 1.5, Color::srgb(1.0, 0.66, 0.16), 4.0e6, 0.4);
            self.jolt(foot, 0.45);
        }
    }
    /// Le Locuste che il gioco muove: chi salta, chi è aggrappata e strappa, chi viene scrollata via.
    pub(super) fn feast(&mut self, sim: &Sim, alpha: f32) {
        // il pezzo di corpo com'è in questo fotogramma: aggrappate vuol dire che non scivolano mai
        let mut seen: HashMap<u32, Option<Transform>> = HashMap::new();
        let mut on = |h: &Hold| -> Option<(Vec3, Vec3, Vec3)> {
            let t = (*seen.entry(h.body).or_insert_with(|| {
                sim.flesh(h.body).map(|b| {
                    Transform::from_translation(b.prev.translation.lerp(b.pose.translation, alpha))
                        .with_rotation(b.prev.rotation.slerp(b.pose.rotation, alpha))
                })
            }))?;
            Some((t.transform_point(h.at), t.rotation * h.up, t.rotation * h.go))
        };
        let crowd = (60.0 / sim.miracles.locusts.len().max(1) as f32).min(1.0);
        for b in &sim.miracles.locusts {
            let t = b.t + alpha * DT;
            let spot = b.hold.as_ref().and_then(&mut on);
            self.locust(b, t, spot, &mut on, alpha, crowd);
        }
    }
    fn locust(
        &mut self,
        b: &Locust,
        t: f32,
        spot: Option<(Vec3, Vec3, Vec3)>,
        on: &mut impl FnMut(&Hold) -> Option<(Vec3, Vec3, Vec3)>,
        alpha: f32,
        crowd: f32,
    ) {
        let free = b.was.lerp(b.at, alpha);
        let buzz = (self.now * (150.0 + 40.0 * b.own(11)) + b.own(12) * TAU).sin();
        let (mut at, mut up, mut go) = (free, Vec3::Y, b.vel.normalize_or(Vec3::X));
        let mut p = Poise::default();
        let mut size = b.size;
        // quanto è impennata sulle zampe di dietro, e una strappata di carne: da dove, e quanto è spessa
        let mut rear = 0.0;
        let mut shred = None;
        match b.act {
            Bug::Leap { dur, .. } if t < 0.0 => {
                // acquattata, puntata verso la preda, il corpo che dondola prima dello scatto
                go = spot.map_or(go, |s| (s.0 - at).with_y(0.0).normalize_or(Vec3::X));
                up = self.soil.normal(at);
                rear = 0.30 * ease(1.0 + t / 0.12) + 0.05 * (self.now * 17.0 + b.own(13) * 9.0).sin();
                size *= ease(1.0 + (t + 0.30).min(0.0) / (dur * 0.5));
            }
            Bug::Leap { dur, .. } => {
                let k = t / dur;
                let turn = ease((k - 0.60) / 0.40);
                p = Poise { kick: k < 0.75, hip: 0.0, open: 1.0, beat: 0.35 + 0.75 * buzz, nod: -0.2 };
                if let Some((q, n, f)) = spot {
                    // arriva di pancia: le zampe davanti toccano per prime
                    up = up.lerp(n, turn).normalize_or(n);
                    go = go.lerp(f, turn).normalize_or(f);
                    at = at.lerp(q, turn * turn);
                }
            }
            Bug::Eat => {
                let Some((q, n, f)) = spot else { return };
                (at, up, go) = (q, n, f);
                let k = (t / BITE).max(0.0);
                // giù la testa, presa, tira all'indietro tremando, e quando cede rincula
                let down = ease(k / 0.18) * (1.0 - ease((k - SNAP) / 0.10));
                let pull = ease((k - 0.24) / 0.30) * (1.0 - ease((k - SNAP) / 0.05));
                let free = if k > SNAP { (1.0 - (k - SNAP) / (1.0 - SNAP)).max(0.0) } else { 0.0 };
                let shake = pull * (self.now * 70.0 + b.own(14) * 9.0).sin();
                rear = 0.42 * pull + 0.55 * free * free - 0.10 * down;
                at += (up * (0.030 * pull + 0.045 * free) - go * (0.045 * pull + 0.05 * free) + up.cross(go) * 0.010 * shake) * size;
                p.nod = 0.75 * down + 0.25 * shake - 0.55 * free;
                p.hip = -0.30 * pull;
                p.open = (pull * 0.55 + free).min(1.0) * if b.own(15) < 0.3 { 1.0 } else { 0.0 };
                p.beat = 0.55 + 0.5 * buzz * free + 0.15 * shake;
                let wound = q + f * 0.15 * size;
                if pull > 0.05 {
                    shred = Some((wound - n * 0.02, 1.0));
                } else if b.full > 0.0 {
                    shred = Some((Vec3::ZERO, b.full));
                }
                if self.just(t - BITE * SNAP) && self.r() < 0.35 + 0.65 * crowd {
                    self.cloud.blood(wound, (n - f * 0.6).normalize_or(n), 5, 3.2, GORE);
                }
            }
            Bug::Crawl { from } => {
                let Some((q, n, f)) = spot else { return };
                let k = ease(t / 0.24);
                let (a, m, g) = on(&from).unwrap_or((q, n, f));
                (at, up) = (a.lerp(q, k), m.lerp(n, k).normalize_or(n));
                go = (q - a).normalize_or(g).lerp(f, k * k).normalize_or(f);
                at += up * 0.02 * (t * 60.0).sin().abs() * size;
                p.hip = 0.12 * (t * 60.0).sin();
            }
            Bug::Thrown => {
                // a zampe all'aria finché non si rigira
                let spin = (b.own(16) * 8.0 + 4.0) * t.min(0.5);
                let side = go.cross(Vec3::Y).normalize_or(Vec3::X);
                let turn = Quat::from_axis_angle(side, -spin * (1.0 - ease((t - 0.40) / 0.15)));
                (up, go) = (turn * Vec3::Y, turn * go.with_y(0.0).normalize_or(Vec3::X));
                p = Poise { kick: (t * 14.0 + b.own(17)).fract() < 0.5, open: 1.0 - ease((t - 0.35) / 0.2), beat: 0.4 + 0.7 * buzz, ..p };
            }
            Bug::Leave { dir } => {
                go = go.lerp(dir, 0.5).normalize_or(dir);
                p = Poise { kick: true, open: 1.0, beat: 0.30 + 0.80 * buzz, ..p };
                size *= 1.0 - ease((t - AWAY + 0.35) / 0.35);
            }
        }
        if size < 0.02 {
            return;
        }
        let look = Transform::default().looking_to(go, up);
        // s'impenna attorno alle zampe di dietro
        let hinge = Transform::from_xyz(0.0, 0.0, 0.10);
        let tilt = hinge * Transform::from_rotation(Quat::from_rotation_x(rear)) * Transform::from_xyz(0.0, 0.0, -0.10);
        let root = Transform::from_translation(at).with_rotation(look.rotation).with_scale(Vec3::splat(size)) * tilt;
        if at.distance(self.eye) > 24.0 {
            let m = if p.kick || p.open > 0.7 { Model::Flying } else { Model::Locust };
            return self.flock.list.push((m, root));
        }
        let jaws = self.flock.locust(root, p);
        if let Some((from, thick)) = shred {
            let from = if from == Vec3::ZERO { jaws - go * 0.02 - up * (0.03 + 0.07 * thick) * size } else { from };
            let d = jaws - from;
            let wide = 0.020 * size * (0.5 + 0.5 * thick);
            let t = Transform::from_translation(from).with_rotation(Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::Y)));
            self.flock.list.push((Model::Shred, t.with_scale(vec3(wide, d.length().max(0.02) + 0.02, wide))));
        }
    }

    // ------------------------------------------------------------------ Zizzania

    /// I rovi bucano la terra tutt'attorno e poi si ritirano.
    fn brambles(&mut self, at: Vec3, r: f32, u: f32) {
        let foot = self.soil.on(at);
        if self.just(u) {
            self.thump(foot, r * 2.0, vec4(1.6, 0.35, 0.75, 1.0), DUST);
            self.jolt(foot, 0.45);
        }
        self.hurl(Chunk::Rock, foot + Vec3::Y * 0.3, u, 8, (r * 1.5, 7.5), 0.12, 230);
        for n in 0..34 {
            let (a, d) = (n as f32 * 2.4, r * ((n as f32 + 0.5) / 34.0).sqrt());
            let q = self.soil.on(at + dir(a) * d);
            let t = u + 0.12 - 0.05 * d;
            if self.just(t) {
                for _ in 0..3 {
                    let v = self.cloud.s() * 1.8 + Vec3::Y * (2.0 + 3.0 * self.r());
                    let size = 0.35 + 0.35 * self.r();
                    self.puff(q + Vec3::Y * 0.1, v, size, 0.8, DUST);
                }
            }
            let left = 1.0 - ease(t / 0.22) + ease((t - 0.75) / 0.45);
            if t < 0.0 || left >= 1.0 {
                continue;
            }
            let lean = dir(a + 2.0 * h(n, 111)) * (0.5 + 0.9 * h(n, 112));
            let high = 1.7 + 1.9 * h(n, 113);
            let (p, z) = (q + lean * 0.35 + Vec3::Y * high * 0.6, q + lean * 1.5 + Vec3::Y * high);
            self.strip(Kind::Thorn, q - Vec3::Y * 0.2, p, 0.42, BRIAR, (left * 2.0 - 1.0).max(0.0), h(n, 114));
            if left < 0.5 {
                self.strip(Kind::Thorn, q.lerp(p, 0.75), z, 0.32, BRIAR, left * 2.0, h(n, 115));
            }
        }
    }
    fn bound(&mut self, at: Vec3, foot: Vec3, r: f32, id: u32, on: f32, thin: f32) {
        let grow = on / 0.40;
        let tall = (at.y - foot.y + r * 0.9).clamp(0.6, 6.0);
        for n in 0..(3.0 * thin).ceil() as i32 {
            let a0 = n as f32 * TAU / 3.0 + id as f32;
            let p = |j: usize| {
                let u = j as f32 / 4.0;
                let wide = r * [1.70, 1.20, 1.05, 0.95, 0.55][j];
                let sway = 0.05 * (self.now * 2.2 + u * 5.0 + a0).sin();
                foot + dir(a0 + u * 3.6 + sway) * wide + Vec3::Y * tall * (u * 1.1 - 0.06)
            };
            let all = [0, 1, 2, 3, 4].map(p);
            for j in 0..4 {
                let left = (1.0 - (grow * 4.0 - j as f32)).max(0.0);
                if left < 1.0 {
                    let d = all[j + 1] - all[j];
                    self.strip(Kind::Thorn, all[j] - d * 0.12, all[j + 1] + d * 0.38, 0.17 + 0.13 * r, BRIAR, left, h(j as i32 + n * 5, 116));
                }
            }
        }
        // la testa gli fuma: attacca chi ha vicino
        for _ in 0..self.few(4.0 * thin) {
            let q = at + Vec3::Y * r * 0.7 + self.spot(r * 0.4);
            let v = Vec3::Y * (0.9 + self.r());
            self.puff(q, v, 0.30 + 0.25 * r, 1.1, VENOM);
        }
    }

    // ------------------------------------------------------------------ Stigmate

    /// Un chiodo da carpentiere lungo un braccio, piantato dall'alto.
    fn nailed(&mut self, at: Vec3, r: f32, id: u32, on: f32, thin: f32) {
        // in mezzo a una folla lampeggia solo qualcuno, o è un muro bianco
        let shown = h(id as i32, 125) < thin * 1.2;
        let tilt = Quat::from_rotation_y(id as f32 * 1.9) * Quat::from_rotation_x(0.20 + 0.25 * h(id as i32, 121));
        let up = tilt * Vec3::Y;
        let big = r.clamp(0.45, 1.6);
        let far = (1.0 - on / 0.13).max(0.0);
        let tip = at + Vec3::Y * r * 0.10 + up * far * 11.0;
        let long = 1.75 * big;
        let w = 0.085 * big;
        if thin > 0.5 {
            self.inked(Shape::Cone, Paint::Iron, tip + up * long * 0.3, tilt * Quat::from_rotation_x(PI), vec3(w, long * 0.3, w), 0.014);
        }
        self.inked(Shape::Rod, Paint::Iron, tip + up * long * 0.3, tilt, vec3(w, long * 0.72, w), 0.014);
        self.inked(Shape::Rod, Paint::Iron, tip + up * long, tilt, vec3(w * 2.7, 0.12 * big, w * 2.7), 0.016);
        if far > 0.0 {
            self.strip(Kind::Beam, tip, tip + up * 6.0, 0.22, vec4(4.5, 0.5, 0.4, 0.9), 0.2, 0.1);
        }
        if self.just(on - 0.13) {
            let hit = tip + up * long * 0.45;
            if shown {
                self.cloud.flare(hit, 0.45 + 0.3 * big, 0.08, vec4(5.0, 1.0, 0.6, 1.0));
            }
            self.cloud.blood(hit, up, 6 + (20.0 * thin) as usize, 4.5, GORE);
        }
        // ancora rovente
        let hot = 1.0 - ease((on - 0.13) / 0.9);
        let pulse = 0.35 + 0.25 * (self.now * 6.0).sin();
        if shown {
            self.halo_at(tip + up * long * 0.55, 0.5 * big, vec4(3.6, 0.35, 0.22, 1.0) * (hot * 1.4 + pulse * 0.6));
        }
        if self.few(3.0 * thin) > 0 {
            let v = self.cloud.s() * 0.6;
            self.drop(tip + up * long * 0.3, v, 0.03, GORE);
        }
    }
    /// Il filo teso fra due feriti: ciò che prende uno lo sente l'altro.
    pub(super) fn thread(&mut self, a: Vec3, b: Vec3, seed: i32) {
        let mid = a.lerp(b, 0.5) - Vec3::Y * a.distance(b).min(6.0) * 0.05;
        self.strip(Kind::Vein, a, mid, 0.12, GORE * 1.5, 0.0, h(seed, 122));
        self.strip(Kind::Vein, mid, b, 0.12, GORE * 1.5, 0.0, h(seed, 123));
        let k = (self.now * 0.9 + h(seed, 124)).fract();
        self.halo_at(a.lerp(b, k), 0.22, vec4(4.5, 0.5, 0.3, 1.0));
    }

    // ------------------------------------------------------------------ Indulgenza

    /// Il sangue si solleva da terra e da chi c'è.
    fn font(&mut self, at: Vec3, r: f32, u: f32) {
        let foot = self.soil.on(at);
        if self.just(u) {
            self.cloud.blood(foot + Vec3::Y * 0.8, Vec3::Y, 90, 7.0, GORE);
            self.thump(foot, r * 1.25, OMEN * 0.45, GORE.with_w(0.75));
            self.lamp(foot + Vec3::Y * 1.5, Color::srgb(1.0, 0.12, 0.08), 5.0e6, 0.4);
            self.cloud.flare(foot + Vec3::Y * 0.8, 1.6, 0.09, OMEN * 1.2);
            self.jolt(foot, 0.40);
        }
        let k = (u + 0.2) / 0.9;
        if !(0.0..1.0).contains(&k) {
            return;
        }
        for n in 0..12 {
            let a = n as f32 * TAU / 12.0 + k * 2.6;
            let d = r * (1.0 - 0.75 * ease(k * 1.3)) * (0.7 + 0.4 * h(n, 131));
            let q = self.soil.on(at + dir(a) * d);
            let z = foot + dir(a + 0.9) * d * 0.45 + Vec3::Y * (1.4 + 4.2 * ease(k * 1.4) * (0.6 + 0.6 * h(n, 132)));
            let out = (1.0 - ease(k / 0.25)).max(ease((k - 0.6) / 0.4));
            self.strip(Kind::Vein, q, z, 0.42, GORE, out, h(n, 133));
        }
    }
    fn bled(&mut self, at: Vec3, r: f32, id: u32, thin: f32) {
        // addosso a chi guarda i nastri gli coprirebbero gli occhi
        if h(id as i32, 137) > thin * 2.0 || at.distance(self.eye) < 2.6 {
            return;
        }
        for n in 0..(2.0 * thin).ceil() as i32 {
            // il sangue gli esce e sale, come tirato
            let a = self.now * 1.6 + n as f32 * PI + id as f32;
            let (q, z) = (at + dir(a) * r * 0.8, at + dir(a + 1.7) * r * 0.45 + Vec3::Y * (r + 0.65));
            self.strip(Kind::Vein, q, z, 0.22, GORE * 1.4, 0.0, h(n + id as i32, 134));
        }
        for _ in 0..self.few(3.5 * thin) {
            let q = at + self.spot(r) + Vec3::Y * r * 0.4;
            self.puff(q, Vec3::Y * 0.8, 0.40, 0.9, GORE.with_w(0.45));
        }
    }
    /// Il sangue che torna a chi lancia: un arco che scorre da `a` a `b`.
    pub(super) fn drain(&mut self, a: Vec3, b: Vec3, k: f32, seed: i32) {
        let side = (b - a).cross(Vec3::Y).normalize_or(Vec3::X) * (h(seed, 135) - 0.5) * 3.0;
        let top = Vec3::Y * (0.5 + 0.10 * a.distance(b));
        let on = |t: f32| a.lerp(b, t) + (side + top) * (t * PI).sin();
        let (from, to) = ((k * 1.7 - 0.7).max(0.0), (k * 1.7).min(1.0));
        for j in 0..4 {
            let at = |j: i32| on(from + (to - from) * j as f32 / 4.0);
            let (p, q) = (at(j), at(j + 1));
            let over = (q - p) * 0.18;
            self.strip(Kind::Vein, p - over, q + over, 0.34, GORE * 1.5, 0.0, h(seed + j, 136));
        }
        if to >= 1.0 && self.few(30.0) > 0 {
            self.halo_at(b, 0.7, vec4(2.2, 0.12, 0.10, 1.0));
        }
    }

    // ------------------------------------------------------------------ una Piaga, tutta

    pub(super) fn descend(&mut self, what: Plague, at: Vec3, r: f32, u: f32, hit: f32, from: Vec3) {
        match what {
            Plague::Crows => self.murder(at, r, u, hit),
            Plague::Locusts => self.plague(from, at, r, u, hit),
            Plague::Tares => self.brambles(at, r, u),
            Plague::Blood => self.font(at, r, u),
            // i chiodi cadono uno per nemico: li mostra chi ce l'ha addosso
            Plague::Stigmata => {
                if u < 0.0 {
                    let k = 1.0 + u / hit;
                    self.flat(Kind::Glow, at, r * 1.3 * k, vec4(1.6, 0.08, 0.06, 1.0) * k, 0.0, 0.0);
                }
            }
        }
    }
    /// Ciò che un nemico ha addosso; `thin` dice, per ogni Piaga, quanto diradarla quando i malati sono tanti.
    pub(super) fn sores(&mut self, on: &Since, at: Vec3, foot: Vec3, r: f32, id: u32, thin: &[f32; 5]) {
        for (k, what) in Plague::ALL.into_iter().enumerate() {
            let (t, thin) = (on[k], thin[k]);
            if t < 0.0 {
                continue;
            }
            match what {
                // corvi e locuste li muove il gioco: vedi `ravens` e `feast`
                Plague::Crows | Plague::Locusts => {}
                Plague::Tares => self.bound(at, foot, r, id, t, thin),
                Plague::Stigmata => self.nailed(at, r, id, t, thin),
                Plague::Blood => self.bled(at, r, id, thin),
            }
        }
    }
    /// Una Piaga che passa da un nemico a un altro, o torna a chi l'ha lanciata.
    pub(super) fn leaps(&mut self, what: Plague, a: Vec3, b: Vec3, k: f32, seed: i32) {
        match what {
            Plague::Blood => self.drain(a, b, k, seed),
            // le si vede saltare una per una: `feast`
            Plague::Locusts => {}
            Plague::Crows => {
                if self.just(k * 0.45) {
                    self.torn(a, b);
                }
            }
            Plague::Stigmata | Plague::Tares => self.thread(a, b, seed),
        }
    }

    // ------------------------------------------------------------------ Cerchio

    /// Il sigillo steso sul terreno, a piastrelle che ne seguono le gobbe.
    fn seal(&mut self, at: Vec3, r: f32, color: Vec4, age: f32) {
        let n = (r * 1.05 / 1.0).ceil() as i32;
        let half = r * 1.05 / n as f32;
        for i in -n..n {
            for j in -n..n {
                let p = at + vec3((i as f32 + 0.5) * 2.0 * half * 0.5, 0.0, (j as f32 + 0.5) * 2.0 * half * 0.5);
                if (p - at).with_y(0.0).length() > r + half {
                    continue;
                }
                let on = |x: f32, z: f32| self.soil.on(p + vec3(x, 0.0, z));
                let s = half * 0.5;
                let (x, y) = ((on(s, 0.0) - on(-s, 0.0)) * 0.5, (on(0.0, s) - on(0.0, -s)) * 0.5);
                let q = self.soil.on(p) + Vec3::Y * 0.10;
                self.cloud.cards.push(Card { kind: Kind::Seal, at: q, x, y, color: color.with_w(r), age, heat: at.z, seed: at.x });
            }
        }
    }
    /// Luce dal cielo, il sigillo che gira e piume che salgono: qui si guarisce.
    pub(super) fn haven(&mut self, at: Vec3, r: f32, on: f32, left: f32) {
        let live = ease(on / 0.35) * ease(left / 0.8);
        let c = vec4(2.6, 1.75, 0.62, 1.0);
        self.seal(at, r, c, 1.0 - live);
        if self.just(on) {
            self.lamp(at + Vec3::Y * 3.0, hue(Element::Light), 7.0e6, 0.7);
            for k in 0..40 {
                let d = dir(k as f32 / 40.0 * TAU);
                let q = self.soil.on(at + d * r * 0.4);
                let v = d * (9.0 + 6.0 * self.r()) + Vec3::Y * 2.0;
                self.mote(q + Vec3::Y * 0.3, v, 0.02, 0.5, HOLY * 1.4);
            }
            self.thump(self.soil.on(at), r * 1.6, HOLY, vec4(0.72, 0.62, 0.42, 0.55));
            self.cloud.flare(at + Vec3::Y * 1.0, 2.6, 0.10, HOLY * 1.5);
            self.jolt(at, 0.35);
        }
        // lame di luce tutt'attorno, sul bordo: in mezzo si deve vedere cosa arriva
        let fall = ease(on / 0.22);
        for n in 0..11 {
            let a = n as f32 / 11.0 * TAU + self.now * 0.10;
            let q = self.soil.on(at + dir(a) * r * (0.90 + 0.12 * h(n, 144)));
            let beat = 0.65 + 0.35 * (self.now * (0.9 + h(n, 145)) + n as f32 * 1.7).sin();
            let (low, wide) = (q + Vec3::Y * 22.0 * (1.0 - fall), 0.8 + 0.9 * h(n, 146));
            self.strip(Kind::Shaft, low, q + Vec3::Y * (9.0 + 9.0 * h(n, 147)), wide, c * 0.75 * beat, 1.0 - live, h(n, 148));
        }
        for _ in 0..self.few(11.0 * live) {
            let q = self.soil.on(at + self.spot(r * 0.95)) + Vec3::Y * 0.2;
            let v = self.spot(0.7) + Vec3::Y * (0.9 + 0.9 * self.r());
            let (size, life) = (0.10 + 0.08 * self.r(), 1.8 + self.r());
            self.plume(q, v, size, life, -0.7, vec4(1.5, 1.35, 1.05, 1.0));
        }
        for _ in 0..self.few(34.0 * live) {
            let q = self.soil.on(at + self.spot(r)) + Vec3::Y * 0.1;
            let v = Vec3::Y * (1.2 + 1.8 * self.r());
            self.mote(q, v, 0.014, 1.1, HOLY * 1.2);
        }
    }

    // ------------------------------------------------------------------ Scudo

    /// Una bolla di tempesta. `near` è quanto si guarda in prima persona, `hurt` quanto ha appena parato.
    pub(super) fn storm(&mut self, at: Vec3, on: f32, left: f32, near: f32, hurt: f32) {
        let live = ease(on / 0.18) * ease(left / 0.5);
        if self.just(on) {
            self.lamp(at + Vec3::Y, hue(Element::Bolt), 4.0e6, 0.4);
            self.skirt(self.soil.on(at), 12, 7.0, 0.5, DUST);
            self.cloud.sparks(at + Vec3::Y, Vec3::Y, 70, 4.0, 13.0, STORM * 2.2);
            let foot = self.soil.on(at);
            let n = self.soil.normal(foot);
            self.cloud.ring(foot + n * 0.2, n, 5.0, 0.36, STORM);
            self.jolt(foot, 0.30);
        }
        let mid = at + Vec3::Y * 1.05;
        if near < 0.4 {
            let to = self.eye - mid;
            let far = to.length().max(1.6);
            // il foglio sta davanti al corpo, rimpicciolito quanto basta perché la bolla resti grande uguale
            let q = mid + to / far * 1.2;
            let r = 1.62 * (far - 1.2) / far * (1.0 + 0.6 * (1.0 - ease(on / 0.18))) * (1.0 + 0.06 * hurt);
            self.face(Kind::Dome, q, r, STORM * 0.62, 1.0 - live, hurt * 1.6, 0.3);
        }
        let p = el(Element::Bolt);
        for n in 0..3 {
            // scariche che le corrono attorno ai piedi
            let a = self.now * 5.0 + n as f32 * TAU / 3.0 + h((self.now * 12.0) as i32 + n, 151);
            let (q, z) = (self.soil.on(at + dir(a) * 1.45), self.soil.on(at + dir(a + 0.9) * 1.6));
            self.arc(p, q + Vec3::Y * 0.1, z + Vec3::Y * 0.12, 0.035 * live, n + (self.now * 12.0) as i32);
        }
        self.flat(Kind::Glow, at, 2.6, STORM * (0.35 + 0.8 * hurt) * live, 0.0, 0.0);
    }
    /// Chi ha colpito lo Scudo si prende la folgore.
    pub(super) fn riposte(&mut self, a: Vec3, b: Vec3, k: f32, seed: i32) {
        let from = a + (b - a).normalize_or(Vec3::X) * 1.4;
        let loud = STORM.with_w(1.8 * (1.0 - k));
        self.strip(Kind::Bolt, from, b, (a.distance(b) * 0.16).clamp(0.4, 1.4), loud, k, h(seed, 152));
        self.strip(Kind::Bolt, from, b, (a.distance(b) * 0.10).clamp(0.3, 0.9), loud, k, h(seed, 153));
        self.halo_at(b, 1.3 * (1.0 - k), STORM * 1.3);
    }

    // ------------------------------------------------------------------ Varco

    /// Lo spazio si rompe come un vetro qui e là; una folgore cade dove si arriva e la corrente resta a terra.
    pub(super) fn rift(&mut self, from: Vec3, to: Vec3, u: f32, hit: f32) {
        let mid = Vec3::Y * 1.4;
        // all'arrivo sta alle spalle di chi esce, non fra lui e chi guarda
        let past = (to - self.eye).with_y(0.0).normalize_or(Vec3::X) * 0.9;
        for (n, q) in [from, to + past].into_iter().enumerate() {
            let foot = self.soil.on(q);
            // chi parte si chiude prima; chi arriva regge un poco di più
            let k = (u + hit) / if n == 0 { 0.62 } else { 0.85 };
            let shut = 0.58;
            let age = (1.0 - ease(k / 0.09)).max(ease((k - 0.40) / 0.22) * 0.35).max(if k > shut { 1.0 } else { 0.0 });
            if age < 1.0 {
                let wide = 2.1 + 0.4 * n as f32;
                self.strip(Kind::Rift, foot - Vec3::Y * 0.5, foot + Vec3::Y * 4.3, wide, STORM, age, 0.2 + 0.4 * n as f32);
                self.flat(Kind::Glow, foot, 3.6, STORM * 1.3 * (1.0 - age), 0.0, 0.0);
                for j in 0..7 {
                    let s = (self.now * 18.0) as i32 * 8 + j + n as i32 * 40;
                    let out = dir(h(s, 161) * TAU) * (1.6 + 2.4 * h(s, 162)) + Vec3::Y * (h(s, 163) * 3.4 - 1.5);
                    self.arc(el(Element::Bolt), foot + mid + out * 0.3, foot + mid + out, 0.06, s);
                }
            }
            if self.just(u) {
                self.lamp(foot + mid, hue(Element::Bolt), 9.0e6, 0.45);
                self.cloud.flare(foot + mid, 2.6, 0.09, STORM * 1.7);
                self.cloud.sparks(foot + mid, Vec3::Y, 90, 4.0, 17.0, STORM * 2.4);
                self.thump(foot, 6.5, STORM * 1.2, DUST);
                self.shards(foot + mid, 26, 10.0);
                let up = self.soil.normal(q);
                self.cloud.stamp(Kind::Crack, foot, up, 3.0, 14.0, STORM * 2.4);
                self.cloud.stamp(Kind::Scorch, foot, up, 2.4, 12.0, STORM * 1.6);
                self.jolt(foot, 0.6);
            }
            // il buco si richiude di colpo: ciò che resta del vetro vola via
            let whole = if n == 0 { 0.62 } else { 0.85 };
            let shut_at = u + hit - whole * shut;
            if self.just(shut_at) {
                self.shards(foot + mid, 40, 13.0);
                self.cloud.shock(foot + mid, 8.0, 0.36, 1.2);
                self.cloud.glow(foot + mid, 4.5, 0.18, STORM * 1.6);
                self.lamp(foot + mid, hue(Element::Bolt), 7.0e6, 0.30);
                self.cloud.sparks(foot + mid, Vec3::Y, 50, 3.0, 14.0, STORM * 2.4);
                self.cloud.ring(foot + mid, (self.eye - foot).normalize_or(Vec3::Z), 4.2, 0.30, STORM * 1.4);
                self.jolt(foot, 0.35);
            }
            self.hurl(Chunk::Bolt, foot + mid, u, 7, (7.0, 6.0), 0.16, 80 + n as i32);
            // la corrente corre via sul terreno e si spegne
            let left = 1.0 - u / 1.25;
            if u > 0.0 && left > 0.0 {
                let far = 1.2 + 4.2 * (1.0 - (1.0 - (u / 0.35).min(1.0)).powi(2));
                for j in 0..(9.0 * left).ceil() as i32 {
                    let s = (self.now * 14.0) as i32 * 16 + j + n as i32 * 77;
                    let a = h(s, 164) * TAU;
                    let (p, z) = (far * (0.25 + 0.4 * h(s, 165)), far * (0.6 + 0.4 * h(s, 166)));
                    let a_ = self.soil.on(foot + dir(a) * p) + Vec3::Y * 0.12;
                    let b_ = self.soil.on(foot + dir(a + 0.5 * h(s, 167)) * z) + Vec3::Y * 0.12;
                    self.arc(el(Element::Bolt), a_, b_, 0.07 * left, s);
                }
            }
        }
        // la folgore che porta chi arriva
        if (0.0..0.34).contains(&u) {
            let foot = self.soil.on(to + past);
            let (age, loud) = (u / 0.34, STORM.with_w(2.0));
            for (n, x) in [5.0, -4.0, 1.0].into_iter().enumerate() {
                let top = foot + Vec3::Y * 27.0 + self.across(foot) * x;
                self.strip(Kind::Bolt, top, foot, 2.8 - 0.6 * n as f32, loud, age, h(n as i32, 168));
            }
        }
        if (0.0..0.22).contains(&u) {
            self.strip(Kind::Bolt, from + mid, to + mid, 1.6, STORM.with_w(2.0), u / 0.22, 0.4);
        }
    }
    /// Schegge di vetro che schizzano via girando su se stesse.
    fn shards(&mut self, at: Vec3, n: usize, speed: f32) {
        for _ in 0..n {
            let d = self.cloud.any();
            let v = d * speed * (0.35 + 0.8 * self.r()) + Vec3::Y * 2.5;
            let (size, life) = (0.10 + 0.34 * self.r().powi(2), 0.8 + 0.8 * self.r());
            let m = Cloud::plain(Kind::Shard, at + vec3(d.x, d.y * 1.5, d.z), v, (size, size), life, STORM);
            self.cloud.add(Mote { lay: Lay::Along(0.0), drag: 1.2, fall: 10.0, ..m });
        }
    }

    // ------------------------------------------------------------------ Slancio

    /// Corre così forte che l'aria gli si condensa addosso e la terra si apre.
    pub(super) fn charge(&mut self, from: Vec3, to: Vec3, dur: f32, s: f32) {
        let d = (to - from).normalize_or(Vec3::X);
        let (up, side) = (Vec3::Y * 1.0, d.cross(Vec3::Y).normalize_or(Vec3::X));
        let long = from.distance(to);
        let k = (s / dur).min(1.0);
        let p = from.lerp(to, k);
        if self.just(s) {
            self.skirt(self.soil.on(from), 18, 9.0, 0.7, DUST);
        }
        let out = ease((s - dur) / 0.35);
        if out < 1.0 {
            // il cono di vapore, stretto davanti e largo dietro
            let nose = p + up + d * 1.1;
            for n in 0..10 {
                let a = n as f32 / 10.0 * TAU + self.now * 3.0;
                let off = side * a.cos() + Vec3::Y * a.sin();
                let back = (3.2 + 2.6 * h(n, 171)).min(long * k + 0.8);
                let tail = nose - d * back + off * (1.0 + 0.5 * h(n, 172));
                self.strip(Kind::Gust, nose + off * 0.25, tail, 0.42, AIR.with_w(1.3), out, h(n, 173));
            }
        }
        if s < dur + self.dt {
            for _ in 0..self.few(150.0) {
                let q = self.soil.on(from.lerp(to, (k - 0.25 * self.r()).max(0.0)));
                let w = if self.r() < 0.5 { -1.0 } else { 1.0 };
                let v = side * w * (4.0 + 6.0 * self.r()) - d * 2.0 + Vec3::Y * (1.0 + 3.0 * self.r());
                let (size, life) = (0.5 + 0.6 * self.r(), 0.7 + 0.8 * self.r());
                self.puff(q + side * w * 0.4 + Vec3::Y * 0.15, v, size, life, DUST);
            }
        }
        if self.just(s - dur) {
            // si ferma, l'aria no
            let foot = self.soil.on(to);
            self.cloud.ring(to + up * 0.6, d, 3.4, 0.28, vec4(1.6, 1.5, 1.2, 1.0));
            self.thump(foot, 4.5, vec4(1.5, 1.35, 1.0, 1.0), DUST);
            self.jolt(foot, 0.35);
            for _ in 0..16 {
                let v = d * (8.0 + 9.0 * self.r()) + self.cloud.s() * 4.0 + Vec3::Y * 1.5;
                let (size, life) = (0.6 + 0.6 * self.r(), 0.5 + 0.5 * self.r());
                self.puff(to + Vec3::Y * 0.7, v, size, life, AIR.with_w(0.5));
            }
        }
    }
    /// L'aria che resta agitata dove è passato.
    pub(super) fn draught(&mut self, a: Vec3, b: Vec3, left: f32) {
        let low = ease(left / 1.5);
        let n = (a.distance(b) / 1.5).ceil() as i32;
        for k in 0..=n {
            let q = self.soil.on(a.lerp(b, k as f32 / n.max(1) as f32));
            let t = (self.now * 1.1 + k as f32 * 0.31).fract();
            let turn = self.now * 7.0 + k as f32;
            let wide = 0.35 + 0.65 * t;
            let (p, z) = (q + dir(turn) * wide + Vec3::Y * t, q + dir(turn + 1.6) * wide + Vec3::Y * (t + 0.25));
            self.strip(Kind::Gust, p, z, 0.28, AIR.with_w(1.1 * low), t * 0.9, h(k, 174));
        }
        for _ in 0..self.few(9.0 * low) {
            let q = self.soil.on(a.lerp(b, self.r()) + self.spot(0.8));
            let v = self.cloud.s() * 1.4 + Vec3::Y;
            self.puff(q + Vec3::Y * 0.1, v, 0.40, 0.8, DUST.with_w(0.6));
        }
    }

    // ------------------------------------------------------------------ Caduta

    /// `body` è chi cade: gli brucia l'aria addosso, poi la terra si apre.
    pub(super) fn meteor(&mut self, body: Vec3, to: Vec3, r: f32, u: f32, hit: f32) {
        let c = vec4(3.2, 1.25, 0.28, 1.0);
        if u < 0.0 {
            // finché si raccoglie in aria non brucia niente
            let k = 1.0 + u / (hit - WIND);
            if k < 0.0 {
                return;
            }
            self.flat(Kind::Glow, to, r * (0.6 + 0.9 * k), c * k, 0.0, 0.0);
            let up = (body - to).normalize_or(Vec3::Y);
            // viene giù di testa: il pugno rompe l'aria, il fuoco gli scorre addosso e si stacca dai piedi
            let (nose, low) = (body - up * 1.5, body + up * 0.55);
            // la scia finisce prima di chi guarda da dietro, o gli riempie lo schermo di fuoco
            let long = (3.0 + 9.0 * k).min(self.eye.distance(low) * 0.42);
            self.strip(Kind::Pyre, low, low + up * long, 0.80, c, 0.0, 0.4);
            self.strip(Kind::Pyre, nose, nose + up * 1.1, 0.42, c * (0.5 + 0.5 * k), 0.0, 0.7);
            self.halo_at(nose, 1.6, c * k);
            for n in 0..5 {
                let off = dir(n as f32 * 1.26 + self.now * 9.0) * 0.9;
                self.strip(Kind::Gust, nose + off * 0.5, low + off + up * long * 1.1, 0.12, AIR.with_w(0.9), 0.2, h(n, 181));
            }
            return;
        }
        let foot = self.soil.on(to);
        if self.just(u) {
            self.lamp(foot + Vec3::Y * 1.5, Color::srgb(1.0, 0.72, 0.38), 9.0e6, 0.35);
            self.cloud.flare(foot + Vec3::Y * 0.8, 2.3, 0.085, vec4(6.0, 4.0, 2.0, 1.0));
            self.skirt(foot, 14, 15.0, 1.0, DUST);
            self.cloud.embers(foot, r, 40, 6.0, SPARK);
            let n = self.soil.normal(to);
            self.cloud.stamp(Kind::Crack, foot, n, 4.8, 20.0, c * 1.5);
            self.cloud.ring(foot + n * 0.3, n, 9.0, 0.45, c);
            self.jolt(foot, 0.9);
            self.cloud.gold = true;
            // la vampa sta dietro di lui, vista da chi gioca: in ginocchio si deve leggere come una sagoma
            let past = (foot - self.eye).with_y(0.0).normalize_or(Vec3::NEG_Z);
            self.cloud.fireball(foot + past * 2.3 + Vec3::Y * 1.1, past * 1.5 + Vec3::Y * 4.0, 3.0, 2.8, SMUT);
            self.cloud.gold = false;
            for k in 0..30 {
                // atterra un angelo: le penne saltano su con l'urto e poi scendono piano
                let d = dir(k as f32 * 2.4 + self.r());
                let v = d * (3.0 + 8.0 * self.r()) + Vec3::Y * (6.0 + 9.0 * self.r());
                let (size, life) = (0.16 + 0.16 * self.r(), 2.2 + 1.8 * self.r());
                let m = Cloud::plain(Kind::Quill, foot + d * 1.4 + Vec3::Y * 0.8, v, (size, size), life, PENNA);
                self.cloud.add(Mote { lay: Lay::Along(0.0), drag: 1.6, fall: 1.7, ..m });
            }
            self.cloud.eject(foot, 18.0, 0.20, 1.6, LOAM);
            self.cloud.surge(foot, 9.5, 1.6, 2.2, DUST.with_w(0.75));
            self.cloud.shock(foot + Vec3::Y, 13.0, 0.40, 1.1);
            for _ in 0..9 {
                let v = self.spot(8.0) + Vec3::Y * (1.0 + 4.0 * self.r());
                let (size, life) = (1.0 + 0.8 * self.r(), 0.35 + 0.35 * self.r());
                self.cloud.fire(foot + Vec3::Y * 0.5, v, size, life, FLAME);
            }
        }
        self.hurl(Chunk::Rock, foot + Vec3::Y * 0.5, u, 11, (7.5, 10.0), 0.20, 200);
        self.hurl(Chunk::Fire, foot + Vec3::Y * 0.5, u, 6, (6.0, 11.0), 0.24, 210);
        let k = u / 0.42;
        if k < 1.0 {
            // schegge d'aria a raggiera
            for n in 0..12 {
                let d = dir(n as f32 / 12.0 * TAU + 0.2);
                let (a, b) = (1.0 + 4.5 * k, 2.0 + 6.5 * (1.0 - (1.0 - k).powi(2)));
                let on = |x: f32| self.soil.on(to + d * x) + Vec3::Y * (0.25 + 0.10 * x);
                let (p, q) = (on(a), on(b));
                self.strip(Kind::Gust, p, q, 0.45, AIR.with_w(1.4), k, h(n, 182));
            }
        }
    }
    /// In cielo: il colpo d'ali che stacca da terra, poi l'aria che lo tiene su.
    pub(super) fn aloft(&mut self, from: Vec3, me: Vec3, t: f32) {
        if t < 0.0 {
            return;
        }
        let foot = self.soil.on(from);
        if self.just(t) {
            self.skirt(foot, 26, 11.0, 0.9, DUST);
            self.cloud.flare(foot + Vec3::Y * 0.4, 1.2, 0.07, vec4(3.6, 3.0, 2.0, 1.0));
        }
        if t < 0.6 {
            let k = t / 0.6;
            self.strip(Kind::Twist, foot, me, 1.5, AIR.with_w(0.9), k, 0.8);
            for n in 0..6 {
                let off = dir(n as f32 * 1.05) * 0.8;
                self.strip(Kind::Gust, me + off * 0.5, me + off - Vec3::Y * 5.0, 0.30, AIR.with_w(1.2), k, h(n, 183));
            }
        }
        for _ in 0..self.few(7.0) {
            let q = me + self.spot(1.1);
            self.plume(q, Vec3::NEG_Y * 1.5, 0.12, 1.8, 1.2, vec4(0.85, 0.82, 0.74, 1.0));
        }
        for n in 0..4 {
            let a = self.now * 4.0 + n as f32 * 1.57;
            let y = Vec3::Y * (-0.7 + 0.2 * (self.now * 3.0 + n as f32).sin());
            self.strip(Kind::Gust, me + dir(a) * 1.5 + y, me + dir(a + 1.2) * 1.5 + y, 0.24, AIR, 0.1, h(n, 184));
        }
    }

    // ------------------------------------------------------------------ Muro

    /// La terra si apre su una fessura rovente e la pietra la sfonda, con getti di fuoco e massi che volano.
    pub(super) fn upheave(&mut self, slabs: &[(Vec3, f32)], u: f32, hit: f32) {
        let Some((mid, a)) = slabs.get(slabs.len() / 2) else { return };
        let (out, side) = (dir(*a), dir(*a).cross(Vec3::Y));
        let foot = self.soil.on(*mid);
        let up = Vec3::Y;
        if u < 0.0 {
            let k = 1.0 + u / hit;
            self.fissure(foot, side, 3.4 * k, 0.5 + 0.4 * k, 0.0);
            return;
        }
        for (n, (q, _)) in slabs.iter().enumerate() {
            // il masso in mezzo esce per primo, gli altri subito dopo
            let t = u - if n == slabs.len() / 2 { 0.0 } else { 0.05 };
            let g = self.soil.on(*q);
            if self.just(t) {
                let norm = self.soil.normal(*q);
                self.cloud.stamp(Kind::Crack, g, norm, 2.6, 24.0, FLAME * 1.5);
                self.lamp(g + up, Color::srgb(1.0, 0.55, 0.22), 4.0e6, 0.40);
                self.cloud.flare(g + up * 0.4, 1.5, 0.08, FLAME * 1.5);
                self.cloud.embers(g, 0.9, 34, 8.0, SPARK);
                // la terra davanti e dietro schizza a punte e ricade: dietro ci sono già le rocce
                let w = if n % 2 == 0 { 0.55 } else { -0.75 };
                self.cloud.eject(g + out * w, 14.0, 0.45, 1.25, LOAM);
            }
            self.hurl(Chunk::Rock, g + up * 0.6, t, 6, (5.5, 9.5), 0.17, 120 + n as i32);
            if n != 1 {
                self.hurl(Chunk::Fire, g + up * 0.8, t, 3, (5.0, 9.0), 0.22, 140 + n as i32);
            }
        }
        if self.just(u) {
            self.cloud.fireball(foot + up * 0.8, up * 5.0, 2.3, 2.2, SMUT);
            self.cloud.shimmer(foot + up * 2.0, 3.2, 2.5);
            self.jolt(foot, 0.7);
            self.thump(foot, 5.5, FLAME, DUST.with_w(0.7));
        }
        if self.just(u - 0.16) {
            // si pianta: un secondo colpo più basso
            self.jolt(foot, 0.45);
            self.skirt(foot, 16, 13.0, 0.6, DUST);
        }
        // getti di fuoco dalla fessura, davanti e dietro
        let jet = u / 0.55;
        if jet < 1.0 {
            for n in 0..12 {
                let x = (n as f32 / 11.0 - 0.5) * 5.6;
                let w = if n % 2 == 0 { 0.62 } else { -0.62 };
                let q = self.soil.on(foot + side * x + out * w);
                let tall = (1.6 + 2.6 * h(n, 191)) * (1.0 - 0.5 * jet) * (u / 0.05).min(1.0);
                self.blaze(q, tall, 0.46, Element::Fire, jet * jet, h(n, 192));
            }
        }
    }
    /// La spaccatura rovente sotto un Muro; `cold` 1 è pietra nera.
    fn fissure(&mut self, foot: Vec3, side: Vec3, long: f32, wide: f32, cold: f32) {
        let n = self.soil.normal(foot);
        let x = side.reject_from(n).normalize_or(side);
        let (at, x, y) = (foot + n * 0.12, x * long, x.cross(n) * wide);
        self.cloud.cards.push(Card { kind: Kind::Fissure, at, x, y, color: FLAME, age: cold, heat: long / wide, seed: h(foot.x as i32, 193) });
    }
    /// Un pezzo di Muro appena salito: finché scotta la terra attorno resta aperta e la brace gli sale addosso.
    pub(super) fn cooling(&mut self, a: Vec3, b: Vec3, t: f32) {
        let cold = t / 4.5;
        if cold >= 1.0 {
            return;
        }
        let (foot, side) = (self.soil.on(a.lerp(b, 0.5)), (b - a).with_y(0.0).normalize_or(Vec3::X));
        let out = side.cross(Vec3::Y);
        for w in [-1.0, 1.0] {
            self.fissure(self.soil.on(foot + out * w * 0.72), side, 0.95, 0.50, cold);
        }
        self.flat(Kind::Glow, foot, 1.9, FLAME * 0.8 * (1.0 - cold).powi(2), 0.0, 0.0);
        for _ in 0..self.few(16.0 * (1.0 - cold)) {
            let w = if self.r() < 0.5 { -0.7 } else { 0.7 };
            let q = foot + side * (self.r() * 1.6 - 0.8) + out * w;
            self.cloud.embers(q, 0.15, 1, 2.6, SPARK * 0.8);
            if self.r() < 0.25 {
                self.cloud.soot(q + Vec3::Y * 0.2, Vec3::Y * 1.2, 0.6, 1.2, SOOT.with_w(0.5), 0.5);
            }
        }
    }
}
