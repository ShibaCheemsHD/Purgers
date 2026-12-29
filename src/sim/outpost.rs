//! Ciò che si trova tra un nido e l'altro: cisterne, capsule cadute, sacelli, condotte, torri faro, carogne, boschi
//! morti. Qui ci sono le forme e come si dispongono; chi ci sta dentro e cosa ci si trova lo dice `Spot`.
use super::flayed::strands;
use super::lair::{self, Thing};
use super::places::Place;
use super::model::{add, blend, both, bx, cap, disc, ell, groove, horn, tube};
use super::prop;
use super::soil::lump;
use super::voxel::{Grid, hash3, mat};
use bevy::math::{IVec3, Quat, Vec2, Vec3, vec2, vec3};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::Mutex;

/// Un tipo di punto di interesse.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Spot {
    /// Un cantiere lasciato a metà, in cinque versioni.
    Yard(usize),
    /// Un serbatoio sdraiato con le sue condotte.
    Cistern,
    /// Una capsula di rifornimento caduta male.
    Pod,
    /// Un sacello con una fonte: cura chi ci si ferma.
    Shrine,
    /// Condotte di cemento da attraversare.
    Culvert,
    /// Una torre faro, che si vede da lontano.
    Mast,
    /// Una carogna su cui banchettano le pulci.
    Carcass,
    /// Una gola che cresce da sola, lontano dai nidi.
    Gorge,
    /// Un cerchio di roccia: riparo.
    Crags,
    /// Un luogo di questo bioma soltanto.
    Only(Place),
}
/// Quanti di ognuno in una zona, dal più importante.
pub const MIX: [(Spot, usize); 9] = [
    (Spot::Shrine, 4),
    (Spot::Pod, 2),
    (Spot::Gorge, 2),
    (Spot::Yard(0), 5),
    (Spot::Mast, 2),
    (Spot::Cistern, 2),
    (Spot::Culvert, 2),
    (Spot::Carcass, 3),
    (Spot::Crags, 2),
];
impl Spot {
    /// Come lo si annuncia la prima volta che ci si arriva.
    pub fn name(self) -> &'static str {
        match self {
            Spot::Yard(_) => "Abandoned building site",
            Spot::Cistern => "Cistern",
            Spot::Pod => "Crashed pod: the cargo is still there",
            Spot::Shrine => "Shrine: the spring heals whoever stands by it",
            Spot::Culvert => "Pipelines",
            Spot::Mast => "Beacon tower",
            Spot::Carcass => "Carcass: the fleas are feasting",
            Spot::Gorge => "A throat grown on its own",
            Spot::Crags => "Rock circle",
            Spot::Only(p) => p.name(),
        }
    }
    /// Il nome sulla mappa e sulla bussola.
    pub fn short(self) -> &'static str {
        match self {
            Spot::Yard(_) => "Building site",
            Spot::Cistern => "Cistern",
            Spot::Pod => "Crashed pod",
            Spot::Shrine => "Shrine",
            Spot::Culvert => "Pipelines",
            Spot::Mast => "Beacon tower",
            Spot::Carcass => "Carcass",
            Spot::Gorge => "Lone throat",
            Spot::Crags => "Rocks",
            Spot::Only(p) => p.short(),
        }
    }
    /// Casse di munizioni che ci si trovano, e dove, rispetto al centro.
    pub fn crates(self) -> Vec<Vec2> {
        let many = match self {
            Spot::Only(p) => return p.crates().to_vec(),
            Spot::Pod => 2,
            Spot::Cistern | Spot::Culvert | Spot::Mast => 1,
            Spot::Yard(k) => (k % 2 == 0) as usize,
            _ => 0,
        };
        (0..many).map(|i| 0.7 + 2.6 * i as f32).map(|a: f32| vec2(a.sin(), a.cos()) * 2.8).collect()
    }
    /// Raggio del posto che occupa.
    pub fn room(self) -> f32 {
        if let Spot::Only(p) = self { p.room() } else { 6.5 }
    }
    /// Il punto sgombro davanti: lì si raduna chi ci sta.
    pub fn yard(self) -> Vec2 {
        match self {
            Spot::Only(p) => p.yard(),
            Spot::Gorge => vec2(0.0, 7.0),
            _ => vec2(0.0, 3.0),
        }
    }
    /// Chi ci sta di guardia: scorticati, pulci, rigattieri.
    pub fn guards(self, k: usize) -> (usize, usize, usize) {
        match self {
            Spot::Yard(1) => (2, 20, 1),
            Spot::Yard(n) => [(5, 18, 0), (7, 26, 0), (10, 40, 0)][(k + n) % 3],
            Spot::Cistern => (5, 16, 0),
            Spot::Pod => (6, 8, 0),
            Spot::Shrine => (k % 2, 8, 0),
            Spot::Culvert => (2, 26, 0),
            Spot::Mast => (0, 14, 1),
            Spot::Carcass => (0, 36, 0),
            Spot::Gorge => (5, 14, 0),
            Spot::Crags => (9, 9, 0),
            Spot::Only(p) => p.guards(),
        }
    }
    /// Le strutture: dove rispetto al centro, girate di quanto, che cosa.
    pub fn build(self, seed: u32) -> Vec<(Vec2, f32, Grid)> {
        let wall = |len: f32, holes: &[(f32, f32, f32, f32)], s: u32| prop::brick_wall(len, 3.4, holes, seed + s);
        let door = [(1.4, 2.7, -1.0, 2.3)];
        let some = |t: Thing, k: u32, s: f32| lair::thing(t, k + seed, s).0;
        match self {
            Spot::Only(p) => p.build(seed),
            Spot::Yard(0) => vec![
                (vec2(0.0, -4.2), 0.0, wall(8.0, &[(1.6, 2.9, -1.0, 2.3), (5.0, 6.2, 1.2, 2.3)], 1)),
                (vec2(5.4, 0.0), PI * 0.5, wall(5.6, &door, 2)),
                (vec2(-2.4, 1.6), 0.2, prop::shed()),
                (vec2(2.0, 4.8), 0.5, prop::container()),
            ],
            Spot::Yard(1) => vec![
                (vec2(0.0, 0.0), 0.3, prop::tower()),
                (vec2(-6.0, 1.8), 0.9, prop::container()),
                (vec2(-6.4, -2.0), 1.4, prop::container()),
                (vec2(5.6, -2.0), -0.3, wall(4.8, &[], 3)),
                (vec2(4.8, 4.4), 0.1, prop::sandbox()),
            ],
            Spot::Yard(2) => vec![
                (vec2(-3.4, 0.0), 0.0, prop::portal()),
                (vec2(3.4, 0.6), 0.25, prop::portal()),
                (vec2(0.0, -6.0), 0.1, wall(6.4, &door, 4)),
                (vec2(6.4, 5.4), 0.7, prop::container()),
            ],
            Spot::Yard(3) => vec![
                (vec2(0.0, -1.0), 0.1, prop::greenhouse()),
                (vec2(-5.6, 0.6), 1.2, prop::greenhouse()),
                (vec2(5.2, -1.8), PI * 0.5, wall(6.4, &door, 5)),
                (vec2(0.6, 5.0), 0.0, prop::shed()),
            ],
            Spot::Yard(_) => vec![
                (vec2(-3.8, -3.0), 0.0, wall(6.4, &door, 6)),
                (vec2(-7.0, 1.6), PI * 0.5, wall(6.4, &[(3.0, 4.2, 1.1, 2.1)], 7)),
                (vec2(4.8, 0.0), 0.6, prop::tower()),
                (vec2(-1.6, 3.4), 0.3, prop::sandbox()),
            ],
            Spot::Cistern => vec![
                (vec2(0.0, 0.0), 0.0, cistern()),
                (vec2(1.2, 5.0), 0.15, culvert(1)),
                (vec2(-6.0, 3.6), 0.8, prop::container()),
                (vec2(5.8, -4.4), 1.0, some(Thing::Boulder, 0, 1.0)),
            ],
            Spot::Pod => vec![
                (vec2(0.0, 0.0), 0.4, pod()),
                (vec2(3.8, 2.2), 1.0, some(Thing::Boulder, 1, 1.0)),
                (vec2(-3.6, 3.0), 2.0, some(Thing::Boulder, 2, 1.0)),
                (vec2(-2.8, -4.4), 0.3, prop::container()),
            ],
            Spot::Shrine => {
                vec![(vec2(0.0, 0.0), 0.0, shrine()), (vec2(-5.4, 1.2), 0.3, snag(0)), (vec2(5.2, -2.6), 1.3, snag(1))]
            }
            Spot::Culvert => vec![
                (vec2(0.0, 0.0), 0.0, culvert(0)),
                (vec2(0.6, 4.2), 0.25, culvert(1)),
                (vec2(-7.0, 1.6), 1.2, culvert(2)),
                (vec2(6.6, -2.2), 0.4, wall(4.0, &[], 8)),
            ],
            Spot::Mast => vec![
                (vec2(0.0, 0.0), 0.2, mast()),
                (vec2(4.0, 2.4), 0.5, prop::shed()),
                (vec2(-4.2, -1.4), 1.2, prop::container()),
            ],
            Spot::Carcass => vec![
                (vec2(0.0, 0.0), 0.0, some(Thing::Husk, 0, 1.6)),
                (vec2(6.4, 2.6), 2.1, some(Thing::Husk, 1, 1.0)),
                (vec2(-5.6, 3.2), 0.7, some(Thing::Heap, 0, 1.0)),
                (vec2(-2.4, -5.4), 0.0, snag(2)),
            ],
            Spot::Gorge => vec![
                (vec2(-4.6, 3.6), 0.0, some(Thing::Eggs, 0, 1.4)),
                (vec2(4.4, 4.4), 0.9, some(Thing::Eggs, 1, 1.0)),
                (vec2(-5.2, -2.4), 0.0, some(Thing::Stalks, 1, 1.4)),
                (vec2(5.4, -2.8), 0.4, some(Thing::Husk, 2, 1.0)),
            ],
            Spot::Crags => (0..7u32)
                .map(|k| {
                    let a = k as f32 * TAU / 7.0;
                    let t = if k % 3 == 1 { Thing::Boulder } else { Thing::Spur };
                    let s = if k % 2 == 0 { 1.4 } else { 1.0 };
                    (Vec2::from_angle(a) * (7.0 + (k % 2) as f32 * 1.4), a * 2.0, some(t, k, s))
                })
                .collect(),
        }
    }
}

