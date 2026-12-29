//! La presa: come pulci e scorticati stanno attaccati a pareti, tetti, rocce e pendii troppo ripidi.
//!
//! Niente regole per ogni forma: attorno al punto in cui un nemico si tiene si assaggia dove c'è materia e dove no, e da
//! lì esce da che parte guarda la superficie. Spigoli, cornicioni, curve e buchi appena scavati vengono da sé.
use super::flayed::flat;
use super::{WallProbe, wrap};
use bevy::math::{Quat, Vec3, vec3};
use std::sync::OnceLock;

/// Sotto questa inclinazione una superficie è una parete: ci si sale, non ci si cammina.
const WALL: f32 = 0.62;
/// Più giù di così è un soffitto.
const CEILING: f32 = -0.45;
/// Da questa altezza ci si butta; più su si scende aggrappati.
const DROP: f32 = 7.0;
/// Il muro più alto che vale la pena scavalcare per arrivare a chi sta dall'altra parte.
const TOP: f32 = 9.0;

pub struct Grip {
    pub on: bool,
    /// Da che parte guarda la superficie.
    pub n: Vec3,
    /// Porta il mondo di chi cammina in piano su questa superficie: Y diventa `n`.
    pub lay: Quat,
    /// Lo stesso, ma ci arriva piano: è quello che si vede.
    pub show: Quat,
    /// Secondi da quando si tiene, e da quando non trova più niente sotto.
    pub t: f32,
    lost: f32,
    /// Si sta tirando su dalla terra a una parete, da questa parte.
    lean: Option<Vec3>,
    /// La quota più alta a cui è arrivato, e da quanto non la migliora.
    peak: (f32, f32),
}
impl Default for Grip {
    fn default() -> Self {
        Grip { on: false, n: Vec3::Y, lay: Quat::IDENTITY, show: Quat::IDENTITY, t: 0.0, lost: 0.0, lean: None, peak: (f32::MIN, 0.0) }
    }
}

/// Com'è andato un passo sulla superficie.
#[derive(PartialEq, Debug, Clone, Copy)]
pub enum Hold {
    Kept,
    /// È di nuovo su un terreno dove si cammina.
    Ground,
    /// Non c'è più niente a cui tenersi.
    Lost,
}

/// Le direzioni in cui si assaggia: facce, spigoli e angoli di un cubo.
fn around() -> &'static [Vec3; 26] {
    static ALL: OnceLock<[Vec3; 26]> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut n = 0;
        std::array::from_fn(|_| {
            loop {
                let v = vec3((n % 3) as f32 - 1.0, (n / 3 % 3) as f32 - 1.0, (n / 9) as f32 - 1.0);
                n += 1;
                if v != Vec3::ZERO {
                    return v.normalize();
                }
            }
        })
    })
}

/// Verso dove si apre lo spazio attorno a `p`; zero se è tutto pieno o tutto vuoto. Due gusci: con quello largo soltanto
/// un palo gli passerebbe in mezzo.
fn open(p: Vec3, r: f32, walls: &dyn WallProbe) -> Vec3 {
    let shell = |r: f32| -around().iter().filter(|d| walls.what(p + **d * r) != 0).copied().sum::<Vec3>();
    shell(r) + shell(r * 0.5)
}

/// Il punto della superficie sotto `p`, cercato lungo `n` da `r` sopra a `r` sotto.
fn under(p: Vec3, n: Vec3, r: f32, walls: &dyn WallProbe) -> Option<Vec3> {
    const N: i32 = 8;
    let at = |k: f32| p + n * (r * (1.0 - 2.0 * k / N as f32));
    let k = (0..=N).find(|k| walls.what(at(*k as f32)) != 0)?;
    if k == 0 {
        // è sepolto: esce un po' alla volta
        return Some(at(0.0));
    }
    let (mut a, mut b) = (k as f32 - 1.0, k as f32);
    for _ in 0..4 {
        let m = (a + b) * 0.5;
        if walls.what(at(m)) != 0 { b = m } else { a = m }
    }
    Some(at(a))
}

