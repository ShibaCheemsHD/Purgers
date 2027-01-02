//! Le armi nuove rimaste dopo il giudizio di Marco. Ognuna risponde a una domanda diversa:
//!
//! Primaria. Betoniera: uno spruzzo di malta che indurisce addosso, e poi si spacca.
//! Secondarie. Serafino: un piccolo lanciafiamme. Parafulmine: la scarica corre dall'uno all'altro. Eclissi: pochissimi colpi,
//! un buco nero che mangia ciò che attraversa; col destro si gira, e il buco bianco risputa tutto addosso agli altri.
//! Corpo a corpo. Martello pneumatico: scuote la terra e apre corazze, ma chi lo usa resta fermo. Guanti da fonditore: pugni
//! veloci, e col destro si afferra, si schiaccia, si lancia.
//!
//! I boss restano dei miracoli: malta e buchi non li prendono.
use super::flayed::flat;
use super::miracle::{Foe, Who};
use super::model::{add, ell};
use super::voxel::{self, Grid, mat};
use super::{Arm, Body, DT, Ev, FLAME, Input, Out, Shot, Snd, Target, Way, World, matter};
use bevy::math::{Quat, Vec3, vec3};
use rapier3d::prelude::Pose;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Quanto porta un'arma: colpi dentro, di riserva, in una cassa; secondi di ricarica e fra un colpo e l'altro.
/// `size` zero: non usa munizioni.
#[derive(Clone, Copy, Debug)]
pub struct Feed {
    pub size: u32,
    pub spare: u32,
    pub gift: u32,
    pub reload: f32,
    pub pause: f32,
}
const fn feed(size: u32, spare: u32, gift: u32, reload: f32, pause: f32) -> Feed {
    Feed { size, spare, gift, reload, pause }
}
const FEEDS: [Feed; 6] = [
    feed(140, 560, 190, 2.6, 0.05),
    feed(120, 480, 160, 2.0, 0.05),
    feed(10, 60, 20, 2.2, 0.45),
    feed(1, 3, 1, 3.4, 1.0),
    feed(0, 0, 0, 0.0, 0.11),
    feed(0, 0, 0, 0.0, 0.21),
];
impl Arm {
    /// Le sei, nell'ordine in cui le tiene `Rack`.
    pub const NEW: [Arm; 6] = [
        Arm::Mixer,
        Arm::Seraph,
        Arm::Storm,
        Arm::Eclipse,
        Arm::Jack,
        Arm::Founder,
    ];
    pub fn nth(self) -> Option<usize> {
        Arm::NEW.iter().position(|a| *a == self)
    }
    /// Solo per le armi nuove.
    pub fn feed(self) -> Option<Feed> {
        self.nth().map(|k| FEEDS[k])
    }
    pub fn melee(self) -> bool {
        matches!(self, Arm::Scraper | Arm::Jack | Arm::Founder)
    }
}

impl Arm {
    /// Le scelte per ogni posto: primaria, secondaria, corpo a corpo.
    pub const SLOTS: [&[Arm]; 3] = [
        &[Arm::Boiler, Arm::Mixer],
        &[Arm::Punch, Arm::Seraph, Arm::Storm, Arm::Eclipse],
        &[Arm::Scraper, Arm::Jack, Arm::Founder],
    ];
    pub fn slot(self) -> usize {
        Arm::SLOTS.iter().position(|s| s.contains(&self)).unwrap_or(0)
    }
    /// Nome a schermo, e nel file dei salvataggi in minuscolo.
    pub fn name(self) -> &'static str {
        match self {
            Arm::Boiler => "Boiler",
            Arm::Punch => "Punch",
            Arm::Scraper => "Scraper",
            Arm::Mixer => "Mixer",
            Arm::Seraph => "Seraph",
            Arm::Storm => "Lightning Rod",
            Arm::Eclipse => "Eclipse",
            Arm::Jack => "Jackhammer",
            Arm::Founder => "Founder's Gloves",
            _ => "Test",
        }
    }
    /// La regola dell'arma, in una frase.
    pub fn what(self) -> &'static str {
        match self {
            Arm::Boiler => "The more you fire, the faster it gets. In the red, every shot goes from body to body.",
            Arm::Punch => "A single shot that opens a corridor through the crowd, up to 45 metres. Pierces armour.",
            Arm::Scraper => "Light swings for as long as you like. Hold right click: the blade grows and shovels everything up and away. Tap it: an overhead smash.",
            Arm::Mixer => "Sprays wet mortar. It clogs whoever it covers, then sets hard: shatter them with anything. Whoever walks into the puddles gets stuck too.",
            Arm::Seraph => "A small flamethrower. Short reach, sets everything alight, burns filth away.",
            Arm::Storm => "Torn off a bell tower. The bolt chains from enemy to enemy for as long as there is one within reach. Leaps further in the rain.",
            Arm::Eclipse => "A black hole that eats whatever it passes through. Right click flips it: a white hole spits it all back out and shoves everyone away. You included.",
            Arm::Jack => "Plant it in the ground: each shock wave is wider and knocks the crowd off its feet. On something big it cracks armour open. You cannot move while it works.",
            Arm::Founder => "Fast punches that splash molten metal on whoever stands behind. Hold right click to grab, then left click crushes, letting go throws.",
            _ => "",
        }
    }
    fn key(self) -> String {
        self.name().to_lowercase().replace([' ', '\''], "-")
    }
    pub fn write(load: [Arm; 3]) -> String {
        load.map(Arm::key).join(" ")
    }
    /// Tre armi da una riga salvata: ciò che non si capisce torna quello di base.
    pub fn read(text: &str) -> [Arm; 3] {
        let mut load = Arm::KIT;
        for w in text.split_whitespace() {
            for (k, s) in Arm::SLOTS.iter().enumerate() {
                load[k] = s.iter().copied().find(|a| a.key() == w).unwrap_or(load[k]);
            }
        }
        load
    }
}
/// La scorta, qualunque arma si porti.
impl super::arms::Kit {
    /// Colpi di riserva e quanti ce ne stanno; niente per chi non ne usa.
    pub fn store(&self, arm: Arm) -> Option<(u32, u32)> {
        match arm {
            Arm::Boiler => Some((self.spare_tank, self.most().0)),
            Arm::Punch => Some((self.spare_drum, self.most().1)),
            _ => {
                let k = arm.nth()?;
                (FEEDS[k].size > 0).then(|| (self.rack.spare[k], FEEDS[k].spare))
            }
        }
    }
    fn shelf(&mut self, arm: Arm) -> Option<&mut u32> {
        match arm {
            Arm::Boiler => Some(&mut self.spare_tank),
            Arm::Punch => Some(&mut self.spare_drum),
            _ => arm.nth().map(|k| &mut self.rack.spare[k]),
        }
    }
    /// Tutte le armi portate hanno la scorta piena, `times` volte tanto.
    pub fn full(&self, times: u32) -> bool {
        self.load.iter().filter_map(|a| self.store(*a)).all(|(n, most)| n >= most * times)
    }
    /// Una delle armi portate è sotto questa parte della scorta.
    pub fn low(&self, part: f32) -> bool {
        self.load.iter().filter_map(|a| self.store(*a)).any(|(n, most)| (n as f32) < most as f32 * part)
    }
    /// Riempie la scorta di ciò che si porta; chi ne ha di più se la tiene.
    pub fn restock(&mut self, times: u32) {
        for a in self.load {
            if let Some((n, most)) = self.store(a) {
                *self.shelf(a).unwrap() = n.max(most * times);
            }
        }
    }
    /// Una cassa: un po' di colpi per ogni arma portata. Dice quanti e per chi.
    pub fn unpack(&mut self) -> Vec<(u32, Arm)> {
        let mut got = vec![];
        for a in self.load {
            let Some((n, most)) = self.store(a) else { continue };
            let gift = match a {
                Arm::Boiler => super::supply::BOX.0,
                Arm::Punch => super::supply::BOX.1,
                _ => a.feed().map_or(0, |f| f.gift),
            };
            let take = gift.min(most.saturating_sub(n));
            *self.shelf(a).unwrap() += take;
            got.push((take, a));
        }
        got
    }
}

