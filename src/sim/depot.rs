//! La cattedrale da cui si parte (nel codice: deposito). Qui non si spara e non c'è nessun nemico.
//! Gli arredi a cubetti servono agli urti: ciò che si vede è `view::furnish`, da cambiare insieme.
use super::soil::lump;
use super::voxel::{Grid, hash3, mat};
use super::{World, model, prop};
use bevy::math::{IVec3, Vec2, Vec3, vec2, vec3};
use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2, TAU};

/// La cattedrale, da sud a nord (si entra guardando verso -z): il battistero ottagonale dove si nasce, la navata con le
/// cappelle dove ci si arma, e sotto la cupola la sala della guerra, con la mappa nel pavimento.
/// Il battistero: centro e apotema.
pub const FONT: (Vec3, f32) = (Vec3::new(0.0, 0.0, 24.0), 9.0);
/// La crociera sotto la cupola.
pub const DOME: (Vec3, f32) = (Vec3::new(0.0, 0.0, -34.0), 19.0);
/// La navata: da dove a dove, mezza luce, fondo delle cappelle.
pub const NAVE: (f32, f32) = (-14.6, 14.6);
pub const AISLE: f32 = 8.0;
pub const DEEP: f32 = 13.6;
/// Il centro di ogni campata, e mezza apertura dei suoi archi.
pub const BAYS: [f32; 3] = [9.6, 0.0, -9.6];
pub const ARCH: f32 = 3.2;
/// Mezza luce del portale del battistero e dell'arco di trionfo.
pub const PORTAL: f32 = 2.5;
pub const TRIUMPH: f32 = 6.0;
/// La vasca della mappa: mezze misure. I monti dell'ultimo tratto a nord escono dal pavimento, e lì non si cammina.
pub const BASIN: Vec2 = Vec2::new(14.2, 8.9);
pub const PEAKS: f32 = -6.1;
/// Quanto è alto l'altare su cui si nasce.
pub const DAIS: f32 = 0.90;

/// La sala da ballo, a ponente della cupola: centro e mezzo lato. La porta sta in una tribuna, in fondo a un passaggio.
pub const CLUB: (Vec3, f32) = (Vec3::new(-32.5, 0.0, -34.0), 8.0);
pub const DOOR: Vec3 = Vec3::new(-20.2, 0.0, -34.0);
pub const GATE: f32 = 1.5;
/// La pista: mezzo lato. Chi ci mette piede balla.
pub const FLOOR: f32 = 4.2;
/// La consolle: in fondo alla sala.
pub const DECKS: Vec3 = Vec3::new(CLUB.0.x - 6.1, 0.0, CLUB.0.z);
pub fn in_club(p: Vec3) -> bool {
    p.x < DOOR.x - 1.6
}
pub fn on_floor(p: Vec3) -> bool {
    (p.x - CLUB.0.x).abs() < FLOOR && (p.z - CLUB.0.z).abs() < FLOOR
}

/// Ciò che si può usare o guardare da vicino.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stop {
    /// La mappa della guerra, calpestabile.
    Map,
    /// Le armi.
    Rack,
    /// Il banco dei miracoli.
    Altar,
    /// La porta del campo prova.
    Range,
    /// Il sigillo da cui si parte.
    Seal,
}
pub const STOPS: [(Stop, Vec3); 3] = [
    (Stop::Rack, Vec3::new(-12.5, 0.0, BAYS[1])),
    (Stop::Altar, Vec3::new(11.6, 0.0, BAYS[1])),
    (Stop::Range, Vec3::new(12.8, 0.0, BAYS[2])),
];
/// Dove si compare: sull'altare. E dove si torna risalendo dalla mappa.
pub const START: Vec3 = Vec3::new(0.0, DAIS, 24.0);
pub const BACK: Vec3 = Vec3::new(0.0, 0.0, -21.0);

