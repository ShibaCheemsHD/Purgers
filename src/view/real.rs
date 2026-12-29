//! Il campione realista: un albero, una casa e le ali dell'angelo fatti pezzo per pezzo, con le misure delle cose vere.
//! Sono una veste: a rompersi sono i cubetti di `flora.rs`, da cui vengono misure e proporzioni (vedi `dress.rs`).
use super::mesh::{Buf, pack};
use crate::sim::soil::lump;
use crate::sim::voxel::{hash3, mat};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Nel terzo materiale di un vertice, a peso zero: qui la trama della materia non serve, la forma è già quella vera.
/// Lo stesso numero in `skin.wesl`.
pub const LEAFY: u8 = 200;
/// Allo stesso modo: qui sotto l'intonaco c'è un muro di sassi.
pub const RUBBLE: u8 = 201;
/// Corteccia: creste e spacchi lungo il ramo.
pub const BARK: u8 = 202;
/// La stessa corteccia a placche tre volte più grandi, per i tronchi larghi metri.
pub const OLD: u8 = 203;

pub struct Dice(pub u32, pub i32);
impl Dice {
    pub fn f(&mut self) -> f32 {
        self.1 += 1;
        hash3(IVec3::new(self.1, 3, 11), self.0)
    }
    /// Da -1 a 1.
    pub fn s(&mut self) -> f32 {
        self.f() * 2.0 - 1.0
    }
    pub fn way(&mut self) -> Vec3 {
        let (y, a) = (self.s(), self.f() * TAU);
        let r = (1.0 - y * y).sqrt();
        vec3(a.cos() * r, y, a.sin() * r)
    }
}

