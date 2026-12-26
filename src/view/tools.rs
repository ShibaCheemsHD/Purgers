//! Le armi in mano: forme precise, e la scia della lama.
use super::skin::{Plain, veil};
use super::{Look, View};
use crate::sim::Arm;
use crate::sim::arms::{CHARGE, LUNGE, SWING};
use crate::sim::model::{add, both, bx, cap};
use crate::sim::voxel::{Grid, mat};
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// A quale arma appartiene un modello: si vede solo quella in pugno. Nessuna è la Chiodatrice.
#[derive(Component, Clone, Copy)]
pub struct Held(pub Option<Arm>);

type Shape = (u8, f32);

/// Disco lungo z: raggio `r`, centro `c`, mezza lunghezza `h`.
fn drum(p: Vec3, c: Vec3, r: f32, h: f32) -> f32 {
    let q = p - c;
    both(vec2(q.x, q.y).length() - r, q.z.abs() - h)
}

/// Caldaia portatile: serbatoio panciuto cerchiato, canna corta che si apre, manometro acceso di lato.
fn boiler(p: Vec3) -> Shape {
    let mut o: Shape = (mat::AIR, 9.0);
    // serbatoio
    o = add(o, mat::SUIT, cap(p, vec3(0.0, 0.03, -0.16), vec3(0.0, 0.03, 0.17), 0.115, 0.115));
    for z in [-0.17, 0.0, 0.17] {
        o = add(o, mat::STEEL, drum(p, vec3(0.0, 0.03, z), 0.132, 0.018));
    }
    // canna e bocca svasata
    o = add(o, mat::STEEL, drum(p, vec3(0.0, 0.0, -0.44), 0.052, 0.20));
    let mouth = 0.055 + (-p.z - 0.58).clamp(0.0, 0.16) * 0.42;
    let bell = both(vec2(p.x, p.y).length() - mouth, (p.z + 0.66).abs() - 0.08);
    let bore = vec2(p.x, p.y).length() - 0.042;
    o = add(o, mat::ARMOR, both(bell, -both(bore, p.z + 0.60)));
    o = add(o, mat::DARK, drum(p, vec3(0.0, 0.0, -0.61), 0.044, 0.015));
    for z in [-0.34, -0.42, -0.50] {
        o = add(o, mat::STEEL, drum(p, vec3(0.0, 0.0, z), 0.072, 0.012));
    }
    // tubo che scavalca, dal serbatoio alla canna
    for (a, b) in [
        (vec3(0.0, 0.13, -0.05), vec3(0.0, 0.19, -0.14)),
        (vec3(0.0, 0.19, -0.14), vec3(0.0, 0.16, -0.34)),
        (vec3(0.0, 0.16, -0.34), vec3(0.0, 0.04, -0.40)),
    ] {
        o = add(o, mat::STEEL, cap(p, a, b, 0.021, 0.021));
    }
    // manometro, rivolto a chi la porta
    let q = p - vec3(0.0, 0.205, 0.12);
    o = add(o, mat::STEEL, cap(p, vec3(0.0, 0.10, 0.10), vec3(0.0, 0.18, 0.11), 0.022, 0.022));
    o = add(o, mat::STEEL, drum(q, Vec3::ZERO, 0.046, 0.020));
    o = add(o, mat::VISOR, drum(q, vec3(0.0, 0.0, 0.014), 0.024, 0.016));
    // impugnature e calcio
    o = add(o, mat::LEATHER, cap(p, vec3(0.0, -0.08, 0.08), vec3(0.0, -0.22, 0.13), 0.034, 0.038));
    o = add(o, mat::LEATHER, cap(p, vec3(0.0, -0.04, -0.36), vec3(0.0, -0.17, -0.35), 0.030, 0.034));
    o = add(o, mat::ARMOR, bx(p, vec3(0.0, -0.075, -0.02), vec3(0.036, 0.040, 0.15), 0.01));
    o = add(o, mat::LEATHER, bx(p, vec3(0.0, -0.01, 0.34), vec3(0.036, 0.075, 0.07), 0.02));
    o
}

