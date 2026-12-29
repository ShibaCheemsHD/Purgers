//! La veste di una casa di `sim/home.rs`: muri, coppi, conci, persiane, scale e balconi, pezzo per pezzo e con le misure del
//! progetto. Qui non si decide niente: ogni posto viene da lì, se no la veste e i cubetti che si rompono non combaciano.
use super::mesh::pack;
use super::real::{Dice, FAR, RUBBLE, Work, framed, peeled, reveals, roof, tile};
use super::works::{clip, finer};
use crate::sim::home::{BALCONY, Cover, Cut, Design, Extra, FLIGHT, Hole, OVER, STOREY, THICK, Wing};
use crate::sim::soil::lump;
use crate::sim::voxel::mat;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

const STONE: [u8; 3] = [mat::CONCRETE, mat::STONE_B, 0];

/// Porta ciò che è stato messo dal vertice `from` in poi dal sistema di un corpo a quello della casa.
fn settle(w: &mut Work, from: usize, it: &Wing) {
    let turn = Quat::from_rotation_y(it.turn as f32 * PI * 0.5);
    let swap = |c: &mut f32| match (*c * 255.0).round() as u8 {
        mat::WOOD_X => *c = mat::WOOD_Z as f32 / 255.0,
        mat::WOOD_Z => *c = mat::WOOD_X as f32 / 255.0,
        _ => {}
    };
    for i in from..w.b.pos.len() {
        w.b.pos[i] = it.from(Vec3::from(w.b.pos[i])).into();
        let n = turn * Vec3::from(w.b.nor[i]);
        w.b.nor[i] = n.into();
        // lo spessore sta nei bit alti (`mesh::pack`)
        w.b.torn[i][1] = pack(n, 0.0) + (w.b.torn[i][1] / 262144.0).floor() * 262144.0;
        if it.turn % 2 == 1 {
            w.b.col[i][..3].iter_mut().for_each(swap);
        }
    }
}
/// La parete `side` di un corpo: x lungo il muro, z in fuori.
fn face(it: &Wing, side: u8) -> Transform {
    Transform::from_translation(it.off(side, Vec3::ZERO)).with_rotation(Quat::from_rotation_y(side as f32 * PI * 0.5))
}

/// La casa. `less` = quanto è semplificata per la distanza, da 0 a 5. Torna i pezzi da tagliare dove è nata crollata, e di
/// quanto ognuno arriva prima della rottura (sopra zero) o dopo: l'intonaco si ferma prima, e scopre le pietre.
pub fn build(d: &Design, less: usize) -> Vec<(Mesh, f32)> {
    // legno, intonaco, tetto, ossa
    let mut set: [Work; 4] = std::array::from_fn(|_| Work::at(less));
    for (k, it) in d.wings.iter().enumerate() {
        let marks: Vec<(usize, usize)> = set.iter().map(|w| (w.b.pos.len(), w.b.idx.len())).collect();
        body(&mut set, d, k, it);
        for (n, (w, (pos, idx))) in set.iter_mut().zip(marks).enumerate() {
            settle(w, pos, it);
            // dentro gli altri corpi non c'è niente di questo; il tetto si ferma contro i loro muri
            for (j, o) in d.wings.iter().enumerate().filter(|(j, _)| *j != k) {
                if n == 2 || j < k || o.high_over(it) {
                    clip(w, idx, |p| -o.hollow(o.into(p), 0.2));
                }
            }
        }
    }
    let [mut w, skin, top, mut bones] = set;
    let mut dice = Dice(d.seed + 600, 0);
    for c in &d.smoke {
        chimney(&mut w, *c + Vec3::Y * 0.55, &mut dice);
    }
    for (k, side, e) in &d.extras {
        let it = &d.wings[*k];
        let from = w.b.pos.len();
        extra(&mut w, face(it, *side), e, &mut dice);
        settle(&mut w, from, it);
    }
    if d.fall.is_none() {
        // tutto insieme: niente da tagliare a parte
        for o in [skin, top, bones] {
            let n = w.b.pos.len() as u32;
            w.b.pos.extend(o.b.pos);
            w.b.nor.extend(o.b.nor);
            w.b.col.extend(o.b.col);
            w.b.uv.extend(o.b.uv);
            w.b.torn.extend(o.b.torn);
            w.b.idx.extend(o.b.idx.iter().map(|i| i + n));
        }
        return vec![(w.done(), 0.0)];
    }
    for p in d.parts.iter() {
        // i muri in mezzo, con la loro porta
        let it = &d.wings[p.wing];
        let from = bones.b.pos.len();
        let gone = |q: Vec3| d.gone(it.from(q)).unwrap();
        let turn = if p.cross { PI * 0.5 } else { 0.0 };
        let at = if p.cross { Transform::from_xyz(p.at + 0.2, 0.0, 0.0) } else { Transform::from_xyz(0.0, 0.0, p.at + 0.2) }.with_rotation(Quat::from_rotation_y(turn));
        let half = if p.cross { it.half.y } else { it.half.x } - 0.44;
        let door = if p.cross { -p.door } else { p.door };
        let open = |c: Vec2| {
            let y = c.y - (c.y / STOREY).floor().clamp(0.0, it.floors as f32 - 1.0) * STOREY;
            (c.x - door).abs() < 0.89 && (-0.05..2.49).contains(&y)
        };
        masonry(&mut bones, at, half, &|_| it.eaves() - 0.05, &open, &gone, d.seed + 31);
        settle(&mut bones, from, it);
    }
    [(w, 0.0), (skin, 0.24), (top, -0.35), (bones, -9.0)].into_iter().filter(|(w, _)| !w.b.idx.is_empty()).map(|(w, e)| (w.done(), e)).collect()
}

