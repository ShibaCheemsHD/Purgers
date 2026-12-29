//! Le miniature del tavolo di guerra: tessere, paesaggi, strutture dei demoni, figurine. Tutto è disegnato in metri veri,
//! con i modelli della partita; `board.rs` li rimpicciolisce e li muove.
use super::mesh::{Buf, build, pack, pressed};
use super::relic::{NONE, bake};
use super::smith::Smith;
use super::{dress, thin, trees, works};
use crate::sim::flora::Kind;
use crate::sim::model::{add, blend, boil, cap, ell, fester, horn, tube};
use crate::sim::voxel::{hash3, mat};
use crate::sim::war::{Cell, Land, Work};
use crate::sim::{Body, Mode, World as Sim};
use bevy::mesh::{Indices, VertexAttributeValues as Values};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Lato della tessera, e mezzo spessore.
pub const SIDE: f32 = 20.0;
pub const HALF: f32 = 1.7;
/// Quanto è larga davvero: fra una tessera e l'altra passa un filo di buio.
const NET: f32 = SIDE - 0.55;

/// Un pezzo di paesaggio.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Piece {
    /// La mezza tessera nostra, col suo terreno: paesaggio e variante; e quella dei demoni.
    Soil(u8, u32),
    Flesh(u32),
    Tree(Kind, u32),
    Home(Kind),
    Made(&'static str, u32),
    Wheat,
    Banner,
    /// Escrescenze della carne: costole, bubboni, viticci.
    Ribs(u32),
    Boils(u32),
    Vines(u32),
    Work(Work),
    Heart,
    Demon(u8),
    /// Il piano del tavolo.
    Desk,
    /// L'anello di sacchi e pali di una zona difesa.
    Trench,
    /// La colomba: il corpo, e un'ala (la destra; l'altra è la stessa allo specchio).
    Dove,
    Wing,
    /// Una candela del tavolo, e il suo piattino.
    Candle,
    Dish,
    /// L'angelo, piccolo e d'oro: la nostra figurina.
    Angel,
}
/// Dove sta un pezzo sulla sua tessera: posto, verso, quanto è grande.
#[derive(Clone, Copy, Debug)]
pub struct Put {
    pub piece: Piece,
    pub at: Vec2,
    pub turn: f32,
    pub size: f32,
}
fn put(piece: Piece, x: f32, z: f32, turn: f32, size: f32) -> Put {
    Put { piece, at: vec2(x, z), turn, size }
}

/// Quante figurine diverse ci sono: tre scorticati, due pulci, un Rigattiere.
pub const DEMONS: u8 = 6;

fn rnd(k: u32, s: u32) -> f32 {
    hash3(IVec3::new(k as i32, 5, 1), s)
}

// ------------------------------------------------------------------------------ che cosa c'è su ogni zona

