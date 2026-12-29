//! La carica: lama a terra e si corre, finché c'è fiato. Chi sta davanti viene spinto via, lo sporco si arrotola,
//! e lasciando il tasto il rotolo parte in avanti.
//!
//! Il rotolo è insieme il premio e l'arma: più se ne è raccolto, più è grosso, più rallenta chi spinge e più fa male.
use super::arms::BLADE;
use super::flayed::flat;
use super::hoarder::SPOTS;
use super::{DT, Ev, Input, Out, RUN, Shot, Snd, Target, World};
use bevy::math::{Quat, Vec3, vec3};

/// Dove striscia la lama davanti a chi spinge, e mezza larghezza della striscia che lascia pulita.
pub const BLADE_AT: f32 = 1.45;
pub const HALF: f32 = 0.72;
/// Sporco che riempie il rotolo: circa otto metri di striscia dove è spesso.
const FULL: f32 = 6.6;
/// Sotto questa parte non c'è niente da lanciare.
const LEAST: f32 = 0.06;
/// Velocità di chi carica, a rotolo vuoto e pieno.
const PACE: (f32, f32) = (RUN * 1.15, RUN * 0.80);
/// Il fronte della carica: fin dove prende chi sta davanti, e quanto è largo da ogni lato.
const FRONT: (f32, f32) = (2.1, 1.35);
/// Quanto forte partono pulci e scorticati, e secondi prima che lo stesso riprenda un'altra botta.
const FLING: (f32, f32) = (11.5, 9.0);
const AGAIN: f32 = 0.55;
/// Secondi staccati da terra oltre i quali la lama non raschia più: un sobbalzo su un corpo non conta.
const LEAP: f32 = 0.30;
/// Fiato che costa ogni corpo spostato: pulce, scorticato, Rigattiere.
const WEIGHT: (f32, f32, f32) = (0.004, 0.018, 0.12);
/// Rotolo lanciato: velocità, strada che fa da vuoto e da pieno.
const SPEED: f32 = 13.0;
const ROAD: (f32, f32) = (6.0, 26.0);
/// Quanto ingrossa il rotolo una pulce travolta in corsa.
const MEAT: f32 = 0.04;

/// La lama è a terra.
#[derive(Clone, Default)]
pub struct Push {
    /// Quanto è grosso il rotolo, 0..1.
    pub load: f32,
    pub t: f32,
    /// Quanto è girato, in radianti.
    pub spin: f32,
    beat: f32,
    /// Secondi dall'ultima botta data a qualcuno, o da quando è partito.
    pub since: f32,
    /// Chi ha già preso la botta, e tra quanto può riprenderla.
    hit: Vec<(u32, f32)>,
}
impl Push {
    /// Velocità a cui si spinge.
    pub fn pace(&self) -> f32 {
        PACE.0 + (PACE.1 - PACE.0) * self.load
    }
}

/// Raggio di un rotolo.
pub fn girth(load: f32) -> f32 {
    0.12 + 0.46 * load.sqrt()
}

/// Un rotolo in corsa.
pub struct Roll {
    /// Dove tocca terra, ora e un istante fa.
    pub at: Vec3,
    pub prev: Vec3,
    pub dir: Vec3,
    pub load: f32,
    pub spin: f32,
    speed: f32,
    /// Metri che può ancora fare.
    road: f32,
    hit: Vec<u32>,
}

