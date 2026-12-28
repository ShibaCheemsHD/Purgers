//! L'angelo in scena: di che pezzi è fatto, come sono attaccati, e a ognuno la posa calcolata in `motion.rs`. Le forme sono
//! in `suit.rs`.
use super::opts::Opts;
use super::style::Rough;
use super::motion::{Cue, Gait, blend};
use super::suit::{ARM, HUB, PALM};
use super::tools::{self, Held, PARTS, Part};
use super::{Look, Mats, View, suit};
use crate::sim::voxel::mat;
use crate::sim::{Arm, Ev, World as Sim};
use bevy::camera::visibility::RenderLayers;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshTag;
use bevy::prelude::*;

#[derive(Component)]
pub struct Angel(usize);
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub enum Limb {
    /// Il petto, con l'origine in vita.
    Body,
    /// Le lame della vita e il bacino, ognuno con un giro suo.
    Waist,
    Hips,
    /// Il grande occhio sospeso al posto della testa.
    Head,
    /// L'occhio sulla schiena: si muove da solo.
    Eye,
    Halo,
    /// Le due ruote che girano attorno all'aureola, una dentro l'altra.
    Wheel,
    Rim,
    /// Il fuoco che esce dal colletto vuoto e regge l'occhio.
    Flame,
    /// Il telo dietro, sotto il cinturone.
    Tail,
    Train,
    /// Le lastre appese alla cintura davanti alle cosce.
    TassetL,
    TassetR,
    /// Gli spallacci, appesi al petto.
    PadL,
    PadR,
    /// Gomitiere e ginocchiere: girano la metà della giuntura.
    ElbowL,
    ElbowR,
    KneeL,
    KneeR,
    /// Il grembiule da maniscalco: un telo davanti a ogni gamba.
    ApronL,
    ApronR,
    FlapL,
    FlapR,
    /// Il turibolo appeso alla cintura.
    Censer,
    ArmL,
    ArmR,
    ForeL,
    ForeR,
    HandL,
    HandR,
    /// La sinistra aperta, al posto del pugno quando chiama un miracolo.
    PalmL,
    LegL,
    LegR,
    ShinL,
    ShinR,
    FootL,
    FootR,
    ToeL,
    ToeR,
    WingL,
    WingR,
    /// La parte dell'ala oltre il polso: ripiegata pende lungo la schiena.
    TipL,
    TipR,
    /// Le ali piccole: due in alto accanto alle ruote, due in basso accanto alle gambe.
    CrestL,
    CrestR,
    HemL,
    HemR,
}
/// Ciò che l'angelo tiene in mano.
#[derive(Component)]
pub struct Grip;
/// Arma vista in prima persona.
#[derive(Component)]
pub struct ViewGun;

/// Una mano o un avambraccio della prima persona; 0 = destra.
#[derive(Component, Clone, Copy)]
pub struct Bare {
    arm: Arm,
    side: usize,
    fore: bool,
}

/// Uno sguardo a scatti: resta fermo, poi si punta altrove. Da -1 a 1 in orizzontale e in verticale.
fn glance(t: f32) -> Vec2 {
    let look_at = |n: f32| {
        let h = |k: f32| ((n * 12.9898 + k).sin() * 43758.547).rem_euclid(1.0) * 2.0 - 1.0;
        vec2(h(1.0), h(2.0))
    };
    look_at(t.floor()).lerp(look_at(t.floor() + 1.0), ((t.fract() - 0.88) / 0.12).clamp(0.0, 1.0))
}