static DONE: Mutex<Option<HashMap<(&'static str, u32), Grid>>> = Mutex::new(None);
pub(super) fn all() -> Vec<Grid> {
    DONE.lock().unwrap_or_else(|e| e.into_inner()).iter().flat_map(|d| d.values().cloned()).collect()
}
pub(super) fn kept(name: &'static str, seed: u32, make: impl FnOnce() -> Grid) -> Grid {
    let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
    let new = || {
        let g = lair::sound(make()).stamp();
        super::flora::Kind::Named(name).born(seed, &g);
        g
    };
    done.get_or_insert_default().entry((name, seed)).or_insert_with(new).clone()
}
/// Come `kept`, per una forma a cui non va tolto niente.
pub(super) fn shelf(name: &'static str, seed: u32, make: impl FnOnce() -> Grid) -> Grid {
    let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
    let new = || {
        let g = make().stamp();
        super::flora::Kind::Named(name).born(seed, &g);
        g
    };
    done.get_or_insert_default().entry((name, seed)).or_insert_with(new).clone()
}
/// Una forma già fatta da `kept`.
pub(super) fn known(name: &'static str, seed: u32) -> Grid {
    DONE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|d| d.get(&(name, seed))).expect("forma mai scolpita").clone()
}

/// Scolpisce una forma: fuori dalla superficie è aria.
pub(super) fn carve(lo: Vec3, hi: Vec3, size: f32, f: impl Fn(Vec3) -> (u8, f32) + Sync) -> Grid {
    Grid::sculpt(lo, hi, size, |p| {
        let (m, d) = f(p);
        (if d < 0.0 { m } else { mat::AIR }, d)
    })
}

