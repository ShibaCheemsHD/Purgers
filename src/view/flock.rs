//! Le bestie dei miracoli, vere e in tre dimensioni: i Corvi con ali che battono penna per penna, le Locuste con
//! corazza e zampe da saltatrici. Hanno la stessa pelle e lo stesso tratto nero di tutto il resto.
use super::smith::Smith;
use super::{Mats, style};
use crate::sim::voxel::mat;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshTag;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Model {
    /// Corpo, testa, coda e artigli, col muso verso -z e gli artigli sull'origine.
    Crow,
    /// Metà ala dalla spalla al gomito e dal gomito alla punta: `true` è la destra.
    Inner(bool),
    Outer(bool),
    /// Una Locusta posata, una che vola, e un mucchio che corre.
    Locust,
    Flying,
    Heap,
    /// I pezzi di una Locusta vista da vicino: corpo con le zampe davanti, testa, zampe da salto piegate e distese, ali.
    Trunk,
    Head,
    Crouch,
    Kick,
    Wing(bool),
    /// Ciò che le mani tengono in prima persona (`charm.rs`), grande uno: tizzone, sassi, dente di roccia, grumo di sangue,
    /// pozza d'acido, e una canna d'organo che sale dall'origine.
    Coal,
    Stone(u8),
    Tooth,
    Clot,
    Ooze,
    Pipe,
    /// Un brandello di carne, lungo 1 verso l'alto: teso fra le mandibole e la ferita, o in bocca.
    Shred,
    /// Uno spicchio della lama dell'Onda, un pezzo di corda del Cappio, e le zolle: `true` ha l'erba sopra.
    Scythe,
    Cord,
    Clod(u8, bool),
}
const MODELS: [Model; 31] = [
    Model::Coal,
    Model::Stone(0),
    Model::Stone(1),
    Model::Stone(2),
    Model::Tooth,
    Model::Clot,
    Model::Ooze,
    Model::Pipe,
    Model::Crow,
    Model::Inner(false),
    Model::Inner(true),
    Model::Outer(false),
    Model::Outer(true),
    Model::Locust,
    Model::Flying,
    Model::Heap,
    Model::Trunk,
    Model::Head,
    Model::Crouch,
    Model::Kick,
    Model::Wing(false),
    Model::Wing(true),
    Model::Shred,
    Model::Scythe,
    Model::Cord,
    Model::Clod(0, false),
    Model::Clod(1, false),
    Model::Clod(2, false),
    Model::Clod(0, true),
    Model::Clod(1, true),
    Model::Clod(2, true),
];

/// Chi si vede in questo fotogramma. Chi disegna i miracoli lo riempie, `show` lo svuota.
#[derive(Resource, Default)]
pub struct Flock {
    mesh: HashMap<Model, Handle<Mesh>>,
    pub list: Vec<(Model, Transform)>,
    /// Come `list`, ma in mano a chi guarda: davanti a tutto.
    pub near: Vec<(Model, Transform)>,
    pool: HashMap<(Model, bool), Vec<Entity>>,
    /// Com'era girato ogni corvo al fotogramma prima: fra un gesto e l'altro non scatta.
    pub turns: HashMap<u32, Quat>,
}
#[derive(Component)]
pub struct Beast;

pub fn setup(mut flock: ResMut<Flock>, mut meshes: ResMut<Assets<Mesh>>) {
    for m in MODELS {
        let mesh = shape(m);
        if super::prova::tally() {
            eprintln!("{m:?}: {} triangoli", mesh.indices().map_or(0, |i| i.len() / 3));
        }
        flock.mesh.insert(m, meshes.add(mesh));
    }
}

