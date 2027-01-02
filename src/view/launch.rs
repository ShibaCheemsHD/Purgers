//! La partenza. Scelto dove atterrare (`landing.rs`), tutti si radunano sul sigillo davanti alle porte d'oro: ci si china, le
//! ali si aprono, e si salta. Un giro attorno alla cupola, davanti all'affresco, e fuori dal buco nel soffitto. Dall'altra
//! parte c'è il cielo della zona: da lì li porta la simulazione (`Leap::Fall` in `sim/miracle.rs`), e qui c'è il segno a
//! terra che dice dove si finisce e quando aprire le ali.
use super::burst::Cloud;
use super::flow::{Flow, Stage};
use super::scene::Scene;
use super::skin::{Beam, Plain, veil};
use super::smith::Smith;
use super::{Look, Mats, View, duomo, motion::span};
use crate::sim::depot::{self, DOME, SEAL};
use crate::sim::miracle::{BRINK, Leap};
use crate::sim::voxel::mat;
use crate::sim::{ARENA, Ev, Player, Snd};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Quanto è larga la pianta della zona stesa sul vetro.
pub const WIDE: f32 = 13.2;
/// Quanto si sta chini prima di saltare, quanto dura il volo, e quando si passa dal buco.
const CROUCH: f32 = 0.85;
const FLY: f32 = 3.7;
pub const OUT: f32 = 3.15;
/// Fin dove si sale: il buco sta a 49 metri.
const TOP: f32 = 60.0;
/// Ogni quanto battono le ali.
pub const BEAT: f32 = 0.46;

#[derive(Component)]
pub enum Part {
    /// Il cerchio e la colonna sulla miniatura, dove si atterrerà.
    Ring,
    Column,
    /// La luce sul sigillo, quando si può partire, e l'aureola sul posto di chi è arrivato.
    Shaft,
    Seat(usize),
    /// La luce che accompagna chi vola: sotto la volta è buio.
    Lamp,
}
/// Ciò che vive anche in zona: dove si cade, e il cerchio che si stringe finché è ora di aprire le ali.
#[derive(Component)]
pub enum Kept {
    Mark,
    Close,
}

/// Dal pavimento della cupola alla zona, e ritorno.
pub fn ashore(p: Vec3) -> Vec2 {
    (vec2(p.x - DOME.0.x, p.z - DOME.0.z) * ARENA / WIDE).clamp(Vec2::splat(-ARENA + 14.0), Vec2::splat(ARENA - 14.0))
}
pub fn inked(p: Vec2) -> Vec3 {
    DOME.0 + vec3(p.x, 0.0, p.y) * WIDE / ARENA
}
fn hoop(s: &mut Smith, c: Vec3, r: f32, w: f32, up: f32, m: u8) {
    s.turn(c, &[vec2(r - w, 0.0), vec2(r + w, 0.0), vec2(r + w, up), vec2(r - w, up), vec2(r - w, 0.0)], (0.0, TAU), 64, true, 0.0, m);
}
fn ring(r: f32, w: f32) -> Mesh {
    let mut s = Smith::default();
    hoop(&mut s, Vec3::ZERO, r, w, 0.05, mat::HALO);
    for k in 0..4 {
        let d = Quat::from_rotation_y(k as f32 * FRAC_PI_2) * Vec3::Z;
        s.rod(d * (r + w) + Vec3::Y * 0.025, d * (r * 1.45) + Vec3::Y * 0.025, w * 0.7, 6, mat::HALO);
    }
    s.done()
}
/// Il sigillo nel pavimento: un sole d'oro su marmo verde, con quattro posti.
fn seal() -> Mesh {
    let mut s = Smith::default();
    let c = SEAL.0;
    let r = SEAL.1;
    s.turn(c, &[vec2(r, 0.0), vec2(r, 0.025), vec2(0.0, 0.025)], (0.0, TAU), 64, false, 0.0, mat::VERDE);
    hoop(&mut s, c, r, 0.10, 0.055, mat::GILT);
    hoop(&mut s, c, r - 0.32, 0.03, 0.045, mat::GILT);
    hoop(&mut s, c, 0.46, 0.05, 0.050, mat::GILT);
    for k in 0..32 {
        let d = Quat::from_rotation_y(k as f32 / 32.0 * TAU) * Vec3::Z;
        let long = if k % 8 == 0 { continue } else if k % 2 == 0 { 2.25 } else { 1.65 };
        s.bx_from(c + d * 0.60 + Vec3::Y * 0.028, c + d * long + Vec3::Y * 0.028, vec2(0.022, 0.022), mat::GILT);
    }
    for k in 0..4 {
        s.turn(depot::seat(k), &[vec2(0.52, 0.0), vec2(0.52, 0.040), vec2(0.0, 0.040)], (0.0, TAU), 40, false, 0.0, mat::MARBLE);
        hoop(&mut s, depot::seat(k), 0.52, 0.045, 0.060, mat::GILT);
    }
    s.done()
}

