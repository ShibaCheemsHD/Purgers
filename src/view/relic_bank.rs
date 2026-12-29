//! Le superfici delle reliquie, già fatte: scolpirle costa minuti di processore, e una volta finite non cambiano mai.
//! Stanno in `assets/reliquie.bin`. Dopo aver toccato una delle forme in `SOURCES` si rifanno con
//! `cargo test --release reliquie_da_salvare -- --ignored`, e poi si ricompila.
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues as Values};
use bevy::prelude::*;
use miniz_oxide::inflate::decompress_to_vec;

const PACK: &[u8] = include_bytes!("../../assets/reliquie.bin");

/// Il pezzo numero `k`, se c'è.
pub fn read(k: usize) -> Option<Mesh> {
    let mut at = 8;
    while at + 5 <= PACK.len() {
        let len = u32::from_le_bytes(PACK[at + 1..at + 5].try_into().unwrap()) as usize;
        if PACK[at] as usize == k {
            return open(&decompress_to_vec(&PACK[at + 5..at + 5 + len]).ok()?);
        }
        at += 5 + len;
    }
    None
}
/// Passi per lato delle posizioni e delle normali.
const FINE: f32 = 16383.0;
const TURN: f32 = 1023.0;
/// Colonne di byte, una dopo l'altra: i valori vicini si somigliano e si comprimono bene.
struct Columns<'a>(&'a [u8]);
impl Columns<'_> {
    fn take<const N: usize>(&mut self, n: usize) -> Vec<[u8; N]> {
        let (a, b) = self.0.split_at(n * N);
        self.0 = b;
        let mut last = [0u8; N];
        (0..n)
            .map(|i| {
                last = std::array::from_fn(|k| last[k].wrapping_add(a[k * n + i]));
                last
            })
            .collect()
    }
}
/// Una direzione in due numeri: la sfera schiacciata su un ottaedro e aperta in un quadrato.
#[cfg(test)]
fn fold(n: Vec3) -> Vec2 {
    let n = n / (n.x.abs() + n.y.abs() + n.z.abs());
    if n.z >= 0.0 { n.xy() } else { (1.0 - n.yx().abs()) * vec2(1f32.copysign(n.x), 1f32.copysign(n.y)) }
}
fn unfold(p: Vec2) -> Vec3 {
    let z = 1.0 - p.x.abs() - p.y.abs();
    let t = (-z).max(0.0);
    vec3(p.x - t.copysign(p.x), p.y - t.copysign(p.y), z).normalize()
}
fn open(data: &[u8]) -> Option<Mesh> {
    let int = |k: usize| u32::from_le_bytes(data[k..k + 4].try_into().unwrap());
    let real = |k: usize| f32::from_bits(int(k));
    let (n, faces) = (int(0) as usize, int(4) as usize);
    let (lo, size) = (vec3(real(8), real(12), real(16)), vec3(real(20), real(24), real(28)));
    let mut c = Columns(&data[32..]);
    let whole = |v: Vec<[u8; 2]>| v.into_iter().map(|b| u16::from_le_bytes(b) as f32).collect::<Vec<f32>>();
    let [x, y, z] = [0, 1, 2].map(|_| whole(c.take(n)));
    let pos: Vec<[f32; 3]> = (0..n).map(|i| (lo + size * vec3(x[i], y[i], z[i]) / FINE).to_array()).collect();
    let [u, v] = [0, 1].map(|_| whole(c.take(n)));
    let nor: Vec<[f32; 3]> = (0..n).map(|i| unfold(vec2(u[i], v[i]) / TURN * 2.0 - 1.0).to_array()).collect();
    let col: Vec<[f32; 4]> = c.take::<4>(n).into_iter().map(|b| b.map(|b| b as f32 / 255.0)).collect();
    let uv: Vec<[f32; 2]> = c.take::<2>(n).into_iter().map(|b| b.map(|b| b as f32 / 255.0)).collect();
    // il verso del contorno è scritto come differenza dalla normale (vedi `mesh::pack`)
    let [a, b] = [0, 1].map(|_| whole(c.take(n)));
    let torn: Vec<[f32; 2]> = (c.take::<1>(n).into_iter().enumerate())
        .map(|(i, [thick])| {
            let side = |d: f32, base: f32| (d + (base / 2.0).floor()) % 512.0;
            [0.0, thick as f32 * 262144.0 + side(a[i], u[i]) * 512.0 + side(b[i], v[i])]
        })
        .collect();
    // ogni indice è scritto come distanza dal più alto già visto: un vertice nuovo vale zero
    let mut next = 0u32;
    let idx = c.take::<4>(faces * 3).into_iter().map(|b| {
        let i = next - u32::from_le_bytes(b);
        next = next.max(i + 1);
        i
    });
    let idx: Vec<u32> = idx.collect();
    Some(
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, torn)
            .with_inserted_indices(Indices::U32(idx)),
    )
}