/// Serbatoio di lamiera sdraiato su tre selle di cemento, squarciato su un fianco.
pub fn cistern() -> Grid {
    kept("cisterna", 0, || {
        carve(vec3(-4.2, 0.0, -2.0), vec3(4.2, 4.2, 2.0), 0.10, |p| {
            let c = p - Vec3::Y * 2.15;
            let far = vec2(c.y, c.z).length();
            // fondi bombati
            let end = (c.x.abs() - 3.1).max(0.0);
            let skin = vec2(far, end * 1.9).length() - 1.55;
            let a = c.y.atan2(c.z);
            let seam = groove((c.x + 0.8).rem_euclid(1.6) - 0.8, 0.05, 0.03);
            let shell = both(skin + seam, -(skin + 0.16));
            let rip =
                ell(c, vec3(1.4, 0.5, 1.55), vec3(0.95, 0.62, 0.8)) + 0.16 * (lump(vec2(p.x, p.y) * 2.6, 3) - 0.5);
            let mut o = (if skin < 0.0 { mat::IRON } else { mat::AIR }, both(shell, -rip));
            for x in [-2.6f32, 0.0, 2.6] {
                // cerchi rivettati
                let hoop = both(skin - 0.06, (c.x - x).abs() - 0.09);
                o = add(o, mat::STEEL, both(both(hoop, -(skin + 0.16)), -rip));
                let foot =
                    both(bx(p, vec3(x, 0.62, 0.0), vec3(0.24, 0.66, 1.35 - 0.2 * p.y.min(1.2)), 0.03), -(skin - 0.02));
                if o.1 > 0.0 {
                    o = add(o, mat::CONCRETE, foot);
                }
            }
            // passo d'uomo in cima, tubo di scarico, fascia
            o = add(o, mat::STEEL, disc(p, vec3(-1.3, 3.78, 0.0), Vec3::Y, 0.42, 0.14, 0.03));
            o = add(
                o,
                mat::STEEL,
                tube(p, vec3(-3.4, 1.1, 0.0), vec3(-4.0, 0.9, 0.0), vec3(-3.9, -0.1, 0.0), 0.17, 0.17).0,
            );
            if o.0 == mat::IRON && (a - 0.2).abs() < 0.10 && c.x.abs() < 2.9 {
                o.0 = mat::STRIPE;
            }
            // scaletta
            for z in [-0.22f32, 0.22] {
                o = add(o, mat::STEEL, cap(p, vec3(-2.0 + z, 0.0, -1.75), vec3(-2.0 + z, 3.2, -1.25), 0.05, 0.05));
            }
            let y = ((p.y / 0.4).round() * 0.4).clamp(0.4, 2.8);
            let z = -1.75 + 0.5 * y / 3.2;
            add(o, mat::STEEL, cap(p, vec3(-2.24, y, z), vec3(-1.76, y, z), 0.045, 0.045))
        })
    })
}

