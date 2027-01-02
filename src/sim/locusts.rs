//! Le Locuste: insetti veri, uno per uno. Ognuna salta addosso, si aggrappa a un punto preciso della carne e resta
//! lì anche se il corpo si muove; morde, strappa, scava, e quando sotto c'è solo osso cerca un altro punto.
use super::miracle::{Foe, Who};
use super::*;
use bevy::math::Quat;
use std::collections::BTreeMap;

/// Quante se ne vedono al massimo addosso a tutti insieme.
const SWARM: usize = 130;
/// Quanto resiste chi ne è coperto.
pub const EATEN: f32 = 2.6;
/// Un morso: giù la testa, presa, strappo. La carne cede a `SNAP`.
pub const BITE: f32 = 0.42;
pub const SNAP: f32 = 0.60;
/// Quanto ci mettono a sparire quando volano via.
pub const AWAY: f32 = 1.1;

/// Quante lavorano sullo stesso nemico.
fn room(f: &Foe) -> usize {
    match f.who {
        Who::Flea(_) => 2,
        Who::Hoarder(_) | Who::Wheel(_) | Who::Bellows(_) => 18,
        Who::Otre(_) => 7,
        _ => 8,
    }
}

/// Un punto della superficie di un pezzo di corpo, nelle sue coordinate: chi ci sta aggrappato lo segue da solo.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hold {
    pub body: u32,
    pub at: Vec3,
    pub up: Vec3,
    /// Verso dove guarda, lungo la superficie.
    pub go: Vec3,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bug {
    /// Un salto con le ali aperte. `t` parte da sotto zero: prima si acquatta.
    Leap { from: Vec3, dur: f32, high: f32 },
    /// Aggrappata, a mordere.
    Eat,
    /// Zampetta fin dove c'è ancora carne.
    Crawl { from: Hold },
    /// Scrollata via da chi si dimena.
    Thrown,
    Leave { dir: Vec3 },
}
pub struct Locust {
    pub id: u32,
    pub act: Bug,
    pub t: f32,
    pub size: f32,
    pub hold: Option<Hold>,
    /// Dov'è quando non è aggrappata, adesso e al passo prima.
    pub at: Vec3,
    pub was: Vec3,
    pub vel: Vec3,
    pub foe: u32,
    /// Morsi dati qui, e quanta carne ha portato via l'ultimo.
    bites: u32,
    pub full: f32,
}
impl Locust {
    fn set(&mut self, act: Bug) {
        (self.act, self.t) = (act, 0.0);
    }
    /// Un numero suo, 0..1, uguale per tutta la vita.
    pub fn own(&self, k: u32) -> f32 {
        (self.id.wrapping_mul(0x9e37_79b1).wrapping_add(k.wrapping_mul(0x85eb_ca6b)) >> 12 & 0xfff) as f32 / 4096.0
    }
}

impl World {
    /// Il pezzo di corpo `id`: ancora addosso a un nemico, o già staccato e per terra.
    pub fn flesh(&self, id: u32) -> Option<&Body> {
        let on = self.pack.iter().flat_map(|f| f.bodies()).chain(self.hoard.iter().flat_map(|h| h.bodies()));
        let on = on.chain(self.fleas.iter().flat_map(|f| f.bodies())).chain(self.otri.iter().flat_map(|o| o.bodies()));
        let on = on.chain(self.kites.iter().flat_map(|k| k.bodies())).chain(self.wheels.iter().flat_map(|w| w.bodies())).chain(self.bellows.iter().flat_map(|w| w.bodies()));
        on.chain(self.chunks.iter().map(|c| &c.body)).find(|b| b.id == id)
    }
    /// Un punto della superficie di `f` dalla parte di `from`, possibilmente di carne.
    fn cling(&mut self, f: &Foe, from: Vec3) -> Option<Hold> {
        let all: Vec<&Body> = match f.who {
            Who::Flayed(i) => self.pack[i].bodies().collect(),
            Who::Hoarder(i) => self.hoard[i].bodies().collect(),
            Who::Flea(i) => self.fleas[i].bodies().collect(),
            Who::Otre(i) => self.otri[i].bodies().collect(),
            Who::Kite(i) => self.kites[i].bodies().collect(),
            Who::Wheel(i) => self.wheels[i].bodies().collect(),
            Who::Bellows(i) => self.bellows[i].bodies().collect(),
            Who::Soldier(_) => return None,
        };
        let r = &mut self.rng;
        let mut spare = None;
        for _ in 0..7 {
            let k = if r.f() < 0.45 { 0 } else { (r.f() * all.len() as f32) as usize };
            let b = all.get(k)?;
            let inv = b.pose.rotation.inverse();
            let half = b.grid.dims.as_vec3() * b.grid.size * 0.5;
            let goal = b.grid.origin + half + half * vec3(r.s(), r.s(), r.s()) * 0.75;
            // da ogni parte, un po' di più da quella da cui arriva e da sopra: lì si vedono
            let side = (flat(from - f.at).normalize_or(Vec3::X) * 0.6 + Vec3::Y * 0.5 + vec3(r.s(), r.s(), r.s()) * 1.3).normalize_or(Vec3::Y);
            let head = (Vec3::Y * 0.8 + vec3(r.s(), r.s(), r.s())).normalize_or(Vec3::X);
            let Some((h, soft)) = land(b, goal, inv * side, inv * head) else { continue };
            if soft {
                return Some(h);
            }
            spare = spare.or(Some(h));
        }
        spare
    }

