//! La creatura enorme sullo schermo. Ogni suo pezzo è un albero di cubi: vicino a chi guarda cubi piccoli e fini,
//! lontano pochi cubi larghi, e tutti costano uguale. Le mesh si fanno in sottofondo; finché una non è pronta si vede
//! quella più grossa.
use super::mesh::{Buf, Paint, strongest};
use super::{Mats, SHADES, View};
use crate::sim::hulk::{SIDE, STEP, Volume};
use crate::sim::voxel::mat;
use bevy::camera::visibility::RenderLayers;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, futures::check_ready};
use std::collections::HashMap;

/// Il cubo più largo è un blocco raddoppiato tante volte.
const TOP: u8 = 3;
/// Entro questi metri un cubo di quel livello si divide in otto.
const SPLIT: [f32; TOP as usize + 1] = [0.0, 34.0, 110.0, 280.0];
/// Le ombre le fa questo livello, un po' più magro della forma vera.
const SHADE: u8 = 2;
const THIN: f32 = 0.9;
/// Punti attorno a un cubo che servono a verso e ombre.
const PAD: i32 = 4;
/// Lavori in corso al massimo, e quanti se ne preparano in un fotogramma.
const BUSY: usize = 28;
const START: usize = 8;

type Key = (u8, IVec3);
#[derive(Default)]
struct Tile {
    /// Com'era la carne quando è stata chiesta.
    rev: u32,
    ready: bool,
    seen: Option<Entity>,
    dark: Option<Entity>,
    work: Option<Task<[Option<Mesh>; 2]>>,
}
struct Limb {
    root: Entity,
    tiles: HashMap<Key, Tile>,
    /// Le revisioni sommate l'ultima volta che le ho guardate.
    sum: u32,
}
#[derive(Default)]
pub struct Drawn {
    epoch: u32,
    limbs: Vec<Limb>,
}

