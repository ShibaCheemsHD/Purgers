//! I miracoli: elemento, attacchi in fila, Piaga. Qui stanno le regole; a schermo li mette `view/miracle.rs`.
//!
//! Ogni attacco parte dai punti colpiti da quello prima e ne lascia di nuovi: `plan` lo calcola senza toccare
//! niente, così la stessa funzione serve al lancio e all'impronta che si vede mentre si mira.
use super::flayed::flat;
use super::giant::Giant;
use super::voxel::{Grid, hash3, mat};
use super::{ARENA, Body, DT, Ev, Group, Input, Out, Rng, Shot, Snd, Target, World, model};
use super::{G_BODY, G_DEBRIS, G_STATIC, groups};
use bevy::math::{IVec3, Quat, Vec3, vec3};
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::{FRAC_PI_4, TAU};
use std::sync::OnceLock;

/// Fin dove arriva il chiodo, e quanto ci mette.
pub const RANGE: f32 = 45.0;
pub const FLY: f32 = 0.30;
/// Cartucce nella Chiodatrice, e attacchi che ci stanno al massimo.
pub const ROUNDS: usize = 4;
pub const SLOTS: usize = 4;
/// Da che distanza si raccoglie un pezzo.
pub const NEAR: f32 = 2.2;
/// La Grazia: ciò che i miracoli consumano. Torna piano da sola, e in fretta uccidendo con le armi.
pub const GRACE: f32 = 100.0;
const TRICKLE: f32 = 0.5;
/// Quanta ne dà un nemico, se un'arma lo ha toccato da poco.
pub const ALMS: [f32; 3] = [4.0, 1.0, 15.0];
const RECENT: u32 = 120;
/// Ricarica: secondi di base, e quanti per ogni punto di Grazia consumato.
const PAUSE: (f32, f32) = (4.0, 0.28);
/// Secondi che dura un filo teso, e passo di una colata.
const TAUT: f32 = 8.0;
const FLOW: f32 = 0.75;
/// Blocchi e cristalli lasciati in giro: oltre questi il più vecchio va in polvere.
const RELICS: usize = 16;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Element {
    Bolt,
    Salt,
    Fire,
    Water,
    Wind,
    Rock,
    Acid,
    Light,
}
impl Element {
    pub const ALL: [Element; 8] = [
        Element::Bolt,
        Element::Salt,
        Element::Fire,
        Element::Water,
        Element::Wind,
        Element::Rock,
        Element::Acid,
        Element::Light,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Element::Bolt => "Folgore",
            Element::Salt => "Sale",
            Element::Fire => "Fuoco",
            Element::Water => "Acqua",
            Element::Wind => "Vento",
            Element::Rock => "Roccia",
            Element::Acid => "Acido",
            Element::Light => "Luce",
        }
    }
    pub fn what(self) -> &'static str {
        match self {
            Element::Bolt => "Botta secca: uccide e sbalza",
            Element::Salt => "Pietrifica: chi è di sale va in frantumi al primo colpo",
            Element::Fire => "Incendia nemici, legno e nidi",
            Element::Water => "Spinge via e bagna",
            Element::Wind => "Solleva e scaglia lontano",
            Element::Rock => "Lancia in aria e lascia blocchi veri",
            Element::Acid => "Scioglie carne e muri",
            Element::Light => "Brucia e ripulisce il terreno",
        }
    }
    /// Quanto rende potenti gli attacchi, e quindi di quanto ne moltiplica il costo. Questi numeri e quelli di
    /// `Piece::cost` e `Plague::cost` vengono dalla misura `misura_quanto_valgono_i_miracoli`.
    pub fn worth(self) -> f32 {
        match self {
            Element::Water | Element::Wind => 0.5,
            Element::Salt => 0.7,
            Element::Bolt | Element::Light => 1.2,
            Element::Rock => 1.25,
            Element::Acid => 1.3,
            Element::Fire => 1.5,
        }
    }
    /// Per quanto resta addosso, pronto a reagire con l'altro.
    fn lasts(self) -> f32 {
        match self {
            Element::Bolt | Element::Light | Element::Rock => 1.5,
            Element::Salt => 4.0,
            Element::Fire => 2.5,
            Element::Water => 5.0,
            Element::Wind => 2.0,
            Element::Acid => 1.6,
        }
    }
    /// Colpo sulle strutture.
    fn shot(self) -> Shot {
        let s =
            |radius, wide, power, force, pierce, crack, heat| Shot { radius, wide, power, force, pierce, crack, heat };
        match self {
            Element::Bolt => s(0.40, 0.60, 5.0, 9.0, 2.4, 1.6, 0.0),
            Element::Salt => s(0.35, 0.50, 3.0, 3.0, 1.6, 1.4, 0.0),
            Element::Fire => s(0.35, 0.50, 2.5, 3.0, 1.1, 0.6, 2.0),
            Element::Water => s(0.35, 0.45, 2.4, 14.0, 1.3, 1.3, 0.0),
            Element::Wind => s(0.30, 0.38, 2.0, 12.0, 1.1, 1.2, 0.0),
            Element::Rock => s(0.50, 0.80, 6.0, 12.0, 3.0, 2.0, 0.0),
            Element::Acid => s(0.60, 0.95, 5.0, 0.8, 4.0, 0.0, 0.0),
            Element::Light => s(0.30, 0.36, 6.0, 4.0, 5.0, 0.7, 0.0),
        }
    }
}

/// Un attacco: un pezzo da mettere in fila dentro una cartuccia.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Piece {
    Pillar,
    Ray,
    Rubble,
    Wire,
    Spill,
    Dive,
}
impl Piece {
    pub const ALL: [Piece; 6] = [Piece::Pillar, Piece::Ray, Piece::Rubble, Piece::Wire, Piece::Spill, Piece::Dive];
    pub fn name(self) -> &'static str {
        match self {
            Piece::Pillar => "Colonna",
            Piece::Ray => "Raggio",
            Piece::Rubble => "Macerie",
            Piece::Wire => "Filo",
            Piece::Spill => "Colata",
            Piece::Dive => "Caduta",
        }
    }
    pub fn what(self) -> &'static str {
        match self {
            Piece::Pillar => "Cade dal cielo su ogni punto",
            Piece::Ray => "Dritto davanti a te, passa i muri; dopo un altro si apre a croce",
            Piece::Rubble => "Strappa macerie, le fa girare e le scaglia giù",
            Piece::Wire => "Fili tesi tra i punti: chi li attraversa prende tutto",
            Piece::Spill => "Striscia che corre a terra e cerca il nido",
            Piece::Dive => "Ci cadi sopra tu",
        }
    }
    /// Grazia che consuma, portando un certo elemento.
    pub fn cost(self, el: Element) -> f32 {
        let base = match self {
            Piece::Pillar | Piece::Spill => 10.0,
            Piece::Ray | Piece::Rubble => 13.0,
            Piece::Dive => 15.0,
            Piece::Wire => 18.0,
        };
        (base * el.worth()).round()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Plague {
    Locusts,
    Tares,
    Stigmata,
    Crows,
    Blood,
    Goliath,
    Whale,
}
impl Plague {
    pub const ALL: [Plague; 7] = [
        Plague::Locusts,
        Plague::Tares,
        Plague::Stigmata,
        Plague::Crows,
        Plague::Blood,
        Plague::Goliath,
        Plague::Whale,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Plague::Locusts => "Locuste",
            Plague::Tares => "Zizzania",
            Plague::Stigmata => "Stigmate",
            Plague::Crows => "Corvi",
            Plague::Blood => "Sangue",
            Plague::Goliath => "Golia",
            Plague::Whale => "Balena",
        }
    }
    pub fn what(self) -> &'static str {
        match self {
            Plague::Locusts => "Lo divorano, poi passano a chi ha vicino",
            Plague::Tares => "Si rivolta contro i suoi",
            Plague::Stigmata => "Le ferite di uno sono di tutti",
            Plague::Crows => "Strappano via un pezzo alla volta",
            Plague::Blood => "La loro vita passa a te, da vicino",
            Plague::Goliath => "Uno solo cresce: cadendo schiaccia tutto",
            Plague::Whale => "Una bocca si apre e inghiotte il punto",
        }
    }
    /// Grazia che consuma.
    pub fn cost(self) -> f32 {
        match self {
            Plague::Goliath => 5.0,
            Plague::Stigmata => 8.0,
            Plague::Tares | Plague::Blood => 11.0,
            Plague::Crows => 13.0,
            Plague::Whale => 16.0,
            Plague::Locusts => 30.0,
        }
    }
}

/// Cosa succede quando un elemento trova addosso l'altro.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reaction {
    Shatter,
    Shock,
    Steam,
    Melt,
    Brine,
    Blast,
    Cloud,
    Pyre,
    Storm,
    Prism,
}
impl Reaction {
    pub fn of(a: Element, b: Element) -> Option<Reaction> {
        use Element::*;
        let is = |x, y| (a, b) == (x, y) || (a, b) == (y, x);
        Some(match () {
            _ if is(Bolt, Salt) => Reaction::Shatter,
            _ if is(Water, Bolt) => Reaction::Shock,
            _ if is(Water, Fire) => Reaction::Steam,
            _ if is(Fire, Salt) => Reaction::Melt,
            _ if is(Water, Salt) => Reaction::Brine,
            _ if is(Bolt, Fire) => Reaction::Blast,
            _ if is(Acid, Fire) => Reaction::Cloud,
            _ if is(Fire, Wind) => Reaction::Pyre,
            _ if is(Salt, Wind) => Reaction::Storm,
            _ if is(Light, Salt) => Reaction::Prism,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            Reaction::Shatter => "In frantumi",
            Reaction::Shock => "Scarica",
            Reaction::Steam => "Vapore",
            Reaction::Melt => "Sale fuso",
            Reaction::Brine => "Salamoia",
            Reaction::Blast => "Detonazione",
            Reaction::Cloud => "Nube",
            Reaction::Pyre => "Rogo",
            Reaction::Storm => "Tempesta di sale",
            Reaction::Prism => "Prisma",
        }
    }
    pub fn what(self) -> &'static str {
        match self {
            Reaction::Shatter => "scoppia, e fa scoppiare le statue vicine",
            Reaction::Shock => "la botta passa a tutti i bagnati",
            Reaction::Steam => "una vampata caccia tutti lontano",
            Reaction::Melt => "schizza e incendia attorno",
            Reaction::Brine => "un'onda trascina via i vicini",
            Reaction::Blast => "esplosione che uccide attorno",
            Reaction::Cloud => "la nube prende fuoco e uccide attorno",
            Reaction::Pyre => "l'incendio si allarga di molto",
            Reaction::Storm => "pietrifica tutti attorno",
            Reaction::Prism => "raggi verso i quattro più vicini",
        }
    }
}