/// La forma di un modello.
pub fn shape(m: Model) -> Mesh {
    let mut s = Smith::default();
    match m {
        Model::Scythe => return super::arsenal::scythe(),
        Model::Cord => return super::arsenal::cord(),
        Model::Clod(k, grass) => return super::arsenal::clod(k as usize, if grass { mat::GRASS } else { mat::PLOW }),
        Model::Crow => crow(&mut s),
        Model::Inner(right) => inner(&mut s, if right { 1.0 } else { -1.0 }),
        Model::Outer(right) => outer(&mut s, if right { 1.0 } else { -1.0 }),
        Model::Locust => locust(&mut s, false, true),
        Model::Flying => locust(&mut s, true, true),
        Model::Trunk => trunk(&mut s),
        Model::Head => head(&mut s),
        Model::Crouch => hind(&mut s, false),
        Model::Kick => hind(&mut s, true),
        Model::Wing(right) => wing(&mut s, if right { 1.0 } else { -1.0 }),
        Model::Coal | Model::Stone(_) | Model::Clot | Model::Ooze | Model::Tooth => {
            return lump(m);
        }
        Model::Pipe => {
            let shape = [vec2(0.0, 0.0), vec2(0.35, 0.0), vec2(1.0, 0.16), vec2(1.0, 0.95), vec2(1.18, 0.96), vec2(1.18, 1.0), vec2(0.80, 1.0), vec2(0.75, 0.90), vec2(0.0, 0.90)];
            s.turn(Vec3::ZERO, &shape, (0.0, TAU), 14, true, 0.0, mat::BRASS);
            // la bocca da cui suona
            s.bx(vec3(0.0, 0.27, 0.88), vec3(0.52, 0.045, 0.16), 0.0, mat::DARK);
        }
        Model::Shred => {
            let shape = [vec2(0.0, 0.0), vec2(0.8, 0.02), vec2(0.45, 0.35), vec2(0.5, 0.65), vec2(0.75, 0.95), vec2(0.0, 1.0)];
            s.turn(Vec3::ZERO, &shape, (0.0, TAU), 6, true, 0.0, mat::MUSCLE);
        }
        Model::Heap => {
            for k in 0..5 {
                let a = k as f32 * 2.4;
                let d = 0.26 * (k as f32).sqrt();
                let at = vec3(a.cos() * d, 0.03 * (k % 3) as f32, a.sin() * d * 1.3);
                let turn = Quat::from_rotation_y(0.5 * (k as f32 * 2.1).sin()) * Quat::from_rotation_x(0.25 * (k as f32 * 1.3).sin());
                let t = Transform::from_translation(at).with_rotation(turn).with_scale(Vec3::splat(1.10 + 0.10 * (k % 4) as f32));
                s.within(t, |s| locust(s, false, false));
            }
        }
    }
    s.done()
}