/// Il luogo che dà il nome alla zona: si riconosce da qualunque parte la si guardi.
fn landmark(name: &str) -> Vec<Put> {
    use Piece::*;
    let made = |n, s, x, z, t, k| put(Made(n, s), x, z, t, k);
    match name {
        "Landing" => vec![
            made("torre", 0, -4.0, -6.0, 0.4, 1.0),
            made("tenda", 0, 5.0, -4.0, -0.5, 1.7),
            made("tenda", 1, 8.0, 3.0, -1.3, 1.7),
            made("bivacco", 0, 1.5, 1.5, 0.0, 2.0),
            made("barricata", 0, 10.5, -4.0, 1.57, 1.6),
            made("barricata", 1, 7.0, 9.5, 0.6, 1.6),
            made("cassa", 0, -8.0, 3.0, 0.3, 1.0),
            made("capsula", 0, -2.0, 8.0, 0.8, 1.2),
        ],
        "Mill" => vec![made("mulino", 0, -1.0, -3.0, 0.4, 1.0), put(Wheat, 8.5, 5.0, 0.3, 1.0), put(Wheat, -9.0, 6.0, 0.3, 1.0)],
        "Silos" => vec![
            made("silo", 0, -3.5, -5.0, 0.0, 1.0),
            made("silo", 1, 4.0, -6.0, 0.0, 1.0),
            made("elevatore", 0, 0.5, 2.0, 0.6, 1.0),
            put(Wheat, -10.0, 5.0, 0.3, 1.0),
        ],
        "Farmyard" => vec![
            put(Home(Kind::Farm(1)), -4.0, -5.0, 0.2, 0.95),
            made("mietitrebbia", 0, 7.5, 6.0, -0.7, 1.1),
            put(Wheat, -7.0, 8.0, 0.2, 1.0),
            made("balla", 0, 2.0, 5.0, 0.4, 1.4),
            made("balla", 0, 3.6, 8.0, 1.4, 1.4),
        ],
        "Market" => vec![
            made("mercato", 0, 0.0, 0.5, 0.0, 0.95),
            put(Home(Kind::House(3)), -9.5, -8.5, 0.7, 0.85),
            put(Home(Kind::House(8)), 9.0, -9.0, -0.6, 0.85),
            made("carretto", 0, 10.0, 6.0, 0.9, 1.4),
        ],
        "Aqueduct" => vec![made("arcate", 0, 0.0, -1.0, 0.25, 0.9), put(Home(Kind::House(5)), -7.0, 9.5, 0.2, 0.75)],
        "Graveyard" => vec![
            made("campanile", 1, -5.5, -5.5, 0.3, 0.75),
            made("ingresso", 0, 4.5, 9.5, 0.2, 1.2),
            made("tombe", 0, 5.0, 0.0, 0.2, 1.1),
            made("sepolcro", 0, 5.0, -8.5, 0.2, 1.1),
            put(Tree(Kind::Cypress, 0), -10.5, 5.0, 0.0, 1.0),
            put(Tree(Kind::Cypress, 1), -5.0, 9.5, 0.0, 0.9),
        ],
        "Crossroads" => vec![
            made("fontana", 0, 0.0, 1.0, 0.0, 1.4),
            put(Home(Kind::House(2)), -8.0, -7.0, 0.5, 0.9),
            put(Home(Kind::House(11)), 8.5, -6.5, -0.5, 0.9),
            put(Home(Kind::House(7)), -8.5, 8.0, 2.4, 0.8),
            made("carro", 0, 8.0, 7.0, 0.8, 1.4),
        ],
        "Sawmill" => vec![
            made("segheria", 0, -2.0, -2.0, 0.3, 0.9),
            made("catasta", 0, 9.0, 4.0, 0.4, 1.3),
            made("gru", 0, 7.0, -7.0, 0.8, 1.0),
        ],
        "Stone Circle" => {
            let mut v: Vec<Put> = (0..6).map(|k| k as f32 / 6.0 * TAU + 0.3).map(|a| made("trilite", (a * 3.0) as u32, a.cos() * 7.6, a.sin() * 7.6, PI / 2.0 - a, 0.95)).collect();
            v.push(made("ara", 0, 0.0, 0.0, 0.4, 1.4));
            v
        }
        "Hollow Tree" => vec![made("cavo", 0, 0.0, -2.0, 0.5, 0.75)],
        _ => vec![],
    }
}
/// Quanto spazio serve attorno a un pezzo, in metri.
fn room(p: Piece) -> f32 {
    match p {
        Piece::Made("mulino" | "arcate" | "segheria" | "mercato" | "cavo" | "elevatore", _) => 6.5,
        Piece::Made("silo" | "mietitrebbia" | "trilite" | "campanile" | "tombe", _) => 4.2,
        Piece::Home(_) | Piece::Wheat => 6.0,
        Piece::Work(_) => 6.5,
        Piece::Tree(..) => 2.0,
        _ => 2.4,
    }
}
/// La stessa zona sulle due facce: com'è quando è nostra, e com'è quando se l'è presa la carne. Il primo posto libero
/// attorno a cui si raccolgono i demoni è sempre davanti.
pub fn faces(c: &Cell, seed: u32) -> [Vec<Put>; 2] {
    let mark = landmark(c.name());
    let fill = |list: &mut Vec<Put>, n: u32, salt: u32, make: &dyn Fn(u32) -> (Piece, f32)| {
        for k in 0..n * 4 {
            if list.len() >= mark.len() + n as usize {
                break;
            }
            let (a, r) = (rnd(k, seed + salt) * TAU, 13.8 * rnd(k, seed + salt + 1).sqrt());
            let at = vec2(a.cos(), a.sin()) * r;
            let (piece, size) = make(k + seed);
            let near = |o: &Put| o.at.distance(at) < (room(o.piece) + room(piece)) * 0.8;
            // davanti resta lo spazio per le figurine
            if list.iter().any(near) || at.y > 7.0 && at.x.abs() < 5.0 {
                continue;
            }
            list.push(Put { piece, at, turn: rnd(k, seed + salt + 2) * TAU, size });
        }
    };
    let mut ours = mark.clone();
    match c.land {
        Land::Fields => fill(&mut ours, 7, 10, &|k| {
            let kinds = [(Piece::Tree(Kind::Poplar, k % 3), 1.0), (Piece::Tree(Kind::Olive, k % 4), 1.3), (Piece::Made("balla", 0), 1.4), (Piece::Tree(Kind::Bush, k % 3), 1.2)];
            kinds[(k % 4) as usize]
        }),
        Land::Town => fill(&mut ours, 6, 20, &|k| {
            let kinds = [(Piece::Tree(Kind::Cypress, k % 3), 0.9), (Piece::Tree(Kind::Olive, k % 4), 1.2), (Piece::Made("bancarella", k % 2), 1.4), (Piece::Made("pozzo", 0), 1.5)];
            kinds[(k % 4) as usize]
        }),
        Land::Woods => fill(&mut ours, 13, 30, &|k| {
            let kinds = [(Piece::Tree(Kind::Fir, k % 5), 0.85), (Piece::Tree(Kind::Beech, k % 5), 0.8), (Piece::Tree(Kind::Fir, (k + 2) % 5), 0.7)];
            kinds[(k % 3) as usize]
        }),
        Land::Flesh => {}
    }
    // dall'altra parte il luogo c'è ancora, ma ci è cresciuta sopra la carne
    let mut theirs: Vec<Put> = mark.iter().filter(|p| !matches!(p.piece, Piece::Wheat | Piece::Tree(..) | Piece::Made("tenda" | "bivacco" | "balla", _))).copied().collect();
    let keep = theirs.len();
    let spare = c.work.is_some() as usize;
    if c.heart() {
        theirs.clear();
    } else {
        // al posto degli alberi quelli morti
        fill(&mut theirs, 3, 40, &|k| (Piece::Made("albero", k % 4), 1.0));
    }
    let n = theirs.len();
    for k in 0..(9 - spare * 2) as u32 {
        let a = k as f32 * 2.4 + rnd(k, seed + 50) * 0.9;
        let r = 9.0 + 5.0 * rnd(k, seed + 51);
        let piece = [Piece::Ribs(k % 2), Piece::Boils(k % 2), Piece::Vines(k % 2)][k as usize % 3];
        let at = vec2(a.cos(), a.sin()) * r;
        if at.y > 7.5 && at.x.abs() < 5.0 {
            continue;
        }
        if theirs[..n].iter().take(keep).any(|o| o.at.distance(at) < room(o.piece) * 0.7) && k % 3 == 0 {
            continue;
        }
        theirs.push(Put { piece, at, turn: -a + PI / 2.0, size: 0.8 + 0.5 * rnd(k, seed + 52) });
    }
    if ours.is_empty() {
        ours = vec![put(Piece::Made("trilite", 0), 0.0, -4.0, 0.0, 1.0)];
    }
    [ours, theirs]
}
/// Il terreno di una zona, sulla faccia nostra.
pub fn soil(c: &Cell) -> u8 {
    match (c.name(), c.land) {
        ("Landing", _) => 3,
        (_, Land::Fields) => 0,
        (_, Land::Town) => 1,
        (_, Land::Woods) => 2,
        _ => 4,
    }
}

// ------------------------------------------------------------------------------ superfici

