//! Il passo di un arto solo. Le zampe di una bestia seguono lo stesso ritmo, ma ognuna lo interpreta: parte un po' prima
//! o dopo, corta o lunga, alta o radente, ogni tanto esita. Niente è un ciclo che si ripete: i dadi si tirano a ogni passo.
//! Il dolore entra qui: un arto ferito resta giù poco, si alza svelto e cerca terra più vicino al corpo.
use super::voxel::hash3;
use bevy::math::{IVec3, Vec2, vec2};

/// Un dado da -1 a 1, sempre lo stesso per lo stesso individuo, arto, volta e uso.
pub fn dice(id: u32, limb: usize, nth: u32, what: u32) -> f32 {
    hash3(IVec3::new(id as i32, limb as i32, nth as i32), 500 + what) * 2.0 - 1.0
}
/// Un movimento lento che non si ripete mai uguale, circa da -1 a 1.
pub fn drift(t: f32, seed: f32) -> f32 {
    ((t + seed).sin() + (t * 1.618 + seed * 2.3).sin() * 0.7 + (t * 0.577 - seed * 1.7).sin() * 0.6) / 1.9
}

#[derive(Clone, Copy)]
pub struct Step {
    /// Quanta parte del passo in aria è fatta; 1 = a terra.
    u: f32,
    /// Il turno di questa zampa è già passato senza che si alzasse.
    armed: bool,
    /// Secondi a terra, e quanto ancora esita.
    sat: f32,
    hold: f32,
    pub nth: u32,
    quick: f32,
    /// Quanto alza questo passo, 1 = il solito, e di quanto manca il segno.
    pub lift: f32,
    pub stray: Vec2,
}
impl Default for Step {
    fn default() -> Step {
        Step { u: 1.0, armed: true, sat: 0.0, hold: 0.0, nth: 0, quick: 1.0, lift: 1.0, stray: Vec2::ZERO }
    }
}

/// Com'è messo l'arto in questo istante.
pub struct Cue {
    pub id: u32,
    pub limb: usize,
    /// È il suo turno nel ritmo comune.
    pub turn: bool,
    /// Cicli al secondo; zero = la bestia è ferma.
    pub rate: f32,
    /// Quanto è lontano da dove vorrebbe stare: a 1 non può più aspettare il suo turno.
    pub off: f32,
    pub pain: f32,
}
impl Step {
    /// Fa passare il tempo. `Some(0..1)` mentre l'arto è in aria.
    pub fn run(&mut self, c: &Cue, dt: f32) -> Option<f32> {
        let rate = c.rate.max(1.2);
        if self.u >= 1.0 {
            self.sat += dt;
            self.armed |= !c.turn;
            let ready = c.turn && self.armed;
            if ready {
                self.hold -= dt;
            }
            let walk = c.rate > 0.0 && ready && self.hold <= 0.0;
            // da fermo si sposta solo chi è fuori posto; ogni tanto uno cambia appoggio
            let shift = c.rate == 0.0 && (c.off > 0.45 || self.sat > 3.5 + 3.0 * dice(c.id, c.limb, self.nth, 9));
            if !(walk || shift || c.off > 1.0 && self.sat > 0.08) {
                return None;
            }
            self.nth += 1;
            let d = |what| dice(c.id, c.limb, self.nth, what);
            self.quick = 1.0 + 0.24 * d(0) + 0.5 * c.pain;
            self.lift = 1.0 + 0.38 * d(1) + 0.35 * c.pain;
            self.stray = vec2(d(2), d(3)) * (1.0 + 0.8 * c.pain);
            // una volta su otto esita, e chi è ferito più spesso
            let stall = d(4) > 0.75 - 0.5 * c.pain;
            self.hold = (0.05 + 0.05 * d(5) + if stall { 0.13 } else { 0.0 }) / rate;
            (self.u, self.sat, self.armed) = (0.0, 0.0, false);
        }
        self.u = (self.u + rate * 2.0 * self.quick * dt).min(1.0);
        Some(self.u)
    }
    /// L'arto sta facendo altro: quando torna a camminare riparte da capo.
    pub fn busy(&mut self) {
        (self.u, self.sat, self.armed) = (1.0, 0.0, true);
    }
}

/// La memoria del dolore di ogni arto, e da che parte è stato colpito il corpo.
#[derive(Clone, Copy)]
pub struct Ache<const N: usize> {
    pub limb: [f32; N],
    /// Quello che non passa più: una zampa colpita zoppica finché campa.
    scar: [f32; N],
    /// Nello spazio del corpo: x a destra, y in avanti; lunga al massimo 1.
    pub side: Vec2,
}
impl<const N: usize> Default for Ache<N> {
    fn default() -> Self {
        Ache { limb: [0.0; N], scar: [0.0; N], side: Vec2::ZERO }
    }
}
impl<const N: usize> Ache<N> {
    pub fn hurt(&mut self, k: usize, by: f32) {
        self.limb[k] = (self.limb[k] + by).min(1.0);
        self.scar[k] = (self.scar[k] + by * 0.6).min(0.7);
    }
    pub fn body(&mut self, side: Vec2, by: f32) {
        self.side = (self.side + side.normalize_or_zero() * by).clamp_length_max(1.0);
    }
    /// Passa col tempo, ma un arto rotto fa male finché c'è: `whole(k)` = quanto è intero.
    pub fn heal(&mut self, whole: impl Fn(usize) -> f32, dt: f32) {
        for k in 0..N {
            let q = whole(k);
            // un arto che non c'è più non zoppica: il corpo ha già cambiato modo di stare
            self.limb[k] =
                if q > 0.0 { (self.limb[k] - 0.10 * dt).max(self.scar[k]).max((1.0 - q) * 0.75) } else { 0.0 };
        }
        self.side *= 1.0 - 0.22 * dt;
    }
}

#[test]
fn nessun_passo_e_uguale_a_un_altro() {
    // sei zampe con lo stesso ritmo per 20 secondi: durate, altezze e appoggi devono essere tutti diversi
    let dt = 1.0 / 60.0;
    let mut all: Vec<(f32, Vec2, u32)> = vec![];
    let mut count = [[0u32; 6]; 2];
    for (id, c) in [3u32, 4].into_iter().zip(&mut count) {
        let mut legs = [Step::default(); 6];
        for n in 0..1200 {
            let phase = (n as f32 * dt * 1.9).fract();
            for (k, s) in legs.iter_mut().enumerate() {
                let turn = (phase - (k % 2) as f32 * 0.5).rem_euclid(1.0) < 0.5;
                let pain = if k == 0 { 0.9 } else { 0.0 };
                let was = s.nth;
                s.run(&Cue { id, limb: k, turn, rate: 1.9, off: 0.0, pain }, dt);
                if s.nth != was {
                    all.push((s.lift, s.stray, s.nth));
                    c[k] += 1;
                }
            }
        }
    }
    // nessuna zampa resta indietro
    assert!(count.iter().flatten().all(|c| (28..=40).contains(c)), "{count:?}");
    for (i, a) in all.iter().enumerate() {
        for b in &all[..i] {
            assert!((a.0 - b.0).abs() + a.1.distance(b.1) > 1e-4, "due passi identici");
        }
    }
}