/// La malta: velocità e peso di una goccia, quanto è larga dove cade, secondi che resta molle per terra, secondi che tiene
/// chi ha fatto presa.
const LOB: (f32, f32) = (25.0, 13.0);
pub const SPLAT: f32 = 1.0;
pub const WET: f32 = 6.0;
const HOLD: f32 = 7.0;
/// Pozze al più: oltre, sparisce la più vecchia.
const POOLS: usize = 80;
/// Quanta malta prende al secondo chi cammina in una pozza, rispetto a una goccia addosso.
const WADE: f32 = 8.0;
/// Il getto del Serafino.
pub const JET: f32 = 9.0;
/// Il fulmine: portata, quanti ne prende, quanto salta, quanto fa al primo e quanto perde a ogni salto. Perde
/// poco: in mezzo a una folla la attraversa tutta.
const BOLT: (f32, usize, f32) = (34.0, 20, 6.5);
const VOLT: (f32, f32) = (0.36, 0.95);
/// Passi fra un salto e l'altro: il fulmine si deve vedere correre.
const HOP: u32 = 2;
/// Chi è preso e lanciato: la velocità con cui una botta vale uno, e quella del lancio.
const WHIP: f32 = 21.0;
const HURL: f32 = 30.0;
/// Da questa velocità una botta fa male.
const HARD: f32 = 6.0;
/// Il buco nero: raggio che cancella, raggio che tira, secondi di vita, velocità di partenza.
pub const CORE: f32 = 1.35;
pub const PULL: f32 = 11.0;
pub const LIFE: f32 = 3.4;
const DRIFT: f32 = 10.0;
/// Il buco bianco: secondi di vita, quanto ne può tenere in pancia l'arma, quanti ne sputa al più in un decimo, a che velocità.
pub const GLARE: f32 = 2.4;
pub const BELLY: usize = 40;
const SPEW: f32 = 27.0;
/// Il Martello: portata e colpo.
const PICK: f32 = 2.7;
pub const CHISEL: Shot =
    Shot { way: Way::Pierce, radius: 0.24, wide: 0.34, power: 5.0, force: 2.6, pierce: 6.0, crack: 0.7, heat: 0.0 };
/// Le scosse: una ogni tanti colpi, e quanto sono larghe all'inizio e col Martello piantato da `SHAKE.3` secondi.
const SHAKE: (u32, f32, f32, f32) = (5, 2.8, 6.5, 2.6);
/// I Guanti: portata, e pugno.
const PUNCHES: f32 = 2.3;
pub const FIST: Shot =
    Shot { way: Way::Pierce, radius: 0.22, wide: 0.30, power: 1.7, force: 5.5, pierce: 2.0, crack: 0.6, heat: 0.0 };

/// Ciò che l'Eclissi ha mangiato e può risputare.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Meal {
    Flayed,
    Flea,
    /// Un pezzo di qualcosa, di questo materiale.
    Stone(u8),
}
/// Una scarica che sta ancora correndo.
pub struct Chain {
    from: Vec3,
    by: f32,
    seen: Vec<u32>,
    wait: u32,
}
/// Qualcuno preso e tenuto dai Guanti, o scagliato.
#[derive(Clone, Debug)]
pub struct Hold {
    pub id: u32,
    pub at: Vec3,
    pub v: Vec3,
    /// A che distanza da chi tiene.
    pub far: f32,
    pub t: f32,
    /// Secondi prima che un'altra botta conti, e chi ha già travolto da poco.
    numb: f32,
    hit: BTreeMap<u32, u32>,
}
/// Ciò che serve alle armi nuove di chi gioca.
#[derive(Clone, Debug)]
pub struct Rack {
    pub mag: [u32; 6],
    pub spare: [u32; 6],
    half: [f32; 6],
    /// L'Eclissi è girata sul bianco, da quanto, e ciò che ha in pancia.
    pub pale: bool,
    pub flip: f32,
    pub belly: Vec<Meal>,
    pub hold: Option<Hold>,
    /// Da quanto il Martello è piantato in qualcosa; zero se non lo è.
    pub drill: f32,
    /// Di quanto la punta sta più giù dello sguardo, quando davanti non c'è niente e la si pianta a terra.
    pub lean: f32,
    /// Quanti colpi di fila ha dato il Martello, e quanti pugni i Guanti.
    pub blows: u32,
    /// Il grilletto, e il destro, erano già premuti.
    down: bool,
    right: bool,
}
impl Default for Rack {
    fn default() -> Rack {
        Rack {
            mag: FEEDS.map(|f| f.size),
            spare: FEEDS.map(|f| f.spare),
            half: [0.0; 6],
            pale: false,
            flip: 9.0,
            belly: vec![],
            hold: None,
            drill: 0.0,
            lean: 0.0,
            blows: 0,
            down: false,
            right: false,
        }
    }
}
impl Rack {
    /// Chi cambia arma molla tutto.
    pub(super) fn stow(&mut self) {
        (self.hold, self.drill, self.down, self.right) = (None, 0.0, true, true);
    }
    /// Col Martello piantato non si cammina.
    pub fn rooted(&self) -> bool {
        self.drill > 0.0
    }
}

pub enum Sign {
    /// La malta esce, cade (`fresh`: dove non ce n'era), e fa presa addosso a qualcuno.
    Pour { at: Vec3, dir: Vec3 },
    Splat { at: Vec3, fresh: bool },
    Set { at: Vec3 },
    /// Un tratto di fulmine; `first` se parte dall'arma.
    Arc { from: Vec3, to: Vec3, first: bool },
    /// Uno è preso, sbatte, è lanciato.
    Seize { at: Vec3 },
    Bash { at: Vec3, dir: Vec3, hard: f32 },
    Throw { at: Vec3, dir: Vec3 },
    /// Il buco nero si apre, si mangia qualcosa, si chiude.
    Open { at: Vec3 },
    Gulp { at: Vec3, r: f32 },
    Close { at: Vec3 },
    /// Il buco bianco si apre, risputa qualcosa, si chiude.
    Dawn { at: Vec3 },
    Spew { at: Vec3, dir: Vec3 },
    Dusk { at: Vec3 },
    /// Un colpo del Martello, un pugno, una testa schiacciata.
    Drill { at: Vec3, dir: Vec3, m: u8 },
    Jab { at: Vec3, dir: Vec3, big: bool },
    Crush { at: Vec3 },
    /// Il metallo fuso che passa oltre chi è stato colpito, e la scossa del Martello.
    Spatter { at: Vec3, to: Vec3 },
    Quake { at: Vec3, r: f32 },
}

/// Un grumo di malta in volo.
pub struct Lob {
    vel: Vec3,
    /// Quando è uscito: quelli usciti di fila fanno un getto solo.
    pub born: u32,
    pub body: Body,
}
/// Malta molle per terra, e da quanto.
pub struct Splat {
    pub at: Vec3,
    pub t: f32,
}
/// Quanta ne ha addosso qualcuno (a uno fa presa), e da quanto non ne prende.
#[derive(Default)]
pub struct Coat {
    pub much: f32,
    dry: f32,
}
/// Un grosso inchiodato dal Martello: dove, e per quanto.
pub struct Nail {
    id: u32,
    to: Vec3,
    left: f32,
}
pub struct Hole {
    pub at: Vec3,
    pub vel: Vec3,
    pub t: f32,
    /// Bianco: respinge e risputa `meals` invece di mangiare.
    pub pale: bool,
    meals: Vec<Meal>,
    /// Chi l'ha aperto: ciò che mangia finisce nella sua arma.
    owner: usize,
    seen: BTreeMap<u32, u32>,
}
impl Hole {
    /// Quanto è grande adesso ciò che cancella.
    pub fn size(&self) -> f32 {
        let open = (self.t / if self.pale { 0.12 } else { 0.35 }).min(1.0);
        let shut = ((self.life() - self.t) / 0.25).clamp(0.0, 1.0);
        CORE * open * (2.0 - open) * shut
    }
    pub fn life(&self) -> f32 {
        if self.pale { GLARE } else { LIFE }
    }
}
#[derive(Default)]
pub struct Yard {
    pub lobs: Vec<Lob>,
    pub splats: Vec<Splat>,
    pub coats: BTreeMap<u32, Coat>,
    pub nails: Vec<Nail>,
    pub holes: Vec<Hole>,
    pub chains: Vec<Chain>,
    /// Chi vola dopo essere stato scagliato.
    pub thrown: Vec<Hold>,
}
impl Yard {
    pub fn bodies(&self) -> impl Iterator<Item = &Body> {
        self.lobs.iter().map(|l| &l.body)
    }
}

