//! Muro in rovina: blocchi di pietra che cadono quando perdono l'appoggio.
use super::Body;
use super::voxel::{Grid, hash3, mat};
use bevy::math::{IVec3, Vec3, vec3};
use rapier3d::prelude::{ColliderHandle, Pose};
use std::collections::VecDeque;

pub const VOX: f32 = 0.08;
/// Quanti cubetti può sporgere un pezzo senza niente sotto.
const OVERHANG: i32 = 13;

pub struct Wall {
    pub body: Body,
    pub collider: Option<ColliderHandle>,
    layer0: Vec<usize>,
    #[cfg(test)]
    pub n0: usize,
}

impl Wall {
    /// Il muro corre lungo X locale. `yaw` è un multiplo di 90 gradi.
    pub fn new(id: u32, at: Vec3, yaw: f32, len: f32, height: f32, holes: &[(f32, f32, f32, f32)], seed: u32) -> Wall {
        let thick = 0.40;
        let grid = Grid::build(Vec3::ZERO, vec3(len, height, thick), VOX, |p, c| {
            // cima rotta
            let ragged = height
                - 0.15
                - 0.75 * (hash3(IVec3::new(c.x / 6, 0, 0), seed)).powi(2)
                - 0.9 * ((p.x / len - 0.9).max(0.0) * 10.0);
            if p.y > ragged {
                return mat::AIR;
            }
            for (x0, x1, y0, y1) in holes {
                if p.x > *x0 && p.x < *x1 && p.y > *y0 && p.y < *y1 {
                    return mat::AIR;
                }
            }
            let row = c.y / 5;
            let col = (c.x + (row % 2) * 5) / 10;
            let joint = c.y % 5 == 4 || (c.x + (row % 2) * 5) % 10 == 9;
            let face = c.z == 0 || p.z > thick - VOX;
            if joint {
                return if face { mat::AIR } else { mat::MORTAR };
            }
            if hash3(IVec3::new(col, row, 3), seed) < 0.35 { mat::STONE_B } else { mat::STONE }
        });
        let mut layer0 = vec![0; grid.dims.y as usize];
        for i in grid.solid() {
            layer0[grid.cell_of(i).y as usize] += 1;
        }
        #[cfg(test)]
        let n0 = grid.count;
        let pose = Pose::new(at, Vec3::Y * yaw);
        Wall {
            body: Body::new(id, grid, pose),
            collider: None,
            layer0,
            #[cfg(test)]
            n0,
        }
    }

    /// Quanto e verso dove spingere un cilindro fuori dal muro, e quanti cubetti tocca.
    pub fn probe(&self, pos: Vec3, r: f32, lo: f32, hi: f32) -> Option<(Vec3, usize)> {
        let g = &self.body.grid;
        let p = self.body.pose.inverse_transform_point(pos);
        let a = ((p - g.origin - r) / VOX).floor().as_ivec3();
        let b = ((p - g.origin + r) / VOX).ceil().as_ivec3();
        let (y0, y1) = (((p.y + lo) / VOX) as i32, ((p.y + hi) / VOX) as i32);
        let (mut n, mut deep, mut push) = (0, 0.0_f32, Vec3::ZERO);
        for x in a.x.max(0)..b.x.min(g.dims.x) {
            for z in a.z.max(0)..b.z.min(g.dims.z) {
                let c = g.center(IVec3::new(x, 0, z));
                let d = vec3(p.x - c.x, 0.0, p.z - c.z);
                let dist = d.length();
                if dist > r {
                    continue;
                }
                let col = (y0.max(0)..y1.min(g.dims.y)).filter(|&y| g.get(IVec3::new(x, y, z)) != 0).count();
                if col > 0 {
                    n += col;
                    push += d.normalize_or(Vec3::Z) * (r - dist);
                    deep = deep.max(r - dist);
                }
            }
        }
        (n > 0).then(|| (self.body.pose.rotation * push.normalize_or(Vec3::Z) * deep, n))
    }

    /// Tutto ciò che non è più retto: cubetti da far cadere.
    pub fn unsupported(&mut self) -> Vec<usize> {
        let g = &mut self.body.grid;
        // Uno strato quasi del tutto consumato cede sotto il peso di quello che ha sopra.
        let mut layer = vec![0usize; g.dims.y as usize];
        for i in g.solid() {
            layer[g.cell_of(i).y as usize] += 1;
        }
        let mut out = Vec::new();
        let above = |y: usize| layer[y + 1..].iter().sum::<usize>();
        let crush = (0..layer.len().saturating_sub(4))
            .find(|&y| layer[y] > 0 && layer[y] * 100 < self.layer0[y] * 22 && above(y) > layer[y] * 12);
        if let Some(y) = crush {
            let cells: Vec<usize> = g.solid().filter(|&i| g.cell_of(i).y == y as i32).collect();
            for i in cells {
                g.remove(i);
            }
        }
        // Appoggio che si propaga dal terreno: salire è gratis, sporgere costa.
        let mut cost = vec![i32::MAX; g.cells.len()];
        let mut q = VecDeque::new();
        for i in g.solid() {
            if g.cell_of(i).y == 0 {
                cost[i] = 0;
                q.push_back(i);
            }
        }
        while let Some(i) = q.pop_front() {
            let c = g.cell_of(i);
            for d in super::voxel::DIRS {
                let Some(j) = g.idx(c + d) else { continue };
                if g.cells[j] == 0 {
                    continue;
                }
                let w = if d.y == 1 { 0 } else { 1 };
                let n = cost[i] + w;
                if n < cost[j] && n <= OVERHANG {
                    cost[j] = n;
                    if w == 0 { q.push_front(j) } else { q.push_back(j) }
                }
            }
        }
        out.extend(g.solid().filter(|&i| cost[i] == i32::MAX));
        out
    }
}