/// Capsula di rifornimento piantata di sbieco: portello saltato, alette, un bordo di terra smossa.
pub fn pod() -> Grid {
    kept("capsula", 0, || {
        let turn = Quat::from_rotation_z(0.26) * Quat::from_rotation_x(-0.12);
        carve(vec3(-2.6, 0.0, -2.4), vec3(2.6, 4.6, 2.4), 0.09, |p| {
            let q = turn.inverse() * (p - Vec3::Y * 0.2);
            let far = vec2(q.x, q.z).length();
            let a = q.z.atan2(q.x);
            // ogiva: larga in basso, si stringe in cima
            let r = 1.42 - 0.62 * ((q.y - 2.2) / 1.9).clamp(0.0, 1.0).powi(2);
            let hull = both(far - r, (q.y - 1.7).abs() - 2.25);
            let rib = groove((a * 4.0 / PI).fract().abs() - 0.5, 0.05, 0.035);
            let hatch = bx(q, vec3(0.0, 1.55, 1.3), vec3(0.62, 0.95, 0.7), 0.08);
            let shell = both(both(hull + rib, -(hull + 0.17)), -hatch);
            let look = if (0.55..0.95).contains(&q.y) || q.y > 3.45 {
                mat::STRIPE
            } else if (2.55..2.72).contains(&q.y) {
                mat::STEEL
            } else {
                mat::ARMOR
            };
            // la vernice è sottile: sotto è ferro
            let mut o = (if hull > -0.10 { look } else { mat::IRON }, shell);
            if o.0 == mat::ARMOR || o.0 == mat::STRIPE {
                o.0 = if lump(vec2(a * 3.0, q.y * 2.0), 5) > 0.66 { mat::IRON } else { o.0 };
            }
            // cornice del portello, e il portello a terra
            let frame = both(bx(q, vec3(0.0, 1.55, 1.25), vec3(0.72, 1.05, 0.22), 0.08), -hatch);
            o = add(o, mat::STEEL, frame);
            // ripiano dentro, col carico
            o = add(o, mat::STEEL, both(hull + 0.15, (q.y - 0.55).abs() - 0.06));
            for x in [-0.55f32, 0.0, 0.55] {
                o = add(o, mat::SUIT, both(cap(q, vec3(x, 0.8, -0.65), vec3(x, 1.7, -0.65), 0.21, 0.21), hull));
            }
            // tre alette
            for k in 0..3 {
                let b = k as f32 * TAU / 3.0 + 0.5;
                let u = Quat::from_rotation_y(-b) * Vec3::X;
                let s = q.dot(Quat::from_rotation_y(-b) * Vec3::Z);
                let (x, y) = (q.dot(u), q.y);
                let fin = (x - 2.15 + 0.32 * y).max(1.2 - x).max(y - 2.3).max(-0.3 - y);
                o = add(o, mat::IRON, both(fin * 0.8, s.abs() - 0.09));
            }
            // la terra che ha sollevato
            let g = vec2(p.x, p.z).length();
            let b = p.z.atan2(p.x);
            let rim = p.y - 0.85 * (-((g - 1.95) / 0.42).powi(2)).exp() * (0.6 + 0.5 * lump(vec2(b * 1.6, 2.0), 6));
            if o.1 > 0.0 {
                o = add(o, mat::ROCK, both(rim * 0.7, both(g - 2.35, 1.5 - g)));
            }
            o
        })
    })
}

