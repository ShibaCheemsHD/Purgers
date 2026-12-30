//! Le montagne oltre la zona: rilievo vero, scavato dall'acqua, con sopra boschi, paesi, un castello e ciò che i demoni
//! hanno lasciato. Nessuno ci arriva: stanno ferme al loro posto e camminando scorrono piano una sull'altra. Le colora
//! `sky.wesl`, che le riconosce dal colore dei vertici: con alfa 0 è terreno (cavità, genere, ferita), con 1 una cosa
//! costruita del suo colore, con 2 una finestra che di notte si accende. Nella seconda
//! uv quanto è fitto il bosco. La luce fine viene da una mappa in pianta, molto più fitta della maglia.
use super::day::Skies;
use super::skin::Sky;
use super::style;
use crate::sim::voxel::hash3;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};
use std::sync::mpsc::{Receiver, channel};

/// Da dove a dove, in metri dal centro della zona. La linea del buio (`sim/gloom.rs`) negli angoli arriva a 905: di qui ai
/// primi colli resta sempre una piana vuota larga quasi trecento metri.
const NEAR: f32 = 1180.0;
const FAR: f32 = 5300.0;
/// Spicchi: si disegnano solo quelli che si guardano.
const SLICES: usize = 16;
const ROUND: usize = 1280;
const DEEP: usize = 176;
/// La pianta su cui scorre l'acqua: caselle per lato, e quanti metri è larga una.
const PLAN: usize = 1024;
const CELL: f32 = 2.0 * FAR / PLAN as f32;
/// Lato della mappa per lo shader: da che parte guarda il terreno, cavità, sole.
pub const MAP: usize = 2048;

fn soft(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Che genere di monti ci sono in una direzione.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    /// Cime aguzze con la neve.
    Alps,
    /// Pareti e torri di roccia chiara.
    Crags,
    /// Tavolati a gradoni, roccia rossa.
    Mesas,
    /// Dorsali tonde coperte di boschi.
    Woods,
    /// Una montagna sola, spaccata in due: dentro brucia ancora.
    Wound,
}
use Kind::*;