pub fn build(cmd: &mut Commands, meshes: &mut Assets<Mesh>, beams: &mut Assets<Beam>, plain: &mut Assets<Plain>, mats: &Mats) {
    let skin = MeshMaterial3d(mats.0.clone());
    cmd.spawn((Scene, Part::Ring, Mesh3d(meshes.add(ring(0.55, 0.035))), skin.clone(), NotShadowCaster, Visibility::Hidden, Transform::default()));
    let tube = meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(24).without_caps());
    let gold = |k: f32| Beam { color: vec4(1.0, 0.62, 0.20, 0.0) * k };
    cmd.spawn((Scene, Part::Column, Mesh3d(tube.clone()), MeshMaterial3d(beams.add(gold(0.45))), NotShadowCaster, Visibility::Hidden, Transform::default()));
    let shaft = Transform::from_translation(SEAL.0 + Vec3::Y * 11.0).with_scale(vec3(SEAL.1 * 0.94, 22.0, SEAL.1 * 0.94));
    cmd.spawn((Scene, Part::Shaft, Mesh3d(tube), MeshMaterial3d(beams.add(gold(0.22))), NotShadowCaster, Visibility::Hidden, shaft));
    cmd.spawn((Scene, Mesh3d(meshes.add(seal())), skin.clone(), Transform::default()));
    let lamp = {
        let mut s = Smith::default();
        hoop(&mut s, Vec3::ZERO, 0.52, 0.03, 0.03, mat::HALO);
        meshes.add(s.done())
    };
    for k in 0..4 {
        cmd.spawn((Scene, Part::Seat(k), Mesh3d(lamp.clone()), skin.clone(), NotShadowCaster, Visibility::Hidden, Transform::from_translation(depot::seat(k) + Vec3::Y * 0.07)));
    }
    let light = PointLight { color: Color::linear_rgb(1.0, 0.80, 0.52), intensity: 0.0, range: 16.0, radius: 0.3, ..default() };
    cmd.spawn((Scene, Part::Lamp, light, super::lit(), Transform::default()));
    // il buco nel soffitto: sopra c'è il cielo del mattino
    let sky = plain.add(veil(StandardMaterial { unlit: true, base_color: Color::linear_rgb(5.0, 4.4, 3.4), cull_mode: None, ..default() }));
    let hole = Transform::from_translation(DOME.0 + Vec3::Y * (duomo::SPRING + duomo::rise() + 7.0)).with_rotation(Quat::from_rotation_x(FRAC_PI_2));
    cmd.spawn((Scene, Mesh3d(meshes.add(Circle::new(12.0))), MeshMaterial3d(sky), NotShadowCaster, hole));
}

/// Il sigillo: la luce c'è quando si può partire, e ogni posto si accende quando qualcuno ci sta sopra.
pub fn gather(time: Res<Time>, flow: Res<Flow>, view: Res<View>, mut parts: Query<(&Part, &mut Transform, &mut Visibility)>, mut lamps: Query<&mut PointLight, With<Part>>, look: Res<Look>, mut cloud: ResMut<Cloud>, mut puff: Local<f32>) {
    let set = flow.stage == Stage::Depot && flow.crash.is_some() && flow.ready() || flow.leaving();
    let (here, now) = (view.sim.gathered().0, time.elapsed_secs());
    for (part, mut at, mut seen) in &mut parts {
        let on = match part {
            Part::Shaft => set && flow.dive <= 0.0,
            Part::Seat(k) => {
                at.translation.y = 0.07 + 0.05 * (1.0 + (now * 2.6 + *k as f32).sin());
                *k < here && flow.dive <= 0.0
            }
            Part::Lamp => {
                // fra lui e chi guarda, un po' sopra
                let p = view.sim.players[0].pos + Vec3::Y * 1.2;
                at.translation = p + (look.cam.translation - p).clamp_length_max(2.6) + Vec3::Y * 1.2;
                flow.leaving() && flow.dive > 0.0
            }
            _ => continue,
        };
        seen.set_if_neq(if on { Visibility::Visible } else { Visibility::Hidden });
    }
    let want = if flow.leaving() { 900_000.0 * span(flow.dive, 0.0, 0.5) } else { 0.0 };
    for mut l in &mut lamps {
        if l.intensity != want {
            l.intensity = want;
        }
    }
    *puff += time.delta_secs();
    if set && flow.dive <= 0.0 && *puff > 0.12 && matches!(flow.stage, Stage::Depot | Stage::Drop) {
        *puff = 0.0;
        let a = cloud.r() * TAU;
        let at = SEAL.0 + vec3(a.cos(), 0.0, a.sin()) * SEAL.1 * cloud.r().sqrt();
        cloud.sparks(at + Vec3::Y * 0.1, Vec3::Y, 1, 2.4, 0.3, vec4(5.0, 3.3, 1.2, 1.0));
    }
}

