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

/// La luce del buco bianco: fredda, che non sembri un miracolo.
fn dawn() -> Vec4 {
    vec4(4.2, 5.2, 7.0, 1.0)
}

pub fn sign(spray: &mut Spray, look: &mut Look, view: &View, s: &Sign) {
    let up = Vec3::Y;
    match *s {
        Sign::Pour { at, dir } => {
            let from = muzzle(look, &view.sim, 0);
            let from = if from.distance(at) < 3.0 { from } else { at };
            // il getto lo disegna `jet`; qui solo gli schizzi che perde
            for _ in 0..2 {
                let (v, size) = (dir * (12.0 + 11.0 * spray.r()) + spray.s() * 2.4 + up * 0.8, 0.015 + 0.035 * spray.r());
                spray.bit(from + dir * 0.3, mat::PLASTER_C, v, size, 0.8);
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
                spray.bit(at + up * 0.1, mat::PLASTER_C, v, size, 0.9);
            }
        }
        Sign::Set { at } => {
            // fa presa: uno sbuffo secco e un cerchio che si chiude addosso
            spray.c.ring(at, look.cam.rotation * Vec3::Z, 1.1, 0.20, vec4(0.9, 0.9, 0.85, 0.7));
            spray.dust(at, 4, 1.0, 0.5, powder(mat::CONCRETE));
        }
        Sign::Arc { from, to, first } => {
            let from = if first { let m = muzzle(look, &view.sim, 0); if m.distance(from) < 3.0 { m } else { from } } else { from };
            // tre scariche spezzate sulla stessa strada
            let (d, r) = (to - from, if first { 0.20 } else { 0.19 });
            for k in 0..3 {
                let mid = from + d * (0.35 + 0.3 * spray.r()) + spray.s() * d.length() * 0.07;
                // l'ultima resta accesa: si vede tutta la catena insieme, non un salto per volta
                let life = [0.08, 0.18, 0.46][k];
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
        Sign::Dawn { at } => {
            spray.c.glow(at, 4.0, 0.14, dawn() * 0.6);
            for k in 0..2 {
                spray.c.ring(at, look.cam.rotation * Vec3::Z, 2.4 + 2.6 * k as f32, 0.24 + 0.10 * k as f32, dawn());
            }
            let foot = at.with_y(view.sim.soil.at(at));
            if at.y - foot.y < 4.0 {
                spray.skirt(foot, 16, 11.0, 0.8, dust());
            }
            spray.light(at, Color::srgb(0.8, 0.9, 1.0), 6_000_000.0, 0.25);
            look.kick(0.09, 0.8);
        }
        Sign::Spew { at, dir } => {
            spray.c.ring(at, dir, 1.3, 0.16, dawn() * 0.7);
            spray.c.sparks(at, dir, 8, 9.0, 3.0, dawn());
            spray.c.blood(at, dir, 8, 7.0, rgb(GORE, 1.0));
            look.shake_at(at, 0.25);
        }
        Sign::Dusk { at } => {
            spray.c.star(at, 1.6, 0.10, dawn());
            spray.c.ring(at, look.cam.rotation * Vec3::Z, 3.0, 0.20, dawn() * 0.7);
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

/// Il getto della Betoniera: gocce fitte lungo la strada di tutti i grumi usciti di fila.
#[derive(Component)]
pub struct Jet;
/// Quante gocce fra un grumo e l'altro.
const DROPS: u32 = 18;

pub fn jet(mut cmd: Commands, view: Res<View>, look: Res<Look>, mats: Res<Mats>, mut meshes: ResMut<Assets<Mesh>>, mut one: Query<(&mut Mesh3d, &mut Visibility), With<Jet>>) {
    let sim = &view.sim;
    // ogni grumo: dov'è, da quanto vola, e quando è uscito
    let mut runs: Vec<Vec<(Vec3, f32, f32)>> = vec![];
    for l in &sim.yard.lobs {
        let at = l.body.prev.translation.lerp(l.body.pose.translation, view.alpha);
        let old = (sim.tick.saturating_sub(l.born) as f32 + view.alpha) / 60.0;
        let same = runs.last().and_then(|r| r.last()).is_some_and(|p| l.born as f32 - p.2 <= 4.0 && p.0.distance(at) < 3.0);
        if !same {
            runs.push(vec![]);
        }
        runs.last_mut().unwrap().push((at, old, l.born as f32));
    }
    // finché spara, il getto parte dalla bocca
    if let Some(r) = runs.last_mut()
        && sim.tick as f32 - r.last().unwrap().2 <= 4.0
    {
        r.push((muzzle(&look, sim, 0), 0.0, sim.tick as f32 + view.alpha));
    }
    let mut s = crate::view::smith::Smith::default();
    for r in runs.iter().filter(|r| r.len() > 1) {
        let pick = |k: isize| r[k.clamp(0, r.len() as isize - 1) as usize];
        let side = (r[r.len() - 1].0 - r[0].0).cross(Vec3::Y).normalize_or(Vec3::X);
        let up = side.cross(r[r.len() - 1].0 - r[0].0).normalize_or(Vec3::Y);
        // l'anima del getto: piena alla bocca, si assottiglia e si strappa a mezza strada
        let mut line = vec![];
        for k in 0..r.len() as isize - 1 {
            let (a, b, c, d) = (pick(k - 1), pick(k), pick(k + 1), pick(k + 2));
            for j in 0..5 {
                let t = j as f32 / 5.0;
                let (old, own) = (b.1 + (c.1 - b.1) * t, b.2 + (c.2 - b.2) * t);
                let fat = (0.060 + 0.022 * (own * 1.3).sin() + 0.016 * (own * 2.9).sin()) * (1.0 - old / 0.42);
                if fat > 0.008 {
                    let p = ((b.0 * 2.0) + (c.0 - a.0) * t + (a.0 * 2.0 - b.0 * 5.0 + c.0 * 4.0 - d.0) * t * t + (b.0 * 3.0 - a.0 - c.0 * 3.0 + d.0) * t * t * t) * 0.5;
                    line.push((p, fat));
                }
            }
        }
        let end = r[r.len() - 1];
        if end.1 == 0.0 {
            line.push((end.0, 0.05));
        }
        if line.len() > 2 {
            line[0].1 = 0.003;
            s.cord(&line, false, mat::PLASTER_C);
        }
        // non un tubo: tante gocce lunghe che volano fitte, e si aprono a ventaglio man mano che vanno
        for k in 0..r.len() as isize - 1 {
            let (a, b, c, d) = (pick(k - 1), pick(k), pick(k + 1), pick(k + 2));
            for j in 0..DROPS {
                // ogni goccia è sempre la stessa finché vola: il caso viene da quando è uscita
                let own = |q: u32| {
                    let h = (b.2 as u32).wrapping_mul(0x9e37_79b1) ^ (j * 977 + q).wrapping_mul(0x85eb_ca6b);
                    let h = (h ^ h >> 15).wrapping_mul(0xc2b2_ae35);
                    (h ^ h >> 13) as f32 / u32::MAX as f32
                };
                let t = (j as f32 + own(1)) / DROPS as f32;
                let old = b.1 + (c.1 - b.1) * t;
                let p = ((b.0 * 2.0) + (c.0 - a.0) * t + (a.0 * 2.0 - b.0 * 5.0 + c.0 * 4.0 - d.0) * t * t + (b.0 * 3.0 - a.0 - c.0 * 3.0 + d.0) * t * t * t) * 0.5;
                let go = (b.0 - c.0).normalize_or(Vec3::X);
                let (turn, far) = (own(2) * TAU, own(3).sqrt());
                let off = (side * turn.cos() + up * turn.sin()) * far * (0.015 + 0.75 * old);
                // grosse quelle in mezzo, minute quelle che scappano di lato
                let fat = (0.018 + 0.042 * own(4) * own(4)) * (1.25 - 0.6 * far) * (0.75 + 1.1 * old).min(1.35);
                let long = (0.26 + 0.42 * own(5)) * (1.0 - 0.5 * old).max(0.5);
                let (q, tail) = (p + off, go * long + off * 0.25);
                s.cord(&[(q - tail * 0.6, 0.003), (q, fat * 0.65), (q + tail * 0.25, fat), (q + tail * 0.38, fat * 0.7), (q + tail * 0.42, 0.003)], false, mat::PLASTER_C);
            }
        }
    }
    match (s.mesh(), one.single_mut()) {
        (Some(m), Ok((mut h, mut v))) => {
            h.0 = meshes.add(m);
            *v = Visibility::Inherited;
        }
        (Some(m), Err(_)) => {
            cmd.spawn((Jet, Mesh3d(meshes.add(m)), MeshMaterial3d(mats.0.clone()), bevy::camera::visibility::NoFrustumCulling, Transform::IDENTITY));
        }
        (None, Ok((_, mut v))) => *v = Visibility::Hidden,
        _ => {}
    }
}

/// La sfera di un buco nero.
#[derive(Component)]
pub struct Void;

/// Ogni fotogramma: il buio dov'è adesso, l'anello che gli gira attorno, l'aria e la polvere che ci cadono dentro. Quello bianco è
/// lo stesso al contrario: luce in mezzo, e tutto che ne esce.
pub fn voids(mut cmd: Commands, view: Res<View>, look: Res<Look>, time: Res<Time>, mats: Res<Mats>, mut meshes: ResMut<Assets<Mesh>>, mut ball: Local<Option<[Handle<Mesh>; 2]>>, mut cloud: ResMut<Cloud>, mut all: Query<(Entity, &mut Transform, &mut Mesh3d), With<Void>>) {
    let holes = &view.sim.yard.holes;
    let now = time.elapsed_secs();
    let mut left = holes.iter();
    if holes.is_empty() && all.is_empty() {
        return;
    }
    let ball = ball.get_or_insert_with(|| [mat::TAR, mat::PALE].map(|m| meshes.add(crate::view::arsenal::pupil(m)))).clone();
    let back = look.cam.rotation * Vec3::Z;
    for (e, mut t, mut m) in &mut all {
        let Some(h) = left.next() else {
            cmd.entity(e).despawn();
            continue;
        };
        m.set_if_neq(Mesh3d(ball[h.pale as usize].clone()));
        *t = Transform::from_translation(h.at).with_scale(Vec3::splat(h.size().max(0.01)));
    }
    for h in left {
        let m = ball[h.pale as usize].clone();
        cmd.spawn((Void, Mesh3d(m), MeshMaterial3d(mats.0.clone()), NotShadowCaster, Transform::from_translation(h.at).with_scale(Vec3::splat(h.size().max(0.01)))));
    }
    for h in holes {
        let r = h.size();
        let rim = || if h.pale { dawn() } else { rim() };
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
        let dt = time.delta_secs();
        if h.pale {
            // un alone, e l'aria che scappa via a ventaglio
            cloud.glow(h.at, r * 2.6, 0.05, dawn() * 0.16);
            for _ in 0..((120.0 * dt + cloud.r()) as usize).min(9) {
                let d = cloud.any();
                let p = h.at + d * r * 1.1;
                let v = d * (13.0 + 9.0 * cloud.r());
                let dusty = cloud.r() < 0.35;
                let m = if dusty { Cloud::plain(Kind::Smoke, p, v * 0.7, (0.10, 0.45), 0.45, dust()) } else { Cloud::plain(Kind::Spark, p, v, (0.020, 0.006), 0.36, dawn()) };
                cloud.add(Mote { lay: if dusty { Lay::Face } else { Lay::Along(0.07) }, ..m });
            }
            continue;
        }
        // l'aria ci corre dentro a spirale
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
}
