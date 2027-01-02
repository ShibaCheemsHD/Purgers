//! Le classi dell'aureola: il terzo posto della dotazione (Marco, 02/01/2027). Ogni classe ha un'utilità sola e si ricarica da
//! sé: niente munizioni, niente Grazia, niente cure.
//!
//! Onda (`Arm::Surge`): fa spazio. L'aureola si accende sulla testa di chi gioca e dopo un istante scoppia in un mare di luce
//! che corre raso terra: ferisce tutti, e chi non è grande lo scaglia lontano. I muri la fermano, le cose leggere no.
//! Cappio (`Arm::Snare`): raduna. L'aureola si prende in mano e si lancia come un disco verso un gruppo; sopra di loro si
//! allarga parecchio, cade a livello del terreno e si stringe, trascinando in un fascio chi ci sta in mezzo; più ne ha
//! presi, più li stritola.
use super::flayed::flat;
use super::miracle::{Foe, Who};
use super::rack::Hold;
use super::{Arm, DT, Ev, Input, Out, Shot, Snd, Way, World, voxel};
use bevy::math::{Quat, Vec3, vec3};
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

/// Secondi per riavere l'aureola, dopo un'Onda e dopo un Cappio.
pub const REST: (f32, f32) = (9.0, 12.0);
/// Quanto brilla l'aureola prima di scoppiare.
pub const LOAD: f32 = 0.85;
/// In quanti spicchi si divide il fronte: ognuno si ferma per conto suo contro ciò che trova.
pub const SLICES: usize = 48;
/// A che altezza la luce cerca i muri.
const KNEE: f32 = 0.5;
/// Quanti insieme diventano proiettili: gli altri volano e basta.
const FLYING: usize = 30;

/// Come corre il mare di luce: velocità alla partenza e all'arrivo, e fin dove va.
pub const PACE: (f32, f32) = (25.0, 15.0);
pub const FAR: f32 = 18.0;
/// Con che slancio parte chi viene preso, di lato e in su, e quanta vita perde.
const HURL: (f32, f32) = (19.0, 11.0);
const HURT: f32 = 0.45;

/// Il Cappio: portata; raggio aperto, lanciata subito e a piena rotazione; a che altezza si apre.
pub const REACH: f32 = 34.0;
pub const WIDE: (f32, f32) = (6.5, 11.5);
pub const HOVER: f32 = 4.6;
/// Secondi: il minimo per alzare il braccio, quanto ci mette a girare al massimo, la frustata che la lascia andare.
pub const RAISE: f32 = 0.26;
pub const FULL: f32 = 1.0;
pub const WHIP: f32 = 0.20;
/// Secondi: l'aureola che si allarga, che cade a terra, che torna sulla testa.
pub const SPREAD: f32 = 0.55;
pub const FALL: f32 = 0.24;
pub const HOME: f32 = 0.55;
/// Quanti giri al secondo fa attorno al dito, tenuta lì e a piena rotazione.
const WHIRL: (f32, f32) = (1.1, 5.5);
/// A che velocità vola, secondo quanto girava; di quanto curva per ogni radiante al secondo dello sguardo, e al massimo.
const CAST: (f32, f32) = (36.0, 58.0);
const BEND: (f32, f32) = (1.6, 9.0);
/// Chi mira vicino a un gruppo prende il gruppo: quanto lontano lo cerca, e di quanto può correggere.
const FLOCK: (f32, f32) = (8.0, 5.0);
/// Quanto ci mette a stringersi, e quanto li tiene prima dell'ultimo strappo.
pub const DRAW: f32 = 0.80;
pub const TIE: f32 = 2.2;
/// Lo strappo: quanto fa a uno solo, quanto in più per ogni altro nel fascio, e al massimo.
const WRING: (f32, f32, f32) = (0.28, 0.05, 1.5);
/// Fin dove sopra la terra arriva l'anello.
const TALL: f32 = 5.0;

impl Arm {
    /// Una classe dell'aureola.
    pub fn ring(self) -> bool {
        matches!(self, Arm::Surge | Arm::Snare)
    }
}

