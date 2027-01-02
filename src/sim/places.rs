//! I luoghi che si trovano in un bioma solo: mulino, silos e mietitrebbia nei campi; cimitero, mercato coperto e
//! acquedotto attorno al borgo; segheria, cerchio di pietre e albero cavo nel bosco. Uno di ognuno per zona.
use super::flora::Kind;
use super::model::{add, both, bx, cap, disc, ell, groove, hoop, horn, tube};
use super::outpost::{carve, kept};
use super::scape::Biome;
use super::soil::lump;
use super::voxel::{Grid, hash3, mat};
use bevy::math::{IVec3, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Mill,
    Silos,
    Harvester,
    Graves,
    Market,
    Aqueduct,
    Sawmill,
    Henge,
    Hollow,
}
use Place::*;

impl Place {
    /// Quelli di un bioma, dal più ingombrante.
    pub fn of(b: Biome) -> [Place; 3] {
        match b {
            Biome::Fields => [Silos, Mill, Harvester],
            Biome::Town => [Aqueduct, Graves, Market],
            Biome::Wood => [Sawmill, Henge, Hollow],
        }
    }
    /// Il paese a cui appartiene.
    pub fn home(self) -> Biome {
        match self {
            Mill | Silos | Harvester => Biome::Fields,
            Graves | Market | Aqueduct => Biome::Town,
            Sawmill | Henge | Hollow => Biome::Wood,
        }
    }
    /// I sette di una zona: tutti quelli del paese che pesa di più, e due su tre di ognuno degli altri.
    pub fn pick(lean: Biome, seed: u32) -> Vec<Place> {
        let mut all: Vec<Place> = Place::of(lean).to_vec();
        for (k, b) in Biome::ALL.into_iter().filter(|b| *b != lean).enumerate() {
            let out = (hash3(IVec3::new(k as i32, 5, 21), seed % 9000 + 7) * 3.0) as usize % 3;
            all.extend(Place::of(b).into_iter().enumerate().filter(|(i, _)| *i != out).map(|(_, p)| p));
        }
        all.sort_by(|a, b| b.room().total_cmp(&a.room()));
        all
    }
    /// Raggio del posto che occupa.
    pub fn room(self) -> f32 {
        match self {
            Mill => 9.0,
            Silos => 12.0,
            Harvester => 7.0,
            Graves => 20.0,
            Market => 12.0,
            Aqueduct => 26.0,
            Sawmill => 15.0,
            Henge => 13.0,
            Hollow => 9.0,
        }
    }
    /// Quanto può stare dal centro del borgo: il mercato in mezzo alle case, il cimitero appena fuori.
    pub fn off(self, span: f32) -> (f32, f32) {
        match self {
            Market => (span - 50.0, span - 22.0),
            Graves => (span + 18.0, span + 90.0),
            _ => (0.0, f32::MAX),
        }
    }
    /// Per le riprese: a che altezza guardare, e da che distanza.
    pub fn view(self) -> (f32, f32) {
        match self {
            Mill => (8.0, 24.0),
            Silos => (6.0, 24.0),
            Harvester => (2.0, 11.0),
            Graves => (1.5, 25.0),
            Market => (3.5, 19.0),
            Aqueduct => (5.5, 27.0),
            Sawmill => (2.8, 20.0),
            Henge => (2.4, 19.0),
            Hollow => (6.0, 15.0),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Mill => "The windmill: you can see the whole plain from the gallery",
            Silos => "The silos",
            Harvester => "Abandoned harvester",
            Graves => "The graveyard: the chapel is barred",
            Market => "The market hall: the stockroom is still full",
            Aqueduct => "The old aqueduct",
            Sawmill => "The sawmill",
            Henge => "The stone circle: the altar is cold",
            Hollow => "The hollow tree: sap still runs inside",
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            Mill => "Windmill",
            Silos => "Silos",
            Harvester => "Harvester",
            Graves => "Graveyard",
            Market => "Market",
            Aqueduct => "Aqueduct",
            Sawmill => "Sawmill",
            Henge => "Stones",
            Hollow => "Hollow tree",
        }
    }
    /// Di che cosa è fatta la terra sotto, se non è quella del bioma, e per che raggio.
    pub fn floor(self) -> Option<(u8, f32)> {
        match self {
            Mill => Some((mat::TRACK, 6.5)),
            Silos => Some((mat::TRACK, 11.0)),
            Graves => Some((mat::GRASS, 19.0)),
            Market => Some((mat::COBBLE, 12.5)),
            Sawmill => Some((mat::TRACK, 13.0)),
            Henge => Some((mat::GRASS, 13.0)),
            _ => None,
        }
    }
    /// Chi ci sta di guardia: scorticati, pulci, rigattieri.
    pub fn guards(self) -> (usize, usize, usize) {
        match self {
            Mill => (6, 24, 0),
            Silos => (6, 24, 1),
            Harvester => (3, 30, 0),
            Graves => (16, 20, 0),
            Market => (8, 30, 0),
            Aqueduct => (10, 30, 0),
            Sawmill => (8, 18, 1),
            Henge => (14, 14, 0),
            Hollow => (2, 44, 0),
        }
    }
    /// Dove stanno le casse di munizioni: sempre un po' dentro, mai sulla strada.
    pub fn crates(self) -> &'static [Vec2] {
        const fn v(x: f32, y: f32) -> Vec2 {
            Vec2::new(x, y)
        }
        match self {
            Mill => const { &[v(1.0, 1.6), v(-5.6, -3.0)] },
            Silos => const { &[v(2.6, 3.6), v(-7.8, -5.0)] },
            Harvester => const { &[v(3.4, -1.0)] },
            Graves => const { &[v(5.4, -8.0), v(12.6, 9.6)] },
            Market => const { &[v(5.4, 0.0), v(-5.4, 0.0)] },
            Aqueduct => const { &[v(-12.0, -2.4), v(9.0, 2.6)] },
            Sawmill => const { &[v(4.4, -4.4), v(-9.6, 5.4)] },
            Henge => const { &[v(4.6, -4.4)] },
            Hollow => const { &[v(-1.7, -0.6)] },
        }
    }
    /// Dalla cappella: dove sta la porta, e il coperchio del sarcofago.
    pub const DOOR: Vec3 = vec3(0.0, 0.36, -11.35);
    pub const TABLE: Vec3 = vec3(0.0, 1.55, -13.6);
    /// Dove si usa ciò che il luogo offre, rispetto al centro, e girato di quanto. Gli altri per ora hanno solo casse.
    pub fn boon(self) -> Option<(Vec3, f32)> {
        match self {
            Mill => Some((vec3(1.3, 6.6, -4.2), 0.0)),
            Market => Some((Vec3::ZERO, 0.0)),
            Hollow => Some((vec3(1.75, 0.0, 0.0), 0.0)),
            Graves => Some((vec3(0.0, 0.5, -10.2), 0.0)),
            Henge => Some((Vec3::ZERO, 0.0)),
            _ => None,
        }
    }
    /// Dove si raduna chi ci sta: un posto sgombro.
    pub fn yard(self) -> Vec2 {
        match self {
            Mill => vec2(0.0, 7.5),
            Silos => vec2(0.0, 6.5),
            Harvester => vec2(-5.0, 0.0),
            Graves => vec2(0.0, 2.0),
            Market => vec2(0.0, 8.0),
            Aqueduct => vec2(2.0, 5.0),
            Sawmill => vec2(0.0, 7.5),
            Henge => vec2(0.0, 4.6),
            Hollow => vec2(0.0, 7.5),
        }
    }

    /// Le strutture: dove rispetto al centro, girate di quanto, che cosa.
    pub fn build(self, seed: u32) -> Vec<(Vec2, f32, Grid)> {
        let some = |k: Kind, s: u32| k.grid(seed + s);
        match self {
            Mill => vec![
                (Vec2::ZERO, 0.0, mill()),
                (vec2(-5.8, 3.6), 0.5, some(Kind::Bale, 0)),
                (vec2(-6.4, 1.6), 1.4, some(Kind::Bale, 1)),
                (vec2(6.6, -2.0), 0.4, cart()),
            ],
            Silos => vec![
                (vec2(-5.4, 0.0), 0.0, silo(0)),
                (vec2(0.0, 0.0), 0.0, silo(1)),
                (vec2(5.4, 0.0), 2.0, silo(0)),
                (vec2(0.0, -5.0), 0.0, elevator()),
                (vec2(-7.0, 7.0), 0.9, cart()),
            ],
            Harvester => vec![(Vec2::ZERO, 0.0, harvester())],
            Graves => {
                let mut v = vec![(vec2(0.0, -11.6), 0.0, tomb()), (vec2(0.0, 14.0), 0.0, gate())];
                // quattro file di lapidi con un viale in mezzo
                for k in 0..4 {
                    let z = 8.6 - 4.4 * k as f32;
                    for s in [-1.0, 1.0] {
                        v.push((vec2(s * 7.0, z), 0.0, graves((k * 2) as u32 + (s > 0.0) as u32)));
                    }
                }
                // la cancellata: due campate mancano, e da lì sono usciti
                for k in 0..2 {
                    for s in [-1.0, 1.0] {
                        v.push((vec2(s * (5.2 + 5.8 * k as f32), 14.0), 0.0, fence(0)));
                    }
                }
                for k in 0..5 {
                    let x = -11.6 + 5.8 * k as f32;
                    if k != 2 {
                        v.push((vec2(x, -14.8), 0.0, fence(1 - (k % 2) as u32)));
                    }
                    let z = -11.8 + 5.8 * k as f32;
                    if k != 1 {
                        v.push((vec2(14.4, z), PI * 0.5, fence((k % 2) as u32)));
                    }
                    if k != 3 {
                        v.push((vec2(-14.4, z), PI * 0.5, fence(0)));
                    }
                }
                for (k, x) in [-2.6f32, 2.6, -2.6, 2.6].into_iter().enumerate() {
                    v.push((vec2(x, [10.8, 10.8, -4.0, -4.0][k]), k as f32, some(Kind::Cypress, k as u32)));
                }
                v
            }
            Market => vec![
                (Vec2::ZERO, 0.0, market()),
                (vec2(-2.6, -2.4), 0.1, some(Kind::Stall, 0)),
                (vec2(2.8, -2.5), -0.1, some(Kind::Stall, 1)),
                (vec2(2.4, 2.2), PI + 0.15, some(Kind::Stall, 0)),
                (vec2(-9.8, 5.0), 1.2, cart()),
            ],
            Aqueduct => vec![
                (vec2(-15.0, 0.0), 0.0, arches(0)),
                (vec2(3.0, 0.0), 0.0, arches(1)),
                (vec2(19.6, 0.4), PI + 0.03, arches(2)),
                (vec2(10.0, 3.6), 0.6, block(0)),
                (vec2(8.6, -3.6), 2.0, block(1)),
            ],
            Sawmill => vec![
                (Vec2::ZERO, 0.0, sawmill()),
                (vec2(-1.5, 11.4), 0.08, logs(0)),
                (vec2(-11.6, 1.0), PI * 0.5 + 0.1, logs(1)),
                (vec2(6.6, 8.6), 0.3, planks()),
                (vec2(10.6, -1.6), PI * 0.5, planks()),
                (vec2(-7.6, 8.4), 0.6, crane()),
            ],
            Henge => {
                let ring = (0..7u32).map(|k| {
                    let a = PI * 0.5 + TAU * (k as f32 + 0.5) / 7.0;
                    (Vec2::from_angle(a) * 9.6, PI * 0.5 - a, trilith(k % 4))
                });
                ring.chain([(Vec2::ZERO, 0.0, altar())]).collect()
            }
            Hollow => vec![(Vec2::ZERO, 0.0, hollow())],
        }
    }
}

