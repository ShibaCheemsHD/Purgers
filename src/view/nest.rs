//! Lo sporco steso nei nidi, le arterie delle gole, la luce malata delle stanze, e quella pulita che arriva dopo.
use super::skin::Beam;
use super::{Mats, View, mesh, style};
use crate::sim::World as Sim;
use crate::sim::nest::{CELL, Nest, TILE};
use crate::sim::soil::Soil;
use crate::sim::throat::Phase;
use crate::sim::vault::Vault;
use crate::sim::voxel::{hash3, mat};
use bevy::camera::visibility::RenderLayers;
use bevy::light::NotShadowCaster;
use bevy::camera::visibility::VisibilityRange;
use bevy::prelude::*;

/// Punti lungo il lato di una casella, e riquadri rifatti al massimo in un fotogramma.
const FINE: usize = 2;
const BUDGET: usize = 10;
/// Luci accese insieme: vanno alle stanze e alle gole più vicine a chi guarda.
const LAMPS: usize = 30;
/// Da qui una luce comincia a spegnersi con la distanza, e qui è spenta: ci pensa la nebbia.
const DIM: (f32, f32) = (56.0, 78.0);
/// Colonne di luce pronte: più dei nidi di qualunque mondo.
const COLUMNS: usize = 8;
/// Mezza larghezza di un'arteria.
const CORD: f32 = 0.75;

/// Una delle luci, non legata a niente.
#[derive(Component)]
pub struct Sick;
/// La colonna di luce di un nido, col suo numero.
#[derive(Component)]
pub struct Column(usize);
#[derive(Component)]
pub struct Floor;

/// Ciò che è disegnato ora: per ogni nido, revisione e oggetto di ogni riquadro.
#[derive(Default)]
pub struct Drawn {
    /// Di quale mondo.
    epoch: u32,
    tiles: Vec<Vec<(u32, Option<Entity>)>>,
    /// Quali arterie passano per ogni riquadro, e quali gole erano vive.
    cords: Vec<Vec<Vec<u8>>>,
    alive: Vec<Vec<bool>>,
    next: usize,
}

pub fn setup(mut cmd: Commands, mut meshes: ResMut<Assets<Mesh>>, mut beams: ResMut<Assets<Beam>>) {
    let tube = meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(40).without_caps());
    for _ in 0..LAMPS {
        cmd.spawn((Sick, PointLight { intensity: 0.0, range: 1.0, ..default() }, Transform::default()));
    }
    for k in 0..COLUMNS {
        cmd.spawn((
            Column(k),
            Mesh3d(tube.clone()),
            MeshMaterial3d(beams.add(Beam { color: vec4(1.0, 0.80, 0.42, 0.0) * 0.32 })),
            NotShadowCaster,
            Transform::default(),
            Visibility::Hidden,
        ));
    }
}