/// Un corpo tondo e irregolare di raggio uno: ognuno col suo materiale e le sue gobbe.
fn lump(m: Model) -> Mesh {
    use crate::sim::voxel::Grid;
    let (skin, seed, wild) = match m {
        Model::Coal => (mat::COAL, 1.0, 0.16),
        Model::Stone(k) => (mat::ROCK, 3.0 + k as f32 * 2.7, 0.20),
        Model::Tooth => (mat::ROCK, 5.0, 0.12),
        Model::Clot => (mat::MUSCLE, 2.0, 0.26),
        _ => (mat::BILE, 4.0, 0.06),
    };
    let shape = move |p: Vec3| -> (u8, f32) {
        // facce tagliate: la roccia non è una palla
        let q = p + Vec3::splat(seed);
        let wave = (q.x * 4.1 + seed).sin() * (q.y * 3.7).cos() + 0.6 * (q.z * 6.3 + q.x * 2.0).sin();
        let mut d = p.length() - 0.86 + wild * 0.45 * wave;
        if matches!(m, Model::Coal | Model::Stone(_)) {
            for k in 0..7 {
                let a = k as f32 * 2.4 + seed;
                let n = vec3(a.cos(), (a * 1.7).sin(), a.sin()).normalize();
                d = d.max(p.dot(n) - 0.66 - 0.12 * (a * 3.1).sin());
            }
        }
        if m == Model::Tooth {
            // una scheggia: larga sotto, a punta sopra
            let y = (p.y + 0.9) / 1.8;
            d = (p.xz().length() - 0.85 * (1.0 - y).max(0.0).powf(0.7) + wild * 0.5 * wave) * 0.7;
            d = d.max(-0.9 - p.y).max((p.x + p.z * 0.4).abs() - 0.62);
        }
        if m == Model::Ooze {
            // una pozza densa: bolle di ogni misura che si fondono una nell'altra
            for k in 0..9 {
                let a = k as f32 * 2.4;
                let c = vec3(a.cos(), 0.0, a.sin()) * (0.25 + 0.07 * k as f32) + Vec3::Y * (0.62 - 0.05 * k as f32);
                let e = p.distance(c) - 0.16 - 0.10 * (a * 5.3).sin().abs();
                let h = (0.5 + 0.5 * (d - e) / 0.16).clamp(0.0, 1.0);
                d = d + (e - d) * h - 0.16 * h * (1.0 - h);
            }
        }
        // nelle crepe del tizzone c'è ancora fuoco
        let crack = m == Model::Coal && (wave * 2.0 + (q.y * 9.0).sin() * 0.5).abs() < 0.42;
        // e il grumo ha le vene accese
        let vein = m == Model::Clot && (wave + (q.y * 7.0 + q.x * 3.0).sin() * 0.6).abs() < 0.16;
        (if crack { mat::EMBER } else if vein { mat::HEART } else { skin }, d)
    };
    let g = Grid::sculpt(Vec3::splat(-1.15), Vec3::splat(1.15), 0.095, shape);
    super::mesh::forged(&g, &|p| shape(p).1).unwrap()
}

/// Un corvo e una Locusta in mano: gli stessi pezzi, messi in un'altra lista.
pub fn perched(to: &mut Vec<(Model, Transform)>, root: Transform, w: Wings) {
    let mut f = Flock::default();
    f.crow(root, w);
    to.append(&mut f.list);
}
pub fn settled(to: &mut Vec<(Model, Transform)>, root: Transform, p: Poise) {
    let mut f = Flock::default();
    f.locust(root, p);
    to.append(&mut f.list);
}

/// Dove si attaccano le ali, nel sistema del corvo: spalla, e gomito visto dalla spalla.
const SHOULDER: Vec3 = vec3(0.10, 0.50, -0.14);
const ELBOW: f32 = 0.46;

