//! Il suolo che cambia per un motivo: l'acqua scende e scava canaletti, si ferma nelle conche e fa fango; dove è ripido
//! affiora la roccia a gradoni; le strade spianano il fianco delle colline; gli uliveti stanno su terrazze.
//!
//! Le forme si fanno prima di posare qualunque cosa. Alla fine resta `Soil::cause`, che dice a chi disegna e a chi semina
//! perché un punto è fatto così.
use super::flora::Kind;
use super::meadow::Crop;
use super::scape::{Plan, along};
use super::soil::{GRAIN, HALF, NODES, PATCHES, Soil, lump, soft};
use super::voxel::{hash3, mat};
use bevy::math::{IVec3, Vec2, vec2, vec3};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Metri tra due punti dove si calcola lo scolo, e punti per lato.
const STEP: f32 = 2.0;
const N: usize = (HALF * 2.0 / STEP) as usize + 1;
/// Caselle da un metro della mappa delle cause, per lato.
pub const CAUSES: usize = (HALF * 2.0) as usize;
/// Che cosa dice ogni casella della mappa delle cause, 0..255.
pub const DAMP: usize = 0;
pub const ROCK: usize = 1;
pub const TROD: usize = 2;
pub const RICH: usize = 3;

/// Da che superficie arriva l'acqua in ogni punto, in metri quadri, e quanto ne resta ferma, in metri.
pub struct Flow {
    area: Vec<f32>,
    pond: Vec<f32>,
    down: Vec<u32>,
}

fn spot(i: usize) -> Vec2 {
    vec2((i % N) as f32, (i / N) as f32) * STEP - HALF
}
/// Un valore della griglia rada, sfumato tra i quattro punti attorno.
fn read(of: &[f32], p: Vec2) -> f32 {
    let q = ((p + HALF) / STEP).clamp(Vec2::ZERO, Vec2::splat(N as f32 - 1.001));
    let (i, f) = (q.floor(), q - q.floor());
    let at = |x: usize, y: usize| of[i.x as usize + x + (i.y as usize + y) * N];
    (at(0, 0) * (1.0 - f.x) + at(1, 0) * f.x) * (1.0 - f.y) + (at(0, 1) * (1.0 - f.x) + at(1, 1) * f.x) * f.y
}
fn high(soil: &Soil) -> Vec<f32> {
    (0..N * N).map(|i| spot(i).min(Vec2::splat(HALF - 0.01))).map(|p| soil.at(vec3(p.x, 0.0, p.y))).collect()
}
fn around(i: usize) -> impl Iterator<Item = (usize, f32)> {
    let (x, z) = ((i % N) as i32, (i / N) as i32);
    (0..9).filter(|k| *k != 4).filter_map(move |k| {
        let (a, b) = (x + k % 3 - 1, z + k / 3 - 1);
        let far = if k % 2 == 0 { std::f32::consts::SQRT_2 } else { 1.0 };
        (a >= 0 && b >= 0 && a < N as i32 && b < N as i32).then(|| (a as usize + b as usize * N, far * STEP))
    })
}
/// Pendenza in ogni punto della griglia rada.
fn slopes(high: &[f32]) -> Vec<f32> {
    let at = |x: usize, z: usize| high[x.min(N - 1) + z.min(N - 1) * N];
    let one = |i: usize| {
        let (x, z) = (i % N, i / N);
        vec2(at(x + 1, z) - at(x.saturating_sub(1), z), at(x, z + 1) - at(x, z.saturating_sub(1))).length() / (2.0 * STEP)
    };
    (0..N * N).map(one).collect()
}

