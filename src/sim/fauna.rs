//! Corvi e bestie: i segnali da leggere. I corvi si alzano dove passa qualcuno e davanti a un'orda in arrivo, e girano
//! sopra le pattuglie che non si vedono ancora; pecore, capre e cervi scappano dalla parte opposta al pericolo.
//! Di chi gioca non hanno paura: è un angelo. Gli si avvicinano, si fanno accarezzare, e poi gli vanno dietro.
//!
//! Regola di Marco (28/12): niente di ciò che fa l'angelo le ferisce. Spari, scoppi e miracoli gli passano addosso, e la
//! lama le manda in cielo. Di ciò che crolla però l'angelo non ha colpa: chi ci finisce sotto resta spiaccicato.
//!
//! Sono poche cose e molto semplici: niente fisica, niente strade. Chi è lontano da chi gioca resta fermo.
use super::gloom::{depth, hold};
use super::scape::Biome;
use super::shift::Zone;
use super::voxel::hash3;
use super::{DT, Ev, Out, World, matter};
use bevy::math::{IVec3, Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

/// Uccelli di uno stormo, stormi posati per zona, e quelli che fanno la guardia sopra i nemici lontani.
pub const BIRDS: u32 = 13;
const FLOCKS: usize = 64;
const WATCH: usize = 4;
const HERDS: usize = 18;
/// Oltre questa distanza da chi gioca un branco non si muove.
pub const LIVELY: f32 = 210.0;
/// Quanto corre il fronte di paura davanti a un'orda: molto più dell'orda, se no non avviserebbe.
const FRONT: f32 = 30.0;
/// Da quanto lontano si può dare una pacca a una bestia, e quanto resta fuori la mano.
const PETTING: f32 = 2.5;
pub const PAT: f32 = 0.42;
/// La bestia sotto la mano è una molla: quanto è dura, quanto smorza, la spinta di una pacca.
const SPRING: (f32, f32, f32) = (430.0, 8.0, 11.0);
const FOND: f32 = 60.0;
/// Quanto ci mette una bestia a sparire in cielo.
pub const RISE: f32 = 4.6;
/// Un pezzo che cade schiaccia se pesa almeno tanto (kg) e arriva con almeno tanta energia (J).
const CRUSH: (f32, f32) = (5.0, 110.0);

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
    /// Gli uccelli andati in cielo, un bit per uno.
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
    /// Che cosa si legge quando se ne ha una davanti.
    pub fn stroke(self) -> &'static str {
        match self {
            Breed::Sheep => "Pet the sheep",
            Breed::Goat => "Pet the goat",
            Breed::Deer => "Pet the deer",
        }
    }
    /// A che distanza si mette da chi la accarezza, perché la testa gli arrivi sotto la mano.
    fn stand(self) -> f32 {
        match self {
            Breed::Sheep => 1.74,
            Breed::Goat => 1.68,
            Breed::Deer => 1.95,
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
/// Come finisce una bestia.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    /// Morsa da un demone: resta lì.
    Bitten,
    /// Presa dalla lama dell'angelo: sale in cielo.
    Risen,
    /// Sotto qualcosa che è crollato: non ne resta niente di intero.
    Crushed,
}
/// Quanto è salito chi va in cielo dopo `t` secondi: un attimo sospeso, poi sempre più svelto.
pub fn climb(t: f32) -> f32 {
    let u = (t - 0.35).max(0.0);
    0.55 * (t / 0.35).min(1.0) + 0.5 * u + 1.9 * u * u
}
pub struct Beast {
    pub at: Vec3,
    pub prev: Vec3,
    pub yaw: f32,
    pub speed: f32,
    /// Metri fatti: muove le zampe.
    pub gait: f32,
    /// Com'è finita, e da quanti secondi.
    pub down: Option<(End, f32)>,
    pub herd: usize,
    /// Da che parte gira attorno a un ostacolo.
    side: f32,
    /// Secondi per cui va dietro a chi l'ha accarezzata; .
    pub fond: f32,
    /// Schiacciata (negativo) o allungata, e con che velocità: vedi `SPRING`.
    pub squash: (f32, f32),
    /// Guarda chi gioca.
    pub gaze: bool,
}
/// L'ultima pacca: a chi, quanti secondi fa, e quante di fila.
#[derive(Clone, Copy)]
pub struct Pet {
    pub beast: usize,
    pub age: f32,
    pub combo: u32,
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
    /// Corvi presi dalla lama che salgono in cielo: da dove, e da quanti secondi.
    pub risen: Vec<(Vec3, f32)>,
    pub breed: Option<Breed>,
    pub pet: Option<Pet>,
    wave: Option<Wave>,
}

fn flat(p: Vec3) -> Vec2 {
    vec2(p.x, p.z)
}

/// Da che parte, attorno a chi guarda verso `yaw`, sta la bestia che prende le pacche: avanti a destra. Dritta davanti la
/// coprirebbe il corpo, che si vede da dietro.
fn side(yaw: f32) -> Vec2 {
    let a = yaw - 0.56;
    vec2(-a.sin(), -a.cos())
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
        let any = |k: i32| (vec2(h(k, 1), h(k, 2)) * 2.0 - 1.0) * (super::gloom::LINE - 16.0);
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
            // lontano dai posti dove stanno i demoni, se no non hanno mai pace: solo se non c'è spazio ci si avvicina
            let lone = if k < 6500 { 44.0 } else { 14.0 };
            // al pascolo, non in mezzo al grano o ai filari
            let open = |q: Vec2| matches!(Crop::of(self.meadow.at(vec3(q.x, 0.0, q.y))), Crop::None | Crop::Grass | Crop::Greens | Crop::Stubble | Crop::Olives | Crop::Fern);
            if !(0..6).all(|i| open(p + Vec2::from_angle(i as f32 * 1.05) * 7.0)) {
                continue;
            }
            let far = f.herds.iter().all(|o| o.at.distance(p) > 130.0) && zone.yards.iter().all(|y| y.0.distance(p) > y.2.room() + lone);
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
                    f.beasts.push(Beast { at: q3, prev: q3, yaw: h(k, 20 + i) * TAU, speed: 0.0, gait: h(k, 40 + i) * 9.0, down: None, herd, side, fond: 0.0, squash: (0.0, 0.0), gaze: false });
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

    /// La bestia a cui chi gioca può dare una pacca adesso. Si può sempre: camminando, con l'arma in mano, a raffica.
    pub fn near_beast(&self, i: usize) -> Option<usize> {
        let p = &self.players[i];
        if p.hp <= 0.0 || p.drop || p.limp.is_some() || p.fly.is_some() || p.leap.is_some() || p.halo.open.is_some() {
            return None;
        }
        let ahead = vec2(-p.yaw.sin(), -p.yaw.cos());
        let f = &self.fauna;
        let fits = |b: &Beast| {
            let d = flat(b.at - p.pos);
            b.down.is_none() && d.length() < PETTING && d.normalize_or(ahead).dot(ahead) > 0.1 && (b.at.y - p.pos.y).abs() < 1.2
        };
        // conta quella al centro dello schermo, che sta un poco a destra del corpo; e chi ne sta colpendo una resta su quella
        let best = side(p.yaw) * 1.4;
        let far = |k: usize| flat(f.beasts[k].at - p.pos).distance(best) - if f.pet.is_some_and(|x| x.beast == k && x.age < 1.0) { 1.0 } else { 0.0 };
        (0..f.beasts.len()).filter(|k| fits(&f.beasts[*k])).min_by(|a, b| far(*a).total_cmp(&far(*b)))
    }
    /// Una pacca: la bestia si schiaccia e fa il suo verso. Niente attese: ogni tasto premuto ne dà un'altra.
    pub(super) fn pat(&mut self, beast: usize, out: &mut Out) {
        let f = &mut self.fauna;
        let combo = f.pet.filter(|p| p.beast == beast && p.age < 0.8).map_or(0, |p| p.combo + 1);
        f.pet = Some(Pet { beast, age: 0.0, combo });
        let b = &mut f.beasts[beast];
        // anche se sta tornando su: ogni pacca deve vedersi
        b.squash.1 = b.squash.1.min(0.0) - SPRING.2;
        b.fond = FOND;
        let breed = f.breed.unwrap_or(Breed::Sheep);
        out.ev.push(Ev::Pet(b.at + Vec3::Y * breed.tall(), breed, combo));
    }

    /// La lama dell'angelo prende bestie e corvi: vanno in cielo.
    pub(super) fn ascend(&mut self, hit: impl Fn(Vec3, f32) -> bool, out: &mut Out) {
        let f = &mut self.fauna;
        let breed = f.breed.unwrap_or(Breed::Sheep);
        for b in f.beasts.iter_mut().filter(|b| b.down.is_none()) {
            let mid = b.at + Vec3::Y * breed.tall() * 0.8;
            if hit(mid, 0.45) {
                b.down = Some((End::Risen, 0.0));
                b.squash.1 = b.squash.1.min(0.0) - SPRING.2;
                b.speed = 0.0;
                out.ev.push(Ev::Ascend(mid, Some(breed)));
            }
        }
        for o in &mut f.flocks {
            let c = if o.up > 0.0 { o.at } else { o.home };
            if !hit(c, 14.0) {
                continue;
            }
            for k in o.left() {
                let p = o.bird(k, o.at, self.time, |p| self.soil.on(p));
                if hit(p, 0.35) {
                    o.gone |= 1 << k;
                    f.risen.push((p, 0.0));
                    out.ev.push(Ev::Ascend(p, None));
                }
            }
        }
    }
    /// Qualcosa di enorme passa sopra alle bestie: la Macina non guarda dove mette i denti.
    pub(super) fn mangle(&mut self, under: impl Fn(Vec3) -> bool, out: &mut Out) {
        let f = &mut self.fauna;
        let breed = f.breed.unwrap_or(Breed::Sheep);
        for b in f.beasts.iter_mut().filter(|b| b.down.is_none() && under(b.at)) {
            b.down = Some((End::Crushed, 0.0));
            f.herds[b.herd].fear = f.herds[b.herd].fear.max(6.0);
            out.ev.push(Ev::Squish(b.at + Vec3::Y * breed.tall() * 0.8, breed));
        }
    }
    /// Un pezzo solido che si muove abbastanza forte da schiacciare qualcuno.
    fn heavy(&self, c: usize) -> bool {
        let c = &self.chunks[c];
        let b = &self.phys.bodies[c.rb];
        let reach = c.body.grid.dims.as_vec3().length() * c.body.grid.size * 0.5;
        let v = c.vel.length() + c.spin.length() * reach;
        c.tips.is_empty() && !b.colliders().is_empty() && b.mass() > CRUSH.0 && 0.5 * b.mass() * v * v > CRUSH.1
    }
    /// Quel pezzo sta passando dentro una bestia alta `tall` che sta in `at`.
    fn squashes(&self, c: usize, at: Vec3, tall: f32) -> bool {
        let c = &self.chunks[c];
        let (b, g) = (&self.phys.bodies[c.rb], &c.body.grid);
        [0.95, 0.5].iter().any(|k| {
            let p = at + Vec3::Y * tall * k;
            let v = c.vel + c.spin.cross(p - b.center_of_mass());
            let q = c.body.pose.inverse_transform_point(p);
            let r = 0.34 + 0.5 * g.size;
            let far = g.origin + g.dims.as_vec3() * g.size;
            v.length() > 2.0 && 0.5 * b.mass() * v.length_squared() > CRUSH.1 && q.clamp(g.origin, far).distance(q) < r && g.around(q, r).any(|i| matter::firm(g.cells[i]))
        })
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
        for e in &out.ev {
            match e {
                Ev::Tracer { player, to, .. } => {
                    let from = self.players[*player].pos + Vec3::Y * 1.6;
                    shots.push((from, *to));
                    noise.push((flat(from), 70.0));
                }
                Ev::Blast(p) => {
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
            let one = w.pack.iter().map(|x| x.pos).chain(w.fleas.iter().map(|x| x.pos)).chain(w.hoard.iter().map(|x| x.pos)).chain(w.wheels.iter().map(|x| x.pos.with_y(p.y))).find(|q| close(*q));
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
                    // chi gioca li alza solo se ci passa in mezzo
                    from = if away < 3.0 { Some(me2) } else { None };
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
        }
        for r in &mut f.risen {
            r.1 += DT;
        }
        f.risen.retain(|r| r.1 < RISE);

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
                from = bands.iter().copied().find(|b| b.distance(h.at) < 34.0);
                from = from.or_else(|| near_foe(self, ground, 25.0));
                // anche chi si è allontanata per seguire qualcuno dà l'allarme al branco
                from = from.or_else(|| f.beasts.iter().filter(|b| b.herd == k && b.fond > 0.0 && b.down.is_none()).find_map(|b| near_foe(self, b.at, 18.0)));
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
        if let Some(p) = &mut f.pet {
            p.age += DT;
        }
        let petted = f.pet.filter(|p| p.age < 0.6).map(|p| p.beast);
        // ogni tanto una si fa sentire
        if self.tick % 60 == 0 && !f.beasts.is_empty() {
            let r = |n| hash3(IVec3::new(self.tick as i32, n, 6), 21);
            let near: Vec<&Beast> = f.beasts.iter().filter(|b| b.down.is_none() && b.at.distance(me) < 45.0).collect();
            if !near.is_empty() && r(1) < 0.13 {
                let b = near[(r(2) * near.len() as f32) as usize % near.len()];
                out.ev.push(Ev::Bleat(b.at + Vec3::Y * breed.tall(), breed));
            }
        }
        // ciò che sta venendo giù abbastanza forte da schiacciare qualcuno: quasi sempre niente
        let falling: Vec<usize> = (0..self.chunks.len()).filter(|&c| self.heavy(c)).collect();
        for (k, b) in f.beasts.iter_mut().enumerate() {
            b.prev = b.at;
            if b.squash != (0.0, 0.0) {
                let (x, v) = &mut b.squash;
                *v += (-SPRING.0 * *x - SPRING.1 * *v) * DT;
                *x = (*x + *v * DT).clamp(-0.62, 0.45);
                if x.abs() < 1e-3 && v.abs() < 0.02 {
                    b.squash = (0.0, 0.0);
                }
            }
            let far = b.at.distance(me);
            if far > LIVELY {
                continue;
            }
            if let Some((_, t)) = &mut b.down {
                *t += DT;
                continue;
            }
            let mid = b.at + Vec3::Y * breed.tall() * 0.8;
            let shot = shots.iter().any(|(a, e)| {
                let d = *e - *a;
                let t = ((mid - *a).dot(d) / d.length_squared().max(1e-3)).clamp(0.0, 1.0);
                (*a + d * t).distance(mid) < 0.48
            });
            // il colpo non le fa niente, ma si deve vedere che l'ha presa
            if shot {
                out.ev.push(Ev::Spared(mid));
            }
            let bit = (self.tick as usize + k) % 9 == 0 && near_foe(self, b.at, 1.3).is_some();
            let crushed = falling.iter().any(|&c| self.squashes(c, b.at, breed.tall()));
            if bit || crushed {
                b.down = Some((if crushed { End::Crushed } else { End::Bitten }, 0.0));
                out.ev.push(if crushed { Ev::Squish(mid, breed) } else { Ev::Severed(mid) });
                f.herds[b.herd].fear = f.herds[b.herd].fear.max(6.0);
                continue;
            }
            let h = &f.herds[b.herd];
            let held = petted == Some(k);
            b.fond = if h.fear > 0.0 { b.fond } else { (b.fond - DT).max(0.0) };
            b.gaze = held;
            if held {
                // si volta e viene sotto la mano, se è rimasta un po' lontana
                let to = me2 - flat(b.at);
                let off = super::wrap((-to.x).atan2(-to.y) - b.yaw);
                b.yaw = super::wrap(b.yaw + off.clamp(-4.0 * DT, 4.0 * DT));
                let spot = me2 + side(self.players[0].yaw) * breed.stand() - flat(b.at);
                let v = (spot * 7.0).clamp_length_max(3.2);
                b.speed = v.length().min(1.5);
                b.at = self.soil.on(b.at + vec3(v.x, 0.0, v.y) * DT);
                b.gait += b.speed * DT;
                continue;
            }
            // chi gioca non ci passa attraverso: si scansano
            let gap = flat(b.at) - me2;
            if gap.length() < 0.95 && far < 1.6 {
                let to = me2 + gap.normalize_or(Vec2::X) * 0.95;
                b.at = self.soil.on(b.at.lerp(vec3(to.x, b.at.y, to.y), 0.2));
            }
            let own = hash3(IVec3::new(k as i32, 4, 4), 5);
            let (want, dir) = if h.fear > 0.0 {
                // ognuna un po' per conto suo, ma senza sparpagliarsi
                let back = (h.at - flat(b.at)) * 0.05;
                (breed.run() * (0.85 + 0.3 * own), (Vec2::from_angle((own - 0.5) * 0.7).rotate(h.flee) + back).normalize_or(h.flee))
            } else if let Some(stop) = (b.fond > 0.0).then_some(2.6 + 1.4 * own).or((own > 0.55 && far < 15.0).then_some(1.9 + 1.2 * own)) {
                // va dietro a chi l'ha accarezzata; le più curiose vengono comunque a vedere chi è
                b.gaze = true;
                let to = me2 - flat(b.at);
                let late = to.length() - stop;
                // riparte solo quando è rimasta indietro, se no trema sul posto
                let go = late > if b.speed > 0.1 { 0.1 } else { 0.9 };
                let top = if b.fond > 0.0 { breed.run() * 0.85 } else { 1.0 };
                (if go { (0.5 + late * 0.55).min(top) } else { 0.0 }, to.normalize_or(Vec2::X))
            } else {
                // bruca: qualche passo ogni tanto
                let slot = (self.time / 7.0 + own * 5.0).floor();
                let r = |n| hash3(IVec3::new(k as i32, slot as i32, n), 9);
                let home = h.at - flat(b.at);
                let d = if home.length() > 7.0 { home.normalize() } else { Vec2::from_angle(r(1) * TAU) };
                (if r(2) < 0.3 { 0.55 } else { 0.0 }, d)
            };
            b.speed += (want - b.speed).clamp(-9.0 * DT, 14.0 * DT);
            let mut to = (-dir.x).atan2(-dir.y);
            if b.speed < 0.02 {
                // da ferma si volta verso chi guarda
                let off = super::wrap(to - b.yaw);
                if b.gaze && off.abs() > 0.5 {
                    b.yaw = super::wrap(b.yaw + off.signum() * 1.6 * DT);
                    b.gait += 0.35 * DT;
                }
                continue;
            }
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
    /// Una pecora sola davanti a chi gioca, in un mondo vuoto.
    fn alone(gap: f32) -> World {
        let mut w = crate::sim::tests::empty();
        w.fauna.breed = Some(Breed::Sheep);
        let me = w.players[0].pos;
        let at = w.soil.on(me - Vec3::Z * gap);
        w.fauna.herds.push(Herd { at: flat(at), fear: 0.0, flee: Vec2::X });
        w.fauna.beasts.push(Beast { at, prev: at, yaw: 0.0, speed: 0.0, gait: 0.0, down: None, herd: 0, side: 1.0, fond: 0.0, squash: (0.0, 0.0), gaze: false });
        w
    }
    /// Spari e scoppi dell'angelo non fanno niente alle bestie; la lama le manda in cielo; un muro che cade le schiaccia.
    #[test]
    fn l_angelo_non_ha_colpe() {
        use crate::sim::{Arm, voxel::mat};
        let evs = |w: &mut World| std::mem::take(&mut w.ev);
        let mut w = alone(3.0);
        let mut spared = 0;
        for t in 0..150 {
            let b = w.fauna.beasts[0].at + Vec3::Y * 0.58;
            let o = w.players[0].pos + Vec3::Y * 1.6;
            w.step(&[Input { fire: true, arm: Arm::Boiler, ray_o: o, ray_d: (b - o).normalize(), ..Input::default() }]);
            if t % 30 == 0 {
                let mut out = Out::default();
                w.blast(b, &mut out);
                w.ev.append(&mut out.ev);
            }
            spared += evs(&mut w).iter().filter(|e| matches!(e, Ev::Spared(_))).count();
        }
        assert!(w.fauna.beasts[0].down.is_none(), "uccisa da chi gioca");
        assert!(spared > 0, "nessun colpo l'ha presa");

        let mut w = alone(1.6);
        for t in 0..60 {
            w.step(&[Input { fire: t == 5, arm: Arm::Scraper, ..Input::default() }]);
        }
        assert!(matches!(w.fauna.beasts[0].down, Some((End::Risen, _))), "la lama: {:?}", w.fauna.beasts[0].down);
        assert_eq!(evs(&mut w).iter().filter(|e| matches!(e, Ev::Ascend(..))).count(), 1);

        // un blocco di pietra lasciato cadere, e lo stesso posato lì accanto senza cadere
        for (high, dies) in [(6.0, true), (0.0, false)] {
            let mut w = alone(6.0);
            let at = w.fauna.beasts[0].at + if dies { Vec3::new(-0.6, high, -0.6) } else { Vec3::new(0.9, 0.02, -0.6) };
            crate::sim::tests::rubble(&mut w, Vec3::splat(1.2), mat::STONE, at);
            for _ in 0..120 {
                w.fauna.beasts[0].yaw = 0.0;
                w.step(&[Input::default()]);
            }
            let end = w.fauna.beasts[0].down.map(|d| d.0);
            assert_eq!(end, dies.then_some(End::Crushed), "da {high} m");
        }
    }
    /// Di chi gioca le bestie non hanno paura; se ne accarezza una, gli va dietro; allo sparo scappano tutte.
    #[test]
    fn le_bestie_si_fanno_accarezzare() {
        // una mappa sola, che è lenta: le altre con BIOMA=Town, BIOMA=Wood
        let which = std::env::var("BIOMA").unwrap_or("Fields".into());
        for biome in Biome::ALL.into_iter().filter(|b| which == format!("{b:?}")) {
            let mut w = World::shift(Zone::of(3, biome), 1, &AtomicBool::new(false)).unwrap();
            w.populate(&Zone::of(3, biome));
            for _ in 0..500 {
                w.step(&[Input::default()]);
            }
            let clear = |w: &mut World| (w.pack, w.fleas, w.hoard) = (vec![], vec![], vec![]);
            clear(&mut w);
            println!("CAREZZA {biome:?}: {} branchi, {} a più di 40 m dai posti", w.fauna.herds.len(), w.fauna.herds.iter().filter(|h| Zone::of(3, biome).yards.iter().all(|y| y.0.distance(h.at) > y.2.room() + 40.0)).count());
            // la bestia più lontana dai nidi, chi gioca ci arriva davanti
            let far = |w: &World, k: usize| w.nests.iter().map(|n| n.at.distance(w.fauna.beasts[k].at)).fold(f32::MAX, f32::min);
            let k = (0..w.fauna.beasts.len()).max_by(|a, b| far(&w, *a).total_cmp(&far(&w, *b))).unwrap();
            let herd = w.fauna.beasts[k].herd;
            let at = w.fauna.beasts[k].at;
            let mut inp = Input { yaw: -std::f32::consts::FRAC_PI_2, ..Input::default() };
            let q = w.soil.on(at - Vec3::X * 1.9);
            let p = &mut w.players[0];
            (p.pos, p.prev, p.vel, p.drop, p.yaw) = (q, q, Vec3::ZERO, false, inp.yaw);
            for _ in 0..30 {
                clear(&mut w);
                w.step(&[inp]);
            }
            assert_eq!(w.fauna.herds[herd].fear.max(0.0), 0.0, "{biome:?}: ha paura dell'angelo");
            let k = w.near_beast(0).unwrap_or_else(|| panic!("{biome:?}: nessuna da accarezzare"));
            // dodici pacche in due secondi, camminando: contano tutte, e nessuna ferma chi gioca
            let (from, mut pats, mut low) = (w.players[0].pos, 0, 0.0f32);
            w.ev.clear();
            for t in 0..120 {
                clear(&mut w);
                w.step(&[Input { hand: t % 10 == 0, mv: vec2(0.0, 0.25 * (t > 60) as i32 as f32), ..inp }]);
                pats += w.ev.drain(..).filter(|e| matches!(e, Ev::Pet(..))).count();
                low = w.fauna.beasts.iter().fold(low, |l, b| l.min(b.squash.0));
            }
            assert_eq!(pats, 12, "{biome:?}");
            assert!(low < -0.2, "{biome:?}: si schiaccia solo di {low}");
            assert!(w.players[0].pos.distance(from) > 0.3, "{biome:?}: chi gioca è bloccato");
            for _ in 0..180 {
                clear(&mut w);
                w.step(&[inp]);
            }
            assert_eq!(w.fauna.beasts[k].squash, (0.0, 0.0), "{biome:?}: non torna in forma");
            assert!(w.fauna.beasts[k].fond > 50.0);
            // si allontana: gli va dietro
            inp.mv = vec2(0.0, -1.0);
            for _ in 0..60 * 5 {
                clear(&mut w);
                w.step(&[inp]);
            }
            let gap = w.fauna.beasts[k].at.distance(w.players[0].pos);
            println!("CAREZZA {biome:?}: dopo {:.1} m gli sta a {gap:.1} m", w.players[0].pos.distance(q));
            assert!(gap < 7.5, "{biome:?}: rimasta a {gap}");
            w.dread(w.players[0].pos - Vec3::X * 30.0, w.players[0].pos + Vec3::X * 60.0);
            for _ in 0..60 * 3 {
                clear(&mut w);
                w.step(&[Input::default()]);
            }
            assert!(w.fauna.beasts[k].at.distance(w.players[0].pos) > 7.0, "{biome:?}: non scappa più");
        }
    }
}