impl World {
    /// Un istante di spinta: la striscia davanti si stacca e si arrotola.
    pub(super) fn push(&mut self, i: usize, inp: &Input, out: &mut Out) {
        let p = &mut self.players[i];
        let ahead = Quat::from_rotation_y(p.yaw) * Vec3::NEG_Z;
        let (pos, pace) = (p.pos, p.vel.dot(ahead).max(0.0));
        p.since_shot = 0.0;
        p.kit.plow();
        let halt = !inp.heavy || p.kit.tap || p.kit.spent || p.air > LEAP;
        if p.air > LEAP {
            // un salto la interrompe soltanto: col tasto ancora giù riparte dove si atterra
            p.kit.eager = LEAP;
        }
        let k = p.kit.push.as_mut().unwrap();
        k.t += DT;
        k.since += DT;
        k.spin += pace * DT / girth(k.load);
        // lasciato il tasto, finito il fiato, alzato da terra, o un colpo di lama: il rotolo parte
        if halt {
            let load = k.load;
            p.kit.push = None;
            if load > LEAST {
                let at = self.soil.on(pos + ahead * BLADE_AT);
                let at = at.with_y(at.y.max(pos.y - 0.3));
                let road = ROAD.0 + (ROAD.1 - ROAD.0) * load;
                out.ev.push(Ev::Hurl { at, dir: ahead, load });
                self.rolls.push(Roll { at, prev: at, dir: ahead, load, spin: 0.0, speed: SPEED, road, hit: vec![] });
            }
            return;
        }
        let across = ahead.cross(Vec3::Y);
        let blade = pos + ahead * BLADE_AT;
        let strip = |c: Vec3| {
            let d = flat(c - pos);
            let l = d.dot(ahead);
            if l > 0.35 && l < BLADE_AT + 0.30 && d.dot(across).abs() < HALF { 2.0 } else { 0.0 }
        };
        let got = self.scour(blade.with_y(pos.y), 1.9, ahead, 0.0, strip, out);
        self.reward(got.shut);
        let k = self.players[i].kit.push.as_mut().unwrap();
        k.load = (k.load + got.much / FULL).min(1.0);
        k.beat -= DT;
        if got.much > 0.0 && k.beat <= 0.0 {
            k.beat = 0.09;
            out.ev.push(Ev::Peel { at: self.soil.on(blade), dir: ahead, load: k.load });
        }
        self.shoulder(i, ahead, out);
    }

    /// Chi carica si fa largo: pulci e scorticati volano via, al Rigattiere salta un pezzo di corazza.
    fn shoulder(&mut self, i: usize, ahead: Vec3, out: &mut Out) {
        let pos = self.players[i].pos;
        let across = ahead.cross(Vec3::Y);
        let mut hit = std::mem::take(&mut self.players[i].kit.push.as_mut().unwrap().hit);
        hit.iter_mut().for_each(|h| h.1 -= DT);
        hit.retain(|h| h.1 > 0.0);
        let near = |c: Vec3, r: f32| {
            let d = flat(c - pos);
            let l = d.dot(ahead);
            l > -0.1 && l < FRONT.0 + r && d.dot(across).abs() < FRONT.1 + r && (c.y - pos.y).abs() < 2.2
        };
        // come uno spazzaneve: avanti, e fuori dalla strada
        let away = |c: Vec3| {
            let s = flat(c - pos).dot(across);
            (ahead + across * (0.35 * s.signum() + 0.25 * s)).normalize_or(ahead)
        };
        self.ascend(|c, r| near(c, r * 0.4), out);
        let (mut toil, mut struck) = (0.0, None);
        for k in 0..self.fleas.len() {
            let f = &mut self.fleas[k];
            let c = f.center();
            if f.alive && !f.held() && near(c, 0.15) && !hit.iter().any(|h| h.0 == f.id) {
                hit.push((f.id, AGAIN));
                f.toss(away(c) * FLING.0 + Vec3::Y * 3.4, &mut self.rng);
                self.touch(self.fleas[k].id);
                (toil, struck) = (toil + WEIGHT.0, Some(c));
            }
        }
        for k in 0..self.pack.len() {
            let f = &mut self.pack[k];
            let c = f.center();
            if f.alive && near(c, 0.35) && !hit.iter().any(|h| h.0 == f.id) {
                hit.push((f.id, AGAIN));
                f.toss(away(c) * FLING.1 + Vec3::Y * 2.4, &mut self.rng, out);
                self.touch(self.pack[k].id);
                (toil, struck) = (toil + WEIGHT.1, Some(c));
            }
        }
        for k in 0..self.hoard.len() {
            let c = self.hoard[k].center();
            let id = u32::MAX - k as u32;
            if !near(c, 0.7) || hit.iter().any(|h| h.0 == id) {
                continue;
            }
            hit.push((id, 1.2));
            (toil, struck) = (toil + WEIGHT.2, Some(c));
            self.hoard[k].shove(ahead * 4.0);
            // la lama si infila sotto la corazza più vicina e la fa saltare
            let o = pos + Vec3::Y * 1.2;
            let far = |s: usize| Some((self.hoard[k].slab(s)?.body.pose.translation, s));
            let best = (0..SPOTS).filter_map(far).min_by(|a, b| a.0.distance(o).total_cmp(&b.0.distance(o)));
            if let Some((at, s)) = best {
                out.ev.push(Ev::Cut(at));
                out.ev.push(Ev::Sound(Snd::Crack, at, 1.0));
                self.hoard[k].wrench(s, vec3(-ahead.x, 0.6, -ahead.z) * 2.6, &mut self.rng, out);
            }
        }
        for c in &self.chunks {
            let b = &mut self.phys.bodies[c.rb];
            let at = b.center_of_mass();
            if near(at, 0.0) && b.linvel().dot(ahead) < 5.0 {
                b.apply_impulse((away(at) + Vec3::Y * 0.4) * 3.0 * b.mass().min(60.0), true);
            }
        }
        if let Some(c) = struck {
            let at = (pos + ahead * 1.3).with_y(c.y);
            out.ev.push(Ev::Shove { at, dir: ahead });
        }
        let k = &mut self.players[i].kit;
        k.toil(toil);
        let p = k.push.as_mut().unwrap();
        p.hit = hit;
        if struck.is_some() {
            p.since = 0.0;
        }
    }