/// Un pezzo solo, chiamato per nome: per guardarlo nelle prove.
pub fn sample(name: &str, seed: u32) -> Option<Grid> {
    Some(match name {
        "mulino" => mill(),
        "mercato" => market(),
        "carretto" => cart(),
        "tombe" => graves(seed),
        "sepolcro" => tomb(),
        "cancellata" => fence(seed),
        "ingresso" => gate(),
        "trilite" => trilith(seed),
        "ara" => altar(),
        "cavo" => hollow(),
        "silo" => silo(seed),
        "elevatore" => elevator(),
        "mietitrebbia" => harvester(),
        "arcate" => arches(seed),
        "concio" => block(seed),
        "segheria" => sawmill(),
        "catasta" => logs(seed),
        "assi" => planks(),
        "gru" => crane(),
        "casa" => Kind::House(seed).grid(0),
        "cascina" => Kind::Farm(seed).grid(0),
        "chiesa" => Kind::Church(seed).grid(0),
        "campanile" => Kind::Belfry(seed).grid(0),
        "fienile" => Kind::Barn(seed).grid(0),
        "fontana" => Kind::Fountain.grid(0),
        "pozzo" => Kind::Well.grid(0),
        "bancarella" => Kind::Stall.grid(seed),
        "balla" => Kind::Bale.grid(0),
        "cisterna" => super::outpost::cistern(),
        "capsula" => super::outpost::pod(),
        "sacello" => super::outpost::shrine(),
        "condotta" => super::outpost::culvert(seed),
        "torre" => super::outpost::mast(),
        "albero" => super::outpost::snag(seed),
        "tettoia" => super::prop::shed(),
        "portale" => super::prop::portal(),
        "serra" => super::prop::greenhouse(),
        "cassone" => super::prop::sandbox(),
        "serbatoio" => super::prop::tower(),
        "cassa" => super::prop::container(),
        "muro" => super::prop::brick_wall(8.0, 3.4, &[(1.6, 2.9, -1.0, 2.3), (5.0, 6.2, 1.2, 2.3)], seed),
        "riserva" => super::boon::hoard(seed == 1).clone(),
        "cantina" => super::town::hatch().clone(),
        "linfa" => super::boon::sap(seed == 1).clone(),
        "porta" => super::boon::door().clone(),
        "aureola" => super::boon::relic().clone(),
        _ => return super::traces::sample(name, seed),
    })
}

/// Quanto è consumata una superficie, 0..1.
fn worn(p: Vec3, n: f32, seed: u32) -> f32 {
    lump(vec2(p.x + p.z, p.y) * n, seed) * 0.65 + lump(vec2(p.x - p.z, p.y) * n * 3.0, seed + 1) * 0.35
}
fn luck(k: i32, s: u32) -> f32 {
    hash3(IVec3::new(k, 77, 4), s)
}

// ---------------------------------------------------------------------- campagna