/// Muri, aperture, spigoli, zoccolo e tetto di un corpo, nel suo sistema.
fn body([w, skin, top, bones]: &mut [Work; 4], d: &Design, k: usize, it: &Wing) {
    let seed = d.seed + 40 * k as u32;
    let mut dice = Dice(seed + 400, 0);
    let ruin = d.fall.is_some();
    let gone = |p: Vec3| d.gone(it.from(p)).unwrap_or(-9.0);
    let there = |p: Vec3| gone(p) < 0.0;
    let (hx, hz, eaves) = (it.half.x, it.half.y, it.eaves());
    let rise = if it.cover == Cover::Flat { -0.06 } else { 0.12 };
    for side in 0..4u8 {
        let on = face(it, side);
        let wide = it.wide(side);
        let holes: Vec<&Hole> = d.holes.iter().filter(|h| (h.wing, h.side) == (k, side)).collect();
        let flat: Vec<Rect> = holes.iter().filter(|h| !h.arched()).map(|h| h.at).collect();
        let round: Vec<&&Hole> = holes.iter().filter(|h| h.arched()).collect();
        let idx = skin.b.idx.len();
        peeled(skin, |p| (on * p, on.rotation), wide, |x| it.top(side, x) + rise, &flat, (it.paint, mat::STONE_B), d.peel, seed + side as u32);
        if !round.is_empty() {
            let back = on.compute_affine().inverse();
            let cut = |p: Vec3| {
                let q = back.transform_point3(p).truncate();
                round.iter().map(|h| -h.gap(q)).fold(-9.0, f32::max)
            };
            finer(skin, idx, cut);
            clip(skin, idx, cut);
        }
        // spessore del muro dentro i buchi: da vicino è quello vero, scavato in `home.rs`
        if w.less >= FAR {
            let all: Vec<Rect> = holes.iter().map(|h| h.at).collect();
            reveals(w, |p| (on * p, on.rotation), THICK, &all, it.paint);
        }
        if ruin {
            masonry(bones, on, wide - if side % 2 == 1 { THICK } else { 0.0 }, &|x| it.top(side, x) + rise - 0.07, &|c| holes.iter().any(|h| h.gap(c) < 0.04), &gone, seed + side as u32 * 7);
        }
        for h in &holes {
            opening(w, d, on, h, &mut dice);
        }
        plinth(if ruin { &mut *bones } else { &mut *w }, on, wide, &holes, seed + side as u32, &there);
        if d.course {
            for l in 1..it.floors {
                course(w, on, wide, l as f32 * STOREY + 0.06, &holes, seed + l as u32, &mut dice);
            }
        }
    }
    // cantonali: conci lunghi e corti, alternati
    for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].into_iter().filter(|_| d.quoins) {
        let (mut y, mut k) = (-0.3, 0);
        let end = if it.cover == Cover::Shed { it.roof(vec2(x * hx, z * hz)) } else { eaves } - 0.1;
        while y < end {
            let high = 0.30 + 0.07 * dice.f();
            let (a, b) = if k % 2 == 0 { (0.34, 0.20) } else { (0.20, 0.34) };
            let half = vec3(a + 0.03 * dice.s(), high * 0.5 - 0.008, b + 0.03 * dice.s());
            let at = vec3((hx + 0.030) * x, y + high * 0.5, (hz + 0.030) * z) - vec3(half.x * x, 0.0, half.z * z);
            // il primo continua sotto terra
            let (at, half) = if k == 0 { (at - Vec3::Y * 0.28, half + Vec3::Y * 0.28) } else { (at, half) };
            let t = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(0.012 * dice.s()));
            let moss = 0.5 * dice.f();
            if !ruin {
                w.block(t, half, STONE, [moss, 0.0], seed + k + 40);
            } else if there(at.with_y(y + high * 0.5)) {
                bones.block(t, half, STONE, [moss, 0.0], seed + k + 40);
            }
            (y, k) = (y + high, k + 1);
        }
    }
    let keep = |p: Vec3| !ruin || gone(p) + 0.10 * (p.x * 9.0).sin() < 0.0;
    match it.cover {
        Cover::Gable => roof(top, (hx, hz), (eaves, it.ridge(), it.pitch), &mut dice, |p| keep(vec3(p.x, it.roof(p) + 0.2, p.y))),
        Cover::Shed => {
            let o = OVER.y;
            slope(top, it, 0.0, |z| (z + hz + o).min(1.0) * 0.0 + hx + OVER.x + 0.03, hz + o, -hz - o, &mut dice, &keep);
            // la testa della falda, coperta di coppi murati
            let y = it.ridge() + o * it.pitch + 0.20;
            crest(top, vec3(-hx - OVER.x, y, -hz - o + 0.06), vec3(hx + OVER.x, y, -hz - o + 0.06), 0.13, &mut dice, &keep);
            top.slab(Transform::from_xyz(0.0, y - 0.24, -hz - o), vec3(hx + OVER.x, 0.13, 0.018), [mat::WOOD_X, 0, 0], [0.0; 2]);
        }
        Cover::Hip => {
            let o = it.over().y;
            for q in 0..4 {
                let (a, b) = if q % 2 == 0 { (hx, hz) } else { (hz, hx) };
                // le due falde corte sono triangoli che finiscono al colmo
                let stop = if q % 2 == 0 { 0.0 } else { hx - hz };
                slope(top, it, q as f32 * PI * 0.5, |z| a - b + z, b + o, stop, &mut dice, &keep);
            }
            let (e, r) = (hx - hz, it.ridge() + 0.20);
            for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                crest(top, vec3(x * (hx + o), eaves - o * it.pitch + 0.18, z * (hz + o)), vec3(x * e, r, 0.0), 0.14, &mut dice, &keep);
            }
            if e > 0.2 {
                crest(top, vec3(-e, r + 0.03, 0.0), vec3(e, r + 0.03, 0.0), 0.165, &mut dice, &keep);
            }
        }
        Cover::Flat => terrace(top, it, &mut dice, &keep),
    }
    if ruin {
        floors(bones, (hx - THICK, hz - THICK), it.floors, &gone, seed);
    }
}