/// Dove va l'acqua: le conche si riempiono finché traboccano, poi ogni punto cede la sua acqua al vicino più basso.
fn flow(land: &[f32]) -> Flow {
    // sul liscio l'acqua andrebbe dritta lungo la griglia: la terra vera ha sempre qualche gobba
    let bump = |i: usize| {
        let p = spot(i);
        0.55 * lump(p / 11.0, 61) + 0.30 * lump(p / 5.3, 62) + 0.12 * hash3(IVec3::new(i as i32, 0, 0), 63)
    };
    let high: Vec<f32> = land.iter().enumerate().map(|(i, h)| h + bump(i)).collect();
    let high = &high[..];
    // dal bordo verso l'interno, sempre dal punto più basso: chi si raggiunge salendo resta com'è, chi sta in un buco si alza
    let key = |v: f32| (v * 4096.0) as i64;
    let mut full = vec![f32::MAX; N * N];
    let mut heap = BinaryHeap::new();
    for i in (0..N * N).filter(|i| i % N == 0 || i % N == N - 1 || i / N == 0 || i / N == N - 1) {
        full[i] = high[i];
        heap.push(Reverse((key(high[i]), i as u32)));
    }
    let mut order = Vec::with_capacity(N * N);
    let mut done = vec![false; N * N];
    let mut down: Vec<u32> = (0..(N * N) as u32).collect();
    while let Some(Reverse((_, i))) = heap.pop() {
        let i = i as usize;
        if std::mem::replace(&mut done[i], true) {
            continue;
        }
        order.push(i);
        for (j, _) in around(i) {
            if full[j] == f32::MAX {
                full[j] = high[j].max(full[i] + 0.0004 + 0.004 * hash3(IVec3::new(j as i32, 1, 0), 64));
                down[j] = i as u32;
                heap.push(Reverse((key(full[j]), j as u32)));
            }
        }
    }
    let mut area = vec![STEP * STEP; N * N];
    for i in order.into_iter().rev() {
        let fall = |(j, d): (usize, f32)| ((full[i] - full[j]) / d, j);
        if let Some((s, j)) = around(i).map(fall).max_by(|a, b| a.0.total_cmp(&b.0))
            && s > 0.0
            && down[i] as usize != i
        {
            down[i] = j as u32;
        }
        let to = down[i] as usize;
        if to != i {
            area[to] += area[i];
        }
    }
    // una piana in una conca non è un lago: ne resta bagnato solo il punto più basso, al massimo `WET` caselle
    const WET: usize = 110;
    let mut pond: Vec<f32> = (0..N * N).map(|i| full[i] - high[i]).collect();
    let mut seen = vec![false; N * N];
    for i in 0..N * N {
        if seen[i] || pond[i] < 0.03 {
            continue;
        }
        let mut lake = vec![i];
        seen[i] = true;
        let mut k = 0;
        while k < lake.len() {
            for (j, _) in around(lake[k]) {
                if pond[j] >= 0.03 && !std::mem::replace(&mut seen[j], true) {
                    lake.push(j);
                }
            }
            k += 1;
        }
        if lake.len() > WET {
            let mut deep: Vec<f32> = lake.iter().map(|j| pond[*j]).collect();
            let level = *deep.select_nth_unstable_by(WET, |a, b| b.total_cmp(a)).1;
            lake.iter().for_each(|j| pond[*j] = (pond[*j] - level).max(0.0));
        }
    }
    Flow { area, pond, down }
}

/// Quota a gradoni alti `rise`: piani quasi in bordo, e tra l'uno e l'altro una scarpata mai più ripida di `steep`.
fn stairs(h: f32, slope: f32, rise: f32, steep: f32) -> f32 {
    let wide = (1.5 * slope / steep).clamp(0.24, 1.0);
    let (k, f) = ((h / rise).floor(), (h / rise).rem_euclid(1.0));
    // i piani restano un poco in pendenza
    (k + 0.14 * f + 0.86 * soft((f - 0.5) / wide + 0.5)) * rise
}

/// Dove un punto sta rispetto a una linea: metri di lato (col segno) e metri dall'inizio.
fn beside(line: &[Vec2], reach: f32, mut f: impl FnMut(usize, f32, f32)) {
    let cell = |v: f32| (((v + HALF) / GRAIN).max(0.0) as usize).min(NODES - 1);
    let mut from = 0.0;
    for w in line.windows(2) {
        let (d, long) = (w[1] - w[0], w[0].distance(w[1]).max(1e-3));
        let (lo, hi) = (w[0].min(w[1]) - reach, w[0].max(w[1]) + reach);
        for z in cell(lo.y)..=cell(hi.y) {
            for x in cell(lo.x)..=cell(hi.x) {
                let p = vec2(x as f32, z as f32) * GRAIN - HALF;
                let t = ((p - w[0]).dot(d) / (long * long)).clamp(0.0, 1.0);
                let off = p.distance(w[0] + d * t);
                if off < reach {
                    f(x + z * NODES, off * d.perp_dot(p - w[0]).signum(), from + t * long);
                }
            }
        }
        from += long;
    }
}
/// La quota lungo una linea, un valore al metro, smussata su `r` metri.
fn profile(soil: &Soil, line: &[Vec2], r: usize) -> Vec<f32> {
    let raw: Vec<f32> = along(line, 1.0).iter().map(|(p, _)| soil.at(vec3(p.x, 0.0, p.y))).collect();
    (0..raw.len())
        .map(|i| {
            let part = &raw[i.saturating_sub(r)..(i + r + 1).min(raw.len())];
            part.iter().sum::<f32>() / part.len() as f32
        })
        .collect()
}
fn at_metre(list: &[f32], u: f32) -> f32 {
    let u = (u - 0.5).clamp(0.0, list.len() as f32 - 1.0);
    let i = u as usize;
    let b = list[(i + 1).min(list.len() - 1)];
    list[i] + (b - list[i]) * u.fract()
}