fn blob() -> &'static Grid {
    static ONE: OnceLock<Grid> = OnceLock::new();
    ONE.get_or_init(|| {
        Grid::sculpt(Vec3::splat(-0.16), Vec3::splat(0.16), 0.03, |p| {
            let lumps = 0.012 * ((p.x * 21.0).sin() + (p.y * 17.0 + 1.0).sin() + (p.z * 19.0 + 2.0).sin());
            add((0, 9.0), mat::PLASTER_C, ell(p, Vec3::ZERO, vec3(0.05, 0.045, 0.08)) + lumps)
        })
    })
}
/// Un masso risputato.
fn rock(m: u8) -> Grid {
    Grid::sculpt(Vec3::splat(-0.42), Vec3::splat(0.42), 0.07, |p| {
        let lumps = 0.05 * ((p.x * 9.0).sin() + (p.y * 8.0 + 1.0).sin() + (p.z * 7.0 + 2.0).sin());
        add((0, 9.0), m, ell(p, Vec3::ZERO, vec3(0.30, 0.24, 0.27)) + lumps)
    })
}
fn aim_pose(at: Vec3, dir: Vec3) -> Pose {
    Pose::from_parts(at, Quat::from_rotation_arc(Vec3::NEG_Z, dir))
}

impl World {
    // ------------------------------------------------------------------ in mano

    /// Un passo con una delle armi nuove in mano. Vero sempre: `fire` non deve sparare anche lui.
    pub(super) fn wield(&mut self, i: usize, inp: &Input, out: &mut Out) -> bool {
        let (k, feed) = (inp.arm.nth().unwrap(), inp.arm.feed().unwrap());
        let right = inp.right || inp.heavy;
        let p = &mut self.players[i];
        let r = &mut p.kit.rack;
        let (press, tug) = (inp.fire && !r.down, right && !r.right);
        (r.down, r.right) = (inp.fire, right);
        let mid = p.pos + Vec3::Y;
        if inp.arm == Arm::Eclipse {
            let r = &mut p.kit.rack;
            if tug && p.cd < 0.5 {
                (r.pale, r.flip) = (!r.pale, 0.0);
                p.cd = p.cd.max(0.25);
                out.ev.push(Ev::Sound(Snd::Latch, mid, 0.8));
            }
            // sul bianco non servono colpi: spara ciò che ha mangiato
            if p.kit.rack.pale {
                p.kit.reload = 0.0;
                if press && p.cd <= 0.0 {
                    if p.kit.rack.belly.is_empty() {
                        out.ev.push(Ev::Dry);
                        out.ev.push(Ev::Sound(Snd::Metal, mid, 0.35));
                        return true;
                    }
                    (p.cd, p.since_shot) = (feed.pause, 0.0);
                    let meals = std::mem::take(&mut p.kit.rack.belly);
                    let (muzzle, dir, _) = self.sights(i, inp);
                    self.open_hole(i, muzzle, dir, Some(meals), out);
                }
                return true;
            }
        }
        if feed.size > 0 {
            let endless = p.kit.endless;
            let spare = if endless { u32::MAX } else { p.kit.rack.spare[k] };
            let had = p.kit.rack.mag[k];
            if p.kit.reload > 0.0 {
                p.kit.reload -= DT;
                if p.kit.reload <= 0.0 {
                    let n = (feed.size - had).min(spare);
                    p.kit.rack.mag[k] += n;
                    if !endless {
                        p.kit.rack.spare[k] -= n;
                    }
                    out.ev.push(Ev::Sound(Snd::Latch, mid, 1.0));
                }
                p.kit.rack.half[k] = p.kit.reload.max(0.0);
                return true;
            }
            if had == 0 && spare == 0 {
                if inp.fire && !p.kit.dry {
                    out.ev.push(Ev::Dry);
                    out.ev.push(Ev::Sound(Snd::Metal, mid, 0.35));
                }
                p.kit.dry = inp.fire;
                return true;
            }
            // il colpo appena partito finisce il suo rinculo prima che la mano vada alla ricarica
            if (had == 0 && p.cd <= 0.0) || inp.reload && had < feed.size && spare > 0 {
                let half = std::mem::take(&mut p.kit.rack.half[k]);
                p.kit.reload = if half > 0.0 { half.max(0.3) } else { feed.reload };
                out.ev.push(Ev::Sound(Snd::Drum, mid, 1.0));
                return true;
            }
            if !inp.fire || had == 0 || p.cd > 0.0 {
                return true;
            }
            (p.cd, p.since_shot) = (feed.pause, 0.0);
            p.kit.rack.half[k] = 0.0;
            p.kit.rack.mag[k] -= 1;
            let (muzzle, dir, to) = self.sights(i, inp);
            match inp.arm {
                Arm::Mixer => self.pour(muzzle, dir, out),
                Arm::Seraph => self.breathe_fire(i, muzzle, dir, out),
                Arm::Storm => self.strike_chain(muzzle, dir, to, out),
                _ => self.open_hole(i, muzzle, dir, None, out),
            }
            return true;
        }
        match inp.arm {
            Arm::Jack => self.hammer(i, inp, out),
            _ => self.box_(i, inp, tug, right, out),
        }
        true
    }

    /// Dalla bocca dell'arma verso ciò che sta sotto il mirino: bocca, direzione, punto.
    fn sights(&self, i: usize, inp: &Input) -> (Vec3, Vec3, Vec3) {
        let p = &self.players[i];
        let (muzzle, eye) = (World::muzzle(p), p.pos + Vec3::Y * 1.62);
        let d = inp.ray_d.normalize_or(Vec3::NEG_Z);
        let skip = (eye - inp.ray_o).dot(d).max(0.0);
        let (t, ..) = self.look(inp.ray_o + d * skip, d, 260.0);
        let to = inp.ray_o + d * (skip + t);
        // troppo vicino la bocca è già oltre: si va dritti
        let dir = if to.distance(eye) < 1.6 { d } else { (to - muzzle).normalize_or(d) };
        (muzzle, dir, to)
    }
    /// Cosa ferma un corpo che va da `o` verso `d`: terra e strutture, non i nemici.
    fn barrier(&self, o: Vec3, d: Vec3, max: f32) -> Option<(f32, Target, Vec3, u8)> {
        let mut best = self.soil.raycast(o, d, max).map(|t| {
            let at = o + d * t;
            (t, Target::Ground, self.soil.normal(at), self.soil.flesh(at).unwrap_or(mat::MORTAR))
        });
        for (i, w) in self.props.along(o, d, max) {
            let far = best.map_or(max, |b| b.0);
            if let Some(h) = voxel::raycast_world(&w.body.grid, &w.body.pose, o, d, far) {
                let m = w.body.grid.get(h.cell);
                if matter::firm(m) {
                    best = Some((h.t, Target::Prop(i), w.body.pose.rotation * h.normal, m));
                }
            }
        }
        best
    }
    fn open_sight(&self, a: Vec3, b: Vec3) -> bool {
        let l = a.distance(b);
        self.barrier(a, (b - a).normalize_or(Vec3::Y), (l - 0.3).max(0.05)).is_none()
    }
    /// Ferisce uno qualunque con un'arma e se lo ricorda. La Macina no: da lontano la aprono solo i suoi tendini.
    fn hurt_foe(&mut self, foe: Foe, by: f32, dir: Vec3, force: f32, out: &mut Out) {
        self.touch(foe.id);
        if !matches!(foe.who, Who::Wheel(_) | Who::Soldier(_)) {
            self.harm(foe, by, dir, force, out);
        }
    }

    // ------------------------------------------------------------------ betoniera