/// Nidi ancora sporchi: purificato un nido, la carne sulle sue pareti sparisce sotto la luce.
fn foul(sim: &Sim) -> Vec<&Nest> {
    sim.nests.iter().filter(|n| n.pure.is_none_or(|t| t < 2.0)).collect()
}
/// Quanto una parete in `p` è di carne: chiazze che si allungano in verticale, più fitte in basso.
fn raw(foul: &[&Nest], p: Vec3) -> f32 {
    // chi è lontano da tutti i nidi non chiede altro: è il conto più caro di una parete
    let near = foul.iter().filter(|n| p.xz().distance(n.at.xz()) < n.reach + 14.0).map(|n| n.inside(p)).fold(f32::MIN, f32::max);
    if near <= -2.6 {
        return 0.0;
    }
    let q = vec2(p.x + p.z * 0.6, p.z - p.x * 0.6);
    let v = noise(q * 0.55, 31) * 0.65 + noise(q * 1.7 + p.y * 0.5, 32) * 0.35 - 0.05 * p.y;
    ((near + 2.6) / 1.2).clamp(0.0, 1.0) * ((v - 0.47) * 7.0).clamp(0.0, 1.0)
}
/// Superficie di tutto il terreno.
pub fn ground(sim: &Sim) -> Vec<Option<Mesh>> {
    mesh::ground(3000.0, &sim.soil)
}
/// La zona `k` tocca un nido malato: le sue pareti sono le più care di tutta la mappa.
fn beside(foul: &[&Nest], k: usize) -> bool {
    foul.iter().any(|n| mesh::middle(k).distance(n.at.xz()) < n.reach + 20.0)
}
/// Le zone di terreno da avere già piene per chi arriva in `eye`, e una di loro.
pub fn fine(sim: &Sim, eye: Vec2) -> Vec<usize> {
    if sim.soil.flat() || sim.fence.is_some() {
        return vec![];
    }
    (0..mesh::PLOTS).filter(|k| (mesh::middle(*k) - eye).abs().max_element() < FINE_LAND.0 || beside(&foul(sim), *k)).collect()
}
pub fn plot(sim: &Sim, k: usize) -> Option<Mesh> {
    let foul = foul(sim);
    mesh::plot(&sim.soil, |p| raw(&foul, p), k)
}
/// I cubi di galleria che si vedono da `eye`, e se da vicino; e uno di loro.
pub fn pits(sim: &Sim, eye: Vec3) -> Vec<(usize, bool)> {
    let far = |k: &IVec3| (Vault::corner(*k) + Vault::wide() * 0.5).distance(eye);
    sim.soil.vault.keys.iter().map(far).enumerate().filter(|(_, d)| *d < CAVES.0).map(|(k, d)| (k, d < CAVES.1)).collect()
}
pub fn cave(sim: &Sim, k: usize, fine: bool) -> Option<Mesh> {
    let foul = foul(sim);
    mesh::cave(&sim.soil, |p| raw(&foul, p), sim.soil.vault.keys[k], fine)
}
fn dig(cmd: &mut Commands, mats: &Mats, m: Handle<Mesh>) -> [Entity; 2] {
    let look = (MeshMaterial3d(mats.4.clone()), style::Bare, NotShadowCaster);
    let dark = (MeshMaterial3d(mats.3.clone()), RenderLayers::layer(super::SHADES), super::within(FOG));
    [cmd.spawn((Mesh3d(m.clone()), look, Transform::default())).id(), cmd.spawn((Mesh3d(m), dark, Transform::default())).id()]
}
/// Il terreno già disegnato: di che mondo è, ogni sua zona, e quali sono da rifare.
#[derive(Default)]
pub struct Laid {
    world: Option<(u32, bool)>,
    /// Appena posato: gli oggetti si possono spegnere dal fotogramma dopo.
    new: bool,
    /// Quanti nidi malati c'erano quando si sono disegnate le pareti.
    sick: usize,
    /// Ciò che si vede e ciò che fa ombra.
    zones: Vec<Option<[Entity; 2]>>,
    /// La versione da lontano di ogni zona, e quali hanno ora quella piena.
    far: Vec<Option<Handle<Mesh>>>,
    fine: Vec<bool>,
    read: usize,
    /// Fin dove il colore degli scavi è già a terra, e da quanti fotogrammi aspetta.
    dug: usize,
    wait: u32,
    stale: Vec<usize>,
    /// Zone piene già fatte dal caricamento, per quando ci si avvicina.
    ready: std::collections::HashMap<usize, Option<Handle<Mesh>>>,
}
/// Fin dove il terreno fa ombra.
const FOG: f32 = 170.0;
/// Entro questi metri il terreno è pieno, e si torna alla versione da lontano solo un po' più in là.
const FINE_LAND: (f32, f32) = (72.0, 92.0);
/// Zone prenotate al massimo in un fotogramma da chi si avvicina.
const PLOTS: usize = 3;
/// Il terreno fa ombra da un poco più in basso, o col sole radente si riga d'ombra da solo.
const UNDER: f32 = 0.35;