/// L'aureola di chi gioca.
#[derive(Clone, Debug)]
pub struct Ring {
    /// Secondi che mancano per riusarla.
    pub wait: f32,
    /// Da quanto si carica l'Onda.
    pub load: Option<f32>,
    /// È via dalla testa: il Cappio è in giro.
    pub away: bool,
    /// Da quanto è partita.
    pub since: f32,
    /// L'Onda è già stata chiamata da quando la si è scelta: per la prossima va scelta di nuovo.
    lit: bool,
    down: bool,
    /// Il Cappio gira attorno al dito: quanti giri ha fatto.
    pub turn: f32,
    /// Da quanto è partita la frustata.
    pub whip: Option<f32>,
    /// Quanto girava quando è stata lasciata, 0..1.
    pub gave: f32,
    /// Dove guardava un attimo fa, e quanto in fretta si sta girando: dà la curva al lancio.
    yaw: f32,
    sway: f32,
}
impl Default for Ring {
    fn default() -> Ring {
        Ring { wait: 0.0, load: None, away: false, since: 9.0, lit: false, down: true, turn: 0.0, whip: None, gave: 0.0, yaw: 0.0, sway: 0.0 }
    }
}
impl Ring {
    pub fn ready(&self) -> bool {
        self.wait <= 0.0 && !self.away
    }
    /// L'Onda sta nascendo (0..1) o è appena scoppiata (1).
    pub fn blaze(&self) -> Option<f32> {
        if !self.lit {
            return None;
        }
        self.load.map(|t| t / LOAD).or((self.wait > 0.0 && self.since < 1.15).then_some(1.0))
    }
    /// Quanto gira sopra la testa il Cappio che si sta per lanciare, 0..1.
    pub fn whirl(&self) -> Option<f32> {
        self.load.filter(|_| !self.lit).map(|t| (t / FULL).min(1.0))
    }
    /// Per questo momento chi gioca si guarda da fuori: l'aureola sta sulla propria testa, e da dentro non si vedrebbe.
    pub fn outside(&self) -> bool {
        self.load.is_some() || self.blaze().is_some() || self.away && self.since < 1.5
    }
    /// Si cambia arma: la carica si perde, il tasto già giù non conta.
    pub(super) fn stow(&mut self) {
        (self.load, self.lit, self.down, self.whip) = (None, false, true, None);
    }
}

/// Un'onda che corre.
pub struct Wave {
    pub at: Vec3,
    /// Verso dove guarda, in piano.
    pub dir: Vec3,
    pub r: f32,
    pub t: f32,
    /// Fin dove è arrivato ogni spicchio che si è fermato; infinito se corre ancora.
    pub stop: [f32; SLICES],
    seen: BTreeMap<u32, u32>,
}
impl Wave {
    /// Il verso di uno spicchio.
    pub fn way(&self, k: usize) -> Vec3 {
        Quat::from_rotation_y(k as f32 / SLICES as f32 * TAU) * self.dir
    }
    /// Lo spicchio in cui cade `p`.
    pub fn slice(&self, p: Vec3) -> usize {
        let d = flat(p - self.at).normalize_or(self.dir);
        let a = self.dir.cross(d).y.atan2(self.dir.dot(d));
        (a.rem_euclid(TAU) / TAU * SLICES as f32).round() as usize % SLICES
    }
    /// Quanto è ancora forte, 1..0.
    pub fn force(&self) -> f32 {
        1.0 - (self.r / FAR).min(1.0)
    }
}

/// A che punto è un Cappio.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Knot {
    Fly,
    /// Si allarga, sospesa sopra di loro.
    Open,
    /// Cade a terra.
    Fall,
    Draw,
    Tie,
    /// Torna a casa.
    Home,
}
pub struct Noose {
    pub who: usize,
    pub at: Vec3,
    pub wide: f32,
    pub knot: Knot,
    /// Da quanto è in questa fase.
    pub t: f32,
    from: Vec3,
    goal: Vec3,
    /// Quanto era aperto quando ha cominciato a stringersi.
    pub full: f32,
    /// Quanto girava, e di quanti metri il volo curva di lato.
    gave: f32,
    bend: f32,
    pub caught: Vec<u32>,
}
impl Noose {
    /// Quanto è grosso il fascio.
    pub fn bundle(&self) -> f32 {
        0.55 + 0.30 * (self.caught.len() as f32).cbrt()
    }
    /// Il posto del `k`-esimo: un mucchio, non una fila.
    fn seat(&self, k: usize) -> Vec3 {
        let n = self.caught.len().max(1) as f32;
        let u = (k as f32 + 0.5) / n;
        let (r, a) = (self.bundle() * u.cbrt(), k as f32 * 2.399_963);
        let y = 1.0 - 2.0 * (k as f32 * 0.618_034).fract();
        let s = (1.0 - y * y).sqrt();
        vec3(a.cos() * s * r, self.bundle() * 0.9 + y * r * 0.8, a.sin() * s * r)
    }
}

