//! Le nove armi nuove scelte da Marco il 29/12. Ognuna risponde a una domanda diversa:
//!
//! Primarie. Canne d'organo: otto canne insieme, la prima fila sparisce, poi si ricaricano una a una. Betoniera: malta che
//! indurisce addosso, e poi si spacca. Lanciatravi: una trave che passa il grosso e lo inchioda al muro dietro.
//! Secondarie. Serafino: un piccolo lanciafiamme. Aureola: il fulmine salta dall'uno all'altro. Presa: afferra e sbatte in giro
//! chi è piccolo o medio, e si surriscalda. Eclissi: pochissimi colpi, un buco nero che cancella ciò che attraversa.
//! Corpo a corpo. Martello pneumatico: inchioda e apre corazze, ma chi lo usa resta fermo. Guanti da fonditore: pugni veloci,
//! e col destro si afferra, si schiaccia, si lancia.
//!
//! I boss restano dei miracoli: Presa, malta e buco nero non li prendono.
use super::flayed::flat;
use super::miracle::{Foe, Who};
use super::model::{add, bx, ell};
use super::voxel::{self, Grid, mat};
use super::{Arm, Body, Break, DT, Ev, FLAME, Input, Out, Shot, Snd, Target, Way, World, matter};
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
/// Secondi perché torni pronta una canna sola: si può sparare anche con quelle che ci sono.
pub const PIPE: f32 = 0.30;
const FEEDS: [Feed; 9] = [
    feed(8, 8 * 22, 8 * 7, PIPE, 0.55),
    feed(6, 30, 10, 2.8, 0.60),
    feed(1, 16, 5, 2.0, 0.40),
    feed(120, 480, 160, 2.0, 0.05),
    feed(10, 60, 20, 2.2, 0.45),
    feed(0, 0, 0, 0.0, 0.25),
    feed(1, 3, 1, 3.4, 1.0),
    feed(0, 0, 0, 0.0, 0.11),
    feed(0, 0, 0, 0.0, 0.21),
];
impl Arm {
    /// Le nove, nell'ordine in cui le tiene `Rack`.
    pub const NEW: [Arm; 9] = [
        Arm::Organ,
        Arm::Mixer,
        Arm::Ballista,
        Arm::Seraph,
        Arm::Storm,
        Arm::Grasp,
        Arm::Eclipse,
        Arm::Jack,
        Arm::Founder,
    ];
    pub fn nth(self) -> Option<usize> {
        Arm::NEW.iter().position(|a| *a == self)
    }
    /// Solo per le nove nuove.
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
        &[Arm::Boiler, Arm::Organ, Arm::Mixer, Arm::Ballista],
        &[Arm::Punch, Arm::Seraph, Arm::Storm, Arm::Grasp, Arm::Eclipse],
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
            Arm::Organ => "Pipe Organ",
            Arm::Mixer => "Mixer",
            Arm::Ballista => "Girder Gun",
            Arm::Seraph => "Seraph",
            Arm::Storm => "Halo Storm",
            Arm::Grasp => "Grasp",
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
            Arm::Organ => "Eight pipes at once, in a wide fan: the front row is gone. They reload one by one, and you can fire with what you have.",
            Arm::Mixer => "Lobs mortar that sets hard on whoever it covers. Lock a whole group in place, then shatter it with anything.",
            Arm::Ballista => "Fires an iron-shod beam right through the big ones and nails them to the wall behind.",
            Arm::Seraph => "A small flamethrower. Short reach, sets everything alight, burns filth away.",
            Arm::Storm => "Lightning that leaps from one body to the next and locks their muscles. Leaps further in the rain.",
            Arm::Grasp => "Hold to grab a small or medium enemy and slam it around until it falls apart. Right click hurls it. Overheats.",
            Arm::Eclipse => "A black hole. Pulls everything in and erases what it passes through. You included.",
            Arm::Jack => "Hold it against something big: it pins it down and cracks armour open. You cannot move while it works.",
            Arm::Founder => "Fast punches. Hold right click to grab, then left click crushes, letting go throws.",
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

/// Ventaglio delle canne: mezzo angolo, e fin dove una canna ammazza.
const FAN: f32 = 0.50;
const PIPES: u32 = 8;
const BLOW: f32 = 17.0;
pub const PIPE_SHOT: Shot =
    Shot { way: Way::Pierce, radius: 0.34, wide: 0.34, power: 7.0, force: 8.0, pierce: 2.2, crack: 0.6, heat: 0.0 };
/// La malta: velocità e peso del grumo, quanto si allarga, quanto ci mette a far presa e quanto tiene.
const LOB: (f32, f32) = (24.0, 13.0);
pub const SPLAT: f32 = 3.0;
pub const SET: f32 = 0.55;
const HOLD: f32 = 7.0;
/// La trave: metri al secondo, portata, secondi che resta piantata.
const RUN: f32 = 85.0;
const FAR: f32 = 110.0;
const STAY: f32 = 11.0;
pub const LONG: f32 = 2.3;
pub const GIRDER: Shot =
    Shot { way: Way::Pierce, radius: 0.42, wide: 0.36, power: 16.0, force: 14.0, pierce: 7.0, crack: 0.5, heat: 0.0 };
/// Chi è grosso viene trascinato fino al muro dietro, se sta entro questi metri, e ci resta per tanti secondi.
const DRAG: (f32, f32) = (9.0, 15.0);
const NAILED: f32 = 4.0;
/// Il getto del Serafino.
pub const JET: f32 = 9.0;
/// Il fulmine: portata, quanti ne prende, quanto salta, quanto fa al primo e quanto perde a ogni salto.
const BOLT: (f32, usize, f32) = (34.0, 7, 6.5);
const VOLT: (f32, f32) = (0.62, 0.86);
/// La Presa: portata, a che distanza tiene, velocità massima di chi è preso e quella del lancio.
const ARM: (f32, f32) = (20.0, 6.5);
const WHIP: f32 = 21.0;
const HURL: f32 = 30.0;
/// Calore al secondo mentre tiene, a ogni botta, e quanto ne perde a vuoto. In cima si blocca finché non si è raffreddata.
const WARM: (f32, f32, f32) = (0.13, 0.035, 0.30);
/// Da questa velocità una botta fa male.
const HARD: f32 = 6.0;
/// Il buco nero: raggio che cancella, raggio che tira, secondi di vita, velocità di partenza.
pub const CORE: f32 = 1.35;
pub const PULL: f32 = 11.0;
pub const LIFE: f32 = 3.4;
const DRIFT: f32 = 10.0;
/// Il Martello: portata e colpo.
const PICK: f32 = 2.7;
pub const CHISEL: Shot =
    Shot { way: Way::Pierce, radius: 0.24, wide: 0.34, power: 5.0, force: 2.6, pierce: 6.0, crack: 0.7, heat: 0.0 };
/// I Guanti: portata, e pugno.
const PUNCHES: f32 = 2.3;
pub const FIST: Shot =
    Shot { way: Way::Pierce, radius: 0.22, wide: 0.30, power: 1.7, force: 5.5, pierce: 2.0, crack: 0.6, heat: 0.0 };

/// Qualcuno preso e tenuto, dalla Presa o dai Guanti.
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
/// Ciò che serve alle nove armi di chi gioca.
#[derive(Clone, Debug)]
pub struct Rack {
    pub mag: [u32; 9],
    pub spare: [u32; 9],
    half: [f32; 9],
    /// Calore della Presa, 0..1, e se si è bloccata.
    pub heat: f32,
    pub hot: bool,
    pub hold: Option<Hold>,
    /// Da quanto il Martello è piantato in qualcosa; zero se non lo è.
    pub drill: f32,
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
            half: [0.0; 9],
            heat: 0.0,
            hot: false,
            hold: None,
            drill: 0.0,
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
    /// Le canne soffiano: dalla bocca, verso dove, quante erano cariche.
    Fan { at: Vec3, dir: Vec3, pipes: u32 },
    /// La malta si apre; poi fa presa.
    Splat { at: Vec3 },
    Set { at: Vec3 },
    /// La trave parte, e si pianta.
    Launch { at: Vec3, dir: Vec3 },
    Nail { at: Vec3, dir: Vec3 },
    /// Un tratto di fulmine; `first` se parte dall'arma.
    Arc { from: Vec3, to: Vec3, first: bool },
    /// La Presa prende, sbatte, lancia, si blocca.
    Seize { at: Vec3 },
    Bash { at: Vec3, dir: Vec3, hard: f32 },
    Throw { at: Vec3, dir: Vec3 },
    Overheat { at: Vec3 },
    /// Il buco nero si apre, si mangia qualcosa, si chiude.
    Open { at: Vec3 },
    Gulp { at: Vec3, r: f32 },
    Close { at: Vec3 },
    /// Un colpo del Martello, un pugno, una testa schiacciata.
    Drill { at: Vec3, dir: Vec3, m: u8 },
    Jab { at: Vec3, dir: Vec3, big: bool },
    Crush { at: Vec3 },
}

/// Un grumo di malta in volo.
pub struct Lob {
    vel: Vec3,
    pub body: Body,
}
/// Malta ancora molle: chi ci sta sotto, e da quanto.
pub struct Splat {
    pub at: Vec3,
    pub t: f32,
    who: Vec<u32>,
}
/// Una trave, in volo o piantata.
pub struct Girder {
    pub dir: Vec3,
    left: f32,
    hit: Vec<u32>,
    /// Il medio che si è portata dietro, e il pezzo di carne che tiene appeso.
    carry: Option<u32>,
    hung: Option<u32>,
    /// Da quanto è piantata.
    pub stuck: Option<f32>,
    pub body: Body,
}
/// Un grosso inchiodato: dove finisce, e per quanto.
pub struct Nail {
    id: u32,
    to: Vec3,
    left: f32,
    /// Trascinato dalla trave: quando arriva al muro la botta si sente.
    slam: bool,
}
pub struct Hole {
    pub at: Vec3,
    pub vel: Vec3,
    pub t: f32,
    seen: BTreeMap<u32, u32>,
}
impl Hole {
    /// Quanto è grande adesso ciò che cancella.
    pub fn size(&self) -> f32 {
        let open = (self.t / 0.35).min(1.0);
        let shut = ((LIFE - self.t) / 0.25).clamp(0.0, 1.0);
        CORE * open * (2.0 - open) * shut
    }
}
#[derive(Default)]
pub struct Yard {
    pub lobs: Vec<Lob>,
    pub splats: Vec<Splat>,
    pub girders: Vec<Girder>,
    pub nails: Vec<Nail>,
    pub holes: Vec<Hole>,
    /// Chi vola dopo essere stato scagliato.
    pub thrown: Vec<Hold>,
}
impl Yard {
    pub fn bodies(&self) -> impl Iterator<Item = &Body> {
        self.lobs.iter().map(|l| &l.body).chain(self.girders.iter().map(|g| &g.body))
    }
}

fn blob() -> &'static Grid {
    static ONE: OnceLock<Grid> = OnceLock::new();
    ONE.get_or_init(|| {
        Grid::sculpt(Vec3::splat(-0.26), Vec3::splat(0.26), 0.04, |p| {
            let lumps = 0.03 * ((p.x * 21.0).sin() + (p.y * 17.0 + 1.0).sin() + (p.z * 19.0 + 2.0).sin());
            add((0, 9.0), mat::CONCRETE, ell(p, Vec3::ZERO, vec3(0.17, 0.15, 0.21)) + lumps)
        })
    })
}
/// La trave: legno squadrato, fasce di ferro e una punta di ferro. La punta sta a -z, e l'origine nella punta.
fn girder() -> &'static Grid {
    static ONE: OnceLock<Grid> = OnceLock::new();
    ONE.get_or_init(|| {
        Grid::sculpt(vec3(-0.13, -0.13, -0.05), vec3(0.13, 0.13, LONG + 0.05), 0.032, |p| {
            let wide = p.x.abs().max(p.y.abs());
            let mid = vec3(0.0, 0.0, LONG * 0.5 + 0.14);
            let mut o = add((0, 9.0), mat::WOOD, bx(p, mid, vec3(0.078, 0.078, LONG * 0.5 - 0.14), 0.006));
            // la punta a piramide, e le tre fasce
            o = add(o, mat::IRON, (wide - 0.30 * p.z).max(p.z - 0.30).max(wide - 0.088));
            for z in [0.62, 1.35, LONG - 0.08] {
                o = add(o, mat::IRON, bx(p, vec3(0.0, 0.0, z), vec3(0.088, 0.088, 0.045), 0.006));
            }
            o
        })
    })
}
fn aim_pose(at: Vec3, dir: Vec3) -> Pose {
    Pose::from_parts(at, Quat::from_rotation_arc(Vec3::NEG_Z, dir))
}