/// Il terreno disegnato segue quello della simulazione: tutto quando cambia il mondo, a zone quando lo si scava.
pub fn floor(
    mut cmd: Commands,
    mut view: ResMut<View>,
    mats: Res<Mats>,
    look: Res<super::Look>,
    mut skins: ResMut<Assets<super::skin::Skin>>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut laid: Local<Laid>,
    old: Query<Entity, With<Floor>>,
    split: Res<super::afar::Split>,
    mut hide: Query<&mut Visibility, With<Floor>>,
    mut land: ResMut<super::land::Land>,
) {
    let laid = &mut *laid;
    let now = Some((view.epoch, view.sim.soil.flat()));
    let sick = foul(&view.sim).len();
    // dove si vede il paesaggio lontano il terreno vero si spegne
    if split.is_changed() || std::mem::take(&mut laid.new) {
        for (k, e) in laid.zones.iter().enumerate().skip(1) {
            let on = split.real(mesh::middle(k - 1).extend(0.0).xzy());
            for e in e.iter().flatten() {
                if let Ok(mut v) = hide.get_mut(*e) {
                    v.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
                }
            }
        }
    }
    let put = |cmd: &mut Commands, m: Handle<Mesh>| {
        let look = (MeshMaterial3d(mats.4.clone()), style::Bare, NotShadowCaster);
        let dark = (MeshMaterial3d(mats.3.clone()), RenderLayers::layer(super::SHADES), super::within(FOG));
        [
            cmd.spawn((Floor, Mesh3d(m.clone()), look)).id(),
            cmd.spawn((Floor, Mesh3d(m), dark, Transform::from_xyz(0.0, -UNDER, 0.0))).id(),
        ]
    };
    if laid.world != now {
        *laid = Laid { world: now, new: true, sick, read: view.sim.soil.cuts.len(), dug: view.sim.soil.cuts.len(), ..default() };
        old.iter().for_each(|e| cmd.entity(e).despawn());
        // di che cosa è fatta la superficie, un punto ogni mezzo metro: lo legge `skin.wesl`
        let paint = &view.sim.soil.paint;
        let map = (!paint.is_empty()).then(|| images.add(super::skin::map(paint)));
        let cause = &view.sim.soil.cause;
        let why = (!cause.is_empty()).then(|| images.add(super::skin::causes(cause)));
        let soil = &view.sim.soil;
        let high = (!soil.flat()).then(|| images.add(super::land::image(soil)));
        let foot = (!soil.foot.is_empty()).then(|| images.add(super::land::feet(&soil.foot, &view.sim.props)));
        *land = super::land::Land::new(high.clone(), land.round);
        for h in [&mats.0, &mats.4, &mats.5] {
            if let Some(mut s) = skins.get_mut(h) {
                (s.extension.land, s.extension.foot) = (high.clone(), foot.clone());
                s.extension.paint = map.clone();
                s.extension.cause = why.clone();
            }
        }
        // il deposito è sospeso nel vuoto
        if view.sim.fence.is_some() {
            return;
        }
        let all = view.ground.take().unwrap_or_else(|| ground(&view.sim));
        let all: Vec<_> = all.into_iter().map(|m| m.map(|m| meshes.add(m))).collect();
        laid.zones = all.iter().map(|m| m.clone().map(|m| put(&mut cmd, m))).collect();
        laid.fine = vec![false; all.len()];
        laid.far = all;
        // attorno all'arrivo il terreno pieno c'è già
        let eye = view.sim.players[0].pos.xz();
        for (k, m) in std::mem::take(&mut view.first.land) {
            if (mesh::middle(k) - eye).abs().max_element() >= FINE_LAND.0 {
                laid.ready.insert(k, m);
                continue;
            }
            laid.fine[k + 1] = true;
            if let (Some(m), Some(z)) = (m, laid.zones.get_mut(k + 1)) {
                match z {
                    Some(e) => e.iter().for_each(|e| _ = cmd.entity(*e).insert(Mesh3d(m.clone()))),
                    None => *z = Some(put(&mut cmd, m)),
                }
            }
        }
        // il primo pezzo è tutto il piano attorno: il suo centro non dice quanto è lontano
        if let Some(Some(e)) = laid.zones.first() {
            e.iter().for_each(|e| _ = cmd.entity(*e).remove::<bevy::camera::visibility::VisibilityRange>());
        }
        return;
    }
    // un nido è guarito: la carne sulle pareti sparisce, una zona alla volta
    if laid.sick != sick {
        laid.sick = sick;
        let foul = foul(&view.sim);
        laid.ready.retain(|k, _| beside(&foul, *k));
        laid.stale = (0..mesh::PLOTS).filter(|k| laid.fine.get(k + 1) == Some(&true)).collect();
    }
    let cuts = &view.sim.soil.cuts;
    for (lo, hi) in &cuts[laid.read.min(cuts.len())..] {
        for k in mesh::plots(*lo, *hi) {
            laid.ready.remove(&k);
            // da lontano una buca non si vede: la zona si rifà quando ci si avvicina
            if laid.fine.get(k + 1) == Some(&true) && !laid.stale.contains(&k) {
                laid.stale.push(k);
            }
        }
    }
    laid.read = cuts.len();
    // attorno a chi guarda il terreno è pieno, il resto è la versione leggera
    if laid.zones.len() > 1 {
        let eye = look.eye().xz();
        let far = |k: usize| (mesh::middle(k) - eye).abs().max_element();
        for k in 0..mesh::PLOTS {
            if laid.fine[k + 1] && far(k) > FINE_LAND.1 {
                laid.fine[k + 1] = false;
                laid.stale.retain(|s| *s != k);
                if let (Some(e), Some(m)) = (laid.zones[k + 1], &laid.far[k + 1]) {
                    e.iter().for_each(|e| _ = cmd.entity(*e).insert(Mesh3d(m.clone())));
                }
            }
        }
        if laid.stale.len() < PLOTS {
            let mut next: Vec<_> = (0..mesh::PLOTS).filter(|k| !laid.fine[k + 1]).map(|k| (far(k), k)).filter(|f| f.0 < FINE_LAND.0).collect();
            next.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, k) in next.into_iter().take(PLOTS) {
                laid.fine[k + 1] = true;
                let Some(m) = laid.ready.remove(&k) else {
                    laid.stale.push(k);
                    continue;
                };
                match (m, laid.zones[k + 1]) {
                    (Some(m), Some(e)) => e.iter().for_each(|e| _ = cmd.entity(*e).insert(Mesh3d(m.clone()))),
                    (Some(m), None) => laid.zones[k + 1] = Some(put(&mut cmd, m)),
                    _ => {}
                }
            }
        }
    }
    let made = super::load::spell("zone", &laid.stale, 2.0, |k| plot(&view.sim, *k));
    for (k, m) in laid.stale.drain(..made.len()).zip(made) {
        let (Some(e), Some(m)) = (laid.zones.get_mut(k + 1), m) else { continue };
        let m = meshes.add(m);
        match e {
            Some(e) => e.iter().for_each(|e| _ = cmd.entity(*e).insert(Mesh3d(m.clone()))),
            None => *e = Some(put(&mut cmd, m)),
        }
    }
    // il colore dello scavo arriva insieme alla forma, o per un attimo si vede terra smossa su un prato piatto
    if laid.stale.is_empty() || laid.wait > 12 {
        land.dig(&view.sim.soil, laid.dug);
        (laid.dug, laid.wait) = (laid.read, 0);
    } else if laid.dug < laid.read {
        laid.wait += 1;
    }
}