impl Grip {
    /// La superficie a cui si tiene si è spostata.
    pub fn ferry(&mut self, d: Quat) {
        (self.n, self.lay, self.show) = (d * self.n, (d * self.lay).normalize(), (d * self.show).normalize());
        self.lean = self.lean.map(|l| d * l);
    }
    /// Sta su qualcosa di troppo ripido per camminarci.
    pub fn wall(&self) -> bool {
        self.on && self.n.y < WALL
    }
    /// Comincia ad arrampicarsi da dove sta, coi piedi ancora in piano.
    pub fn start(&mut self) {
        *self = Grip { on: true, show: self.show, ..Grip::default() };
    }
    /// Comincia a salire su una parete che ha davanti, verso `into`.
    pub fn lean(&mut self, into: Vec3) {
        self.start();
        self.lean = Some(into);
    }
    /// Si attacca al volo a ciò che ha davanti. `yaw` diventa quello di chi guarda in su.
    pub fn grab(&mut self, p: Vec3, r: f32, yaw: &mut f32, walls: &dyn WallProbe) -> bool {
        let n = open(p, r, walls);
        if n.length() < 0.8 {
            return false;
        }
        self.start();
        self.n = n.normalize();
        self.lay = Quat::from_rotation_arc(Vec3::Y, self.n);
        let into = -flat(self.n);
        if into.length() > 0.3 {
            *yaw = (-into.x).atan2(-into.z);
        }
        true
    }
    /// Lascia la presa. Il muso resta girato dov'era, ma visto dall'alto.
    pub fn free(&mut self, yaw: &mut f32) {
        if !self.on {
            return;
        }
        self.on = false;
        let old = Quat::from_rotation_y(*yaw);
        let f = flat(self.lay * old * Vec3::NEG_Z);
        let f = if f.length() > 0.2 { f } else { flat(self.n) };
        if f.length() > 0.2 {
            *yaw = wrap((-f.x).atan2(-f.z));
        }
        // ciò che si vede non scatta: il resto lo smaltisce `settle`
        self.show = self.show * old * Quat::from_rotation_y(*yaw).inverse();
        (self.n, self.lay, self.t) = (Vec3::Y, Quat::IDENTITY, 0.0);
    }
    /// Ciò che si vede insegue ciò che è.
    pub fn settle(&mut self, dt: f32) {
        let to = if self.on { self.lay } else { Quat::IDENTITY };
        self.show = self.show.slerp(to, 1.0 - (-11.0 * dt).exp()).normalize();
    }

    fn tilt(&mut self, next: Vec3) {
        self.lay = (Quat::from_rotation_arc((self.lay * Vec3::Y).normalize(), next) * self.lay).normalize();
        self.n = next;
    }
    /// Un passo di `step` (nel mondo) lungo la superficie, per un corpo largo `r`.
    pub fn crawl(&mut self, at: &mut Vec3, step: Vec3, r: f32, dt: f32, walls: &dyn WallProbe) -> Hold {
        self.t += dt;
        let ease = 1.0 - (-13.0 * dt).exp();
        if let Some(into) = self.lean {
            // si impenna contro la parete, e ci appoggia il ventre
            self.tilt((self.n + (-into - self.n) * ease).normalize_or(-into));
            at.y += 1.7 * dt;
            let to = under(*at, -into, r * 1.6, walls).unwrap_or(*at);
            *at += (to - *at).clamp_length_max(3.0 * dt);
            if self.t > 0.30 {
                self.lean = None;
            }
            return Hold::Kept;
        }
        self.peak = if at.y > self.peak.0 + 0.25 { (at.y, 0.0) } else { (self.peak.0, self.peak.1 + dt) };
        let q = *at + step;
        let o = q + self.n * r * 0.4;
        let mut n = open(o, r, walls);
        if n == Vec3::ZERO {
            // tutto pieno: la materia gli è arrivata addosso; tutto vuoto: è finita
            n = if walls.what(o) != 0 { self.n } else { open(o, r * 1.7, walls) };
        }
        let mut next = self.n;
        if n != Vec3::ZERO {
            next = (self.n + (n.normalize() - self.n) * ease).normalize_or(self.n);
        }
        self.tilt(next);
        match under(q, next, r * 1.1, walls) {
            Some(p) => {
                *at = q + (p - q).clamp_length_max(6.0 * dt);
                self.lost = 0.0;
            }
            None => {
                // oltre lo spigolo: ci si piega intorno
                let pull = open(q, r * 1.4, walls).normalize_or(next);
                *at = q - pull * (3.0 * dt).min(r * 0.3);
                self.lost += dt;
            }
        }
        let ground = walls.ground(*at);
        if at.y + (self.n.y * r * 1.3).min(0.25) < ground {
            // le fondamenta non sono una parete, e a testa in giù ci vuole spazio sotto: mai sotto terra
            if self.n.y < CEILING && at.y > ground {
                // cade da dov'è: posarlo a terra ancora rovesciato gli metterebbe la schiena nel terreno
                return Hold::Lost;
            }
            at.y = ground;
            return Hold::Ground;
        }
        if self.lost > 0.30 {
            return Hold::Lost;
        }
        let level = self.n.y > 0.78 && self.t > 0.5 && at.y - ground < 0.22;
        if level { Hold::Ground } else { Hold::Kept }
    }

