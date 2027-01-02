//! I Corvi: uccelli veri, uno per uno. Piombano su una zampa, ci piantano gli artigli, tirano verso l'alto a colpi
//! d'ala finché l'anca cede, e volano via col pezzo. Chi li guarda deve poter seguire ognuno da solo.
use super::flayed::Bit;
use super::miracle::{Foe, Plague, Sign, Who};
use super::*;

/// Quanti ne stanno in cielo al massimo.
const FLOCK: usize = 40;
/// Quanti lavorano sullo stesso nemico: di più, e non si vede cosa fanno.
fn room(f: &Foe) -> usize {
    match f.who {
        Who::Flea(_) => 1,
        Who::Hoarder(_) | Who::Wheel(_) | Who::Bellows(_) => 4,
        _ => 2,
    }
}
/// Quanto dura lo strappo, e quanto si allontanano col pezzo prima di lasciarlo cadere.
pub const TUG: f32 = 0.72;
pub const HAUL: f32 = 1.05;
pub const GONE: f32 = 1.7;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fly {
    /// Gira in alto e aspetta un posto.
    Wheel,
    /// In picchiata, per una curva che finisce radente.
    Stoop { from: Vec3, dur: f32 },
    /// Artigli piantati: tira. `from` è dove ha preso, `dir` da che parte.
    Grip { from: Vec3, dir: Vec3 },
    /// Su, col pezzo.
    Haul { dir: Vec3 },
    Leave { dir: Vec3 },
}

pub struct Crow {
    pub id: u32,
    pub act: Fly,
    /// Secondi da quando fa quello che fa, e da quando è arrivato.
    pub t: f32,
    pub age: f32,
    /// Dove ha gli artigli, adesso e al passo prima.
    pub at: Vec3,
    pub was: Vec3,
    pub vel: Vec3,
    pub size: f32,
    pub held: Option<u32>,
    foe: Option<u32>,
    leg: Option<usize>,
    /// Attorno a cosa gira, e quanto aspetta prima di buttarsi.
    home: Vec3,
    wait: f32,
}
impl Crow {
    fn set(&mut self, act: Fly) {
        (self.act, self.t) = (act, 0.0);
    }
    /// Quanto sta tirando, 0..1: tre strattoni, ognuno più forte.
    pub fn strain(&self) -> f32 {
        if !matches!(self.act, Fly::Grip { .. }) {
            return 0.0;
        }
        let s = self.t / TUG * 3.0;
        let jerk = (s.fract() * PI).sin().max(0.0);
        (0.35 + 0.22 * s.floor()) * (0.35 + 0.65 * jerk)
    }
}

impl World {
    /// Ne arriva uno stormo adatto a quanti ce n'è da spolpare.
    pub(super) fn call_crows(&mut self, at: Vec3, r: f32) {
        let prey: usize = self.close(at + Vec3::Y, r, u32::MAX).iter().map(room).sum();
        let many = (prey + 3).clamp(5, 36).min(FLOCK.saturating_sub(self.miracles.crows.len()));
        for k in 0..many {
            let r = &mut self.rng;
            let a = k as f32 * 2.4 + r.f();
            let p = at + vec3(a.cos(), 0.0, a.sin()) * (6.0 + 5.0 * r.f()) + Vec3::Y * (9.0 + 4.0 * r.f());
            self.miracles.crows.push(Crow {
                id: self.tick % 64 * 64 + k as u32,
                act: Fly::Wheel,
                t: 0.0,
                age: 0.0,
                at: p,
                was: p,
                vel: Vec3::ZERO,
                size: 0.86 + 0.28 * r.f(),
                held: None,
                foe: None,
                leg: None,
                home: at,
                wait: 0.05 * k as f32 * if many > 12 { 0.5 } else { 1.0 },
            });
        }
    }

    pub(super) fn run_crows(&mut self, out: &mut Out) {
        if self.miracles.crows.is_empty() {
            return;
        }
        let mut flock = std::mem::take(&mut self.miracles.crows);
        let foes = self.foes();
        let prey: Vec<Foe> =
            foes.iter().filter(|f| self.miracles.marks.get(&f.id).is_some_and(|m| m.crows > 0.0)).copied().collect();
        for n in 0..flock.len() {
            let mut c = std::mem::replace(&mut flock[n], Crow::none());
            self.fly_crow(&mut c, &flock, &foes, &prey, out);
            flock[n] = c;
        }
        flock.retain(|c| !(matches!(c.act, Fly::Leave { .. }) && c.t > GONE));
        self.miracles.crows = flock;
    }