    pub(super) fn run_locusts(&mut self, out: &mut Out) {
        let sick = |w: &World, id: u32| w.miracles.marks.get(&id).map_or(0.0, |m| m.locusts);
        if self.miracles.locusts.is_empty() && !self.miracles.marks.values().any(|m| m.locusts > 0.0) {
            return;
        }
        let foes: Vec<Foe> = self.foes().into_iter().filter(|f| sick(self, f.id) > 0.0).collect();
        let mut all = std::mem::take(&mut self.miracles.locusts);
        let whole: usize = foes.iter().map(room).sum();
        let share = (SWARM as f32 / whole.max(1) as f32).min(1.0);
        let want = |f: &Foe| ((room(f) as f32 * share) as usize).max(2);
        let mut busy: BTreeMap<u32, usize> = BTreeMap::new();
        for b in all.iter().filter(|b| !matches!(b.act, Bug::Leave { .. })) {
            *busy.entry(b.foe).or_default() += 1;
        }
        for b in &mut all {
            self.gnaw_on(b, &foes, &mut busy, &want, out);
        }
        // le altre sbucano dalla marea, ai piedi di chi è stato preso
        for f in &foes {
            for _ in busy.get(&f.id).copied().unwrap_or(0)..want(f) {
                if all.len() >= SWARM + 40 || sick(self, f.id) < 0.5 {
                    break;
                }
                let r = &mut self.rng;
                let a = r.f() * TAU;
                let p = f.at + vec3(a.cos(), 0.0, a.sin()) * (f.r + 0.7 + 1.3 * r.f());
                // sulle pulci vanno le piccole: grandi le nascondevano
                let slim = if matches!(f.who, Who::Flea(_)) { 0.62 } else { 1.0 };
                let (size, wait, dur, high) = ((1.05 + 0.40 * r.f()) * slim, 0.45 * r.f(), 0.26 + 0.10 * r.f(), 0.5 + 0.5 * r.f());
                let at = self.soil.on(p);
                let id = (self.tick.wrapping_mul(977)).wrapping_add(all.len() as u32 * 31).wrapping_add(f.id);
                let act = Bug::Leap { from: at, dur, high };
                let hold = self.cling(f, at);
                all.push(Locust { id, act, t: -0.06 - wait, size, hold, at, was: at, vel: Vec3::ZERO, foe: f.id, bites: 0, full: 0.0 });
            }
        }
        all.retain(|b| !(matches!(b.act, Bug::Leave { .. }) && b.t > AWAY));
        self.miracles.locusts = all;
        // chi ne è coperto si dimena, sempre più debole
        for f in &foes {
            let Who::Flayed(i) = f.who else { continue };
            let on = self.miracles.locusts.iter().filter(|b| b.foe == f.id && matches!(b.act, Bug::Eat | Bug::Crawl { .. })).count();
            if on > 1 && self.pack[i].still <= 0.0 {
                self.writhe(i, f, on, sick(self, f.id), out);
            }
        }
    }