/// Una falda. `turn` = da che parte guarda (0 = verso +z), `half(z)` = quanto è larga a quella distanza dal centro, da `foot`
/// (la gronda) fino a `stop`.
#[allow(clippy::too_many_arguments)]
fn slope(w: &mut Work, it: &Wing, turn: f32, half: impl Fn(f32) -> f32, foot: f32, stop: f32, d: &mut Dice, keep: &impl Fn(Vec3) -> bool) {
    let q = Quat::from_rotation_y(turn);
    let base = {
        let p = q * Vec3::Z * foot;
        it.roof(vec2(p.x, p.z)) + 0.02
    };
    let up = vec3(0.0, it.pitch, -1.0).normalize();
    let out = vec3(0.0, -up.z, up.y);
    let turn = q * Quat::from_mat3(&Mat3::from_cols(up.cross(out), up, out));
    let long = (foot - stop) / -up.z;
    let at = |x: f32, y: f32, z: f32| Transform::from_translation(q * (vec3(x, base, foot) + up * y + out * z)).with_rotation(turn);
    let wide = |y: f32| half(foot + up.z * y).max(0.02);
    let whole = (0..=12).all(|k| keep(at(wide(long * 0.5) * (k as f32 / 6.0 - 1.0), long * 0.5, 0.0).translation));
    let (n, step) = if whole { (1, 1) } else { (((long / 0.30) as i32).max(1), 48) };
    // tavolato: intero, o asse per asse dove è sfondato
    for j in 0..n {
        let (a, b) = (long * j as f32 / n as f32, long * (j + 1) as f32 / n as f32);
        for i in 0..step {
            let x = |i: i32, y: f32| wide(y) * (i as f32 / step as f32 * 2.0 - 1.0);
            if step > 1 && !keep(at(x(i, (a + b) * 0.5), (a + b) * 0.5, 0.0).translation) {
                continue;
            }
            for (z, side, m) in [(-0.03f32, 1.0f32, mat::TILE), (-0.065, -1.0, mat::WOOD)] {
                let v = [(i, a), (i + 1, a), (i + 1, b), (i, b)].map(|(i, y)| at(x(i, y), y, z).translation);
                w.quad(v, turn * Vec3::Z * side, [m, 0, 0], [0.0; 2], [0.6; 4], 0.1);
            }
        }
    }
    let v = [(-1.0, 0.02), (1.0, 0.02), (1.0, -0.08), (-1.0, -0.08)].map(|(s, z)| at(s * wide(0.0), 0.0, z).translation);
    if whole {
        w.quad(v, turn * Vec3::NEG_Y, [mat::WOOD_X, 0, 0], [0.0; 2], [0.5; 4], 0.05);
    }
    // travetti che escono dalla gronda
    let n = ((wide(0.6) * 2.0 / 0.72) as i32).max(2);
    for k in 0..n {
        let x = (k as f32 / (n - 1) as f32 * 2.0 - 1.0) * (wide(0.6) - 0.08);
        if keep(at(x, 0.6, 0.0).translation) {
            w.slab(at(x, 0.62, -0.13), vec3(0.045, 0.60, 0.065), [mat::WOOD, 0, 0], [0.0; 2]);
        }
    }
    let step = 0.215 * [1.0, 1.0, 1.0, 1.5, 2.5, 4.0][w.less];
    let fat = step / 0.215;
    let gap = [0.345, 0.345, 0.69, 1.15, 2.3, 4.6][w.less];
    let rows = ((long / gap) as i32).max(1);
    let gap = (long - 0.04) / rows as f32;
    let cols = (0..=64).map(|k| wide(long * k as f32 / 64.0)).fold(0.0, f32::max);
    let cols = ((cols * 2.0 / step) as i32).max(1);
    // fin dove arriva una fila a distanza `x` dal centro: verso il colmo la falda si stringe
    let reach = |x: f32| {
        if wide(long) >= x {
            return long;
        }
        let (mut a, mut b) = (0.0, long);
        for _ in 0..12 {
            let m = (a + b) * 0.5;
            if wide(m) >= x { a = m } else { b = m }
        }
        a
    };
    for i in 0..=cols {
        let x = (i as f32 - cols as f32 * 0.5) * step;
        let wave = 0.012 * (i as f32 * 1.3).sin();
        let ends = reach(x.abs() + 0.02 * fat);
        for j in 0..rows {
            // sul displuvio i coppi si tagliano: interi, da lontano dove sono lunghi, spunterebbero come travi
            let low = j as f32 * gap;
            let high = (low + gap).min(ends);
            if high - low < 0.10 {
                continue;
            }
            let (y, tall) = ((low + high) * 0.5, high - low + if high < low + gap - 0.01 { 0.0 } else { 0.09 });
            let sink = -0.045 * (y / long * PI).sin() * (0.6 + 0.4 * (x * 0.7).sin());
            // ogni coppo ha la sua cottura, e i licheni vengono a chiazze
            let moss = (lump(vec2(x + turn.x * 9.0, y + turn.z * 20.0) * 0.8, 33) - 0.50) * 2.4 + 0.3 * d.s();
            let (m, k) = if moss > 0.25 {
                ([mat::TILE, mat::STONE_B, 0], [(moss * 0.9).min(0.75), 0.0])
            } else {
                let c = d.f();
                if c < 0.22 { ([mat::TILE, mat::PLASTER, 0], [0.55, 0.0]) } else if c < 0.40 { ([mat::TILE, mat::CRUST, 0], [0.45, 0.0]) } else { ([mat::TILE, 0, 0], [0.0; 2]) }
            };
            if !keep(at(x, y, 0.0).translation) {
                continue;
            }
            let below = (reach((x + step * 0.5).abs()) - low).min(gap);
            if below > 0.10 {
                tile(w, at(x + step * 0.5, low + below * 0.5, 0.055 + sink), below + if below < gap - 0.01 { 0.0 } else { 0.09 }, 0.098 * fat, m, k, true);
            }
            if d.f() < 0.010 && j > 0 {
                continue;
            }
            let slip = if d.f() < 0.03 { 0.06 } else { 0.012 * d.s() };
            let lean = Quat::from_rotation_z(0.030 * d.s()) * Quat::from_rotation_x((0.055 + 0.012 * d.s()) * 0.345 / gap);
            let t = at(x + wave + 0.006 * d.s(), y - slip, 0.040 + sink + 0.006 * d.s()) * Transform::from_rotation(lean);
            tile(w, t, tall, 0.092 * fat, m, k, false);
        }
    }
}
/// Una fila di coppi a cavallo di uno spigolo, da `a` in su fino a `b`.
fn crest(w: &mut Work, a: Vec3, b: Vec3, r: f32, d: &mut Dice, keep: &impl Fn(Vec3) -> bool) {
    let u = (b - a).normalize();
    let o = (Vec3::Y - u * u.y).normalize();
    let gap = [0.36, 0.36, 0.6, 1.2, 2.4, 9.0][w.less];
    let n = ((a.distance(b) / gap) as i32).max(1);
    for i in 0..n {
        let c = a.lerp(b, (i as f32 + 0.5) / n as f32) + o * 0.008 * d.s();
        if keep(c) {
            let t = Transform::from_translation(c).with_rotation(Quat::from_mat3(&Mat3::from_cols(u.cross(o), u, o)) * Quat::from_rotation_x(0.04));
            tile(w, t, a.distance(b) / n as f32 + 0.09, r, [mat::TILE, mat::STONE_B, 0], [0.35 * d.f(), 0.0], false);
        }
    }
}
/// Il muretto di una terrazza col suo copertino. Da lontano, quando l'interno non si disegna più, anche il pavimento.
fn terrace(w: &mut Work, it: &Wing, d: &mut Dice, keep: &impl Fn(Vec3) -> bool) {
    let (h, y) = (it.half, it.ridge());
    for side in 0..4u8 {
        let (on, wide) = (face(it, side), it.wide(side));
        let n = ((wide * 2.0 / 0.62) as i32).max(2);
        for k in 0..n {
            let x = ((k as f32 + 0.5) / n as f32 * 2.0 - 1.0) * (wide + 0.03);
            let t = on * Transform::from_xyz(x, y + 0.02 + 0.006 * d.s(), -THICK * 0.5).with_rotation(Quat::from_rotation_y(0.01 * d.s()));
            if keep(t.translation) {
                w.block(t, vec3(wide / n as f32 - 0.005, 0.075, THICK * 0.5 + 0.07), STONE, [0.6 * d.f(), 0.0], d.1 as u32);
            }
        }
        // i doccioni che buttano fuori l'acqua
        for s in [-0.6f32, 0.6] {
            let t = on * Transform::from_xyz(s * wide, it.eaves() + 0.12, 0.12);
            if keep(t.translation) {
                w.block(t, vec3(0.07, 0.06, 0.20), STONE, [0.3, 0.0], 7);
            }
        }
        if w.less >= FAR {
            let z = -THICK;
            let v = [vec3(-wide + THICK, it.eaves(), z), vec3(wide - THICK, it.eaves(), z), vec3(wide - THICK, y, z), vec3(-wide + THICK, y, z)].map(|p| on * p);
            w.quad(v, on.rotation * Vec3::NEG_Z, [it.paint, 0, 0], [0.0; 2], [0.6, 0.6, 0.5, 0.5], 0.4);
        }
    }
    if w.less >= FAR {
        let e = h - THICK;
        let v = [vec2(-e.x, -e.y), vec2(e.x, -e.y), vec2(e.x, e.y), vec2(-e.x, e.y)].map(|p| vec3(p.x, it.eaves() + 0.16, p.y));
        w.quad(v, Vec3::Y, [mat::ASHLAR, 0, 0], [0.0; 2], [0.55; 4], 0.2);
    }
}

