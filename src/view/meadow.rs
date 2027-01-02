//! Ciò che cresce per terra, disegnato a riquadri di otto metri attorno a chi guarda. Da vicino ogni pianta è la sua,
//! più in là ce n'è una ogni due, e in fondo resta la massa del campo. Un riquadro si rifà quando qualcosa lo calpesta.
use super::mesh::Buf;
use super::real::LEAFY;
use super::skin::Skin;
use super::{Look, Mats, View, afar, style};
use crate::sim::World as Sim;
use crate::sim::meadow::{BURNT, CUT, Crop, FLAT, TILE, TILES};
use crate::sim::soil::{GRAIN, HALF, PATCHES, lump};
use crate::sim::voxel::{hash3, mat};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

/// Metri entro cui vale ogni dettaglio; oltre l'ultimo la nebbia ha già coperto tutto. Al dettaglio basso si accorciano.
const FULL: [f32; 3] = [30.0, 60.0, 112.0];
/// Prima di cambiare dettaglio si aspetta di essersi allontanati un po' di più.
const SLACK: f32 = 5.0;
const SIDE: f32 = TILE as f32 * GRAIN;

#[derive(Component)]
pub struct Tuft;

#[derive(Default)]
pub struct Sown {
    epoch: Option<u32>,
    /// Ogni riquadro in vista: dettaglio, revisione, oggetto.
    tiles: HashMap<usize, (usize, u32, Option<Entity>)>,
    /// Riquadri cambiati già pronti che aspettano gli altri dello stesso colpo, e da quanti fotogrammi.
    held: HashMap<usize, (usize, u32, Option<Mesh>)>,
    wait: u32,
}

pub fn grow(
    mut cmd: Commands,
    mut view: ResMut<View>,
    (look, opts): (Res<Look>, Res<super::opts::Opts>),
    mats: Res<Mats>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut sown: Local<Sown>,
    mut lawn: ResMut<Lawn>,
    old: Query<Entity, With<Tuft>>,
) {
    if sown.epoch != Some(view.epoch) {
        *sown = Sown { epoch: Some(view.epoch), ..default() };
        old.iter().for_each(|e| cmd.entity(e).despawn());
        // quelli attorno all'arrivo li ha già fatti il caricamento
        for (k, level, m) in std::mem::take(&mut view.first.lawn) {
            let e = m.map(|m| cmd.spawn(sod(&mats, m)).id());
            sown.tiles.insert(k, (level, view.sim.meadow.revs[k], e));
        }
    }
    let sim = &view.sim;
    if sim.meadow.cells.is_empty() {
        lawn.0 = None;
        return;
    }
    let reach = FULL.map(|r| r * super::tier::tier(&opts).grass);
    let eye = look.eye().xz();
    let away = |k: usize| away(k, eye);
    let sown = &mut *sown;
    sown.tiles.retain(|k, t| {
        let keep = away(*k) < reach[2] + 2.0 * SLACK || rim(*k, eye) < RIM + 2.0 * SLACK;
        if let Some(e) = t.2.filter(|_| !keep) {
            cmd.entity(e).despawn();
        }
        keep
    });
    // chi manca, chi è cambiato, chi va visto meglio o peggio: prima i più vicini
    let at = |v: f32| (((v + HALF) / SIDE).floor().max(0.0) as usize).min(TILES - 1);
    let mut todo: Vec<(f32, usize, usize)> = vec![];
    let wide = reach[2].max(RIM + afar::SIDE);
    for z in at(eye.y - wide)..=at(eye.y + wide) {
        for x in at(eye.x - wide)..=at(eye.x + wide) {
            let k = x + z * TILES;
            let d = away(k);
            if d > reach[2] && rim(k, eye) > RIM {
                continue;
            }
            let want = reach.iter().filter(|r| d > **r).count();
            match sown.tiles.get(&k) {
                None => todo.push((d, k, want)),
                Some((now, rev, _)) => {
                    let far = want > *now && d < reach[*now] + SLACK;
                    let level = if far { *now } else { want };
                    // una scia lontana può aspettare
                    let new = *rev != sim.meadow.revs[k];
                    if level != *now || new {
                        todo.push((d + if new { 0.0 } else { 20.0 }, k, level));
                    }
                }
            }
        }
    }
    todo.sort_by(|a, b| a.0.total_cmp(&b.0));
    // un poco per volta, a tempo; di più dopo un salto o un volo veloce: se no per un attimo il campo finisce a zig zag
    // dove finiscono i riquadri pronti
    let bare = todo.iter().filter(|t| !sown.tiles.contains_key(&t.1)).count();
    let revs = &sim.meadow.revs;
    todo.retain(|(_, k, level)| sown.held.get(k).is_none_or(|h| (h.0, h.1) != (*level, revs[*k])));
    let made = super::load::spell("erba", &todo, if bare > 30 { 7.0 } else { 2.5 }, |(_, k, level)| tile(sim, *k, *level));
    // un colpo grande cambia molti riquadri: si scambiano tutti insieme, uno alla volta si vedrebbero i quadrati
    let hit = |k: &usize| sown.tiles.get(k).is_some_and(|t| t.1 != revs[*k]);
    let late = todo[made.len()..].iter().any(|t| hit(&t.1));
    let done: Vec<_> = todo.into_iter().zip(made).collect();
    let mut ready = vec![];
    for ((_, k, level), m) in done {
        if hit(&k) {
            sown.held.insert(k, (level, revs[k], m));
        } else {
            sown.held.remove(&k);
            ready.push((k, level, revs[k], m));
        }
    }
    sown.wait = if late && !sown.held.is_empty() { sown.wait + 1 } else { 0 };
    if !late || sown.wait > 10 {
        sown.wait = 0;
        ready.extend(sown.held.drain().map(|(k, (level, rev, m))| (k, level, rev, m)));
    }
    for (k, level, rev, m) in ready {
        let was = sown.tiles.get(&k).and_then(|t| t.2);
        let e = match (m, was) {
            (Some(m), Some(e)) => {
                cmd.entity(e).insert(Mesh3d(meshes.add(m)));
                Some(e)
            }
            (Some(m), None) => {
                Some(cmd.spawn(sod(&mats, meshes.add(m))).id())
            }
            (None, Some(e)) => {
                cmd.entity(e).despawn();
                None
            }
            (None, None) => None,
        };
        sown.tiles.insert(k, (level, rev, e));
    }
    // dove manca ancora un riquadro, il campo finto lontano resta al suo posto
    let mut ready = vec![true; afar::ROW * afar::ROW];
    for k in 0..TILES * TILES {
        if !sown.tiles.contains_key(&k) {
            ready[over(k)] = false;
        }
    }
    lawn.0 = Some(ready);
}
/// Su quali riquadri lontani (vedi `afar`) ogni campo vero è già al suo posto; `None` dove non ci sono campi.
/// Senza aspettarlo, chi scende in volo vede per un attimo la terra verde al posto del grano.
#[derive(Resource, Default)]
pub struct Lawn(Option<Vec<bool>>);
impl Lawn {
    pub fn ready(&self, k: usize) -> bool {
        self.0.as_ref().is_none_or(|r| r[k])
    }
    pub fn wipe(&mut self) {
        self.0 = Some(vec![false; afar::ROW * afar::ROW]);
    }
}
/// Fin qui, misurati sul riquadro lontano che li contiene, i campi alti hanno almeno la loro coperta (dettaglio 3).
const RIM: f32 = afar::NEAR.0 + 20.0;
/// Il riquadro lontano che contiene un riquadro di prato.
fn over(k: usize) -> usize {
    let p = (vec2((k % TILES) as f32, (k / TILES) as f32) + 0.5) * SIDE / afar::SIDE;
    (p.x as usize).min(afar::ROW - 1) + (p.y as usize).min(afar::ROW - 1) * afar::ROW
}
fn rim(k: usize, eye: Vec2) -> f32 {
    afar::gap(over(k), eye)
}
/// Oltre l'ultimo dettaglio: solo il tetto dei campi alti, a caselle di un metro, coi fianchi dove finiscono.
fn cover(sim: &Sim, k: usize) -> Option<Mesh> {
    let mut b = Buf::default();
    let (x0, z0) = (k % TILES * TILE, k / TILES * TILE);
    let what = |x: i32, z: i32| {
        let c = |i: i32| vec2((x + i % 2) as f32 + 0.5, (z + i / 2) as f32 + 0.5) * GRAIN - HALF;
        (0..4).find_map(|i| afar::crop(sim, c(i)))
    };
    for z in (z0..z0 + TILE).step_by(2) {
        for x in (x0..x0 + TILE).step_by(2) {
            let (x, z) = (x as i32, z as i32);
            let Some((m, h)) = what(x, z) else { continue };
            let leaves = if m == mat::PETAL { 0.48 } else { 0.0 };
            let ring = [(0, 0), (0, 2), (2, 2), (2, 0)].map(|(i, j)| {
                let at = vec2((x + i) as f32, (z + j) as f32) * GRAIN - HALF;
                sim.soil.on(vec3(at.x, 0.0, at.y))
            });
            let n = (ring[1] - ring[3]).cross(ring[2] - ring[0]).normalize_or(Vec3::Y);
            let n = n * n.y.signum();
            let mut quad = |v: [Vec3; 4]| {
                let first = b.pos.len() as u32;
                for p in v {
                    b.vertex(p, n, [m, if leaves > 0.0 { mat::STALK } else { m }, 0], [leaves, 0.0], 0.62, 0.0);
                    // niente vento quaggiù (vedi `land` in afar.rs)
                    b.torn.last_mut().unwrap()[1] = 0.0;
                }
                b.idx.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
            };
            let up = Vec3::Y * h;
            quad(ring.map(|p| p + up));
            for (i, (dx, dz)) in [(-2, 0), (0, 2), (2, 0), (0, -2)].into_iter().enumerate() {
                if what(x + dx, z + dz).is_none_or(|o| o.0 != m) {
                    let (a, c) = (ring[i], ring[(i + 1) % 4]);
                    quad([a + up, a, c, c + up]);
                }
            }
        }
    }
    b.mesh()
}