struct Land {
    seed: u32,
    /// Dove comincia ogni genere, in giro.
    arcs: Vec<(f32, Kind)>,
    /// Quota delle caselle della pianta, una riga dopo l'altra, e quanta acqua ci passa (da 0 a 1).
    high: Vec<f32>,
    flow: Vec<f32>,
}
impl Land {
    fn new(seed: u32) -> Land {
        let mut kinds = vec![Alps, Woods, Crags, Mesas, Alps, Woods, Wound];
        for i in (1..kinds.len()).rev() {
            kinds.swap(i, (hash3(IVec3::new(i as i32, 1, 0), seed) * (i + 1) as f32) as usize % (i + 1));
        }
        let n = kinds.len() as f32;
        let turn = hash3(IVec3::new(9, 1, 0), seed);
        let arcs = kinds.into_iter().enumerate().map(|(i, k)| ((i as f32 + turn + 0.35 * hash3(IVec3::new(i as i32, 2, 0), seed)) / n * TAU, k)).collect();
        let mut l = Land { seed, arcs, high: vec![], flow: vec![] };
        l.high = rows(PLAN, |j| (0..PLAN).map(|i| l.bulk(cell(i, j))).collect::<Vec<f32>>());
        l.wash();
        l
    }
    fn noise(&self, p: Vec2, k: u32) -> f32 {
        crate::sim::soil::lump(p, self.seed.wrapping_mul(31).wrapping_add(k))
    }
    /// Quanto pesa ogni genere in un punto: ai confini si mescolano.
    fn mix(&self, p: Vec2) -> [f32; 5] {
        let a = p.to_angle() + 0.35 * (self.noise(p / 900.0, 1) - 0.5);
        let mut w = [0.0; 5];
        let n = self.arcs.len();
        for i in 0..n {
            let (from, kind) = self.arcs[i];
            let long = (self.arcs[(i + 1) % n].0 - from).rem_euclid(TAU);
            let x = (a - from - long * 0.5 + TAU * 1.5).rem_euclid(TAU) - TAU * 0.5;
            w[kind as usize] += 1.0 - soft(long * 0.5 - 0.09, long * 0.5 + 0.09, x.abs());
        }
        let all: f32 = w.iter().sum::<f32>().max(0.001);
        w.map(|v| v / all)
    }
    /// Dove sta il centro della montagna spaccata.
    fn wound(&self) -> Vec2 {
        let n = self.arcs.len();
        let i = self.arcs.iter().position(|a| a.1 == Wound).unwrap();
        let long = (self.arcs[(i + 1) % n].0 - self.arcs[i].0).rem_euclid(TAU);
        Vec2::from_angle(self.arcs[i].0 + long * 0.5) * 2900.0
    }
    /// Rumore di pendenze, da -1 a 1: senza le punte a scacchiera di quello di valori.
    fn waves(&self, p: Vec2, k: u32) -> f32 {
        let i = p.floor();
        let f = p - i;
        let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
        let g = |a: f32, b: f32| {
            let t = hash3(IVec3::new((i.x + a) as i32, (i.y + b) as i32, k as i32), self.seed ^ 91) * TAU;
            Vec2::from_angle(t).dot(f - vec2(a, b))
        };
        let (a, b) = (g(0.0, 0.0), g(1.0, 0.0));
        let (c, d) = (g(0.0, 1.0), g(1.0, 1.0));
        ((a + (b - a) * u.x) * (1.0 - u.y) + (c + (d - c) * u.x) * u.y) * 1.5
    }
    /// Creste: ogni ottava pesa di più dove è già alto, così le cime sono spezzate e le valli lisce.
    fn ridges(&self, p: Vec2, k: u32) -> f32 {
        let mut q = p + 0.22 * vec2(self.waves(p * 1.3, k + 1), self.waves(p * 1.3, k + 2));
        let (mut a, mut sum, mut last) = (0.56, 0.0, 1.0);
        for o in 0..4 {
            let v = 1.0 - (self.waves(q, k + 3 + o).powi(2) + 0.006).sqrt();
            let v = v.max(0.0).powi(2) * last;
            sum += v * a;
            last = (v * 1.5).clamp(0.0, 1.0);
            // ogni ottava è girata, o le creste si allineerebbero agli assi
            (q, a) = (Mat2::from_angle(0.65) * q * 2.05, a * 0.46);
        }
        sum
    }
    fn rolls(&self, p: Vec2, k: u32) -> f32 {
        self.noise(p, k) * 0.58 + self.noise(p * 2.1 + 5.0, k + 1) * 0.27 + self.noise(p * 4.4 + 9.0, k + 2) * 0.15
    }
    /// Il rilievo prima dell'acqua.
    fn bulk(&self, p: Vec2) -> f32 {
        let r = p.length();
        let w = self.mix(p);
        // tre gradini: colline, dorsali, la catena grande
        let hills = soft(NEAR, 1500.0, r) * (18.0 + 125.0 * soft(0.25, 0.85, self.rolls(p / 340.0, 20)));
        let middle = soft(1450.0, 2250.0, r) * (1.0 - 0.6 * soft(2500.0, 3300.0, r));
        let back = soft(2500.0, 3900.0, r) * (1.0 - 0.75 * soft(4500.0, FAR, r));
        let pass = soft(0.18, 0.62, self.noise(p / 1500.0, 30));
        // la risalita di `wash` alza tutto di due terzi: qui si parte più bassi
        let mut h = hills * 0.62;
        if w[Alps as usize] > 0.0 {
            h += w[0] * (middle * 210.0 * self.rolls(p / 900.0, 40) + back * (0.40 + 0.60 * pass) * (420.0 * self.rolls(p / 1300.0, 50) + 620.0 * self.ridges(p / 2300.0, 53)));
        }
        if w[Crags as usize] > 0.0 {
            // un piede largo e sopra pareti dritte, tagliate da camini
            let foot = middle * 200.0 * self.rolls(p / 600.0, 60) + back * 420.0 * self.rolls(p / 1000.0, 61);
            let mass = self.rolls(p / 620.0, 64) + 0.10 * (self.noise(p / 90.0, 66) - 0.5) + 0.05 * (self.noise(p / 38.0, 67) - 0.5);
            let wall = soft(0.47, 0.545, mass) * (0.62 + 0.75 * self.noise(p / 210.0, 68)) + 0.30 * soft(0.60, 0.64, mass);
            h += w[1] * (foot * 0.6 + (middle * 0.35 + back) * 360.0 * wall);
        }
        if w[Mesas as usize] > 0.0 {
            let mass = self.rolls(p / 760.0, 70) + 0.07 * (self.noise(p / 120.0, 73) - 0.5) + 0.03 * (self.noise(p / 45.0, 74) - 0.5);
            let steps = 0.30 * soft(0.36, 0.40, mass) + 0.40 * soft(0.47, 0.505, mass) + 0.30 * soft(0.585, 0.61, mass);
            let slope = soft(0.25, 0.65, mass) * 0.35;
            h += w[2] * (middle * 0.55 + back) * 350.0 * (steps + slope);
        }
        if w[Woods as usize] > 0.0 {
            h += w[3] * (middle * 230.0 * self.rolls(p / 520.0, 80) + back * (0.4 + 0.6 * pass) * 560.0 * (0.36 * self.rolls(p / 900.0, 83) + 0.72 * self.ridges(p / 1150.0, 86)));
        }
        if w[Wound as usize] > 0.0 {
            let at = self.wound();
            let (out, side) = (at.normalize(), at.normalize().perp());
            let q = p - at;
            let away = (q.length() * (1.0 + 0.25 * (self.noise(q.normalize_or_zero() * 2.0 + 7.0, 90) - 0.5))) / 1150.0;
            let cone = (1.0 - away).max(0.0).powf(1.35) * 640.0 * (0.80 + 0.45 * self.ridges(p / 520.0, 91));
            // lo spacco guarda verso la zona, storto come un morso
            let x = q.dot(side) - 70.0 * (self.noise(vec2(q.dot(out) / 170.0, 3.0), 95) - 0.5) - 0.10 * q.dot(out);
            let gap = 1.0 - soft(28.0, 150.0, x.abs() + 26.0 * (self.noise(p / 40.0, 96) - 0.5));
            h += w[4] * (middle * 150.0 * self.rolls(p / 500.0, 97) + cone * (1.0 - 0.72 * gap));
        }
        h
    }
    /// Quanto può essere ripido un fianco prima di franare, e quanto l'acqua riesce a scavarlo.
    fn grain(&self, p: Vec2) -> (f32, f32) {
        let w = self.mix(p);
        let hold = w[0] * 1.05 + w[1] * 2.6 + w[2] * 2.2 + w[3] * 0.80 + w[4] * 1.2;
        let soft_ = w[0] + w[1] * 0.45 + w[2] * 0.40 + w[3] * 0.85 + w[4] * 0.9;
        (hold, soft_ * (0.10 + 0.90 * soft(1250.0, 2300.0, p.length())))
    }
    /// Milioni d'anni di pioggia: l'acqua di ogni casella scende nella più bassa accanto, e più ne passa più scava. Le valli
    /// si ramificano e le creste restano in mezzo, da sole. Intanto la montagna risale un po' e i fianchi troppo ripidi franano.
    fn wash(&mut self) {
        const N: usize = PLAN * PLAN;
        // si parte bassi e quasi lisci: la forma la dà la risalita, consumata man mano
        let first = self.high.clone();
        for j in 0..PLAN {
            for i in 0..PLAN {
                let k = j * PLAN + i;
                self.high[k] = first[k] * 0.45 + 9.0 * self.noise(cell(i, j) / 37.0, 130);
            }
        }
        let grain: Vec<(f32, f32)> = {
            let l = &*self;
            rows(PLAN, |j| (0..PLAN).map(|i| l.grain(cell(i, j))).collect::<Vec<_>>())
        };
        let near: [(isize, f32); 8] = [(-1, 1.0), (1, 1.0), (-(PLAN as isize), 1.0), (PLAN as isize, 1.0), (-(PLAN as isize) - 1, 1.4142), (-(PLAN as isize) + 1, 1.4142), (PLAN as isize - 1, 1.4142), (PLAN as isize + 1, 1.4142)];
        let edge = |k: usize| {
            let (i, j) = (k % PLAN, k / PLAN);
            i == 0 || j == 0 || i == PLAN - 1 || j == PLAN - 1
        };
        for turn in 0..34 {
            // la roccia si rompe verso la fine: le ultime piogge ci passano dentro e la legano alle valli
            if turn == 30 {
                self.carve();
            }
            // verso dove scende ognuna; chi sta in una conca si riempie fino all'orlo
            let h = &self.high;
            let down: Vec<(u32, f32)> = rows(PLAN, |j| {
                (0..PLAN)
                    .map(|i| {
                        let k = j * PLAN + i;
                        if edge(k) {
                            return (k as u32, 1.0);
                        }
                        let mut best = (k as u32, 0.0f32);
                        let mut far = 1.0;
                        for (d, long) in near {
                            let q = (k as isize + d) as usize;
                            let fall = (h[k] - h[q]) / long;
                            if fall > best.1 {
                                (best, far) = ((q as u32, fall), long);
                            }
                        }
                        (best.0, far)
                    })
                    .collect::<Vec<_>>()
            });
            // dal basso verso l'alto, a partire da chi non scende più
            let mut many = vec![0u32; N + 1];
            down.iter().enumerate().filter(|(k, d)| d.0 as usize != *k).for_each(|(_, d)| many[d.0 as usize + 1] += 1);
            for k in 0..N {
                many[k + 1] += many[k];
            }
            let mut fill = many.clone();
            let mut from = vec![0u32; N];
            for (k, d) in down.iter().enumerate().filter(|(k, d)| d.0 as usize != *k) {
                from[fill[d.0 as usize] as usize] = k as u32;
                fill[d.0 as usize] += 1;
            }
            let mut line: Vec<u32> = (0..N as u32).filter(|k| down[*k as usize].0 == *k).collect();
            let mut k = 0;
            while k < line.len() {
                let c = line[k] as usize;
                line.extend_from_slice(&from[many[c] as usize..many[c + 1] as usize]);
                k += 1;
            }
            let mut rain = vec![1.0f32; N];
            for k in line.iter().rev() {
                let d = down[*k as usize].0;
                if d != *k {
                    rain[d as usize] += rain[*k as usize];
                }
            }
            self.flow = rain.iter().map(|r| (r.log2() / 15.0).min(1.0)).collect();
            for k in &line {
                let k = *k as usize;
                let (d, long) = (down[k].0 as usize, down[k].1);
                if d == k {
                    if !edge(k) {
                        let brim = near.iter().map(|(d, _)| self.high[(k as isize + d) as usize]).fold(f32::MAX, f32::min);
                        self.high[k] = self.high[k].max(brim + 0.05);
                    }
                    continue;
                }
                let f = 0.075 * grain[k].1 * rain[k].powf(0.46) / long;
                self.high[k] = (self.high[k] + f * self.high[d]) / (1.0 + f);
            }
            // frane e risalita
            let h = &self.high;
            let next = rows(PLAN, |j| {
                (0..PLAN)
                    .map(|i| {
                        let k = j * PLAN + i;
                        if edge(k) {
                            return h[k];
                        }
                        let (mut out, mut mean) = (0.0f32, 0.0);
                        for (d, long) in near {
                            let q = (k as isize + d) as usize;
                            let over = (h[k] - h[q]).abs() - grain[k].0.min(grain[q].0) * CELL * long;
                            out += over.max(0.0) * (h[k] - h[q]).signum();
                            mean += h[q] / 8.0;
                        }
                        let v = h[k] - out * 0.12;
                        let v = v + (mean - v) * 0.02;
                        if turn < 30 { v + first[k].max(0.0) * 0.042 } else { v }
                    })
                    .collect::<Vec<f32>>()
            });
            self.high = next;
        }
    }
    /// L'acqua da sola lascia fianchi di cera. Qui la roccia si rompe: cenge dove uno strato è più duro, costole e camini sulle
    /// pareti, tacche e torrioni sulle creste, spuntoni in mezzo ai boschi. Niente è più fitto di quanto regga la maglia.
    fn carve(&mut self) {
        let l = &*self;
        let next = rows(PLAN, |j| {
            (0..PLAN)
                .map(|i| {
                    let p = cell(i, j);
                    let h = l.high[j * PLAN + i];
                    let r = p.length();
                    if !(NEAR..FAR).contains(&r) {
                        return h;
                    }
                    let (a, b) = (i as isize, j as isize);
                    let g = |e: isize| vec2(l.get(a + e, b) - l.get(a - e, b), l.get(a, b + e) - l.get(a, b - e)) / (2.0 * e as f32 * CELL);
                    let steep = g(2).length();
                    // quanto sporge rispetto a chi ha attorno: positivo sulle creste
                    let e = 20;
                    let crest = (h - (l.get(a + e, b) + l.get(a - e, b) + l.get(a, b + e) + l.get(a, b - e)) / 4.0) / (e as f32 * CELL);
                    let w = l.mix(p);
                    let deep = soft(1250.0, 2100.0, r);
                    // certe pareti sono spaccate, altre lisce e intere: se fosse uguale dappertutto sembrerebbe ghiaia
                    let hard = 0.30 + 0.90 * soft(0.36, 0.62, l.noise(p / 560.0, 150) * 0.7 + l.noise(p / 210.0, 151) * 0.3);
                    let bare = soft(0.45, 1.05, steep) * deep * hard;
                    let v = |size: f32, k| 1.0 - (l.waves(p / size, k).powi(2) + 0.004).sqrt() * 1.6;
                    // costole: in pianta spostano il fianco di qualche metro, in quota tanto più quanto è ripido
                    let ribs = (v(170.0, 140) - 0.45) * 24.0 + (v(82.0, 141) - 0.45) * 11.0 + (v(43.0, 142) - 0.45) * 5.0;
                    let mut out = h + ribs * steep.min(2.4) * bare;
                    // cenge: lo strato duro resta in fuori, il tenero rientra
                    let tall = 58.0 + 34.0 * l.noise(p / 700.0, 143);
                    let bed = (out + p.dot(vec2(0.11, -0.07)) + 26.0 * l.waves(p / 260.0, 144)) / tall;
                    let t = bed - bed.floor();
                    let ledge = (soft(0.22, 0.78, t) - t) * tall;
                    out += ledge * bare * (0.75 * w[Crags as usize] + 0.95 * w[Mesas as usize] + 0.55 * (w[Alps as usize] + w[Wound as usize]) + 0.35 * w[Woods as usize]);
                    // creste: tacche e torrioni
                    let top = soft(0.10, 0.34, crest) * deep * hard;
                    let tooth = soft(0.30, 0.75, l.noise(p / 92.0, 145)) - 0.5 + 0.5 * (v(48.0, 146) - 0.45);
                    out += top * tooth * (46.0 * w[Alps as usize] + 58.0 * w[Crags as usize] + 16.0 * w[Mesas as usize] + 34.0 * w[Woods as usize] + 50.0 * w[Wound as usize]);
                    // spuntoni di roccia sui dossi e sui fianchi, anche delle colline vicine
                    let mass = l.noise(p / 150.0, 147) * 0.6 + l.noise(p / 52.0, 148) * 0.4;
                    let tor = soft(0.60, 0.70, mass + 0.35 * crest.clamp(-0.2, 0.3)) * soft(1280.0, 1520.0, r);
                    out + tor * (0.5 + l.noise(p / 38.0, 149)) * (16.0 + 26.0 * deep * (w[Woods as usize] + w[Alps as usize]))
                })
                .collect::<Vec<f32>>()
        });
        self.high = next;
    }
    /// Dove arriva il sole, casella per casella: si rifà quando si è spostato.
    fn shade(&self, sun: Vec3) -> Vec<u8> {
        rows(PLAN, |j| {
            (0..PLAN)
                .map(|i| {
                    let p = cell(i, j);
                    if !(NEAR..FAR).contains(&p.length()) {
                        return 255;
                    }
                    (self.sunny(p, self.high[j * PLAN + i] + 5.0, sun) * 255.0) as u8
                })
                .collect::<Vec<u8>>()
        })
    }
    fn get(&self, i: isize, j: isize) -> f32 {
        let c = |v: isize| v.clamp(0, PLAN as isize - 1) as usize;
        self.high[c(j) * PLAN + c(i)]
    }
    /// Quota in un punto qualsiasi: una superficie morbida, senza gli spigoli delle caselle.
    fn at(&self, p: Vec2) -> f32 {
        let r = p.length();
        if r <= NEAR || r >= FAR {
            return -14.0;
        }
        let q = (p + FAR) / CELL - 0.5;
        let (i, f) = (q.floor(), q - q.floor());
        let w = |t: f32| [(1.0 - t).powi(3) / 6.0, (3.0 * t * t * t - 6.0 * t * t + 4.0) / 6.0, (-3.0 * t * t * t + 3.0 * t * t + 3.0 * t + 1.0) / 6.0, t * t * t / 6.0];
        let (u, v) = (w(f.x), w(f.y));
        let mut h = 0.0;
        for b in 0..4 {
            for a in 0..4 {
                h += self.get(i.x as isize + a as isize - 1, i.y as isize + b as isize - 1) * u[a] * v[b];
            }
        }
        h - 14.0 * (1.0 - soft(NEAR, NEAR * 1.12, r))
    }
    /// Le costole della roccia, troppo fitte per la maglia: le vede solo la luce.
    fn ribs(&self, p: Vec2, steep: f32) -> f32 {
        let v = |size: f32, k| (1.0 - (self.waves(p / size, k).powi(2) + 0.01).sqrt()) * size;
        steep * (v(64.0, 120) * 0.20 + v(27.0, 121) * 0.22 + v(13.0, 122) * 0.16)
    }
    /// La mappa per lo shader, coi suoi livelli più piccoli in coda: da che parte guarda (xz), cavità, acqua.
    fn map(&self) -> Vec<u8> {
        let step = 2.0 * FAR / MAP as f32;
        let on = |i: usize, j: usize| vec2(i as f32 + 0.5, j as f32 + 0.5) * step - FAR;
        let coarse = rows(MAP, |j| (0..MAP).map(|i| self.at(on(i, j))).collect::<Vec<f32>>());
        let c = |v: isize| v.clamp(0, MAP as isize - 1) as usize;
        let slope = |h: &[f32], i: usize, j: usize| {
            let (i, j) = (i as isize, j as isize);
            vec2(h[c(j) * MAP + c(i + 1)] - h[c(j) * MAP + c(i - 1)], h[c(j + 1) * MAP + c(i)] - h[c(j - 1) * MAP + c(i)]) / (2.0 * step)
        };
        let fine = rows(MAP, |j| (0..MAP).map(|i| coarse[j * MAP + i] + self.ribs(on(i, j), soft(0.35, 1.1, slope(&coarse, i, j).length()))).collect::<Vec<f32>>());
        let mut out = rows(MAP, |j| {
            (0..MAP)
                .flat_map(|i| {
                    let g = slope(&fine, i, j);
                    let n = vec3(-g.x, 1.0, -g.y).normalize();
                    // cavità a due misure: il canalone e la valle
                    let ring = |e: isize| {
                        let (i, j) = (i as isize, j as isize);
                        let sum: f32 = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().map(|(a, b)| coarse[c(j + b * e) * MAP + c(i + a * e)]).sum();
                        (sum / 4.0 - coarse[j as usize * MAP + i as usize]) / (e as f32 * step)
                    };
                    let hollow = (ring(4) * 0.9 + ring(14) * 0.7).clamp(-1.0, 1.0) * 0.5 + 0.5;
                    let water = self.flow[(j * PLAN / MAP) * PLAN + i * PLAN / MAP];
                    [n.x * 0.5 + 0.5, n.z * 0.5 + 0.5, hollow, water].map(|v| (v * 255.0 + 0.5) as u8)
                })
                .collect::<Vec<u8>>()
        });
        let (mut from, mut side) = (0, MAP);
        while side > 1 {
            let half = side / 2;
            for j in 0..half {
                for i in 0..half {
                    for k in 0..4 {
                        let v = |a: usize, b: usize| out[from + ((j * 2 + b) * side + i * 2 + a) * 4 + k] as u32;
                        let mean = (v(0, 0) + v(1, 0) + v(0, 1) + v(1, 1) + 2) / 4;
                        out.push(mean as u8);
                    }
                }
            }
            (from, side) = (from + side * side * 4, half);
        }
        out
    }
    fn normal(&self, p: Vec2, e: f32) -> Vec3 {
        let d = |v: Vec2| self.at(p + v * e) - self.at(p - v * e);
        vec3(-d(Vec2::X), 2.0 * e, -d(Vec2::Y)).normalize()
    }
    /// Quanto sole arriva: 0 dietro un'altra montagna.
    fn sunny(&self, p: Vec2, y: f32, sun: Vec3) -> f32 {
        let flat = sun.xz().normalize_or(Vec2::X);
        let rise = sun.y / sun.xz().length().max(0.05);
        let (mut t, mut open) = (24.0, 1.0f32);
        while t < 2600.0 {
            let q = ((p + flat * t + FAR) / CELL - 0.5).round();
            let over = self.get(q.x as isize, q.y as isize) - (y + rise * t);
            open = open.min(1.0 - soft(-0.035 * t, 0.012 * t + 3.0, over));
            t *= 1.22;
        }
        open
    }
    /// Il punto migliore dove mettere qualcosa: si vede dalla zona, è quasi in piano, sta in alto.
    fn perch(&self, a: f32, spread: f32, r: (f32, f32), n: u32) -> Vec2 {
        let mut best = (f32::MIN, Vec2::from_angle(a) * r.0);
        for k in 0..36 {
            let d = Vec2::from_angle(a + spread * (k as f32 / 35.0 - 0.5));
            let (mut x, mut top) = (NEAR, 0.0f32);
            while x < r.1 {
                let p = d * x;
                let h = self.at(p);
                let up = h / x;
                if x > r.0 && up > top - 0.004 {
                    let flat = self.normal(p, 18.0).y;
                    let v = up * 9.0 + flat * 2.2 + 0.35 * hash3(IVec3::new(k, x as i32, n as i32), self.seed);
                    if v > best.0 {
                        best = (v, p);
                    }
                }
                top = top.max(up);
                x += 14.0;
            }
        }
        best.1
    }
}
/// Il centro di una casella della pianta.
fn cell(i: usize, j: usize) -> Vec2 {
    vec2(i as f32 + 0.5, j as f32 + 0.5) * CELL - FAR
}
/// Fa `n` righe su più processori, lasciandone uno a chi gioca.
fn rows<T: Send>(n: usize, f: impl Fn(usize) -> Vec<T> + Sync) -> Vec<T> {
    let work = std::thread::available_parallelism().map_or(2, |n| n.get()).saturating_sub(1).clamp(1, 6);
    let all: Vec<usize> = (0..n).collect();
    std::thread::scope(|s| {
        let jobs: Vec<_> = all.chunks(n.div_ceil(work)).map(|c| (c, &f)).map(|(c, f)| s.spawn(move || c.iter().flat_map(|j| f(*j)).collect::<Vec<T>>())).collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    })
}
/// Il punto `i` del giro `j`.
fn spot(i: usize, j: usize) -> Vec2 {
    Vec2::from_angle(i as f32 / ROUND as f32 * TAU) * NEAR * (FAR / NEAR).powf(j as f32 / (DEEP - 1) as f32)
}