/// Metri tra due punti dei rilievi grandi, e punti per lato.
const WIDE: f32 = 4.0;
const FEW: usize = (HALF * 2.0 / WIDE) as usize + 1;

impl Soil {
    /// Colline e valli vere. `low` sono i cerchi che stanno a quota zero, cioè nidi e gole: attorno il terreno sale, e
    /// dal crinale si vede dentro. I torrenti stanno nelle valli perché le valli le hanno fatte loro. Il borgo sta in alto.
    /// `tread` è il giro della creatura enorme: raggio e mezza larghezza. Lì i colli restano bassi, spianati dal suo peso, o
    /// le entrerebbero nel ventre; dai colli attorno le si salta sulla schiena.
    pub fn hills(&mut self, plan: &Plan, (wide, tall, ridge): (f32, f32, f32), low: &[(Vec2, f32)], (town, span): (Vec2, f32), tread: Option<(f32, f32)>, seed: u32) {
        let streams: Vec<Vec<Vec2>> =
            plan.water.iter().filter(|b| b.wide > 2.0).map(|b| along(&b.line, 6.0).into_iter().map(|p| p.0).collect()).collect();
        let worn = |p: Vec2| tread.map_or(0.0, |(r, half)| 1.0 - soft(((p.length() - r).abs() - half) / 60.0));
        let at = |i: usize| {
            let p = vec2((i % FEW) as f32, (i / FEW) as f32) * WIDE - HALF;
            let q = p + (vec2(lump(p / 90.0, seed + 11), lump(p / 90.0, seed + 12)) - 0.5) * 70.0;
            let turn = |a: f32, w: f32| Vec2::from_angle(a).rotate(q) / w;
            let dome = 0.68 * lump(turn(0.8, wide), seed + 13) + 0.32 * lump(turn(2.2, wide * 0.47), seed + 14);
            let crest = 1.0 - (2.0 * lump(turn(1.4, wide * 1.15), seed + 15) - 1.0).abs();
            let crest = crest * (0.75 + 0.5 * lump(turn(0.3, wide * 0.4), seed + 16));
            let mut h = soft((dome - 0.28) / 0.46) * (1.0 - ridge) + crest * crest * ridge;
            // il bosco sta sulle alture
            h += (0.30 + 0.70 * h - h * 0.86) * plan.cover.wood(p) - 0.14 * h * (1.0 - plan.cover.wood(p));
            h += (0.62 - h) * (1.0 - soft((p.distance(town) - span * 0.63) / 110.0));
            let brook = streams.iter().flatten().map(|q| q.distance(p)).fold(f32::MAX, f32::min);
            // il più vicino, ma sfumato: dove due nidi sono alla pari non resta uno spigolo
            let nest = -14.0 * low.iter().map(|(c, r)| (-(c.distance(p) - r) / 14.0).min(60.0).exp()).sum::<f32>().max(1e-30).ln();
            // oltre la linea si torna a zero, al buio. Come `gloom::depth`, ma senza salti verso l'interno
            let four = |v: f32| (v / HALF).powi(8);
            let edge = (four(p.x) + four(p.y)).powf(0.125) * HALF - super::gloom::LINE;
            tall * h * (1.0 - 0.92 * worn(p)) * soft((brook - 8.0) / 105.0) * soft((nest - 4.0) / 120.0) * soft((44.0 - edge) / 110.0)
        };
        let work = std::thread::available_parallelism().map_or(2, |n| n.get());
        let mut big = vec![0.0f32; FEW * FEW];
        std::thread::scope(|s| {
            for (k, part) in big.chunks_mut((FEW * FEW).div_ceil(work)).enumerate() {
                let at = &at;
                let from = k * (FEW * FEW).div_ceil(work);
                s.spawn(move || part.iter_mut().enumerate().for_each(|(j, h)| *h = at(from + j)));
            }
        });
        for _ in 0..7 {
            let from = big.clone();
            for z in 1..FEW - 1 {
                for x in 1..FEW - 1 {
                    let i = x + z * FEW;
                    // dove deve stare a zero ci resta
                    if from[i] > 0.0 {
                        big[i] = from[i] * 0.4 + (from[i - 1] + from[i + 1] + from[i - FEW] + from[i + FEW]) * 0.15;
                    }
                }
            }
        }
        self.sweep(Vec2::splat(-HALF), Vec2::splat(HALF), |p, h| {
            // sedici punti attorno, non quattro: in controluce si vedrebbero i riquadri
            let q = ((p + HALF) / WIDE).clamp(Vec2::splat(1.0), Vec2::splat(FEW as f32 - 2.001));
            let (i, f) = (q.floor(), q - q.floor());
            let four = |t: f32| {
                let (a, t2, t3) = (1.0 - t, t * t, t * t * t);
                [a * a * a, 3.0 * t3 - 6.0 * t2 + 4.0, 3.0 * (t + t2 - t3) + 1.0, t3].map(|v| v / 6.0)
            };
            let (u, v) = (four(f.x), four(f.y));
            let from = i.x as usize - 1 + (i.y as usize - 1) * FEW;
            h * (1.0 - 0.5 * worn(p)) + (0..16).map(|k| big[from + k % 4 + k / 4 * FEW] * u[k % 4] * v[k / 4]).sum::<f32>()
        });
    }