/// Una cartuccia: quale dei due elementi, gli attacchi in fila, la Piaga.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Round {
    pub second: bool,
    pub slots: [Option<Piece>; SLOTS],
    /// Quanti posti per gli attacchi sono aperti.
    pub open: usize,
    pub plague: Option<Plague>,
}
impl Round {
    pub fn pieces(&self) -> Vec<Piece> {
        self.slots[..self.open].iter().flatten().copied().collect()
    }
}
/// Ciò che si sceglie prima della partita.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Loadout {
    pub elements: [Element; 2],
    pub rounds: [Round; ROUNDS],
}
impl Default for Loadout {
    fn default() -> Loadout {
        let r = |second, piece, plague| Round {
            second,
            slots: [Some(piece), None, None, None],
            open: 2,
            plague: Some(plague),
        };
        Loadout {
            elements: [Element::Fire, Element::Bolt],
            rounds: [
                r(true, Piece::Dive, Plague::Stigmata),
                r(false, Piece::Ray, Plague::Locusts),
                r(true, Piece::Pillar, Plague::Goliath),
                r(false, Piece::Spill, Plague::Tares),
            ],
        }
    }
}
impl Loadout {
    pub fn element(&self, k: usize) -> Element {
        self.elements[self.rounds[k].second as usize]
    }
    /// Grazia che consuma la cartuccia: la somma dei suoi pezzi, al massimo tutta la riserva.
    pub fn cost(&self, k: usize) -> f32 {
        let (r, el) = (&self.rounds[k], self.element(k));
        let sum: f32 = r.pieces().iter().map(|p| p.cost(el)).sum();
        (sum + r.plague.map_or(0.0, |p| p.cost())).min(GRACE)
    }
    /// Secondi per ricaricarsi.
    pub fn wait(&self, k: usize) -> f32 {
        PAUSE.0 + PAUSE.1 * self.cost(k)
    }
    pub fn reaction(&self) -> Option<Reaction> {
        Reaction::of(self.elements[0], self.elements[1])
    }
    /// Al banco: passa alla voce dopo o prima. 0 e 1 sono gli elementi, poi per ogni cartuccia quale elemento,
    /// l'attacco e la Piaga.
    pub fn turn(&mut self, k: usize, by: i32) {
        let go = |i: usize, n: usize| (i as i32 + by).rem_euclid(n as i32) as usize;
        if k < 2 {
            let at = |e: Element| Element::ALL.iter().position(|x| *x == e).unwrap();
            let mut i = go(at(self.elements[k]), Element::ALL.len());
            if Element::ALL[i] == self.elements[1 - k] {
                // due elementi uguali non servono a niente
                i = go(i, Element::ALL.len());
            }
            self.elements[k] = Element::ALL[i];
            return;
        }
        let Some(r) = self.rounds.get_mut((k - 2) / 3) else { return };
        match (k - 2) % 3 {
            0 => r.second = !r.second,
            1 => {
                let i = Piece::ALL.iter().position(|p| Some(*p) == r.slots[0]).unwrap_or(0);
                r.slots[0] = Some(Piece::ALL[go(i, Piece::ALL.len())]);
            }
            _ => {
                let n = Plague::ALL.len();
                let i = Plague::ALL.iter().position(|p| Some(*p) == r.plague).unwrap_or(n);
                r.plague = Plague::ALL.get(go(i, n + 1)).copied();
            }
        }
    }
    /// Una riga di numeri per il file delle opzioni: solo la scelta del deposito, non ciò che si trova in partita.
    pub fn save(&self) -> String {
        let id = |e: Element| Element::ALL.iter().position(|x| *x == e).unwrap();
        let mut v = vec![id(self.elements[0]), id(self.elements[1])];
        for r in &self.rounds {
            v.push(r.second as usize);
            v.push(r.slots[0].map_or(0, |p| Piece::ALL.iter().position(|x| *x == p).unwrap()));
            v.push(r.plague.map_or(Plague::ALL.len(), |p| Plague::ALL.iter().position(|x| *x == p).unwrap()));
        }
        v.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(" ")
    }
    pub fn load(s: &str) -> Option<Loadout> {
        let v: Vec<usize> = s.split_whitespace().map(|n| n.parse().ok()).collect::<Option<_>>()?;
        if v.len() != 2 + 3 * ROUNDS || v[0] == v[1] {
            return None;
        }
        let mut out = Loadout { elements: [*Element::ALL.get(v[0])?, *Element::ALL.get(v[1])?], ..Default::default() };
        for (r, v) in out.rounds.iter_mut().zip(v[2..].chunks(3)) {
            r.second = v[0] == 1;
            r.slots[0] = Some(*Piece::ALL.get(v[1])?);
            r.plague = Plague::ALL.get(v[2]).copied();
        }
        Some(out)
    }
}

/// La Chiodatrice al braccio.
#[derive(Clone, Copy)]
pub struct Nailer {
    pub set: Loadout,
    /// Quanta Grazia resta, da 0 a `GRACE`.
    pub grace: f32,
    /// Secondi che mancano a ogni cartuccia.
    pub wait: [f32; ROUNDS],
    pub pick: usize,
    /// In mano, pronta a sparare.
    pub up: bool,
    /// Secondi dall'ultimo chiodo.
    pub since: f32,
    down: bool,
}
impl Default for Nailer {
    fn default() -> Nailer {
        Nailer {
            set: Loadout::default(),
            grace: GRACE,
            wait: [0.0; ROUNDS],
            pick: 0,
            up: false,
            since: 0.0,
            down: false,
        }
    }
}
impl Nailer {
    /// Carica, e con abbastanza Grazia.
    pub fn ready(&self, k: usize) -> bool {
        self.wait[k] <= 0.0 && self.grace >= self.set.cost(k)
    }
}

/// La forma che prende un attacco, in metri nel mondo.
#[derive(Clone, Debug)]
pub enum Form {
    Pillar {
        at: Vec3,
        r: f32,
    },
    Ray {
        from: Vec3,
        to: Vec3,
        r: f32,
    },
    /// Dove si ammassano le macerie e dove cadono.
    Rubble {
        mid: Vec3,
        at: Vec<Vec3>,
    },
    /// Chiodi legati uno all'altro.
    Wire {
        pegs: Vec<Vec3>,
        ring: bool,
    },
    Spill {
        path: Vec<Vec3>,
        r: f32,
        nest: Option<Vec3>,
    },
    Dive {
        to: Vec3,
        high: f32,
        dur: f32,
    },
}
#[derive(Clone, Debug)]
pub struct Act {
    pub form: Form,
    pub t: f32,
    /// Quando colpisce, contando da `t`.
    pub hit: f32,
}

/// Quello che `plan` deve sapere del mondo.
pub struct Site<'a> {
    pub ground: &'a dyn Fn(Vec3) -> Vec3,
    /// Il nido o il telaio più vicino a un punto.
    pub lure: &'a dyn Fn(Vec3) -> Option<Vec3>,
}

fn around(a: f32) -> Vec3 {
    vec3(a.cos(), 0.0, a.sin())
}
fn distinct(all: Vec<Vec3>, most: usize) -> Vec<Vec3> {
    let mut out: Vec<Vec3> = vec![];
    for p in all {
        if out.len() < most && out.iter().all(|q| flat(*q - p).length() > 0.9) {
            out.push(p.clamp(vec3(-ARENA, -40.0, -ARENA), vec3(ARENA, 80.0, ARENA)));
        }
    }
    out
}

/// Gli attacchi in fila, coi tempi. `me` è dove sta chi lancia, `nail` dove si è piantato il chiodo.
pub fn plan(pieces: &[Piece], me: Vec3, nail: Vec3, w: &Site) -> Vec<Act> {
    let fwd = flat(nail - me).normalize_or(Vec3::NEG_Z);
    let side = fwd.cross(Vec3::Y);
    let mut pts = vec![(w.ground)(nail).with_y(nail.y)];
    let mut acts = vec![];
    let mut t = 0.0;
    for (i, p) in pieces.iter().enumerate() {
        let first = i == 0;
        let one = pts.len() == 1;
        let mut act = |form, t, hit| acts.push(Act { form, t, hit });
        match p {
            Piece::Pillar => {
                let (hit, dur) = if first { (0.38, 0.9) } else { (0.22, 0.45) };
                pts.iter().for_each(|at| act(Form::Pillar { at: *at, r: 1.9 }, t, hit));
                t += dur;
            }
            Piece::Ray if first => {
                let from = me + Vec3::Y * 1.25;
                // punta al chiodo, ma va avanti ben oltre
                let d = (nail + Vec3::Y * 0.8 - from).normalize_or(fwd);
                let d = vec3(d.x, d.y.clamp(-0.5, 0.75), d.z).normalize();
                act(Form::Ray { from: from + d * 1.3, to: from + d * 19.3, r: 1.0 }, t, 0.25);
                pts = [4.0, 8.0, 12.0].map(|l| (w.ground)(me + flat(d).normalize_or(fwd) * l)).to_vec();
                t += 0.7;
            }
            Piece::Ray => {
                let mut next = vec![];
                let up = Vec3::Y * 0.9;
                for (k, at) in pts.iter().enumerate() {
                    let rays: Vec<(Vec3, f32)> = if one {
                        (0..4).map(|k| (Quat::from_rotation_y(FRAC_PI_4 + k as f32 * TAU / 4.0) * fwd, 6.0)).collect()
                    } else {
                        vec![(side, 5.0), (-side, 5.0)]
                    };
                    for (j, (d, long)) in rays.iter().enumerate() {
                        let to = (w.ground)(*at + *d * *long);
                        act(Form::Ray { from: *at + up, to: to + up, r: 0.8 }, t, 0.12);
                        if one || j == k % 2 {
                            next.push((w.ground)(*at + *d * 5.0));
                        }
                    }
                }
                pts = next;
                t += 0.5;
            }
            Piece::Rubble => {
                let mid = pts.iter().sum::<Vec3>() / pts.len() as f32;
                let n = (6 + 3 * pts.len()).min(15);
                let wide = if one { 2.6 } else { 1.3 };
                let at = (0..n).map(|k| {
                    let r = wide * ((k as f32 + 0.5) / n as f32).sqrt();
                    (w.ground)(pts[k % pts.len()] + around(k as f32 * 2.4) * r)
                });
                act(Form::Rubble { mid, at: at.collect() }, t, 1.15);
                if one {
                    pts = (0..3)
                        .map(|k| (w.ground)(mid + Quat::from_rotation_y(k as f32 * TAU / 3.0) * fwd * 2.7))
                        .collect();
                }
                t += 1.75;
            }
            Piece::Wire => {
                if one {
                    pts = [1.0, -1.0].map(|s| (w.ground)(pts[0] + side * 3.4 * s)).to_vec();
                }
                act(Form::Wire { pegs: pts.clone(), ring: pts.len() > 2 }, t, 0.30);
                t += if first { 0.9 } else { 0.5 };
            }
            Piece::Spill => {
                let r = if first { 1.25 } else { 1.0 };
                let starts: Vec<(Vec3, Vec3)> = match (first, one) {
                    (true, _) => vec![(pts[0], fwd)],
                    (_, true) => [0.9, -0.9].map(|a| (pts[0], Quat::from_rotation_y(a) * fwd)).to_vec(),
                    _ => {
                        let c = pts.iter().sum::<Vec3>() / pts.len() as f32;
                        pts.iter()
                            .map(|p| (*p, (flat(*p - c).normalize_or(fwd) + fwd * 0.8).normalize_or(fwd)))
                            .collect()
                    }
                };
                let mut next = vec![];
                for (from, d) in starts {
                    let (path, nest) = trail(from, d, w);
                    if first {
                        next.push(path[path.len() / 2]);
                    }
                    next.push(*path.last().unwrap());
                    act(Form::Spill { path, r, nest }, t, 0.05);
                }
                pts = next;
                t += 0.6;
            }
            Piece::Dive => {
                pts.truncate(3);
                for (k, to) in pts.iter().enumerate() {
                    let (high, dur) = match (first, k) {
                        (true, 0) => (11.0, 1.15),
                        (_, 0) => (7.0, 0.85),
                        _ => (3.4, 0.55),
                    };
                    act(Form::Dive { to: *to, high, dur }, t, dur);
                    t += dur;
                }
                t += 0.15;
            }
        }
        pts = distinct(pts, 4);
    }
    acts
}
/// Il percorso di una colata: dritta, poi piega sempre più verso il nido.
fn trail(from: Vec3, d: Vec3, w: &Site) -> (Vec<Vec3>, Option<Vec3>) {
    let (mut p, mut d, mut path) = (from, d, vec![from]);
    for _ in 0..20 {
        if let Some(n) = (w.lure)(p) {
            let to = flat(n - p);
            if to.length() < 1.3 {
                return (path, Some(n));
            }
            d = d.lerp(to.normalize_or(d), if to.length() < 6.0 { 0.40 } else { 0.12 }).normalize_or(d);
        }
        p = (w.ground)(p + d * FLOW);
        path.push(p);
    }
    (path, None)
}