    fn fly_crow(&mut self, c: &mut Crow, rest: &[Crow], foes: &[Foe], prey: &[Foe], out: &mut Out) {
        c.t += DT;
        c.age += DT;
        c.was = c.at;
        // la preda può morire a metà: allora si prende ciò che ne resta
        let foe = c.foe.and_then(|id| foes.iter().find(|f| f.id == id)).copied();
        if foe.is_none() && matches!(c.act, Fly::Stoop { .. } | Fly::Grip { .. }) {
            c.foe = None;
            c.held = self.scrap(c.at, 3.0, 2.0, rest);
            let dir = flat(c.vel).normalize_or(Vec3::X);
            c.set(if c.held.is_some() { Fly::Haul { dir } } else { Fly::Wheel });
        }
        match c.act {
            Fly::Wheel => {
                let a = c.age * 1.5 + c.id as f32 * 2.4;
                let k = (c.id % 5) as f32;
                let want = c.home + vec3(a.cos(), 0.0, a.sin()) * (4.5 + 0.7 * k) + Vec3::Y * (6.5 + 0.8 * k);
                let v = ((want - c.at) * 2.6).clamp_length_max(13.0);
                c.vel += (v - c.vel) * (6.0 * DT);
                c.at += c.vel * DT;
                if prey.is_empty() {
                    let dir = flat(c.at - c.home).normalize_or(Vec3::X);
                    c.set(Fly::Leave { dir });
                } else if c.age > c.wait {
                    let busy = |id: u32| rest.iter().filter(|o| o.foe == Some(id)).count();
                    let free = prey.iter().map(|f| (busy(f.id), f)).filter(|f| f.0 < room(f.1));
                    let near = free.min_by(|a, b| {
                        a.0.cmp(&b.0).then(a.1.at.distance(c.at).total_cmp(&b.1.at.distance(c.at)))
                    });
                    if let Some((_, f)) = near {
                        c.foe = Some(f.id);
                        c.leg = self.pick_leg(f, c.at, rest);
                        let dur = (c.at.distance(f.at) / 17.0).clamp(0.45, 0.85);
                        c.set(Fly::Stoop { from: c.at, dur });
                    }
                }
            }
            Fly::Stoop { from, dur } => {
                let Some(f) = foe else { return };
                let goal = self.hold_of(&f, c.leg, from);
                let k = (c.t / dur).min(1.0);
                // giù quasi a piombo, poi radente verso la preda
                let bend = (goal + flat(from - goal) * 0.62).with_y(goal.y + 0.9);
                let e = k * (0.55 + 0.45 * k);
                c.at = from.lerp(bend, e).lerp(bend.lerp(goal, e), e);
                c.vel = (c.at - c.was) / DT;
                if k >= 1.0 {
                    // tira dalla parte da cui la zampa sporge, e in su
                    let side = flat(goal - f.at).normalize_or(flat(c.vel).normalize_or(Vec3::X));
                    let dir = (side * 0.75 + Vec3::Y).normalize();
                    c.set(Fly::Grip { from: goal, dir });
                    out.ev.push(Ev::Sound(Snd::Flesh, goal, 0.5));
                }
            }
            Fly::Grip { from, dir } => {
                let Some(f) = foe else { return };
                let k = (c.t / TUG).min(1.0);
                let pull = c.strain();
                let taut = match (f.who, c.leg) {
                    (Who::Flayed(i), Some(l)) if self.pack[i].tip(l).is_some() => self.pack[i].taut(l, dir),
                    // senza più zampe si aggrappa a ciò che c'è
                    _ => self.hold_of(&f, None, from) + dir * 0.35,
                };
                let up = (k * 2.4).min(1.0);
                c.at = from.lerp(taut, up * up * (3.0 - 2.0 * up)) + dir * 0.16 * pull;
                c.vel = (c.at - c.was) / DT;
                if let Who::Flayed(i) = f.who {
                    self.pack[i].tug(c.leg, c.at, pull);
                }
                let quick = matches!(f.who, Who::Flea(_));
                if k >= 1.0 || quick && c.t > 0.30 {
                    self.rip(c, &f, dir, out);
                    let away = (flat(dir).normalize_or(Vec3::X) + around(c.id as f32 * 1.7) * 0.6).normalize_or(Vec3::X);
                    c.vel = dir * 7.0;
                    c.set(Fly::Haul { dir: away });
                }
            }
            Fly::Haul { dir } => {
                if c.held.is_none() && c.t < 0.25 {
                    c.held = self.scrap(c.at, 1.6, 0.4, rest);
                }
                // ogni colpo d'ala lo porta più su
                let beat = 1.0 + 0.35 * (c.age * 19.0).sin();
                let want = dir * 6.5 + Vec3::Y * 8.5 * beat;
                c.vel += (want - c.vel) * (5.0 * DT);
                c.at += c.vel * DT;
                match c.held.and_then(|id| self.chunk(id)) {
                    Some(k) if c.t < HAUL => {
                        let b = &mut self.phys.bodies[self.chunks[k].rb];
                        let v = ((c.at - Vec3::Y * 0.22 - b.center_of_mass()) * 24.0 + c.vel).clamp_length_max(24.0);
                        b.set_linvel(v, true);
                        let spin = b.angvel() * 0.94;
                        b.set_angvel(spin, true);
                        self.chunks[k].vel = v;
                    }
                    Some(_) => c.held = None,
                    None if c.t < 0.25 => {}
                    None => c.held = None,
                }
                if c.held.is_none() && c.t > 0.35 {
                    (c.foe, c.leg) = (None, None);
                    c.set(Fly::Wheel);
                }
            }
            Fly::Leave { dir } => {
                c.vel += (dir * 9.0 + Vec3::Y * 6.5 - c.vel) * (3.0 * DT);
                c.at += c.vel * DT;
            }
        }
        c.at.y = c.at.y.max(self.soil.at(c.at) + 0.12);
    }