/// Dove si mettono i vertici.
#[derive(Default)]
pub struct Work {
    pub(super) b: Buf,
    pub(super) less: usize,
}
impl Work {
    pub fn at(less: usize) -> Work {
        Work { less, ..default() }
    }
    pub fn done(self) -> Mesh {
        self.b.mesh().unwrap()
    }
    pub(super) fn put(&mut self, p: Vec3, n: Vec3, m: [u8; 3], w: [f32; 2], occl: f32, thick: f32) -> u32 {
        let k = self.b.pos.len() as u32;
        self.b.vertex(p, n, m, w, occl, 0.0);
        self.b.torn.last_mut().unwrap()[1] = pack(n, thick);
        k
    }
    /// Quadrilatero piatto, col verso dato.
    pub(super) fn quad(&mut self, p: [Vec3; 4], n: Vec3, m: [u8; 3], w: [f32; 2], occl: [f32; 4], thick: f32) {
        let k = p.map(|_| 0);
        let mut at = k;
        for i in 0..4 {
            at[i] = self.put(p[i], n, m, w, occl[i], thick);
        }
        let turned = (p[1] - p[0]).cross(p[2] - p[0]).dot(n) < 0.0;
        let t = if turned { [0, 2, 1, 0, 3, 2] } else { [0, 1, 2, 0, 2, 3] };
        self.b.idx.extend(t.map(|i| at[i]));
    }
    /// Scatola a spigoli vivi, girata e spostata da `t`.
    pub(super) fn slab(&mut self, t: Transform, h: Vec3, m: [u8; 3], w: [f32; 2]) {
        let thick = h.min_element() * 2.0;
        for a in 0..3 {
            for s in [-1.0f32, 1.0] {
                let (u, v) = ((a + 1) % 3, (a + 2) % 3);
                let p = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| {
                    let mut p = Vec3::ZERO;
                    (p[a], p[u], p[v]) = (s * h[a], x * h[u], y * h[v]);
                    t * p
                });
                let mut n = Vec3::ZERO;
                n[a] = s;
                self.quad(p, t.rotation * n, m, w, [0.47; 4], thick);
            }
        }
    }
    /// Blocco cavato a mano: spigoli smussati, facce appena storte.
    pub(super) fn block(&mut self, t: Transform, h: Vec3, m: [u8; 3], w: [f32; 2], seed: u32) {
        let e = 0.018f32.min(h.min_element() * 0.4);
        let mut d = Dice(seed, 0);
        // otto angoli, tre vertici per angolo: uno per faccia
        let bump: [f32; 8] = std::array::from_fn(|_| 1.0 - 0.05 * d.f());
        let corner = |k: usize, a: usize| {
            let s = vec3([-1.0, 1.0][k & 1], [-1.0, 1.0][k >> 1 & 1], [-1.0, 1.0][k >> 2]);
            let mut p = s * (h * bump[k] - e);
            p[a] = s[a] * h[a];
            t * p
        };
        let thick = h.min_element() * 2.0;
        let axis = |a: usize, s: f32| {
            let mut n = Vec3::ZERO;
            n[a] = s;
            t.rotation * n
        };
        for a in 0..3 {
            let (u, v) = (1 << ((a + 1) % 3), 1 << ((a + 2) % 3));
            for s in 0..2usize {
                let c = s << a;
                let p = [c, c + u, c + u + v, c + v].map(|k| corner(k, a));
                self.quad(p, axis(a, s as f32 * 2.0 - 1.0), m, w, [0.45; 4], thick);
                // smusso tra questa faccia e la prossima
                for q in 0..2usize {
                    let b = (a + 1) % 3;
                    let c = (s << a) + (q << b);
                    let v = 1 << ((a + 2) % 3);
                    let n = (axis(a, s as f32 * 2.0 - 1.0) + axis(b, q as f32 * 2.0 - 1.0)).normalize();
                    self.quad([corner(c, a), corner(c + v, a), corner(c + v, b), corner(c, b)], n, m, w, [0.36; 4], thick);
                }
            }
        }
        if self.less > 1 {
            return;
        }
        // la punta di ogni angolo
        for k in 0..8usize {
            let p = [0, 1, 2].map(|a| corner(k, a));
            let n = [0, 1, 2].map(|a| axis(a, (k >> a & 1) as f32 * 2.0 - 1.0)).iter().sum::<Vec3>().normalize();
            let at = p.map(|p| self.put(p, n, m, w, 0.36, thick));
            let turned = (p[1] - p[0]).cross(p[2] - p[0]).dot(n) < 0.0;
            self.b.idx.extend(if turned { [at[0], at[2], at[1]] } else { at });
        }
    }
    /// Ramo: un tubo che segue `path`, col raggio di ogni punto. `ridge` = quanto è solcata la corteccia.
    pub fn limb(&mut self, path: &[(Vec3, f32)], n: usize, m: u8, ridge: f32, occl: f32) {
        let last = path.len() - 1;
        let mut side = Vec3::X;
        let mut row: Vec<u32> = vec![];
        for k in 0..=last {
            let t = (path[(k + 1).min(last)].0 - path[k.saturating_sub(1)].0).normalize_or(Vec3::Y);
            side = (side - t * side.dot(t)).normalize_or(t.any_orthonormal_vector());
            let up = side.cross(t);
            let (c, r) = path[k];
            let next: Vec<u32> = (0..n)
                .map(|i| {
                    let a = i as f32 / n as f32 * TAU;
                    let d = side * a.cos() + up * a.sin();
                    // creste lunghe che si aprono e si chiudono
                    let g = lump(vec2(a * 4.0, c.y * 1.1 + (a * 3.0).sin() * 0.4), 91) - 0.5;
                    let r = r * (1.0 + ridge * g);
                    self.put(c + d * r, d, [m, 0, if ridge > 0.0 { BARK } else { 0 }], [0.0; 2], occl - 0.18 * g * ridge.signum(), r * 2.0)
                })
                .collect();
            if k > 0 {
                for i in 0..n {
                    let j = (i + 1) % n;
                    self.b.idx.extend([row[i], next[j], row[j], row[i], next[i], next[j]]);
                }
            }
            row = next;
        }
    }
    /// La massa scura dentro una chioma fitta: un tubo di foglie, senza tratto.
    pub fn heart(&mut self, path: &[(Vec3, f32)], n: usize, m: u8, occl: f32) {
        let from = self.b.col.len();
        self.limb(path, n, m, 0.0, occl);
        self.b.col[from..].iter_mut().for_each(|c| c[2] = LEAFY as f32 / 255.0);
    }
    /// Una foglia piegata lungo la nervatura: due triangoli per lato. La luce la prende con la chioma, non da sola.
    pub fn leaf(&mut self, at: Vec3, dir: Vec3, up: Vec3, l: f32, wide: f32, soft: Vec3, m: [u8; 3], w: f32, occl: f32) {
        let side = dir.cross(up).normalize_or(dir.any_orthonormal_vector());
        let n = (soft * 0.75 + side.cross(dir) * 0.40).normalize_or(Vec3::Y);
        let mid = at + dir * l * 0.45;
        let dip = side.cross(dir) * wide * 0.35;
        let p = [at, mid + side * wide + dip, at + dir * l, mid - side * wide + dip];
        let k = [occl + 0.10, occl, occl - 0.03, occl];
        let at: [u32; 4] = std::array::from_fn(|i| self.put(p[i], n, m, [w, 0.0], k[i], 0.0));
        // si vede da tutte e due le parti
        self.b.idx.extend([0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2].map(|i| at[i]));
    }
    /// Una foglia da guardare da vicino: due metà piegate sulla nervatura, la punta che ricade, il contorno della sua specie
    /// (`cut`: a che punto della lunghezza e quanto larga, vicino al gambo e vicino alla punta).
    #[allow(clippy::too_many_arguments)]
    pub fn blade(&mut self, at: Vec3, dir: Vec3, up: Vec3, l: f32, wide: f32, cut: [(f32, f32); 2], soft: Vec3, m: [u8; 3], w: f32, occl: f32) {
        let side = dir.cross(up).normalize_or(dir.any_orthonormal_vector());
        let top = side.cross(dir);
        let row = |of: &mut Work, t: f32, s: f32, k: f32| {
            let p = at + dir * l * t + side * wide * s + top * (wide * 0.42 * s.abs() - l * 0.16 * t * t);
            let n = (soft * 0.62 + top * 0.55 - side * 0.34 * s.signum() * (s != 0.0) as i32 as f32).normalize_or(Vec3::Y);
            of.put(p, n, m, [w, 0.0], occl + k, 0.0)
        };
        // più scura al gambo e lungo la nervatura, più chiara sul bordo
        let (a, z) = (row(self, 0.0, 0.0, 0.10), row(self, 1.0, 0.0, -0.02));
        for s in [-1.0f32, 1.0] {
            let (b, c) = (row(self, cut[0].0, s * cut[0].1, -0.03), row(self, cut[1].0, s * cut[1].1, -0.05));
            self.b.idx.extend([a, b, c, a, c, z, a, c, b, a, z, c]);
        }
    }
}