    /// Si contorce, e ogni tanto uno scossone ne butta via una.
    fn writhe(&mut self, i: usize, f: &Foe, on: usize, left: f32, out: &mut Out) {
        let own = f.id as f32 * 1.7;
        let t = self.tick as f32 * DT + own;
        let s = (t * 1.35).fract();
        let jerk = (1.0 - s / 0.30).max(0.0);
        let a = own + (t * 1.35).floor() * 2.4 + t * 3.0;
        let dir = vec3(a.cos(), 0.35 + 0.5 * (t * 9.0).sin(), a.sin());
        let load = (on as f32 / 8.0).min(1.0) * (0.35 + left / EATEN).min(1.0);
        let c = self.pack[i].center();
        self.pack[i].tug(None, c + dir, load * (0.22 + 0.95 * jerk));
        if s < DT * 1.35 && left > 0.5 {
            out.ev.push(Ev::Sound(Snd::Grunt, f.at, 0.7));
            let mut lost = 0;
            for b in self.miracles.locusts.iter_mut().filter(|b| b.foe == f.id && b.act == Bug::Eat) {
                if lost < 1 && self.rng.f() < 0.06 {
                    lost += 1;
                    let v = (flat(b.at - f.at).normalize_or(dir) + dir * 0.4) * (3.4 + 1.8 * self.rng.f());
                    b.vel = v + Vec3::Y * (1.6 + 1.2 * self.rng.f());
                    b.hold = None;
                    b.set(Bug::Thrown);
                }
            }
        }
    }