/// Cosa succede in un momento preciso di un miracolo.
#[derive(Clone, Debug)]
enum Beat {
    Hit { act: usize, at: Vec3, r: f32, dir: Option<Vec3>, power: f32 },
    Leap { to: Vec3, high: f32, dur: f32 },
    Tie(Vec<Vec3>, bool),
    Gather(usize),
    Loom(Vec3),
}

/// Un miracolo in corso.
pub struct Cast {
    pub who: usize,
    pub el: Element,
    pub plague: Option<Plague>,
    pub pieces: Vec<Piece>,
    /// Da dove è partito il chiodo, dove si pianta, e il nemico che ha preso.
    pub from: Vec3,
    pub nail: Vec3,
    pub stuck: Option<u32>,
    /// Negativo mentre il chiodo vola.
    pub t: f32,
    pub acts: Vec<Act>,
    beats: Vec<(f32, Beat)>,
    /// Chi ha già preso ogni attacco: nemici e strutture una volta sola.
    seen: BTreeSet<(usize, u32)>,
    /// Golia e Balena valgono una volta per miracolo.
    spent: bool,
    blocks: u32,
    /// Macerie in volo: quale pezzo, di che attacco e per quale punto, quando cade.
    flock: Vec<(u32, usize, usize, f32)>,
}
impl Cast {
    /// Secondi dopo cui a schermo non resta più niente.
    fn end(&self) -> f32 {
        self.acts.iter().map(|a| a.t + a.hit + 1.3).fold(0.6, f32::max)
    }
}

/// Un filo teso.
pub struct Wire {
    pub a: Vec3,
    pub b: Vec3,
    pub el: Element,
    pub plague: Option<Plague>,
    /// Secondi che gli restano.
    pub left: f32,
    who: usize,
    /// Chi l'ha attraversato, e per quanto non lo riprende.
    seen: BTreeMap<u32, f32>,
}
/// La bocca della Balena, che sale da sotto.
pub struct Mouth {
    pub at: Vec3,
    pub t: f32,
}
impl Mouth {
    /// Quando si chiude, quando è sparita, quanto è larga.
    pub const SHUT: f32 = 1.8;
    pub const GONE: f32 = 2.9;
    pub const WIDE: f32 = 2.6;
}
/// Ciò che un miracolo ha lasciato addosso a un nemico.
#[derive(Clone, Default)]
pub struct Mark {
    pub state: Option<(Element, f32)>,
    pub burn: f32,
    pub acid: f32,
    /// Secondi che restano a ogni Piaga.
    pub locusts: f32,
    pub tares: f32,
    pub stigmata: f32,
    pub crows: f32,
    pub blood: f32,
    by: usize,
    /// Vita al passo prima e ultimo posto visto, per le Stigmate.
    pool: f32,
    pub at: Vec3,
}
/// Un salto che porta chi gioca su un punto.
#[derive(Clone, Copy)]
pub struct Leap {
    from: Vec3,
    to: Vec3,
    high: f32,
    dur: f32,
    t: f32,
}
impl Leap {
    /// Dove si è dopo un passo, e se è finito.
    pub(super) fn step(&mut self) -> (Vec3, bool) {
        self.t += DT;
        let k = (self.t / self.dur).min(1.0);
        // sale piano, resta su un attimo, poi giù di colpo
        let up = if k < 0.6 { (k / 0.6 * TAU * 0.25).sin() } else { 1.0 - ((k - 0.6) / 0.4).powi(2) };
        let go = (k / 0.75).min(1.0);
        let base = self.from.lerp(self.to, go * go * (3.0 - 2.0 * go));
        (base + Vec3::Y * self.high * up, k >= 1.0)
    }
}

/// Cosa si trova in giro.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gift {
    Piece(Piece),
    /// Apre un posto in più in una cartuccia.
    Ring,
}
impl Gift {
    pub fn name(self) -> &'static str {
        match self {
            Gift::Piece(p) => p.name(),
            Gift::Ring => "Anello",
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Find {
    pub at: Vec3,
    pub gift: Gift,
}

/// Cosa far vedere di un miracolo, oltre a ciò che si legge dal mondo.
#[derive(Clone, Copy, Debug)]
pub enum Sign {
    /// Parte il chiodo.
    Nail {
        player: usize,
    },
    Hit {
        at: Vec3,
        r: f32,
        el: Element,
        first: bool,
    },
    React {
        at: Vec3,
        what: Reaction,
    },
    /// Qualcosa passa da un punto a un altro: una scarica, le locuste, il sangue.
    Link {
        a: Vec3,
        b: Vec3,
        el: Element,
    },
    Plague {
        a: Vec3,
        b: Vec3,
        what: Plague,
    },
    Gulp(Vec3),
    Crush(Vec3),
    Found {
        at: Vec3,
    },
    /// Cartuccia ancora scarica.
    Empty,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Who {
    Flayed(usize),
    Flea(usize),
    Hoarder(usize),
    Giant(usize),
}
#[derive(Clone, Copy, Debug)]
pub struct Foe {
    pub id: u32,
    who: Who,
    pub at: Vec3,
    pub r: f32,
}

/// Tutto ciò che i miracoli tengono nel mondo.
#[derive(Default)]
pub struct Miracles {
    pub casts: Vec<Cast>,
    pub wires: Vec<Wire>,
    pub mouths: Vec<Mouth>,
    pub marks: BTreeMap<u32, Mark>,
    pub giants: Vec<Giant>,
    pub finds: Vec<Find>,
    /// Nidi che hanno già lasciato il loro Anello.
    ringed: Vec<usize>,
    relics: Vec<u32>,
    /// Strutture scavate, coi conti dell'equilibrio ancora da rifare: una per passo.
    dug: Vec<(u32, Vec3)>,
    /// Quando un'arma ha toccato l'ultima volta ogni nemico.
    armed: BTreeMap<u32, u32>,
}

/// Pezzi di sale al posto di un corpo intero.
pub(super) fn shatter(parts: Vec<Body>, vel: Vec3, rng: &mut Rng, out: &mut Out) {
    let Some(c) = parts.first().map(|b| b.pose.translation) else { return };
    out.ev.push(Ev::Sound(Snd::Glass, c, 1.0));
    let mut left = 9;
    for b in parts {
        let mut g = b.grid;
        g.petrify();
        let all: Vec<usize> = g.solid().collect();
        for cells in g.fracture(&all, true) {
            if cells.len() > 45 && left > 0 {
                left -= 1;
                let piece = g.extract(&cells);
                let away = (b.pose.transform_point(piece.centroid()) - c).normalize_or(Vec3::Y);
                let vel = vel + away * (1.5 + 2.0 * rng.f()) + Vec3::Y * (1.0 + rng.f());
                let ang = vec3(rng.s(), rng.s(), rng.s()) * 7.0;
                out.groups.push(Group { items: vec![(piece, b.pose)], links: vec![], vel, ang });
            } else {
                let cells =
                    cells.iter().map(|&i| (b.pose.transform_point(g.center(g.cell_of(i))), mat::SALT)).collect();
                out.ev.push(Ev::Voxels { cells, size: g.size, dir: vel.normalize_or(Vec3::Y), force: 3.5 });
            }
        }
    }
}

/// Un mazzo di punte che escono da terra: di roccia, o di sale.
fn relic(m: u8, k: usize) -> Grid {
    static ALL: OnceLock<[[Grid; 3]; 2]> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        [(mat::CONCRETE, 1.0f32, 0.0f32), (mat::SALT, 0.72, 0.5)].map(|(m, big, sharp)| {
            [0, 1, 2].map(|k| {
                let h = |i: i32, s: u32| hash3(IVec3::new(i, k, m as i32), s);
                let spikes: Vec<(Vec3, Vec3, f32)> = (0..5)
                    .map(|i| {
                        let a = i as f32 * 1.26 + h(i, 1) * 0.8;
                        let far = if i == 0 { 0.0 } else { 0.42 };
                        let lean = around(a) * (0.12 + far * (0.6 + 0.5 * h(i, 2)));
                        let tall = if i == 0 { 1.7 } else { 0.7 + 0.6 * h(i, 3) };
                        (around(a) * far - Vec3::Y * 0.4, lean.with_y(1.0) * tall, 0.40 - 0.03 * i as f32)
                    })
                    .collect();
                let top = 1.9 * big;
                Grid::sculpt(vec3(-1.3 * big, -0.4 * big, -1.3 * big), vec3(1.3 * big, top, 1.3 * big), 0.08, |p| {
                    let p = p / big;
                    let mut d = 9.0f32;
                    for (a, ab, r) in &spikes {
                        let t = ((p - *a).dot(*ab) / ab.length_squared()).clamp(0.0, 1.0);
                        // facce piane: le punte sono prismi, non coni
                        let q = p - *a - *ab * t;
                        let w = r * (1.0 - t * (0.62 + 0.3 * sharp));
                        let edge = q.x.abs().max(q.z.abs()).max((q.x + q.z).abs() * 0.74).max(q.y.abs());
                        d = d.min((edge - w) * 0.8);
                    }
                    let d = model::both(d, -p.y - 0.36) * big;
                    (if d < 0.0 { m } else { 0 }, d)
                })
                .stamp()
            })
        })
    });
    all[(m == mat::SALT) as usize][k % 3].clone()
}

// ----------------------------------------------------------------------- mondo

/// Metri tra un punto e un segmento, visti dall'alto.
fn off(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let (p, ab) = (flat(p - a), flat(b - a));
    (p - ab * (p.dot(ab) / ab.length_squared().max(1e-4)).clamp(0.0, 1.0)).length()
}

impl World {
    /// Tutti i nemici vivi, piccoli e grandi.
    pub fn foes(&self) -> Vec<Foe> {
        let pack = self.pack.iter().enumerate().filter(|f| f.1.alive);
        let pack = pack.map(|(i, f)| Foe { id: f.id, who: Who::Flayed(i), at: f.center(), r: 0.55 });
        let fleas = self.fleas.iter().enumerate().filter(|f| f.1.alive);
        let fleas = fleas.map(|(i, f)| Foe { id: f.id, who: Who::Flea(i), at: f.center(), r: 0.25 });
        let hoard = self.hoard.iter().enumerate().filter(|h| h.1.alive);
        let hoard = hoard.map(|(i, h)| Foe { id: h.id, who: Who::Hoarder(i), at: h.center(), r: 1.1 });
        let giants = self.miracles.giants.iter().enumerate().filter(|g| g.1.f.alive);
        let giants = giants.map(|(i, g)| Foe { id: g.f.id, who: Who::Giant(i), at: g.center(), r: 0.55 * g.k });
        pack.chain(fleas).chain(hoard).chain(giants).collect()
    }
    fn foe(&self, id: u32) -> Option<Foe> {
        self.foes().into_iter().find(|f| f.id == id)
    }