fn crow(s: &mut Smith) {
    // il corpo è un fuso, petto in avanti
    let along = Transform::from_translation(vec3(0.0, 0.43, 0.0)).with_rotation(Quat::from_rotation_x(-PI / 2.0));
    s.within(along, |s| {
        let shape = [
            vec2(0.0, -0.44),
            vec2(0.055, -0.40),
            vec2(0.115, -0.22),
            vec2(0.165, 0.0),
            vec2(0.170, 0.14),
            vec2(0.135, 0.27),
            vec2(0.085, 0.36),
            vec2(0.0, 0.40),
        ];
        s.turn(Vec3::ZERO, &shape, (0.0, TAU), 9, true, 0.0, mat::DARK);
    });
    // testa, becco robusto e un po' aperto, occhi accesi
    let head = Transform::from_xyz(0.0, 0.52, -0.42).with_rotation(Quat::from_rotation_x(-PI / 2.0));
    s.within(head, |s| {
        let shape = [vec2(0.0, -0.13), vec2(0.075, -0.09), vec2(0.105, 0.0), vec2(0.080, 0.085), vec2(0.045, 0.115), vec2(0.0, 0.12)];
        s.turn(Vec3::ZERO, &shape, (0.0, TAU), 9, true, 0.0, mat::DARK);
    });
    let (root, tip) = (vec3(0.0, 0.53, -0.50), vec3(0.0, 0.475, -0.80));
    s.blade(&[(root, 0.050), (root.lerp(tip, 0.55) + Vec3::Y * 0.018, 0.036), (tip, 0.006)], Vec3::Y, 0.075, mat::BONE);
    s.blade(&[(root - Vec3::Y * 0.055, 0.040), (vec3(0.0, 0.430, -0.68), 0.008)], Vec3::Y, 0.040, mat::BONE);
    for x in [-1.0, 1.0] {
        s.bx(vec3(x * 0.082, 0.555, -0.475), vec3(0.020, 0.022, 0.024), 0.008, mat::EMBER);
        // gorgiera arruffata
        for k in 0..3 {
            let a = vec3(x * (0.05 + 0.035 * k as f32), 0.44 + 0.05 * k as f32, -0.34);
            s.blade(&[(a, 0.040), (a + vec3(x * 0.055, -0.07, 0.15), 0.006)], vec3(x, -0.4, 0.0), 0.022, mat::COAL);
        }
        // zampe distese in basso, artigli chiusi
        let (hip, heel) = (vec3(x * 0.075, 0.32, 0.06), vec3(x * 0.080, 0.09, -0.01));
        s.rod(hip, heel, 0.026, 6, mat::BONE);
        for d in [vec3(0.055, 0.0, -0.10), vec3(0.0, 0.0, -0.13), vec3(-0.055, 0.0, -0.10), vec3(0.0, 0.0, 0.10)] {
            let knuckle = heel + d * 0.75 + Vec3::Y * 0.015;
            s.blade(&[(heel, 0.018), (knuckle, 0.020), (heel + d + Vec3::NEG_Y * 0.10, 0.004)], d.cross(Vec3::Y), 0.030, mat::BONE);
        }
    }
    // coda a ventaglio
    for j in -2..=2i32 {
        let a = j as f32 * 0.17;
        let d = vec3(a.sin(), -0.10, a.cos());
        let root = vec3(j as f32 * 0.022, 0.44 - 0.006 * j.abs() as f32, 0.34);
        let m = if j % 2 == 0 { mat::DARK } else { mat::COAL };
        s.blade(&[(root, 0.030), (root + d * 0.34, 0.060), (root + d * 0.46, 0.030)], Vec3::Y, 0.022, m);
    }
}
/// Dalla spalla al gomito lungo x: osso, copritrici, e le penne corte dietro.
fn inner(s: &mut Smith, x: f32) {
    let to = vec3(x * ELBOW, 0.02, -0.04);
    s.blade(&[(vec3(0.0, 0.0, 0.05), 0.12), (to * 0.5 + Vec3::Z * 0.05, 0.115), (to + Vec3::Z * 0.04, 0.095)], Vec3::Y, 0.070, mat::DARK);
    for j in 0..6 {
        let k = j as f32 / 5.0;
        let root = Vec3::ZERO.lerp(to, k) + vec3(0.0, -0.008 - 0.004 * (j % 2) as f32, 0.10);
        let d = vec3(x * (0.02 + 0.16 * k), -0.03, 1.0);
        let m = if j % 2 == 0 { mat::DARK } else { mat::COAL };
        s.blade(&[(root, 0.045), (root + d * 0.24, 0.056), (root + d * (0.33 + 0.03 * k), 0.020)], Vec3::Y, 0.020, m);
    }
}
/// Dal gomito alla punta: la mano, e le penne lunghe aperte come dita.
fn outer(s: &mut Smith, x: f32) {
    let to = vec3(x * 0.34, 0.0, 0.03);
    s.blade(&[(vec3(0.0, 0.0, 0.0), 0.095), (to * 0.6, 0.075), (to, 0.030)], Vec3::Y, 0.055, mat::DARK);
    for j in 0..8 {
        let k = j as f32 / 7.0;
        let a = k.powf(0.9) * 1.42;
        let d = vec3(x * a.sin(), 0.02 + 0.05 * k, a.cos());
        let root = to * (0.10 + 0.88 * k) + vec3(0.0, -0.006 - 0.004 * (j % 2) as f32, 0.03 * (1.0 - k));
        let long = 0.40 + 0.26 * (k * 2.3).sin();
        let m = if j % 2 == 0 { mat::DARK } else { mat::COAL };
        s.blade(&[(root, 0.026), (root + d * long * 0.6, 0.050), (root + d * long, 0.010)], Vec3::Y, 0.018, m);
    }
}
/// Lunga due spanne: gobba a sella, ventre a fasce, cosce da saltatrice più alte della schiena. Muso verso -z, zampe a
/// terra sull'origine. Nel mucchio se ne vedono centinaia insieme: `fine` falso tiene solo la sagoma.
fn locust(s: &mut Smith, open: bool, fine: bool) {
    let mid = 0.085;
    // da qui y va verso la coda
    let along = Transform::from_xyz(0.0, mid, 0.0).with_rotation(Quat::from_rotation_x(PI / 2.0));
    s.within(along, |s| {
        if !fine {
            let belly = [vec2(0.0, 0.03), vec2(0.045, 0.04), vec2(0.036, 0.16), vec2(0.0, 0.27)];
            s.turn(Vec3::ZERO, &belly, (0.0, TAU), 5, true, 0.0, mat::DARK);
            let hump = [vec2(0.0, -0.085), vec2(0.060, -0.03), vec2(0.0, 0.07)];
            return s.turn(Vec3::ZERO, &hump, (0.0, TAU), 5, true, 0.0, mat::HAY);
        }
        let ring = [0.044, 0.046, 0.040, 0.030, 0.016, 0.0];
        for k in 0..5 {
            let y = 0.03 + 0.048 * k as f32;
            let shape = [vec2(0.0, y), vec2(ring[k], y), vec2(ring[k + 1], y + 0.048), vec2(0.0, y + 0.049)];
            s.turn(Vec3::ZERO, &shape, (0.0, TAU), 6, true, 0.0, if k % 2 == 0 { mat::DARK } else { mat::HAY });
        }
        let hump = [vec2(0.0, -0.085), vec2(0.040, -0.08), vec2(0.062, -0.02), vec2(0.052, 0.05), vec2(0.0, 0.06)];
        s.turn(Vec3::ZERO, &hump, (0.0, TAU), 7, true, 0.0, mat::HAY);
    });
    // il muso scende dritto, da cavallo
    let face = Transform::from_xyz(0.0, mid + 0.020, -0.105).with_rotation(Quat::from_rotation_x(-2.55));
    s.within(face, |s| {
        let shape = [vec2(0.0, -0.040), vec2(0.036, -0.028), vec2(0.040, 0.012), vec2(0.022, 0.075), vec2(0.0, 0.085)];
        s.turn(Vec3::ZERO, if fine { &shape } else { &shape[1..4] }, (0.0, TAU), if fine { 6 } else { 4 }, true, 0.0, mat::BRASS);
    });
    for x in [-1.0, 1.0] {
        s.bx(vec3(x * 0.036, mid + 0.030, -0.120), vec3(0.012, 0.018, 0.014), if fine { 0.008 } else { 0.0 }, mat::EMBER);
        let root = vec3(x * 0.014, mid + 0.050, -0.130);
        if fine {
            s.blade(&[(root, 0.006), (root + vec3(x * 0.05, 0.075, -0.09), 0.003)], Vec3::X, 0.007, mat::DARK);
        }
        // in volo le cosce restano indietro distese, a terra stanno piegate sopra la schiena
        let hip = vec3(x * 0.050, mid, 0.03);
        let (knee, foot) = if open {
            (vec3(x * 0.105, mid + 0.060, 0.20), vec3(x * 0.090, mid - 0.055, 0.36))
        } else {
            (vec3(x * 0.120, mid + 0.150, 0.15), vec3(x * 0.140, 0.0, 0.25))
        };
        s.blade(&[(hip, 0.020), (hip.lerp(knee, 0.35), 0.036), (knee, 0.012)], Vec3::X, 0.034, mat::HAY);
        s.blade(&[(knee, 0.012), (foot, 0.006)], Vec3::X, 0.016, mat::BRASS);
        for z in if fine { &[-0.07, 0.0][..] } else { &[-0.03] } {
            let elbow = vec3(x * 0.090, mid + 0.010, z - 0.02);
            s.blade(&[(vec3(x * 0.04, mid - 0.02, *z), 0.009), (elbow, 0.010), (vec3(x * 0.125, 0.0, z - 0.05), 0.004)], Vec3::Z, 0.012, mat::BRASS);
        }
        let root = vec3(x * 0.022, mid + 0.055, 0.0);
        if open {
            // due paia a V, alte e all'indietro
            for (d, w) in [(vec3(x * 0.190, 0.130, 0.080), 0.030), (vec3(x * 0.150, 0.085, 0.200), 0.050)] {
                s.blade(&[(root, 0.010), (root + d * 0.65, w), (root + d, 0.008)], vec3(-x * 0.4, 1.0, 0.0), 0.007, mat::BONE);
            }
        } else {
            s.blade(&[(root, 0.020), (root + vec3(x * 0.016, 0.0, 0.16), 0.036), (root + vec3(x * 0.004, -0.03, 0.31), 0.008)], vec3(x * 1.2, 1.0, 0.0), 0.010, mat::BONE);
        }
    }
}

