//! Il vuoto sotto terra: gallerie, camere e buche che passano sotto qualcosa.
//!
//! La terra di `soil.rs` ha una quota sola per punto. Qui, a cubi di otto metri, sta scritto dove sotto quella quota c'è
//! aria: una distanza per nodo, positiva nell'aria. Dove non c'è nessun cubo la terra è piena e non costa niente.
use super::soil::{HALF, lump};
use bevy::math::{IVec2, IVec3, Vec2, Vec3, ivec3, vec2, vec3};
use std::collections::HashMap;

/// Passo della griglia in metri, e nodi per lato di un cubo.
pub const STEP: f32 = 0.5;
pub const SIDE: i32 = 16;
const WIDE: f32 = SIDE as f32 * STEP;
const CUBE: usize = (SIDE * SIDE * SIDE) as usize;
/// Le distanze si tengono in sessantesimi di metro: oltre due metri basta sapere che si è lontani.
const UNIT: f32 = 60.0;
pub const FAR: f32 = 127.0 / UNIT;
/// Colonne di cubi per lato della zona, cubi in una colonna, e il più basso.
const COLS: i32 = (HALF * 2.0 / WIDE) as i32;
const TALL: i32 = 6;
const LOW: i32 = -4;
/// Quanto sopra i piedi si cerca il pavimento: i gradini più bassi di così si salgono.
pub const KNEE: f32 = 0.9;
const NONE: u16 = u16::MAX;

struct Block {
    d: Box<[i8; CUBE]>,
    /// Cambia a ogni scavo: chi disegna e la fisica rifanno solo quel cubo.
    rev: u32,
}
#[derive(Default)]
pub struct Vault {
    blocks: Vec<Block>,
    /// Dove sta ogni cubo in `blocks`; vuoto finché non si scava niente.
    index: Vec<[u16; TALL as usize]>,
    /// Quali cubi ci sono, nello stesso ordine di `blocks`.
    pub keys: Vec<IVec3>,
}

fn slot(c: IVec3) -> usize {
    (c.x + SIDE * (c.y + SIDE * c.z)) as usize
}