    /// Da che parte andare per arrivare a `goal`, nel piano di chi cammina.
    pub fn steer(&self, p: Vec3, goal: Vec3) -> Vec3 {
        let d = goal - p;
        let h = flat(d);
        let w = if !self.wall() {
            h
        } else if self.n.y < CEILING && d.y > 0.4 {
            // a testa in giù sotto chi cerca: esce dalla parte opposta e gira intorno all'orlo
            let side = -h;
            let out = if side.length() > 0.4 { side.normalize() } else { flat(self.lay * Vec3::NEG_Z).normalize_or(Vec3::X) };
            out * 6.0
        } else {
            // finché è lontano dalla cima va dritto in su: di traverso finirebbe dentro le finestre
            let near = (1.1 - d.y.max(0.0) * 0.4).clamp(0.05, 1.0);
            let side = h.normalize_or_zero() * (h.length() / 4.0).min(0.8) * near;
            let up = d.y > 0.4 || h.dot(flat(self.n)) < 0.0;
            (side + if up { Vec3::Y } else { Vec3::NEG_Y }) * 6.0
        };
        flat(self.lay.inverse() * (w - self.n * w.dot(self.n)))
    }
    /// Gira a vuoto: chi cerca sta più su, ma in mezzo c'è un soffitto o un pavimento. Da quanti secondi.
    pub fn trapped(&self, p: Vec3, goal: Vec3) -> f32 {
        let rise = goal.y - p.y;
        let under = self.on && rise > 1.2 && flat(goal - p).length() < 2.5;
        if self.wall() && rise > 0.5 || under { self.peak.1 } else { 0.0 }
    }
    /// Sta sopra la testa di chi cerca, su una cima, un tetto o appeso sotto un ramo, e da lì non scende più. Da quanti secondi.
    pub fn over(&self, p: Vec3, goal: Vec3) -> f32 {
        let near = if !self.wall() { 1.8 } else if self.n.y < CEILING { 3.0 } else { 0.0 };
        if self.on && goal.y - p.y < -1.6 && flat(goal - p).length() < near { self.peak.1 } else { 0.0 }
    }
    /// Da che parte buttarsi giù: il vuoto più vicino a chi sta sotto.
    pub fn brink(&self, p: Vec3, goal: Vec3, walls: &dyn WallProbe) -> Option<Vec3> {
        let to = flat(goal - p);
        let clear = |d: &Vec3| (0..12).all(|k| walls.what(p + *d * 1.3 + Vec3::Y * (0.6 - 0.25 * k as f32)) == 0);
        let all = (0..12).map(|k| Quat::from_rotation_y(k as f32 * std::f32::consts::TAU / 12.0) * Vec3::X);
        all.filter(clear).max_by(|a, b| a.dot(to).total_cmp(&b.dot(to)))
    }
    /// Ha appena aperto un varco: si dà il tempo di passarci.
    pub fn retry(&mut self, wait: f32) {
        self.peak.1 = wait;
    }
    /// È passato dall'altra parte e la meta è giù: è ora di staccarsi?
    pub fn done(&self, p: Vec3, goal: Vec3, walls: &dyn WallProbe) -> bool {
        let d = goal - p;
        self.wall() && self.t > 0.5 && d.y < 0.4 && flat(d).dot(flat(self.n)) > 0.0 && {
            let foot = p + flat(self.n).normalize_or_zero() * 0.9;
            foot.y - walls.ground(foot) < DROP
        }
    }
    /// Il punto della superficie sotto un piede.
    pub fn land(&self, p: Vec3, r: f32, walls: &dyn WallProbe) -> Vec3 {
        under(p, self.n, r, walls).unwrap_or(p - self.n * r * 0.4)
    }
}