/// Mulino a vento. Si entra da dietro, una scala gira lungo il muro e porta alle macine e al ballatoio.
fn mill() -> Grid {
    // la porta, sotto e sopra, sta nello spicchio che la scala lascia libero
    const DOOR: f32 = -PI * 0.5;
    const TURN: f32 = 5.2;
    const LOFT: f32 = 6.6;
    kept("mulino", 0, || {
        carve(vec3(-7.0, -1.0, -5.4), vec3(7.0, 19.2, 5.8), 0.20, |p| {
            let far = vec2(p.x, p.z).length();
            let r = 4.3 - 0.115 * p.y.max(0.0);
            let a = p.z.atan2(p.x);
            let mut wall = both(both(far - r, r - 0.62 - far), both(-1.0 - p.y, p.y - 11.3));
            for y in [0.0, LOFT] {
                let hole = both(both(p.x.abs() - 0.85, (p.y - y - 1.1).abs() - 1.3), p.z + 1.0);
                wall = both(wall, -hole);
            }
            for (b, y) in [(0.3f32, 2.4f32), (2.7, 3.6), (0.0, 8.6), (PI, 8.6), (1.57, 5.2)] {
                let d = vec2(b.cos(), b.sin());
                let (u, v) = (vec2(p.x, p.z).dot(d), vec2(p.x, p.z).dot(d.perp()));
                wall = both(wall, -both(both(v.abs() - 0.45, (p.y - y).abs() - 0.65), 1.0 - u));
            }
            let bare = worn(p, 0.6, 31);
            let mut o = (if p.y < 0.8 + bare || bare > 0.62 { mat::ASHLAR } else { mat::PLASTER_C }, wall);
            let ring = |y: f32, h: f32| both(both(far - r - 0.18, r - 0.4 - far), (p.y - y).abs() - h);
            o = add(o, mat::CONCRETE, ring(11.1, 0.22));
            // la scala
            let t = (a - DOOR - (TAU - TURN) * 0.5).rem_euclid(TAU);
            let inner = r - 0.5;
            let lane = both(far - inner, inner - 1.25 - far);
            if t < TURN {
                let y = LOFT * t / TURN;
                o = add(o, mat::BEAM, both(lane, (p.y - y + 0.22).abs() - 0.22));
            }
            // il palco delle macine, appeso a un palo che va dalla terra alla cuffia
            let deck = if t < TURN { far - inner + 1.15 } else { far - inner };
            o = add(o, mat::BEAM, both(deck, (p.y - LOFT + 0.18).abs() - 0.18));
            for k in 0..3 {
                let d = Vec2::from_angle(DOOR + k as f32 * TAU / 3.0);
                let (u, v) = (vec2(p.x, p.z).dot(d), vec2(p.x, p.z).dot(d.perp()));
                o = add(o, mat::BEAM, both(both(v.abs() - 0.16, -u), both(deck, (p.y - LOFT + 0.5 + 0.5 * (1.0 - u)).abs() - 0.3)));
            }
            o = add(o, mat::BEAM, both(far - 0.34, both(-1.0 - p.y, p.y - 13.6)));
            for (y, w) in [(LOFT + 0.25, 1.15), (LOFT + 0.75, 1.05), (0.3, 1.3)] {
                o = add(o, mat::CONCRETE, disc(p, vec3(0.0, y, 0.0), Vec3::Y, w, 0.24, 0.05));
            }
            // il ballatoio gira dietro e ai lati: davanti ci passano le pale
            let back = p.z - 1.4;
            let walk = both(both(far - r - 1.35, r - 0.3 - far), back);
            o = add(o, mat::BEAM, both(walk, (p.y - LOFT + 0.16).abs() - 0.16));
            let spoke = ((a * 14.0 / TAU).fract().abs() - 0.5).abs() * TAU / 14.0 * far;
            let post = both(both((far - r - 1.2).abs() - 0.12, spoke - 0.12), (p.y - LOFT - 0.5).abs() - 0.6);
            o = add(o, mat::BEAM, both(post, back));
            o = add(o, mat::BEAM, both(both((far - r - 1.2).abs() - 0.11, (p.y - LOFT - 1.05).abs() - 0.11), back));
            let strut = both(both(spoke - 0.13, ((far - r) - (p.y - LOFT + 1.5) * 0.9).abs() - 0.16), (p.y - LOFT + 0.8).abs() - 0.8);
            o = add(o, mat::BEAM, both(strut, back));
            // il cannocchiale, sul parapetto di dietro
            let glass = vec3(1.5, LOFT, -4.5);
            o = add(o, mat::IRON, cap(p, glass, glass + Vec3::Y * 1.35, 0.13, 0.13));
            o = add(o, mat::BRASS, cap(p, glass + vec3(-0.1, 1.35, 0.55), glass + vec3(0.25, 1.75, -0.95), 0.16, 0.24));
            // la cuffia di scandole
            let slope = 3.75 * (1.0 - (p.y - 11.2) / 3.9);
            let shingle = 0.10 * ((p.y * 2.0).fract() - 0.5);
            let cone = both(far - slope + shingle, 11.2 - p.y) * 0.75;
            o = add(o, mat::BEAM, both(cone, -(cone + 0.42)));
            // l'albero e le quattro pale; una si è spezzata
            // di ferro: porta a sbalzo tutte le pale
            o = add(o, mat::IRON, cap(p, vec3(0.0, 12.2, -0.4), vec3(0.0, 12.2, 5.2), 0.30, 0.30));
            o = add(o, mat::IRON, disc(p, vec3(0.0, 12.2, 5.1), Vec3::Z, 0.62, 0.34, 0.06));
            let (z, q) = (p.z - 5.1, vec2(p.x, p.y - 12.2));
            if z.abs() < 0.6 {
                for k in 0..4 {
                    let d = Vec2::from_angle(0.38 + k as f32 * PI * 0.5);
                    let (u, v) = (q.dot(d), q.dot(d.perp()));
                    let tip = if k == 1 { 3.4 + 0.5 * lump(q * 3.0, 9) } else { 6.5 };
                    let span = both(u - tip, -u);
                    o = add(o, mat::BEAM, both(span, v.abs().max(z.abs()) - 0.24));
                    let frame = both(both(u - tip + 0.1, 1.5 - u), both(v - 1.75, -v));
                    let bars = ((u - 1.5).rem_euclid(0.98) - 0.49).abs().min((v - 1.62).abs()) - 0.19;
                    o = add(o, mat::BEAM, both(both(frame, bars), z.abs() - 0.21));
                    let torn = lump(vec2(u * 0.9 + k as f32 * 7.0, v * 1.3), 33);
                    if k != 1 && torn < 0.62 {
                        o = add(o, mat::PLASTER_C, both(both(frame, 0.55 - 6.0 * (0.62 - torn)), (z - 0.1).abs() - 0.11));
                    }
                }
            }
            o
        })
    })
}

/// Un silo di lamiera ondulata. Quello di mezzo è scoppiato e il grano è uscito.
fn silo(seed: u32) -> Grid {
    kept("silo", seed, || {
        let burst = seed == 1;
        carve(vec3(-2.9, -0.4, -2.9), vec3(2.9, 11.8, if burst { 5.6 } else { 2.9 }), 0.16, |p| {
            let far = vec2(p.x, p.z).length();
            let a = p.z.atan2(p.x);
            let rib = 0.05 * (p.y * TAU / 0.64).cos();
            let mut wall = both(both(far - 2.45 - rib, 2.22 - far), both(0.2 - p.y, p.y - 10.0));
            if burst {
                let rag = 0.7 * (lump(vec2(p.x, p.y) * 1.8, 41) - 0.5);
                wall = both(wall, -(ell(p, vec3(0.2, 2.0, 2.5), vec3(1.5, 2.6, 1.6)) + rag));
            }
            let rust = worn(p, 0.55, 43 + seed);
            let skin = if (6.6..7.7).contains(&p.y) && rust < 0.62 { mat::PAINT } else { mat::IRON };
            let mut o = (skin, wall);
            o = add(o, mat::CONCRETE, disc(p, vec3(0.0, 0.05, 0.0), Vec3::Y, 2.75, 0.45, 0.05));
            // ritti, tetto a cono e boccaporto
            let k = ((a * 8.0 / TAU).round()) * TAU / 8.0;
            let post = vec3(k.cos() * 2.55, p.y, k.sin() * 2.55);
            if !burst || k.sin() < 0.6 {
                o = add(o, mat::IRON, both(p.distance(post) - 0.16, both(0.1 - p.y, p.y - 10.1)));
            }
            let cone = both(far - 2.65 * (1.0 - (p.y - 9.9) / 1.75), 9.9 - p.y) * 0.6;
            o = add(o, mat::IRON, both(cone, -(cone + 0.24)));
            o = add(o, mat::IRON, disc(p, vec3(0.0, 11.4, 0.0), Vec3::Y, 0.5, 0.26, 0.04));
            // la scaletta
            for x in [-0.28f32, 0.28] {
                o = add(o, mat::IRON, cap(p, vec3(x, 0.2, -2.72), vec3(x, 10.0, -2.72), 0.09, 0.09));
            }
            o = add(o, mat::IRON, both(cap(p, vec3(-0.28, (p.y / 0.5).round() * 0.5, -2.70), vec3(0.28, (p.y / 0.5).round() * 0.5, -2.70), 0.09, 0.09), both(0.4 - p.y, p.y - 9.8)));
            let full = if burst { 4.6 - 1.05 * (p.z + 1.6).max(0.0).powf(0.92) } else { 7.5 };
            let full = full + 0.25 * (lump(vec2(p.x, p.z) * 1.4, 45) - 0.5);
            let side = if p.z < 2.0 || !burst { far - 2.3 } else { p.x.abs() - 1.5 - 0.42 * (p.z - 2.0) };
            if o.1 > 0.0 {
                o = add(o, mat::HAY, both(both(side, (p.y - full) * 0.7), 0.3 - p.y - if p.z > 2.5 { 0.4 } else { 0.0 }));
            }
            o
        })
    })
}

/// La torre che porta su il grano, coi tubi che scendono nei tre silos.
fn elevator() -> Grid {
    kept("elevatore", 0, || {
        carve(vec3(-6.0, -0.4, -1.3), vec3(6.0, 15.4, 5.6), 0.20, |p| {
            let q = vec3(p.x.abs(), p.y, p.z.abs());
            let mut o = (mat::PAINT, both(both((q.x - 0.95).abs() - 0.22, (q.z - 0.95).abs() - 0.22), p.y - 14.2));
            let n = (p.y / 2.0).floor().clamp(0.0, 6.0) * 2.0;
            for (u, v) in [(p.x, q.z), (p.z, q.x)] {
                let s = vec3(u, p.y, v);
                o = add(o, mat::PAINT, bx(s, vec3(0.0, n, 0.95), vec3(1.0, 0.12, 0.12), 0.0));
                o = add(o, mat::PAINT, cap(s, vec3(-0.95, n, 0.95), vec3(0.95, n + 2.0, 0.95), 0.12, 0.12));
            }
            o = add(o, mat::PAINT, both(both(q.x.max(q.z) - 0.42, 0.24 - q.x.max(q.z)), both(-0.3 - p.y, p.y - 14.0)));
            let head = bx(p, vec3(0.0, 14.4, 0.0), vec3(1.15, 0.75, 1.15), 0.08);
            o = add(o, mat::PAINT, both(head, -(head + 0.26)));
            for x in [-5.4f32, 0.0, 5.4] {
                o = add(o, mat::PAINT, cap(p, vec3(x * 0.12, 13.9, 0.8), vec3(x, 11.9, 5.0), 0.26, 0.26));
                // l'ultimo tratto si appoggia sul boccaporto
                o = add(o, mat::PAINT, cap(p, vec3(x, 11.9, 5.0), vec3(x, 11.7, 5.0), 0.30, 0.30));
            }
            add(o, mat::CONCRETE, bx(p, vec3(0.0, -0.1, 0.0), vec3(1.3, 0.3, 1.3), 0.0))
        })
    })
}