    /// Toglie vita: 1 è quanto basta a uno scorticato intero.
    fn harm(&mut self, foe: Foe, by: f32, dir: Vec3, force: f32, out: &mut Out) {
        let r = &mut self.rng;
        match foe.who {
            Who::Flayed(i) => self.pack[i].smite(by, dir, force, r, out),
            Who::Flea(i) => self.fleas[i].die(dir, force.max(2.0), r, out),
            Who::Hoarder(i) => self.hoard[i].smite(by * 0.3, dir, force, r, out),
            Who::Giant(i) => self.miracles.giants[i].inside(out, |f, out| f.smite(by, dir, force, r, out)),
        }
    }
    fn fling(&mut self, foe: Foe, v: Vec3, out: &mut Out) {
        let r = &mut self.rng;
        match foe.who {
            Who::Flayed(i) if v.y > 2.0 && self.pack[i].still <= 0.0 => self.pack[i].toss(v, r, out),
            Who::Flayed(i) => self.pack[i].shove(v),
            Who::Flea(i) if !self.fleas[i].held() && self.fleas[i].still <= 0.0 => self.fleas[i].toss(v, r),
            Who::Flea(_) => {}
            Who::Hoarder(i) => self.hoard[i].shove(v * 0.6),
            Who::Giant(i) => self.miracles.giants[i].f.shove(v * 0.15),
        }
    }
    fn ignite(&mut self, foe: Foe, out: &mut Out) {
        match foe.who {
            Who::Flayed(i) => self.pack[i].light(),
            Who::Flea(i) => self.fleas[i].ignite(out),
            Who::Hoarder(i) => self.hoard[i].light(),
            Who::Giant(i) => self.miracles.giants[i].f.light(),
        }
        self.miracles.marks.entry(foe.id).or_default().burn = 2.2;
    }
    fn salt(&mut self, foe: Foe, secs: f32) {
        match foe.who {
            Who::Flayed(i) => self.pack[i].petrify(secs),
            Who::Flea(i) => self.fleas[i].petrify(secs),
            Who::Hoarder(i) => self.hoard[i].petrify(secs),
            Who::Giant(i) => self.miracles.giants[i].f.petrify(secs * 0.5),
        }
        let m = self.miracles.marks.entry(foe.id).or_default();
        (m.state, m.burn) = (Some((Element::Salt, secs)), 0.0);
    }
    fn sign(&self, s: Sign, out: &mut Out) {
        out.ev.push(Ev::Miracle(s));
    }

    // ------------------------------------------------------------- la Chiodatrice

    /// Chiodatrice in mano. Vero se in questo passo le armi stanno ferme.
    pub(super) fn nail(&mut self, i: usize, inp: &Input, out: &mut Out) -> bool {
        self.pick_up(i, inp.digit, out);
        let n = &mut self.players[i].nailer;
        n.since += DT;
        n.grace = (n.grace + TRICKLE * DT).min(GRACE);
        for w in &mut n.wait {
            *w = (*w - DT).max(0.0);
        }
        n.up = inp.nail;
        let held = std::mem::replace(&mut n.down, inp.fire);
        let click = inp.fire && !held;
        if !inp.nail {
            // il clic che ha lanciato il chiodo non deve far partire anche un colpo
            return inp.fire && n.since < 0.25;
        }
        if (1..=ROUNDS as u8).contains(&inp.digit) {
            n.pick = inp.digit as usize - 1;
        }
        let k = n.pick;
        let pieces = n.set.rounds[k].pieces();
        if !click || pieces.is_empty() {
            return true;
        }
        if !n.ready(k) || self.players[i].leap.is_some() {
            self.sign(Sign::Empty, out);
            return true;
        }
        let Some((nail, stuck)) = self.sight(i, inp) else {
            self.sign(Sign::Empty, out);
            return true;
        };
        let p = &mut self.players[i];
        let from = World::muzzle(p);
        let n = &mut p.nailer;
        (n.wait[k], n.since) = (n.set.wait(k), 0.0);
        n.grace -= n.set.cost(k);
        let (el, plague) = (n.set.element(k), n.set.rounds[k].plague);
        self.miracles.casts.push(Cast {
            who: i,
            el,
            plague,
            pieces,
            from,
            nail,
            stuck,
            t: -FLY,
            acts: vec![],
            beats: vec![],
            seen: BTreeSet::new(),
            spent: false,
            blocks: 0,
            flock: vec![],
        });
        self.sign(Sign::Nail { player: i }, out);
        out.ev.push(Ev::Sound(Snd::Metal, from, 1.0));
        true
    }

    /// Un'arma ha toccato questo nemico.
    pub(super) fn touch(&mut self, id: u32) {
        self.miracles.armed.insert(id, self.tick);
    }
    /// Un nemico è morto: se c'entra un'arma, rende Grazia. I miracoli da soli no, o si pagherebbero a vicenda.
    pub(super) fn alms(&mut self, id: u32, worth: f32) {
        if self.miracles.armed.remove(&id).is_some_and(|t| self.tick.wrapping_sub(t) < RECENT) {
            for p in &mut self.players {
                p.nailer.grace = (p.nailer.grace + worth).min(GRACE);
            }
        }
    }

    /// Dove si pianterebbe il chiodo, e in chi.
    pub fn sight(&self, i: usize, inp: &Input) -> Option<(Vec3, Option<u32>)> {
        let eye = self.players[i].pos + Vec3::Y * 1.62;
        let skip = (eye - inp.ray_o).dot(inp.ray_d).max(0.0);
        let o = inp.ray_o + inp.ray_d * skip;
        let (t, target, ..) = self.raycast(o, inp.ray_d, RANGE);
        let at = o + inp.ray_d * t;
        let id = match target {
            Target::Nothing => {
                // oltre la portata: cade a terra lì sotto
                let at = self.soil.on(at);
                return (at.distance(o) < RANGE * 1.3).then_some((at, None));
            }
            Target::Flayed(i, _) => Some(self.pack[i].id),
            Target::Flea(i, _) => Some(self.fleas[i].id),
            Target::Hoarder(i, _) => Some(self.hoard[i].id),
            Target::Giant(i, _) => Some(self.miracles.giants[i].f.id),
            _ => None,
        };
        Some((id.map_or(at, |_| self.soil.on(at)), id))
    }
    /// Gli attacchi della cartuccia `k` se il chiodo si piantasse in `nail`: per l'impronta a terra.
    pub fn preview(&self, pieces: &[Piece], me: Vec3, nail: Vec3) -> Vec<Act> {
        let ground = |p: Vec3| self.footing(p);
        let lure = |p: Vec3| self.lure(p);
        plan(pieces, me, nail, &Site { ground: &ground, lure: &lure })
    }
    /// Il terreno sotto un punto, o il piano su cui sta se è in alto su qualcosa.
    fn footing(&self, p: Vec3) -> Vec3 {
        self.soil.on(p)
    }
    fn lure(&self, p: Vec3) -> Option<Vec3> {
        let looms = self.nests.iter().filter(|n| n.pure.is_none()).flat_map(|n| n.looms.iter().filter(|l| l.alive));
        let mut all = looms.map(|l| l.at).chain(self.portals.iter().filter(|p| p.alive).map(|p| p.mark.at));
        let near = |a: &Vec3| flat(*a - p).length();
        let first = all.next()?;
        Some(all.fold(first, |a, b| if near(&b) < near(&a) { b } else { a })).filter(|a| near(a) < 26.0)
    }

    // ------------------------------------------------------------ pezzi da trovare