#[derive(Default)]
struct Form {
    pos: Vec<Vec3>,
    nor: Vec<Vec3>,
    uv: Vec<Vec2>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
    /// In y quanto è fitto il bosco dove si sta costruendo.
    now: Vec2,
}
impl Form {
    fn put(&mut self, p: Vec3, n: Vec3, c: [f32; 4]) -> u32 {
        self.pos.push(p);
        self.nor.push(n);
        self.uv.push(self.now);
        self.col.push(c);
        self.pos.len() as u32 - 1
    }
    /// Una faccia piana: gira da sola dalla parte che guarda fuori da `mid`.
    fn face(&mut self, p: &[Vec3], mid: Vec3, c: [f32; 4]) {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Y);
        let out = n.dot(p[0] - mid) >= 0.0;
        let n = if out { n } else { -n };
        let s = self.pos.len() as u32;
        p.iter().for_each(|v| _ = self.put(*v, n, c));
        for k in 1..p.len() as u32 - 1 {
            self.idx.extend(if out { [s, s + k, s + k + 1] } else { [s, s + k + 1, s + k] });
        }
    }
    /// Un tronco di piramide: base, lato lungo e corto, altezza, quanto si stringe in cima.
    fn block(&mut self, at: Vec3, long: Vec3, half: Vec2, high: f32, thin: f32, c: [f32; 4]) {
        let side = long.cross(Vec3::Y);
        let ring = |y: f32, k: f32| [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)].map(|(a, b)| at + long * half.x * a * k + side * half.y * b * k + Vec3::Y * y);
        let (lo, hi) = (ring(0.0, 1.0), ring(high, thin));
        let mid = at + Vec3::Y * high * 0.5;
        for k in 0..4 {
            let q = (k + 1) % 4;
            self.face(&[lo[k], lo[q], hi[q], hi[k]], mid, c);
        }
        if thin > 0.0 {
            self.face(&hi, mid, c);
        }
    }
    /// Un tetto a due falde.
    fn roof(&mut self, at: Vec3, long: Vec3, half: Vec2, high: f32, c: [f32; 4]) {
        let side = long.cross(Vec3::Y);
        let q = |a: f32, b: f32| at + long * half.x * a + side * half.y * b;
        let top = |a: f32| at + long * half.x * a + Vec3::Y * high;
        let mid = at + Vec3::Y * high * 0.3;
        for b in [1.0, -1.0] {
            self.face(&[q(1.0, b), q(-1.0, b), top(-1.0), top(1.0)], mid, c);
            self.face(&[q(b, 1.0), q(b, -1.0), top(b)], mid, c);
        }
    }
    fn tower(&mut self, at: Vec3, r: f32, high: f32, thin: f32, c: [f32; 4]) {
        const N: usize = 9;
        let ring = |y: f32, r: f32| std::array::from_fn::<_, N, _>(|k| at + Quat::from_rotation_y(k as f32 / N as f32 * TAU) * Vec3::X * r + Vec3::Y * y);
        let (lo, hi) = (ring(0.0, r), ring(high, r * thin));
        let mid = at + Vec3::Y * high * 0.5;
        for k in 0..N {
            let q = (k + 1) % N;
            self.face(&[lo[k], lo[q], hi[q], hi[k]], mid, c);
        }
        self.face(&hi, mid, c);
    }
    /// Un osso curvo: parte da terra, sale e si piega.
    fn bone(&mut self, a: Vec3, b: Vec3, c: Vec3, r: f32, tone: [f32; 4]) {
        let on = |t: f32| a.lerp(b, t).lerp(b.lerp(c, t), t);
        let start = self.pos.len() as u32;
        for i in 0..=10u32 {
            let t = i as f32 / 10.0;
            let d = (on((t + 0.05).min(1.0)) - on((t - 0.05).max(0.0))).normalize();
            let u = d.any_orthonormal_vector();
            let v = d.cross(u);
            for k in 0..6 {
                let g = k as f32 / 6.0 * TAU;
                let n = u * g.cos() + v * g.sin();
                self.put(on(t) + n * r * (1.0 - 0.8 * t * t), n, tone);
            }
        }
        for i in 0..10u32 {
            for k in 0..6u32 {
                let (p, q) = (start + i * 6 + k, start + i * 6 + (k + 1) % 6);
                self.idx.extend([p, q, p + 6, q, q + 6, p + 6]);
            }
        }
    }
    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, super::mesh::usage())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