/// Carretto a due ruote, con le stanghe a terra.
fn cart() -> Grid {
    kept("carretto", 0, || {
        carve(vec3(-1.4, 0.0, -1.7), vec3(1.4, 2.2, 3.6), 0.10, |p| {
            let x = p.x.abs();
            let tilt = p - vec3(0.0, 0.95 - 0.21 * p.z, 0.0);
            let mut o = (mat::WOOD_Z, bx(tilt, vec3(0.0, 0.0, 0.0), vec3(0.95, 0.09, 1.5), 0.01));
            let plank = groove(tilt.y.rem_euclid(0.3) - 0.15, 0.04, 0.03);
            o = add(o, mat::WOOD_Z, bx(vec3(x, tilt.y, p.z), vec3(0.93, 0.36, 0.0), vec3(0.07, 0.36, 1.5), 0.01) + plank);
            o = add(o, mat::WOOD_X, bx(tilt, vec3(0.0, 0.30, -1.45), vec3(0.95, 0.30, 0.07), 0.01));
            o = add(o, mat::WOOD_Z, cap(vec3(x, p.y, p.z), vec3(0.62, 0.72, 1.0), vec3(0.62, 0.08, 3.4), 0.09, 0.07));
            // ruote a raggi
            let w = vec3(x - 1.16, p.y - 0.78, p.z + 0.1);
            let far = vec2(w.y, w.z).length();
            let ray = (w.y.atan2(w.z) * 8.0 / TAU).rem_euclid(1.0) - 0.5;
            let spokes = both(ray.abs() * TAU / 8.0 * far - 0.08, far - 0.72);
            o = add(o, mat::WOOD, both(spokes.min(far - 0.18), w.x.abs() - 0.07));
            o = add(o, mat::IRON, hoop(vec3(x, p.y, p.z), vec3(1.16, 0.78, -0.1), Vec3::X, 0.70, 0.10));
            o = add(o, mat::IRON, cap(p, vec3(-1.2, 0.78, -0.1), vec3(1.2, 0.78, -0.1), 0.13, 0.13));
            o = add(o, mat::WOOD, bx(vec3(x, p.y, p.z), vec3(0.7, 0.88, -0.1), vec3(0.12, 0.16, 0.2), 0.0));
            let load = 0.55 * lump(vec2(p.x, p.z) * 1.8, 47) + 0.35 - 0.3 * x.powi(2);
            if o.1 > 0.0 {
                o = add(o, mat::HAY, both(both(x - 0.85, (p.z + 0.2).abs() - 1.2), both(tilt.y - load, -tilt.y)));
            }
            o
        })
    })
}

/// Mietitrebbia ferma dove l'hanno lasciata, col fianco strappato.
fn harvester() -> Grid {
    kept("mietitrebbia", 0, || {
        carve(vec3(-3.6, 0.0, -4.4), vec3(4.6, 5.2, 5.2), 0.12, |p| {
            let x = p.x.abs();
            let q = vec3(x, p.y, p.z);
            // la cassa: più bassa dietro
            let hull = bx(p, vec3(0.0, 2.35, -1.0), vec3(1.45, 1.05, 2.9), 0.15);
            let hull = both(hull, (p.y - 3.4 - 0.35 * (p.z + 1.6).min(0.0)) * 0.9);
            let panel = groove((p.z + 0.1).rem_euclid(1.45) - 0.72, 0.05, 0.05) + groove(p.y - 2.0, 0.05, 0.05);
            let rip = ell(p, vec3(1.5, 2.5, -1.6), vec3(0.9, 0.75, 1.25)) + 0.35 * (lump(vec2(p.z, p.y) * 2.2, 51) - 0.5);
            let shell = both(both(hull + panel, -(hull + 0.26)), -rip);
            let rust = worn(p, 0.7, 52);
            let mut o = (if rust > 0.60 || hull < -0.13 { mat::IRON } else { mat::PAINT }, shell);
            // quello che c'è dentro: battitore e telaio
            o = add(o, mat::IRON, bx(q, vec3(0.9, 1.45, -1.0), vec3(0.13, 0.16, 2.8), 0.02));
            o = add(o, mat::IRON, disc(p, vec3(0.0, 2.3, -1.5), Vec3::X, 0.62 + 0.06 * (p.y.atan2(p.z) * 9.0).cos(), 1.3, 0.04));
            // cabina: montanti, vetri, tetto
            let c = p - vec3(0.0, 4.05, 1.15);
            let cab = bx(c, Vec3::ZERO, vec3(0.95, 0.72, 0.8), 0.06);
            let bars = both(cab, -(((c.x.abs() - 0.85).max(-(c.x.abs() - 0.85))).max((c.z.abs() - 0.7).abs()) - 0.12)).max(((c.x.abs() - 0.85).abs()).max((c.z.abs() - 0.7).abs()) - 0.12);
            o = add(o, mat::PAINT, bars);
            o = add(o, mat::PAINT, bx(c, vec3(0.0, 0.76, 0.05), vec3(1.08, 0.12, 0.98), 0.04));
            o = add(o, mat::IRON, bx(c, vec3(0.0, -0.68, 0.0), vec3(0.95, 0.12, 0.8), 0.02));
            let broken = lump(vec2(c.x + 3.0, c.y) * 2.4, 53) > 0.55 && c.z > 0.0;
            if !broken && o.1 > 0.0 {
                o = add(o, mat::GLASS, both(cab, -(cab + 0.13)));
            }
            o = add(o, mat::LEATHER, bx(c, vec3(0.0, -0.2, -0.2), vec3(0.32, 0.36, 0.30), 0.06));
            // ruote: grandi davanti, piccole dietro
            for (z, r, w) in [(1.0f32, 1.05f32, 0.42f32), (-3.0, 0.62, 0.26)] {
                let a = (p.y - r).atan2(p.z - z);
                let tread = groove((a * r / 0.34).rem_euclid(1.0) - 0.5, 0.18, 0.07);
                let at = vec3(1.78, r, z);
                let tire = disc(q, at, Vec3::X, r, w, 0.10) + tread;
                o = add(o, mat::DARK, both(tire, r * 0.52 - vec2(p.y - r, p.z - z).length()));
                o = add(o, mat::PAINT, disc(q, at, Vec3::X, r * 0.56, w * 0.6, 0.05));
                o = add(o, mat::IRON, cap(q, vec3(0.7, r, z), at, 0.16, 0.16));
                if r < 1.0 {
                    o = add(o, mat::IRON, cap(q, vec3(0.7, r, z), vec3(0.7, 1.5, z), 0.16, 0.16));
                }
            }
            // il canale e la testata, con l'aspo
            o = add(o, mat::PAINT, both(bx(vec3(p.x, p.y - 1.55 + 0.42 * (p.z - 1.6), p.z), vec3(0.0, 0.0, 2.3), vec3(0.62, 0.36, 1.1), 0.05), 0.05 - p.y));
            o = add(o, mat::PAINT, bx(p, vec3(0.0, 0.85, 3.05), vec3(3.2, 0.72, 0.13), 0.03));
            o = add(o, mat::IRON, bx(p, vec3(0.0, 0.16, 3.7), vec3(3.2, 0.13, 0.75), 0.02));
            o = add(o, mat::PAINT, both(bx(q, vec3(3.2, 0.8, 3.7), vec3(0.12, 0.76, 0.9), 0.03), p.y - 1.9 + 0.5 * (p.z - 3.0)));
            let tooth = ((p.x * 2.6).fract().abs() - 0.5).abs() * 0.38;
            o = add(o, mat::IRON, both(tooth - 0.02 - 0.12 * (4.9 - p.z).max(0.0), both(bx(p, vec3(0.0, 0.16, 4.6), vec3(3.2, 0.10, 0.4), 0.0), 0.0)));
            let s = p - vec3(0.0, 1.35, 4.0);
            let far = vec2(s.y, s.z).length();
            let k = ((s.y.atan2(s.z) * 6.0 / TAU).round()) * TAU / 6.0;
            let bar = vec2(s.y - k.sin() * 0.85, s.z - k.cos() * 0.85).length();
            o = add(o, mat::PAINT, both(bar - 0.10, x - 3.0));
            let ray = both((s.y * k.cos() - s.z * k.sin()).abs() - 0.08, far - 0.9);
            let web = ((x - 1.5).abs() - 1.45).abs();
            o = add(o, mat::IRON, both(ray, web - 0.08));
            o = add(o, mat::IRON, both(far - 0.12, x - 3.2));
            // il tubo di scarico, girato in fuori
            o = add(o, mat::PAINT, tube(p, vec3(-1.0, 3.2, -1.6), vec3(-1.0, 4.4, -1.7), vec3(-3.3, 4.5, -3.2), 0.26, 0.24).0);
            o = add(o, mat::IRON, cap(p, vec3(0.9, 3.2, -0.6), vec3(0.9, 4.5, -0.6), 0.12, 0.12));
            o
        })
    })
}