    /// Una goccia dello spruzzo.
    fn pour(&mut self, at: Vec3, dir: Vec3, out: &mut Out) {
        self.ids += 1;
        let r = &mut self.rng;
        let d = (dir + vec3(r.s(), r.s(), r.s()) * 0.024).normalize_or(dir);
        let vel = d * LOB.0 * (1.0 + 0.03 * r.s()) + Vec3::Y * 1.2;
        let body = Body::new(self.ids, blob().clone(), aim_pose(at, d));
        self.yard.lobs.push(Lob { vel, born: self.tick, body });
        out.ev.push(Ev::Rack(Sign::Pour { at, dir: d }));
        if self.tick % 9 < 3 {
            out.ev.push(Ev::Sound(Snd::Whoosh, at, 0.4));
        }
    }
    fn run_lobs(&mut self, out: &mut Out) {
        for mut l in std::mem::take(&mut self.yard.lobs) {
            l.body.prev = l.body.pose;
            l.vel.y -= LOB.1 * DT;
            let (o, d) = (l.body.pose.translation, l.vel.normalize_or(Vec3::NEG_Y));
            let far = l.vel.length() * DT;
            let (t, target, ..) = self.look(o, d, far + 0.1);
            if target == Target::Nothing && o.y > -60.0 {
                l.body.pose = aim_pose(o + d * far, d);
                self.yard.lobs.push(l);
                continue;
            }
            self.splat(o + d * t, out);
        }
    }
    /// Malta addosso a qualcuno: `by` è quante gocce. Chi è già duro non ne prende altra.
    fn smear(&mut self, f: &Foe, by: f32) {
        let each = match f.who {
            Who::Flayed(k) if self.pack[k].still <= 0.0 => 0.16,
            Who::Flea(k) if self.fleas[k].still <= 0.0 => 0.50,
            Who::Hoarder(k) if self.hoard[k].still <= 0.0 => 0.035,
            Who::Otre(_) | Who::Kite(_) => 0.14,
            _ => return,
        };
        let c = self.yard.coats.entry(f.id).or_default();
        c.much += each * by;
        c.dry = 0.0;
    }
    fn splat(&mut self, at: Vec3, out: &mut Out) {
        for f in self.foes() {
            if f.at.distance(at) < 0.7 + f.r {
                self.touch(f.id);
                self.smear(&f, 1.0);
            }
        }
        // quel che cade a terra ci resta: dove ce n'è già, torna fresca
        let foot = self.soil.on(at);
        let low = at.y - foot.y < 1.3;
        let old = self.yard.splats.iter_mut().find(|s| s.at.distance(foot) < SPLAT * 0.8);
        let fresh = low && old.is_none();
        if let Some(s) = old.filter(|_| low) {
            s.t = 0.0;
        }
        if fresh {
            if self.yard.splats.len() >= POOLS {
                self.yard.splats.remove(0);
            }
            self.yard.splats.push(Splat { at: foot, t: 0.0 });
            // la malta si porta via lo sporco che copre
            let got = self.scour(foot, SPLAT, Vec3::Y, 1.5, |c| 0.9 - 0.4 * c.distance(foot), out);
            self.reward(got.shut);
        }
        out.ev.push(Ev::Rack(Sign::Splat { at: if fresh { foot } else { at }, fresh }));
        if self.tick % 8 < 3 {
            out.ev.push(Ev::Sound(Snd::Splat, at, 0.5));
        }
    }
    fn run_splats(&mut self, out: &mut Out) {
        self.yard.splats.iter_mut().for_each(|s| s.t += DT);
        self.yard.splats.retain(|s| s.t < WET);
        const BEAT: u32 = 6;
        if self.tick % BEAT == 0 && !self.yard.splats.is_empty() {
            for f in self.foes() {
                let wet = |s: &Splat| flat(f.at - s.at).length() < SPLAT + f.r * 0.5 && (f.at.y - s.at.y).abs() < 1.2 + f.r;
                if self.yard.splats.iter().any(wet) {
                    self.smear(&f, WADE * BEAT as f32 * DT);
                }
            }
        }
        let mut coats = std::mem::take(&mut self.yard.coats);
        coats.retain(|id, c| {
            let Some(f) = self.foe(*id) else { return false };
            c.dry += DT;
            if c.dry > 1.5 {
                c.much -= 0.3 * DT;
            }
            if c.much >= 1.0 {
                out.ev.push(Ev::Rack(Sign::Set { at: f.at }));
                out.ev.push(Ev::Sound(Snd::Crack, f.at, 0.5));
                self.salt(f, HOLD);
                return false;
            }
            // finché è molle impasta le zampe
            let k = 1.0 - 0.16 * (0.3 + c.much);
            match f.who {
                Who::Flayed(n) => self.pack[n].vel *= k,
                Who::Flea(n) => self.fleas[n].vel *= k,
                Who::Hoarder(n) => self.hoard[n].vel *= k,
                Who::Kite(n) => self.kites[n].vel = self.kites[n].vel * 0.95 - Vec3::Y * 0.15,
                Who::Otre(n) => self.otri[n].vel = self.otri[n].vel * 0.95 - Vec3::Y * 0.2,
                _ => {}
            }
            c.much > 0.0
        });
        self.yard.coats = coats;
    }

    // ------------------------------------------------------------------ martello

    /// I grossi inchiodati dalla punta restano dove sono.
    fn run_nails(&mut self) {
        for mut n in std::mem::take(&mut self.yard.nails) {
            let Some(f) = self.foe(n.id) else { continue };
            let Who::Hoarder(k) = f.who else { continue };
            (self.hoard[k].vel, self.hoard[k].pos) = (Vec3::ZERO, n.to);
            n.left -= DT;
            if n.left > 0.0 {
                self.yard.nails.push(n);
            }
        }
    }

    // ------------------------------------------------------------------- serafino

    fn breathe_fire(&mut self, i: usize, at: Vec3, dir: Vec3, out: &mut Out) {
        if self.tick % 15 < 3 {
            out.ev.push(Ev::Sound(Snd::Flame, at, 1.0));
        }
        let mut end = at + dir * JET;
        for n in 0..4 {
            let r = &mut self.rng;
            let d = if n == 0 { dir } else { (dir + vec3(r.s(), r.s() * 0.6, r.s()) * 0.13).normalize_or(dir) };
            let (t, target, nn, m) = self.raycast(at, d, JET);
            if n == 0 {
                end = at + d * t;
            }
            if target == Target::Nothing {
                continue;
            }
            let hit = at + d * t;
            self.land(target, hit, d, nn, m, &Shot { heat: 0.6, power: FLAME.power * 2.0, ..FLAME }, out);
            // e chi sta nel getto arde, non solo dove la fiamma lo tocca
            if let Some(f) = self.foes().into_iter().filter(|f| f.at.distance(hit) < f.r + 0.35).min_by(|a, b| a.at.distance(hit).total_cmp(&b.at.distance(hit))) {
                self.hurt_foe(f, 0.006, d, 0.1, out);
            }
            // il fuoco asciuga lo sporco
            if target == Target::Ground && self.dirt(hit) > 0.0 {
                let got = self.scour(hit, 0.9, Vec3::Y, 1.2, |c| 0.16 * (1.0 - c.distance(hit) / 0.9), out);
                self.reward(got.shut);
            }
        }
        out.ev.push(Ev::Jet { player: i, to: end });
    }

    // ---------------------------------------------------------------- parafulmine