    /// Tutte le forme, in ordine: roccia, valli dei torrenti, canaletti, letti, terrazze, strade.
    pub fn erode(&mut self, plan: &Plan, seed: u32, calm: impl Fn(Vec2) -> f32 + Sync) {
        // il fianco che scende nel buio resta com'è
        let free = |p: Vec2| (1.0 - calm(p) * 1.6).max(0.0);
        let land = |p: Vec2| free(p).min(1.0) * soft(-super::gloom::depth(p) / 14.0);
        let seed = seed % 5000 + 700;
        for b in plan.water.iter().filter(|b| b.wide > 2.0) {
            self.valley(&b.line, b.wide, &land);
        }
        self.ledges(seed, &land);
        self.gullies(plan, &land);
        self.trench(plan.water.iter().map(|b| (&b.line[..], b.wide, b.deep)), &free);
        self.terraces(plan, &land);
        // ogni casa ha il suo spiazzo: su un colle il paese sale a gradoni
        let homes = plan.items.iter().filter(|i| i.kind.solid() && i.kind.plot().0 > 3.0);
        let (mut farms, mut town): (Vec<(Vec2, f32)>, Vec<_>) = (vec![], vec![]);
        for i in homes {
            let h = (i.at, vec2(i.kind.plot().0, i.kind.plot().1).length() * 0.5 + 0.6);
            if !matches!(i.kind, Kind::Farm(_) | Kind::Barn(_)) {
                town.push(h);
                continue;
            }
            // cascina, fienile e aia stanno sullo stesso piano
            match farms.iter_mut().find(|f| f.0.distance(h.0) < 34.0) {
                Some(f) => {
                    let r = ((f.0.distance(h.0) + f.1 + h.1) * 0.5).max(f.1).max(h.1);
                    *f = (f.0 + (h.0 - f.0).normalize_or_zero() * (r - f.1), r);
                }
                None => farms.push(h),
            }
        }
        self.benches(&town, 9.0);
        self.benches(&farms, 20.0);
        self.grade(plan, &free);
    }