/// Altezza della schiena, attacco del collo, delle zampe da salto e delle ali.
const MID: f32 = 0.085;
const NECK: Vec3 = vec3(0.0, MID + 0.018, -0.075);
const HIP: Vec3 = vec3(0.0, MID, 0.03);
const BACK: Vec3 = vec3(0.0, MID + 0.058, -0.01);
/// Addome a fasce che si restringe, torace gobbo, astucci delle ali chiusi, e quattro zampe a uncino piantate a terra.
fn trunk(s: &mut Smith) {
    let along = Transform::from_xyz(0.0, MID, 0.0).with_rotation(Quat::from_rotation_x(PI / 2.0));
    s.within(along, |s| {
        let ring = [0.047, 0.050, 0.046, 0.038, 0.028, 0.017, 0.0];
        for k in 0..6 {
            let y = 0.02 + 0.044 * k as f32;
            // ogni fascia sormonta la seguente: di profilo si vedono gli scalini
            let shape = [vec2(0.0, y), vec2(ring[k] + 0.004, y), vec2(ring[k + 1], y + 0.046), vec2(0.0, y + 0.047)];
            s.turn(Vec3::ZERO, &shape, (0.0, TAU), 7, true, 0.0, if k % 2 == 0 { mat::DARK } else { mat::HAY });
        }
        let hump = [vec2(0.0, -0.085), vec2(0.042, -0.08), vec2(0.066, -0.025), vec2(0.056, 0.045), vec2(0.0, 0.06)];
        s.turn(Vec3::ZERO, &hump, (0.0, TAU), 8, true, 0.0, mat::HAY);
    });
    // la cresta del collare
    s.blade(&[(vec3(0.0, MID + 0.050, -0.085), 0.030), (vec3(0.0, MID + 0.078, -0.02), 0.040), (vec3(0.0, MID + 0.052, 0.06), 0.006)], Vec3::Y, 0.022, mat::BRASS);
    for x in [-1.0, 1.0] {
        let root = vec3(x * 0.026, MID + 0.052, 0.015);
        s.blade(&[(root, 0.018), (root + vec3(x * 0.014, 0.002, 0.13), 0.030), (root + vec3(x * 0.002, -0.022, 0.27), 0.008)], vec3(x * 1.4, 1.0, 0.0), 0.012, mat::BONE);
        for (z, ahead) in [(-0.065, -0.085), (-0.005, 0.015)] {
            let hip = vec3(x * 0.045, MID - 0.018, z);
            let knee = vec3(x * 0.115, MID + 0.045, z + ahead * 0.55);
            let foot = vec3(x * 0.135, -0.012, z + ahead);
            s.blade(&[(hip, 0.013), (knee, 0.012)], Vec3::Z, 0.018, mat::HAY);
            s.blade(&[(knee, 0.011), (foot, 0.004)], Vec3::Z, 0.013, mat::BRASS);
        }
    }
}
/// La testa col collo sull'origine: fronte alta da cavallo, occhi accesi, antenne, e due mandibole che sporgono.
fn head(s: &mut Smith) {
    let face = Transform::from_xyz(0.0, 0.002, -0.036).with_rotation(Quat::from_rotation_x(-2.60));
    s.within(face, |s| {
        let shape = [vec2(0.0, -0.046), vec2(0.040, -0.032), vec2(0.046, 0.012), vec2(0.028, 0.078), vec2(0.0, 0.088)];
        s.turn(Vec3::ZERO, &shape, (0.0, TAU), 8, true, 0.0, mat::BRASS);
    });
    for x in [-1.0, 1.0] {
        s.bx(vec3(x * 0.040, 0.018, -0.048), vec3(0.014, 0.022, 0.017), 0.009, mat::EMBER);
        let root = vec3(x * 0.016, 0.040, -0.058);
        s.blade(&[(root, 0.006), (root + vec3(x * 0.045, 0.070, -0.07), 0.004), (root + vec3(x * 0.085, 0.085, -0.02), 0.002)], Vec3::X, 0.007, mat::DARK);
        let gum = vec3(x * 0.026, -0.052, -0.066);
        s.blade(&[(gum, 0.014), (gum + vec3(x * 0.012, -0.030, -0.018), 0.012), (gum + vec3(-x * 0.020, -0.056, -0.020), 0.003)], Vec3::Z, 0.016, mat::DARK);
    }
}
/// Le due zampe da salto con le anche sull'origine: piegate più alte della schiena, o distese all'indietro.
fn hind(s: &mut Smith, kick: bool) {
    for x in [-1.0, 1.0] {
        let hip = vec3(x * 0.050, 0.0, 0.0);
        let (knee, foot) = if kick {
            (vec3(x * 0.095, 0.020, 0.185), vec3(x * 0.080, -0.055, 0.370))
        } else {
            (vec3(x * 0.120, 0.150, 0.120), vec3(x * 0.145, -0.095, 0.215))
        };
        s.blade(&[(hip, 0.022), (hip.lerp(knee, 0.35), 0.042), (knee, 0.014)], Vec3::X, 0.038, mat::HAY);
        s.blade(&[(knee, 0.013), (foot, 0.006)], Vec3::X, 0.017, mat::BRASS);
        // la sega di spine lungo lo stinco
        for k in 1..4 {
            let p = knee.lerp(foot, 0.22 * k as f32);
            let back = (foot - knee).normalize().cross(Vec3::X * x).normalize() * x;
            s.blade(&[(p, 0.007), (p - back * 0.030 + (foot - knee) * 0.05, 0.001)], Vec3::X, 0.006, mat::DARK);
        }
    }
}
/// Un paio di ali da una parte, distese di lato con la radice sull'origine.
fn wing(s: &mut Smith, x: f32) {
    for (d, w, m) in [(vec3(x * 0.30, 0.012, 0.02), 0.030, mat::HAY), (vec3(x * 0.25, 0.0, 0.13), 0.062, mat::BONE)] {
        s.blade(&[(vec3(x * 0.02, 0.0, 0.0), 0.010), (d * 0.45, w * 0.85), (d * 0.78, w), (d, 0.010)], Vec3::Y, 0.007, m);
    }
}