    fn gnaw_on(&mut self, b: &mut Locust, foes: &[Foe], busy: &mut BTreeMap<u32, usize>, want: &impl Fn(&Foe) -> usize, out: &mut Out) {
        b.t += DT;
        b.was = b.at;
        b.full = (b.full - DT / 0.30).max(0.0);
        let foe = foes.iter().find(|f| f.id == b.foe).copied();
        // il pezzo a cui è aggrappata può staccarsi: lei resta sopra e lo segue
        let spot = b.hold.and_then(|h| self.flesh(h.body).map(|p| (p.pose.transform_point(h.at), p.pose.rotation * h.up)));
        if spot.is_none() && matches!(b.act, Bug::Eat | Bug::Crawl { .. }) {
            b.hold = None;
            b.vel = Vec3::Y * 2.0;
            b.set(Bug::Thrown);
        }
        if foe.is_none() && !matches!(b.act, Bug::Leave { .. }) && (b.t > 0.10 + 0.35 * b.own(1) || b.hold.is_none()) {
            // finito il pasto: chi trova un altro pasto ci salta, le altre se ne vanno
            let free = foes.iter().filter(|f| busy.get(&f.id).copied().unwrap_or(0) < want(f) && f.at.distance(b.at) < 9.0);
            if let Some(f) = free.min_by(|p, q| p.at.distance(b.at).total_cmp(&q.at.distance(b.at))) {
                *busy.entry(f.id).or_default() += 1;
                b.foe = f.id;
                self.spring(b, f, 0.0);
            } else {
                let a = b.own(2) * TAU;
                b.hold = None;
                b.set(Bug::Leave { dir: vec3(a.cos(), 0.9 + 0.6 * b.own(3), a.sin()) });
            }
            return;
        }
        match b.act {
            Bug::Leap { from, dur, high } => {
                if b.t < 0.0 {
                    return;
                }
                let Some((goal, up)) = spot else {
                    match foe {
                        Some(f) => b.hold = self.cling(&f, b.at),
                        None => b.set(Bug::Thrown),
                    }
                    return;
                };
                let k = (b.t / dur).min(1.0);
                // arriva da fuori, contro la pelle
                let mid = from.lerp(goal, 0.6) + Vec3::Y * high + up * high.min(0.35);
                b.at = from.lerp(mid, k).lerp(mid.lerp(goal, k), k);
                b.vel = (b.at - b.was) / DT;
                if k >= 1.0 {
                    b.bites = 0;
                    b.set(Bug::Eat);
                    // ognuna col suo ritmo
                    b.t = -0.12 * b.own(4);
                    if let (Some(Who::Flayed(i)), true) = (foe.map(|f| f.who), b.own(5) < 0.5) {
                        // la botta di chi arriva si sente
                        self.pack[i].tug(None, goal - up, 1.6);
                    }
                    if b.own(6) < 0.3 {
                        out.ev.push(Ev::Sound(Snd::Splat, goal, 0.25));
                    }
                }
            }
            Bug::Eat => {
                b.at = spot.map_or(b.at, |s| s.0);
                let was = b.t - DT;
                if was < BITE * SNAP && b.t >= BITE * SNAP {
                    let got = self.bite(b, foe.as_ref(), out);
                    b.full = if got > 0 { 1.0 } else { 0.0 };
                    b.bites += if got > 5 { 1 } else { 3 };
                }
                if b.t >= BITE {
                    b.t -= BITE;
                    if b.bites >= 3 {
                        b.bites = 0;
                        self.wander(b, foe.as_ref());
                    }
                }
            }
            Bug::Crawl { .. } => {
                b.at = spot.map_or(b.at, |s| s.0);
                if b.t >= 0.24 {
                    b.set(Bug::Eat);
                }
            }
            Bug::Thrown => {
                b.vel.y -= 13.0 * DT;
                b.at += b.vel * DT;
                let low = self.soil.at(b.at) + 0.03;
                if b.at.y < low {
                    b.at.y = low;
                    b.vel = vec3(b.vel.x * 0.5, b.vel.y.abs() * 0.25, b.vel.z * 0.5);
                }
                if b.t > 0.55 + 0.35 * b.own(7)
                    && let Some(f) = foe
                {
                    self.spring(b, &f, 0.10);
                }
            }
            Bug::Leave { dir } => {
                b.vel += (dir * 7.5 - b.vel) * (5.0 * DT);
                b.at += b.vel * DT;
            }
        }
    }
    /// Si lancia su `f` da dov'è, dopo essersi acquattata per `wait`.
    fn spring(&mut self, b: &mut Locust, f: &Foe, wait: f32) {
        b.hold = self.cling(f, b.at);
        let far = b.at.distance(f.at);
        let dur = (0.20 + far * 0.055).min(0.65);
        b.set(Bug::Leap { from: b.at, dur, high: (0.42 * far).min(0.35 + 0.16 * far) });
        b.t = -wait;
    }
    /// Qui sotto c'è solo osso: più in là sullo stesso pezzo, o un salto su un altro.
    fn wander(&mut self, b: &mut Locust, foe: Option<&Foe>) {
        let Some(old) = b.hold else { return };
        // cerca carne lì attorno, sempre più in là: saltare via è l'ultima scelta
        for go_on in 0..5 {
            let r = &mut self.rng;
            let (x, turn) = (r.s(), r.s() * (1.2 + 0.5 * go_on as f32));
            let reach = 0.14 + 0.16 * r.f() + 0.06 * go_on as f32;
            let Some(p) = self.flesh(old.body) else { break };
            let go = Quat::from_axis_angle(old.up, turn + if x > 0.6 { 2.0 } else { 0.0 }) * old.go;
            if let Some((h, true)) = land(p, old.at + go * reach - old.up * 0.12, old.up, go) {
                b.hold = Some(h);
                return b.set(Bug::Crawl { from: old });
            }
        }
        if let Some(f) = foe {
            self.spring(b, f, 0.05);
        }
    }
    /// La carne attorno alle mandibole viene via; chi morde scende nella ferita che ha fatto.
    fn bite(&mut self, b: &mut Locust, foe: Option<&Foe>, out: &mut Out) -> usize {
        let Some(h) = b.hold else { return 0 };
        let jaws = h.at + h.go * 0.11 * b.size - h.up * 0.03;
        let r = &mut self.rng;
        if r.f() < 0.22 {
            out.ev.push(Ev::Sound(Snd::Flesh, b.at, 0.22));
        }
        let got = match foe.map(|f| f.who) {
            Some(Who::Flayed(i)) if self.pack[i].still <= 0.0 => self.pack[i].nibble(h.body, jaws, 0.085 * b.size.min(1.5), r, out),
            // corazza o vescica: si vede il sangue, la vita la toglie la Piaga
            Some(_) => return 6,
            None => 0,
        };
        if let Some((n, _)) = self.flesh(h.body).and_then(|p| land(p, h.at - h.up * 0.12, h.up, h.go)) {
            // non sprofonda di colpo: al massimo mezzo palmo per morso
            b.hold = Some(Hold { at: h.at + (n.at - h.at).clamp_length_max(0.06), up: (h.up * 2.0 + n.up).normalize_or(h.up), ..n });
        }
        got
    }
}

/// Dove si posa sul pezzo `b` chi scende verso `goal` da `up` (tutto nelle coordinate del pezzo), e se lì c'è carne.
fn land(b: &Body, goal: Vec3, up: Vec3, head: Vec3) -> Option<(Hold, bool)> {
    let up = up.normalize_or(Vec3::Y);
    let hit = b.grid.raycast(goal + up * 2.2, -up, 4.4)?;
    let at = goal + up * (2.2 - hit.t);
    let up = (up + hit.normal * 0.7).normalize_or(up);
    let go = (head - up * head.dot(up)).normalize_or(up.any_orthonormal_vector());
    let soft = matches!(b.grid.get(hit.cell), mat::FLESH | mat::MUSCLE | mat::MUSCLE_Z | mat::SINEW | mat::TAR);
    Some((Hold { body: b.id, at, up, go }, soft))
}