const LEFT: Vec3 = vec3(-1.0, 1.0, 1.0);
pub const LIMBS: [(Limb, Vec3); 47] = [
    (Limb::Body, vec3(0.0, suit::WAIST, 0.0)),
    (Limb::Waist, vec3(0.0, suit::WAIST, 0.0)),
    (Limb::Hips, vec3(0.0, suit::WAIST - suit::PELVIS, 0.0)),
    (Limb::Head, HUB),
    (Limb::Eye, vec3(suit::SOCKET.x, suit::SOCKET.y, suit::SOCKET.z - 0.030)),
    (Limb::Halo, HUB),
    (Limb::Wheel, HUB),
    (Limb::Rim, HUB),
    (Limb::Flame, vec3(0.0, 0.47, 0.0)),
    (Limb::Tail, vec3(0.0, 0.055, 0.245)),
    (Limb::Train, vec3(0.0, -suit::TRAIN, 0.0)),
    (Limb::TassetL, suit::TASSET),
    (Limb::TassetR, suit::TASSET),
    (Limb::PadL, suit::SHOULDER),
    (Limb::PadR, suit::SHOULDER),
    (Limb::ElbowL, Vec3::ZERO),
    (Limb::ElbowR, Vec3::ZERO),
    (Limb::KneeL, Vec3::ZERO),
    (Limb::KneeR, Vec3::ZERO),
    (Limb::ApronL, suit::APRON),
    (Limb::ApronR, suit::APRON),
    (Limb::FlapL, vec3(0.0, -suit::FOLD, 0.0)),
    (Limb::FlapR, vec3(0.0, -suit::FOLD, 0.0)),
    (Limb::Censer, suit::CENSER),
    (Limb::ArmL, suit::SHOULDER),
    (Limb::ArmR, suit::SHOULDER),
    (Limb::ForeL, Vec3::ZERO),
    (Limb::ForeR, Vec3::ZERO),
    (Limb::HandL, Vec3::ZERO),
    (Limb::HandR, Vec3::ZERO),
    (Limb::PalmL, Vec3::ZERO),
    (Limb::LegL, suit::HIP),
    (Limb::LegR, suit::HIP),
    (Limb::ShinL, Vec3::ZERO),
    (Limb::ShinR, Vec3::ZERO),
    (Limb::FootL, Vec3::ZERO),
    (Limb::FootR, Vec3::ZERO),
    (Limb::ToeL, vec3(0.0, 0.0, -suit::BALL)),
    (Limb::ToeR, vec3(0.0, 0.0, -suit::BALL)),
    (Limb::WingL, suit::WING),
    (Limb::WingR, suit::WING),
    (Limb::TipL, vec3(suit::WRIST.x, suit::WRIST.y, 0.0)),
    (Limb::TipR, vec3(suit::WRIST.x, suit::WRIST.y, 0.0)),
    (Limb::CrestL, suit::CREST),
    (Limb::CrestR, suit::CREST),
    (Limb::HemL, suit::HEM),
    (Limb::HemR, suit::HEM),
];
/// Dove sta un pezzo a riposo rispetto a quello che lo regge; per le ali di sinistra è lo specchio della destra.
pub(super) fn seat(l: Limb) -> Vec3 {
    let at = LIMBS.iter().find(|x| x.0 == l).unwrap().1;
    if matches!(l, Limb::WingL | Limb::TipL | Limb::CrestL | Limb::HemL | Limb::ApronL | Limb::ArmL | Limb::LegL | Limb::PadL | Limb::TassetL) {
        at * LEFT
    } else {
        at
    }
}

fn attach(cmd: &mut Commands, e: Entity, m: Mesh, meshes: &mut Assets<Mesh>, mats: &Mats, shadow: bool) {
    if shadow {
        wear(cmd, e, sizes(m), meshes, mats);
    } else {
        cmd.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(mats.0.clone()), MeshTag::new(super::style::ANGEL), ChildOf(e), NotShadowCaster));
    }
}

/// Quanto è grande il dettaglio più fine di ogni versione ridotta, in metri. L'ultima serve solo alle ombre.
const CELLS: [f32; 3] = [0.009, 0.018, 0.050];
type Sizes = [Option<Mesh>; CELLS.len() + 1];
/// Un pezzo e le sue versioni ridotte.
fn sizes(m: Mesh) -> Sizes {
    let less = CELLS.map(|c| super::thin::coarse(&m, c, true));
    let [a, b, c] = less;
    [Some(m), a, b, c]
}
/// Le versioni di un pezzo dell'angelo: quella piena sta sempre per prima.
#[derive(Component)]
pub struct Worn([Handle<Mesh>; CELLS.len() + 1]);