type V4 = Vec<[f32; 4]>;
/// Le colonne di una superficie non ancora compressa.
fn columns(m: &Mesh) -> Option<(&[[f32; 3]], &[[f32; 3]], &V4, &Vec<[f32; 2]>, &Vec<[f32; 2]>, &Vec<u32>)> {
    let v3 = |a| m.attribute(a).and_then(Values::as_float3);
    let (pos, nor) = (v3(Mesh::ATTRIBUTE_POSITION)?, v3(Mesh::ATTRIBUTE_NORMAL)?);
    let Some(Values::Float32x4(col)) = m.attribute(Mesh::ATTRIBUTE_COLOR) else { return None };
    let Some(Values::Float32x2(uv)) = m.attribute(Mesh::ATTRIBUTE_UV_0) else { return None };
    let Some(Values::Float32x2(torn)) = m.attribute(Mesh::ATTRIBUTE_UV_1) else { return None };
    let Some(Indices::U32(idx)) = m.indices() else { return None };
    Some((pos, nor, col, uv, torn, idx))
}
/// Il contrario di `mesh::pack`: verso e spessore.
fn unpack(code: f32) -> (Vec3, f32) {
    let deep = (code / 262144.0).floor() / 63.0;
    let flat = code % 262144.0;
    let e = vec2((flat / 512.0).floor(), flat % 512.0) / 511.0 * 2.0 - 1.0;
    let mut n = vec3(e.x, e.y, 1.0 - e.x.abs() - e.y.abs());
    if n.z < 0.0 {
        let s = |v: f32| if v >= 0.0 { 1.0 } else { -1.0 };
        n = vec3((1.0 - e.y.abs()) * s(e.x), (1.0 - e.x.abs()) * s(e.y), n.z);
    }
    (n.normalize_or(Vec3::Y), deep * deep * 0.6)
}
/// Aggiunge a `b` la superficie `m` messa in `t`, col suo tratto nero girato insieme a lei.
fn join(b: &mut Buf, m: &Mesh, t: Transform) {
    let Some((pos, nor, col, uv, torn, idx)) = columns(m) else { return };
    let first = b.pos.len() as u32;
    for k in 0..pos.len() {
        let (n, deep) = unpack(torn[k][1]);
        let line = pack(t.rotation * n, deep * t.scale.x);
        b.raw(t * Vec3::from(pos[k]), t.rotation * Vec3::from(nor[k]), col[k], uv[k], [torn[k][0], line]);
    }
    b.idx.extend(idx.iter().map(|i| first + i));
}
fn all_in_one(parts: impl IntoIterator<Item = Mesh>) -> Option<Mesh> {
    let mut b = Buf::default();
    parts.into_iter().for_each(|m| join(&mut b, &m, Transform::IDENTITY));
    b.mesh()
}

fn corner(k: usize) -> Vec2 {
    let a = k as f32 * TAU / 6.0;
    vec2(a.cos(), a.sin())
}
/// Quanto manca al bordo della tessera, in metri.
fn inside(p: Vec2) -> f32 {
    let far = (0..6).map(|k| (corner(k) + corner(k + 1)).normalize().dot(p)).fold(0.0, f32::max);
    NET * 0.866 - far
}
fn wave(p: Vec2, seed: u32) -> f32 {
    crate::sim::soil::lump(p, seed)
}
/// Quanto è alto il terreno in un punto della tessera, sopra il suo piano.
pub fn rise(face: usize, kind: u8, seed: u32, p: Vec2) -> f32 {
    let calm = (inside(p) / 4.0).clamp(0.0, 1.0);
    let calm = calm * calm * (3.0 - 2.0 * calm);
    let bumps = |f: f32, s: u32| wave(p * f + 40.0, seed + s) - 0.5;
    calm * if face == 1 {
        let ridge = 1.0 - (bumps(0.16, 7) * 4.0).abs().min(1.0);
        1.3 * ridge * ridge + 1.1 * bumps(0.35, 8)
    } else {
        [1.6, 0.5, 2.2, 0.5, 0.8][kind as usize] * bumps(0.10, 3) + 0.25 * bumps(0.5, 4)
    }
}
fn slab(face: usize, kind: u8, seed: u32) -> Mesh {
    use mat::*;
    // tre materie per faccia: il fondo, quella a chiazze, quella del sentiero
    let ids = match (face, kind) {
        (1, _) => [FILTH, MUSCLE, VEIN],
        (_, 0) => [GRASS, WHEAT_FLOOR, TRACK],
        (_, 1) => [COBBLE, GRASS, TRACK],
        (_, 2) => [LITTER, GRASS, TRACK],
        (_, 3) => [TRACK, GRASS, PLOW],
        _ => [ASH, ROCK, TRACK],
    };
    const N: usize = 26;
    let mut b = Buf::default();
    let way = rnd(3, seed) * PI;
    let path = |p: Vec2| {
        // un sentiero che attraversa la tessera
        let q = Vec2::from_angle(way).rotate(p);
        let off = (q.y + 2.2 * (q.x * 0.22 + rnd(4, seed) * 6.0).sin()).abs();
        1.0 - ((off - 0.9) / 0.9).clamp(0.0, 1.0)
    };
    let high = |p: Vec2| HALF + rise(face, kind, seed, p) - if face == 0 { 0.12 * path(p) } else { 0.0 };
    let v = |b: &mut Buf, p: Vec2| {
        let e = 0.25;
        let g = |d: Vec2| high(p + d) - high(p - d);
        let n = vec3(-g(Vec2::X * e), 2.0 * e, -g(Vec2::Y * e)).normalize();
        let spot = ((wave(p * 0.22, seed + 9) - 0.46) * 9.0).clamp(0.0, 1.0);
        let third = if face == 1 {
            // le vene accese corrono nei solchi
            let r = (wave(p * 0.16 + 40.0, seed + 7) - 0.5).abs();
            ((0.035 - r) * 60.0).clamp(0.0, 1.0)
        } else {
            path(p)
        };
        let w = [(spot * (1.0 - third)).min(1.0), third];
        let occl = if inside(p) < 0.5 { 0.40 } else { 0.5 };
        b.vertex(vec3(p.x, high(p), p.y), n, ids, w, occl, 0.0);
    };
    for s in 0..6 {
        let (u, w) = (corner(s) * NET, corner(s + 1) * NET);
        let first = b.pos.len() as u32;
        for i in 0..=N {
            for j in 0..=i {
                let (a, c) = (i as f32 / N as f32, j as f32 / N as f32);
                v(&mut b, u * (a - c) + w * c);
            }
        }
        let at = |i: usize, j: usize| first + (i * (i + 1) / 2 + j) as u32;
        for i in 0..N {
            for j in 0..=i {
                b.idx.extend([at(i, j), at(i + 1, j + 1), at(i + 1, j)]);
                if j < i {
                    b.idx.extend([at(i, j), at(i, j + 1), at(i + 1, j + 1)]);
                }
            }
        }
    }
    let mut m = b.mesh().unwrap();
    // il fianco, a strati
    let mut s = Smith::default();
    let shape = |r: f32| -> Vec<Vec2> { (0..6).map(|k| corner(k) * r).map(|c| vec2(c.y, c.x)).collect() };
    let layers: &[(f32, f32, f32, u8)] = if face == 1 {
        &[(0.0, 0.75, 1.0, BONE), (0.70, HALF - 0.02, 0.985, FLESH)]
    } else {
        &[(0.0, 0.55, 1.0, IRON), (0.5, 1.2, 0.975, ROCK), (1.15, HALF - 0.02, 0.99, PLOW)]
    };
    for (lo, hi, r, k) in layers {
        // u × v deve guardare in su
        s.pull(Vec3::ZERO, (Vec3::Z, Vec3::X), &shape(NET * r), (*lo, *hi), Vec2::ZERO, *k);
    }
    m.merge(&s.done()).unwrap();
    m
}
/// Sotto il grano la terra è chiara di stoppie.
const WHEAT_FLOOR: u8 = mat::PLOW;