// ------------------------------------------------------------------------- borgo

/// Una fila di sei tombe, ognuna col suo bordo di pietra: croci, stele, lapidi storte.
fn graves(seed: u32) -> Grid {
    kept("tombe", seed, || {
        carve(vec3(-5.6, -0.4, -0.6), vec3(5.6, 2.3, 2.2), 0.10, |p| {
            let k = (p.x / 1.8 + 2.5).round().clamp(0.0, 5.0);
            let h = |s| luck(k as i32, seed * 13 + s);
            let c = p - vec3((k - 2.5) * 1.8, 0.0, 0.0);
            // qualcuna è sprofondata o pende
            let lean = 0.22 * (h(1) - 0.5) * (h(2) > 0.45) as i32 as f32;
            let q = vec3(c.x - lean * c.y, c.y, c.z - 0.12 * (h(3) - 0.5) * c.y);
            let tall = 1.05 + 0.5 * h(4);
            let chip = 0.09 * (lump(vec2(c.x + k * 5.0, c.y) * 5.0, 61) - 0.35).max(0.0);
            let stone = match (h(5) * 4.0) as u32 {
                0 => {
                    let arm = bx(q, vec3(0.0, tall * 0.92, 0.0), vec3(0.42, 0.13, 0.13), 0.02);
                    bx(q, vec3(0.0, tall * 0.6, 0.0), vec3(0.14, tall * 0.62, 0.13), 0.02).min(arm).min(bx(q, vec3(0.0, 0.1, 0.0), vec3(0.42, 0.22, 0.26), 0.03))
                }
                1 => both(bx(q, vec3(0.0, tall * 0.4, 0.0), vec3(0.45, tall * 0.62, 0.14), 0.02), vec2(q.x, (q.y - tall + 0.45).max(0.0)).length() - 0.47),
                // spezzata: metà è a terra
                2 => both(bx(q, vec3(0.0, 0.3, 0.0), vec3(0.45, 0.6, 0.14), 0.02), q.y - 0.55 - 0.7 * q.x).min(bx(c, vec3(0.1, 0.12, 1.1), vec3(0.42, 0.12, 0.36), 0.03)),
                _ => {
                    let slim = 0.30 * (1.0 - (q.y / (tall * 1.35)).clamp(0.0, 1.0) * 0.45);
                    both(q.x.abs().max(q.z.abs()) - slim, both(q.y - tall * 1.35, -0.4 - q.y)).min(bx(q, vec3(0.0, 0.1, 0.0), vec3(0.42, 0.25, 0.42), 0.03))
                }
            };
            let old = worn(p, 1.1, 62 + seed);
            let mut o = (if old > 0.62 { mat::STONE } else { mat::CONCRETE }, both(stone + chip, -0.4 - p.y));
            // il bordo attorno alla fossa; una su cinque è aperta dall'interno
            let edge = vec2(c.x.abs() - 0.62, (c.z - 1.1).abs() - 0.92);
            let rim = both(edge.max_element(), -(edge.max_element() + 0.16));
            o = add(o, mat::STONE, both(rim, both(p.y - 0.14, -0.4 - p.y)));
            // un cordolo sepolto le tiene insieme
            o = add(o, mat::STONE, bx(p, vec3(0.0, -0.3, 0.1), vec3(5.2, 0.12, 0.2), 0.0));
            if h(6) > 0.72 {
                o = add(o, mat::CONCRETE, bx(c, vec3(0.0, 0.10, 1.1), vec3(0.62, 0.13, 0.9), 0.02));
            }
            o
        })
    })
}

/// La tomba di famiglia: tre gradini, quattro colonne, timpano, e una cella in cui si entra.
fn tomb() -> Grid {
    kept("sepolcro", 0, || {
        carve(vec3(-3.4, -0.32, -3.2), vec3(3.4, 7.8, 4.4), 0.16, |p| {
            let x = p.x.abs();
            let mut o = (mat::CONCRETE, f32::MAX);
            for k in 0..3 {
                let w = 0.42 * k as f32;
                let s = bx(p, vec3(0.0, -0.15 + 0.12 * k as f32, 0.55), vec3(3.3 - w * 0.4, 0.27 + 0.12 * k as f32, 3.75 - w), 0.02);
                o = add(o, mat::CONCRETE, s);
            }
            let old = worn(p, 0.7, 65);
            let stone = if old > 0.60 { mat::STONE } else { mat::PLASTER_C };
            let cell = bx(p, vec3(0.0, 2.4, -0.9), vec3(2.6, 2.2, 2.0), 0.0);
            let hole = bx(p, vec3(0.0, 2.35, -0.9), vec3(2.05, 2.0, 1.45), 0.0);
            let door = bx(p, vec3(0.0, 1.75, 1.2), vec3(0.85, 1.4, 1.0), 0.0);
            o = add(o, stone, both(both(cell, -hole), -door));
            for c in [0.85f32, 2.25] {
                let far = vec2(x - c, p.z - 2.9).length();
                let flute = 0.04 * ((p.z - 2.9).atan2(x - c) * 8.0).cos();
                o = add(o, mat::CONCRETE, both(far - 0.30 + flute, (p.y - 2.4).abs() - 2.1));
                o = add(o, mat::CONCRETE, bx(vec3(x, p.y, p.z), vec3(c, 4.4, 2.9), vec3(0.42, 0.18, 0.42), 0.02).min(bx(vec3(x, p.y, p.z), vec3(c, 0.55, 2.9), vec3(0.42, 0.16, 0.42), 0.02)));
            }
            o = add(o, mat::CONCRETE, bx(p, vec3(0.0, 4.85, 0.3), vec3(3.0, 0.32, 3.2), 0.02));
            // il timpano
            let gable = both(both(p.y - 6.7 + 0.52 * x, 5.0 - p.y), both(p.z - 3.5, -2.9 - p.z));
            let eye = vec2(p.x, p.y - 5.75).length();
            let face = both(both(p.y - 6.35 + 0.52 * x, 5.35 - p.y), 3.2 - p.z);
            o = add(o, stone, both(gable, -face));
            if p.z > 3.0 {
                o = add(o, mat::BRASS, both(both((eye - 0.34).abs() - 0.10, (p.z - 3.2).abs() - 0.16), 0.0));
            }
            o = add(o, mat::IRON, bx(p, vec3(0.0, 7.1, 3.1), vec3(0.11, 0.62, 0.11), 0.0).min(bx(p, vec3(0.0, 7.2, 3.1), vec3(0.36, 0.11, 0.11), 0.0)));
            // il sarcofago, col coperchio spostato
            o = add(o, mat::CONCRETE, both(bx(p, vec3(0.0, 0.85, -1.4), vec3(1.2, 0.55, 0.55), 0.03), -bx(p, vec3(0.0, 1.2, -1.4), vec3(1.0, 0.5, 0.36), 0.0)));
            let l = p - vec3(0.35, 1.45, -1.2);
            o = add(o, mat::CONCRETE, bx(vec3(l.x - 0.25 * l.z, l.y, l.z + 0.25 * l.x), Vec3::ZERO, vec3(1.25, 0.11, 0.55), 0.02));
            o
        })
    })
}

/// Una campata di cancellata. Nella seconda versione le sbarre sono state piegate da qualcosa che usciva.
fn fence(seed: u32) -> Grid {
    kept("cancellata", seed, || {
        carve(vec3(-3.0, -0.4, -0.6), vec3(3.0, 2.5, 1.0), 0.10, |p| {
            let old = worn(p, 1.2, 67);
            let base = bx(p, vec3(0.0, 0.1, 0.0), vec3(2.95, 0.42 + 0.06 * old, 0.20), 0.03);
            let mut o = (if old > 0.58 { mat::STONE } else { mat::CONCRETE }, base);
            o = add(o, mat::CONCRETE, bx(p, vec3(-2.72, 0.95, 0.0), vec3(0.24, 1.25, 0.26), 0.02).min(bx(p, vec3(-2.72, 2.26, 0.0), vec3(0.30, 0.10, 0.32), 0.02)));
            let push = if seed == 1 { 0.75 * (-(p.x - 0.4).powi(2) * 0.9).exp() * (p.y - 0.4).max(0.0) / 1.6 } else { 0.0 };
            let z = p.z - push;
            let k = (p.x / 0.34).round() * 0.34;
            let gone = seed == 1 && (k - 0.4).abs() < 0.4;
            let tall = if gone { 0.95 } else { 2.05 };
            let bar = both(vec2(p.x - k, z).length() - 0.065 * if p.y > tall - 0.2 { ((tall + 0.12 - p.y) / 0.2).clamp(0.3, 1.4) } else { 1.0 }, both(p.y - tall - 0.1, 0.3 - p.y));
            o = add(o, mat::IRON, both(bar, p.x.abs() - 2.85));
            for y in [0.85f32, 1.7] {
                let rail = bx(vec3(p.x, p.y, z), vec3(0.0, y, 0.0), vec3(2.9, 0.07, 0.07), 0.0);
                o = add(o, mat::IRON, if seed == 1 && y > 1.0 { both(rail, 0.42 - (p.x - 0.4).abs()) } else { rail });
            }
            o
        })
    })
}

