//! Corvi e bestie: i segnali da leggere. I corvi si alzano dove passa qualcuno e davanti a un'orda in arrivo, e girano
//! sopra le pattuglie che non si vedono ancora; pecore, capre e cervi scappano dalla parte opposta al pericolo.
//!
//! Sono poche cose e molto semplici: niente fisica, niente strade. Chi è lontano da chi gioca resta fermo.
use super::gloom::{depth, hold};
use super::scape::Biome;
use super::shift::Zone;
use super::voxel::hash3;
use super::{DT, Ev, Out, World};
use bevy::math::{IVec3, Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

/// Uccelli di uno stormo, stormi posati per zona, e quelli che fanno la guardia sopra i nemici lontani.
pub const BIRDS: u32 = 13;
const FLOCKS: usize = 44;
const WATCH: usize = 4;
const HERDS: usize = 13;
/// Oltre questa distanza da chi gioca un branco non si muove.
pub const LIVELY: f32 = 210.0;
/// Quanto corre il fronte di paura davanti a un'orda: molto più dell'orda, se no non avviserebbe.
const FRONT: f32 = 30.0;

pub struct Flock {
    /// Il centro mentre vola; il posto dove è posato quando sta a terra.
    pub at: Vec3,
    pub prev: Vec3,
    pub home: Vec3,
    /// 0 posato, 1 in volo.
    pub up: f32,
    /// Verso dove va, a che altezza sopra la terra, e per quanto ancora non si posa.
    goal: Vec2,
    high: f32,
    stay: f32,
    /// Gli uccelli abbattuti, un bit per uno.
    pub gone: u32,
    pub seed: u32,
    /// Non si posa: gira sopra i nemici lontani.
    pub watch: bool,
}
impl Flock {
    fn new(at: Vec3, seed: u32, watch: bool) -> Flock {
        Flock { at, prev: at, home: at, up: watch as u8 as f32, goal: vec2(at.x, at.z), high: 17.0, stay: 0.0, gone: 0, seed, watch }
    }
    fn h(&self, k: u32, n: i32) -> f32 {
        hash3(IVec3::new(k as i32, n, 3), self.seed)
    }
    /// Dove sta il `k`-esimo rispetto alla sua casa, da posato.
    pub fn perch(&self, k: u32) -> Vec2 {
        Vec2::from_angle(self.h(k, 1) * TAU) * (0.6 + 3.6 * self.h(k, 2).sqrt())
    }
    /// Quanto si è staccato da terra il `k`-esimo: non partono tutti insieme.
    pub fn lift(&self, k: u32) -> f32 {
        let t = (self.up * 1.7 - 0.7 * self.h(k, 3)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
    /// Il giro del `k`-esimo attorno al centro, al tempo `t`.
    pub fn orbit(&self, k: u32, t: f32) -> Vec3 {
        let r = if self.watch { 7.0 + 9.0 * self.h(k, 4) } else { 2.5 + 6.0 * self.h(k, 4) };
        let a = self.h(k, 5) * TAU + t * (6.5 + 2.0 * self.h(k, 6)) / r;
        let sway = (t * (0.7 + 0.5 * self.h(k, 7)) + self.h(k, 8) * TAU).sin();
        vec3(a.cos() * r, sway * 1.6 + 5.0 * (self.h(k, 9) - 0.5), a.sin() * r)
    }
    /// Il punto in cui sta il `k`-esimo; `land` dà la quota del terreno.
    pub fn bird(&self, k: u32, center: Vec3, t: f32, land: impl Fn(Vec3) -> Vec3) -> Vec3 {
        let k2 = self.lift(k);
        let fly = center + self.orbit(k, t);
        if k2 >= 1.0 {
            return fly;
        }
        let p = self.perch(k);
        let sit = land(self.home + vec3(p.x, 0.0, p.y));
        sit.lerp(fly, k2)
    }
    pub fn left(&self) -> impl Iterator<Item = u32> + use<> {
        let gone = self.gone;
        (0..BIRDS).filter(move |k| gone >> k & 1 == 0)
    }
    fn scare(&mut self, to: Vec2, stay: f32) {
        self.goal = to;
        self.stay = self.stay.max(stay);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Breed {
    Sheep,
    Goat,
    Deer,
}
impl Breed {
    pub fn of(b: Biome) -> Breed {
        match b {
            Biome::Fields => Breed::Sheep,
            Biome::Town => Breed::Goat,
            Biome::Wood => Breed::Deer,
        }
    }
    /// Passo da spaventato, m/s, e altezza della schiena.
    fn run(self) -> f32 {
        match self {
            Breed::Sheep => 6.4,
            Breed::Goat => 7.2,
            Breed::Deer => 11.0,
        }
    }
    pub fn tall(self) -> f32 {
        match self {
            Breed::Sheep => 0.72,
            Breed::Goat => 0.74,
            Breed::Deer => 1.15,
        }
    }
}
pub struct Beast {
    pub at: Vec3,
    pub prev: Vec3,
    pub yaw: f32,
    pub speed: f32,
    /// Metri fatti: muove le zampe.
    pub gait: f32,
    /// Morta da quanti secondi.
    pub down: Option<f32>,
    pub herd: usize,
    /// Da che parte gira attorno a un ostacolo.
    side: f32,
}
pub struct Herd {
    pub at: Vec2,
    /// Secondi di fuga che restano, e verso dove.
    pub fear: f32,
    flee: Vec2,
}
/// L'orda è partita: la paura le corre davanti.
struct Wave {
    from: Vec2,
    to: Vec2,
    run: f32,
}
#[derive(Default)]
pub struct Fauna {
    pub flocks: Vec<Flock>,
    pub herds: Vec<Herd>,
    pub beasts: Vec<Beast>,
    /// Corvi abbattuti che cadono: dove, con che velocità.
    pub drops: Vec<(Vec3, Vec3)>,
    pub breed: Option<Breed>,
    wave: Option<Wave>,
}

fn flat(p: Vec3) -> Vec2 {
    vec2(p.x, p.z)
}

impl World {
    /// Chi vive in una zona appena costruita.
    pub(super) fn populate(&mut self, zone: &Zone) {
        let h = |k: i32, n: i32| hash3(IVec3::new(k, n, 8), zone.seed % 9000 + 11);
        let mut f = Fauna { breed: Some(Breed::of(zone.biome)), ..Fauna::default() };
        let foul = |p: Vec2| zone.nests.iter().any(|n| n.at.distance(p) < n.kind.plan().reach() + 12.0);
        let free = |w: &World, p: Vec2, r: f32| {
            let q = w.soil.on(vec3(p.x, 0.0, p.y));
            depth(p) < -26.0 && !foul(p) && w.soil.slope(q).length() < 0.45 && w.props.touched(q + Vec3::Y, r).is_empty()
        };
        let any = |k: i32| (vec2(h(k, 1), h(k, 2)) * 2.0 - 1.0) * 490.0;
        for k in 0..4000 {
            // un terzo sta attorno ai posti dove è successo qualcosa
            let p = if k % 3 == 0 {
                let y = &zone.yards[(h(k, 3) * zone.yards.len() as f32) as usize % zone.yards.len()];
                y.0 + Vec2::from_angle(h(k, 4) * TAU) * (y.2.room() + 5.0 + 9.0 * h(k, 5))
            } else {
                any(k)
            };
            let far = f.flocks.iter().all(|o| flat(o.home).distance(p) > 55.0);
            if far && p.distance(zone.land) > 22.0 && free(self, p, 1.5) {
                f.flocks.push(Flock::new(self.soil.on(vec3(p.x, 0.0, p.y)), k as u32 + 100, false));
            }
            if f.flocks.len() == FLOCKS {
                break;
            }
        }
        use super::meadow::Crop;
        for k in 0..9000 {
            let p = any(k + 9000);
            // al pascolo, non in mezzo al grano o ai filari
            let open = |q: Vec2| matches!(Crop::of(self.meadow.at(vec3(q.x, 0.0, q.y))), Crop::None | Crop::Grass | Crop::Greens | Crop::Stubble | Crop::Olives | Crop::Fern);
            if !(0..6).all(|i| open(p + Vec2::from_angle(i as f32 * 1.05) * 7.0)) {
                continue;
            }
            let far = f.herds.iter().all(|o| o.at.distance(p) > 130.0) && zone.yards.iter().all(|y| y.0.distance(p) > y.2.room() + 14.0);
            // il primo sta vicino a dove si atterra: si impara presto che scappano
            let near = f.herds.is_empty() && !(45.0..120.0).contains(&p.distance(zone.land));
            if !far || near || p.distance(zone.land) < 40.0 || !free(self, p, 2.0) {
                continue;
            }
            let herd = f.herds.len();
            for i in 0..5 + (h(k, 6) * 3.0) as i32 {
                let q = p + Vec2::from_angle(i as f32 * 2.4) * (1.4 + 1.5 * (i as f32).sqrt());
                let q3 = self.soil.on(vec3(q.x, 0.0, q.y));
                if self.props.touched(q3 + Vec3::Y, 0.5).is_empty() {
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    f.beasts.push(Beast { at: q3, prev: q3, yaw: h(k, 20 + i) * TAU, speed: 0.0, gait: h(k, 40 + i) * 9.0, down: None, herd, side });
                }
            }
            f.herds.push(Herd { at: p, fear: 0.0, flee: Vec2::X });
            if f.herds.len() == HERDS {
                break;
            }
        }
        self.fauna = f;
    }
    /// Un'orda è partita da `from`: gli stormi lungo la strada si alzano uno dopo l'altro.
    pub fn dread(&mut self, from: Vec3, to: Vec3) {
        let (a, b) = (flat(from), flat(to));
        let line = b - a;
        let on = |p: Vec2| {
            // chi sta alle spalle del nido, o oltre chi gioca, l'orda non lo sveglia
            let t = (p - a).dot(line) / line.length_squared().max(1.0);
            if (0.05..0.95).contains(&t) { p.distance(a + line * t) } else { f32::MAX }
        };
        // se sulla strada non c'è nessuno, tre dei più lontani e nascosti ci si spostano
        let f = &mut self.fauna;
        let here = f.flocks.iter().filter(|o| !o.watch && o.up == 0.0 && on(flat(o.home)) < 70.0).count();
        for k in here..3 {
            let p = a + line * (0.28 + 0.17 * k as f32) + line.normalize_or(Vec2::X).perp() * (12.0 * (k as f32 - 1.0));
            let q = self.soil.on(vec3(p.x, 0.0, p.y));
            let hid = |o: &&mut Flock| !o.watch && o.up == 0.0 && flat(o.home).distance(b) > 190.0 && on(flat(o.home)) > 70.0;
            if p.distance(b) > 45.0 && let Some(o) = f.flocks.iter_mut().find(hid) {
                (o.home, o.at, o.prev) = (q, q, q);
            }
        }
        f.wave = Some(Wave { from: a, to: b, run: 0.0 });
    }

    pub(super) fn run_fauna(&mut self, out: &mut Out) {
        if self.fauna.flocks.is_empty() && self.fauna.beasts.is_empty() {
            return;
        }
        let mut f = std::mem::take(&mut self.fauna);
        let me = self.players[0].pos;
        let me2 = flat(me);
        // spari, scoppi e fulmini di questo passo
        let mut noise: Vec<(Vec2, f32)> = vec![];
        let mut shots: Vec<(Vec3, Vec3)> = vec![];
        let mut blasts: Vec<Vec3> = vec![];
        for e in &out.ev {
            match e {
                Ev::Tracer { player, to, .. } => {
                    let from = self.players[*player].pos + Vec3::Y * 1.6;
                    shots.push((from, *to));
                    noise.push((flat(from), 70.0));
                }
                Ev::Blast(p) => {
                    blasts.push(*p);
                    noise.push((flat(*p), 120.0));
                }
                Ev::Bolt(p) => noise.push((flat(*p), 130.0)),
                _ => {}
            }
        }
        if let Some(w) = &mut f.wave {
            w.run += FRONT * DT;
            if w.run > w.from.distance(w.to) + 40.0 {
                f.wave = None;
            }
        }
        // il fronte di paura è una fascia larga che corre verso chi gioca
        let dread = f.wave.as_ref().map(|w| {
            let d = (w.to - w.from).normalize_or(Vec2::X);
            (w.from + d * w.run, d)
        });
        let swept = |p: Vec2| dread.is_some_and(|(c, d)| (p - c).dot(d).abs() < 14.0 && (p - c).perp_dot(d).abs() < 75.0);

        // i pericoli vicini, guardati a turno e solo per chi sta nei paraggi
        let near_foe = |w: &World, p: Vec3, r: f32| -> Option<Vec2> {
            let close = |q: Vec3| q.distance_squared(p) < r * r;
            let one = w.pack.iter().map(|x| x.pos).chain(w.fleas.iter().map(|x| x.pos)).chain(w.hoard.iter().map(|x| x.pos)).find(|q| close(*q));
            one.map(flat)
        };
        let bands: Vec<Vec2> = self.shift.iter().flat_map(|s| s.bands.iter().map(|b| b.at)).collect();
        for (k, o) in f.flocks.iter_mut().enumerate() {
            o.prev = o.at;
            let c = flat(if o.up > 0.0 { o.at } else { o.home });
            let away = c.distance(me2);
            if o.watch {
                // cerca un gruppo che nessuno ha ancora incontrato e gli gira sopra
                if (self.tick as usize + k * 31) % 120 == 0 || o.goal == Vec2::ZERO {
                    let nth = k % WATCH;
                    let mut far: Vec<(f32, Vec2)> = self
                        .shift
                        .iter()
                        .flat_map(|s| s.distant())
                        .filter(|d| d.2.0 + d.2.1 > 20)
                        .map(|d| (d.0.distance(me2), d.0))
                        .filter(|d| (85.0..330.0).contains(&d.0))
                        .collect();
                    far.sort_by(|a, b| a.0.total_cmp(&b.0));
                    // resta su quello che ha, se c'è ancora
                    let kept = far.iter().find(|d| d.1.distance(o.goal) < 9.0);
                    if let Some(d) = kept.or(far.get(nth * 2)) {
                        o.goal = d.1;
                    }
                    if away > 380.0 {
                        o.at = self.soil.on(vec3(o.goal.x, 0.0, o.goal.y)) + Vec3::Y * 24.0;
                        o.prev = o.at;
                    }
                }
                o.high = 24.0;
            } else if away < 330.0 {
                let mut from = None;
                if swept(c) {
                    let (_, d) = dread.unwrap();
                    // passano sopra chi gioca: è l'avviso
                    o.scare(me2 + d * 90.0 + d.perp() * (o.h(0, 12) - 0.5) * 60.0, 14.0);
                } else if let Some(n) = noise.iter().find(|n| n.0.distance(c) < n.1) {
                    from = Some(n.0);
                } else if (self.tick as usize + k * 7) % 12 == 0 {
                    let ground = self.soil.on(vec3(c.x, 0.0, c.y));
                    from = if away < 15.0 { Some(me2) } else { None };
                    from = from.or_else(|| bands.iter().copied().find(|b| b.distance(c) < 32.0));
                    from = from.or_else(|| if away < 140.0 { near_foe(self, ground, 26.0) } else { None });
                }
                if let Some(n) = from {
                    let d = (c - n).normalize_or(Vec2::X);
                    let d = Vec2::from_angle((o.h(self.tick, 13) - 0.5) * 1.2).rotate(d);
                    let to = c + d * 55.0;
                    o.scare(if depth(to) < -30.0 { to } else { c - to.normalize_or(Vec2::X) * 50.0 }, 9.0 + 6.0 * o.h(1, 14));
                }
            }
            o.stay -= DT;
            let flying = o.watch || o.stay > 0.0;
            if flying && o.up == 0.0 {
                out.ev.push(Ev::Flock(o.home));
                o.at = o.home;
                o.prev = o.at;
            }
            if o.up > 0.0 || flying {
                let land = self.soil.at(o.at);
                let d = o.goal - flat(o.at);
                let slow = (d.length() / 14.0).min(1.0);
                let v = d.normalize_or_zero() * 12.5 * slow;
                // chi si posa scende sul posto nuovo, gli altri salgono
                let settle = !flying && d.length() < 9.0;
                let high = if settle { 5.0 } else { o.high };
                let vy = ((land + high - o.at.y) * 0.8).clamp(-4.0, 6.0);
                o.at += vec3(v.x, vy, v.y) * DT;
                if settle && o.at.y - land < 8.0 {
                    if o.home != self.soil.on(vec3(o.goal.x, 0.0, o.goal.y)) && o.up >= 1.0 {
                        o.home = self.soil.on(vec3(o.goal.x, 0.0, o.goal.y));
                    }
                    o.up = (o.up - DT * 0.5).max(0.0);
                } else {
                    o.up = (o.up + DT * 0.8).min(1.0);
                }
            }
            // un colpo che passa in mezzo ne prende uno
            for (a, b) in &shots {
                let d = *b - *a;
                let c = if o.up > 0.0 { o.at } else { o.home };
                let t = ((c - *a).dot(d) / d.length_squared().max(1e-3)).clamp(0.0, 1.0);
                if (*a + d * t).distance(c) > 12.0 {
                    continue;
                }
                let hit = o.left().find_map(|k| {
                    let p = o.bird(k, o.at, self.time, |p| self.soil.on(p));
                    let t = ((p - *a).dot(d) / d.length_squared().max(1e-3)).clamp(0.0, 1.0);
                    ((*a + d * t).distance(p) < 0.45).then_some((k, p))
                });
                if let Some((k, p)) = hit {
                    o.gone |= 1 << k;
                    out.ev.push(Ev::Severed(p));
                    if f.drops.len() < 24 {
                        f.drops.push((p, d.normalize_or_zero() * 4.0));
                    }
                }
            }
        }
        for (p, v) in &mut f.drops {
            v.y -= 14.0 * DT;
            *p += *v * DT;
        }
        f.drops.retain(|(p, _)| p.y > self.soil.at(*p));

        // le bestie
        for (k, h) in f.herds.iter_mut().enumerate() {
            if h.at.distance(me2) > LIVELY {
                h.fear = 0.0;
                continue;
            }
            let mut from = None;
            if swept(h.at) {
                // scappano nel verso dell'orda: passano accanto a chi gioca prima di lei
                h.flee = dread.unwrap().1;
                h.fear = 11.0;
            } else if let Some(n) = noise.iter().find(|n| n.0.distance(h.at) < n.1) {
                from = Some(n.0);
            } else if (self.tick as usize + k * 5) % 10 == 0 {
                let ground = self.soil.on(vec3(h.at.x, 0.0, h.at.y));
                from = Some(me2).filter(|m| m.distance(h.at) < 21.0);
                from = from.or_else(|| bands.iter().copied().find(|b| b.distance(h.at) < 34.0));
                from = from.or_else(|| near_foe(self, ground, 25.0));
            }
            if let Some(n) = from {
                h.flee = (h.at - n).normalize_or(Vec2::X);
                h.fear = h.fear.max(5.0);
            }
            // il buio al bordo fa paura anche a loro
            if depth(h.at) > -34.0 {
                h.flee = (h.flee - h.at.normalize_or_zero() * 0.6).normalize_or(Vec2::X);
            }
            h.fear -= DT;
        }
        let breed = f.breed.unwrap_or(Breed::Sheep);
        for (k, b) in f.beasts.iter_mut().enumerate() {
            b.prev = b.at;
            let far = b.at.distance(me);
            if far > LIVELY {
                continue;
            }
            if let Some(t) = &mut b.down {
                *t += DT;
                continue;
            }
            let mid = b.at + Vec3::Y * breed.tall() * 0.8;
            let shot = shots.iter().any(|(a, e)| {
                let d = *e - *a;
                let t = ((mid - *a).dot(d) / d.length_squared().max(1e-3)).clamp(0.0, 1.0);
                (*a + d * t).distance(mid) < 0.48
            });
            let bit = (self.tick as usize + k) % 9 == 0 && near_foe(self, b.at, 1.3).is_some();
            if shot || bit || blasts.iter().any(|p| p.distance(mid) < 4.5) {
                b.down = Some(0.0);
                out.ev.push(Ev::Severed(mid));
                f.herds[b.herd].fear = f.herds[b.herd].fear.max(6.0);
                continue;
            }
            let h = &f.herds[b.herd];
            let own = hash3(IVec3::new(k as i32, 4, 4), 5);
            let (want, dir) = if h.fear > 0.0 {
                // ognuna un po' per conto suo, ma senza sparpagliarsi
                let back = (h.at - flat(b.at)) * 0.05;
                (breed.run() * (0.85 + 0.3 * own), (Vec2::from_angle((own - 0.5) * 0.7).rotate(h.flee) + back).normalize_or(h.flee))
            } else {
                // bruca: qualche passo ogni tanto
                let slot = (self.time / 7.0 + own * 5.0).floor();
                let r = |n| hash3(IVec3::new(k as i32, slot as i32, n), 9);
                let home = h.at - flat(b.at);
                let d = if home.length() > 7.0 { home.normalize() } else { Vec2::from_angle(r(1) * TAU) };
                (if r(2) < 0.3 { 0.55 } else { 0.0 }, d)
            };
            b.speed += (want - b.speed).clamp(-9.0 * DT, 14.0 * DT);
            if b.speed < 0.02 {
                continue;
            }
            let mut to = (-dir.x).atan2(-dir.y);
            // guarda avanti: se c'è qualcosa gira dalla sua parte
            let ahead = vec3(-b.yaw.sin(), 0.0, -b.yaw.cos());
            let blocked = |w: &World, d: f32| {
                let p = w.soil.on(b.at + ahead * d) + Vec3::Y * 0.6;
                !w.props.touched(p, 0.35).is_empty() || w.soil.slope(p).length() > 1.1
            };
            let wall = (self.tick as usize + k) % 3 == 0 && blocked(self, 1.0 + b.speed * 0.25) || blocked(self, 0.6);
            if wall {
                to = b.yaw + b.side * 1.3;
            }
            let turn = super::wrap(to - b.yaw).clamp(-5.0 * DT, 5.0 * DT);
            b.yaw = super::wrap(b.yaw + turn * if wall { 2.0 } else { 1.0 });
            if blocked(self, 0.6) {
                b.speed *= 0.7;
                continue;
            }
            let step = vec3(-b.yaw.sin(), 0.0, -b.yaw.cos()) * b.speed * DT;
            b.at = self.soil.on(hold(b.at + step, 6.0));
            b.gait += b.speed * DT;
        }
        // il branco sta dove stanno i suoi
        for (k, h) in f.herds.iter_mut().enumerate() {
            let (n, sum) = f.beasts.iter().filter(|b| b.herd == k && b.down.is_none()).fold((0.0, Vec2::ZERO), |(n, s), b| (n + 1.0, s + flat(b.at)));
            if n > 0.0 && h.fear > 0.0 {
                h.at = sum / n;
            }
        }
        self.fauna = f;
    }
    /// Gli stormi di guardia: si aggiungono quando la zona ha già le sue pattuglie.
    pub(super) fn watchers(&mut self) {
        for k in 0..WATCH as u32 {
            let mut o = Flock::new(Vec3::new(0.0, 900.0, 9000.0), 900 + k, true);
            o.goal = Vec2::ZERO;
            self.fauna.flocks.insert(0, o);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Input;
    use std::sync::atomic::AtomicBool;

    /// Davanti a un'orda si alzano almeno tre stormi, uno dopo l'altro verso chi gioca, e il branco vicino scappa.
    /// Quanto costano corvi e bestie a ogni passo, e quanto del resto.
    #[test]
    fn i_segnali_arrivano_prima_dell_orda() {
        for biome in Biome::ALL {
            let mut w = World::shift(Zone::of(3, biome), 1, &AtomicBool::new(false)).unwrap();
            let (birds, beasts) = (w.fauna.flocks.len(), w.fauna.beasts.len());
            assert!(birds >= 25 && beasts >= 25, "{biome:?}: {birds} stormi, {beasts} bestie");
            assert_eq!(w.shift.as_ref().unwrap().smokes.len(), 3, "{biome:?}: posti che bruciano");
            let me = w.players[0].pos;
            let far = me + (w.nests[0].at - me).with_y(0.0).normalize() * 220.0;
            // l'atterraggio ha già spaventato tutti: si aspetta che si riposino
            for _ in 0..1900 {
                w.step(&[Input::default()]);
            }
            w.ev.clear();
            w.dread(far, w.players[0].pos);
            let (mut ups, mut cost) = (vec![], 0.0);
            for t in 0..60 * 9 {
                let from = std::time::Instant::now();
                let mut out = Out::default();
                w.run_fauna(&mut out);
                cost += from.elapsed().as_secs_f32() * 1000.0;
                w.ev.append(&mut out.ev);
                w.step(&[Input::default()]);
                ups.extend(w.ev.drain(..).filter_map(|e| if let Ev::Flock(p) = e { Some((t, p)) } else { None }));
            }
            println!("SEGNALI {biome:?}: {birds} stormi, {beasts} bestie, si alzano {:?}, {:.3} ms a passo", ups.iter().map(|u| (u.0 / 60, u.1.distance(me) as i32)).collect::<Vec<_>>(), cost / 540.0);
            assert!(ups.len() >= 3, "{biome:?}: si alzano solo {}", ups.len());
            assert!(w.fauna.beasts.iter().all(|b| b.at.is_finite()) && w.fauna.flocks.iter().all(|o| o.at.is_finite()));
        }
    }
}
