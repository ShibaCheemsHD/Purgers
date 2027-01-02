//! Cosa si vede delle classi dell'aureola. L'Onda si legge prima dalla terra che si alza (`heave` in skin.wesl, che da qui
//! riceve dove e quanto), poi dai corpi che volano, e solo per ultimo dalla lama d'oro. Il Cappio è una corda vera, distesa
//! sul terreno, che scava un solco mentre si stringe.
use super::*;
use crate::sim::aureole::{Crest, KNEE, Knot, LOAD, Omen, SLICES, Wave};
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
/// Quanto è alta la cresta adesso: nasce in un passo, e muore piano in fondo.
fn swollen(w: &Wave) -> f32 {
    let u = (w.r / w.crest.swell().far).min(1.0);
    // parte bassa: addosso a chi la lancia coprirebbe tutta la vista
    (w.r / 4.5).min(1.0).powf(1.3) * (1.0 - u.powi(3))
}

/// Dove la terra è alzata in questo fotogramma: lo legge `dent.rs`.
pub fn heaves(view: &View) -> Vec<Heave> {
    let yard = &view.sim.yard;
    let mut all: Vec<Heave> = yard.waves.iter().map(|w| {
        let s = w.crest.swell();
        let stop = std::array::from_fn(|k| {
            let d = Vec2::from_angle(k as f32 / SLICES as f32 * TAU);
            w.slice(w.at + vec3(d.x, 0.0, d.y)).map_or(0.0, |n| w.stop[n])
        });
        Heave { at: w.at, r: w.r + s.thick * 0.12, high: s.high * swollen(w), thick: s.thick, way: 1.0, stop }
    }).collect();
    all.extend(yard.nooses.iter().filter(|n| n.knot == Knot::Draw).map(|n| Heave {
        at: n.at,
        r: n.wide,
        high: 0.34 * (n.t / 0.15).min(1.0) * ((n.wide - 0.6) / 1.5).clamp(0.0, 1.0),
        thick: 1.5,
        way: -1.0,
        stop: [f32::INFINITY; SLICES],
    }));
    all.truncate(WAVES);
    all
}