    pub fn near_find(&self, i: usize) -> Option<usize> {
        let p = self.players[i].pos;
        let far = |k: usize| self.miracles.finds[k].at.distance(p);
        (0..self.miracles.finds.len()).filter(|k| far(*k) < NEAR).min_by(|a, b| far(*a).total_cmp(&far(*b)))
    }
    fn pick_up(&mut self, i: usize, digit: u8, out: &mut Out) {
        let Some(k) = (digit as usize).checked_sub(1).filter(|k| *k < ROUNDS) else { return };
        let Some(f) = self.near_find(i) else { return };
        let found = self.miracles.finds[f];
        let r = &mut self.players[i].nailer.set.rounds[k];
        let (left, say) = match found.gift {
            Gift::Ring if r.open == SLOTS => (Some(found.gift), format!("Cartuccia {}: ha già tutti i posti", k + 1)),
            Gift::Ring => {
                r.open += 1;
                (None, format!("Cartuccia {}: un posto in più", k + 1))
            }
            Gift::Piece(p) => match r.slots[..r.open].iter().position(|s| s.is_none()) {
                Some(s) => {
                    r.slots[s] = Some(p);
                    (None, format!("{} montata nella cartuccia {}", p.name(), k + 1))
                }
                None => {
                    // piena: l'ultimo attacco esce e resta lì per terra
                    let old = r.slots[r.open - 1].replace(p).unwrap();
                    (Some(Gift::Piece(old)), format!("Cartuccia {}: {} al posto di {}", k + 1, p.name(), old.name()))
                }
            },
        };
        match left {
            Some(g) => self.miracles.finds[f].gift = g,
            None => _ = self.miracles.finds.swap_remove(f),
        }
        out.ev.push(Ev::Label(say));
        out.ev.push(Ev::Sound(Snd::Bell, found.at, 0.5));
        self.sign(Sign::Found { at: found.at }, out);
    }
    /// Un punto libero vicino a `at`, dove appoggiare qualcosa.
    fn clear_spot(&self, at: Vec3) -> Vec3 {
        let ok = |p: Vec3| !self.props.iter().any(|w| w.probe(p, 0.7, 0.15, 1.6).is_some());
        (0..24)
            .map(|k| self.soil.on(at + around(k as f32 * 2.4) * 0.75 * (k as f32).sqrt()))
            .find(|p| ok(*p))
            .unwrap_or(self.soil.on(at))
    }
    pub(super) fn leave(&mut self, at: Vec3, gift: Gift) {
        let at = self.clear_spot(at);
        self.miracles.finds.push(Find { at, gift });
    }
    /// Mette i pezzi in una zona: uno vicino a dove si atterra, uno in fondo a ogni nido.
    pub(super) fn stash(&mut self, land: Vec3, yards: &[Vec3], seed: u32) {
        let mut r = Rng::new(seed as u64 + 77);
        (0..5).for_each(|_| _ = r.f());
        let mut deck = Piece::ALL.to_vec();
        for i in (1..deck.len()).rev() {
            deck.swap(i, (r.f() * (i as f32 + 0.99)) as usize);
        }
        let near = yards.iter().min_by(|a, b| a.distance(land).total_cmp(&b.distance(land)));
        let mut spots: Vec<Vec3> = near.copied().into_iter().collect();
        for n in &self.nests {
            // la stanza più lontana dall'ingresso, contando la strada
            let gate = n.plan.ways.iter().find_map(|w| match w.to {
                super::plan::End::Out(p) => Some(p),
                _ => None,
            });
            let gate = gate.unwrap_or_default();
            let room = n.plan.rooms.iter().max_by(|a, b| a.at.distance(gate).total_cmp(&b.at.distance(gate)));
            spots.extend(room.map(|r| n.at + vec3(r.at.x, 0.0, r.at.y)));
        }
        for (k, at) in spots.into_iter().enumerate() {
            self.leave(at, Gift::Piece(deck[k % deck.len()]));
        }
    }

    // ------------------------------------------------------------------- il passo

    pub(super) fn run_miracles(&mut self, out: &mut Out) {
        for c in std::mem::take(&mut self.miracles.casts) {
            if let Some(c) = self.run_cast(c, out) {
                self.miracles.casts.push(c);
            }
        }
        self.run_wires(out);
        self.run_mouths(out);
        self.run_marks(out);
        self.run_giants(out);
        self.run_dug(out);
        for i in 0..self.nests.len() {
            // l'Anello compare quando l'onda ha finito di portarsi via il nido
            if self.nests[i].pure.is_some_and(|t| t > 5.5) && !self.miracles.ringed.contains(&i) {
                self.miracles.ringed.push(i);
                self.leave(self.nests[i].at, Gift::Ring);
                out.ev.push(Ev::Label("Il nido ha lasciato un Anello: un posto in più in una cartuccia".into()));
            }
        }
    }

    fn run_cast(&mut self, mut c: Cast, out: &mut Out) -> Option<Cast> {
        c.t += DT;
        // il chiodo resta in chi ha preso, e la figura gli va dietro finché non comincia a colpire
        let foe = c.stuck.and_then(|id| self.foe(id));
        if let Some(f) = foe {
            c.nail = self.soil.on(f.at);
        }
        if c.t < 0.0 {
            return Some(c);
        }
        let fresh = c.acts.is_empty();
        if fresh || foe.is_some() {
            c.acts = self.preview(&c.pieces, self.players[c.who].pos, c.nail);
            let was = if fresh { -1.0 } else { c.t - DT };
            c.beats = beats(&c.acts).into_iter().filter(|b| b.0 > was).collect();
        }
        if fresh {
            out.ev.push(Ev::Sound(Snd::Whoosh, c.nail, 1.0));
        }
        // le macerie si raccolgono e basta: quelle lo seguono finché non cadono
        if c.beats.iter().any(|b| b.0 <= c.t && !matches!(b.1, Beat::Gather(_))) {
            c.stuck = None;
        }
        let (now, later) = std::mem::take(&mut c.beats).into_iter().partition(|(t, _)| *t <= c.t);
        c.beats = later;
        let now: Vec<(f32, Beat)> = now;
        for (_, b) in now {
            match b {
                Beat::Hit { act, at, r, dir, power } => self.strike_at(&mut c, act, at, r, dir, power, out),
                Beat::Leap { to, high, dur } => {
                    let p = &mut self.players[c.who];
                    if p.hp > 0.0 {
                        p.leap = Some(Leap { from: p.pos, to, high, dur, t: 0.0 });
                        out.ev.push(Ev::Wing(p.pos));
                    }
                }
                Beat::Tie(pegs, ring) => self.tie(&c, &pegs, ring),
                Beat::Gather(act) => self.gather(&mut c, act, out),
                Beat::Loom(at) => self.crack_looms(at, 1.6, c.el, 2, out),
            }
        }
        self.whirl(&mut c);
        (c.t < c.end() || !c.beats.is_empty() || !c.flock.is_empty()).then_some(c)
    }

    /// Un colpo del miracolo in un punto: chi c'è, cosa c'è, lo sporco.
    #[allow(clippy::too_many_arguments)]
    fn strike_at(&mut self, c: &mut Cast, act: usize, at: Vec3, r: f32, dir: Option<Vec3>, power: f32, out: &mut Out) {
        let el = c.el;
        let first = c.seen.insert((act, u32::MAX));
        self.sign(Sign::Hit { at, r, el, first }, out);
        if let Some(Plague::Whale) = c.plague
            && !std::mem::replace(&mut c.spent, true)
        {
            self.miracles.mouths.push(Mouth { at: self.soil.on(at), t: 0.0 });
            out.ev.push(Ev::Sound(Snd::Groan, at, 1.4));
        }
        let clean = if el == Element::Light { 1.8 } else { 1.1 };
        self.scour(at, r * clean, Vec3::Y, 5.0, |_| 2.0, out);
        self.batter(at, r, el, dir, power, act, &mut c.seen, out);
        if first || r > 1.5 {
            self.plant(c, at, r, act, out);
        }
        for f in self.foes() {
            let d = f.at - at;
            // in alto conta poco: una colonna viene dal cielo
            if flat(d).length() > r + f.r || d.y < -1.6 || d.y > 4.5 || !c.seen.insert((act, f.id)) {
                continue;
            }
            // chi è diventato gigante ha cambiato posto nell'elenco
            let Some(f) = self.foe(f.id) else { continue };
            let away = dir.unwrap_or(flat(d).normalize_or(Vec3::X));
            if c.plague == Some(Plague::Goliath)
                && !c.spent
                && let Who::Flayed(i) = f.who
            {
                c.spent = true;
                self.grow(i, out);
                continue;
            }
            self.afflict(f, c.el, c.plague, away, r, power, c.who, out);
        }
    }