/// Un campo: file di spighe folte, in piccolo.
fn wheat() -> Mesh {
    let mut s = Smith::default();
    for k in 0..9 {
        let z = (k as f32 - 4.0) * 1.05;
        for i in 0..12 {
            let x = (i as f32 - 5.5) * 0.85;
            let h = 0.75 + 0.30 * rnd(i + k * 20, 3);
            let j = vec3((rnd(i, k) - 0.5) * 0.2, h * 0.5 - 0.1, (rnd(k, i) - 0.5) * 0.2);
            s.bx(vec3(x, 0.0, z) + j, vec3(0.46, h * 0.5 + 0.1, 0.36), 0.16, mat::HAY);
        }
    }
    s.done()
}
/// Lo stendardo che si pianta sulla zona presa: asta, traversa, aureola in cima e stola.
fn banner() -> Mesh {
    use mat::*;
    let mut s = Smith::default();
    s.rod(Vec3::ZERO, Vec3::Y * 11.0, 0.22, 10, BRASS);
    s.rod(vec3(-2.4, 9.6, 0.0), vec3(2.4, 9.6, 0.0), 0.16, 8, BRASS);
    let ring: Vec<Vec3> = (0..=28).map(|k| k as f32 / 28.0 * TAU).map(|a| vec3(a.cos() * 1.3, 12.2 + a.sin() * 1.3, 0.0)).collect();
    s.wire(&ring, 0.20, 10, HALO);
    // la stola, a onde, con la riga
    for k in 0..14 {
        let y = 9.4 - k as f32 * 0.42;
        let z = (k as f32 * 0.75).sin() * 0.22;
        s.bx(vec3(0.0, y, z), vec3(2.0 - 0.02 * k as f32, 0.24, 0.07), 0.03, SUIT);
        s.bx(vec3(0.0, y, z + 0.06), vec3(0.42, 0.24, 0.06), 0.03, if k == 5 || k == 6 { HALO } else { STRIPE });
    }
    s.bx(vec3(0.0, 9.4 - 5.5 * 0.42, 0.14), vec3(1.3, 0.40, 0.06), 0.03, STRIPE);
    s.done()
}
/// Il piano su cui stanno le tessere: assi scure e un bordo d'ottone.
fn desk() -> Mesh {
    use mat::*;
    let mut s = Smith::default();
    for k in 0..22 {
        let z = (k as f32 - 10.5) * 8.2;
        let cut = 40.0 * (rnd(k, 5) - 0.5);
        for (a, b) in [(-118.0, cut), (cut, 118.0)] {
            let c = vec3((a + b) * 0.5, -1.0 - 0.18 * rnd(k, a as i32 as u32), z);
            s.bx(c, vec3((b - a) * 0.5 - 0.12, 1.0, 4.0), 0.25, LEATHER);
        }
    }
    for z in [-92.0, 92.0] {
        s.bx(vec3(0.0, -0.4, z), vec3(121.0, 2.0, 1.6), 0.5, BRASS);
        s.bx(vec3(0.0, -3.5, z), vec3(120.0, 2.6, 1.2), 0.3, IRON);
    }
    for x in [-119.5, 119.5] {
        s.bx(vec3(x, -0.4, 0.0), vec3(1.6, 2.0, 93.6), 0.5, BRASS);
    }
    s.done()
}
/// La cornice accesa di una tessera.
pub fn frame() -> Mesh {
    let mut out = Mesh::from(Cuboid::new(NET, 0.5, 0.55)).translated_by(Vec3::ZERO);
    let one = out.clone();
    let side = |k: usize| {
        let (a, b) = (corner(k) * (NET + 0.1), corner(k + 1) * (NET + 0.1));
        let (c, d) = ((a + b) * 0.5, b - a);
        Transform::from_xyz(c.x, 0.0, c.y).with_rotation(Quat::from_rotation_y(-d.y.atan2(d.x)))
    };
    out = out.transformed_by(side(0));
    for k in 1..6 {
        out.merge(&one.clone().transformed_by(side(k))).unwrap();
    }
    out
}