/// L'ingresso del cimitero: due pilastri e un arco di ferro.
fn gate() -> Grid {
    kept("ingresso", 0, || {
        carve(vec3(-2.6, -0.4, -0.7), vec3(2.6, 5.6, 0.7), 0.10, |p| {
            let x = p.x.abs();
            let q = vec3(x, p.y, p.z);
            let old = worn(p, 1.0, 69);
            let mut o = (if old > 0.6 { mat::STONE } else { mat::PLASTER_C }, bx(q, vec3(2.0, 1.4, 0.0), vec3(0.42, 1.8, 0.42), 0.02));
            o = add(o, mat::CONCRETE, bx(q, vec3(2.0, 3.25, 0.0), vec3(0.55, 0.14, 0.55), 0.03));
            o = add(o, mat::CONCRETE, ell(q, vec3(2.0, 3.65, 0.0), vec3(0.30, 0.34, 0.30)));
            let ring = vec2(p.x, p.y - 2.9).length();
            for r in [2.05f32, 1.65] {
                o = add(o, mat::IRON, both(vec2(ring - r, p.z).length() - 0.10, 2.8 - p.y));
            }
            let k = ((p.y - 2.9).atan2(p.x) * 5.0).round() / 5.0;
            let d = vec2(k.cos(), k.sin());
            o = add(o, mat::IRON, both(both((vec2(p.x, p.y - 2.9).perp_dot(d)).abs().max(p.z.abs()) - 0.08, (ring - 1.85).abs() - 0.2), 2.95 - p.y));
            o = add(o, mat::IRON, bx(p, vec3(0.0, 5.2, 0.0), vec3(0.08, 0.36, 0.08), 0.0).min(bx(p, vec3(0.0, 5.28, 0.0), vec3(0.24, 0.08, 0.08), 0.0)));
            o
        })
    })
}

/// Il mercato coperto: archi su pilastri di pietra tutt'attorno, e un tetto grande su capriate.
fn market() -> Grid {
    kept("mercato", 0, || {
        let (hx, hz) = (8.2, 4.9);
        carve(vec3(-9.4, -1.0, -6.2), vec3(9.4, 9.8, 6.2), 0.20, |p| {
            let slope = 9.0 - 0.62 * p.z.abs();
            let outer = both(p.x.abs() - hx - 0.4, p.z.abs() - hz - 0.4);
            let inner = both(p.x.abs() - hx + 0.5, p.z.abs() - hz + 0.5);
            let mut wall = both(both(outer, -inner), both(-1.0 - p.y, (p.y - slope) * 0.85));
            // tre luci sui lati lunghi, due sui corti
            let bay = |u: f32, half: f32, n: f32| {
                let w = 2.0 * half / n;
                let c = ((u + half) / w - 0.5).round().clamp(0.0, n - 1.0);
                (u - (c + 0.5) * w + half, w * 0.5 - 0.62)
            };
            for (u, v, half, n) in [(p.x, p.z.abs() - hz, hx, 3.0), (p.z, p.x.abs() - hx, hz, 2.0)] {
                let (c, r) = bay(u, half, n);
                let arch = both(c.abs() - r, p.y - 2.6).min(vec2(c, (p.y - 2.6) * r / 1.7).length() - r);
                wall = both(wall, -both(both(arch, -1.2 - p.y + 1.05), v.abs() - 0.9));
            }
            let old = worn(p, 0.6, 71);
            let mut o = (if p.y < 3.5 + 0.4 * old || old > 0.62 { mat::ASHLAR } else { mat::PLASTER }, wall);
            o = add(o, mat::CONCRETE, both(both(outer - 0.14, -inner), (p.y - 2.62).abs() - 0.14).max(wall - 0.2));
            o = add(o, mat::CONCRETE, both(both(outer - 0.2, -inner), (p.y - 5.2).abs() - 0.18));
            // capriate: catena, ritto, saette
            let k = (p.x / 2.73).round().clamp(-2.0, 2.0) * 2.73;
            let at = (p.x - k).abs() - 0.18;
            o = add(o, mat::BEAM, both(at, both((p.y - 5.7).abs() - 0.22, p.z.abs() - hz)));
            o = add(o, mat::BEAM, both(at, both(p.z.abs() - 0.18, both(5.6 - p.y, p.y - slope))));
            o = add(o, mat::BEAM, both(at, both((p.y - 5.8 - 0.75 * p.z.abs()).abs() - 0.2, both(p.z.abs() - 2.4, p.y - slope))));
            let over = both(p.x.abs() - hx - 0.9, p.z.abs() - hz - 1.0);
            let tile = 0.05 * (p.x * TAU / 0.45).cos();
            // un pezzo di tetto è venuto giù
            let gap = vec2(p.x - 5.0, p.z - 2.6).length() - 1.7 + 1.2 * (lump(vec2(p.x, p.z) * 1.3, 73) - 0.5);
            o = add(o, mat::TILE, both(both(((p.y - slope) * 0.85 - 0.18 - tile).abs() - 0.18, over), -gap));
            if o.1 > 0.0 {
                let raft = both(((p.z.abs() + 0.3) % 1.2 - 0.6).abs() - 0.13, ((p.y - slope) * 0.85 + 0.10).abs() - 0.15);
                o = add(o, mat::BEAM, both(raft, over + 0.2));
            }
            o
        })
    })
}

/// Tre arcate di acquedotto: intere, consumate, e l'ultima spezzata a mezz'aria.
fn arches(seed: u32) -> Grid {
    kept("arcate", seed, || {
        let broken = seed == 2;
        carve(vec3(-9.2, -1.0, -1.6), vec3(9.2, 13.4, 1.6), 0.25, |p| {
            let c = p.x - ((p.x / 6.0).round().clamp(-1.0, 1.0)) * 6.0;
            let taper = 1.35 - 0.03 * p.y;
            let body = both(both(p.x.abs() - 9.0, p.z.abs() - taper), both(-1.0 - p.y, p.y - 12.4));
            let hole = both(c.abs() - 2.05, both(p.y - 8.0, -1.0 - p.y)).min(both(vec2(c, p.y - 8.0).length() - 2.05, 7.9 - p.y));
            let run = both(p.z.abs() - 0.62, 11.6 - p.y);
            let mut d = both(both(body, -hole), -run);
            // il tempo ha mangiato gli spigoli e la cresta
            d += 0.22 * (worn(p, 0.7, 74 + seed) - 0.45).max(0.0);
            if seed > 0 {
                d = both(d, p.y - 12.6 + 2.2 * (lump(vec2(p.x * 0.45, 3.0), 75 + seed) - 0.35).max(0.0));
            }
            if broken {
                let rag = 1.4 * (lump(vec2(p.x, p.y) * 0.9, 77) - 0.5) + 0.5 * (lump(vec2(p.x, p.y) * 2.4, 78) - 0.5);
                d = both(d, (p.x - 1.2 - 0.32 * (9.0 - p.y)) * 0.9 + rag);
            }
            let voussoir = (vec2(c, p.y - 8.0).length() - 2.4).abs() < 0.42 && p.y > 7.8;
            let mut o = (mat::ASHLAR, d);
            // imposte
            let sill = both(both((p.y - 7.7).abs() - 0.24, p.z.abs() - taper - 0.2), both(c.abs() - 3.0, 1.85 - c.abs()));
            let sill = if broken { both(sill, d - 0.4) } else { both(sill, p.x.abs() - 9.0) };
            o = add(o, mat::CONCRETE, sill);
            o
        })
    })
}
/// Un pezzo di arcata caduto, mezzo interrato.
fn block(seed: u32) -> Grid {
    kept("concio", seed, || {
        carve(vec3(-2.3, -0.6, -1.7), vec3(2.3, 2.5, 1.7), 0.16, |p| {
            let tilt = [0.22f32, -0.3][seed as usize % 2];
            let q = vec3(p.x * tilt.cos() + p.y * tilt.sin(), p.y * tilt.cos() - p.x * tilt.sin(), p.z);
            let d = bx(q, vec3(0.0, 0.5, 0.0), vec3(1.9, 1.15, 1.2), 0.1);
            // la rottura mangia dall'alto: nessuna pietra resta per aria
            let top = 1.62 - 1.7 * (lump(vec2(q.x, q.z) * 0.8, 81 + seed) - 0.35).max(0.0);
            (if worn(p, 0.8, 83) > 0.55 { mat::CONCRETE } else { mat::STONE }, both(both(d, q.y - top), -0.6 - p.y))
        })
    })
}

