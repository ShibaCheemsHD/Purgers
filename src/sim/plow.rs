//! La spinta: la lama piantata a terra raccoglie lo sporco in un rotolo, che lasciando il tasto parte in avanti.
//!
//! Il rotolo è insieme il premio e l'arma: più se ne è raccolto, più è grosso, più rallenta chi spinge e più fa male.
use super::arms::{BLADE, Kit};
use super::flayed::flat;
use super::{DT, Ev, Input, Out, RUN, Shot, Target, WALK, World};
use bevy::math::{Quat, Vec3};

/// Dove striscia la lama davanti a chi spinge, e mezza larghezza della striscia che lascia pulita.
pub const BLADE_AT: f32 = 1.45;
pub const HALF: f32 = 0.72;
/// Sporco che riempie il rotolo: circa otto metri di striscia dove è spesso.
const FULL: f32 = 6.6;
/// Sotto questa parte non c'è niente da lanciare.
const LEAST: f32 = 0.06;
/// Velocità di chi spinge, a rotolo vuoto e pieno.
const PACE: (f32, f32) = (RUN * 0.95, WALK * 0.75);
/// Quanto si tiene premuto prima che il colpo diventi una spinta.
pub const HOLD: f32 = 0.28;
/// Rotolo lanciato: velocità, strada che fa da vuoto e da pieno.
const SPEED: f32 = 13.0;
const ROAD: (f32, f32) = (6.0, 26.0);
/// Quanto ingrossa il rotolo una pulce raccolta dalla lama, o travolta in corsa.
const MEAT: (f32, f32) = (0.06, 0.04);

/// La lama è a terra.
#[derive(Clone, Default)]
pub struct Push {
    /// Quanto è grosso il rotolo, 0..1.
    pub load: f32,
    pub t: f32,
    /// Quanto è girato, in radianti.
    pub spin: f32,
    beat: f32,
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

impl Kit {
    /// La lama può andare a terra: il tasto è tenuto, e il colpo in corso ha già tagliato.
    pub(super) fn plants(&self) -> bool {
        self.held > HOLD
            && self
                .swing
                .as_ref()
                .is_none_or(|s| !s.heavy && s.t > s.beat().edge.1 + if s.step == 2 { 0.30 } else { 0.06 })
    }
}

impl World {
    /// Un istante di spinta: la striscia davanti si stacca e si arrotola.
    pub(super) fn push(&mut self, i: usize, inp: &Input, out: &mut Out) {
        let p = &mut self.players[i];
        let ahead = Quat::from_rotation_y(p.yaw) * Vec3::NEG_Z;
        let (pos, pace) = (p.pos, p.vel.dot(ahead).max(0.0));
        p.since_shot = 0.0;
        let k = p.kit.push.as_mut().unwrap();
        k.t += DT;
        k.spin += pace * DT / girth(k.load);
        // alzato da terra, o lasciato il tasto: il rotolo parte
        if !inp.fire || p.air > 0.15 {
            let load = k.load;
            p.kit.push = None;
            p.cd = p.cd.max(0.22);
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
        // gli scorticati li sposta di peso, senza ferirli
        let force = pace.max(1.5);
        let near = |c: Vec3, r: f32| {
            let d = flat(c - pos);
            let l = d.dot(ahead);
            l > 0.2 && l < BLADE_AT + r && d.dot(across).abs() < HALF + r * 0.5 && (c.y - pos.y).abs() < 1.8
        };
        // le pulci finiscono nel rotolo
        for k in 0..self.fleas.len() {
            let c = self.fleas[k].center();
            if !self.fleas[k].alive || !near(c, 0.35) {
                continue;
            }
            self.fleas[k].swallow(out);
            self.touch(self.fleas[k].id);
            let q = self.players[i].kit.push.as_mut().unwrap();
            q.load = (q.load + MEAT.0).min(1.0);
            out.ev.push(Ev::Peel { at: c, dir: ahead, load: q.load });
        }
        for f in &mut self.pack {
            if near(f.center(), 0.8) {
                f.shove(ahead * force * 9.0 * DT);
            }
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
        let hard = matches!(target, Target::Prop(_) | Target::Portal(_) | Target::Giant(..));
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
                r.load = (r.load + MEAT.1).min(1.0);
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
