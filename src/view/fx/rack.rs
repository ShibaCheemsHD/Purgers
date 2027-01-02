//! Cosa si vede delle nove armi nuove: soffi, malta, travi, fulmini, strette, il buco nero.
use super::*;
use crate::sim::rack::{LIFE, PULL, SPLAT, Sign};
use crate::view::burst::Card;

/// La luce dell'aureola di fulmini, e quella della Presa.
fn volt() -> Vec4 {
    vec4(3.2, 5.0, 8.5, 1.0)
}
fn grace() -> Vec4 {
    vec4(5.2, 3.6, 1.4, 1.0)
}
/// L'orlo del buco nero: la luce che non ce l'ha fatta a scappare.
fn rim() -> Vec4 {
    vec4(6.5, 2.6, 0.7, 1.0)
}

pub fn sign(spray: &mut Spray, look: &mut Look, view: &View, s: &Sign) {
    let up = Vec3::Y;
    match *s {
        Sign::Fan { at, dir, pipes } => {
            let from = muzzle(look, &view.sim, 0);
            let from = if from.distance(at) < 3.0 { from } else { at };
            let k = pipes as f32 / 8.0;
            let near = if look.first { 0.55 } else { 1.0 };
            let side = dir.cross(up).normalize_or(Vec3::X);
            // ogni canna sputa la sua vampa, e insieme fanno un ventaglio di fumo che rotola avanti
            for n in 0..pipes {
                let (x, y) = (n % 2, n / 2);
                let p = from + side * (x as f32 - 0.5) * 0.09 + up * (0.10 - 0.07 * y as f32);
                let a = 0.50 * k * (2.0 * (n as f32 + 0.5) / pipes as f32 - 1.0);
                let d = dir * a.cos() + side * a.sin();
                spray.c.star(p + d * 0.05, 0.19 * near, 0.06, muzzle_hue());
                spray.c.fire(p + d * 0.3, d * 16.0, 0.26 * near, 0.13, fire());
                for j in 0..3 {
                    let v = d * (9.0 + 8.0 * spray.r()) + spray.s() * 0.8;
                    let (size, life) = (0.45 + 0.45 * spray.r(), 0.5 + 0.7 * spray.r());
                    spray.c.soot(p + d * (0.5 + 0.5 * j as f32), v, size, life, vec4(0.30, 0.27, 0.24, 0.60), 0.5);
                }
                spray.c.sparks(p, d, 5, 22.0, 3.0, spark());
            }
            spray.c.ring(from + dir * 2.4, dir, 1.3 * k, 0.14, vec4(1.3, 1.1, 0.85, 0.6));
            spray.light(from + dir, Color::srgb(1.0, 0.72, 0.38), 1_600_000.0 * k, 0.11);
            look.kick(0.10 * k, 0.95 * k);
        }
        Sign::Splat { at } => {
            let grey = powder(mat::CONCRETE);
            // scoppiata addosso a qualcuno, cola a terra
            let foot = at.with_y(view.sim.soil.at(at));
            spray.skirt(at, 12, 5.0, 0.55, grey);
            if (at.y - foot.y).abs() < 2.5 {
                let n = view.sim.soil.normal(foot);
                spray.c.stamp(Kind::Splat, foot, n, SPLAT * 0.62, 6.5, vec4(0.40, 0.39, 0.36, 1.0));
            }
            for _ in 0..16 {
                let v = (spray.s() + up * 1.2) * (2.5 + 3.5 * spray.r());
                let size = 0.05 + 0.10 * spray.r();
                spray.bit(at + up * 0.2, mat::CONCRETE, v, size, 1.4);
            }
            look.shake_at(at, 0.35);
        }
        Sign::Set { at } => {
            // fa presa: uno sbuffo secco e una crepa che corre
            let at = at.with_y(view.sim.soil.at(at).max(at.y - 2.5));
            spray.c.ring(at + up * 0.1, up, SPLAT, 0.25, vec4(0.9, 0.9, 0.85, 0.8));
            spray.c.stamp(Kind::Crack, at, up, SPLAT * 0.6, 5.0, vec4(0.05, 0.05, 0.05, 0.9));
            spray.dust(at, 7, 1.2, 0.6, powder(mat::CONCRETE));
        }
        Sign::Launch { at, dir } => {
            let from = muzzle(look, &view.sim, 0);
            let from = if from.distance(at) < 3.0 { from } else { at };
            for k in 0..3 {
                spray.c.ring(from + dir * (1.6 + 1.1 * k as f32), dir, 0.75 - 0.15 * k as f32, 0.18 + 0.05 * k as f32, vec4(1.1, 1.0, 0.85, 0.9));
            }
            for k in 0..8 {
                let v = dir * (2.0 + 6.0 * spray.r()) + spray.s() * 1.5;
                spray.c.smoke(from + dir * 0.2 * k as f32, v, 0.35, 0.5, dust());
            }
            spray.c.sparks(from, dir, 10, 12.0, 4.0, spark());
            look.kick(0.07, 0.85);
        }
        Sign::Nail { at, dir } => {
            for _ in 0..18 {
                let v = (spray.s() * 0.8 - dir) * (3.0 + 5.0 * spray.r());
                let (m, size) = (if spray.r() < 0.5 { mat::ROCK } else { mat::WOOD }, 0.05 + 0.12 * spray.r());
                spray.bit(at - dir * 0.2, m, v, size, 1.8);
            }
            spray.dust(at - dir * 0.3, 12, 3.5, 0.8, dust());
            spray.c.ring(at - dir * 0.2, -dir, 1.6, 0.20, vec4(1.2, 1.0, 0.8, 0.9));
            spray.c.sparks(at, -dir, 18, 9.0, 6.0, spark());
            look.shake_at(at, 0.9);
        }
        Sign::Arc { from, to, first } => {
            let from = if first { let m = muzzle(look, &view.sim, 0); if m.distance(from) < 3.0 { m } else { from } } else { from };
            // tre scariche spezzate sulla stessa strada, e una resta un attimo di più
            let (d, r) = (to - from, if first { 0.16 } else { 0.11 });
            for k in 0..3 {
                let mid = from + d * (0.35 + 0.3 * spray.r()) + spray.s() * d.length() * 0.07;
                let life = [0.07, 0.11, 0.19][k];
                spray.c.trace(Kind::Bolt, from, mid, r, life, volt());
                spray.c.trace(Kind::Bolt, mid, to, r, life, volt());
            }
            // dove tocca la scarica si dirama: rametti corti, non una stella
            for _ in 0..4 {
                let tip = to + spray.c.any() * (0.35 + 0.45 * spray.r());
                spray.c.trace(Kind::Bolt, to, tip, 0.06, 0.12, volt());
            }
            spray.c.glow(to, 0.45, 0.09, volt() * 0.5);
            spray.c.sparks(to, up, 9, 5.0, 6.0, volt());
            spray.light(to, Color::srgb(0.55, 0.75, 1.0), 500_000.0, 0.12);
            if first {
                for _ in 0..3 {
                    let tip = from + d.normalize_or(up) * 0.15 + spray.c.any() * (0.10 + 0.14 * spray.r());
                    spray.c.trace(Kind::Bolt, from, tip, 0.03, 0.08, volt());
                }
                spray.c.glow(from, 0.14, 0.06, volt() * 0.5);
                spray.light(from, Color::srgb(0.55, 0.75, 1.0), 700_000.0, 0.10);
                look.kick(0.030, 0.35);
            }
        }
        Sign::Seize { at } => {
            for k in 0..3 {
                let n = spray.c.any();
                spray.c.ring(at, n, 1.3 - 0.25 * k as f32, 0.22 + 0.06 * k as f32, grace());
            }
            spray.c.glow(at, 1.0, 0.15, grace() * 0.5);
        }
        Sign::Bash { at, dir, hard } => {
            let k = (hard / 20.0).clamp(0.3, 1.2);
            spray.c.ring(at, -dir, 1.5 * k, 0.16, vec4(1.5, 1.2, 0.9, 1.0));
            spray.c.star(at, 0.5 * k, 0.07, muzzle_hue());
            spray.c.blood(at, -dir, (16.0 * k) as usize, 4.0, rgb(GORE, 1.0));
            spray.dust(at, (8.0 * k) as usize, 3.0, 0.8, dust());
            look.shake_at(at, 0.9 * k);
        }
        Sign::Throw { at, dir } => {
            for k in 0..3 {
                spray.c.ring(at + dir * 0.7 * k as f32, dir, 1.1 - 0.2 * k as f32, 0.20 + 0.05 * k as f32, grace() * 0.5);
            }
            look.kick(0.02, 0.45);
        }
        Sign::Overheat { at } => {
            let at = if muzzle(look, &view.sim, 0).distance(at) < 3.0 { muzzle(look, &view.sim, 0) } else { at };
            for _ in 0..14 {
                let v = spray.s() * 1.4 + up * (1.5 + 1.5 * spray.r());
                let (size, life) = (0.16 + 0.2 * spray.r(), 0.5 + 0.7 * spray.r());
                spray.steam(at, v, size, life);
            }
            spray.c.sparks(at, up, 16, 4.0, 3.0, spark());
        }
        Sign::Open { at } => {
            spray.c.glow(at, 3.2, 0.12, rim() * 0.6);
            spray.c.ring(at, look.cam.rotation * Vec3::Z, 2.6, 0.30, rim());
            look.kick(0.09, 0.8);
        }
        Sign::Gulp { at, r } => {
            // ciò che viene cancellato si allunga in fili verso il centro
            for _ in 0..(10.0 + 10.0 * r) as usize {
                let d = spray.c.any();
                let p = at + d * (r + 0.6 + 0.8 * spray.r());
                let (kind, color) = if spray.r() < 0.6 { (Kind::Drop, rgb(GORE, 1.0)) } else { (Kind::Spark, rim()) };
                let m = Cloud::plain(kind, p, -d * 7.0, (0.035, 0.01), 0.16, color);
                spray.c.add(Mote { lay: Lay::Along(0.07), ..m });
            }
            look.shake_at(at, 0.35);
        }
        Sign::Close { at } => {
            spray.c.star(at, 2.2, 0.10, rim());
            spray.c.ring(at, up, 7.0, 0.35, vec4(1.2, 0.9, 0.7, 0.9));
            spray.c.ring(at, look.cam.rotation * Vec3::Z, 4.0, 0.22, rim());
            spray.light(at, Color::srgb(1.0, 0.7, 0.4), 6_000_000.0, 0.18);
            let foot = at.with_y(view.sim.soil.at(at));
            if at.y - foot.y < 4.0 {
                spray.skirt(foot, 14, 9.0, 0.8, dust());
            }
            look.shake_at(at, 1.2);
        }
        Sign::Drill { at, dir, m } => {
            let v = (-dir + up * 0.6).normalize_or(up);
            for _ in 0..3 {
                let w = (v + spray.s() * 0.7) * (2.5 + 3.5 * spray.r());
                let size = 0.03 + 0.05 * spray.r();
                spray.bit(at, m, w, size, 1.2);
            }
            spray.c.sparks(at, v, 6, 9.0, 3.5, spark());
            spray.c.smoke(at, v * 0.9, 0.35, 0.5, powder(m));
            look.shake_at(at, 0.22);
        }
        Sign::Jab { at, dir, big } => {
            let k = if big { 1.0 } else { 0.6 };
            // a un braccio di distanza una stella grande copre tutto
            spray.c.star(at, 0.24 * k, 0.06, muzzle_hue());
            spray.c.ring(at, -dir, 0.6 * k, 0.12, vec4(1.6, 0.8, 0.35, 0.8));
            // gocce di metallo fuso
            spray.c.sparks(at, (dir * 0.4 + up * 0.5).normalize(), (16.0 * k) as usize, 7.0, 4.0, spark());
            spray.glow(at, 180_000.0 * k);
            look.kick(0.008 * k, 0.45 * k);
        }
        Sign::Crush { at } => {
            spray.c.blood(at, up, 34, 5.0, rgb(GORE, 1.0));
            spray.c.ring(at, look.cam.rotation * Vec3::Z, 1.6, 0.16, vec4(2.4, 1.2, 0.5, 1.0));
            spray.c.sparks(at, up, 20, 6.0, 5.0, spark());
            look.kick(0.03, 0.8);
        }
    }
}