impl Vault {
    fn find(&self, b: IVec3) -> Option<usize> {
        let (x, z, y) = (b.x + COLS / 2, b.z + COLS / 2, b.y - LOW);
        if self.index.is_empty() || !(0..COLS).contains(&x) || !(0..COLS).contains(&z) || !(0..TALL).contains(&y) {
            return None;
        }
        Some(self.index[(x + z * COLS) as usize][y as usize]).filter(|i| *i != NONE).map(|i| i as usize)
    }
    /// C'è del vuoto da qualche parte sopra o sotto questo punto? È la domanda da fare prima di ogni altra: costa niente.
    pub fn near(&self, p: Vec3) -> bool {
        if self.index.is_empty() {
            return false;
        }
        let c = vec2((p.x + HALF) / WIDE, (p.z + HALF) / WIDE).floor().as_ivec2();
        c.cmpge(IVec2::ZERO).all()
            && c.cmplt(IVec2::splat(COLS)).all()
            && self.index[(c.x + c.y * COLS) as usize].iter().any(|i| *i != NONE)
    }
    pub fn rev(&self, b: IVec3) -> u32 {
        self.find(b).map_or(0, |i| self.blocks[i].rev)
    }
    pub fn node(&self, c: IVec3) -> i8 {
        let side = IVec3::splat(SIDE);
        self.find(c.div_euclid(side)).map_or(-127, |i| self.blocks[i].d[slot(c.rem_euclid(side))])
    }
    /// Quanto spazio c'è attorno a `p`: positivo nell'aria, negativo nella terra, mai oltre `FAR`.
    pub fn dist(&self, p: Vec3) -> f32 {
        let q = p / STEP;
        let c = q.floor();
        let (f, c) = (q - c, c.as_ivec3());
        let side = IVec3::splat(SIDE);
        let r = c.rem_euclid(side);
        let mut v = [0.0f32; 8];
        if r.max_element() < SIDE - 1 {
            // quasi sempre gli otto nodi stanno nello stesso cubo
            let Some(b) = self.find(c.div_euclid(side)) else { return -FAR };
            let (i, s, d) = (slot(r), SIDE as usize, &self.blocks[b].d);
            v = [0, 1, s, s + 1, s * s, s * s + 1, s * s + s, s * s + s + 1].map(|o| d[i + o] as f32);
        } else {
            for (k, v) in v.iter_mut().enumerate() {
                let k = k as i32;
                *v = self.node(c + ivec3(k & 1, k >> 1 & 1, k >> 2)) as f32;
            }
        }
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let low = mix(mix(v[0], v[1], f.x), mix(v[2], v[3], f.x), f.y);
        let top = mix(mix(v[4], v[5], f.x), mix(v[6], v[7], f.x), f.y);
        mix(low, top, f.z) / UNIT
    }
    /// Dalla terra verso l'aria.
    pub fn normal(&self, p: Vec3) -> Vec3 {
        let e = STEP * 0.8;
        let d = |a: Vec3| self.dist(p + a * e) - self.dist(p - a * e);
        vec3(d(Vec3::X), d(Vec3::Y), d(Vec3::Z)).normalize_or(Vec3::Y)
    }
    /// Il pavimento sotto un punto che sta nell'aria.
    pub fn floor(&self, p: Vec3) -> f32 {
        let (mut t, mut was) = (0.0, 0.0);
        while t < 48.0 {
            let d = self.dist(p - Vec3::Y * t);
            if d <= 0.0 {
                for _ in 0..7 {
                    let m = (was + t) * 0.5;
                    if self.dist(p - Vec3::Y * m) > 0.0 { was = m } else { t = m }
                }
                break;
            }
            was = t;
            t += (d * 0.8).max(0.04);
        }
        p.y - was
    }
    /// Quanto e verso dove spingere di lato un cilindro perché esca dalla terra. `top` è la quota della superficie lì.
    pub fn probe(&self, pos: Vec3, r: f32, lo: f32, hi: f32, top: f32) -> Option<Vec3> {
        let mut push = Vec3::ZERO;
        let n = ((hi - lo) / 0.45).ceil().max(1.0) as i32;
        for k in 0..=n {
            let p = pos + Vec3::Y * (lo + (hi - lo) * k as f32 / n as f32);
            let d = self.dist(p);
            if d >= r || p.y > top || d <= -FAR {
                continue;
            }
            let out = self.normal(p);
            // un soffitto o un pavimento non spingono di lato, nemmeno se sono in salita
            let side = out.with_y(0.0);
            let l = side.length();
            if out.y < 0.64 && l > 0.35 {
                let v = side / l * (r - d).min(0.6);
                if v.length() > push.length() {
                    push = v;
                }
            }
        }
        (push != Vec3::ZERO).then_some(push)
    }
    /// Toglie terra: `f` dice, per ogni nodo tra `lo` e `hi`, quanto è dentro il vuoto nuovo. Ritorna i metri cubi tolti.
    pub fn carve(&mut self, lo: Vec3, hi: Vec3, f: impl Fn(Vec3) -> f32 + Sync) -> f32 {
        if self.index.is_empty() {
            self.index = vec![[NONE; TALL as usize]; (COLS * COLS) as usize];
        }
        let (lo, hi) = (((lo - FAR) / STEP).floor().as_ivec3(), ((hi + FAR) / STEP).ceil().as_ivec3());
        let side = IVec3::splat(SIDE);
        // il giro più esterno della zona resta pieno: da lì in fuori non c'è più niente
        let edge = COLS / 2 - 1;
        let a = lo.div_euclid(side).max(ivec3(-edge, LOW, -edge));
        let b = hi.div_euclid(side).min(ivec3(edge - 1, LOW + TALL - 1, edge - 1));
        let mut much = 0.0;
        let (mut from_n, mut to_n) = (IVec3::MAX, IVec3::MIN);
        for z in a.z..=b.z {
            for y in a.y..=b.y {
                for x in a.x..=b.x {
                    let key = ivec3(x, y, z);
                    let base = key * SIDE;
                    let (from, to) = ((lo - base).max(IVec3::ZERO), (hi - base).min(side - 1));
                    let old = self.find(key);
                    let mut new = old.map_or_else(|| Box::new([-127i8; CUBE]), |i| self.blocks[i].d.clone());
                    let mut hit = false;
                    for cz in from.z..=to.z {
                        for cy in from.y..=to.y {
                            for cx in from.x..=to.x {
                                let c = ivec3(cx, cy, cz);
                                // sotto l'ultimo cubo non si va: l'ultimo strato è roccia
                                if key.y == LOW && cy < 3 {
                                    continue;
                                }
                                let v = (f((base + c).as_vec3() * STEP) * UNIT).clamp(-127.0, 127.0) as i8;
                                let d = &mut new[slot(c)];
                                if v > *d {
                                    if v > 0 {
                                        much += (v as f32 - (*d).max(0) as f32).min(30.0) / 30.0 * STEP.powi(3);
                                    }
                                    (*d, hit) = (v, true);
                                    if v > -40 {
                                        (from_n, to_n) = (from_n.min(base + c), to_n.max(base + c));
                                    }
                                }
                            }
                        }
                    }
                    if !hit {
                        continue;
                    }
                    match old {
                        Some(i) => self.blocks[i].d = new,
                        None => {
                            let at = (x + COLS / 2 + (z + COLS / 2) * COLS) as usize;
                            self.index[at][(y - LOW) as usize] = self.blocks.len() as u16;
                            self.blocks.push(Block { d: new, rev: 0 });
                            self.keys.push(key);
                        }
                    }
                }
            }
        }
        if from_n.x <= to_n.x {
            self.stir(from_n, to_n);
        }
        much
    }
    /// La superficie è cambiata tra questi nodi: i cubi che la disegnano, vicini compresi, vanno rifatti.
    fn stir(&mut self, lo: IVec3, hi: IVec3) {
        let (a, b) = ((lo - 2).div_euclid(IVec3::splat(SIDE)), (hi + 2).div_euclid(IVec3::splat(SIDE)));
        for z in a.z..=b.z {
            for y in a.y..=b.y {
                for x in a.x..=b.x {
                    if let Some(i) = self.find(ivec3(x, y, z)) {
                        self.blocks[i].rev += 1;
                    }
                }
            }
        }
    }
    /// La superficie sopra è cambiata tra `lo` e `hi`: i cubi lì sotto vanno ridisegnati.
    pub fn nudge(&mut self, lo: Vec2, hi: Vec2) {
        let (a, b) = ((lo / WIDE).floor().as_ivec2(), (hi / WIDE).floor().as_ivec2());
        let all =
            (a.y..=b.y).flat_map(|z| (a.x..=b.x).flat_map(move |x| (LOW..LOW + TALL).map(move |y| ivec3(x, y, z))));
        for k in all {
            if let Some(i) = self.find(k) {
                self.blocks[i].rev += 1;
            }
        }
    }
    /// I vuoti di una colonna, dal basso: pavimento e soffitto.
    pub fn gaps(&self, p: Vec2) -> Vec<(f32, f32)> {
        let at = |y: f32| vec3(p.x, y, p.y);
        let mut out = vec![];
        if !self.near(at(0.0)) {
            return out;
        }
        let (lo, hi) = (LOW * SIDE, (LOW + TALL) * SIDE);
        let mut last = self.dist(at(lo as f32 * STEP));
        let mut open = None;
        let col = vec2((p.x + HALF) / WIDE, (p.y + HALF) / WIDE).floor().as_ivec2();
        let have = |b: i32| {
            (0..4).any(|k| self.find(ivec3(col.x - COLS / 2 + (k & 1), b, col.y - COLS / 2 + (k >> 1))).is_some())
        };
        let have: Vec<bool> = (LOW - 1..=LOW + TALL).map(have).collect();
        for y in lo + 1..=hi {
            // un cubo che non c'è è tutto pieno
            let b = (y.div_euclid(SIDE) - LOW + 1) as usize;
            if last <= 0.0 && !have[b] && !have[b - 1] {
                continue;
            }
            let y = y as f32 * STEP;
            let d = if y >= hi as f32 * STEP { -1.0 } else { self.dist(at(y)) };
            let cross = y - STEP * d / (d - last);
            if last <= 0.0 && d > 0.0 {
                open = Some(cross);
            } else if last > 0.0
                && d <= 0.0
                && let Some(from) = open.take()
            {
                out.push((from, cross));
            }
            last = d;
        }
        out
    }
    /// L'angolo di un cubo, nel mondo.
    pub fn corner(key: IVec3) -> Vec3 {
        key.as_vec3() * WIDE
    }
    pub const fn wide() -> f32 {
        WIDE
    }
    /// La superficie di un cubo: punti, verso l'aria, e facce da quattro che girano in senso antiorario viste dall'aria.
    pub fn shell(&self, key: IVec3) -> Option<Shell> {
        self.find(key)?;
        let base = key * SIDE;
        // un nodo in più per parte: le facce sul bordo hanno bisogno dei vicini
        const N: i32 = SIDE + 2;
        let at = |c: IVec3| (c.x + (N + 1) * (c.y + (N + 1) * c.z)) as usize;
        let all: Vec<i8> = (0..(N + 1).pow(3))
            .map(|i| self.node(base - 1 + ivec3(i % (N + 1), i / (N + 1) % (N + 1), i / (N + 1).pow(2))))
            .collect();
        if all.iter().all(|d| *d > 0) || all.iter().all(|d| *d <= 0) {
            return None;
        }
        let near: [IVec3; 8] = std::array::from_fn(|k| ivec3(k as i32 & 1, k as i32 >> 1 & 1, k as i32 >> 2));
        let mut out = Shell::default();
        let mut ids: HashMap<IVec3, u32> = HashMap::new();
        let mut dot = |out: &mut Shell, c: IVec3| {
            *ids.entry(c).or_insert_with(|| {
                let v = near.map(|o| all[at(c + o)] as f32 - 0.5);
                let (mut sum, mut n) = (Vec3::ZERO, 0.0);
                for i in 0..8 {
                    for a in [1, 2, 4] {
                        let j = i | a;
                        if i & a == 0 && (v[i] < 0.0) != (v[j] < 0.0) {
                            sum += near[i].as_vec3().lerp(near[j].as_vec3(), v[i] / (v[i] - v[j]));
                            n += 1.0;
                        }
                    }
                }
                let p = ((base - 1 + c).as_vec3() + sum / n) * STEP;
                out.at.push(p);
                out.nor.push(self.normal(p));
                out.at.len() as u32 - 1
            })
        };
        for z in 1..=SIDE {
            for y in 1..=SIDE {
                for x in 1..=SIDE {
                    let c = ivec3(x, y, z);
                    let air = all[at(c)] > 0;
                    for (a, u, w) in
                        [(IVec3::X, IVec3::Y, IVec3::Z), (IVec3::Y, IVec3::Z, IVec3::X), (IVec3::Z, IVec3::X, IVec3::Y)]
                    {
                        if air == (all[at(c + a)] > 0) {
                            continue;
                        }
                        let q = [c - u - w, c - w, c, c - u].map(|q| dot(&mut out, q));
                        out.quads.push(if air { [q[0], q[3], q[2], q[1]] } else { q });
                    }
                }
            }
        }
        (!out.quads.is_empty()).then_some(out)
    }
}
#[derive(Default)]
pub struct Shell {
    pub at: Vec<Vec3>,
    pub nor: Vec<Vec3>,
    pub quads: Vec<[u32; 4]>,
}

