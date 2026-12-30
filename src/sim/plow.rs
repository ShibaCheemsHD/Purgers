//! Il destro del Raschiatoio. Tenuto, spala: la lama va a terra, si allarga per miracolo fino a otto metri e in poco più
//! di un secondo pulisce un quadrato, buttando tutti in alto e in avanti. Un clic solo invece la porta sopra la testa e la
//! schianta giù: spacca ciò che c'è davanti, e le gole per prime.
//!
//! I due cominciano con lo stesso gesto, la lama che si alza: li distingue quanto si tiene il tasto.
use super::arms::BLADE;
use super::flayed::flat;
use super::hoarder::SPOTS;
use super::{DT, Ev, Input, Out, Shot, Snd, Target, World};
use bevy::math::{Quat, Vec3, vec3};

/// Dove striscia la lama davanti a chi spala, e mezza larghezza di com'è fatta e di com'è cresciuta.
pub const BLADE_AT: f32 = 1.45;
pub const HALF: f32 = 0.72;
pub const WIDE: f32 = 4.0;
/// Secondi in cui la lama cresce, quasi da fermi, e in tutto.
pub const GROW: f32 = 0.22;
pub const LONG: f32 = 1.12;
/// Passo di chi spala: mentre cresce, e dopo.
const PACE: (f32, f32) = (1.2, 9.2);
/// Sporco che riempie il rotolo: circa due terzi del quadrato, dove è spesso.
const FULL: f32 = 24.0;
/// Sotto questa parte non c'è niente da lanciare.
const LEAST: f32 = 0.06;
/// Fin dove davanti alla lama prende chi c'è.
const FRONT: f32 = 2.3;
/// Come partono pulci e scorticati, avanti e in alto: ricadono oltre il pulito. E secondi prima che lo stesso riprenda
/// un'altra botta.
const FLING: (f32, f32) = (10.5, 8.2);
const AGAIN: f32 = 1.1;
/// Secondi staccati da terra oltre i quali la lama non raschia più: un sobbalzo su un corpo non conta.
const LEAP: f32 = 0.70;
/// Rotolo lanciato: velocità, strada che fa da vuoto e da pieno, e mezza larghezza.
const SPEED: f32 = 13.0;
const ROAD: (f32, f32) = (6.0, 20.0);
pub const BALE: f32 = 1.3;
/// Quanto ingrossa il rotolo una pulce travolta in corsa.
const MEAT: f32 = 0.04;

/// Il colpo dall'alto: entro quanto va lasciato il tasto, quando arriva, quanto dura in tutto.
pub const HOLD: f32 = 0.16;
pub const HIT: f32 = 0.50;
pub const DONE: f32 = 0.96;
/// Dove cade davanti a chi lo dà, e quanto prende attorno.
const FALL: f32 = 2.2;
const ROUND: f32 = 2.3;
/// Più del Punzone, su un punto solo; e quello che arriva a chi sta attorno.
const SLAM: Shot = Shot {
    way: super::Way::Burst,
    radius: 0.42,
    wide: 0.62,
    power: 8.5,
    force: 12.0,
    pierce: 3.0,
    crack: 1.3,
    heat: 0.0,
};

/// La lama è a terra, e spala.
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
    /// Velocità a cui si spala.
    pub fn pace(&self) -> f32 {
        if self.t < GROW { PACE.0 } else { PACE.1 }
    }
    /// Quanto è cresciuta la lama, 0..1.
    pub fn grown(&self) -> f32 {
        let u = (self.t / GROW).clamp(0.0, 1.0);
        u * u * (3.0 - 2.0 * u)
    }
    pub fn half(&self) -> f32 {
        HALF + (WIDE - HALF) * self.grown()
    }
}