/// Il sigillo davanti alle porte d'oro: ci si raduna lì, e si parte tutti insieme. Centro, raggio, e dove sta ognuno.
pub const SEAL: (Vec3, f32) = (Vec3::new(0.0, 0.0, -48.0), 2.7);
pub fn seat(k: usize) -> Vec3 {
    // il primo sta davanti, verso la mappa
    SEAL.0 + Vec3::new([0.0, -1.35, 1.35, 0.0][k % 4], 0.0, [1.35, 0.0, 0.0, -1.35][k % 4])
}
pub fn on_seal(p: Vec3) -> bool {
    vec2(p.x - SEAL.0.x, p.z - SEAL.0.z).length() < SEAL.1
}
pub fn stop(k: Stop) -> Vec3 {
    if k == Stop::Seal {
        return SEAL.0;
    }
    STOPS.iter().find(|s| s.0 == k).map_or(DOME.0, |s| s.1)
}
/// In un ottagono coi lati verso gli assi: quanto manca al muro.
pub fn octagon(p: Vec2, a: f32) -> f32 {
    let q = p.abs();
    a - q.x.max(q.y).max((q.x + q.y) * FRAC_1_SQRT_2)
}
/// Il punto più vicino dentro un ottagono.
fn into_octagon(p: Vec2, a: f32) -> Vec2 {
    let mut q = p;
    for _ in 0..3 {
        for k in 0..8 {
            let n = Vec2::from_angle(k as f32 * TAU / 8.0);
            q -= n * (q.dot(n) - a).max(0.0);
        }
    }
    q
}
/// Tiene chi cammina dentro i muri della cattedrale. Le sale sono figure convesse che si toccano: chi esce da tutte torna
/// nel punto più vicino di una.
pub fn confine(p: Vec3) -> Vec3 {
    const SKIN: f32 = 0.45;
    let q = vec2(p.x, p.z);
    let rect = |x0: f32, x1: f32, z0: f32, z1: f32| q.clamp(vec2(x0, z0), vec2(x1, z1));
    let round = |(c, a): (Vec3, f32)| vec2(c.x, c.z) + into_octagon(q - vec2(c.x, c.z), a - SKIN);
    let deep = DEEP - SKIN;
    let mut all = vec![
        round(FONT),
        round(DOME),
        rect(2.6 - AISLE, AISLE - 2.6, NAVE.0 + SKIN, NAVE.1 - SKIN),
        rect(SKIN - PORTAL, PORTAL - SKIN, NAVE.1 - 1.0, NAVE.1 + 1.4),
        rect(SKIN - TRIUMPH, TRIUMPH - SKIN, NAVE.0 - 1.8, NAVE.0 + 1.0),
        rect(CLUB.0.x + CLUB.1 - 1.0, 0.5 - DOME.1, CLUB.0.z - GATE + SKIN, CLUB.0.z + GATE - SKIN),
        rect(DECKS.x + 1.5, CLUB.0.x + CLUB.1 - SKIN, CLUB.0.z - CLUB.1 + SKIN, CLUB.0.z + CLUB.1 - SKIN),
    ];
    for z in BAYS {
        let w = ARCH - SKIN * 0.7;
        all.push(rect(-deep, 3.0 - AISLE, z - w, z + w));
        all.push(rect(AISLE - 3.0, deep, z - w, z + w));
    }
    let mut q = all.into_iter().min_by(|a, b| a.distance_squared(q).total_cmp(&b.distance_squared(q))).unwrap();
    // i monti della mappa
    let m = q - vec2(DOME.0.x, DOME.0.z);
    let (side, south, north) = (BASIN.x + 0.3 - m.x.abs(), PEAKS - m.y, m.y + BASIN.y + 0.3);
    if side > 0.0 && south > 0.0 && north > 0.0 {
        if south <= side && south <= north {
            q.y += south;
        } else if side <= north {
            q.x += side * m.x.signum();
        } else {
            q.y -= north;
        }
    }
    vec3(q.x, p.y, q.y)
}
/// L'altare dove si nasce: sei gradini tondi, da salire e scendere. Quanto è largo ognuno, dal basso.
pub const STEPS: usize = 6;
pub fn tread(k: usize) -> f32 {
    3.6 - 0.34 * k as f32
}
fn dais() -> Grid {
    Grid::sculpt(vec3(-3.7, 0.0, -3.7), vec3(3.7, DAIS + 0.05, 3.7), 0.075, |p| {
        let h = DAIS / STEPS as f32 * 0.5;
        let all = (0..STEPS).map(|k| model::disc(p, Vec3::Y * h * (2.0 * k as f32 + 1.0), Vec3::Y, tread(k), h, 0.01)).fold(f32::MAX, f32::min);
        model::add((0, 9.0), mat::CONCRETE, all)
    })
}


