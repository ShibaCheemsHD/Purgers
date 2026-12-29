//! Il banco delle animazioni: disegna braccia, arma e ciò che le mani tengono senza aprire il gioco, a superfici piatte. Serve a
//! giudicare i movimenti in secondi. `cargo test --release banco_mani -- --ignored`, con `CLIP`, `DA`, `A`, `OGNI`, `DOVE`.
use bevy::prelude::*;

/// Una forma pronta: tre vertici per faccia, e il suo colore.
pub struct Form(pub Vec<[Vec3; 3]>, pub Vec3);
pub fn form(m: &Mesh, c: Vec3) -> Form {
    let p: Vec<Vec3> = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().iter().map(|p| Vec3::from(*p)).collect();
    let i: Vec<usize> = m.indices().map_or((0..p.len()).collect(), |i| i.iter().collect());
    Form(i.chunks_exact(3).map(|t| [p[t[0]], p[t[1]], p[t[2]]]).collect(), c)
}
pub const W: usize = 480;
pub const H: usize = 270;
pub struct Sheet {
    pix: Vec<Vec3>,
    deep: Vec<f32>,
}
impl Sheet {
    pub fn new() -> Sheet {
        let sky = |y: usize| if y < H / 2 { vec3(0.62, 0.60, 0.42) } else { vec3(0.52, 0.50, 0.34) };
        Sheet { pix: (0..W * H).map(|k| sky(k / W)).collect(), deep: vec![f32::MAX; W * H] }
    }
    fn spot(p: Vec3) -> Vec3 {
        let k = H as f32 * 0.5 / 0.5625 / -p.z;
        vec3(W as f32 * 0.5 + p.x * k, H as f32 * 0.5 - p.y * k, -p.z)
    }
    pub fn draw(&mut self, f: &Form, t: Transform) {
        if t.scale.max_element() < 1e-4 {
            return;
        }
        let m = t.compute_affine();
        let sun = vec3(-0.35, 0.80, 0.45).normalize();
        for tri in &f.0 {
            let [a, b, c] = tri.map(|p| m.transform_point3(p));
            if a.z > -0.05 || b.z > -0.05 || c.z > -0.05 {
                continue;
            }
            let n = (b - a).cross(c - a).normalize_or_zero();
            let light = 0.34 + 0.66 * n.dot(sun).max(0.0) + 0.12 * (1.0 - n.z.abs());
            let q = [a, b, c].map(Self::spot);
            let area = (q[1] - q[0]).xy().perp_dot((q[2] - q[0]).xy());
            // in schermo la y è capovolta: chi guarda verso di noi ha area negativa
            if area >= 0.0 {
                continue;
            }
            let lo = q[0].min(q[1]).min(q[2]).max(Vec3::ZERO);
            let hi = q[0].max(q[1]).max(q[2]);
            for y in lo.y as usize..(hi.y as usize + 1).min(H) {
                for x in lo.x as usize..(hi.x as usize + 1).min(W) {
                    let p = vec2(x as f32 + 0.5, y as f32 + 0.5);
                    let e = |a: Vec3, b: Vec3| (b.xy() - a.xy()).perp_dot(p - a.xy()) / area;
                    let (u, v, w) = (e(q[1], q[2]), e(q[2], q[0]), e(q[0], q[1]));
                    if u < 0.0 || v < 0.0 || w < 0.0 {
                        continue;
                    }
                    let z = u * q[0].z + v * q[1].z + w * q[2].z;
                    if z < self.deep[y * W + x] {
                        self.deep[y * W + x] = z;
                        self.pix[y * W + x] = f.1 * light;
                    }
                }
            }
        }
    }
    /// Un foglietto luminoso: un disco sfumato sui suoi mezzi lati.
    pub fn glow(&mut self, at: Vec3, x: Vec3, y: Vec3, c: Vec4) {
        if at.z > -0.08 {
            return;
        }
        let (o, a, b) = (Self::spot(at), Self::spot(at + x), Self::spot(at + y));
        let (a, b) = ((a - o).xy(), (b - o).xy());
        let d = a.perp_dot(b);
        if d.abs() < 1e-3 {
            return;
        }
        let r = a.abs() + b.abs();
        for y in (o.y - r.y).max(0.0) as usize..((o.y + r.y).max(0.0) as usize + 1).min(H) {
            for x in (o.x - r.x).max(0.0) as usize..((o.x + r.x).max(0.0) as usize + 1).min(W) {
                let p = vec2(x as f32 + 0.5, y as f32 + 0.5) - o.xy();
                let (u, v) = (p.perp_dot(b) / d, a.perp_dot(p) / d);
                let far = (1.0 - u.powi(4)).max(0.0) * (1.0 - v * v).max(0.0);
                if o.z < self.deep[y * W + x] {
                    self.pix[y * W + x] += c.truncate() * c.w * far * 0.5;
                }
            }
        }
    }
    pub fn bytes(&self) -> Vec<u8> {
        self.pix.iter().flat_map(|c| (c.clamp(Vec3::ZERO, Vec3::ONE).powf(0.8) * 255.0).to_array().map(|v| v as u8)).collect()
    }
}