/// La lama sopra la testa, che poi cade. Finché il tasto è giù può ancora diventare una spalata.
#[derive(Clone, Default)]
pub struct Slam {
    pub t: f32,
    free: bool,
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
        let Some(k) = &mut p.kit.push else { return };
        k.t += DT;
        k.since += DT;
        k.spin += pace * DT / girth(k.load);
        // partita va fino in fondo da sola; la troncano un colpo di lama, un salto, o l'indietro
        let halt = k.t >= LONG || p.kit.tap || inp.jump || p.air > LEAP || inp.mv.y < -0.1 && k.t > GROW;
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
        let half = k.half();
        let across = ahead.cross(Vec3::Y);
        let blade = pos + ahead * BLADE_AT;
        let strip = |c: Vec3| {
            let d = flat(c - pos);
            let l = d.dot(ahead);
            if l > 0.35 && l < BLADE_AT + 0.30 && d.dot(across).abs() < half { 2.0 } else { 0.0 }
        };
        let got = self.scour(blade.with_y(pos.y), half + 0.9, ahead, 0.0, strip, out);
        self.reward(got.shut);
        let k = self.players[i].kit.push.as_mut().unwrap();
        k.load = (k.load + got.much / FULL).min(1.0);
        k.beat -= DT;
        if got.much > 0.0 && k.beat <= 0.0 {
            k.beat = 0.09;
            out.ev.push(Ev::Peel { at: self.soil.on(blade), dir: ahead, load: k.load, half });
        }
        self.shoulder(i, ahead, half, out);
    }

    /// La lama li raccoglie da sotto: pulci e scorticati volano in alto e in avanti, il Rigattiere arretra e perde un pezzo
    /// di corazza. I miniboss non si spostano.
    fn shoulder(&mut self, i: usize, ahead: Vec3, half: f32, out: &mut Out) {
        let pos = self.players[i].pos;
        let across = ahead.cross(Vec3::Y);
        let mut hit = std::mem::take(&mut self.players[i].kit.push.as_mut().unwrap().hit);
        hit.iter_mut().for_each(|h| h.1 -= DT);
        hit.retain(|h| h.1 > 0.0);
        let near = |c: Vec3, r: f32| {
            let d = flat(c - pos);
            let l = d.dot(ahead);
            l > -0.1 && l < FRONT + r && d.dot(across).abs() < half + 0.3 + r && (c.y - pos.y).abs() < 2.2
        };
        // avanti, aprendosi appena: chi sta di lato finisce fuori dal quadrato
        let away = |c: Vec3| (ahead + across * 0.10 * flat(c - pos).dot(across)).normalize_or(ahead);
        self.ascend(|c, r| near(c, r * 0.4), out);
        let mut struck = None;
        for k in 0..self.fleas.len() {
            let f = &mut self.fleas[k];
            let c = f.center();
            if f.alive && !f.held() && near(c, 0.15) && !hit.iter().any(|h| h.0 == f.id) {
                hit.push((f.id, AGAIN));
                let q = 0.85 + 0.3 * self.rng.f();
                f.toss(away(c) * FLING.0 * q + Vec3::Y * FLING.1 * q, &mut self.rng);
                self.touch(self.fleas[k].id);
                struck = Some(c);
            }
        }
        for k in 0..self.pack.len() {
            let f = &mut self.pack[k];
            let c = f.center();
            if f.alive && near(c, 0.35) && !hit.iter().any(|h| h.0 == f.id) {
                hit.push((f.id, AGAIN));
                let q = 0.8 + 0.25 * self.rng.f();
                f.toss(away(c) * FLING.0 * q + Vec3::Y * FLING.1 * q, &mut self.rng, out);
                self.touch(self.pack[k].id);
                struck = Some(c);
            }
        }
        for k in 0..self.hoard.len() {
            let c = self.hoard[k].center();
            let id = u32::MAX - k as u32;
            if !near(c, 0.7) || hit.iter().any(|h| h.0 == id) {
                continue;
            }
            hit.push((id, 1.2));
            struck = Some(c);
            self.hoard[k].shove(ahead * 7.0);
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
                b.apply_impulse((away(at) + Vec3::Y * 0.8) * 4.0 * b.mass().min(60.0), true);
            }
        }
        if let Some(c) = struck {
            let at = (pos + ahead * 1.3).with_y(c.y);
            out.ev.push(Ev::Shove { at, dir: ahead });
        }
        let p = self.players[i].kit.push.as_mut().unwrap();
        p.hit = hit;
        if struck.is_some() {
            p.since = 0.0;
        }
    }

    /// La lama sopra la testa: tenuto il tasto diventa una spalata, lasciato cade.
    pub(super) fn heft_blade(&mut self, i: usize, inp: &Input, out: &mut Out) {
        let p = &mut self.players[i];
        p.since_shot = 0.0;
        let k = &mut p.kit;
        let Some(s) = &mut k.slam else { return };
        let was = s.t;
        s.t += DT;
        s.free |= !inp.heavy;
        if !s.free && s.t >= HOLD {
            (k.slam, k.tap, k.push) = (None, false, Some(Push::default()));
            out.ev.push(Ev::Sound(Snd::Bell, p.pos + Vec3::Y, 0.5));
            return;
        }
        // finito, o già caduto e chi gioca vuole altro
        if s.t >= DONE || s.t > HIT + 0.12 && (k.tap || inp.heavy) {
            k.slam = None;
        } else if was < HIT && s.t >= HIT {
            k.heave();
            self.smash(i, out);
        }
    }

    /// Il colpo arriva a terra: muoiono le pulci, si apre chi c'è sotto, cedono petali, portali e muri.
    fn smash(&mut self, i: usize, out: &mut Out) {
        let p = &self.players[i];
        let ahead = Quat::from_rotation_y(p.yaw) * Vec3::NEG_Z;
        let (pos, teeth) = (p.pos, if p.kit.mods.has(super::pay::Mod::Teeth) { 1.5 } else { 1.0 });
        let shot = Shot { power: SLAM.power * teeth, ..SLAM };
        // contro qualcosa di alto e vicino si ferma lì
        let o = pos + Vec3::Y * 1.5;
        let (t, first, n, m) = self.raycast(o, (ahead * FALL - Vec3::Y * 0.7).normalize(), FALL + 0.8);
        let at = self.soil.on(pos + ahead * FALL);
        let at = if (at.y - pos.y).abs() < 1.6 { at } else { pos + ahead * FALL };
        out.ev.push(Ev::Slam { at, dir: ahead });
        if !matches!(first, Target::Nothing | Target::Ground | Target::Throat(..)) {
            let d = (ahead * FALL - Vec3::Y * 0.7).normalize();
            self.land(first, o + d * t, (ahead * 0.6 - Vec3::Y).normalize(), n, m, &shot, out);
        }
        self.ascend(|c, r| flat(c - at).length() < ROUND + r * 0.4 && (c.y - at.y).abs() < 2.2, out);
        self.prick(|c| (flat(c - at).length() < ROUND && c.y < at.y + 3.2).then_some((1.0, ahead)), out);
        let away = |c: Vec3| (flat(c - at).normalize_or(ahead) + ahead * 0.7).normalize_or(ahead);
        for k in 0..self.fleas.len() {
            let f = &mut self.fleas[k];
            let c = f.center();
            if f.alive && flat(c - at).length() < ROUND && (c.y - at.y).abs() < 2.4 {
                f.die(away(c), 3.4, &mut self.rng, out);
                self.touch(self.fleas[k].id);
            }
        }
        let hit = matches!(first, Target::Flayed(..)).then_some(first);
        for k in 0..self.pack.len() {
            let f = &mut self.pack[k];
            let c = f.center();
            let far = flat(c - at).length();
            if !f.alive || far > ROUND + 0.3 || (c.y - at.y).abs() > 2.4 {
                continue;
            }
            if !matches!(hit, Some(Target::Flayed(j, _)) if j == k) {
                let o = c + Vec3::Y * 1.6;
                // sotto la lama in pieno, più in là solo la botta
                let shot = Shot { power: shot.power * (1.0 - 0.5 * far / ROUND), ..shot };
                if let Some((t, b, ..)) = f.raycast(o, Vec3::NEG_Y, 3.0) {
                    f.damage(b, o - Vec3::Y * t, Vec3::NEG_Y, &shot, &mut self.rng, out);
                }
            }
            f.toss(away(c) * 4.5 + Vec3::Y * 3.6, &mut self.rng, out);
            self.touch(self.pack[k].id);
        }
        for k in 0..self.hoard.len() {
            let c = self.hoard[k].center();
            if flat(c - at).length() < ROUND + 0.8 {
                self.hoard[k].shove(ahead * 2.5);
            }
        }
        // due petali per colpo: una gola cade in due o tre
        self.maul_throats(at + Vec3::Y * 0.6, ROUND * 0.6, &shot, 2, out);
        self.blast_portals(at + Vec3::Y * 0.8, ROUND + 0.4, &shot, out);
        // il cono di una gola tiene: è dai petali che si chiude
        let cones: Vec<u32> = self.nests.iter().flat_map(|n| &n.throats).filter(|g| g.alive).map(|g| g.prop).collect();
        for w in self.props.touched(at, ROUND * 0.5) {
            if first == Target::Prop(w) || cones.contains(&self.props[w].body.id) {
                continue;
            }
            let b = &self.props[w].body;
            let far = b.grid.origin + b.grid.dims.as_vec3() * b.grid.size;
            let near = b.pose.transform_point(b.pose.inverse_transform_point(at + Vec3::Y * 0.4).clamp(b.grid.origin, far));
            if near.distance(at) < ROUND * 0.6 {
                self.hit_prop(w, near, (ahead * 0.5 - Vec3::Y).normalize(), &shot, out);
            }
        }
        for c in &self.chunks {
            let b = &mut self.phys.bodies[c.rb];
            let q = b.center_of_mass();
            if q.distance(at) < ROUND {
                b.apply_impulse((away(q) + Vec3::Y * 0.8) * 4.0 * b.mass().min(60.0), true);
            }
        }
        let got = self.scour(at, ROUND, ahead, 5.0, |c| if flat(c - at).length() < ROUND { 2.0 } else { 0.0 }, out);
        self.reward(got.shut);
    }

    /// I rotoli lanciati: travolgono chi trovano e si spaccano contro ciò che è duro.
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
        // non pulisce altro: il pulito resta un quadrato, non una striscia
        let (at, dir) = (r.at, r.dir);
        let across = dir.cross(Vec3::Y);
        let hits = |c: Vec3, w: f32| {
            let d = flat(c - at);
            d.dot(across).abs() < BALE + w && d.dot(dir).abs() < g + w + 0.1 && (c.y - at.y).abs() < 1.7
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