/// La sfera di un buco nero.
#[derive(Component)]
pub struct Void;

/// Ogni fotogramma: il buio dov'è adesso, l'anello che gli gira attorno, l'aria e la polvere che ci cadono dentro; e il filo che
/// lega la Presa a chi è preso.
pub fn voids(mut cmd: Commands, view: Res<View>, look: Res<Look>, time: Res<Time>, mats: Res<Mats>, mut meshes: ResMut<Assets<Mesh>>, mut ball: Local<Option<Handle<Mesh>>>, mut cloud: ResMut<Cloud>, mut all: Query<(Entity, &mut Transform), With<Void>>) {
    let holes = &view.sim.yard.holes;
    let now = time.elapsed_secs();
    let mut left = holes.iter();
    let back = look.cam.rotation * Vec3::Z;
    for (e, mut t) in &mut all {
        let Some(h) = left.next() else {
            cmd.entity(e).despawn();
            continue;
        };
        *t = Transform::from_translation(h.at).with_scale(Vec3::splat(h.size().max(0.01)));
    }
    for h in left {
        let m = ball.get_or_insert_with(|| meshes.add(crate::view::arsenal::pupil())).clone();
        cmd.spawn((Void, Mesh3d(m), MeshMaterial3d(mats.0.clone()), NotShadowCaster, Transform::from_translation(h.at).with_scale(Vec3::splat(h.size().max(0.01)))));
    }
    for h in holes {
        let r = h.size();
        // il disco: inclinato, e visto da chiunque gli resta attorno un filo di luce piegata
        let tilt = Quat::from_rotation_x(0.42) * Quat::from_rotation_z(0.22);
        let (x, y) = (tilt * Vec3::X, tilt * Vec3::Z);
        for (k, far) in [1.55f32, 1.95, 2.4].into_iter().enumerate() {
            let a = now * (7.0 - 2.0 * k as f32);
            let (s, c) = a.sin_cos();
            let (u, v) = (x * c + y * s, y * c - x * s);
            let color = rim() * [1.0, 0.45, 0.20][k];
            cloud.cards.push(Card { kind: Kind::Ring, at: h.at, x: u * r * far, y: v * r * far, color, age: 0.25 + 0.1 * k as f32, heat: 0.0, seed: 0.3 + 0.2 * k as f32 });
        }
        let (u, v) = (look.cam.rotation * Vec3::X, look.cam.rotation * Vec3::Y);
        cloud.cards.push(Card { kind: Kind::Ring, at: h.at + back * 0.02, x: u * r * 1.22, y: v * r * 1.22, color: rim() * 0.8, age: 0.2, heat: 0.0, seed: 0.9 });
        // l'aria ci corre dentro a spirale
        let dt = time.delta_secs();
        let n = (90.0 * dt * (1.0 - h.t / LIFE).max(0.3) + cloud.r()) as usize;
        for _ in 0..n.min(8) {
            let d = cloud.any();
            let far = PULL * (0.25 + 0.6 * cloud.r());
            let p = h.at + d * far;
            let v = (-d + Vec3::Y.cross(d) * 0.55) * far * 2.4;
            let dusty = cloud.r() < 0.5;
            let m = if dusty { Cloud::plain(Kind::Smoke, p, v, (0.30, 0.10), 0.35, dust()) } else { Cloud::plain(Kind::Spark, p, v, (0.016, 0.006), 0.38, rim()) };
            cloud.add(Mote { lay: if dusty { Lay::Face } else { Lay::Along(0.05) }, ..m });
        }
    }
    // il filo della Presa: dalle dita a chi è preso
    for p in &view.sim.players {
        let Some(h) = p.kit.rack.hold.as_ref().filter(|_| p.arm == Arm::Grasp) else { continue };
        let Some(from) = look.muzzle else { continue };
        let d = h.at - from;
        let side = d.cross(Vec3::Y).normalize_or(Vec3::X);
        let hot = vec4(8.0, 1.6, 0.4, 1.0);
        let color = grace().lerp(hot, p.kit.rack.heat.powi(2)) * 0.55;
        for k in 0..3 {
            let a = now * 9.0 + k as f32 * TAU / 3.0;
            let bow = (side * a.cos() + d.cross(side).normalize_or(Vec3::Y) * a.sin()) * 0.18;
            let mid = from + d * 0.5 + bow;
            for (a, b) in [(from, mid), (mid, h.at)] {
                let x = (b - a) * 0.5;
                let y = x.cross(back).normalize_or(Vec3::Y) * 0.030;
                cloud.cards.push(Card { kind: Kind::Beam, at: (a + b) * 0.5, x, y, color, age: 0.3, heat: x.length() / 0.03, seed: k as f32 * 0.3 });
            }
        }
        for k in 0..2 {
            let q = Quat::from_rotation_y(now * 4.0 * (1.0 - 2.0 * k as f32)) * Quat::from_rotation_x(1.1);
            cloud.cards.push(Card { kind: Kind::Ring, at: h.at, x: q * Vec3::X * 0.95, y: q * Vec3::Z * 0.95, color, age: 0.3, heat: 0.0, seed: 0.1 });
        }
    }
}