/// Come sta una Locusta in un certo istante.
#[derive(Default)]
pub struct Poise {
    /// Testa: positivo la china verso ciò che mangia.
    pub nod: f32,
    /// Zampe da salto distese, e quanto sono alzate le anche.
    pub kick: bool,
    pub hip: f32,
    /// Quanto sono aperte le ali, 0..1, e a che punto è il battito in radianti.
    pub open: f32,
    pub beat: f32,
}

/// Un corvo con le ali in una certa posa. `root` lo mette al suo posto con gli artigli sull'origine.
pub struct Wings {
    /// Alzata di braccio e mano, in radianti: positivo è su.
    pub arm: f32,
    pub hand: f32,
    /// Quanto sono raccolte all'indietro, 0..1.
    pub fold: f32,
}
impl Flock {
    /// Rende dove finiscono le mandibole.
    pub fn locust(&mut self, root: Transform, p: Poise) -> Vec3 {
        self.list.push((Model::Trunk, root));
        let head = root * Transform::from_translation(NECK).with_rotation(Quat::from_rotation_x(-p.nod));
        self.list.push((Model::Head, head));
        let hind = root * Transform::from_translation(HIP).with_rotation(Quat::from_rotation_x(p.hip));
        self.list.push((if p.kick { Model::Kick } else { Model::Crouch }, hind));
        if p.open > 0.08 {
            for (right, x) in [(false, -1.0), (true, 1.0)] {
                let turn = Quat::from_rotation_z(x * p.beat) * Quat::from_rotation_y(-x * 1.15 * (1.0 - p.open));
                let t = Transform::from_translation(BACK).with_rotation(turn).with_scale(vec3(0.4 + 0.6 * p.open, 1.0, 1.0));
                self.list.push((Model::Wing(right), root * t));
            }
        }
        head.transform_point(vec3(0.0, -0.10, -0.085))
    }
    pub fn crow(&mut self, root: Transform, w: Wings) {
        self.list.push((Model::Crow, root));
        for (right, x) in [(false, -1.0), (true, 1.0)] {
            let lift = |a: f32| Quat::from_rotation_z(x * a);
            let sweep = |a: f32| Quat::from_rotation_y(-x * a);
            let arm = root
                * Transform::from_translation(SHOULDER * vec3(x, 1.0, 1.0))
                    .with_rotation(lift(w.arm) * sweep(0.55 * w.fold));
            self.list.push((Model::Inner(right), arm));
            let hand = arm
                * Transform::from_xyz(x * ELBOW * 0.94, 0.012, -0.03).with_rotation(lift(w.hand) * sweep(1.15 * w.fold));
            self.list.push((Model::Outer(right), hand));
        }
    }
}