/// Sacchi su due file lungo il bordo, con i varchi agli angoli e pali appuntiti verso fuori.
fn trench() -> Mesh {
    use mat::*;
    let mut s = Smith::default();
    for k in 0..6 {
        let (a, b) = (corner(k) * 15.6, corner(k + 1) * 15.6);
        let d = (b - a).normalize();
        let turn = Quat::from_rotation_y(-d.y.atan2(d.x));
        let out = ((a + b) * 0.5).normalize();
        for (row, n) in [(0, 7), (1, 6)] {
            for i in 0..n {
                let q = a.lerp(b, (i as f32 + 0.5) / n as f32 * 0.84 + 0.08);
                let j = 0.18 * (rnd(i + k as u32 * 9, row + 3) - 0.5);
                s.within(Transform::from_xyz(q.x, 0.45 + 0.78 * row as f32, q.y).with_rotation(turn * Quat::from_rotation_y(j)), |s| {
                    s.bx(Vec3::ZERO, vec3(0.98, 0.44, 0.62), 0.26, if (i + row) % 4 == 1 { WOOD } else { HAY });
                });
            }
        }
        for i in 0..4 {
            let q = a.lerp(b, (i as f32 + 0.5) / 4.0) + out * 0.7;
            let tip = q + out * 1.7;
            s.rod(vec3(q.x, 0.0, q.y), vec3(tip.x, 2.7, tip.y), 0.20, 6, WOOD);
        }
    }
    s.done()
}
/// Alta circa quattro metri: in volo sul tavolo si deve vedere bene. Guarda verso +z.
fn dove() -> Option<Mesh> {
    use mat::*;
    bake(1.0, (vec3(-1.6, -1.4, -3.4), vec3(1.6, 2.2, 2.8), 0.08), 0.03, &|p| {
        let mut d = ell(p, vec3(0.0, 0.0, 0.0), vec3(0.95, 0.90, 1.6));
        d = blend(d, ell(p, vec3(0.0, 0.85, 1.45), vec3(0.58, 0.60, 0.66)), 0.5);
        // la coda a ventaglio
        let t = p - vec3(0.0, 0.05, -2.2);
        let fan = (t.y.abs() - 0.10).max(t.z.abs() - 1.0).max(t.x.abs() - (0.55 - 0.42 * t.z));
        d = blend(d, fan, 0.35);
        let mut o = add(NONE, SALT, d);
        o = add(o, HALO, horn(p, vec3(0.0, 0.80, 2.0), vec3(0.0, 0.75, 2.3), vec3(0.0, 0.62, 2.6), 0.17));
        for x in [-1.0, 1.0] {
            o = add(o, DARK, p.distance(vec3(x * 0.46, 1.0, 1.75)) - 0.13);
        }
        o
    })
}
/// Penne a ventaglio, attaccate nell'origine e aperte verso +x.
fn wing() -> Mesh {
    let mut s = Smith::default();
    for k in 0..7 {
        let u = k as f32 / 6.0;
        let long = 3.9 - 1.9 * (u - 0.25).abs() * 1.6;
        let turn = Quat::from_rotation_y(0.15 + 0.95 * u);
        s.within(Transform::from_xyz(0.0, 0.02 * k as f32, 0.5 - 0.8 * u).with_rotation(turn), |s| {
            s.bx(vec3(long * 0.5, 0.0, 0.0), vec3(long * 0.5, 0.07, 0.36), 0.06, if k % 3 == 2 { mat::SUIT } else { mat::SALT });
        });
    }
    s.done()
}
/// Cera alta 16 metri, con le colature. Si accorcia dal basso: lo stoppino resta in cima.
fn candle() -> Mesh {
    use mat::*;
    let mut s = Smith::default();
    s.rod(Vec3::ZERO, Vec3::Y * 16.0, 2.3, 16, SAIL);
    for k in 0..9 {
        let a = k as f32 * 2.4;
        let (c, long) = (vec3(a.cos(), 0.0, a.sin()) * 2.25, 3.0 + 7.0 * rnd(k, 4));
        s.rod(c + Vec3::Y * (15.6 - long), c + Vec3::Y * 15.9, 0.42, 8, SAIL);
    }
    s.rod(Vec3::Y * 15.8, Vec3::Y * 17.6, 0.16, 6, COAL);
    s.done()
}
fn dish() -> Mesh {
    let mut s = Smith::default();
    s.rod(Vec3::ZERO, Vec3::Y * 0.7, 5.4, 20, mat::BRASS);
    s.rod(Vec3::Y * 0.6, Vec3::Y * 1.3, 3.2, 16, mat::BRASS);
    s.done()
}
/// L'angelo in posa di picchiata: corazza, aureola, ali spiegate, il Raschiatoio in pugno. Guarda verso -z.
fn angel() -> Option<Mesh> {
    use mat::*;
    bake(1.0, (vec3(-4.4, -0.2, -2.6), vec3(4.4, 5.2, 2.8), 0.09), 0.03, &|p| {
        let q = vec3(p.x.abs(), p.y, p.z);
        // gambe, busto, spallacci
        let leg = cap(q, vec3(0.42, 0.25, 0.1), vec3(0.36, 1.5, 0.0), 0.34, 0.40);
        let mut o = add(NONE, SUIT, leg);
        o = add(o, ARMOR, ell(p, vec3(0.0, 2.15, 0.0), vec3(0.95, 0.95, 0.72)));
        o = add(o, STRIPE, ell(p, vec3(0.0, 1.95, -0.42), vec3(0.24, 0.95, 0.42)));
        o = add(o, ARMOR, ell(q, vec3(1.08, 2.62, 0.0), vec3(0.55, 0.52, 0.58)));
        o = add(o, SUIT, cap(q, vec3(1.15, 2.4, 0.0), vec3(1.05, 1.7, -0.75), 0.28, 0.25));
        // elmo e visiera
        o = add(o, ARMOR, ell(p, vec3(0.0, 3.35, -0.05), vec3(0.46, 0.52, 0.50)));
        o = add(o, VISOR, ell(p, vec3(0.0, 3.36, -0.32), vec3(0.32, 0.13, 0.26)));
        // aureola
        let h = p - vec3(0.0, 3.55, 0.45);
        let ring = vec2(vec2(h.x, h.y).length() - 0.98, h.z).length() - 0.11;
        o = add(o, HALO, ring);
        // ali: cinque penne per parte
        for k in 0..5 {
            let u = k as f32 / 4.0;
            let tip = vec3(4.1 - 1.5 * u, 4.6 - 3.0 * u, 1.3 + 0.5 * u);
            o = add(o, if k % 2 == 0 { SALT } else { SUIT }, cap(q, vec3(0.45, 2.7 - 0.2 * u, 0.6), tip, 0.34, 0.14));
        }
        // il manico e la lama davanti
        o = add(o, STEEL, cap(p, vec3(-1.5, 1.55, -0.8), vec3(1.9, 2.1, -1.0), 0.11, 0.11));
        let b = (p - vec3(2.35, 2.2, -1.05)).abs() - vec3(0.42, 0.95, 0.10);
        add(o, STEEL, b.max(Vec3::ZERO).length() + b.max_element().min(0.0) - 0.05)
    })
}

// ------------------------------------------------------------------------------ carne