/// I punti di un cubo: distanza e materia, con un margine.
struct Sample {
    n: i32,
    step: f32,
    lo: Vec3,
    d: Vec<i8>,
    m: Vec<u8>,
}
impl Sample {
    /// Niente se tutto è vuoto o tutto pieno.
    fn take(v: &Volume, (level, at): Key) -> Option<Sample> {
        let s = 1 << level;
        let n = SIDE + 2 * PAD + 1;
        let base = at * SIDE * s - PAD * s;
        let mut out = Sample {
            n,
            step: STEP * s as f32,
            lo: v.lo + base.as_vec3() * STEP,
            d: Vec::with_capacity((n * n * n) as usize),
            m: Vec::with_capacity((n * n * n) as usize),
        };
        let (mut air, mut full) = (false, false);
        for z in 0..n {
            for y in 0..n {
                for x in 0..n {
                    let (d, m) = v.node(base + IVec3::new(x, y, z) * s);
                    out.d.push(d);
                    out.m.push(m);
                    air |= d > 0;
                    full |= d <= 0;
                }
            }
        }
        (air && full).then_some(out)
    }
    fn at(&self, c: IVec3) -> usize {
        (c.x + self.n * (c.y + self.n * c.z)) as usize
    }
    fn d(&self, c: IVec3) -> f32 {
        self.d[self.at(c.clamp(IVec3::ZERO, IVec3::splat(self.n - 1)))] as f32
    }
    /// Verso fuori, sfumato tra gli angoli della cella.
    fn normal(&self, c: IVec3, f: Vec3) -> Vec3 {
        let mut sum = Vec3::ZERO;
        for k in 0..8 {
            let o = IVec3::new(k & 1, k >> 1 & 1, k >> 2);
            let w = Vec3::select(o.cmpeq(IVec3::ONE), f, 1.0 - f);
            let q = c + o;
            let g = |a: IVec3| self.d(q + a) - self.d(q - a);
            sum += vec3(g(IVec3::X), g(IVec3::Y), g(IVec3::Z)) * w.element_product();
        }
        sum.normalize_or(Vec3::Y)
    }
    /// Quanto è incavato qui: guardo quanto spazio c'è davanti.
    fn occl(&self, q: Vec3, n: Vec3) -> f32 {
        let free = |far: f32| {
            let c = (q + n * far / self.step).round().as_ivec3();
            // oltre i due metri le distanze non sono scritte
            (self.d(c) / 60.0 / far.min(2.0)).clamp(-0.2, 1.0)
        };
        (0.47 + 0.16 * (1.0 - free(0.9)) + 0.20 * (1.0 - free(1.9)) + 0.20 * (1.0 - free(3.6))).clamp(0.3, 0.95)
    }
    fn mesh(&self, thin: f32) -> Option<Mesh> {
        let near: [IVec3; 8] = std::array::from_fn(|k| IVec3::new(k as i32 & 1, k as i32 >> 1 & 1, k as i32 >> 2));
        let side = SIDE + 2;
        let slot = |c: IVec3| {
            let c = c - (PAD - 1);
            (c.x + side * (c.y + side * c.z)) as usize
        };
        struct Dot {
            at: Vec3,
            nor: Vec3,
            coat: Paint,
        }
        let mut ids = vec![u32::MAX; (side * side * side) as usize];
        let mut dots: Vec<Dot> = vec![];
        for z in PAD - 1..=PAD + SIDE {
            for y in PAD - 1..=PAD + SIDE {
                for x in PAD - 1..=PAD + SIDE {
                    let c = IVec3::new(x, y, z);
                    let v = near.map(|o| self.d[self.at(c + o)] as f32 + 0.5);
                    let inside = v.iter().filter(|d| **d < 0.0).count();
                    if inside == 0 || inside == 8 {
                        continue;
                    }
                    let (mut sum, mut n) = (Vec3::ZERO, 0.0);
                    for (i, j) in super::mesh::EDGES {
                        if (v[i] < 0.0) != (v[j] < 0.0) {
                            sum += near[i].as_vec3().lerp(near[j].as_vec3(), v[i] / (v[i] - v[j]));
                            n += 1.0;
                        }
                    }
                    let f = sum / n;
                    let nor = self.normal(c, f);
                    let mut mats = [(0u8, 0.0f32); 4];
                    for (o, d) in near.iter().zip(v) {
                        if d < 0.0 {
                            let m = self.m[self.at(c + *o)];
                            let w = 1.0 / (0.15 + o.as_vec3().distance_squared(f));
                            if let Some(s) = mats.iter_mut().find(|s| s.0 == m || s.0 == 0) {
                                *s = (m, s.1 + w);
                            }
                        }
                    }
                    if mats[0].0 == 0 {
                        mats[0] = (mat::FLESH, 1.0);
                    }
                    let q = c.as_vec3() + f;
                    ids[slot(c)] = dots.len() as u32;
                    dots.push(Dot {
                        at: self.lo + q * self.step - nor * thin,
                        nor,
                        coat: Paint { occl: self.occl(q, nor), mats },
                    });
                }
            }
        }
        let mut b = Buf::default();
        let mut done: Vec<Vec<([u8; 3], u32)>> = vec![vec![]; dots.len()];
        // i lati con una faccia sola sono il bordo del cubo
        let mut rim: HashMap<(u32, u32), (u32, u32)> = HashMap::new();
        for z in PAD..PAD + SIDE {
            for y in PAD..PAD + SIDE {
                for x in PAD..PAD + SIDE {
                    let c = IVec3::new(x, y, z);
                    let here = self.d[self.at(c)] < 0;
                    for (a, u, w) in
                        [(IVec3::X, IVec3::Y, IVec3::Z), (IVec3::Y, IVec3::Z, IVec3::X), (IVec3::Z, IVec3::X, IVec3::Y)]
                    {
                        if here == (self.d[self.at(c + a)] < 0) {
                            continue;
                        }
                        let q = [c - u - w, c - w, c, c - u].map(|q| ids[slot(q)]);
                        let q = if here { q } else { [q[0], q[3], q[2], q[1]] };
                        let v = q.map(|k| &dots[k as usize]);
                        let coat = v.map(|v| &v.coat);
                        let kinds = strongest(&coat);
                        let at: [u32; 4] = std::array::from_fn(|k| {
                            let known = &mut done[q[k] as usize];
                            if let Some(i) = known.iter().find(|i| i.0 == kinds) {
                                return i.1;
                            }
                            let w = kinds.map(|m| coat[k].mats.iter().find(|x| x.0 == m && m != 0).map_or(0.0, |x| x.1));
                            let sum = (w[0] + w[1] + w[2]).max(1e-4);
                            let i = b.pos.len() as u32;
                            b.vertex(v[k].at, v[k].nor, kinds, [w[1] / sum, w[2] / sum], coat[k].occl, 0.0);
                            known.push((kinds, i));
                            i
                        });
                        if v[0].at.distance_squared(v[2].at) <= v[1].at.distance_squared(v[3].at) {
                            b.idx.extend([at[0], at[1], at[2], at[0], at[2], at[3]]);
                        } else {
                            b.idx.extend([at[1], at[2], at[3], at[1], at[3], at[0]]);
                        }
                        for k in 0..4 {
                            let j = (k + 1) % 4;
                            if rim.remove(&(q[j], q[k])).is_none() {
                                rim.insert((q[k], q[j]), (at[k], at[j]));
                            }
                        }
                    }
                }
            }
        }
        if b.idx.is_empty() {
            return None;
        }
        // un orlo che rientra nella carne copre le fessure con i cubi di un altro livello
        let mut edges: Vec<_> = rim.into_iter().collect();
        edges.sort_unstable();
        for ((p, q), (i, j)) in edges {
            let [low, next] = [(p, i), (q, j)].map(|(p, i)| {
                let d = &dots[p as usize];
                b.again(i, d.at - d.nor * self.step * 0.8)
            });
            b.idx.extend([i, low, next, i, next, j]);
        }
        b.mesh()
    }
}