    /// I rotoli lanciati: travolgono, raccolgono altro sporco per strada, si spaccano contro ciò che è duro.
    pub(super) fn run_rolls(&mut self, out: &mut Out) {
        let mut rolls = std::mem::take(&mut self.rolls);
        rolls.retain_mut(|r| self.roll(r, out));
        self.rolls = rolls;
    }

    /// Vero se il rotolo va avanti.
    fn roll(&mut self, r: &mut Roll, out: &mut Out) -> bool {
        r.prev = r.at;
        let g = girth(r.load);
        let step = r.speed * DT;
        // muri, telai, portali: ci si spacca contro
        let mid = r.at + Vec3::Y * g.max(0.3);
        let (t, target, n, m) = self.raycast(mid, r.dir, g + step);
        let hard = matches!(target, Target::Prop(_) | Target::Portal(_));
        let next = self.soil.on(r.at + r.dir * step);
        // un gradino troppo alto o un salto nel vuoto lo fermano
        let bump = next.y - r.at.y;
        if hard {
            let at = mid + r.dir * t;
            self.land(target, at, r.dir, n, m, &crush(r.load), out);
        }
        if hard || bump > 0.35 || bump < -1.2 || r.road <= 0.0 {
            self.burst_roll(r, out);
            return false;
        }
        r.at = next;
        r.road -= step;
        r.spin += step / g;
        // sullo sporco cresce ancora, come una palla di neve
        let (at, dir) = (r.at, r.dir);
        let across = dir.cross(Vec3::Y);
        let half = HALF * (0.55 + 0.45 * r.load);
        let strip = |c: Vec3| {
            let d = flat(c - at);
            if d.dot(across).abs() < half && d.dot(dir).abs() < 0.35 { 2.0 } else { 0.0 }
        };
        let got = self.scour(at, 0.9, dir, 0.0, strip, out);
        self.reward(got.shut);
        r.load = (r.load + got.much / FULL * 0.6).min(1.0);
        let hits = |c: Vec3, w: f32| {
            let d = flat(c - at);
            d.dot(across).abs() < HALF + w && d.dot(dir).abs() < g + w + 0.1 && (c.y - at.y).abs() < 1.7
        };
        self.prick(|c| hits(c, 0.35).then_some((1.0, dir)), out);
        for k in 0..self.fleas.len() {
            if self.fleas[k].alive && hits(self.fleas[k].center(), 0.35) {
                // la carne lo ingrossa e lo fa andare più lontano
                r.load = (r.load + MEAT).min(1.0);
                r.road = (r.road + 1.0).min(ROAD.1);
                self.fleas[k].die(dir, 3.2, &mut self.rng, out);
                self.touch(self.fleas[k].id);
            }
        }
        for k in 0..self.pack.len() {
            let (c, id) = (self.pack[k].center(), self.pack[k].id);
            if !hits(c, 0.45) || r.hit.contains(&id) {
                continue;
            }
            r.hit.push(id);
            self.touch(id);
            self.pack[k].swat(c, dir * (5.0 + 6.0 * r.load), out);
            // in basso, alle zampe; se è grosso gli passa sopra e prende anche il corpo
            let o = at - dir * (g + 0.6) + Vec3::Y * 0.5;
            let f = &mut self.pack[k];
            for up in [-0.15, 0.10].into_iter().take(if r.load > 0.6 { 2 } else { 1 }) {
                let d = (c + Vec3::Y * up - o).normalize_or(dir);
                if let Some((t, b, _, m)) = f.raycast(o, d, 4.0).filter(|_| f.alive) {
                    out.ev.push(Ev::Sound(super::knock(m, false), o + d * t, 1.2));
                    f.damage(b, o + d * t, dir, &crush(r.load), &mut self.rng, out);
                }
            }
            if r.load > 0.45 && f.alive {
                f.toss(dir * (3.5 + 4.0 * r.load) + Vec3::Y * (1.8 + 2.0 * r.load), &mut self.rng, out);
            }
            r.speed = (r.speed * 0.95).max(SPEED * 0.6);
            r.load *= 0.94;
        }
        for k in 0..self.hoard.len() {
            let c = self.hoard[k].center();
            if !hits(c, 1.0) {
                continue;
            }
            // il corazzato lo ferma: ne prende tutto il peso
            let o = at - dir * 1.2 + Vec3::Y * 0.8;
            let d = (c - o).normalize_or(dir);
            if let Some((t, b, _, m)) = self.hoard[k].raycast(o, d, 5.0) {
                out.ev.push(Ev::Sound(super::knock(m, false), o + d * t, 1.4));
                self.hoard[k].damage(b, o + d * t, dir, &crush(r.load), &mut self.rng, out);
            }
            self.hoard[k].shove(dir * (1.5 + 3.5 * r.load));
            self.burst_roll(r, out);
            return false;
        }
        true
    }