fn ribs(s: u32) -> Option<Mesh> {
    use mat::*;
    bake(1.0, (vec3(-3.6, -0.8, -3.0), vec3(3.6, 6.4, 3.0), 0.14), 0.03, &|p| {
        let mut o = add(NONE, MUSCLE, ell(p, vec3(0.0, -0.5, 0.0), vec3(3.2, 1.1, 1.7)));
        for k in 0..4 {
            let z = (k as f32 - 1.5) * 1.05;
            let h = 5.0 - 0.7 * (k as f32 - 1.2).abs() + 0.5 * rnd(k, s);
            for x in [-1.0, 1.0] {
                if k == 3 && s == 1 && x > 0.0 {
                    continue;
                }
                let d = horn(p, vec3(x * 2.0, -0.4, z), vec3(x * 3.7, h * 0.6, z), vec3(x * 0.25, h, z + 0.4), 0.42);
                o = add(o, BONE, d);
                let root = p.distance(vec3(x * 2.05, 0.1, z)) - 0.62;
                if root < 0.0 {
                    o = (SINEW, o.1.min(blend(o.1, root, 0.4)));
                } else {
                    o.1 = blend(o.1, root, 0.25);
                }
            }
        }
        o
    })
}
fn boils(s: u32) -> Option<Mesh> {
    use mat::*;
    bake(1.0, (vec3(-3.0, -0.7, -3.0), vec3(3.0, 3.8, 3.0), 0.12), 0.03, &|p| {
        let mut o = add(NONE, MUSCLE, ell(p, vec3(0.0, -0.3, 0.0), vec3(2.6, 1.5, 2.4)));
        for k in 0..5 {
            let a = k as f32 * 2.4 + s as f32;
            let r = if k == 0 { 0.0 } else { 1.5 };
            let c = vec3(a.cos() * r, if k == 0 { 1.7 } else { 0.8 }, a.sin() * r);
            o = fester(o, BLISTER, boil(p, c, 1.05 - 0.13 * k as f32, 30 + k + s * 9));
        }
        o
    })
}
fn vines(s: u32) -> Option<Mesh> {
    use mat::*;
    bake(1.0, (vec3(-3.4, -0.6, -3.4), vec3(3.4, 6.0, 3.4), 0.13), 0.03, &|p| {
        let mut o = add(NONE, FLESH, ell(p, vec3(0.0, -0.4, 0.0), vec3(1.9, 1.0, 1.9)));
        for k in 0..4 {
            let a = k as f32 * TAU / 4.0 + s as f32 * 0.6;
            let (d, h) = (vec3(a.cos(), 0.0, a.sin()), 3.2 + 2.0 * rnd(k, s + 3));
            let (t, u) = tube(p, d * 0.7, d * 2.9 + Vec3::Y * h * 0.75, d * (0.6 + rnd(k, s) * 1.8) + Vec3::Y * h, 0.52, 0.10);
            let ring = 0.05 * (u * 40.0).sin();
            o = (if t + ring < 0.0 { if (u * 6.4).fract() < 0.3 { SINEW } else { MUSCLE } } else { o.0 }, blend(o.1, t + ring, 0.3));
        }
        o
    })
}
/// Le strutture dei demoni, alte una decina di metri.
fn work(w: Work) -> Option<Mesh> {
    use mat::*;
    let round = |k: u32, n: u32, off: f32| {
        let a = k as f32 / n as f32 * TAU + off;
        vec3(a.cos(), 0.0, a.sin())
    };
    let base = |p: Vec3, r: f32| {
        let mut o = add(NONE, MUSCLE, ell(p, vec3(0.0, -0.8, 0.0), vec3(r, 1.9, r)));
        // radici che si aggrappano alla tessera
        for k in 0..7 {
            let d = round(k, 7, 0.4);
            let (t, _) = tube(p, d * r * 0.6 + Vec3::Y * 0.8, d * r * 1.15 + Vec3::Y * 0.8, d * r * 1.55 - Vec3::Y * 0.6, 0.65, 0.2);
            o = (if t < 0.0 { SINEW } else { o.0 }, blend(o.1, t, 0.5));
        }
        o
    };
    let small = 0.17;
    match w {
        // un cratere di uova che pulsano, con i denti attorno
        Work::Broodpit => bake(1.0, (vec3(-7.6, -0.9, -7.6), vec3(7.6, 7.2, 7.6), small), 0.04, &|p| {
            let o = base(p, 4.8);
            let wall = vec2((p.xz().length() - 3.7).abs() - 0.35, (p.y - 1.5).abs() - 1.5).max(Vec2::ZERO).length() - 0.75;
            let mut o = (if wall < 0.0 { if (p.y * 1.4 + p.x.sin()).sin() > 0.5 { SINEW } else { MUSCLE } } else { o.0 }, blend(o.1, wall, 0.8));
            for k in 0..9 {
                let d = round(k, 9, 0.0);
                o = add(o, BONE, horn(p, d * 3.9 + Vec3::Y * 2.6, d * 5.4 + Vec3::Y * 4.6, d * 3.5 + Vec3::Y * (6.2 + 0.7 * rnd(k, 2)), 0.45));
            }
            for k in 0..7 {
                let c = if k == 0 { Vec3::Y * 3.3 } else { round(k, 6, 0.2) * 1.9 + Vec3::Y * 2.5 };
                let egg = ell(p, c, vec3(1.0, 1.35, 1.0) * if k == 0 { 1.25 } else { 1.0 });
                o = add(o, BLISTER, egg);
            }
            o
        }),
        // un ventre d'osso che brucia, con tre camini
        Work::Furnace => bake(1.0, (vec3(-6.6, -0.9, -6.4), vec3(6.6, 11.6, 6.6), small), 0.04, &|p| {
            let o = base(p, 4.2);
            let hull = ell(p, vec3(0.0, 3.1, 0.0), vec3(3.9, 3.7, 3.6));
            let hollow = ell(p, vec3(0.0, 2.7, 2.8), vec3(1.9, 1.7, 2.2));
            // piastre d'osso a fasce
            let seam = ((p.y * 1.15).fract() - 0.5).abs() * 2.0;
            let hull = hull + 0.18 * (1.0 - (seam * 6.0).min(1.0));
            let body = hull.max(-hollow);
            let m = if hollow < 0.25 { EMBER } else { PLATE };
            let mut o = (if body < 0.0 { m } else { o.0 }, blend(o.1, body, 0.5));
            for k in 0..3 {
                let a = vec3([-1.9, 0.2, 2.0][k], 5.3, [-0.6, -1.4, -0.4][k]);
                let top = a + vec3([-0.9, 0.0, 0.9][k], [4.1, 5.6, 3.5][k], -0.4);
                let pipe = cap(p, a, top, 0.95, 0.72);
                let bore = cap(p, a.lerp(top, 0.5), top + Vec3::Y, 0.45, 0.48);
                let rib = 0.10 * ((p.y * 5.0).sin()).max(0.0);
                let t = (pipe - rib).max(-bore);
                o = (if t < 0.0 { if bore < 0.12 { EMBER } else { BONE } } else { o.0 }, blend(o.1, t, 0.25));
            }
            for x in [-1.0, 1.0] {
                for k in 0..3 {
                    let f = vec3(x * (0.6 + 0.5 * k as f32), 4.4 - 0.35 * k as f32, 3.0 - 0.15 * k as f32);
                    o = add(o, BONE, horn(p, f, f + vec3(0.0, -0.3, 0.7), f + vec3(0.0, -1.3, 0.55), 0.26));
                }
            }
            o
        }),
        // una gola che esce da terra, si piega e apre la bocca
        Work::Gullet => bake(1.0, (vec3(-6.6, -0.9, -6.6), vec3(6.6, 11.4, 8.2), small), 0.04, &|p| {
            let o = base(p, 4.2);
            let (a, b, c) = (vec3(0.0, 0.0, -0.8), vec3(0.0, 11.0, -3.2), vec3(0.0, 8.6, 3.6));
            let (t, u) = tube(p, a, b, c, 2.7, 1.55);
            let ring = 0.16 * (u * 62.0).sin();
            let swell = 0.9 * (-((u - 0.45) * 7.0).powi(2)).exp();
            let neck = t + ring - swell;
            let mut o = (if neck < 0.0 { if (u * 9.9).fract() < 0.35 { SINEW } else { MUSCLE } } else { o.0 }, blend(o.1, neck, 0.7));
            let way = vec3(0.0, -0.45, 1.0).normalize();
            let lip = c + way * 0.4;
            let q = p - lip;
            let l = q.dot(way);
            let r = (q - way * l).length();
            let flare = vec2(r - 2.1, l).length() - 0.62;
            o = (if flare < 0.0 { FLESH } else { o.0 }, blend(o.1, flare, 0.4));
            let bore = cap(p, lip - way * 2.4, lip + way * 3.0, 1.2, 1.9);
            if -bore > o.1 {
                o = (MAW, -bore);
            }
            for k in 0..9 {
                let e = k as f32 / 9.0 * TAU;
                let side = way.cross(Vec3::X).normalize();
                let d = Vec3::X * e.cos() + side * e.sin();
                let f = lip + d * 2.05 + way * 0.35;
                o = add(o, BONE, horn(p, f, f + way * 0.9 + d * 0.25, f + way * 1.7 - d * 0.75, 0.30));
            }
            o = add(o, BILE, ell(p, lip + way * 0.1 - Vec3::Y * 0.9, vec3(1.2, 0.5, 0.9)));
            o
        }),
        // il fittone: una radice enorme, avvitata, con le vene gonfie
        Work::Taproot => bake(1.0, (vec3(-7.0, -0.9, -7.0), vec3(7.0, 11.2, 7.0), small), 0.04, &|p| {
            let o = base(p, 4.6);
            let turn = Quat::from_rotation_y(p.y * 0.42);
            let q = turn * p;
            let mut d = 9.0f32;
            for k in 0..3 {
                let c = round(k, 3, 0.0) * (1.55 - 0.10 * p.y).max(0.25);
                d = blend(d, (q.xz() - c.xz()).length() - (1.35 - 0.095 * p.y), 0.35);
            }
            d = d.max(p.y - 9.6);
            let vein = ((q.x * 2.0).sin() * (p.y * 0.9).cos()).abs();
            let mut o = (if d < 0.0 { if vein < 0.12 { VEIN } else { SINEW } } else { o.0 }, blend(o.1, d, 0.9));
            for k in 0..5 {
                let e = round(k, 5, 0.9);
                let y = 2.2 + 1.35 * k as f32;
                let (t, _) = tube(p, e * 0.8 + Vec3::Y * y, e * 4.2 + Vec3::Y * (y + 1.9), e * 4.9 + Vec3::Y * (y - 0.6), 0.55, 0.16);
                o = (if t < 0.0 { MUSCLE } else { o.0 }, blend(o.1, t, 0.4));
                o = fester(o, BLISTER, boil(p, e * (1.5 - 0.06 * y) + Vec3::Y * (y - 0.6), 0.75, 60 + k));
            }
            o = add(o, EMBER, ell(p, Vec3::Y * 9.7, vec3(0.75, 1.1, 0.75)));
            o
        }),
        // spine d'osso che sbarrano la strada
        Work::Thorns => bake(1.0, (vec3(-7.4, -0.9, -7.4), vec3(7.4, 10.4, 7.4), small), 0.04, &|p| {
            let mut o = base(p, 4.4);
            for k in 0..11 {
                let e = round(k, 11, 0.0);
                let long = 0.75 + 0.5 * rnd(k, 9);
                let from = e * if k % 2 == 0 { 2.2 } else { 1.0 };
                let mid = e * 3.2 * long + Vec3::Y * 5.0 * long;
                let tip = e * (if k % 2 == 0 { 6.6 } else { 2.8 }) + Vec3::Y * (if k % 2 == 0 { 6.6 } else { 9.6 }) * long;
                o = add(o, BONE, horn(p, from, mid, tip.min(Vec3::splat(7.2).with_y(10.0)), 0.85));
                let root = p.distance(from + Vec3::Y * 0.7) - 1.15;
                o = (if root < 0.0 { SINEW } else { o.0 }, blend(o.1, root, 0.5));
            }
            o
        }),
        // una gabbia di costole col suo nido appeso
        Work::Aviary => bake(1.0, (vec3(-6.4, -0.9, -6.4), vec3(6.4, 11.6, 6.4), small), 0.04, &|p| {
            let mut o = base(p, 4.2);
            for k in 0..8 {
                let e = round(k, 8, 0.0);
                o = add(o, BONE, horn(p, e * 3.6, e * 6.2 + Vec3::Y * 7.0, Vec3::Y * 11.0 + e * 0.3, 0.55));
            }
            o = add(o, BLISTER, ell(p, Vec3::Y * 6.2, vec3(1.7, 2.3, 1.7)));
            add(o, SINEW, cap(p, Vec3::Y * 8.0, Vec3::Y * 11.0, 0.3, 0.2))
        }),
    }
}
/// Il Cuore: sta a cavallo delle due ultime tessere.
fn heart() -> Option<Mesh> {
    use mat::*;
    bake(1.0, (vec3(-10.5, -1.0, -11.5), vec3(10.5, 21.0, 11.5), 0.25), 0.05, &|p| {
        let c = vec3(0.0, 8.6, 0.0);
        let lean = Quat::from_rotation_z(0.28);
        let q = lean * (p - c);
        let left = ell(q, vec3(-1.5, 0.9, 0.9), vec3(4.6, 5.6, 4.6));
        let right = ell(q, vec3(2.4, 1.5, -0.8), vec3(3.9, 4.6, 4.1));
        let tip = cap(q, vec3(0.0, 0.0, 0.0), vec3(-0.6, -6.0, 0.6), 4.2, 1.2);
        let mut d = blend(blend(left, right, 1.3), tip, 1.6);
        // fibre che girano attorno, e il solco fra le due metà
        let spin = (q.x.atan2(q.z) * 3.0 + q.y * 0.9).sin();
        d += 0.12 * spin.abs();
        let cleft = (q.x - 0.9 + 0.25 * q.y).abs();
        d += 0.45 * (1.0 - cleft / 0.8).max(0.0);
        let mut o = add(NONE, if cleft < 0.35 { VEIN } else if spin.abs() < 0.16 { SINEW } else { MUSCLE }, d);
        // le arterie grandi, in cima, mozze
        for (a, b, e, r) in [
            (vec3(-1.0, 13.0, 0.0), vec3(-2.6, 18.5, 0.5), vec3(-6.6, 18.0, 1.2), 1.45),
            (vec3(1.0, 13.0, -0.5), vec3(1.6, 19.4, -0.5), vec3(5.8, 19.0, -2.0), 1.6),
            (vec3(3.0, 12.0, 0.8), vec3(5.6, 15.4, 2.0), vec3(8.4, 14.4, 3.6), 1.1),
        ] {
            let (t, u) = tube(p, a, b, e, r, r * 0.85);
            let ring = 0.10 * (u * 44.0).sin();
            let bore = p.distance(e) - r * 0.62;
            let t = (t + ring).max(-bore);
            o = (if t < 0.0 { if bore < 0.2 { MAW } else { SINEW } } else { o.0 }, blend(o.1, t, 0.9));
        }
        // lo reggono sei radici e un nido di costole
        for k in 0..6 {
            let a = k as f32 / 6.0 * TAU + 0.3;
            let e = vec3(a.cos(), 0.0, a.sin());
            let (t, _) = tube(p, c + e * 2.6 - Vec3::Y * 3.4, e * 6.4 + Vec3::Y * 4.4, e * 8.8 - Vec3::Y * 0.8, 0.95, 0.75);
            o = (if t < 0.0 { MUSCLE_Z } else { o.0 }, blend(o.1, t, 1.1));
            let a = a + TAU / 12.0;
            let e = vec3(a.cos(), 0.0, a.sin());
            let h = 11.0 + 2.5 * rnd(k, 4);
            o = add(o, BONE, horn(p, e * 7.2 - Vec3::Y * 0.8, e * 10.8 + Vec3::Y * h * 0.7, e * 5.9 + Vec3::Y * h, 0.8));
            o = fester(o, BLISTER, boil(p, e * 4.1 + Vec3::Y * 6.4, 1.15, 80 + k));
        }
        o
    })
}