/// Un'apertura col suo contorno di pietra.
fn opening(w: &mut Work, d: &Design, on: Transform, h: &Hole, dice: &mut Dice) {
    match h.cut {
        Cut::Door => entry(w, on, h.at, dice),
        Cut::Window | Cut::Slit | Cut::French => framed(w, on, h.at, h.open, d.shutter, dice),
        Cut::Round | Cut::Gate | Cut::Loggia => {
            let (c, r) = (h.at.center().x, h.at.half_size().x);
            let big = h.cut != Cut::Round;
            let (deep, out) = if big { (0.30, 0.02) } else { (0.17, 0.0) };
            // l'arco, concio per concio, con la chiave che sporge
            let n = if big { 11 } else { 7 };
            for k in 0..n {
                let a = PI * (k as f32 + 0.5) / n as f32;
                let key = if k == n / 2 { 0.05 } else { 0.0 };
                let far = r - 0.02 + deep * 0.5 + key * 0.5;
                let t = on * Transform::from_xyz(c + a.cos() * far, h.spring() + a.sin() * far, -0.05 + out + key * 0.3).with_rotation(Quat::from_rotation_z(a - PI * 0.5));
                w.block(t, vec3(far * PI / n as f32 * 0.5 - 0.003, deep * 0.5 + key * 0.5, 0.11), STONE, [0.4 * dice.f(), 0.0], dice.1 as u32);
            }
            for s in [-1.0f32, 1.0] {
                let (mut y, mut k) = (h.at.min.y - if big && h.cut == Cut::Gate { 0.15 } else { 0.0 }, 0);
                while y < h.spring() - 0.03 {
                    let high = ((if big { 0.34 } else { 0.24 }) + 0.06 * dice.f()).min(h.spring() - y);
                    let wide = if big { [0.19, 0.12][k % 2] } else { [0.10, 0.065][k % 2] };
                    let t = on * Transform::from_xyz(c + s * (r + wide - 0.02), y + high * 0.5, -0.06 + out);
                    w.block(t, vec3(wide, high * 0.5 - 0.005, 0.11), STONE, [0.5 * dice.f(), 0.0], dice.1 as u32);
                    (y, k) = (y + high, k + 1);
                }
            }
            if h.cut == Cut::Gate {
                w.block(on * Transform::from_xyz(c, -0.12, 0.0), vec3(r + 0.10, 0.06, 0.30), STONE, [0.5, 0.0], 3);
            } else {
                w.block(on * Transform::from_xyz(c, h.at.min.y - 0.05, 0.045), vec3(r + 0.14, 0.055, 0.13), STONE, [0.3, 0.0], 4);
            }
            if w.less >= FAR {
                w.slab(on * Transform::from_xyz(c, h.at.center().y, -0.30), vec3(r, h.at.half_size().y, 0.004), [mat::DARK, 0, 0], [0.0; 2]);
            } else if h.cut == Cut::Round {
                // telaio senza più vetri: due ritti e una traversa sotto l'arco
                for x in [-r + 0.03, 0.0, r - 0.03] {
                    let top = if x == 0.0 { h.at.max.y } else { h.spring() + 0.12 };
                    w.slab(on * Transform::from_xyz(c + x, (h.at.min.y + top) * 0.5, -0.17), vec3(0.026, (top - h.at.min.y) * 0.5, 0.028), [mat::WOOD, 0, 0], [0.0; 2]);
                }
                w.slab(on * Transform::from_xyz(c, h.spring(), -0.17), vec3(r, 0.026, 0.028), [mat::WOOD_X, 0, 0], [0.0; 2]);
            }
        }
    }
}
/// Zoccolo di pietra: lastroni che scendono sotto terra anche dove il terreno cala, ognuno assestato a modo suo.
fn plinth(w: &mut Work, on: Transform, wide: f32, holes: &[&Hole], seed: u32, there: &impl Fn(Vec3) -> bool) {
    let mut d = Dice(seed + 700, 0);
    let mut x = -wide;
    while x < wide {
        let long = (0.45 + 0.4 * d.f()).min(wide - x);
        let mid = x + long * 0.5;
        // davanti alle porte si apre
        let open = holes.iter().any(|h| h.at.min.y < 0.3 && mid + long * 0.5 > h.at.min.x - 0.12 && mid - long * 0.5 < h.at.max.x + 0.12);
        if !open && long > 0.1 {
            let t = on
                * Transform::from_xyz(mid, -0.24, -0.055 + 0.022 * d.s())
                    .with_rotation(Quat::from_rotation_z(0.022 * d.s()) * Quat::from_rotation_x(0.025 * d.s()) * Quat::from_rotation_y(0.02 * d.s()));
            let half = vec3(long * 0.5 - 0.006, 0.66 + 0.03 * d.s(), 0.10 + 0.015 * d.f());
            let moss = d.f() * 0.6;
            if there(t.translation.with_y(0.06)) {
                w.block(t, half, [mat::STONE_B, mat::CONCRETE, 0], [moss, 0.0], d.1 as u32);
            }
        }
        x += long;
    }
}
/// Fascia di pietra che segna un piano.
fn course(w: &mut Work, on: Transform, wide: f32, y: f32, holes: &[&Hole], seed: u32, d: &mut Dice) {
    let n = ((wide * 2.0 / [0.8, 0.8, 0.8, 1.6, 3.2, 20.0][w.less]) as i32).max(1);
    for k in 0..n {
        let (x, half) = (((k as f32 + 0.5) / n as f32 * 2.0 - 1.0) * wide, wide / n as f32);
        if !holes.iter().any(|h| h.at.min.y < y + 0.1 && h.at.max.y + 0.3 > y && (x - h.at.center().x).abs() < h.at.half_size().x + half) {
            w.block(on * Transform::from_xyz(x, y, 0.0), vec3(half - 0.004, 0.075, 0.075), STONE, [0.5 * d.f(), 0.0], seed + k as u32);
        }
    }
}

