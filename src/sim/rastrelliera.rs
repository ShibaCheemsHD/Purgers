//! Le prove delle nove armi nuove (`rack.rs`): una per arma, sulla cosa che la giustifica.
use super::rack::{LIFE, SPLAT};
use super::tests::empty;
use super::*;
use std::f32::consts::PI;

fn field(arm: Arm) -> (World, Input) {
    let mut w = empty();
    (w.pack, w.fleas) = (vec![], vec![]);
    w.players[0].pos = Vec3::ZERO;
    let inp = Input { arm, ray_o: vec3(0.0, 1.62, 0.0), ray_d: Vec3::NEG_Z, ..Default::default() };
    go(&mut w, inp, 45);
    (w, inp)
}
fn at(inp: Input, to: Vec3) -> Input {
    let d = (to - inp.ray_o).normalize();
    Input { ray_d: d, yaw: (-d.x).atan2(-d.z), pitch: d.y.asin(), ..inp }
}
fn go(w: &mut World, inp: Input, n: usize) {
    for _ in 0..n {
        w.step(&[inp]);
        w.players[0].hp = 100.0;
        assert!(w.bodies().all(|b| b.pose.is_finite()), "posa non valida");
    }
}
/// Davanti a un Rigattiere corazzato e fermo, a `far` metri.
fn face(arm: Arm, far: f32) -> (World, Input) {
    let mut w = super::tests::armoured();
    w.hoard[0].mode = Mode::Dummy;
    let h = &w.hoard[0];
    let at = h.pos + h.forward() * far;
    w.players[0].pos = w.soil.on(at);
    let inp = Input { arm, ..Default::default() };
    for _ in 0..45 {
        let eye = w.players[0].pos + Vec3::Y * 1.62;
        w.step(&[at_eye(inp, eye, w.hoard[0].center())]);
    }
    let eye = w.players[0].pos + Vec3::Y * 1.62;
    let c = w.hoard[0].center();
    (w, at_eye(inp, eye, c))
}
fn at_eye(inp: Input, eye: Vec3, to: Vec3) -> Input {
    at(Input { ray_o: eye, ..inp }, to)
}
fn wall() -> voxel::Grid {
    prop::brick_wall(6.0, 3.2, &[], 8)
}

#[test]
fn canne_cancellano_la_prima_fila_e_si_ricaricano_una_a_una() {
    let (mut w, inp) = field(Arm::Organ);
    // due file: cinque scorticati davanti, cinque dietro, e le pulci in mezzo
    for k in 0..5 {
        w.spawn_flayed(vec3(k as f32 * 1.9 - 3.8, 0.0, -7.0), PI, Mode::Dummy);
        w.spawn_flayed(vec3(k as f32 * 1.9 - 3.8, 0.0, -11.5), PI, Mode::Dummy);
        w.spawn_flea(vec3(k as f32 * 1.5 - 3.0, 0.0, -5.5), PI, Mode::Dummy);
    }
    go(&mut w, inp, 5);
    let back: Vec<u32> = w.pack.iter().filter(|f| f.pos.z < -9.0).map(|f| f.id).collect();
    go(&mut w, Input { fire: true, ..at(inp, vec3(0.0, 1.0, -7.0)) }, 1);
    let mag = w.players[0].kit.rack.mag[0];
    go(&mut w, inp, 3);
    let front = w.pack.iter().filter(|f| !back.contains(&f.id)).count();
    let kept = w.pack.len() - front;
    println!("CANNE: della prima fila restano {front} su 5, della seconda {kept} su 5, pulci {}", w.fleas.len());
    assert_eq!(mag, 0);
    assert!(front <= 1 && w.fleas.len() <= 1, "la prima fila deve sparire");
    assert!(kept >= 2, "la seconda no: l'arma deve avere un limite");
    // a mezza ricarica spara con quelle che ha
    go(&mut w, inp, 33 + 18 * 3 + 6);
    let half = w.players[0].kit.rack.mag[0];
    go(&mut w, Input { fire: true, ..inp }, 1);
    println!("CANNE: dopo un secondo e mezzo ne sono pronte {half}");
    assert!((2..7).contains(&half) && w.players[0].kit.rack.mag[0] == 0);
    go(&mut w, inp, 240);
    assert_eq!(w.players[0].kit.rack.mag[0], 8);
}

