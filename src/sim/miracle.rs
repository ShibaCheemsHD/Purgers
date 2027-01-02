//! I miracoli: come si lanciano, che forma prendono, che cosa fanno. A schermo li mette `view/miracle.rs`; quali sono e
//! quanto costano sta in `deck.rs`.
//!
//! Q apre l'aureola attorno al mirino e si resta lì finché non si lancia o non si esce: rotella o 1-4 scelgono, il
//! clic lancia. Niente tempismo. `plan` calcola la forma senza toccare niente, quindi vale anche da anteprima.
use super::deck::{Deck, Make, SEATS, Wonder};
use super::crows::Crow;
use super::locusts::{EATEN, Locust};
use super::plus::Gifts;
use super::flayed::{Bit, flat};
use super::voxel::{Grid, hash3, mat};
use super::{Body, DT, Ev, Group, Input, Out, Rng, Shot, Snd, Target, Way, World, model};
use super::{G_BODY, G_DEBRIS, G_STATIC, groups};
use bevy::math::{IVec3, Vec3, vec3};
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::{FRAC_PI_4, PI, TAU};
use std::sync::OnceLock;

/// Fin dove arriva un miracolo.
pub const RANGE: f32 = 45.0;
/// Dal tasto al primo colpo di un attacco: il lampo che corre dall'aureola al bersaglio.
pub const SNAP: f32 = 0.12;
/// La Grazia: ciò che i miracoli consumano. Torna piano da sola, e in fretta uccidendo con le armi.
pub const GRACE: f32 = 100.0;
const TRICKLE: f32 = 0.5;
/// Quanta ne dà un nemico, se un'arma lo ha toccato da poco.
pub const ALMS: [f32; 3] = [4.0, 1.0, 15.0];
const RECENT: u32 = 120;
/// Secondi che dura un filo teso, e passo di una colata.
const TAUT: f32 = 8.0;
const FLOW: f32 = 0.75;
/// Secondi che durano la scia di uno Slancio, un Muro, un Cerchio e uno Scudo.
const WAKE: f32 = 4.5;
pub const STAND: f32 = 13.0;
const HAVEN: f32 = 7.0;
const PARRY: f32 = 5.0;
/// Vita al secondo che rende un Cerchio, anche mentre si viene colpiti.
const HEAL: f32 = 16.0;
/// Quanto fa male toccare un Muro, un Cerchio o una scia rispetto a un attacco, e ogni quanti secondi. Sotto `SOFT`
/// fuoco e acido scottano soltanto. Con numeri più alti una difesa uccideva più di un attacco (`misura_difese`).
const GRAZE: (f32, f32) = (0.19, 3.0);
const SOFT: f32 = 0.45;
/// I trasformati. Per quanto restano accesi Colonna e Raggio, e a che punto del loro fuoco si fermano.
const LIT: (f32, f32, f32) = (10.0, 5.0, 0.22);
/// La Colonna è un tornado: quanto corre, da quanto lontano sente un nemico, fin dove oltre il bordo tira dentro.
const STRIDE: f32 = 4.2;
const SCENT: f32 = 45.0;
const INHALE: f32 = 5.0;
/// Il Raggio: quanto gira al secondo, e quanti metri arriva lontano.
const HEAVY: f32 = 0.7;
const REACH: usize = 46;
/// Le Macerie trasformate: quante ne strappa, e a che altezza si fondono.
pub const BALL: usize = 14;
const CLOT: f32 = 4.6;
/// Ogni quanti secondi chi resta acceso colpisce di nuovo.
const AGAIN: f32 = 0.35;
/// La Colata torna: quante volte, ogni quanti secondi.
const TIDE: (usize, f32) = (4, 3.4);
/// Slancio: quanti in regalo, e secondi per usarli. Caduta: quanti salti in più.
const FREE: (u8, f32) = (2, 5.0);
const FALLS: u8 = 2;
/// La crosta dell'Indulgenza, al massimo.
const CRUST: f32 = 100.0;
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
/// Un miracolo forte fa a pezzi chi uccide, uno leggero lo lascia intero.
pub(super) fn way(force: f32) -> Way {
    if force > 3.0 { Way::Burst } else { Way::Pierce }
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
    /// Per quanto si vede addosso a chi ne è stato preso.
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
        let s = |radius, wide, power, force, pierce, crack, heat| Shot {
            way: way(force),
            radius,
            wide,
            power,
            force,
            pierce,
            crack,
            heat,
        };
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

/// Le forme già pronte: ognuna è un miracolo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Piece {
    Pillar,
    Ray,
    Rubble,
    Wire,
    Spill,
    Wall,
    Circle,
    Shield,
    Dive,
    Rush,
    Swap,
}
impl Piece {
    /// Parte su chi è nel mirino, e ha bisogno di vederlo; le altre partono anche guardando il cielo.
    pub fn strikes(self) -> bool {
        matches!(self, Piece::Pillar | Piece::Ray | Piece::Rubble | Piece::Wire | Piece::Spill)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Plague {
    Locusts,
    Tares,
    Stigmata,
    Crows,
    Blood,
}
impl Plague {
    pub const ALL: [Plague; 5] = [
        Plague::Locusts,
        Plague::Tares,
        Plague::Stigmata,
        Plague::Crows,
        Plague::Blood,
    ];
    /// Quanto è largo il punto che infetta.
    pub fn wide(self) -> f32 {
        match self {
            Plague::Locusts => 2.5,
            Plague::Crows => 4.0,
            Plague::Tares => 5.0,
            Plague::Blood => 6.0,
            Plague::Stigmata => 7.0,
        }
    }
}

/// L'aureola: porta i quattro miracoli, e li lancia.
#[derive(Clone)]
pub struct Halo {
    pub deck: Deck,
    /// Quanta Grazia resta, da 0 a `GRACE`.
    pub grace: f32,
    /// Secondi che mancano a ogni miracolo.
    pub wait: [f32; SEATS],
    /// Un quinto in prestito, da lanciare una volta sola senza Grazia; `guest` resta l'ultimo prestato.
    pub guest: Wonder,
    pub loan: bool,
    /// Secondi da quando si è entrati nel lancio.
    pub open: Option<f32>,
    /// Quale si sta per lanciare: resta quello dell'ultima volta.
    pub pick: usize,
    /// L'ultimo lancio: quale posto, da quanto.
    pub last: Option<(usize, f32)>,
    /// I miracoli trasformati, e la scelta in attesa: vedi `plus.rs`.
    pub gifts: Gifts,
    /// Secondi che restano al Raggio trasformato: finché esce dalle mani, le mani sono sue.
    pub beam: f32,
    /// Dove batte il mirino, molto lontano, se lo si sa.
    aim: Option<Vec3>,
    /// Lo Slancio trasformato: quanti ne restano senza pagare, e per quanti secondi.
    pub free: (u8, f32),
    /// La Caduta trasformata: quante volte si risale ancora.
    pub falls: u8,
    /// I resti che Lazzaro ha raccolto finora: gli `id` dei pezzi.
    pub heap: Vec<u32>,
    /// I due clic al passo prima.
    keys: [bool; 2],
    /// Il clic che ha lanciato non deve anche sparare: vale finché non si lascia.
    mute: bool,
}
impl Default for Halo {
    fn default() -> Halo {
        let (wait, keys) = ([0.0; SEATS], [false; 2]);
        Halo { deck: Deck::default(), grace: GRACE, wait, guest: Wonder::Hand, loan: false, open: None, pick: 0, last: None, gifts: Gifts::default(), beam: 0.0, aim: None, free: (0, 0.0), falls: 0, heap: vec![], keys, mute: false }
    }
}
impl Halo {
    /// Carico, e con abbastanza Grazia.
    pub fn ready(&self, k: usize) -> bool {
        if k == SEATS { self.loan } else { self.gratis(k) || self.wait[k] <= 0.0 && self.grace >= self.cost(k) }
    }
    /// Uno degli Slanci in regalo.
    fn gratis(&self, k: usize) -> bool {
        k < SEATS && self.free.0 > 0 && self.at(k) == Wonder::Rush
    }
    /// Quanti se ne possono scegliere adesso.
    pub fn seats(&self) -> usize {
        SEATS + self.loan as usize
    }
    /// Il miracolo del posto `k`: dopo i quattro del mazzo viene quello in prestito.
    pub fn at(&self, k: usize) -> Wonder {
        self.deck.0.get(k).copied().unwrap_or(self.guest)
    }
    /// Secondi che mancano al posto `k`.
    pub fn left(&self, k: usize) -> f32 {
        if self.gratis(k) { 0.0 } else { self.wait.get(k).copied().unwrap_or(0.0) }
    }
    /// Grazia che consuma il posto `k`, e secondi per riaverlo.
    pub fn cost(&self, k: usize) -> f32 {
        if k == SEATS || self.gratis(k) { 0.0 } else { self.at(k).card().cost }
    }
    pub fn rest(&self, k: usize) -> f32 {
        self.at(k).card().wait
    }
    /// Il miracolo che partirebbe adesso.
    pub fn chosen(&self) -> Wonder {
        self.at(self.pick)
    }
    fn pay(&mut self, k: usize) {
        self.last = Some((k, 0.0));
        if k == SEATS {
            (self.loan, self.pick) = (false, 0);
            return self.shut();
        }
        if self.gratis(k) {
            self.free.0 -= 1;
            if self.free.0 == 0 {
                self.shut();
            }
            return;
        }
        self.wait[k] = self.rest(k);
        self.grace -= self.cost(k);
        let w = self.at(k);
        if w == Wonder::Rush && self.blest(w) {
            self.free = FREE;
        } else if !w.stays() {
            self.shut();
        }
    }
    /// Si esce dal lancio; i clic ancora giù non passano all'arma.
    pub fn shut(&mut self) {
        (self.open, self.mute) = (None, true);
    }
    /// I clic sono dell'aureola: è aperta, o quello che l'ha chiusa è ancora giù.
    pub fn busy(&self) -> bool {
        self.open.is_some() || self.mute || self.beam > 0.0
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
        r: f32,
    },
    /// Picchetti legati uno all'altro.
    Wire {
        a: Vec3,
        b: Vec3,
    },
    Spill {
        path: Vec<Vec3>,
        r: f32,
        nest: Option<Vec3>,
    },
    /// Da dove si cade e dove.
    Dive {
        from: Vec3,
        to: Vec3,
        r: f32,
    },
    /// Lastre in piedi: dove, e verso dove guardano.
    Wall {
        slabs: Vec<(Vec3, f32)>,
    },
    Circle {
        at: Vec3,
        r: f32,
    },
    Shield,
    Rush {
        from: Vec3,
        to: Vec3,
        dur: f32,
        r: f32,
    },
    /// Da dove si sparisce e dove si compare.
    Swap {
        from: Vec3,
        to: Vec3,
        r: f32,
    },
    /// Una Piaga su chi sta attorno a un punto.
    Curse {
        at: Vec3,
        r: f32,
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
    /// La gola o il portale più vicino a un punto.
    pub lure: &'a dyn Fn(Vec3) -> Option<Vec3>,
    /// Fin dove si arriva correndo dritti da un punto a un altro, prima di sbattere.
    pub clear: &'a dyn Fn(Vec3, Vec3) -> Vec3,
    /// Dove si finisce in piedi volendo andare in un punto.
    pub stand: &'a dyn Fn(Vec3) -> Vec3,
}

fn around(a: f32) -> Vec3 {
    vec3(a.cos(), 0.0, a.sin())
}
/// Secondi che si resta in cielo al massimo, quanto lontano si può cadere, quanto si sale, quanto dura la salita e la picchiata.
pub const PERCH: f32 = 5.0;
pub const DROP: f32 = 20.0;
const HIGH: f32 = 11.0;
/// Prima di staccarsi si carica sulle gambe; `RISE` conta anche questo.
pub const LOAD: f32 = 0.16;
pub const RISE: f32 = 0.70;
/// Scelto il punto si raccoglie in aria, poi cade; `PLUNGE` conta tutti e due.
pub const WIND: f32 = 0.20;
pub const PLUNGE: f32 = 0.62;
/// Quanto è lungo il fronte di un Muro, a che distanza al massimo si piazza e quanto vicino.
const FRONT: f32 = 1.5;
const LAY: (f32, f32) = (2.6, 14.0);

/// Quanto ci mettono le Locuste ad arrivare sul bersaglio.
pub const SWARM: f32 = 0.70;

/// La forma di un miracolo coi suoi tempi. `me` è dove sta chi lancia, `nail` il punto nel mirino.
/// `plus`: il miracolo è trasformato.
pub fn plan(make: Make, plus: bool, me: Vec3, nail: Vec3, w: &Site) -> Vec<Act> {
    let fwd = flat(nail - me).normalize_or(Vec3::NEG_Z);
    let side = fwd.cross(Vec3::Y);
    let one = |form, hit| vec![Act { form, t: 0.0, hit }];
    let piece = match make {
        Make::Cast(p, _) => p,
        // le Locuste devono correre fin lì
        Make::Curse(p) => return one(Form::Curse { at: nail, r: p.wide() }, if p == Plague::Locusts { SWARM } else { 0.25 }),
        _ => return vec![],
    };
    match piece {
        Piece::Pillar => one(Form::Pillar { at: nail, r: if plus { 2.6 } else { 1.9 } }, 0.38),
        Piece::Ray => {
            let from = me + Vec3::Y * 1.25;
            // punta al bersaglio, ma va avanti ben oltre
            let d = (nail + Vec3::Y * 0.8 - from).normalize_or(fwd);
            let d = vec3(d.x, d.y.clamp(-0.5, 0.75), d.z).normalize();
            one(Form::Ray { from: from + d * 1.3, to: from + d * 19.3, r: 1.0 }, 0.25)
        }
        Piece::Rubble => {
            if plus {
                // si raccolgono davanti a chi le chiama, e i punti sono la strada che farà la palla
                let mid = (w.ground)(me + fwd * 6.0);
                let at = (0..BALL).map(|k| (w.ground)(mid + fwd * 3.0 * k as f32));
                return one(Form::Rubble { mid, at: at.collect(), r: 1.5 }, 1.15);
            }
            let at = (0..9).map(|k| {
                let r = 2.6 * ((k as f32 + 0.5) / 9.0).sqrt();
                (w.ground)(nail + around(k as f32 * 2.4) * r)
            });
            one(Form::Rubble { mid: nail, at: at.collect(), r: 1.1 }, 1.15)
        }
        Piece::Wire if plus => {
            // una gabbia di sei lati
            let on = |k: usize| (w.ground)(nail + around(k as f32 * TAU / 6.0 + fwd.z.atan2(fwd.x)) * 4.2);
            (0..6).map(|k| Act { form: Form::Wire { a: on(k), b: on(k + 1) }, t: 0.05 * k as f32, hit: 0.30 }).collect()
        }
        Piece::Wire => {
            let [a, b] = [1.0, -1.0].map(|s| (w.ground)(nail + side * 3.4 * s));
            one(Form::Wire { a, b }, 0.30)
        }
        Piece::Spill => {
            // parte davanti a chi lancia, così la fila di geyser gli corre via da sotto gli occhi e passa per il mirino
            let back = (flat(nail - me).length() - 2.8).clamp(0.0, 6.0);
            let (path, nest) = trail((w.ground)(nail - fwd * back), fwd, w);
            // trasformata è una marea: la stessa strada, più volte
            let (many, each, r) = if plus { (TIDE.0, TIDE.1, 1.6) } else { (1, 0.0, 1.25) };
            (0..many).map(|k| Act { form: Form::Spill { path: path.clone(), r, nest }, t: each * k as f32, hit: 0.05 }).collect()
        }
        // dritto, di traverso a chi guarda
        Piece::Wall => {
            let far = flat(nail - me).length().clamp(LAY.0, LAY.1);
            let (mid, a) = (me + fwd * far, fwd.z.atan2(fwd.x));
            let slabs = (-1..=1).map(|k| ((w.ground)(mid + side * k as f32 * FRONT), a));
            one(Form::Wall { slabs: slabs.collect() }, 0.10)
        }
        Piece::Circle => one(Form::Circle { at: (w.ground)(me), r: 6.0 }, 0.10),
        Piece::Shield => one(Form::Shield, 0.05),
        Piece::Rush => {
            let to = (w.ground)((w.clear)(me, (w.ground)(me + fwd * 11.0)));
            let dur = (me.distance(to) / 30.0).max(0.12);
            one(Form::Rush { from: me, to, dur, r: 1.4 }, 0.0)
        }
        Piece::Swap => one(Form::Swap { from: me, to: (w.stand)(nail), r: 2.0 }, 0.08),
        Piece::Dive => one(Form::Dive { from: me, to: nail, r: 2.4 }, PLUNGE),
    }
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
    Leap { to: Vec3, dur: f32 },
    Tie(Vec3, Vec3),
    Gather(usize),
    Wake(Vec3, Vec3),
    Swap(Vec3),
    Curse(Vec3, f32),
    Raise(Vec<(Vec3, f32)>),
    Ward(Piece, Vec3, f32),
    Throat(Vec3),
}

/// Un miracolo in corso.
pub struct Cast {
    pub who: usize,
    pub make: Make,
    /// Il punto che era nel mirino, e il nemico che c'era.
    pub nail: Vec3,
    pub stuck: Option<u32>,
    /// Negativo mentre il lampo corre dall'aureola al bersaglio.
    pub t: f32,
    /// È trasformato. Quanto è rimasto acceso, se è uno che resta; e quanto è largo rispetto al solito.
    pub plus: bool,
    lit: f32,
    big: f32,
    pub acts: Vec<Act>,
    beats: Vec<(f32, Beat)>,
    /// Chi ha già preso ogni attacco: nemici e strutture una volta sola.
    seen: BTreeSet<(usize, u32)>,
    blocks: u32,
    /// Macerie in volo: quale pezzo, di che attacco e per quale punto, quando cade.
    flock: Vec<(u32, usize, usize, f32)>,
}
impl Cast {
    pub(super) fn new(who: usize, make: Make, nail: Vec3, stuck: Option<u32>, t: f32, plus: bool) -> Cast {
        let (acts, beats, flock) = (vec![], vec![], vec![]);
        Cast { who, make, nail, stuck, t, plus, lit: 0.0, big: 1.0, acts, beats, seen: BTreeSet::new(), blocks: 0, flock }
    }
    /// La materia di cui è fatto; una Piaga non ne ha.
    pub fn el(&self) -> Option<Element> {
        match self.make {
            Make::Cast(_, el) => Some(el),
            _ => None,
        }
    }
    /// Secondi che resta acceso, se trasformato è uno di quelli che restano.
    /// Da quanto è acceso e per quanto lo resta, se è trasformato e di quelli che restano.
    pub fn burning(&self) -> Option<(f32, f32)> {
        self.lasts().map(|s| (self.lit, s))
    }
    fn lasts(&self) -> Option<f32> {
        match self.make {
            Make::Cast(Piece::Pillar, _) if self.plus => Some(LIT.0),
            Make::Cast(Piece::Ray, _) if self.plus => Some(LIT.1),
            _ => None,
        }
    }
    /// Secondi dopo cui a schermo non resta più niente.
    fn end(&self) -> f32 {
        self.acts.iter().map(|a| a.t + a.hit + 1.3).fold(0.6, f32::max)
    }
}

/// Cosa c'è lungo una linea che tocca chi la attraversa.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Line {
    Wire,
    /// La scia di uno Slancio.
    Wake,
    /// Un Muro: la struttura che la regge.
    Wall(u32),
}
/// Un filo teso, una scia, una lastra di Muro.
pub struct Wire {
    pub what: Line,
    pub a: Vec3,
    pub b: Vec3,
    pub el: Element,
    /// Secondi che gli restano.
    pub left: f32,
    power: f32,
    /// Un Muro trasformato: da che parte si abbatte quando finisce.
    lean: Option<Vec3>,
    /// Chi l'ha attraversato, e per quanto non lo riprende.
    seen: BTreeMap<u32, f32>,
}
impl Wire {
    /// Quanto di un Muro è ancora sotto terra mentre sale, da 1 a 0: solo per gli occhi, i colpi li ferma da subito.
    pub fn sunk(&self) -> f32 {
        // quello di Roccia dura di più: vedi `raise`
        let all = STAND * if self.el == Element::Rock { 1.6 } else { 1.0 };
        let t = (all - self.left) / 0.30;
        if !matches!(self.what, Line::Wall(_)) || t >= 1.0 {
            return 0.0;
        }
        // schizza su oltre misura e ricade al suo posto
        let k = (t / 0.45).min(1.0);
        1.0 - k * (2.0 - k) - 0.17 * (((t - 0.30) / 0.70).max(0.0) * PI).sin()
    }
}
/// Una difesa attorno a chi gioca: il Cerchio resta dove nasce, lo Scudo gli va dietro.
pub struct Ward {
    pub what: Piece,
    pub at: Vec3,
    pub r: f32,
    pub el: Element,
    pub left: f32,
    pub who: usize,
    /// È trasformato: il Cerchio segue chi l'ha aperto, lo Scudo tiene da parte i colpi e alla fine li rende.
    pub plus: bool,
    pub store: f32,
    seen: BTreeMap<u32, f32>,
}
impl Ward {
    /// Quanto dura in tutto.
    pub fn span(&self) -> f32 {
        if self.what == Piece::Circle { HAVEN } else { PARRY }
    }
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
    pub(super) by: usize,
    /// Vita al passo prima e ultimo posto visto, per le Stigmate.
    pool: f32,
    pub at: Vec3,
}
/// Un movimento che porta chi gioca: finché c'è, non comanda lui le gambe.
#[derive(Clone, Copy)]
pub enum Leap {
    /// Dritto fino a un punto, appena staccato da terra: lo Slancio.
    Dash { from: Vec3, to: Vec3, dur: f32, t: f32 },
    /// La Caduta, prima parte: si sale e si resta su finché non si sceglie dove cadere.
    Perch { from: Vec3, t: f32 },
    /// Seconda parte: giù di colpo.
    Plunge { from: Vec3, to: Vec3, t: f32 },
    /// Sul Carro di fuoco: dove sono i piedi lo dice lui, a ogni passo.
    Ride { seat: Vec3 },
}
impl Leap {
    /// Dove si è dopo un passo, e se è finito. Dal cielo si scende solo scegliendo: vedi `World::aloft`.
    pub(super) fn step(&mut self) -> (Vec3, bool) {
        match self {
            Leap::Dash { from, to, dur, t } => {
                *t += DT;
                let k = (*t / *dur).min(1.0);
                (from.lerp(*to, k) + Vec3::Y * 0.25 * (k * PI).sin(), k >= 1.0)
            }
            Leap::Perch { from, t } => {
                *t += DT;
                let k = ((*t - LOAD) / (RISE - LOAD)).clamp(0.0, 1.0);
                // su di slancio, poi ondeggia appena sulle ali
                let up = 1.0 - (1.0 - k).powi(3);
                let sway = 0.18 * ((*t - RISE).max(0.0) * 2.4).sin();
                (*from + Vec3::Y * (HIGH * up + sway), false)
            }
            Leap::Plunge { from, to, t } => {
                *t += DT;
                let k = ((*t - WIND) / (PLUNGE - WIND)).clamp(0.0, 1.0);
                // sale di un soffio mentre si raccoglie, e da lì viene giù
                let top = *from + Vec3::Y * 0.7 * (*t / WIND).min(1.0).sqrt();
                (top.lerp(*to, k * k), *t >= PLUNGE)
            }
            Leap::Ride { seat } => (*seat, false),
        }
    }
    /// Secondi che restano in cielo, se si sta scegliendo dove cadere.
    pub fn aloft(&self) -> Option<f32> {
        match self {
            Leap::Perch { t, .. } => Some(RISE + PERCH - t),
            _ => None,
        }
    }
}

/// Cosa far vedere di un miracolo, oltre a ciò che si legge dal mondo.
#[derive(Clone, Copy, Debug)]
pub enum Sign {
    /// L'aureola si chiude e il miracolo parte.
    Cast {
        player: usize,
    },
    /// Uno Scudo restituisce un colpo.
    Parry {
        a: Vec3,
        b: Vec3,
        el: Element,
    },
    Hit {
        at: Vec3,
        r: f32,
        el: Element,
        first: bool,
    },
    /// Una Piaga scende su un punto.
    Curse {
        at: Vec3,
        r: f32,
        what: Plague,
    },
    Plague {
        a: Vec3,
        b: Vec3,
        what: Plague,
    },
    /// Miracolo ancora scarico, o Grazia che non basta.
    Empty(usize),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Who {
    Flayed(usize),
    Flea(usize),
    Otre(usize),
    Kite(usize),
    Wheel(usize),
    Bellows(usize),
    Hoarder(usize),
    /// Il soldato di Lazzaro: i nemici lo attaccano, i miracoli non lo vedono.
    Soldier(usize),
}
#[derive(Clone, Copy, Debug)]
pub struct Foe {
    pub id: u32,
    pub(super) who: Who,
    pub at: Vec3,
    pub r: f32,
}

/// Tutto ciò che i miracoli tengono nel mondo.
#[derive(Default)]
pub struct Miracles {
    pub casts: Vec<Cast>,
    pub wires: Vec<Wire>,
    pub wards: Vec<Ward>,
    pub marks: BTreeMap<u32, Mark>,
    pub crows: Vec<Crow>,
    pub locusts: Vec<Locust>,
    relics: Vec<u32>,
    /// Botte di uno scoppio che stanno per arrivare: chi, quanta vita, da che parte, con che forza.
    blows: std::collections::VecDeque<(u32, f32, Vec3, f32)>,
    /// Quando un'arma ha toccato l'ultima volta ogni nemico.
    armed: BTreeMap<u32, u32>,
}

/// Quante botte arrivano in un passo: uno scoppio in mezzo a un branco ne uccide venti, e ognuno va aperto in pezzi.
const BLOWS: usize = 5;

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

/// Un pezzo di Muro: schegge di roccia spaccate di sbieco che si aprono a ventaglio, con un piede sotto terra. Fino a
/// mezza altezza si toccano, sopra restano le punte: ci si spara in mezzo. Di Roccia è più alto.
pub fn slab(m: u8, tall: bool, k: usize) -> Grid {
    static ALL: OnceLock<[[Grid; 3]; 3]> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        [(mat::ROCK, 1.42f32, 0.24f32), (mat::ROCK, 2.20, 0.32), (mat::SALT, 1.42, 0.24)].map(|(m, high, deep)| {
            [0, 1, 2].map(|k| {
                let h = |i: i32, s: u32| hash3(IVec3::new(i, k, m as i32), s);
                // tre lastroni grandi, poi le schegge basse che spuntano davanti e dietro
                let shard = |i: i32, p: Vec3| {
                    let big = i < 3;
                    let w = if i % 2 == 0 { 1.0 } else { -1.0 };
                    let (x, z) = if big { (-0.50 + 0.50 * i as f32, 0.0) } else { (-0.60 + 0.30 * (i - 3) as f32, w * (deep + 0.10)) };
                    let tall = if big { [0.92, 1.30, 1.06][((i + k) % 3) as usize] } else { 0.36 + 0.34 * h(i, 1) };
                    let top = high * tall;
                    // quanto pende per ogni metro: a ventaglio, i piccoli in fuori
                    let lean = if big { x * 0.50 + (h(i, 2) - 0.5) * 0.34 } else { (h(i, 2) - 0.5) * 0.9 };
                    let out = if big { (h(i, 3) - 0.5) * 0.34 } else { w * (0.35 + 0.35 * h(i, 3)) };
                    let up = (p.y / top).clamp(0.0, 1.2);
                    let q = vec3(p.x - x - lean * p.y.max(0.0), p.y, p.z - z - out * p.y.max(0.0));
                    // strati che sporgono e rientrano
                    let bed = ((p.y + q.x * (h(i, 6) - 0.5) * 1.6) / 0.27).floor() as i32;
                    let r = if big { 0.43 } else { 0.24 } * (1.0 - 0.30 * up) + 0.075 * (h(i * 13 + bed, 7) - 0.5);
                    let turn = h(i, 5) * TAU;
                    let mut d = (0..6)
                        .map(|f| {
                            let n = around(turn + f as f32 * TAU / 6.0 + 0.5 * h(i * 7 + f, 8));
                            q.x * n.x + q.z * 1.25 * n.z - r * (0.74 + 0.34 * h(i * 7 + f, 9))
                        })
                        .fold(-9.0, f32::max);
                    // la punta: un taglio ripido e uno più corto dall'altra parte
                    let c = around(if big { (if x > 0.0 { PI } else { 0.0 }) + (h(i, 10) - 0.5) * 1.6 } else { h(i, 10) * TAU });
                    let slope = q.x * c.x + q.z * c.z;
                    d = d.max((p.y - top) * 0.45 + (slope + r * 0.55) * 0.89);
                    d.max((p.y - top) * 0.60 - (slope + r * 0.95) * 0.80)
                };
                Grid::sculpt(vec3(-1.40, -0.6, -1.15), vec3(1.40, high * 1.45, 1.15), 0.08, |p| {
                    let d = (0..8).map(|i| shard(i, p)).fold(9.0, f32::min).max(-p.y - 0.5);
                    // crepe ancora roventi, dal piede fin quasi alle punte
                    let way = 1.6 * (p.y * 3.4 + k as f32).sin() + 0.8 * (p.y * 8.3).sin();
                    let crack = (p.x * 5.6 + p.z * 2.6 + way + 1.9 * k as f32).sin().abs() < 0.17;
                    let hot = m == mat::ROCK && crack && p.y < high * (0.45 + 0.35 * (p.x * 3.1).sin());
                    (if d >= 0.0 { 0 } else if hot { mat::FIRE } else { m }, d * 0.8)
                })
                .stamp()
            })
        })
    });
    all[if m == mat::SALT { 2 } else { tall as usize }][k % 3].clone()
}

/// Prepara lastroni e punte prima del primo miracolo.
pub(super) fn warm() {
    std::thread::scope(|s| {
        s.spawn(super::plus::warm);
        s.spawn(|| _ = super::avalanche::grids());
        s.spawn(|| slab(mat::SALT, false, 0));
        s.spawn(|| relic(mat::SALT, 0));
    });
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
        let otri = self.otri.iter().enumerate().filter(|o| o.1.alive);
        let otri = otri.map(|(i, o)| Foe { id: o.id, who: Who::Otre(i), at: o.center(), r: o.girth() });
        let kites = self.kites.iter().enumerate().filter(|k| k.1.alive);
        let kites = kites.map(|(i, k)| Foe { id: k.id, who: Who::Kite(i), at: k.center(), r: 1.2 });
        let wheels = self.wheels.iter().enumerate().filter(|w| w.1.end.is_none());
        let wheels = wheels.map(|(i, w)| {
            let (at, r) = w.target();
            Foe { id: w.id, who: Who::Wheel(i), at, r }
        });
        let bellows = self.bellows.iter().enumerate().filter(|w| w.1.act != super::bellows::Act::Dying);
        let bellows = bellows.map(|(i, w)| {
            let (at, r) = w.target();
            Foe { id: w.id, who: Who::Bellows(i), at, r }
        });
        pack.chain(fleas).chain(otri).chain(kites).chain(wheels).chain(bellows).chain(hoard).collect()
    }
    pub(super) fn foe(&self, id: u32) -> Option<Foe> {
        self.foes().into_iter().find(|f| f.id == id)
    }