/// Sacello: tre gradini tondi, una vasca con la luce dentro, e un arco spezzato dietro.
pub fn shrine() -> Grid {
    kept("sacello", 0, || {
        carve(vec3(-2.9, 0.0, -2.9), vec3(2.9, 4.5, 2.9), 0.10, |p| {
            let (g, a) = (vec2(p.x, p.z).length(), p.z.atan2(p.x));
            let chip = 0.10 * (lump(vec2(a * 4.0, p.y * 3.0), 7) - 0.4).max(0.0);
            // ottagoni
            let oct = g * ((a + PI / 8.0).rem_euclid(PI / 4.0) - PI / 8.0).cos();
            let mut d = 9.0f32;
            for (r, y) in [(2.7, 0.18), (2.2, 0.38), (1.7, 0.58)] {
                d = d.min(both(oct - r + chip, p.y - y));
            }
            let mut o = (mat::CONCRETE, d + groove((a * 4.0 / PI).fract() - 0.5, 0.03, 0.02));
            // la vasca
            let bowl = both(oct - 0.92 + 0.35 * (1.25 - p.y).max(0.0) * (p.y > 0.75) as i32 as f32, p.y - 1.28);
            let bowl = both(bowl, -ell(p, vec3(0.0, 1.42, 0.0), vec3(0.72, 0.50, 0.72)));
            o = add(o, mat::CONCRETE, bowl);
            o = add(o, mat::BRASS, both((oct - 0.92).abs() - 0.05, (p.y - 1.20).abs() - 0.07));
            o = add(o, mat::HALO, disc(p, vec3(0.0, 1.06, 0.0), Vec3::Y, 0.52, 0.06, 0.02));
            // due pilastri dietro, uno spezzato; l'arco parte e non arriva
            let turned = |x: f32, high: f32| {
                let q = p - vec3(x, 0.0, -1.55);
                let f = vec2(q.x, q.z).length();
                let flute = 0.03 * (q.z.atan2(q.x) * 8.0).cos();
                let base = both(f - 0.50, (q.y - 0.72).abs() - 0.16);
                let cut = high + 0.3 * lump(vec2(q.x, q.z) * 4.0, 8);
                both(f - 0.43 + flute, q.y - cut).min(base)
            };
            o = add(o, mat::CONCRETE, turned(-1.35, 3.0).min(turned(1.35, 1.9)));
            let ring = vec2(p.x, p.y - 2.75);
            let arch =
                both(vec2(ring.length() - 1.35, (p.z + 1.55) * 0.9).length() - 0.30, ring.x + 0.38 - 0.2 * ring.y);
            let arch = both(arch, 2.6 - p.y);
            o = add(o, mat::CONCRETE, arch);
            // un'aureola d'ottone appesa all'arco
            let halo = vec2(vec2(p.x + 0.85, p.y - 3.05).length() - 0.52, p.z + 1.42).length() - 0.115;
            let stem = cap(p, vec3(-1.3, 3.0, -1.5), vec3(-1.28, 3.5, -1.45), 0.2, 0.2);
            o = add(o, mat::BRASS, halo.min(stem));
            o
        })
    })
}