const STONE: [f32; 4] = [0.50, 0.46, 0.38, 1.0];
const OLD: [f32; 4] = [0.34, 0.32, 0.29, 1.0];
const TILE: [f32; 4] = [0.46, 0.20, 0.12, 1.0];
const SLATE: [f32; 4] = [0.17, 0.18, 0.20, 1.0];
const BONE: [f32; 4] = [0.70, 0.64, 0.50, 1.0];
const LAMP: [f32; 4] = [0.95, 0.62, 0.25, 2.0];

/// Chi costruisce sulle montagne.
struct Crew<'a> {
    land: &'a Land,
    form: Form,
}
impl Crew<'_> {
    fn dice(&self, k: usize, n: u32) -> f32 {
        hash3(IVec3::new(k as i32, n as i32, 77), self.land.seed)
    }
    fn stand(&mut self, p: Vec2, sink: f32) -> Vec3 {
        let y = self.land.at(p);
        vec3(p.x, y - sink, p.y)
    }
    fn house(&mut self, p: Vec2, turn: f32, size: f32, k: usize) {
        let at = self.stand(p, 4.0);
        let long = Quat::from_rotation_y(turn) * Vec3::X;
        let (half, high) = (vec2(5.0 + 3.0 * self.dice(k, 1), 4.0) * size, (4.0 + 4.0 * self.dice(k, 2)) * size + 4.0);
        let shade = 0.80 + 0.45 * self.dice(k, 3);
        let c = [STONE[0] * shade * 1.15, STONE[1] * shade * 1.10, STONE[2] * shade, 1.0];
        self.form.block(at, long, half, high, 1.0, c);
        self.form.roof(at + Vec3::Y * high, long, half * vec2(1.05, 1.18), 3.4 * size, if self.dice(k, 4) < 0.8 { TILE } else { SLATE });
        // qualche finestra, dalla parte che guarda la zona
        if self.dice(k, 5) < 0.6 {
            let side = long.cross(Vec3::Y);
            let out = side * -side.dot(at).signum();
            let x = long * half.x * (self.dice(k, 6) - 0.5);
            self.form.block(at + x + out * (half.y - 0.2) + Vec3::Y * (high - 3.0 * size), long, vec2(0.9, 0.5) * size, 1.5 * size, 1.0, LAMP);
        }
    }
    fn village(&mut self, mid: Vec2, k: usize) {
        let n = 16 + (14.0 * self.dice(k, 10)) as usize;
        for i in 0..n {
            // fitte in mezzo, rade ai bordi
            let a = i as f32 * 2.4;
            let p = mid + Vec2::from_angle(a) * (9.0 + 11.5 * (i as f32).sqrt()) * vec2(1.35, 0.9);
            self.house(p, a * 0.5 + 0.5 * self.dice(k + i, 11), 1.05, k * 40 + i);
        }
        // la chiesa col campanile
        let at = self.stand(mid, 4.0);
        let long = Quat::from_rotation_y(TAU * self.dice(k, 12)) * Vec3::X;
        self.form.block(at, long, vec2(13.0, 6.5), 18.0, 1.0, STONE);
        self.form.roof(at + Vec3::Y * 18.0, long, vec2(13.6, 7.6), 7.0, TILE);
        let t = at + long * 15.5;
        self.form.block(t, long, Vec2::splat(3.6), 36.0, 0.94, STONE);
        self.form.block(t + Vec3::Y * 29.0, long, vec2(4.0, 1.5), 4.0, 1.0, LAMP);
        self.form.block(t + Vec3::Y * 36.0, long, Vec2::splat(4.2), 14.0, 0.0, SLATE);
    }
    fn castle(&mut self, mid: Vec2) {
        let at = self.stand(mid, 0.0);
        const N: usize = 7;
        let ring: [Vec2; N] = std::array::from_fn(|k| mid + Vec2::from_angle(k as f32 / N as f32 * TAU) * (44.0 + 16.0 * self.dice(k, 20)));
        for k in 0..N {
            let (p, q) = (ring[k], ring[(k + 1) % N]);
            let a = self.stand(p, 14.0);
            let ruin = self.dice(k, 21);
            let high = if ruin < 0.25 { 24.0 } else { 40.0 + 14.0 * ruin };
            self.form.tower(a, 8.5, high, 0.92, OLD);
            if ruin > 0.45 {
                self.form.tower(a + Vec3::Y * high, 10.2, 13.0, 0.05, SLATE);
            }
            let m = self.stand((p + q) * 0.5, 16.0);
            let d = (q - p).normalize();
            self.form.block(m, vec3(d.x, 0.0, d.y), vec2(p.distance(q) * 0.5, 3.0), if ruin < 0.25 { 22.0 } else { 34.0 }, 1.0, OLD);
        }
        // il mastio, più alto di tutto
        self.form.block(at - Vec3::Y * 8.0, Vec3::X, vec2(15.0, 12.0), 74.0, 0.93, OLD);
        self.form.roof(at + Vec3::Y * 66.0, Vec3::X, vec2(15.5, 12.8), 15.0, SLATE);
        self.form.tower(at + vec3(15.0, -8.0, 9.0), 6.0, 92.0, 0.95, OLD);
        self.form.tower(at + vec3(15.0, 84.0, 9.0), 7.6, 17.0, 0.05, SLATE);
        for k in 0..5 {
            let h = 18.0 + 9.0 * k as f32;
            let out = -at.with_y(0.0).normalize();
            self.form.block(at + out * 14.0 + Vec3::Y * h + out.cross(Vec3::Y) * (k as f32 * 5.0 - 10.0), out.cross(Vec3::Y), vec2(1.0, 3.0), 3.0, 1.0, LAMP);
        }
    }
    /// Un acquedotto che passa una valle, con qualche campata caduta.
    fn arches(&mut self, a: Vec2, b: Vec2) {
        let n = (a.distance(b) / 24.0) as usize;
        let d = (b - a).normalize();
        let long = vec3(d.x, 0.0, d.y);
        let top = self.land.at(a).max(self.land.at(b)) + 26.0;
        let fallen = |c: &Self, k: usize| c.dice(k / 2, 30) < 0.22;
        for k in 0..=n {
            let p = a.lerp(b, k as f32 / n as f32);
            let at = self.stand(p, 6.0);
            let whole = !fallen(self, k);
            let high = (top - at.y).max(8.0) * if whole { 1.0 } else { 0.35 + 0.4 * self.dice(k, 31) };
            self.form.block(at, long, vec2(3.6, 3.4), high, 0.86, OLD);
            if whole && k < n && !fallen(self, k + 1) {
                let mid = vec3(p.x, top, p.y) + long * 12.0;
                self.form.block(mid - Vec3::Y * 1.0, long, vec2(12.1, 2.9), 7.0, 1.0, OLD);
                for s in [1.0, -1.0] {
                    // le spalle dell'arco
                    let q = mid + long * s * 9.2;
                    let mut tip = [q + long * s * 2.9, q - long * s * 4.4, q + long * s * 2.9 - Vec3::Y * 9.0];
                    tip.iter_mut().for_each(|v| v.y -= 1.0);
                    for z in [2.6, -2.6] {
                        let off = long.cross(Vec3::Y) * z;
                        self.form.face(&tip.map(|v| v + off), q - Vec3::Y * 3.0, OLD);
                    }
                    let off = long.cross(Vec3::Y) * 2.6;
                    self.form.face(&[tip[1] + off, tip[1] - off, tip[2] - off, tip[2] + off], q + Vec3::Y * 4.0, OLD);
                }
            }
        }
    }
    /// Lo scheletro di qualcosa di enorme, mezzo sepolto.
    fn carcass(&mut self, mid: Vec2) {
        let d = Vec2::from_angle(mid.to_angle() + 1.25);
        let long = vec3(d.x, 0.0, d.y);
        let side = long.cross(Vec3::Y);
        for k in 0..9 {
            let t = k as f32 - 4.0;
            let at = self.stand(mid + d * t * 25.0, 5.0);
            let big = (1.0 - (t / 5.6).powi(2)).sqrt() * (0.88 + 0.24 * self.dice(k, 41));
            for s in [1.0, -1.0] {
                if self.dice(k * 2 + (s > 0.0) as usize, 40) < 0.14 {
                    continue;
                }
                let foot = at + side * s * 34.0 * big;
                self.form.bone(foot, foot + side * s * 26.0 * big + Vec3::Y * 78.0 * big, at + side * s * 7.0 + Vec3::Y * 92.0 * big + long * 6.0, 4.6 * big, BONE);
            }
        }
    }
    fn mill(&mut self, p: Vec2, k: usize) {
        let at = self.stand(p, 3.0);
        self.form.tower(at, 6.5, 25.0, 0.72, STONE);
        self.form.tower(at + Vec3::Y * 25.0, 5.6, 6.0, 0.1, SLATE);
        let out = -at.with_y(0.0).normalize();
        let side = out.cross(Vec3::Y);
        let hub = at + Vec3::Y * 24.0 + out * 6.5;
        for b in 0..4 {
            let a = 0.5 + self.dice(k, 50) + b as f32 * TAU / 4.0;
            let (d, w) = (side * a.cos() + Vec3::Y * a.sin(), side * -a.sin() + Vec3::Y * a.cos());
            let q = [hub, hub + d * 17.0, hub + d * 17.0 + w * 2.6, hub + d * 3.0 + w * 2.6];
            self.form.face(&q, hub - out, OLD);
        }
    }
    /// Una torre di guardia su uno sperone: mozza, o col tetto e il fuoco acceso.
    fn watch(&mut self, p: Vec2, k: usize) {
        let at = self.stand(p, 8.0);
        let high = 38.0 + 20.0 * self.dice(k, 90);
        let ruin = self.dice(k, 91) < 0.45;
        self.form.tower(at, 8.0, high * if ruin { 0.72 } else { 1.0 }, 0.84, OLD);
        if ruin {
            // mezza canna ancora in piedi
            self.form.block(at + Vec3::new(3.6, high * 0.70, 0.0), Vec3::X, vec2(2.6, 5.0), high * 0.34, 0.55, OLD);
        } else {
            self.form.tower(at + Vec3::Y * high, 8.4, 5.0, 1.0, LAMP);
            self.form.tower(at + Vec3::Y * (high + 5.0), 10.5, 13.0, 0.04, SLATE);
        }
        // il muro che scendeva lungo la cresta
        let d = Vec2::from_angle(TAU * self.dice(k, 92));
        for i in 1..6 {
            let q = p + d * (i as f32 * 15.0 + 4.0);
            let a = self.stand(q, 9.0);
            self.form.block(a, vec3(d.x, 0.0, d.y), vec2(8.2, 2.2), 10.0 + 11.0 * self.dice(k * 9 + i, 93), 0.96, OLD);
        }
    }
    /// Una chioma: tonda o a punta.
    fn tree(&mut self, p: Vec2, k: usize, size: f32) {
        let at = self.stand(p, 1.0);
        let big = (0.62 + 0.6 * self.dice(k, 60)) * size;
        let tone = 0.75 + 0.9 * self.dice(k, 61);
        let pine = self.land.noise(p / 420.0, 9) > 0.52;
        let c = if pine { [0.045 * tone, 0.070 * tone, 0.034 * tone, 1.0] } else { [0.105 * tone, 0.125 * tone, 0.040 * tone, 1.0] };
        // qualche macchia è già d'autunno
        let c = if !pine && self.land.noise(p / 130.0, 12) + 0.25 * self.dice(k, 63) > 0.74 { [0.150 * tone, 0.112 * tone, 0.040 * tone, 1.0] } else { c };
        let rings: &[(f32, f32)] = if pine { &[(1.0, 3.6), (7.0, 2.6), (15.0, 0.0)] } else { &[(0.8, 2.4), (3.6, 4.4), (6.8, 3.4), (9.4, 0.0)] };
        let start = self.form.pos.len() as u32;
        let sides = if size > 1.2 { 4u32 } else { 5 };
        for (y, r) in rings {
            for g in 0..sides {
                let d = Quat::from_rotation_y((g as f32 / sides as f32 + 0.1 * tone) * TAU) * Vec3::X;
                self.form.put(at + (d * *r * (0.62 + 0.75 * self.dice(k * 7 + g as usize + *y as usize * 31, 62)) + Vec3::Y * *y) * big, (d + Vec3::Y * (y / 10.0 - 0.2)).normalize(), c);
            }
        }
        for j in 0..rings.len() as u32 - 1 {
            for g in 0..sides {
                let (p, q) = (start + j * sides + g, start + j * sides + (g + 1) % sides);
                self.form.idx.extend([p, q, p + sides, q, q + sides, p + sides]);
            }
        }
    }
}