    /// La zampa che nessun altro tiene, la più vicina a chi arriva.
    fn pick_leg(&self, f: &Foe, at: Vec3, rest: &[Crow]) -> Option<usize> {
        let Who::Flayed(i) = f.who else { return None };
        let free = |k: &usize| !rest.iter().any(|o| o.foe == Some(f.id) && o.leg == Some(*k));
        let all = (0..6).filter(free).filter_map(|k| Some((self.pack[i].tip(k)?.distance(at), k)));
        all.min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
    }
    /// Dove si aggrappa uno che arriva da `from`.
    fn hold_of(&self, f: &Foe, leg: Option<usize>, from: Vec3) -> Vec3 {
        let side = flat(from - f.at).normalize_or(Vec3::X);
        match f.who {
            Who::Flayed(i) => leg.and_then(|k| self.pack[i].tip(k)).unwrap_or(f.at + Vec3::Y * 0.2),
            Who::Hoarder(_) => f.at + side * 0.8 + Vec3::Y * 0.6,
            _ => f.at + side * f.r * 0.5 + Vec3::Y * f.r * 0.7,
        }
    }
    /// L'anca cede.
    fn rip(&mut self, c: &Crow, f: &Foe, dir: Vec3, out: &mut Out) {
        self.sign(Sign::Plague { a: c.at + dir * 0.4, b: f.at, what: Plague::Crows }, out);
        out.ev.push(Ev::Sound(Snd::Flesh, c.at, 1.0));
        out.ev.push(Ev::Sound(Snd::Crack, c.at, 0.8));
        // trasformati: ogni pezzo strappato rende Grazia e colpi
        if let Some(by) = self.miracles.marks.get(&f.id).map(|m| m.by).filter(|by| self.gifted(*by, super::deck::Wonder::Crows)) {
            let p = &mut self.players[by];
            p.halo.grace = (p.halo.grace + 2.0).min(super::miracle::GRACE);
            p.kit.stock(12, 1);
        }
        let r = &mut self.rng;
        match f.who {
            Who::Flayed(i) if self.pack[i].still <= 0.0 => {
                self.pack[i].wrench(c.leg.map_or(Bit::Body, Bit::Up), c.at, dir * 2.2, r, out);
            }
            Who::Hoarder(i) => self.hoard[i].smite(0.06, dir, 4.0, r, out),
            Who::Wheel(i) => self.wheels[i].smite(0.06, dir, r, out),
            Who::Bellows(i) => self.bellows[i].smite(0.06, dir, out),
            _ => self.harm(*f, 0.4, dir, 3.0, out),
        }
    }
    /// Un pezzo di carne che nessuno ha già preso: il più grosso staccato da poco lì attorno.
    fn scrap(&self, at: Vec3, r: f32, age: f32, rest: &[Crow]) -> Option<u32> {
        let near = self.chunks.iter().filter(|k| k.age < age && !k.tips.is_empty() && k.body.grid.count > 30);
        near.filter(|k| self.phys.bodies[k.rb].center_of_mass().distance(at) < r)
            .filter(|k| !rest.iter().any(|o| o.held == Some(k.body.id)))
            .max_by_key(|k| k.body.grid.count)
            .map(|k| k.body.id)
    }
}
impl Crow {
    /// Segnaposto mentre uno si muove guardando gli altri.
    fn none() -> Crow {
        let act = Fly::Wheel;
        let z = Vec3::ZERO;
        Crow { id: 0, act, t: 0.0, age: 0.0, at: z, was: z, vel: z, size: 0.0, held: None, foe: None, leg: None, home: z, wait: 0.0 }
    }
}
fn around(a: f32) -> Vec3 {
    vec3(a.cos(), 0.0, a.sin())
}