/// Le gallerie disegnate: di quale mondo, e per ogni cubo versione, finezza e oggetti.
#[derive(Default)]
pub struct Caves {
    world: Option<(u32, usize)>,
    done: Vec<(u32, bool, Option<[Entity; 2]>)>,
}
/// Da dove si vedono, e fin dove le pareti hanno il rilievo.
const CAVES: (f32, f32) = (130.0, 34.0);

/// Le pareti di gallerie e tane: solo i cubi vicini, e si rifanno quando qualcuno ci scava.
pub fn caves(
    mut cmd: Commands,
    mut view: ResMut<View>,
    mats: Res<Mats>,
    look: Res<super::Look>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut drawn: Local<Caves>,
) {
    let early = if view.first.caves.is_empty() { default() } else { std::mem::take(&mut view.first.caves) };
    let vault = &view.sim.soil.vault;
    let sick = foul(&view.sim).len();
    if drawn.world.map(|w| w.0) != Some(view.epoch) {
        for e in drawn.done.drain(..).filter_map(|d| d.2).flatten() {
            cmd.entity(e).despawn();
        }
        drawn.done.resize(vault.keys.len(), (0, false, None));
        // quelle attorno all'arrivo le ha già fatte il caricamento
        for (k, (fine, m)) in early {
            drawn.done[k] = (vault.rev(vault.keys[k]), fine, m.map(|m| dig(&mut cmd, &mats, m)));
        }
    } else if drawn.world != Some((view.epoch, sick)) {
        // un nido è guarito: le pareti si rifanno un poco per volta, e intanto restano quelle di prima
        drawn.done.iter_mut().for_each(|d| d.0 = u32::MAX);
    }
    drawn.world = Some((view.epoch, sick));
    drawn.done.resize(vault.keys.len(), (0, false, None));
    let eye = look.eye();
    let mut todo: Vec<(f32, usize, bool)> = vec![];
    for (k, key) in vault.keys.iter().enumerate() {
        let d = (Vault::corner(*key) + Vault::wide() * 0.5).distance(eye);
        let (rev, fine, all) = &mut drawn.done[k];
        if d > CAVES.0 + 10.0 {
            if let Some(e) = all.take() {
                e.iter().for_each(|e| cmd.entity(*e).despawn());
            }
            *rev = 0;
        } else if d < CAVES.0 {
            // un poco di margine, o sul confine si rifarebbe di continuo
            let want = d < CAVES.1 + if *fine { 6.0 } else { 0.0 };
            if *rev != vault.rev(*key) || *fine != want {
                todo.push((d, k, want));
            }
        }
    }
    todo.sort_by(|a, b| a.0.total_cmp(&b.0));
    let made = super::load::spell("gallerie", &todo, 2.5, |(_, k, fine)| cave(&view.sim, *k, *fine));
    for ((_, k, fine), m) in todo.into_iter().zip(made) {
        let d = &mut drawn.done[k];
        (d.0, d.1) = (vault.rev(vault.keys[k]), fine);
        match (m.map(|m| meshes.add(m)), d.2) {
            (Some(m), Some(e)) => e.iter().for_each(|e| _ = cmd.entity(*e).insert(Mesh3d(m.clone()))),
            (Some(m), None) => d.2 = Some(dig(&mut cmd, &mats, m)),
            (None, Some(e)) => {
                e.iter().for_each(|e| cmd.entity(*e).despawn());
                d.2 = None;
            }
            (None, None) => {}
        }
    }
}