/// Un tratto di condotta di cemento: ci si passa dentro, lungo x. Un capo è rotto.
pub fn culvert(seed: u32) -> Grid {
    kept("condotta", seed, || {
        let half = [3.2f32, 2.4, 1.5][seed as usize % 3];
        carve(vec3(-half - 0.3, 0.0, -1.9), vec3(half + 0.3, 3.3, 1.9), 0.10, |p| {
            let c = vec2(p.y - 1.38, p.z);
            let (far, a) = (c.length(), c.y.atan2(c.x));
            let lip = if p.x < -half + 0.45 { 0.12 } else { 0.0 };
            let ring = both(far - 1.72 - lip, 1.45 - far);
            let torn = half - 0.55 + 0.75 * lump(vec2(a * 1.6, seed as f32), 9) - 0.18 * (a * 3.0).sin();
            let d = both(both(ring, p.x - torn), -half - p.x);
            // di cemento semplice la volta cederebbe appena nata: non sa di essere un anello
            let mut o = (mat::ASHLAR, d + 0.03 * lump(vec2(p.x, a) * 3.0, 10));
            // i ferri dell'armatura che spuntano
            let k = (a / TAU * 14.0).round();
            let b = k / 14.0 * TAU;
            let at = vec3(0.0, 1.38 + b.cos() * 1.585, b.sin() * 1.585);
            if hash3(IVec3::new(k as i32, 5, seed as i32), 3) < 0.7 {
                let tip = torn + 0.25 + 0.35 * hash3(IVec3::new(k as i32, 6, seed as i32), 3);
                o = add(o, mat::IRON, cap(p, at.with_x(-half + 0.3), at.with_x(tip.min(half + 0.2)), 0.055, 0.055));
            }
            // fango sul fondo
            let mud = both(far - 1.5, p.y - 0.14 - 0.10 * lump(vec2(p.x, p.z) * 1.5, 11));
            if o.1 > 0.0 {
                o = add(o, mat::ROCK, both(both(mud, p.x - torn + 0.2), -half - p.x));
            }
            o
        })
    })
}

/// Torre faro a traliccio, alta nove metri, col fanale ancora acceso.
pub fn mast() -> Grid {
    kept("torre", 0, || {
        carve(vec3(-1.7, 0.0, -1.7), vec3(1.7, 9.8, 1.7), 0.10, |p| {
            let half = |y: f32| 1.25 - 0.085 * y;
            let q = vec3(p.x.abs(), p.y, p.z.abs());
            let h = half(p.y);
            let mut o = (mat::IRON, both(bx(q, vec3(h, p.y, h), vec3(0.11, 1.0, 0.11), 0.02), p.y - 8.2));
            // correnti e diagonali su ogni faccia, un piano ogni metro e sessanta
            const F: f32 = 1.64;
            let n = (p.y / F).floor().clamp(0.0, 4.0);
            for (u, v) in [(p.x, q.z), (p.z, q.x)] {
                for y in [n * F, (n + 1.0) * F] {
                    let s = vec3(u, p.y - y, v - half(y));
                    o = add(o, mat::IRON, bx(s, Vec3::ZERO, vec3(half(y), 0.06, 0.05), 0.01));
                }
                let (a, b) = (half(n * F), half((n + 1.0) * F));
                let e = if n as i32 % 2 == 0 { 1.0 } else { -1.0 };
                let s = vec3(u * e, p.y, v);
                o = add(o, mat::STEEL, cap(s, vec3(-a, n * F, a), vec3(b, (n + 1.0) * F, b), 0.09, 0.09));
            }
            // piedi di cemento
            o = add(o, mat::CONCRETE, bx(q, vec3(1.25, 0.12, 1.25), vec3(0.32, 0.22, 0.32), 0.03));
            // terrazzino con parapetto, e il fanale
            o = add(o, mat::STEEL, bx(p, vec3(0.0, 8.2, 0.0), vec3(1.15, 0.08, 1.15), 0.02));
            let rail = bx(p, vec3(0.0, 8.85, 0.0), vec3(1.12, 0.05, 1.12), 0.01);
            o = add(o, mat::STRIPE, both(rail, -bx(p, vec3(0.0, 8.85, 0.0), vec3(1.0, 0.4, 1.0), 0.0)));
            o = add(o, mat::IRON, bx(q, vec3(1.06, 8.55, 1.06), vec3(0.055, 0.33, 0.055), 0.01));
            o = add(o, mat::IRON, disc(p, vec3(0.0, 8.42, 0.0), Vec3::Y, 0.30, 0.18, 0.03));
            o = add(o, mat::VISOR, ell(p, vec3(0.0, 8.95, 0.0), vec3(0.40, 0.42, 0.40)));
            add(o, mat::IRON, disc(p, vec3(0.0, 9.42, 0.0), Vec3::Y, 0.52, 0.07, 0.03))
        })
    })
}