// ------------------------------------------------------------------------------ figurine

/// I pezzi di una creatura fusi in una statuina, coi piedi nell'origine.
/// Sotto, una basetta d'osso larga `wide`: scuri come sono, sul rosso si perderebbero.
fn statue<'a>(bodies: impl Iterator<Item = &'a Body>, at: Vec3, turn: f32, less: usize, wide: f32) -> Option<Mesh> {
    let home = (Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn))).to_matrix().inverse();
    let mut b = Buf::default();
    for q in bodies {
        let Some(m) = build(&q.grid, false) else { continue };
        let mut low = thin::thin(&m, q.grid.size);
        let m = low[..less].iter_mut().rev().find_map(|m| m.take()).unwrap_or(m);
        let t = home * Transform::from_translation(q.pose.translation).with_rotation(q.pose.rotation).to_matrix();
        join(&mut b, &m, Transform::from_matrix(t));
    }
    let mut m = b.mesh()?;
    let mut s = Smith::default();
    s.rod(Vec3::ZERO, Vec3::Y * 0.16, wide, 18, mat::BONE);
    m.merge(&s.done()).ok()?;
    Some(m)
}
fn demons() -> Vec<Option<Mesh>> {
    let mut sim = Sim::new(1);
    sim.clear();
    // passi diversi di chi corre: ognuno prende la sua posa in un momento suo
    let spot = |k: usize| vec3(k as f32 * 9.0 - 20.0, 0.0, -34.0);
    (0..3).for_each(|k| sim.spawn_flayed(spot(k), 0.0, Mode::Fight));
    (3..5).for_each(|k| _ = sim.spawn_flea(spot(k), 0.0, Mode::Fight));
    sim.spawn_hoarder(spot(5), 0.0, Mode::Fight);
    let still = [crate::sim::Input::default()];
    let mut out: Vec<Option<Mesh>> = (0..DEMONS).map(|_| None).collect();
    for tick in 0..75 {
        sim.step(&still);
        if tick == 40 || tick == 52 || tick == 64 {
            let k = (tick - 40) / 12;
            if let Some(f) = sim.pack.get(k) {
                out[k] = statue(f.bodies(), f.pos, f.yaw, 2, 1.25);
            }
        }
        if tick == 44 || tick == 60 {
            let k = (tick - 44) / 16;
            if let Some(f) = sim.fleas.get(k) {
                out[3 + k] = statue(f.bodies(), f.pos, f.yaw, 1, 0.70);
            }
        }
    }
    if let Some(h) = sim.hoard.first() {
        out[5] = statue(h.bodies(), h.pos, h.yaw, 2, 2.0);
    }
    out
}