/// Distanza da `p` al cubo.
fn away(v: &Volume, (level, at): Key, p: Vec3) -> f32 {
    let wide = SIDE as f32 * STEP * (1 << level) as f32;
    let lo = v.lo + at.as_vec3() * wide;
    (p - p.clamp(lo, lo + wide)).length()
}
fn sum(v: &Volume, (level, at): Key) -> u32 {
    let n = 1 << level;
    let all = (0..n * n * n).map(|k| at * n + IVec3::new(k % n, k / n % n, k / n / n));
    all.filter_map(|b| v.index(b)).fold(0, |s, i| s.wrapping_add(v.revs[i]))
}
fn kids((level, at): Key) -> [Key; 8] {
    std::array::from_fn(|k| (level - 1, at * 2 + IVec3::new(k as i32 & 1, k as i32 >> 1 & 1, k as i32 >> 2)))
}

/// Sceglie quali cubi si vedono, e segna quelli che mancano con quanto sono lontani.
fn choose(v: &Volume, tiles: &HashMap<Key, Tile>, key: Key, eye: Vec3, show: &mut Vec<Key>, want: &mut Vec<(f32, Key)>) -> bool {
    let d = away(v, key, eye);
    let ready = tiles.get(&key).is_some_and(|t| t.ready);
    if !ready {
        // prima i cubi larghi, dappertutto
        want.push((d - key.0 as f32 * 1000.0, key));
    }
    if key.0 > 0 && d < SPLIT[key.0 as usize] {
        let from = show.len();
        let all = kids(key).map(|k| choose(v, tiles, k, eye, show, want));
        if all.iter().all(|r| *r) {
            return true;
        }
        if ready {
            show.truncate(from);
        }
    }
    if ready {
        show.push(key);
    }
    ready
}

