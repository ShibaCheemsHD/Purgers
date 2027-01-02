//! Cosa si vede delle armi nuove: malta, fulmini, strette, il buco nero.
use super::*;
use crate::sim::rack::{LIFE, PULL, SPLAT, Sign, WET};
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
        Sign::Pour { at, dir } => {
            let from = muzzle(look, &view.sim, 0);
            let from = if from.distance(at) < 3.0 { from } else { at };
            let near = if look.first { 0.5 } else { 1.0 };
            let grey = vec4(0.52, 0.50, 0.46, 1.0);
            // un fiotto denso: gocce lunghe, e qualche schizzo
            for _ in 0..3 {
                let v = dir * (17.0 + 6.0 * spray.r()) + spray.s() * 1.1;
                let m = Cloud::plain(Kind::Drop, from + dir * 0.25 * spray.r(), v, (0.075 * near, 0.11), 0.32, grey);
                spray.c.add(Mote { lay: Lay::Along(0.05), ..m });
            }
            if spray.r() < 0.4 {
                let (v, size) = (dir * 5.0 + spray.s() * 2.0, 0.03 + 0.03 * spray.r());
                spray.bit(from + dir * 0.3, mat::CONCRETE, v, size, 0.8);
            }
            look.kick(0.0, 0.10);
        }
        Sign::Splat { at, fresh } => {
            if fresh {
                let n = view.sim.soil.normal(at);
                spray.c.stamp(Kind::Splat, at, n, SPLAT * 1.15, WET, vec4(0.40, 0.39, 0.36, 1.0));
            }
            for _ in 0..if fresh { 5 } else { 3 } {
                let v = (spray.s() + up * 1.1) * (1.6 + 2.4 * spray.r());
                let size = 0.03 + 0.05 * spray.r();
                spray.bit(at + up * 0.1, mat::CONCRETE, v, size, 0.9);
            }
        }
        Sign::Set { at } => {
            // fa presa: uno sbuffo secco e un cerchio che si chiude addosso
            spray.c.ring(at, look.cam.rotation * Vec3::Z, 1.1, 0.20, vec4(0.9, 0.9, 0.85, 0.7));
            spray.dust(at, 4, 1.0, 0.5, powder(mat::CONCRETE));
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
        Sign::Spatter { at, to } => {
            let d = to - at;
            for _ in 0..7 {
                let v = d * (3.5 + 2.0 * spray.r()) + up * (1.0 + spray.r()) + spray.s() * 0.9;
                let m = Cloud::plain(Kind::Drop, at, v, (0.055, 0.03), 0.28, vec4(7.0, 2.4, 0.5, 1.0));
                spray.c.add(Mote { lay: Lay::Along(0.05), ..m });
            }
            spray.c.sparks(to, up, 6, 4.0, 4.0, spark());
        }
        Sign::Quake { at, r } => {
            let n = view.sim.soil.normal(at);
            spray.c.ring(at + n * 0.12, n, r * 1.15, 0.30, vec4(1.3, 1.1, 0.85, 0.9));
            spray.c.stamp(Kind::Crack, at, n, r * 0.42, 5.0, vec4(0.05, 0.05, 0.05, 0.9));
            spray.skirt(at, 18, r * 2.2, 0.7, dust());
            // la terra salta in zolle tutt'attorno
            for k in 0..18 {
                let a = TAU * k as f32 / 18.0 + spray.r() * 0.3;
                let p = at + vec3(a.cos(), 0.0, a.sin()) * r * (0.35 + 0.6 * spray.r());
                let p = view.sim.soil.on(p) + up * 0.05;
                let (v, size) = (up * (2.5 + 2.5 * spray.r()) + spray.s() * 0.6, 0.05 + 0.08 * spray.r());
                spray.bit(p, view.sim.soil.crumb(p), v, size, 1.2);
            }
            look.shake_at(at, 0.55);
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