    /// Danno dei miracoli a tutto ciò che non è un nemico del branco: strutture, telai, portali, macerie.
    ///
    /// Chi aggiunge un bersaglio che muore solo coi miracoli lo colpisca qui: è l'unico passaggio obbligato.
    #[allow(clippy::too_many_arguments)]
    fn batter(
        &mut self,
        at: Vec3,
        r: f32,
        el: Element,
        dir: Option<Vec3>,
        power: f32,
        act: usize,
        seen: &mut BTreeSet<(usize, u32)>,
        out: &mut Out,
    ) {
        let s = el.shot();
        let shot = Shot { wide: s.wide * power.sqrt(), power: s.power * power, crack: s.crack * power.sqrt(), ..s };
        self.crack_looms(at, r, el, 1, out);
        let mut near = vec![];
        for (w, p) in self.props.iter().enumerate() {
            let b = &p.body;
            let l = b.pose.inverse_transform_point(at + Vec3::Y);
            let far = b.grid.origin + b.grid.dims.as_vec3() * b.grid.size;
            let d = l.clamp(b.grid.origin, far).distance(l);
            if d < r && !p.soft && !self.miracles.relics.contains(&b.id) && !seen.contains(&(act, b.id)) {
                near.push((d, w));
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, w) in near.into_iter().take(4) {
            let mut any = false;
            for up in [0.5, 1.6, 2.7] {
                let from = at + Vec3::Y * up;
                let Some(hit) = self.surface(w, from, r) else { continue };
                any = true;
                let push = dir.unwrap_or((flat(hit - at) + Vec3::Y * 0.25).normalize_or(Vec3::Y));
                self.dig(w, hit, push, &shot, out);
            }
            if any {
                seen.insert((act, self.props[w].body.id));
            }
        }
        let ids: Vec<u32> = self.chunks.iter().map(|c| c.body.id).collect();
        for id in ids {
            let Some(k) = self.chunk(id) else { continue };
            let b = &mut self.phys.bodies[self.chunks[k].rb];
            let d = b.center_of_mass() - at;
            // una spinta sola per attacco: dieci punti di un raggio in fila la manderebbero in orbita
            if d.length() < r + 0.8 && seen.insert((act, id)) {
                let v = dir.unwrap_or(flat(d).normalize_or(Vec3::X)) + Vec3::Y * 0.7;
                b.apply_impulse(v * shot.force * 0.7 * b.mass().min(160.0), true);
                if shot.heat > 0.0 {
                    let b = &mut self.chunks[k].body;
                    b.grid.warm(b.pose.inverse_transform_point(at), r, shot.heat);
                }
            }
        }
        self.blast_portals(at, r, &shot, out);
    }
    /// Il punto pieno della struttura `w` più vicino a `at`, entro `r`, guardando a raggiera.
    /// Un miracolo colpisce la stessa struttura in tanti punti insieme: si scava subito, i conti si fanno dopo.
    fn dig(&mut self, w: usize, at: Vec3, dir: Vec3, shot: &Shot, out: &mut Out) {
        let id = self.props[w].body.id;
        if self.chisel(w, at, dir, shot, out) && self.miracles.dug.iter().all(|d| d.0 != id) {
            self.miracles.dug.push((id, at));
        }
    }
    fn run_dug(&mut self, out: &mut Out) {
        while !self.miracles.dug.is_empty() {
            let (id, at) = self.miracles.dug.remove(0);
            if let Some(w) = self.props.iter().position(|p| p.body.id == id) {
                self.settle(w, at, out);
                self.wake(at);
                return;
            }
        }
    }
    fn surface(&self, w: usize, at: Vec3, r: f32) -> Option<Vec3> {
        let b = &self.props[w].body;
        let p = b.pose.inverse_transform_point(at);
        let c = ((p - b.grid.origin) / b.grid.size).floor().as_ivec3();
        if b.grid.get(c) != 0 {
            return Some(at);
        }
        (0..10)
            .filter_map(|k| {
                let d = if k < 8 { around(k as f32 * FRAC_PI_4) } else { Vec3::Y * (k as f32 * 2.0 - 17.0) };
                super::voxel::raycast_world(&b.grid, &b.pose, at, d, r).map(|h| (h.t, at + d * (h.t + 0.05)))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|h| h.1)
    }
    /// Le ossa dei telai vicini prendono il colpo dove reggono; da lì alla rovina ci pensa il telaio.
    fn crack_looms(&mut self, at: Vec3, r: f32, el: Element, times: usize, out: &mut Out) {
        let looms = self.nests.iter().flat_map(|n| n.looms.iter().filter(|l| l.alive));
        let hit: Vec<(u32, Vec3, Vec3, f32)> = looms
            .filter(|l| flat(l.at - at).length() < r + 0.6 * l.size && (l.at.y - at.y).abs() < 3.5)
            .map(|l| (l.prop, l.at, l.out.cross(Vec3::Y), l.size))
            .collect();
        for (id, foot, side, size) in hit {
            for k in 0..2 * times {
                let Some(w) = self.props.iter().position(|p| p.body.id == id) else { break };
                let s = if k % 2 == 0 { 1.0 } else { -1.0 };
                let p = foot + side * s * 0.62 * size + Vec3::Y * (0.75 + 0.35 * (k / 2) as f32) * size;
                let shot = Shot { wide: 0.34, power: 4.0, pierce: 2.5, crack: 0.5, heat: 0.0, ..el.shot() };
                self.dig(w, p, (flat(foot - at)).normalize_or(side), &shot, out);
            }
        }
    }

    /// Roccia e sale restano piantati dove è caduto il miracolo.
    fn plant(&mut self, c: &mut Cast, at: Vec3, r: f32, act: usize, out: &mut Out) {
        let m = match c.el {
            Element::Rock => mat::CONCRETE,
            Element::Salt => mat::SALT,
            _ => return,
        };
        // chi ci cade sopra se li trova attorno, non addosso
        let spots: Vec<Vec3> = match &c.acts[act].form {
            Form::Dive { .. } => (0..3).map(|k| at + around(k as f32 * TAU / 3.0 + 0.4) * 2.3).collect(),
            Form::Pillar { .. } if r > 1.5 => vec![at, at + around(c.blocks as f32 * 2.1) * 1.5],
            _ => vec![at],
        };
        for p in spots {
            let on = self.soil.on(p);
            let busy = self.players.iter().any(|q| flat(q.pos - on).length() < 1.5)
                || self.props.iter().any(|w| w.probe(on, 0.4, 0.2, 1.0).is_some());
            if c.blocks >= 6 || busy || (p.y - on.y).abs() > 1.5 {
                continue;
            }
            c.blocks += 1;
            let k = self.rng.f() * 3.0;
            let turn = self.rng.f() * TAU;
            let w = self.add(on, turn, relic(m, k as usize));
            self.miracles.relics.push(self.props[w].body.id);
            out.ev.push(Ev::Dust(on, 6.0));
        }
        while self.miracles.relics.len() > RELICS {
            let id = self.miracles.relics.remove(0);
            if let Some(w) = self.props.iter().position(|p| p.body.id == id) {
                self.crumble(w, out);
            }
        }
    }

    /// Un nemico preso da un miracolo: reazione con ciò che aveva addosso, elemento, Piaga.
    #[allow(clippy::too_many_arguments)]
    fn afflict(
        &mut self,
        f: Foe,
        el: Element,
        plague: Option<Plague>,
        away: Vec3,
        r: f32,
        power: f32,
        by: usize,
        out: &mut Out,
    ) {
        // da statua, il sale nuovo non lo rompe: lo tiene fermo ancora un po'
        let had = self.miracles.marks.get(&f.id).and_then(|m| m.state).map(|s| s.0);
        let m = self.miracles.marks.entry(f.id).or_default();
        m.state = Some((el, el.lasts()));
        (m.by, m.at) = (by, f.at);
        if let Some(p) = plague {
            self.infect(f, p, out);
        }
        if let Some(what) = had.and_then(|a| Reaction::of(a, el)) {
            self.react(f, what, away, out);
        }
        // una reazione può averlo già ucciso
        let Some(f) = self.foe(f.id) else { return };
        match el {
            Element::Bolt => {
                self.fling(f, away * 6.0 + Vec3::Y * 4.0, out);
                self.harm(f, 1.0 * power, away, 7.0, out);
            }
            Element::Salt => self.salt(f, 4.0),
            Element::Fire => self.ignite(f, out),
            Element::Water => self.fling(f, away * (7.0 + r) + Vec3::Y * 2.6, out),
            Element::Wind => self.fling(f, away * (6.0 + r) + Vec3::Y * 7.5, out),
            Element::Rock => {
                self.fling(f, away * 2.5 + Vec3::Y * 8.0, out);
                self.harm(f, 0.85 * power, Vec3::Y, 7.0, out);
            }
            Element::Acid => self.miracles.marks.entry(f.id).or_default().acid = 1.8,
            Element::Light => self.harm(f, 0.95 * power, away, 3.5, out),
        }
    }
    fn infect(&mut self, f: Foe, p: Plague, out: &mut Out) {
        let pool = self.pool_of(f);
        let m = self.miracles.marks.entry(f.id).or_default();
        m.pool = pool;
        match p {
            Plague::Locusts if m.locusts <= 0.0 => m.locusts = 1.8,
            Plague::Tares => m.tares = 7.0,
            Plague::Stigmata => m.stigmata = 9.0,
            Plague::Crows => m.crows = 5.0,
            Plague::Blood => m.blood = 9.0,
            _ => return,
        }
        self.sign(Sign::Plague { a: f.at, b: f.at, what: p }, out);
    }
    fn pool_of(&self, f: Foe) -> f32 {
        match f.who {
            Who::Flayed(i) => self.pack[i].pool,
            Who::Flea(_) => 1.0,
            Who::Hoarder(i) => self.hoard[i].pool,
            Who::Giant(i) => self.miracles.giants[i].f.pool,
        }
    }
    /// I vicini di un punto, tranne `id`.
    fn close(&self, at: Vec3, r: f32, id: u32) -> Vec<Foe> {
        self.foes().into_iter().filter(|f| f.id != id && f.at.distance(at) < r + f.r).collect()
    }

    fn react(&mut self, f: Foe, what: Reaction, away: Vec3, out: &mut Out) {
        self.sign(Sign::React { at: f.at, what }, out);
        self.miracles.marks.entry(f.id).or_default().state = None;
        let out_of = |g: &Foe| flat(g.at - f.at).normalize_or(Vec3::X);
        let boom = |s: &mut World, out: &mut Out, r: f32| {
            out.ev.push(Ev::Blast(f.at));
            out.ev.push(Ev::Sound(Snd::Boom, f.at, 1.0));
            s.harm(f, 9.0, away, 8.0, out);
            for g in s.close(f.at, r, f.id) {
                s.fling(g, out_of(&g) * 6.0 + Vec3::Y * 5.0, out);
                s.harm(g, 1.2, out_of(&g), 8.0, out);
            }
            let ground = s.soil.on(f.at);
            s.batter(ground, r * 0.7, Element::Bolt, None, 1.0, 0, &mut BTreeSet::new(), out);
        };
        match what {
            Reaction::Shatter => {
                // le statue vicine scoppiano una dopo l'altra
                let mut todo = vec![f];
                let mut done = BTreeSet::from([f.id]);
                while let Some(g) = todo.pop() {
                    let Some(g) = self.foe(g.id) else { continue };
                    for h in self.close(g.at, 2.6, g.id) {
                        if !done.insert(h.id) {
                            continue;
                        }
                        if self.miracles.marks.get(&h.id).is_some_and(|m| matches!(m.state, Some((Element::Salt, _)))) {
                            self.sign(Sign::Link { a: g.at, b: h.at, el: Element::Bolt }, out);
                            todo.push(h);
                        } else {
                            self.harm(h, 0.6, out_of(&h), 5.0, out);
                        }
                    }
                    self.harm(g, 9.0, away, 6.0, out);
                }
            }
            Reaction::Shock => {
                let wet: Vec<Foe> = self
                    .foes()
                    .into_iter()
                    .filter(|g| {
                        self.miracles.marks.get(&g.id).is_some_and(|m| matches!(m.state, Some((Element::Water, _))))
                    })
                    .collect();
                for g in wet {
                    self.sign(Sign::Link { a: f.at, b: g.at, el: Element::Bolt }, out);
                    self.miracles.marks.entry(g.id).or_default().state = None;
                    self.harm(g, 1.1, Vec3::Y, 7.0, out);
                }
            }
            Reaction::Steam => {
                out.ev.push(Ev::Sound(Snd::Steam, f.at, 1.4));
                for g in self.close(f.at, 5.0, u32::MAX) {
                    self.fling(g, out_of(&g) * 9.0 + Vec3::Y * 5.0, out);
                }
            }
            Reaction::Melt => {
                for g in self.close(f.at, 2.8, u32::MAX) {
                    self.ignite(g, out);
                }
                self.harm(f, 0.6, Vec3::Y, 4.0, out);
            }
            Reaction::Brine => {
                for g in self.close(f.at, 4.5, u32::MAX) {
                    let m = self.miracles.marks.entry(g.id).or_default();
                    m.state = Some((Element::Water, 5.0));
                    self.fling(g, away * 11.0 + Vec3::Y * 3.0, out);
                }
            }
            Reaction::Blast | Reaction::Cloud => boom(self, out, 2.6),
            Reaction::Pyre => {
                for g in self.close(f.at, 5.5, u32::MAX) {
                    self.ignite(g, out);
                }
            }
            Reaction::Storm => {
                for g in self.close(f.at, 4.5, u32::MAX) {
                    self.salt(g, 4.0);
                }
            }
            Reaction::Prism => {
                let mut near = self.close(f.at, 10.0, f.id);
                near.sort_by(|a, b| a.at.distance(f.at).total_cmp(&b.at.distance(f.at)));
                for g in near.into_iter().take(4) {
                    self.sign(Sign::Link { a: f.at, b: g.at, el: Element::Light }, out);
                    self.harm(g, 1.2, out_of(&g), 4.0, out);
                }
                self.harm(f, 9.0, Vec3::Y, 5.0, out);
            }
        }
    }

    // ------------------------------------------------------------ fili, bocche, macerie

    fn tie(&mut self, c: &Cast, pegs: &[Vec3], ring: bool) {
        let n = pegs.len();
        let legs = if ring { n } else { n.saturating_sub(1) };
        for k in 0..legs {
            let (a, b) = (pegs[k], pegs[(k + 1) % n]);
            let w = Wire { a, b, el: c.el, plague: c.plague, left: TAUT, who: c.who, seen: BTreeMap::new() };
            self.miracles.wires.push(w);
        }
    }
    fn run_wires(&mut self, out: &mut Out) {
        let mut wires = std::mem::take(&mut self.miracles.wires);
        let foes = if wires.is_empty() { vec![] } else { self.foes() };
        for w in &mut wires {
            w.left -= DT;
            w.seen.values_mut().for_each(|t| *t -= DT);
            w.seen.retain(|_, t| *t > 0.0);
            let high = w.a.y.max(w.b.y);
            for f in &foes {
                if off(f.at, w.a, w.b) > 0.35 + f.r || f.at.y > high + 2.4 || w.seen.contains_key(&f.id) {
                    continue;
                }
                w.seen.insert(f.id, 1.4);
                let along = flat(w.b - w.a).normalize_or(Vec3::X);
                let n = along.cross(Vec3::Y);
                // lo ricaccia dalla parte da cui veniva
                let away = n * if (f.at - w.a).dot(n) < 0.0 { -1.0 } else { 1.0 };
                self.sign(Sign::Hit { at: f.at, r: 0.6, el: w.el, first: false }, out);
                self.afflict(
                    *f,
                    w.el,
                    w.plague.filter(|p| !matches!(p, Plague::Whale | Plague::Goliath)),
                    away,
                    0.8,
                    0.8,
                    w.who,
                    out,
                );
            }
        }
        wires.retain(|w| w.left > 0.0);
        self.miracles.wires = wires;
    }

    fn run_mouths(&mut self, out: &mut Out) {
        let mut mouths = std::mem::take(&mut self.miracles.mouths);
        for m in &mut mouths {
            let was = m.t;
            m.t += DT;
            let shut = was < Mouth::SHUT && m.t >= Mouth::SHUT;
            if m.t < Mouth::SHUT {
                // il bordo che sale raccoglie verso il centro
                let pull = (m.t / Mouth::SHUT).powi(2) * 4.0 * DT;
                for f in self.close(m.at, Mouth::WIDE + 0.8, u32::MAX) {
                    let d = flat(m.at - f.at).clamp_length_max(1.0) * pull;
                    match f.who {
                        Who::Flayed(i) => self.pack[i].pos += d,
                        Who::Flea(i) => self.fleas[i].pos += d,
                        _ => {}
                    }
                }
            }
            if !shut {
                continue;
            }
            self.sign(Sign::Gulp(m.at), out);
            out.ev.push(Ev::Sound(Snd::Boom, m.at, 0.8));
            out.ev.push(Ev::Sound(Snd::Crack, m.at, 1.0));
            for f in self.close(m.at, Mouth::WIDE, u32::MAX) {
                self.harm(f, 9.0 * if matches!(f.who, Who::Hoarder(_)) { 0.15 } else { 1.0 }, Vec3::NEG_Y, 7.0, out);
            }
            for w in (0..self.props.len()).rev() {
                if let Some(p) = self.surface(w, m.at + Vec3::Y * 0.8, Mouth::WIDE * 0.8) {
                    let shot = Shot { wide: 0.9, power: 7.0, pierce: 4.0, crack: 1.6, ..Element::Rock.shot() };
                    self.dig(w, p, Vec3::NEG_Y, &shot, out);
                }
            }
            // ciò che è rimasto dentro non c'è più
            for k in (0..self.chunks.len()).rev() {
                let p = self.phys.bodies[self.chunks[k].rb].center_of_mass();
                if flat(p - m.at).length() < Mouth::WIDE * 0.9 && (p.y - m.at.y).abs() < 2.4 {
                    self.remove_chunk(k);
                }
            }
            self.scour(m.at, 3.4, Vec3::Y, 6.0, |_| 2.0, out);
        }
        mouths.retain(|m| m.t < Mouth::GONE);
        self.miracles.mouths = mouths;
    }

    /// Strappa ciò che c'è attorno e lo raccoglie in aria; dove non basta, viene su la terra.
    fn gather(&mut self, c: &mut Cast, act: usize, out: &mut Out) {
        let Form::Rubble { mid, at } = &c.acts[act].form else { return };
        let (mid, at, t0) = (*mid, at.clone(), c.acts[act].t);
        out.ev.push(Ev::Sound(Snd::Crumble, mid, 1.0));
        out.ev.push(Ev::Dust(mid, 9.0));
        let shot = Shot { wide: 0.35, power: 4.0, force: 5.0, pierce: 2.4, crack: 1.5, ..Element::Rock.shot() };
        let mut left = 3;
        for w in 0..self.props.len() {
            if left == 0 {
                break;
            }
            if self.miracles.relics.contains(&self.props[w].body.id) {
                continue;
            }
            if let Some(p) = self.surface(w, mid + Vec3::Y * 1.6, 5.0) {
                left -= 1;
                self.dig(w, p, (mid + Vec3::Y * 4.0 - p).normalize_or(Vec3::Y), &shot, out);
            }
        }
        self.absorb(out);
        let mut near: Vec<(f32, u32)> = self
            .chunks
            .iter()
            // le briciole passerebbero attraverso il suolo
            .filter(|k| k.body.grid.count > 40)
            .map(|k| (self.phys.bodies[k.rb].center_of_mass().distance(mid), k.body.id, self.phys.bodies[k.rb].mass()))
            .filter(|x| x.0 < 8.0 && x.2 < 500.0)
            .map(|x| (x.0, x.1))
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for k in 0..at.len() {
            let id = near.get(k).map(|n| n.1).unwrap_or_else(|| {
                let p = self.soil.on(mid + around(k as f32 * 2.4) * (1.6 + 0.2 * k as f32));
                let half = vec3(0.20, 0.16, 0.24) * (0.8 + 0.7 * self.rng.f());
                let g = Grid::sculpt(-half - 0.05, half + 0.05, 0.05, |q| {
                    let bump = 0.05 * hash3((q * 6.0).floor().as_ivec3(), k as u32);
                    let d = model::bx(q, Vec3::ZERO, half - 0.03, 0.03) + bump;
                    (if d < 0.0 { mat::CONCRETE } else { 0 }, d)
                });
                let pose = rapier3d::prelude::Pose::from_translation(p + Vec3::Y * 0.4);
                self.spawn_chunk(g, pose, Vec3::Y * 5.0, Vec3::ONE, 0)
            });
            // i colpi di questo attacco non spingono via le sue stesse macerie
            c.seen.insert((act, id));
            c.flock.push((id, act, k, t0 + 0.75 + 0.45 * k as f32 / at.len() as f32));
        }
    }
    /// Le macerie girano in alto, poi ognuna piomba sul suo punto.
    fn whirl(&mut self, c: &mut Cast) {
        let t = c.t;
        let goal = |act: usize, k: usize| match &c.acts[act].form {
            Form::Rubble { mid, at } => (*mid, at[k % at.len()]),
            _ => unreachable!("raccoglie solo l'attacco Macerie"),
        };
        let mut done = vec![];
        for (n, (id, act, k, fall)) in c.flock.iter().enumerate() {
            let (mid, to) = goal(*act, *k);
            let Some(k) = self.chunk(*id).filter(|_| t < fall + 0.45) else {
                done.push(n);
                if let Some(k) = self.chunk(*id) {
                    self.shy(k, false);
                }
                continue;
            };
            self.shy(k, true);
            let b = &mut self.phys.bodies[self.chunks[k].rb];
            let p = b.center_of_mass();
            let v = if t < *fall {
                let a = t * 5.0 + n as f32 * 2.4;
                let want = mid + around(a) * (1.7 + 0.12 * n as f32) + Vec3::Y * (4.6 + 0.5 * (a * 0.7).sin());
                (want - p) * 7.0
            } else {
                (to + Vec3::Y * 0.2 - p) / (*fall + 0.40 - t).max(0.06)
            };
            let v = v.clamp_length_max(30.0);
            b.set_linvel(v, true);
            // la spinta la do io: non è un urto, e non deve spaccarle in volo
            self.chunks[k].vel = v;
        }
        done.into_iter().rev().for_each(|n| _ = c.flock.remove(n));
    }

    /// In volo le macerie non si urtano fra loro: si romperebbero in aria e mancherebbero il punto.
    fn shy(&mut self, k: usize, on: bool) {
        let with = if on { G_STATIC | G_BODY } else { G_STATIC | G_DEBRIS | G_BODY };
        for c in self.phys.bodies[self.chunks[k].rb].colliders().to_vec() {
            self.phys.colliders[c].set_collision_groups(groups(G_DEBRIS, with));
        }
    }

    // -------------------------------------------------------------------- addosso ai nemici

    fn run_marks(&mut self, out: &mut Out) {
        if self.miracles.marks.is_empty() {
            return;
        }
        let ids: Vec<u32> = self.miracles.marks.keys().copied().collect();
        // quanta vita hanno perso insieme quelli con le Stigmate
        let mut shared = 0.0;
        for id in &ids {
            let foe = self.foe(*id);
            let m = &self.miracles.marks[id];
            if m.stigmata > 0.0 {
                let now = foe.map_or(0.0, |f| self.pool_of(f));
                shared += (m.pool - now).max(0.0);
            }
            let Some(f) = foe else {
                if m.locusts > 0.0 {
                    self.pass_on(*id, m.at, out);
                }
                self.miracles.marks.remove(id);
                continue;
            };
            let m = self.miracles.marks.get_mut(id).unwrap();
            m.at = f.at;
            for t in [&mut m.tares, &mut m.stigmata, &mut m.crows, &mut m.blood, &mut m.acid, &mut m.burn] {
                *t = (*t - DT).max(0.0);
            }
            if let Some((_, t)) = &mut m.state {
                *t -= DT;
            }
            m.state = m.state.filter(|s| s.1 > 0.0);
            let m = m.clone();
            // una volta ogni tanto, ma non tutti nello stesso passo
            let tick = self.tick.wrapping_add(id.wrapping_mul(7));
            let beat = |every: u32| tick.is_multiple_of(every);
            if m.locusts > 0.0 {
                let left = m.locusts - DT;
                self.miracles.marks.get_mut(id).unwrap().locusts = left.max(1e-3);
                if left <= 0.0 {
                    self.harm(f, 9.0 * if matches!(f.who, Who::Hoarder(_)) { 0.13 } else { 1.0 }, Vec3::Y, 2.0, out);
                    self.miracles.marks.get_mut(id).unwrap().locusts = 0.0;
                    self.pass_on(*id, f.at, out);
                }
            }
            if m.burn > 0.0 && beat(12) && !matches!(f.who, Who::Flea(_)) {
                self.gnaw(f, 0.2 * 0.42, out);
            }
            if m.acid > 0.0 && beat(12) {
                self.melt_flesh(f, out);
            }
            if m.crows > 0.0 && beat(45) {
                self.peck(f, out);
            }
            if m.blood > 0.0 && beat(18) {
                let me = &self.players[m.by];
                let heart = me.pos + Vec3::Y * 1.2;
                if f.at.distance(heart) < 6.5 && me.hp > 0.0 {
                    self.players[m.by].hp = (self.players[m.by].hp + 3.0).min(100.0);
                    self.sign(Sign::Plague { a: f.at, b: heart, what: Plague::Blood }, out);
                    self.gnaw(f, 0.09, out);
                }
            }
        }
        if shared > 0.004 {
            let marked: Vec<u32> = self.miracles.marks.iter().filter(|m| m.1.stigmata > 0.0).map(|m| *m.0).collect();
            for id in &marked {
                let Some(f) = self.foe(*id) else { continue };
                if matches!(f.who, Who::Flea(_)) {
                    if shared > 0.12 {
                        self.harm(f, 1.0, Vec3::Y, 2.0, out);
                    }
                } else {
                    self.gnaw(f, shared * 0.6, out);
                }
                if shared > 0.05 {
                    self.sign(Sign::Plague { a: f.at, b: f.at, what: Plague::Stigmata }, out);
                }
            }
        }
        for f in self.foes() {
            let pool = self.pool_of(f);
            if let Some(m) = self.miracles.marks.get_mut(&f.id) {
                m.pool = pool;
            }
        }
        self.miracles.marks.retain(|_, m| {
            let sum = m.burn + m.acid + m.locusts + m.tares + m.stigmata + m.crows + m.blood;
            m.state.is_some() || sum > 0.0
        });
    }
    /// Un morso: poca vita, senza spinta.
    fn gnaw(&mut self, f: Foe, by: f32, out: &mut Out) {
        if let Who::Flea(_) = f.who {
            return self.harm(f, by, Vec3::Y, 2.0, out);
        }
        self.harm(f, by.min(0.19), Vec3::NEG_Y, 0.4, out);
    }
    /// Le locuste lasciano il morto e prendono il più vicino.
    fn pass_on(&mut self, id: u32, at: Vec3, out: &mut Out) {
        let free = |g: &Foe| self.miracles.marks.get(&g.id).is_none_or(|m| m.locusts <= 0.0);
        let next = self.close(at, 5.0, id).into_iter().filter(free);
        if let Some(g) = next.min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at))) {
            self.infect(g, Plague::Locusts, out);
            self.sign(Sign::Plague { a: at, b: g.at, what: Plague::Locusts }, out);
        }
    }
    fn melt_flesh(&mut self, f: Foe, out: &mut Out) {
        let d = vec3(self.rng.s(), self.rng.s() * 0.6, self.rng.s()).normalize_or(Vec3::Y);
        let shot = Shot { radius: 0.17, wide: 0.17, power: 3.0, force: 0.4, pierce: 4.0, crack: 0.0, heat: 0.0 };
        let r = &mut self.rng;
        match f.who {
            Who::Flayed(i) => {
                let g = &mut self.pack[i];
                if let Some((t, b, ..)) = g.raycast(f.at - d * 1.5, d, 3.0) {
                    g.damage(b, f.at + d * (t - 1.5), d, &shot, r, out);
                }
            }
            Who::Hoarder(i) => {
                let g = &mut self.hoard[i];
                if let Some((t, b, ..)) = g.raycast(f.at - d * 2.5, d, 5.0) {
                    g.damage(b, f.at + d * (t - 2.5), d, &shot, r, out);
                }
            }
            _ => {}
        }
        self.gnaw(f, 0.11, out);
    }
    /// Una beccata porta via una zampa, o un pezzo di corazza.
    fn peck(&mut self, f: Foe, out: &mut Out) {
        let from = f.at + vec3(self.rng.s(), 2.2, self.rng.s());
        self.sign(Sign::Plague { a: from, b: f.at, what: Plague::Crows }, out);
        out.ev.push(Ev::Sound(Snd::Flesh, f.at, 0.8));
        let pull = (from - f.at).normalize_or(Vec3::Y);
        let r = &mut self.rng;
        match f.who {
            Who::Flayed(i) if self.pack[i].still <= 0.0 => {
                self.pack[i].wrench(super::flayed::Bit::Body, from, pull * 2.0, r, out);
            }
            Who::Giant(i) => self.miracles.giants[i].inside(out, |g, out| {
                g.wrench(super::flayed::Bit::Body, from, pull * 2.0, r, out);
            }),
            Who::Hoarder(i) => self.hoard[i].smite(0.06, pull, 4.0, r, out),
            _ => self.harm(f, 0.4, pull, 3.0, out),
        }
    }