// ------------------------------------------------------------------------ le forme

/// Una galleria: la linea del pavimento con l'altezza della volta in ogni punto, e mezza larghezza.
#[derive(Clone, Debug, Default)]
pub struct Tube {
    pub line: Vec<(Vec3, f32)>,
    pub half: f32,
}
/// Una camera: il centro del pavimento, raggio, altezza.
#[derive(Clone, Copy, Debug)]
pub struct Hall {
    pub at: Vec3,
    pub r: f32,
    pub high: f32,
}

/// Quanto un punto sta dentro una sezione ad arco: `side` metri dall'asse, `up` metri dal pavimento.
fn arch(side: f32, up: f32, half: f32, high: f32) -> f32 {
    let spring = (high * 0.35).min(1.6);
    let k = half / (high - spring);
    let round = half - vec2(side, (up - spring).max(0.0) * k).length();
    (round / k.max(1.0)).min(up)
}
/// Le pareti non sono mai lisce: gobbe larghe e scheggiature.
fn rough(p: Vec3) -> f32 {
    let q = vec2(p.x + p.y * 0.43, p.z - p.y * 0.37);
    1.3 * (lump(q * 0.21, 61) - 0.5) + 0.6 * (lump(q * 0.62, 62) - 0.5)
}
fn bumps(p: Vec3) -> f32 {
    0.5 * (lump(vec2(p.x, p.z) * 0.33, 63) - 0.5)
}