pub fn sign(spray: &mut Spray, look: &mut Look, view: &View, o: &Omen) {
    let soil = &view.sim.soil;
    let up = Vec3::Y;
    match *o {
        Omen::Load { .. } => look.kick(-0.010, 0.06),
        Omen::Burst { at, dir, crest } => {
            let foot = soil.on(at);
            let (tone, n) = (earth(view, foot), soil.normal(foot));
            look.kick(-0.055, 0.5);
            look.lunge(0.06);
            look.shake_at(at, 0.9);
            spray.light(at + up * 0.7, Color::srgb(1.0, 0.74, 0.34), 900_000.0, 0.22);
            spray.c.shock(at + up * 0.5, 7.0, 0.30, 0.9);
            spray.c.stamp(Kind::Crack, foot, n, 2.6, 24.0, vec4(0.05, 0.035, 0.025, 1.0));
            if crest == Crest::Front {
                for k in 0..3 {
                    spray.c.haze(foot + dir * (1.6 + 1.4 * k as f32), 1.0, tone);
                }
            } else {
                spray.c.surge(foot, 6.0, 0.55, 0.9, tone.with_w(0.55));
            }
        }
        Omen::Reap { at, dir } => {
            let red = rgb(GORE, 1.0);
            spray.c.blood(at - up * 0.25, (dir + up * 0.5).normalize(), 12, 5.5, red);
            spray.c.sparks(at - up * 0.3, dir, 7, 9.0, 3.0, gold());
            for _ in 0..2 {
                let (v, size) = (dir * 5.0 + spray.s() * 2.5 + up * 3.0, 0.05 + 0.05 * spray.r());
                spray.bit(soil.on(at) + up * 0.2, mat::PLOW, v, size, 1.2);
            }
            look.shake_at(at, 0.10);
        }
        Omen::Break { at, dir } => {
            let v = (up - dir * 0.5) * 3.0;
            let v = v + spray.c.any();
            spray.c.smoke(at, v, 0.9, 1.0, earth(view, at));
            spray.c.sparks(at, -dir, 5, 7.0, 4.0, gold());
            look.shake_at(at, 0.10);
        }
        Omen::Toss { from, .. } => {
            spray.c.sparks(from, up, 8, 3.0, 3.0, gold());
            look.kick(0.022, 0.15);
        }
        Omen::Land { at } => {
            spray.skirt(at, 14, 4.0, 0.5, earth(view, at));
            spray.c.sparks(at, up, 22, 4.0, 6.0, gold());
            spray.light(at + up, Color::srgb(1.0, 0.74, 0.34), 350_000.0, 0.18);
        }
        Omen::Draw { at, .. } => {
            look.kick(-0.030, 0.25);
            spray.c.glow(at + up * 0.6, 0.8, 0.12, gold() * 0.5);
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

/// Il lembo di terra fitto che l'onda alza: uno per onda, finché dura. Il numero dice di quale.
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
    for w in &yard.waves {
        let s = w.crest.swell();
        let (at, far, dir) = (w.at, s.far + 0.8, w.dir);
        lay(key(at, w.crest as u32), &|| {
            mesh::carpet(&view.sim.soil, at, far, |p| {
                let l = p.length();
                l < far && (s.open >= 3.0 || l < 2.0 || (p / l).dot(dir.xz()) > (s.open + 0.12).cos())
            })
        });
    }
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

    // ---- l'onda
    for w in &sim.yard.waves {
        let s = w.crest.swell();
        let high = swollen(w);
        let open = s.open.min(std::f32::consts::PI);
        let long = w.r * 2.0 * open / SLICES as f32 * 1.06;
        let thick = match w.crest { Crest::Blade => 1.15, Crest::Carpet => 0.72, Crest::Front => 1.0 } * high.sqrt();
        let pace = s.pace.1 + (s.pace.0 - s.pace.1) * w.force();
        for k in 0..SLICES {
            if w.stop[k] < w.r {
                continue;
            }
            let d = w.way(k);
            // la lama corre appena davanti alla cresta: la terra le si alza dietro
            let p = foot(w.at + d * (w.r + s.thick * 0.16)) + up * (KNEE + s.high * swollen(w) * 0.45);
            flock.list.push((Model::Scythe, piece(p, d, long, thick)));
        }
        if !beat {
            continue;
        }
        let round = w.r * 2.0 * open;
        let some = |c: &mut Cloud, per: f32| (round * per + c.r()) as usize;
        let pick = |c: &mut Cloud| {
            let k = (c.r() * SLICES as f32) as usize % SLICES;
            let d = Quat::from_rotation_y((c.r() - 0.5) * 2.0 * open / SLICES as f32) * w.way(k);
            (w.stop[k] >= w.r).then_some(d)
        };
        // zolle e sassi, strappati dalla cresta: la Lama ne alza poche
        let rich = if w.crest == Crest::Blade { 0.07 } else { 0.28 };
        for _ in 0..some(&mut cloud, rich * high).min(22) {
            let Some(d) = pick(&mut cloud) else { continue };
            let p = foot(w.at + d * (w.r - s.thick * 0.2 * cloud.r()));
            let grassy = matches!(soil.skin(p), 0 | mat::GRASS);
            let kind = (cloud.r() * 2.99) as u8;
            let model = Model::Clod(kind, grassy);
            let size = (0.10 + 0.30 * cloud.r().powi(2)) * (0.55 + 0.45 * s.high);
            let vel = d * pace * (0.25 + 0.35 * cloud.r()) + up * (2.5 + 4.5 * cloud.r()) * (0.5 + 0.5 * s.high) + cloud.s() * 0.8;
            let (spin, turn) = (cloud.s() * 9.0, Quat::from_rotation_y(cloud.r() * TAU));
            let life = 2.2 + 2.0 * cloud.r();
            if clods.len() < 260 {
                clods.push(Clod { at: p + up * s.high * high * 0.7, vel, turn, spin, size, age: 0.0, life, model });
            }
        }
        // la polvere resta dietro, bassa; davanti l'aria deve restare pulita, o non si vede cosa prende
        for _ in 0..some(&mut cloud, if w.crest == Crest::Blade { 0.14 } else { 0.24 }).min(18) {
            let Some(d) = pick(&mut cloud) else { continue };
            let p = foot(w.at + d * (w.r - s.thick * (0.3 + 0.6 * cloud.r())));
            let v = d * pace * 0.35 + up * (0.8 + 1.6 * cloud.r()) + cloud.s() * 0.5;
            let (size, life) = (0.35 + 0.55 * cloud.r(), 0.7 + 0.9 * cloud.r());
            let tone = earth(&view, p);
            cloud.smoke(p + up * 0.2, v, size, life, tone.with_w(0.6));
        }
        for _ in 0..some(&mut cloud, 0.10).min(6) {
            let Some(d) = pick(&mut cloud) else { continue };
            let p = foot(w.at + d * (w.r + 0.3)) + up * KNEE;
            cloud.sparks(p, d, 1, pace * 0.7, 2.0, gold());
        }
    }

    // ---- la carica: polvere e fili d'erba corrono verso la vita di chi la tiene
    for p in &sim.players {
        let Some(t) = p.kit.ring.load.filter(|_| beat) else { continue };
        let me = p.prev.lerp(p.pos, view.alpha);
        let on = (t / LOAD).min(1.0);
        for n in 0..3 + (5.0 * on) as usize {
            let a = cloud.r() * TAU;
            let d = vec3(a.cos(), 0.0, a.sin());
            let far = 1.6 + 2.6 * cloud.r();
            let from = foot(me + d * far) + up * 0.12;
            let to = me + up * 0.95;
            let life = 0.20 + 0.14 * cloud.r();
            let v = (to - from) / life * 0.85 + d.cross(up) * 3.0;
            if n % 3 == 0 {
                let m = Cloud::plain(Kind::Spark, from, v, (0.011, 0.005), life, gold() * (0.3 + 0.7 * on));
                cloud.add(Mote { lay: Lay::Along(0.045), ..m });
            } else {
                let tone = earth(&view, from);
                let m = Cloud::plain(Kind::Smoke, from, v, (0.34, 0.10), life, tone.with_w(0.5));
                cloud.add(m);
            }
        }
    }

    // ---- il cappio
    for n in &sim.yard.nooses {
        // in volo è un cerchio piccolo che gira; a terra segue il terreno; stretto, fascia il mucchio più in alto
        let flying = n.knot == Knot::Fly;
        let tied = match n.knot { Knot::Tie => 1.0, Knot::Draw => (n.t / crate::sim::aureole::DRAW).powi(2), _ => 0.0 };
        let lift = 0.35 + 0.55 * tied + 0.10 * (now * 9.0).sin() * (1.0 - tied);
        let thick = if flying { 0.5 } else { 0.75 + 0.5 * tied };
        const COILS: usize = 48;
        let long = n.wide * TAU / COILS as f32 * 1.10;
        // stretto, sono tre giri di corda
        for loops in 0..if tied > 0.55 { 3 } else { 1 } {
            let off = (loops as f32 - 1.0) * 0.30 * if tied > 0.55 { 1.0 } else { 0.0 };
            for k in 0..COILS {
                let a = k as f32 / COILS as f32 * TAU + now * if flying { 14.0 } else { 1.2 * (1.0 - tied) };
                let d = vec3(a.cos(), 0.0, a.sin());
                let r = n.wide * (1.0 + 0.05 * off);
                let p = n.at + d * r;
                let y = if flying { n.at.y } else { foot(p + up * 0.5).y * (1.0 - tied) + n.at.y * tied + lift + off };
                flock.list.push((Model::Cord, piece(p.with_y(y), d, long, thick)));
            }
        }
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
    // il capo della corda: dalle mani al cerchio, finché non lo si strappa
    for p in sim.players.iter().take(1).filter(|p| p.kit.ring.away) {
        let Some(n) = sim.yard.nooses.iter().find(|n| n.who == 0) else { continue };
        let from = if look.first { look.palms[0].0 } else { p.pos + up * 1.1 };
        let d = (from - n.at).with_y(0.0).normalize_or(Vec3::X);
        let to = n.at + d * n.wide + up * 0.6;
        // lenta quando è aperto, tesa quando si tira
        let sag = if matches!(n.knot, Knot::Draw | Knot::Tie) { 0.02 } else { 0.10 } * from.distance(to);
        let all: Vec<Vec3> = (0..=12).map(|k| k as f32 / 12.0).map(|u| from.lerp(to, u) - up * sag * 4.0 * u * (1.0 - u)).collect();
        for w in all.windows(2) {
            let x = w[1] - w[0];
            let t = Transform::from_translation((w[0] + w[1]) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Z, x.normalize_or(Vec3::Z)));
            flock.list.push((Model::Cord, t.with_scale(vec3(0.20, 0.20, x.length() * 1.04))));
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