    /// Toglie vita: 1 è quanto basta a uno scorticato intero.
    pub(super) fn harm(&mut self, foe: Foe, by: f32, dir: Vec3, force: f32, out: &mut Out) {
        let r = &mut self.rng;
        match foe.who {
            Who::Flayed(i) => self.pack[i].smite(by, dir, force, r, out),
            Who::Flea(i) if force > 3.0 => self.fleas[i].pulp(dir, force, r, out),
            Who::Flea(i) => self.fleas[i].die(dir, force.max(2.0), r, out),
            Who::Otre(i) => self.otri[i].smite(by * 3.0, dir, force, r, out),
            Who::Kite(i) => self.kites[i].smite(by * 0.8, dir, force, r, out),
            Who::Wheel(i) => self.wheels[i].smite(by, dir, r, out),
            Who::Bellows(i) => self.bellows[i].smite(by, dir, out),
            Who::Hoarder(i) => self.hoard[i].smite(by * 0.3, dir, force, r, out),
            Who::Soldier(_) => {}
        }
    }
    /// Ammazza adesso chi sta entro `r` metri: serve a scene e prove che cominciano a cose fatte.
    pub fn cull(&mut self, at: Vec3, r: f32) {
        let mut out = Out::default();
        for f in self.foes().into_iter().filter(|f| f.at.distance(at) < r) {
            self.harm(f, 3.0, flat(f.at - at).normalize_or(Vec3::X), 2.0, &mut out);
        }
        self.queue.extend(out.groups);
        self.ev.append(&mut out.ev);
    }
    /// Un miracolo pieno su uno solo, per le scene.
    pub fn strike_down(&mut self, foe: Foe) {
        let mut out = Out::default();
        self.harm(foe, 3.0, Vec3::NEG_Y, 4.0, &mut out);
        self.queue.extend(out.groups);
        self.ev.append(&mut out.ev);
    }
    pub(super) fn fling(&mut self, foe: Foe, v: Vec3, out: &mut Out) {
        let r = &mut self.rng;
        match foe.who {
            Who::Flayed(i) if v.y > 2.0 && self.pack[i].still <= 0.0 => self.pack[i].toss(v, r, out),
            Who::Flayed(i) => self.pack[i].shove(v),
            Who::Flea(i) if !self.fleas[i].held() && self.fleas[i].still <= 0.0 => self.fleas[i].toss(v, r),
            Who::Flea(_) => {}
            Who::Otre(i) => self.otri[i].vel += v,
            Who::Kite(i) => self.kites[i].vel += v * 0.6,
            // pesa troppo
            Who::Wheel(_) | Who::Bellows(_) => {}
            Who::Hoarder(i) => self.hoard[i].shove(v * 0.6),
            Who::Soldier(_) => {}
        }
    }
    pub(super) fn ignite(&mut self, foe: Foe, out: &mut Out) {
        match foe.who {
            Who::Flayed(i) => self.pack[i].light(),
            Who::Flea(i) => self.fleas[i].ignite(out),
            // il fuoco e il sale lo fanno scoppiare subito: è solo pelle
            Who::Otre(i) => self.otri[i].die(Vec3::Y, 2.0, &mut self.rng, out),
            Who::Kite(i) => self.kites[i].ignite(out),
            Who::Wheel(_) | Who::Bellows(_) => {}
            Who::Hoarder(i) => self.hoard[i].light(),
            Who::Soldier(_) => return,
        }
        self.miracles.marks.entry(foe.id).or_default().burn = 2.2;
    }
    pub(super) fn salt(&mut self, foe: Foe, secs: f32) {
        match foe.who {
            Who::Flayed(i) => self.pack[i].petrify(secs),
            Who::Flea(i) => self.fleas[i].petrify(secs),
            Who::Otre(i) => self.otri[i].pool = 0.01,
            Who::Kite(i) => {
                let mut out = Out::default();
                self.kites[i].petrify(secs, &mut out);
                self.queue.extend(out.groups);
                self.ev.append(&mut out.ev);
            }
            // si pianta un istante, e il sale le spacca un tendine
            Who::Wheel(i) => {
                let mut out = Out::default();
                self.wheels[i].speed *= 0.4;
                self.wheels[i].smite(0.5, Vec3::Y, &mut self.rng, &mut out);
                self.queue.extend(out.groups);
                self.ev.append(&mut out.ev);
            }
            Who::Bellows(i) => {
                let mut out = Out::default();
                self.bellows[i].speed *= 0.3;
                self.bellows[i].smite(0.5, Vec3::Y, &mut out);
                self.ev.append(&mut out.ev);
            }
            Who::Hoarder(i) => self.hoard[i].petrify(secs),
            Who::Soldier(_) => return,
        }
        let m = self.miracles.marks.entry(foe.id).or_default();
        (m.state, m.burn) = (Some((Element::Salt, secs)), 0.0);
    }
    pub(super) fn sign(&self, s: Sign, out: &mut Out) {
        out.ev.push(Ev::Miracle(s));
    }