/// Dov'è l'angelo `i` dopo `t` secondi di volo, partito da `from`.
fn path(i: usize, from: Vec3, t: f32) -> Vec3 {
    let t = (t - 0.16 * i as f32).max(0.0);
    let u = t / FLY;
    // chi parte secondo gira dall'altra parte: si incrociano in alto
    let way = if i % 2 == 0 { 1.0 } else { -1.0 };
    let a = PI + way * 0.88 * TAU * span(u, 0.05, 0.92);
    let r = (DOME.0.z - SEAL.0.z) * (1.0 - span(u, 0.45, 0.85));
    let round = DOME.0 + vec3(a.sin() * r, TOP * u.powf(1.22), a.cos() * r);
    round + (from - SEAL.0) * (1.0 - span(u, 0.0, 0.35))
}
/// Da dove si guarda la partenza: da sotto mentre si china e salta, poi dietro di lui per tutto il giro.
pub fn shot(flow: &Flow) -> Transform {
    let (from, t) = (flow.from, flow.dive);
    let me = |t: f32| path(0, from, t) + Vec3::Y * 1.15;
    // più in là ci sono i monti della mappa
    let low = from + vec3(2.1, 0.55, 2.6);
    let low = Transform::from_translation(low).looking_at(me(t * 0.92) + Vec3::Y * 0.15, Vec3::Y);
    let k = span(t, 0.35, 1.05);
    if k <= 0.0 {
        return low;
    }
    // un passo verso l'asse della cupola: lui passa davanti all'affresco
    // sempre alla stessa distanza, qualunque sia la corsa
    let fast = me(t).distance(me(t - 0.1)) / 0.1;
    let at = me(t - 4.6 / fast.max(12.0));
    let axis = (DOME.0 - at).with_y(0.0);
    let eye = at + axis.normalize_or_zero() * (axis.length() * 0.16).min(1.4) - Vec3::Y * 0.5;
    let d = (me(t + 0.10) - eye).normalize_or(Vec3::Y);
    // verso il buco si guarda quasi a piombo: l'alto dello schermo resta dalla parte da cui si arriva
    let into = axis.normalize_or(Vec3::Z);
    let up = Vec3::Y + into * (0.28 - 1.0 * span(d.y, 0.72, 0.97));
    let far = Transform::from_translation(eye).looking_to(d, up);
    Transform::from_translation(low.translation.lerp(far.translation, k)).with_rotation(low.rotation.slerp(far.rotation, k))
}