#[test]
fn betoniera_ferma_un_gruppo_che_poi_si_spacca() {
    let (mut w, inp) = field(Arm::Mixer);
    for k in 0..6 {
        let a = k as f32 * PI / 3.0;
        w.spawn_flayed(vec3(a.cos() * 1.7, 0.0, -12.0 + a.sin() * 1.7), PI, Mode::Dummy);
    }
    w.spawn_flayed(vec3(0.0, 0.0, -12.0 - SPLAT * 2.5), PI, Mode::Dummy);
    go(&mut w, Input { fire: true, ..at(inp, vec3(0.0, 1.0, -12.0)) }, 1);
    go(&mut w, inp, 80);
    let hard = w.pack.iter().filter(|f| f.still > 0.0).count();
    println!("BETONIERA: induriti {hard} su 7, vivi {}", w.pack.len());
    assert!(hard >= 4 && w.pack.len() == 7, "blocca il gruppo, non lo uccide, e chi è lontano resta fuori");
    // uno induriti va in pezzi con un colpo solo di Raschiatoio o di qualunque altra cosa
    let to = w.pack.iter().filter(|f| f.still > 0.0).map(|f| f.center()).min_by(|a, b| b.z.total_cmp(&a.z)).unwrap();
    w.try_shot(vec3(to.x, to.y, 0.0), to, &BURST.clone());
    go(&mut w, inp, 1);
    w.try_shot(vec3(to.x, to.y, 0.0), to, &arms::BLADE);
    go(&mut w, inp, 2);
    assert!(w.pack.len() < 7, "indurito si deve spaccare");
}

#[test]
fn lanciatravi_inchioda_al_muro() {
    let (mut w, inp) = field(Arm::Ballista);
    w.add(vec3(-3.0, 0.0, -14.0), 0.0, wall());
    w.spawn_flayed(vec3(0.0, 0.0, -8.0), PI, Mode::Dummy);
    go(&mut w, Input { fire: true, ..at(inp, vec3(0.0, 0.9, -8.0)) }, 1);
    go(&mut w, inp, 40);
    let hung = w.chunks.iter().filter(|c| c.body.grid.count > 200).map(|c| c.body.pose.translation).min_by(|a, b| a.z.total_cmp(&b.z));
    println!("LANCIATRAVI: scorticati vivi {}, travi {}, corpo in {hung:?}", w.pack.len(), w.yard.girders.len());
    assert!(w.pack.is_empty() && w.yard.girders.len() == 1);
    let p = hung.expect("il corpo resta");
    assert!(p.z < -11.5 && p.y > 0.45, "appeso al muro, non per terra: {p}");
}

#[test]
fn lanciatravi_apre_e_trascina_il_rigattiere() {
    let (mut w, inp) = face(Arm::Ballista, 9.0);
    let was = w.hoard[0].pos;
    // un muro sei metri dietro di lui
    let (ahead, yaw) = (w.hoard[0].forward(), w.hoard[0].yaw);
    let side = vec3(yaw.cos(), 0.0, -yaw.sin());
    w.add(w.soil.on(was - ahead * 6.0 - side * 3.0), yaw, wall());
    let (load, pool) = (w.hoard[0].load(), w.hoard[0].pool);
    let aim = at(inp, w.hoard[0].center());
    let mut shots = 1;
    go(&mut w, Input { fire: true, ..aim }, 1);
    go(&mut w, inp, 60);
    let h = &w.hoard[0];
    println!("LANCIATRAVI sul Rigattiere: corazza {load} -> {}, vita {pool:.2} -> {:.2}, spostato di {:.1} m", h.load(), h.pool, h.pos.distance(was));
    assert!(h.pos.distance(was) > 2.0 && h.load() < load);
    while !w.hoard.is_empty() && shots < 15 {
        go(&mut w, inp, 130);
        let Some(h) = w.hoard.first() else { break };
        let aim = at(inp, h.center());
        go(&mut w, Input { fire: true, ..aim }, 1);
        go(&mut w, inp, 20);
        shots += 1;
    }
    println!("LANCIATRAVI: Rigattiere morto in {shots} travi");
    assert!((3..=8).contains(&shots));
}