/// Rumore liscio, 0..1.
fn noise(p: Vec2, s: u32) -> f32 {
    let (i, f) = (p.floor(), p - p.floor());
    let f = f * f * (3.0 - 2.0 * f);
    let h = |x: f32, y: f32| hash3(IVec3::new((i.x + x) as i32, (i.y + y) as i32, 0), s);
    h(0.0, 0.0).lerp(h(1.0, 0.0), f.x).lerp(h(0.0, 1.0).lerp(h(1.0, 1.0), f.x), f.y)
}

/// Quanto `q` (nel mondo, dall'alto) sta dentro una delle arterie: 1 sull'asse, 0 fuori.
fn cord(n: &Nest, mine: &[u8], q: Vec2) -> f32 {
    // serpeggiano, e ogni tanto si gonfiano
    let bent = q + (vec2(noise(q * 0.7, 21), noise(q * 0.7, 22)) - 0.5) * 1.5;
    let near = mine.iter().flat_map(|&k| n.cords[k as usize].path.windows(2)).map(|w| {
        let d = w[1] - w[0];
        let t = ((bent - w[0]).dot(d) / d.length_squared().max(1e-3)).clamp(0.0, 1.0);
        bent.distance(w[0] + d * t)
    });
    let fat = CORD * (0.75 + 0.5 * noise(q * 1.1, 23));
    (1.0 - near.fold(9.0, f32::min) / fat).max(0.0)
}

/// Un punto della superficie: dov'è, quanto è vena, quanto è incavato.
fn skin(nest: &Nest, mine: &[u8], soil: &Soil, q: Vec2) -> (Vec3, f32, f32, f32) {
    let n = &nest.filth;
    // le caselle sfumano tra loro
    let c = q / CELL - 0.5;
    let (i, f) = (c.floor(), c - c.floor());
    let f = f * f * (3.0 - 2.0 * f);
    let g = |x: f32, y: f32| n.cell((i.x + x) as i32, (i.y + y) as i32);
    let v = g(0.0, 0.0).lerp(g(1.0, 0.0), f.x).lerp(g(0.0, 1.0).lerp(g(1.0, 1.0), f.x), f.y);
    let tube = if mine.is_empty() { 0.0 } else { cord(nest, mine, q + vec2(n.at.x, n.at.z)) };
    // sopra la bocca di una galleria non c'è niente su cui stare
    let gone = soil.open(n.at + vec3(q.x, 0.0, q.y));
    if v <= 0.0 && tube <= 0.0 || gone {
        return (soil.bare_on(n.at + vec3(q.x, 0.0, q.y)) - Vec3::Y * 0.03, 0.0, 0.5, -0.03);
    }
    // bolle e colate
    let lump = noise(q * 1.6, 3) * 0.6 + noise(q * 4.1, 4) * 0.4;
    let ridge = |p: Vec2, s: u32| 1.0 - (noise(p, s) - 0.5).abs() * 2.0;
    let bent = q + vec2(noise(q * 1.3, 7), noise(q * 1.3, 8)) * 0.9;
    let vein = ((ridge(bent * 0.75, 5) - 0.90) / 0.09).clamp(0.0, 1.0) * ((v - 0.35) * 3.0).clamp(0.0, 1.0);
    // sulle pareti ne sale appena un orlo
    let steep = soil.bare_slope(n.at + vec3(q.x, 0.0, q.y)).length();
    let v = v * (1.0 - (steep - 0.9) / 0.9).clamp(0.0, 1.0);
    // il bordo dello sporco è dove finisce lo sporco: niente chiazzette che spuntano da uno strato sottile
    let mut h = v * (0.07 + 0.26 * lump) - 0.030 * (1.0 - (v * 6.0).min(1.0)) - vein * 0.025 * v.min(0.5);
    // l'arteria sta sopra a tutto, tonda
    let round = tube * tube * (3.0 - 2.0 * tube);
    h += round * (0.24 + 0.05 * lump);
    let at = soil.bare_on(n.at + vec3(q.x, 0.0, q.y)) + Vec3::Y * h.max(-0.05);
    (at, (vein * 0.9).max(((tube - 0.12) * 2.4).clamp(0.0, 0.95)), 0.30 + 0.35 * lump + 0.2 * round, h)
}