    fn strike_chain(&mut self, at: Vec3, dir: Vec3, to: Vec3, out: &mut Out) {
        out.ev.push(Ev::Sound(Snd::Crack, at, 1.2));
        let first = (self.foes().into_iter())
            .filter(|f| {
                let d = f.at - at;
                let l = d.length();
                l < BOLT.0 && d.normalize_or(dir).dot(dir) > (0.05 + f.r / l.max(1.0)).min(0.6).cos()
            })
            .filter(|f| self.open_sight(at, f.at))
            .min_by(|a, b| {
                let off = |f: &Foe| (f.at - at).cross(dir).length() + 0.04 * f.at.distance(at);
                off(a).total_cmp(&off(b))
            });
        let Some(first) = first else {
            let (t, target, n, m) = self.raycast(at, dir, at.distance(to).min(BOLT.0) + 0.5);
            let hit = at + dir * t;
            out.ev.push(Ev::Rack(Sign::Arc { from: at, to: hit, first: true }));
            let shot = Shot { way: Way::Pierce, radius: 0.16, wide: 0.2, power: 2.0, force: 2.0, pierce: 1.5, crack: 0.5, heat: 0.0 };
            self.land(target, hit, dir, n, m, &shot, out);
            if target == Target::Ground {
                self.meadow.kindle(hit, 0.3);
            }
            return;
        };
        self.zap(at, first, VOLT.0, true, dir, out);
        self.yard.chains.push(Chain { from: first.at, by: VOLT.0 * VOLT.1, seen: vec![first.id], wait: HOP });
    }
    fn zap(&mut self, from: Vec3, f: Foe, by: f32, first: bool, dir: Vec3, out: &mut Out) {
        out.ev.push(Ev::Rack(Sign::Arc { from, to: f.at, first }));
        let d = (f.at - from).normalize_or(dir);
        if let Who::Flayed(k) = f.who {
            self.pack[k].jolt(&mut self.rng, out);
        }
        self.hurt_foe(f, by, d, 1.4, out);
    }
    /// Le scariche ancora in corsa: ogni pochi passi un salto sul più vicino che non hanno ancora preso.
    fn run_chains(&mut self, out: &mut Out) {
        // sotto la pioggia salta più lontano
        let leap = BOLT.2 * (1.0 + 0.5 * self.air.rain);
        for mut c in std::mem::take(&mut self.yard.chains) {
            c.wait -= 1;
            if c.wait > 0 {
                self.yard.chains.push(c);
                continue;
            }
            let mut next: Vec<Foe> = self.foes().into_iter().filter(|f| !c.seen.contains(&f.id) && f.at.distance(c.from) < leap + f.r).collect();
            next.sort_by(|a, b| a.at.distance(c.from).total_cmp(&b.at.distance(c.from)));
            let Some(f) = next.into_iter().take(4).find(|f| self.open_sight(c.from, f.at)) else { continue };
            self.zap(c.from, f, c.by, false, Vec3::Y, out);
            if c.seen.len() % 3 == 0 {
                out.ev.push(Ev::Sound(Snd::Crack, f.at, 0.5));
            }
            (c.from, c.by, c.wait) = (f.at, c.by * VOLT.1, HOP);
            c.seen.push(f.id);
            if c.seen.len() < BOLT.1 {
                self.yard.chains.push(c);
            }
        }
    }

    // ------------------------------------------------------- tenere qualcuno per aria

    /// Dà a chi è preso la velocità `want`, con quanta forza dice `pull` (zero: è stato lanciato, va per conto suo).
    /// Ciò che trova in mezzo lo sbatte.
    /// Falso quando non c'è più niente da tenere. Dice anche quante botte ha dato.
    fn carry(&mut self, h: &mut Hold, want: Vec3, pull: f32, out: &mut Out) -> (bool, u32) {
        h.t += DT;
        h.numb -= DT;
        let Some(f) = self.foe(h.id) else { return (false, 0) };
        // pesa: la mano tira, lui ci arriva con un attimo di ritardo
        h.v += (want - h.v) * (1.0 - (-pull * DT).exp());
        let mut bumps = 0;
        let speed = h.v.length();
        let d = h.v.normalize_or(Vec3::Y);
        let stop = self.barrier(f.at, d, f.r + speed * DT + 0.12);
        if let Some((t, target, n, m)) = stop {
            // conta quanto ci va contro: trascinarlo per terra non è sbatterlo
            let into = -h.v.dot(n);
            if into > HARD && h.numb <= 0.0 {
                let at = f.at + d * t;
                bumps += 1;
                h.numb = 0.16;
                let hard = into / WHIP;
                out.ev.push(Ev::Rack(Sign::Bash { at, dir: d, hard }));
                out.ev.push(Ev::Thud(at, into * 0.5));
                out.ev.push(Ev::Sound(Snd::Flesh, at, 1.0));
                let ram = Shot { way: Way::Pierce, radius: 0.5, wide: 0.55, power: 5.0 * hard, force: 9.0 * hard, pierce: 2.6, crack: 0.9, heat: 0.0 };
                if target != Target::Ground || self.soil.flesh(at).is_some() {
                    self.land(target, at, d, n, m, &ram, out);
                }
                let got = self.scour(at, 1.2, d.reflect(n), 4.0, |_| 0.7 * hard, out);
                self.reward(got.shut);
                self.crumble_foe(f, 0.20 * hard, d, out);
            }
            // rimbalza via dalla superficie
            h.v -= n * h.v.dot(n).min(0.0) * 1.35;
        }
        if speed > HARD {
            for o in self.foes() {
                if o.id == h.id || o.at.distance(f.at) > o.r + f.r + 0.35 || (o.at - f.at).dot(d) < -0.2 {
                    continue;
                }
                if h.hit.get(&o.id).is_some_and(|t| self.tick < t + 24) {
                    continue;
                }
                h.hit.insert(o.id, self.tick);
                bumps += 1;
                let hard = speed / WHIP;
                out.ev.push(Ev::Rack(Sign::Bash { at: o.at, dir: d, hard }));
                out.ev.push(Ev::Sound(Snd::Flesh, o.at, 1.0));
                self.fling(o, h.v * 0.7 + Vec3::Y * 3.0, out);
                self.hurt_foe(o, 0.55 * hard, d, 2.5, out);
                if let Some(f) = self.foe(h.id) {
                    self.crumble_foe(f, 0.06 * hard, d, out);
                }
            }
        }
        let Some(f) = self.foe(h.id) else { return (false, bumps) };
        h.at = f.at;
        match f.who {
            Who::Flayed(k) => self.pack[k].lift(h.v),
            Who::Flea(k) => self.fleas[k].lift(h.v),
            _ => return (false, bumps),
        }
        (true, bumps)
    }
    /// Una botta a chi è tenuto: resta intero finché ce la fa, poi si sgretola.
    fn crumble_foe(&mut self, f: Foe, by: f32, dir: Vec3, out: &mut Out) {
        let last = match f.who {
            Who::Flayed(k) => self.pack[k].pool - by <= 0.03,
            // una pulce regge due o tre botte: serve da mazza, non da proiettile
            Who::Flea(_) if by < 0.12 => return,
            _ => true,
        };
        self.hurt_foe(f, by, dir, if last { 7.0 } else { 2.0 }, out);
    }
    /// Chi si può prendere: piccoli e medi, il più vicino a dove si guarda.
    fn prey(&self, o: Vec3, dir: Vec3, far: f32, wide: f32) -> Option<Foe> {
        (self.foes().into_iter())
            .filter(|f| match f.who {
                Who::Flayed(k) => self.pack[k].still <= 0.0,
                Who::Flea(k) => !self.fleas[k].held() && self.fleas[k].still <= 0.0,
                _ => false,
            })
            .filter(|f| {
                let d = f.at - o;
                let l = d.length();
                l < far && d.normalize_or(dir).dot(dir) > (wide + f.r / l.max(0.7)).min(1.3).cos() && self.open_sight(o, f.at)
            })
            .min_by(|a, b| {
                // a parità di mira conviene il medio, che pesa di più
                let off = |f: &Foe| (f.at - o).cross(dir).length() + 0.05 * f.at.distance(o) - f.r * 0.5;
                off(a).total_cmp(&off(b))
            })
    }
    /// Lo scaglia: da lì in poi è un proiettile, e chi trova lo travolge.
    fn hurl(&mut self, mut h: Hold, dir: Vec3, speed: f32, out: &mut Out) {
        let Some(f) = self.foe(h.id) else { return };
        out.ev.push(Ev::Rack(Sign::Throw { at: f.at, dir }));
        out.ev.push(Ev::Sound(Snd::Whoosh, f.at, 1.3));
        (h.v, h.t, h.far) = (dir * speed, 0.0, 0.0);
        h.hit.clear();
        self.yard.thrown.push(h);
    }

    // --------------------------------------------------------------------- eclissi