pub fn update(
    mut cmd: Commands,
    view: Res<View>,
    look: Res<super::Look>,
    mats: Res<Mats>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut drawn: Local<Drawn>,
    mut tr: Query<&mut Transform, Without<super::Cam>>,
) {
    let hulk = view.sim.soil.hulk.as_deref();
    if drawn.epoch != view.epoch || hulk.is_none() {
        drawn.limbs.drain(..).for_each(|l| cmd.entity(l.root).despawn());
        drawn.epoch = view.epoch;
    }
    let Some(hulk) = hulk else { return };
    let pool = AsyncComputeTaskPool::get();
    let mut busy: usize = drawn.limbs.iter().flat_map(|l| l.tiles.values()).filter(|t| t.work.is_some()).count();
    let mut start = START;
    for (k, part) in hulk.parts.iter().enumerate() {
        let v = &part.vol;
        let at = part.prev.translation.lerp(part.pose.translation, view.alpha);
        let turn = part.prev.rotation.slerp(part.pose.rotation, view.alpha);
        let t = Transform::from_translation(at).with_rotation(turn);
        if drawn.limbs.len() <= k {
            let root = cmd.spawn((t, Visibility::default())).id();
            drawn.limbs.push(Limb { root, tiles: HashMap::new(), sum: 0 });
        }
        let limb = &mut drawn.limbs[k];
        if let Ok(mut q) = tr.get_mut(limb.root) {
            q.set_if_neq(t);
        }
        // ciò che è pronto
        for (key, tile) in &mut limb.tiles {
            let Some(done) = tile.work.as_mut().and_then(check_ready) else { continue };
            (tile.work, tile.ready) = (None, true);
            busy = busy.saturating_sub(1);
            let [seen, dark] = done.map(|m| m.map(|m| meshes.add(m)));
            match (seen, tile.seen) {
                (Some(m), Some(e)) => _ = cmd.entity(e).insert(Mesh3d(m)),
                (Some(m), None) => {
                    let look = (MeshMaterial3d(mats.7.clone()), MeshTag::new(2), NotShadowCaster, Visibility::Hidden);
                    let e = cmd.spawn((Mesh3d(m), look, Transform::default(), ChildOf(limb.root))).id();
                    if key.0 > 0 {
                        cmd.entity(e).insert(super::style::Bare);
                    }
                    tile.seen = Some(e);
                }
                (None, Some(e)) => {
                    cmd.entity(e).despawn();
                    tile.seen = None;
                }
                _ => {}
            }
            match (dark, tile.dark) {
                (Some(m), Some(e)) => _ = cmd.entity(e).insert(Mesh3d(m)),
                (Some(m), None) => {
                    let look = (MeshMaterial3d(mats.3.clone()), RenderLayers::layer(SHADES), Transform::default());
                    tile.dark = Some(cmd.spawn((Mesh3d(m), look, ChildOf(limb.root))).id());
                }
                (None, Some(e)) => {
                    cmd.entity(e).despawn();
                    tile.dark = None;
                }
                _ => {}
            }
        }
        let eye = t.compute_affine().inverse().transform_point3(look.eye());
        let n = (v.dims + (1 << TOP) - 1) / (1 << TOP);
        let (mut show, mut want) = (vec![], vec![]);
        for i in 0..n.x * n.y * n.z {
            let key = (TOP, IVec3::new(i % n.x, i / n.x % n.y, i / n.x / n.y));
            choose(v, &limb.tiles, key, eye, &mut show, &mut want);
        }
        // chi fa ombra serve sempre, anche se non si vede
        let m = (v.dims + (1 << SHADE) - 1) / (1 << SHADE);
        for i in 0..m.x * m.y * m.z {
            let key = (SHADE, IVec3::new(i % m.x, i / m.x % m.y, i / m.x / m.y));
            if !limb.tiles.get(&key).is_some_and(|t| t.ready || t.work.is_some()) {
                want.push((away(v, key, eye), key));
            }
        }
        let now = v.revs.iter().fold(0u32, |s, r| s.wrapping_add(*r));
        if now != limb.sum {
            limb.sum = now;
            for (key, tile) in &mut limb.tiles {
                if tile.ready && tile.work.is_none() && tile.rev != sum(v, *key) {
                    want.push((away(v, *key, eye) - 5000.0, *key));
                }
            }
            // se non c'è posto per tutti si riguarda al prossimo fotogramma
            if want.len() > start {
                limb.sum = now.wrapping_add(1);
            }
        }
        want.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, key) in want {
            if start == 0 || busy >= BUSY {
                break;
            }
            let tile = limb.tiles.entry(key).or_default();
            if tile.work.is_some() {
                continue;
            }
            tile.rev = sum(v, key);
            match Sample::take(v, key) {
                None if tile.seen.is_none() && tile.dark.is_none() => tile.ready = true,
                s => {
                    start -= 1;
                    busy += 1;
                    let shade = key.0 == SHADE;
                    tile.work = Some(pool.spawn(async move {
                        let Some(s) = s else { return [None, None] };
                        [s.mesh(0.0), if shade { s.mesh(THIN) } else { None }]
                    }));
                }
            }
        }
        let on: std::collections::HashSet<Key> = show.into_iter().collect();
        limb.tiles.retain(|key, tile| {
            if let Some(e) = tile.seen {
                cmd.entity(e).insert(if on.contains(key) { Visibility::Inherited } else { Visibility::Hidden });
            }
            // i cubi fini lontani non servono più
            let keep = key.0 >= SHADE || on.contains(key) || away(v, *key, eye) < SPLIT[key.0 as usize + 1] * 1.4;
            if !keep {
                tile.seen.iter().for_each(|e| cmd.entity(*e).despawn());
            }
            keep
        });
    }
}