/// Rastrelliera: pannello forato in un telaio, ganci, una lampada in alto e una cassettiera sotto.
fn rack() -> Grid {
    Grid::sculpt(vec3(-2.1, 0.0, -0.4), vec3(2.1, 2.7, 0.45), 0.05, |p| {
        let q = vec3(p.x.abs(), p.y, p.z);
        let back = model::bx(p, vec3(0.0, 1.45, -0.26), vec3(1.86, 1.05, 0.045), 0.015);
        let cell = |v: f32| v.rem_euclid(0.2) - 0.1;
        let back = back.max(0.032 - vec2(cell(p.x), cell(p.y)).length());
        let post = model::bx(q, vec3(1.92, 1.25, -0.16), vec3(0.075, 1.25, 0.13), 0.02);
        let post = post + model::groove(p.z + 0.16, 0.03, 0.02) + model::groove(p.x.abs() - 1.92, 0.03, 0.02);
        let foot = model::bx(q, vec3(1.92, 0.05, 0.0), vec3(0.12, 0.05, 0.36), 0.02);
        let brace = model::cap(q, vec3(1.92, 0.10, 0.30), vec3(1.92, 0.75, -0.08), 0.032, 0.032);
        // cassettiera: quattro cassetti con la maniglia
        let chest = model::bx(p, vec3(0.0, 0.24, 0.02), vec3(1.76, 0.17, 0.27), 0.02);
        let k = (p.x / 0.88 - 0.5).round() + 0.5;
        let u = p.x - k * 0.88;
        let face = model::bx(vec3(u, p.y, p.z), vec3(0.0, 0.24, 0.29), vec3(0.40, 0.135, 0.03), 0.015);
        let pull = model::bx(vec3(u, p.y, p.z), vec3(0.0, 0.27, 0.34), vec3(0.11, 0.022, 0.028), 0.01);
        let bench = model::bx(p, vec3(0.0, 0.45, 0.02), vec3(1.86, 0.045, 0.34), 0.015);
        let bench = bench + model::groove(cell(p.z * 1.0 + 0.06), 0.02, 0.018);
        let hood = model::bx(p, vec3(0.0, 2.56, -0.10), vec3(1.98, 0.06, 0.22), 0.02);
        let light = model::bx(p, vec3(0.0, 2.485, 0.0), vec3(1.70, 0.022, 0.05), 0.01);
        let hook = model::cap(
            vec3(cell(p.x * 0.25) * 4.0, p.y, p.z),
            vec3(0.0, 1.32, -0.22),
            vec3(0.0, 1.36, -0.06),
            0.024,
            0.024,
        );
        let out = model::add((0, 9.0), mat::IRON, back);
        let out = model::add(out, mat::STEEL, hook.max(p.x.abs() - 1.5));
        let out = model::add(out, mat::DARK, chest.min(hood));
        let out = model::add(out, mat::SUIT, face);
        let out = model::add(out, mat::STEEL, pull.min(brace));
        let out = model::add(out, mat::WOOD_X, bench);
        let out = model::add(out, mat::HALO, light);
        model::add(out, mat::STRIPE, post.min(foot))
    })
}
/// Il banco dei miracoli: un altare di pietra scolpito, con una culla di ferro e le quattro cartucce in piedi.
fn altar() -> Grid {
    Grid::sculpt(vec3(-0.9, 0.0, -1.5), vec3(0.9, 1.80, 1.5), 0.05, |p| {
        let q = vec3(p.x.abs(), p.y, p.z.abs());
        let low = model::bx(p, vec3(0.0, 0.08, 0.0), vec3(0.78, 0.08, 1.38), 0.02);
        let base = model::bx(p, vec3(0.0, 0.22, 0.0), vec3(0.66, 0.08, 1.24), 0.03);
        let block = model::bx(p, vec3(0.0, 0.5, 0.0), vec3(0.46, 0.42, 1.02), 0.02);
        // tre archi scavati su ogni fianco
        let u = (p.z / 0.62).round().clamp(-1.0, 1.0) * 0.62;
        let e = vec2(p.z - u, (p.y - 0.62).max(0.0));
        let niche = model::both(model::both(e.length() - 0.21, 0.36 - p.y), 0.41 - p.x.abs());
        let block = model::both(block, -niche);
        // colonnine agli angoli, col piede e il capitello
        let c = vec2(q.x - 0.50, q.z - 1.06).length();
        let shaft = model::both(c - 0.075 - 0.010 * (p.y * 40.0).sin(), (p.y - 0.55).abs() - 0.34);
        let ends = model::bx(vec3(c, (p.y - 0.56).abs(), 0.0), vec3(0.0, 0.27, 0.0), vec3(0.105, 0.035, 1.0), 0.015);
        // mensa con la modanatura
        let top = model::bx(p, vec3(0.0, 0.955, 0.0), vec3(0.64, 0.045, 1.22), 0.015);
        let neck = model::bx(p, vec3(0.0, 0.885, 0.0), vec3(0.57, 0.035, 1.14), 0.03);
        let stone = low.min(base).min(block).min(shaft).min(ends).min(top).min(neck);
        let chip = 0.02 * (lump(vec2(p.x + p.z, p.y) * 4.0, 5) - 0.6).max(0.0);
        let mut out = model::add((0, 9.0), mat::CONCRETE, stone + chip);
        // nell'arco un'aureola
        let ring = model::hoop(q.with_z(p.z - u), vec3(0.42, 0.60, 0.0), Vec3::X, 0.115, 0.028);
        out = model::add(out, mat::STRIPE, ring);
        let plate = model::bx(p, vec3(-0.18, 1.015, 0.0), vec3(0.32, 0.025, 0.95), 0.01);
        let plate = plate + model::groove(p.x + 0.18, 0.02, 0.012) + model::groove(q.z - 0.48, 0.02, 0.012);
        out = model::add(out, mat::IRON, plate);
        // culla: due guance e una spalliera, non un blocco
        let cradle = model::bx(p, vec3(0.30, 1.07, 0.0), vec3(0.15, 0.07, 1.00), 0.02);
        let cheek = model::bx(q.with_x(p.x), vec3(0.30, 1.16, 1.00), vec3(0.15, 0.16, 0.035), 0.02);
        let rail = model::cap(p, vec3(0.44, 1.30, -1.0), vec3(0.44, 1.30, 1.0), 0.026, 0.026);
        out = model::add(out, mat::STEEL, cradle.min(cheek).min(rail));
        for k in 0..4 {
            let z = -0.72 + 0.48 * k as f32;
            let at = |y: f32| vec3(0.30, y, z);
            let l = vec2(p.x - 0.30, p.z - z).length();
            // sede, fondello, bossolo con le scanalature, colletto, chiodo
            out = model::add(out, mat::DARK, model::disc(p, at(1.15), Vec3::Y, 0.125, 0.03, 0.01));
            let rings = model::groove(p.y - 1.27, 0.022, 0.014).max(model::groove(p.y - 1.42, 0.022, 0.014));
            out = model::add(out, mat::STRIPE, model::disc(p, at(1.34), Vec3::Y, 0.088, 0.16, 0.015) + rings);
            out = model::add(out, mat::VISOR, model::disc(p, at(1.345), Vec3::Y, 0.091, 0.022, 0.005));
            out = model::add(out, mat::STEEL, model::disc(p, at(1.51), Vec3::Y, 0.100, 0.022, 0.008));
            out = model::add(out, mat::STEEL, model::both((l - (1.76 - p.y) * 0.24) * 0.95, 1.50 - p.y));
        }
        out
    })
}
/// Porta del campo prova: due montanti di ferro imbullonati, una trave con la lampada, le piastre a terra.
fn gate() -> Grid {
    Grid::sculpt(vec3(-0.4, 0.0, -1.4), vec3(0.4, 3.0, 1.4), 0.05, |p| {
        let q = vec3(p.x.abs(), p.y, p.z.abs());
        // montante ad H: due ali e un'anima
        let web = model::bx(q, vec3(0.0, 1.3, 1.02), vec3(0.17, 1.3, 0.05), 0.01);
        let wing = model::bx(vec3(p.x, p.y, (q.z - 1.02).abs()), vec3(0.0, 1.3, 0.145), vec3(0.17, 1.3, 0.03), 0.01);
        let band = (p.y * 2.2 + p.z * 1.5).rem_euclid(1.0) < 0.5;
        let out = model::add((0, 9.0), if band { mat::STRIPE } else { mat::DARK }, web.min(wing));
        let foot = model::bx(q, vec3(0.0, 0.035, 1.02), vec3(0.30, 0.035, 0.30), 0.012);
        let mut rib = model::bx(q, vec3(0.0, 0.16, 1.02), vec3(0.27 - p.y * 0.4, 0.14, 0.025), 0.008);
        for y in [0.85, 1.65] {
            rib = rib.min(model::bx(q, vec3(0.0, y, 1.02), vec3(0.155, 0.025, 0.13), 0.008));
        }
        // trave a cassone, con le squadre negli angoli
        let beam = model::bx(p, vec3(0.0, 2.66, 0.0), vec3(0.20, 0.15, 1.30), 0.02);
        let beam = beam + model::groove((p.z + 0.325).rem_euclid(0.65) - 0.325, 0.03, 0.025);
        let gusset = model::both((q.z - 0.52).min(0.0).abs().max(q.x - 0.03), 2.08 - p.y + (0.89 - q.z).max(0.0));
        let gusset = model::both(gusset, (q.z - 0.90).max(p.y - 2.52));
        let out = model::add(out, mat::STEEL, foot.min(rib).min(beam).min(gusset));
        let bolt = vec3(q.x - 0.235, p.y - 0.075, (q.z - 1.02).abs() - 0.235).length() - 0.04;
        let nut = vec3(q.x - 0.20, p.y - 2.66, (p.z + 0.325).rem_euclid(0.65) - 0.10).length() - 0.035;
        let out = model::add(out, mat::DARK, bolt.min(nut));
        // lampada sotto la trave
        let shade = model::bx(p, vec3(0.0, 2.47, 0.0), vec3(0.09, 0.05, 0.50), 0.02);
        let out = model::add(out, mat::DARK, shade);
        model::add(out, mat::HALO, model::bx(p, vec3(0.0, 2.415, 0.0), vec3(0.055, 0.025, 0.45), 0.01))
    })
}
/// Armadietti in fila: ante coi cardini, feritoie, targhetta, lucchetto.
fn lockers(n: usize) -> Grid {
    let wide = 0.62;
    let long = wide * n as f32;
    Grid::sculpt(vec3(0.0, 0.0, 0.0), vec3(long, 2.2, 0.70), 0.05, |p| {
        let k = (p.x / wide).floor();
        let q = vec3(p.x - (k + 0.5) * wide, p.y, p.z);
        let body = model::bx(q, vec3(0.0, 1.08, 0.30), vec3(0.30, 0.98, 0.24), 0.02);
        let plinth = model::bx(q, vec3(0.0, 0.05, 0.28), vec3(0.32, 0.05, 0.20), 0.01);
        // il tetto è inclinato, così non ci si appoggia la roba
        let roof = model::bx(q, vec3(0.0, 2.08, 0.30), vec3(0.32, 0.035 + 0.05 * (0.55 - p.z), 0.28), 0.01);
        let door = model::bx(q, vec3(0.0, 1.08, 0.545), vec3(0.265, 0.92, 0.045), 0.015);
        // riquadro stampato e feritoie in alto e in basso
        let frame = model::bx(q, vec3(0.0, 1.05, 0.0), vec3(0.20, 0.42, 9.0), 0.04).abs();
        let mut slit: f32 = 9.0;
        for y in [0.36, 0.45, 1.62, 1.71, 1.80] {
            slit = slit.min(model::bx(q, vec3(0.0, y, 0.6), vec3(0.15, 0.022, 0.05), 0.01));
        }
        let door = model::both(door + model::groove(frame, 0.022, 0.016), -slit);
        let grip = model::bx(q, vec3(0.232, 1.05, 0.607), vec3(0.022, 0.11, 0.030), 0.01);
        let lock = model::bx(q, vec3(0.225, 0.86, 0.605), vec3(0.034, 0.040, 0.025), 0.01);
        let hinge = [0.40, 1.08, 1.76]
            .iter()
            .map(|y| model::cap(q, vec3(-0.245, y - 0.05, 0.582), vec3(-0.245, y + 0.05, 0.582), 0.024, 0.024))
            .fold(9.0, f32::min);
        let tag = model::bx(q, vec3(0.0, 1.36, 0.585), vec3(0.075, 0.035, 0.014), 0.006);
        let paint = if (k as usize) % 3 == 1 { mat::SUIT } else { mat::IRON };
        let out = model::add((0, 9.0), mat::DARK, body.min(plinth));
        let out = model::add(out, paint, door.min(roof));
        let out = model::add(out, mat::STEEL, grip.min(hinge));
        model::add(out, mat::STRIPE, tag.min(lock))
    })
}
/// Cassa di assi: ogni asse ha la sua quota, un traverso in diagonale, squadre d'acciaio coi bulloni.
fn crate_(s: f32) -> Grid {
    Grid::sculpt(Vec3::splat(-s * 0.5).with_y(0.0), vec3(s * 0.5, s, s * 0.5), 0.04, |p| {
        let h = s * 0.5;
        let q = p - Vec3::Y * h;
        let edge = q.abs();
        let plank = s / (s / 0.19).round();
        let row = (p.y / plank).floor();
        let seam = model::groove(p.y - (p.y / plank).round() * plank, 0.02, 0.022);
        let face = if edge.x > edge.z { 1 + (q.x > 0.0) as i32 } else { 3 + (q.z > 0.0) as i32 };
        let sunk = 0.050 + 0.014 * hash3(IVec3::new(row as i32, face, (s * 100.0) as i32), 9);
        let boards = model::bx(q, Vec3::ZERO, Vec3::splat(h - sunk), 0.006) + seam;
        let mut out = model::add((0, 9.0), mat::WOOD_X, boards);
        // cornice e diagonale su ogni faccia
        let side = [vec3(edge.x, q.y, q.z), vec3(edge.z, q.y, q.x), vec3(edge.y, q.x, q.z)];
        for (k, f) in side.into_iter().enumerate() {
            let slab = (f.x - h + 0.030).abs() - 0.026;
            let rim = f.y.abs().max(f.z.abs());
            let cross = ((f.y - f.z).abs() * FRAC_1_SQRT_2 - 0.05).max(rim - h + 0.03);
            let trim = model::both(slab, h - 0.09 - rim).max(rim - h + 0.004);
            out = model::add(out, if k == 2 { mat::WOOD_Z } else { mat::WOOD }, trim);
            if k < 2 {
                out = model::add(out, mat::WOOD, model::both(slab, cross));
            }
        }
        // squadre negli otto angoli
        let far = Vec3::splat(h) - edge;
        let bracket = model::both(model::bx(edge, Vec3::ZERO, Vec3::splat(h), 0.012), far.x + far.y + far.z - 0.24);
        out = model::add(out, mat::STEEL, bracket);
        let bolt = [vec3(0.0, 0.07, 0.07), vec3(0.07, 0.0, 0.07), vec3(0.07, 0.07, 0.0)];
        out = model::add(out, mat::DARK, bolt.iter().map(|b| (far - *b).length() - 0.022).fold(9.0, f32::min));
        out
    })
}