pub enum Omen {
    /// L'aureola si accende; scoppia.
    Load,
    Burst { at: Vec3 },
    /// La luce prende qualcuno.
    Reap { at: Vec3, dir: Vec3 },
    /// Uno spicchio si schianta contro un muro.
    Break { at: Vec3, dir: Vec3 },
    /// Il Cappio parte, arriva sopra di loro, cade a terra, si chiude, strappa.
    Toss { from: Vec3 },
    Hang { at: Vec3 },
    /// Gira al massimo; è di nuovo sulla testa.
    Ripe { at: Vec3 },
    Home { at: Vec3 },
    Land { at: Vec3, wide: f32 },
    Shut { at: Vec3, n: usize },
    Wring { at: Vec3, wide: f32, n: usize },
}

impl World {
    /// Un passo con l'aureola in mano. Vero sempre: `fire` non deve sparare anche lui.
    pub(super) fn encircle(&mut self, i: usize, inp: &Input, out: &mut Out) -> bool {
        let p = &mut self.players[i];
        let r = &mut p.kit.ring;
        let press = inp.fire && !r.down;
        r.down = inp.fire;
        let mid = p.pos + Vec3::Y;
        if inp.arm == Arm::Snare && !r.away {
            // gira attorno al dito, e a ogni giro fischia
            let speed = WHIRL.0 + (WHIRL.1 - WHIRL.0) * r.whirl().unwrap_or(0.0);
            let was = r.turn;
            r.turn += speed * DT;
            if r.turn.floor() > was.floor() && r.load.is_some() {
                out.ev.push(Ev::Sound(Snd::Whoosh, mid + Vec3::Y, 0.25 + 0.06 * speed));
            }
            let spin = (inp.yaw - r.yaw + PI).rem_euclid(TAU) - PI;
            r.sway += ((spin / DT).clamp(-9.0, 9.0) - r.sway) * 0.16;
            r.yaw = inp.yaw;
        }
        if let Some(t) = &mut r.load {
            p.since_shot = 0.0;
            if inp.arm == Arm::Snare {
                // tenendo premuto gira sempre più forte; lasciando parte
                let was = *t;
                match &mut r.whip {
                    Some(w) => {
                        *w += DT;
                        if *w >= WHIP {
                            (r.load, r.whip, r.away, r.since) = (None, None, true, 0.0);
                            self.toss(i, inp, out);
                        }
                    }
                    None if !inp.fire && *t >= RAISE => (r.whip, r.gave) = (Some(0.0), (*t / FULL).min(1.0)),
                    None => {
                        *t += DT;
                        if was < FULL && *t >= FULL {
                            out.ev.push(Ev::Aureole(Omen::Ripe { at: p.pos + Vec3::Y * 2.5 }));
                            out.ev.push(Ev::Sound(Snd::Metal, mid, 0.9));
                        }
                    }
                }
                return true;
            }
            *t += DT;
            if *t >= LOAD {
                r.load = None;
                (r.wait, r.since) = (REST.0, 0.0);
                let dir = flat(inp.ray_d).normalize_or(Quat::from_rotation_y(p.yaw) * Vec3::NEG_Z);
                let at = p.pos;
                self.surge(at, dir, out);
            }
            return true;
        }
        // l'Onda non si impugna: sceglierla è già lanciarla
        let call = if inp.arm == Arm::Surge { !std::mem::replace(&mut r.lit, true) } else { press };
        if !call {
            return true;
        }
        if !r.ready() {
            out.ev.push(Ev::Dry);
            out.ev.push(Ev::Sound(Snd::Metal, mid, 0.35));
            return true;
        }
        p.since_shot = 0.0;
        if inp.arm == Arm::Surge {
            r.load = Some(0.0);
            out.ev.push(Ev::Aureole(Omen::Load));
            out.ev.push(Ev::Sound(Snd::Whoosh, mid, 0.8));
            return true;
        }
        r.load = Some(0.0);
        true
    }
    /// L'aureola lascia la mano.
    fn toss(&mut self, i: usize, inp: &Input, out: &mut Out) {
        let goal = self.lasso(i, inp);
        let d = flat(inp.ray_d).normalize_or(Vec3::NEG_Z);
        let ring = &self.players[i].kit.ring;
        let (gave, bend) = (ring.gave, (-ring.sway * BEND.0).clamp(-BEND.1, BEND.1));
        let from = self.players[i].pos + Vec3::Y * 1.95 + d * 0.9;
        out.ev.push(Ev::Aureole(Omen::Toss { from }));
        out.ev.push(Ev::Sound(Snd::Whoosh, from, 1.2 + 0.5 * gave));
        let full = WIDE.0 + (WIDE.1 - WIDE.0) * gave;
        self.yard.nooses.push(Noose { who: i, at: from, wide: 0.7, knot: Knot::Fly, t: 0.0, from, goal, full, gave, bend, caught: vec![] });
    }
    /// Dove si poserebbe il Cappio adesso: a terra, sotto ciò che si guarda.
    fn lasso(&self, i: usize, inp: &Input) -> Vec3 {
        let me = self.players[i].pos;
        let d = inp.ray_d.normalize_or(Vec3::NEG_Z);
        let to = self.sight(i, inp.ray_o, d).map_or(me + flat(d).normalize_or(Vec3::NEG_Z) * REACH, |s| s.0);
        let near: Vec<Vec3> = self.foes().iter().map(|f| f.at).filter(|p| p.distance(to) < FLOCK.0).collect();
        let pull = if near.is_empty() { Vec3::ZERO } else { flat(near.iter().sum::<Vec3>() / near.len() as f32 - to).clamp_length_max(FLOCK.1) };
        let to = to + pull;
        self.soil.on(me + flat(to - me).clamp_length_max(REACH) + Vec3::Y * (to.y - me.y))
    }