fn sod(mats: &Mats, m: Handle<Mesh>) -> impl Bundle {
    (Tuft, Mesh3d(m), MeshMaterial3d::<Skin>(mats.0.clone()), style::Bare, NotShadowCaster, Transform::default())
}
fn away(k: usize, eye: Vec2) -> f32 {
    ((vec2((k % TILES) as f32, (k / TILES) as f32) + 0.5) * SIDE - HALF).distance(eye)
}
/// I riquadri da avere già pronti attorno a chi arriva: numero, dettaglio.
pub fn around(sim: &Sim, eye: Vec2, grass: f32) -> Vec<(usize, usize)> {
    if sim.meadow.cells.is_empty() {
        return vec![];
    }
    let reach = FULL.map(|r| r * grass);
    let all = (0..TILES * TILES).map(|k| (k, away(k, eye))).filter(|(k, d)| *d <= reach[2] || rim(*k, eye) <= RIM);
    all.map(|(k, d)| (k, reach.iter().filter(|r| d > **r).count())).collect()
}
/// Un riquadro intero.
pub fn tile(sim: &Sim, k: usize, level: usize) -> Option<Mesh> {
    if level == FULL.len() {
        return cover(sim, k);
    }
    let mut b = Buf::default();
    let (x0, z0) = (k % TILES * TILE, k / TILES * TILE);
    let cell = |x: usize, z: usize| {
        if x < PATCHES && z < PATCHES { sim.meadow.cells[x + z * PATCHES] } else { 0 }
    };
    for z in z0..z0 + TILE {
        for x in x0..x0 + TILE {
            let c = cell(x, z);
            if c == 0 {
                if level < 2 {
                    wild(&mut b, sim, x, z, level);
                }
                continue;
            }
            let crop = Crop::of(c);
            let mid = vec2(x as f32 + 0.5, z as f32 + 0.5) * GRAIN - HALF;
            let h = |s: u32| hash3(IVec3::new(x as i32, z as i32, 7), s);
            if c & BURNT != 0 {
                if level < 2 {
                    let p = sim.soil.bare_on(vec3(mid.x + h(1) * 0.3 - 0.15, 0.0, mid.y + h(2) * 0.3 - 0.15));
                    spikes(&mut b, p, 0.10 + 0.16 * h(3), 0.05, mat::SCORCH, 2, h(4) * TAU, 0.5);
                }
                continue;
            }
            let run = sim.soil.paint[x + z * PATCHES][1] as f32 / 256.0 * PI;
            let side = Vec2::from_angle(run).perp();
            // chi sta in fila si mette proprio sulla fila
            let step = crop.rows();
            let mid = if step > 0.0 {
                let s = mid.dot(side);
                mid + side * (((s / step).floor() + 0.5) * step - s)
            } else {
                mid
            };
            let p = sim.soil.bare_on(vec3(mid.x, 0.0, mid.y));
            let flat = c & FLAT != 0;
            if c & CUT != 0 {
                // dove non c'era un ciuffo non restano gambi: un prato rado, tagliato, diventava un tappeto fitto di stoppia verde
                let thin = matches!(crop, Crop::Grass | Crop::Fern | Crop::Dead) && h(9) > 0.30 + 1.1 * if crop == Crop::Fern { 0.6 } else { thick(mid) };
                if level < 2 && !thin && !sim.soil.torn(mid) {
                    let m = if matches!(crop, Crop::Wheat | Crop::Stubble | Crop::Dead) { mat::WHEAT } else { mat::STALK };
                    spikes(&mut b, p, 0.13, 0.05, m, 3 - level, h(4) * TAU, 0.3);
                }
                continue;
            }
            match crop {
                Crop::Wheat => {
                    mass(&mut b, sim, x, z, crop, mat::WHEAT, 0.66, level, &cell);
                    if level < 2 && !flat {
                        for i in 0..[6, 2][level] {
                            let q = p + vec3(h(10 + i) - 0.5, 0.0, h(20 + i) - 0.5) * 0.55;
                            ear(&mut b, q, 0.78 + 0.26 * h(30 + i), h(40 + i) * TAU, [1.0, 2.4][level]);
                        }
                    }
                }
                Crop::Grass | Crop::Fern | Crop::Dead => {
                    let m = match crop {
                        Crop::Dead => mat::HAY,
                        _ => mat::STALK,
                    };
                    // ogni due caselle, e oltre la metà campo solo le più alte
                    if level == 2 && h(5) < 0.72 || level == 1 && h(5) < 0.35 {
                        continue;
                    }
                    let k: f32 = [1.0, 1.35, 1.9][level];
                    // a macchie, alte e fitte in mezzo e rade attorno: una pianta per casella sembrerebbe un orto
                    let many = if crop == Crop::Fern { 0.6 } else { thick(mid) };
                    if h(9) > 0.30 + 1.1 * many {
                        continue;
                    }
                    let tall = crop.tall() * (0.45 + 0.35 * h(3) + 0.75 * many * h(7)) * if flat { 0.3 } else { 1.0 };
                    let q = mid + vec2(h(1) - 0.5, h(2) - 0.5) * GRAIN * 1.5;
                    let q = sim.soil.on(vec3(q.x, 0.0, q.y));
                    if crop == Crop::Fern {
                        fronds(&mut b, q, tall * k.min(1.2), h(4) * TAU, if level == 0 { 6 } else { 4 }, k);
                    } else if level == 0 && !flat {
                        blades(&mut b, q, tall, 0.006 + 0.005 * h(6), m, 7, h(4) * TAU);
                        if many > 0.5 && h(8) < 0.5 {
                            blades(&mut b, q + vec3(h(10) - 0.5, 0.0, h(11) - 0.5) * 0.25, tall * 0.7, 0.007, m, 6, h(12) * TAU);
                        }
                        if h(13) < 0.10 {
                            stems(&mut b, q, tall * 1.5, 3, h(4) * TAU);
                        }
                    } else {
                        spikes(&mut b, q, tall, 0.034 * k * 1.3, m, [5, 5, 3][level], h(4) * TAU, if flat { 1.3 } else { 0.42 });
                    }
                }
                Crop::Stubble => {
                    if level < 2 {
                        // steli tagliati corti, sottili; qualcuno manca
                        if h(9) < 0.22 {
                            continue;
                        }
                        let q = p + vec3(h(1) - 0.5, 0.0, h(2) - 0.5) * 0.22;
                        spikes(&mut b, q, 0.07 + 0.09 * h(3), [0.006, 0.035][level], mat::HAY, [8, 2][level], h(4) * TAU, 0.45);
                    }
                }
                Crop::Corn => {
                    if h(5) < [0.14, 0.14, 0.40][level] {
                        continue;
                    }
                    let q = p + vec3(h(1) - 0.5, 0.0, h(2) - 0.5) * 0.20;
                    corn(&mut b, q, crop.tall() * (0.86 + 0.22 * h(3)), h(4) * TAU, level, flat);
                }
                Crop::Sun => {
                    if h(5) < [0.42, 0.42, 0.62][level] {
                        continue;
                    }
                    let q = p + vec3(h(1) - 0.5, 0.0, h(2) - 0.5) * 0.18;
                    // tutti voltati dalla stessa parte, come sempre
                    let face = 0.6 + sim.shift.as_ref().map_or(0.0, |s| s.zone.seed as f32) + 0.35 * (h(6) - 0.5);
                    sunflower(&mut b, q, crop.tall() * (0.84 + 0.26 * h(3)), face, level, flat);
                }
                Crop::Vine => {
                    let along = Vec2::from_angle(run);
                    vine(&mut b, sim, mid, along, level, flat, &h);
                }
                Crop::Greens => {
                    if level == 2 && h(5) < 0.5 {
                        continue;
                    }
                    cabbage(&mut b, p, 0.21 + 0.06 * h(3), h(4) * TAU, level, flat);
                }
                Crop::Reed => {
                    let tall = crop.tall() * (0.75 + 0.45 * h(3)) * if flat { 0.25 } else { 1.0 };
                    spikes(&mut b, p, tall, [0.022, 0.05, 0.10][level], mat::STALK, [8, 4, 2][level], h(4) * TAU, if flat { 1.4 } else { 0.22 });
                    if level < 2 && !flat && h(6) > 0.5 {
                        // la mazza sta in cima al suo stelo
                        let top = p + vec3(0.05, tall * 0.86, 0.02);
                        rod(&mut b, p, top, 0.006, mat::STALK, tall * 0.86);
                        pole(&mut b, top, top + vec3(0.012, 0.17, 0.0), 0.017, mat::LEATHER, [tall * 0.86; 2]);
                    }
                }
                Crop::None | Crop::Olives => {}
            }
        }
    }
    b.mesh()
}