    /// Dove il pendio è forte la terra è scivolata via, e sotto ci sono strati di roccia.
    fn ledges(&mut self, seed: u32, free: &(impl Fn(Vec2) -> f32 + Sync)) {
        let slope = slopes(&high(self));
        let least = 0.42;
        self.sweep(Vec2::splat(-HALF), Vec2::splat(HALF), |p, h| {
            let s = read(&slope, p);
            let much = soft((s - least) / 0.12) * soft((lump(p / 46.0, seed) - 0.42) / 0.14) * free(p).min(1.0);
            if much <= 0.0 {
                return h;
            }
            // gli strati ondeggiano: non sono curve di livello
            let bend = 0.9 * lump(p / 23.0, seed + 1) + 0.25 * lump(p / 4.0, seed + 2);
            h + (stairs(h + bend, s, 1.25, 1.0) - bend - h) * much
        });
    }

    /// Mette in piano dei cerchi, ognuno alla quota media di dove si trova.
    pub fn benches(&mut self, list: &[(Vec2, f32)], side: f32) {
        let mut to: std::collections::HashMap<u32, [f32; 3]> = Default::default();
        for (at, r) in list {
            let ring = (0..60).map(|k| *at + Vec2::from_angle(k as f32 * 2.4) * r * (k as f32 / 60.0).sqrt());
            let level = ring.map(|p| self.at(vec3(p.x, 0.0, p.y))).sum::<f32>() / 60.0;
            beside(&[*at, *at + vec2(0.01, 0.0)], r + side, |i, off, _| {
                let much = 1.0 - soft((off.abs() - r) / side);
                // dentro il proprio cerchio la quota è quella e basta, anche se il vicino è attaccato
                let k = much * much / (1.0001 - much);
                let e = to.entry(i as u32).or_insert([0.0; 3]);
                (e[0], e[1], e[2]) = (e[0] + level * k, e[1] + k, e[2].max(much));
            });
        }
        for (i, [sum, all, much]) in to {
            let h = &mut self.high[i as usize];
            if all > 1e-6 {
                *h += (sum / all - *h) * much;
            }
        }
        self.rev += 1;
    }

    /// Un torrente scende sempre: se davanti ha una collina ci ha scavato una valle.
    fn valley(&mut self, line: &[Vec2], wide: f32, free: &impl Fn(Vec2) -> f32) {
        let land = profile(self, line, 9);
        let run = |list: &mut dyn Iterator<Item = &f32>| {
            let mut low = f32::MAX;
            // la gola non è mai più fonda di cinque metri e mezzo: oltre, il torrente risale un poco e non lo si nota
            list.map(|h| { low = low.min(*h).max(h - 5.5); low }).collect::<Vec<f32>>()
        };
        let (mut a, mut b) = (run(&mut land.iter()), run(&mut land.iter().rev()));
        b.reverse();
        let cost = |v: &[f32]| v.iter().zip(&land).map(|(v, h)| h - v).sum::<f32>();
        if cost(&b) < cost(&a) {
            std::mem::swap(&mut a, &mut b);
        }
        let mut cut: std::collections::HashMap<u32, f32> = Default::default();
        beside(line, 23.0, |i, off, u| {
            let p = vec2((i % NODES) as f32, (i / NODES) as f32) * GRAIN - HALF;
            // una riva dolce e una ripida, che si scambiano lungo il corso
            let side = 0.36 + 0.15 * (u / 19.0).sin() * off.signum();
            let far = (off.abs() - wide * 0.5 - 1.6 - 2.5 * lump(p / 9.0, 881)).max(0.0);
            let top = at_metre(&a, u) - 0.35 + far * side + far * far * 0.011;
            let e = cut.entry(i as u32).or_insert(f32::MAX);
            *e = e.min(top);
        });
        // nelle curve strette i tratti si incontrano a spigolo: si liscia
        for _ in 0..4 {
            let from = cut.clone();
            for (i, top) in &mut cut {
                let near = [i.wrapping_sub(1), i + 1, i.wrapping_sub(NODES as u32), i + NODES as u32];
                let sum = near.iter().map(|j| from.get(j).unwrap_or(top)).sum::<f32>();
                *top = *top * 0.4 + sum * 0.15;
            }
        }
        for (i, top) in cut {
            let p = vec2((i as usize % NODES) as f32, (i as usize / NODES) as f32) * GRAIN - HALF;
            let h = &mut self.high[i as usize];
            *h += (top.min(*h) - *h) * free(p).min(1.0);
        }
    }