/// Il pezzo che si vede e, su un piano a parte, quello che fa ombra. Il tratto nero passa su una versione ridotta.
fn wear(cmd: &mut Commands, e: Entity, all: Sizes, meshes: &mut Assets<Mesh>, mats: &Mats) {
    let mut last = Handle::default();
    let all = all.map(|m| {
        if let Some(m) = m {
            last = meshes.add(m);
        }
        last.clone()
    });
    let look = (MeshMaterial3d(mats.3.clone()), RenderLayers::layer(super::SHADES));
    cmd.spawn((Mesh3d(all[CELLS.len()].clone()), look, ChildOf(e)));
    let pen = Rough(Mesh3d(all[2].clone()));
    cmd.spawn((Mesh3d(all[0].clone()), pen, MeshMaterial3d(mats.0.clone()), MeshTag::new(super::style::ANGEL), NotShadowCaster, ChildOf(e), Worn(all)));
}

/// Sceglie la versione: il suo dettaglio più fine deve restare sotto pochi punti dello schermo.
pub fn fit(
    look: Res<Look>,
    opts: Res<Opts>,
    rows: Res<super::tier::Rows>,
    roots: Query<&Transform, With<Angel>>,
    mut parts: Query<(&Worn, &mut Mesh3d, &mut Rough)>,
    mut now: Local<usize>,
) {
    // dal busto, meno mezzo corpo: le ali vengono incontro a chi guarda
    let far = roots.iter().map(|t| (t.translation + Vec3::Y * 1.3).distance(look.cam.translation) - 0.9).fold(f32::MAX, f32::min);
    let point = 2.0 * far.max(0.3) * (opts.fov() * 0.5).tan() / rows.count.max(360.0);
    let fine = point * super::tier::tier(&opts).fine;
    // sulla soglia resta quella che c'è
    let want = CELLS[..2].iter().enumerate().filter(|(k, c)| fine > **c * if *now > *k { 0.9 } else { 1.0 }).count();
    if *now == want && parts.iter().all(|p| p.1.0 == p.0.0[want]) {
        return;
    }
    *now = want;
    for (w, mut m, mut r) in &mut parts {
        r.0 = Mesh3d(w.0[(want + 1).min(2)].clone());
        m.set_if_neq(Mesh3d(w.0[want].clone()));
    }
}

pub fn spawn(cmd: &mut Commands, player: usize, meshes: &mut Assets<Mesh>, mats: &Mats) {
    let root = cmd.spawn((Angel(player), Transform::default(), Visibility::default())).id();
    let mut at = std::collections::HashMap::new();
    // i pezzi si scolpiscono tutti insieme, uno per processore
    let mut made: Vec<Option<Sizes>> = std::thread::scope(|s| {
        let jobs = LIMBS.map(|(l, _)| s.spawn(move || suit::made(l).map(sizes)));
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    for (l, _) in LIMBS {
        let parent = match l {
            Limb::Body | Limb::Waist | Limb::Hips | Limb::LegL | Limb::LegR | Limb::KneeL | Limb::KneeR => root,
            Limb::ShinL | Limb::ShinR | Limb::FootL | Limb::FootR => root,
            Limb::ToeL => at[&(Limb::FootL as u8)],
            Limb::ToeR => at[&(Limb::FootR as u8)],
            Limb::Tail | Limb::TassetL | Limb::TassetR | Limb::ApronL | Limb::ApronR | Limb::Censer => {
                at[&(Limb::Hips as u8)]
            }
            Limb::Train => at[&(Limb::Tail as u8)],
            Limb::FlapL => at[&(Limb::ApronL as u8)],
            Limb::FlapR => at[&(Limb::ApronR as u8)],
            Limb::TipL => at[&(Limb::WingL as u8)],
            Limb::TipR => at[&(Limb::WingR as u8)],
            _ => at[&(Limb::Body as u8)],
        };
        let e = cmd.spawn((l, Transform::from_translation(seat(l)), Visibility::default(), ChildOf(parent))).id();
        if let Some(m) = made.remove(0) {
            wear(cmd, e, m, meshes, mats);
        }
        if let Some(m) = super::real::plumage(l).filter(|_| crate::sim::model::real() > 0) {
            wear(cmd, e, sizes(m), meshes, mats);
        }
        at.insert(l as u8, e);
    }
    let g = cmd.spawn((Grip, Transform::default(), Visibility::default(), ChildOf(root))).id();
    for arm in Arm::KIT {
        let h = cmd.spawn((Held(arm), Transform::default(), Visibility::Hidden, ChildOf(g))).id();
        arm_parts(cmd, h, arm, meshes, mats, true);
    }
}

/// I pezzi dell'arma, ognuno per conto suo.
fn arm_parts(cmd: &mut Commands, e: Entity, arm: Arm, meshes: &mut Assets<Mesh>, mats: &Mats, shadow: bool) {
    for k in 0..PARTS {
        let Some(m) = tools::made(arm, k) else { continue };
        let part = cmd.spawn((Part(arm, k), Transform::default(), Visibility::default(), ChildOf(e))).id();
        attach(cmd, part, m, meshes, mats, shadow);
    }
}

pub fn spawn_view_gun(cmd: &mut Commands, cam: Entity, meshes: &mut Assets<Mesh>, mats: &Mats) {
    let e = cmd
        .spawn((
            ViewGun,
            Transform::from_xyz(0.19, -0.21, -0.62).with_scale(Vec3::splat(0.6)),
            Visibility::Hidden,
            ChildOf(cam),
        ))
        .id();
    // in prima persona si mira soltanto: il Raschiatoio non serve
    for arm in [Arm::Boiler, Arm::Punch] {
        let h = cmd.spawn((Held(arm), Transform::default(), Visibility::Hidden, ChildOf(e))).id();
        arm_parts(cmd, h, arm, meshes, mats, false);
        // guanti e avambracci: l'arma non galleggia
        for side in [0, 1] {
            let pair = if side == 0 { [Limb::HandR, Limb::ForeR] } else { [Limb::HandL, Limb::ForeL] };
            for (l, fore) in pair.into_iter().zip([false, true]) {
                let e =
                    cmd.spawn((Bare { arm, side, fore }, Transform::default(), Visibility::default(), ChildOf(h))).id();
                if let Some(m) = suit::made(l) {
                    cmd.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(mats.0.clone()), MeshTag::new(super::style::ANGEL), ChildOf(e), NotShadowCaster));
                }
            }
        }
    }
}

