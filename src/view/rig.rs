//! Da dove si guarda in terza persona. Tre idee, prese da come lo fanno Helldivers 2 e Space Marine 2:
//! il corpo sta in un angolo del quadro e lascia libero il centro; l'inquadratura cambia con ciò che si sta facendo; il
//! corpo non è incollato allo sguardo, quindi si vede di tre quarti, con l'arma che ha in mano.
//!
//! La mira resta esatta: il raggio parte da dove si guarda davvero, e qui non si tocca mai il verso dello sguardo.
use super::motion::{Spring, span};
use crate::sim::chariot::Phase;
use crate::sim::voxel::raycast_world;
use crate::sim::miracle::Leap;
use crate::sim::{Arm, Player, RUN, WALK, World, wrap};
use bevy::math::{EulerRot, Quat, Vec2, Vec3, vec2, vec3};
use std::f32::consts::PI;

/// Un'inquadratura: quanto a destra e quanto sopra gli occhi dell'angelo, quanto indietro (metri), quanto più larga (radianti).
#[derive(Clone, Copy)]
struct Shot {
    right: f32,
    up: f32,
    back: f32,
    wide: f32,
}
const CALM: Shot = Shot { right: 0.95, up: 0.55, back: 3.9, wide: 0.0 };
/// Correndo si resta indietro e più in basso: il mondo scorre più in fretta.
const DASH: Shot = Shot { right: 0.80, up: 0.30, back: 4.2, wide: 0.10 };
/// Sparando ci si stringe sulla spalla: l'arma entra nel quadro e punta al mirino.
const FIGHT: Shot = Shot { right: 1.10, up: 0.38, back: 2.55, wide: -0.03 };
/// La lama ha bisogno di aria attorno.
const BLADE: Shot = Shot { right: 0.75, up: 0.85, back: 4.3, wide: 0.04 };
/// Sul carro di fuoco: deve starci tutto, cavalli compresi.
const RIDE: Shot = Shot { right: 0.98, up: 1.14, back: 7.3, wide: 0.06 };
/// La Caduta: si vede chi sale, e tutto il cerchio dello schianto.
const FALL: Shot = Shot { right: 0.90, up: 1.10, back: 5.8, wide: 0.10 };
/// Il Raggio trasformato: di lato alle mani, perché l'onda si veda per lungo.
const PUSH: Shot = Shot { right: 1.55, up: 0.50, back: 3.7, wide: 0.04 };
/// Le Macerie in orbita: ci sta tutto il giro, e il mirino resta libero.
const ORBIT: Shot = Shot { right: 1.25, up: 1.05, back: 5.2, wide: 0.06 };
/// Con tanti nemici addosso, o uno enorme, si vede più attorno.
const CROWD: (f32, f32) = (0.9, 0.20);
impl Shot {
    fn mix(self, b: Shot, k: f32) -> Shot {
        let m = |a: f32, b: f32| a + (b - a) * k;
        Shot { right: m(self.right, b.right), up: m(self.up, b.up), back: m(self.back, b.back), wide: m(self.wide, b.wide) }
    }
}

/// Dall'ultimo colpo, per quanto si resta sulla spalla: tra una raffica e l'altra l'inquadratura non va avanti e indietro.
const LINGER: f32 = 2.2;
/// Camminando dritto il corpo sta un poco di traverso, l'arma dal lato di chi guarda.
const SLANT: f32 = -0.65;
/// Da fermo il corpo lascia girare lo sguardo fra questi angoli prima di voltarsi anche lui.
const SLACK: (f32, f32) = (-1.10, -0.35);
/// Lo spazio tenuto libero attorno agli occhi.
const GAP: f32 = 0.25;

#[derive(Default)]
pub struct Rig {
    on: bool,
    /// Di quanto il corpo è girato rispetto allo sguardo.
    pub turn: f32,
    /// Gli occhi sono finiti addosso al corpo, con un muro alle spalle: non si disegna.
    pub inside: bool,
    /// Quanto si allarga il campo visivo, e quanto si inclina l'orizzonte.
    pub wide: f32,
    pub roll: f32,
    run: f32,
    fight: f32,
    blade: f32,
    crowd: f32,
    ride: f32,
    fall: f32,
    push: f32,
    orbit: f32,
    cut: f32,
    yaw: f32,
    /// Il corpo parte e si ferma prima di chi lo guarda.
    drift: Spring<Vec3>,
    high: f32,
    room: f32,
    /// 1 = sulla spalla destra, -1 = sulla sinistra, perché a destra c'è un muro.
    flank: f32,
    left: bool,
    /// Da quanto l'altra spalla sarebbe migliore: un tronco che passa accanto non basta a farla cambiare.
    itch: f32,
    /// Il peso dei passi: quanto si scende, e da che parte ci si inclina.
    tread: Spring<Vec2>,
    foot: f32,
    bank: f32,
}