/// Quanto è fitto il bosco, da 0 a 1: lo stesso per il colore del terreno e per le chiome vere.
fn wood(land: &Land, p: Vec2, high: f32) -> f32 {
    let v = land.noise(p / 170.0, 100) * 0.6 + land.noise(p / 52.0, 101) * 0.4;
    let woods = land.mix(p)[Woods as usize];
    soft(0.50, 0.58, v + 0.16 * woods + 0.12 * soft(120.0, 260.0, high)) * (1.0 - soft(380.0, 520.0, high + 200.0 * (v - 0.5)))
}

fn build(land: &Land) -> Vec<Mesh> {
    let mut crew = Crew { land, form: default() };
    let turn = TAU * crew.dice(0, 70);
    for k in 0..11 {
        let a = turn + (k as f32 + 0.5 * crew.dice(k, 71)) / 11.0 * TAU;
        let r = if k % 2 == 0 { (1290.0, 1560.0) } else { (1560.0, 2000.0) };
        let p = land.perch(a, 0.4, r, k as u32);
        crew.village(p, k);
    }
    for k in 0..4 {
        let p = land.perch(turn + 0.5 + k as f32 * 1.6, 0.4, (1290.0, 1480.0), 20 + k as u32);
        crew.mill(p, k);
    }
    for k in 0..2 {
        crew.castle(land.perch(turn + 0.9 + 3.3 * k as f32, 0.9, (1300.0, 2100.0), 40 + 3 * k));
        crew.carcass(land.perch(turn + 3.6 + 2.7 * k as f32, 0.8, (1300.0, 1600.0), 41 + 3 * k));
    }
    for k in 0..9 {
        let p = land.perch(turn + 0.3 + k as f32 * 0.7, 0.5, if k % 3 == 0 { (1320.0, 1620.0) } else { (1620.0, 2600.0) }, 50 + k as u32);
        crew.watch(p, k);
    }
    for k in 0..3 {
        let a = turn + 0.8 + 2.1 * k as f32;
        let r = 1330.0 + 90.0 * k as f32;
        crew.arches(Vec2::from_angle(a) * r, Vec2::from_angle(a + 0.36) * (r + 90.0));
    }
    // gli alberi vicini hanno la loro sagoma
    let mut k = 0;
    for j in 0..26 {
        let r = 1250.0 + 13.0 * j as f32;
        let n = (r * TAU / 11.0) as usize;
        for i in 0..n {
            k += 1;
            let p = Vec2::from_angle((i as f32 + crew.dice(k, 80)) / n as f32 * TAU) * (r + 13.0 * crew.dice(k, 81));
            // fitti dove è bosco, qualcuno sparso altrove
            let steep = 1.0 - land.normal(p, 8.0).y;
            if steep < 0.27 && crew.dice(k, 82) < 0.02 + 0.66 * wood(land, p, land.at(p)) {
                crew.tree(p, k, 1.0);
            }
        }
    }
    // più lontano ogni sagoma vale un gruppetto; sulle creste e sotto le pareti si staccano dal cielo e dalla roccia
    let mut r = 1590.0;
    while r < 2900.0 {
        let gap = r * 0.0155;
        let n = (r * TAU / gap) as usize;
        for i in 0..n {
            k += 1;
            let p = Vec2::from_angle((i as f32 + crew.dice(k, 80)) / n as f32 * TAU) * (r + gap * crew.dice(k, 81));
            let steep = 1.0 - land.normal(p, 14.0).y;
            if steep < 0.27 && crew.dice(k, 82) < 0.04 + 0.60 * wood(land, p, land.at(p)) {
                crew.tree(p, k, 1.45);
            }
        }
        r += gap * 1.15;
    }
    // le cose costruite si dividono fra gli spicchi, secondo dove stanno
    let extra = crew.form;
    let mut forms: Vec<Form> = (0..SLICES).map(|s| slice(land, s)).collect();
    let mut to: Vec<Option<(usize, u32)>> = vec![None; extra.pos.len()];
    for t in extra.idx.chunks(3) {
        let s = (extra.pos[t[0] as usize].xz().to_angle().rem_euclid(TAU) / TAU * SLICES as f32) as usize % SLICES;
        for v in t {
            let i = *v as usize;
            let n = match to[i] {
                Some((q, n)) if q == s => n,
                _ => {
                    forms[s].now = extra.uv[i];
                    let n = forms[s].put(extra.pos[i], extra.nor[i], extra.col[i]);
                    to[i] = Some((s, n));
                    n
                }
            };
            forms[s].idx.push(n);
        }
    }
    forms.into_iter().map(Form::mesh).collect()
}
fn slice(land: &Land, s: usize) -> Form {
    const W: usize = ROUND / SLICES;
    let mut f = Form::default();
    for j in 0..DEEP {
        for i in s * W..=(s + 1) * W {
            let p = spot(i, j);
            let h = land.at(p);
            let e = p.length() * 0.0075;
            let n = land.normal(p, e);
            let w = land.mix(p);
            let cut = if w[Wound as usize] > 0.5 {
                let at = land.wound();
                let q = p - at;
                let x = q.dot(at.normalize().perp()) - 0.10 * q.dot(at.normalize());
                (1.0 - soft(30.0, 190.0, x.abs())) * (1.0 - soft(500.0, 900.0, q.length()))
            } else {
                0.0
            };
            // genere: 0 bosco e alpi, 1 tavolati rossi, a metà le pareti chiare
            let kind = w[Mesas as usize] + 0.5 * w[Crags as usize];
            f.now = vec2(0.0, wood(land, p, h));
            f.put(vec3(p.x, h, p.y), n, [0.0, kind, cut, 0.0]);
        }
    }
    let row = W as u32 + 1;
    for j in 0..DEEP as u32 - 1 {
        for i in 0..W as u32 {
            let a = j * row + i;
            f.idx.extend([a, a + 1, a + row, a + 1, a + row + 1, a + row]);
        }
    }
    f
}