/// Scale, balconi, tettucci, speroni e rampicanti.
fn extra(w: &mut Work, on: Transform, e: &Extra, d: &mut Dice) {
    let near = w.less < FAR;
    let iron = [mat::CAST, 0, 0];
    match *e {
        Extra::Stair { x, down } => {
            let (deep, n, tread, land) = FLIGHT;
            let rise = STOREY / n as f32;
            for k in 0..=n {
                // il pianerottolo, poi un gradino alla volta
                let (a, b) = if k == 0 { (-land, land) } else { (land + (k - 1) as f32 * tread, land + k as f32 * tread) };
                let y = STOREY + 0.04 - k as f32 * rise;
                let c = x + down * (a + b) * 0.5;
                if k < n {
                    w.block(on * Transform::from_xyz(c, y - 0.05 + 0.004 * d.s(), deep * 0.5 + 0.02), vec3((b - a) * 0.5 + 0.02, 0.055, deep * 0.5 + 0.03), STONE, [0.5 * d.f(), 0.0], d.1 as u32);
                }
                // il corpo, di sassi
                let v = |z: f32| [vec3(c - (b - a) * 0.5, -1.0, z), vec3(c + (b - a) * 0.5, -1.0, z), vec3(c + (b - a) * 0.5, y - 0.09, z), vec3(c - (b - a) * 0.5, y - 0.09, z)].map(|p| on * p);
                let m = [mat::STONE_B, 0, RUBBLE];
                w.quad(v(deep), on.rotation * Vec3::Z, m, [0.0; 2], [0.62, 0.62, 0.5, 0.5], 0.5);
                for (s, x, low) in [(1.0f32, b, y - rise - 0.1), (-1.0, a, -1.0)] {
                    if s > 0.0 || k == 0 {
                        let x_ = x_at(c, down, x - (a + b) * 0.5);
                        let v = [vec3(x_, low, 0.0), vec3(x_, low, deep), vec3(x_, y - 0.09, deep), vec3(x_, y - 0.09, 0.0)].map(|p| on * p);
                        w.quad(v, on.rotation * Vec3::X * s * down, m, [0.0; 2], [0.6; 4], 0.5);
                    }
                }
            }
            // ringhiera di ferro
            let rail = |t: f32| STOREY + 0.98 - ((t - land) / tread).max(0.0) * rise;
            let end = land + n as f32 * tread - 0.2;
            let p = [-land + 0.05, land, end].map(|t| (on * vec3(x + down * t, rail(t), deep - 0.06), 0.022));
            w.limb(&p, if near { 6 } else { 4 }, mat::CAST, 0.0, 0.46);
            let step = [0.25, 0.25, 0.5, 1.0, 2.0, 9.0][w.less];
            for k in 0..((end + land) / step) as i32 {
                let t = -land + 0.05 + k as f32 * step;
                let low = STOREY + 0.02 - ((t - land) / tread).ceil().max(0.0) * rise;
                w.slab(on * Transform::from_xyz(x + down * t, (rail(t) + low) * 0.5, deep - 0.06), vec3(0.010, (rail(t) - low) * 0.5, 0.010), iron, [0.0; 2]);
            }
        }
        Extra::Balcony { x, y, half } => {
            w.block(on * Transform::from_xyz(x, y - 0.03, BALCONY * 0.5), vec3(half + 0.03, 0.07, BALCONY * 0.5 + 0.03), STONE, [0.4, 0.0], 11);
            w.block(on * Transform::from_xyz(x, y - 0.13, BALCONY * 0.5 - 0.04), vec3(half - 0.03, 0.04, BALCONY * 0.5 - 0.03), STONE, [0.4, 0.0], 12);
            let n = if half > 1.6 { 4 } else { 2 };
            for k in 0..n {
                // mensole a due gradoni
                let c = x + (k as f32 / (n - 1) as f32 * 2.0 - 1.0) * (half - 0.22);
                w.block(on * Transform::from_xyz(c, y - 0.27, 0.27), vec3(0.09, 0.10, 0.30), STONE, [0.4, 0.0], 13);
                w.block(on * Transform::from_xyz(c, y - 0.43, 0.15), vec3(0.08, 0.075, 0.17), STONE, [0.4, 0.0], 14);
            }
            let (h, z) = (half - 0.05, BALCONY - 0.06);
            for (a, b) in [(vec2(-h, 0.0), vec2(-h, z)), (vec2(-h, z), vec2(h, z)), (vec2(h, z), vec2(h, 0.0))] {
                let l = a.distance(b);
                let q = Quat::from_rotation_y(-(b - a).to_angle());
                let c = (a + b) * 0.5;
                for (up, r) in [(0.95, 0.020), (0.12, 0.011)] {
                    w.slab(on * Transform::from_xyz(x + c.x, y + up, c.y).with_rotation(q), vec3(l * 0.5, r * 0.8, r), iron, [0.0; 2]);
                }
                let m = ((l / [0.12, 0.12, 0.24, 0.48, 1.2, 9.0][w.less]) as i32).max(1);
                for i in 0..=m {
                    let p = a.lerp(b, i as f32 / m as f32);
                    let r = if i == 0 || i == m { 0.018 } else { 0.0075 };
                    w.slab(on * Transform::from_xyz(x + p.x, y + 0.49, p.y).with_rotation(q), vec3(r, 0.46, r), iron, [0.0; 2]);
                    // un ricciolo ogni due bacchette
                    if near && w.less < 2 && i % 2 == 1 && i < m {
                        let c = on * Transform::from_xyz(x + p.x, y + 0.52, p.y).with_rotation(q);
                        let loop_of: Vec<(Vec3, f32)> = (0..=8).map(|k| (c * (Vec2::from_angle(k as f32 * TAU / 8.0) * vec2(0.045, 0.085)).extend(0.0), 0.006)).collect();
                        w.limb(&loop_of, 4, mat::CAST, 0.0, 0.46);
                    }
                }
            }
        }
        Extra::Canopy { x, y, half } => {
            let lean = 0.45f32.atan();
            let base = on * Transform::from_xyz(x, y + 0.52, 0.0).with_rotation(Quat::from_rotation_x(lean));
            w.slab(base * Transform::from_xyz(0.0, -0.02, 0.50), vec3(half, 0.016, 0.52), [mat::WOOD_X, 0, 0], [0.0; 2]);
            for s in [-1.0f32, 1.0] {
                let c = x + s * (half - 0.25);
                w.slab(base * Transform::from_xyz(s * (half - 0.25), -0.10, 0.48), vec3(0.05, 0.065, 0.50), [mat::WOOD_Z, 0, 0], [0.0; 2]);
                // il saettone che la regge
                let (a, b) = (vec3(c, y - 0.32, 0.03), vec3(c, y + 0.10, 0.62));
                let t = Transform::from_translation((a + b) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, (b - a).normalize()));
                w.slab(on * t, vec3(0.045, a.distance(b) * 0.5, 0.045), [mat::WOOD, 0, 0], [0.0; 2]);
            }
            let q = Quat::from_mat3(&Mat3::from_cols(Vec3::X, Vec3::NEG_Z, Vec3::Y));
            let fat = [1.0, 1.0, 1.0, 1.5, 2.5, 4.0][w.less];
            let n = ((half * 2.0 / (0.215 * fat)) as i32).max(1);
            for i in 0..=n {
                let c = (i as f32 / n as f32 * 2.0 - 1.0) * half;
                for j in 0..3 {
                    let m = ([mat::TILE, mat::STONE_B, 0], [(0.8 * d.f() - 0.2).max(0.0), 0.0]);
                    let t = |dx: f32, up: f32| base * Transform::from_xyz(c + dx, up, 0.88 - 0.345 * j as f32).with_rotation(q);
                    if i < n {
                        tile(w, t(half / n as f32, 0.055), 0.43, 0.098 * fat, m.0, m.1, true);
                    }
                    tile(w, t(0.004 * d.s(), 0.045) * Transform::from_rotation(Quat::from_rotation_x(0.055)), 0.43, 0.092 * fat, m.0, m.1, false);
                }
            }
        }
        Extra::Buttress { x, y } => {
            let (mut h, mut k) = (-0.7f32, 0);
            while h < y - 0.35 {
                let high = 0.36 + 0.10 * d.f();
                let mid = h + high * 0.5;
                let deep = 0.25 + 0.42 * (1.0 - mid / y).clamp(0.0, 1.2);
                w.block(on * Transform::from_xyz(x + 0.012 * d.s(), mid, deep * 0.5 - 0.04), vec3(0.36, high * 0.5 - 0.005, deep * 0.5 + 0.05), [mat::STONE_B, mat::CONCRETE, 0], [0.6 * d.f(), 0.0], d.1 as u32);
                (h, k) = (h + high, k + 1);
            }
            let cap = Transform::from_xyz(x, h + 0.04, 0.10).with_rotation(Quat::from_rotation_x(0.70));
            w.block(on * cap, vec3(0.39, 0.05, 0.28), STONE, [0.5, 0.0], k);
        }
        Extra::Ivy { x, half, y } => {
            // più fitto in basso e attorno ai rami, coi bordi a lingue
            let edge = |p: Vec2| {
                let u = (p.x - x) / half;
                let t = p.y / y;
                0.55 - u.abs() * (0.45 + 0.35 * t) - t.powi(3) * 0.35 + 0.75 * (lump(vec2(p.x * 1.4, p.y * 0.7), 51) - 0.5) + 0.35 * (lump(p * 3.2, 52) - 0.5)
            };
            for k in 0..5 {
                let to = vec2(x + half * (k as f32 * 0.4 - 0.8) * 0.8, y * (0.55 + 0.35 * d.f()));
                let path: Vec<(Vec3, f32)> = (0..=8)
                    .map(|i| {
                        let t = i as f32 / 8.0;
                        let p = vec2(x + 0.08 * k as f32 - 0.16, -0.1).lerp(to, t) + vec2(0.13 * (t * 9.0 + k as f32).sin() * t, 0.0);
                        (on * p.extend(0.03), 0.028 * (1.0 - 0.8 * t))
                    })
                    .collect();
                if near {
                    w.limb(&path, 5, mat::WOOD, 0.0, 0.5);
                }
            }
            let (many, big) = [(1700, 1.0), (1000, 1.25), (420, 1.9), (170, 2.9), (70, 4.4), (24, 7.0)][w.less];
            let area = half * y / 9.0;
            for _ in 0..(many as f32 * area) as i32 {
                let p = vec2(x + half * 1.25 * d.s(), y * 1.05 * d.f());
                let e = edge(p);
                if e < 0.0 {
                    continue;
                }
                let out = 0.05 + 0.10 * d.f() * e.min(1.0);
                let dir = on.rotation * vec3(0.9 * d.s(), -0.75 + 0.5 * d.s(), 0.35 + 0.3 * d.f()).normalize();
                let m = if d.f() < 0.25 { mat::LEAF_B } else { mat::LEAF };
                let n = on.rotation * vec3(0.0, 0.35, 1.0).normalize();
                w.leaf(on * p.extend(out), dir, on.rotation * Vec3::Z, 0.13 * big * (0.7 + 0.6 * d.f()), 0.055 * big, n, [m, 0, super::real::LEAFY], 0.0, 0.42 + 0.2 * d.f());
            }
        }
    }
}
fn x_at(c: f32, down: f32, off: f32) -> f32 {
    c + down * off
}