/// La partenza, per tutti quelli che stanno sul sigillo.
pub fn leave(time: Res<Time>, mut flow: ResMut<Flow>, mut view: ResMut<View>, mut cloud: ResMut<Cloud>, mut look: ResMut<Look>, mut froms: Local<Vec<Vec3>>, mut t: Local<f32>) {
    let dt = time.delta_secs().min(0.05);
    if !flow.leaving() {
        *t = 0.0;
        if flow.dive != 0.0 {
            flow.dive = 0.0;
        }
        return;
    }
    let view = &mut *view;
    let was = flow.dive;
    if *t == 0.0 {
        *froms = view.sim.players.iter().map(|p| p.pos).collect();
        flow.from = froms[0];
        view.pending.push(Ev::Wing(froms[0]));
        view.pending.push(Ev::Sound(Snd::Bell, froms[0], 0.8));
    }
    *t += dt;
    // giù la testa, e si aspetta che la zona sia pronta
    if was > 0.0 || *t > CROUCH && flow.baked.as_ref().is_some_and(|b| b.fed) {
        flow.dive += dt;
    }
    let s = flow.dive;
    let past = |k: f32| was < k && s >= k;
    for (i, p) in view.sim.players.iter_mut().enumerate() {
        let from = froms.get(i).copied().unwrap_or(p.pos);
        if s <= 0.16 * i as f32 {
            // il respiro prima del salto: si abbassa ancora un poco, e le ali restano alte
            p.pos = from;
            p.leap = Some(Leap::Perch { from, t: 0.12 });
        } else {
            let (a, b) = (path(i, from, s - 0.02), path(i, from, s + 0.02));
            p.pos = path(i, from, s);
            p.leap = Some(Leap::Soar { at: p.pos, vel: (b - a) / 0.04, t: s - 0.16 * i as f32, beat: true });
        }
        (p.prev, p.vel, p.air, p.grounded) = (p.pos, Vec3::ZERO, 1.0, s <= 0.0);
    }
    // ci si volta verso la cupola, poi dove si va
    let to = match view.sim.players[0].leap {
        Some(Leap::Soar { vel, .. }) if vel.with_y(0.0).length() > 4.0 => (-vel.x).atan2(-vel.z),
        _ => PI,
    };
    let turn = (to - look.yaw + PI).rem_euclid(TAU) - PI;
    look.yaw += turn * (1.0 - (-9.0 * dt).exp());
    look.pitch += (0.0 - look.pitch) * (1.0 - (-9.0 * dt).exp());
    if s <= 0.0 {
        return;
    }
    let at = view.sim.players[0].pos;
    if was <= 0.0 {
        for k in [Snd::Boom, Snd::Whoosh] {
            view.pending.push(Ev::Sound(k, at, 1.3));
        }
        view.pending.push(Ev::Wing(at));
        look.shake(0.55);
        let c = froms[0].with_y(0.10);
        cloud.ring(c, Vec3::Y, 9.0, 0.60, vec4(3.4, 2.5, 1.1, 1.0));
        cloud.ring(c, Vec3::Y, 5.0, 0.42, vec4(3.4, 3.0, 2.2, 1.0));
        cloud.sparks(c + Vec3::Y * 0.4, Vec3::Y, 70, 11.0, 7.0, vec4(6.0, 4.0, 1.4, 1.0));
        for k in 0..26 {
            let a = k as f32 * TAU / 26.0;
            let d = vec3(a.cos(), 0.10, a.sin());
            let fast = 7.0 + 3.0 * cloud.r();
            cloud.smoke(c + d * 0.8, d * fast, 1.5, 1.2, vec4(1.5, 1.35, 1.1, 0.55));
        }
    }
    // ogni colpo d'ala si sente, e lascia un anello d'aria sotto di lui
    for k in 1..7 {
        if past(k as f32 * BEAT + 0.10) {
            view.pending.push(Ev::Wing(at));
            look.shake(0.10);
            let d = (path(0, flow.from, s) - path(0, flow.from, s - 0.05)).normalize_or(Vec3::Y);
            cloud.ring(at - d * 0.8, d, 1.7, 0.30, vec4(1.5, 1.3, 1.0, 0.35));
        }
    }
    for (i, _) in froms.iter().enumerate().filter(|f| s > 0.16 * f.0 as f32) {
        let (a, b) = (path(i, froms[i], s - 0.05), path(i, froms[i], s));
        let d = (b - a).normalize_or(Vec3::Y);
        cloud.sparks(b + Vec3::Y * 1.0 - d * 0.9, -d, 4, 3.0, 2.0, vec4(6.0, 3.9, 1.3, 1.0));
    }
    look.fov_kick = look.fov_kick.max(0.10 + 0.34 * span(s, 0.3, 2.6));
}

/// Dov'è chi si tuffa adesso, e verso dove va.
pub fn course(p: &Player, alpha: f32) -> Option<(Vec3, Vec3)> {
    let Some(Leap::Fall { vel, .. } | Leap::Soar { vel, .. }) = p.leap else { return None };
    Some((p.prev.lerp(p.pos, alpha), vel.normalize_or(Vec3::NEG_Y)))
}