fn tile(nest: &Nest, mine: &[u8], soil: &Soil, k: usize) -> Option<Mesh> {
    let n = &nest.filth;
    let (x, z) = ((k % n.tiles * TILE) as i32, (k / n.tiles * TILE) as i32);
    let t = TILE as i32;
    let any = |f: &dyn Fn(i32, i32) -> bool| (-2..t + 2).any(|j| (-2..t + 2).any(|i| f(x + i, z + j)));
    let dirty = !mine.is_empty() || any(&|x, z| n.cell(x, z) > 0.0);
    let step = CELL / FINE as f32;
    let from = vec2(x as f32, z as f32) * CELL;
    let dirt = || {
        mesh::sheet(TILE * FINE, [mat::FILTH, mat::VEIN], |x, z| {
            skin(nest, mine, soil, from + vec2(x as f32, z as f32) * step)
        })
    };
    let dirt = if dirty { dirt() } else { None };
    // dove è passata la pulizia il pavimento resta chiaro e lucido
    let floor = || {
        mesh::sheet(TILE * FINE, [mat::WASHED; 2], |x, z| {
            let q = from + vec2(x as f32, z as f32) * step;
            let c = q / CELL - 0.5;
            let (i, f) = (c.floor(), c - c.floor());
            let g = |x: f32, y: f32| n.washed((i.x + x) as i32, (i.y + y) as i32) as i32 as f32;
            let v = g(0.0, 0.0).lerp(g(1.0, 0.0), f.x).lerp(g(0.0, 1.0).lerp(g(1.0, 1.0), f.x), f.y);
            let h = if v > 0.4 && !soil.open(n.at + vec3(q.x, 0.0, q.y)) { 0.018 } else { -0.01 };
            (soil.bare_on(n.at + vec3(q.x, 0.0, q.y)) + Vec3::Y * h, 0.0, 0.8, h)
        })
    };
    let floor = if any(&|x, z| n.washed(x, z)) { floor() } else { None };
    match (dirt, floor) {
        (Some(mut a), Some(b)) => {
            if let Err(e) = a.merge(&b) {
                warn!("pavimento pulito: {e}");
            }
            Some(a)
        }
        (a, b) => a.or(b),
    }
}

/// Le arterie che toccano ogni riquadro.
fn cords(nest: &Nest) -> Vec<Vec<u8>> {
    let n = &nest.filth;
    let side = TILE as f32 * CELL;
    let mut out = vec![vec![]; n.revs.len()];
    for (k, c) in nest.cords.iter().enumerate() {
        for w in c.path.windows(2) {
            let steps = (w[0].distance(w[1]) / 0.5).ceil().max(1.0);
            for i in 0..=steps as usize {
                let p = w[0].lerp(w[1], i as f32 / steps) - vec2(n.at.x, n.at.z);
                for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let q = ((p + vec2(dx, dz) * 1.2) / side).floor();
                    let ok = |v: f32| v >= 0.0 && v < n.tiles as f32;
                    if ok(q.x) && ok(q.y) {
                        let t: &mut Vec<u8> = &mut out[q.x as usize + q.y as usize * n.tiles];
                        if !t.contains(&(k as u8)) {
                            t.push(k as u8);
                        }
                    }
                }
            }
        }
    }
    out
}