    /// Dove si raccoglie abbastanza acqua il pendio si incide. I canaletti si uniscono e si allargano scendendo.
    fn gullies(&mut self, plan: &Plan, free: &(impl Fn(Vec2) -> f32 + Sync)) {
        let land = high(self);
        let (f, slope) = (flow(&land), slopes(&land));
        let least = |i: usize| 1600.0 - 900.0 * plan.cover.wood(spot(i));
        let on = |i: usize| f.area[i] > least(i) && f.pond[i] < 0.25 && slope[i] > 0.035 && super::gloom::depth(spot(i)) < 6.0;
        let mut fed = vec![false; N * N];
        for i in (0..N * N).filter(|i| on(*i)) {
            fed[f.down[i] as usize] = true;
        }
        let mut used = vec![false; N * N];
        let mut lines: Vec<(Vec<Vec2>, f32, f32)> = vec![];
        let mut heads: Vec<usize> = (0..N * N).filter(|i| on(*i) && !fed[*i]).collect();
        // i più lunghi per primi non serve: ogni ramo si ferma dove trova un letto già scavato
        heads.sort_by(|a, b| land[*b].total_cmp(&land[*a]));
        for head in heads {
            let mut path = vec![head];
            let mut i = head;
            while on(i) && !used[i] && f.down[i] as usize != i {
                used[i] = true;
                i = f.down[i] as usize;
                path.push(i);
            }
            if path.len() < 7 {
                continue;
            }
            let mut line: Vec<Vec2> = path.iter().map(|i| spot(*i)).collect();
            for _ in 0..4 {
                for k in 1..line.len() - 1 {
                    line[k] = line[k] * 0.5 + (line[k - 1] + line[k + 1]) * 0.25;
                }
            }
            // a tratti di otto passi: larghezza e fondo crescono con l'acqua raccolta
            for k in (0..line.len() - 1).step_by(8) {
                let end = (k + 8).min(line.len() - 1);
                let much = (f.area[path[k]] / least(path[k])).log2().clamp(0.0, 5.0);
                let start = if k == 0 { 0.5 } else { 1.0 };
                lines.push((line[k..=end].to_vec(), 0.3 + 0.35 * much, (0.28 + 0.15 * much) * start));
            }
        }
        self.trench(lines.iter().map(|(l, w, d)| (&l[..], *w, *d)), free);
    }

    /// Ulivi, viti e orti sui pendii stanno su terrazze.
    fn terraces(&mut self, plan: &Plan, free: &(impl Fn(Vec2) -> f32 + Sync)) {
        let slope = slopes(&high(self));
        let plots = plan.plots.iter().filter(|f| matches!(f.crop, Crop::Olives | Crop::Vine | Crop::Grass) && plan.town.is_some_and(|c| c.distance(f.edge[0]) < plan.span + 190.0));
        for f in plots {
            let lo = f.edge.iter().fold(Vec2::MAX, |a, b| a.min(*b));
            let hi = f.edge.iter().fold(Vec2::MIN, |a, b| a.max(*b));
            self.change(lo, hi, |p, h| {
                let s = read(&slope, p);
                let much = soft((super::scape::inside(&f.edge, p) - 1.0) / 3.5) * soft((s - 0.13) / 0.05) * free(p).min(1.0);
                if much <= 0.0 { h } else { h + (stairs(h, s, 1.15, 1.0) - h) * much }
            });
        }
    }