/// Punzone: pistola tozza, un pistone squadrato con la punta che sporge.
fn punch(p: Vec3) -> Shape {
    let mut o: Shape = (mat::AIR, 9.0);
    o = add(o, mat::STEEL, bx(p, vec3(0.0, 0.03, -0.18), vec3(0.046, 0.055, 0.20), 0.012));
    o = add(o, mat::ARMOR, bx(p, vec3(0.0, 0.092, -0.20), vec3(0.024, 0.014, 0.17), 0.006));
    // tamburo
    let turn = 0.010 * (p.y.atan2(p.x) * 6.0).cos().max(0.0);
    o = add(o, mat::SUIT, drum(p, vec3(0.0, 0.015, -0.05), 0.080 - turn, 0.065));
    // la punta
    o = add(o, mat::STEEL, drum(p, vec3(0.0, 0.03, -0.41), 0.058, 0.035));
    let tip = both(vec2(p.x, p.y - 0.03).length() - (0.030 + (p.z + 0.44) * 0.22), (p.z + 0.48).abs() - 0.07);
    o = add(o, mat::STRIPE, tip);
    o = add(o, mat::LEATHER, cap(p, vec3(0.0, -0.04, 0.03), vec3(0.0, -0.19, 0.10), 0.036, 0.042));
    o = add(o, mat::STEEL, bx(p, vec3(0.0, -0.075, -0.055), vec3(0.010, 0.030, 0.045), 0.004));
    o = add(o, mat::ARMOR, bx(p, vec3(0.0, 0.055, 0.045), vec3(0.018, 0.035, 0.022), 0.008));
    o
}

/// Raschiatoio: manico lungo, collare, lama larga col filo consumato.
fn scraper(p: Vec3) -> Shape {
    let mut o: Shape = (mat::AIR, 9.0);
    o = add(o, mat::STEEL, cap(p, vec3(0.0, 0.0, 0.52), vec3(0.0, 0.0, -1.24), 0.024, 0.024));
    for (a, b) in [(0.20, -0.14), (-0.44, -0.72)] {
        let grip = 0.003 * (p.z * 160.0).sin();
        o = add(o, mat::LEATHER, cap(p, vec3(0.0, 0.0, a), vec3(0.0, 0.0, b), 0.034, 0.034) - grip);
    }
    o = add(o, mat::STEEL, cap(p, vec3(0.0, 0.0, 0.52), vec3(0.0, 0.0, 0.58), 0.045, 0.030));
    // collare e nervature che reggono la lama
    o = add(o, mat::SUIT, bx(p, vec3(0.0, 0.0, -1.22), vec3(0.075, 0.045, 0.085), 0.015));
    for s in [-1.0, 1.0] {
        o = add(o, mat::STEEL, cap(p, vec3(s * 0.05, 0.0, -1.24), vec3(s * 0.30, 0.0, -1.36), 0.026, 0.020));
    }
    o = add(o, mat::STRIPE, bx(p, vec3(0.0, 0.0, -1.38), vec3(0.42, 0.030, 0.035), 0.008));
    // lama: si allarga verso il filo e si assottiglia
    let u = ((-p.z - 1.38) / 0.34).clamp(0.0, 1.0);
    let wide = 0.40 + 0.08 * u;
    let thick = 0.022 * (1.0 - u) + 0.007;
    let nick = 0.012 * (p.x * 31.0).sin().max(0.4) + 0.02 * (p.x * 9.0 + 1.0).sin().max(0.7);
    let blade = both(both(p.x.abs() - wide, p.y.abs() - thick), (p.z + 1.55).abs() - 0.18 + nick);
    o = add(o, if u > 0.80 { mat::ARMOR } else { mat::STEEL }, blade);
    o
}