impl World {
    // ------------------------------------------------------------------ in mano

    /// Un passo con una delle nove in mano. Vero sempre: `fire` non deve sparare anche lui.
    pub(super) fn wield(&mut self, i: usize, inp: &Input, out: &mut Out) -> bool {
        let (k, feed) = (inp.arm.nth().unwrap(), inp.arm.feed().unwrap());
        // la Presa si raffredda anche nel fodero, ma solo quando la si tiene si usa: vedi `cool`
        let right = inp.right || inp.heavy;
        let p = &mut self.players[i];
        let r = &mut p.kit.rack;
        let (press, tug) = (inp.fire && !r.down, right && !r.right);
        (r.down, r.right) = (inp.fire, right);
        let mid = p.pos + Vec3::Y;
        if feed.size > 0 {
            let endless = p.kit.endless;
            let spare = if endless { u32::MAX } else { p.kit.rack.spare[k] };
            let organ = inp.arm == Arm::Organ;
            let had = p.kit.rack.mag[k];
            if p.kit.reload > 0.0 {
                // le canne già pronte si possono sparare: le altre aspettano
                if organ && had > 0 && press && p.cd <= 0.0 {
                    p.kit.reload = 0.0;
                } else {
                    p.kit.reload -= DT;
                    if p.kit.reload <= 0.0 {
                        let n = (feed.size - had).min(spare).min(if organ { 1 } else { u32::MAX });
                        p.kit.rack.mag[k] += n;
                        if !endless {
                            p.kit.rack.spare[k] -= n;
                        }
                        out.ev.push(Ev::Sound(Snd::Latch, mid, if organ { 0.45 } else { 1.0 }));
                        p.kit.rack.half[k] = 0.0;
                        if organ && had + n < feed.size && spare > n {
                            p.kit.reload = feed.reload;
                        }
                    }
                    p.kit.rack.half[k] = p.kit.reload.max(0.0);
                    return true;
                }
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
                p.kit.reload = if half > 0.0 { half.max(PIPE) } else { feed.reload };
                out.ev.push(Ev::Sound(Snd::Drum, mid, 1.0));
                return true;
            }
            if !inp.fire || had == 0 || p.cd > 0.0 {
                return true;
            }
            (p.cd, p.since_shot) = (feed.pause, 0.0);
            p.kit.rack.half[k] = 0.0;
            p.kit.rack.mag[k] -= if organ { had } else { 1 };
            let (muzzle, dir, to) = self.sights(i, inp);
            match inp.arm {
                Arm::Organ => self.play(i, muzzle, dir, had, out),
                Arm::Mixer => self.lob(muzzle, dir, out),
                Arm::Ballista => self.shoot_girder(muzzle, dir, out),
                Arm::Seraph => self.breathe_fire(i, muzzle, dir, out),
                Arm::Storm => self.strike_chain(muzzle, dir, to, out),
                _ => self.open_hole(muzzle, dir, out),
            }
            return true;
        }
        match inp.arm {
            Arm::Grasp => self.grasp(i, inp, press, tug, out),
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

    // ------------------------------------------------------------- canne d'organo

    /// Ogni canna ha il suo spicchio: prende il primo che ci trova, e chi gli sta dietro se non basta.
    fn play(&mut self, i: usize, at: Vec3, dir: Vec3, pipes: u32, out: &mut Out) {
        out.ev.push(Ev::Rack(Sign::Fan { at, dir, pipes }));
        out.ev.push(Ev::Sound(Snd::Boom, at, 0.55 + 0.05 * pipes as f32));
        out.ev.push(Ev::Sound(Snd::Slug, at, 1.2));
        let side = dir.cross(Vec3::Y).normalize_or(Vec3::X);
        for n in 0..pipes {
            let a = FAN * (2.0 * (n as f32 + 0.5) / pipes as f32 - 1.0) * (0.55 + 0.45 * pipes as f32 / PIPES as f32);
            let ray = (dir * a.cos() + side * a.sin()).normalize();
            let half = FAN / pipes as f32 * 1.25;
            // il più vicino nello spicchio: si guarda l'angolo in piano, e in alto e in basso con più larghezza
            let near = (self.foes().into_iter())
                .filter_map(|f| {
                    let d = f.at - at;
                    let l = d.length();
                    let x = d.normalize_or(ray);
                    let off = flat(x).normalize_or(ray).dot(flat(ray).normalize_or(ray)).clamp(-1.0, 1.0).acos();
                    let high = (x.y - ray.y).abs();
                    (l < BLOW && off < half + f.r * 0.5 / l.max(0.6) && high < 0.22 + f.r / l.max(0.6)).then_some((l, f))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let ray = near.map_or(ray, |(_, f)| (f.at - at).normalize_or(ray));
            let (t, target, n, m) = self.raycast(at, ray, BLOW * 1.4);
            let hit = at + ray * t;
            out.ev.push(Ev::Tracer { player: i, to: hit, heavy: true, hit: near.is_some() });
            if target == Target::Nothing {
                self.graze(at, hit, out);
                continue;
            }
            // da lontano il soffio si è già aperto
            let k = (1.25 - t / BLOW).clamp(0.25, 1.0);
            let shot = Shot { power: PIPE_SHOT.power * k, force: PIPE_SHOT.force * k, ..PIPE_SHOT };
            self.land(target, hit, ray, n, m, &shot, out);
            let (end, _) = self.through(target, hit, ray, &shot, 2, out);
            self.graze(at, if end.distance(at) < BLOW { end } else { at + ray * BLOW }, out);
        }
        // chi era in faccia e non è caduto vola indietro
        for f in self.foes() {
            let d = f.at - at;
            let l = d.length();
            if l < 7.0 && d.normalize_or(dir).dot(dir) > FAN.cos() && matches!(f.who, Who::Flayed(_) | Who::Flea(_)) {
                self.fling(f, flat(d).normalize_or(dir) * (9.0 - l) + Vec3::Y * 2.6, out);
            }
        }
        // e spinge anche chi la tiene
        let p = &mut self.players[i];
        p.vel -= flat(dir) * 0.45 * pipes as f32;
    }

    // ------------------------------------------------------------------ betoniera

    fn lob(&mut self, at: Vec3, dir: Vec3, out: &mut Out) {
        self.ids += 1;
        let body = Body::new(self.ids, blob().clone(), aim_pose(at, dir));
        self.yard.lobs.push(Lob { vel: dir * LOB.0 + Vec3::Y * 1.6, body });
        out.ev.push(Ev::Sound(Snd::Whoosh, at, 0.9));
        out.ev.push(Ev::Sound(Snd::Thud, at, 0.9));
    }
    fn run_lobs(&mut self, out: &mut Out) {
        for mut l in std::mem::take(&mut self.yard.lobs) {
            l.body.prev = l.body.pose;
            l.vel.y -= LOB.1 * DT;
            let (o, d) = (l.body.pose.translation, l.vel.normalize_or(Vec3::NEG_Y));
            let far = l.vel.length() * DT;
            let (t, target, ..) = self.look(o, d, far + 0.15);
            if target == Target::Nothing && o.y > -60.0 {
                let turn = Quat::from_axis_angle(d.cross(Vec3::Y).normalize_or(Vec3::X), -9.0 * DT);
                l.body.pose = Pose::from_parts(o + d * far, turn * l.body.pose.rotation);
                self.yard.lobs.push(l);
                continue;
            }
            self.splat(o + d * t, out);
        }
    }
    fn splat(&mut self, at: Vec3, out: &mut Out) {
        let eye = at + Vec3::Y * 0.4;
        let who = self.foes().into_iter().filter(|f| f.at.distance(at) < SPLAT + f.r);
        let who: Vec<u32> = who.filter(|f| f.at.distance(at) < 1.2 || self.open_sight(eye, f.at)).map(|f| f.id).collect();
        who.iter().for_each(|id| self.touch(*id));
        out.ev.push(Ev::Rack(Sign::Splat { at }));
        out.ev.push(Ev::Sound(Snd::Splat, at, 1.0));
        // la malta si porta via lo sporco che copre
        let got = self.scour(at, SPLAT * 0.8, Vec3::Y, 2.0, |c| 0.9 - 0.25 * c.distance(at), out);
        self.reward(got.shut);
        self.yard.splats.push(Splat { at, t: 0.0, who });
    }
    fn run_splats(&mut self, out: &mut Out) {
        for mut s in std::mem::take(&mut self.yard.splats) {
            s.t += DT;
            for id in &s.who {
                let Some(f) = self.foe(*id) else { continue };
                // finché è molle impasta le zampe
                match f.who {
                    Who::Flayed(k) => {
                        let f = &mut self.pack[k];
                        (f.numb, f.vel) = (1.0, f.vel * 0.86);
                    }
                    Who::Flea(k) => self.fleas[k].vel *= 0.86,
                    Who::Hoarder(k) => self.hoard[k].vel *= 0.9,
                    Who::Kite(k) => self.kites[k].vel = self.kites[k].vel * 0.95 - Vec3::Y * 0.15,
                    Who::Otre(k) => self.otri[k].vel = self.otri[k].vel * 0.95 - Vec3::Y * 0.2,
                    Who::Wheel(k) => self.wheels[k].speed *= 0.985,
                    Who::Soldier(_) => {}
                }
            }
            if s.t < SET {
                self.yard.splats.push(s);
                continue;
            }
            out.ev.push(Ev::Rack(Sign::Set { at: s.at }));
            out.ev.push(Ev::Sound(Snd::Crack, s.at, 0.9));
            for id in &s.who {
                if let Some(f) = self.foe(*id).filter(|f| !matches!(f.who, Who::Wheel(_))) {
                    self.salt(f, HOLD);
                }
            }
        }
    }

    // ---------------------------------------------------------------- lanciatravi

    fn shoot_girder(&mut self, at: Vec3, dir: Vec3, out: &mut Out) {
        self.ids += 1;
        let body = Body::new(self.ids, girder().clone(), aim_pose(at, dir));
        self.yard.girders.push(Girder { dir, left: FAR, hit: vec![], carry: None, hung: None, stuck: None, body });
        out.ev.push(Ev::Rack(Sign::Launch { at, dir }));
        out.ev.push(Ev::Sound(Snd::Slug, at, 1.4));
        out.ev.push(Ev::Sound(Snd::Metal, at, 1.0));
    }
    fn run_girders(&mut self, out: &mut Out) {
        for mut g in std::mem::take(&mut self.yard.girders) {
            g.body.prev = g.body.pose;
            if let Some(t) = &mut g.stuck {
                *t += DT;
                let t = *t;
                self.hang(&mut g, t);
                if t < STAY {
                    self.yard.girders.push(g);
                } else {
                    let (pose, dir) = (g.body.pose, g.dir);
                    self.spawn_chunk(g.body.grid, pose, -dir * 0.6, Vec3::ZERO, 1);
                }
                continue;
            }
            self.fly_girder(&mut g, out);
            if g.stuck.is_some() || g.left > 0.0 {
                self.yard.girders.push(g);
            }
        }
    }
    fn fly_girder(&mut self, g: &mut Girder, out: &mut Out) {
        let dir = g.dir;
        let mut o = g.body.pose.translation;
        let mut step = (RUN * DT).min(g.left);
        g.left -= step;
        // in un passo può passarne più d'uno
        for _ in 0..8 {
            let (t, target, n, m) = self.raycast(o, dir, step);
            let at = o + dir * t;
            let id = match target {
                Target::Nothing => {
                    o = at;
                    break;
                }
                Target::Flayed(k, _) => self.pack[k].id,
                Target::Flea(k, _) => self.fleas[k].id,
                Target::Otre(k) => self.otri[k].id,
                Target::Kite(k, _) => self.kites[k].id,
                Target::Wheel(k, _) => self.wheels[k].id,
                Target::Hoarder(k, _) => self.hoard[k].id,
                Target::Chunk(k) => self.chunks[k].body.id,
                Target::Portal(_) | Target::Throat(..) | Target::Prop(_) | Target::Ground => {
                    self.land(target, at, dir, n, m, &GIRDER, out);
                    self.embed(g, at, out);
                    return;
                }
            };
            if !g.hit.contains(&id) {
                g.hit.push(id);
                self.pierce(g, id, target, at, n, m, out);
            }
            let on = t + 0.35;
            o += dir * on.min(step);
            step -= on;
            if step <= 0.0 {
                break;
            }
        }
        g.body.pose = aim_pose(o, dir);
        // il medio infilzato viaggia con la punta
        if let Some(f) = g.carry.and_then(|id| self.foe(id)) {
            if let Who::Flayed(k) = f.who {
                let to = o + dir * 0.2;
                let d = to - self.pack[k].center();
                let f = &mut self.pack[k];
                f.pos += flat(d);
                f.y += d.y;
                f.lift(Vec3::ZERO);
            }
        }
    }
    /// La trave attraversa qualcuno.
    #[allow(clippy::too_many_arguments)]
    fn pierce(&mut self, g: &mut Girder, id: u32, target: Target, at: Vec3, n: Vec3, m: u8, out: &mut Out) {
        let dir = g.dir;
        match target {
            Target::Flayed(k, _) if g.carry.is_none() && self.pack[k].still <= 0.0 => {
                self.touch(id);
                out.ev.push(Ev::Impact { at, n, dir, m, force: GIRDER.force, foe: true });
                out.ev.push(Ev::Cut(at));
                g.carry = Some(id);
            }
            Target::Hoarder(k, _) => {
                self.land(target, at, dir, n, m, &GIRDER, out);
                // la trave gli passa dentro: sotto la corazza fa male lo stesso
                let h = &mut self.hoard[k];
                h.smite(0.22, dir, 4.0, &mut self.rng, out);
                let (c, r) = (h.center(), 1.3);
                let (pos, flat_dir) = (h.pos, flat(dir).normalize_or(Vec3::X));
                let wall = self.barrier(c, flat_dir, DRAG.0 + r).filter(|b| b.2.y < 0.6);
                let go = wall.map_or(0.8, |b| (b.0 - r).max(0.0));
                let left = if wall.is_some() { NAILED } else { 1.4 };
                self.yard.nails.push(Nail { id, to: pos + flat_dir * go, left, slam: wall.is_some() });
            }
            _ => self.land(target, at, dir, n, m, &GIRDER, out),
        }
    }
    /// Si pianta: chi si era portata dietro muore lì, e ci resta appeso.
    fn embed(&mut self, g: &mut Girder, at: Vec3, out: &mut Out) {
        let deep = at + g.dir * 0.45;
        g.body.pose = aim_pose(deep, g.dir);
        g.stuck = Some(0.0);
        out.ev.push(Ev::Rack(Sign::Nail { at, dir: g.dir }));
        out.ev.push(Ev::Sound(Snd::Metal, at, 1.3));
        out.ev.push(Ev::Thud(at, 6.0));
        if let Some(f) = g.carry.and_then(|id| self.foe(id)) {
            self.hurt_foe(f, 3.0, g.dir, 1.0, out);
        }
    }
    /// Il corpo del medio, diventato un pezzo sciolto, resta infilzato finché la trave è lì.
    fn hang(&mut self, g: &mut Girder, t: f32) {
        if g.carry.is_none() {
            return;
        }
        let tip = g.body.pose.translation - g.dir * 0.8;
        if g.hung.is_none() && t < 0.3 {
            let near = |c: &&super::Chunk| c.age < 0.5 && matter::of(c.main).kind == Break::Pulp;
            let near = self.chunks.iter().filter(near).filter(|c| c.body.pose.translation.distance(tip) < 1.5);
            g.hung = near.max_by_key(|c| c.body.grid.count).map(|c| c.body.id);
        }
        if let Some(k) = g.hung.and_then(|id| self.chunk(id)) {
            let pull = (tip - self.phys.bodies[self.chunks[k].rb].center_of_mass()) * 9.0;
            let b = &mut self.phys.bodies[self.chunks[k].rb];
            b.set_linvel(pull.clamp_length_max(6.0), true);
            let spin = b.angvel() * 0.9;
            b.set_angvel(spin, true);
        }
    }
    /// I grossi inchiodati: prima trascinati al muro, poi fermi.
    fn run_nails(&mut self, out: &mut Out) {
        for mut n in std::mem::take(&mut self.yard.nails) {
            let Some(f) = self.foe(n.id) else { continue };
            let Who::Hoarder(k) = f.who else { continue };
            let h = &mut self.hoard[k];
            let d = flat(n.to - h.pos);
            h.vel = Vec3::ZERO;
            h.pos += d.clamp_length_max(DRAG.1 * DT);
            if d.length() > 0.3 {
                self.yard.nails.push(n);
                continue;
            }
            if std::mem::take(&mut n.slam) {
                let at = f.at;
                out.ev.push(Ev::Thud(at, 9.0));
                out.ev.push(Ev::Sound(Snd::Metal, at, 1.2));
                self.hurt_foe(f, 0.5, Vec3::Y, 4.0, out);
            }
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

    // -------------------------------------------------------------------- aureola

    fn strike_chain(&mut self, at: Vec3, dir: Vec3, to: Vec3, out: &mut Out) {
        out.ev.push(Ev::Sound(Snd::Crack, at, 1.2));
        // sotto la pioggia salta più lontano
        let leap = BOLT.2 * (1.0 + 0.5 * self.air.rain);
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
        let (mut from, mut now, mut by) = (at, first, VOLT.0);
        let mut seen = vec![];
        for n in 0..BOLT.1 {
            seen.push(now.id);
            out.ev.push(Ev::Rack(Sign::Arc { from, to: now.at, first: n == 0 }));
            let d = (now.at - from).normalize_or(dir);
            if let Who::Flayed(k) = now.who {
                self.pack[k].jolt(&mut self.rng, out);
            }
            self.hurt_foe(now, by, d, 1.4, out);
            (from, by) = (now.at, by * VOLT.1);
            let next = self.foes().into_iter().filter(|f| !seen.contains(&f.id) && f.at.distance(from) < leap + f.r);
            let mut next: Vec<Foe> = next.collect();
            next.sort_by(|a, b| a.at.distance(from).total_cmp(&b.at.distance(from)));
            let Some(f) = next.into_iter().take(4).find(|f| self.open_sight(from, f.at)) else { break };
            now = f;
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

    // ---------------------------------------------------------------------- presa

    fn grasp(&mut self, i: usize, inp: &Input, press: bool, tug: bool, out: &mut Out) {
        let p = &mut self.players[i];
        let eye = p.pos + Vec3::Y * 1.62;
        let d = inp.ray_d.normalize_or(Vec3::NEG_Z);
        let hand = World::muzzle(p);
        let Some(mut h) = p.kit.rack.hold.take() else {
            if !press {
                return;
            }
            if p.kit.rack.hot {
                out.ev.push(Ev::Dry);
                out.ev.push(Ev::Sound(Snd::Steam, hand, 0.4));
                return;
            }
            p.since_shot = 0.0;
            let Some(f) = self.prey(eye, d, ARM.0, 0.07) else {
                out.ev.push(Ev::Sound(Snd::Whoosh, hand, 0.4));
                return;
            };
            self.touch(f.id);
            out.ev.push(Ev::Rack(Sign::Seize { at: f.at }));
            out.ev.push(Ev::Sound(Snd::Whoosh, f.at, 1.0));
            let hold = Hold { id: f.id, at: f.at, v: Vec3::ZERO, far: ARM.1, t: 0.0, numb: 0.0, hit: BTreeMap::new() };
            self.players[i].kit.rack.hold = Some(hold);
            return;
        };
        p.since_shot = 0.0;
        if tug {
            p.cd = 0.3;
            return self.hurl(h, d, HURL, out);
        }
        if !inp.fire {
            // lasciato andare: si tiene lo slancio che aveva
            let v = h.v;
            if v.length() > HARD {
                self.hurl(h, v.normalize(), v.length(), out);
            }
            return;
        }
        let want = ((eye + d * h.far - h.at) * 10.0).clamp_length_max(WHIP);
        let (on, bumps) = self.carry(&mut h, want, 11.0, out);
        let r = &mut self.players[i].kit.rack;
        r.heat += WARM.0 * DT + WARM.1 * bumps as f32;
        if r.heat >= 1.0 {
            (r.heat, r.hot) = (1.0, true);
            out.ev.push(Ev::Rack(Sign::Overheat { at: hand }));
            out.ev.push(Ev::Sound(Snd::Steam, hand, 1.0));
            out.ev.push(Ev::Label("The Grasp is overheated".into()));
            return;
        }
        if on {
            r.hold = Some(h);
        }
    }
    /// La Presa si raffredda quando non tiene nessuno, anche se si ha altro in mano.
    fn cool(&mut self) {
        for p in &mut self.players {
            let r = &mut p.kit.rack;
            if r.hold.is_none() || p.arm != Arm::Grasp {
                r.heat = (r.heat - WARM.2 * DT).max(0.0);
                r.hot &= r.heat > 0.0;
            }
        }
    }

    // --------------------------------------------------------------------- eclissi

    fn open_hole(&mut self, at: Vec3, dir: Vec3, out: &mut Out) {
        let at = at + dir * 1.2;
        out.ev.push(Ev::Rack(Sign::Open { at }));
        out.ev.push(Ev::Sound(Snd::Whoosh, at, 1.6));
        self.yard.holes.push(Hole { at, vel: dir * DRIFT, t: 0.0, seen: BTreeMap::new() });
    }
    fn run_holes(&mut self, out: &mut Out) {
        for mut h in std::mem::take(&mut self.yard.holes) {
            h.t += DT;
            // rallenta: parte come un colpo e finisce quasi fermo
            h.vel *= 1.0 - 0.55 * DT;
            h.at += h.vel * DT;
            if h.t >= LIFE {
                out.ev.push(Ev::Rack(Sign::Close { at: h.at }));
                out.ev.push(Ev::Sound(Snd::Boom, h.at, 0.6));
                continue;
            }
            self.feed_hole(&mut h, out);
            self.yard.holes.push(h);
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
                    out.ev.push(Ev::Rack(Sign::Gulp { at: f.at, r: f.r }));
                }
                Who::Flea(k) if gone => {
                    self.fleas[k].vanish();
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
                self.remove_chunk(k);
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
            if !lost.is_empty() {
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
            lost.push(0);
            let g = &mut self.props[w].body.grid;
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
            (p.kit.rack.drill, p.kit.rack.blows) = (0.0, 0);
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
        let (t, target, n, m) = self.raycast(eye, d, sunk);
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
                    self.yard.nails.push(Nail { id, to, left: 0.25, slam: false });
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
        // le vibrazioni scrollano via lo sporco attorno, e fanno saltare le pulci
        if blows % 3 == 0 {
            let foot = self.soil.on(at);
            let got = self.scour(foot, 2.6, Vec3::Y, 3.5, |c| 0.75 - 0.16 * c.distance(foot), out);
            self.reward(got.shut);
            for f in &mut self.fleas {
                let v = f.pos - foot;
                if v.length() < 2.4 && f.alive && !f.airborne() && !f.held() && f.still <= 0.0 {
                    f.toss(flat(v).normalize_or(Vec3::X) * 3.0 + Vec3::Y * 3.2, &mut self.rng);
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
            // tenuto davanti: fa da scudo finché regge
            let want = ((eye + d * h.far - Vec3::Y * 0.15 - h.at) * 12.0).clamp_length_max(14.0);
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
                let hold = Hold { id: f.id, at: f.at, v: Vec3::ZERO, far: 1.35, t: 0.0, numb: 0.0, hit: BTreeMap::new() };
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
        self.cool();
        self.run_thrown(out);
        self.run_lobs(out);
        self.run_splats(out);
        self.run_girders(out);
        self.run_nails(out);
        self.run_holes(out);
    }
}