/// Quanto è secco e quanto è nudo il prato in un punto: gli stessi conti di `floor_at` in `skin.wesl`, così il ciuffo è del
/// colore dell'erba che ha sotto e sulla terra nuda non cresce.
fn bare(g: Vec2) -> (f32, f32) {
    let hash = |x: f32, y: f32| {
        let (x, y) = ((x as i32 + 100_000) as u32, (y as i32 + 100_000) as u32);
        let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263);
        h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        ((h ^ (h >> 16)) & 65_535) as f32 / 65_535.0
    };
    let noise = |p: Vec2| {
        let i = p.floor();
        let f = p - i;
        let f = f * f * (3.0 - 2.0 * f);
        let row = |y: f32| hash(i.x, i.y + y) * (1.0 - f.x) + hash(i.x + 1.0, i.y + y) * f.x;
        row(0.0) * (1.0 - f.y) + row(1.0) * f.y
    };
    let rag = (noise(g * 1.9 + 9.0) - 0.5) * 0.17;
    let wide = noise(g * 0.021 + 40.0) * 0.45 + noise(g * 0.083 + 3.0) * 0.33 + noise(g * 0.41 + 14.0) * 0.22;
    (wide + rag, noise(g * 0.13 + 70.0) * 0.55 + noise(g * 0.52 + 8.0) * 0.45 + rag)
}
/// Quanto è fitto ciò che cresce da solo: a macchie larghe qualche metro, con dentro ciuffi stretti. Mai sparso uguale.
fn thick(at: Vec2) -> f32 {
    let (wide, close) = (lump(at / 6.5, 611), lump(at / 1.4, 612));
    ((wide - 0.32) * 2.6).clamp(0.0, 1.0) * ((close - 0.32) * 3.2).clamp(0.0, 1.0)
}
/// Ciò che sta per terra dove non è seminato niente: erba a macchie, erbacce, fiori, sassi, zolle e rametti. Ogni cosa sta
/// dove avrebbe motivo di stare (`Soil::why`): sassi sotto la roccia, foglie larghe dove è umido, poco dove si passa.
fn wild(b: &mut Buf, sim: &Sim, x: usize, z: usize, level: usize) {
    let skin = sim.soil.paint[x + z * PATCHES][0];
    let corner = vec2(x as f32, z as f32) * GRAIN - HALF;
    let h = |s: u32| hash3(IVec3::new(x as i32, z as i32, 9), s);
    let mid = corner + Vec2::splat(GRAIN * 0.5);
    // sulla terra appena smossa, e sopra la bocca di una galleria, non cresce niente
    if sim.soil.torn(mid) {
        return;
    }
    let [damp, rock, trod, rich] = sim.soil.why(mid);
    // a ridosso di muri e tronchi nessuno falcia e nessuno passa: lì l'erba è fitta e alta. Proprio al piede e dentro le case no
    let [wall, trunk, ..] = sim.soil.near(mid);
    let lee = if wall > 0.93 { 0.0 } else { ((wall - 0.25) * 3.0).max((trunk - 0.35) * 2.2).clamp(0.0, 1.0) };
    if level == 0 {
        litter(b, sim, corner, skin, [damp, rock, trod], wall.min(1.94 - wall).max(0.0), &h);
    }
    let often = match skin {
        mat::GRASS | 0 => 1.0,
        mat::LITTER => 0.24,
        mat::TRACK => 0.10 + 0.6 * lee,
        mat::COBBLE if lee > 0.3 => 0.45 * lee,
        _ => return,
    } * (1.0 - 0.85 * trod * (1.0 - lee))
        * (1.0 - rock)
        * (1.0 - ((damp - 0.72) * 6.0).clamp(0.0, 1.0));
    let many = thick(mid).max(lee * 0.85);
    if wall > 0.97 {
        return;
    }
    if level > 0 {
        // da lontano resta solo l'ombra delle macchie più fitte
        if many > 0.45 && h(1) < 0.34 * often {
            let (wide, some) = bare(mid);
            if some < 0.60 {
                let m = if wide - 0.2 * rich > 0.54 { mat::HAY } else { mat::STALK };
                spikes(b, sim.soil.on(vec3(mid.x, 0.0, mid.y)), 0.12 + 0.16 * many, 0.030, m, 4, h(8) * TAU, 0.6);
            }
        }
        return;
    }
    for i in 0..4 {
        let h = |s: u32| hash3(IVec3::new(x as i32, z as i32, 9 + i), s);
        if h(1) > often * (0.14 + 0.95 * many) {
            continue;
        }
        let at = corner + vec2(h(2), h(3)) * GRAIN;
        let (wide, some) = bare(at);
        // sulla terra nuda no; sull'orlo di una chiazza l'erba è più alta: è lì che nessuno la calpesta
        if some > 0.64 && lee < 0.3 {
            continue;
        }
        let rim = (1.0 - (some - 0.58).abs() / 0.06).max(0.0);
        let p = sim.soil.on(vec3(at.x, 0.0, at.y));
        let dry = wide - 0.2 * rich > 0.54;
        let (turn, kind) = (h(8) * TAU, h(9));
        let tall = (0.065 + 0.21 * many * h(4) + 0.09 * rim * h(6) + 0.20 * lee * h(6)) * (1.0 + 0.6 * rich);
        if kind < 0.70 {
            blades(b, p, tall, 0.006 + 0.004 * h(5), if dry { mat::HAY } else { mat::STALK }, 5 + (h(7) * 5.0) as usize, turn);
        } else if kind < 0.82 {
            // steli alti e sottili con la spiga secca
            stems(b, p, 0.20 + 0.26 * h(4), 2 + (h(7) * 3.0) as usize, turn);
        } else if kind < 0.93 || dry {
            // foglie larghe a rosetta: romice e piantaggine, più grandi dove è umido
            let r = (0.05 + 0.06 * h(4)) * (1.0 + 0.9 * rich.max(damp));
            for k in 0..6 {
                let a = turn + k as f32 * 2.4;
                let d = vec3(a.cos(), 0.0, a.sin());
                leaf(b, p, d, r * (1.7 - 0.12 * k as f32), r * 0.34, r * (0.45 + 0.16 * k as f32), mat::STALK, 0.0);
            }
        } else {
            // un fiore ha sempre i suoi compagni attorno
            let m = if lump(at / 11.0, 613) > 0.5 { mat::PETAL } else { mat::TAPE };
            for k in 0..3 {
                let (a, r) = (turn + k as f32 * 2.1, 0.05 + 0.09 * h(20 + k));
                let q = at + Vec2::from_angle(a) * r;
                flower(b, sim.soil.on(vec3(q.x, 0.0, q.y)), 0.10 + 0.13 * h(30 + k), a, m);
            }
        }
    }
}
/// Le cose posate: sassi, zolle, rametti e foglie accartocciate.
fn litter(b: &mut Buf, sim: &Sim, corner: Vec2, skin: u8, [damp, rock, trod]: [f32; 3], wall: f32, h: &impl Fn(u32) -> f32) {
    // a mucchi: attorno a un sasso grosso ce ne sono di piccoli
    let heap = ((lump((corner + 0.25) / 2.3, 614) - 0.42) * 3.2).clamp(0.0, 1.0);
    let (stones, m) = match skin {
        mat::WATER => (0.55, mat::ROCK),
        mat::PLOW => (0.60, mat::PLOW),
        mat::TRACK => (0.16 + 0.10 * trod, mat::ROCK),
        mat::COBBLE | mat::ASH => (0.05, mat::ROCK),
        _ => (0.05 + 0.9 * (rock * 2.5).min(1.0) + 0.25 * ((damp - 0.5) * 2.0).clamp(0.0, 1.0), mat::ROCK),
    };
    // sotto un muro finisce quello che il muro perde
    let fallen = ((wall - 0.55) * 1.6).clamp(0.0, 1.0) * if m == mat::ROCK { 0.45 } else { 0.0 };
    for i in 0..3 {
        if h(50 + i) > (stones * (0.12 + 0.88 * heap)).max(fallen * (0.3 + heap)) {
            continue;
        }
        let at = corner + vec2(h(60 + i), h(70 + i)) * GRAIN;
        let big = h(80 + i);
        // molti piccoli, pochi grossi: solo sotto le rocce e nel greto passano i dieci centimetri
        let room = if m == mat::PLOW { 0.045 } else { 0.05 + 0.11 * (rock * 2.0).min(1.0) + if skin == mat::WATER { 0.06 } else { 0.0 } };
        let r = 0.022 + room * big * big * big;
        pebble(b, sim.soil.on(vec3(at.x, 0.0, at.y)), r, h(90 + i), m, damp > 0.6);
    }
    let wood = match skin {
        mat::LITTER => 0.13,
        mat::GRASS | 0 => 0.012,
        _ => 0.0,
    };
    if h(100) < wood * (0.4 + heap) {
        let p = corner + vec2(h(101), h(102)) * GRAIN;
        let d = Vec2::from_angle(h(103) * TAU) * (0.10 + 0.28 * h(104));
        let on = |q: Vec2, up: f32| sim.soil.on(vec3(q.x, 0.0, q.y)) + Vec3::Y * up;
        let r = 0.005 + 0.008 * h(105);
        rod(b, on(p - d, r * 0.6), on(p + d, r * 1.4), r, mat::LEATHER, 0.0);
        if h(106) < 0.6 {
            rod(b, on(p, r), on(p + d.rotate(Vec2::from_angle(0.7)) * 0.6, r + 0.03), r * 0.6, mat::LEATHER, 0.0);
        }
    }
    if skin == mat::LITTER {
        for i in 0..4 {
            if h(110 + i) < 0.42 {
                // sollevate da terra quanto basta a fare ombra
                let q = corner + vec2(h(120 + i), h(130 + i)) * GRAIN;
                let a = h(140 + i) * TAU;
                let r = 0.045 + 0.035 * h(150 + i);
                let d = vec3(a.cos(), 0.0, a.sin());
                leaf(b, sim.soil.on(vec3(q.x, 0.004, q.y)) - d * r, d, r * 2.0, r * 0.55, 0.012 + 0.020 * h(160 + i), if h(170 + i) < 0.5 { mat::LEAF_C } else { mat::HAY }, 0.0);
            }
        }
    }
}
/// Un sasso mezzo sepolto, storto a modo suo.
fn pebble(b: &mut Buf, p: Vec3, r: f32, luck: f32, m: u8, wet: bool) {
    const N: usize = 7;
    let seed = (luck * 9999.0) as i32;
    let odd = |k: usize, s: u32| hash3(IVec3::new(seed, k as i32, 5), s);
    let (turn, flat) = (luck * TAU, 0.45 + 0.35 * odd(9, 1));
    let ring = |k: usize, wide: f32, high: f32, s: u32| {
        let a = turn + k as f32 * TAU / N as f32;
        let long = r * wide * (0.78 + 0.44 * odd(k, s));
        vec3(a.cos() * long * 1.25, r * flat * high, a.sin() * long)
    };
    let first = b.pos.len() as u32;
    // chiaro o scuro, ognuno il suo
    let tone = if wet { 0.66 } else { 0.54 } + 0.16 * odd(8, 2);
    let mut one = |q: Vec3, up: f32| b.vertex(p + q, (q * vec3(1.0, 1.6, 1.0) + Vec3::Y * r * up).normalize_or(Vec3::Y), [m, m, 0], [0.0; 2], tone, 0.0);
    for k in 0..N {
        one(ring(k, 1.0, -0.25, 3), 0.1);
    }
    for k in 0..N {
        one(ring(k, 0.80, 0.72, 4), 0.3);
    }
    one(vec3(r * 0.1, r * flat, 0.0), 1.0);
    let n = N as u32;
    for k in 0..n {
        let j = (k + 1) % n;
        b.idx.extend([k, n + k, n + j, k, n + j, j, n + k, 2 * n, n + j].map(|i| first + i));
    }
}
/// Steli alti di graminacea, ognuno con la sua spiga.
fn stems(b: &mut Buf, p: Vec3, tall: f32, n: usize, turn: f32) {
    for k in 0..n {
        let a = turn + k as f32 * 2.4;
        let d = vec3(a.cos(), 0.0, a.sin());
        let high = tall * (1.0 - 0.14 * k as f32);
        let s = d.cross(Vec3::Y);
        let up = (Vec3::Y * 1.4 + d * 0.3).normalize();
        let foot = p + d * 0.015 - Vec3::Y * 0.01;
        let neck = foot + d * high * 0.16 + Vec3::Y * high * 0.80;
        let tip = foot + d * high * 0.34 + Vec3::Y * high;
        let v = [
            put(b, foot - s * 0.003, up, mat::HAY, 0.0, 0.0),
            put(b, foot + s * 0.003, up, mat::HAY, 0.0, 0.0),
            put(b, neck, up, mat::HAY, 0.7, high * 0.8),
            put(b, neck.lerp(tip, 0.4) - s * 0.008, up, mat::HAY, 0.9, high),
            put(b, neck.lerp(tip, 0.4) + s * 0.008, up, mat::HAY, 0.9, high),
            put(b, tip, up, mat::HAY, 1.0, high),
        ];
        face(b, [v[0], v[1], v[2]]);
        face(b, [v[2], v[4], v[3]]);
        face(b, [v[3], v[4], v[5]]);
    }
}
/// Un fiore di campo: uno stelo e cinque petali aperti.
fn flower(b: &mut Buf, p: Vec3, tall: f32, turn: f32, m: u8) {
    let d = vec3(turn.cos(), 0.0, turn.sin());
    let s = d.cross(Vec3::Y);
    let head = p + d * tall * 0.2 + Vec3::Y * tall;
    let v = [put(b, p - s * 0.003, Vec3::Y, mat::STALK, 0.0, 0.0), put(b, p + s * 0.003, Vec3::Y, mat::STALK, 0.0, 0.0), put(b, head, Vec3::Y, mat::STALK, 0.8, tall)];
    face(b, v);
    let look = (Vec3::Y + d * 0.5).normalize();
    let (e, f) = (look.cross(s).normalize(), s);
    let c = put(b, head + look * 0.003, look, mat::PETAL, 0.3, tall);
    // stessa materia su tutto il petalo, o i numeri si mescolerebbero
    let c = if m == mat::PETAL { c } else { put(b, head, look, m, 0.4, tall) };
    let ring: Vec<u32> = (0..10)
        .map(|k| {
            let a = k as f32 * TAU / 10.0;
            let r = if k % 2 == 0 { 0.021 } else { 0.008 };
            put(b, head + (e * a.cos() + f * a.sin()) * r, look, m, 1.0, tall)
        })
        .collect();
    for k in 0..10 {
        face(b, [c, ring[k], ring[(k + 1) % 10]]);
    }
}
/// Fili sottili e curvi, a ventaglio.
fn blades(b: &mut Buf, p: Vec3, tall: f32, half: f32, m: u8, n: usize, turn: f32) {
    for k in 0..n {
        let a = turn + k as f32 * 2.4;
        let d = vec3(a.cos(), 0.0, a.sin());
        let (s, high) = (d.cross(Vec3::Y) * half, tall * (1.0 - 0.10 * (k % 4) as f32));
        let up = (Vec3::Y * 1.5 + d * 0.3).normalize();
        let foot = p + d * half * 2.0 * (k % 3) as f32 - Vec3::Y * 0.01;
        let bend = foot + d * high * 0.22 + Vec3::Y * high * 0.62;
        let v = [
            put(b, foot - s, up, m, 0.0, 0.0),
            put(b, foot + s, up, m, 0.0, 0.0),
            put(b, bend - s * 0.8, up, m, 0.7, high * 0.6),
            put(b, bend + s * 0.8, up, m, 0.7, high * 0.6),
            put(b, foot + d * high * 0.62 + Vec3::Y * high, up, m, 1.0, high),
        ];
        face(b, [v[0], v[1], v[2]]);
        face(b, [v[1], v[3], v[2]]);
        face(b, [v[2], v[3], v[4]]);
    }
}