    /// Il rotolo si disfa: una botta attorno, e lo sporco non torna a terra.
    fn burst_roll(&mut self, r: &Roll, out: &mut Out) {
        let far = 1.2 + 3.3 * r.load;
        out.ev.push(Ev::Splat { at: r.at, load: r.load });
        let away = |c: Vec3| flat(c - r.at).normalize_or(r.dir);
        let feel = |c: Vec3| (1.0 - (c - r.at).length() / far).max(0.0);
        self.prick(|c| (feel(c) > 0.2).then(|| (1.0, away(c))), out);
        for k in 0..self.fleas.len() {
            let f = &mut self.fleas[k];
            let q = feel(f.center());
            if q > 0.35 && f.alive {
                f.die(away(f.pos), 3.2, &mut self.rng, out);
                self.touch(self.fleas[k].id);
            } else if q > 0.0 && !f.held() {
                f.toss(away(f.pos) * (3.0 + 4.0 * q) + Vec3::Y * 3.0, &mut self.rng);
            }
        }
        for f in &mut self.pack {
            let q = feel(f.center());
            if q <= 0.0 || !f.alive {
                continue;
            }
            let (o, d) = (r.at + Vec3::Y * 0.4, (f.center() - r.at).normalize_or(r.dir));
            if q > 0.35
                && !r.hit.contains(&f.id)
                && let Some((t, b, ..)) = f.raycast(o, d, far)
            {
                f.damage(b, o + d * t, d, &crush(r.load * 0.6), &mut self.rng, out);
            }
            f.toss(away(f.pos) * 5.0 * q + Vec3::Y * (1.5 + 2.5 * q), &mut self.rng, out);
        }
    }
}

/// La botta di un rotolo secondo quanto è grosso: pieno vale quasi due colpi di Punzone.
fn crush(load: f32) -> Shot {
    Shot {
        radius: 0.20 + 0.14 * load,
        wide: 0.30 + 0.22 * load,
        power: 2.2 + 5.2 * load,
        force: 4.0 + 5.0 * load,
        pierce: 1.5 + 1.2 * load,
        crack: 0.6 + 0.35 * load,
        way: super::Way::Pierce,
        ..BLADE
    }
}