/// Ogni riquadro di sporco di ogni nido.
fn squares(sim: &Sim) -> Vec<(usize, usize)> {
    sim.nests.iter().enumerate().flat_map(|(i, n)| (0..n.filth.revs.len()).map(move |k| (i, k))).collect()
}
/// Le arterie delle gole ancora vive.
fn live(n: &Nest, all: &[u8]) -> Vec<u8> {
    all.iter().copied().filter(|&c| n.throats[c as usize].alive).collect()
}
/// Tutti i riquadri insieme, prima che si cominci a giocare.
pub fn tiles(sim: &Sim) -> Vec<Option<Mesh>> {
    let all = squares(sim);
    if all.is_empty() {
        return vec![];
    }
    let cords: Vec<_> = sim.nests.iter().map(cords).collect();
    let cords = &cords;
    std::thread::scope(|s| {
        let jobs: Vec<_> = all
            .chunks(all.len().div_ceil(8))
            .map(|part| {
                s.spawn(move || {
                    let one = |&(i, k): &(usize, usize)| {
                        let n = &sim.nests[i];
                        tile(n, &live(n, &cords[i][k]), &sim.soil, k)
                    };
                    part.iter().map(one).collect::<Vec<_>>()
                })
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    })
}

/// Ridisegna i riquadri di sporco cambiati, pochi per volta.
fn dirt(
    cmd: &mut Commands,
    sim: &Sim,
    baked: Option<Vec<Option<Mesh>>>,
    mats: &Mats,
    meshes: &mut Assets<Mesh>,
    drawn: &mut Drawn,
) {
    let all = squares(sim);
    if all.is_empty() {
        return;
    }
    if drawn.tiles.is_empty() {
        drawn.cords = sim.nests.iter().map(cords).collect();
        drawn.alive = sim.nests.iter().map(|n| n.throats.iter().map(|l| l.alive).collect()).collect();
        drawn.next = 0;
        let made = baked.unwrap_or_else(|| tiles(sim));
        drawn.tiles = sim.nests.iter().map(|n| vec![(0, None); n.filth.revs.len()]).collect();
        for (&(i, k), m) in all.iter().zip(made) {
            let e = m.map(|m| {
                let skin = (Mesh3d(meshes.add(m)), MeshMaterial3d(mats.4.clone()));
                cmd.spawn((skin, style::Bare, NotShadowCaster, super::within(super::SIGHT), Transform::default())).id()
            });
            drawn.tiles[i][k] = (sim.nests[i].filth.revs[k], e);
        }
        return;
    }
    // morta una gola, la sua arteria si affloscia
    for (i, n) in sim.nests.iter().enumerate() {
        for (c, l) in n.throats.iter().enumerate() {
            if drawn.alive[i][c] != l.alive {
                drawn.alive[i][c] = l.alive;
                for k in 0..drawn.cords[i].len() {
                    if drawn.cords[i][k].contains(&(c as u8)) {
                        drawn.tiles[i][k].0 = u32::MAX;
                    }
                }
            }
        }
    }
    let mut left = BUDGET;
    for _ in 0..all.len() {
        let (i, k) = all[drawn.next % all.len()];
        let n = &sim.nests[i];
        let (old, rev) = (drawn.tiles[i][k], n.filth.revs[k]);
        if old.0 != rev {
            if left == 0 {
                break;
            }
            left -= 1;
            let e = match (tile(n, &live(n, &drawn.cords[i][k]), &sim.soil, k), old.1) {
                (Some(m), Some(e)) => {
                    cmd.entity(e).insert(Mesh3d(meshes.add(m)));
                    Some(e)
                }
                (Some(m), None) => {
                    let skin = (Mesh3d(meshes.add(m)), MeshMaterial3d(mats.4.clone()));
                    Some(cmd.spawn((skin, style::Bare, NotShadowCaster, super::within(super::SIGHT), Transform::default())).id())
                }
                (None, Some(e)) => {
                    cmd.entity(e).despawn();
                    None
                }
                (None, None) => None,
            };
            drawn.tiles[i][k] = (rev, e);
        }
        drawn.next = (drawn.next + 1) % all.len();
    }
}

/// Le luci che servono ora: dove, quanto lontano, quanto forte, di che colore.
fn lights(sim: &Sim, t: f32) -> Vec<(Vec3, f32, f32, Color)> {
    let mut out = vec![];
    for n in &sim.nests {
        for (k, l) in n.lamps.iter().enumerate() {
            let (power, color) = match n.pure {
                None => {
                    // respira, e si spegne gola dopo gola
                    let live = l.throats.iter().filter(|&&i| n.throats[i].alive).count() as f32
                        / l.throats.len().max(1) as f32;
                    let live = if l.throats.is_empty() { 0.7 } else { live };
                    let beat = 0.8 + 0.2 * (t * 2.1 + k as f32 * 1.7).sin();
                    // quello dorato si riconosce da fuori
                    let tone = if n.gilded { Color::srgb(1.0, 0.72, 0.28) } else { Color::srgb_from_array(l.tone) };
                    ((0.35 + 0.65 * live) * l.power * beat * if n.gilded { 1.5 } else { 1.0 }, tone)
                }
                Some(p) => {
                    let (rise, fade) = shine(p);
                    (l.power * (0.7 + 1.8 * rise * fade), Color::srgb(1.0, 0.84, 0.55))
                }
            };
            out.push((l.at, l.far, power, color));
        }
        // una gola viva si vede sempre, da qualunque punto della stanza: una brace davanti alla bocca che batte piano
        for (k, l) in n.throats.iter().enumerate().filter(|l| l.1.alive) {
            let beat = 0.75 + 0.25 * (t * 2.6 + k as f32 * 1.9).sin();
            out.push((l.center() + l.gaze() * 1.3 * l.size, 15.0, 0.55 * beat * l.size, Color::srgb(1.0, 0.36, 0.10)));
        }
        // chi sta per partorire si accende: è l'avviso
        for l in n.throats.iter().filter(|l| l.alive && l.open() > 0.0) {
            let beat = match l.phase {
                Phase::Gape(..) => 1.0,
                _ => l.open() * (0.7 + 0.3 * (t * 19.0).sin()),
            };
            // la luce viene da dentro il pozzo, e i petali la tagliano
            let at = l.center() - l.gaze() * 0.35 * l.size;
            out.push((at, 9.0, 0.42 * beat * l.size, Color::srgb(1.0, 0.42, 0.16)));
        }
    }
    if let Some(h) = &sim.soil.hulk {
        out.extend(h.lamps().into_iter().enumerate().map(|(k, (at, far, power, tone))| {
            let beat = 0.82 + 0.18 * (t * 1.4 + k as f32 * 1.7).sin();
            (at, far, power * beat, Color::srgb_from_array(tone))
        }));
    }
    out
}

#[allow(clippy::type_complexity)]
pub fn update(
    mut cmd: Commands,
    mut view: ResMut<View>,
    mats: Res<Mats>,
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut drawn: Local<Drawn>,
    mut lamps: Query<(&mut Transform, &mut PointLight), (With<Sick>, Without<Column>)>,
    mut columns: Query<(&Column, &mut Transform, &mut Visibility)>,
    look: Res<super::Look>,
) {
    if view.epoch != drawn.epoch {
        drawn.tiles.drain(..).flatten().filter_map(|t| t.1).for_each(|e| cmd.entity(e).despawn());
        drawn.epoch = view.epoch;
    }
    let baked = view.dirt.take();
    let sim = &view.sim;
    dirt(&mut cmd, sim, baked, &mats, &mut meshes, &mut drawn);

    let eye = look.eye();
    let mut want = lights(sim, time.elapsed_secs());
    want.retain(|l| l.0.distance(eye) < DIM.1);
    want.sort_by(|a, b| a.0.distance_squared(eye).total_cmp(&b.0.distance_squared(eye)));
    let mut want = want.into_iter();
    for (mut at, mut light) in &mut lamps {
        let Some((p, far, power, color)) = want.next() else {
            light.intensity = 0.0;
            continue;
        };
        let dim = 1.0 - ((p.distance(eye) - DIM.0) / (DIM.1 - DIM.0)).clamp(0.0, 1.0);
        (at.translation, light.range, light.color) = (p, far, color);
        light.intensity = power * dim * 1e6;
    }
    for (c, mut at, mut seen) in &mut columns {
        let up = sim.nests.get(c.0).and_then(|n| Some((n, shine(n.pure?)))).filter(|(_, s)| s.1 > 0.0);
        // sul nido dorato, finché è vivo, un filo d'oro fino in cielo: si vede da tutta la zona
        if let Some(n) = sim.nests.get(c.0).filter(|n| n.gilded && n.pure.is_none()) {
            *seen = Visibility::Inherited;
            let far = n.at.distance(look.eye());
            let r = (0.0045 * far).clamp(0.5, 3.2) * (1.0 + 0.10 * (time.elapsed_secs() * 1.3).sin());
            *at = Transform::from_translation(n.at + Vec3::Y * 80.0).with_scale(vec3(r, 160.0, r));
            continue;
        }
        *seen = if up.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        if let Some((n, (rise, fade))) = up {
            let r = (0.4 + (3.0 + n.reach * 0.2) * rise) * fade.powf(0.6) + 0.02;
            *at = Transform::from_translation(n.at + Vec3::Y * 20.0).with_scale(vec3(r, 40.0, r));
        }
    }
}

/// La colonna di luce dopo la purificazione: quanto è salita e quanto ne resta.
fn shine(p: f32) -> (f32, f32) {
    ((p / 0.35).min(1.0), (1.0 - (p - 2.2) / 2.5).clamp(0.0, 1.0))
}