    // ------------------------------------------------------------- l'aureola

    /// L'aureola di chi gioca. Restituisce i comandi senza quelli che si è presa lei.
    pub(super) fn halo(&mut self, i: usize, inp: &Input, out: &mut Out) -> Input {
        let mut inp = *inp;
        let leaping = self.players[i].leap.is_some();
        let h = &mut self.players[i].halo;
        h.grace = (h.grace + TRICKLE * DT).min(GRACE);
        h.free.1 -= DT;
        if h.free.1 <= 0.0 {
            h.free.0 = 0;
        }
        h.wait.iter_mut().for_each(|w| *w = (*w - DT).max(0.0));
        h.beam = (h.beam - DT).max(0.0);
        h.aim = (inp.ray_d.length_squared() > 0.5).then(|| inp.ray_o + inp.ray_d * 40.0);
        if let Some(l) = &mut h.last {
            // col Raggio trasformato il gesto resta a braccia tese finché esce
            l.1 += if h.beam > 0.0 && l.1 > 0.46 { 0.0 } else { DT };
        }
        inp.halo &= h.beam <= 0.0;
        let was = std::mem::replace(&mut h.keys, [inp.fire, inp.right]);
        let [mut fire, right] = [inp.fire && !was[0], inp.right && !was[1]];
        if h.open.is_some() {
            fire = self.dazed(i, fire);
        }
        let h = &mut self.players[i].halo;
        h.mute &= inp.fire || inp.right;
        if let Some(t) = &mut h.open {
            *t += DT;
            if inp.digit > 0 {
                h.pick = (inp.digit as usize - 1).min(h.seats() - 1);
            }
            h.pick = (h.pick as i32 + inp.turn as i32).rem_euclid(h.seats() as i32) as usize;
            // fra uno Slancio in regalo e l'altro si resta nel lancio
            let chain = h.free.0 > 0;
            if inp.halo || right || leaping && !chain {
                h.shut();
            } else if fire && !leaping {
                self.launch(i, self.players[i].halo.pick, &inp, out);
            }
        } else if inp.halo && !leaping {
            h.open = Some(0.0);
        }
        let h = &mut self.players[i].halo;
        if h.open.is_some() && h.chosen().card().make == Make::Lazarus {
            self.glean(i, inp.ray_o, inp.ray_d);
        } else {
            h.heap.clear();
        }
        let both = [self.aloft(i, fire, &inp, out), self.players[i].halo.busy()];
        if both.contains(&true) {
            // gambe e ali restano di chi gioca: solo l'arma tace
            (inp.fire, inp.aim, inp.heavy) = (false, false, false);
        }
        inp
    }
    /// Dove finirebbe il miracolo che si sta per lanciare, e chi c'è: vale per l'anteprima e per il lancio.
    pub fn mark(&self, i: usize, w: Wonder, ray_o: Vec3, ray_d: Vec3) -> Option<(Vec3, Option<u32>)> {
        let sight = self.sight(i, ray_o, ray_d);
        let blind = match w.card().make {
            Make::Cast(p, _) => !p.strikes() && p != Piece::Swap,
            Make::Dive | Make::Lazarus => true,
            _ => false,
        };
        // difese e movimenti partono anche guardando il cielo
        let me = self.players[i].pos;
        let sight = sight.or_else(|| blind.then(|| (self.soil.on(me + flat(ray_d).normalize_or(Vec3::NEG_Z) * 12.0), None)));
        // la Mano non cade mai addosso a chi la chiama: mirando ai propri piedi finisce più avanti, e l'avviso lo mostra
        match (w.card().make, sight) {
            (Make::Hand, Some((at, who))) if flat(at - me).length() < super::hand::CLEAR => {
                let far = me + flat(ray_d).normalize_or(Vec3::NEG_Z) * super::hand::CLEAR;
                Some((if self.soil.roofed(at) { at.with_x(far.x).with_z(far.z) } else { self.soil.on(far) }, who))
            }
            _ => sight,
        }
    }
    /// Lancia il miracolo del posto `k`.
    fn launch(&mut self, i: usize, k: usize, inp: &Input, out: &mut Out) {
        let w = self.players[i].halo.at(k);
        let plus = self.players[i].halo.blest(w);
        let mark = self.mark(i, w, inp.ray_o, inp.ray_d).filter(|_| self.players[i].halo.ready(k));
        let done = mark.is_some_and(|(at, who)| match w.card().make {
            make @ (Make::Cast(..) | Make::Curse(_)) => {
                let quick = matches!(make, Make::Cast(p, _) if !p.strikes());
                let stuck = who.filter(|_| !quick);
                self.miracles.casts.push(Cast::new(i, make, at, stuck, if quick { 0.0 } else { -SNAP }, plus));
                true
            }
            Make::Dive => {
                let p = &mut self.players[i];
                p.leap = Some(Leap::Perch { from: p.pos, t: 0.0 });
                p.halo.falls = if plus { FALLS } else { 0 };
                out.ev.push(Ev::Wing(p.pos));
                true
            }
            Make::Hand => self.call_hand(i, at),
            Make::Star => self.call_star(i, at),
            Make::Organ => self.call_organ(i),
            Make::Chariot => self.call_chariot(i, at),
            Make::Lazarus => self.call_lazarus(i),
        });
        if !done {
            // si resta nel lancio: si può scegliere altro o spostare la mira
            return self.sign(Sign::Empty(k), out);
        }
        self.players[i].halo.pay(k);
        self.sign(Sign::Cast { player: i }, out);
    }
    /// Il punto entro `DROP` metri su cui si cadrebbe adesso dal cielo.
    pub fn landing(&self, i: usize, ray_o: Vec3, ray_d: Vec3) -> Vec3 {
        let me = self.players[i].pos;
        let at = self.sight(i, ray_o, ray_d).map_or(me + flat(ray_d) * DROP, |s| s.0);
        self.stand(me + flat(at - me).clamp_length_max(DROP) + Vec3::Y * (at.y - me.y))
    }
    /// In cielo: il clic, o il tempo che finisce, fa cadere sul punto scelto. Vero finché si sta per aria.
    fn aloft(&mut self, i: usize, fire: bool, inp: &Input, out: &mut Out) -> bool {
        let Some(l) = self.players[i].leap else { return false };
        let Leap::Perch { from, t } = l else { return true };
        // il clic che l'ha lanciata non conta: prima si arriva su
        if !(fire && t > RISE || t > RISE + PERCH) {
            return true;
        }
        let (to, p) = (self.landing(i, inp.ray_o, inp.ray_d), &mut self.players[i]);
        // chi non trova dove cadere torna da dov'era partito
        let to = if to.is_finite() { to } else { from };
        p.leap = Some(Leap::Plunge { from: p.pos, to, t: 0.0 });
        out.ev.push(Ev::Wing(p.pos));
        let plus = p.halo.blest(Wonder::Dive);
        let mut c = Cast::new(i, Make::Cast(Piece::Dive, Element::Rock), to, None, 0.0, plus);
        // ognuna più larga di quella prima
        c.big = if plus { 1.3 + 0.45 * (FALLS - p.halo.falls.min(FALLS)) as f32 } else { 1.0 };
        self.miracles.casts.push(c);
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
                p.halo.grace = (p.halo.grace + worth).min(GRACE);
            }
        }
    }

    /// Cosa c'è nel mirino: il punto a terra, e chi.
    pub fn sight(&self, i: usize, ray_o: Vec3, ray_d: Vec3) -> Option<(Vec3, Option<u32>)> {
        let eye = self.players[i].pos + Vec3::Y * 1.62;
        let skip = (eye - ray_o).dot(ray_d).max(0.0);
        let o = ray_o + ray_d * skip;
        let (t, target, ..) = self.look(o, ray_d, RANGE);
        let at = o + ray_d * t;
        let id = match target {
            Target::Nothing => {
                // oltre la portata: cade a terra lì sotto
                let at = self.soil.on(at);
                return (at.distance(o) < RANGE * 1.3).then_some((at, None));
            }
            Target::Flayed(i, _) => Some(self.pack[i].id),
            Target::Flea(i, _) => Some(self.fleas[i].id),
            Target::Hoarder(i, _) => Some(self.hoard[i].id),
            _ => None,
        };
        Some((id.map_or(at, |_| self.soil.on(at)), id))
    }
    /// La forma che prenderebbe un miracolo lanciato da `me` su `nail`.
    pub fn preview(&self, make: Make, plus: bool, me: Vec3, nail: Vec3) -> Vec<Act> {
        let ground = |p: Vec3| self.soil.on(p);
        let lure = |p: Vec3| self.lure(p);
        let clear = |a: Vec3, b: Vec3| self.clear_run(a, b);
        let stand = |p: Vec3| self.stand(p);
        plan(make, plus, me, nail, &Site { ground: &ground, lure: &lure, clear: &clear, stand: &stand })
    }
    /// Dove si finisce in piedi volendo andare in `p`: lì sopra se è in cima a qualcosa e ci si sta, o a terra lì vicino.
    pub(super) fn stand(&self, p: Vec3) -> Vec3 {
        let low = self.soil.on(p);
        // si scende da poco più su finché qualcosa regge
        let top = (0..6).map(|k| p + Vec3::Y * (0.6 - 0.2 * k as f32)).find(|q| self.props.probe(*q, 0.3, 0.0, 0.2).is_some());
        match top.map(|q| q + Vec3::Y * 0.2) {
            Some(q) if q.y > low.y + 0.6 && self.props.probe(q, 0.35, 0.25, 1.9).is_none() => q,
            _ => self.clear_spot(low),
        }
    }
    /// Fin dove si arriva da `a` verso `b` prima di sbattere contro una struttura.
    fn clear_run(&self, a: Vec3, b: Vec3) -> Vec3 {
        let (d, long) = ((b - a).normalize_or(Vec3::X), a.distance(b));
        let near = [0.5, 1.4].into_iter().flat_map(|up| {
            let o = a + Vec3::Y * up;
            self.props
                .along(o, d, long)
                .filter_map(move |(_, w)| super::voxel::raycast_world(&w.body.grid, &w.body.pose, o, d, long))
        });
        let t = near.map(|h| h.t - 0.7).fold(long, f32::min).max(0.0);
        a + d * t
    }
    fn lure(&self, p: Vec3) -> Option<Vec3> {
        let throats = self.nests.iter().filter(|n| n.pure.is_none()).flat_map(|n| n.throats.iter().filter(|l| l.alive));
        let mut all = throats.map(|l| l.at).chain(self.portals.iter().filter(|p| p.alive).map(|p| p.mark.at));
        let near = |a: &Vec3| flat(*a - p).length();
        let first = all.next()?;
        Some(all.fold(first, |a, b| if near(&b) < near(&a) { b } else { a })).filter(|a| near(a) < 26.0)
    }

    /// Un punto libero vicino a `at`, dove appoggiare qualcosa.
    pub(super) fn clear_spot(&self, at: Vec3) -> Vec3 {
        let ok = |p: Vec3| self.props.probe(p, 0.7, 0.15, 1.6).is_none();
        (0..24)
            .map(|k| self.soil.on(at + around(k as f32 * 2.4) * 0.75 * (k as f32).sqrt()))
            .find(|p| ok(*p))
            .unwrap_or(self.soil.on(at))
    }
    // ------------------------------------------------------------------- il passo

    pub(super) fn run_miracles(&mut self, out: &mut Out) {
        for c in std::mem::take(&mut self.miracles.casts) {
            if let Some(c) = self.run_cast(c, out) {
                self.miracles.casts.push(c);
            }
        }
        self.run_blows(out);
        self.run_wires(out);
        self.run_wards(out);
        self.run_marks(out);
        self.run_crows(out);
        self.run_locusts(out);
    }

    fn run_cast(&mut self, mut c: Cast, out: &mut Out) -> Option<Cast> {
        c.t += DT;
        // la figura va dietro a chi era nel mirino finché non comincia a colpire
        let foe = c.stuck.and_then(|id| self.foe(id));
        if let Some(f) = foe {
            c.nail = self.soil.on(f.at);
        }
        if c.t < 0.0 {
            return Some(c);
        }
        let fresh = c.acts.is_empty();
        if fresh || foe.is_some() {
            c.acts = self.preview(c.make, c.plus, self.players[c.who].pos, c.nail);
            if let Some(Form::Dive { r, .. }) = c.acts.first_mut().map(|a| &mut a.form) {
                *r *= c.big;
            }
            let was = if fresh { -1.0 } else { c.t - DT };
            c.beats = beats(&c.acts).into_iter().filter(|b| b.0 > was).collect();
        }
        if fresh {
            out.ev.push(Ev::Sound(Snd::Whoosh, c.nail, 1.0));
        }
        // la marea di Locuste si mangia anche il campo, dove passa
        if let (Make::Curse(Plague::Locusts), Some(Form::Curse { at, .. })) = (c.make, c.acts.first().map(|a| &a.form))
            && c.t < SWARM
            && self.tick.is_multiple_of(2)
        {
            let (me, at) = (self.players[c.who].pos, *at);
            let p = self.soil.on(me.lerp(at, 0.08 + 0.92 * c.t / SWARM));
            self.cut_grass(p, 1.1, flat(at - me).normalize_or(Vec3::X), 2.5, |_| true, out);
        }
        if c.plus {
            self.stay_lit(&mut c, out);
            self.fuse(&mut c, out);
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
                Beat::Hit { act, at, r, dir, power } => {
                    self.strike_at(&mut c, act, at, r, dir, power, out);
                    if c.plus && matches!(c.make, Make::Cast(Piece::Dive, _)) {
                        self.boom(at, r * 1.5, 1.8, out);
                    }
                }
                Beat::Leap { to, dur } => {
                    let p = &mut self.players[c.who];
                    if p.hp > 0.0 {
                        p.leap = Some(Leap::Dash { from: p.pos, to, dur, t: 0.0 });
                        out.ev.push(Ev::Wing(p.pos));
                    }
                }
                Beat::Tie(a, b) => self.line(&c, Line::Wire, a, b, TAUT),
                Beat::Wake(a, b) => self.line(&c, Line::Wake, a, b, WAKE),
                Beat::Swap(to) => {
                    let from = self.players[c.who].pos;
                    self.blink(c.who, to, out);
                    if c.plus {
                        self.boom(from + Vec3::Y * 0.4, 6.5, 2.4, out);
                    }
                }
                Beat::Curse(at, r) => self.curse(&c, at, r, out),
                Beat::Raise(slabs) => self.raise(&c, &slabs, out),
                Beat::Ward(what, at, r) => {
                    let el = c.el().unwrap_or(Element::Light);
                    let same = |w: &&mut Ward| what == Piece::Shield && w.what == what && w.who == c.who;
                    // due Scudi insieme durano il doppio
                    if let Some(w) = self.miracles.wards.iter_mut().find(same) {
                        w.left += w.span();
                        continue;
                    }
                    let (who, seen) = (c.who, BTreeMap::new());
                    let mut w = Ward { what, at, r, el, left: 0.0, who, plus: c.plus, store: 0.0, seen };
                    w.left = w.span();
                    self.miracles.wards.push(w);
                    out.ev.push(Ev::Sound(Snd::Bell, at, 0.5));
                }
                Beat::Gather(act) => self.gather(&mut c, act, out),
                Beat::Throat(at) => self.maul(at, 1.6, Element::Acid, 3, out),
            }
        }
        self.whirl(&mut c);
        (c.t < c.end() || !c.beats.is_empty() || !c.flock.is_empty()).then_some(c)
    }

    /// Colonna e Raggio trasformati: fermi nel pieno del loro fuoco, vanno dove guarda chi li ha chiamati.
    fn stay_lit(&mut self, c: &mut Cast, out: &mut Out) {
        let Some(span) = c.lasts() else { return };
        let Some(a) = c.acts.first() else { return };
        let hold = a.t + a.hit + LIT.2;
        if c.t < hold || c.lit >= span || self.players[c.who].hp <= 0.0 {
            return;
        }
        c.stuck = None;
        let was = c.lit;
        c.lit += DT;
        // il suo orologio resta fermo finché è acceso
        c.acts[0].t += DT;
        let (_, look) = self.gaze(c.who);
        let me = self.players[c.who].pos;
        match &mut c.acts[0].form {
            Form::Pillar { at, r } => {
                // il tornado va da solo verso il nemico più vicino a lui; se non ce n'è gira al largo
                let p = *at;
                let near = |f: &Foe| flat(f.at - p).length();
                let foes = self.foes();
                let prey = foes.iter().filter(|f| near(f) < SCENT && flat(f.at - me).length() > 4.0).min_by(|a, b| near(a).total_cmp(&near(b)));
                let go = match prey {
                    Some(f) => flat(f.at - p).clamp_length_max(1.0),
                    None => around(c.lit * 0.7 + p.x) * 0.6,
                };
                let next = p + go * STRIDE * DT;
                // a chi gioca gira attorno, non gli passa sopra
                let off = flat(next - me);
                let next = if off.length() < 4.5 { next + (off.normalize_or(Vec3::X) + off.cross(Vec3::Y).normalize_or(Vec3::Z)) * STRIDE * DT } else { next };
                *at = self.soil.on(next);
                c.nail = *at;
                // e tira dentro chi sta attorno: gira, sale, ricade
                let (mid, r) = (*at, *r);
                if self.tick.is_multiple_of(5) {
                    for f in foes {
                        let d = flat(mid - f.at);
                        let l = d.length();
                        if l < r + INHALE && (f.at.y - mid.y).abs() < 9.0 {
                            let d = d.normalize_or(Vec3::X);
                            let k = 1.0 - (l / (r + INHALE)).clamp(0.0, 1.0);
                            let up = if l < r + 1.2 { 6.5 } else { 0.6 };
                            self.fling(f, d * (1.2 + 3.2 * k) + d.cross(Vec3::Y) * (1.0 + 4.0 * k) + Vec3::Y * up, out);
                        }
                    }
                    self.gust(mid, 0.5, r + INHALE, (-3.0, 3.0));
                }
            }
            Form::Ray { from, to, .. } => {
                // segue lo sguardo, ma pesa: gira piano anche se chi gioca si volta di scatto
                // chi guarda da fuori ha il mirino un passo più in là delle mani: conta dove punta lui
                let eye = me + Vec3::Y * 1.62;
                let look = self.players[c.who].halo.aim.map_or(look, |a| (a - eye).normalize_or(look));
                let was = (*to - *from).normalize_or(look);
                let turn = was.angle_between(look);
                let d = if turn > 1e-3 { was.lerp(look, (HEAVY * DT / turn).min(1.0)).normalize_or(look) } else { look };
                // dalle mani, che stanno più in basso degli occhi: così chi la tiene la vede andare via per lungo
                let up = d.cross(Vec3::Y).normalize_or(Vec3::X).cross(d);
                *from = eye + d * 0.95 - up * 0.34;
                // passa chi incontra, ma non la terra
                let far = (2..REACH).map(|k| k as f32).find(|k| (eye + d * *k).y < self.soil.at(eye + d * *k) + 0.1);
                *to = eye + d * far.unwrap_or(REACH as f32);
                self.players[c.who].halo.beam = (span - c.lit).max(0.0);
            }
            _ => {}
        }
        // ogni poco ricomincia da capo: chi c'è ancora lo riprende
        if (was / AGAIN).floor() != (c.lit / AGAIN).floor() {
            c.seen.clear();
            let acts = vec![Act { t: 0.0, hit: 0.0, form: c.acts[0].form.clone() }];
            let now = c.t;
            c.beats.extend(beats(&acts).into_iter().map(|(t, b)| (now + t, b)));
        }
    }
    /// Le Macerie trasformate non ricadono: appena sono strette insieme diventano la Valanga.
    fn fuse(&mut self, c: &mut Cast, out: &mut Out) {
        let Some(Act { form: Form::Rubble { mid, at, .. }, t, hit }) = c.acts.first() else { return };
        if c.t < t + hit - DT || c.beats.is_empty() {
            return;
        }
        let (mid, to) = (*mid, *at.last().unwrap_or(mid));
        let dir = flat(to - mid).normalize_or(Vec3::X);
        c.beats.clear();
        c.stuck = None;
        for (id, ..) in std::mem::take(&mut c.flock) {
            if let Some(k) = self.chunk(id) {
                self.remove_chunk(k);
            }
        }
        self.roll_out(c.who, mid + Vec3::Y * CLOT, dir, out);
    }

    /// Un colpo del miracolo in un punto: chi c'è, cosa c'è, lo sporco.
    #[allow(clippy::too_many_arguments)]
    fn strike_at(&mut self, c: &mut Cast, act: usize, at: Vec3, r: f32, dir: Option<Vec3>, power: f32, out: &mut Out) {
        let Some(el) = c.el() else { return };
        let first = c.seen.insert((act, u32::MAX));
        // il Raggio tenuto acceso comincia sopra la testa: un lampo lì, a ogni ripresa, coprirebbe gli occhi
        let first = first && !(c.lit > 0.0 && matches!(c.make, Make::Cast(Piece::Ray, _)));
        self.sign(Sign::Hit { at, r, el, first }, out);
        let clean = if el == Element::Light { 1.8 } else { 1.1 };
        self.scour(at, r * clean, Vec3::Y, 5.0, |_| 2.0, out);
        self.batter(at, r, el, dir, power, act, &mut c.seen, out);
        if first || r > 1.5 || matches!(c.acts[act].form, Form::Rush { .. }) {
            self.plant(c, at, dir, act, out);
        }
        for f in self.foes() {
            let d = f.at - at;
            // in alto conta poco: una colonna viene dal cielo
            if flat(d).length() > r + f.r || d.y < -1.6 || d.y > 4.5 || !c.seen.insert((act, f.id)) {
                continue;
            }
            let away = dir.unwrap_or(flat(d).normalize_or(Vec3::X));
            self.afflict(f, el, away, r, power, out);
        }
    }
    /// Una Piaga prende tutti quelli attorno a un punto, e nient'altro.
    fn curse(&mut self, c: &Cast, at: Vec3, r: f32, out: &mut Out) {
        let Make::Curse(what) = c.make else { return };
        self.sign(Sign::Curse { at, r, what }, out);
        let mut prey = self.close(at + Vec3::Y, r, u32::MAX);
        if what == Plague::Locusts && prey.len() < 3 {
            // la marea ci mette un attimo ad arrivare: chi intanto si è spostato lo raggiungono lo stesso
            let mut near = self.close(at + Vec3::Y, r + 4.5, u32::MAX);
            near.sort_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)));
            near.truncate(3);
            prey.extend(near.into_iter().filter(|f| prey.iter().all(|p| p.id != f.id)).collect::<Vec<_>>());
        }
        for f in prey {
            self.miracles.marks.entry(f.id).or_default().by = c.who;
            self.infect(f, what, out);
        }
        match what {
            Plague::Crows => self.call_crows(at, r),
            Plague::Locusts => self.cut_grass(at, r, Vec3::Y, 2.5, |_| true, out),
            _ => {}
        }
    }

    /// Danno dei miracoli a tutto ciò che non è un nemico del branco: strutture, gole, portali, macerie.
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
        self.maul(at, r, el, 1, out);
        let mut near = vec![];
        let walls: Vec<u32> = self.walls().collect();
        for (w, p) in self.props.iter().enumerate() {
            let b = &p.body;
            let l = b.pose.inverse_transform_point(at + Vec3::Y);
            let far = b.grid.origin + b.grid.dims.as_vec3() * b.grid.size;
            let d = l.clamp(b.grid.origin, far).distance(l);
            if d < r
                && !p.soft
                && !self.miracles.relics.contains(&b.id)
                && !walls.contains(&b.id)
                && !seen.contains(&(act, b.id))
            {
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
                self.hit_prop(w, hit, push, &shot, out);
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
    /// Le gole vicine: i petali più esposti prendono il colpo, il resto lo decide la gola.
    fn maul(&mut self, at: Vec3, r: f32, el: Element, most: usize, out: &mut Out) {
        let shot = Shot { wide: 0.42, power: 5.0, pierce: 2.5, crack: 0.0, heat: 0.0, ..el.shot() };
        self.maul_throats(at, r, &shot, most, out);
    }

    /// Roccia e sale restano piantati dove è caduto il miracolo.
    fn plant(&mut self, c: &mut Cast, at: Vec3, dir: Option<Vec3>, act: usize, out: &mut Out) {
        let m = match c.el() {
            Some(Element::Rock) => mat::CONCRETE,
            Some(Element::Salt) => mat::SALT,
            _ => return,
        };
        // chi ci cade sopra se li trova attorno, non addosso
        let spots: Vec<Vec3> = match &c.acts[act].form {
            // lo Slancio li lascia ai lati, o ci si resterebbe chiusi
            Form::Rush { .. } => {
                let side = dir.unwrap_or(Vec3::X).cross(Vec3::Y) * 1.9;
                vec![at + side, at - side]
            }
            Form::Dive { .. } | Form::Swap { .. } => {
                (0..3).map(|k| at + around(k as f32 * TAU / 3.0 + 0.4) * 2.3).collect()
            }
            _ => vec![at],
        };
        for p in spots {
            let on = self.soil.on(p);
            let busy = self.players.iter().any(|q| flat(q.pos - on).length() < 1.5)
                || self.props.probe(on, 0.4, 0.2, 1.0).is_some();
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

    /// Un nemico preso da un miracolo.
    fn afflict(&mut self, f: Foe, el: Element, away: Vec3, r: f32, power: f32, out: &mut Out) {
        let m = self.miracles.marks.entry(f.id).or_default();
        (m.state, m.at) = (Some((el, el.lasts())), f.at);
        match el {
            Element::Bolt => {
                self.fling(f, away * 6.0 + Vec3::Y * 4.0, out);
                self.harm(f, 1.0 * power, away, 7.0, out);
            }
            Element::Salt => self.salt(f, 4.0 * power.clamp(0.5, 1.0)),
            // una difesa o una scia scottano appena: a dare fuoco sul serio sono gli attacchi
            Element::Fire if power < SOFT => self.sear(f.id, |m| m.burn = m.burn.max(2.2 * power)),
            Element::Acid if power < SOFT => self.sear(f.id, |m| m.acid = m.acid.max(0.9 * power)),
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
    fn sear(&mut self, id: u32, set: impl FnOnce(&mut Mark)) {
        set(self.miracles.marks.entry(id).or_default());
    }
    fn infect(&mut self, f: Foe, p: Plague, out: &mut Out) {
        let pool = self.pool_of(f);
        let m = self.miracles.marks.entry(f.id).or_default();
        m.pool = pool;
        match p {
            Plague::Locusts if m.locusts <= 0.0 => m.locusts = EATEN,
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
            Who::Flea(_) | Who::Otre(_) | Who::Soldier(_) => 1.0,
            Who::Kite(i) => self.kites[i].pool,
            Who::Wheel(i) => self.wheels[i].pool,
            Who::Bellows(i) => self.bellows[i].pool,
            Who::Hoarder(i) => self.hoard[i].pool,
        }
    }
    /// I vicini di un punto, tranne `id`.
    pub(super) fn close(&self, at: Vec3, r: f32, id: u32) -> Vec<Foe> {
        self.foes().into_iter().filter(|f| f.id != id && f.at.distance(at) < r + f.r).collect()
    }

    /// Le botte di uno scoppio arrivano poche per passo, dal più vicino al più lontano.
    fn run_blows(&mut self, out: &mut Out) {
        let mut left = BLOWS;
        while left > 0
            && let Some((id, by, dir, force)) = self.miracles.blows.pop_front()
        {
            if let Some(f) = self.foe(id) {
                self.harm(f, by, dir, force, out);
                left -= 1;
            }
        }
    }

    // ------------------------------------------------------------ fili, difese, macerie

    fn line(&mut self, c: &Cast, what: Line, a: Vec3, b: Vec3, left: f32) {
        let power = if what == Line::Wire { 0.8 } else { GRAZE.0 };
        let el = c.el().unwrap_or(Element::Light);
        // il Muro trasformato si abbatte dalla parte opposta a chi l'ha alzato
        let n = flat(b - a).cross(Vec3::Y).normalize_or(Vec3::X);
        let ahead = n * if (a - self.players[c.who].pos).dot(n) < 0.0 { -1.0 } else { 1.0 };
        let lean = (c.plus && matches!(what, Line::Wall(_))).then_some(ahead);
        self.miracles.wires.push(Wire { what, a, b, el, left, power, lean, seen: BTreeMap::new() });
    }
    /// Una striscia di fuoco a terra che resta per `left` secondi.
    pub(super) fn scorch(&mut self, a: Vec3, b: Vec3, left: f32) {
        let el = Element::Fire;
        self.miracles.wires.push(Wire { what: Line::Wake, a, b, el, left, power: GRAZE.0, lean: None, seen: BTreeMap::new() });
    }
    /// Le strutture tirate su da un Muro.
    fn walls(&self) -> impl Iterator<Item = u32> {
        self.miracles.wires.iter().filter_map(|w| match w.what {
            Line::Wall(id) => Some(id),
            _ => None,
        })
    }
    /// Dove nasce una lastra di Muro chiamata da `me`: niente se c'è già qualcosa, o se è troppo più in alto o in basso.
    pub fn footing(&self, me: Vec3, at: Vec3) -> Option<Vec3> {
        let on = self.soil.on(at);
        let busy = self.props.probe(on, 0.35, 0.2, 1.0).is_some();
        (!busy && (on.y - me.y).abs() <= 3.0).then_some(on)
    }
    /// Alza le lastre di un Muro, dove c'è posto.
    fn raise(&mut self, c: &Cast, slabs: &[(Vec3, f32)], out: &mut Out) {
        let (m, tall) = match c.el() {
            Some(Element::Salt) => (mat::SALT, false),
            Some(Element::Rock) => (mat::CONCRETE, true),
            _ => (mat::CONCRETE, false),
        };
        for (n, (at, a)) in slabs.iter().enumerate() {
            let Some(on) = self.footing(self.players[c.who].pos, *at) else { continue };
            let w = self.add(on, TAU * 0.25 - a, slab(m, tall, n));
            let id = self.props[w].body.id;
            let side = around(*a).cross(Vec3::Y) * 0.72;
            self.line(c, Line::Wall(id), on - side, on + side, STAND * if tall { 1.6 } else { 1.0 });
            out.ev.push(Ev::Dust(on, 7.0));
        }
        out.ev.push(Ev::Sound(Snd::Crumble, self.players[c.who].pos, 1.0));
    }
    /// Chi gioca sparisce e compare in `to`.
    fn blink(&mut self, who: usize, to: Vec3, out: &mut Out) {
        let p = &mut self.players[who];
        if p.hp <= 0.0 {
            return;
        }
        let from = std::mem::replace(&mut p.pos, to);
        (p.prev, p.vel, p.leap) = (to, Vec3::ZERO, None);
        out.ev.push(Ev::Wing(from));
        out.ev.push(Ev::Sound(Snd::Whoosh, to, 1.0));
    }

    fn run_wards(&mut self, out: &mut Out) {
        let mut wards = std::mem::take(&mut self.miracles.wards);
        for w in &mut wards {
            w.left -= DT;
            w.seen.values_mut().for_each(|t| *t -= DT);
            w.seen.retain(|_, t| *t > 0.0);
            if w.what == Piece::Shield {
                w.at = self.players[w.who].pos;
                w.left = if self.players[w.who].hp > 0.0 { w.left } else { 0.0 };
                if w.plus && w.left <= 0.0 && self.players[w.who].hp > 0.0 {
                    // tutto insieme: più ne ha presi, più è largo
                    let k = (w.store / 90.0).min(1.0);
                    self.boom(w.at + Vec3::Y * 0.5, 5.0 + 4.0 * k, 1.0 + 3.0 * k, out);
                }
                continue;
            }
            if w.plus && self.players[w.who].hp > 0.0 {
                w.at = self.soil.on(self.players[w.who].pos);
            }
            for p in &mut self.players {
                if p.hp > 0.0 && flat(p.pos - w.at).length() < w.r && (p.pos.y - w.at.y).abs() < 3.0 {
                    p.hp = (p.hp + HEAL * DT).min(100.0);
                }
            }
            for f in self.close(w.at, w.r, u32::MAX) {
                if w.seen.contains_key(&f.id) {
                    continue;
                }
                w.seen.insert(f.id, GRAZE.1);
                let away = flat(f.at - w.at).normalize_or(Vec3::X);
                self.sign(Sign::Hit { at: f.at, r: 0.6, el: w.el, first: false }, out);
                self.afflict(f, w.el, away, 0.8, GRAZE.0, out);
            }
        }
        wards.retain(|w| w.left > 0.0);
        self.miracles.wards = wards;
    }
    /// Lo Scudo: i colpi presi in questo passo tornano a chi li ha dati. Vero se ce n'era uno.
    pub(super) fn parry(&mut self, who: usize, out: &mut Out) -> bool {
        if out.hurt.is_empty() {
            return false;
        }
        let Some(k) = self.miracles.wards.iter().position(|w| w.what == Piece::Shield && w.who == who) else {
            return false;
        };
        self.miracles.wards[k].store += out.hurt.iter().map(|h| h.1).sum::<f32>();
        out.hurt.clear();
        let heart = self.players[who].pos + Vec3::Y * 1.0;
        let near = self.close(heart, 5.0, u32::MAX);
        let w = &mut self.miracles.wards[k];
        let foe = near
            .into_iter()
            .filter(|f| !w.seen.contains_key(&f.id))
            .min_by(|a, b| a.at.distance(heart).total_cmp(&b.at.distance(heart)));
        let Some(f) = foe else { return true };
        w.seen.insert(f.id, 0.8);
        let el = w.el;
        self.sign(Sign::Parry { a: heart, b: f.at, el }, out);
        out.ev.push(Ev::Sound(Snd::Metal, heart, 0.8));
        let away = flat(f.at - heart).normalize_or(Vec3::X);
        // anche gli elementi che non feriscono restituiscono la botta
        self.harm(f, 0.16, away, 5.0, out);
        if let Some(f) = self.foe(f.id) {
            self.afflict(f, el, away, 1.0, 0.2, out);
        }
        true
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
                let wide = if w.what == Line::Wake { 0.8 } else { 0.4 };
                if off(f.at, w.a, w.b) > wide + f.r || f.at.y > high + 2.4 || w.seen.contains_key(&f.id) {
                    continue;
                }
                w.seen.insert(f.id, if w.what == Line::Wire { 1.4 } else { GRAZE.1 });
                let along = flat(w.b - w.a).normalize_or(Vec3::X);
                let n = along.cross(Vec3::Y);
                // lo ricaccia dalla parte da cui veniva
                let away = n * if (f.at - w.a).dot(n) < 0.0 { -1.0 } else { 1.0 };
                self.sign(Sign::Hit { at: f.at, r: 0.6, el: w.el, first: false }, out);
                self.afflict(*f, w.el, away, 0.8, w.power, out);
            }
        }
        for w in &mut wires {
            let Line::Wall(id) = w.what else { continue };
            match self.props.iter().position(|p| p.body.id == id) {
                Some(k) if w.left <= 0.0 => {
                    if let Some(d) = w.lean {
                        // si stacca dal piede e viene giù tutto insieme
                        self.topple(k, (w.a + w.b) * 0.5 - d * 3.0, out);
                        for far in [1.4, 3.6] {
                            let at = self.soil.on((w.a + w.b) * 0.5 + d * far);
                            self.boom(at + Vec3::Y * 0.3, 2.9, 2.2, out);
                        }
                        // ciò che non è caduto va in polvere
                        let left = self.props.iter().position(|p| p.body.id == id);
                        left.into_iter().for_each(|k| self.crumble(k, out));
                        continue;
                    }
                    self.crumble(k, out)
                }
                Some(_) => {}
                // l'hanno buttato giù
                None => w.left = 0.0,
            }
        }
        wires.retain(|w| w.left > 0.0);
        self.miracles.wires = wires;
    }

    /// Strappa ciò che c'è attorno e lo raccoglie in aria; dove non basta, viene su la terra.
    fn gather(&mut self, c: &mut Cast, act: usize, out: &mut Out) {
        let Form::Rubble { mid, at, .. } = &c.acts[act].form else { return };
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
                self.hit_prop(w, p, (mid + Vec3::Y * 4.0 - p).normalize_or(Vec3::Y), &shot, out);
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
                let half = vec3(0.20, 0.16, 0.24) * (0.8 + 0.7 * self.rng.f()) * if c.plus { 1.7 } else { 1.0 };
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
            c.flock.push((id, act, k, t0 + c.acts[act].hit - if c.plus { -1.0 } else { 0.40 } + 0.45 * k as f32 / at.len() as f32));
        }
    }
    /// Le macerie girano in alto, poi ognuna piomba sul suo punto.
    fn whirl(&mut self, c: &mut Cast) {
        let t = c.t;
        let goal = |act: usize, k: usize| match &c.acts[act].form {
            Form::Rubble { mid, at, .. } => (*mid, at[k % at.len()]),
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
            let v = if c.plus {
                // si stringono finché non sono una cosa sola
                let (a, k) = (t * 6.5 + n as f32 * 2.4, 1.0 - ((t - 0.55) / 0.5).clamp(0.0, 1.0));
                let want = mid + around(a) * (0.5 + (1.5 + 0.10 * n as f32) * k) + Vec3::Y * (CLOT + (0.3 + 0.9 * k) * (a * 0.7 + n as f32).sin());
                (want - p) * 11.0
            } else if t < *fall {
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
        if !self.chunks[k].tips.is_empty() {
            return; // la carne non rompe niente
        }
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
        // chi è morto con le Stigmate trasformate addosso
        let mut martyrs = 0;
        for id in &ids {
            let foe = self.foe(*id);
            let m = &self.miracles.marks[id];
            if m.stigmata > 0.0 {
                let now = foe.map_or(0.0, |f| self.pool_of(f));
                shared += (m.pool - now).max(0.0);
            }
            let Some(f) = foe else {
                martyrs += (m.stigmata > 0.0 && self.gifted(m.by, Wonder::Stigmata)) as usize;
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
                if let Who::Flayed(i) = f.who
                    && self.pack[i].still <= 0.0
                {
                    let now = |at: f32| m.locusts > EATEN * at && left <= EATEN * at;
                    // il grosso lo portano via i morsi, dove sono: qui solo ciò che non raggiungono
                    if beat(12) || left <= 0.0 {
                        self.pack[i].devour(if left <= 0.0 { 1.0 } else { 0.07 }, &mut self.rng, out);
                    }
                    // rosicchiata fino all'anca, una zampa cede: ci crolla sopra
                    if (now(0.52) || now(0.24))
                        && let Some(k) = (0..6).filter(|k| self.pack[i].tip(*k).is_some()).nth(*id as usize % 3)
                    {
                        let d = vec3(self.rng.s(), 0.4, self.rng.s()).normalize_or(Vec3::Y);
                        let p = self.pack[i].tip(k).unwrap();
                        self.pack[i].wrench(Bit::Up(k), p, d, &mut self.rng, out);
                    }
                }
                self.miracles.marks.get_mut(id).unwrap().locusts = left.max(1e-3);
                if left <= 0.0 {
                    self.harm(f, 9.0 * if matches!(f.who, Who::Hoarder(_) | Who::Wheel(_) | Who::Bellows(_)) { 0.13 } else { 1.0 }, Vec3::Y, 2.0, out);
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
            if m.blood > 0.0 && beat(18) {
                let me = &self.players[m.by];
                let heart = me.pos + Vec3::Y * 1.2;
                if f.at.distance(heart) < 6.5 && me.hp > 0.0 {
                    let crust = self.gifted(m.by, Wonder::Blood);
                    let me = &mut self.players[m.by];
                    // trasformata: ciò che non ci sta diventa corteccia
                    if crust {
                        me.bark = me.bark.max((me.bark + me.hp + 3.0 - 100.0).min(CRUST)).max(0.0);
                    }
                    me.hp = (me.hp + 3.0).min(100.0);
                    self.sign(Sign::Plague { a: f.at, b: heart, what: Plague::Blood }, out);
                    self.gnaw(f, 0.09, out);
                }
            }
        }
        if martyrs > 0 {
            let marked: Vec<u32> = self.miracles.marks.iter().filter(|m| m.1.stigmata > 0.0).map(|m| *m.0).collect();
            for f in marked.into_iter().filter_map(|id| self.foe(id)).collect::<Vec<_>>() {
                let half = self.pool_of(f) * (1.0 - 0.5f32.powi(martyrs as i32));
                let scale = match f.who {
                    Who::Hoarder(_) => 0.3,
                    Who::Otre(_) => 3.0,
                    Who::Kite(_) => 0.8,
                    _ => 1.0,
                };
                // alle pulci basta un graffio: le lascia stare
                if !matches!(f.who, Who::Flea(_)) {
                    // a morsi: un colpo solo gli aprirebbe anche una ferita, e perderebbe ben più della metà
                    let mut left = half / scale;
                    while left > 0.0
                        && let Some(f) = self.foe(f.id)
                    {
                        self.harm(f, left.min(0.19), Vec3::NEG_Y, 0.4, out);
                        left -= 0.19;
                    }
                }
                self.sign(Sign::Plague { a: f.at, b: f.at, what: Plague::Stigmata }, out);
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
        let by = self.miracles.marks.get(&id).map_or(0, |m| m.by);
        // trasformate: da ogni morto ne partono due
        let (many, far) = if self.gifted(by, Wonder::Locusts) { (2, 9.0) } else { (1, 5.0) };
        let mut next: Vec<Foe> = self.close(at, far, id).into_iter().filter(free).collect();
        next.sort_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)));
        for g in next.into_iter().take(many) {
            self.miracles.marks.entry(g.id).or_default().by = by;
            self.infect(g, Plague::Locusts, out);
            self.sign(Sign::Plague { a: at, b: g.at, what: Plague::Locusts }, out);
        }
    }
    /// Chi ha lanciato questa Piaga ce l'ha trasformata.
    pub(super) fn gifted(&self, by: usize, w: Wonder) -> bool {
        self.players.get(by).is_some_and(|p| p.halo.blest(w))
    }
    fn melt_flesh(&mut self, f: Foe, out: &mut Out) {
        let d = vec3(self.rng.s(), self.rng.s() * 0.6, self.rng.s()).normalize_or(Vec3::Y);
        let shot = Shot {
            way: Way::Pierce,
            radius: 0.17,
            wide: 0.17,
            power: 3.0,
            force: 0.4,
            pierce: 4.0,
            crack: 0.0,
            heat: 0.0,
        };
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
    /// Con chi ce l'ha, se non con chi gioca. Chi ha la Zizzania ce l'ha coi suoi; gli altri col soldato di Lazzaro,
    /// quando gli sta più vicino di chiunque giochi.
    pub(super) fn rival(&self, id: u32, at: Vec3) -> Option<Foe> {
        if self.miracles.marks.get(&id).is_none_or(|m| m.tares <= 0.0) {
            let (i, s) = self.soldiers.iter().enumerate().find(|(_, s)| s.standing() && s.pos.distance(at) < 7.0 + s.h)?;
            let me = self.players[self.nearest(at)].pos;
            return (s.pos.distance(at) < me.distance(at)).then(|| Foe { id: 0, who: Who::Soldier(i), at: s.pos, r: s.h * 0.2 });
        }
        self.close(at, 30.0, id).into_iter().min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)))
    }
    /// Le ferite che avrebbe fatto a chi gioca le prende un altro nemico.
    pub(super) fn betray(&mut self, who: Foe, out: &mut Out) {
        for (push, dmg) in std::mem::take(&mut out.hurt) {
            if let Who::Soldier(i) = who.who {
                self.soldiers[i].wound(dmg);
                continue;
            }
            let Some(f) = self.foe(who.id) else { return };
            self.sign(Sign::Plague { a: f.at, b: f.at, what: Plague::Tares }, out);
            self.harm(f, dmg * 0.045, push.normalize_or(Vec3::Y), 3.4, out);
            // trasformata si attacca: chi è ferito da un traditore tradisce a sua volta, e con lui chi gli sta accanto,
            // perché spesso il ferito non campa abbastanza da passarla
            if let Some(by) = (0..self.players.len()).find(|i| self.gifted(*i, Wonder::Tares)) {
                let free = |f: &Foe| self.miracles.marks.get(&f.id).is_none_or(|m| m.tares <= 0.0);
                let beside = self.close(f.at, 4.0, f.id).into_iter().filter(free).min_by(|a, b| a.at.distance(f.at).total_cmp(&b.at.distance(f.at)));
                let hurt = self.foe(f.id).filter(free);
                for f in hurt.into_iter().chain(beside) {
                    self.miracles.marks.entry(f.id).or_default().by = by;
                    self.infect(f, Plague::Tares, out);
                }
            }
        }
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
            Form::Rubble { at, r, .. } => {
                out.push((a.t, Beat::Gather(act)));
                for (k, p) in at.iter().enumerate() {
                    out.push((t + 0.45 * k as f32 / at.len() as f32, hit(*p, *r, None, 0.9)));
                }
            }
            Form::Wire { a, b } => {
                out.push((t, Beat::Tie(*a, *b)));
                out.extend([a, b].map(|p| (t, hit(*p, 0.6, None, 0.6))));
            }
            Form::Spill { path, r, nest } => {
                for (k, p) in path.iter().enumerate() {
                    let d = (k > 0).then(|| flat(*p - path[k - 1]).normalize_or(Vec3::X));
                    out.push((t + 0.05 * k as f32, hit(*p, *r, d, 0.6)));
                }
                if let Some(n) = nest {
                    out.push((t + 0.05 * path.len() as f32 + 0.35, Beat::Throat(*n)));
                }
            }
            Form::Dive { to, r, .. } => out.push((t, hit(*to, *r, None, 1.2))),
            Form::Wall { slabs } => out.push((t, Beat::Raise(slabs.clone()))),
            Form::Circle { at, r } => out.push((t, Beat::Ward(Piece::Circle, *at, *r))),
            Form::Shield => out.push((t, Beat::Ward(Piece::Shield, Vec3::ZERO, 1.3))),
            Form::Rush { from, to, dur, r } => {
                out.push((a.t, Beat::Leap { to: *to, dur: *dur }));
                let (d, long) = (flat(*to - *from).normalize_or(Vec3::X), from.distance(*to));
                let n = (long / 1.2).ceil() as usize;
                for k in 0..=n {
                    let u = k as f32 / n.max(1) as f32;
                    out.push((a.t + dur * u, hit(from.lerp(*to, u), *r, Some(d), 0.44)));
                }
                out.push((a.t + dur, Beat::Wake(*from, *to)));
            }
            Form::Swap { from, to, r } => {
                out.push((t, Beat::Swap(*to)));
                out.push((t, hit(*from, *r, None, 0.8)));
                out.push((t, hit(*to, *r, None, 0.8)));
            }
            Form::Curse { at, r } => out.push((t, Beat::Curse(*at, *r))),
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}