/// Da dove si sale a prendere chi sta in cima a qualcosa: attorno alla sua struttura, i punti della base a cui ci si
/// può attaccare. Senza, chi lo cerca finirebbe sotto il suo pavimento.
#[derive(Default)]
pub struct Rungs {
    /// Il punto, e quanto è rotta la parete che c'è sopra: finestre e vuoti in cui ci si perderebbe.
    at: [Option<(Vec3, f32)>; RUNGS as usize],
}
const RUNGS: u32 = 16;
/// Fin dove può arrivare l'orlo di una struttura.
const EDGE: f32 = 14.0;
impl Rungs {
    /// Una direzione per passo: in un quarto di secondo fa il giro.
    pub fn look(&mut self, p: Vec3, tick: u32, walls: &dyn WallProbe) {
        let k = tick % RUNGS;
        let d = Quat::from_rotation_y(k as f32 / RUNGS as f32 * std::f32::consts::TAU) * Vec3::X;
        self.at[k as usize] = Rungs::find(p, d, walls);
    }
    fn find(p: Vec3, d: Vec3, walls: &dyn WallProbe) -> Option<(Vec3, f32)> {
        let solid = |r: f32, lo: f32, hi: f32| {
            let q = p + d * r;
            let q = q.with_y(walls.ground(q));
            let hi = hi.min(p.y - q.y + 0.12);
            let hit = if hi > lo { walls.probe(q, 0.3, lo, hi) } else { None };
            // si mira dentro la materia, così chi ci arriva ci preme contro
            hit.filter(|h| h.1 > 0).map(|h| q - h.0.normalize_or_zero() * 0.4)
        };
        // sotto i piedi c'è solo terra, o è poco più di un gradino
        if p.y - walls.ground(p) < 1.2 {
            return None;
        }
        solid(0.0, 0.3, 99.0)?;
        let mut r = 0.0;
        while solid(r + 0.5, 0.3, 99.0).is_some() {
            r += 0.5;
            if r > EDGE {
                return None;
            }
        }
        // dall'orlo verso il centro, il primo pezzo che arriva a terra
        (0..=(r / 0.4) as u32 + 2).find_map(|k| solid(r + 0.6 - k as f32 * 0.4, 0.3, 1.2)).map(|q| {
            let floors = 1..((p.y - q.y) as u32).max(1);
            let holes = floors.filter(|k| walls.probe(q - d * 0.2, 0.5, *k as f32, *k as f32 + 0.8).is_none()).count();
            (q, holes as f32 * 1.5)
        })
    }
    /// Il più vicino a chi sta in `p`.
    pub fn near(&self, p: Vec3) -> Option<Vec3> {
        let far = |a: &(Vec3, f32)| flat(a.0 - p).length() + a.1;
        self.at.iter().flatten().min_by(|a, b| far(a).total_cmp(&far(b))).map(|a| a.0)
    }
}

/// Quanto vuoto c'è sopra `p`, fino a `max`.
pub fn sky(p: Vec3, max: f32, walls: &dyn WallProbe) -> f32 {
    let n = (max / 0.25) as u32;
    (1..=n).find(|k| walls.what(p + Vec3::Y * 0.25 * *k as f32) != 0).map_or(max, |k| 0.25 * (k - 1) as f32)
}
/// Quanto è alto l'ostacolo che ha davanti chi sta in `p` e preme verso `into`: vale la pena scavalcarlo?
pub fn worth(p: Vec3, into: Vec3, rise: f32, walls: &dyn WallProbe) -> bool {
    let q = p + into.normalize_or_zero() * 0.9;
    let n = (TOP.max(rise + 3.0) / 0.75) as usize;
    (1..=n).any(|k| walls.what(q + Vec3::Y * (k as f32 * 0.75)) == 0)
}