#[test]
fn serafino_brucia_chi_e_vicino() {
    let (mut w, inp) = field(Arm::Seraph);
    for k in 0..6 {
        w.spawn_flea(vec3(k as f32 * 0.7 - 1.75, 0.0, -5.0), PI, Mode::Dummy);
    }
    w.spawn_flayed(vec3(0.0, 0.0, -6.5), PI, Mode::Dummy);
    w.spawn_flayed(vec3(0.0, 0.0, -14.0), PI, Mode::Dummy);
    for n in 0..150 {
        let x = (n as f32 * 0.09).sin() * 1.6;
        go(&mut w, Input { fire: true, ..at(inp, vec3(x, 0.7, -5.5)) }, 1);
    }
    println!("SERAFINO dopo 2,5 s: pulci {}, scorticati {}, carburante {}", w.fleas.len(), w.pack.len(), w.players[0].kit.rack.mag[3]);
    go(&mut w, inp, 240);
    println!("SERAFINO 4 s dopo: pulci {}, scorticati {}", w.fleas.len(), w.pack.len());
    for f in &w.pack {
        println!("   z {:.1} vita {:.2}", f.pos.z, f.pool);
    }
    assert!(w.fleas.is_empty() && w.pack.len() == 1, "chi sta oltre la portata resta");
}

#[test]
fn aureola_salta_da_uno_all_altro() {
    let (mut w, inp) = field(Arm::Storm);
    for k in 0..8 {
        w.spawn_flea(vec3((k % 2) as f32 * 1.5, 0.0, -8.0 - k as f32 * 1.6), PI, Mode::Dummy);
    }
    w.spawn_flayed(vec3(-2.0, 0.0, -9.0), PI, Mode::Dummy);
    let aim = at(inp, vec3(0.0, 0.5, -8.0));
    go(&mut w, Input { fire: true, ..aim }, 1);
    go(&mut w, inp, 3);
    println!("AUREOLA: pulci rimaste {} su 8", w.fleas.len());
    assert!((1..=3).contains(&w.fleas.len()), "ne prende tante, non tutte");
    let mut n = 0;
    while !w.pack.is_empty() && n < 9 {
        let aim = at(inp, w.pack[0].center());
        go(&mut w, Input { fire: true, ..aim }, 1);
        go(&mut w, inp, 30);
        n += 1;
    }
    println!("AUREOLA: altri {n} colpi per lo scorticato");
    assert!((1..=3).contains(&n));
}