    /// Fa partire un'onda da qui.
    pub(super) fn surge(&mut self, at: Vec3, dir: Vec3, out: &mut Out) {
        out.ev.push(Ev::Aureole(Omen::Burst { at }));
        out.ev.push(Ev::Sound(Snd::Boom, at, 1.0));
        out.ev.push(Ev::Thud(at, 9.0));
        self.yard.waves.push(Wave { at, dir, r: 0.6, t: 0.0, stop: [f32::INFINITY; SLICES], seen: BTreeMap::new() });
    }

    pub(super) fn run_aureole(&mut self, out: &mut Out) {
        for p in &mut self.players {
            let r = &mut p.kit.ring;
            r.since += DT;
            if !r.away && r.load.is_none() {
                r.wait = (r.wait - DT).max(0.0);
            }
        }
        for mut w in std::mem::take(&mut self.yard.waves) {
            if self.run_wave(&mut w, out) {
                self.yard.waves.push(w);
            }
        }
        for mut n in std::mem::take(&mut self.yard.nooses) {
            if self.run_noose(&mut n, out) {
                self.yard.nooses.push(n);
            } else if let Some(p) = self.players.get_mut(n.who) {
                out.ev.push(Ev::Aureole(Omen::Home { at: n.at }));
                out.ev.push(Ev::Sound(Snd::Metal, n.at, 0.6));
                (p.kit.ring.away, p.kit.ring.wait) = (false, REST.1);
            }
        }
    }

    // -------------------------------------------------------------------------- l'onda