#[cfg(test)]
pub mod tests {
    use super::*;

    const SOURCES: [&str; 4] = [include_str!("relic.rs"), include_str!("golem.rs"), include_str!("smith.rs"), include_str!("../sim/skinned.rs")];
    /// Cambia quando cambia una delle forme.
    fn print() -> [u8; 8] {
        let all = SOURCES.iter().flat_map(|s| s.bytes()).filter(|b| *b != b'\r');
        all.fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)).to_le_bytes()
    }
    pub fn fresh() -> bool {
        PACK[..8] == print()
    }
    fn columns<const N: usize>(out: &mut Vec<u8>, list: &[[u8; N]]) {
        for k in 0..N {
            let mut last = 0u8;
            for b in list {
                out.push(b[k].wrapping_sub(last));
                last = b[k];
            }
        }
    }
    fn close(m: &Mesh) -> Vec<u8> {
        let Some(Values::Float32x3(pos)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
        let Some(Values::Float32x3(nor)) = m.attribute(Mesh::ATTRIBUTE_NORMAL) else { panic!() };
        let Some(Values::Float32x4(col)) = m.attribute(Mesh::ATTRIBUTE_COLOR) else { panic!() };
        let Some(Values::Float32x2(uv)) = m.attribute(Mesh::ATTRIBUTE_UV_0) else { panic!() };
        let Some(Values::Float32x2(torn)) = m.attribute(Mesh::ATTRIBUTE_UV_1) else { panic!() };
        let idx: Vec<u32> = m.indices().unwrap().iter().map(|i| i as u32).collect();
        let (lo, hi) = pos.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(Vec3::from(*p)), b.max(Vec3::from(*p))));
        let size = (hi - lo).max(Vec3::splat(1.0e-6));
        let mut out = vec![];
        out.extend((pos.len() as u32).to_le_bytes());
        out.extend((idx.len() as u32 / 3).to_le_bytes());
        [lo, size].iter().flat_map(|v| v.to_array()).for_each(|x| out.extend(x.to_le_bytes()));
        // i vertici nell'ordine in cui servono: i vicini stanno vicini
        let mut order = vec![];
        let mut place = vec![u32::MAX; pos.len()];
        for i in &idx {
            if place[*i as usize] == u32::MAX {
                place[*i as usize] = order.len() as u32;
                order.push(*i as usize);
            }
        }
        out[..4].copy_from_slice(&(order.len() as u32).to_le_bytes());
        let step = |x: f32, steps: f32| (x.clamp(0.0, 1.0) * steps).round() as u16;
        for k in 0..3 {
            columns(&mut out, &order.iter().map(|i| step(((Vec3::from(pos[*i]) - lo) / size)[k], FINE).to_le_bytes()).collect::<Vec<_>>());
        }
        let turn: Vec<[u16; 2]> =
            order.iter().map(|i| (fold(Vec3::from(nor[*i]).normalize_or(Vec3::Y)) * 0.5 + 0.5).to_array().map(|x| step(x, TURN))).collect();
        for k in 0..2 {
            columns(&mut out, &turn.iter().map(|t| t[k].to_le_bytes()).collect::<Vec<_>>());
        }
        let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
        columns(&mut out, &order.iter().map(|i| col[*i].map(byte)).collect::<Vec<_>>());
        columns(&mut out, &order.iter().map(|i| uv[*i].map(byte)).collect::<Vec<_>>());
        assert!(torn.iter().all(|t| t[0] == 0.0));
        let hull: Vec<u32> = order.iter().map(|i| torn[*i][1] as u32).collect();
        for (k, shift) in [(0, 9), (1, 0)] {
            let side = hull.iter().zip(&turn).map(|(h, t)| (((h >> shift & 511) + 512 - t[k] as u32 / 2) as u16 % 512).to_le_bytes());
            columns(&mut out, &side.collect::<Vec<_>>());
        }
        columns(&mut out, &hull.iter().map(|h| [(h >> 18) as u8]).collect::<Vec<_>>());
        let mut next = 0u32;
        let far = idx.iter().map(|i| {
            let i = place[*i as usize];
            let d = next - i;
            next = next.max(i + 1);
            d.to_le_bytes()
        });
        columns(&mut out, &far.collect::<Vec<_>>());
        out
    }
    pub fn save(list: &[(usize, Mesh)]) {
        let mut all = print().to_vec();
        let packed: Vec<Vec<u8>> = std::thread::scope(|s| {
            list.iter().map(|(_, m)| s.spawn(|| miniz_oxide::deflate::compress_to_vec(&close(m), 9))).collect::<Vec<_>>().into_iter().map(|j| j.join().unwrap()).collect()
        });
        for ((k, _), data) in list.iter().zip(packed) {
            all.push(*k as u8);
            all.extend((data.len() as u32).to_le_bytes());
            all.extend(data);
        }
        println!("reliquie.bin: {} byte", all.len());
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/reliquie.bin"), all).unwrap();
    }
}