/// Le casse del cantiere, nelle cappelle libere: dove, giro, lato.
pub fn crates() -> [(Vec3, f32, f32); 4] {
    [
        (vec3(-12.6, 0.0, BAYS[2] - 1.9), 0.2, 1.1),
        (vec3(-12.7, 0.0, BAYS[2] - 0.2), -0.1, 0.9),
        (vec3(-11.5, 0.0, BAYS[2] - 1.8), 0.5, 0.7),
        (vec3(-12.8, 0.0, BAYS[2] + 1.4), 0.3, 0.9),
    ]
}
/// Gli armadietti, in fondo alla cappella degli attrezzi: dove, giro, quanti.
pub const LOCKERS: (Vec3, f32, usize) = (Vec3::new(-DEEP + 0.15, 0.0, BAYS[0] + 1.86), FRAC_PI_2, 6);

impl World {
    pub fn depot(players: usize) -> World {
        let mut w = World::new(players);
        w.clear();
        w.fence = Some(vec3(42.0, 0.0, 56.0));
        w.add(FONT.0, 0.0, dais());
        w.add(stop(Stop::Rack), FRAC_PI_2, rack());
        w.add(stop(Stop::Altar), 0.0, altar());
        w.add(stop(Stop::Range), 0.0, gate());
        w.add(LOCKERS.0, LOCKERS.1, lockers(LOCKERS.2));
        for (at, yaw, s) in crates() {
            w.add(at, yaw, crate_(s));
        }
        for (i, p) in w.players.iter_mut().enumerate() {
            p.pos = START + Vec3::X * 0.8 * i as f32;
            p.prev = p.pos;
        }
        w
    }
    /// Quanti sono sul sigillo, e quanti sono in tutto.
    pub fn gathered(&self) -> (usize, usize) {
        (self.players.iter().filter(|p| on_seal(p.pos)).count(), self.players.len())
    }
    /// Ciò che chi gioca ha davanti nella cattedrale.
    pub fn stop(&self) -> Option<Stop> {
        self.fence?;
        let p = self.players[0].pos;
        if on_seal(p) {
            return Some(Stop::Seal);
        }
        if on_map(p) {
            return Some(Stop::Map);
        }
        let far = |s: &(Stop, Vec3)| vec2(s.1.x - p.x, s.1.z - p.z).length();
        STOPS.iter().min_by(|a, b| far(a).total_cmp(&far(b))).filter(|s| far(s) < 2.9).map(|s| s.0)
    }
}
/// Sotto la cupola: la mappa è sotto i piedi, o lì accanto.
pub fn on_map(p: Vec3) -> bool {
    octagon(vec2(p.x - DOME.0.x, p.z - DOME.0.z), DOME.1) > -0.2
}

#[test]
fn la_cattedrale_si_attraversa_e_non_si_esce() {
    // dall'altare alla mappa camminando sempre dritti
    let mut w = World::depot(1);
    for _ in 0..1500 {
        w.step(&[super::Input { mv: Vec2::new(0.0, 1.0), ..Default::default() }]);
    }
    let p = w.players[0].pos;
    assert!(on_map(p) && p.z < DOME.0.z, "si è fermato in {p}");
    assert!(p.z > DOME.0.z + PEAKS - 0.1, "è entrato nei monti: {p}");
    // in qualunque verso si spinga, si resta in una sala
    for k in 0..400 {
        let q = Vec2::from_angle(k as f32 * 0.7) * (k as f32 * 0.15);
        let c = confine(vec3(q.x, 0.0, q.y));
        assert!(confine(c).distance(c) < 0.02, "{q} finisce in {c} e poi si sposta ancora");
    }
}