/// Chiodatrice: castello squadrato, le quattro cartucce in fila sopra, il chiodo che sporge tra due guide.
fn nailer(p: Vec3) -> Shape {
    let mut o: Shape = (mat::AIR, 9.0);
    o = add(o, mat::SUIT, bx(p, vec3(0.0, 0.02, -0.08), vec3(0.085, 0.085, 0.26), 0.02));
    o = add(o, mat::STEEL, bx(p, vec3(0.0, 0.105, -0.08), vec3(0.060, 0.018, 0.27), 0.006));
    for k in 0..4 {
        let z = -0.26 + 0.12 * k as f32;
        let q = vec3(vec2(p.x, p.z - z).length(), p.y, 0.0);
        o = add(o, mat::STRIPE, bx(q, vec3(0.0, 0.165, 0.0), vec3(0.042, 0.050, 1.0), 0.008));
        o = add(o, mat::STEEL, bx(q, vec3(0.0, 0.222, 0.0), vec3(0.048, 0.012, 1.0), 0.004));
    }
    // guide, e il chiodo in mezzo
    for s in [-1.0, 1.0] {
        o = add(o, mat::ARMOR, bx(p, vec3(s * 0.062, 0.02, -0.50), vec3(0.018, 0.050, 0.19), 0.006));
    }
    o = add(o, mat::STEEL, drum(p, vec3(0.0, 0.02, -0.67), 0.085, 0.022));
    o = add(o, mat::IRON, drum(p, vec3(0.0, 0.02, -0.52), 0.030, 0.24));
    let tip = both(vec2(p.x, p.y - 0.02).length() - (p.z + 0.92) * 0.24, (p.z + 0.83).abs() - 0.09);
    o = add(o, mat::IRON, tip);
    // bracciale che la tiene al polso, e impugnatura
    let cuff = both((vec2(p.x, p.y + 0.02).length() - 0.105).abs() - 0.016, (p.z - 0.27).abs() - 0.075);
    o = add(o, mat::LEATHER, cuff);
    o = add(o, mat::LEATHER, cap(p, vec3(0.0, -0.05, 0.05), vec3(0.0, -0.20, 0.10), 0.034, 0.038));
    o
}

pub fn model(arm: Option<Arm>) -> Grid {
    let Some(arm) = arm else {
        return Grid::sculpt(vec3(-0.14, -0.26, -0.96), vec3(0.14, 0.26, 0.38), 0.016, nailer);
    };
    match arm {
        Arm::Punch => Grid::sculpt(vec3(-0.12, -0.26, -0.60), vec3(0.12, 0.16, 0.18), 0.015, punch),
        Arm::Scraper => Grid::sculpt(vec3(-0.54, -0.08, -1.80), vec3(0.54, 0.08, 0.64), 0.020, scraper),
        _ => Grid::sculpt(vec3(-0.18, -0.30, -0.80), vec3(0.18, 0.30, 0.44), 0.018, boiler),
    }
}

/// Come sta il braccio destro col Raschiatoio: giro (positivo a sinistra), alzata, avanti e indietro, torsione del busto.
pub fn stance(k: &crate::sim::arms::Kit, pitch: f32) -> (f32, f32, f32, f32) {
    let ease = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    let rest = (-0.30, 1.02, 0.0, -0.10);
    let to = |a: (f32, f32, f32, f32), b: (f32, f32, f32, f32), t: f32| {
        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t, a.3 + (b.3 - a.3) * t)
    };
    let flat = 1.32 + pitch;
    match &k.swing {
        Some(s) if s.heavy => {
            // affondo, poi strappo verso l'alto
            let back = (0.05, 1.62 + pitch, 0.34, -0.5);
            let hit = (0.10, 1.50 + pitch, -0.30, 0.35);
            let pull = if s.caught { (0.0, 2.25 + pitch * 0.5, 0.10, 0.0) } else { hit };
            let t = s.t;
            if t < 0.12 {
                to(back, hit, ease(t / 0.12))
            } else if t < 0.32 {
                to(hit, pull, ease((t - 0.12) / 0.20))
            } else {
                to(pull, rest, ease((t - 0.32) / (LUNGE - 0.32)))
            }
        }
        Some(s) => {
            let a = (-0.80 * s.side, flat, 0.0, -0.45 * s.side);
            let b = (0.80 * s.side, flat, -0.05, 0.45 * s.side);
            let t = s.t;
            if t < 0.10 {
                to(rest, a, ease(t / 0.10))
            } else if t < 0.27 {
                to(a, b, ((t - 0.10) / 0.17).clamp(0.0, 1.0))
            } else {
                to(b, rest, ease((t - 0.27) / (SWING - 0.27)))
            }
        }
        None if k.charge > 0.0 => {
            let c = ease(k.charge / CHARGE);
            to(rest, (0.05, 1.62 + pitch, 0.34, -0.5), c)
        }
        None => rest,
    }
}