/// Un vertice di pianta. La seconda materia non si vede: dice allo shader che qui passa il vento. Scura alla base, e più in alto è più il vento la muove.
fn put(b: &mut Buf, p: Vec3, n: Vec3, m: u8, u: f32, sway: f32) -> u32 {
    let i = b.pos.len() as u32;
    // una foglia non ha la vena del legno
    let kind = if m == mat::WOOD { 0 } else { LEAFY };
    b.vertex(p, n, [m, mat::WHEAT, kind], [0.0; 2], 0.86 - 0.46 * u, 0.0);
    b.torn[i as usize][1] = sway;
    i
}
fn face(b: &mut Buf, v: [u32; 3]) {
    // le foglie si vedono da tutte e due le parti
    b.idx.extend(v);
    b.idx.extend([v[0], v[2], v[1]]);
}
/// Ciuffo di lame larghe che si aprono da un punto.
fn spikes(b: &mut Buf, p: Vec3, tall: f32, half: f32, m: u8, n: usize, turn: f32, open: f32) {
    for k in 0..n {
        let a = turn + k as f32 * 2.4;
        let d = vec3(a.cos(), 0.0, a.sin());
        let s = d.cross(Vec3::Y) * half;
        let high = tall * (1.0 - 0.13 * (k % 3) as f32);
        let up = (Vec3::Y * 1.3 + d * 0.35).normalize();
        let foot = p + d * 0.03 - Vec3::Y * 0.03;
        let l = put(b, foot - s, up, m, 0.0, 0.0);
        let r = put(b, foot + s, up, m, 0.0, 0.0);
        let t = put(b, foot + d * open * high + Vec3::Y * high, up, m, 1.0, high.min(1.2));
        face(b, [l, r, t]);
    }
}
/// Una spiga: lo stelo che spunta dal campo, la testa sottile che pende e le reste.
fn ear(b: &mut Buf, p: Vec3, tall: f32, turn: f32, k: f32) {
    let d = vec3(turn.cos(), 0.0, turn.sin());
    let neck = p + Vec3::Y * tall * 0.92 + d * 0.05;
    let along = (Vec3::Y * 0.75 + d * 0.65).normalize();
    let tip = neck + along * 0.13;
    for s in [d.cross(Vec3::Y), along.cross(d.cross(Vec3::Y))] {
        let w = s * 0.014 * k;
        let n = (Vec3::Y + s * 0.4).normalize();
        let v = [
            put(b, neck, n, mat::WHEAT, 0.45, tall),
            put(b, neck.lerp(tip, 0.35) + w, n, mat::WHEAT, 0.85, tall),
            put(b, tip, n, mat::WHEAT, 1.0, tall),
            put(b, neck.lerp(tip, 0.35) - w, n, mat::WHEAT, 0.7, tall),
        ];
        face(b, [v[0], v[1], v[2]]);
        face(b, [v[0], v[2], v[3]]);
    }
    let s = d.cross(Vec3::Y);
    let v = [
        put(b, neck - Vec3::Y * 0.36 - s * 0.004 * k, Vec3::Y, mat::WHEAT, 0.2, tall * 0.6),
        put(b, neck - Vec3::Y * 0.36 + s * 0.004 * k, Vec3::Y, mat::WHEAT, 0.2, tall * 0.6),
        put(b, neck, Vec3::Y, mat::WHEAT, 0.6, tall),
        put(b, tip + along * 0.10 + s * 0.03, Vec3::Y, mat::WHEAT, 1.0, tall),
        put(b, tip + along * 0.09 - s * 0.03, Vec3::Y, mat::WHEAT, 1.0, tall),
        put(b, neck.lerp(tip, 0.6), Vec3::Y, mat::WHEAT, 0.9, tall),
    ];
    face(b, [v[0], v[1], v[2]]);
    face(b, [v[2], v[3], v[5]]);
    face(b, [v[2], v[4], v[5]]);
}
/// La massa di un campo fitto: un tetto all'altezza delle spighe, coi fianchi dove il campo finisce o è calpestato.
#[allow(clippy::too_many_arguments)]
fn mass(b: &mut Buf, sim: &Sim, x: usize, z: usize, crop: Crop, m: u8, part: f32, fine: usize, cell: &impl Fn(usize, usize) -> u8) {
    // quanto è alto il campo in un angolo di casella: la media di chi ci si affaccia
    let level = |c: u8| {
        if Crop::of(c) != crop || c & (CUT | BURNT) != 0 {
            None
        } else if c & FLAT != 0 {
            Some(0.16)
        } else {
            Some(crop.tall() * part)
        }
    };
    let Some(mine) = level(cell(x, z)) else { return };
    let corner = |i: usize, j: usize| {
        let at = vec2((x + i) as f32, (z + j) as f32) * GRAIN - HALF;
        let (cx, cz) = ((x + i) as i32, (z + j) as i32);
        let mut sum = (0.0, 0.0);
        let mut to = Vec2::ZERO;
        for (dx, dz) in [(-1, -1), (0, -1), (-1, 0), (0, 0)] {
            if cx + dx >= 0
                && cz + dz >= 0
                && let Some(h) = level(cell((cx + dx) as usize, (cz + dz) as usize))
            {
                sum = (sum.0 + h, sum.1 + 1.0);
                to += vec2(dx as f32 + 0.5, dz as f32 + 0.5) * GRAIN;
            }
        }
        let bump = 0.14 * (hash3(IVec3::new(cx, cz, 3), 5) - 0.5);
        let h = if sum.1 > 0.0 { sum.0 / sum.1 } else { mine };
        // dove il campo finisce i gradini delle caselle si smussano, e il bordo non è mai dritto
        let soft = match sum.1 as u32 {
            1 => to * 0.5,
            3 => to * -0.5,
            _ => Vec2::ZERO,
        };
        let rough = if sum.1 < 3.5 { vec2(hash3(IVec3::new(cx, cz, 4), 6), hash3(IVec3::new(cx, cz, 4), 7)) - 0.5 } else { Vec2::ZERO };
        let at = at + soft + rough * 0.16;
        let p = sim.soil.bare_on(vec3(at.x, 0.0, at.y));
        (p, h + if h > 0.3 { bump } else { 0.0 })
    };
    let q = [corner(0, 0), corner(0, 1), corner(1, 1), corner(1, 0)];
    let n = (q[1].0 + Vec3::Y * q[1].1 - q[3].0 - Vec3::Y * q[3].1).cross(q[2].0 + Vec3::Y * q[2].1 - q[0].0 - Vec3::Y * q[0].1);
    let n = (n.normalize_or(Vec3::Y) * n.y.signum() + Vec3::Y).normalize();
    let v = q.map(|(p, h)| put(b, p + Vec3::Y * h, n, m, 0.55 + 0.35 * hash3((p * 2.0).as_ivec3(), 6), h * 0.8));
    b.idx.extend([v[0], v[1], v[2], v[0], v[2], v[3]]);
    let beside = [(x.wrapping_sub(1), z, 0, 1), (x, z + 1, 1, 2), (x + 1, z, 2, 3), (x, z.wrapping_sub(1), 3, 0)];
    for (i, j, a, c) in beside {
        let other = if i < PATCHES && j < PATCHES { level(cell(i, j)) } else { None };
        if other.is_some() {
            continue;
        }
        let out = (q[a].0 - q[c].0).cross(Vec3::Y).normalize_or(Vec3::Y);
        let mid = (q[0].0 + q[2].0) * 0.5;
        let out = if out.dot(q[a].0 - mid) < 0.0 { -out } else { out };
        let n = (out + Vec3::Y * 0.8).normalize();
        let e = [
            put(b, q[a].0, n, m, 0.0, 0.0),
            put(b, q[c].0, n, m, 0.0, 0.0),
            put(b, q[c].0 + Vec3::Y * q[c].1, n, m, 0.7, q[c].1 * 0.8),
            put(b, q[a].0 + Vec3::Y * q[a].1, n, m, 0.7, q[a].1 * 0.8),
        ];
        face(b, [e[0], e[1], e[2]]);
        face(b, [e[0], e[2], e[3]]);
        // davanti alla massa una fila di steli veri: di taglio si vedono spighe, non un muro
        let many = [9, 3, 0][fine];
        for i in 0..many {
            let h = |s: u32| hash3(IVec3::new((x * 4 + a) as i32, z as i32, i), s);
            let t = (i as f32 + 0.2 + 0.6 * h(1)) / many as f32;
            let foot = q[a].0.lerp(q[c].0, t) + out * (0.02 + 0.07 * h(2)) - Vec3::Y * 0.03;
            let high = (q[a].1 + (q[c].1 - q[a].1) * t) * (0.95 + 0.5 * h(3));
            let half = (q[c].0 - q[a].0).normalize_or(Vec3::X) * [0.012, 0.045, 0.0][fine];
            let top = foot + Vec3::Y * high + out * 0.10 * h(4) + half * 2.0 * (h(5) - 0.5);
            let v = [put(b, foot - half * 0.5, n, m, 0.0, 0.0), put(b, foot + half * 0.5, n, m, 0.0, 0.0)];
            let w = [put(b, foot.lerp(top, 0.66) - half, n, m, 0.75, high * 0.66), put(b, foot.lerp(top, 0.66) + half, n, m, 0.75, high * 0.66)];
            let tip = put(b, top, n, m, 1.0, high);
            face(b, [v[0], v[1], w[1]]);
            face(b, [v[0], w[1], w[0]]);
            face(b, [w[0], w[1], tip]);
        }
    }
}
/// Un'asta a quattro facce.
fn rod(b: &mut Buf, a: Vec3, c: Vec3, r: f32, m: u8, bend: f32) {
    pole(b, a, c, r, m, [0.0, bend]);
}
/// Lo stesso, dicendo quanto il vento muove ognuno dei due capi.
fn pole(b: &mut Buf, a: Vec3, c: Vec3, r: f32, m: u8, bend: [f32; 2]) {
    let d = (c - a).normalize_or(Vec3::Y);
    let s = d.cross(if d.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }).normalize();
    let t = s.cross(d);
    let ring = [s, t, -s, -t];
    let v: Vec<[u32; 2]> = ring
        .iter()
        .map(|o| {
            let n = (*o + Vec3::Y * 0.4).normalize();
            [put(b, a + *o * r, n, m, 0.2, bend[0]), put(b, c + *o * r, n, m, 0.8, bend[1])]
        })
        .collect();
    for k in 0..4 {
        let (p, q) = (v[k], v[(k + 1) % 4]);
        face(b, [p[0], p[1], q[1]]);
        face(b, [p[0], q[1], q[0]]);
    }
}
/// Foglia che sale e ricade: due pezzi.
#[allow(clippy::too_many_arguments)]
fn leaf(b: &mut Buf, from: Vec3, d: Vec3, long: f32, half: f32, rise: f32, m: u8, sway: f32) {
    let s = d.cross(Vec3::Y).normalize_or(Vec3::X) * half;
    let knee = from + d * long * 0.5 + Vec3::Y * rise;
    let tip = from + d * long + Vec3::Y * (rise * 0.25);
    let n = (Vec3::Y + d * 0.3).normalize();
    let v = [
        put(b, from, n, m, 0.35, sway * 0.8),
        put(b, knee - s, n, m, 0.85, sway),
        put(b, knee + s, n, m, 0.85, sway),
        put(b, tip, n, m, 1.0, sway),
    ];
    face(b, [v[0], v[1], v[2]]);
    face(b, [v[1], v[3], v[2]]);
}
/// Una fronda di felce: la costa si inarca e ai lati ha foglioline via via più corte.
fn frond(b: &mut Buf, p: Vec3, d: Vec3, long: f32, tall: f32) {
    const N: usize = 9;
    let s = d.cross(Vec3::Y);
    let at = |t: f32| p + d * long * t + Vec3::Y * tall * (1.9 * t - 1.35 * t * t);
    let up = (Vec3::Y + d * 0.3).normalize();
    for i in 1..=N {
        let t = i as f32 / (N + 1) as f32;
        let (from, to) = (at(t - 0.045), at(t + 0.045));
        let wide = 0.17 * (1.0 - t).powf(0.7) * (t * 5.0).min(1.0);
        for side in [-1.0, 1.0] {
            let tip = at(t + 0.09) + s * side * wide - Vec3::Y * wide * 0.25;
            let n = (up + s * side * 0.35).normalize();
            let v = [put(b, from, n, mat::STALK, 0.35, tall * t), put(b, to, n, mat::STALK, 0.55, tall * t), put(b, tip, n, mat::STALK, 1.0, tall * t)];
            face(b, v);
        }
    }
}
fn fronds(b: &mut Buf, p: Vec3, tall: f32, turn: f32, n: usize, k: f32) {
    for i in 0..n {
        let a = turn + i as f32 * TAU / n as f32;
        let d = vec3(a.cos(), 0.0, a.sin());
        if n > 4 {
            frond(b, p, d, 0.62, tall * (0.8 + 0.2 * (i % 2) as f32));
            continue;
        }
        leaf(b, p, d, 0.62 * k.min(1.4), 0.12 * k, tall * (0.8 + 0.2 * (i % 2) as f32), mat::STALK, tall * 0.7);
    }
}
/// Una foglia vera: piegata lungo la costa, larga in mezzo, che sale e poi ricade. I due lati prendono luce diversa, ed è
/// quello che la fa sembrare una foglia. `shape` = quanto è larga, dalla base verso la punta.
#[allow(clippy::too_many_arguments)]
fn strap(b: &mut Buf, from: Vec3, d: Vec3, long: f32, half: f32, rise: f32, fall: f32, shape: &[f32], sway: f32, tint: f32) {
    let s = d.cross(Vec3::Y).normalize_or(Vec3::X);
    let at = |t: f32| from + d * long * t + Vec3::Y * (rise * 4.0 * t * (1.0 - t) - fall * t * t);
    let mut last: Option<[u32; 4]> = None;
    for (i, wide) in shape.iter().enumerate() {
        let t = i as f32 / shape.len() as f32;
        let way = (at(t + 0.1) - at(t)).normalize();
        let up = s.cross(way).normalize();
        let up = if up.y < 0.0 { -up } else { up };
        let (p, w) = (at(t), half * wide);
        let u = 0.45 + 0.35 * t + tint;
        let (l, r) = ((up + s * 0.55).normalize(), (up - s * 0.55).normalize());
        let now = [
            put(b, p - s * w + up * w * 0.45, l, mat::STALK, u + 0.14, sway * (0.6 + 0.4 * t)),
            put(b, p, l, mat::STALK, u - 0.16, sway * (0.6 + 0.4 * t)),
            put(b, p, r, mat::STALK, u - 0.16, sway * (0.6 + 0.4 * t)),
            put(b, p + s * w + up * w * 0.45, r, mat::STALK, u + 0.14, sway * (0.6 + 0.4 * t)),
        ];
        if let Some(q) = last {
            for k in [0, 2] {
                face(b, [q[k], q[k + 1], now[k + 1]]);
                face(b, [q[k], now[k + 1], now[k]]);
            }
        }
        last = Some(now);
    }
    let q = last.unwrap();
    let tip = put(b, at(1.0), (Vec3::Y + d * 0.4).normalize(), mat::STALK, 0.95 + tint, sway);
    face(b, [q[0], q[1], tip]);
    face(b, [q[2], q[3], tip]);
}
fn corn(b: &mut Buf, p: Vec3, tall: f32, turn: f32, level: usize, flat: bool) {
    if flat {
        // spezzata a terra
        let d = vec3(turn.cos(), 0.0, turn.sin());
        rod(b, p, p + d * 1.1 + Vec3::Y * 0.16, 0.022, mat::STALK, 0.0);
        strap(b, p + d * 0.4 + Vec3::Y * 0.1, d.cross(Vec3::Y), 0.6, 0.05, 0.08, 0.1, &[0.7, 1.0, 0.7], 0.0, 0.0);
        return;
    }
    let k = [1.0, 1.5, 2.0][level];
    let top = p + Vec3::Y * tall * 0.94;
    if level < 2 {
        rod(b, p - Vec3::Y * 0.05, top, 0.017 * k, mat::STALK, tall * 0.55);
    }
    let n = [8, 5, 3][level];
    for i in 0..n {
        // le foglie del mais stanno su due lati opposti, appena girate
        let a = turn + (i % 2) as f32 * PI + (hash3((p * 8.0).as_ivec3(), i as u32) - 0.5) * 0.9;
        let d = vec3(a.cos(), 0.0, a.sin());
        let t = i as f32 / n as f32;
        let y = tall * (0.12 + 0.74 * t);
        let long = 0.50 + 0.42 * (1.0 - (t - 0.45).abs() * 1.6).max(0.0);
        if level < 2 {
            strap(b, p + Vec3::Y * y, d, long, 0.045 * k, 0.15 + 0.10 * t, 0.46 - 0.30 * t, if level == 0 { &[0.6, 0.95, 1.0, 0.85, 0.5] } else { &[0.75, 1.0, 0.6] }, (y / tall) * 1.2, -0.12 + 0.24 * t);
        } else {
            leaf(b, p + Vec3::Y * y, d, long, 0.12, 0.34, mat::STALK, (y / tall) * 1.2);
        }
    }
    if level == 0 {
        // la pannocchia nel suo cartoccio, coi fili secchi in cima
        let out = vec3(turn.sin(), 0.0, turn.cos());
        let c = p + out * 0.03 + Vec3::Y * tall * 0.46;
        let end = c + out * 0.09 + Vec3::Y * 0.24;
        rod(b, c, end, 0.028, mat::STALK, 0.7);
        spikes(b, end, 0.09, 0.006, mat::LEATHER, 3, turn, 0.7);
    }
    // il pennacchio: tanti fili, non tre lame
    spikes(b, top, 0.21, 0.0045 * k * k, mat::HAY, [9, 5, 3][level], turn, 0.32);
}
fn sunflower(b: &mut Buf, p: Vec3, tall: f32, turn: f32, level: usize, flat: bool) {
    let d = vec3(turn.cos(), 0.0, turn.sin());
    let h = |s: u32| hash3((p * 8.0).as_ivec3(), s);
    let k = [1.0, 1.12, 1.45][level] * (0.86 + 0.28 * h(1));
    let head = if flat { p + d * 0.9 + Vec3::Y * 0.18 } else { p + Vec3::Y * tall + d * 0.12 };
    let sway = if flat { 0.0 } else { 1.2 };
    if level < 2 {
        // lo stelo sale dritto e in cima si piega sotto il peso
        let bend = if flat { p.lerp(head, 0.6) } else { p + Vec3::Y * tall * 0.93 - d * 0.03 };
        pole(b, p - Vec3::Y * 0.05, bend, 0.019 * k, mat::STALK, [0.0, sway * 0.8]);
        pole(b, bend, head - d * 0.04, 0.013 * k, mat::STALK, [sway * 0.8, sway]);
    } else if !flat {
        spikes(b, p, tall * 0.92, 0.07, mat::STALK, 2, turn, 0.1);
    }
    for i in 0..[6, 4, 1][level] {
        let a = turn + 1.3 + i as f32 * 2.4;
        let y = if flat { 0.12 } else { tall * (0.22 + 0.62 * i as f32 / [6.0, 4.0, 1.0][level]) };
        let d = vec3(a.cos(), 0.0, a.sin());
        if level < 2 {
            // un cuore largo appeso al suo picciolo: le più basse sono le più grandi, e pendono
            let big = 1.15 - 0.5 * y / tall;
            strap(b, p + Vec3::Y * y, d, 0.40 * k * big, 0.13 * k * big, 0.05, 0.10 + 0.12 * h(20 + i), if level == 0 { &[0.10, 0.92, 1.0, 0.62] } else { &[0.10, 1.0, 0.80] }, sway * 0.5, 0.10 * (h(30 + i) - 0.5));
        } else {
            leaf(b, p + Vec3::Y * y, d, 0.6, 0.2, 0.13, mat::STALK, sway * 0.5);
        }
    }
    let look = (d + Vec3::Y * if flat { 2.0 } else { 0.5 * h(2) - 0.05 }).normalize();
    let s = look.cross(Vec3::Y).normalize_or(Vec3::X);
    let t = s.cross(look);
    let round = |a: f32| s * a.cos() + t * a.sin();
    // petali uno per uno, a punta, un po' storti e di lunghezza diversa
    let n = [17, 9, 5][level];
    let half = TAU / n as f32 * [0.80, 0.75, 0.80][level];
    for i in 0..n {
        let a = (i as f32 + 0.5 * (h(40 + i) - 0.5)) * TAU / n as f32;
        let long = (0.205 + 0.05 * h(60 + i)) * k;
        let curl = 0.05 * (h(80 + i) - 0.35) * k;
        let v = [
            put(b, head + round(a) * 0.07 * k, look, mat::PETAL, 0.15, sway),
            put(b, head + round(a - half * 0.5) * 0.145 * k, (look + round(a - 1.2) * 0.4).normalize(), mat::PETAL, 0.75, sway),
            put(b, head + round(a) * long + look * curl, look, mat::PETAL, 1.1, sway),
            put(b, head + round(a + half * 0.5) * 0.145 * k, (look + round(a + 1.2) * 0.4).normalize(), mat::PETAL, 0.55, sway),
        ];
        face(b, [v[0], v[1], v[2]]);
        face(b, [v[0], v[2], v[3]]);
    }
    // il disco dei semi: bombato, chiaro in mezzo e scuro all'orlo; dietro il calice verde
    let m = [10, 7, 4][level];
    let disk = |b: &mut Buf, r: f32, off: f32, mid: f32, id: u8, (inn, out): (f32, f32), n: Vec3| {
        let c = put(b, head + n * mid, n, id, inn, sway);
        let rim: Vec<u32> = (0..m)
            .map(|i| {
                let e = round(i as f32 * TAU / m as f32);
                put(b, head + e * r * k + n * off, (n + e * 0.7).normalize(), id, out, sway)
            })
            .collect();
        for i in 0..m {
            face(b, [c, rim[i], rim[(i + 1) % m]]);
        }
    };
    disk(b, 0.108, 0.012, 0.040, mat::LEATHER, (0.95, 0.25), look);
    if level == 0 {
        disk(b, 0.120, 0.012, 0.050, mat::STALK, (0.2, 0.6), -look);
    }
}
/// Una foglia di vite: cinque punte attorno al picciolo. `n` dove guarda, `down` dove pende la punta.
fn palm(b: &mut Buf, p: Vec3, n: Vec3, down: Vec3, r: f32, m: u8, light: f32, sway: f32, fine: bool) {
    let s = n.cross(down).normalize_or(Vec3::X);
    let t = s.cross(n);
    let heart = put(b, p, n, m, light - 0.12, sway);
    let shape: &[(f32, f32)] = if fine { &[(-0.55, -0.42), (-0.98, 0.10), (-0.52, 0.34), (0.0, 1.05), (0.52, 0.34), (0.98, 0.10), (0.55, -0.42)] } else { &[(-0.60, -0.40), (-0.85, 0.35), (0.0, 1.05), (0.85, 0.35), (0.60, -0.40)] };
    let t = if t.dot(down) < 0.0 { -t } else { t };
    let rim: Vec<u32> = shape
        .iter()
        .map(|(x, y)| {
            // i lobi si piegano indietro: la foglia non è mai un foglio piatto
            let q = p + (s * *x + t * *y) * r - n * r * 0.30 * (x * x + y * y);
            put(b, q, (n + s * *x * 0.55 + t * *y * 0.35).normalize(), m, light + 0.14 * y, sway)
        })
        .collect();
    for k in 1..rim.len() {
        face(b, [heart, rim[k - 1], rim[k]]);
    }
}
/// Un acino: otto facce, viste solo da fuori.
fn bead(b: &mut Buf, c: Vec3, r: f32) {
    let v = [Vec3::Y, Vec3::X, Vec3::Z, -Vec3::X, -Vec3::Z, -Vec3::Y].map(|n| put(b, c + n * r, (n + Vec3::Y * 0.2).normalize(), mat::GRIME, 0.6 + 0.3 * n.y, 0.0));
    for k in 0..4 {
        let (p, q) = (v[1 + k], v[1 + (k + 1) % 4]);
        b.idx.extend([v[0], q, p, v[5], p, q]);
    }
}
/// Mezzo metro di filare: pali, fili, tralci, foglie e grappoli.
fn vine(b: &mut Buf, sim: &Sim, at: Vec2, along: Vec2, level: usize, flat: bool, h: &impl Fn(u32) -> f32) {
    let p = sim.soil.bare_on(vec3(at.x, 0.0, at.y));
    let d = vec3(along.x, 0.0, along.y);
    let across = d.cross(Vec3::Y);
    let post = ((at.dot(along) / 4.0).rem_euclid(1.0) * 8.0) as i32 == 0;
    if post && level < 2 {
        // un palo di castagno, mai proprio dritto
        rod(b, p - Vec3::Y * 0.1, p + Vec3::Y * 1.72 + (d * (h(2) - 0.5) + across * (h(3) - 0.5)) * 0.10, 0.034, mat::WOOD, 0.0);
    }
    if h(5) < [0.0, 0.0, 0.35][level] {
        return;
    }
    if level == 0 {
        for y in [0.85, 1.45] {
            rod(b, p - d * 0.27 + Vec3::Y * y, p + d * 0.27 + Vec3::Y * y, 0.004, mat::DARK, 0.0);
        }
        if h(6) < 0.30 {
            // il ceppo: storto, più largo in basso
            let knee = p + d * 0.06 * (h(12) - 0.5) + across * 0.10 * (h(13) - 0.5) + Vec3::Y * 0.42;
            rod(b, p - Vec3::Y * 0.05, knee, 0.042, mat::WOOD, 0.0);
            rod(b, knee, p + d * 0.16 * (h(14) - 0.5) + Vec3::Y * 0.88, 0.030, mat::WOOD, 0.0);
        }
    }
    // una parete di foglie su tutti e due i lati, che pendono e si coprono; in cima qualche tralcio che scappa
    let k = [1.0, 1.55, 2.6][level];
    for i in 0..[15, 7, 3][level] {
        let y = h(150 + i).powf(0.8);
        let s = if h(170 + i) < 0.5 { -1.0 } else { 1.0 };
        let thick = 0.10 + 0.16 * (1.0 - (y - 0.45).abs() * 1.6).max(0.0);
        let q = p + d * (h(130 + i) - 0.5) * 0.62 + Vec3::Y * (0.62 + 1.12 * y) + across * s * thick * (0.55 + 0.6 * h(180 + i));
        let n = (across * s * (1.0 - 0.6 * y) + Vec3::Y * (0.35 + 0.75 * y) + d * (h(200 + i) - 0.5) * 0.9).normalize();
        let down = (-Vec3::Y + across * s * 0.45 + d * (h(210 + i) - 0.5) * 0.8).normalize();
        let m = if h(190 + i) < 0.07 { mat::LEAF_C } else { mat::STALK };
        palm(b, q, n, down, (0.100 + 0.060 * h(220 + i)) * k, m, 0.30 + 0.50 * y + 0.22 * h(230 + i), if flat { 0.0 } else { 0.30 }, level == 0);
    }
    if level == 0 && h(7) < 0.28 {
        // il grappolo: pochi acini grossi, larghi in alto
        let g = p + Vec3::Y * (0.74 + 0.25 * h(8)) + across * 0.16 * (h(9) - 0.5).signum() + d * 0.2 * (h(10) - 0.5);
        for i in 0..11u32 {
            let a = i as f32 * 2.4;
            let y = i as f32 / 11.0;
            let c = g - Vec3::Y * 0.17 * y + vec3(a.cos(), 0.0, a.sin()) * 0.040 * (1.0 - y);
            bead(b, c, 0.023);
        }
    }
}
fn cabbage(b: &mut Buf, p: Vec3, r: f32, turn: f32, level: usize, flat: bool) {
    let n = [7, 5, 3][level];
    for i in 0..n {
        let a = turn + i as f32 * TAU / n as f32;
        let d = vec3(a.cos(), 0.0, a.sin());
        leaf(b, p, d, r * 1.5, r * 0.62, if flat { 0.04 } else { r * (0.75 + 0.35 * (i % 2) as f32) }, mat::STALK, 0.0);
    }
}