/// Le pietre che spuntano dove un muro si è rotto: due paramenti di corsi sfalsati, ogni pietra intera, e la malta che manca.
/// Prendono il posto della superficie scavata da un po' prima della rottura (`dress.rs`).
fn masonry(w: &mut Work, face: Transform, half: f32, top: &dyn Fn(f32) -> f32, holes: &dyn Fn(Vec2) -> bool, gone: &dyn Fn(Vec3) -> f32, seed: u32) {
    const THICK: f32 = 0.42;
    let mut d = Dice(seed + 900, 0);
    for leaf in 0..2 {
        if leaf == 1 && w.less > 3 {
            continue;
        }
        let mut y = -0.6;
        while y < top(0.0) {
            let high = 0.19 + 0.09 * d.f();
            let mut x = -half - 0.3 * d.f();
            while x < half {
                let long = 0.26 + 0.30 * d.f();
                let c = vec2(x + long * 0.5, y + high * 0.5);
                x += long;
                let z = if leaf == 0 { -0.030 - THICK * 0.24 } else { -THICK * 0.75 + 0.015 };
                let at = face * c.extend(z);
                let far = gone(at);
                // ogni pietra tiene o cade per conto suo
                let edge = 0.20 * (d.f() - 0.35);
                let (r, tilt, moss) = (d.s(), d.s(), 0.55 * d.f());
                if far < -0.85 || far > edge || c.x.abs() > half - 0.05 || c.y + high * 0.5 > top(c.x) || holes(c) {
                    continue;
                }
                // verso l'orlo si sono smosse
                let loose = ((far + 0.35) / 0.4).clamp(0.0, 1.0);
                let t = face * Transform::from_translation(c.extend(z + 0.012 * r - 0.012)).with_rotation(Quat::from_rotation_z(0.05 * tilt * loose) * Quat::from_rotation_y(0.07 * r * loose));
                let h = vec3(long * 0.5 - 0.007, high * 0.5 - 0.007, THICK * 0.25 + 0.008);
                let m = match (d.f() * 5.0) as u32 {
                    0 => [mat::CONCRETE, mat::STONE_B, 0],
                    1 => [mat::ROCK, mat::CONCRETE, 0],
                    _ => [mat::STONE_B, mat::CONCRETE, 0],
                };
                if w.less < 2 { w.block(t, h, m, [moss, 0.0], d.1 as u32) } else { w.slab(t, h, m, [moss, 0.0]) }
            }
            y += high;
        }
    }
}
/// I solai spezzati: assi che finiscono ognuna a modo suo, e i travetti sotto che sporgono un po' di più.
fn floors(w: &mut Work, (hx, hz): (f32, f32), count: i32, gone: &dyn Fn(Vec3) -> f32, seed: u32) {
    let mut d = Dice(seed + 950, 0);
    // da dove a dove si vede: dal principio della rottura fino al bordo, scheggiato
    let mut run = |w: &mut Work, at: &dyn Fn(f32) -> Vec3, half: f32, over: f32, h: Vec3, along: usize, m: u8| {
        let n = 60;
        let x = |k: i32| (k as f32 / n as f32 * 2.0 - 1.0) * half;
        let end = over + 0.34 * (d.f() - 0.4);
        let mut from = None;
        for k in 0..=n {
            let far = gone(at(x(k)));
            let on = k < n && far > -1.0 && far < end;
            match (on, from) {
                (true, None) => from = Some(x(k)),
                (false, Some(a)) => {
                    let b = x(k);
                    let mut h = h;
                    h[along] = (b - a) * 0.5;
                    let bow = Quat::from_rotation_y(0.010 * d.s());
                    w.slab(Transform::from_translation(at((a + b) * 0.5)).with_rotation(bow), h, [m, 0, 0], [0.0; 2]);
                    // la punta scheggiata: tre stecche di lunghezza diversa
                    let tip = if gone(at(b)) > gone(at(a)) { b } else { a };
                    let out = (tip - (a + b) * 0.5).signum();
                    let across = if along == 0 { 2 } else { 0 };
                    for j in 0..3 {
                        let long = 0.05 + 0.14 * d.f();
                        let mut s = h;
                        (s[along], s[across], s.y) = (long, h[across] * 0.30, h.y * (0.4 + 0.5 * d.f()));
                        let mut off = Vec3::ZERO;
                        off[across] = h[across] * 0.66 * (j as f32 - 1.0);
                        off.y = (h.y - s.y) * d.s();
                        w.slab(Transform::from_translation(at(tip + out * long * 0.6) + off), s, [m, 0, 0], [0.0; 2]);
                    }
                    from = None;
                }
                _ => {}
            }
        }
    };
    for l in 1..=count {
        let y = l as f32 * STOREY - 0.05;
        for k in 0..(hz * 2.0 / 0.21) as i32 {
            let z = -hz + 0.105 + k as f32 * 0.21;
            for (up, half) in [(0.055, 0.058), (-0.075, 0.040)] {
                run(w, &|x| vec3(x, y + up, z), hx + 0.05, 0.0, vec3(0.0, half, 0.100), 0, mat::WOOD_X);
            }
        }
        for k in -5..=5 {
            // gli stessi passi di `flora.rs`
            let x = 0.65 + k as f32 * 1.3 - 40.0 % 1.3;
            if x.abs() < hx {
                run(w, &|z| vec3(x, y - 0.2, z), hz + 0.05, 0.22, vec3(0.125, 0.15, 0.0), 2, mat::WOOD_Z);
            }
        }
    }
}