// ---------------------------------------------------------------------- casa

/// Da questo livello in poi dentro le case non si guarda più: i vani diventano pannelli scuri.
pub(super) const FAR: usize = 3;

/// Lo spessore di un muro dentro i suoi buchi.
pub(super) fn reveals(w: &mut Work, on: impl Fn(Vec3) -> (Vec3, Quat), deep: f32, holes: &[Rect], m: u8) {
    for r in holes {
        let (a, b) = (r.min, r.max);
        let c = [a, vec2(b.x, a.y), b, vec2(a.x, b.y)];
        for k in 0..4 {
            let (p, q) = (c[k], c[(k + 1) % 4]);
            let n = on(r.center().extend(0.0)).1 * (r.center() - (p + q) * 0.5).normalize().extend(0.0);
            let at = |p: Vec2, z: f32| on(p.extend(z)).0;
            w.quad([at(p, 0.0), at(q, 0.0), at(q, -deep), at(p, -deep)], n, [m, 0, 0], [0.0; 2], [0.50, 0.50, 0.68, 0.68], 0.4);
        }
    }
}
/// Il muro di `wall` su una superficie qualunque: `on` porta (lungo, alto, in fuori) nello spazio, col suo verso. `skin` =
/// l'intonaco, e quello che c'è sotto.
pub(super) fn bent(w: &mut Work, on: impl Fn(Vec3) -> (Vec3, Quat), half: f32, top: impl Fn(f32) -> f32, holes: &[Rect], skin: (u8, u8), seed: u32) {
    peeled(w, on, half, top, holes, skin, 0.0, seed);
}
/// Come `bent`; `peel` = quanto intonaco manca in più del solito. A 1 non ce n'è.
#[allow(clippy::too_many_arguments)]
pub(super) fn peeled(w: &mut Work, on: impl Fn(Vec3) -> (Vec3, Quat), half: f32, top: impl Fn(f32) -> f32, holes: &[Rect], (paint, under): (u8, u8), peel: f32, seed: u32) {
    let less = w.less;
    // le righe passano per i bordi dei buchi
    let cuts = |lo: f32, hi: f32, edges: Vec<f32>| {
        let mut v = vec![lo, hi];
        v.extend(edges.into_iter().filter(|e| *e > lo + 0.01 && *e < hi - 0.01));
        v.sort_by(f32::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        let mut all = vec![];
        for k in 0..v.len() - 1 {
            let n = ((v[k + 1] - v[k]) / 0.17).ceil().max(1.0);
            let n = (n / [1.0, 1.5, 2.5, 4.0, 6.0, 99.0][less]).ceil();
            all.extend((0..n as i32).map(|i| v[k] + (v[k + 1] - v[k]) * i as f32 / n));
        }
        all.push(hi);
        all
    };
    let peak = (0..=20).map(|k| top(half * (k as f32 / 10.0 - 1.0))).fold(0.0, f32::max);
    let xs = cuts(-half, half, holes.iter().flat_map(|r| [r.min.x, r.max.x]).chain([0.0]).collect());
    let ys = cuts(-1.0, peak, holes.iter().flat_map(|r| [r.min.y, r.max.y]).collect());
    // quanto intonaco manca: in basso per l'umido, sotto le finestre, a chiazze
    let bare = |x: f32, y: f32| {
        let n = lump(vec2(x, y) * 0.62, seed + 5) * 0.62 + lump(vec2(x, y) * 1.9, seed + 6) * 0.28 + lump(vec2(x, y) * 5.0, seed + 7) * 0.10;
        let damp = 0.24 * (1.0 - (y - 0.2) / 1.1).clamp(0.0, 1.0);
        ((n + damp + peel - 0.60) * 9.0).clamp(0.0, 1.0)
    };
    for j in 0..ys.len() - 1 {
        for i in 0..xs.len() - 1 {
            let (x0, x1, y0, y1) = (xs[i], xs[i + 1], ys[j], ys[j + 1]);
            let mid = vec2((x0 + x1) * 0.5, (y0 + y1) * 0.5);
            if holes.iter().any(|r| r.contains(mid)) {
                continue;
            }
            let (t0, t1) = (top(x0), top(x1));
            if y0 >= t0.max(t1) {
                continue;
            }
            let p = [vec2(x0, y0.min(t0)), vec2(x1, y0.min(t1)), vec2(x1, y1.min(t1)), vec2(x0, y1.min(t0))];
            let at: [u32; 4] = p.map(|p| {
                let b = bare(p.x, p.y);
                // l'intonaco è uno strato: dove manca il muro rientra di due dita
                let deep = 0.022 * b - 0.010 * (lump(p * 0.8, seed + 9) - 0.5);
                let e = 0.08;
                let slope = vec2(bare(p.x + e, p.y) - bare(p.x - e, p.y), bare(p.x, p.y + e) - bare(p.x, p.y - e)) * 0.022 / (2.0 * e);
                let (at, turn) = on(vec3(p.x, p.y, -deep));
                let n = turn * vec3(slope.x, slope.y, 1.0).normalize();
                // sotto la gronda l'aria è chiusa
                let shut = 0.10 * (1.0 - (top(p.x) - p.y) / 0.7).clamp(0.0, 1.0);
                w.put(at, n, [paint, under, RUBBLE], [b, 0.0], 0.50 + shut, 0.5)
            });
            w.b.idx.extend([0, 1, 2, 0, 2, 3].map(|k| at[k]));
        }
    }
}

/// Finestra: davanzale e architrave di pietra, telaio senza più vetri, due persiane a stecche. Ci si passa e ci si spara.
pub(super) fn window(w: &mut Work, face: Transform, r: Rect, open: bool, d: &mut Dice) {
    framed(w, face, r, open, Some(mat::WOOD), d);
}
/// Come `window`, con le persiane di una materia o senza.
pub(super) fn framed(w: &mut Work, face: Transform, r: Rect, open: bool, shutter: Option<u8>, d: &mut Dice) {
    let (c, h) = (r.center(), r.half_size());
    let at = |x: f32, y: f32, z: f32| face * Transform::from_xyz(c.x + x, c.y + y, z);
    let stone = [mat::CONCRETE, mat::STONE_B, 0];
    let seed = (d.f() * 999.0) as u32;
    w.block(at(0.0, -h.y - 0.05, 0.045), vec3(h.x + 0.16, 0.055, 0.13), stone, [0.2, 0.0], seed);
    w.block(at(0.0, h.y + 0.10, -0.03), vec3(h.x + 0.20, 0.10, 0.065), stone, [0.3, 0.0], seed + 1);
    for s in [-1.0, 1.0] {
        w.block(at(s * (h.x + 0.065), 0.0, -0.04), vec3(0.065, h.y, 0.06), stone, [0.3, 0.0], seed + 2);
    }
    let wood = [mat::WOOD, 0, 0];
    let z = -0.17;
    let near = w.less < FAR;
    for s in [-1.0, 1.0].into_iter().filter(|_| near) {
        w.slab(at(s * (h.x - 0.030), 0.0, z), vec3(0.030, h.y, 0.030), wood, [0.0; 2]);
        w.slab(at(0.0, s * (h.y - 0.030), z), vec3(h.x, 0.030, 0.030), [mat::WOOD_X, 0, 0], [0.0; 2]);
    }
    if w.less >= FAR {
        w.slab(at(0.0, 0.0, z - 0.03), vec3(h.x, h.y, 0.004), [mat::DARK, 0, 0], [0.0; 2]);
    }
    let Some(paint) = shutter.filter(|_| h.x >= 0.35) else { return };
    // quella dipinta è scrostata: sotto si vede il legno
    let coat = |m: u8, d: &mut Dice| if paint == mat::WOOD { ([m, 0, 0], [0.0; 2]) } else { ([paint, m, 0], [0.45 * d.f() * d.f(), 0.0]) };
    for s in [-1.0f32, 1.0] {
        // aperte contro il muro, o accostate; qualcuna pende
        let ajar = if open { 2.80 + 0.20 * d.f() } else { 0.06 + 0.10 * d.f() };
        let hang = if d.f() < 0.15 { 0.06 } else { 0.008 * d.s() };
        let hinge = at(s * (h.x + 0.02), 0.0, 0.035) * Transform::from_rotation(Quat::from_rotation_y(s * ajar) * Quat::from_rotation_z(hang));
        let half = h.x * 0.5;
        let leaf = hinge * Transform::from_xyz(-s * half, 0.0, 0.0);
        let on = |x: f32, y: f32| leaf * Transform::from_xyz(x, y, 0.0);
        let ((v, k), (u, j)) = (coat(mat::WOOD, d), coat(mat::WOOD_X, d));
        for q in [-1.0, 1.0] {
            w.slab(on(q * (half - 0.035), 0.0), vec3(0.032, h.y, 0.019), v, k);
            w.slab(on(0.0, q * (h.y - 0.05)), vec3(half - 0.06, 0.05, 0.017), u, j);
        }
        w.slab(on(0.0, 0.0), vec3(half - 0.06, 0.035, 0.017), u, j);
        if w.less >= 2 {
            w.slab(on(0.0, 0.0), vec3(half - 0.03, h.y, 0.014), v, k);
            continue;
        }
        let count = 18;
        for k in 0..count {
            let y = (k as f32 + 0.5) / count as f32 * 2.0 - 1.0;
            // ogni tanto una stecca manca
            if y.abs() < 0.06 || d.f() < 0.04 {
                continue;
            }
            let t = on(0.0, y * (h.y - 0.10)) * Transform::from_rotation(Quat::from_rotation_x(0.65 + 0.06 * d.s()));
            w.slab(t, vec3(half - 0.06, 0.034, 0.005), u, j);
        }
        // cardini di ferro
        for y in [-0.7, 0.7] {
            w.slab(hinge * Transform::from_xyz(-s * 0.10, y * h.y, 0.022), vec3(0.11, 0.016, 0.004), [mat::CAST, 0, 0], [0.0; 2]);
        }
    }
}

/// Un coppo: mezza canna di terracotta, più stretta in basso, col suo spessore in testa. `t` ha y verso il colmo e z in fuori.
pub(super) fn tile(w: &mut Work, t: Transform, l: f32, r: f32, m: [u8; 3], k: [f32; 2], under: bool) {
    let n = [5, 4, 3, 3, 2, 2][w.less];
    let s = if under { -1.0 } else { 1.0 };
    let at = |i: usize, y: f32, r: f32| {
        let a = PI * i as f32 / n as f32;
        (vec3(a.cos() * r, y, a.sin() * r * s), vec3(a.cos(), 0.0, a.sin() * s))
    };
    let mut row = vec![];
    for i in 0..=n {
        for (y, r) in [(-l * 0.5, r * 1.06), (l * 0.5, r * 0.86)] {
            let (p, n) = at(i, y, r);
            let n = if under { -n } else { n };
            row.push(w.put(t * p, t.rotation * n, m, k, if under { 0.66 } else { 0.46 + 0.12 * (y > 0.0) as i32 as f32 }, 0.04));
        }
    }
    for i in 0..n as u32 {
        let [a, b, c, d] = [i * 2, i * 2 + 1, i * 2 + 3, i * 2 + 2].map(|k| row[k as usize]);
        w.b.idx.extend([a, c, d, a, b, c]);
    }
    if !under && w.less < 3 {
        // lo spessore della terracotta, sul bordo che si vede da sotto
        for i in 0..n {
            let [(a, _), (b, _)] = [at(i, -l * 0.5, r * 1.06), at(i + 1, -l * 0.5, r * 1.06)];
            let [(c, _), (e, _)] = [at(i + 1, -l * 0.5, r * 0.84), at(i, -l * 0.5, r * 0.84)];
            w.quad([t * a, t * b, t * c, t * e], t.rotation * Vec3::NEG_Y, m, k, [0.40, 0.40, 0.62, 0.62], 0.03);
        }
    }
}

/// Tetto a due falde coi suoi coppi, le grondaie e i travetti. `keep` = lì, visto da sopra, c'è ancora.
pub(super) fn roof(w: &mut Work, (hx, hz): (f32, f32), (eaves, ridge, pitch): (f32, f32, f32), d: &mut Dice, keep: impl Fn(Vec2) -> bool) {
    let (ox, oz) = (hx + 0.38, hz + 0.55);
    let run = vec3(0.0, pitch, -1.0).normalize();
    let long = (vec2(oz, oz * pitch)).length();
    for s in [-1.0f32, 1.0] {
        // assi della falda: y verso il colmo, z in fuori
        let up = vec3(0.0, run.y, run.z * s);
        let out = vec3(0.0, -run.z, run.y * s);
        let q = Quat::from_mat3(&Mat3::from_cols(up.cross(out), up, out));
        let foot = vec3(0.0, ridge + 0.22 - pitch * oz, oz * s);
        let at = |x: f32, y: f32, z: f32| Transform::from_translation(foot + up * y + out * z + Vec3::X * x).with_rotation(q);
        // tavolato e travetti che sporgono dalla gronda
        let whole = (0..24).all(|k| keep(vec2(ox * (k as f32 / 11.5 - 1.0), oz * 0.5 * s)));
        if whole {
            w.slab(at(0.0, long * 0.5, -0.045), vec3(ox, long * 0.5, 0.018), [mat::WOOD_X, 0, 0], [0.0; 2]);
        } else {
            // dove il tetto è sfondato le tavole finiscono una per una
            for i in 0..(long / 0.24) as i32 {
                let y = (i as f32 + 0.5) * 0.24;
                let there = |x: f32| keep(vec2(x, (foot + up * y).z));
                let mut from = None;
                for k in 0..=64 {
                    let x = ox * (k as f32 / 32.0 - 1.0);
                    match (k < 64 && there(x + 0.05), from) {
                        (true, None) => from = Some(x),
                        (false, Some(a)) => {
                            let end = x + if k < 64 { 0.35 * d.f() } else { 0.0 };
                            w.slab(at((a + end) * 0.5, y, -0.045), vec3((end - a) * 0.5, 0.115, 0.018), [mat::WOOD_X, 0, 0], [0.0; 2]);
                            from = None;
                        }
                        _ => {}
                    }
                }
            }
        }
        let n = 13;
        for k in 0..n {
            let x = (k as f32 / (n - 1) as f32 * 2.0 - 1.0) * (ox - 0.08);
            w.slab(at(x, 0.62, -0.13), vec3(0.045, 0.60, 0.065), [mat::WOOD_Z, 0, 0], [0.0; 2]);
        }
        // da lontano le file si allargano e i coppi di una fila diventano uno solo
        let step = 0.215 * [1.0, 1.0, 1.0, 1.5, 2.5, 4.0][w.less];
        let fat = step / 0.215;
        let cols = (ox * 2.0 / step) as i32;
        let gap = [0.345, 0.345, 0.69, 1.15, 2.3, 4.6][w.less];
        let rows = (long / gap) as i32;
        let gap = (long - 0.04) / rows.max(1) as f32;
        let rows = rows.max(1);
        for i in 0..=cols {
            let x = -ox + (i as f32 + 0.5) * (ox * 2.0 / (cols + 1) as f32);
            // file mai dritte, e il tetto che ha ceduto un poco in mezzo
            let wave = 0.012 * (i as f32 * 1.3).sin();
            for j in 0..rows {
                let y = (j as f32 + 0.5) * gap;
                let sink = -0.055 * (y / long * PI).sin() * (0.6 + 0.4 * (x * 0.7 + s).sin());
                // ogni coppo ha la sua cottura, e i licheni vengono a chiazze
                let moss = (lump(vec2(x, y + s * 20.0) * 0.8, 33) - 0.50) * 2.4 + 0.3 * d.s();
                let (m, k) = if moss > 0.25 {
                    ([mat::TILE, mat::STONE_B, 0], [(moss * 0.9).min(0.75), 0.0])
                } else {
                    let c = d.f();
                    if c < 0.22 { ([mat::TILE, mat::PLASTER, 0], [0.55, 0.0]) } else if c < 0.40 { ([mat::TILE, mat::CRUST, 0], [0.45, 0.0]) } else { ([mat::TILE, 0, 0], [0.0; 2]) }
                };
                if !keep(vec2(x, (foot + up * y).z)) {
                    continue;
                }
                // il canale sotto
                let half = ox / (cols + 1) as f32;
                if i < cols {
                    let t = at(x + half, y, 0.055 + sink);
                    tile(w, t, gap + 0.09, 0.098 * fat, m, k, true);
                }
                if d.f() < 0.010 && j > 0 {
                    continue;
                }
                let slip = if d.f() < 0.03 { 0.06 } else { 0.012 * d.s() };
                let turn = Quat::from_rotation_z(0.030 * d.s()) * Quat::from_rotation_x((0.055 + 0.012 * d.s()) * 0.345 / gap);
                let t = at(x + wave + 0.006 * d.s(), y - slip, 0.040 + sink + 0.006 * d.s()) * Transform::from_rotation(turn);
                tile(w, t, gap + 0.09, 0.092 * fat, m, k, false);
            }
        }
        // grondaia di rame ossidato, col suo pluviale
        let y = foot.y - 0.10;
        let z = (oz + 0.07) * s;
        const N: usize = 7;
        for (r, side) in [(0.070f32, 1.0f32), (0.064, -1.0)] {
            let ring = |i: usize| {
                let a = PI + PI * i as f32 / N as f32;
                vec3(0.0, a.sin(), a.cos()) * r
            };
            for i in 0..N {
                let (a, b) = (ring(i), ring(i + 1));
                let n = ((a + b) * side).normalize();
                let c = |x: f32, p: Vec3| vec3(x, y, z) + p;
                w.quad([c(-ox, a), c(ox, a), c(ox, b), c(-ox, b)], n, [mat::CAST, 0, 0], [0.0; 2], [0.46; 4], 0.03);
            }
        }
        for k in 0..6 {
            let x = (k as f32 / 5.0 * 2.0 - 1.0) * (ox - 0.3);
            w.slab(Transform::from_xyz(x, y + 0.01, z), vec3(0.012, 0.010, 0.085), [mat::CAST, 0, 0], [0.0; 2]);
        }
        let x = (hx - 0.62) * s;
        let wall = (hz + 0.06) * s;
        let pipe = [vec3(x, y - 0.05, z), vec3(x, y - 0.20, z), vec3(x, y - 0.62, wall), vec3(x, y - 0.80, wall), vec3(x, 0.20, wall), vec3(x, 0.08, wall + 0.10 * s)];
        w.limb(&pipe.map(|p| (p, 0.042)), 8, mat::CAST, 0.0, 0.46);
        for h in [1.4, 3.2, 5.0] {
            w.slab(Transform::from_xyz(x, h, wall), vec3(0.052, 0.014, 0.052), [mat::CAST, 0, 0], [0.0; 2]);
        }
    }
    // mantovane sui fianchi
    // colmo: coppi più grandi, a cavallo, murati
    let n = (ox * 2.0 / 0.36) as i32;
    for k in 0..=n {
        let x = -ox + 0.18 + k as f32 * (ox * 2.0 - 0.36) / n as f32;
        let q = Quat::from_mat3(&Mat3::from_cols(Vec3::Z, Vec3::X, Vec3::Y)) * Quat::from_rotation_z(0.03 * d.s());
        let t = Transform::from_xyz(x, ridge + 0.235 + 0.008 * d.s(), 0.0).with_rotation(q);
        tile(w, t, 0.46, 0.165, [mat::TILE, mat::STONE_B, 0], [0.35 * d.f(), 0.0], false);
    }
    // travi di colmo e di banchina che escono dai timpani
    for (y, z) in [(ridge - 0.06, 0.0), (eaves + 0.02, hz * 0.96), (eaves + 0.02, -hz * 0.96)] {
        w.slab(Transform::from_xyz(0.0, y, z), vec3(ox - 0.06, 0.085, 0.07), [mat::WOOD_X, 0, 0], [0.0; 2]);
    }
}

// ----------------------------------------------------------------------- ali

/// Una penna: rachide in mezzo, due vessilli che si incurvano, qualche barba aperta sul filo. `z` è quanto sta davanti alle altre.
fn plume(w: &mut Work, side: f32, at: Vec2, dir: Vec2, len: f32, half: f32, z: f32, tone: f32, d: &mut Dice) {
    const N: usize = 9;
    let out = vec2(-dir.y, dir.x);
    let bow = 0.05 * len;
    let point = |t: f32, v: f32, lift: f32| {
        // la penna si piega un poco indietro verso la punta, e il vessillo è a coppo
        let q = at + dir * len * t + out * (v + 0.035 * len * t * t);
        vec3(q.x * side, q.y, z - bow * t * t - 9.0 * v * v * (half / 0.05) + lift)
    };
    let (mut split, tilt) = ([[0.0f32; N + 1]; 2], 0.20 * d.s());
    for s in split.iter_mut().flatten() {
        *s = if d.f() < 0.07 { 0.26 * d.f() } else { 0.03 * d.f() };
    }
    for (e, edge) in [-1.0f32, 1.0].into_iter().enumerate() {
        let wide = |k: usize| {
            let t = k as f32 / N as f32;
            // stretta alla base, tonda in punta; il vessillo davanti è più stretto
            half * (t * 3.2 + 0.18).min(1.0) * (1.0 - t.powi(5)).sqrt() * if edge > 0.0 { 0.72 } else { 1.0 } * (1.0 - split[e][k])
        };
        let mut row: Option<[u32; 2]> = None;
        for k in 0..=N {
            let t = k as f32 / N as f32;
            let n = |v: f32| Quat::from_rotation_y((v * 7.0 + tilt) * side) * Vec3::Z;
            // il filo della penna resta indietro rispetto al rachide: la V delle barbe
            let v = wide(k) * edge;
            let m = [mat::ARMOR, mat::STEEL, LEAFY];
            let k = tone + 0.35 * (t - 0.75).max(0.0);
            let a = w.put(point(t, 0.0, 0.0), n(0.0), m, [k, 0.0], 0.52 + 0.10 * (1.0 - t), 0.004);
            let b = w.put(point((t - 0.05).max(0.0), v, 0.0), n(v), m, [k, 0.0], 0.45, 0.004);
            if let Some([c, e]) = row {
                // si vede da tutte e due le parti
                w.b.idx.extend([a, b, e, a, e, c, a, e, b, a, c, e]);
            }
            row = Some([a, b]);
        }
    }
    let spine: Vec<(Vec3, f32)> = (0..=6).map(|k| k as f32 / 6.0).map(|t| (point(t * 0.97, 0.0, 0.002), 0.0042 * (1.0 - 0.8 * t) + 0.0005)).collect();
    w.limb(&spine, 4, mat::BONE, 0.0, 0.46);
}
/// Le penne di un pezzo d'ala, negli stessi posti delle lame di `suit.rs`. Niente per gli altri pezzi.
pub fn plumage(l: super::angel::Limb) -> Option<Mesh> {
    use super::{angel::Limb::*, suit::WRIST};
    let side = if matches!(l, WingL | TipL | CrestL | HemL) { -1.0 } else { 1.0 };
    let (mut w, mut d) = (Work::default(), Dice(l as u32 / 2 + 70, 0));
    match l {
        WingL | WingR => {
            for (row, (n, len, half, z)) in [(8, 0.40, 0.050, 0.0), (9, 0.27, 0.044, 0.016), (10, 0.17, 0.036, 0.030), (10, 0.10, 0.028, 0.040)].into_iter().enumerate() {
                for k in 0..n {
                    let t = (k as f32 + 0.5) / n as f32;
                    let way = Vec2::from_angle(-1.68 + 0.18 * t + 0.03 * d.s());
                    let l = len * (1.0 + if row == 0 { 0.38 * t } else { 0.1 * t }) * (1.0 + 0.05 * d.s());
                    // da una parte e dall'altra dell'ala
                    let tone = 0.12 + 0.10 * d.f() + if row == 0 { 0.25 } else { 0.0 };
                    plume(&mut w, side, WRIST * t, way, l, half, z + 0.0016 * k as f32, tone, &mut d);
                    if row > 0 {
                        plume(&mut w, side, WRIST * t, way, l, half, -z - 0.0016 * k as f32, tone + 0.1, &mut d);
                    }
                }
            }
        }
        TipL | TipR => {
            let bone = vec2(0.34, -0.02);
            for (row, (n, len, half, z)) in [(11, 0.52, 0.050, 0.0), (12, 0.30, 0.042, 0.014), (12, 0.18, 0.034, 0.026), (12, 0.10, 0.026, 0.034)].into_iter().enumerate() {
                for k in 0..n {
                    let t = (k as f32 + 0.3) / n as f32;
                    let way = Vec2::from_angle(-1.02 + 0.88 * t + 0.02 * d.s());
                    let l = len * (1.0 + if row == 0 { 0.62 * t } else { 0.25 * t }) * (1.0 + 0.04 * d.s());
                    let tone = 0.10 + 0.10 * d.f() + if row == 0 { 0.30 } else { 0.0 };
                    plume(&mut w, side, bone * t, way, l, half, -0.054 + z + 0.0018 * k as f32, tone, &mut d);
                    if row > 0 {
                        plume(&mut w, side, bone * t, way, l, half, -0.054 - z - 0.0018 * k as f32, tone + 0.1, &mut d);
                    }
                }
            }
        }
        CrestL | CrestR | HemL | HemR => {
            let (big, spread) = if matches!(l, CrestL | CrestR) { (0.44, 0.95) } else { (0.66, 0.70) };
            let dir = |t: f32| Vec2::from_angle(PI * 0.5 - spread * (t - 0.12));
            for (row, (n, len, half, z)) in [(8, 1.0, 0.042, 0.0), (8, 0.58, 0.036, 0.014), (8, 0.32, 0.030, 0.024)].into_iter().enumerate() {
                for k in 0..n {
                    let t = (k as f32 + 0.4) / n as f32;
                    let l = big * len * (1.0 - 0.42 * t * t) * (1.0 + 0.05 * d.s());
                    let tone = 0.12 + 0.10 * d.f() + if row == 0 { 0.25 } else { 0.0 };
                    plume(&mut w, side, dir(t) * 0.03, dir(t), l, half, z + 0.0016 * k as f32, tone, &mut d);
                    if row > 0 {
                        plume(&mut w, side, dir(t) * 0.03, dir(t), l, half, -z - 0.0016 * k as f32, tone, &mut d);
                    }
                }
            }
        }
        _ => return None,
    }
    Some(w.done())
}

// ------------------------------------------------------------------- nel mondo

/// Triangoli di una superficie.
pub fn weight(m: &Mesh) -> usize {
    m.indices().map_or(0, |i| i.len() / 3)
}