pub fn show(mut cmd: Commands, mut flock: ResMut<Flock>, mats: Res<Mats>, mut all: Query<(&mut Transform, &mut Visibility), With<Beast>>) {
    let flock = &mut *flock;
    let mut used: HashMap<(Model, bool), usize> = HashMap::new();
    let all_of = flock.list.drain(..).map(|a| (a, false)).chain(flock.near.drain(..).map(|a| (a, true)));
    for ((m, t), mine) in all_of {
        let k = used.entry((m, mine)).or_default();
        let pool = flock.pool.entry((m, mine)).or_default();
        match pool.get(*k) {
            Some(e) => {
                if let Ok((mut q, mut v)) = all.get_mut(*e) {
                    *q = t;
                    v.set_if_neq(Visibility::Inherited);
                }
            }
            None => {
                let look = (Mesh3d(flock.mesh[&m].clone()), MeshMaterial3d(mats.0.clone()), MeshTag::new(if mine { style::OWN } else { style::ANGEL }));
                pool.push(cmd.spawn((Beast, look, NotShadowCaster, t, Visibility::Inherited)).id());
            }
        }
        *k += 1;
    }
    for (m, pool) in &flock.pool {
        for e in &pool[used.get(m).copied().unwrap_or(0)..] {
            if let Ok((_, mut v)) = all.get_mut(*e) {
                v.set_if_neq(Visibility::Hidden);
            }
        }
    }
}