    fn run_wave(&mut self, w: &mut Wave, out: &mut Out) -> bool {
        w.t += DT;
        let was = w.r;
        w.r += (PACE.1 + (PACE.0 - PACE.1) * w.force()) * DT;
        if w.r >= FAR {
            return false;
        }
        let ram = Shot { way: Way::Pierce, radius: 0.45, wide: 0.6, power: 6.0, force: 9.0, pierce: 2.6, crack: 1.0, heat: 0.0 };
        // ogni spicchio cammina sul terreno: un muro lo ferma, una staccionata no
        for k in 0..SLICES {
            if w.stop[k].is_finite() {
                continue;
            }
            let d = w.way(k);
            let (a, b) = (self.foot(w.at + d * was), self.foot(w.at + d * w.r));
            let (a, b) = (a + Vec3::Y * KNEE, b + Vec3::Y * KNEE);
            let step = b - a;
            if step.y.abs() > 1.3 {
                w.stop[k] = was;
                continue;
            }
            let (dir, long) = (step.normalize_or(d), step.length() + 0.05);
            let Some((prop, at)) = self.wall(a, dir, long) else { continue };
            // ciò che arriva sopra il petto è un muro e la ferma, anche se si rompe; muretti e staccionate li scavalca
            let tall = self.wall(a + Vec3::Y * 1.1, dir, long + 0.8).is_some();
            self.hit_prop(prop, at, dir, &ram, out);
            if tall {
                w.stop[k] = was;
                out.ev.push(Ev::Aureole(Omen::Break { at, dir }));
            }
        }
        for f in self.foes() {
            let d = flat(f.at - w.at);
            let l = d.length();
            if l - f.r * 0.6 > w.r || w.seen.contains_key(&f.id) {
                continue;
            }
            w.seen.insert(f.id, self.tick);
            let high = f.at.y - self.foot(f.at).y;
            if w.stop[w.slice(f.at)] <= l - 0.6 {
                continue;
            }
            // chi vola alto non la sente
            if high > 2.5 + f.r {
                continue;
            }
            let dir = d.normalize_or(w.dir);
            self.mown(f, dir, w, out);
        }
        // la luce lava via lo sporco dove passa
        if self.tick % 3 == 0 {
            let back = w.r - PACE.0 * DT * 3.0 - 0.3;
            let got = {
                let here = |p: Vec3| {
                    let l = flat(p - w.at).length();
                    let on = l > back && l <= w.r && w.stop[w.slice(p)] > l;
                    if on { 0.9 } else { 0.0 }
                };
                self.scour(w.at, w.r + 0.5, Vec3::Y, 4.5, here, out)
            };
            self.reward(got.shut);
        }
        self.gust(w.at, w.r + 1.0, w.r + 4.5, (HURL.0 * 1.8, HURL.1 * 0.3));
        true
    }
    /// La terra sotto un punto, senza salire sui tetti.
    fn foot(&self, p: Vec3) -> Vec3 {
        self.soil.on(p)
    }
    /// Il primo pezzo di struttura sul cammino.
    fn wall(&self, o: Vec3, d: Vec3, max: f32) -> Option<(usize, Vec3)> {
        let hit = self.props.along(o, d, max).filter_map(|(i, w)| {
            let h = voxel::raycast_world(&w.body.grid, &w.body.pose, o, d, max)?;
            super::matter::firm(w.body.grid.get(h.cell)).then_some((i, h.t))
        });
        hit.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, t)| (i, o + d * t))
    }
    /// Qualcuno è stato preso dalla luce.
    fn mown(&mut self, f: Foe, dir: Vec3, w: &Wave, out: &mut Out) {
        let k = 0.7 + 0.3 * w.force();
        self.touch(f.id);
        out.ev.push(Ev::Aureole(Omen::Reap { at: f.at, dir }));
        out.ev.push(Ev::Sound(Snd::Flesh, f.at, 0.7));
        let side = Vec3::Y.cross(dir);
        let v = (dir + side * self.rng.s() * 0.16) * HURL.0 * k + Vec3::Y * HURL.1 * k * (0.8 + 0.4 * self.rng.f());
        let who = f.id;
        // le pulci muoiono solo schiantandosi: una folla intera che evapora non mostrerebbe niente
        if !matches!(f.who, Who::Flea(_)) {
            self.harm(f, HURT, dir, 1.5, out);
        }
        // i grandi si feriscono e restano dove sono
        let Some(f) = self.foe(who).filter(|f| matches!(f.who, Who::Flayed(_) | Who::Flea(_))) else { return };
        let loose = match f.who {
            Who::Flayed(n) => self.pack[n].still <= 0.0,
            Who::Flea(n) => !self.fleas[n].held() && self.fleas[n].still <= 0.0,
            _ => false,
        };
        let at = f.at;
        self.fling(f, v, out);
        if loose && self.yard.thrown.len() < FLYING {
            self.yard.thrown.push(Hold::new(who, at, v));
        }
    }

    // ------------------------------------------------------------------------ il cappio

    /// Falso quando ha finito, e l'aureola torna.
    fn run_noose(&mut self, n: &mut Noose, out: &mut Out) -> bool {
        n.t += DT;
        match n.knot {
            Knot::Fly => {
                // tesa come un disco, curva da dove si stava girando lo sguardo, e sale sopra di loro
                let over = n.goal + Vec3::Y * HOVER;
                let all = (n.from.distance(over) / (CAST.0 + (CAST.1 - CAST.0) * n.gave)).max(0.18);
                let u = (n.t / all).min(1.0);
                let side = flat(over - n.from).normalize_or(Vec3::X).cross(Vec3::Y);
                let arc = 4.0 * u * (1.0 - u);
                let bend = n.bend * (n.from.distance(over) / REACH).min(1.0);
                n.at = n.from.lerp(over, u) + side * (bend * arc) - Vec3::Y * 0.5 * arc;
                n.wide = 0.7 + (1.6 - 0.7) * u;
                if u >= 1.0 {
                    (n.at, n.knot, n.t) = (over, Knot::Open, 0.0);
                    out.ev.push(Ev::Aureole(Omen::Hang { at: over }));
                    out.ev.push(Ev::Sound(Snd::Metal, n.at, 0.8));
                }
            }
            Knot::Open => {
                let u = (n.t / SPREAD).min(1.0);
                n.wide = 1.6 + (n.full - 1.6) * (1.0 - (1.0 - u).powi(3));
                if u >= 1.0 {
                    (n.knot, n.t) = (Knot::Fall, 0.0);
                    out.ev.push(Ev::Sound(Snd::Whoosh, n.at, 0.7));
                }
            }
            Knot::Fall => {
                let u = (n.t / FALL).min(1.0);
                n.at = n.goal + Vec3::Y * HOVER * (1.0 - u * u);
                if u >= 1.0 {
                    (n.at, n.full, n.knot, n.t) = (n.goal, n.wide, Knot::Draw, 0.0);
                    out.ev.push(Ev::Aureole(Omen::Land { at: n.at, wide: n.wide }));
                    out.ev.push(Ev::Sound(Snd::Boom, n.at, 0.7));
                    out.ev.push(Ev::Thud(n.at, 6.0));
                }
            }
            Knot::Draw => {
                let u = (n.t / DRAW).min(1.0);
                // parte con uno strattone e rallenta sul fascio
                let e = 1.0 - (1.0 - u).powf(1.7);
                n.wide = n.full + (n.bundle() + 0.15 - n.full) * e;
                self.rope(n, out);
                let at = n.at;
                let (r, full) = (n.wide, n.full);
                if self.tick % 3 == 0 {
                    let got = self.scour(at, full, Vec3::Y, 2.5, |p| if (flat(p - at).length() - r).abs() < 0.9 { 0.8 } else { 0.0 }, out);
                    self.reward(got.shut);
                }
                for c in 0..self.chunks.len() {
                    let p = self.chunks[c].body.pose.translation;
                    let d = flat(at - p);
                    if d.length() < full && d.length() > r && (p.y - at.y).abs() < 2.0 {
                        self.kick(c, d.normalize_or(Vec3::X) * 8.0 + Vec3::Y * 1.5);
                    }
                }
                if u >= 1.0 {
                    (n.knot, n.t) = (Knot::Tie, 0.0);
                    out.ev.push(Ev::Aureole(Omen::Shut { at, n: n.caught.len() }));
                    out.ev.push(Ev::Sound(Snd::Crack, at, 1.0));
                    out.ev.push(Ev::Thud(at, 4.0 + n.caught.len() as f32 * 0.4));
                }
            }
            Knot::Tie => {
                self.rope(n, out);
                // cede piano mentre stringe: il fascio si fa sempre più piccolo
                n.wide = (n.bundle() + 0.15) * (1.0 - 0.22 * (n.t / TIE).powi(2));
                if n.t >= TIE || n.caught.is_empty() && n.t > 0.3 {
                    self.wring(n, out);
                    (n.from, n.full, n.knot, n.t) = (n.at + Vec3::Y * 0.9, n.wide, Knot::Home, 0.0);
                }
            }
            Knot::Home => {
                // torna sulla testa: parte piano, arriva di scatto
                let Some(p) = self.players.get(n.who) else { return false };
                let u = (n.t / HOME).min(1.0);
                let e = u * u * (3.0 - 2.0 * u);
                let to = p.pos + Vec3::Y * 2.15;
                n.at = n.from.lerp(to, e) + Vec3::Y * (4.0 * e * (1.0 - e) * 1.6);
                n.wide = n.full + (0.30 - n.full) * e;
                return u < 1.0;
            }
        }
        true
    }
    /// Porta ognuno verso il suo posto nel fascio. Chi pesa resiste; i boss non si legano.
    fn rope(&mut self, n: &mut Noose, out: &mut Out) {
        let tied = n.knot == Knot::Tie;
        let all = self.foes();
        for f in &all {
            let d = flat(f.at - n.at).length();
            let on = (f.at.y - n.at.y).abs() < TALL + f.r;
            // l'anello raccoglie chi tocca da dentro: chi sta vicino al centro non si accorge di niente finché non gli arriva
            let swept = !tied && d > n.wide - f.r - 0.3 && d < n.full + f.r * 0.5;
            if on && swept && !matches!(f.who, Who::Wheel(_) | Who::Soldier(_)) && !n.caught.contains(&f.id) {
                n.caught.push(f.id);
                self.touch(f.id);
                out.ev.push(Ev::Aureole(Omen::Reap { at: f.at, dir: flat(n.at - f.at).normalize_or(Vec3::X) }));
            }
        }
        n.caught.retain(|id| all.iter().any(|f| f.id == *id));
        for f in all {
            let Some(k) = n.caught.iter().position(|id| *id == f.id) else { continue };
            let to = n.at + n.seat(k) - f.at;
            // finché si stringe lo trascina l'anello; poi sta al suo posto, e si dibatte
            let writhe = if tied { vec3((n.t * 17.0 + k as f32).sin(), (n.t * 23.0 + k as f32 * 2.0).sin(), (n.t * 19.0 + k as f32 * 3.0).cos()) * 1.1 } else { Vec3::ZERO };
            let v = (to * if tied { 9.0 } else { 6.0 }).clamp_length_max(if tied { 9.0 } else { 17.0 }) + writhe;
            match f.who {
                Who::Flayed(i) => self.pack[i].lift(v),
                Who::Flea(i) => self.fleas[i].lift(v),
                Who::Hoarder(i) => self.hoard[i].shove(flat(to).clamp_length_max(4.0) * DT * 9.0),
                Who::Otre(i) => {
                    let v = &mut self.otri[i].vel;
                    *v += (to * 5.0 - *v).clamp_length_max(14.0) * (8.0 * DT);
                }
                Who::Kite(i) => {
                    let v = &mut self.kites[i].vel;
                    *v += (to * 3.0 - *v).clamp_length_max(12.0) * (5.0 * DT);
                }
                _ => {}
            }
        }
    }
    /// L'ultimo strappo: più sono, più si stritolano a vicenda.
    fn wring(&mut self, n: &mut Noose, out: &mut Out) {
        let many = n.caught.len();
        let by = (WRING.0 + WRING.1 * many as f32).min(WRING.2);
        let mid = n.at + Vec3::Y * n.bundle() * 0.8;
        for id in std::mem::take(&mut n.caught) {
            let Some(f) = self.foe(id) else { continue };
            let d = (f.at - mid).normalize_or(Vec3::Y);
            self.touch(id);
            let small = matches!(f.who, Who::Flea(_));
            // chi è intero ricade lì, non vola via: il mucchio resta a portata di tutto il resto
            self.harm(f, by, d, if small { 4.0 } else { 2.0 }, out);
        }
        out.ev.push(Ev::Aureole(Omen::Wring { at: n.at, wide: n.wide, n: many }));
        out.ev.push(Ev::Sound(Snd::Boom, n.at, 0.5 + 0.03 * many.min(20) as f32));
    }
}