// ------------------------------------------------------------------------ foresta

/// La segheria: una tettoia lunga, il banco con la lama, un tronco a metà del taglio.
fn sawmill() -> Grid {
    kept("segheria", 0, || {
        carve(vec3(-9.0, -0.8, -4.9), vec3(9.0, 7.0, 4.9), 0.16, |p| {
            let q = vec3(p.x.abs(), p.y, p.z);
            let roof = 6.0 - 0.24 * (p.z + 3.8);
            // ritti e travi; la tettoia pende verso dietro
            let roof = roof.min(6.0 + 0.45 * (p.z + 3.8));
            let px = ((p.x + 7.2) / 4.8).round().clamp(0.0, 3.0) * 4.8 - 7.2;
            let pz = if p.z > 0.0 { 3.7 } else { -3.7 };
            let mut o = (mat::BEAM, both(both((p.x - px).abs() - 0.20, (p.z - pz).abs() - 0.20), both(-0.8 - p.y, p.y - roof)));
            o = add(o, mat::BEAM, both(both((p.x - px).abs() - 0.18, (p.y - roof + 0.3).abs() - 0.22), p.z.abs() - 4.3));
            o = add(o, mat::BEAM, both(both((p.z.abs() - 3.7).abs() - 0.17, (p.y - roof + 0.25).abs() - 0.2), q.x - 7.9));
            for s in [-1.0f32, 1.0] {
                let b = vec3((p.x - px) * s, p.y, p.z);
                let foot = if pz > 0.0 { 2.65 } else { 4.2 };
                o = add(o, mat::BEAM, both(cap(b, vec3(0.0, foot, pz), vec3(1.4, foot + 1.3, pz), 0.15, 0.15), q.x - 7.6));
            }
            let plank = (p.x / 0.62).floor() as i32;
            let lost = luck(plank, 91) < 0.07 && p.z > -1.0;
            if !lost {
                let lift = 0.09 * luck(plank, 92);
                o = add(o, if luck(plank, 93) < 0.12 { mat::TILE } else { mat::BEAM }, both((p.y - roof - 0.02 - lift).abs() - 0.14, both(q.x - 8.4, p.z.abs() - 4.6)));
            }
            // un tavolato a terra
            let board = groove(p.x.rem_euclid(0.6) - 0.3, 0.05, 0.05);
            o = add(o, mat::BEAM, bx(p, vec3(0.0, -0.2, 0.0), vec3(8.2, 0.26, 4.2), 0.0) + board);
            // mezza parete di assi dietro
            let slat = groove(p.y.rem_euclid(0.5) - 0.25, 0.09, 0.09);
            o = add(o, mat::BEAM, both(both((p.z + 3.9).abs() - 0.13 + slat, (p.x + 2.4).abs() - 4.9), both(-0.3 - p.y, p.y - 2.7 - 0.6 * luck((p.y * 2.0) as i32, 94))));
            // il binario col carrello
            o = add(o, mat::IRON, bx(vec3(p.x, p.y, (p.z - 0.2).abs()), vec3(0.0, 0.62, 0.62), vec3(8.4, 0.10, 0.09), 0.0));
            let tie = (p.x / 1.6).round().clamp(-5.0, 5.0) * 1.6;
            o = add(o, mat::BEAM, bx(p, vec3(tie, 0.12, 0.2), vec3(0.17, 0.42, 0.85), 0.0));
            // il tronco, già aperto fino alla lama
            let lx = both(p.x - 0.35, -6.4 - p.x);
            let c = vec2(p.y - 1.26, p.z - 0.2);
            let bark = c.length() - 0.55 - 0.04 * (c.y.atan2(c.x) * 7.0 + p.x).sin();
            o = add(o, if bark < -0.09 { mat::HAY } else { mat::BEAM }, both(both(bark, lx), -both((p.z - 0.2).abs() - 0.09, both(-1.6 - p.x, 0.9 - p.y))));
            // la lama e la sua macchina
            let s = p - vec3(0.95, 1.15, 0.2);
            let far = vec2(s.x, s.y).length();
            let teeth = 0.10 * (s.y.atan2(s.x) * 24.0 / TAU).rem_euclid(1.0);
            o = add(o, mat::IRON, both(far - 1.05 + teeth, s.z.abs() - 0.085));
            o = add(o, mat::IRON, disc(p, vec3(0.95, 1.15, 0.9), Vec3::Z, 0.2, 0.9, 0.02));
            o = add(o, mat::PAINT, bx(p, vec3(0.95, 0.75, 2.1), vec3(0.75, 0.95, 0.6), 0.06));
            o = add(o, mat::IRON, disc(p, vec3(0.95, 1.15, 1.42), Vec3::Z, 0.55, 0.10, 0.02));
            // segatura
            let heap = 1.15 - 0.42 * vec2(p.x - 2.7, (p.z + 1.2) * 1.2).length().powf(1.15) + 0.15 * lump(vec2(p.x, p.z) * 2.0, 95);
            if o.1 > 0.0 {
                o = add(o, mat::HAY, both((p.y - heap) * 0.8, -0.5 - p.y));
            }
            o
        })
    })
}

/// Catasta di tronchi tenuta da quattro pali.
fn logs(seed: u32) -> Grid {
    kept("catasta", seed, || {
        let half = [3.1f32, 2.5][seed as usize % 2];
        carve(vec3(-half - 0.5, -0.12, -2.5), vec3(half + 0.5, 3.0, 2.5), 0.12, |p| {
            let mut o = (mat::WOOD_X, f32::MAX);
            for row in 0..4 {
                let n = 4 - row;
                for k in 0..n {
                    let z = (k as f32 - (n - 1) as f32 * 0.5) * 0.92;
                    let i = row * 7 + k + seed as i32 * 40;
                    let r = 0.45 + 0.04 * luck(i, 96);
                    let end = half - 0.5 * luck(i, 97);
                    let c = vec2(p.y - 0.34 - 0.74 * row as f32, p.z - z);
                    let bark = c.length() - r - 0.025 * (c.y.atan2(c.x) * 6.0 + p.x * 0.8 + i as f32).sin();
                    let d = both(bark, both(p.x - end, -half + 0.35 * luck(i, 98) - p.x));
                    // in testa si vede il legno chiaro
                    let heart = bark < -0.09 && (p.x > end - 0.14 || p.x < -half + 0.35 * luck(i, 98) + 0.14);
                    o = add(o, if heart { mat::HAY } else { mat::WOOD_X }, d);
                }
            }
            let q = p.abs();
            add(o, mat::WOOD, both(vec2(q.x - half + 0.9, q.z - 1.88).length() - 0.13, p.y - 1.9))
        })
    })
}

/// Assi impilate ad asciugare, coi traversini in mezzo.
fn planks() -> Grid {
    kept("assi", 0, || {
        carve(vec3(-2.3, 0.0, -1.1), vec3(2.3, 2.3, 1.1), 0.10, |p| {
            let k = (p.y / 0.4).floor();
            let y = p.y - k * 0.4;
            let slide = 0.18 * (luck(k as i32, 101) - 0.5);
            let gap = groove((p.z + 0.1).rem_euclid(0.36) - 0.18, 0.05, 0.05);
            let board = both(both((p.x - slide).abs() - 2.05, p.z.abs() - 0.9), (y - 0.29).abs() - 0.105) + gap;
            let bar = both(((p.x + 0.8).rem_euclid(1.6) - 0.8).abs() - 0.10, both(p.z.abs() - 0.95, (y - 0.09).abs() - 0.10));
            let top = p.y - 2.0;
            let mut o = (mat::HAY, both(board, top));
            o = add(o, mat::WOOD_Z, both(bar, top));
            o
        })
    })
}