    /// Una strada è in piano da un lato all'altro: taglia il fianco a monte e fa un argine a valle, e il passaggio la scava.
    fn grade(&mut self, plan: &Plan, free: &(impl Fn(Vec2) -> f32 + Sync)) {
        let mut to: std::collections::HashMap<u32, [f32; 3]> = Default::default();
        for w in plan.roads.iter().filter(|w| w.wide < 16.0 && w.line.len() > 1) {
            let level = profile(self, &w.line, 11);
            if level.is_empty() {
                continue;
            }
            let track = w.skin == mat::TRACK;
            let sunk = if !track { 0.02 } else if plan.cover.wood(w.line[w.line.len() / 2]) > 0.5 { 0.26 } else { 0.14 };
            let half = w.wide * 0.5;
            let reach = half + 2.6;
            // di ogni punto conta il tratto più vicino, o in salita si vedrebbe ogni giuntura
            let mut side: std::collections::HashMap<u32, (f32, f32)> = Default::default();
            beside(&w.line, reach, |i, off, u| {
                let e = side.entry(i as u32).or_insert((f32::MAX, 0.0));
                if off.abs() < e.0 {
                    *e = (off.abs(), u);
                }
            });
            side.into_iter().for_each(|(i, (off, u))| {
                let much = 1.0 - soft((off - half) / 2.6);
                // i due solchi delle ruote
                let rut = if track && w.wide > 2.4 { 0.09 * (1.0 - ((off - 0.85).abs() / 0.55).min(1.0)) } else { 0.0 };
                let e = to.entry(i).or_insert([0.0; 3]);
                let k = much * much;
                (e[0], e[1], e[2]) = (e[0] + (at_metre(&level, u) - sunk * much - rut) * k, e[1] + k, e[2].max(much));
            });
        }
        // un guado resta un guado: la strada non fa da diga
        for b in plan.water.iter().filter(|b| b.wide > 2.0) {
            let half = b.wide * 0.5 + 1.0;
            beside(&b.line, half + 4.0, |i, off, _| {
                if let Some(e) = to.get_mut(&(i as u32)) {
                    e[2] = e[2].min(soft((off.abs() - half) / 4.0));
                }
            });
        }
        for (i, [sum, all, much]) in to {
            let p = vec2((i as usize % NODES) as f32, (i as usize / NODES) as f32) * GRAIN - HALF;
            let h = &mut self.high[i as usize];
            if all > 1e-4 {
                *h += (sum / all - *h) * much * free(p).min(1.0);
            }
        }
        self.rev += 1;
    }