#[derive(Component)]
pub struct Peak;
#[derive(Default)]
pub struct Shown {
    seed: Option<u32>,
    work: Option<Mutex<Receiver<(Arc<Land>, Vec<Mesh>, Vec<u8>)>>>,
    land: Option<Arc<Land>>,
    /// Da dove veniva il sole quando si sono fatte le ombre, e quelle in arrivo.
    sun: Vec3,
    dark: Option<Mutex<Receiver<Vec<u8>>>>,
}
/// Un luogo nuovo ha montagne nuove: si scolpiscono in sottofondo, già dal deposito, e poi si mettono al posto delle vecchie.
/// La forma dura tutta la partita; quando il sole si è spostato si rifanno solo le ombre.
pub fn show(
    mut cmd: Commands,
    now: Res<Skies>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut skies: ResMut<Assets<Sky>>,
    sky: Single<&MeshMaterial3d<Sky>, With<super::Dome>>,
    mut old: Query<(Entity, &mut Visibility), With<Peak>>,
    mut shown: Local<Shown>,
) {
    for (_, mut v) in &mut old {
        v.set_if_neq(if now.out { Visibility::Visible } else { Visibility::Hidden });
    }
    let shown = &mut *shown;
    let seed = now.now.from.seed;
    if shown.seed != Some(seed) {
        shown.seed = Some(seed);
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let land = Land::new(seed);
            let (all, map) = (build(&land), land.map());
            _ = tx.send((Arc::new(land), all, map));
        });
        shown.work = Some(Mutex::new(rx));
    }
    // nelle prove si aspetta: il primo fotogramma deve già averle
    let wait = super::prova::running() && now.out;
    if let Some((land, all, map)) = shown.work.as_ref().and_then(|w| ready(w, wait)) {
        shown.work = None;
        (shown.land, shown.sun, shown.dark) = (Some(land), Vec3::ZERO, None);
        old.iter().for_each(|(e, _)| cmd.entity(e).despawn());
        let seen = if now.out { Visibility::Visible } else { Visibility::Hidden };
        for m in all {
            cmd.spawn((Peak, style::Bare, Mesh3d(meshes.add(m)), MeshMaterial3d(sky.0.clone()), NotShadowCaster, NotShadowReceiver, seen));
        }
        if let Some(mut s) = skies.get_mut(&sky.0) {
            s.relief = Some(images.add(picture(MAP, map, TextureFormat::Rgba8Unorm)));
        }
    }
    let Some(land) = &shown.land else { return };
    let Some(sun) = skies.get(&sky.0).map(|s| s.dome.sun.xyz()).filter(|s| s.y > 0.02) else { return };
    if now.out && shown.dark.is_none() && shown.sun.dot(sun) < 0.9985 {
        shown.sun = sun;
        let (tx, rx) = channel();
        let land = land.clone();
        std::thread::spawn(move || _ = tx.send(land.shade(sun)));
        shown.dark = Some(Mutex::new(rx));
    }
    if let Some(dark) = shown.dark.as_ref().and_then(|w| ready(w, wait)) {
        shown.dark = None;
        if let Some(mut s) = skies.get_mut(&sky.0) {
            s.sunlit = Some(images.add(picture(PLAN, dark, TextureFormat::R8Unorm)));
        }
    }
}
fn ready<T>(from: &Mutex<Receiver<T>>, wait: bool) -> Option<T> {
    let rx = from.lock().unwrap();
    if wait { rx.recv().ok() } else { rx.try_recv().ok() }
}
/// Una figura quadrata; se i dati lo permettono, coi livelli più piccoli in coda.
fn picture(side: usize, data: Vec<u8>, format: TextureFormat) -> Image {
    let size = Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 1 };
    let mut image = Image::new_uninit(size, TextureDimension::D2, format, RenderAssetUsages::RENDER_WORLD);
    if data.len() > side * side * format.block_copy_size(None).unwrap() as usize {
        image.texture_descriptor.mip_level_count = side.ilog2() + 1;
    }
    image.data = Some(data);
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le montagne ci sono in ogni direzione, non pesano troppo e non escono dai loro confini.
    /// Un'occhiata veloce senza scheda video: la pianta e il giro d'orizzonte. `SEME=3 POSE=dir cargo test vedi_montagne -- --ignored`
    #[test]
    #[ignore]
    fn vedi_montagne() {
        let get = |k: &str| std::env::var(k).ok();
        let seed = get("SEME").and_then(|v| v.parse().ok()).unwrap_or(3);
        let at = std::time::Instant::now();
        let land = Land::new(seed);
        println!("erosione {:?}", at.elapsed());
        let sun = vec3(0.6, 0.42, 0.5).normalize();
        let (map, dark) = (land.map(), land.shade(sun));
        println!("mappa {:?} {:?}", at.elapsed(), land.arcs);
        let tone = |p: Vec2, y: f32| {
            let q = ((p + FAR) / (2.0 * FAR) * MAP as f32).as_uvec2().min(UVec2::splat(MAP as u32 - 1));
            let t = &map[(q.y as usize * MAP + q.x as usize) * 4..][..4];
            let (nx, nz) = (t[0] as f32 / 127.5 - 1.0, t[1] as f32 / 127.5 - 1.0);
            let n = vec3(nx, (1.0 - nx * nx - nz * nz).max(0.0).sqrt(), nz);
            let base = if n.y < 0.72 { vec3(0.36, 0.34, 0.31) } else if y > 520.0 { Vec3::splat(0.9) } else { vec3(0.22, 0.27, 0.12) };
            let light = n.dot(sun).max(0.0) * dark[(q.y as usize / 2) * PLAN + q.x as usize / 2] as f32 / 255.0 * 1.4 + 0.35 * (1.3 - t[2] as f32 / 255.0);
            base * light
        };
        let save = |name: &str, w: usize, h: usize, px: Vec<Vec3>| {
            let mut out = format!("P6 {w} {h} 255\n").into_bytes();
            out.extend(px.iter().flat_map(|c| c.clamp(Vec3::ZERO, Vec3::ONE).to_array().map(|v| (v.powf(1.0 / 2.2) * 255.0) as u8)));
            std::fs::write(format!("{}/{name}.ppm", get("POSE").unwrap_or("/tmp".into())), out).unwrap();
        };
        save("pianta", 1024, 1024, (0..1024 * 1024).map(|k| { let p = cell(k % 1024, k / 1024); tone(p, land.at(p)) }).collect());
        const W: usize = 4800;
        const H: usize = 400;
        let mut px = vec![vec3(0.5, 0.6, 0.7); W * H];
        for x in 0..W {
            let d = Vec2::from_angle(x as f32 / W as f32 * TAU);
            let (mut r, mut top) = (NEAR, 0.0f32);
            while r < FAR {
                let p = d * r;
                let y = land.at(p);
                let up = ((y - 10.0) / r * W as f32 / TAU + 20.0).clamp(0.0, H as f32 - 1.0);
                if up > top {
                    let c = tone(p, y).lerp(vec3(0.5, 0.6, 0.7), 1.0 - (-r / 9000.0).exp());
                    for v in top as usize..=up as usize {
                        px[(H - 1 - v) * W + x] = c;
                    }
                    top = up;
                }
                r += 3.0;
            }
        }
        save("giro", W, H, px);
    }

    #[test]
    fn montagne_sane() {
        for seed in [1, 7] {
            let at = std::time::Instant::now();
            let all = build(&Land::new(seed));
            let tris: usize = all.iter().map(|m| m.indices().unwrap().len() / 3).sum();
            let mut top = 0.0f32;
            for m in &all {
                let p = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
                let high = p.iter().map(|p| p[1] / p[0].hypot(p[2])).fold(0.0, f32::max);
                assert!(p.iter().flatten().all(|v| v.is_finite()));
                assert!(high > 0.05, "in una direzione non c'è niente: {high}");
                top = top.max(high);
            }
            println!("seme {seed}: {tris} triangoli, cima a {top:.2}, {:?}", at.elapsed());
            assert!(tris < 900_000 && top < 0.45);
        }
    }
}