#[test]
fn presa_sbatte_finche_non_si_sgretola_e_si_surriscalda() {
    let (mut w, inp) = field(Arm::Grasp);
    w.spawn_flayed(vec3(0.0, 0.0, -9.0), PI, Mode::Dummy);
    for k in 0..4 {
        w.spawn_flea(vec3(3.0 + k as f32 * 0.5, 0.0, -5.0), PI, Mode::Dummy);
    }
    go(&mut w, inp, 5);
    let aim = at(inp, w.pack[0].center());
    go(&mut w, Input { fire: true, ..aim }, 2);
    assert!(w.players[0].kit.rack.hold.is_some(), "l'ha preso");
    // alzato
    go(&mut w, Input { fire: true, ..at(inp, vec3(0.0, 4.5, -6.0)) }, 40);
    let high = w.pack[0].center().y;
    // sbattuto su e giù, da una parte all'altra
    let mut t = 0;
    while !w.pack.is_empty() && t < 900 && !w.players[0].kit.rack.hot {
        let s = t as f32 * 0.16;
        go(&mut w, Input { fire: true, ..at(inp, vec3(5.0 * (s * 0.5).sin(), 1.6 + 4.0 * s.sin(), -5.0)) }, 1);
        t += 1;
    }
    println!("PRESA: alzato a {high:.1} m, sgretolato in {:.1} s, calore {:.2}, pulci rimaste {}", t as f32 / 60.0, w.players[0].kit.rack.heat, w.fleas.len());
    assert!(high > 2.5 && w.pack.is_empty() && (60..420).contains(&t));
    // tenuto senza sbatterlo: il guanto si blocca
    go(&mut w, inp, 300);
    w.fleas.clear();
    w.spawn_flayed(vec3(0.0, 0.0, -6.0), PI, Mode::Dummy);
    go(&mut w, inp, 3);
    let aim = at(inp, w.pack[0].center());
    let mut t = 0;
    while !w.players[0].kit.rack.hot && t < 900 {
        go(&mut w, Input { fire: true, ..at(aim, vec3(0.0, 3.5, -6.0)).then(t < 2, aim) }, 1);
        t += 1;
    }
    println!("PRESA: tenendolo e basta si blocca dopo {:.1} s", t as f32 / 60.0);
    assert!((300..620).contains(&t) && w.players[0].kit.rack.hold.is_none());
}
trait Then {
    fn then(self, a: bool, b: Input) -> Input;
}
impl Then for Input {
    fn then(self, a: bool, b: Input) -> Input {
        if a { Input { fire: true, ..b } } else { Input { fire: true, ..self } }
    }
}

#[test]
fn presa_scaglia_uno_contro_gli_altri() {
    let (mut w, inp) = field(Arm::Grasp);
    w.spawn_flayed(vec3(0.0, 0.0, -6.0), PI, Mode::Dummy);
    for k in 0..3 {
        w.spawn_flayed(vec3(k as f32 * 1.1 - 1.1, 0.0, -16.0), PI, Mode::Dummy);
    }
    go(&mut w, inp, 5);
    let aim = at(inp, w.pack[0].center());
    go(&mut w, Input { fire: true, ..aim }, 30);
    let far: Vec<Vec3> = w.pack.iter().skip(1).map(|f| f.pos).collect();
    let to = at(inp, vec3(0.0, 1.6, -16.0));
    go(&mut w, Input { fire: true, right: true, ..to }, 1);
    go(&mut w, inp, 60);
    let moved = w.pack.iter().filter(|f| f.pos.z < -15.0 && far.iter().all(|p| p.distance(f.pos) > 1.0)).count();
    println!("PRESA: scagliato, ne ha mossi {moved}, vivi {}", w.pack.len());
    assert!(moved >= 1 || w.pack.len() < 4);
}

#[test]
fn buco_nero_cancella_cio_che_attraversa() {
    let (mut w, inp) = field(Arm::Eclipse);
    w.add(vec3(-3.0, 0.0, -12.0), 0.0, wall());
    let bricks = w.props[0].body.grid.count;
    for k in 0..6 {
        w.spawn_flayed(vec3(k as f32 * 1.7 - 4.2, 0.0, -9.0), PI, Mode::Dummy);
        w.spawn_flea(vec3(k as f32 * 1.1 - 2.7, 0.0, -7.0), PI, Mode::Dummy);
    }
    go(&mut w, Input { fire: true, ..at(inp, vec3(0.0, 1.3, -12.0)) }, 1);
    assert_eq!(w.yard.holes.len(), 1);
    go(&mut w, inp, (LIFE * 60.0) as usize + 5);
    let left = w.props.first().map_or(0, |p| p.body.grid.count);
    println!("BUCO NERO: scorticati {} su 6, pulci {} su 6, muro {bricks} -> {left}, pezzi in giro {}", w.pack.len(), w.fleas.len(), w.chunks.len());
    assert!(w.pack.len() <= 2 && w.fleas.len() <= 1 && left < bricks * 9 / 10 && w.yard.holes.is_empty());
}