/// La scia bianca dietro la lama.
#[derive(Component)]
pub struct Trail;

pub fn setup(mut cmd: Commands, mut meshes: ResMut<Assets<Mesh>>, mut plain: ResMut<Assets<Plain>>) {
    // falce che si assottiglia: angolo da 0 a -1,3 rad dietro il filo
    let (mut pos, mut col, mut idx) = (vec![], vec![], vec![]);
    let n = 24u32;
    for i in 0..=n {
        let u = i as f32 / n as f32;
        let a = -1.25 * u;
        let d = vec3(-a.sin(), 0.0, -a.cos());
        for r in [2.75, 2.75 - 1.05 * (1.0 - u).powf(0.8)] {
            pos.push((d * r * 0.92).to_array());
            col.push([1.0, 1.0, 1.0, 0.75 * (1.0 - u).powf(1.3)]);
        }
        if i < n {
            let k = i * 2;
            idx.extend([k, k + 1, k + 2, k + 2, k + 1, k + 3]);
        }
    }
    let up = vec![[0.0, 1.0, 0.0]; pos.len()];
    let uv = vec![[0.0, 0.0]; pos.len()];
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx));
    let look = veil(StandardMaterial {
        base_color: Color::linear_rgba(1.5, 1.35, 1.05, 1.0),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    cmd.spawn((
        Trail,
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(plain.add(look)),
        NotShadowCaster,
        Transform::default(),
        Visibility::Hidden,
    ));
}

pub fn trail(view: Res<View>, look: Res<Look>, t: Single<(&mut Transform, &mut Visibility), With<Trail>>) {
    let (mut t, mut v) = t.into_inner();
    let p = &view.sim.players[0];
    let live = p.kit.swing.as_ref().filter(|s| !s.heavy && (0.12..0.33).contains(&s.t));
    *v = if live.is_some() { Visibility::Visible } else { Visibility::Hidden };
    let Some(s) = live else { return };
    let u = ((s.t - 0.10) / 0.17).min(1.0);
    let a = s.side * 1.25 * (1.0 - 2.0 * u);
    let fade = 1.0 - ((s.t - 0.27) / 0.06).clamp(0.0, 1.0);
    t.translation = p.prev.lerp(p.pos, view.alpha) + Vec3::Y * 1.05;
    // la scia sta sul piano in cui si guarda; dall'altro lato è la stessa, ribaltata
    t.rotation = Quat::from_rotation_y(look.yaw)
        * Quat::from_rotation_x((look.pitch - 0.05).max(-0.28))
        * Quat::from_rotation_y(-a);
    t.scale = vec3(s.side, 1.0, 1.0) * (0.9 + 0.1 * fade);
}

#[test]
fn i_modelli_sono_interi() {
    for arm in Arm::KIT.map(Some).into_iter().chain([None]) {
        let g = model(arm);
        let parts = g.components();
        assert!(parts[0].len() * 100 > g.count * 97, "{arm:?}: {} pezzi", parts.len());
    }
}
