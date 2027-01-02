//! Cosa si vede delle classi dell'aureola. L'Onda è un mare di luce (`tide.rs`): da qui vengono l'aureola che si accende, lo
//! scoppio e chi viene preso. Il Cappio è l'aureola stessa, lanciata come un disco: si apre
//! sopra di loro, cade a terra e scava un solco mentre si stringe.
use super::*;
use crate::sim::aureole::{Knot, LOAD, Omen, SLICES};
use crate::view::dent::{Heave, WAVES};
use crate::view::flock::{Flock, Model};
use bevy::camera::visibility::NoFrustumCulling;

fn gold() -> Vec4 {
    vec4(6.0, 3.6, 1.1, 1.0)
}
/// La terra di quel posto, in polvere.
fn earth(view: &View, p: Vec3) -> Vec4 {
    match view.sim.soil.skin(p) {
        0 | mat::GRASS | mat::TRACK | mat::PLOW | mat::LITTER | mat::WHEAT | mat::STALK => vec4(0.235, 0.165, 0.105, 0.85),
        _ => powder(view.sim.soil.crumb(p)),
    }
}
/// Dove la terra è alzata in questo fotogramma: lo legge `dent.rs`.
pub fn heaves(view: &View) -> Vec<Heave> {
    let yard = &view.sim.yard;
    let mut all: Vec<Heave> = yard.nooses.iter().filter(|n| n.knot == Knot::Draw).map(|n| Heave {
        at: n.at,
        r: n.wide,
        high: 0.34 * (n.t / 0.15).min(1.0) * ((n.wide - 0.6) / 1.5).clamp(0.0, 1.0),
        thick: 1.5,
        way: -1.0,
        stop: [f32::INFINITY; SLICES],
    }).collect();
    all.truncate(WAVES);
    all
}