/// Gru di legno per girare i tronchi.
fn crane() -> Grid {
    kept("gru", 0, || {
        carve(vec3(-3.4, -0.8, -1.6), vec3(6.4, 9.2, 1.6), 0.16, |p| {
            let mut o = (mat::BEAM, both(p.x.abs().max(p.z.abs()) - 0.26, both(-0.8 - p.y, p.y - 8.0)));
            for k in 0..4 {
                let d = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z][k];
                o = add(o, mat::BEAM, cap(p, d * 1.35 - Vec3::Y * 0.2, Vec3::Y * 1.9, 0.17, 0.17));
                o = add(o, mat::BEAM, bx(p, d * 0.75 + Vec3::Y * 0.05, Vec3::splat(0.17) + d.abs() * 0.75, 0.0));
            }
            o = add(o, mat::BEAM, cap(p, vec3(0.0, 4.2, 0.0), vec3(5.6, 8.2, 0.0), 0.24, 0.19));
            o = add(o, mat::BEAM, cap(p, vec3(0.0, 7.4, 0.0), vec3(2.9, 6.4, 0.0), 0.16, 0.16));
            o = add(o, mat::IRON, cap(p, vec3(0.0, 7.9, 0.0), vec3(5.5, 8.4, 0.0), 0.10, 0.10));
            o = add(o, mat::IRON, disc(p, vec3(5.6, 8.1, 0.0), Vec3::Z, 0.38, 0.26, 0.03));
            o = add(o, mat::BEAM, cap(p, vec3(5.6, 8.0, 0.0), vec3(5.6, 4.4, 0.0), 0.12, 0.12));
            // il contrappeso
            o = add(o, mat::BEAM, cap(p, vec3(0.0, 7.5, 0.0), vec3(-2.9, 7.15, 0.0), 0.25, 0.25));
            o = add(o, mat::ASHLAR, bx(p, vec3(-2.7, 6.9, 0.0), vec3(0.50, 0.55, 0.50), 0.06));
            add(o, mat::PAINT, both(hoop(p, vec3(5.6, 4.0, 0.0), Vec3::Z, 0.34, 0.12), p.y - p.x + 1.9))
        })
    })
}

/// Due pietre ritte e una sopra. Le altre versioni: una caduta, una sola, tutta coperta di muschio.
fn trilith(seed: u32) -> Grid {
    kept("trilite", seed, || {
        carve(vec3(-2.7, -0.8, -1.4), vec3(2.7, 6.4, 1.8), 0.16, |p| {
            let rag = 0.42 * (lump(vec2(p.x + p.z, p.y) * 0.9, 111 + seed) - 0.5) + 0.20 * (lump(vec2(p.x - p.z, p.y) * 2.6, 112) - 0.5);
            let post = |x: f32, tall: f32, lean: f32| {
                let q = vec3(p.x - x - lean * p.y, p.y, p.z);
                let thin = 1.0 - 0.05 * p.y.max(0.0);
                bx(q, vec3(0.0, tall * 0.5 - 0.4, 0.0), vec3(0.78 * thin, tall * 0.5 + 0.4, 0.56 * thin), 0.18)
            };
            let d = match seed {
                1 => post(-1.4, 4.9, 0.0).min(post(1.4, 2.0, 0.05) - rag * 0.5).min(bx(p, vec3(0.7, 0.35, 1.1), vec3(1.7, 0.42, 0.5), 0.15)),
                2 => post(0.0, 5.8, 0.06),
                _ => post(-1.4, 4.4, 0.02).min(post(1.4, 4.4, -0.02)).min(bx(p, vec3(0.0, 4.9, 0.0), vec3(2.4, 0.56, 0.66), 0.16)),
            };
            // sotto terra stanno sulla stessa lastra
            let d = both((d + rag).min(bx(p, vec3(0.0, -0.6, 0.0), vec3(1.9, 0.2, 0.4), 0.0)), -0.8 - p.y);
            // incisioni consumate sulle facce verso il centro
            let mark = both((lump(vec2(p.x * 1.2 + seed as f32 * 5.0, p.y * 1.2), 113) - 0.5).abs() * 0.8 - 0.045, 0.3 - p.z);
            let moss = worn(p, 0.8, 114 + seed) > if seed == 3 { 0.44 } else { 0.57 };
            let m = if moss && !(4.0..4.9).contains(&p.y) && d > -0.2 { mat::LEAF_B } else { mat::ROCK };
            (if mark < 0.0 && p.y > 1.0 && p.y < 4.0 { mat::CONCRETE } else { m }, d)
        })
    })
}
/// La lastra al centro: un anello di segni ancora accesi.
fn altar() -> Grid {
    kept("ara", 0, || {
        carve(vec3(-2.6, -0.5, -2.0), vec3(2.6, 1.9, 2.0), 0.10, |p| {
            let rag = 0.24 * (lump(vec2(p.x + p.z, p.y) * 1.6, 116) - 0.5);
            let slab = both(ell(p.with_y(0.0), Vec3::ZERO, vec3(2.3, 1.0, 1.65)) + rag, (p.y - 1.15).abs() - 0.26);
            let mut o = (mat::ROCK, slab);
            for (x, z) in [(-1.2f32, 0.3f32), (1.25, 0.35), (0.0, -0.8)] {
                o = add(o, mat::ROCK, both(vec2(p.x - x, p.z - z).length() - 0.46 + rag, both(-0.5 - p.y, p.y - 1.1)));
            }
            let far = vec2(p.x, p.z * 1.35).length();
            let a = (p.z.atan2(p.x) * 9.0 / TAU).rem_euclid(1.0);
            let sign = (far - 1.25).abs() < 0.10 || (a - 0.5).abs() < 0.10 && (0.75..1.25).contains(&far);
            if sign && p.y > 1.28 && o.0 == mat::ROCK {
                o.0 = mat::HALO;
            }
            o
        })
    })
}

/// Un albero di mille anni, morto in piedi: dentro ci sta una stanza.
fn hollow() -> Grid {
    kept("cavo", 0, || {
        let lobe = |a: f32, y: f32| 0.32 * (a * 5.0 + 0.10 * y).sin() + 0.20 * (a * 9.0 - 0.16 * y + 1.0).sin();
        carve(vec3(-8.0, -0.8, -8.0), vec3(8.0, 17.5, 8.0), 0.25, |p| {
            let far = vec2(p.x, p.z).length();
            let a = p.z.atan2(p.x);
            let r = 3.75 + 1.7 * (-p.y.max(-0.5) / 1.3).exp() - 0.045 * p.y;
            let body = far - r - lobe(a, p.y) * (1.0 + 0.5 * (-p.y / 2.0).exp());
            let core = far - (r.min(4.2) - 1.05) - 0.4 * lobe(a, p.y);
            // la cima è una corona di schegge
            let top = 14.0 + 2.6 * (lump(vec2(a * 2.2, 1.0), 121) - 0.5) + 1.2 * (a * 13.0).sin().abs();
            let mut d = both(both(body, -core), both((p.y - top) * 0.6, -0.8 - p.y));
            // due spacchi da cui si entra, uno grande davanti
            for (z, w, high) in [(1.0f32, 1.7f32, 4.4f32), (-1.0, 1.25, 3.2)] {
                let u = p.x - 0.35 * (p.y * 0.7).sin();
                let gap = both(u.abs() - w * (1.0 - (p.y / high).clamp(0.0, 1.0).powi(2)).max(0.0).sqrt(), p.y - high);
                d = both(d, -both(both(gap, -p.z * z + 0.8), 0.1 - p.y - 0.25));
            }
            let mut o = (mat::WOOD, d + 0.10 * (a * 34.0 + p.y * 0.8).sin().max(0.0));
            for k in 0..8 {
                let b = k as f32 * TAU / 8.0 + 0.39 + 0.14 * (luck(k, 122) - 0.5);
                let u = vec3(b.cos(), 0.0, b.sin());
                let long = 6.0 + 1.5 * luck(k, 123);
                o = add(o, mat::WOOD, tube(p, u * 3.9 + Vec3::Y * 1.7, u * 4.9 + Vec3::Y * 0.2, u * long - Vec3::Y * 0.6, 0.72, 0.30).0);
            }
            // rami rimasti, e un po' di verde
            for k in 0..5 {
                let b = k as f32 * 2.4 + 0.5;
                let u = vec3(b.cos(), 0.0, b.sin());
                let y = 8.0 + 1.2 * k as f32;
                let tip = u * (6.2 - 0.3 * k as f32) + Vec3::Y * (y + 2.0);
                o = add(o, mat::WOOD, horn(p, u * 3.1 + Vec3::Y * y, u * 4.6 + Vec3::Y * (y + 0.2), tip, 0.62));
                if k % 2 == 0 {
                    let rag = 0.6 * (lump(vec2(p.x + p.y, p.z) * 1.3, 124) - 0.5);
                    let c = tip - u * 0.7 - Vec3::Y * 0.2;
                    if o.1 > 0.0 {
                        o = add(o, mat::LEAF_B, ell(p, c, vec3(1.7, 1.0, 1.7)) + rag);
                    }
                }
            }
            // funghi accesi, a mensola, dentro e fuori; il primo cadrebbe sulla linfa
            for k in 1..16 {
                let b = k as f32 * 2.4 + 0.2;
                let y = 0.9 + 0.42 * k as f32;
                let inside = k % 2 == 0;
                let e = if inside { 2.85 } else { 4.2 };
                let c = vec3(b.cos() * e, y, b.sin() * e);
                let s = both(ell(p, c, vec3(0.62, 0.34, 0.62)), c.y - p.y);
                if o.1 > -0.3 {
                    o = add(o, if inside { mat::HALO } else { mat::HAY }, s);
                }
            }
            o
        })
    })
}