#[test]
fn martello_tiene_giu_e_apre_la_corazza() {
    let (mut w, inp) = face(Arm::Jack, 3.0);
    let load = w.hoard[0].load();
    let aim = at(inp, w.hoard[0].center());
    let was = w.players[0].pos;
    go(&mut w, Input { fire: true, mv: Vec2::Y, ..aim }, 120);
    let now = w.hoard.first().map_or(0, |h| h.load());
    println!("MARTELLO: corazza {load} -> {now} in 2 s, chi lo usa si è mosso di {:.2} m", w.players[0].pos.distance(was));
    assert!(now + 2 <= load && w.players[0].pos.distance(was) < 0.6);
    // le lastre davanti sono saltate: sotto la punta c'è carne, e insistendo lì il grosso cade
    let mut t = 120;
    while w.hoard.first().is_some_and(|h| h.alive) && t < 900 {
        go(&mut w, Input { fire: true, ..aim }, 10);
        t += 10;
    }
    println!("MARTELLO: il grosso cade dopo {:.1} s", t as f32 / 60.0);
    assert!((150..600).contains(&t));
}

#[test]
fn martello_sullo_scorticato() {
    let (mut w, inp) = field(Arm::Jack);
    w.spawn_flayed(vec3(0.0, 0.0, -2.2), PI, Mode::Dummy);
    go(&mut w, inp, 5);
    let mut t = 0;
    while let Some(f) = w.pack.first().filter(|_| t < 300) {
        let aim = at(inp, f.center());
        go(&mut w, Input { fire: true, ..aim }, 1);
        t += 1;
    }
    println!("MARTELLO: uno scorticato in {:.1} s", t as f32 / 60.0);
    assert!((30..150).contains(&t));
}

#[test]
fn guanti_menano_afferrano_schiacciano_lanciano() {
    let (mut w, inp) = field(Arm::Founder);
    w.spawn_flayed(vec3(0.0, 0.0, -1.9), PI, Mode::Dummy);
    go(&mut w, inp, 5);
    let (mut t, mut blows) = (0, 0);
    while let Some(f) = w.pack.first().filter(|_| t < 400) {
        // si resta addosso a chi indietreggia
        let (c, far) = (f.center(), f.pos.with_y(0.0));
        w.players[0].pos = far + Vec3::Z * 1.7;
        let inp = Input { ray_o: w.players[0].pos + Vec3::Y * 1.62, fire: true, ..inp };
        let was = w.players[0].since_shot;
        w.step(&[at(inp, c)]);
        blows += (w.players[0].since_shot == 0.0 && was > 0.0) as u32;
        t += 1;
    }
    println!("GUANTI: uno scorticato in {blows} pugni e {:.1} s", t as f32 / 60.0);
    assert!((3..=12).contains(&blows));
    // afferra e schiaccia
    let (mut w, inp) = field(Arm::Founder);
    w.spawn_flayed(vec3(0.0, 0.0, -2.0), PI, Mode::Dummy);
    go(&mut w, inp, 5);
    let aim = at(inp, w.pack[0].center());
    go(&mut w, Input { right: true, ..aim }, 20);
    assert!(w.players[0].kit.rack.hold.is_some(), "preso");
    go(&mut w, Input { right: true, fire: true, ..aim }, 2);
    assert!(w.pack.is_empty(), "schiacciato");
    // afferra e lancia
    w.spawn_flayed(vec3(0.0, 0.0, -2.0), PI, Mode::Dummy);
    go(&mut w, inp, 30);
    let aim = at(inp, w.pack[0].center());
    go(&mut w, Input { right: true, ..aim }, 20);
    go(&mut w, at(inp, vec3(0.0, 2.5, -10.0)), 45);
    println!("GUANTI: lanciato fino a z {:?}", w.pack.first().map(|f| f.pos.z));
    assert!(w.pack.first().is_none_or(|f| f.pos.z < -7.0));
}