impl Tube {
    /// Il pavimento è quello del punto più vicino della linea: se contassero tutti i tratti, in fondo a una discesa il
    /// piano scaverebbe sotto la salita dopo e ne farebbe un gradino.
    fn inside(line: &[(Vec3, f32)], half: f32, p: Vec3) -> f32 {
        let mut best = (f32::MAX, Vec3::ZERO, 0.0);
        for w in line.windows(2) {
            let d = (w[1].0 - w[0].0).with_y(0.0);
            let t = ((p - w[0].0).dot(d) / d.length_squared().max(1e-3)).clamp(0.0, 1.0);
            let c = w[0].0.lerp(w[1].0, t);
            let side = (p - c).with_y(0.0).length();
            if side < best.0 {
                best = (side, c, w[0].1 + (w[1].1 - w[0].1) * t);
            }
        }
        let (side, c, high) = best;
        if side > half + 3.0 { -FAR } else { arch(side, p.y - c.y - bumps(p), half + rough(p), high) }
    }
    pub fn long(&self) -> f32 {
        self.line.windows(2).map(|w| w[0].0.distance(w[1].0)).sum()
    }
}
impl Hall {
    pub fn inside(&self, p: Vec3) -> f32 {
        let q = p - self.at;
        let a = q.z.atan2(q.x);
        let r = self.r * (1.0 + 0.09 * (a * 3.0 + self.at.x).sin() + 0.05 * (a * 5.0 + self.at.z).sin());
        arch(q.with_y(0.0).length(), q.y - bumps(p), r + rough(p), self.high)
    }
}
impl Vault {
    pub fn tube(&mut self, t: &Tube) {
        // un pezzo alla volta: il rettangolo di una galleria lunga sarebbe quasi tutto terra piena
        let n = t.line.len();
        for k in (0..n - 1).step_by(3) {
            let (part, r) = (&t.line[k..(k + 4).min(n)], t.half + 1.0);
            let lo = part.iter().fold(Vec3::MAX, |a, p| a.min(p.0)) - vec3(r, 1.0, r);
            let hi = part.iter().fold(Vec3::MIN, |a, p| a.max(p.0 + Vec3::Y * p.1)) + vec3(r, 1.0, r);
            // chi sta vicino a questo pezzo può essere ancora più vicino a quello prima o a quello dopo
            let near = &t.line[k.saturating_sub(5)..(k + 9).min(n)];
            self.carve(lo, hi, |p| Tube::inside(near, t.half, p));
        }
    }
    pub fn hall(&mut self, h: &Hall) {
        let r = vec3(h.r * 1.15 + 1.0, 0.0, h.r * 1.15 + 1.0);
        self.carve(h.at - r - Vec3::Y, h.at + r + Vec3::Y * (h.high + 1.0), |p| h.inside(p));
    }
    /// Un morso tondo, col bordo sbreccato.
    pub fn bite(&mut self, at: Vec3, r: f32) -> f32 {
        self.carve(at - r * 1.2, at + r * 1.2, |p| {
            r + 0.35 * r * (lump(vec2(p.x + p.y, p.z - p.y) * 1.3, 64) - 0.5) - p.distance(at)
        })
    }
}