    /// Perché ogni punto è fatto così: umido, roccia, calpestato, terra buona. Un valore al metro.
    pub fn explain(&mut self, plan: &Plan, seed: u32, calm: impl Fn(Vec2) -> f32 + Sync) {
        let land = high(self);
        let f = flow(&land);
        let seed = seed % 5000 + 700;
        let mut near = vec![[0.0f32; 2]; CAUSES * CAUSES];
        // quanto è vicino all'acqua e quanto ci si passa
        let mut stamp = |line: &[Vec2], half: f32, soft_by: f32, which: usize, much: f32| {
            let reach = half + soft_by;
            for w in line.windows(2) {
                let d = w[1] - w[0];
                let cell = |v: f32| (v + HALF).clamp(0.0, CAUSES as f32 - 1.0) as usize;
                let (lo, hi) = (w[0].min(w[1]) - reach, w[0].max(w[1]) + reach);
                for z in cell(lo.y)..=cell(hi.y) {
                    for x in cell(lo.x)..=cell(hi.x) {
                        let p = vec2(x as f32 + 0.5, z as f32 + 0.5) - HALF;
                        let t = ((p - w[0]).dot(d) / d.length_squared().max(1e-3)).clamp(0.0, 1.0);
                        let k = much * (1.0 - soft((p.distance(w[0] + d * t) - half) / soft_by));
                        let e = &mut near[x + z * CAUSES][which];
                        *e = e.max(k);
                    }
                }
            }
        };
        for w in &plan.water {
            stamp(&w.line, w.wide * 0.5, 2.0 + w.wide, 0, 1.0);
        }
        for w in plan.roads.iter().filter(|w| w.skin == mat::TRACK || w.wide < 16.0) {
            // la strada ha già la sua terra: qui basta l'orlo, o sparirebbe l'erba tra i due solchi
            stamp(&w.line, w.wide * 0.5, 1.8, 1, if w.wide < 16.0 { 0.45 } else { 0.9 });
        }
        for i in &plan.items {
            // davanti alla porta, al pozzo e alla fontana la terra è pestata
            let front = vec2(i.turn.sin(), i.turn.cos());
            let (at, r) = match i.kind {
                Kind::Well | Kind::Fountain | Kind::Stall => (i.at, 2.4),
                k if k.solid() && k.plot().0 > 3.0 => (i.at + front * (k.plot().1 * 0.5 + 0.8), 1.8),
                _ => continue,
            };
            stamp(&[at, at + vec2(0.05, 0.0)], r, 2.6, 1, 0.85);
        }
        let this = &*self;
        let mut out = vec![[0u8; 4]; CAUSES * CAUSES];
        let work = std::thread::available_parallelism().map_or(2, |n| n.get());
        std::thread::scope(|s| {
            let part = CAUSES.div_ceil(work);
            for (k, rows) in out.chunks_mut(part * CAUSES).enumerate() {
                let (near, f, calm) = (&near, &f, &calm);
                s.spawn(move || {
                    for (j, c) in rows.iter_mut().enumerate() {
                        let (x, z) = (j % CAUSES, k * part + j / CAUSES);
                        let p = vec2(x as f32 + 0.5, z as f32 + 0.5) - HALF;
                        let s = this.slope(vec3(p.x, 0.0, p.y)).length();
                        let [wet, trod] = near[x + z * CAUSES];
                        // più acqua arriva e meno pende, più resta umido
                        let much = (read(&f.area, p) / (s + 0.04)).max(1.0).log2();
                        let still = soft((much - 11.5) / 5.5).max(soft(read(&f.pond, p) / 0.30)) * (1.0 - calm(p));
                        let damp = still.max(wet);
                        let rag = 0.24 * (lump(p / 3.0, seed + 5) - 0.5);
                        // l'erba tiene su quasi tutti i pendii: la roccia spunta solo sui salti, e a chiazze
                        let bare = 0.55 * (lump(p / 13.0, seed + 6) - 0.5) + 0.25 * (lump(p / 4.5, seed + 7) - 0.5);
                        let rock = soft((s + bare - 0.92) / 0.24) * (1.0 - 0.8 * wet);
                        let rich = damp.min(1.0 - soft((damp - 0.6) / 0.35)) * 2.0 * (1.0 - soft((s - 0.15) / 0.3));
                        *c = [damp + rag * damp, rock, trod + rag * trod, rich].map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
                    }
                });
            }
        });
        // niente gradini: ogni valore si sfuma su due o tre metri
        for _ in 0..2 {
            let from = out.clone();
            for z in 1..CAUSES - 1 {
                for x in 1..CAUSES - 1 {
                    let i = x + z * CAUSES;
                    let near = [i - 1, i + 1, i - CAUSES, i + CAUSES];
                    out[i] = std::array::from_fn(|c| ((from[i][c] as u32 * 2 + near.iter().map(|j| from[*j][c] as u32).sum::<u32>() + 3) / 6) as u8);
                }
            }
        }
        self.cause = out;
    }
    /// Le cause in un punto, 0..1; zero dove non se ne sa niente.
    pub fn why(&self, p: Vec2) -> [f32; 4] {
        let q = (p + HALF).floor();
        let ok = q.x >= 0.0 && q.y >= 0.0 && q.x < CAUSES as f32 && q.y < CAUSES as f32;
        let c = ok.then(|| self.cause.get(q.x as usize + q.y as usize * CAUSES)).flatten();
        c.map_or([0.0; 4], |c| c.map(|v| v as f32 / 255.0))
    }
    /// Ciò che cresce segue la terra: niente sulla roccia e dove si passa, canne ed erba alta dove ristagna.
    pub fn suit(&self, crop: &mut [u8], seed: u32) {
        if self.cause.is_empty() {
            return;
        }
        for (i, c) in crop.iter_mut().enumerate() {
            let p = vec2((i % PATCHES) as f32 + 0.5, (i / PATCHES) as f32 + 0.5) * GRAIN - HALF;
            let skin = self.paint[i][0];
            if !matches!(skin, 0 | mat::GRASS | mat::PLOW | mat::LITTER) {
                continue;
            }
            let [damp, rock, trod, rich] = self.why(p);
            let luck = lump(p / 1.3, seed + 97);
            let what = Crop::of(*c);
            if rock > 0.35 + 0.3 * luck || trod > 0.45 + 0.3 * luck {
                *c = 0;
            } else if damp > 0.80 && !matches!(what, Crop::Vine | Crop::Olives | Crop::Dead) {
                // pozza: in mezzo fango nudo, attorno canne
                *c = if damp < 0.93 && lump(p / 4.0, seed + 98) > 0.55 { Crop::Reed as u8 } else { 0 };
            } else if rich > 0.55 && luck > 0.42 && (what == Crop::None && skin != mat::PLOW) {
                *c = if skin == mat::LITTER { Crop::Fern as u8 } else { Crop::Grass as u8 };
            }
        }
    }
}