/// Tutti i pezzi che servono, pronti per la scheda video. Ci mette qualche secondo: si chiama in sottofondo.
pub fn carve(want: Vec<Piece>) -> HashMap<Piece, Mesh> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(HashMap::default());
    let hands = std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(1).clamp(1, 6));
    std::thread::scope(|s| {
        for _ in 0..hands {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(p) = want.get(k) else { break };
                    if let Piece::Demon(n) = p {
                        // si fanno tutte insieme: vengono dallo stesso mondo
                        if *n == 0 {
                            let all = demons();
                            let mut d = done.lock().unwrap();
                            for (n, m) in all.into_iter().enumerate() {
                                m.and_then(|m| d.insert(Piece::Demon(n as u8), pressed(m)));
                            }
                        }
                        continue;
                    }
                    if let Some(m) = make(*p) {
                        done.lock().unwrap().insert(*p, pressed(m));
                    }
                }
            });
        }
    });
    done.into_inner().unwrap()
}
fn make(p: Piece) -> Option<Mesh> {
    const LESS: usize = 2;
    match p {
        Piece::Soil(k, s) => Some(slab(0, k, s)),
        Piece::Flesh(s) => Some(slab(1, 0, s)),
        Piece::Tree(k, s) => Some(trees::tree(k, s, LESS)),
        Piece::Home(k) => all_in_one(dress::plain(&k.grid(0), LESS)?),
        Piece::Made(n, s) => Some(works::make(n, s, LESS)),
        Piece::Wheat => Some(wheat()),
        Piece::Banner => Some(banner()),
        Piece::Ribs(s) => ribs(s),
        Piece::Boils(s) => boils(s),
        Piece::Vines(s) => vines(s),
        Piece::Work(w) => work(w),
        Piece::Heart => heart(),
        Piece::Demon(_) => None,
        Piece::Desk => Some(desk()),
        Piece::Trench => Some(trench()),
        Piece::Dove => dove(),
        Piece::Wing => Some(wing()),
        Piece::Candle => Some(candle()),
        Piece::Dish => Some(dish()),
        Piece::Angel => angel(),
    }
}