/// Il segno a terra, e le nuvole che si bucano scendendo.
#[allow(clippy::too_many_arguments)]
pub fn show(
    mut cmd: Commands,
    time: Res<Time>,
    flow: Res<Flow>,
    view: Res<View>,
    look: Res<Look>,
    mats: Res<Mats>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut cloud: ResMut<Cloud>,
    mut kept: Query<(&Kept, &mut Transform, &mut Visibility)>,
    mut begun: Local<bool>,
) {
    if !*begun {
        *begun = true;
        let skin = MeshMaterial3d(mats.0.clone());
        let mark = meshes.add(ring(1.0, 0.07));
        for k in [Kept::Mark, Kept::Close] {
            cmd.spawn((k, Mesh3d(mark.clone()), skin.clone(), super::style::Bare, NotShadowCaster, Visibility::Hidden, Transform::default()));
        }
        return;
    }
    let p = &view.sim.players[0];
    let fall = match p.leap {
        Some(Leap::Fall { at, vel, t, to, off, open }) if flow.stage == Stage::Shift => Some((at, vel, t, to + off, open)),
        _ => None,
    };
    let Some((at, vel, t, to, open)) = fall else {
        kept.iter_mut().for_each(|(_, _, mut v)| _ = v.set_if_neq(Visibility::Hidden));
        return;
    };
    let to = view.sim.soil.on(vec3(to.x, 0.0, to.y));
    let high = at.y - to.y;
    // grande abbastanza da leggersi da ogni altezza
    let wide = 3.2 + look.cam.translation.distance(to) * 0.045;
    let lie = Quat::from_rotation_arc(Vec3::Y, view.sim.soil.normal(to));
    for (k, mut pose, mut seen) in &mut kept {
        let (size, on) = match k {
            Kept::Mark => (1.0, true),
            // tocca l'altro quando è il momento
            Kept::Close => (1.0 + ((high - BRINK) / 55.0).max(0.0), open.is_none() && high > BRINK * 0.4),
        };
        let spin = if matches!(k, Kept::Mark) { 0.8 } else { -0.5 };
        *pose = Transform::from_translation(to + Vec3::Y * (0.6 + wide * 0.05)).with_rotation(lie * Quat::from_rotation_y(time.elapsed_secs() * spin)).with_scale(vec3(wide * size, wide, wide * size));
        seen.set_if_neq(if on { Visibility::Visible } else { Visibility::Hidden });
    }
    let d = vel.normalize_or(Vec3::NEG_Y);
    if t < 1.1 {
        for _ in 0..2 {
            let off = cloud.s() * 9.0;
            cloud.smoke(at + d * 42.0 + off, Vec3::ZERO, 7.0, 1.0, vec4(1.0, 0.98, 0.94, 0.5));
        }
    }
    if open.is_none() {
        // l'aria si accende sulla punta del pugno
        let hot = span(t, 1.0, 3.0);
        for k in 0..3 {
            let a = k as f32 * TAU / 3.0 + t * 9.0;
            let round = Quat::from_rotation_arc(Vec3::Y, d) * vec3(a.cos(), 0.0, a.sin());
            cloud.sparks(at + Vec3::Y * 1.15 + d * 1.5 + round * 0.3, -d + round * 0.35, 1, 16.0, 1.5, vec4(6.0, 3.6, 1.2, 1.0) * (0.3 + 0.7 * hot));
        }
    }
}

/// Alle spalle di chi cade dal cielo, guardando dove si vuole.
pub fn behind(at: Vec3, yaw: f32, pitch: f32) -> Transform {
    let rot = Quat::from_euler(EulerRot::YXZ, yaw, pitch.clamp(-1.50, 0.30), 0.0);
    Transform::from_translation(at + Vec3::Y * 1.15 + rot * vec3(0.0, 1.95, 5.2)).with_rotation(rot)
}

#[test]
fn la_pianta_sul_pavimento_torna() {
    for p in [vec2(40.0, -120.0), vec2(-200.0, 10.0), Vec2::ZERO] {
        assert!(ashore(inked(p)).distance(p) < 0.01);
    }
    assert!(ashore(DOME.0 + Vec3::X * 90.0).x < ARENA - 10.0);
}

#[test]
fn si_vola_attorno_alla_cupola_e_fuori_dal_buco() {
    for i in 0..4 {
        let from = depot::seat(i);
        let late = 0.16 * i as f32;
        assert!(path(i, from, 0.0).distance(from) < 0.01);
        let mut was = from;
        for k in 1..=370 {
            let t = k as f32 * 0.01 + late;
            let p = path(i, from, t);
            let side = (p - DOME.0).with_y(0.0).length();
            assert!(p.distance(was) < 0.9, "scatta a {t}: {}", p.distance(was) / 0.01);
            assert!(side < duomo::room(p.y + 2.2) - 1.0, "contro la cupola a {t}: {side:.1} su {:.1}, alto {:.1}", duomo::room(p.y + 2.2), p.y);
            was = p;
        }
    }
    let p = path(0, depot::seat(0), OUT);
    assert!(p.y > duomo::SPRING + duomo::rise(), "a {OUT} s non è ancora fuori: {p}");
}