/// Portone: stipiti di conci, arco ribassato, tavole una accanto all'altra, bandelle e battente.
fn entry(w: &mut Work, face: Transform, r: Rect, d: &mut Dice) {
    let (cx, hx, top) = (r.center().x, r.half_size().x, r.max.y);
    let at = |x: f32, y: f32, z: f32| face * Transform::from_xyz(cx + x, y, z);
    let stone = [mat::CONCRETE, mat::STONE_B, 0];
    for s in [-1.0f32, 1.0] {
        let mut y = -0.3;
        let mut k = 0;
        while y < top - 0.02 {
            let high = (0.32 + 0.08 * d.f()).min(top - y);
            let wide = if k % 2 == 0 { 0.17 } else { 0.11 };
            // girano dentro lo spessore del muro: più corti, fra loro e il muro scavato restava una fila di fessure nere
            w.block(at(s * (hx + wide - 0.015), y + high * 0.5, -0.095), vec3(wide, high * 0.5 - 0.005, 0.15), stone, [0.5 * d.f(), 0.0], d.1 as u32);
            (y, k) = (y + high, k + 1);
        }
    }
    // arco ribassato: sette conci a cuneo, lo stesso arco del buco vero
    for k in 0..7 {
        let x = (k as f32 - 3.0) / 3.5 * (hx + 0.06);
        let low = 1.75 + (0.98f32.powi(2) - x * x).max(0.49).sqrt();
        let key = if k == 3 { 0.05 } else { 0.0 };
        let half = vec3((hx + 0.06) / 7.0 - 0.004, 0.17 + key, 0.085 + key * 0.4);
        let t = at(x, low + half.y - 0.01, -0.02 + key * 0.3) * Transform::from_rotation(Quat::from_rotation_z(-0.16 * x));
        w.block(t, half, stone, [0.4 * d.f(), 0.0], d.1 as u32);
    }
    w.block(at(0.0, -0.10, 0.10), vec3(hx + 0.12, 0.07, 0.24), stone, [0.4, 0.0], 3);
    if w.less >= FAR {
        w.slab(at(0.0, 1.2, -0.25), vec3(hx, 1.5, 0.004), [mat::DARK, 0, 0], [0.0; 2]);
        return;
    }
    // i battenti stanno spalancati verso dentro, contro lo spessore del muro; qualcuno manca
    for s in [-1.0f32, 1.0] {
        if d.f() < 0.25 {
            continue;
        }
        let hinge = at(s * (hx - 0.05), 0.0, -0.44) * Transform::from_rotation(Quat::from_rotation_y(s * (1.50 - 0.25 * d.f())));
        let half = (hx - 0.04) * 0.5;
        let on = |x: f32, y: f32, z: f32| hinge * Transform::from_xyz(-s * (half + x), y, z);
        let n = 5;
        for k in 0..n {
            let x = ((k as f32 + 0.5) / n as f32 * 2.0 - 1.0) * half;
            let low = if d.f() < 0.25 { 0.12 * d.f() } else { 0.0 };
            w.slab(on(x, 1.19 + low * 0.5, 0.004 * d.s()), vec3(half / n as f32 - 0.003, 1.17 - low * 0.5, 0.022), [mat::WOOD, 0, 0], [0.0; 2]);
        }
        for y in [0.35, 1.15, 2.0] {
            w.slab(on(0.0, y, 0.030), vec3(half - 0.02, 0.055, 0.012), [mat::WOOD_X, 0, 0], [0.0; 2]);
            w.slab(on(-0.06, y + 0.10, 0.026), vec3(half - 0.10, 0.022, 0.006), [mat::CAST, 0, 0], [0.0; 2]);
        }
    }
}