pub fn sign(spray: &mut Spray, look: &mut Look, view: &View, o: &Omen) {
    let soil = &view.sim.soil;
    let up = Vec3::Y;
    match *o {
        Omen::Load { .. } => {}
        Omen::Burst { at } => {
            let foot = soil.on(at);
            let heart = look.crown;
            look.kick(-0.02, 0.9);
            look.shake_at(at, 1.0);
            // l'aureola scoppia: una stella con i raggi, un anello che si apre, e la luce cade a terra e diventa mare
            spray.light(at + up * 2.4, Color::srgb(1.0, 0.80, 0.42), 2_600_000.0, 0.85);
            spray.c.flare(heart, 1.7, 0.20, gold() * 1.3);
            spray.c.ring(heart, up, 7.0, 0.32, gold());
            spray.c.ring(foot + up * 0.3, soil.normal(foot), 11.0, 0.42, gold() * 0.8);
            spray.c.shock(heart, 9.0, 0.34, 0.9);
            spray.c.sparks(heart, up * 0.3, 70, 9.0, 16.0, gold());
            spray.c.embers(foot + up, 5.0, 60, 3.0, gold());
        }
        Omen::Reap { at, dir } => {
            let red = rgb(GORE, 1.0);
            spray.c.blood(at - up * 0.25, (dir + up * 0.5).normalize(), 10, 6.0, red);
            spray.c.sparks(at, (dir + up * 0.4).normalize(), 12, 12.0, 4.0, gold());
            spray.c.glow(at, 0.9, 0.12, gold() * 0.5);
            look.shake_at(at, 0.06);
        }
        Omen::Break { at, dir } => {
            let v = (up - dir * 0.5) * 3.0;
            let v = v + spray.c.any();
            spray.c.smoke(at, v, 0.9, 1.0, earth(view, at));
            spray.c.sparks(at, -dir, 5, 7.0, 4.0, gold());
            look.shake_at(at, 0.10);
        }
        Omen::Toss { from, .. } => {
            spray.c.sparks(from, up, 14, 4.0, 5.0, gold());
            spray.c.flare(from, 0.5, 0.10, gold() * 0.5);
            look.kick(0.022, 0.15);
        }
        Omen::Hang { at } => {
            spray.c.ring(at, up, 4.0, 0.30, gold() * 0.8);
            spray.c.sparks(at, up, 30, 7.0, 8.0, gold());
            spray.light(at, Color::srgb(1.0, 0.78, 0.38), 900_000.0, 0.55);
        }
        Omen::Land { at, wide } => {
            // tutto il giro batte a terra insieme
            for k in 0..44 {
                let d = Quat::from_rotation_y(k as f32 / 44.0 * TAU) * Vec3::X;
                let p = soil.on(at + d * wide + up);
                let (v, size) = ((d * if k % 2 == 0 { 2.6 } else { -1.6 }) + up * (1.2 + 1.4 * spray.r()), 0.55 + 0.35 * spray.r());
                spray.c.smoke(p + up * 0.2, v, size, 0.9, earth(view, p));
                spray.c.sparks(p + up * 0.2, up, 2, 3.0, 6.0, gold());
            }
            spray.c.ring(at + up * 0.3, soil.normal(at), wide * 1.15, 0.24, gold() * 0.5);
            spray.light(at + up * 2.0, Color::srgb(1.0, 0.74, 0.34), 1_200_000.0, 0.22);
            look.shake_at(at, 0.55);
        }
        Omen::Shut { at, n } => {
            let big = 0.6 + 0.05 * n.min(20) as f32;
            spray.c.fallout(at, 1.1 * big, earth(view, at));
            spray.c.sparks(at + up * 0.8, up, 30, 6.0, 8.0, gold());
            spray.light(at + up, Color::srgb(1.0, 0.74, 0.34), 600_000.0, 0.16);
            look.kick(0.030, 0.3);
            look.shake_at(at, 0.5 * big);
        }
        Omen::Wring { at, wide, n } => {
            let red = rgb(GORE, 1.0);
            let mid = at + up * wide * 0.8;
            for k in 0..(4 * n).min(60) {
                let a = k as f32 * 2.399_963;
                let d = vec3(a.cos(), 0.15 + 0.5 * spray.r(), a.sin());
                spray.c.blood(mid + d * wide * 0.6, d.normalize(), 3, 7.0, red);
            }
            if n > 0 {
                spray.c.shock(mid, 3.0 + 0.3 * n.min(20) as f32, 0.28, 0.8);
                spray.c.flare(mid, 0.8 + 0.08 * n.min(20) as f32, 0.10, gold() * 0.6);
                spray.c.stamp(Kind::Splat, soil.on(at), soil.normal(at), wide * 1.5, 24.0, red);
            }
            spray.c.sparks(mid, up, 40, 7.0, 10.0, gold());
            spray.light(mid, Color::srgb(1.0, 0.70, 0.30), 900_000.0, 0.2);
            look.shake_at(at, 0.35 + 0.05 * n.min(14) as f32);
        }
    }
}

/// Il lembo di terra fitto che il Cappio solca: uno per laccio, finché stringe. Il numero dice di quale.
#[derive(Component)]
pub struct Carpet(u32);
pub fn carpets(mut cmd: Commands, view: Res<View>, mats: Res<Mats>, mut meshes: ResMut<Assets<Mesh>>, all: Query<(Entity, &Carpet)>) {
    let yard = &view.sim.yard;
    let key = |p: Vec3, n: u32| (p.x.to_bits() ^ p.z.to_bits().rotate_left(9)).wrapping_mul(4).wrapping_add(n);
    let mut want: Vec<u32> = vec![];
    let mut lay = |id: u32, mesh: &dyn Fn() -> Option<Mesh>| {
        want.push(id);
        if all.iter().any(|c| c.1.0 == id) {
            return;
        }
        let Some(m) = mesh() else { return };
        let look = (MeshMaterial3d(mats.4.clone()), crate::view::style::Bare, NotShadowCaster, NoFrustumCulling);
        cmd.spawn((Carpet(id), Mesh3d(meshes.add(m)), look, Transform::default()));
    };
    for n in yard.nooses.iter().filter(|n| n.knot == Knot::Draw) {
        let (at, far) = (n.at, n.full + 1.8);
        lay(key(at, 3), &|| mesh::carpet(&view.sim.soil, at, far, |p| p.length() < far));
    }
    for (e, c) in &all {
        if !want.contains(&c.0) {
            cmd.entity(e).despawn();
        }
    }
}

