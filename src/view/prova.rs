//! Prove automatiche con immagini: `purgers --prova gamba cartella`.
//! Un copione muove lo sguardo e spara; a tempi fissati salva lo schermo.
use super::{Look, View};
use crate::sim::demon::Mode;
use crate::sim::model::P;
use crate::sim::{Input, World as Sim};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Capturing, Screenshot, save_to_disk};
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

#[derive(Resource)]
pub struct Script {
    name: String,
    dir: String,
    frame: u32,
    shots: Vec<u32>,
    end: u32,
}

pub fn from_args() -> Option<Script> {
    let a: Vec<String> = std::env::args().collect();
    let i = a.iter().position(|x| x == "--prova")?;
    let name = a.get(i + 1)?.clone();
    let dir = a.get(i + 2).cloned().unwrap_or(".".into());
    let shots: Vec<u32> = match name.as_str() {
        "vista" => vec![32, 60],
        "gamba" => vec![52, 75, 110, 200, 330],
        "carica" => vec![70, 92, 110, 140, 260],
        "braccio" => vec![50, 62, 80, 110],
        "testa" => vec![70, 100, 160, 320],
        "nucleo" => vec![100, 300, 345, 480],
        "muro" => vec![60, 130, 190, 330],
        "sfonda" => vec![70, 118, 130, 190],
        "stile" => vec![60, 66, 72, 78, 200, 206],
        "cede" => (40..260).step_by(10).collect(),
        // la camera gira piano: due fotogrammi vicini a tre distanze, per misurare lo sfarfallio
        "giro" => vec![60, 61, 62, 63, 90, 91, 92, 93, 120, 121, 122, 123],
        "angelo" => vec![60, 66, 72, 78],
        _ => vec![30],
    };
    let end = shots.last().unwrap() + 8;
    Some(Script { name, dir, frame: 0, shots, end })
}

pub fn plugin(app: &mut App) {
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)))
        .add_systems(Startup, |s: Res<Script>, mut v: ResMut<View>, mut l: ResMut<Look>| {
            l.grabbed = true;
            l.help = s.name == "vista";
            let charge = |v: &mut Sim, from: Vec3, to: Vec3| {
                v.demon.mode = Mode::Fight;
                v.demon.pos = from;
                v.players[0].pos = to;
                v.players[0].prev = to;
            };
            match s.name.as_str() {
                "carica" => charge(&mut v.sim, vec3(-3.0, 0.0, -13.0), vec3(-3.0, 0.0, 9.0)),
                "sfonda" => charge(&mut v.sim, vec3(9.3, 0.0, -9.0), vec3(8.6, 0.0, 8.0)),
                "muro" => charge(&mut v.sim, vec3(-20.0, 0.0, -20.0), vec3(6.5, 0.0, 8.5)),
                _ => {}
            }
            if s.name == "muro" {
                v.sim.demon.mode = Mode::Dummy;
            }
        })
        .add_systems(
            PostStartup,
            |mut cmd: Commands, s: Res<Script>, ui: Query<Entity, (With<Node>, Without<ChildOf>)>| {
                if matches!(s.name.as_str(), "stile" | "giro" | "angelo" | "cede") {
                    ui.iter().for_each(|e| cmd.entity(e).despawn()); // immagini senza scritte
                }
            },
        )
        .add_systems(PreUpdate, drive)
        .add_systems(Last, capture);
}