    /// Chi ha la Zizzania ce l'ha coi suoi: chi è il più vicino, e dov'è.
    pub(super) fn rival(&self, id: u32, at: Vec3) -> Option<Foe> {
        if self.miracles.marks.is_empty() || self.miracles.marks.get(&id).is_none_or(|m| m.tares <= 0.0) {
            return None;
        }
        self.close(at, 30.0, id).into_iter().min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)))
    }
    /// Le ferite che avrebbe fatto a chi gioca le prende un altro nemico.
    pub(super) fn betray(&mut self, who: Foe, out: &mut Out) {
        for (push, dmg) in std::mem::take(&mut out.hurt) {
            let Some(f) = self.foe(who.id) else { return };
            self.sign(Sign::Plague { a: f.at, b: f.at, what: Plague::Tares }, out);
            self.harm(f, dmg * 0.045, push.normalize_or(Vec3::Y), 3.4, out);
        }
    }

    // ------------------------------------------------------------------------ Golia

    fn grow(&mut self, i: usize, out: &mut Out) {
        let f = self.pack.remove(i);
        out.ev.push(Ev::Sound(Snd::Roar, f.pos, 1.6));
        out.ev.push(Ev::Label("Golia: cresce, e quando cade schiaccia tutto".into()));
        self.sign(Sign::Plague { a: f.center(), b: f.center(), what: Plague::Goliath }, out);
        self.miracles.giants.push(Giant::new(f));
    }
    fn run_giants(&mut self, out: &mut Out) {
        for mut g in std::mem::take(&mut self.miracles.giants) {
            let who = self.nearest(g.f.pos);
            let foot = g.foot();
            let rival = self.rival(g.f.id, foot);
            let target = rival.map_or_else(|| self.paths.way(foot, self.players[who].pos, who), |r| r.at);
            g.update(target, &self.props, &self.soil, &mut self.rng, out);
            match rival {
                Some(r) => self.betray(r, out),
                None => self.wound(who, out),
            }
            if !g.f.alive {
                self.kills += 1;
                self.alms(g.f.id, ALMS[0]);
                self.crush(g.foot(), out);
            } else if g.done() {
                self.pack.push(g.shrink());
            } else {
                self.miracles.giants.push(g);
            }
        }
    }
    /// Un gigante che cade si porta dietro quello che ha attorno.
    fn crush(&mut self, at: Vec3, out: &mut Out) {
        self.sign(Sign::Crush(at), out);
        out.ev.push(Ev::Sound(Snd::Boom, at, 1.2));
        out.ev.push(Ev::Sound(Snd::Crumble, at, 1.0));
        out.ev.push(Ev::Thud(at, 16.0));
        for f in self.close(at, 6.8, u32::MAX) {
            let d = flat(f.at - at);
            let away = d.normalize_or(Vec3::X);
            self.fling(f, away * 5.0 + Vec3::Y * 4.5, out);
            if d.length() < 5.6 {
                self.harm(f, 1.4, Vec3::NEG_Y, 7.0, out);
            }
        }
        self.batter(at, 4.4, Element::Rock, None, 1.0, 0, &mut BTreeSet::new(), out);
        self.scour(at, 4.0, Vec3::Y, 6.0, |_| 2.0, out);
    }
}