/// Ha l'arma in uso: il corpo deve guardare dove si mira.
fn busy(p: &Player) -> bool {
    let k = &p.kit;
    p.aim || p.since_shot < 1.5 || k.press > 0.5 || k.reload > 0.0 || k.swing.is_some() || k.push.is_some() || k.slam.is_some() || p.halo.open.is_some()
}

fn falls(p: &Player) -> bool {
    matches!(p.leap, Some(Leap::Perch { .. } | Leap::Plunge { .. }))
}
/// Questi miracoli si guardano da fuori anche in prima persona.
pub fn outer(p: &Player) -> bool {
    falls(p) || p.halo.beam > 0.0 || p.halo.orbit > 0.0
}

impl Rig {
    /// Un piede che tocca terra, o un atterraggio.
    pub fn step(&mut self, hard: f32) {
        self.foot = if self.foot > 0.0 { -1.0 } else { 1.0 };
        self.tread.v += vec2(-0.36 * hard, 0.055 * self.foot * hard.min(1.6));
    }

    /// Gira il corpo e sceglie l'inquadratura; torna il punto da cui si guarda. `eye` sono gli occhi dell'angelo, `aim` va
    /// da 0 a 1 passando in prima persona.
    pub fn run(&mut self, sim: &World, p: &Player, eye: Vec3, yaw: f32, pitch: f32, aim: f32, shake: f32, dt: f32) -> Vec3 {
        let ease = |k: f32| 1.0 - (-k * dt).exp();
        let vel = p.vel.with_y(0.0);
        let sp = vel.length();
        if !self.on {
            *self = Rig { on: true, turn: SLANT, yaw, high: eye.y, room: CALM.back, flank: 1.0, ..Default::default() };
        }
        let spin = wrap(yaw - self.yaw);
        self.yaw = yaw;
        let busy = busy(p) || outer(p);
        // comincia ad allontanarsi appena si chiama il carro, e torna quando se ne va
        let ride = sim.chariots.iter().any(|c| c.who == 0 && c.phase != Phase::Away);
        self.ride += (ride as i32 as f32 - self.ride) * ease(if ride { 7.0 } else { 3.5 });

        // ---- il corpo
        self.turn = wrap(self.turn - spin);
        if busy {
            // chi preme il grilletto non aspetta il corpo
            self.turn *= 1.0 - ease(26.0);
        } else if p.limp.is_none() && sp > 0.4 {
            let way = wrap((-vel.x).atan2(-vel.z) - yaw);
            // indietro si cammina senza dare le spalle ai nemici; di corsa ci si volta davvero
            let back = way.abs() > 1.9 && sp < (WALK + RUN) * 0.5;
            let way = if back { wrap(way + PI) } else { way };
            let want = way + SLANT * (1.0 - self.ride) * (1.0 - 0.5 * span(sp, WALK, RUN)) * way.cos().max(0.0);
            self.turn = wrap(self.turn + wrap(want - self.turn) * ease(8.0));
        } else if p.limp.is_none() {
            let far = self.turn - self.turn.clamp(SLACK.0, SLACK.1);
            self.turn -= far * ease(7.0);
        }

        // ---- l'inquadratura
        let toward = |x: &mut f32, on: bool, up: f32, down: f32| *x += (on as i32 as f32 - *x) * ease(if on { up } else { down });
        let blade = p.arm == Arm::Scraper;
        self.cut = if p.kit.swing.is_some() || p.kit.push.is_some() || p.kit.slam.is_some() { 0.0 } else { self.cut + dt };
        toward(&mut self.run, sp > (WALK + RUN) * 0.5 && !busy, 3.0, 4.0);
        toward(&mut self.fight, !blade && (busy || p.since_shot < LINGER), 8.0, 2.2);
        toward(&mut self.fall, falls(p), 9.0, 2.5);
        toward(&mut self.push, p.halo.beam > 0.0, 12.0, 3.0);
        toward(&mut self.orbit, p.halo.orbit > 0.0, 7.0, 3.0);
        toward(&mut self.blade, blade && self.cut < LINGER, 5.0, 2.2);
        let close = |at: Vec3, r: f32| at.distance_squared(p.pos) < r * r;
        let foes = sim.fleas.iter().filter(|f| close(f.pos, 7.0)).count() + sim.pack.iter().filter(|f| close(f.pos, 8.0)).count();
        let big = sim.hoard.iter().any(|h| close(h.pos, 13.0));
        self.crowd += ((foes as f32 / 7.0 + big as i32 as f32 * 0.8).min(1.0) - self.crowd) * ease(1.6);
        let soft = |x: f32| x * x * (3.0 - 2.0 * x);
        let shot = CALM.mix(DASH, soft(self.run)).mix(FIGHT, soft(self.fight)).mix(BLADE, soft(self.blade)).mix(FALL, soft(self.fall)).mix(ORBIT, soft(self.orbit)).mix(PUSH, soft(self.push)).mix(RIDE, self.ride);
        let out = 1.0 - aim;
        self.wide = shot.wide * out;

        // ---- il peso: chi guarda insegue
        let goal = (vel * -0.080).clamp_length_max(0.42);
        let drift = self.drift.to(goal, 52.0, 10.5, dt).clamp_length_max(0.6);
        if (eye.y - self.high).abs() > 2.5 {
            self.high = eye.y;
        }
        self.high += (eye.y - self.high) * ease(if p.grounded { 10.0 } else { 6.0 });
        self.high = self.high.clamp(eye.y - 0.45, eye.y + 0.45);
        let tread = self.tread.to(Vec2::ZERO, 150.0, 15.0, dt).clamp(vec2(-0.14, -0.02), vec2(0.05, 0.02));
        let side = Quat::from_rotation_y(yaw) * Vec3::X;
        let bank = -(vel.dot(side) / RUN).clamp(-1.6, 1.6) * 0.014 + (spin / dt.max(1e-4)).clamp(-4.0, 4.0) * 0.008 * self.run;
        self.bank += (bank - self.bank) * ease(5.0);
        self.roll = (self.bank + tread.y) * out * shake.min(1.0);

        // ---- dove
        let from = eye + (drift + Vec3::Y * (self.high - eye.y + tread.x * shake.min(1.0))) * out;
        let rot = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0);
        // guardando in alto ci si avvicina, o il terreno coprirebbe tutto; in basso si sale
        // passando dietro la schiena da una spalla all'altra si sta un poco più lontano: il corpo non copre tutto
        let across = 0.7 * (1.0 - self.flank.abs().min(1.0));
        let back = (shot.back + CROWD.0 * self.crowd + across) * (1.0 - 0.28 * span(pitch, 0.1, 1.1) - 0.15 * span(-pitch, 0.3, 1.2));
        // con un muro a destra ci si sposta sull'altra spalla, e si torna solo quando c'è posto d'avanzo
        let wall = side * shot.right.max(0.6);
        let open = |s: &Self, k: f32| s.free(sim, from, wall * k * 1.25) / (wall.length() * 1.25);
        let left = open(self, 1.0) < if self.left { 0.98 } else { 0.70 } && open(self, -1.0) > 0.75;
        self.itch = if left == self.left { 0.0 } else { self.itch + dt };
        if self.itch > 0.35 {
            self.left = left;
        }
        self.flank += (if self.left { -1.0 } else { 1.0 } - self.flank) * ease(4.5);
        let off = (side * shot.right * self.flank + Vec3::Y * (shot.up + CROWD.1 * self.crowd)) * out;
        let pivot = from + off * (self.free(sim, from, off) / off.length().max(1e-4)).min(1.0);
        let behind = rot * Vec3::Z;
        let want = back * out;
        // non basta che passi un filo: uno spigolo di lato coprirebbe mezzo schermo
        let round = [Vec3::ZERO, rot * vec3(0.2, 0.0, 0.0), rot * vec3(-0.2, 0.0, 0.0), rot * vec3(0.0, 0.16, 0.0)];
        let room = round.iter().map(|o| self.free(sim, pivot + *o * out, behind * want)).fold(want, f32::min);
        // un muro la spinge avanti subito, ma tornare indietro è un movimento
        self.room = if room < self.room { room } else { self.room + (room - self.room) * ease(if aim > 0.0 { 30.0 } else { 4.5 }) };
        let at = pivot + behind * self.room;
        // con un muro alle spalle gli occhi finiscono tra le piume: aperte arrivano più indietro che chiuse
        let wings = if p.grounded && p.kit.since_wing > 0.7 { 0.95 } else { 1.45 };
        let near = (at - eye).with_y(0.0).length();
        self.inside = aim < 0.5 && near < wings + if self.inside { 0.15 } else { 0.0 } && (at.y - eye.y).abs() < 1.1;
        at
    }

    /// Quanta strada libera c'è lungo `way`, al massimo tutta. Cespugli e chiome non contano: ci si guarda attraverso.
    fn free(&self, sim: &World, from: Vec3, way: Vec3) -> f32 {
        let far = way.length();
        if far < 0.02 {
            return far;
        }
        let d = way / far;
        let mut free = far;
        let big = sim.chunks.iter().map(|c| &c.body).filter(|b| b.grid.count > 400 && self.ride < 0.1);
        let walls = sim.props.along(from, d, far + GAP).map(|p| p.1).filter(|p| !p.soft).map(|p| &p.body);
        for w in walls.chain(big) {
            if let Some(h) = raycast_world(&w.grid, &w.pose, from, d, far + GAP) {
                free = free.min((h.t - GAP).max(0.0));
            }
        }
        if let Some(t) = sim.soil.raycast(from, d, far + GAP) {
            free = free.min((t - GAP).max(0.0));
        }
        free
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{DT, Mode};

    fn walk(r: &mut Rig, w: &World, yaw: f32, aim: f32, n: usize) -> Vec3 {
        let mut at = Vec3::ZERO;
        for _ in 0..n {
            let p = &w.players[0];
            at = r.run(w, p, p.pos + Vec3::Y * 1.62, yaw, 0.0, aim, 1.0, DT);
        }
        at
    }

    /// Mirando gli occhi sono quelli dell'angelo, e il corpo guarda dove si mira appena si spara.
    #[test]
    fn la_mira_non_risente_dell_inquadratura() {
        let mut w = World::range(Mode::Dummy, 1);
        let mut r = Rig::default();
        w.players[0].vel = vec3(4.0, 0.0, -2.0);
        walk(&mut r, &w, 0.3, 0.0, 90);
        assert!(r.turn.abs() > 0.5, "di corsa il corpo guarda dove va: {}", r.turn);
        let at = walk(&mut r, &w, 0.3, 1.0, 60);
        assert!(at.distance(w.players[0].pos + Vec3::Y * 1.62) < 0.01, "{at}");
        w.players[0].since_shot = 0.0;
        walk(&mut r, &w, 0.3, 0.0, (0.15 / DT) as usize);
        assert!(r.turn.abs() < 0.06, "sparando il corpo è ancora girato di {}", r.turn);
    }

    /// Quanto costa a fotogramma nella zona più fitta di case: `cargo test --release costo_della_telecamera -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn costo_della_telecamera() {
        let t = std::time::Instant::now();
        let zone = crate::sim::shift::Zone::of(3, crate::sim::scape::Biome::Town);
        let mut w = World::shift(zone.clone(), 1, &std::sync::atomic::AtomicBool::new(false)).unwrap();
        println!("zona in {:.1} s", t.elapsed().as_secs_f32());
        let town = zone.plan().town.unwrap();
        let mut worst = 0.0f32;
        let (mut r, t) = (Rig::default(), std::time::Instant::now());
        for n in 0..600 {
            let a = n as f32 * 0.05;
            w.players[0].pos = w.soil.on(vec3(town.x + a.cos() * a * 1.5, 0.0, town.y + a.sin() * a * 1.5));
            let one = std::time::Instant::now();
            walk(&mut r, &w, a, 0.0, 1);
            worst = worst.max(one.elapsed().as_secs_f32());
        }
        println!("in media {:.3} ms, al peggio {:.3} ms", t.elapsed().as_secs_f32() / 0.6, worst * 1000.0);
    }

    /// Ovunque si stia attorno al muro del campo prova, e ovunque si guardi, tra gli occhi e l'angelo non c'è mai un muro.
    #[test]
    fn mai_dietro_un_muro() {
        let mut w = World::range(Mode::Dummy, 1);
        let walls: Vec<Vec3> = w.props.iter().filter(|p| !p.soft).map(|p| p.body.pose.translation).collect();
        let (mut hid, mut all) = (0, 0);
        for c in walls.iter().take(6) {
            for k in 0..24 {
                let a = k as f32 * 0.7;
                let p = &mut w.players[0];
                p.pos = (*c + vec3(a.cos(), 0.0, a.sin()) * (0.9 + (k % 5) as f32 * 0.6)).with_y(0.0);
                let eye = p.pos + Vec3::Y * 1.62;
                // dentro un muro non ci si sta
                if [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z].iter().any(|d| Rig::default().free(&w, eye, *d * 0.5) < 0.2) {
                    continue;
                }
                let mut r = Rig::default();
                for t in 0..30 {
                    let at = walk(&mut r, &w, a * 1.7 + t as f32 * 0.15, 0.0, 2);
                    let far = at - eye;
                    let d = far.normalize_or(Vec3::Z);
                    let hit = |from: Vec3, d: Vec3, l: f32| {
                        let near = w.props.along(from, d, l).filter(|p| !p.1.soft);
                        near.map(|p| &p.1.body).any(|b| raycast_world(&b.grid, &b.pose, from, d, l).is_some())
                    };
                    all += 1;
                    hid += hit(eye, d, far.length()) as usize;
                    assert!(!hit(at, Vec3::Y, 0.02), "{k} {t}: occhi in un muro, {at}");
                }
            }
        }
        // di spigolo può coprirne un filo, per un momento
        assert!(all > 1000 && hid * 20 < all, "coperto {hid} volte su {all}");
    }
}