fn drive(mut s: ResMut<Script>, mut v: ResMut<View>, mut l: ResMut<Look>) {
    s.frame += 1;
    let f = s.frame;
    let part = |sim: &Sim, p: P, o: Vec3| sim.demon.parts[p as usize].as_ref().map(|q| q.body.pose.transform_point(o));
    let chest = part(&v.sim, P::Torso, vec3(0.0, 0.45, 0.0)).unwrap_or(v.sim.demon.waist());
    let (mut target, mut fire, mut slug, mut aim) = (chest, false, false, false);
    match s.name.as_str() {
        "vista" => {
            aim = f > 38;
            slug = aim;
        }
        "gamba" => {
            if let Some(p) = part(&v.sim, P::ShinL, vec3(0.0, -0.22, 0.0)) {
                if v.sim.demon.works(P::ShinL) {
                    target = p;
                    fire = f > 30;
                }
            }
        }
        "carica" => {
            if f == 2 {
                let p = v.sim.players[0].pos;
                v.sim.demon.order_charge(p);
            }
            slug = true;
            if let Some(p) = part(&v.sim, P::ShinR, vec3(0.0, -0.1, 0.0)) {
                if v.sim.demon.works(P::ShinR) {
                    target = p;
                    fire = f > 84;
                }
            }
        }
        "braccio" => {
            slug = true;
            if let Some(p) = part(&v.sim, P::UpArmR, vec3(0.0, -0.35, 0.0)) {
                if v.sim.demon.works(P::ForeR) {
                    target = p;
                    fire = f > 40;
                }
            }
        }
        "cede" => {
            // raffica sulla spalla finché penzola, poi nessuno spara più
            let d = &v.sim.demon;
            let (c, r) = (d.pos + Vec3::Y * 1.45, Quat::from_rotation_y(d.yaw));
            l.fixed = Some((Transform::from_translation(c + r * vec3(1.6, 0.5, -4.4)).looking_at(c, Vec3::Y), 0.7));
            if let Some(p) = part(&v.sim, P::UpArmR, vec3(0.0, -0.35, 0.0)) {
                target = p;
                fire = f > 30 && !v.sim.demon.hanging(P::UpArmR);
            }
        }
        "testa" => {
            aim = f < 260;
            if let Some(p) = part(&v.sim, P::Head, vec3(0.05, 0.14, -0.2)) {
                target = p;
                fire = f > 25;
                slug = f > 60;
            }
        }
        "nucleo" => {
            fire = f > 25 && v.sim.demon.alive;
            slug = f > 70;
            if let Some(p) = part(&v.sim, P::Torso, vec3(0.0, 0.52, -0.08)) {
                target = p;
            }
        }
        "muro" => {
            let k = ((f as f32 - 30.0) / 150.0).clamp(0.0, 1.0);
            target = vec3(4.2 + 8.4 * k, 0.45, 0.2);
            fire = f > 30 && f < 190;
            slug = true;
            if fire {
                v.sim.players[0].cd = v.sim.players[0].cd.min(0.08);
            }
            if f >= 190 {
                target = vec3(7.5, 1.4, 0.0);
            }
        }
        "stile" => {
            // braccio e fianco colpiti, poi primo piano
            slug = true;
            l.fixed = None;
            let look =
                |from: Vec3, to: Vec3, fov: f32| Some((Transform::from_translation(from).looking_at(to, Vec3::Y), fov));
            let d = &v.sim.demon;
            let (c, r) = (d.pos + Vec3::Y * 1.45, Quat::from_rotation_y(d.yaw));
            match f {
                52..=60 => l.fixed = look(c + r * vec3(-3.4, 0.9, -5.2), c, 0.62),
                61..=66 => l.fixed = look(c + r * vec3(0.0, 0.0, -6.0), c, 0.62),
                67..=72 => l.fixed = look(c + r * vec3(-6.0, 0.0, 0.0), c, 0.62),
                73..=78 => l.fixed = look(c + r * vec3(-0.4, 5.6, -2.6), c, 0.62),
                194..=200 => l.fixed = look(c + r * vec3(1.5, 0.5, -2.6), c + Vec3::Y * 0.3, 0.75),
                201.. => l.fixed = look(c + r * vec3(3.4, 0.9, -5.2), c, 0.62),
                _ => {}
            }
            if f > 80 && f < 120 {
                if let Some(p) = part(&v.sim, P::UpArmR, vec3(0.0, -0.35, 0.0)).filter(|_| v.sim.demon.works(P::ForeR))
                {
                    target = p;
                    fire = true;
                }
            } else if f >= 120 && f < 150 {
                target = chest + r * vec3(0.15, 0.0, 0.0);
                fire = true;
            }
        }
        "giro" => {
            let c = v.sim.demon.pos + Vec3::Y * 1.3;
            let dist = [5.0, 9.0, 15.0][((f.max(45) - 45) / 30).min(2) as usize];
            let r = Quat::from_rotation_y(v.sim.demon.yaw - 1.2 + f as f32 * 0.4f32.to_radians());
            l.fixed = Some((Transform::from_translation(c + r * vec3(0.0, 0.6, -dist)).looking_at(c, Vec3::Y), 0.98));
        }
        "angelo" => {
            let c = v.sim.players[0].pos + Vec3::Y * 1.05;
            let o = match f {
                ..=60 => vec3(0.9, 0.5, 2.6),
                61..=66 => vec3(-1.4, 0.3, -2.4),
                67..=72 => vec3(2.8, 0.2, 0.0),
                _ => vec3(0.5, 2.4, 1.6),
            };
            l.fixed = Some((Transform::from_translation(c + o).looking_at(c, Vec3::Y), 0.7));
        }
        "sfonda" => {
            if f == 2 {
                v.sim.demon.order_charge(vec3(9.3, 0.0, 8.0));
            }
        }
        _ => {}
    }
    let o = l.cam.translation;
    let d = (target - o).normalize_or(Vec3::NEG_Z);
    l.yaw = (-d.x).atan2(-d.z);
    l.pitch = d.y.asin();
    l.recoil = 0.0;
    l.slug = slug;
    l.cmd = Input { aim, fire, ..default() };
}

fn capture(mut cmd: Commands, s: Res<Script>, busy: Query<(), With<Capturing>>, mut exit: MessageWriter<AppExit>) {
    if s.shots.contains(&s.frame) {
        let path = format!("{}/{}-{:03}.png", s.dir, s.name, s.frame);
        cmd.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    }
    if s.frame > s.end && busy.is_empty() {
        exit.write(AppExit::Success);
    }
}