/// I momenti di tutti gli attacchi, dal primo all'ultimo.
fn beats(acts: &[Act]) -> Vec<(f32, Beat)> {
    let mut out = vec![];
    for (act, a) in acts.iter().enumerate() {
        let t = a.t + a.hit;
        let hit = |at, r, dir, power| Beat::Hit { act, at, r, dir, power };
        match &a.form {
            Form::Pillar { at, r } => out.push((t, hit(*at, *r, None, 1.0))),
            Form::Ray { from, to, r } => {
                let (d, long) = ((*to - *from).normalize_or(Vec3::X), from.distance(*to));
                for k in 0..=(long / 1.3) as usize {
                    let l = k as f32 * 1.3;
                    out.push((t + l * 0.008, hit(*from + d * l - Vec3::Y * 0.9, *r, Some(d), 0.8)));
                }
            }
            Form::Rubble { at, .. } => {
                out.push((a.t, Beat::Gather(act)));
                for (k, p) in at.iter().enumerate() {
                    out.push((t + 0.45 * k as f32 / at.len() as f32, hit(*p, 1.1, None, 0.9)));
                }
            }
            Form::Wire { pegs, ring } => {
                out.push((t, Beat::Tie(pegs.clone(), *ring)));
                for p in pegs {
                    out.push((t, hit(*p, 0.6, None, 0.6)));
                }
            }
            Form::Spill { path, r, nest } => {
                for (k, p) in path.iter().enumerate() {
                    let d = (k > 0).then(|| flat(*p - path[k - 1]).normalize_or(Vec3::X));
                    out.push((t + 0.05 * k as f32, hit(*p, *r, d, 0.6)));
                }
                if let Some(n) = nest {
                    out.push((t + 0.05 * path.len() as f32 + 0.35, Beat::Loom(*n)));
                }
            }
            Form::Dive { to, high, dur } => {
                out.push((a.t, Beat::Leap { to: *to, high: *high, dur: *dur }));
                out.push((t, hit(*to, 2.4, None, 1.2)));
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}