    fn open_hole(&mut self, owner: usize, at: Vec3, dir: Vec3, meals: Option<Vec<Meal>>, out: &mut Out) {
        let at = at + dir * 1.2;
        let pale = meals.is_some();
        out.ev.push(Ev::Rack(if pale { Sign::Dawn { at } } else { Sign::Open { at } }));
        out.ev.push(Ev::Sound(Snd::Whoosh, at, 1.6));
        self.yard.holes.push(Hole { at, vel: dir * DRIFT, t: 0.0, pale, meals: meals.unwrap_or_default(), owner, seen: BTreeMap::new() });
    }
    fn run_holes(&mut self, out: &mut Out) {
        for mut h in std::mem::take(&mut self.yard.holes) {
            h.t += DT;
            // rallenta: parte come un colpo e finisce quasi fermo
            h.vel *= 1.0 - 0.55 * DT;
            h.at += h.vel * DT;
            if h.t >= h.life() {
                out.ev.push(Ev::Rack(if h.pale { Sign::Dusk { at: h.at } } else { Sign::Close { at: h.at } }));
                out.ev.push(Ev::Sound(Snd::Boom, h.at, 0.6));
                continue;
            }
            if h.pale { self.vent_hole(&mut h, out) } else { self.feed_hole(&mut h, out) }
            self.yard.holes.push(h);
        }
    }
    /// Il buco bianco: il contrario dell'altro. Allontana tutto, e risputa a uno a uno quelli che aveva mangiato.
    fn vent_hole(&mut self, h: &mut Hole, out: &mut Out) {
        // in terra non ci entra: ci rimbalza
        if let Some((_, _, n, _)) = self.barrier(h.at, h.vel.normalize_or(Vec3::Y), CORE + h.vel.length() * DT) {
            h.vel -= n * h.vel.dot(n).min(0.0) * 1.6;
        }
        let at = h.at;
        let foes = self.foes();
        for f in &foes {
            let d = f.at - at;
            let l = d.length();
            if l > PULL {
                continue;
            }
            self.touch(f.id);
            let k = 1.0 - l / PULL;
            let away = (flat(d).normalize_or(Vec3::X) + Vec3::Y * 0.35).normalize();
            // chi vola già addosso agli altri non si tocca
            if self.yard.thrown.iter().any(|t| t.id == f.id) {
                continue;
            }
            match f.who {
                Who::Flayed(n) => self.pack[n].lift(away * (5.0 + 15.0 * k)),
                Who::Flea(n) if !self.fleas[n].held() || l < PULL * 0.5 => self.fleas[n].lift(away * (6.0 + 18.0 * k)),
                Who::Hoarder(n) => self.hoard[n].shove(away * (2.0 + 8.0 * k) * DT * 6.0),
                Who::Otre(n) => self.otri[n].vel += away * 30.0 * k * DT,
                Who::Kite(n) => self.kites[n].vel += away * 26.0 * k * DT,
                _ => {}
            }
        }
        for k in (0..self.chunks.len()).rev() {
            let b = &self.phys.bodies[self.chunks[k].rb];
            let (d, v, mass) = (b.center_of_mass() - at, b.linvel(), b.mass());
            let l = d.length();
            if l < PULL && mass < 900.0 && v.length() < 20.0 {
                self.kick(k, v + d.normalize_or(Vec3::Y) * 40.0 * (1.0 - l / PULL) * DT);
            }
        }
        // spinge via anche chi l'ha aperto: non fa male, e a saperlo usare è un salto
        for p in &mut self.players {
            let d = p.pos + Vec3::Y - at;
            let l = d.length();
            if p.hp > 0.0 && l < PULL * 0.75 {
                p.vel += d.normalize_or(Vec3::Y) * 46.0 * (1.0 - l / (PULL * 0.75)) * DT;
            }
        }
        // ne sputa uno ogni pochi passi, di più se ne ha tanti: finisce sempre prima di chiudersi
        let beat = (h.t / DT).round() as u32;
        let each = (((GLARE - 0.5) / DT) as u32 / (h.meals.len() as u32).max(1)).clamp(1, 5);
        if beat < 7 || beat % each != 0 {
            return;
        }
        let Some(meal) = h.meals.pop() else { return };
        // addosso a qualcuno, a turno fra i più vicini; se non c'è nessuno, dove capita
        let mut near: Vec<&Foe> = foes.iter().filter(|f| f.at.distance(at) < 24.0 && !self.yard.thrown.iter().any(|t| t.id == f.id)).collect();
        near.sort_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)));
        let n = h.meals.len();
        let wild = vec3(self.rng.s(), 0.25 + 0.3 * self.rng.s(), self.rng.s()).normalize_or(Vec3::Y);
        let dir = if near.is_empty() { wild } else { ((near[n % near.len().min(8)].at - at).normalize_or(wild) + wild * 0.10).normalize() };
        let from = at + dir * (CORE + 0.3);
        out.ev.push(Ev::Rack(Sign::Spew { at: from, dir }));
        out.ev.push(Ev::Sound(Snd::Whoosh, from, 0.7));
        let yaw = (-dir.x).atan2(-dir.z);
        let id = match meal {
            Meal::Flayed => {
                self.spawn_flayed(from, yaw, super::Mode::Fight);
                let f = self.pack.last_mut().unwrap();
                // ne esce mezzo digerito: alla prima botta si sfascia
                f.pool = 0.05;
                f.burst_out((from.y - f.pos.y).max(0.3), dir * SPEW);
                f.id
            }
            Meal::Flea => {
                let k = self.spawn_flea(from, yaw, super::Mode::Fight);
                let f = &mut self.fleas[k];
                f.burst_out((from.y - f.pos.y).max(0.2), dir * SPEW);
                f.id
            }
            Meal::Stone(m) => {
                self.spawn_chunk(rock(m), aim_pose(from, dir), dir * SPEW, wild * 9.0, 0);
                // il sasso corre, e chi trova per primo sulla strada se lo prende
                let hit = (near.iter()).filter(|f| (f.at - from).cross(dir).length() < f.r + 0.4 && (f.at - from).dot(dir) > 0.0).map(|f| f.id).next();
                if let Some(f) = hit.and_then(|id| self.foe(id)) {
                    self.hurt_foe(f, 0.45, dir, 5.0, out);
                }
                return;
            }
        };
        self.yard.thrown.push(Hold { id, at: from, v: dir * SPEW, far: 0.0, t: 0.0, numb: 0.0, hit: BTreeMap::new() });
    }
    fn stash(&mut self, i: usize, m: Meal) {
        if let Some(b) = self.players.get_mut(i).map(|p| &mut p.kit.rack.belly).filter(|b| b.len() < BELLY) {
            b.push(m);
        }
    }
    fn feed_hole(&mut self, h: &mut Hole, out: &mut Out) {
        let (at, r) = (h.at, h.size());
        let side = Vec3::Y;
        // a spirale verso il centro, sempre più forte
        let draw = |p: Vec3, most: f32| {
            let d = at - p;
            let l = d.length().max(0.1);
            let k = (1.0 - l / PULL).max(0.0);
            (d / l + side.cross(d / l) * 0.35 * (l / PULL)) * most * (0.25 + 0.75 * k * k) * (h.t / 0.4).min(1.0)
        };
        for f in self.foes() {
            let l = f.at.distance(at);
            if l > PULL {
                continue;
            }
            self.touch(f.id);
            let gone = l < r + f.r * 0.7;
            match f.who {
                Who::Flayed(k) if gone => {
                    self.pack[k].vanish();
                    self.stash(h.owner, Meal::Flayed);
                    out.ev.push(Ev::Rack(Sign::Gulp { at: f.at, r: f.r }));
                }
                Who::Flea(k) if gone => {
                    self.fleas[k].vanish();
                    self.stash(h.owner, Meal::Flea);
                    out.ev.push(Ev::Rack(Sign::Gulp { at: f.at, r: f.r }));
                }
                Who::Flayed(k) => self.pack[k].lift(draw(f.at, 17.0)),
                Who::Flea(k) if !self.fleas[k].held() || l < PULL * 0.5 => self.fleas[k].lift(draw(f.at, 20.0)),
                // al grosso strappa la corazza un pezzo per volta
                Who::Hoarder(k) => {
                    self.hoard[k].shove(draw(f.at, 9.0) * DT * 6.0);
                    if l < r + f.r + 0.6 && h.seen.get(&f.id).is_none_or(|t| self.tick > t + 15) {
                        h.seen.insert(f.id, self.tick);
                        self.hurt_foe(f, 0.6, (at - f.at).normalize_or(Vec3::Y), 4.0, out);
                    }
                }
                Who::Otre(k) => {
                    self.otri[k].vel += draw(f.at, 26.0) * DT;
                    if gone {
                        self.hurt_foe(f, 9.0, Vec3::Y, 2.0, out);
                    }
                }
                Who::Kite(k) => {
                    self.kites[k].vel += draw(f.at, 20.0) * DT;
                    if gone && h.seen.insert(f.id, self.tick).is_none() {
                        self.hurt_foe(f, 2.0, Vec3::Y, 2.0, out);
                    }
                }
                _ => {}
            }
        }
        // i detriti ci cadono dentro
        let mut ate = 0;
        for k in (0..self.chunks.len()).rev() {
            let b = &self.phys.bodies[self.chunks[k].rb];
            let (c, v, mass) = (b.center_of_mass(), b.linvel(), b.mass());
            let l = c.distance(at);
            if l < r * 0.9 + 0.2 && ate < 10 {
                ate += 1;
                let m = self.chunks[k].main;
                self.remove_chunk(k);
                self.stash(h.owner, Meal::Stone(m));
                out.ev.push(Ev::Rack(Sign::Gulp { at: c, r: 0.25 }));
            } else if l < PULL && mass < 900.0 {
                let to = draw(c, 20.0);
                self.kick(k, v + (to - v) * 0.12);
            }
        }
        // ciò che attraversa sparisce; quel che si stacca attorno gli va dietro
        let beat = (h.t / DT).round() as u32;
        if beat % 5 == 0 && r > 0.4 {
            let wide = r + 0.25;
            let mut lost = vec![];
            self.erase(at, wide, &mut lost, out);
            if let Some(m) = lost.first() {
                self.stash(h.owner, Meal::Stone(*m));
                out.ev.push(Ev::Rack(Sign::Gulp { at, r: 0.8 }));
            }
        }
        if beat % 12 == 0 && r > 0.4 {
            if self.soil.room(at) < r {
                let low = self.soil.on(at);
                self.crater(if at.y < low.y { low } else { at }, (r * 1.15, 0.55), out);
            }
            let bite = Shot { way: Way::Pierce, radius: 0.9, wide: 0.9, power: 9.0, force: 5.0, pierce: 9.0, crack: 0.0, heat: 0.0 };
            self.maul_throats(at, r, &bite, 2, out);
            self.blast_portals(at, r + 0.4, &bite, out);
            self.gore_hulk(at, h.vel.normalize_or(Vec3::NEG_Z), &bite, out);
            let got = self.scour(at, 3.2, Vec3::Y, 5.0, |c| 1.4 - 0.3 * c.distance(at), out);
            self.reward(got.shut);
        }
        // tira anche chi l'ha aperto: starci dentro costa caro
        for i in 0..self.players.len() {
            let p = &mut self.players[i];
            let d = at - (p.pos + Vec3::Y);
            let l = d.length();
            if p.hp <= 0.0 || l > PULL * 0.75 {
                continue;
            }
            p.vel += flat(d).normalize_or_zero() * 9.0 * (1.0 - l / (PULL * 0.75)) * DT;
            if l < r + 0.3 && h.seen.get(&(u32::MAX - i as u32)).is_none_or(|t| self.tick > t + 40) {
                h.seen.insert(u32::MAX - i as u32, self.tick);
                self.bruise(i, -flat(d).normalize_or(Vec3::X) * 9.0 + Vec3::Y * 3.0, 40.0, out);
            }
        }
    }
    /// Toglie dalle strutture i cubetti dentro la sfera, senza lasciarne i pezzi.
    fn erase(&mut self, at: Vec3, r: f32, lost: &mut Vec<u8>, out: &mut Out) {
        let throats: Vec<u32> = self.nests.iter().flat_map(|n| &n.throats).filter(|g| g.alive).map(|g| g.prop).collect();
        let near: Vec<u32> = self.props.near(at, r + 1.0).map(|p| p.body.id).filter(|id| !throats.contains(id)).collect();
        for id in near {
            let Some(w) = self.props.iter().position(|p| p.body.id == id) else { continue };
            let b = &self.props[w].body;
            let (g, c) = (&b.grid, b.pose.inverse_transform_point(at));
            let mut cells: Vec<usize> = vec![];
            let lo = ((c - r - g.origin) / g.size).floor().as_ivec3().max(bevy::math::IVec3::ZERO);
            let hi = ((c + r - g.origin) / g.size).ceil().as_ivec3().min(g.dims - 1);
            for z in lo.z..=hi.z {
                for y in lo.y..=hi.y {
                    for x in lo.x..=hi.x {
                        let q = bevy::math::ivec3(x, y, z);
                        if g.get(q) != 0 && g.center(q).distance(c) < r {
                            cells.extend(g.idx(q));
                        }
                    }
                }
            }
            if cells.is_empty() {
                continue;
            }
            let g = &mut self.props[w].body.grid;
            lost.push(g.cells[cells[0]]);
            cells.into_iter().for_each(|i| _ = g.remove(i));
            if self.props[w].body.grid.count == 0 {
                self.crumble(w, out);
            } else {
                self.ask(w, at);
            }
        }
    }

    // ------------------------------------------------------------------- martello

    /// Finché si tiene premuto lavora: pianta la punta in ciò che ha davanti e ci resta.
    fn hammer(&mut self, i: usize, inp: &Input, out: &mut Out) {
        let p = &mut self.players[i];
        if !inp.fire || !p.grounded {
            (p.kit.rack.drill, p.kit.rack.blows, p.kit.rack.lean) = (0.0, 0, 0.0);
            return;
        }
        p.kit.rack.drill += DT;
        p.since_shot = 0.0;
        let eye = p.pos + Vec3::Y * 1.45;
        // la punta ci mette un attimo ad arrivare
        if p.kit.rack.drill < 0.22 || p.cd > 0.0 {
            return;
        }
        p.cd = Arm::Jack.feed().unwrap().pause;
        p.kit.rack.blows += 1;
        let (blows, deep) = (p.kit.rack.blows, p.kit.rack.drill);
        let d = inp.ray_d.normalize_or(Vec3::NEG_Z);
        // chi sta quasi davanti viene preso: la punta è una sola ma larga un palmo
        let near = (self.foes().into_iter())
            .filter(|f| {
                let v = f.at - eye;
                let l = v.length();
                l < PICK + f.r * 0.6 && v.normalize_or(d).dot(d) > (0.22 + f.r / l.max(0.7)).min(1.2).cos()
            })
            .min_by(|a, b| a.at.distance(eye).total_cmp(&b.at.distance(eye)));
        let d = near.filter(|f| f.r < 1.0).map_or(d, |f| (f.at - eye).normalize_or(d));
        // piantata, la punta affonda nel buco che si è fatta: se no dopo due secondi batterebbe nel vuoto
        let sunk = PICK + 0.4 + (deep - 0.5).clamp(0.0, 0.8);
        let (mut d, mut hit) = (d, self.raycast(eye, d, sunk));
        let mut lean = 0.0;
        if hit.1 == Target::Nothing {
            // davanti non c'è niente: si pianta a terra da sé, così si può guardare la folla e non i propri piedi
            let foot = self.soil.on(self.players[i].pos + flat(d).normalize_or(Vec3::NEG_Z) * 1.2);
            let down = (foot - eye).normalize_or(Vec3::NEG_Y);
            lean = (d.y.asin() - down.y.asin()).max(0.0);
            (d, hit) = (down, self.raycast(eye, down, sunk));
        }
        self.players[i].kit.rack.lean = lean;
        let (t, target, n, m) = hit;
        let at = eye + d * t;
        if target == Target::Nothing {
            return;
        }
        out.ev.push(Ev::Rack(Sign::Drill { at, dir: d, m }));
        // nella carne si fa strada piano: il tempo che ci vuole è il rischio che si corre
        let soft = Shot { radius: 0.17, wide: 0.24, power: 2.4, ..CHISEL };
        let shot = if matches!(target, Target::Hoarder(..) | Target::Flayed(..)) { soft } else { CHISEL };
        self.land(target, at, d, n, m, &shot, out);
        match target {
            Target::Flayed(k, _) if k < self.pack.len() && self.pack[k].alive => {
                // tenuto giù: le zampe cedono sotto i colpi
                let f = &mut self.pack[k];
                f.vel = Vec3::ZERO;
                f.jolt(&mut self.rng, out);
            }
            Target::Hoarder(k, hit) => {
                let (id, to) = (self.hoard[k].id, self.hoard[k].pos);
                if !self.yard.nails.iter().any(|n| n.id == id) {
                    self.yard.nails.push(Nail { id, to, left: 0.25 });
                }
                // ogni tre colpi salta una lastra: quella sotto la punta, o la più vicina
                let h = &self.hoard[k];
                let off = |s: &usize| h.slab(*s).map_or(f32::MAX, |b| b.body.pose.translation.distance(at));
                let near = match hit {
                    super::hoarder::Hit::Slab(s) if h.slab(s).is_some() => Some(s),
                    _ => (0..super::hoarder::SPOTS).filter(|s| off(s) < 1.9).min_by(|a, b| off(a).total_cmp(&off(b))),
                };
                if let (Some(s), 0) = (near, blows % 3) {
                    self.hoard[k].wrench(s, -d * 3.0 + Vec3::Y * 2.0, &mut self.rng, out);
                }
            }
            _ => {}
        }
        // la scossa: scrolla via lo sporco e leva la terra da sotto le zampe a chi sta attorno, sempre più lontano
        if blows % SHAKE.0 == 0 {
            let foot = self.soil.on(at);
            let r = SHAKE.1 + (SHAKE.2 - SHAKE.1) * (deep / SHAKE.3).min(1.0);
            out.ev.push(Ev::Rack(Sign::Quake { at: foot, r }));
            out.ev.push(Ev::Thud(foot, 5.0));
            let got = self.scour(foot, r * 0.8, Vec3::Y, 3.5, |c| 0.9 - 0.6 * c.distance(foot) / r, out);
            self.reward(got.shut);
            for f in self.foes() {
                let v = f.at - foot;
                let l = flat(v).length();
                if l > r + f.r || v.y.abs() > 2.2 {
                    continue;
                }
                let away = flat(v).normalize_or(Vec3::X);
                let k = 1.0 - 0.5 * l / r;
                match f.who {
                    Who::Flayed(n) if self.pack[n].still > 0.0 => self.hurt_foe(f, 0.6, Vec3::Y, 4.0, out),
                    Who::Flea(n) if self.fleas[n].still > 0.0 => self.hurt_foe(f, 0.6, Vec3::Y, 4.0, out),
                    Who::Flayed(_) => {
                        let id = f.id;
                        self.hurt_foe(f, 0.10 + 0.10 * k, Vec3::Y, 1.5, out);
                        if let Some(f) = self.foe(id) {
                            self.fling(f, away * 3.5 * k + Vec3::Y * (2.8 + 1.8 * k), out);
                        }
                    }
                    Who::Flea(_) => self.hurt_foe(f, 0.5, away + Vec3::Y, 3.0, out),
                    _ => {}
                }
            }
        }
    }

    // --------------------------------------------------------- guanti da fonditore

    fn box_(&mut self, i: usize, inp: &Input, tug: bool, right: bool, out: &mut Out) {
        let p = &mut self.players[i];
        let eye = p.pos + Vec3::Y * 1.5;
        let d = inp.ray_d.normalize_or(Vec3::NEG_Z);
        if let Some(mut h) = p.kit.rack.hold.take() {
            p.since_shot = 0.0;
            if inp.fire && h.t > 0.15 {
                // l'altra mano chiude
                p.cd = 0.35;
                p.kit.rack.blows = 5;
                if let Some(f) = self.foe(h.id) {
                    out.ev.push(Ev::Rack(Sign::Crush { at: f.at }));
                    out.ev.push(Ev::Sound(Snd::Splat, f.at, 1.1));
                    self.hurt_foe(f, 1.2, d, 7.0, out);
                }
                return;
            }
            if !right {
                p.cd = 0.25;
                return self.hurl(h, (d + Vec3::Y * 0.08).normalize(), HURL * 0.85, out);
            }
            // tenuto davanti e fuori dal mirino: fa da scudo finché regge, ma l'orda si deve vedere
            let r = self.foe(h.id).map_or(0.3, |f| f.r);
            let side = d.cross(Vec3::Y).normalize_or_zero() * r * 0.6 + Vec3::Y * (0.15 + r * 0.6);
            let want = ((eye + d * h.far - side - h.at) * 12.0).clamp_length_max(14.0);
            if self.carry(&mut h, want, 14.0, out).0 && h.t < 4.0 {
                self.players[i].kit.rack.hold = Some(h);
            }
            return;
        }
        if tug {
            p.cd = p.cd.max(0.18);
            if let Some(f) = self.prey(eye, d, PUNCHES + 0.5, 0.45) {
                self.touch(f.id);
                out.ev.push(Ev::Rack(Sign::Seize { at: f.at }));
                out.ev.push(Ev::Sound(Snd::Flesh, f.at, 1.0));
                let hold = Hold { id: f.id, at: f.at, v: Vec3::ZERO, far: 1.2 + f.r * 1.1, t: 0.0, numb: 0.0, hit: BTreeMap::new() };
                self.players[i].kit.rack.hold = Some(hold);
            } else {
                out.ev.push(Ev::Sound(Snd::Whoosh, eye, 0.6));
            }
            return;
        }
        if !inp.fire || p.cd > 0.0 {
            return;
        }
        // destro, sinistro, destro, e il quarto sale dal basso
        let rest = p.since_shot > 0.6;
        let r = &mut p.kit.rack;
        r.blows = if rest { 1 } else { r.blows % 4 + 1 };
        let big = r.blows == 4;
        (p.cd, p.since_shot) = (if big { 0.36 } else { Arm::Founder.feed().unwrap().pause }, 0.0);
        out.ev.push(Ev::Sound(Snd::Whoosh, eye, if big { 1.0 } else { 0.6 }));
        let near = (self.foes().into_iter())
            .filter(|f| {
                let v = f.at - eye;
                let l = v.length();
                l < PUNCHES + f.r * 0.7 && v.normalize_or(d).dot(d) > (0.45 + f.r / l.max(0.7)).min(1.3).cos()
            })
            .min_by(|a, b| a.at.distance(eye).total_cmp(&b.at.distance(eye)));
        let to = near.filter(|f| f.r < 1.0).map_or(d, |f| (f.at - eye).normalize_or(d));
        let (t, target, n, m) = self.raycast(eye, to, PUNCHES + 0.5);
        let at = eye + to * t;
        if target != Target::Nothing {
            out.ev.push(Ev::Rack(Sign::Jab { at, dir: to, big }));
            let shot = if big { Shot { power: 7.0, force: 9.0, radius: 0.30, ..FIST } } else { FIST };
            self.land(target, at, to, n, m, &shot, out);
        }
        // il metallo fuso tira dritto: chi sta dietro se lo prende addosso
        if target != Target::Nothing {
            let (wide, hot) = if big { (3.6, 0.42) } else { (2.6, 0.20) };
            let me = near.as_ref().map(|f| f.id);
            let mut behind: Vec<Foe> = (self.foes().into_iter())
                .filter(|f| {
                    let v = f.at - at;
                    Some(f.id) != me && v.length() < wide + f.r && v.normalize_or(to).dot(to) > 0.25
                })
                .collect();
            behind.sort_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)));
            for f in behind.into_iter().take(if big { 7 } else { 4 }) {
                let id = f.id;
                out.ev.push(Ev::Rack(Sign::Spatter { at, to: f.at }));
                self.hurt_foe(f, hot, to, 2.0, out);
                if let Some(f) = self.foe(id) {
                    self.ignite(f, out);
                }
            }
        }
        if let Some(f) = near.and_then(|f| self.foe(f.id)) {
            let v = flat(to).normalize_or(d) * if big { 7.0 } else { 3.0 } + Vec3::Y * if big { 5.5 } else { 0.0 };
            if big || !matches!(f.who, Who::Flea(_)) {
                self.fling(f, v, out);
            }
        }
        // il metallo caldo scioglie lo sporco sotto il pugno
        let spot = self.soil.on(self.players[i].pos + flat(d).normalize_or(Vec3::Z) * 1.3);
        let wide = if big { 1.9 } else { 1.3 };
        let got = self.scour(spot, wide, to, 3.0, |_| if big { 0.9 } else { 0.55 }, out);
        self.reward(got.shut);
    }

    // ---------------------------------------------------------------------- il passo

    /// Chi è stato scagliato vola finché non trova qualcosa che lo ferma.
    fn run_thrown(&mut self, out: &mut Out) {
        for mut h in std::mem::take(&mut self.yard.thrown) {
            h.v.y -= 9.0 * DT;
            let (on, _) = self.carry(&mut h, Vec3::ZERO, 0.0, out);
            // dopo la botta contro un muro torna a cadere per conto suo
            if on && h.t < 1.6 && h.numb <= 0.0 {
                self.yard.thrown.push(h);
            }
        }
    }
    pub(super) fn run_yard(&mut self, out: &mut Out) {
        self.players.iter_mut().for_each(|p| p.kit.rack.flip += DT);
        self.run_chains(out);
        self.run_thrown(out);
        self.run_lobs(out);
        self.run_splats(out);
        self.run_nails();
        self.run_holes(out);
    }
}