/// Albero morto: tronco contorto, radici, pochi rami spezzati.
pub fn snag(seed: u32) -> Grid {
    kept("albero", seed, || {
        let h = |k: i32, s: u32| hash3(IVec3::new(k, 51, 2), seed * 9 + s);
        let tall = 3.6 + 1.3 * h(0, 1);
        let top = vec3(0.7 * (h(0, 2) - 0.5), tall, 0.7 * (h(0, 3) - 0.5));
        let mid = vec3(0.9 * (h(0, 4) - 0.5), tall * 0.5, 0.9 * (h(0, 5) - 0.5));
        let on = |t: f32| Vec3::ZERO.lerp(mid, t).lerp(mid.lerp(top, t), t);
        carve(vec3(-2.3, 0.0, -2.3), vec3(2.3, 5.6, 2.3), 0.09, |p| {
            let (d, t) = tube(p, -Vec3::Y * 0.1, mid, top, 0.46, 0.17);
            let c = on(t);
            let a = (p.z - c.z).atan2(p.x - c.x) + p.y * 0.7;
            // corteccia a solchi lunghi, un cavo a metà
            let mut d = d - 0.035 * strands(a, p.y * 0.5, 9.0) + 0.03;
            d = d.max(p.y - tall + 0.5 * lump(vec2(p.x, p.z) * 7.0, 12));
            for k in 0..6 {
                let b = k as f32 * TAU / 6.0 + h(k, 6);
                let w = vec3(b.cos(), 0.0, b.sin());
                d = blend(
                    d,
                    tube(
                        p,
                        w * 0.12 + Vec3::Y * 0.55,
                        w * 0.55 + Vec3::Y * 0.22,
                        w * 1.05 - Vec3::Y * 0.05,
                        0.17,
                        0.06,
                    )
                    .0,
                    0.10,
                );
            }
            for k in 0..5 {
                let o = on(0.42 + 0.12 * k as f32);
                let b = k as f32 * 2.4 + h(k, 7);
                let w = vec3(b.cos(), 0.0, b.sin());
                let long = 1.5 - 0.18 * k as f32;
                let end = o + w * long + Vec3::Y * (0.5 + 0.7 * h(k, 8));
                let knee = o + w * long * 0.55 + Vec3::Y * 0.12;
                d = blend(d, horn(p, o, knee, end, 0.15), 0.06);
                let twig = knee + (w.cross(Vec3::Y) * 0.6 + Vec3::Y * 0.7) * 0.8;
                d = d.min(horn(p, knee, knee.lerp(twig, 0.5) + w * 0.1, twig, 0.085));
            }
            d = d.max(-ell(p, on(0.33) + vec3(0.32, 0.0, 0.1), vec3(0.20, 0.36, 0.17)));
            (mat::WOOD, d)
        })
    })
}