/// Un verso attorno al cerchio, che cambia di continuo.
fn about(now: f32) -> Vec3 {
    Quat::from_rotation_y(now * 37.0) * Vec3::X
}

/// Una zolla strappata: vola, rotola, si ferma, e poco dopo affonda.
pub struct Clod {
    at: Vec3,
    vel: Vec3,
    turn: Quat,
    spin: Vec3,
    size: f32,
    age: f32,
    life: f32,
    model: Model,
}

#[allow(clippy::too_many_arguments)]
pub fn show(view: Res<View>, look: Res<Look>, time: Res<Time>, mut cloud: ResMut<Cloud>, mut flock: ResMut<Flock>, mut clods: Local<Vec<Clod>>, mut epoch: Local<u32>, mut until: Local<f32>) {
    let (sim, soil) = (&view.sim, &view.sim.soil);
    let (now, dt) = (time.elapsed_secs(), time.delta_secs().min(0.05));
    if std::mem::replace(&mut *epoch, view.epoch) != view.epoch {
        clods.clear();
    }
    let up = Vec3::Y;
    // un pezzo di cerchio disteso a terra: `x` in fuori, lungo quanto lo spicchio
    let piece = |at: Vec3, way: Vec3, long: f32, thick: f32| {
        let q = Quat::from_mat3(&Mat3::from_cols(way, up, way.cross(up)));
        Transform { translation: at, rotation: q, scale: vec3(thick, thick, long) }
    };
    let foot = |p: Vec3| soil.on(p);
    *until += dt;
    let beat = *until > 1.0 / 60.0;
    if beat {
        *until = 0.0;
    }

    // ---- l'onda: l'aureola si accende sulla testa. Cresce, poi per un istante si richiude in un punto, e scoppia
    let eye = look.cam.rotation;
    for p in &sim.players {
        let Some(t) = p.kit.ring.load.filter(|_| p.kit.ring.blaze().is_some()) else { continue };
        let u = (t / LOAD).min(1.0);
        let on = u * u * (3.0 - 2.0 * u);
        let shut = ((u - 0.86) / 0.14).clamp(0.0, 1.0);
        let heart = look.crown;
        let (x, y) = (eye * Vec3::X, eye * Vec3::Y);
        let flick = 1.0 + 0.10 * (now * 61.0).sin();
        let big = (0.35 + 1.25 * on) * (1.0 - 0.75 * shut) * flick;
        let card = |kind, at, x, y, color, heat, seed| crate::view::burst::Card { kind, at, x, y, color, age: 0.25, heat, seed };
        cloud.cards.push(card(Kind::Glow, heart, x * big, y * big, gold() * (0.25 + 0.75 * on), 0.0, 0.3));
        // raggi che girano, sempre più lunghi
        for k in 0..9 {
            let a = k as f32 / 9.0 * TAU + now * (0.5 + 1.2 * on);
            let d = x * a.cos() + y * a.sin();
            let long = (0.4 + (1.3 + 0.7 * (k as f32 * 2.4).sin()) * on) * (1.0 - shut) * flick;
            let w = eye * Vec3::Z;
            let thin = 0.035 + 0.05 * on;
            cloud.cards.push(card(Kind::Beam, heart + d * (0.28 + long * 0.5), d * long * 0.5, d.cross(w) * thin, gold() * 0.6 * on, long / thin * 0.5, k as f32 * 0.1));
        }
        if !beat {
            continue;
        }
        // tutta la luce attorno le corre incontro
        for _ in 0..1 + (6.0 * on) as usize {
            let d = (cloud.any() + up * 0.25).normalize_or(up);
            let far = 2.0 + 3.0 * cloud.r();
            let life = 0.22 + 0.16 * cloud.r();
            let m = Cloud::plain(Kind::Spark, heart + d * far, -d * far / life * 0.92, (0.014, 0.006), life, gold() * (0.3 + 0.7 * on));
            cloud.add(Mote { lay: Lay::Along(0.05), ..m });
        }
    }

    // ---- il cappio: in mano, raccolta a sinistra fuori dalle spalle, poi la frustata in avanti
    for p in sim.players.iter().take(1).filter(|_| !look.first) {
        let Some(u) = p.kit.ring.wind() else { continue };
        let step = |a: f32, b: f32| ((u - a) / (b - a)).clamp(0.0, 1.0).powi(2) * (3.0 - 2.0 * ((u - a) / (b - a)).clamp(0.0, 1.0));
        let (cock, fling) = (step(0.0, 0.55), step(0.76, 1.0));
        let face = Quat::from_rotation_y(look.yaw);
        let arm = Quat::from_rotation_y((0.4 + 1.35 * cock) * (1.0 - fling)) * Vec3::NEG_Z * (0.95 + 0.25 * cock);
        let at = p.prev.lerp(p.pos, view.alpha) + up * (1.30 + 0.20 * fling) + face * arm;
        // inclinata verso chi guarda: se ne vede il cerchio intero, non il taglio
        let lean = face * Quat::from_rotation_x(0.55 * cock * (1.0 - fling));
        let (wide, coils) = (0.5, 20);
        for k in 0..coils {
            let a = k as f32 / coils as f32 * TAU + now * (1.0 + 10.0 * fling);
            let d = vec3(a.cos(), 0.0, a.sin());
            let mut t = piece(d * wide, d, wide * TAU / coils as f32 * 1.05, 0.44);
            (t.translation, t.rotation) = (at + lean * t.translation, lean * t.rotation);
            flock.list.push((Model::Hoop, t));
        }
        if beat {
            cloud.sparks(at + lean * (about(now) * wide), up, 1, 2.0, 2.0, gold());
        }
    }
    for n in &sim.yard.nooses {
        // in aria è un disco che gira; a terra segue il terreno; stretto, fascia il mucchio più in alto
        let air = matches!(n.knot, Knot::Fly | Knot::Open | Knot::Fall);
        let tied = match n.knot { Knot::Tie => 1.0, Knot::Draw => (n.t / crate::sim::aureole::DRAW).powi(2), _ => 0.0 };
        let lift = 0.35 + 0.55 * tied + 0.10 * (now * 9.0).sin() * (1.0 - tied);
        // più è larga più è grossa: da sotto si deve leggere come un tetto
        let thick = if air { (0.34 + 0.20 * n.wide).min(1.25) } else { 1.25 - 0.40 * tied };
        let coils = ((n.wide * 9.0) as usize).clamp(14, 48);
        let long = n.wide * TAU / coils as f32 * 1.03;
        // stretta, si avvolge in tre giri
        let loops = if tied > 0.55 { 3 } else { 1 };
        for l in 0..loops {
            let off = if loops > 1 { (l as f32 - 1.0) * 0.34 } else { 0.0 };
            for k in 0..coils {
                let a = k as f32 / coils as f32 * TAU + now * if air { 11.0 } else { 2.0 * (1.0 - tied) };
                let d = vec3(a.cos(), 0.0, a.sin());
                let p = n.at + d * n.wide * (1.0 + 0.05 * off);
                let y = if air { n.at.y } else { foot(p + up * 0.5).y * (1.0 - tied) + n.at.y * tied + lift + off };
                let mut t = piece(p.with_y(y), d, long, thick);
                if !air && tied < 0.5 {
                    // ogni spicchio segue la pendenza: se no fra uno e l'altro si vede lo scalino
                    let e = d.cross(up) * long * 0.5;
                    let rise = foot(p + e + up * 0.5).y - foot(p - e + up * 0.5).y;
                    t.rotation = Quat::from_axis_angle(d, -(rise / long).atan()) * t.rotation;
                }
                flock.list.push((Model::Hoop, t));
            }
        }
        if beat && air {
            // la scia del disco, poi la luce che cola dal bordo: dice a terra dove cadrà
            let (many, slow) = if n.knot == Knot::Fly { (5, 0.6) } else { (9, 3.0) };
            for _ in 0..many {
                let d = Quat::from_rotation_y(cloud.r() * TAU) * Vec3::X;
                let v = d.cross(up) * 2.5 - up * slow * (0.5 + cloud.r());
                let m = Cloud::plain(Kind::Spark, n.at + d * n.wide, v, (0.030, 0.008), 0.35 + 0.35 * cloud.r(), gold() * 0.8);
                cloud.add(Mote { lay: Lay::Along(0.06), ..m });
            }
        }
        let flying = air;
        if !beat || flying {
            continue;
        }
        let pull = n.knot == Knot::Draw;
        for _ in 0..if pull { 9 } else { 2 } {
            let a = cloud.r() * TAU;
            let d = vec3(a.cos(), 0.0, a.sin());
            let p = foot(n.at + d * n.wide + up * 0.5);
            if pull {
                let v = -d * (5.0 + 3.0 * cloud.r()) + up * (1.0 + 1.5 * cloud.r());
                let size = 0.4 + 0.4 * cloud.r();
                let tone = earth(&view, p);
                cloud.smoke(p + up * 0.15, v, size, 0.8, tone.with_w(0.6));
                if cloud.r() < 0.25 && clods.len() < 260 {
                    let (kind, size) = ((cloud.r() * 2.99) as u8, 0.10 + 0.20 * cloud.r());
                    let grassy = matches!(soil.skin(p), 0 | mat::GRASS);
                    let (spin, turn) = (cloud.s() * 9.0, Quat::from_rotation_y(a));
                    let vel = -d * (3.0 + 3.0 * cloud.r()) + up * (2.0 + 2.5 * cloud.r());
                    clods.push(Clod { at: p + up * 0.2, vel, turn, spin, size, age: 0.0, life: 2.0, model: Model::Clod(kind, grassy) });
                }
            }
            cloud.sparks(p + up * lift, if pull { -d } else { up }, 1, 3.0, 2.0, gold());
        }
        if n.knot == Knot::Tie && cloud.r() < 0.5 {
            let d = cloud.any().with_y(0.2).normalize();
            cloud.blood(n.at + up * (lift + 0.3) + d * n.wide, d, 2, 2.5, rgb(GORE, 1.0));
        }
    }
    // ---- le zolle in aria
    clods.retain_mut(|c| {
        c.age += dt;
        let low = foot(c.at + up * 0.5).y + c.size * 0.12;
        if c.at.y > low || c.vel.y > 0.0 {
            c.vel.y -= 19.0 * dt;
            c.at += c.vel * dt;
            c.turn = Quat::from_scaled_axis(c.spin * dt) * c.turn;
            if c.at.y <= low && c.vel.y < 0.0 {
                c.at.y = low;
                (c.vel, c.spin) = if c.vel.y < -4.0 { (c.vel * vec3(0.35, -0.22, 0.35), c.spin * 0.4) } else { (Vec3::ZERO, Vec3::ZERO) };
            }
        }
        // alla fine la terra se la riprende
        let sunk = ((c.age - c.life) / 0.8).clamp(0.0, 1.0);
        let t = Transform::from_translation(c.at - up * sunk * c.size * 0.6).with_rotation(c.turn).with_scale(Vec3::splat(c.size * (1.0 - 0.4 * sunk)));
        flock.list.push((c.model, t));
        sunk < 1.0
    });
}