/// Tutto ciò che si muove attaccato all'angelo e alla sua arma: ogni pezzo sta in un gruppo solo.
type Bits<'w, 's> = ParamSet<
    'w,
    's,
    (
        Query<'static, 'static, (&'static Limb, &'static mut Transform)>,
        Query<'static, 'static, (&'static Part, &'static mut Transform)>,
        Query<'static, 'static, (&'static Bare, &'static mut Transform)>,
        Query<'static, 'static, &'static mut Transform, With<Grip>>,
        Query<'static, 'static, (&'static mut Transform, &'static mut Visibility), With<ViewGun>>,
        Query<'static, 'static, (&'static Angel, &'static mut Transform, &'static mut Visibility)>,
        Query<'static, 'static, (&'static Held, &'static mut Visibility)>,
    ),
>;

pub fn animate(
    mut view: ResMut<View>,
    mut look: ResMut<Look>,
    time: Res<Time>,
    mut bits: Bits,
    mut gait: Local<Gait>,
    mut load: Local<f32>,
) {
    let view = &mut *view;
    let sim: &Sim = &view.sim;
    // a terra ci si guarda da fuori
    let first = look.aim_t > 0.72 && view.sim.players.first().is_none_or(|p| p.limp.is_none());
    // il corpo non è incollato allo sguardo: vedi `rig.rs`. In volo guarda la rotta
    let turn = look.rig.turn * (1.0 - look.soar.k) + look.soar.off;
    let (yaw, lie) = (look.yaw + turn, look.soar.lie());
    for (a, mut t, mut v) in &mut bits.p5() {
        let Some(p) = sim.players.get(a.0) else { continue };
        t.translation = p.prev.lerp(p.pos, view.alpha);
        t.rotation = Quat::from_rotation_y(yaw);
        // in volo il corpo si stende tutto insieme
        *t = *t * lie;
        // da morto resta il corpo, finché non arriva il ricambio
        *v = if first || look.rig.inside && look.fixed.is_none() && look.soar.shift < 0.5 || p.hp <= 0.0 && p.limp.is_none() { Visibility::Hidden } else { Visibility::Inherited };
    }
    // Finché c'è un solo giocatore gli arti seguono quello.
    let Some(p) = sim.players.first() else { return };
    let now = time.elapsed_secs();
    let at = p.prev.lerp(p.pos, view.alpha);
    let soil = |q: Vec3| sim.soil.at(q);
    let cue = Cue { dt: time.delta_secs(), now, yaw, pitch: look.pitch, arm: look.arm, p, alpha: view.alpha, at, soil: &soil, soar: look.soar, pet: super::fauna::scalp(sim, view.alpha) };
    let pose = gait.pose(&cue);
    let (kick, spread, clap, beat, face) = (pose.kick, pose.spread, pose.clap, pose.beat, pose.face);
    let moves = &pose.moves;
    let root = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw)) * lie;
    // disteso, la testa si rialza a guardare la strada: tutto il collo che ha, non di più
    let chin = Quat::IDENTITY.slerp(lie.rotation.inverse() * Quat::from_rotation_y(-look.soar.off), 0.82);
    let soar = look.soar.k;
    let gun = root * pose.gun;
    look.muzzle = Some(gun.transform_point(tools::tip(pose.shown)));
    look.sink = pose.sink;
    // passi, atterraggi e bossoli diventano polvere, tonfi e pezzi veri
    for (at, hard) in &pose.steps {
        view.pending.push(Ev::Step(*at, *hard));
        look.rig.step(*hard);
    }
    if moves.load > tools::SPILL && *load <= tools::SPILL {
        let drum = moves.parts[2] * Transform::from_translation(tools::DRUMS);
        let cells = (0..crate::sim::arms::DRUM)
            .map(|k| {
                let q = Quat::from_rotation_z(k as f32 * 0.785) * vec3(0.05, 0.0, 0.05);
                (gun.transform_point(drum.transform_point(q)), mat::BRASS)
            })
            .collect();
        view.pending.push(Ev::Voxels { cells, size: 0.028, dir: gun.rotation * Vec3::Z, force: 0.8 });
    }
    *load = moves.load;

    for (h, mut v) in &mut bits.p6() {
        *v = if h.0 == pose.shown { Visibility::Inherited } else { Visibility::Hidden };
    }
    for mut t in &mut bits.p3() {
        *t = pose.gun;
    }
    let breath = (now * 1.35).sin();
    let ring = Quat::from_euler(EulerRot::YXZ, -face, 1.25, 0.0) * Quat::from_rotation_y(now * 0.4);
    let float = pose.chest.rotation.inverse() * pose.crown + Vec3::Y * (now * 1.7).sin() * 0.015;
    for (l, mut t) in &mut bits.p0() {
        t.translation = seat(*l);
        t.rotation = match l {
            Limb::Body => {
                *t = pose.chest;
                continue;
            }
            Limb::ArmR | Limb::ArmL | Limb::ForeR | Limb::ForeL | Limb::HandR | Limb::HandL | Limb::PalmL => {
                let a = &pose.arms[matches!(l, Limb::ArmL | Limb::ForeL | Limb::HandL | Limb::PalmL) as usize];
                let shown = match l {
                    Limb::HandL => !pose.open,
                    Limb::PalmL => pose.open,
                    _ => true,
                };
                *t = match l {
                    Limb::ArmR | Limb::ArmL => a.0,
                    Limb::ForeR | Limb::ForeL => a.1,
                    _ => a.2,
                }
                .with_scale(Vec3::splat(shown as i32 as f32));
                continue;
            }
            Limb::Head => {
                // guarda dove guarda chi gioca, con piccoli scatti; ogni colpo lo fa sobbalzare
                // il corpo sotto ondeggia, lei resta in piano
                t.translation += float + Vec3::Z * kick * 0.03;
                let g = glance(now * 0.7 + 40.0) * 0.22 * (1.0 - moves.look) + pose.gaze;
                pose.chest.rotation.inverse() * chin * Quat::from_euler(EulerRot::YXZ, g.x - (look.rig.turn * (1.0 - soar)).clamp(-1.2, 1.2), look.pitch * 0.85 + 0.05 + g.y, 0.0)
            }
            Limb::Halo => {
                t.translation += float;
                // staccata dalla testa la disegna `miracle.rs`, attorno al mirino
                t.scale = if p.halo.open.is_some() { Vec3::ZERO } else { Vec3::ONE };
                ring
            }
            Limb::LegL | Limb::LegR | Limb::ShinL | Limb::ShinR | Limb::FootL | Limb::FootR => {
                let a = &pose.legs[matches!(l, Limb::LegL | Limb::ShinL | Limb::FootL) as usize];
                *t = match l {
                    Limb::LegL | Limb::LegR => a.0,
                    Limb::ShinL | Limb::ShinR => a.1,
                    _ => a.2,
                };
                continue;
            }
            Limb::Waist => {
                *t = pose.waist;
                continue;
            }
            Limb::Hips => {
                *t = pose.hips;
                continue;
            }
            Limb::PadL | Limb::PadR => {
                *t = pose.pads[(*l == Limb::PadL) as usize];
                continue;
            }
            Limb::ElbowL | Limb::ElbowR => {
                *t = pose.elbows[(*l == Limb::ElbowL) as usize];
                continue;
            }
            Limb::KneeL | Limb::KneeR => {
                *t = pose.knees[(*l == Limb::KneeL) as usize];
                continue;
            }
            Limb::TassetL | Limb::TassetR => {
                *t = pose.tassets[(*l == Limb::TassetL) as usize];
                continue;
            }
            Limb::ToeL | Limb::ToeR => {
                // la punta gira a filo della suola, non all'altezza della caviglia
                let q = Quat::from_rotation_x(pose.toes[(*l == Limb::ToeL) as usize]);
                let sole = Vec3::NEG_Y * suit::ANKLE;
                t.translation += sole - q * sole;
                q
            }
            Limb::Tail => Quat::from_euler(EulerRot::XYZ, pose.cloth.x, 0.0, pose.cloth.y),
            Limb::Train => Quat::from_rotation_x(pose.train),
            Limb::ApronL => Quat::from_rotation_x(pose.apron[1][0]),
            Limb::ApronR => Quat::from_rotation_x(pose.apron[0][0]),
            Limb::FlapL => Quat::from_rotation_x(pose.apron[1][1] - pose.apron[1][0]),
            Limb::FlapR => Quat::from_rotation_x(pose.apron[0][1] - pose.apron[0][0]),
            Limb::Censer => Quat::from_euler(EulerRot::ZXY, pose.censer.y, pose.censer.x, -face),
            Limb::WingL | Limb::WingR => {
                let side = if *l == Limb::WingL { -1.0 } else { 1.0 };
                // aperte per portare un corpo di ferro devono essere più grandi di quelle che tiene chiuse
                t.scale = Vec3::splat(1.0 + 0.70 * soar.max(look.soar.brake).max(pose.grand));
                // il busto si gira, le ali lo seguono solo in parte: da dietro restano pari
                Quat::from_rotation_y(-face * 0.75)
                    * Quat::from_euler(
                        EulerRot::YXZ,
                        // a tutta velocità le punte vanno indietro
                        -side * (0.95 - spread * 0.88 + 0.30 * soar * look.soar.rush),
                        0.10 + clap * 0.18,
                        // in curva l'ala esterna si alza e quella interna si tende: è lei che porta il peso
                        side * (0.12 + spread * 0.26 - clap * 0.75 + side * pose.sway * 0.02 - side * look.soar.bank * 0.16),
                    )
            }
            Limb::CrestL | Limb::CrestR => {
                let side = if *l == Limb::CrestL { -1.0 } else { 1.0 };
                Quat::from_rotation_y(-face * 0.75)
                    * Quat::from_euler(
                        EulerRot::YXZ,
                        -side * 0.25,
                        -0.10 + breath * 0.02,
                        -side * (0.42 + spread * 0.35 + breath * 0.025 + clap * 0.4),
                    )
            }
            Limb::HemL | Limb::HemR => {
                let side = if *l == Limb::HemL { -1.0 } else { 1.0 };
                // punta in giù, e nella corsa si alza dietro col telo
                Quat::from_rotation_y(-face * 0.75)
                    * Quat::from_euler(
                        EulerRot::YXZ,
                        -side * 0.30,
                        (0.02 + pose.cloth.x * 0.75).min(0.0) - spread * 0.15,
                        -side * (2.86 - spread * 0.65 - clap * 0.4),
                    )
            }
            Limb::Eye => {
                let g = glance(now * 0.9) * vec2(0.55, 0.26);
                Quat::from_euler(EulerRot::YXZ, g.x, g.y, 0.0)
            }
            // le ruote girano su assi diversi e a velocità diverse: non tornano mai nella stessa figura
            // Restano al loro posto anche quando l'aureola vola sul mirino.
            Limb::Wheel => {
                t.translation += float;
                ring * Quat::from_rotation_y(now * 0.35)
                    * Quat::from_rotation_z(0.78 + (now * 0.5).sin() * 0.20)
                    * Quat::from_rotation_y(now * -0.8 - beat * 1.5)
            }
            Limb::Rim => {
                t.translation += float;
                ring * Quat::from_rotation_y(now * -0.27 + 1.0)
                    * Quat::from_rotation_x(1.05 + (now * 0.37).sin() * 0.25)
                    * Quat::from_rotation_y(now * 0.5 + beat * 1.5)
            }
            Limb::Flame => {
                let lick = (now * 13.0).sin() * 0.06 + (now * 7.3).sin() * 0.07;
                t.scale = vec3(1.0 - lick * 0.4, 1.0 + lick + kick * 0.10 + beat * 0.25, 1.0 - lick * 0.4);
                Quat::from_euler(EulerRot::XYZ, pose.cloth.x * -0.25, now * 1.9, 0.0)
            }
            Limb::TipL | Limb::TipR => {
                let side = if *l == Limb::TipL { -1.0 } else { 1.0 };
                // la punta arriva dopo il resto dell'ala
                Quat::from_rotation_z(-side * ((1.0 - spread.min(1.0)) * 1.50 + pose.tip * 0.75))
            }
        };
    }

    // ---- prima persona: la stessa arma con gli stessi pezzi, più vicina, e le mani che ci lavorano
    let (heft, lag) = pose.heft;
    let (phase, go) = pose.walk;
    let turn = phase * std::f32::consts::TAU;
    let mut mine = Transform::from_xyz(0.21, -0.27, -0.66).with_scale(Vec3::splat(0.6));
    mine.translation += vec3(turn.sin() * 0.010, (turn * 2.0).cos() * 0.007, 0.0) * go;
    mine.translation += vec3(0.0, heft.y * 0.6 - pose.stow * 0.45, kick * 0.045 + heft.z * 0.4);
    mine.rotation = Quat::from_euler(
        EulerRot::YXZ,
        0.03 + lag.x * 0.35,
        0.02 + kick * 0.06 + heft.y * 0.8 - pose.stow * 0.9,
        lag.z * 0.5 + turn.sin() * 0.012 * go,
    );
    // in ricarica sale verso il centro, così si vede cosa fanno le mani
    let show = moves.look;
    mine.translation += vec3(-0.05, 0.06, -0.06) * show;
    let extra = moves.gun;
    mine = mine * extra;
    for (mut t, mut v) in &mut bits.p4() {
        *v = if first && p.hp > 0.0 { Visibility::Inherited } else { Visibility::Hidden };
        *t = mine;
    }
    let grips = tools::grips(pose.shown);
    let mut left = blend(grips[1], moves.left.0, moves.left.1);
    // la cintura è sotto l'inquadratura
    let belt = Transform::from_xyz(-0.30, -0.70, 0.30).with_rotation(left.rotation);
    left = blend(left, belt, moves.belt * (1.0 - moves.left.1));
    let hands = [grips[0], left].map(|g| g.with_translation(g.translation - g.rotation * PALM));
    let fores = [0, 1].map(|k| {
        // il gomito sta sempre sotto l'inquadratura, comunque sia girata l'arma: l'avambraccio va dal polso a lì
        let elbow = if k == 0 { vec3(0.36, -0.60, -0.12) } else { vec3(-0.30, -0.62, -0.26) };
        let body = mine.to_matrix().inverse().transform_point3(elbow) - hands[k].translation;
        let away = body.normalize();
        let long = (body.length() / ARM.1).clamp(1.0, 1.9);
        let side = (Vec3::NEG_Y + away * away.y).normalize_or(Vec3::Z);
        Transform::from_translation(hands[k].translation + away * ARM.1 * long)
            .with_rotation(Quat::from_mat3(&Mat3::from_cols(away.cross(side), away, side)))
            .with_scale(vec3(1.0, long, 1.0))
    });
    for (b, mut t) in &mut bits.p2() {
        if b.arm == pose.shown {
            *t = if b.fore { fores[b.side] } else { hands[b.side] };
        }
    }
    let mut parts = moves.parts;
    if moves.fed && first {
        parts[4].translation = left.translation.lerp(parts[4].translation, moves.left.1);
    }
    for (part, mut t) in &mut bits.p1() {
        if part.0 == pose.shown {
            *t = parts[part.1];
        }
    }
}