/// Comignolo di mattoni veri, a corsi sfalsati, col cappello su quattro mattoni in piedi.
fn chimney(w: &mut Work, c: Vec3, d: &mut Dice) {
    let (hx, hz) = (0.36, 0.30);
    w.slab(Transform::from_translation(c + Vec3::Y * 0.35), vec3(hx - 0.018, 0.95, hz - 0.018), [if w.less >= 2 { mat::TILE } else { mat::CONCRETE }, 0, 0], [0.0; 2]);
    let coarse = w.less >= 2;
    let high = 0.075;
    let rows = 25;
    for j in 0..rows {
        let y = -0.58 + j as f32 * high;
        // gli ultimi due corsi sporgono
        let grow = if j >= rows - 2 { 0.045 } else { 0.0 };
        for side in 0..4 {
            let (half, away) = if side % 2 == 0 { (hx + grow, hz + grow) } else { (hz + grow, hx + grow) };
            let q = Quat::from_rotation_y(side as f32 * PI * 0.5);
            let n = 3;
            for i in 0..=n {
                let u = (i as f32 - if j % 2 == 0 { 0.0 } else { 0.5 }) / n as f32;
                let (a, b) = (u.max(0.0), (u + 1.0 / n as f32).min(1.0));
                if b - a < 0.05 || d.f() < 0.015 {
                    continue;
                }
                if coarse {
                    continue;
                }
                let x = ((a + b) - 1.0) * half;
                let t = Transform::from_translation(c + Vec3::Y * y + q * vec3(x, 0.0, away - 0.03 + 0.004 * d.s())).with_rotation(q);
                w.slab(t, vec3((b - a) * half - 0.006, high * 0.5 - 0.006, 0.03), [mat::TILE, mat::CRUST, 0], [0.8 * d.f(), 0.0]);
            }
        }
    }
    let top = c + Vec3::Y * (-0.58 + rows as f32 * high);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        w.slab(Transform::from_translation(top + vec3(x * (hx - 0.03), 0.08, z * (hz - 0.03))), vec3(0.05, 0.13, 0.05), [mat::TILE, 0, 0], [0.0; 2]);
    }
    w.block(Transform::from_translation(top + Vec3::Y * 0.23), vec3(hx + 0.10, 0.035, hz + 0.10), [mat::CONCRETE, 0, 0], [0.0; 2], 5);
}
