//! Le miniature del tavolo di guerra: tessere, paesaggi, strutture dei demoni, figurine. Tutto è disegnato in metri veri,
//! con i modelli della partita; `board.rs` li rimpicciolisce e li muove.
use super::mesh::{Buf, build, pack, pressed};
use super::relic::{NONE, bake};
use super::smith::Smith;
use super::{dress, thin, trees, works};
use crate::sim::bastion;
use crate::sim::flora::Kind;
use crate::sim::model::{add, blend, boil, cap, ell, fester, horn, tube};
use crate::sim::voxel::{hash3, mat};
use crate::sim::war::Work;
use crate::sim::{Body, Mode, World as Sim};
use bevy::mesh::{Indices, VertexAttributeValues as Values};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Un pezzo di paesaggio.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Piece {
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
    Eye,
    Wing,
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
pub fn landmark(name: &str) -> Vec<Put> {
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
pub fn room(p: Piece) -> f32 {
    match p {
        Piece::Made("mulino" | "arcate" | "segheria" | "mercato" | "cavo" | "elevatore", _) => 6.5,
        Piece::Made("silo" | "mietitrebbia" | "trilite" | "campanile" | "tombe", _) => 4.2,
        Piece::Home(_) | Piece::Wheat => 6.0,
        Piece::Work(_) => 6.5,
        Piece::Tree(..) => 2.0,
        _ => 2.4,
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
/// La cornice in cui sta la terra: legno scuro bordato d'ottone, e sotto il fianco tagliato del terreno.
fn desk() -> Mesh {
    use mat::*;
    let mut s = Smith::default();
    let (x, z) = (super::plat::HALF.x, super::plat::HALF.y);
    s.bx(vec3(0.0, -6.0, 0.0), vec3(x, 3.0, z), 0.3, ROCK);
    for k in [-1.0, 1.0] {
        s.bx(vec3(0.0, -2.6, k * (z + 3.0)), vec3(x + 6.0, 3.4, 3.0), 0.5, WOOD_X);
        s.bx(vec3(0.0, 0.6, k * (z + 0.6)), vec3(x + 1.0, 0.7, 0.7), 0.3, BRASS);
        s.bx(vec3(k * (x + 3.0), -2.6, 0.0), vec3(3.0, 3.4, z + 6.0), 0.5, WOOD_Z);
        s.bx(vec3(k * (x + 0.6), 0.6, 0.0), vec3(0.7, 0.7, z + 1.0), 0.3, BRASS);
    }
    s.done()
}

/// Sacchi su due file lungo il bordo, con i varchi agli angoli e pali appuntiti verso fuori.
fn trench() -> Mesh {
    use mat::*;
    let mut s = Smith::default();
    // un anello storto di nove tratti, come viene scavando in fretta
    let post = |k: usize| Vec2::from_angle((k % 9) as f32 * TAU / 9.0) * (15.4 + 2.4 * (rnd(k as u32 % 9, 71) - 0.5));
    for k in 0..9 {
        let (a, b) = (post(k), post(k + 1));
        let d = (b - a).normalize();
        let turn = Quat::from_rotation_y(-d.y.atan2(d.x));
        let out = ((a + b) * 0.5).normalize();
        for (row, n) in [(0, 5), (1, 4)] {
            for i in 0..n {
                let q = a.lerp(b, (i as f32 + 0.5) / n as f32 * 0.84 + 0.08);
                let j = 0.18 * (rnd(i + k as u32 * 9, row + 3) - 0.5);
                s.within(Transform::from_xyz(q.x, 0.45 + 0.78 * row as f32, q.y).with_rotation(turn * Quat::from_rotation_y(j)), |s| {
                    s.bx(Vec3::ZERO, vec3(0.98, 0.44, 0.62), 0.26, if (i + row) % 4 == 1 { WOOD } else { HAY });
                });
            }
        }
        for i in 0..3 {
            let q = a.lerp(b, (i as f32 + 0.5) / 3.0) + out * 0.7;
            let tip = q + out * 1.7;
            s.rod(vec3(q.x, 0.0, q.y), vec3(tip.x, 2.7, tip.y), 0.20, 6, WOOD);
        }
    }
    s.done()
}
/// Un Occhio con le ali e l'aureola che gli gira attorno, largo circa tre metri: in volo sul tavolo si deve vedere bene.
/// Guarda verso +z.
fn eye() -> Option<Mesh> {
    use mat::*;
    bake(1.0, (vec3(-2.6, -2.6, -2.2), vec3(2.6, 2.6, 2.4), 0.08), 0.03, &|p| {
        let r = p.length();
        let mut o = add(NONE, SALT, r - 1.55);
        // l'iride d'oro e la pupilla a fessura, appena in rilievo
        let off = p.x.hypot(p.y);
        let front = 1.0 - (p.z > 0.0) as u8 as f32;
        o = add(o, HALO, (r - 1.62).max(off - 0.92) + front);
        o = add(o, DARK, (r - 1.68).max((p.x.abs() * 2.6).hypot(p.y) - 0.80) + front);
        // le palpebre di ferro
        o = add(o, BRASS, (r - 1.74).max(0.10 - (off - 1.18).abs() * -1.0 - 0.24) + front);
        // il cerchio, un po' storto
        let q = Quat::from_euler(bevy::math::EulerRot::XYZ, 0.35, 0.0, 0.3) * p;
        o = add(o, HALO, vec2(q.x.hypot(q.z) - 2.25, q.y).length() - 0.13);
        for k in 0..8 {
            let a = k as f32 * std::f32::consts::TAU / 8.0;
            o = add(o, BRASS, q.distance(vec3(a.cos() * 2.25, 0.0, a.sin() * 2.25)) - 0.22);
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

fn ribs(s: u32, fat: f32) -> Option<Mesh> {
    use mat::*;
    bake(1.0, (vec3(-3.6, -0.8, -3.0), vec3(3.6, 6.4, 3.0), 0.14 * fat), 0.03, &|p| {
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
fn boils(s: u32, fat: f32) -> Option<Mesh> {
    use mat::*;
    bake(1.0, (vec3(-3.0, -0.7, -3.0), vec3(3.0, 3.8, 3.0), 0.12 * fat), 0.03, &|p| {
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
fn vines(s: u32, fat: f32) -> Option<Mesh> {
    use mat::*;
    bake(1.0, (vec3(-3.4, -0.6, -3.4), vec3(3.4, 6.0, 3.4), 0.13 * fat), 0.03, &|p| {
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
/// Le strutture dei demoni: la stessa forma che si trova in missione.
fn work(w: Work) -> Option<Mesh> {
    let (lo, hi) = bastion::room(w);
    bake(1.0, (lo, hi, 0.17), 0.04, &|p| bastion::shape(w, p))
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

/// Le due misure in cui si vede un pezzo: sul tavolo grande, dove un metro vero è una decina di punti, e sul modellino del
/// deposito, dove è un paio. I triangoli più piccoli di un punto costano come gli altri e non si vedono.
pub type Pair = [Mesh; 2];
/// Quanto è ridotta ognuna.
const LESS: [usize; 2] = [4, 5];
/// Quanto è più grossa, per ogni riduzione, la grana delle carni scolpite qui.
const FAT: [f32; 6] = [1.0, 1.0, 1.0, 1.25, 1.6, 2.4];

/// Tutti i pezzi che servono, pronti per la scheda video. Ci mette qualche secondo: si chiama in sottofondo.
pub fn carve(want: Vec<Piece>) -> HashMap<Piece, Pair> {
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
                                m.and_then(|m| d.insert(Piece::Demon(n as u8), pair(m, |_| None)));
                            }
                        }
                        continue;
                    }
                    if let Some(m) = make(*p, LESS[0]) {
                        done.lock().unwrap().insert(*p, pair(m, |less| make_less(*p, less)));
                    }
                }
            });
        }
    });
    done.into_inner().unwrap()
}
fn pair(m: Mesh, less: impl Fn(usize) -> Option<Mesh>) -> Pair {
    let small = less(LESS[1]).or_else(|| thin::coarse(&m, 0.55, true)).unwrap_or_else(|| m.clone());
    [m, small].map(pressed)
}
/// Chi si disegna da sé più semplice; gli altri si riducono dopo.
fn make_less(p: Piece, less: usize) -> Option<Mesh> {
    match p {
        Piece::Tree(k, s) => Some(trees::tree(k, s, less)),
        Piece::Home(k) => all_in_one(dress::plain(&k.grid(0), less)?),
        Piece::Made(n, s) => Some(works::make(n, s, less)),
        Piece::Ribs(s) => ribs(s, FAT[less]),
        Piece::Boils(s) => boils(s, FAT[less]),
        Piece::Vines(s) => vines(s, FAT[less]),
        _ => None,
    }
}
fn make(p: Piece, less: usize) -> Option<Mesh> {
    match p {
        Piece::Tree(..) | Piece::Home(_) | Piece::Made(..) | Piece::Ribs(_) | Piece::Boils(_) | Piece::Vines(_) => make_less(p, less),
        Piece::Wheat => Some(wheat()),
        Piece::Banner => Some(banner()),
        Piece::Work(w) => work(w),
        Piece::Heart => heart(),
        Piece::Demon(_) => None,
        Piece::Desk => Some(desk()),
        Piece::Trench => Some(trench()),
        Piece::Eye => eye(),
        Piece::Wing => Some(wing()),
        Piece::Angel => angel(),
    }
}

/// Quanto pesa il tavolo intero, per ogni riduzione: `cargo test peso_del_tavolo -- --ignored --nocapture`.
#[test]
#[ignore]
fn peso_del_tavolo() {
    let war = crate::sim::war::War::new(1, 5, None);
    let land = super::plat::ground(&war.cells, 5);
    let mut many: HashMap<Piece, usize> = HashMap::default();
    land.things.iter().for_each(|t| *many.entry(t.piece).or_default() += 1);
    let n = |m: &Mesh| m.indices().map_or(0, |i| i.len()) / 3;
    let mut sum = [0usize; 4];
    for (p, k) in many {
        let each: Vec<usize> = (2..6).map(|l| make(p, l).map_or(0, |m| n(&m))).collect();
        println!("{p:?} x{k}: {each:?}");
        (0..4).for_each(|l| sum[l] += each[l] * k);
    }
    println!("cose {}, triangoli {sum:?}", land.things.len());
}
