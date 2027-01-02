//! Prove automatiche con immagini: `purgers --prova gamba cartella`.
//! Un copione muove lo sguardo e spara; a tempi fissati salva lo schermo.
use super::flow::{Ask, Flow, Sheet, Stage, Tally};
use super::{Look, View};
use crate::sim::boon::State;
use crate::sim::places::Place;
use crate::sim::Mode;
use crate::sim::flayed::Bit;
use crate::sim::gloom;
use crate::sim::deck::{CARDS, Card, Deck, Wonder};
use crate::sim::otre::Act;
use crate::sim::outpost::{self, MIX};
use crate::sim::{throat, tumor};
use crate::sim::voxel::{Grid, hash3, mat};
use crate::sim::{Arm, BLAST, BURST, FLAME, Input, Out, SLUG, World as Sim};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Capturing, Screenshot, save_to_disk};
use bevy::time::TimeUpdateStrategy;
use bevy::window::WindowResolution;
use std::time::Duration;

#[derive(Resource)]
pub struct Script {
    name: String,
    dir: String,
    frame: u32,
    shots: Vec<u32>,
    end: u32,
}
impl Script {
    pub fn now(&self) -> u32 {
        self.frame
    }
}

/// Scene che seguono il giro vero del gioco; le altre partono nel loro mondo già pronto.
/// La scena `quadretti`: fotogrammi per folla, quanti prima che il tempo si fermi, quanti per ogni modo.
const CROWD: u32 = HUSH + TURN * 3;
const HUSH: u32 = 28;
const TURN: u32 = 55;
/// `--pixel 0|1|2`: pieni, solo sagome, spenti; di serie sagome e bordi dei pezzi grandi.
pub fn pixels() -> super::style::Pixels {
    use super::style::Pixels::*;
    let a: Vec<String> = std::env::args().collect();
    match a.iter().position(|x| x == "--pixel").and_then(|i| a.get(i + 1)).map(String::as_str) {
        Some("0") => Full,
        Some("2") => Off,
        Some("1") => Edges,
        _ => Parts,
    }
}
fn hush(s: Res<Script>, mut time: ResMut<Time<Virtual>>, mut pixels: ResMut<super::style::Pixels>) {
    use super::style::Pixels::*;
    if s.name != "quadretti" || s.frame < 300 {
        return;
    }
    let t = (s.frame - 300) % CROWD;
    if t < HUSH {
        time.unpause();
        *pixels = Edges;
    } else {
        time.pause();
        *pixels = [Edges, Parts, Off][((t - HUSH) / TURN) as usize];
    }
}
/// Quanti fotogrammi dura ogni arma nella scena `rastrelliera`.
const ARMED: u32 = 330;
const ROUND: u32 = 460;
/// Quali armi mostra, e in che ordine: tutte, o quelle numerate in `ARMI=4,5`.
/// Le riprese della scena `aureola`: 0-2 le tre Onde, 3 il Cappio. `GIRI=1,3` ne fa solo alcune.
fn turns() -> Vec<usize> {
    let some: Vec<usize> = std::env::var("GIRI").unwrap_or_default().split(',').filter_map(|k| k.trim().parse().ok()).collect();
    if some.is_empty() { vec![0, 3] } else { some }
}
fn armed() -> Vec<Arm> {
    let some = std::env::var("ARMI").unwrap_or_default();
    let some: Vec<Arm> = some.split(',').filter_map(|k| Arm::NEW.get(k.trim().parse::<usize>().ok()?).copied()).collect();
    if some.is_empty() { Arm::NEW.to_vec() } else { some }
}
const GAME: [&str; 38] = [
    "aureola",
    "rastrelliera",
    "dorato",
    "quadretti",
    "guerra",
    "tavolo",
    "creatura",
    "scavi",
    "tracce",
    "segnali",
    "tempo",
    "ali",
    "schianti",
    "regia",
    "doni",
    "grano",
    "confine",
    "biomi",
    "borgo",
    "luoghi",
    "arredi",
    "avamposti",
    "paesaggio",
    "suolo",
    "rilievo",
    "piedi",
    "scorte",
    "giri",
    "banco",
    "menu",
    "deposito",
    "lancio",
    "turno",
    "estrazione",
    "rapporto",
    "schermate",
    "interfaccia",
    "calma",
];
pub fn scene() -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == "--prova").and_then(|i| a.get(i + 1).cloned())
}
/// Un fotogramma ogni quanti: `--ogni n`, o quelli della scena.
fn spaced(plain: usize) -> usize {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == "--ogni").and_then(|i| a.get(i + 1)?.parse().ok()).unwrap_or(plain)
}
/// `--dispensa`: anche in una prova si prepara ciò che di solito si prepara dal menu.
pub fn pantry() -> bool {
    std::env::args().any(|a| a == "--dispensa")
}
pub fn running() -> bool {
    scene().is_some()
}
pub fn old() -> bool {
    scene().is_some_and(|s| !GAME.contains(&s.as_str()))
}

/// Stile chiesto con `--stile n`, per le prove; altrimenti il primo nuovo.
pub fn style() -> super::style::Style {
    let a: Vec<String> = std::env::args().collect();
    let n = a.iter().position(|x| x == "--stile").and_then(|i| a.get(i + 1)?.parse().ok());
    super::style::Style(n.unwrap_or(7).min(super::style::NAMES.len() - 1))
}

/// Forza del tratto, `--tratto n`.
pub fn pen() -> super::style::Pen {
    let a: Vec<String> = std::env::args().collect();
    let n = a.iter().position(|x| x == "--tratto").and_then(|i| a.get(i + 1)?.parse().ok());
    super::style::Pen(n.unwrap_or(0).min(super::style::PENS.len() - 1))
}

/// Colori a scala, filo di luce e fasce: `--tinte 0` li toglie, per i confronti.
pub fn tints() -> super::style::Tints {
    let a: Vec<String> = std::env::args().collect();
    super::style::Tints(a.iter().position(|x| x == "--tinte").and_then(|i| a.get(i + 1)).is_none_or(|n| n != "0"))
}

/// Nido da cui parte la scena `partita`, `--nido n`.
fn nest() -> usize {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == "--nido").and_then(|i| a.get(i + 1)?.parse().ok()).unwrap_or(0)
}

/// Quale parte di una scena lunga, `--parte n`.
pub fn part() -> u32 {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == "--parte").and_then(|i| a.get(i + 1)?.parse().ok()).unwrap_or(0)
}

/// La zona delle prove: `--seme n`, e `--bioma campagna|foresta|borgo`.
pub fn zone() -> crate::sim::shift::Zone {
    use crate::sim::{scape::Biome, shift::Zone};
    let a: Vec<String> = std::env::args().collect();
    let after = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1));
    let seed = after("--seme").and_then(|s| s.parse().ok()).unwrap_or(3);
    let named = |s: &String| Biome::ALL.into_iter().find(|b| b.name().to_lowercase() == *s);
    let biome = after("--bioma").and_then(named).unwrap_or(Biome::ALL[seed as usize % 3]);
    if after("--prova").is_some_and(|s| s == "creatura") { Zone::hunt(seed, biome) } else { Zone::of(seed, biome) }
}

/// Fotogrammi su ogni veduta della scena `creatura`: servono a farne le mesh.
const PAUSE: u32 = 60;
/// Una ripresa della scena `creatura`, e quanti fotogrammi dura.
enum Take {
    /// La telecamera va da un punto all'altro, e così il suo bersaglio.
    Dolly([Vec3; 2], [Vec3; 2]),
    /// Chi gioca corre di punto in punto, con la sua telecamera.
    Run(Vec<Vec3>),
    /// Chi gioca spara da fermo.
    Fire(Vec3, Vec3),
    /// Lei muore, vista da fuori.
    Die([Vec3; 2], [Vec3; 2]),
}
use Take::*;
use crate::sim::anatomy::{Anatomy, Duct, Hall, Organ};
fn hall(plan: &Anatomy, o: Organ) -> (usize, Hall) {
    let k = plan.halls.iter().position(|h| h.organ == o).unwrap();
    (k, plan.halls[k])
}
/// Da dove si guarda una sala: di fronte alla sua gola più grossa, o al suo centro.
fn within(plan: &Anatomy, o: Organ) -> [Vec3; 2] {
    let (k, h) = hall(plan, o);
    let side = plan.brood.iter().find(|b| b.0 == k).map_or(0.6, |b| b.1);
    let d = vec3(side.cos(), 0.0, side.sin());
    let back = [0.62, 0.45, 0.3, 0.75].into_iter().find(|t| {
        let p = h.at - d * h.r * t;
        plan.pillars.iter().all(|c| c.0 != k || c.1.distance(vec2(p.x, p.z)) > 5.0)
    });
    [h.at - d * h.r * back.unwrap_or(0.1), h.at + d * h.r * 0.5 + Vec3::Y * h.high * 0.30]
}
/// Le riprese del filmato, che dentro cambiano strada con la creatura. Le durate sono per `--svelto --ogni 1`.
fn takes(plan: &Anatomy) -> Vec<(Take, u32)> {
    let gullet = &plan.guts[0].line;
    let mid = gullet.len() / 2;
    let [stomach, throat] = within(plan, Organ::Stomach);
    let [womb, nest] = within(plan, Organ::Womb);
    let h = hall(plan, Organ::Heart).1;
    let heart = h.at + (h.at - plan.heart.0).with_y(0.0).normalize_or(Vec3::X) * h.r * 0.8;
    vec![
        (Dolly([vec3(-62.0, 17.0, -176.0), vec3(-44.0, 15.0, -180.0)], [vec3(0.0, 24.0, -90.0), vec3(0.0, 24.0, -100.0)]), 90),
        (Dolly([vec3(-150.0, 9.0, 50.0), vec3(-150.0, 10.0, 25.0)], [vec3(-20.0, 26.0, 10.0), vec3(-20.0, 28.0, -5.0)]), 80),
        (Run([&[vec3(0.0, 0.0, -170.0)], &gullet[..4]].concat()), 110),
        (Run(gullet[mid - 2..].to_vec()), 110),
        (Fire(stomach, throat), 110),
        (Dolly([womb + Vec3::Y * 3.0, womb.lerp(nest, 0.25) + Vec3::Y * 3.0], [nest, nest]), 70),
        (Fire(heart, plan.heart.0), 100),
        (Die([vec3(-120.0, 10.0, -130.0), vec3(-126.0, 12.0, -134.0)], [vec3(0.0, 30.0, -40.0), vec3(0.0, 20.0, -40.0)]), 160),
    ]
}
/// Un branco attorno a `at`, che guarda verso `dir`.
fn ambush(sim: &mut Sim, at: Vec3, dir: Vec3) {
    for i in 0..9 {
        let a = i as f32 * 2.4;
        let at = sim.soil.on(at + vec3(a.cos(), 0.4, a.sin()) * 1.6 * (i as f32).sqrt());
        let yaw = (-dir.x).atan2(-dir.z);
        if i % 4 == 1 { sim.spawn_flayed(at, yaw, Mode::Fight) } else { _ = sim.spawn_flea(at, yaw, Mode::Fight) }
    }
}
/// Le vedute ferme: occhio e bersaglio nelle misure del disegno (davanti è -z), e se l'occhio sta ad altezza d'uomo.
const HULK: u32 = 18;
fn sights(plan: &Anatomy) -> Vec<(Vec3, Vec3, bool)> {
    let gut = |k: usize, t: f32| {
        let l = &plan.guts[k].line;
        let i = ((l.len() - 3) as f32 * t) as usize;
        (l[i], l[i + 2] + Vec3::Y * 3.0, true)
    };
    let kind = |d: Duct| plan.guts.iter().position(|g| g.kind == d).unwrap();
    let mut all = vec![
        (vec3(-120.0, 0.0, -215.0), vec3(0.0, 28.0, -50.0), true),
        (vec3(-240.0, 45.0, 10.0), vec3(0.0, 24.0, 14.0), false),
        (vec3(-46.0, 16.0, -168.0), vec3(0.0, 17.0, -104.0), false),
        (vec3(14.0, 0.0, -172.0), vec3(0.0, 20.0, -106.0), true),
        (vec3(-70.0, 22.0, -122.0), vec3(0.0, 20.0, -100.0), false),
        (vec3(110.0, 70.0, 190.0), vec3(0.0, 24.0, 10.0), false),
        (vec3(-34.0, 88.0, 74.0), vec3(0.0, 56.0, -14.0), false),
        (vec3(-88.0, 26.0, -92.0), vec3(-30.0, 25.0, -42.0), false),
        gut(0, 0.14),
        gut(0, 0.6),
        gut(kind(Duct::Windpipe), 0.5),
        gut(kind(Duct::Vein), 0.4),
    ];
    for o in [Organ::Stomach, Organ::Lung, Organ::Liver, Organ::Bowel, Organ::Womb] {
        let [eye, to] = within(plan, o);
        all.push((eye, to, true));
    }
    let h = hall(plan, Organ::Heart).1;
    all.push((h.at + (h.at - plan.heart.0).with_y(0.0).normalize_or(Vec3::X) * h.r * 0.8, plan.heart.0, true));
    all
}
/// I momenti della scena `regia` che dicono di più: fermo, passo, corsa, giro, di lato, Caldaia, Punzone, Raschiatoio, salto.
const REGIA: [u32; 12] = [20, 90, 170, 215, 282, 350, 440, 500, 570, 640, 690, 760];
/// Fotogrammi su ogni veduta della scena `biomi`: bastano a far crescere il campo attorno.
const STAY: u32 = 20;
/// Lo stesso filmando: chi gioca corre avanti, e dall'alto si vola.
const TAKE: u32 = 60;
/// Quali posti si filmano, bioma per bioma.
const REEL: [[usize; 6]; 3] = [[0, 2, 5, 6, 8, 9], [1, 3, 2, 5, 7, 9], [1, 2, 4, 0, 6, 9]];
/// I posti da guardare in un bioma: occhio e verso.
pub(super) fn stops(sim: &Sim, zone: &crate::sim::shift::Zone) -> Vec<(Vec3, Vec3)> {
    use crate::sim::flora::Kind;
    use crate::sim::meadow::Crop;
    use crate::sim::scape::{Biome, along};
    let plan = zone.plan();
    let ground = |p: Vec2| sim.soil.on(vec3(p.x, 0.0, p.y));
    let foul = |p: Vec2| zone.nests.iter().map(|n| n.at.distance(p)).fold(f32::MAX, f32::min);
    let up = |p: Vec2, d: Vec2, h: f32, tilt: f32| (ground(p) + Vec3::Y * h, vec3(d.x, tilt, d.y).normalize());
    let road = |k: usize, s: f32| {
        let good = plan.roads.iter().filter(|r| r.line.len() > 6 && r.wide < 16.0);
        let mut good: Vec<_> = good.map(|r| along(&r.line, 4.0)).collect();
        good.sort_by_key(|l| std::cmp::Reverse(l.len()));
        let l = &good[k % good.len()];
        l[((l.len() - 1) as f32 * s) as usize]
    };
    let plot = |c: Crop, back: f32, h: f32, tilt: f32| {
        let mid = |e: &Vec<Vec2>| e.iter().sum::<Vec2>() / e.len() as f32;
        let best = plan.plots.iter().filter(|p| p.crop == c && gloom::depth(mid(&p.edge)) < -60.0).max_by(|a, b| foul(mid(&a.edge)).min(170.0).total_cmp(&foul(mid(&b.edge)).min(170.0)));
        let p = best.unwrap_or(&plan.plots[0]);
        let d = Vec2::from_angle(p.run);
        up(mid(&p.edge) - d * back, d, h, tilt)
    };
    let item = |f: &dyn Fn(Kind) -> bool, off: Vec2, h: f32, tilt: f32| {
        let far = |i: &&crate::sim::scape::Item| f(i.kind) && gloom::depth(i.at) < -60.0;
        let i = plan.items.iter().filter(far).max_by(|a, b| foul(a.at).min(120.0).total_cmp(&foul(b.at).min(120.0))).unwrap_or(&plan.items[0]);
        let o = Vec2::from_angle(-i.turn).rotate(off);
        up(i.at + o, -o.normalize(), h, tilt)
    };
    let high = |p: Vec2, d: Vec2| up(p, d, 24.0, -0.28);
    match zone.biome {
        Biome::Fields => {
            let ((a, d), (b, e)) = (road(0, 0.4), road(1, 0.55));
            vec![
                up(a, d, 2.6, 0.02),
                plot(Crop::Wheat, 12.0, 2.4, -0.02),
                plot(Crop::Sun, 8.0, 2.5, 0.0),
                plot(Crop::Corn, 8.0, 2.4, 0.02),
                plot(Crop::Vine, 10.0, 2.5, -0.02),
                item(&|k| matches!(k, Kind::Farm(_)), vec2(9.0, 21.0), 2.6, 0.06),
                item(&|k| matches!(k, Kind::Barn(_)), vec2(4.0, 13.0), 2.4, 0.08),
                plot(Crop::Stubble, 16.0, 2.6, 0.0),
                plan.water.first().map_or(up(b, e, 2.6, 0.0), |w| {
                    let (p, d) = along(&w.line, 3.0)[8];
                    up(p, d, 2.6, -0.06)
                }),
                high(a, d),
                high(b, e),
                item(&|k| k == Kind::Olive, vec2(4.0, 11.0), 2.4, 0.0),
            ]
        }
        Biome::Wood => {
            let w = |k: usize, s: f32| {
                let l = along(&plan.water[k].line, 3.0);
                l[((l.len() - 1) as f32 * s) as usize]
            };
            let near = zone.nests[1];
            let ((a, d), (b, e), (c, g), (p, q)) = (road(0, 0.4), road(2, 0.6), w(1, 0.4), w(1, 0.7));
            vec![
                up(a, d, 2.6, 0.04),
                up(b, e, 2.6, 0.04),
                up(c, g, 2.8, 0.0),
                item(&|k| k == Kind::Elder, vec2(5.0, 17.0), 2.4, 0.22),
                item(&|k| k == Kind::Fir, vec2(3.0, 9.0), 2.4, 0.08),
                item(&|k| k == Kind::Beech, vec2(4.0, 9.0), 2.4, 0.08),
                item(&|k| k == Kind::Log, vec2(3.0, 7.0), 2.2, 0.0),
                up(near.at + near.dir * (near.kind.plan().reach() + 34.0), -near.dir, 2.8, 0.0),
                item(&|k| k == Kind::Mossy, vec2(3.0, 8.0), 2.2, 0.0),
                high(a, d),
                up(p, q, 2.8, 0.0),
                item(&|k| k == Kind::Rust, vec2(3.0, 9.0), 2.4, 0.08),
            ]
        }
        Biome::Town => {
            let c = plan.town.unwrap();
            let church = plan.items.iter().find(|i| matches!(i.kind, Kind::Church(_))).map_or(Vec2::X, |i| (i.at - c).normalize());
            let mut ways = plan.roads.iter().filter(|r| r.skin == mat::COBBLE && r.wide < 16.0);
            let ray = along(&ways.next().unwrap().line, 3.0);
            let rings: Vec<_> = ways.skip(7).collect();
            let ring = |k: usize| along(&rings[k % rings.len()].line, 3.0)[2];
            vec![
                up(c - church * 21.0, church, 2.6, 0.18),
                up(c + church * 12.0, -church, 2.6, 0.06),
                up(ray[6].0, ray[6].1, 2.5, 0.06),
                up(ray[ray.len() / 2].0, -ray[ray.len() / 2].1, 2.5, 0.10),
                up(ring(2).0, ring(2).1, 2.5, 0.06),
                up(ring(11).0, ring(11).1, 2.5, 0.06),
                up(ring(20).0, ring(20).1, 2.5, 0.06),
                item(&|k| matches!(k, Kind::Belfry(_)), vec2(6.0, 17.0), 2.4, 0.25),
                up(ray.last().unwrap().0, -ray.last().unwrap().1, 2.8, 0.05),
                up(c - church * 70.0, church, 26.0, -0.25),
                item(&|k| k == Kind::Olive, vec2(3.0, 8.0), 2.4, 0.0),
                item(&|k| k.home().is_some_and(|d| d.fall.is_some()), vec2(3.0, 9.0), 2.4, 0.12),
            ]
        }
    }
}

/// Il miracolo della scena `miracoli`, scelto con `--nido n`: il numero è il suo posto in `CARDS`.
fn casts() -> &'static Card {
    &CARDS[nest() % CARDS.len()]
}

/// Scena `mostra`: i miracoli uno dopo l'altro sullo stesso prato, ognuno da capo. `--elenco 2,3,4` ne sceglie alcuni,
/// `--fianco` li guarda di lato, `--addosso` e `--muso` da vicino e da vicinissimo; `--vivi`: i nemici attaccano.
const CLICK: u32 = 34;
/// Quanti fotogrammi ha ogni miracolo: `--passo n`.
fn show() -> u32 {
    static N: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *N.get_or_init(|| {
        let a: Vec<String> = std::env::args().collect();
        a.iter().position(|x| x == "--passo").and_then(|i| a.get(i + 1)?.parse().ok()).unwrap_or(190)
    })
}
fn shown() -> Vec<usize> {
    let a: Vec<String> = std::env::args().collect();
    let own = a.iter().position(|x| x == "--elenco").and_then(|i| a.get(i + 1));
    own.map_or((0..CARDS.len()).collect(), |l| l.split(',').filter_map(|n| n.parse().ok()).collect())
}
/// `--conti`: quanti foglietti disegnano gli effetti e quanto costano, a ogni fotogramma.
pub fn tally() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::args().any(|a| a == "--conti"))
}
/// `--oro`: la scena `mostra` coi miracoli trasformati, e molti più nemici sparsi attorno.
fn gilt() -> bool {
    std::env::args().any(|a| a == "--oro")
}
/// I fotogrammi da salvare, contati dal clic.
fn moments(k: u32) -> Vec<u32> {
    use crate::sim::deck::Wonder::*;
    let a: Vec<String> = std::env::args().collect();
    if let Some(l) = a.iter().position(|x| x == "--istanti").and_then(|i| a.get(i + 1)) {
        // anche prima del clic: `--istanti -12,4`
        return l.split(',').filter_map(|n| n.parse::<i32>().ok()).map(|n| n as u32).collect();
    }
    match CARDS[shown()[k as usize]].wonder {
        Rubble => vec![4, 20, 40, 60, 84, 92, 100, 112, 130],
        Dive => vec![4, 14, 26, 50, 78, 92, 98, 104, 120],
        Pillar => vec![4, 12, 24, 34, 38, 42, 48, 58, 80],
        Crows | Locusts | Tares | Stigmata | Blood => vec![4, 12, 18, 24, 32, 45, 65, 90, 130],
        _ => vec![4, 9, 14, 20, 27, 35, 48, 70, 110],
    }
}
/// Il prato della mostra, con addosso chi serve a far vedere quel miracolo.
fn stage(k: usize) -> Sim {
    use crate::sim::deck::Wonder::*;
    let mut s = Sim::new(1);
    let w = CARDS[k].wonder;
    s.players[0].pos = vec3(-6.0, 0.0, 10.0);
    s.players[0].prev = s.players[0].pos;
    let far = if matches!(w, Shield | Blood | Rush) { 5.5 } else { 0.0 };
    let alive = std::env::args().any(|a| a == "--vivi");
    let mode = if alive || matches!(w, Shield | Blood | Tares | Circle) { Mode::Fight } else { Mode::Dummy };
    for (x, z) in [(-6.0, -2.0), (-8.6, -2.6), (-3.3, -1.6), (-6.8, -5.0), (-4.6, -4.6)] {
        s.spawn_flayed(vec3(x, 0.0, z + far), std::f32::consts::PI, mode);
    }
    for (x, z) in [(-7.4, 0.4), (-5.0, 0.6), (-2.2, -3.8), (-9.4, -4.4)] {
        s.spawn_flea(vec3(x, 0.0, z + far), std::f32::consts::PI, mode);
    }
    if gilt() {
        s.players[0].halo.gifts = crate::sim::plus::Gifts::all();
        for n in 0..26 {
            let (turn, r) = (n as f32 * 2.4, 4.0 + 3.4 * (n as f32).sqrt());
            let at = vec3(-6.0 + r * turn.cos(), 0.0, -7.0 + far + r * turn.sin());
            // nessuno addosso a chi lancia, se non serve
            if at.distance(s.players[0].pos) > 4.5 {
                s.spawn_flayed(at, turn, mode);
            }
        }
    }
    // `--branco n`: altre pulci tutt'attorno al bersaglio
    let a: Vec<String> = std::env::args().collect();
    let more = a.iter().position(|x| x == "--branco").and_then(|i| a.get(i + 1)?.parse().ok()).unwrap_or(0);
    for n in 0..more {
        let (turn, r) = (n as f32 * 2.4, 1.2 + 0.62 * (n as f32).sqrt());
        s.spawn_flea(vec3(-6.0 + r * turn.cos(), 0.0, (-2.0 + far + r * turn.sin()).min(7.0)), turn, mode);
    }
    s
}

/// Un posto sgombro di piante in mezzo al terreno `m`, e da che parte guardarlo: contro il sole ma di lato.
fn plain(sim: &Sim, m: u8, sun: Vec3) -> (Vec3, Vec3) {
    use crate::sim::soil::{GRAIN, HALF, PATCHES};
    let clear = |i: usize, r: i32| {
        let (x, z) = ((i % PATCHES) as i32, (i / PATCHES) as i32);
        (-r..=r).step_by(2).all(|a| {
            (-r..=r).step_by(2).all(|b| {
                let (x, z) = (x + a, z + b);
                let j = (x + z * PATCHES as i32) as usize;
                sim.soil.paint.get(j).is_some_and(|p| p[0] == m) && sim.meadow.cells.get(j).is_none_or(|c| *c == 0)
            })
        })
    };
    let all: Vec<usize> = (0..sim.soil.paint.len()).step_by(97).filter(|i| sim.soil.paint[*i][0] == m).collect();
    let i = [14, 8, 4, 2, 0].iter().find_map(|r| all.iter().skip(all.len() / 3).find(|i| clear(**i, *r))).copied().unwrap_or(0);
    let at = vec2((i % PATCHES) as f32, (i / PATCHES) as f32) * GRAIN - HALF;
    (sim.soil.on(vec3(at.x, 0.0, at.y)), Quat::from_rotation_y(0.9) * sun.with_y(0.0).normalize())
}
/// Inquadrature della scena `nidi`: nido, stanza (o soglia, o dall'alto), angolo da cui si guarda.
fn spots() -> Vec<(usize, Spot, f32)> {
    let rooms = [(0, 7), (1, 4), (2, 3)];
    let inside = rooms.into_iter().flat_map(|(n, all)| {
        let first = [(n, Spot::Above, 0.0), (n, Spot::Door, 0.0)];
        first.into_iter().chain((0..all).map(move |k| (n, Spot::Room(k), 40.0 + 100.0 * k as f32)))
    });
    // una alla volta: `--nido n`
    inside.filter(|s| s.0 == nest()).collect()
}
#[derive(Clone, Copy)]
enum Spot {
    Above,
    Door,
    Room(usize),
}

/// Finestra; `--righe n` la rimpicciolisce per immagini di controllo più veloci.
pub fn size() -> WindowResolution {
    let a: Vec<String> = std::env::args().collect();
    let n: u32 = a.iter().position(|x| x == "--righe").and_then(|i| a.get(i + 1)?.parse().ok()).unwrap_or(900);
    WindowResolution::new(n * 16 / 9, n)
}
/// Metri dal confine a cui si ferma la scena "confine"; all'ultimo ci si corre dentro.
const FROM: [f32; 6] = [140.0, 90.0, 55.0, 28.0, 10.0, 1.0];

pub fn film() -> Option<u32> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == "--film").and_then(|i| a.get(i + 1)?.parse().ok())
}
/// Il posto chiesto con `--nido`, o `k`.
fn nest_or(k: usize) -> usize {
    if std::env::args().any(|a| a == "--nido") { nest() } else { k }
}
/// Si gira senza HUD: nei filmati, a meno di chiederlo con `--scritte`, o in ogni scena con `--nudo`.
pub fn bare() -> bool {
    std::env::args().any(|a| a == "--nudo") || film().is_some() && !std::env::args().any(|a| a == "--scritte")
}
/// `--pigro ms`: ogni superficie fatta in sottofondo ci mette almeno tanto.
pub fn lazy() -> u64 {
    static MS: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *MS.get_or_init(|| {
        let a: Vec<String> = std::env::args().collect();
        a.iter().position(|x| x == "--pigro").and_then(|i| a.get(i + 1)?.parse().ok()).unwrap_or(0)
    })
}
/// `--da n`: il primo fotogramma da filmare.
fn from() -> u32 {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == "--da").and_then(|i| a.get(i + 1)?.parse().ok()).unwrap_or(0) / 2 * 2
}
/// `--svelto`: ogni fotogramma disegnato vale un trentesimo di secondo. Con `--ogni 1` un video costa la metà.
pub fn brisk() -> bool {
    std::env::args().any(|a| a == "--svelto")
}
/// `--ogni n`: quanti fotogrammi saltare; di solito due, così un video va a trenta al secondo.
fn every() -> usize {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == "--ogni").and_then(|i| a.get(i + 1)?.parse().ok()).unwrap_or(2)
}
impl Script {
    /// Dove scrivere il sonoro, e se è ora.
    pub fn reel(&self) -> (String, bool) {
        (format!("{}/{}.wav", self.dir, self.name), self.frame == self.end)
    }
}

pub fn from_args() -> Option<Script> {
    let a: Vec<String> = std::env::args().collect();
    let i = a.iter().position(|x| x == "--prova")?;
    let name = a.get(i + 1)?.clone();
    let dir = a.get(i + 2).cloned().unwrap_or(".".into());
    let shots: Vec<u32> = match name.as_str() {
        "vista" => vec![32, 60],
        // nemici fermi a sei distanze e camera lentissima: prima gira, poi si sposta. Serve a contare i pixel che ballano
        "tremolio" => (40..64).chain(80..104).collect(),
        // la camera gira piano: due fotogrammi vicini a tre distanze, per misurare lo sfarfallio
        "giro" => vec![60, 61, 62, 63, 90, 91, 92, 93, 120, 121, 122, 123],
        // le animazioni di chi gioca, un filmato per `--nido n`; un fotogramma ogni `--ogni n`
        "moto" => {
            (30..=if nest() == 14 { 555 } else { 330 }).step_by(spaced(10)).collect()
        }
        "angelo" => vec![60, 66, 72, 78, 84, 90, 96, 102],
        // il modello dell'angelo da ogni lato, fermo, poi da vicino
        "corazza" => (1..=8).map(|k| 40 + k * 6).collect(),
        // il personaggio: fermo da ogni lato, come si vede in gioco, un ciclo di corsa, di lato, in salto, colpo d'ala,
        // le altre armi, in prima persona
        "figura" => {
            vec![40, 46, 52, 58, 100, 104, 108, 112, 116, 120, 126, 156, 184, 212, 218, 226, 262, 270, 310, 330]
        }
        "campo" => vec![40, 46],
        // il campione realista (`--reale 0..3`): scorticato, angelo, casa e albero, da vicino e da lontano
        "campione" if a_schiera().is_some() => vec![14],
        "campione" if a_nuove() => (0..18).map(|k| 40 + 5 * k).collect(),
        "campione" if a.iter().any(|x| x == "--opera") => (0..4 * a_opera().len() as u32).filter(|k| k % 4 == 0 || a_occhio().is_none()).map(|k| 40 + 4 * k).collect(),
        "campione" if a.iter().any(|x| x == "--ferite" || x == "--crollate") => vec![40, 50, 60, 70],
        "campione" if a.iter().any(|x| x == "--alberi") => (0..GROVE.len() as u32).map(|k| 40 + 10 * k).collect(),
        "campione" if a.iter().any(|x| x == "--armi") => (0..IRONS.len() as u32).map(|k| 40 + 5 * k).collect(),
        "campione" if a.iter().any(|x| x == "--reliquie") => (0..RELICS.len() as u32).map(|k| 18 + 3 * k).collect(),
        "campione" if a.iter().any(|x| x == "--mantice") => (0..MANTICI.len() as u32).map(|k| 40 + 10 * k).collect(),
        "campione" if a.iter().any(|x| x == "--macina") => (0..MACINE.len() as u32).map(|k| 40 + 10 * k).collect(),
        "campione" if a.iter().any(|x| x == "--aquilone") => (0..KITES.len() as u32).map(|k| 40 + 10 * k).collect(),
        "campione" if a.iter().any(|x| x == "--razze" || x == "--bestie") => {
            let only: Option<Vec<u32>> = a.iter().position(|x| x == "--solo").and_then(|i| Some(a.get(i + 1)?.split(',').filter_map(|x| x.parse().ok()).collect()));
            let n = if a.iter().any(|x| x == "--razze") { BREEDS.len() } else { BEASTS.len() };
            (0..n as u32).filter(|k| only.as_ref().is_none_or(|o| o.contains(k))).map(|k| 40 + 10 * k).collect()
        }
        "campione" => (0..SAMPLE.len() as u32).filter(|k| !a.iter().any(|x| x == "--nido") || nest() as u32 == *k).map(|k| 40 + 10 * k).collect(),
        "quadro" => vec![44, 50, 56, 62],
        // fermo, raffica addosso, esplosivo, subito dopo
        "effetti" => vec![4, 9, 21],
        "frana" => vec![34, 60, 88, 110, 130, 150, 170, 200, 240, 280, 330, 400],
        "scoppi" | "scoppiprato" => [2, 5, 10, 18, 30, 50, 80, 130].map(|k| 40 + k).to_vec(),
        // i punti deboli da vicino: scorticato, rigattiere, portale
        "pustole" if a_occhio().is_some() => vec![70],
        "pustole" => vec![6, 9, 12],
        "rotture" => vec![50, 100, 108, 114, 150],
        // il teschio gigante di un nido, colpito mentre cade: con `--pigro ms` le superfici tardano come su un computer vero
        "cranio" => (24..96).step_by(2).collect(),
        "crolli" => vec![60, 130, 220, 226],
        "sabbia" => vec![60, 100],
        "scorticato" => vec![48, 54, 60, 66, 72],
        "corsa" => (60..150).step_by(6).collect(),
        "moncone" => (70..220).step_by(10).collect(),
        "branco" => (60..200).step_by(10).collect(),
        // una strage sempre nello stesso punto: la carne si ammucchia
        "mucchio" => vec![200, 400, 600, 760, 900],
        // un gruppo che pascola, si accorge di chi gioca, e poi decide ognuno per sé
        // lo scatto: tre di fila attraverso un branco, poi due verso l'alto; con `-fuori` si guarda da lontano
        "scatto" | "scatto-fuori" => (30..190).chain(420..580).step_by(spaced(2)).collect(),
        "caccia" => (6..960).step_by(4).collect(),
        // zampe spezzate, corpo consumato: lo stesso branco, ridotto male
        "feriti" => (62..720).step_by(4).collect(),
        // il Rigattiere corazzato vede chi gioca, avverte e gli scaglia i pezzi
        "sassata" => (6..600).step_by(4).collect(),
        // trenta visti da chi gioca, che spara e arretra; e duecento dall'alto
        "orda" => (30..1050).step_by(4).collect(),
        "centinaia" => (30..780).step_by(6).collect(),
        // un otre abbattuto in volo, poi uno che arriva al nido e l'orda che ne esce; senza nidi, la bomba
        // in mezzo si salta il tempo in cui l'orda si allarga nella foschia
        "macina" | "mantice" => (30..2400).step_by(spaced(60)).collect(),
        "aquilone" => (30..2400).step_by(spaced(60)).collect(),
        "otre" => (30..1140).chain(3290..4190).step_by(spaced(5)).collect(),
        // il corpo da vicino, da sgonfio a teso
        "pustola" => vec![40, 70, 100, 130, 160, 190],
        "bomba" => (120..740).step_by(spaced(4)).collect(),
        // chi gioca sta in alto e lo raggiungono: `--nido 0` una casa, 1 una parete di terra, 2 un albero, 3 una chiesa
        "scala" => (20..900).step_by(spaced(5)).collect(),
        "sterminio" => vec![40, 100, 160, 220, 280, 340],
        "pulce" => vec![48, 54, 60, 66, 72],
        "sciame" => vec![150, 180, 210, 240, 270, 296, 310, 330],
        "rito" => vec![130, 240, 300, 360, 400],
        "portale" => {
            vec![60, 80, 100, 120, 140, 160, 178, 186, 200, 262]
        }
        "scoppio" => vec![34, 60, 74, 88, 98, 108, 112, 116, 120, 126, 132, 140],
        "palo" => (70..150).step_by(7).collect(),
        "rigattiere" => vec![48, 54, 60, 66, 72, 78],
        "raccolta" => (40..300).step_by(10).collect(),
        // l'ossario: gole chiuse una dopo l'altra, arterie flosce, purificazione
        "nido" => vec![30, 70, 110, 200, 225, 260, 330, 480],
        // ogni nido dall'alto, dalla soglia e stanza per stanza
        "nidi" => (0..spots().len() as u32).map(|k| 20 + 6 * k).collect(),
        // le tre taglie: chiuse, il conato, aperte, la nascita, i petali che volano, il crollo
        "gole" => vec![20, 100, 118, 126, 140, 160, 180, 200, 262, 310, 330, 360],
        // una partita vera e lunga: serve a scoprire i crash, le immagini sono un di più
        "partita" => vec![400, 800, 1300, 1700],
        // le reazioni: raffica e lama sullo scorticato, lama sulla pulce, Punzone sul rigattiere
        "reazioni" => vec![30, 34, 37, 40, 44, 92, 96, 100, 106, 160, 163, 166, 170, 176],
        "armi" => vec![20, 30, 40, 50, 60, 70],
        // falciata, leva, colpo d'ala
        "raschia" => vec![30, 36, 44, 70, 76, 86, 110, 116, 122, 130],
        "spinta" => vec![140, 150, 160, 170, 220, 230, 238],
        "caldaia" => vec![100, 204, 214, 222, 234, 264],
        "gioco" => vec![90, 150, 210, 240, 300],
        "corazza" => vec![48, 54, 60, 66, 72, 110, 140, 160, 180, 200, 220, 240],
        // il menu, le opzioni, la pausa nel deposito
        // `--parte 1/2/3`: una guerra già cominciata, col suo racconto
        "guerra" if part() > 0 => (2..34).map(|k| k * 30).collect(),
        "guerra" => vec![60, 90, 120, 200, 240, 280, 345, 450, 490, 520, 600, 640, 690, 740, 760, 772, 784, 800],
        "tavolo" => vec![100, 130, 230, 262, 300, 330, 350, 400, 440, 470, 560, 640, 760, 780, 820],
        "menu" => vec![40, 70, 160],
        // gli arredi del deposito, uno per volta, da vicino
        "arredi" => vec![90, 100, 110, 120, 130, 140, 150, 160, 170],
        // le quattro postazioni, poi la zona cambiata, poi l'arrivo dalla botola
        "deposito" => vec![90, 120, 150, 180, 210, 240, 270],
        // la caduta, il cielo della zona, il cratere, e la zona dall'alto
        "lancio" => vec![70, 100, 140, 235, 275, 320, 350, 380],
        // una partita vera col bot, nido dopo nido
        "turno" => vec![420, 600, 800, 1400, 2300, 3200],
        // una cassa chiusa e aperta, poi la stazione che cade e si svuota
        // un posto per tipo, e due vedute del terreno aperto
        "avamposti" => (0..MIX.len() as u32 + 2).map(|k| 312 + 12 * k).collect(),
        // il nido dorato da lontano, alla soglia, chiuso; poi la stazione che offre e la scelta fatta
        "dorato" => vec![325, 420, 480, 640, 1120, 1180],
        "scorte" => vec![280, 300, 506, 526, 545, 600, 640],
        "estrazione" => vec![270, 330, 700, 900],
        "rapporto" => vec![300],
        // l'altare, poi il foglio di scelta prima e dopo qualche cambio
        "banco" => vec![40, 60, 90],
        // un miracolo, scelto con `--nido n`: l'aureola che si stringe, il lancio, ciò che resta
        // la Mano in una zona vera: da chi la chiama, poi di fianco
        "miracolare" => vec![70, 120, 175, 300, 345, 395, 460, 530, 560, 590, 620, 665, 725, 800, 900, 990, 1010, 1060],
        "lazzaro" | "lazzarolato" => vec![30, 70, 100, 140, 168, 185, 200, 215, 235, 330, 360, 372, 384, 396, 408, 420, 440, 480],
        "carro" | "carrolato" => vec![44, 56, 64, 74, 82, 90, 98, 106, 116, 126, 140, 170],
        "organo" => vec![160, 190, 215, 230, 245, 260, 275, 300],
        "organolato" => vec![50, 70, 90, 104, 116, 130, 145, 160],
        "stella" | "stellalato" => vec![60, 200, 270, 310, 325, 334, 338, 341, 346, 355, 370, 400, 450, 520],
        "mano" | "manolato" => vec![110, 160, 171, 176, 186, 205, 225, 250, 290],
        "mostra" => (0..shown().len() as u32).flat_map(|k| moments(k).into_iter().map(move |m| (k * show() + CLICK).wrapping_add(m))).collect(),
        "miracoli" => vec![14, 22, 32, 44, 54, 57, 60, 64, 70, 80, 95, 120, 160],
        "pezzi" => vec![40],
        // tutti i fogli, uno ogni 20 fotogrammi (vedi `SHEETS`)
        "schermate" => {
            // l'ultimo è il rapporto: si aspetta che i numeri finiscano di salire
            let last = SHEETS.len() as u32 - 1;
            // `--nido n` parte dal foglio n: gli altri scorrono senza immagini
            let first = if a.iter().any(|x| x == "--nido") { nest() as u32 } else { 0 };
            (first.min(last)..=last).map(|k| 58 + 20 * k + if k == last { 80 } else { 0 }).collect()
        }
        // l'HUD in zona: arrivo, montacarichi chiamato, nido, mischia, mappa, vita bassa, aureola, reperto, caduta
        "calma" => vec![860],
        "interfaccia" => vec![150, 255, 268, 320, 380, 420, 440, 470, 500, 530, 575],
        "giri" => vec![1_000_000],
        // i pezzi dell'interfaccia, uno per immagine, su un verde da togliere (vedi `forge`)
        "ferri" => {
            let one = a.iter().any(|x| x == "--nido").then(|| nest() as u32);
            (0..super::forge::LIST.len() as u32).filter(|k| one.is_none_or(|n| n == *k)).map(|k| 20 + 4 * k).collect()
        }
        // si entra nel nido e lo si attraversa, stanza dopo stanza
        "volo" => (40..=400).collect(),
        // la zona vera sotto il suo cielo: verso il sole, verso la nuvola madre, dentro i nidi, dall'alto
        // la forma della mappa, sempre dagli stessi quattro posti
        // il cielo che cambia da un punto fermo: con `--passa --corri 900 --svelto` passano ore in pochi fotogrammi
        // tre istanti per ripresa
        "scavi" => {
            let mut from = 300;
            let part = |n: u32| {
                from += n;
                [n / 4, n * 3 / 5, n - 4].map(|t| from - n + t)
            };
            match a.iter().any(|x| x == "--nido").then(nest) {
                Some(k) => (0..8).map(|i| 304 + i * (SHOTS[k] - 8) / 7).collect(),
                None => SHOTS.into_iter().flat_map(part).collect(),
            }
        }
        "tracce" => (0..10).map(|k| 311 + 12 * k).collect(),
        "segnali" => (0..16).map(|k| 304 + 12 * k).collect(),
        "tempo" => (0..20).map(|k| 311 + 2 * k).collect(),
        "rilievo" => (0..4).map(|k| 311 + 12 * k).collect(),
        // il suolo dove è fatto in un certo modo per un motivo: `--nido` sceglie quale
        "suolo" => {
            let one = a.iter().any(|x| x == "--nido").then(|| nest() as u32);
            (0..8).filter(|k| one.is_none_or(|n| n == *k)).map(|k| 311 + 12 * k).collect()
        }
        // dove le strutture entrano nel terreno: casa, quercia, muretto, casa sulla strada, e gli stessi da lontano
        "piedi" => {
            let one = a.iter().any(|x| x == "--nido").then(|| nest() as u32);
            (0..8).filter(|k| one.is_none_or(|n| n == *k)).map(|k| 152 + 12 * k).collect()
        }
        "paesaggio" => {
            let one = a.iter().any(|x| x == "--nido").then(|| nest() as u32);
            (0..9).filter(|k| one.map_or(*k < 8, |n| n == *k)).map(|k| 312 + 12 * k).collect()
        }
        // la stessa folla ferma coi quadretti sulle sole sagome, anche sui pezzi, e spenti: un'immagine l'uno, poi lo sguardo gira
        "quadretti" => (0..if a.iter().any(|x| x == "--fuori") { 1 } else { 3 }).flat_map(|k| (0..3).flat_map(move |m| {
            let at = 300 + CROWD * k + HUSH + TURN * m;
            if film().is_some() { (at + 9..at + TURN).collect::<Vec<_>>() } else { vec![at + 9] }
        })).filter(|f| film().is_none_or(|n| *f <= n)).collect(),
        // si corre oltre il bordo della zona: il buio, le braccia, la morte, il ricambio
        "confine" => (0..FROM.len() as u32).map(|k| 324 + 26 * k).collect(),
        // il volo: si parte da fermi e si attraversa la zona cercando qualcosa da sfondare
        "ali" => (304..=700).step_by(12).collect(),
        // l'albero tagliato: in piedi, mentre cade, a terra
        "schianti" => (316..=640).step_by(spaced(36)).collect(),
        // un bioma (`--bioma`) posto per posto, ad altezza d'occhio e dall'alto
        // le case che servono: davanti a ciascuna, poi mentre la si usa
        "borgo" => (0..6).flat_map(|k| [330, 344, 372].map(|n| n + 90 * k)).collect(),
        "biomi" if a.iter().any(|x| x == "--scontro") => {
            // con `--nudo` c'è anche un filmato: avanza, spara, si gira
            (0..7).map(|k| 340 + 12 * k).collect()
        }
        "biomi" => {
            let one = a.iter().any(|x| x == "--nido").then(|| nest() as u32);
            (0..12).filter(|k| one.is_none_or(|n| n == *k)).map(|k| 300 + STAY * (k + 1) - 2).collect()
        }
        // la creatura enorme: da fuori, dal muso alla coda, poi sala per sala fino al nucleo
        "creatura" => {
            let one = a.iter().any(|x| x == "--nido").then(|| nest() as u32);
            (0..HULK).filter(|k| one.is_none_or(|n| n == *k)).map(|k| 300 + PAUSE * (k + 1) - 2).collect()
        }
        // i tre luoghi che ha solo il bioma scelto, girandoci attorno
        "luoghi" => {
            let one = a.iter().any(|x| x == "--nido").then(|| nest() as u32);
            (0..12).filter(|k| one.is_none_or(|n| n == k / 4)).map(|k| 330 + 20 * k).collect()
        }
        // ciò che si ottiene in un luogo unico: `--nido` sceglie quale, nel bioma scelto
        "doni" => vec![330, 350, 375, 400, 430, 460, 480, 500, 530, 560, 580, 600],
        // pulci e scorticati che arrivano nel grano, poi il Raschiatoio che lo falcia
        "grano" => (310..=600).step_by(24).collect(),
        // tutto ciò che si fa in terza persona, visto da chi gioca: per giudicare l'inquadratura
        // le nove armi nuove in prima persona, una dopo l'altra: vedi `armed`
        "aureola" => (0..turns().len() as u32).flat_map(|k| [70, 92, 100, 108, 118, 130, 150, 200].map(|t| 300 + k * ARMED + t)).collect(),
        "rastrelliera" => (0..armed().len() as u32).flat_map(|k| [90, 150, 260].map(|t| 300 + k * ARMED + t)).collect(),
        "regia" => REGIA.iter().map(|k| 300 + k).collect(),
        // il cielo tutto intorno, scelto con `--cielo`: decine l'ora, unità il tempo
        "cielo" => (0..6).map(|k| 14 + 6 * k).collect(),
        _ => vec![30],
    };
    // `--film n`: un fotogramma sì e uno no fino a n, e il sonoro in un file accanto
    // `--scatti 60,235`: solo questi fotogrammi, al posto di quelli della scena
    let own = a.iter().position(|x| x == "--scatti").and_then(|i| a.get(i + 1));
    let shots = own.map_or(shots, |l| l.split(',').filter_map(|n| n.parse().ok()).collect());
    let shots = film().map_or(shots, |n| (from().max(4)..=n).step_by(every()).collect());
    let end = shots.last().unwrap() + 8;
    Some(Script { name, dir, frame: 0, shots, end })
}

pub fn plugin(app: &mut App) {
    // questa misura il tempo vero: niente orologio finto e niente immagini
    if scene().is_some_and(|s| s == "folla") {
        app.add_plugins(super::crowd::plugin);
        return;
    }
    if scene().is_some_and(|s| s == "pesi") {
        app.add_plugins(super::weigh::plugin);
        return;
    }
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(if brisk() { 1.0 / 30.0 } else { 1.0 / 60.0 })))
        .add_systems(Startup, |s: Res<Script>, mut v: ResMut<View>, mut l: ResMut<Look>| {
            l.grabbed = true;
            l.help = matches!(s.name.as_str(), "vista" | "deposito");
            if GAME.contains(&s.name.as_str()) {
                return;
            }
            // le prove su un nemico hanno il loro mondo, senza campo prova
            if !matches!(
                s.name.as_str(),
                "campo"
                    | "quadro"
                    | "effetti"
                    | "spari"
                    | "mischia"
                    | "rotture"
                    | "cranio"
                    | "crolli"
                    | "sabbia"
                    | "raccolta"
                    | "corazza"
                    | "nido"
                    | "spinta"
                    | "nidi"
                    | "otre"
                    | "aquilone"
                    | "macina"
                    | "mantice"
                    | "volo"
                    | "partita"
                    | "gioco"
                    | "pezzi"
            ) {
                v.enter(Sim::new(1));
                v.warm = super::warm();
            }
            match s.name.as_str() {
                "miracolare" | "lazzaro" | "lazzarolato" | "stella" | "organo" | "carro" | "scoppiprato" => {
                    // un prato aperto e piatto: davanti a chi lancia non c'è niente per 34 metri
                    let mut sim = Sim::shift(zone(), 1, &std::sync::atomic::AtomicBool::new(false)).unwrap();
                    let all: Vec<Vec3> = sim.props.iter().map(|q| q.body.pose.translation).collect();
                    let cost = |at: Vec3, a: f32| {
                        let back = Quat::from_rotation_y(-a);
                        let inside = |p: Vec3| (-6.0..36.0).contains(&-p.z) && p.x.abs() < 15.0;
                        let busy = all.iter().filter(|p| inside(back * (**p - at))).count() as f32;
                        let line = (0..12).map(|k| sim.soil.on(at + Quat::from_rotation_y(a) * vec3(0.0, 0.0, k as f32 * -3.0)).y);
                        busy * 4.0 + line.map(|y| (y - at.y).abs()).sum::<f32>()
                    };
                    let spots = (0..900).map(|k| {
                        let at = vec3((k % 30) as f32 * 11.0 - 160.0, 0.0, (k / 30) as f32 * 11.0 - 160.0);
                        (sim.soil.on(at), k as f32 * 2.4)
                    });
                    let (at, a) = spots.min_by(|a, b| cost(a.0, a.1).total_cmp(&cost(b.0, b.1))).unwrap();
                    // il mais arriva alla telecamera: qui si guarda altro
                    if s.name != "miracolare" {
                        sim.meadow.mow(at, 34.0, |_| true);
                    }
                    (sim.pack, sim.fleas, sim.otri) = (vec![], vec![], vec![]);
                    if let Some(s) = &mut sim.shift {
                        (s.next, s.camps) = (1.0e9, vec![true; s.camps.len()]);
                        s.bands.clear();
                    }
                    let p = &mut sim.players[0];
                    (p.pos, p.prev, p.yaw, p.drop, p.vel) = (at, at, a, false, Vec3::ZERO);
                    v.enter(sim);
                    v.warm = super::warm();
                    l.yaw = a;
                }
                "mano" | "manolato" | "stellalato" | "organolato" | "carrolato" => {
                    use crate::sim::outpost::Spot;
                    let zone = crate::sim::shift::Zone::roll(1 + nest() as u32);
                    let stop = std::sync::atomic::AtomicBool::new(false);
                    let far = |p: Vec2| p.distance(zone.lift).min(p.distance(zone.land));
                    // una torre faro da buttare giù, o un cantiere da spazzare
                    let tower = !s.name.ends_with("lato");
                    let good = |y: &&(Vec2, f32, Spot)| if tower { y.2 == Spot::Mast } else { matches!(y.2, Spot::Yard(_)) };
                    let (yard, ..) = *zone.yards.iter().filter(good).max_by(|a, b| far(a.0).total_cmp(&far(b.0))).unwrap();
                    let mut sim = Sim::shift(zone, 1, &stop).unwrap();
                    let c = sim.soil.on(vec3(yard.x, 0.0, yard.y));
                    // il lato da cui la spianata è più libera e più piatta
                    let rough = |a: f32| {
                        let u = Quat::from_rotation_y(a) * Vec3::NEG_Z;
                        let line = (-4..16).map(|k| sim.soil.on(c - u * k as f32 * 2.0));
                        let busy = |p: Vec3| sim.props.iter().any(|q| q.probe(p, 2.0, 0.3, 3.0).is_some());
                        let bumps: f32 = line.clone().map(|p| (p.y - c.y).abs()).sum();
                        bumps + line.skip(9).filter(|p| busy(*p)).count() as f32 * 6.0
                    };
                    let a = (0..24).map(|k| k as f32 * 0.2618).min_by(|a, b| rough(*a).total_cmp(&rough(*b))).unwrap();
                    let at = sim.soil.on(c - Quat::from_rotation_y(a) * Vec3::NEG_Z * 27.0);
                    (sim.pack, sim.fleas) = (vec![], vec![]);
                    if let Some(s) = &mut sim.shift {
                        (s.next, s.camps) = (1.0e9, vec![true; s.camps.len()]);
                    }
                    let p = &mut sim.players[0];
                    (p.pos, p.prev, p.yaw, p.drop, p.vel) = (at, at, a, false, Vec3::ZERO);
                    v.enter(sim);
                    v.warm = super::warm();
                    l.yaw = a;
                }
                "campione" => {
                    if a_reliquie() {
                        let at = HERO + vec3(12.0, 0.0, 24.0);
                        (v.sim.players[0].pos, v.sim.players[0].prev) = (at, at);
                        return;
                    }
                    if a_ferite() {
                        for x in [-4.2, -1.9, 0.7] {
                            v.sim.spawn_flayed(FOE + vec3(x, 0.0, 0.0), std::f32::consts::PI + 0.5, Mode::Dummy);
                        }
                        (v.sim.players[0].pos, v.sim.players[0].prev) = (HERO, HERO);
                        return;
                    }
                    if a_mantice() {
                        use crate::sim::mantice::Stance;
                        const BACK: f32 = std::f32::consts::PI;
                        v.sim.show_mantice(FOE, BACK - 0.55, Stance { walk: 0.10, ..default() });
                        if !std::env::args().any(|a| a == "--film") {
                            v.sim.show_mantice(FOE + vec3(24.0, 0.0, 0.0), BACK + 0.35, Stance { walk: 0.0, plant: 1.0, gape: 1.0, full: 1.0, ..default() });
                        }
                        // nel filmato stanno davanti a lui, dalla parte opposta a chi guarda
                        let film = std::env::args().any(|a| a == "--film");
                        let ahead = Quat::from_rotation_y(BACK - 0.55) * Vec3::NEG_Z;
                        let aside = Quat::from_rotation_y(1.571) * ahead;
                        let (a, b) = if film { (ahead * 9.0 - aside * 7.0, ahead * 11.0 - aside * 1.0) } else { (vec3(-6.0, 0.0, 5.0), vec3(7.5, 0.0, 8.0)) };
                        v.sim.spawn_flayed(FOE + a, BACK + 0.2, Mode::Dummy);
                        v.sim.spawn_flayed(FOE + vec3(18.0, 0.0, 6.5), BACK, Mode::Dummy);
                        let at = v.sim.soil.on(FOE + b);
                        (v.sim.players[0].pos, v.sim.players[0].prev) = (at, at);
                        return;
                    }
                    if a_macina() {
                        const BACK: f32 = std::f32::consts::PI;
                        v.sim.show_macina(FOE, BACK - 0.60, false, 0);
                        v.sim.show_macina(FOE + vec3(36.0, 0.0, 15.0), BACK + 1.0, true, 3);
                        v.sim.spawn_flayed(FOE + vec3(-4.0, 0.0, 2.0), BACK + 0.2, Mode::Dummy);
                        v.sim.spawn_flayed(FOE + vec3(-5.5, 0.0, 0.5), BACK, Mode::Dummy);
                        let at = v.sim.soil.on(FOE + vec3(-2.6, 0.0, 6.0));
                        (v.sim.players[0].pos, v.sim.players[0].prev) = (at, at);
                        return;
                    }
                    if a_aquilone() {
                        const BACK: f32 = std::f32::consts::PI;
                        let floor = v.sim.soil.on(FOE + vec3(12.0, 0.0, 4.6));
                        v.sim.show_kite(FOE + vec3(0.0, 5.4, 0.0), BACK + 0.35, vec3(0.34, 0.0, 0.12), None);
                        v.sim.show_kite(FOE + vec3(16.5, 6.6, -3.0), BACK + 0.55, vec3(0.30, 0.0, -0.16), Some(floor));
                        v.sim.spawn_flayed(FOE + vec3(16.0, 0.0, 1.5), BACK - 0.4, Mode::Dummy);
                        v.sim.spawn_flayed(FOE + vec3(3.0, 0.0, -1.0), BACK + 0.4, Mode::Dummy);
                        let at = v.sim.soil.on(FOE + vec3(11.2, 0.0, 4.2));
                        (v.sim.players[0].pos, v.sim.players[0].prev) = (at, at);
                        return;
                    }
                    if a_razze() {
                        const BACK: f32 = std::f32::consts::PI;
                        // tre nidi: le cinque razze di ognuno in fila, una fila per nido
                        let litters: Vec<_> = (0..3).map(|k| crate::sim::breed::litter(nest() as u32 * 3 + k, false)).collect();
                        if film().is_some() {
                            // il filmato: un branco misto arriva da lontano addosso a chi gioca
                            if a_sputo() {
                                // solo chi spara, tre alla volta: uno per organo, poi si scambiano l'umore
                                for k in 0..3usize {
                                    let gun = (tumor::Fire::ALL[2 * k + nest() % 2], tumor::Ammo::ALL[(k + nest()) % 3]);
                                    let kind = crate::sim::breed::sprout(40 + 11 * k as u32 + nest() as u32, k * 2, true, Some(gun));
                                    v.sim.breeds = vec![std::array::from_fn(|_| kind.clone())];
                                    v.sim.spawn_flayed(FOE + vec3(25.1 + 2.9 * k as f32, 0.0, -9.0), BACK, Mode::Fight);
                                }
                                v.sim.rouse();
                                return;
                            }
                            v.sim.breeds = litters;
                            for k in 0..15usize {
                                let at = FOE + vec3(22.0 + 2.8 * (k % 5) as f32 + (k * 5 % 3) as f32 * 0.7, 0.0, -26.0 - 4.2 * (k / 5) as f32 + (k * 7 % 4) as f32 * 0.7);
                                v.sim.spawn_flayed(at, BACK, Mode::Fight);
                            }
                            v.sim.rouse();
                            return;
                        }
                        // chi spara: un organo per fila di tre, un umore per ognuno
                        for (w, way) in tumor::Fire::ALL.into_iter().step_by(2).enumerate() {
                            for (k, ammo) in tumor::Ammo::ALL.into_iter().enumerate() {
                                let kind = crate::sim::breed::sprout(nest() as u32 * 100 + 11 * w as u32 + k as u32, w * 2 + k, true, Some((way, ammo)));
                                v.sim.breeds = vec![std::array::from_fn(|_| kind.clone())];
                                v.sim.spawn_flayed(FOE + vec3(GUNS + 12.0 * w as f32 + 2.9 * k as f32, 0.0, 0.0), BACK + 0.65, Mode::Dummy);
                            }
                        }
                        for (n, all) in litters.iter().enumerate() {
                            for (k, kind) in all.iter().enumerate() {
                                v.sim.breeds = vec![std::array::from_fn(|_| kind.clone())];
                                v.sim.spawn_flayed(FOE + vec3(3.0 * k as f32 + ROWS[n], 0.0, 0.0), BACK + 0.65, Mode::Dummy);
                            }
                        }
                        // un branco pescato fra tutti e tre
                        v.sim.breeds = litters;
                        for k in 0..18usize {
                            let row = (k / 6) as f32;
                            let at = FOE + vec3(22.0 + 2.4 * (k % 6) as f32 + 0.9 * row, 0.0, -9.0 - 2.7 * row + 0.8 * (k * 7 % 3) as f32);
                            v.sim.spawn_flayed(at, BACK + 0.35 * ((k * 5 % 7) as f32 / 3.0 - 1.0), Mode::Dummy);
                        }
                        return;
                    }
                    if a_bestie() {
                        const BACK: f32 = std::f32::consts::PI;
                        v.sim.spawn_flea(FOE + vec3(-4.3, 0.0, 0.0), BACK + 0.6, Mode::Dummy);
                        v.sim.spawn_flea(FOE + vec3(-3.6, 0.0, -0.1), BACK - 0.5, Mode::Dummy);
                        v.sim.spawn_hoarder(FOE, BACK + 0.5, Mode::Dummy);
                        v.sim.spawn_otre(FOE + vec3(3.9, 0.0, 0.0), Mode::Dummy);
                        (v.sim.players[0].pos, v.sim.players[0].prev) = (HERO + vec3(3.0, 0.0, 0.0), HERO + vec3(3.0, 0.0, 0.0));
                        return;
                    }
                    // davanti a una struttura non deve starci nessuno
                    if !WORKS.is_empty() {
                        (v.sim.players[0].pos, v.sim.players[0].prev) = (HERO + Vec3::X * 40.0, HERO + Vec3::X * 40.0);
                        return;
                    }
                    v.sim.spawn_flayed(FOE, std::f32::consts::PI + 0.55, Mode::Dummy);
                    v.sim.spawn_flayed(FOE + vec3(-13.0, 0.0, 9.0), 2.2, Mode::Dummy);
                    v.sim.spawn_flayed(FOE + vec3(-17.0, 0.0, 5.0), 2.5, Mode::Dummy);
                    let p = &mut v.sim.players[0];
                    (p.pos, p.prev) = (HERO, HERO);
                }
                "scala" => {
                    let (sim, eye) = heights(nest());
                    let p = sim.players[0].pos;
                    l.orda_way = Some(eye);
                    l.yaw = (p.x - eye.x).atan2(p.z - eye.z) + std::f32::consts::PI;
                    v.enter(sim);
                    v.warm = super::warm();
                }
                "scorticato" | "giro" => v.sim.spawn_flayed(vec3(0.0, 0.0, 1.0), std::f32::consts::PI, Mode::Dummy),
                "tremolio" => {
                    v.sim.players[0].pos = vec3(-5.4, 0.0, 9.6);
                    for (k, z) in [6.0, 1.0, -5.0, -12.0, -20.0, -28.0].into_iter().enumerate() {
                        let x = -2.6 + k as f32 * 1.6;
                        v.sim.spawn_flayed(vec3(x, 0.0, z), std::f32::consts::PI + 0.4, Mode::Dummy);
                        v.sim.spawn_flea(vec3(x + 1.7, 0.0, z + 1.4), std::f32::consts::PI - 0.5, Mode::Dummy);
                    }
                }
                "corsa" => {
                    v.sim.players[0].pos = vec3(-2.0, 0.0, 14.0);
                    v.sim.spawn_flayed(vec3(-9.0, 0.0, -8.0), std::f32::consts::PI, Mode::Fight);
                }
                "moncone" => {
                    v.sim.players[0].pos = vec3(-9.0, 0.0, 9.0);
                    v.sim.spawn_flayed(vec3(-9.0, 0.0, -8.0), std::f32::consts::PI, Mode::Fight);
                }
                "pulce" => _ = v.sim.spawn_flea(vec3(0.0, 0.0, 1.0), std::f32::consts::PI, Mode::Dummy),
                "sciame" | "rito" | "palo" => {
                    v.sim.players[0].pos = vec3(-10.0, 0.0, 9.0);
                    v.sim.spawn_swarm(if s.name != "sciame" { 9 } else { 8 }, Mode::Fight);
                    if s.name != "sciame" {
                        v.sim.calm = 0.0;
                    }
                }
                "portale" | "scoppio" => {
                    v.sim.players[0].pos = vec3(-10.0, 0.0, 9.0);
                    v.sim.open_portal(vec3(-10.0, 0.0, 1.0), std::f32::consts::PI);
                    if s.name == "scoppio" {
                        (0..230).for_each(|_| v.sim.step(&[Input::default()]));
                    }
                }
                "pustole" => {
                    v.sim.players[0].pos = vec3(-10.0, 0.0, 12.0);
                    v.sim.open_portal(vec3(-10.0, 0.0, 1.0), std::f32::consts::PI);
                    (0..230).for_each(|_| v.sim.step(&[Input::default()]));
                    v.sim.spawn_flayed(vec3(0.0, 0.0, 1.0), std::f32::consts::PI, Mode::Dummy);
                    v.sim.spawn_hoarder(vec3(5.0, 0.0, 1.0), 0.4, Mode::Dummy);
                }
                "rigattiere" => v.sim.spawn_hoarder(vec3(0.0, 0.0, 1.0), std::f32::consts::PI, Mode::Dummy),
                "raccolta" | "corazza" => {
                    v.sim.pack.clear();
                    v.sim.fleas.clear();
                    v.sim.players[0].pos = vec3(1.0, 0.0, 12.0);
                    v.sim.spawn_hoarder(vec3(-3.0, 0.0, -6.2), 0.0, Mode::Fight);
                    if s.name == "corazza" {
                        let mut n = 0;
                        while v.sim.hoard[0].seeking && n < 3600 {
                            v.sim.step(&[Input::default()]);
                            n += 1;
                        }
                        // in mezzo al vuoto, a vederlo bene
                        let h = &mut v.sim.hoard[0];
                        (h.mode, h.pos, h.yaw) = (Mode::Dummy, vec3(-7.0, 0.0, 6.0), 0.6 + std::f32::consts::PI);
                    }
                }
                "spari" => {
                    v.sim.pack.clear();
                    v.sim.fleas.clear();
                    v.sim.players[0].pos = vec3(-5.2, 0.0, 2.6);
                }
                "mischia" => {
                    v.sim.pack.clear();
                    v.sim.fleas.clear();
                    v.sim.players[0].pos = vec3(0.0, 0.0, 6.0);
                    for (x, z) in [(-2.6, -1.5), (0.4, -2.6), (3.0, -1.2)] {
                        v.sim.spawn_flayed(vec3(x, 0.0, z), std::f32::consts::PI, Mode::Dummy);
                    }
                    for (x, z) in [(-1.0, 4.3), (0.2, 3.9), (0.9, 4.4), (-1.6, 0.6), (1.8, 0.8)] {
                        v.sim.spawn_flea(vec3(x, 0.0, z), std::f32::consts::PI, Mode::Dummy);
                    }
                }
                "quadro" | "effetti" => {
                    v.sim.pack.clear();
                    v.sim.fleas.clear();
                    v.sim.players[0].pos = vec3(-0.9, 0.0, 5.6);
                    v.sim.spawn_hoarder(vec3(1.9, 0.0, 0.3), std::f32::consts::PI - 0.3, Mode::Dummy);
                    v.sim.spawn_flayed(vec3(-2.3, 0.0, 1.6), std::f32::consts::PI + 0.1, Mode::Dummy);
                    v.sim.spawn_flayed(vec3(-5.6, 0.0, 0.2), std::f32::consts::PI + 0.5, Mode::Dummy);
                    v.sim.spawn_flea(vec3(-0.3, 0.0, 2.7), std::f32::consts::PI, Mode::Dummy);
                    v.sim.spawn_flea(vec3(-3.6, 0.0, 3.0), std::f32::consts::PI + 0.6, Mode::Dummy);
                }
                "miracoli" => {
                    v.sim.players[0].pos = vec3(-6.0, 0.0, 10.0);
                    for (x, z) in [(-6.0, -2.0), (-8.6, -2.6), (-3.3, -1.6), (-6.8, -5.0), (-4.6, -4.6)] {
                        v.sim.spawn_flayed(vec3(x, 0.0, z), std::f32::consts::PI, Mode::Dummy);
                    }
                    for (x, z) in [(-7.4, 0.4), (-5.0, 0.6), (-2.2, -3.8), (-9.4, -4.4)] {
                        v.sim.spawn_flea(vec3(x, 0.0, z), std::f32::consts::PI, Mode::Dummy);
                    }
                }
                "raschia" => {
                    for (x, z) in [(-1.0, 3.3), (-0.2, 2.9), (0.7, 3.1)] {
                        v.sim.spawn_flea(vec3(x, 0.0, z), std::f32::consts::PI, Mode::Dummy);
                    }
                    v.sim.spawn_flayed(vec3(0.1, 0.0, 2.6), std::f32::consts::PI, Mode::Dummy);
                }
                "reazioni" => {
                    v.sim.players[0].pos = vec3(0.0, 0.0, 6.0);
                    v.sim.spawn_flayed(vec3(0.0, 0.0, 3.9), std::f32::consts::PI, Mode::Dummy);
                    v.sim.spawn_hoarder(vec3(9.0, 0.0, 3.0), std::f32::consts::PI, Mode::Dummy);
                }
                "caldaia" => {
                    for x in [-1.6, 0.2, 1.9] {
                        v.sim.spawn_flayed(vec3(x, 0.0, -1.5), std::f32::consts::PI, Mode::Dummy);
                    }
                }
                "nidi" => {
                    v.sim.pack.clear();
                    v.sim.fleas.clear();
                }
                "nido" | "gioco" => {
                    v.sim.pack.clear();
                    v.sim.fleas.clear();
                    let (k, room) = if s.name == "nido" { (1, 1) } else { (nest(), 1) };
                    let at = v.sim.nests[k].at + place(&v.sim, k, room);
                    v.sim.players[0].pos = v.sim.soil.on(at);
                }
                "spinta" => {
                    let s = &mut v.sim;
                    (s.pack, s.fleas) = (vec![], vec![]);
                    let mid = s.nests[1].at;
                    let ahead = |a: f32| Quat::from_rotation_y(a) * Vec3::NEG_Z;
                    // la striscia più sporca e senza ostacoli
                    let worth = |p: Vec3, a: f32| {
                        let o = s.soil.on(p) + Vec3::Y * 0.6;
                        let side = ahead(a).cross(Vec3::Y) * 0.8;
                        let open = [-1.0, 0.0, 1.0]
                            .iter()
                            .all(|k| s.raycast(o + side * *k, ahead(a), 15.0).1 == crate::sim::Target::Nothing);
                        if !open {
                            return 0.0;
                        }
                        (1..18).map(|k| s.dirt(s.soil.on(p + ahead(a) * k as f32 * 0.6))).sum::<f32>()
                    };
                    let all = (0..900).map(|k| {
                        let (r, a) = ((k % 45) as f32, k as f32 * 0.7);
                        (mid + vec3(a.sin() * r, 0.0, a.cos() * r), k as f32 * 1.3)
                    });
                    let (p, a) = all.max_by(|x, y| worth(x.0, x.1).total_cmp(&worth(y.0, y.1))).unwrap();
                    let p = s.soil.on(p);
                    for k in 0..34 {
                        let d = ahead(a) * (3.0 + (k / 7) as f32 * 1.4) + ahead(a).cross(Vec3::Y) * ((k % 7) as f32 * 1.1 - 3.3);
                        let q = s.soil.on(p + d);
                        let yaw = a + std::f32::consts::PI;
                        if k % 4 == 1 { s.spawn_flayed(q, yaw, Mode::Dummy) } else { _ = s.spawn_flea(q, yaw, Mode::Dummy) }
                    }
                    (s.players[0].pos, s.players[0].prev, s.players[0].yaw) = (p, p, a);
                    l.yaw = a;
                }
                "volo" => {
                    let (at, dir) = v.sim.doorstep(nest());
                    let p = v.sim.soil.on(at + dir * 7.0);
                    (v.sim.players[0].pos, v.sim.players[0].prev) = (p, p);
                }
                "gole" => {
                    v.sim.players[0].pos = vec3(0.0, 0.0, 12.0);
                    for (x, size) in [(-8.0, throat::SMALL), (-1.8, throat::PLAIN), (6.4, throat::GREAT)] {
                        v.sim.lone_throat(vec3(x, 0.0, 0.0), Vec3::Z, size);
                    }
                }
                "otre" | "aquilone" | "macina" | "mantice" => {
                    let s = &mut v.sim;
                    (s.pack, s.fleas) = (vec![], vec![]);
                    // un posto aperto a una quarantina di metri dal bordo di un nido, con la visuale libera
                    let clear = |p: Vec3| s.nests.iter().map(|n| n.inside(p)).fold(f32::MIN, f32::max);
                    let spots = (0..s.nests.len() * 48).flat_map(|k| {
                        let (n, a) = (&s.nests[k / 48], (k % 48) as f32 / 48.0 * std::f32::consts::TAU);
                        let d = vec3(a.sin(), 0.0, a.cos());
                        let far = (0..90).map(|i| i as f32 * 2.0).find(|r| n.inside(n.at + d * *r) < -44.0);
                        far.map(|r| (s.soil.on(n.at + d * r), -d, r))
                    });
                    let open = |p: Vec3, d: Vec3| s.raycast(p + Vec3::Y * 2.5, d, 40.0).0;
                    let good = spots.filter(|(p, ..)| clear(*p) < -30.0 && p.abs().max_element() < 190.0);
                    let (p, d, _) = good
                        .max_by(|a, b| (open(a.0, a.1) - a.2 * 0.1).total_cmp(&(open(b.0, b.1) - b.2 * 0.1)))
                        .expect("un posto davanti a un nido");
                    let yaw = (-d.x).atan2(-d.z);
                    (s.players[0].pos, s.players[0].prev, s.players[0].yaw) = (p, p, yaw);
                    s.players[0].kit.endless = true;
                    l.yaw = yaw;
                    if std::env::args().any(|a| a == "mantice") {
                        let side = d.cross(Vec3::Y);
                        // `--vicino`: solo la spallata, vista di fianco
                        if std::env::args().any(|a| a == "--vicino" || a == "--morte") {
                            s.spawn_bellows(p + d * 8.5, Mode::Fight);
                            s.bellows[0].wind = 9.0;
                            return;
                        }
                        // `--respiro`: un respiro intero, coi polmoni da vicino
                        if std::env::args().any(|a| a == "--respiro") {
                            s.spawn_bellows(p + d * 17.5, Mode::Fight);
                            s.bellows[0].wind = 0.8;
                            return;
                        }
                        s.spawn_bellows(p + d * 42.0, Mode::Fight);
                        // una casa sulla sua strada, i compagni davanti, e un muro dietro cui ripararsi
                        let g = crate::sim::flora::Kind::House(0).grid(0);
                        let half = (g.dims.as_vec3() * g.size * 0.5 + g.origin).with_y(0.0);
                        s.add(s.soil.on(p + d * 31.0 - side * 1.5) - half, 0.0, g);
                        for k in 0..9 {
                            let q = p + d * (9.0 + 1.1 * k as f32) + side * (3.0 + 4.0 * (k as f32 * 2.4).sin());
                            s.spawn_flea(s.soil.on(q), yaw, Mode::Dummy);
                        }
                        return;
                    }
                    if self::wheel() {
                        let at = s.soil.on(p + d * 62.0);
                        s.spawn_wheel(at, Mode::Fight);
                        // una casa e qualche compagno sulla sua strada
                        let g = crate::sim::flora::Kind::House(0).grid(0);
                        let half = (g.dims.as_vec3() * g.size * 0.5 + g.origin).with_y(0.0);
                        s.add(s.soil.on(p + d * 36.0) - half, 0.0, g);
                        for k in 0..5 {
                            let q = p + d * (22.0 + 2.0 * k as f32) + d.cross(Vec3::Y) * (k as f32 * 2.4).sin();
                            s.spawn_flea(s.soil.on(q), yaw, Mode::Fight);
                        }
                        return;
                    }
                    if self::kite() {
                        let k = d.cross(Vec3::Y);
                        s.spawn_kite(p + d * 34.0 + k * 16.0, Mode::Fight);
                        s.kites[0].rest = 99.0;
                        s.kites[0].act = crate::sim::kiting::Act::Circle;
                        return;
                    }
                    s.spawn_otre(p + d * 5.6, Mode::Fight);
                    s.otri[0].pos = p + d * 24.0 + Vec3::Y * 15.0;
                    s.otri[0].act = Act::Buzz(0.75);
                }
                "pustola" => v.sim.spawn_otre(vec3(0.0, 0.0, 0.0), Mode::Dummy),
                "bomba" => {
                    v.sim.players[0].pos = vec3(-3.0, 0.0, 10.0);
                    v.sim.players[0].kit.endless = true;
                    v.sim.spawn_otre(vec3(-3.0, 0.0, -8.0), Mode::Fight);
                    v.sim.otri[0].pos.y += 12.0;
                    v.sim.otri[0].act = Act::Buzz(1.9);
                }
                "sterminio" => {
                    // le armi contro duecento, una per `--nido 0..2`
                    v.sim.players[0].pos = vec3(-3.0, 0.0, 13.0);
                    let mid = vec3(-3.0, 0.0, if nest() == 2 { -5.0 } else { -9.0 });
                    for k in 0..200 {
                        let a = k as f32 * 2.4;
                        let at = v.sim.soil.on(mid + vec3(a.cos(), 0.0, a.sin() * 0.8) * 1.15 * (k as f32).sqrt());
                        if k % 5 == 0 {
                            v.sim.spawn_flayed(at, std::f32::consts::PI, Mode::Fight);
                        } else {
                            v.sim.spawn_flea(at, std::f32::consts::PI, Mode::Fight);
                        }
                    }
                    v.sim.rouse();
                }
                "orda" | "centinaia" => {
                    let (big, small) = if s.name == "orda" { (6, 24) } else { (40, 160) };
                    v.sim.players[0].pos = vec3(-3.0, 0.0, 13.0);
                    v.sim.players[0].kit.endless = true;
                    for k in 0..big + small {
                        // l'orda arriva tutta da davanti, le centinaia da due lati
                        let side =
                            if s.name == "orda" || k % 2 == 0 { vec3(-3.0, 0.0, -5.0) } else { vec3(-3.0, 0.0, 36.0) };
                        let a = k as f32 * 2.4;
                        let at = v.sim.soil.on(side + vec3(a.cos(), 0.0, a.sin()) * 1.25 * (k as f32).sqrt());
                        if k < big {
                            v.sim.spawn_flayed(at, a, Mode::Fight);
                        } else {
                            v.sim.spawn_flea(at, a, Mode::Fight);
                        }
                    }
                    v.sim.rouse();
                }
                "scatto" | "scatto-fuori" => {
                    v.sim.players[0].pos = vec3(0.0, 0.0, 16.0);
                    for (x, z) in [(-0.6, 9.0), (1.0, 6.0), (-1.4, 2.0), (0.6, -1.0), (2.6, 13.0), (-2.8, 12.0), (3.0, 1.0)] {
                        v.sim.spawn_flayed(vec3(x, 0.0, z), std::f32::consts::PI, Mode::Fight);
                    }
                    v.sim.rouse();
                }
                "caccia" | "feriti" => {
                    v.sim.players[0].pos = vec3(-3.0, 0.0, 13.0);
                    let few = if s.name == "feriti" { (3, 3) } else { (4, 6) };
                    for (x, z) in [(-5.0, 0.0), (-1.0, -1.0), (2.0, 0.5), (-3.5, -4.0)].into_iter().take(few.0) {
                        v.sim.spawn_flayed(vec3(x, 0.0, z), 0.4 * x, Mode::Fight);
                    }
                    for (x, z) in [(-6.5, 1.0), (-4.0, 1.5), (0.5, 2.0), (3.0, -1.0), (-7.0, -2.0), (1.0, -3.0)]
                        .into_iter()
                        .take(few.1)
                    {
                        v.sim.spawn_flea(vec3(x, 0.0, z), 0.7 * x, Mode::Fight);
                    }
                }
                "sassata" => {
                    v.sim.players[0].pos = vec3(1.0, 0.0, 14.0);
                    v.sim.spawn_hoarder(vec3(-3.0, 0.0, -6.2), 0.0, Mode::Fight);
                    v.sim.rouse();
                    let mut n = 0;
                    while v.sim.hoard[0].seeking && n < 3600 {
                        v.sim.step(&[Input::default()]);
                        n += 1;
                    }
                    v.sim.players[0].pos = vec3(-3.0, 0.0, 13.0);
                    let h = &mut v.sim.hoard[0];
                    (h.pos, h.yaw, h.mind) = (vec3(-3.0, 0.0, -1.5), std::f32::consts::PI, default());
                }
                "branco" => {
                    v.sim.players[0].pos = vec3(-6.0, 0.0, 9.0);
                    v.sim.spawn_pack(7, Mode::Fight);
                }
                _ => {}
            }
        })
        // l'interfaccia nasce anche dopo l'avvio: mentre si filma resta nascosta
        .add_systems(
            Update,
            (|mut ui: Query<&mut Visibility, (With<Node>, Without<ChildOf>, Without<super::tier::Cloth>)>| {
                ui.iter_mut().for_each(|mut v| _ = v.set_if_neq(Visibility::Hidden));
            })
            .run_if(bare),
        )
        .add_systems(Update, |mut cmd: Commands, s: Res<Script>, ui: Query<Entity, (With<Node>, Without<ChildOf>, Without<super::tier::Cloth>)>| {
            // l'interfaccia nasce nei primi fotogrammi
            if s.frame < 25
                && (bare()
                    || (!std::env::args().any(|a| a == "--scritte")
                        && matches!(
                            s.name.as_str(),
                            "giro"
                                | "tremolio"
                                | "quadro"
                                | "pustole"
                                | "effetti"
                                | "angelo"
                                | "figura"
                                | "campione"
                                | "corazza"
                                | "ferri"
                                | "moto"
                                | "rotture"
                                | "cranio"
                                | "crolli"
                                | "sabbia"
                                | "scorticato"
                                | "corsa"
                                | "branco"
                                | "scatto"
                                | "scatto-fuori"
                                | "caccia"
                                | "feriti"
                                | "sassata"
                                | "centinaia"
                                | "sterminio"
                                | "moncone"
                                | "pulce"
                                | "sciame"
                                | "rito"
                                | "palo"
                                | "portale"
                                | "scoppio"
                                | "rigattiere"
                                | "raccolta"
                                | "corazza"
                                | "nido"
                                | "nidi"
                                | "volo"
                                | "cielo"
                                | "gole"
                                | "armi"
                                | "raschia"
                                | "spinta"
                                | "reazioni"
                        )))
            {
                ui.iter().for_each(|e| cmd.entity(e).despawn()); // immagini senza scritte
            }
        })
        .add_systems(
            PreUpdate,
            (drive, rounds, spare, hush).chain().after(bevy::input::InputSystems).before(super::flow::run),
        )
        .add_systems(Startup, |mut cmd: Commands, s: Res<Script>| {
            if matches!(s.name.as_str(), "otre" | "bomba") {
                // quanto basta a leggere l'orda dall'alto, senza spegnere la luce della pustola
                let sun = DirectionalLight { color: Color::srgb(1.0, 0.88, 0.72), illuminance: 1300.0, ..default() };
                cmd.spawn((sun, Transform::from_xyz(12.0, 30.0, 18.0).looking_at(Vec3::ZERO, Vec3::Y)));
            }
            // luce larga dall'alto: qui si guardano le mosse, non l'atmosfera
            if matches!(s.name.as_str(), "scatto" | "scatto-fuori" | "caccia" | "feriti" | "sassata" | "orda" | "centinaia" | "sterminio" | "bomba" | "tremolio") {
                for (from, power, shadow_maps_enabled) in
                    [(vec3(5.0, 17.0, 16.0), 26.0e6, false), (vec3(-14.0, 14.0, 4.0), 9.0e6, false)]
                {
                    let color = Color::srgb(1.0, 0.86, 0.66);
                    let (inner_angle, outer_angle) = (0.7, 1.0);
                    let lamp = SpotLight {
                        color,
                        intensity: power,
                        range: 60.0,
                        inner_angle,
                        outer_angle,
                        shadow_maps_enabled,
                        ..default()
                    };
                    let at = Transform::from_translation(from).looking_at(vec3(-3.0, 0.0, 9.0), Vec3::Y);
                    cmd.spawn((lamp, at));
                }
                if matches!(s.name.as_str(), "centinaia" | "sterminio") {
                    // la folla riempie quaranta metri: una luce sola e alta li tiene tutti
                    let sun =
                        DirectionalLight { color: Color::srgb(1.0, 0.88, 0.72), illuminance: 5200.0, ..default() };
                    cmd.spawn((sun, Transform::from_xyz(12.0, 30.0, 18.0).looking_at(Vec3::ZERO, Vec3::Y)));
                }
            }
        })
        .add_systems(Update, blink)
        // nella traversata la lampada di chi gioca viaggia con la camera, come se la portasse
        .add_systems(
            Update,
            (|look: Res<Look>, mut lamp: Single<&mut Transform, With<super::style::Halo>>| {
                lamp.translation = look.eye() + Vec3::Y * 0.4;
            })
            .after(super::style::halo)
            .run_if(|s: Res<Script>| s.name == "volo"),
        )
        .add_systems(Last, (tell, capture, count));
    // immagini pulite: tutta l'interfaccia resta viva ma non si vede
    if std::env::args().any(|a| a == "ferri" || a == "--pulito") {
        app.add_systems(PostUpdate, |mut ui: Query<&mut Visibility, (With<Node>, Without<ChildOf>, Without<super::tier::Cloth>)>| {
            ui.iter_mut().for_each(|mut v| *v = Visibility::Hidden);
        });
    }
    if scene().as_deref() == Some("campione") {
        app.add_systems(PostStartup, sample);
    }
    if std::env::args().any(|a| a == "ferri") {
        app.add_systems(PostStartup, forge).add_systems(PostUpdate, bench);
    }
}

/// Appende i pezzi dell'interfaccia, ognuno davanti al suo telo verde.
fn forge(
    mut cmd: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut skins: ResMut<Assets<super::skin::Skin>>,
    mats: Res<super::Mats>,
) {
    use super::forge::*;
    let Some(mut key) = skins.get(&mats.0).cloned() else { return };
    key.extension.flood(vec3(0.0, 1.0, 0.0));
    let key = skins.add(key);
    let sheet = meshes.add(super::mesh::poles(&[(vec3(-4.0, 0.0, 0.0), vec3(4.0, 0.0, 0.0), vec2(0.01, 4.0), 19)]));
    let one = std::env::args().any(|a| a == "--nido").then(|| nest() as usize);
    for (k, (_, kind, s)) in LIST.iter().enumerate().filter(|(k, _)| one.is_none_or(|n| n == *k)) {
        let at = Transform::from_translation(hook(k)).with_scale(Vec3::splat(METRE));
        let Some(m) = super::mesh::build(&sculpt(*kind, *s), false) else { continue };
        cmd.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(mats.0.clone()), at));
        let back = Transform::from_translation(hook(k) - Vec3::Z * 0.6);
        cmd.spawn((Mesh3d(sheet.clone()), MeshMaterial3d(key.clone()), super::style::Bare, back));
    }
}
/// Dove stanno i quattro soggetti del campione, e da dove si guardano: posto, bersaglio, apertura.
const FOE: Vec3 = vec3(60.0, 0.0, 62.0);
const HERO: Vec3 = vec3(64.5, 0.0, 60.0);
const HOME: Vec3 = vec3(52.0, 0.0, 44.0);
const TREE: Vec3 = vec3(67.0, 0.0, 47.0);
/// Il campione coi nemici feriti: `--ferite`.
fn a_ferite() -> bool {
    std::env::args().any(|a| a == "--ferite")
}
/// Le stesse ferite da vicino, a dieci metri e a distanza di tiro.
const WOUNDS: [(Vec3, Vec3, f32); 4] = [
    (vec3(59.7, 1.75, 64.6), vec3(58.2, 0.55, 62.1), 0.62),
    (vec3(62.4, 1.75, 64.5), vec3(60.8, 0.55, 62.1), 0.62),
    (vec3(60.0, 2.2, 72.5), vec3(59.0, 0.6, 62.0), 0.42),
    (vec3(60.0, 2.4, 86.0), vec3(60.0, 1.1, 62.0), 0.50),
];
/// Con `--alberi`: uno per specie, in fila; poi la stessa fila da lontano.
const GROVE: [(Vec3, Vec3, f32); 8] = [
    (vec3(-13.0, 2.0, 21.0), vec3(-14.0, 5.6, 0.0), 1.05),
    (vec3(14.0, 2.0, 21.0), vec3(13.0, 5.6, 0.0), 1.05),
    (vec3(-19.0, 1.7, 8.0), vec3(-21.5, 3.0, 0.0), 1.10),
    (vec3(4.0, 3.0, 62.0), vec3(0.0, 6.0, 0.0), 0.72),
    // le foglie da vicino: quercia, ulivo, faggio, pioppo e cipresso
    (vec3(34.0, 2.2, 7.5), vec3(34.0, 4.6, 0.0), 0.95),
    (vec3(10.0, 1.9, 3.6), vec3(9.5, 2.6, 0.0), 0.95),
    (vec3(-3.0, 6.6, 5.2), vec3(-3.0, 8.2, 0.0), 0.95),
    (vec3(-10.8, 2.0, 5.0), vec3(-10.8, 4.2, 0.0), 1.05),
];
/// Con `--bestie`: pulce, rigattiere e otre, interi e feriti.
const BEASTS: [(Vec3, Vec3, f32); 9] = [
    (vec3(-3.7, 0.75, 1.55), vec3(-4.05, 0.32, 0.0), 0.62),
    (vec3(-5.0, 0.60, 1.2), vec3(-4.05, 0.32, 0.0), 0.62),
    (vec3(-1.6, 1.9, 4.6), vec3(0.0, 0.95, 0.0), 0.72),
    (vec3(-3.4, 2.1, -2.2), vec3(0.1, 0.95, 0.2), 0.72),
    (vec3(-1.6, 1.9, 4.6), vec3(0.0, 0.95, 0.0), 0.72),
    (vec3(-2.9, 1.0, 1.9), vec3(-3.7, 0.2, 0.0), 0.72),
    (vec3(3.0, 1.9, 4.4), vec3(3.9, 2.6, 0.0), 0.80),
    (vec3(0.0, 2.2, 9.5), vec3(0.2, 1.0, 0.0), 0.75),
    (vec3(0.0, 2.4, 25.0), vec3(0.0, 1.0, 0.0), 0.55),
];
/// Le armi appese per aria, girate di fianco: `--armi`. Scarti da `HERO`.
const IRONS: [(Vec3, Vec3, f32); 6] = [
    (vec3(-1.75, 1.55, 1.15), vec3(-2.15, 1.30, 0.0), 0.75),
    (vec3(-1.45, 1.60, -0.75), vec3(-1.95, 1.33, 0.0), 0.75),
    (vec3(-3.10, 1.50, 0.70), vec3(-2.65, 1.28, 0.0), 0.75),
    (vec3(-2.15, 2.10, 0.55), vec3(-2.12, 2.03, 0.0), 0.75),
    (vec3(-1.70, 2.20, -0.42), vec3(-2.02, 2.02, 0.0), 0.75),
    (vec3(-3.6, 1.3, 1.4), vec3(-3.3, 0.78, 0.0), 0.75),
];
fn a_armi() -> bool {
    std::env::args().any(|a| a == "--armi")
}
/// Le nove armi nuove appese in cielo, bocca a sinistra, due viste l'una: `--nuove` (con `--solo 3` una sola).
fn a_nuove() -> bool {
    std::env::args().any(|a| a == "--nuove")
}
fn hung(k: usize) -> Transform {
    Transform::from_translation(HERO + vec3(12.0 * k as f32 - 48.0, 30.0, 20.0)).with_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2))
}
/// Da dove si guarda l'arma `k`: il centro e la distanza nelle sue coordinate, poi davanti di tre quarti o da dietro.
fn portrait(k: usize, back: bool) -> (Vec3, Vec3, f32) {
    let (c, far) = [
        (vec3(0.0, 0.02, -0.28), 1.30),
        (vec3(0.0, 0.03, -0.26), 1.22),
        (vec3(0.0, 0.04, -0.40), 2.15),
        (vec3(0.0, 0.03, -0.17), 0.78),
        (vec3(0.0, 0.01, -0.22), 0.92),
        (vec3(0.0, 0.01, 0.00), 0.92),
        (vec3(0.0, 0.02, -0.16), 0.80),
        (vec3(0.0, 0.0, -0.32), 1.55),
        (vec3(-0.20, 0.03, 0.02), 1.12),
    ][k];
    // di lato, verso la bocca e un po' dall'alto; da dietro la si vede come chi la porta
    let d = match (back, k) {
        (true, _) => vec3(0.75, 0.42, 0.95),
        (_, 2) => vec3(0.62, 0.42, -0.95),
        (_, 6) => vec3(0.80, 0.14, -0.85),
        (_, 8) => vec3(0.70, 0.30, -0.90),
        _ => vec3(0.95, 0.14, -0.66),
    };
    let t = hung(k);
    (t * (c + d.normalize() * far), t * c, 0.62)
}
/// Le cose dei miracoli appese per aria, davanti e dietro: `--reliquie`. Scarti da `HERO`.
const RELICS: [(Vec3, Vec3, f32); 14] = [
    (vec3(-3.0, 13.0, -22.0), vec3(0.0, 6.0, -33.0), 0.95),
    (vec3(4.5, 9.5, -31.0), vec3(0.5, 6.5, -35.0), 0.95),
    (vec3(-2.5, 0.2, -28.0), vec3(0.2, 6.0, -34.2), 0.95),
    (vec3(-3.6, 2.6, 4.6), vec3(0.0, 1.2, 0.3), 0.75),
    (vec3(2.7, 2.6, 3.4), vec3(0.0, 1.3, 0.4), 0.75),
    (vec3(-3.4, 2.3, -4.4), vec3(0.0, 1.25, -0.6), 0.80),
    (vec3(-10.9, 1.9, 1.6), vec3(-12.0, 1.62, 0.0), 0.75),
    (vec3(-12.9, 1.7, -1.8), vec3(-12.0, 1.62, 0.0), 0.75),
    (vec3(-21.0, 2.2, 6.6), vec3(-19.0, 2.9, 0.0), 0.75),
    (vec3(-28.4, 1.9, 5.6), vec3(-30.0, 1.60, 0.0), 0.75),
    (vec3(-30.9, 2.3, 2.7), vec3(-30.0, 2.05, 0.0), 0.75),
    (vec3(-27.2, 2.6, -4.6), vec3(-30.0, 1.75, 0.0), 0.75),
    (vec3(-40.5, 2.2, 9.5), vec3(-40.8, 1.70, 0.0), 1.05),
    (vec3(-15.0, 3.0, 17.0), vec3(-15.0, 2.0, 0.0), 0.95),
];
fn a_reliquie() -> bool {
    std::env::args().any(|a| a == "--reliquie")
}
/// Ogni pezzo al suo posto, fermo: la Mano di piatto, il Carro, l'Organo, la Stella, il soldato in piedi.
fn relics() -> Vec<(super::relic::Relic, Transform)> {
    use super::relic::Relic::*;
    use crate::sim::hand::{FINGERS, KNUCKLE, S, THUMB, WRIST};
    let turn = Quat::from_rotation_y;
    let root = Transform::from_translation(HERO + vec3(0.0, 6.0, -33.0));
    let mut all = vec![(Hand(0), root), (Hand(11), root * Transform::from_translation(WRIST * S).with_rotation(Quat::from_rotation_x(-0.45)))];
    let digits = FINGERS.iter().enumerate().map(|(k, f)| (*f, turn(-[-0.17, -0.05, 0.05, 0.17][k]), k + 1, k + 5));
    for (f, q, a, b) in digits.chain([(THUMB, turn(-0.85) * Quat::from_rotation_z(-0.35), 9, 10)]) {
        let first = root * Transform::from_translation(f.0 * S).with_rotation(q * Quat::from_rotation_x(-0.25));
        all.push((Hand(a), first));
        all.push((Hand(b), first * Transform::from_xyz(0.0, 0.0, -f.1 * KNUCKLE * S).with_rotation(Quat::from_rotation_x(-0.35))));
    }
    let at = Transform::from_translation(HERO).with_rotation(turn(0.0));
    all.push((Car, at));
    for x in [-1.0f32, 1.0] {
        let q = if x > 0.0 { Quat::IDENTITY } else { turn(std::f32::consts::PI) };
        all.push((Wheel, at * Transform::from_xyz(1.28 * x, 1.15, 0.25).with_rotation(q)));
    }
    let at = Transform::from_translation(HERO + vec3(-12.0, 1.4, 0.0));
    all.extend([(Case(0), at * Transform::from_xyz(0.45, 0.0, 0.0)), (Case(1), at * Transform::from_xyz(-0.45, 0.0, 0.0)), (Rocket, at * Transform::from_xyz(1.0, 0.2, 0.0))]);
    all.push((Star, Transform::from_translation(HERO + vec3(-19.0, 2.8, 0.0)).with_rotation(Quat::from_rotation_x(0.5) * Quat::from_rotation_z(-0.95))));
    // alto tre metri: fermo, nel passo, e nei due colpi
    for (x, yaw, beat, pace, blow) in [(-30.0, 2.75, 0.0, 0.0, None), (-36.0, 2.6, 1.2, 1.0, None), (-42.0, 2.9, 0.0, 0.0, Some((0, 0.47))), (-49.0, 2.4, 0.0, 0.0, Some((2, 0.36)))] {
        let foot = Transform::from_translation(HERO + vec3(x, 0.0, 0.0)).with_rotation(turn(yaw));
        for (k, (at, q)) in crate::sim::lazarus::still(beat, pace, blow).into_iter().enumerate() {
            all.push((Soldier(k), foot * Transform::from_translation(at * 3.0).with_rotation(q)));
        }
    }
    all
}
/// Con `--aquilone`: uno in quota visto da sotto, da sopra e da vicino; un altro con l'arpione piantato; poi da lontano.
const KITES: [(Vec3, Vec3, f32); 8] = [
    (vec3(-4.2, 1.7, 8.0), vec3(0.0, 4.6, 0.0), 0.85),
    (vec3(1.6, 1.7, 3.0), vec3(0.0, 5.3, -0.2), 1.00),
    (vec3(3.4, 10.4, -4.4), vec3(0.0, 5.3, -0.4), 0.85),
    (vec3(-1.9, 4.6, 3.0), vec3(0.0, 5.1, 0.2), 0.75),
    (vec3(9.2, 1.0, 9.4), vec3(13.6, 3.7, 0.0), 0.95),
    (vec3(10.0, 2.2, 48.0), vec3(8.0, 5.0, 0.0), 0.50),
    // la cucitura in mezzo, da sotto e da sopra
    (vec3(-0.9, 4.0, 2.4), vec3(0.4, 5.6, 1.0), 0.85),
    (vec3(-0.6, 7.6, 2.6), vec3(0.3, 5.7, 0.7), 0.85),
];
/// Con `--macina`: la ruota di tre quarti, il mozzo, di fronte; poi quella srotolata; poi da lontano.
const MACINE: [(Vec3, Vec3, f32); 8] = [
    (vec3(5.0, 2.2, 14.5), vec3(-0.8, 4.7, 0.0), 0.80),
    (vec3(4.6, 5.4, 4.2), vec3(0.0, 4.7, 0.0), 0.70),
    (vec3(2.4, 5.8, 8.2), vec3(-1.2, 4.9, 3.6), 0.70),
    (vec3(-5.6, 2.2, 12.5), vec3(0.0, 4.4, 0.0), 0.75),
    (vec3(38.5, 2.6, 22.5), vec3(34.6, 2.0, 14.0), 0.85),
    (vec3(27.0, 9.0, 29.0), vec3(19.0, 1.0, 4.0), 0.95),
    (vec3(9.0, 2.6, 9.0), vec3(14.5, 1.6, 0.5), 0.85),
    (vec3(20.0, 4.0, 85.0), vec3(8.0, 4.0, 0.0), 0.45),
];
/// Con `--mantice`: in cammino di tre quarti, di fianco, di fronte; poi aperto che risucchia; da dietro; da lontano.
const MANTICI: [(Vec3, Vec3, f32); 8] = [
    (vec3(5.5, 2.6, 17.5), vec3(0.5, 4.9, 0.0), 0.75),
    (vec3(17.5, 3.6, 6.5), vec3(0.0, 4.9, 1.0), 0.75),
    (vec3(9.5, 3.5, 15.5), vec3(0.8, 5.0, 2.0), 0.50),
    (vec3(32.0, 2.4, 17.0), vec3(24.3, 5.9, 0.0), 0.80),
    (vec3(20.5, 4.6, 11.0), vec3(23.4, 4.9, 1.5), 0.65),
    (vec3(41.0, 6.0, 4.0), vec3(23.4, 5.3, 0.4), 0.72),
    (vec3(-11.0, 7.5, -13.0), vec3(0.0, 4.4, 0.0), 0.75),
    (vec3(20.0, 4.0, 95.0), vec3(12.0, 4.0, 0.0), 0.45),
];
fn a_mantice() -> bool {
    std::env::args().any(|a| a == "--mantice")
}
fn a_macina() -> bool {
    std::env::args().any(|a| a == "--macina")
}
/// La scena `aquilone`: gira, tira e manca, tira e prende, il tendine tagliato, la pelle bucata, la stecca rotta, la fine.
fn kite() -> bool {
    std::env::args().any(|a| a == "aquilone")
}
/// La scena `macina`: arriva sfondando, la si schiva, i tre nodi, si apre, si richiude; poi il budello reciso, o col
/// `--stomaco` un miracolo.
fn wheel() -> bool {
    std::env::args().any(|a| a == "macina")
}
fn a_aquilone() -> bool {
    std::env::args().any(|a| a == "--aquilone")
}
/// Con `--razze`: le tre file dei nidi con l'angelo accanto, ognuno del primo da vicino, il branco misto da vicino e da
/// lontano. Il quarto numero è dove sta l'angelo. `--nido n` cambia i nidi.
const ROWS: [f32; 3] = [0.0, 48.0, 74.0];
const GUNS: f32 = 100.0;
const BREEDS: [(Vec3, Vec3, f32, Vec3); 13] = {
    const fn row(x: f32) -> (Vec3, Vec3, f32, Vec3) {
        (vec3(x + 5.0, 2.0, 15.0), vec3(x + 5.0, 1.0, 0.0), 0.62, vec3(x - 2.4, 0.0, 0.4))
    }
    const fn near(x: f32) -> (Vec3, Vec3, f32, Vec3) {
        (vec3(x - 0.4, 1.35, 4.0), vec3(x, 0.72, 0.0), 0.62, vec3(-20.0, 0.0, 0.0))
    }
    const fn guns(x: f32) -> (Vec3, Vec3, f32, Vec3) {
        (vec3(GUNS + x + 1.5, 1.9, 8.6), vec3(GUNS + x + 1.9, 1.1, 0.0), 0.62, vec3(GUNS + x - 2.4, 0.0, 0.4))
    }
    [
        row(ROWS[0]),
        row(ROWS[1]),
        row(ROWS[2]),
        near(0.0),
        near(3.0),
        near(6.0),
        near(9.0),
        near(12.0),
        (vec3(26.5, 2.0, -0.2), vec3(27.6, 0.9, -11.0), 0.86, vec3(23.6, 0.0, -7.6)),
        (vec3(29.0, 3.0, 14.0), vec3(26.8, 1.2, -11.0), 0.50, vec3(18.0, 0.0, -8.0)),
        guns(0.0),
        guns(12.0),
        guns(24.0),
    ]
};
/// `--razze --film --sputo`: solo chi spara. `--nido 0..2` scambia gli umori fra gli organi.
fn a_sputo() -> bool {
    std::env::args().any(|a| a == "--sputo")
}
fn a_razze() -> bool {
    std::env::args().any(|a| a == "--razze")
}
fn a_bestie() -> bool {
    std::env::args().any(|a| a == "--bestie")
}
/// `--opera mulino,ara,tombe:3`: le strutture dei luoghi da sole, in mezzo al prato, una lontana dall'altra. Dopo i due punti
/// c'è quale delle varianti. `at` è il posto della prima nel mondo.
fn a_opera() -> Vec<(Vec3, Grid)> {
    let a: Vec<String> = std::env::args().collect();
    let Some(list) = a.iter().position(|x| x == "--opera").and_then(|i| a.get(i + 1)) else { return vec![] };
    let one = |(k, x): (usize, &str)| {
        let (name, seed) = x.split_once(':').unwrap_or((x, "0"));
        // `--schiera n,x,z`: in file da n, invece che lontane una dall'altra
        let off = a_schiera().map_or(-Vec3::Z * 60.0 * k as f32, |v| {
            let n = v[0] as usize;
            vec3(((k % n) as f32 - (n - 1) as f32 * 0.5) * v[1], 0.0, -((k / n) as f32) * v[2])
        });
        Some((FOE + off, crate::sim::places::sample(name, seed.parse().unwrap_or(0))?))
    };
    list.split(',').enumerate().filter_map(one).collect()
}
fn a_schiera() -> Option<Vec<f32>> {
    let a: Vec<String> = std::env::args().collect();
    let v: Vec<f32> = a.get(a.iter().position(|x| x == "--schiera")? + 1)?.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    (v.len() == 3 && v[0] >= 1.0).then_some(v)
}
/// `--occhio x,y,z,x,y,z`: da dove e verso cosa si guarda ogni `--opera`, invece delle quattro vedute.
fn a_occhio() -> Option<(Vec3, Vec3)> {
    let a: Vec<String> = std::env::args().collect();
    let v: Vec<f32> = a.get(a.iter().position(|x| x == "--occhio")? + 1)?.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    (v.len() == 6).then(|| (Vec3::from_slice(&v), Vec3::from_slice(&v[3..])))
}
static WORKS: std::sync::LazyLock<Vec<(Vec3, Grid)>> = std::sync::LazyLock::new(a_opera);
fn a_crollate() -> bool {
    std::env::args().any(|a| a == "--crollate")
}
fn a_alberi() -> bool {
    std::env::args().any(|a| a == "--alberi")
}
/// Le case nate crollate, davanti, dal lato aperto e da dentro: `--crollate`. Scarti da `FOE`.
const RUINS: [(Vec3, Vec3, f32); 4] = [
    (vec3(-1.5, 1.8, 11.0), vec3(-6.0, 2.8, 0.0), 0.95),
    (vec3(0.5, 2.2, 6.5), vec3(-6.0, 3.0, 0.5), 0.95),
    (vec3(-5.5, 1.8, 1.5), vec3(-10.0, 3.4, -1.0), 1.15),
    (vec3(13.5, 1.8, 8.5), vec3(7.5, 1.6, 0.0), 0.95),
];
const SAMPLE: [(Vec3, Vec3, f32); 10] = [
    (vec3(58.0, 1.30, 64.7), vec3(60.0, 0.62, 62.0), 0.72),
    (vec3(60.55, 0.72, 63.95), vec3(60.05, 0.58, 62.4), 0.75),
    (vec3(62.4, 1.75, 57.0), vec3(64.5, 1.30, 60.0), 0.72),
    (vec3(66.0, 1.90, 63.0), vec3(64.5, 1.35, 60.0), 0.72),
    (vec3(59.5, 1.9, 58.5), vec3(52.3, 3.4, 44.0), 0.95),
    (vec3(53.5, 1.7, 51.6), vec3(51.3, 2.9, 47.7), 0.95),
    (vec3(71.0, 1.7, 59.5), vec3(67.0, 3.9, 47.0), 0.95),
    (vec3(68.6, 1.6, 50.8), vec3(67.0, 3.3, 47.0), 1.0),
    (vec3(63.0, 2.2, 74.0), vec3(60.0, 3.0, 50.0), 0.95),
    (vec3(66.0, 3.5, 104.0), vec3(60.0, 3.5, 50.0), 0.60),
];
/// Mette nel mondo casa e albero: quelli di sempre, o quelli nuovi.
fn sample(mut cmd: Commands, mut meshes: ResMut<Assets<Mesh>>, mats: Res<super::Mats>) {
    use crate::sim::flora::Kind;
    let real = crate::sim::model::real() > 0;
    let worn = |k: Kind, s: u32| {
        let mut g = k.grid(s);
        if std::env::args().any(|a| a == "--rotti") {
            let hits: &[(Vec3, f32)] = if k == Kind::Oak {
                &[(vec3(0.1, 1.4, 0.35), 0.35), (vec3(1.6, 5.2, 1.5), 0.9)]
            } else {
                &[(vec3(-3.2, 4.6, 3.8), 1.1), (vec3(1.2, 1.4, 3.8), 0.8), (vec3(1.4, 7.4, 2.0), 1.2), (vec3(4.0, 2.6, 2.6), 0.9)]
            };
            for (p, r) in hits {
                (0..10).for_each(|_| _ = g.carve(*p, *r, 40.0));
            }
        }
        super::dress::wear(&g, super::dress::suited(&g).unwrap(), None).remove(0).1.unwrap()
    };
    let mut put = |m: Mesh, at: Vec3, turn: f32, bare: bool| {
        println!("campione: {} triangoli", super::real::weight(&m));
        let t = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(turn));
        let e = cmd.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(mats.0.clone()), t)).id();
        if bare {
            cmd.entity(e).insert(super::style::Bare);
        }
    };
    if a_reliquie() {
        let list = relics();
        let made: Vec<Mesh> = std::thread::scope(|s| list.iter().map(|(r, _)| s.spawn(|| super::relic::ready(*r, 0.1).0.clone().unwrap())).collect::<Vec<_>>().into_iter().map(|j| j.join().unwrap()).collect());
        for (m, (r, at)) in made.into_iter().zip(&list) {
            println!("campione: {r:?}: {} triangoli", super::real::weight(&m));
            cmd.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(mats.0.clone()), *at));
        }
        return;
    }
    if a_nuove() {
        use super::arsenal::{Made, PARTS, made, rest};
        for (k, arm) in Made::ALL.into_iter().enumerate() {
            let list: Vec<Mesh> = (0..PARTS)
                .filter_map(|part| made(arm, part).map(|m| m.transformed_by(rest(arm, part))))
                .collect();
            println!("campione: {arm:?}: {} triangoli", list.iter().map(super::real::weight).sum::<usize>());
            for m in list {
                cmd.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(mats.0.clone()), hung(k)));
            }
        }
        return;
    }
    if a_armi() {
        // la bocca verso sinistra
        for (arm, at, roll) in [(Arm::Boiler, vec3(-2.0, 1.3, 0.0), 0.0), (Arm::Punch, vec3(-2.0, 2.0, 0.0), 0.0), (Arm::Scraper, vec3(-2.2, 0.75, 0.0), 1.1)] {
            for k in 0..super::tools::PARTS {
                let Some(m) = super::tools::made(arm, k) else { continue };
                println!("campione: {arm:?} {k}: {} triangoli", super::real::weight(&m));
                let off = if arm == Arm::Punch && k == 4 { vec3(-0.75, 0.0, 0.0) } else { Vec3::ZERO };
                let t = Transform::from_translation(HERO + at + off).with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_z(roll));
                cmd.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(mats.0.clone()), t));
            }
        }
        return;
    }
    let works = a_opera();
    if !works.is_empty() {
        for (at, mut g) in works {
            if std::env::args().any(|a| a == "--rotti") {
                // un colpo sul fianco davanti, uno in cima all'altro capo
                let (lo, d) = (g.origin, g.dims.as_vec3() * g.size);
                for (p, r) in [(vec3(0.68, 0.45, 0.92), 0.16), (vec3(0.18, 0.88, 0.70), 0.13)] {
                    (0..10).for_each(|_| _ = g.carve(lo + d * p, (r * d.length()).clamp(0.3, 1.0), 40.0));
                }
            }
            put(super::dress::wear(&g, super::dress::suited(&g).unwrap(), None).remove(0).1.unwrap(), at, 0.0, false);
        }
        return;
    }
    if a_crollate() {
        for (k, x, turn) in [(4, -7.0, 0.0), (6, 7.0, 0.0), (4, -21.0, 2.6)] {
            put(worn(Kind::House(k), 0), FOE + vec3(x, 0.0, 0.0), turn, false);
        }
        return;
    }
    if a_alberi() {
        use Kind::*;
        let row = [(Fir, 0, -23.0), (Fir, 1, -17.5), (Cypress, 0, -13.5), (Bush, 0, -20.2), (Hedge, 0, -11.0), (Poplar, 0, -8.5), (Beech, 0, -3.0), (Rust, 1, 4.5), (Olive, 0, 9.5), (Bush, 1, 12.0), (Elder, 0, 18.5), (Cypress, 1, 26.0), (Oak, 0, 34.0)];
        for (k, s, x) in row {
            let m = if real { worn(k, s) } else { super::mesh::build(&k.grid(s), false).unwrap() };
            println!("campione: {k:?}, {} mila triangoli da vicino, {:?} più lontano", m.indices().unwrap().len() / 3000, [1, 2, 3, 4, 5].map(|l| super::trees::tree(k, s, l).indices().unwrap().len() / 3000));
            put(m, FOE + vec3(x, 0.0, if matches!(k, Bush | Hedge) { 4.0 } else { 0.0 }), 0.7, false);
        }
        return;
    }
    let trees = [(vec3(0.0, 0.0, 0.0), 0.4), (vec3(9.0, 0.0, -14.0), 2.0), (vec3(-31.0, 0.0, -8.0), 1.0), (vec3(-6.0, 0.0, -17.0), 1.0)];
    for (s, (off, turn)) in (0..).zip(trees) {
        if real {
            put(worn(Kind::Oak, s), TREE + off, turn, false);
        } else {
            put(super::mesh::build(&Kind::Oak.grid(s), false).unwrap(), TREE + off, turn, false);
        }
    }
    let home = if real { worn(Kind::House(1), 0) } else { super::mesh::build(&Kind::House(1).grid(0), false).unwrap() };
    put(home, HOME, 0.35, false);
}
/// Luce da banco: di taglio dall'alto a sinistra, un filo di freddo da destra, niente nebbia né grana.
fn bench(
    mut lamps: Query<(&super::style::Lamp, &mut DirectionalLight, &mut Transform)>,
    cam: Single<(&mut DistanceFog, &mut bevy::post_process::bloom::Bloom, &mut super::style::Finish), With<super::Cam>>,
) {
    for (l, mut d, mut t) in &mut lamps {
        let (lux, c, from) = if l.0 == 0 {
            (6_500.0, Color::srgb(1.0, 0.90, 0.74), vec3(-5.0, 7.0, 6.5))
        } else {
            (1_600.0, Color::srgb(0.55, 0.85, 0.80), vec3(7.0, -1.0, 3.0))
        };
        (d.illuminance, d.color) = (lux, c);
        *t = Transform::from_translation(from).looking_at(Vec3::ZERO, Vec3::Y);
    }
    let (mut fog, mut glow, mut finish) = cam.into_inner();
    fog.falloff = FogFalloff::Exponential { density: 0.0 };
    glow.intensity = 0.0;
    (finish.dial.y, finish.dial.z) = (0.0, 0.0);
}

/// La strada della camera che attraversa un nido: un punto ogni metro, senza curve secche e girando attorno alle cose grandi.
fn track(sim: &Sim, n: usize) -> Vec<Vec3> {
    // per ogni nido, i passaggi in fila e da quale capo si entra
    const TOUR: [&[(usize, bool)]; 3] = [
        &[(0, true), (7, true), (1, false), (3, false), (9, false)],
        &[(0, true), (1, false)],
        &[(0, true), (1, false), (2, false)],
    ];
    let (at, plan) = (sim.nests[n].at, &sim.nests[n].plan);
    let mut knots = vec![];
    for &(k, back) in TOUR[n.min(2)] {
        let (a, b, _) = plan.span(&plan.ways[k]);
        knots.extend(if back { [b, a] } else { [a, b] });
    }
    let knots: Vec<Vec3> = knots.iter().map(|k| at + vec3(k.x, 0.0, k.y)).collect();
    let mut all = vec![];
    for w in knots.windows(2) {
        let long = w[0].distance(w[1]).ceil().max(1.0) as usize;
        all.extend((0..long).map(|i| w[0].lerp(w[1], i as f32 / long as f32)));
    }
    // si scosta da ciò che incontra, poi si liscia, più volte
    for _ in 0..60 {
        for p in &mut all {
            let q = sim.soil.on(*p);
            if let Some((push, _)) = sim.props.probe(q, 1.6, 0.4, 4.2) {
                *p += push.with_y(0.0).clamp_length_max(0.6);
            }
            *p += sim.soil.berth(*p, 1.8) * 0.5;
        }
        let was = all.clone();
        for i in 2..all.len() - 2 {
            all[i] = (was[i - 2] + was[i - 1] + was[i] + was[i + 1] + was[i + 2]) / 5.0;
        }
    }
    all.iter_mut().for_each(|p| *p = sim.soil.on(*p) + Vec3::Y * 2.7);
    for _ in 0..12 {
        for i in 1..all.len() - 1 {
            all[i].y = (all[i - 1].y + all[i].y + all[i + 1].y) / 3.0;
        }
    }
    all
}

/// Il centro di una stanza rispetto al centro del nido.
fn place(sim: &Sim, n: usize, k: usize) -> Vec3 {
    let p = sim.nests[n].plan.rooms[k].at;
    vec3(p.x, 0.0, p.y)
}

/// I fogli della scena `schermate`, con la voce scelta e il posto del banco.
const SHEETS: [(Sheet, usize, usize); 15] = [
    (Sheet::Main, 0, 2),
    (Sheet::Options, 1, 2),
    (Sheet::Keys, 4, 2),
    (Sheet::Table, 1, 2),
    (Sheet::Rack, 0, 2),
    (Sheet::Pause, 2, 2),
    (Sheet::Sure(Ask::Leave), 0, 2),
    (Sheet::Sure(Ask::Reset), 1, 2),
    // il posto qui è il miracolo della pagina
    (Sheet::Wonders, 0, 0),
    (Sheet::Wonders, 12, 0),
    (Sheet::Wonder, 0, 0),
    (Sheet::Wonder, 2, 12),
    (Sheet::Wonder, 1, 4),
    (Sheet::Wonder, 5, 16),
    (Sheet::Report, 0, 2),
];

/// Copioni che passano dal menu al deposito alla zona.
fn play(name: &str, f: u32, v: &mut View, l: &mut Look, flow: &mut Flow) {
    let still = |from: Vec3, to: Vec3, fov: f32| Some((Transform::from_translation(from).looking_at(to, Vec3::Y), fov));
    l.cmd = Input::default();
    if name == "menu" {
        match f {
            42 => flow.open(Sheet::Options),
            72 => {
                flow.sheet = Sheet::None;
                flow.glide = true;
                flow.go(Stage::Depot);
            }
            158 => flow.open(Sheet::Pause),
            _ => {}
        }
        return;
    }
    if name == "schermate" {
        let Some(&(sheet, pick, slot)) = f.checked_sub(40).and_then(|g| SHEETS.get(g as usize / 20)) else { return };
        if f % 20 == 0 {
            use crate::sim::nest::Kind;
            use crate::sim::shift::End;
            let stage = match sheet {
                Sheet::Main | Sheet::Options | Sheet::Keys => Stage::Menu,
                Sheet::Pause | Sheet::Sure(_) => Stage::Shift,
                Sheet::Report => Stage::Over,
                _ => Stage::Depot,
            };
            if stage != flow.stage {
                flow.go(stage);
            }
            if std::env::var("ARMI").is_ok() {
                armed().into_iter().for_each(|a| flow.ledger.load[a.slot()] = a);
            }
            flow.card = crate::sim::deck::CARDS[slot].wonder;
            flow.tally = Some(Tally {
                end: End::Left,
                goal: crate::sim::quest::Goal::Souls,
                won: true,
                bill: crate::sim::pay::bill(true, 2, true, 6, 655, 3),
                errand: Some("Evacuation at the Market".into()),
                stake: 1.3,
                paid: 377,
                medals: 0,
                eyes: 1,
                rank: 3,
                nests: vec![(Kind::Womb, true), (Kind::Ossuary, true), (Kind::Crypt, false), (Kind::Ossuary, false)],
                flayed: 143,
                fleas: 512,
                hoard: 6,
                spent: 1,
                time: 1457.0,
            });
            flow.open(sheet);
        }
        if f % 20 == 2 {
            flow.pick = pick;
        }
        return;
    }
    if f == 1 {
        flow.sheet = Sheet::None;
        flow.go(Stage::Depot);
    }
    if name == "banco" {
        let w = &mut v.sim.players[0];
        (w.pos, w.prev) = (vec3(7.2, 0.0, -2.2), vec3(7.2, 0.0, -2.2));
        (l.yaw, l.pitch) = (-1.45, -0.25);
        l.hand = f == 45;
        return;
    }
    if name == "arredi" {
        let (eye, to) = match f {
            ..=90 => (vec3(-6.0, 1.7, -4.4), vec3(-7.0, 1.1, -7.3)),
            ..=100 => (vec3(-7.9, 1.5, -5.7), vec3(-7.7, 1.35, -7.1)),
            ..=110 => (vec3(6.9, 1.8, -4.6), vec3(6.2, 1.0, -7.3)),
            ..=120 => (vec3(-7.2, 1.7, -1.4), vec3(-10.0, 1.2, -2.7)),
            ..=130 => (vec3(6.9, 1.8, -0.9), vec3(9.4, 0.8, -2.8)),
            ..=140 => (vec3(-2.6, 1.9, 3.7), vec3(-4.6, 0.6, 1.6)),
            ..=150 => (vec3(7.0, 1.9, 6.4), vec3(9.9, 1.0, 4.4)),
            ..=160 => (vec3(-6.4, 1.8, 3.6), vec3(-9.6, 0.6, 4.4)),
            _ => (vec3(-1.6, 2.2, 0.4), vec3(0.0, 0.2, -3.4)),
        };
        l.fixed = still(eye, to, 0.85);
    }
    if name == "guerra" {
        use super::flow::Act;
        use crate::sim::war::War;
        let part = part();
        let seed = zone().seed;
        if f == 2 && part > 0 {
            // una guerra già cominciata: la prima missione è andata bene, la seconda male, e poi si arriva in fondo
            let mut w = War::new([1, 1, 2, 0][part.min(3) as usize], seed, None);
            for k in 0..if part == 2 { 6 } else { 0 } {
                w.play(k % 3, k % 2 == 0, 0);
            }
            // la terza parte comincia alla battaglia finale: vinta quella si vede come si chiude
            for _ in 0..if part == 3 { 12 } else { 0 } {
                if !matches!(w.now, crate::sim::war::Now::Finale(_) | crate::sim::war::Now::Over(_)) {
                    w.play(0, true, 0);
                }
            }
            flow.ledger.war = Some(w);
            flow.ledger.medals = 3;
            flow.front = super::front::Front::new(seed);
            flow.front.mission = Some(0);
            flow.report(part != 2, 1);
        }
        if f == 30 {
            flow.open(Sheet::Table);
        }
        if part == 0 {
            match f {
                210 => flow.force = Some(Act::Choose(2)),
                290 => flow.force = Some(Act::Choose(0)),
                350 => flow.force = Some(Act::Choose(1)),
                410 => flow.force = Some(Act::Battle(1)),
                470 => flow.force = Some(Act::Choose(1)),
                500 => (flow.front.over, flow.dirty) = (Some(6), true),
                540 => (flow.front.over, flow.force) = (None, Some(Act::Eye)),
                700 => flow.force = Some(Act::Choose(2)),
                750 => flow.force = Some(Act::Deploy(2)),
                _ => {}
            }
        } else if f == 900 {
            flow.force = Some(Act::Choose(1));
        } else if f == 940 {
            flow.force = Some(Act::Linger);
        }
        return;
    }
    if name == "tavolo" {
        return;
    }
    if name == "deposito" {
        l.yaw = 0.0;
        l.pitch = -0.08;
        let put = |v: &mut View, p: Vec3| {
            let w = &mut v.sim.players[0];
            (w.pos, w.prev) = (p, p);
        };
        match f {
            91 => put(v, vec3(-4.6, 0.0, 4.0)),
            92..=120 => (l.yaw, l.pitch) = (0.0, -0.42),
            121 => put(v, vec3(-7.9, 0.0, -2.2)),
            122..=150 => l.yaw = 1.45,
            151 => put(v, vec3(7.2, 0.0, -2.2)),
            152..=180 => l.yaw = -1.45,
            181 => put(v, vec3(7.4, 0.0, 4.4)),
            182..=210 => l.yaw = -1.5,
            211 => l.fixed = still(vec3(-4.4, 2.5, 3.6), vec3(-4.6, 0.9, 1.5), 0.75),
            225 => {
                put(v, vec3(-4.6, 0.0, 3.6));
                l.hand = true;
            }
            241.. => l.fixed = still(vec3(17.0, 9.0, 19.0), vec3(0.0, 0.5, -1.0), 0.95),
            _ => {}
        }
        return;
    }
    // dritti nella botola
    if f == 20 {
        let w = &mut v.sim.players[0];
        (w.pos, w.prev) = (crate::sim::depot::HATCH, crate::sim::depot::HATCH);
    }
    if flow.stage != Stage::Shift {
        return;
    }
    let zone = flow.zone.clone();
    let on = |v: &View, p: Vec2| v.sim.soil.on(vec3(p.x, 0.0, p.y));
    match name {
        "lancio" => {
            let to = zone.lift - zone.land;
            l.yaw = (-to.x).atan2(-to.y);
            l.pitch = if v.sim.players[0].drop { -0.75 } else { -0.05 };
            let c = on(v, zone.nests[0].at);
            match f {
                300..=320 => l.fixed = still(c + vec3(34.0, 26.0, 34.0), c, 1.0),
                321..=350 => {
                    let c = on(v, zone.yards[1].0);
                    l.fixed = still(c + vec3(13.0, 5.0, 13.0), c + Vec3::Y * 1.5, 1.0);
                }
                351.. => {
                    let c = on(v, zone.lift);
                    l.fixed = still(c + vec3(9.0, 2.6, 10.0), c + Vec3::Y * 2.0, 1.0);
                }
                _ => {}
            }
        }
        // le tracce sulla mappa, una ogni dodici fotogrammi: tre barricate, tre campi, le tombe, un rogo, carri per strada
        "tracce" => {
            v.sim.players[0].hp = 100.0;
            (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
            if f < 300 || (f - 300) % 12 != 0 {
                return;
            }
            let k = ((f - 300) / 12) as usize;
            let plan = zone.plan();
            let of = |n: &str| plan.items.iter().filter(|i| matches!(i.kind, crate::sim::flora::Kind::Trace(m, _) if m == n)).map(|i| (i.at, i.turn)).collect::<Vec<_>>();
            if k == 0 {
                let list: Vec<_> = crate::sim::traces::TRACES.iter().map(|t| (t.0, of(t.0).len())).collect();
                println!("TRACCE {list:?}");
            }
            let (name, n, far, up) = [("barricata", 0, 11.0, 3.4), ("barricata", 2, 9.0, 2.2), ("bivacco", 0, 13.0, 4.2), ("bivacco", 1, 15.0, 6.0), ("croci", 0, 9.0, 2.6), ("rogo", 0, 14.0, 3.0), ("carro", 1, 9.0, 2.4), ("carro", 5, 14.0, 4.0), ("carro", 9, 9.0, 2.2), ("barricata", 4, 16.0, 6.0)][k.min(9)];
            let all = of(name);
            let Some((at, turn)) = all.get(n % all.len().max(1)).copied() else { return };
            let to = on(v, at);
            let (eye, _) = (0..12)
                .map(|i| {
                    let d = Quat::from_rotation_y(turn + 0.5 + i as f32 * 0.5236) * Vec3::Z;
                    let eye = v.sim.soil.on(to + d * far) + Vec3::Y * up;
                    let look = to + Vec3::Y * 1.6 - eye;
                    (eye, v.sim.raycast(eye, look.normalize(), look.length()).0.min(look.length() - 3.0) - 0.05 * i as f32)
                })
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap();
            l.fixed = Some((Transform::from_translation(eye).looking_at(to + Vec3::Y * 1.0, Vec3::Y), 1.1));
            let q = v.sim.soil.on(eye + (eye - to).with_y(0.0).normalize() * 5.0);
            let p = &mut v.sim.players[0];
            (p.pos, p.prev, p.drop, p.vel) = (q, q, false, Vec3::ZERO);
            println!("TRACCIA {name} {n}: {at}");
        }
        // tutte le riprese di fila, da filmare con `--svelto --ogni 1`; `--nido` ne sceglie una (`SHOTS`)
        "scavi" => {
            v.sim.players[0].hp = 100.0;
            if f < 300 {
                return;
            }
            let (k, t) = shot_at(f - 300);
            digging(k, t, v, l);
        }
        // corvi, bestie e fumo: `--nido` 0 il branco, 1 lo stormo, 2 un'orda annunciata, 3 un posto che brucia
        "segnali" => {
            v.sim.players[0].hp = 100.0;
            (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
            if f < 300 {
                return;
            }
            let k = nest_or(0);
            if k == 7 {
                squished(v, l, f, &zone);
                return;
            }
            if k >= 4 {
                // la carezza: 4 di lato, 5 come la vede chi gioca
                caress(v, l, f, k >= 5);
                if k == 6 {
                    blessed(v, l, f);
                }
                return;
            }
            let put = |v: &mut View, q: Vec3, d: Vec3| {
                let p = &mut v.sim.players[0];
                (p.pos, p.prev, p.drop, p.vel, p.yaw) = (q, q, false, Vec3::ZERO, (-d.x).atan2(-d.z));
            };
            if f == 300 {
                let to = match k {
                    0 | 2 => {
                        let h = v.sim.fauna.herds.iter().map(|h| h.at).min_by(|a, b| a.distance(zone.land).total_cmp(&b.distance(zone.land))).unwrap();
                        on(v, h)
                    }
                    1 => v.sim.fauna.flocks.iter().filter(|o| !o.watch).map(|o| o.home).min_by(|a, b| a.distance(on(v, zone.land)).total_cmp(&b.distance(on(v, zone.land)))).unwrap(),
                    _ => v.sim.shift.as_ref().unwrap().smokes[0].1,
                };
                // la visuale più libera attorno
                let far = [13.0, 12.0, 34.0, 190.0][k.min(3)];
                let up = [2.6, 2.2, 5.0, 9.0][k.min(3)];
                let (eye, _) = (0..24)
                    .map(|i| {
                        let d = Quat::from_rotation_y(i as f32 * 0.2618) * Vec3::Z;
                        let eye = v.sim.soil.on(to + d * far) + Vec3::Y * up;
                        let look = to + Vec3::Y * 1.2 - eye;
                        (eye, v.sim.raycast(eye, look.normalize(), look.length()).0 / look.length() + eye.y * 0.002)
                    })
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .unwrap();
                let d = (to - eye).with_y(0.0).normalize();
                let high = [0.6, 1.6, 6.0, 26.0][k.min(3)];
                l.fixed = Some((Transform::from_translation(eye).looking_at(to + Vec3::Y * high, Vec3::Y), 1.05));
                let q = v.sim.soil.on(if k == 0 || k == 1 { eye - d * 16.0 } else { eye + d * 8.0 + d.cross(Vec3::Y) * 3.0 });
                put(v, q, d);
                println!("SEGNALI {k}: {eye} verso {to}");
            }
            if f == 336 && k < 3 {
                let from = l.fixed.unwrap().0;
                let d = from.forward().with_y(0.0).normalize();
                let me = from.translation;
                v.sim.dread(me + if k == 2 { d * 130.0 } else { -d * 40.0 }, me + if k == 2 { -d * 30.0 } else { d * 80.0 });
            }
        }
        "suolo" | "rilievo" | "tempo" => {
            v.sim.players[0].hp = 100.0;
            if f < 300 {
                return;
            }
            let k = if name == "tempo" { nest_or(1) } else { ((f - 300) / 12) as usize };
            if f % 12 == 0 && name != "tempo" || f == 300 {
                let (eye, to) = if name != "suolo" { vistas(&v.sim, k % 4) } else { reasons(&v.sim, k % 8) };
                l.fixed = Some((Transform::from_translation(eye).looking_at(to, Vec3::Y), 1.15));
                // chi gioca sta nell'inquadratura: dà la misura
                let d = (to - eye).with_y(0.0).normalize_or(Vec3::Z);
                let q = v.sim.soil.on(eye + d * 7.0 + d.cross(Vec3::Y) * 2.8);
                let p = &mut v.sim.players[0];
                (p.pos, p.prev, p.drop, p.vel, p.yaw) = (q, q, false, Vec3::ZERO, (-d.x).atan2(-d.z));
                (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
                println!("SUOLO {k}: {eye}");
            }
        }
        "piedi" => {
            v.sim.players[0].hp = 100.0;
            (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
            if f < 140 {
                return;
            }
            let one = std::env::args().any(|x| x == "--nido").then(nest);
            let k = one.unwrap_or(((f - 140) / 12) as usize).min(7);
            if (f - 140) % 12 == 0 {
                let (eye, to) = footing(&v.sim, k);
                // `--occhio` guarda un punto preciso della mappa
                let (eye, to) = a_occhio().unwrap_or((eye, to));
                l.fixed = Some((Transform::from_translation(eye).looking_at(to, Vec3::Y), 1.0));
                let p = &mut v.sim.players[0];
                let q = v.sim.soil.on(eye - (to - eye).with_y(0.0).normalize_or(Vec3::Z) * 6.0);
                (p.pos, p.prev, p.drop, p.vel) = (q, q, false, Vec3::ZERO);
                println!("PIEDI {k}: {eye} verso {to}");
            }
            // `--passo`: con `--nido 2` ci si allontana dal muretto a passi, col cannocchiale: le pietre devono restare le stesse
            if std::env::args().any(|x| x == "--passo") {
                static FROM: std::sync::OnceLock<(Vec3, Vec3, u32)> = std::sync::OnceLock::new();
                let (eye, to, zero) = *FROM.get_or_init(|| {
                    let (a, b) = footing(&v.sim, k);
                    (a, b, f)
                });
                let away = 12.0 + 1.5 * (f - zero).saturating_sub(12) as f32;
                let at = to + (eye - to).with_y(0.0).normalize_or(Vec3::Z) * away + Vec3::Y * (1.0 + away * 0.18);
                l.fixed = Some((Transform::from_translation(at).looking_at(to, Vec3::Y), 2.0 * (2.2 / away).atan()));
                println!("PASSO {f}: {away} m");
            }
        }
        "paesaggio" => {
            let day = super::day::Day::over(&zone);
            let to = day.cast().to;
            let mother = (v.sim.nests[0].at - on(v, zone.land)).with_y(0.0).normalize();
            let room = |v: &View, n: usize, k: usize| v.sim.nests[n].at + place(&v.sim, n, k);
            // filmando si resta in un punto solo, scelto con `--nido`, e lo sguardo scorre piano
            let stay = film().is_some();
            let k = if stay { nest() } else { (f.saturating_sub(301) / 12) as usize };
            let (at, up, dir) = match k {
                // lontano dalla polvere dell'atterraggio
                0 => (on(v, zone.land) + mother.cross(Vec3::Y) * 22.0, 2.4, to.with_y(0.12)),
                1 => (on(v, zone.land) + mother.cross(Vec3::Y) * 22.0, 2.4, mother.with_y(0.22)),
                2 => {
                    let (at, d) = v.sim.doorstep(0);
                    (at + d * 14.0, 2.8, -d + Vec3::Y * 0.02)
                }
                3 => (room(v, 0, 0) + mother * -14.0, 2.6, mother.with_y(0.05)),
                4 => (room(v, 1, 0) + to.with_y(0.0) * 12.0, 2.6, -to.with_y(0.05)),
                5 => (room(v, 2, 0) + mother * -10.0, 2.6, mother.with_y(0.05)),
                6 => (on(v, zone.lift) - mother * 40.0, 34.0, mother.with_y(-0.18)),
                // un'orda che arriva dalla nebbia: serve a vedere da quanto lontano si legge
                8 => (on(v, zone.land) + mother.cross(Vec3::Y) * 22.0, 2.4, to.with_y(0.0).normalize().with_y(0.10)),
                _ => (on(v, zone.lift) - to.with_y(0.0) * 16.0, 2.6, to.with_y(0.0).cross(Vec3::Y).with_y(0.05)),
            };
            // con `--suolo`, ogni terreno della zona due volte: come lo vede chi gioca, e a un passo
            let soils = std::env::args().any(|a| a == "--suolo");
            let (at, up, dir) = if soils && f > 300 {
                let kinds: Vec<u8> = [mat::COBBLE, mat::GRASS, mat::TRACK, mat::PLOW, mat::LITTER, 0]
                    .into_iter()
                    .filter(|m| v.sim.soil.paint.iter().filter(|p| p[0] == *m).count() > 900)
                    .collect();
                let (at, flat) = plain(&v.sim, kinds[k / 2 % kinds.len()], to);
                if f % 12 == 1 {
                    println!("SUOLO {} in {at} fra {kinds:?}", kinds[k / 2 % kinds.len()]);
                }
                if k % 2 == 0 { (at, 2.3, flat.with_y(-0.32)) } else { (at, 1.5, flat.with_y(-1.1)) }
            } else {
                (at, up, dir)
            };
            v.sim.players[0].hp = 100.0;
            if nest() == 8 && f == 300 {
                let mother = to.with_y(0.0).normalize();
                for k in 0..30 {
                    let (far, side) = (20.0 + 1.7 * k as f32, (k * 7 % 11) as f32 * 3.4 - 17.0);
                    let at = v.sim.soil.on(at + mother * far + mother.cross(Vec3::Y) * side);
                    if k % 3 == 0 {
                        v.sim.spawn_flayed(at, 0.0, Mode::Fight);
                    } else {
                        v.sim.spawn_flea(at, 0.0, Mode::Fight);
                    }
                }
                v.sim.rouse();
            }
            let ranks = std::env::args().any(|a| a == "--file");
            let turn = if stay && k != 8 { (f as f32 - 370.0) * 0.0032 } else { 0.0 };
            let dir = Quat::from_rotation_y(-turn) * dir;
            if (f % 12 == 1 || f == 309) && f > 300 {
                // chi gioca sta davanti, di lato: dà la misura di quello che c'è intorno
                let flat = dir.with_y(0.0).normalize_or(Vec3::Z);
                let q = v.sim.soil.on(at + flat * 6.0 + flat.cross(Vec3::Y) * 2.4);
                let p = &mut v.sim.players[0];
                (p.pos, p.prev, p.drop, p.vel) = (q, q, false, Vec3::ZERO);
                // con `--file`, un gruppo di nemici a 30, 60, 100, 200 e 300 metri: si distinguono?
                if ranks {
                    (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
                    for i in 0..60 {
                        let r = [30.0, 60.0, 100.0, 200.0, 300.0][i / 12] + (i % 3) as f32 * 1.5;
                        // ogni gruppo un po' più a destra, a ventaglio: nessuno copre quello dietro
                        let side = r * (0.13 * (i / 12) as f32 - 0.42) + (i % 12) as f32 * 1.6 - 8.0;
                        let q = v.sim.soil.on(at + flat * r + flat.cross(Vec3::Y) * side);
                        let yaw = flat.x.atan2(flat.z);
                        if i % 3 == 0 {
                            v.sim.spawn_flayed(q, yaw, Mode::Fight);
                        } else {
                            v.sim.spawn_flea(q, yaw, Mode::Fight);
                        }
                    }
                }
                // con `--orda`, sessanta nemici davanti, metà lontani: si leggono?
                if std::env::args().any(|a| a == "--orda") {
                    (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
                    for i in 0..60 {
                        let r = if i < 30 { 8.0 + (i % 6) as f32 * 2.2 } else { 24.0 + (i % 10) as f32 * 2.2 };
                        let side = ((i * 7) % 15) as f32 - 7.0;
                        let q = v.sim.soil.on(at + flat * r + flat.cross(Vec3::Y) * side);
                        let yaw = flat.x.atan2(flat.z);
                        if i % 4 == 0 {
                            v.sim.spawn_flayed(q, yaw, Mode::Fight);
                        } else {
                            v.sim.spawn_flea(q, yaw, Mode::Fight);
                        }
                    }
                }
            }
            let up = if ranks { 9.0 } else { up };
            let eye = v.sim.soil.on(at) + Vec3::Y * up;
            l.fixed = Some((Transform::from_translation(eye).looking_to(if ranks { dir.with_y(-0.03) } else { dir }, Vec3::Y), 1.15));
        }
        "quadretti" => {
            v.sim.players[0].hp = 100.0;
            if f < 300 {
                return;
            }
            let (k, t) = ((f - 300) / CROWD, (f - 300) % CROWD);
            // con `--fuori` si parte dall'orda all'aperto
            let k = if std::env::args().any(|a| a == "--fuori") { 2 } else { (k as usize).min(2) };
            let (at, dir) = if k < 2 {
                let mid = v.sim.nests[k].at + place(&v.sim, k, 0);
                let dir = (v.sim.nests[k].at - on(v, zone.land)).with_y(0.0).normalize();
                (mid - dir * 9.0, dir)
            } else {
                let (at, d) = v.sim.doorstep(0);
                (at + d * 20.0, -d)
            };
            let side = dir.cross(Vec3::Y);
            if t == 0 {
                (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
                let q = v.sim.soil.on(at);
                let p = &mut v.sim.players[0];
                (p.pos, p.prev, p.drop, p.vel) = (q, q, false, Vec3::ZERO);
                for i in 0..30 {
                    let q = v.sim.soil.on(at + dir * (6.0 + (i / 5) as f32 * 2.6) + side * ((i % 5) as f32 * 2.6 - 5.2 + (i / 5 % 2) as f32 * 1.1));
                    let yaw = dir.x.atan2(dir.z);
                    if i % 2 == 0 { v.sim.spawn_bred(Some(k.min(1)), q, yaw, Mode::Fight) } else { _ = v.sim.spawn_flea(q, yaw, Mode::Fight) }
                }
            }
            // un'andata e ritorno di un quarto d'angolo scarso, uguale nei tre modi
            let turn = if t > HUSH { ((t - HUSH) % TURN).saturating_sub(9) as f32 / (TURN - 9) as f32 } else { 0.0 };
            (l.yaw, l.pitch) = ((-dir.x).atan2(-dir.z) + (turn * std::f32::consts::TAU).sin() * 0.30, -0.06);
            l.cmd = Input { yaw: l.yaw, pitch: l.pitch, ..default() };
        }
        "confine" => {
            if v.sim.players[0].drop && f < 300 {
                return;
            }
            // senza film: ferme a distanze diverse dal confine, da dove si atterra fin sulla linea
            let stop = f.saturating_sub(300) / 26;
            if f == 300 || film().is_none() && f > 300 && (f - 300) % 26 == 0 {
                (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
                let plan = zone.plan();
                let ends = plan.roads.iter().flat_map(|r| [r.line[0], *r.line.last().unwrap()]);
                let gate = ends.max_by(|a, b| gloom::depth(*a).total_cmp(&gloom::depth(*b))).unwrap();
                let from = if film().is_some() { 26.0 } else { FROM[(stop as usize).min(FROM.len() - 1)] };
                let q = v.sim.soil.on(gloom::hold(vec3(gate.x, 0.0, gate.y), from));
                let p = &mut v.sim.players[0];
                (p.pos, p.prev, p.drop, p.vel) = (q, q, false, Vec3::ZERO);
                (l.yaw, l.pitch) = ((-gate.x).atan2(-gate.y), -0.05);
            }
            l.cmd = Input { mv: vec2(0.0, if f > 300 && (film().is_some() || stop as usize + 1 == FROM.len()) { 1.0 } else { 0.0 }), sprint: true, yaw: l.yaw, pitch: l.pitch, ..default() };
        }
        "creatura" => {
            v.sim.players[0].hp = 100.0;
            if v.sim.players[0].drop && f < 300 {
                return;
            }
            if v.sim.soil.hulk.is_none() {
                v.sim.rouse_hulk(crate::sim::hulk::ring(0.0, 1.0, 230.0, 3), zone.seed);
            }
            if film().is_none() && f.saturating_sub(300) % PAUSE == 0 {
                (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
            }
            if film().is_some() {
                let mut f = f.saturating_sub(300);
                let takes = takes(v.sim.soil.hulk.as_ref().unwrap().plan());
                let Some((take, long)) = takes.iter().find(|t| if f < t.1 { true } else { f -= t.1; false }) else { return };
                if f == 0 {
                    (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
                    let (eye, to) = match take {
                        Fire(eye, to) if v.sim.soil.hulk.as_ref().unwrap().plan().heart.0 != *to => (*eye, *to),
                        Dolly(eye, to) if eye[0].z > -60.0 && eye[0].x > -60.0 => (eye[0], to[0]),
                        _ => (Vec3::ZERO, Vec3::ZERO),
                    };
                    if eye != to {
                        let h = v.sim.soil.hulk.as_ref().unwrap();
                        let [eye, to] = [eye, to].map(|p| h.point(p.x, p.y, p.z));
                        ambush(&mut v.sim, eye.lerp(to, 0.7), (eye - to).with_y(0.0).normalize());
                    }
                }
                let h = v.sim.soil.hulk.as_ref().unwrap();
                let at = |p: Vec3| h.point(p.x, p.y, p.z);
                l.cmd = Input::default();
                let (spot, look) = match take {
                    Dolly(eye, to) | Die(eye, to) => {
                        // l'ultima ripresa è la sua morte, anche se chi spara non ha avuto il tempo di finirla
                        if f == 20 && matches!(take, Die(..)) {
                            v.sim.soil.hulk.as_mut().unwrap().dying.get_or_insert(0.0);
                            return;
                        }
                        let t = f as f32 / *long as f32;
                        let [eye, to] = [eye, to].map(|p| at(p[0].lerp(p[1], t)));
                        l.fixed = Some((Transform::from_translation(eye).looking_at(to, Vec3::Y), 1.15));
                        return;
                    }
                    Run(line) => {
                        // il punto verso cui andare: il primo che non si è ancora lasciato alle spalle
                        let p = v.sim.players[0].pos;
                        let z = |q: &Vec3| at(*q);
                        let k = (1..line.len()).find(|k| {
                            let (a, b) = (z(&line[k - 1]).with_y(0.0), z(&line[*k]).with_y(0.0));
                            (p.with_y(0.0) - b).dot(b - a) < 0.0
                        });
                        let goal = if f == 0 { 1 } else { k.unwrap_or(line.len() - 1) };
                        let from = if f == 0 { v.sim.soil.on(z(&line[0]) + Vec3::Y) } else { p };
                        l.cmd = Input { mv: vec2(0.0, 1.0), sprint: true, ..default() };
                        (from, (z(&line[goal]) - from).with_y(0.0).normalize() - Vec3::Y * 0.06)
                    }
                    Fire(from, to) => {
                        let from = if f == 0 { v.sim.soil.on(at(*from) + Vec3::Y) } else { v.sim.players[0].pos };
                        l.cmd = Input { fire: f > 15, aim: true, ..default() };
                        (from, (at(*to) - from - Vec3::Y * 1.7).normalize())
                    }
                };
                l.fixed = None;
                (l.yaw, l.pitch) = ((-look.x).atan2(-look.z), look.y.asin());
                (l.cmd.yaw, l.cmd.pitch) = (l.yaw, l.pitch);
                let p = &mut v.sim.players[0];
                if f == 0 {
                    (p.pos, p.prev, p.drop, p.vel) = (spot, spot, false, Vec3::ZERO);
                }
                return;
            }
            let k = (f.saturating_sub(300) / PAUSE) as usize;
            let h = v.sim.soil.hulk.as_ref().unwrap();
            let k = nest_or(k) % HULK as usize;
            let (eye, to, walk) = sights(h.plan())[k];
            let [mut eye, to] = [eye, to].map(|p| h.point(p.x, p.y, p.z));
            if walk {
                eye = v.sim.soil.on(eye) + Vec3::Y * 1.7;
            }
            let dir = (to - eye).normalize();
            l.fixed = Some((Transform::from_translation(eye).looking_to(dir, if dir.y < -0.99 { Vec3::X } else { Vec3::Y }), 1.15));
            l.cmd = Input::default();
            if walk {
                // chi gioca sta davanti, di lato: dà la misura
                let flat = dir.with_y(0.0).normalize_or(Vec3::Z);
                let q = v.sim.soil.on(eye - Vec3::Y * 0.8 + flat * 6.0 + flat.cross(Vec3::Y) * 1.8);
                let p = &mut v.sim.players[0];
                (p.pos, p.prev, p.drop, p.vel, p.yaw) = (q, q, false, Vec3::ZERO, (-flat.x).atan2(-flat.z));
                // nelle sale, un po' di nemici arrivano all'ultimo: si deve vedere se staccano dalla carne
                if (12..17).contains(&k) && f.saturating_sub(300) % PAUSE == PAUSE - 24 {
                    ambush(&mut v.sim, q + flat * 9.0, -flat);
                }
            }
        }
        // tutto insieme: l'angelo con la Caldaia in mezzo alla zona, e davanti a lui ogni nemico, intero e ferito
        "biomi" if std::env::args().any(|a| a == "--scontro") => {
            v.sim.players[0].hp = 100.0;
            if v.sim.players[0].drop && f < 300 {
                return;
            }
            let all = stops(&v.sim, &zone);
            let (eye, dir) = all[nest_or(0) % all.len()];
            let fore = dir.with_y(0.0).normalize_or(Vec3::Z);
            let right = fore.cross(Vec3::Y);
            let o = eye + fore * 7.0;
            let spot = |v: &View, x: f32, z: f32, up: f32| v.sim.soil.on(o + right * x + fore * z) + Vec3::Y * up;
            let yaw = (-fore.x).atan2(-fore.z);
            let reel = film().is_some();
            if f < 306 || f % 12 == 5 && !reel {
                // si rimettono al loro posto a ogni veduta: la simulazione intanto va avanti
                let q = spot(v, 0.0, 0.0, 0.0);
                let p = &mut v.sim.players[0];
                (p.pos, p.prev, p.drop, p.vel, p.yaw, p.gloom) = (q, q, false, Vec3::ZERO, yaw, 0.0);
            }
            if f == 300 || f == 301 {
                (v.sim.pack, v.sim.fleas, v.sim.hoard) = (vec![], vec![], vec![]);
            }
            if f == 302 {
                // nel filmato sono vivi, e gli vengono addosso
                let mode = |m| if reel { m } else { Mode::Dummy };
                // `--razze`: solo scorticati, un branco misto
                let herd = a_razze();
                for k in 0..if herd { 16 } else { 0 } {
                    let (x, z) = ((k % 4) as f32 * 2.6 - 4.4 + (k * 5 % 3) as f32 * 0.5, 9.0 + (k / 4) as f32 * 3.4 + (k * 7 % 4) as f32 * 0.6);
                    let q = spot(v, x, z, 0.0);
                    v.sim.spawn_flayed(q, yaw + std::f32::consts::PI, mode(Mode::Fight));
                }
                if herd {
                    v.sim.rouse();
                    return;
                }
                for (x, z, t) in [(-1.7, 6.2, 0.3), (2.6, 7.6, -0.4), (-4.6, 10.5, 0.5)] {
                    let q = spot(v, x, z, 0.0);
                    v.sim.spawn_flayed(q, yaw + std::f32::consts::PI + t, mode(Mode::Fight));
                }
                for (x, z, t) in [(1.1, 3.6, -0.3), (-0.9, 4.0, 0.5), (3.4, 5.0, -0.7), (-3.2, 5.4, 0.6), (0.7, 6.4, 0.0)] {
                    let q = spot(v, x, z, 0.0);
                    _ = v.sim.spawn_flea(q, yaw + std::f32::consts::PI + t, mode(Mode::Fight));
                }
                let q = spot(v, 1.0, 11.5, 0.0);
                v.sim.spawn_hoarder(q, yaw + std::f32::consts::PI, mode(Mode::Fight));
                let q = spot(v, -2.6, 9.0, 0.0);
                v.sim.spawn_otre(q, mode(Mode::Fight));
            }
            if (306..330).contains(&f) && !reel {
                // il secondo scorticato e il Rigattiere portano già i segni
                let k = f - 306;
                let j = |n: f32| ((k as f32 * n).sin()) * 0.28;
                let to = if k < 9 { spot(v, 2.6 + j(2.1), 7.6, 0.62 + j(3.3) * 0.3) } else { spot(v, 1.0 + j(2.1) * 2.6, 11.5, 1.05 + j(3.7)) };
                let from = spot(v, 0.6, 1.0, 1.5);
                v.sim.try_shot(from, to, if k % 3 == 0 { &SLUG } else { &BURST });
            }
            let k = (f.saturating_sub(329) / 12) as usize;
            let (at, to, fov) = [
                (Vec3::ZERO, Vec3::ZERO, 0.0),
                (vec3(1.5, 1.35, 2.7), vec3(0.0, 1.30, 0.0), 0.80),
                (vec3(1.5, 2.1, -2.6), vec3(0.0, 1.05, 7.0), 0.95),
                (vec3(-1.4, 1.55, 7.6), vec3(1.0, 1.0, 11.5), 0.90),
                (vec3(-1.2, 1.7, 9.4), vec3(0.4, 1.0, 2.0), 0.80),
                (vec3(1.9, 0.75, 1.9), vec3(-0.5, 0.55, 5.4), 0.85),
                (vec3(-1.9, 1.9, -1.9), vec3(0.2, 1.35, 1.0), 0.80),
            ][k.min(6)];
            l.fixed = (fov > 0.0).then(|| {
                let (a, b) = (spot(v, at.x, at.z, at.y), spot(v, to.x, to.z, to.y));
                (Transform::from_translation(a).looking_at(b, Vec3::Y), fov)
            });
            if reel {
                // la camera è quella del gioco: spara al più vicino e arretra
                l.fixed = None;
                let me = v.sim.players[0].pos;
                let near = v.sim.pack.iter().filter(|b| b.alive).map(|b| b.pos).chain(v.sim.hoard.iter().map(|b| b.pos));
                let to = near.min_by(|a, b| a.distance(me).total_cmp(&b.distance(me))).unwrap_or(me + fore * 9.0) - me;
                let want = (-to.x).atan2(-to.z);
                let turn = (want - l.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                l.yaw = if f < 320 { yaw } else { l.yaw + turn.clamp(-0.05, 0.05) };
                l.pitch = -0.12;
                l.arm = Arm::Boiler;
                l.cmd = Input { mv: vec2(0.0, if f % 90 < 45 { -0.6 } else { 0.0 }), yaw: l.yaw, pitch: l.pitch, arm: l.arm, fire: f > 340 && f % 50 < 34, ..default() };
                return;
            }
            (l.yaw, l.pitch) = (yaw, -0.10);
            l.arm = if k == 5 { Arm::Punch } else { Arm::Boiler };
            l.cmd = Input { yaw, pitch: -0.10, arm: l.arm, fire: k == 2, ..default() };
        }
        "ali" => {
            if v.sim.players[0].drop && f < 300 {
                return;
            }
            if f == 300 {
                let to = v.sim.soil.on(pad(&v.sim));
                let p = &mut v.sim.players[0];
                (p.pos, p.prev, p.drop, p.vel) = (to, to, false, Vec3::ZERO);
                l.yaw = to.x.atan2(to.z);
            }
            (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
            v.sim.players[0].since_hurt = 60.0;
            v.sim.players[0].hp = 100.0;
            let p = &v.sim.players[0];
            let want = if f > 300 { pilot(&v.sim, p.pos, l.yaw) } else { l.yaw };
            // un polso umano: gira piano
            l.yaw += (crate::sim::wrap(want - l.yaw) * 0.07).clamp(-0.030, 0.030);
            // ogni tanto si alza sopra tutto
            let t = f.saturating_sub(300) as f32 / if brisk() { 30.0 } else { 60.0 };
            let up = if t > 5.0 && t < 6.6 { 0.42 } else { -0.03 };
            l.pitch += (up - l.pitch) * 0.08;
            // in campagna, dove c'è spazio: due curve larghe, un avvitamento, e alla fine si posa
            let open = zone.biome == crate::sim::scape::Biome::Fields;
            let bend = match t {
                _ if !open => 0.0,
                2.6..3.6 => 0.05,
                3.6..5.0 => -0.05,
                _ => 0.0,
            };
            l.yaw += bend;
            let twirl = (t * 30.0).round() as i32 == if open { 222 } else { 118 };
            let go = (vec2(0.0, 1.0), t > 0.9 && (p.fly.is_none() && f % 30 != 0 || p.fly.is_some()));
            let mv = if open && t > 8.6 { vec2(0.0, if p.fly.is_some() { -1.0 } else { 0.0 }) } else { go.0 + Vec2::X * twirl as i32 as f32 };
            let wings = go.1 && !(open && t > 8.5);
            l.cmd = Input { mv, dash: twirl, sprint: true, wings, yaw: l.yaw, pitch: l.pitch, ..default() };
        }
        "borgo" => {
            if v.sim.players[0].drop && f < 300 {
                return;
            }
            let (k, t) = (f.saturating_sub(300) as usize / 90, f.saturating_sub(300) % 90);
            let list = &v.sim.shift.as_ref().unwrap().town;
            let h = &list[k.min(list.len() - 1)];
            let (at, d) = (h.at, Quat::from_rotation_y(h.yaw) * Vec3::Z);
            if t == 0 {
                println!("{} a {at}", h.name());
                v.sim.players[0].kit.spare_tank = 40;
                let p = &mut v.sim.players[0];
                (p.pos, p.prev, p.drop, p.vel) = (at, at, false, Vec3::ZERO);
                (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
                for n in 0..12 {
                    let q = v.sim.soil.on(at + d * 24.0 + d.cross(Vec3::Y) * (n as f32 - 6.0) * 2.0);
                    v.sim.spawn_flayed(q, 0.0, Mode::Fight);
                }
            }
            v.sim.players[0].hp = 100.0;
            (l.yaw, l.pitch) = (d.x.atan2(d.z), 0.05);
            l.cmd = Input::default();
            l.hand |= t == 40;
            // dopo l'uso si guarda dagli occhi del gioco
            l.fixed = (t < 38).then(|| {
                let eye = at + d * 7.0 + d.cross(Vec3::Y) * 3.0 + Vec3::Y * 2.6;
                (Transform::from_translation(eye).looking_at(at + Vec3::Y * 1.6, Vec3::Y), 1.15)
            });
        }
        "biomi" => {
            v.sim.players[0].hp = 100.0;
            if v.sim.players[0].drop && f < 300 {
                return;
            }
            let (stay, t) = if film().is_some() { (TAKE, f.saturating_sub(300) % TAKE) } else { (STAY, 0) };
            let k = (f.saturating_sub(300) / stay) as usize;
            let k = nest_or(if stay == TAKE { REEL[zone.biome as usize][k % 6] } else { k });
            let all = stops(&v.sim, &zone);
            let (eye, dir) = all[k % all.len()];
            let flat = dir.with_y(0.0).normalize_or(Vec3::Z);
            let high = eye.y - v.sim.soil.at(eye);
            let run = stay == TAKE && high < 10.0;
            l.fixed = (!run).then(|| {
                let at = eye + flat * t as f32 * 0.24;
                (Transform::from_translation(at).looking_to(dir, Vec3::Y), 1.15)
            });
            l.cmd = Input::default();
            if run {
                // la camera è quella del gioco
                (l.yaw, l.pitch) = ((-flat.x).atan2(-flat.z) + (t as f32 / TAKE as f32 - 0.5) * 0.16, dir.y * 0.6);
                l.cmd = Input { mv: vec2(0.0, 1.0), sprint: true, yaw: l.yaw, pitch: l.pitch, ..default() };
            }
            if f % stay == 300 % stay || f % STAY == 1 && !run {
                // chi gioca sta davanti, di lato: dà la misura di quello che c'è intorno
                let q = v.sim.soil.on(if run { eye } else { eye + flat * 6.0 + flat.cross(Vec3::Y) * 2.2 });
                let p = &mut v.sim.players[0];
                (p.pos, p.prev, p.drop, p.vel, p.yaw) = (q, q, false, Vec3::ZERO, (-flat.x).atan2(-flat.z));
                p.gloom = 0.0;
                (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
                // `--nemici`: a otto distanze, per vedere se si staccano da quello che hanno dietro
                if std::env::args().any(|a| a == "--nemici") {
                    for (k, far) in [9.0f32, 14.0, 20.0, 28.0, 38.0, 50.0, 70.0, 95.0].into_iter().enumerate() {
                        for (n, x) in [-0.42f32, -0.24, -0.08, 0.10, 0.26].into_iter().enumerate() {
                            let x = x + (k as f32 * 0.618).fract() * 0.14 - 0.07;
                            let q = v.sim.soil.on(eye + flat * far + flat.cross(Vec3::Y) * x * far);
                            if (k * 5 + n) % 3 == 0 {
                                v.sim.spawn_flayed(q, 0.6, Mode::Dummy);
                            } else {
                                v.sim.spawn_flea(q, 0.6, Mode::Dummy);
                            }
                        }
                    }
                }
            }
        }
        "luoghi" => {
            v.sim.players[0].hp = 100.0;
            if v.sim.players[0].drop && f < 300 {
                return;
            }
            // in un filmato ogni luogo dura `TOUR` fotogrammi, se no quattro lati fermi
            const TOUR: u32 = 130;
            let on_film = film().is_some();
            let (k, t) = if on_film {
                (f.saturating_sub(300) / TOUR, f.saturating_sub(300) % TOUR)
            } else {
                (f.saturating_sub(311) / 80, f.saturating_sub(311) / 20 % 4 * TOUR)
            };
            let k = nest_or(k as usize) % 3;
            let all = zone.yards.iter().filter_map(|y| if let outpost::Spot::Only(p) = y.2 { Some((y.0, y.1, p)) } else { None });
            let (at, turn, place) = all.clone().nth(k).unwrap();
            let (c, q) = (on(v, at), Quat::from_rotation_y(turn));
            let front = |x: f32, z: f32| c + q * vec3(x, 0.0, z);
            let first = if on_film { t == 0 } else { (f + 80 - 311) % 80 == 0 } || f == 301;
            if first {
                let yard = place.yard();
                let p = &mut v.sim.players[0];
                let to = v.sim.soil.on(front(yard.x + 2.0, yard.y));
                (p.pos, p.prev, p.drop, p.vel, p.yaw) = (to, to, false, Vec3::ZERO, turn);
                (v.sim.pack, v.sim.fleas, v.sim.hoard) = (vec![], vec![], vec![]);
                if !on_film {
                    v.sim.shift.as_mut().unwrap().camps.fill(true);
                }
            }
            let (high, far) = place.view();
            let a = if on_film { -0.75 + 1.35 * t as f32 / TOUR as f32 } else { t as f32 / TOUR as f32 * 1.57 + 0.5 };
            let eye = v.sim.soil.on(front(a.sin() * far, a.cos() * far)) + Vec3::Y * (2.4 + high * 0.35);
            l.fixed = Some((Transform::from_translation(eye).looking_at(c + Vec3::Y * high, Vec3::Y), 1.1));
        }
        "schianti" => {
            use crate::sim::flora::Kind;
            v.sim.players[0].hp = 100.0;
            if v.sim.players[0].drop && f < 300 {
                return;
            }
            // `--nido 0`: un albero cade fra gli altri. 1: cade su una casa
            static PICK: std::sync::OnceLock<(Vec3, Vec3, Vec3)> = std::sync::OnceLock::new();
            if f < 280 {
                return;
            }
            let (at, dir, eye) = *PICK.get_or_init(|| {
                let tree = |k: Kind| matches!(k, Kind::Beech | Kind::Fir | Kind::Oak | Kind::Rust);
                let plan = zone.plan();
                let inside = plan.items.iter().filter(|i| gloom::depth(i.at) < -80.0);
                let spots: Vec<(Vec2, Vec2)> = if nest() == 0 {
                    let near = |p: Vec2| plan.items.iter().filter(move |i| tree(i.kind) && (3.5..7.0).contains(&i.at.distance(p)));
                    inside.filter(|i| i.kind == Kind::Beech).filter_map(|i| near(i.at).next().map(|n| (i.at, (n.at - i.at).normalize()))).take(150).collect()
                } else {
                    let homes = inside.filter(|i| matches!(i.kind, Kind::Farm(_) | Kind::House(_)));
                    homes.flat_map(|i| [1.0, -1.0].map(|s| {
                        let d = Vec2::from_angle(-i.turn).rotate(Vec2::Y * s);
                        (i.at + d * (i.kind.plot().1 * 0.5 + 3.0), -d)
                    })).take(80).collect()
                };
                let mut best = (f32::MIN, (Vec3::ZERO, Vec3::X, Vec3::ZERO));
                for (p, d) in spots {
                    let (at, dir) = (v.sim.soil.on(vec3(p.x, 0.0, p.y)), vec3(d.x, 0.0, d.y));
                    for k in 0..24 {
                        let away = Quat::from_rotation_y(k as f32 * 0.262) * dir;
                        let eye = v.sim.soil.on(at + dir * 3.5 + away * 13.0) + Vec3::Y * 2.4;
                        // quanto si vede: il piede, il tronco, dove arriva, e da quanto vicino comincia il primo ostacolo
                        let look = [at + Vec3::Y, at + Vec3::Y * 4.0, at + Vec3::Y * 7.0, at + dir * 4.0 + Vec3::Y * 2.0, at + dir * 7.0 + Vec3::Y];
                        let seen = look.map(|q| {
                            let far = q.distance(eye) - 1.4;
                            (v.sim.raycast(eye, (q - eye).normalize(), far).0 / far).powi(2)
                        });
                        let score = seen.iter().sum::<f32>() - away.dot(dir).abs() * 1.2;
                        if score > best.0 {
                            best = (score, (at, dir, eye));
                        }
                    }
                }
                println!("SCHIANTO visibile {:.2} a {}", best.0, best.1.0);
                best.1
            });
            if f == 280 && nest() == 1 {
                v.sim.add(at - Vec3::Y * 0.3, 0.4, Kind::Beech.grid(1));
            }
            l.fixed = still(eye, at + dir * 3.0 + Vec3::Y * 3.2, 1.1);
            if f <= 296 {
                let p = &mut v.sim.players[0];
                let q = eye.lerp(at, -0.4);
                (p.pos, p.prev, p.drop, p.vel) = (q, q, false, Vec3::ZERO);
                p.pos = v.sim.soil.on(p.pos);
            }
            l.cmd = Input::default();
            (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
            if f >= 320 && f % 4 == 0 && f < 420 {
                let foot = |b: &crate::sim::Body| b.pose.translation.with_y(0.0).distance(at.with_y(0.0));
                let w = (0..v.sim.props.len()).min_by(|a, b| foot(&v.sim.props[*a].body).total_cmp(&foot(&v.sim.props[*b].body))).unwrap();
                let up = v.sim.props[w].body.grid.count > 4000;
                for s in [-0.35, 0.0, 0.35] {
                    if up {
                        v.sim.strike(w, at + Vec3::Y * 0.8 + dir.cross(Vec3::Y) * s, dir, &BLAST);
                    }
                }
            }
        }
        "doni" => {
            if v.sim.players[0].drop && f < 300 {
                return;
            }
            let t = f.saturating_sub(300);
            let k = nest().min(v.sim.shift.as_ref().unwrap().boons.len() - 1);
            let (place, at, mid, yaw, state) = {
                let b = &v.sim.shift.as_ref().unwrap().boons[k];
                (b.place, b.at, b.mid, b.yaw, b.state)
            };
            let q = Quat::from_rotation_y(yaw);
            // da dove si arriva
            let from = match place {
                Place::Mill => mid + q * vec3(-1.5, 6.7, -4.2),
                Place::Hollow => v.sim.soil.on(mid + q * vec3(0.0, 0.0, 6.0)),
                Place::Market => v.sim.soil.on(mid + q * vec3(0.0, 0.0, 7.5)),
                Place::Graves => v.sim.soil.on(mid + q * vec3(0.0, 0.0, -4.5)),
                _ => v.sim.soil.on(mid + q * vec3(0.0, 0.0, 7.0)),
            };
            let put = |v: &mut View, to: Vec3| {
                let p = &mut v.sim.players[0];
                (p.pos, p.prev, p.drop, p.vel) = (to, to, false, Vec3::ZERO);
            };
            if f <= 300 {
                v.sim.shift.as_mut().unwrap().camps.fill(true);
                (v.sim.pack, v.sim.fleas, v.sim.hoard) = (vec![], vec![], vec![]);
                put(v, from);
                let p = &mut v.sim.players[0];
                p.hp = if place == Place::Hollow { 34.0 } else { 100.0 };
                (p.kit.spare_tank, p.kit.spare_drum) = (160, 6);
                if place == Place::Henge {
                    (p.halo.grace, p.halo.wait) = (6.0, [58.0, 7.0, 21.0, 34.0]);
                }
            }
            if place != Place::Hollow {
                v.sim.players[0].hp = 100.0;
            }
            let me = v.sim.players[0].pos;
            let look = |l: &mut Look, to: Vec3| {
                let d = to - me - Vec3::Y * 1.6;
                l.yaw = (-d.x).atan2(-d.z);
                l.pitch = d.y.atan2(d.with_y(0.0).length()).clamp(-0.5, 0.4);
            };
            l.cmd = Input::default();
            let far = (at - me).with_y(0.0).length();
            // si arriva a piedi, ci si ferma lì davanti, si usa
            if matches!(state, State::Fresh) {
                look(l, at + Vec3::Y * 1.0);
                l.cmd.mv = Vec2::Y * (far > 1.7) as i32 as f32;
            }
            l.hand |= t >= 75 && far < 1.8 && matches!(state, State::Fresh);
            // chi filma guarda di lato: alle spalle, così vicino, si vedrebbe solo l'armatura
            let see = match (place, state) {
                (Place::Mill, _) => Some((vec3(5.6, 9.4, -10.4), vec3(0.9, 7.5, -4.2))),
                (Place::Market, _) => Some((vec3(-4.6, 2.3, 3.6), vec3(0.4, 1.2, 0.6))),
                (Place::Hollow, _) => Some((vec3(-2.3, 2.5, -0.9), vec3(1.4, 0.9, 0.3))),
                (Place::Henge, _) => None,
                (_, State::Fresh) => Some((vec3(3.4, 2.7, -4.6), vec3(0.0, 1.7, -10.6))),
                (_, State::Busy(_)) => Some((vec3(6.0, 4.8, -13.0), vec3(-0.5, 0.8, 0.0))),
                (_, State::Ripe) => Some((vec3(0.5, 3.2, -6.4), vec3(0.0, 1.3, -13.0))),
                _ => None,
            };
            l.fixed = see.map(|(eye, to)| (Transform::from_translation(mid + q * eye).looking_at(mid + q * to, Vec3::Y), 1.0));
            match place {
                Place::Mill => l.map = t > 105,
                Place::Henge if t > 80 => l.yaw += 0.012,
                Place::Graves if t > 80 && !matches!(state, State::Fresh) => {
                    // chi filma non combatte: dopo un po' cadono da soli
                    match state {
                        State::Busy(_) => {
                            look(l, mid + Vec3::Y);
                            l.fire = t % 6 == 0;
                            if t > 170 {
                                v.sim.cull(me, (t - 170) as f32 * 0.7);
                            }
                        }
                        State::Ripe => {
                            look(l, at + Vec3::Y * 1.4);
                            if far > 5.5 {
                                put(v, from);
                            }
                            l.cmd.mv = Vec2::Y * (far > 1.3) as i32 as f32;
                            l.hand |= far < 1.6;
                        }
                        _ => {
                            // fuori, verso chi arriva dal cancello
                            static TOOK: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
                            let since = t - *TOOK.get_or_init(|| t);
                            let goal = v.sim.soil.on(mid + q * vec3(0.0, 0.0, 22.0));
                            if since == 30 {
                                put(v, v.sim.soil.on(mid + q * vec3(0.0, 0.0, 2.0)));
                                for i in 0..16 {
                                    let a = i as f32 * 2.4;
                                    let p = v.sim.soil.on(goal + vec3(a.cos(), 0.0, a.sin()) * 0.9 * (i as f32).sqrt());
                                    if i % 4 == 0 {
                                        v.sim.spawn_flayed(p, yaw + std::f32::consts::PI, Mode::Dummy);
                                    } else {
                                        v.sim.spawn_flea(p, yaw + std::f32::consts::PI, Mode::Dummy);
                                    }
                                }
                            }
                            if since >= 30 {
                                look(l, goal);
                            }
                            l.halo |= since == 45;
                            l.digit = if since == 60 { 5 } else { 0 };
                            l.fire = since == 85;
                        }
                    }
                }
                _ => {}
            }
        }
        "grano" => {
            if v.sim.players[0].drop && f < 300 {
                return;
            }
            v.sim.players[0].hp = 100.0;
            let (eye, dir) = stops(&v.sim, &zone)[1];
            let d = dir.with_y(0.0).normalize_or(Vec3::Z);
            if f <= 300 {
                let q = v.sim.soil.on(eye);
                let p = &mut v.sim.players[0];
                (p.pos, p.prev, p.drop, p.vel) = (q, q, false, Vec3::ZERO);
                (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
            }
            if f == 300 {
                for k in 0..18 {
                    let side = ((k as f32 * 0.618).fract() - 0.5) * 26.0;
                    let q = v.sim.soil.on(eye + d * (17.0 + (k % 5) as f32 * 4.0) + d.cross(Vec3::Y) * side);
                    if k % 9 == 4 {
                        v.sim.spawn_flayed(q, 0.0, Mode::Fight);
                    } else {
                        v.sim.spawn_flea(q, 0.0, Mode::Fight);
                    }
                }
                v.sim.rouse();
            }
            // il resto della scena è solo lama e grano
            if f == 490 {
                (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
            }
            let me = v.sim.players[0].pos;
            let foes = v.sim.fleas.iter().map(|f| f.pos).filter(|p| p.distance(me) < 4.0);
            let to = foes.min_by(|a, b| a.distance(me).total_cmp(&b.distance(me))).map_or(d, |p| p - me);
            let want = (-to.x).atan2(-to.z);
            let turn = std::f32::consts::PI;
            l.yaw = if f <= 300 { want } else { l.yaw + ((want - l.yaw + turn).rem_euclid(2.0 * turn) - turn) * 0.14 };
            l.pitch = -0.16;
            l.arm = Arm::Scraper;
            l.cmd = Input { fire: f > 400 && (f < 500 || f % 45 < 16), mv: vec2(0.0, if f > 500 { 0.7 } else { 0.0 }), yaw: l.yaw, pitch: l.pitch, ..default() };
        }
        // le classi dell'aureola: una folla addosso da tutte le parti, la carica, l'onda; poi una sparsa, e il Cappio
        "aureola" => {
            if v.sim.players[0].drop && f < 300 {
                return;
            }
            let all = stops(&v.sim, &zone);
            let (eye, dir) = all[std::env::var("POSTO").ok().and_then(|p| p.parse().ok()).unwrap_or(0) % all.len()];
            let d = dir.with_y(0.0).normalize_or(Vec3::Z);
            let home = (-d.x).atan2(-d.z);
            let (k, t) = (f.saturating_sub(300) / ROUND, f.saturating_sub(300) % ROUND);
            let list = turns();
            let take = list[(k as usize).min(list.len() - 1)];
            let class = if take == 3 { Arm::Snare } else { Arm::Surge };
            (v.sim.players[0].hp, v.sim.players[0].since_hurt) = (100.0, 9.0);
            v.sim.calm = 9.0;
            v.sim.players[0].kit.load[3] = class;
            if f <= 300 || t == 0 {
                let q = v.sim.soil.on(eye);
                let p = &mut v.sim.players[0];
                (p.pos, p.prev, p.drop, p.vel) = (q, q, false, Vec3::ZERO);
                p.kit.ring = default();
                (v.sim.pack, v.sim.fleas, v.sim.hoard) = (vec![], vec![], vec![]);
                v.sim.yard = default();
                (l.yaw, l.pitch) = (home, -0.10);
            }
            let me = v.sim.players[0].pos;
            if t == 2 {
                for n in 0..34 {
                    // davanti fitti, ai lati e dietro qualcuno
                    let u = (n as f32 * 0.618).fract() - 0.5;
                    let (a, r) = if take == 3 { (u * 1.0, 13.0 + (n % 7) as f32 * 1.3) } else if n % 5 == 4 { (u * 5.5, 13.0) } else { (u * 1.9, 12.0 + (n % 6) as f32 * 1.5) };
                    let q = v.sim.soil.on(me + Quat::from_rotation_y(a) * d * r);
                    if n % 2 == 0 {
                        v.sim.spawn_flayed(q, home + a + std::f32::consts::PI, Mode::Fight);
                    } else {
                        v.sim.spawn_flea(q, home + a + std::f32::consts::PI, Mode::Fight);
                    }
                }
                if take < 3 {
                    let q = v.sim.soil.on(me + Quat::from_rotation_y(-0.42) * d * 13.0);
                    v.sim.spawn_hoarder(q, home - 0.42 + std::f32::consts::PI, Mode::Fight);
                }
                v.sim.rouse();
            }
            // usata, in mano torna l'arma: nel gioco lo fa da sola
            let r = &v.sim.players[0].kit.ring;
            let done = !r.ready() && r.load.is_none() && r.since > if take == 3 { 0.95 } else { 1.15 };
            l.arm = if done || take < 3 && t < 50 { Arm::Boiler } else { class };
            let (hold, yaw, pitch) = if take == 3 {
                (t > 50 && t < 108, home + 0.10 * (t as f32 * 0.02).sin() - if t > 98 && t < 128 { 0.35 } else { 0.0 }, if t < 140 { -0.13 } else { -0.10 })
            } else {
                (false, home + 0.10 * (t as f32 * 0.013).sin(), -0.10)
            };
            l.yaw += (yaw - l.yaw) * 0.10;
            l.pitch += (pitch - l.pitch) * 0.10;
            l.cmd = Input { fire: hold, yaw: l.yaw, pitch: l.pitch, ..default() };
        }
        "rastrelliera" => {
            if v.sim.players[0].drop && f < 300 {
                return;
            }
            let all = stops(&v.sim, &zone);
            let (eye, dir) = all[std::env::var("POSTO").ok().and_then(|p| p.parse().ok()).unwrap_or(0) % all.len()];
            let d = dir.with_y(0.0).normalize_or(Vec3::Z);
            let home = (-d.x).atan2(-d.z);
            let (k, t) = (f.saturating_sub(300) / ARMED, f.saturating_sub(300) % ARMED);
            let list = armed();
            let mut gun = list[(k as usize).min(list.len() - 1)];
            // chi la malta ha bloccato si spacca con qualunque cosa
            if gun == Arm::Mixer && t > 225 {
                gun = Arm::Boiler;
            }
            (v.sim.players[0].hp, v.sim.players[0].since_hurt) = (100.0, 9.0);
            v.sim.calm = 9.0;
            l.arm = gun;
            v.sim.players[0].kit.load[gun.slot()] = gun;
            if f <= 300 || t == 0 {
                let q = v.sim.soil.on(eye);
                let p = &mut v.sim.players[0];
                (p.pos, p.prev, p.drop, p.vel) = (q, q, false, Vec3::ZERO);
                (v.sim.pack, v.sim.fleas, v.sim.hoard) = (vec![], vec![], vec![]);
                v.sim.yard = default();
                (l.yaw, l.pitch) = (home, -0.04);
            }
            let side = d.cross(Vec3::Y);
            let me = v.sim.players[0].pos;
            let close = matches!(gun, Arm::Jack | Arm::Founder | Arm::Seraph);
            // chi pesa arriva solo dove serve: davanti alla trave e sotto il Martello
            if t == 180 && gun == Arm::Jack {
                (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
                let q = v.sim.soil.on(me + d * 4.2);
                v.sim.spawn_hoarder(q, home + std::f32::consts::PI, Mode::Dummy);
            }
            let waves: &[u32] = if gun == Arm::Jack { &[2] } else { &[2, 160] };
            if waves.contains(&t) {
                for n in 0..if close { 12 } else { 18 } {
                    let x = ((n as f32 * 0.618).fract() - 0.5) * if close { 7.0 } else { 11.0 };
                    let q = v.sim.soil.on(me + d * (if close { 8.0 } else { 15.0 } + (n % 5) as f32 * 1.7) + side * x);
                    if n % 2 == 0 {
                        v.sim.spawn_flayed(q, home + std::f32::consts::PI, Mode::Fight);
                    } else {
                        v.sim.spawn_flea(q, home + std::f32::consts::PI, Mode::Fight);
                    }
                }
                v.sim.rouse();
            }
            let far = if close { 0.0 } else { 3.0 };
            let all = v.sim.fleas.iter().map(|f| f.pos + Vec3::Y * 0.3).chain(v.sim.pack.iter().map(|f| f.pos + Vec3::Y * 0.9)).chain(v.sim.hoard.iter().map(|h| h.pos + Vec3::Y * 1.2));
            let near = all.filter(|p| (*p - me).dot(d) > 0.3 + 0.72 * p.distance(me) && p.distance(me) < 34.0).min_by(|a, b| (a.distance(me) - far).abs().total_cmp(&(b.distance(me) - far).abs()));
            let to = near.map(|p| p - l.cam.translation);
            let gap = near.map_or(99.0, |p| p.distance(me));
            let (mut yaw, mut pitch) = (home, -0.04);
            if let Some(q) = to {
                (yaw, pitch) = ((-q.x).atan2(-q.z), (q.y / q.with_y(0.0).length().max(0.5)).atan().clamp(-0.5, 0.3));
            }
            let mut c = Input::default();
            let busy = t > 36 && near.is_some();
            let pulse = |every: u32, on: u32| busy && t % every < on;
            let mut quick = 0.12;
            match gun {
                Arm::Mixer => {
                    // spruzza la folla da una parte all'altra, poi spacca chi si è indurito
                    c.fire = t > 30 && t % 120 < 95;
                    let a = t as f32 * 0.055;
                    (yaw, pitch, quick) = (home + 0.38 * a.sin(), -0.10 + 0.05 * (a * 2.3).sin(), 0.25);
                }
                Arm::Seraph => {
                    c.fire = busy && gap < 9.5;
                    c.reload = t == 200;
                }
                Arm::Storm => c.fire = pulse(33, 3),
                Arm::Eclipse => c.fire = pulse(40, 3) && t > 44,
                Arm::Grasp => {
                    // prende, sbatte di qua e di là e per terra, poi scaglia
                    let b = t % 110;
                    c.fire = t > 36 && b < 84;
                    c.right = b == 80;
                    c.heavy = c.right;
                    if v.sim.players[0].kit.rack.hold.is_some() {
                        let a = b as f32 * 0.17;
                        (yaw, pitch, quick) = (home + 0.75 * a.sin(), -0.10 + 0.22 * (a * 1.6).cos(), 0.20);
                    }
                }
                Arm::Jack if t < 180 => {
                    // piantato a terra, in mezzo a loro
                    (pitch, quick) = (-0.95, 0.2);
                    c.fire = t > 40 && t < 168;
                }
                Arm::Boiler => c.fire = near.is_some(),
                Arm::Jack => {
                    c.mv = vec2(0.0, if gap > 2.3 { 1.0 } else { 0.0 });
                    c.fire = busy && gap < 3.0;
                }
                _ => {
                    let b = t % 150;
                    c.mv = vec2(0.0, if gap > 2.0 { 0.8 } else { 0.0 });
                    c.fire = busy && gap < 3.0 && b < 84 || b == 134;
                    c.heavy = b > 92 && b < 138;
                    c.right = c.heavy;
                }
            }
            l.yaw += crate::sim::wrap(yaw - l.yaw) * quick;
            l.pitch += (pitch - l.pitch) * quick;
            l.cmd = Input { yaw: l.yaw, pitch: l.pitch, ..c };
        }
        "regia" => {
            if v.sim.players[0].drop && f < 300 {
                return;
            }
            v.sim.players[0].hp = v.sim.players[0].hp.max(70.0);
            let all = stops(&v.sim, &zone);
            let (eye, dir) = all[nest() % all.len()];
            let d = dir.with_y(0.0).normalize_or(Vec3::Z);
            let home = (-d.x).atan2(-d.z);
            if f <= 300 {
                let q = v.sim.soil.on(eye);
                let p = &mut v.sim.players[0];
                (p.pos, p.prev, p.drop, p.vel) = (q, q, false, Vec3::ZERO);
                (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
                (l.yaw, l.pitch, l.arm) = (home, -0.04, Arm::Boiler);
            }
            let t = f.saturating_sub(300);
            let me = v.sim.players[0].pos;
            if t == 380 {
                for k in 0..14 {
                    let side = ((k as f32 * 0.618).fract() - 0.5) * 16.0;
                    let q = v.sim.soil.on(me + d * (15.0 + (k % 5) as f32 * 3.0) + d.cross(Vec3::Y) * side);
                    if k % 3 == 1 {
                        v.sim.spawn_flayed(q, 0.0, Mode::Fight);
                    } else {
                        v.sim.spawn_flea(q, 0.0, Mode::Fight);
                    }
                }
                v.sim.rouse();
            }
            if t == 650 {
                (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
            }
            // chi combatte guarda il più vicino
            let near = v.sim.fleas.iter().map(|f| f.pos + Vec3::Y * 0.3).chain(v.sim.pack.iter().map(|f| f.pos + Vec3::Y * 0.7));
            let to = near.min_by(|a, b| a.distance(me).total_cmp(&b.distance(me))).filter(|p| p.distance(me) < 40.0).map(|p| p - l.cam.translation);
            let (mut yaw, mut pitch) = (home, -0.04);
            let mut c = Input::default();
            match t {
                0..=39 | 191..=229 => {}
                40..=109 => c.mv = Vec2::Y,
                110..=190 => {
                    (c.mv, c.sprint) = (Vec2::Y, true);
                    yaw += (t as f32 - 110.0) / 80.0 * 0.35;
                }
                // fermo, ci si guarda attorno
                230..=309 => yaw += 0.35 + ((t as f32 - 230.0) / 79.0 * std::f32::consts::TAU).sin() * 0.95,
                310..=379 => (c.mv, yaw) = (Vec2::X, home + 0.35 * (1.0 - (t as f32 - 310.0) / 70.0)),
                380..=459 => {
                    c.fire = t > 392;
                    c.mv = vec2(-0.6, 0.0);
                }
                460..=524 => {
                    l.arm = Arm::Punch;
                    c.fire = t % 30 < 3 && t > 480;
                    c.mv = vec2(0.0, -0.8);
                }
                525..=649 => {
                    l.arm = Arm::Scraper;
                    c.fire = t > 545;
                }
                650..=739 => {
                    l.arm = Arm::Boiler;
                    (c.mv, c.sprint, c.jump, c.dash) = (Vec2::Y, true, t == 680, t == 712);
                }
                // e in alto, a guardare qualcosa di enorme
                _ => pitch = 0.42,
            }
            if (380..650).contains(&t) && let Some(q) = to {
                (yaw, pitch) = ((-q.x).atan2(-q.z), (q.y / q.with_y(0.0).length().max(0.5)).atan().clamp(-0.5, 0.3));
            }
            l.yaw += crate::sim::wrap(yaw - l.yaw) * 0.11;
            l.pitch += (pitch - l.pitch) * 0.10;
            l.cmd = Input { yaw: l.yaw, pitch: l.pitch, ..c };
        }
        "avamposti" => {
            let k = (f.saturating_sub(301) / 12) as usize;
            v.sim.players[0].hp = 100.0;
            let (at, turn, high) = match MIX.get(k) {
                Some((s, _)) => {
                    let same =
                        |y: &&(Vec2, f32, outpost::Spot)| std::mem::discriminant(&y.2) == std::mem::discriminant(s);
                    let Some(y) = zone.yards.iter().find(same) else { return };
                    (y.0, y.1, if *s == outpost::Spot::Mast { 4.2 } else { 1.4 })
                }
                None => (zone.land.lerp(zone.lift, 0.3 + 0.3 * (k - MIX.len()) as f32), 0.0, 1.0),
            };
            let c = on(v, at);
            if f % 12 == 1 && f > 300 {
                let p = &mut v.sim.players[0];
                let to = c + Quat::from_rotation_y(turn) * vec3(3.0, 0.0, 6.5);
                (p.pos, p.prev, p.drop, p.vel) = (v.sim.soil.on(to), v.sim.soil.on(to), false, Vec3::ZERO);
            }
            let off = Quat::from_rotation_y(turn) * vec3(6.5, 0.0, 11.5) * if high > 4.0 { 1.3 } else { 1.0 };
            let eye = v.sim.soil.on(c + off) + Vec3::Y * 2.6;
            l.fixed = Some((Transform::from_translation(eye).looking_at(c + Vec3::Y * high, Vec3::Y), 1.0));
        }
        "dorato" => {
            let Some(k) = v.sim.nests.iter().position(|n| n.gilded) else { return };
            let c = v.sim.nests[k].at;
            let (at, d) = v.sim.doorstep(k);
            let p = &mut v.sim.players[0];
            p.hp = 100.0;
            if f == 300 || f == 335 {
                // `d` guarda verso il nido o via: si parte sempre dalla parte fuori
                let away = (at - c).with_y(0.0).normalize_or(d);
                let to = at + away * if f == 300 { 140.0 } else { 10.0 };
                let to = v.sim.soil.on(to);
                let p = &mut v.sim.players[0];
                (p.pos, p.prev, p.drop, p.vel) = (to, to, false, Vec3::ZERO);
            }
            let me = v.sim.players[0].pos;
            let to = (c + Vec3::Y * if f < 335 { 16.0 } else { 3.0 }) - (me + Vec3::Y * 1.6);
            (l.yaw, l.pitch) = ((-to.x).atan2(-to.z), (to.y / to.with_y(0.0).length()).atan());
            if f == 430 {
                for t in 0..v.sim.nests[k].throats.len() {
                    let at = v.sim.nests[k].throats[t].center();
                    v.sim.quell(at);
                }
            }
            if f > 520 {
                v.sim.pack.clear();
                v.sim.fleas.clear();
            }
            l.cmd = Input { call: f == 560, digit: if f == 1130 { 2 } else { 0 }, ..default() };
            if f == 559 {
                v.sim.station.wait = 0.0;
            }
            if let Some(c) = v.sim.boxes.iter().rfind(|b| b.station).map(|b| b.at).filter(|_| f > 1000) {
                if f.is_multiple_of(50) {
                    let to = v.sim.soil.on(c + (me - c).with_y(0.0).normalize_or(Vec3::X) * 2.4);
                    (v.sim.players[0].pos, v.sim.players[0].prev) = (to, to);
                }
                let to = c + Vec3::Y * 1.2 - (v.sim.players[0].pos + Vec3::Y * 1.6);
                (l.yaw, l.pitch) = ((-to.x).atan2(-to.z), (to.y / to.with_y(0.0).length()).atan());
            }
        }
        "scorte" => {
            let b = &v.sim.boxes[0];
            let at = b.at;
            let p = &mut v.sim.players[0];
            p.hp = 60.0;
            if f == 260 {
                let to = at + vec3(1.5, 0.0, 1.1);
                (p.pos, p.prev, p.drop, p.vel) = (to, to, false, Vec3::ZERO);
                (p.kit.spare_tank, p.kit.spare_drum) = (20, 0);
            }
            v.sim.pack.clear();
            v.sim.fleas.clear();
            let show = |c: Vec3, o: Vec3| Some((Transform::from_translation(c + o).looking_at(c, Vec3::Y), 0.8));
            l.fixed = show(at + Vec3::Y * 0.35, vec3(-1.3, 1.1, 1.6));
            l.cmd = Input { hand: f == 285, call: f == 305, ..default() };
            if f == 304 {
                v.sim.station.wait = 0.0;
            }
            let last = v.sim.boxes.last().filter(|b| b.station).map(|b| b.at);
            if let Some(c) = v.sim.station.coming.map(|c| c.0).or(last) {
                let me = v.sim.players[0].pos;
                let d = (c - me).with_y(0.0).normalize_or(Vec3::X);
                l.fixed = show(c + Vec3::Y * 1.3, d * -4.0 + d.cross(Vec3::Y) * 1.6 + Vec3::Y * 0.9);
                if f == 610 {
                    let to = c - d * 1.7;
                    (v.sim.players[0].pos, v.sim.players[0].prev) = (to, to);
                }
                l.cmd.hand = f == 615;
            }
        }
        "turno" => {
            // una cosa alla volta: il nido più vicino ancora sporco, partendo dalla sua soglia
            if v.sim.players[0].drop {
                return;
            }
            let k = ((f / 900) as usize).min(zone.nests.len() - 1);
            if f % 900 == 300 {
                let (at, _) = v.sim.doorstep(k);
                (v.sim.players[0].pos, v.sim.players[0].prev) = (at, at);
            }
            let inp = crate::sim::bot::play(&mut v.sim, k, f, 1 + k as i32);
            (l.yaw, l.pitch, l.arm, l.cmd) = (inp.yaw, inp.pitch, inp.arm, inp);
            l.jump |= inp.jump;
        }
        // da soli in un prato, quando gli avvisi dell'arrivo se ne sono andati: l'HUD a riposo
        "calma" => {
            let to = v.sim.nests[0].at - v.sim.players[0].pos;
            (l.yaw, l.pitch) = ((-to.x).atan2(-to.z), -0.05);
            if f == 260 {
                let c = on(v, zone.lift + vec2(14.0, 0.0));
                let w = &mut v.sim.players[0];
                (w.pos, w.prev, w.drop, w.vel) = (c, c, false, Vec3::ZERO);
            }
        }
        "interfaccia" => {
            let to = v.sim.nests[0].at - v.sim.players[0].pos;
            l.yaw = (-to.x).atan2(-to.z);
            l.pitch = if v.sim.players[0].drop { -0.75 } else { -0.05 };
            let put = |v: &mut View, p: Vec3| {
                let w = &mut v.sim.players[0];
                (w.pos, w.prev, w.drop, w.vel) = (p, p, false, Vec3::ZERO);
            };
            match f {
                260 => {
                    let c = on(v, zone.lift);
                    put(v, c + vec3(3.4, 0.0, 0.0));
                }
                270 => l.hand = true,
                330 => {
                    let (at, _) = v.sim.doorstep(0);
                    put(v, at);
                }
                385 => {
                    let p = v.sim.players[0].pos;
                    for k in 0..4 {
                        let a = k as f32 * 1.6;
                        v.sim.spawn_flayed(p + vec3(a.sin(), 0.0, a.cos()) * 3.0, a, Mode::Fight);
                    }
                }
                425 => l.map = true,
                442 => l.map = false,
                443..=479 => {
                    let w = &mut v.sim.players[0];
                    (w.hp, w.kit.tank) = (17.0, 6);
                }
                480 => l.cmd.halo = true,
                481..=514 => {
                    // con la corteccia addosso e un quinto miracolo in prestito
                    let w = &mut v.sim.players[0];
                    (w.hp, w.bark, w.halo.loan) = (60.0, 25.0, true);
                }
                515 => {
                    v.sim.players[0].hp = 100.0;
                    (v.sim.players[0].bark, v.sim.players[0].halo.loan) = (0.0, false);
                    // fuori dal lancio, a fiato mezzo speso: come si vede mentre si combatte
                    (v.sim.players[0].kit.breath, v.sim.players[0].kit.tank) = (0.5, 130);
                    l.cmd.halo = true;
                }
                518..=530 => l.cmd.fire = true,
                540 => v.sim.players[0].hp = 0.0,
                _ => {}
            }
        }
        _ => {
            use crate::sim::shift::{End, Phase};
            let c = on(v, zone.lift);
            let w = &mut v.sim.players[0];
            w.hp = 100.0;
            if f == 260 {
                (w.pos, w.prev, w.drop, w.vel) = (c + Vec3::X * 3.4, c + Vec3::X * 3.4, false, Vec3::ZERO);
            }
            let to = c - w.pos;
            (l.yaw, l.pitch) = ((-to.x).atan2(-to.z), 0.05);
            let s = v.sim.shift.as_mut().unwrap();
            if name == "rapporto" && f == 270 {
                s.phase = Phase::Done(End::Left);
            }
            if f == 275 {
                l.hand = true;
            }
            if let Phase::Called(t) = &mut s.phase
                && f > 340
            {
                *t = t.min(3.2);
            }
            // in salita col montacarichi appena è a terra
            if matches!(s.phase, Phase::Here(_)) {
                l.cmd.mv = vec2(0.0, if to.length() > 0.5 { 1.0 } else { 0.0 });
            }
        }
    }
}

/// Due turni di fila e il campo prova, usando i tasti e i menu veri e la costruzione in sottofondo vera.
#[allow(clippy::too_many_arguments)]
fn rounds(
    s: Res<Script>,
    mut v: ResMut<View>,
    mut l: ResMut<Look>,
    mut flow: ResMut<Flow>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut exit: MessageWriter<AppExit>,
    mut was: Local<Option<(Stage, Sheet)>>,
    mut count: Local<u32>,
    mut since: Local<u32>,
    clock: Res<Time<Real>>,
) {
    use crate::sim::depot;
    use crate::sim::shift::{End, Phase};
    if s.name != "giri" {
        return;
    }
    flow.block = false;
    l.cmd = Input::default();
    keys.release_all();
    let now = (flow.stage, flow.sheet);
    if *was != Some(now) {
        *count += (now == (Stage::Depot, Sheet::None)) as u32;
        println!("{:.1} s: {now:?}, zona {}", clock.elapsed_secs(), flow.zone.seed);
        (*was, *since) = (Some(now), s.frame);
    }
    let put = |v: &mut View, p: Vec3| (v.sim.players[0].pos, v.sim.players[0].prev) = (p, p);
    // un tasto ogni tanto, come farebbe una persona
    let beat = s.frame % 12;
    match now {
        (Stage::Menu, _) if beat == 0 => keys.press(KeyCode::Enter),
        // la prima volta ci si butta subito, la seconda con la zona già in costruzione
        (Stage::Depot, _) if *count <= 2 && flow.t > *count as f32 * 2.0 => put(&mut v, depot::HATCH),
        (Stage::Depot, _) if *count == 3 && flow.t > 0.5 => {
            put(&mut v, depot::stop(depot::Stop::Range) - Vec3::X * 1.5);
            l.hand = flow.t > 0.7;
        }
        (Stage::Shift, Sheet::None) if flow.t > 4.0 && *count == 1 => keys.press(KeyCode::Escape),
        (Stage::Shift, Sheet::Pause) => match s.frame - *since {
            12 | 24 | 36 => keys.press(KeyCode::ArrowDown),
            48 => keys.press(KeyCode::Enter),
            _ => {}
        },
        (Stage::Shift, Sheet::Sure(_)) => match s.frame - *since {
            12 => keys.press(KeyCode::ArrowRight),
            24 => keys.press(KeyCode::Enter),
            _ => {}
        },
        (Stage::Shift, Sheet::None) if flow.t > 4.0 => v.sim.shift.as_mut().unwrap().phase = Phase::Done(End::Lost),
        (Stage::Over, _) if beat == 0 => keys.press(KeyCode::Enter),
        (Stage::Range, _) if flow.t > 3.0 => _ = exit.write(AppExit::Success),
        _ => {}
    }
}

fn drive(mut opts: ResMut<super::opts::Opts>, mut s: ResMut<Script>, mut v: ResMut<View>, mut l: ResMut<Look>, mut flow: ResMut<Flow>) {
    s.frame += 1;
    let f = s.frame;
    if s.name == "giri" {
        return;
    }
    if GAME.contains(&s.name.as_str()) {
        play(&s.name, f, &mut v, &mut l, &mut flow);
        return;
    }
    let (mut target, mut fire, mut arm, mut aim) = (vec3(0.0, 0.8, -4.0), false, Arm::Burst, false);
    let (mut heavy, mut dash, mut reload, mut halo) = (false, false, false, false);
    let (mut mv, mut sprint, mut jump, mut turns) = (Vec2::ZERO, false, false, 0);
    match s.name.as_str() {
        // il lancio dall'inizio alla fine: una Colonna, tre Muri senza uscire, il Varco, la Caduta
        "miracolare" => {
            static START: std::sync::OnceLock<(Vec3, f32)> = std::sync::OnceLock::new();
            let (at, yaw) = *START.get_or_init(|| (v.sim.players[0].pos, v.sim.players[0].yaw));
            let turn = Quat::from_rotation_y(yaw);
            let on = |v: &View, x: f32, z: f32| v.sim.soil.on(at + turn * vec3(x, 0.0, -z));
            let p = &mut v.sim.players[0];
            (p.hp, p.halo.grace, p.halo.wait) = (100.0, 100.0, [0.0; 4]);
            if f == 2 {
                opts.deck = Deck([Wonder::Pillar, Wonder::Wall, Wonder::Swap, Wonder::Dive]);
                let all = [(-3.0, 13.0), (0.6, 14.0), (4.2, 12.4), (1.6, 17.0), (-1.4, 18.0), (12.0, 23.0), (14.0, 25.0), (11.0, 26.0)];
                for (k, (x, z)) in all.into_iter().enumerate() {
                    let p = on(&v, x, z);
                    v.sim.spawn_flayed(p, yaw + std::f32::consts::PI, Mode::Dummy);
                    let p = on(&v, x + 1.3, z - 0.9 + 0.2 * k as f32);
                    v.sim.spawn_flea(p, yaw + std::f32::consts::PI, Mode::Dummy);
                }
            }
            // lo sguardo passa da un punto all'altro con calma
            let stops = [
                (0, 6.0, 9.0), (50, 6.0, 9.0), (110, 1.0, 14.0), (190, 1.0, 14.0), (250, -7.0, 7.0), (300, -4.4, 8.0),
                (350, -1.6, 8.6), (400, 1.4, 8.6), (440, 4.0, 13.0), (520, -7.0, 17.0), (600, 6.0, 11.0), (645, 6.0, 11.0),
                (690, 14.0, 34.0), (760, 14.0, 34.0), (860, 9.0, 28.0), (930, 12.6, 24.4), (978, 12.6, 24.4), (1030, 13.0, 60.0),
            ];
            let k = stops.iter().rposition(|s| s.0 <= f).unwrap_or(0);
            let (a, b) = (stops[k], stops[(k + 1).min(stops.len() - 1)]);
            let u = ((f - a.0) as f32 / (b.0 - a.0).max(1) as f32).min(1.0);
            let u = u * u * (3.0 - 2.0 * u);
            target = on(&v, a.1 + (b.1 - a.1) * u, a.2 + (b.2 - a.2) * u);
            arm = Arm::Boiler;
            halo = matches!(f, 40 | 230 | 425 | 450 | 700);
            fire = matches!(f, 135 | 310 | 360 | 410 | 640 | 745 | 960);
            turns = matches!(f, 245 | 485 | 715) as i8;
        }
        // i resti si illuminano sotto il mirino, si alza il soldato e gli arriva addosso l'orda
        "lazzaro" | "lazzarolato" => {
            static START: std::sync::OnceLock<(Vec3, f32)> = std::sync::OnceLock::new();
            let (at, yaw) = *START.get_or_init(|| (v.sim.players[0].pos, v.sim.players[0].yaw));
            let (back, beside) = (yaw + std::f32::consts::PI, s.name.ends_with("lato"));
            let turn = Quat::from_rotation_y(yaw);
            let on = |v: &View, x: f32, z: f32| v.sim.soil.on(at + turn * vec3(x, 0.0, -z));
            let p = &mut v.sim.players[0];
            (p.hp, p.halo.grace) = (100.0, 100.0);
            // con --nido si decide quanti morti: da uno a tanti
            let dead = [9, 1, 4][nest().min(2)];
            if f == 2 {
                opts.deck = Deck([Wonder::Lazarus, Wonder::Wall, Wonder::Swap, Wonder::Dive]);
                for k in 0..dead {
                    let (a, b) = ((k as f32 * 0.618).fract() - 0.5, (k as f32 * 0.381).fract());
                    let p = on(&v, a * 9.0, 8.0 + b * 6.0);
                    v.sim.spawn_flayed(p, back, Mode::Dummy);
                    let p = on(&v, b * 9.0 - 4.5, 7.5 - a * 5.0);
                    v.sim.spawn_flea(p, back, Mode::Dummy);
                }
            }
            if f == 8 {
                let mid = on(&v, 0.0, 9.0);
                v.sim.cull(mid, 14.0);
            }
            if f == 210 {
                for k in 0..110 {
                    let (a, b) = ((k as f32 * 0.618).fract() - 0.5, (k as f32 * 0.381).fract());
                    let p = on(&v, a * 34.0, 26.0 + b * 22.0);
                    if k % 5 == 0 {
                        v.sim.spawn_flayed(p, back, Mode::Fight);
                    } else {
                        v.sim.spawn_flea(p, back, Mode::Fight);
                    }
                }
                v.sim.rouse();
            }
            let stops = [(0, 0.0, 14.0), (60, -5.5, 9.0), (90, 5.5, 7.5), (120, 5.0, 11.5), (150, -5.0, 11.5), (175, 0.0, 14.0), (230, 0.0, 20.0)];
            let k = stops.iter().rposition(|s| s.0 <= f).unwrap_or(0);
            let (a, b) = (stops[k], stops[(k + 1).min(stops.len() - 1)]);
            let u = ((f - a.0) as f32 / (b.0 - a.0).max(1) as f32).min(1.0);
            target = on(&v, a.1 + (b.1 - a.1) * u, a.2 + (b.2 - a.2) * u);
            arm = Arm::Boiler;
            (halo, fire) = (f == 40, f == 170);
            if let Some(s) = v.sim.soldiers.first() {
                if f > 230 {
                    target = s.center();
                }
                if beside {
                    let mid = s.pos + turn * vec3(-1.5 * s.h, 0.75 * s.h, -1.5 * s.h);
                    l.fixed = Some((Transform::from_translation(mid).looking_at(s.center(), Vec3::Y), 1.0));
                }
            }
        }
        "mano" | "manolato" | "stella" | "stellalato" | "organo" | "organolato" | "carro" | "carrolato" => {
            static START: std::sync::OnceLock<(Vec3, f32)> = std::sync::OnceLock::new();
            let (at, yaw) = *START.get_or_init(|| (v.sim.players[0].pos, v.sim.players[0].yaw));
            let beside = s.name.ends_with("lato");
            let star = s.name.starts_with("stella");
            let organ = s.name.starts_with("organo");
            let turn = Quat::from_rotation_y(yaw);
            let on = |v: &View, x: f32, z: f32| v.sim.soil.on(at + turn * vec3(x, 0.0, -z));
            v.sim.players[0].hp = 100.0;
            // l'orda corre incontro a chi chiama
            if f == 2 {
                // nel prato non c'è niente da sfondare: due muri per il carro, una baracca sotto la stella
                use crate::sim::prop;
                let wall = |k| prop::brick_wall(6.0, 3.2, &[(1.6, 2.8, -1.0, 2.2)], k);
                if s.name == "carro" {
                    for (k, (x, z)) in [(0.0, 15.0), (0.6, 27.0)].into_iter().enumerate() {
                        let p = on(&v, x, z);
                        v.sim.add(p, yaw, wall(k as u32 + 3));
                    }
                }
                if s.name == "stella" {
                    for (x, z, g) in [(-4.0, 25.0, prop::shed()), (5.0, 28.0, wall(5))] {
                        let p = on(&v, x, z);
                        v.sim.add(p, yaw + 0.4, g);
                    }
                }
                for k in 0..200 {
                    let (a, b) = ((k as f32 * 0.618).fract() - 0.5, (k as f32 * 0.381).fract());
                    let p = on(&v, a * 56.0, 24.0 + b * 40.0);
                    if k % 5 == 0 {
                        v.sim.spawn_flayed(p, yaw + std::f32::consts::PI, Mode::Fight);
                    } else {
                        v.sim.spawn_flea(p, yaw + std::f32::consts::PI, Mode::Fight);
                    }
                }
                v.sim.rouse();
            }
            // l'Organo aspetta che siano vicini: i razzi si devono vedere arrivare
            if f == if s.name == "organo" { 170 } else { 40 } {
                let to = on(&v, 0.0, if beside { 21.0 } else { 23.0 });
                let far = on(&v, 0.0, 40.0);
                match s.name.as_str() {
                    "stella" | "stellalato" => v.sim.call_star(0, to),
                    "organo" | "organolato" => v.sim.call_organ(0),
                    "carro" | "carrolato" => v.sim.call_chariot(0, far),
                    _ => v.sim.call_hand(0, to),
                };
            }
            let ahead = if s.name == "carro" { 110.0 } else { 38.0 };
            target = if organ { on(&v, 0.0, 20.0) } else { on(&v, 0.0, ahead) + Vec3::Y * 1.5 };
            arm = Arm::Boiler;
            // con l'Organo sulle spalle si continua a sparare
            fire = (60..if star { 320 } else { 150 }).contains(&f) || organ && f > 185;
            if beside {
                let far = if star { 1.7 } else { 1.0 };
                let at = Transform::from_translation(on(&v, -20.0 * far, 25.0) + Vec3::Y * 7.0 * far)
                    .looking_at(on(&v, 0.0, 21.0) + Vec3::Y * if f < 215 { 4.0 } else { 1.5 }, Vec3::Y);
                l.fixed = Some((at, 1.2));
            } else if std::env::args().any(|x| x == "--passo") {
                // dall'alto, alle spalle di chi chiama: si vede tutto il terreno attorno all'impronta
                let at = Transform::from_translation(on(&v, 0.0, 3.0) + Vec3::Y * 13.0).looking_at(on(&v, 0.0, 22.0), Vec3::Y);
                l.fixed = Some((at, 1.2));
            }
        }
        "mostra" => {
            let (all, g) = (shown(), (f - 1) % show());
            let k = all[(((f - 1) / show()) as usize).min(all.len() - 1)];
            arm = Arm::Boiler;
            use crate::sim::deck::Wonder;
            let w = CARDS[k].wonder;
            if g == 0 {
                v.enter(stage(k));
            }
            opts.deck.put(0, w);
            v.sim.players[0].halo.deck = opts.deck;
            if gilt() {
                v.sim.players[0].halo.gifts = crate::sim::plus::Gifts::all();
            }
            v.sim.players[0].hp = 100.0;
            // `--mira`: col Muro si sta un pezzo a scegliere dove
            let slow = w == Wonder::Wall && std::env::args().any(|a| a == "--mira");
            let near = if matches!(w, Wonder::Shield | Wonder::Blood | Wonder::Rush) { 5.5 } else { 0.0 };
            target = vec3(-6.0, if w == Wonder::Spill || w == Wonder::Dive { 0.1 } else { 0.8 }, near - 2.0);
            if w == Wonder::Wall {
                target = vec3(-6.0 + 5.0 * ((g / 12) as f32 - 2.0).clamp(0.0, 1.0), 0.1, 2.0);
                if slow {
                    // si gira a cercare il posto, passa sulle rovine, torna, piazza; poi il secondo dove c'è già il primo e di fianco
                    let way = [(0, -6.0, 2.0), (50, -6.0, 2.0), (90, -12.0, 3.0), (145, 3.4, -0.6), (185, 3.4, -0.6), (225, -7.0, 2.0), (290, -7.0, 2.0), (340, -1.5, 2.6), (999, -1.5, 2.6)];
                    let n = way.iter().rposition(|w| w.0 <= g).unwrap_or(0).min(way.len() - 2);
                    let (a, b) = (way[n], way[n + 1]);
                    let k = super::motion::span(g as f32, a.0 as f32, b.0 as f32);
                    target = vec3(a.1 + (b.1 - a.1) * k, 0.1, a.2 + (b.2 - a.2) * k);
                }
            }
            if std::env::args().any(|a| a == "--fianco") {
                l.fixed = Some((Transform::from_xyz(-16.0, 3.4, 8.5).looking_at(vec3(-6.0, 1.6, 1.5), Vec3::Y), 1.05));
            }
            if std::env::args().any(|a| a == "--muso") {
                // tre passi dal primo, all'altezza dei suoi occhi
                l.fixed = Some((Transform::from_xyz(-8.4, 1.55, 0.9).looking_at(vec3(-6.1, 0.55, -2.1), Vec3::Y), 0.80));
            }
            if std::env::args().any(|a| a == "--addosso") {
                // un passo dai nemici, per vedere ciò che hanno addosso
                let z = if matches!(w, Wonder::Shield | Wonder::Blood | Wonder::Rush) { 5.5 } else { 0.0 };
                l.fixed = Some((Transform::from_xyz(-10.6, 2.5, 4.2 + z).looking_at(vec3(-6.0, 0.9, -2.0 + z), Vec3::Y), 0.95));
            }
            if g >= CLICK && matches!(w, Wonder::Swap | Wonder::Rush) {
                // chi si è spostato continua a guardare avanti
                target = vec3(-6.0, 1.0, -60.0);
            }
            let me = v.sim.players[0].pos;
            if g > CLICK + 81 && w == Wonder::Dive {
                // come fa il gioco: cadendo lo sguardo si rialza
                let k = ((g - CLICK - 81) as f32 / 14.0 - 0.8).clamp(0.0, 1.0);
                target = me + Vec3::Y * 1.62 + Quat::from_rotation_x(-1.05 + 0.75 * k) * Vec3::NEG_Z * 12.0;
            }
            if std::env::args().any(|a| a == "--seguo") {
                // tre passi di lato, sempre alla sua altezza
                let at = me + vec3(4.6, 1.5, -2.6);
                l.fixed = Some((Transform::from_translation(at).looking_at(me + Vec3::Y * 1.1, Vec3::Y), 0.85));
            }
            if gilt() && g > CLICK && matches!(w, Wonder::Ray | Wonder::Chariot) {
                // chi li guida gira lo sguardo
                let t = (g - CLICK) as f32 / 60.0;
                target = me + Quat::from_rotation_y(0.55 * (t * 1.1).sin()) * vec3(0.0, 0.4, -12.0);
            }
            if let Some(at) = v.sim.miracles.casts.iter().find(|c| gilt() && c.burning().is_some_and(|b| b.0 > 0.0)).and_then(|c| match c.acts.first()?.form {
                crate::sim::miracle::Form::Pillar { at, .. } => Some(at),
                _ => None,
            }) {
                // il tornado va dove vuole: lo si segue
                target = at + Vec3::Y * 3.0;
            }
            static LAST: std::sync::Mutex<Option<(u32, Vec3)>> = std::sync::Mutex::new(None);
            if let Some(b) = v.sim.balls.first() {
                // la Valanga la si segue con lo sguardo, e si resta lì a vedere lo scoppio
                target = b.at.lerp(me.with_y(b.at.y), 0.1);
                *LAST.lock().unwrap() = Some((g, target));
            } else if let Some((_, at)) = LAST.lock().unwrap().filter(|l| l.0 < g) {
                target = at;
            }
            halo = g == 6;
            fire = if gilt() && w == Wonder::Rush && g > CLICK { (g - CLICK) % 40 == 0 } else if gilt() && w == Wonder::Dive && g > CLICK { (g - CLICK) % 130 == 80 } else if slow { g == 250 || g == 370 } else { g == CLICK - 1 } || w == Wonder::Wall && !slow && g == CLICK + 40 || w == Wonder::Dive && g == CLICK + 80;
        }
        "miracoli" => {
            opts.deck.put(0, casts().wonder);
            target = vec3(-6.0, 0.8, -2.0);
            // in un filmato si stacca più da vicino appena il miracolo è partito
            if film().is_some() && f > 62 {
                l.fixed = Some((Transform::from_xyz(-9.6, 1.9, 4.4).looking_at(vec3(-5.9, 1.3, -2.2), Vec3::Y), 0.95));
            }
            // Q al fotogramma 20, il clic poco dopo
            (halo, fire) = (f == 20, f == 54);
        }
        "pezzi" => {
            if f == 1 {
                (v.sim.players[0].pos, v.sim.players[0].prev) = (vec3(-3.4, 0.0, 6.6), vec3(-3.4, 0.0, 6.6));
            }
            target = vec3(-8.0, 0.6, 6.6);
        }
        "partita" => {
            // due nidi di fila, ripartendo da capo in mezzo come col tasto 8
            let k = (nest() + (f / 900) as usize) % crate::sim::NESTS.len();
            if f % 900 == 1 {
                v.enter(Sim::range(Mode::Fight, 1));
                let (at, _) = v.sim.doorstep(k);
                (v.sim.players[0].pos, v.sim.players[0].prev) = (at, at);
            }
            if f % 900 == 400 {
                let p = v.sim.players[0].pos;
                v.sim.spawn_hoarder(p + Vec3::X * 6.0, 0.0, Mode::Fight);
                v.sim.spawn_swarm(8, Mode::Fight);
            }
            let inp = crate::sim::bot::play(&mut v.sim, k, f, 1 + k as i32);
            (l.yaw, l.pitch, l.arm, l.cmd) = (inp.yaw, inp.pitch, inp.arm, inp);
            l.jump |= inp.jump;
            return;
        }
        "nido" => {
            let n = v.sim.nests[1].at;
            let c = n + place(&v.sim, 1, 1);
            let eye = v.sim.soil.on(c + (c - n).normalize() * 6.0) + Vec3::Y * 2.6;
            l.fixed = Some((Transform::from_translation(eye).looking_at(n + Vec3::Y * 1.6, Vec3::Y), 1.05));
            v.sim.players[0].hp = 100.0;
            if f > 40 && f.is_multiple_of(16) {
                let k = (f / 16 - 3) as usize;
                if let Some(at) = v.sim.nests[1].throats.get(k).map(|l| l.center()) {
                    v.sim.quell(at);
                }
            }
            if f == 215 {
                let mut out = Out::default();
                v.sim.wash(n, 60.0, &mut out);
                v.sim.ev.append(&mut out.ev);
            }
        }
        "nidi" => {
            let spots = spots();
            let (n, spot, a) = spots[(f.saturating_sub(15) / 6).min(spots.len() as u32 - 1) as usize];
            let sim = &v.sim;
            let c = sim.nests[n].at;
            let (eye, to, fov) = match spot {
                Spot::Above => (c + vec3(24.0, 21.0, 24.0), c, 1.15),
                Spot::Door => {
                    let (p, d) = sim.doorstep(n);
                    (p + d * 3.0 + Vec3::Y * 2.4, p - d * 9.0 - Vec3::Y * 1.0, 1.05)
                }
                Spot::Room(k) => {
                    let room = sim.nests[n].plan.rooms[k];
                    let at = c + place(sim, n, k);
                    // da un punto in cui non si ha un osso davanti al naso
                    let clear = |a: &f32| {
                        let u = Quat::from_rotation_y(-a.to_radians()) * Vec3::X;
                        [0.85, 0.72, 0.5, 0.3].into_iter().all(|k| {
                            let p = sim.soil.on(at + u * room.r * k);
                            !sim.props.iter().any(|q| q.probe(p, 1.0, 0.9, 2.6).is_some())
                        })
                    };
                    let a = (0..36).map(|j| a + 10.0 * j as f32).find(clear).unwrap_or(a);
                    let u = Quat::from_rotation_y(-a.to_radians()) * Vec3::X;
                    let on = |p: Vec3| sim.soil.on(p) + Vec3::Y * 1.7;
                    (on(at + u * room.r * 0.72), on(at - u * room.r * 0.6), 1.1)
                }
            };
            // l'angelo sta alle spalle di chi guarda
            let p = sim.soil.on(eye - (to - eye).with_y(0.0).normalize_or(Vec3::X) * 2.2);
            v.sim.players[0].pos = if matches!(spot, Spot::Above) { c } else { p };
            v.sim.players[0].prev = v.sim.players[0].pos;
            v.sim.players[0].hp = 100.0;
            l.fixed = Some((Transform::from_translation(eye).looking_at(to, Vec3::Y), fov));
        }
        "volo" => {
            v.sim.players[0].hp = 100.0;
            // la camera vola lungo le gallerie e attraversa le stanze; chi gioca resta sulla soglia
            static TRACK: std::sync::OnceLock<Vec<Vec3>> = std::sync::OnceLock::new();
            let sim = &v.sim;
            let track = TRACK.get_or_init(|| track(sim, nest()));
            let u = (f.saturating_sub(40) as f32 * 0.56).min(track.len() as f32 - 20.0);
            let at = |u: f32| track[u as usize].lerp(track[u as usize + 1], u.fract());
            l.fixed =
                Some((Transform::from_translation(at(u)).looking_at(at(u + 12.0) - Vec3::Y * 0.5, Vec3::Y), 1.15));
        }
        "tremolio" => {
            // un quarto di pixel a fotogramma quando gira, un centimetro quando si sposta
            let turn = f.clamp(38, 70) as f32 * 0.0006;
            let side = f.saturating_sub(78) as f32 * 0.01;
            let at = Transform::from_xyz(-3.6 + side, 2.2, 13.0).with_rotation(Quat::from_euler(EulerRot::YXZ, -0.12 - turn, -0.10 - turn * 0.3, 0.0));
            l.fixed = Some((at, 1.25));
        }
        "cielo" => {
            let a = (f.saturating_sub(9) / 6) as f32 * std::f32::consts::TAU / 6.0;
            let to = vec3(a.cos(), 0.40, a.sin());
            l.fixed = Some((Transform::from_xyz(0.0, 3.0, 0.0).looking_to(to, Vec3::Y), 1.2));
        }
        "gole" => {
            v.sim.players[0].hp = 100.0;
            v.sim.players[0].pos = vec3(0.0, 0.0, 12.0);
            // chi nasce sparisce: qui si guardano le gole
            if f > 235 || v.sim.pack.iter().any(|p| p.pos.z > 8.0) {
                (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
            }
            l.fixed = Some((Transform::from_xyz(-0.6, 3.4, 11.5).looking_at(vec3(-0.6, 1.5, 0.0), Vec3::Y), 1.05));
            if f > 235 {
                l.fixed = Some((Transform::from_xyz(1.6, 2.7, 6.4).looking_at(vec3(-1.6, 1.8, 0.3), Vec3::Y), 0.95));
            }
            let all = &v.sim.nests[v.sim.nests.len() - 3..];
            let from = v.sim.players[0].pos;
            arm = Arm::Punch;
            fire = f > 300;
            let near = |a: &Vec3| a.distance(from);
            let to = all[1].throats[0].targets().min_by(|a, b| near(a).total_cmp(&near(b)));
            target = to.unwrap_or(all[1].throats[0].center());
        }
        "gioco" => {
            arm = Arm::Boiler;
            fire = f > 60;
            let p = v.sim.players[0].pos;
            let near = v.sim.pack.iter().map(|f| f.center()).min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)));
            let throats = v.sim.nests[nest()].throats.iter().filter(|l| l.alive).map(|l| l.center());
            let throat = throats.min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)));
            target = near.filter(|q| q.distance(p) < 7.0).or(throat).unwrap_or(p + Vec3::Z);
            if (155..=212).contains(&f) {
                arm = Arm::Punch;
            } else if f > 212 {
                (arm, aim) = (Arm::Boiler, f > 250);
            }
        }
        "armi" => {
            arm = Arm::KIT[((f.max(1) - 1) / 10 % 3) as usize];
            // prima di fianco, poi dalle spalle; ogni arma due volte
            let c = v.sim.players[0].pos + Vec3::Y * 1.25;
            let o = if f <= 40 { vec3(-1.9, 0.35, -1.7) } else { vec3(1.5, 0.5, 1.6) };
            l.fixed = Some((Transform::from_translation(c + o).looking_at(c + Vec3::Z * -0.6, Vec3::Y), 0.80));
        }
        "spinta" => {
            arm = Arm::Scraper;
            // una spalata, poi uno schianto
            heavy = (190..228).contains(&f) || (330..334).contains(&f);
            // la direzione è quella scelta all'inizio: si legge una volta sola
            static WAY: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
            let turn = Quat::from_rotation_y(*WAY.get_or_init(|| v.sim.players[0].yaw));
            let at = v.sim.players[0].pos;
            target = at + turn * vec3(0.0, 1.2, -60.0);
            // di spalle, poi dall'alto
            let (eye, to) = match f {
                260..=300 => (vec3(0.0, 13.0, 9.0), vec3(0.0, 0.0, 2.0)),
                301..=420 => (vec3(3.6, 1.7, 0.6), vec3(0.0, 0.9, -1.4)),
                _ => (vec3(1.9, 3.1, 4.6), vec3(0.0, 0.5, -3.0)),
            };
            l.fixed = Some((Transform::from_translation(at + turn * eye).looking_at(at + turn * to, Vec3::Y), 1.0));
        }
        "raschia" => {
            arm = Arm::Scraper;
            let c = v.sim.players[0].pos + Vec3::Y;
            l.fixed = Some((
                Transform::from_translation(c + vec3(2.6, 1.1, 1.6)).looking_at(c - Vec3::Z * 0.8, Vec3::Y),
                0.95,
            ));
            target = vec3(0.1, 0.7, 2.6);
            fire = (22..180).contains(&f);
            heavy = false;
            dash = false;
        }
        "reazioni" => {
            use crate::sim::{arms, hoarder};
            let mut out = Out::default();
            let c = vec3(0.0, 0.7, 3.9);
            let view = |c: Vec3, o: Vec3| Some((Transform::from_translation(c + o).looking_at(c, Vec3::Y), 0.75));
            l.fixed = view(c, vec3(-2.6, 0.9, 1.9));
            target = c;
            arm = Arm::Scraper;
            if f == 31 {
                let s = &mut v.sim;
                let at = s.pack[0].center() + vec3(0.18, 0.05, 0.35);
                let d = vec3(-0.25, -0.1, -1.0).normalize();
                s.pack[0].damage(Bit::Body, at, d, &arms::steam(0.6), &mut s.rng, &mut out);
            }
            if f > 60 {
                l.fixed = view(c + Vec3::Y * 0.2, vec3(1.0, 2.6, 4.6));
            }
            fire = (86..88).contains(&f);
            if f > 120 {
                let c = vec3(9.0, 1.1, 3.0);
                l.fixed = view(c, vec3(2.7, 0.5, 3.3));
                if f == 161 {
                    let s = &mut v.sim;
                    let at = c + vec3(0.25, 0.0, 0.55);
                    let hit = hoarder::Hit::Flesh(hoarder::Bit::Chest);
                    s.hoard[0].damage(hit, at, vec3(-0.5, 0.0, -1.0).normalize(), &arms::PUNCH, &mut s.rng, &mut out);
                }
            }
            v.sim.ev.append(&mut out.ev);
        }
        "caldaia" => {
            arm = Arm::Boiler;
            fire = (30..205).contains(&f);
            target = vec3(-1.6 + ((f / 40) % 3) as f32 * 1.8, 0.8, -1.5);
            reload = f == 208;
            if f > 255 {
                (arm, fire) = (Arm::Punch, f == 262);
            }
        }
        "vista" => {
            aim = f > 38;
            arm = if aim { Arm::Punch } else { Arm::Boiler };
        }
        "quadro" => {
            // le stesse quattro inquadrature per ogni stile
            let look =
                |from: Vec3, to: Vec3, fov: f32| Some((Transform::from_translation(from).looking_at(to, Vec3::Y), fov));
            l.fixed = match f {
                ..=44 => look(vec3(-2.2, 1.75, 9.5), vec3(-1.6, 2.6, -8.0), 1.0),
                45..=50 => look(vec3(-3.4, 0.75, 6.6), vec3(-1.2, 1.1, 1.5), 0.85),
                51..=56 => look(vec3(-13.0, 2.0, -3.0), vec3(-3.0, 1.8, -9.0), 1.0),
                _ => look(vec3(7.0, 1.2, 9.0), vec3(1.0, 1.4, 1.0), 0.9),
            };
        }
        // da filmare: Caldaia e Punzone sulle materie, una dopo l'altra, poi una tettoia che crolla
        "spari" => {
            let spot = |k: u32| vec3(-8.66 + 2.4 * k as f32, 0.75, -2.2);
            // la camera sta di fianco a chi spara e segue il bersaglio
            let k = if f < 260 {
                [1, 2, 3, 4][(f / 65).min(3) as usize]
            } else {
                [2, 1, 5, 3, 2][((f - 260) / 42).min(4) as usize]
            };
            if f < 470 {
                let c = spot(k);
                l.fixed = Some((Transform::from_translation(c + vec3(1.5, 0.75, 3.1)).looking_at(c, Vec3::Y), 0.85));
            } else {
                l.fixed = Some((Transform::from_xyz(-6.6, 1.7, -4.6).looking_at(vec3(-8.8, 1.3, -9.4), Vec3::Y), 0.95));
            }
            let wave = vec3((f as f32 * 0.21).sin() * 0.30, (f as f32 * 0.33).cos() * 0.25, 0.0);
            match f {
                ..=259 => {
                    let k = [1, 2, 3, 4][(f / 65).min(3) as usize];
                    arm = Arm::Boiler;
                    target = spot(k) + wave;
                    fire = f % 65 > 14 && f % 65 < 58;
                }
                260..=469 => {
                    arm = Arm::Punch;
                    let n = (f - 260) / 42;
                    target =
                        spot([2, 1, 5, 3, 2][n as usize]) + vec3(0.0, [0.1, -0.1, 0.1, 0.0, -0.25][n as usize], 0.0);
                    fire = (f - 260) % 42 == 30;
                }
                _ => {
                    // i pali della tettoia
                    arm = Arm::Punch;
                    let n = ((f - 470) / 42).min(3);
                    target = [
                        vec3(-10.1, 1.2, -8.2),
                        vec3(-7.1, 1.2, -8.2),
                        vec3(-10.1, 1.2, -10.4),
                        vec3(-7.1, 1.2, -10.4),
                    ][n as usize];
                    fire = (f - 470) % 42 == 30 && f < 640;
                }
            }
        }
        // da filmare: lama sulle pulci, Caldaia e Punzone sugli scorticati, uno scoppio
        "mischia" => {
            let near = |v: &View| {
                let p = v.sim.players[0].pos;
                let all =
                    v.sim.pack.iter().map(|e| e.center()).chain(v.sim.fleas.iter().map(|e| e.pos + Vec3::Y * 0.35));
                all.min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)))
            };
            target = near(&v).unwrap_or(vec3(0.0, 0.8, -4.0));
            // basso e di lato: si vedono chi colpisce e chi viene colpito
            l.fixed = Some(match f {
                ..=110 => (Transform::from_xyz(3.1, 1.15, 3.2).looking_at(vec3(-0.3, 0.75, 4.9), Vec3::Y), 0.90),
                111..=290 => (Transform::from_xyz(2.9, 1.35, 4.6).looking_at(vec3(-0.4, 0.75, -1.6), Vec3::Y), 0.85),
                _ => (Transform::from_xyz(-3.6, 1.3, 4.2).looking_at(vec3(0.2, 0.8, -1.4), Vec3::Y), 0.85),
            });
            arm = match f {
                ..=110 => Arm::Scraper,
                111..=290 => Arm::Boiler,
                _ => Arm::Punch,
            };
            fire = match f {
                ..=110 => f > 13,
                111..=290 => f > 126,
                _ => f % 40 == 20,
            };
            if f == 430 {
                let mut out = Out::default();
                for (x, z) in [(-1.2, 0.0), (0.8, -0.6)] {
                    v.sim.spawn_flayed(vec3(x, 0.0, z), std::f32::consts::PI, Mode::Dummy);
                }
                v.sim.ev.append(&mut out.ev);
            }
            if f == 470 {
                let mut out = Out::default();
                v.sim.blast(vec3(-0.2, 0.5, 0.0), &mut out);
                v.sim.ev.append(&mut out.ev);
            }
        }
        // un campanile e una casa minati alla base: come vengono giù
        // cariche normali in fila lungo il piede, come le tirerebbe chi gioca. `--nido`: 0 campanile, 1 casa, 2 un albero su una casa, 3 un rudere
        // alto minato tutt'attorno, 4 un albero nel prato
        "frana" => {
            use crate::sim::flora::Kind;
            static BUILT: std::sync::OnceLock<(Vec3, Vec3)> = std::sync::OnceLock::new();
            v.sim.players[0].hp = 100.0;
            let (mid, foot) = (vec3(62.0, 0.0, 48.0), vec3(62.0, 0.0, 48.0));
            if f == 1 {
                (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
                let kind = [Kind::Belfry(0), Kind::House(2), Kind::House(2), Kind::House(4), Kind::Beech][nest().min(4)];
                let g = kind.grid(0);
                let half = (g.dims.as_vec3() * g.size * 0.5).with_y(0.0);
                let from = (g.origin + half).with_y(0.0);
                let tree = foot + Vec3::Z * if nest() == 4 { 0.0 } else { half.z + 6.5 };
                if nest() != 4 {
                    v.sim.add(mid - from, 0.0, g);
                }
                if nest() == 2 || nest() == 4 {
                    let tall = (0..6).map(|k| Kind::Beech.grid(k)).max_by_key(|g| g.dims.y).unwrap();
                    // pende già verso la casa
                    v.sim.add(tree - Vec3::Y * 0.3, std::f32::consts::FRAC_PI_2, tall);
                }
                _ = BUILT.set((half, tree));
                (v.sim.players[0].pos, v.sim.players[0].prev) = (vec3(66.0, 0.0, 74.0), vec3(66.0, 0.0, 74.0));
            }
            let (half, tree) = *BUILT.get().unwrap();
            let many = [5, 9, 0, 20, 0][nest().min(4)];
            if f >= 30 && (f - 30) % 14 == 0 && (f - 30) / 14 < many {
                let k = ((f - 30) / 14) as f32 / 8.0;
                let (mut from, mut dir) = (vec3(half.x * (0.7 - 1.4 * k), 0.9, half.z + 4.0), Vec3::NEG_Z);
                if nest() == 3 {
                    let turn = Quat::from_rotation_y(k * 8.0 / many as f32 * std::f32::consts::TAU);
                    (from, dir) = (turn * vec3(0.0, 0.9, half.length() + 4.0), turn * dir);
                }
                let from = mid + from;
                let far = v.sim.raycast(from, dir, 40.0).0;
                let mut out = Out::default();
                // dove il muro non c'è già più, il colpo andrebbe a scoppiare nel prato
                if far < 2.0 * half.length() + 5.0 {
                    v.sim.blast(from + dir * (far - 0.1), &mut out);
                }
                v.sim.ev.append(&mut out.ev);
            }
            let felled = v.sim.chunks.iter().any(|c| c.body.grid.count > 800);
            if [2, 4].contains(&nest()) && (30..150).contains(&f) && f % 6 == 0 && !felled {
                // colpi di pistola che tagliano il piede dal mezzo ai bordi: cade da dove lo spingono, sulla casa
                let x = [0.0, -0.16, 0.16, -0.32, 0.32][(f / 6 % 5) as usize];
                let from = tree + vec3(x, 0.7, 5.0);
                let far = v.sim.raycast(from, Vec3::NEG_Z, 6.0).0;
                let at = from + Vec3::NEG_Z * far;
                if let Some(w) = v.sim.props.touched(at, 0.4).into_iter().next() {
                    v.sim.strike(w, at, Vec3::NEG_Z, &crate::sim::SLUG);
                }
            }
            let (eye, to) = [
                (vec3(41.5, 1.9, 67.5), vec3(59.0, 7.8, 49.0)),
                (vec3(50.0, 1.9, 64.0), vec3(62.0, 4.6, 50.0)),
                (tree + vec3(12.0, 1.9, 7.0), tree + vec3(0.0, 4.6, -4.0)),
                (vec3(51.5, 1.9, 61.0), vec3(63.0, 4.0, 48.5)),
                (tree + vec3(15.0, 1.7, -1.0), tree + vec3(0.0, 4.4, -4.5)),
            ][nest().min(4)];
            l.fixed = Some((Transform::from_translation(eye).looking_at(to, Vec3::Y), 1.1));
        }
        // tre scoppi: uno solo nel prato, una fila che corre, uno grosso contro una baracca
        "scoppi" | "scoppiprato" => {
            static START: std::sync::OnceLock<(Vec3, f32)> = std::sync::OnceLock::new();
            let (at, yaw) = *START.get_or_init(|| (v.sim.players[0].pos, v.sim.players[0].yaw));
            let turn = Quat::from_rotation_y(yaw);
            let on = |v: &View, x: f32, z: f32| v.sim.soil.on(at + turn * vec3(x, 0.0, -z));
            v.sim.players[0].hp = 100.0;
            if f == 1 {
                (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
            }
            if f == 2 {
                use crate::sim::prop;
                for (x, z, g) in [(3.0, 26.0, prop::shed()), (-6.0, 24.0, prop::brick_wall(6.0, 3.2, &[(1.6, 2.8, -1.0, 2.2)], 5))] {
                    let p = on(&v, x, z);
                    v.sim.add(p, yaw + 0.4, g);
                }
                for (x, z) in [(-2.4, 13.5), (2.2, 12.5), (0.8, 16.0), (-1.0, 17.0)] {
                    let p = on(&v, x, z);
                    v.sim.spawn_flea(p, yaw, Mode::Dummy);
                }
            }
            let hits = [(40, 0.0, 14.0), (200, -7.0, 19.0), (209, -3.5, 20.0), (218, 0.0, 21.0), (227, 3.5, 22.0), (330, 3.0, 24.6)];
            for (_, x, z) in hits.iter().filter(|h| h.0 == f) {
                let p = on(&v, *x, *z) + Vec3::Y * 0.4;
                let mut out = Out::default();
                v.sim.blast(p, &mut out);
                v.sim.ev.append(&mut out.ev);
            }
            let (x, z, far) = if f < 190 { (0.0, 14.0, 9.0) } else { (0.0, 21.5, 15.0) };
            let eye = on(&v, x - far * 0.55, z - far * 0.85) + Vec3::Y * 1.7;
            l.fixed = Some((Transform::from_translation(eye).looking_at(on(&v, x, z) + Vec3::Y * 2.1, Vec3::Y), 1.05));
        }
        "effetti" => {
            l.fixed = Some((Transform::from_xyz(-2.6, 2.0, 9.2).looking_at(vec3(-1.5, 1.2, 0.5), Vec3::Y), 0.95));
            if let Some(e) = v.sim.pack.iter().min_by(|a, b| b.pos.x.total_cmp(&a.pos.x)) {
                target = e.center();
                fire = f > 4 && f < 17;
            }
            if (5..12).contains(&f) {
                // da vicino, basso, sui nemici
                l.fixed = Some((Transform::from_xyz(-3.0, 1.15, 5.2).looking_at(vec3(-3.4, 0.55, 0.0), Vec3::Y), 0.75));
            }
            if f == 17 {
                let mut out = Out::default();
                v.sim.blast(vec3(-3.4, 0.5, 1.6), &mut out);
                v.sim.ev.append(&mut out.ev);
            }
        }
        "campo" => {
            l.fixed = Some(if f < 43 {
                (Transform::from_xyz(-0.9, 2.3, 7.2).looking_at(vec3(-0.9, 0.6, -2.5), Vec3::Y), 0.98)
            } else {
                (Transform::from_xyz(0.5, 4.2, 1.5).looking_at(vec3(1.2, 1.0, -10.5), Vec3::Y), 1.05)
            });
        }
        "cranio" => {
            // già staccato, ben lontano dal banco: cade girando, e lo si colpisce mentre cade
            let from = vec3(40.0, 15.0, 40.0);
            if f == 2 {
                let (g, _) = crate::sim::lair::great_skull();
                v.sim.spawn_chunk(g, rapier3d::prelude::Pose::from_translation(from), Vec3::ZERO, vec3(0.5, 0.2, 0.7), 0);
            }
            let near = |b: &&crate::sim::Body| b.pose.translation.xz().distance(from.xz()) < 25.0;
            let hit = v.sim.chunks.iter().map(|c| &c.body).chain(v.sim.props.iter().map(|p| &p.body)).filter(near).max_by_key(|b| b.grid.count);
            let Some(b) = hit else { return };
            let (size, mid) = (b.grid.dims.as_vec3() * b.grid.size, b.pose.transform_point(b.grid.centroid()));
            if f == 3 {
                let long = size.max_element();
                l.fixed = Some((Transform::from_translation(mid + vec3(long * 0.4, 1.0, long * 1.7)).looking_at(mid - Vec3::Y * 6.0, Vec3::Y), 1.1));
            }
            if f >= 20 && f % 12 == 8 {
                let mut out = Out::default();
                for k in 0..1 {
                    let j = |s| hash3(IVec3::new(f as i32, k, 5), s) - 0.5;
                    v.sim.blast(mid + vec3(j(1), j(2), 0.7) * size * 0.55, &mut out);
                }
                v.sim.ev.append(&mut out.ev);
            }
        }
        "rotture" => {
            // stesso trattamento per tutti: raffica in basso a sinistra, colpo pieno in alto a destra, poi esplosivo
            l.fixed = Some((Transform::from_xyz(-0.9, 2.3, 5.4).looking_at(vec3(-0.9, 0.5, -2.5), Vec3::Y), 1.05));
            if (102..=108).contains(&f) {
                l.fixed = Some((Transform::from_xyz(-4.6, 1.5, 0.6).looking_at(vec3(-4.6, 0.6, -2.3), Vec3::Y), 1.0));
            } else if (109..=114).contains(&f) {
                l.fixed = Some((Transform::from_xyz(2.2, 1.5, 0.6).looking_at(vec3(2.6, 0.6, -2.3), Vec3::Y), 1.0));
            }
            for k in 0..8 {
                let at = |x: f32, y: f32| vec3(-9.3 + k as f32 * 2.4 + x, y, -2.06);
                let thin = matches!(k, 4 | 5);
                let back = if thin { Vec3::Z * -0.4 } else { Vec3::ZERO };
                let j = hash3(IVec3::new(f as i32, k, 0), 3) - 0.5;
                if f > 20 && f <= 60 && f % 5 == 0 {
                    v.sim.strike(k as usize, at(0.34 + j * 0.14, 0.4 - j * 0.1) + back, Vec3::NEG_Z, &BURST);
                }
                if f == 80 {
                    v.sim.strike(k as usize, at(0.9, 0.8) + back, Vec3::NEG_Z, &SLUG);
                }
                if f == 130 {
                    let mut out = Out::default();
                    v.sim.blast(at(0.64, 0.4) + back + Vec3::Z * 0.1, &mut out);
                    v.sim.ev.append(&mut out.ev);
                }
            }
        }
        "crolli" => {
            l.fixed = Some((Transform::from_xyz(-0.8, 3.6, 0.2).looking_at(vec3(0.0, 1.0, -10.0), Vec3::Y), 1.25));
            if f > 220 {
                l.fixed = Some((Transform::from_xyz(4.6, 1.7, -5.2).looking_at(vec3(4.4, 0.4, -9.0), Vec3::Y), 0.9));
            }
            let s = &mut v.sim;
            if f > 10 && f < 50 && f % 3 == 0 {
                s.strike(8, vec3(-8.0, 2.4, -8.15), Vec3::NEG_Z, &FLAME);
            }
            if (90..100).contains(&f) && f % 3 == 0 {
                let y = 0.6 + (f - 90) as f32 * 0.05;
                for x in [8.95, 10.2] {
                    s.strike(12, vec3(x, y, -8.95), Vec3::NEG_Z, &SLUG);
                }
                s.strike(11, vec3(4.2 + (f as f32 - 93.0) * 0.18, 0.5, -8.9), Vec3::NEG_Z, &SLUG);
                s.strike(9, vec3(-5.0 + (f % 2) as f32 * 0.05, y + 0.3, -8.7), Vec3::NEG_Z, &SLUG);
                s.strike(9, vec3(-1.8, y + 0.3, -8.7), Vec3::NEG_Z, &SLUG);
            }
            if f == 95 {
                s.strike(10, vec3(0.7, 1.5, -8.62), Vec3::NEG_Z, &SLUG);
                s.strike(13, vec3(13.2, 0.8, -8.36), Vec3::NEG_Z, &SLUG);
            }
        }
        // la stessa roccia su cinque materie, poi tre travi di spessore diverso su uno spigolo
        "materie" => {
            use crate::sim::crash;
            if f == 1 {
                v.sim.players[0].pos = vec3(0.0, 0.0, 14.0);
                for (k, m) in [mat::GLASS, mat::PLASTER, mat::WOOD_X, mat::CONCRETE, mat::IRON].into_iter().enumerate() {
                    let x = -6.4 + 3.2 * k as f32;
                    v.sim.add(vec3(x - 1.1, 0.0, -13.0), 0.0, crash::table(m));
                }
                for k in 0..3 {
                    v.sim.add(vec3(-5.2 + 5.0 * k as f32, 0.0, -31.0), 0.0, crash::block(mat::CONCRETE, vec3(0.4, 1.0, 2.0)));
                }
            }
            for k in 0..5 {
                if f == 30 + 40 * k {
                    let at = vec3(-6.4 + 3.2 * k as f32, 5.0, -12.2);
                    v.sim.release(crash::block(mat::ROCK, Vec3::splat(0.6)), at, vec3(0.5, 0.0, 0.3));
                }
            }
            if f == 290 {
                for (k, t) in [0.16, 0.32, 0.64].into_iter().enumerate() {
                    v.sim.release(crash::block(mat::WOOD_X, vec3(4.0, t, t)), vec3(-5.0 + 5.0 * k as f32, 4.2 + t * 0.5, -30.0), Vec3::ZERO);
                }
            }
            let (eye, to) = if f < 270 { (vec3(0.0, 3.4, -2.6), vec3(0.0, 1.0, -12.2)) } else { (vec3(0.0, 3.0, -20.6), vec3(0.0, 1.4, -30.0)) };
            l.fixed = Some((Transform::from_translation(eye).looking_at(to, Vec3::Y), 0.95));
        }
        "sabbia" => {
            // cassa sfondata e campione scavato, due secondi dopo
            l.fixed = Some((Transform::from_xyz(4.6, 1.7, -5.2).looking_at(vec3(4.4, 0.4, -9.0), Vec3::Y), 0.9));
            if f == 2 {
                for x in [4.0, 4.4, 4.8] {
                    v.sim.strike(11, vec3(x, 0.5, -8.9), Vec3::NEG_Z, &SLUG);
                }
                for _ in 0..180 {
                    v.sim.step(&[Input::default()]);
                }
            }
        }
        "giro" => {
            let c = vec3(0.0, 0.62, 1.0);
            let dist = [5.0, 9.0, 15.0][((f.max(45) - 45) / 30).min(2) as usize];
            let r = Quat::from_rotation_y(1.9 + f as f32 * 0.4f32.to_radians());
            l.fixed = Some((Transform::from_translation(c + r * vec3(0.0, 0.6, -dist)).looking_at(c, Vec3::Y), 0.98));
        }
        "angelo" => {
            let c = v.sim.players[0].pos + Vec3::Y * 1.20;
            if a_ferite() {
                v.sim.players[0].hurt.part[2] = 1.0;
            }
            let o = match f {
                ..=60 => vec3(0.7, 0.4, 2.0),
                61..=66 => vec3(-1.1, 0.2, -1.8),
                67..=72 => vec3(2.2, 0.2, 0.0),
                73..=78 => vec3(0.7, 0.2, -2.0),
                // da vicino: petto, spalla e braccio, gambe, schiena
                79..=84 => vec3(0.15, 0.5, -1.15),
                85..=90 => vec3(-1.05, 0.35, -0.55),
                91..=96 => vec3(-0.5, -0.45, -1.15),
                _ => vec3(0.45, 0.55, 1.15),
            };
            let c = c + match f {
                79..=90 => Vec3::Y * 0.30,
                91..=96 => Vec3::NEG_Y * 0.65,
                97.. => Vec3::Y * 0.25,
                _ => Vec3::ZERO,
            };
            l.fixed = Some((Transform::from_translation(c + o).looking_at(c, Vec3::Y), 0.98));
        }
        "moto" => {
            let p = &v.sim.players[0];
            let c = p.prev.lerp(p.pos, v.alpha) + Vec3::Y * 1.15;
            let every = |n: u32, at: u32| f % n == at;
            let clip = nest();
            arm = match clip {
                1 | 5 | 10.. => Arm::Boiler,
                2 | 6 => Arm::Punch,
                3 => Arm::Scraper,
                _ => Arm::KIT[(f as usize / 120) % 3],
            };
            let mut o = vec3(2.3, 0.35, -2.7);
            match clip {
                // cammina, corre, si ferma, torna indietro, di lato
                0 => {
                    (mv, sprint) = match f {
                        30..=119 => (vec2(0.0, 1.0), false),
                        120..=219 => (vec2(0.0, 1.0), true),
                        246..=290 => (vec2(0.0, -1.0), false),
                        291..=330 => (vec2(1.0, 0.0), false),
                        _ => (Vec2::ZERO, false),
                    };
                    o = vec3(3.6, 0.2, -1.3);
                }
                // spara, ricarica; in prima persona se 5 o 6
                1 | 2 | 5 | 6 => {
                    fire = if arm == Arm::Boiler { (40..110).contains(&f) } else { f < 200 && every(45, 0) };
                    reload = f == 150 || f == 205;
                    aim = clip > 2;
                    if clip == 1 {
                        o = vec3(-2.3, 0.45, -2.6);
                    }
                }
                3 => {
                    fire = f < 190 && f > 40;
                    heavy = (215..260).contains(&f);
                }
                // salta, colpo d'ala, tre miracoli
                4 => {
                    jump = f == 50;
                    dash = f == 105;
                    mv = if (40..130).contains(&f) { vec2(0.0, 1.0) } else { Vec2::ZERO };
                    halo = matches!(f, 150 | 210 | 270);
                    turns = matches!(f, 160 | 220 | 280) as i8;
                    fire = matches!(f, 183 | 243 | 303);
                    v.sim.players[0].halo.wait = [0.0; 4];
                    v.sim.players[0].halo.grace = 100.0;
                }
                // com'è in gioco, da dietro
                _ => {
                    mv = if f % 160 < 110 { vec2(0.0, 1.0) } else { Vec2::ZERO };
                    sprint = f % 160 > 60;
                    o = Vec3::ZERO;
                }
            }
            if clip == 5 || clip == 6 {
                o = Vec3::ZERO;
            }
            l.fixed = (o != Vec3::ZERO).then(|| (Transform::from_translation(c + o).looking_at(c, Vec3::Y), 0.80));
            target = c + vec3(0.0, 0.3, -20.0);
            // l'assaggio del corpo nuovo: 10 = cammina e si ferma, di fianco; 11 = lo stesso, di tre quarti da davanti;
            // 12 = spara e incassa colpi
            if clip >= 10 {
                (mv, fire, sprint, reload) = (Vec2::ZERO, false, false, false);
                if clip < 12 || clip == 13 {
                    mv = if (30..=170).contains(&f) || (230..=300).contains(&f) { Vec2::Y } else { Vec2::ZERO };
                    sprint = (252..=300).contains(&f);
                }
                // 13 = quel che vede chi gioca
                let from = [vec3(4.3, -0.05, -0.5), vec3(-2.6, 0.25, -3.9), vec3(-3.0, 0.2, -3.3)];
                let o = from.get(clip - 10);
                l.fixed = o.map(|o| (Transform::from_translation(c + *o).looking_at(c, Vec3::Y), 0.70));
                if clip == 14 {
                    // a terra: il pugno del Rigattiere, uno scoppio alle spalle, un colpo che uccide
                    l.fixed = Some((Transform::from_translation(c + vec3(3.9, 0.55, -2.6)).looking_at(c - Vec3::Y * 0.35, Vec3::Y), 0.80));
                    mv = if (238..=265).contains(&f) { Vec2::Y } else { Vec2::ZERO };
                    let falls = [(45, vec3(0.6, 3.5, 7.0)), (262, vec3(-1.0, 3.4, -7.4)), (460, vec3(0.5, 0.3, 2.6))];
                    if let Some((_, push)) = falls.iter().find(|b| b.0 == f) {
                        let p = &mut v.sim.players[0];
                        p.vel += *push;
                        p.hp = if f == 460 { 0.0 } else { 70.0 };
                        p.since_hurt = 0.0;
                        v.sim.floor_him(0, *push);
                        if f == 262 {
                            let at = c + vec3(0.2, -0.7, 1.3);
                            v.pending.push(crate::sim::Ev::Burst(at));
                        }
                    }
                }
                // 15 = Raschiatoio, 16 = i tre gesti dei miracoli, 17 = le due ricariche, 18 = corsa, salto e colpo d'ala,
                // 19 = il Raschiatoio come lo vede chi gioca
                if clip >= 15 {
                    let o = [vec3(-3.4, 0.35, -2.9), vec3(1.9, 0.25, -3.8), vec3(-1.7, 0.30, -2.7), vec3(4.8, 0.1, -1.0)];
                    let o = o[(clip - 15).min(3)];
                    l.fixed = (clip < 19).then(|| (Transform::from_translation(c + o).looking_at(c, Vec3::Y), 0.72));
                    (jump, dash, halo, heavy) = (false, false, false, false);
                    match clip {
                        15 | 19 => {
                            arm = Arm::Scraper;
                            if f == 1 {
                                // qualcuno da travolgere sulla strada della carica
                                let (sim, a) = (&mut v.sim, c.with_y(0.0));
                                for (x, z) in [(-0.5, -6.0), (0.7, -9.0), (-0.2, -11.5)] {
                                    sim.spawn_flayed(a + vec3(x, 0.0, z), std::f32::consts::PI, Mode::Dummy);
                                }
                                for k in 0..12 {
                                    let at = a + vec3((k * 7 % 5) as f32 * 0.5 - 1.0, 0.0, -4.5 - k as f32 * 0.7);
                                    _ = sim.spawn_flea(at, std::f32::consts::PI, Mode::Dummy);
                                }
                            }
                            fire = (40..150).contains(&f);
                            // 19: un clic destro, il colpo dall'alto; poi tenuto, la spalata
                            heavy = if clip == 19 { (180..184).contains(&f) || (270..400).contains(&f) } else { (195..330).contains(&f) };
                        }
                        16 => {
                            (halo, fire) = (matches!(f, 40 | 140 | 240), matches!(f, 75 | 175 | 275));
                            turns = matches!(f, 50 | 150 | 250) as i8;
                            v.sim.players[0].halo.wait = [0.0; 4];
                            v.sim.players[0].halo.grace = 100.0;
                        }
                        17 => {
                            arm = if f < 190 { Arm::Boiler } else { Arm::Punch };
                            fire = (32..36).contains(&f) || f == 215;
                            reload = f == 45 || f == 225;
                        }
                        _ => {
                            mv = if (30..=210).contains(&f) { Vec2::Y } else { Vec2::ZERO };
                            sprint = f > 45;
                            (jump, dash) = (f == 110 || f == 285, f == 170);
                        }
                    }
                }
                // 20 = Caldaia, 21 = Punzone, come li vede chi gioca: fermo, al passo, di lato, di corsa, sparando, ricaricando
                if clip >= 20 {
                    l.fixed = None;
                    arm = if clip == 20 { Arm::Boiler } else { Arm::Punch };
                    (jump, dash, halo, heavy) = (false, false, false, false);
                    (mv, sprint) = match f {
                        40..=99 => (Vec2::Y, false),
                        100..=149 => (Vec2::X, false),
                        150..=209 => (Vec2::Y, true),
                        _ => (Vec2::ZERO, false),
                    };
                    fire = (240..300).contains(&f) && (clip == 20 || f % 30 < 3);
                    reload = f == 330;
                }
                // 22 = la garza; 23 = nemici da ogni parte, visti coi suoi occhi; 24 = lo sguardo che scende sui piedi
                if clip >= 22 {
                    (arm, mv, sprint, fire, reload) = (Arm::Boiler, Vec2::ZERO, false, false, false);
                    l.mend = (clip == 22 && (50..170).contains(&f)).then(|| (f - 50) as f32 / 120.0);
                    if clip == 23 {
                        if f == 1 {
                            let (sim, a) = (&mut v.sim, c.with_y(0.0));
                            for (x, z) in [(-0.6, 7.0), (7.5, 2.0), (-1.0, -9.0)] {
                                sim.spawn_flayed(a + vec3(x, 0.0, z), 0.0, Mode::Fight);
                            }
                            for k in 0..5 {
                                _ = sim.spawn_flea(a + vec3(-7.0, 0.0, k as f32 - 1.0), 0.0, Mode::Fight);
                            }
                            sim.rouse();
                        }
                        v.sim.players[0].hp = 100.0;
                    }
                    if clip == 25 {
                        // un colpo che butta a terra, poi in piedi; poi corsa, salto e colpo d'ala
                        if f == 45 {
                            let push = vec3(0.6, 3.5, 7.0);
                            let p = &mut v.sim.players[0];
                            (p.vel, p.hp, p.since_hurt) = (p.vel + push, 70.0, 0.0);
                            v.sim.floor_him(0, push);
                        }
                        mv = if f > 225 { Vec2::Y } else { Vec2::ZERO };
                        sprint = f > 225;
                        (jump, dash) = (f == 270, f == 285);
                    }
                    if clip == 26 {
                        // le ferite da vicino: Punzone, poi lama, su chi sta a due passi
                        if f == 1 {
                            let (sim, a) = (&mut v.sim, c.with_y(0.0));
                            sim.spawn_flayed(a + vec3(-0.5, 0.0, -2.9), std::f32::consts::PI, Mode::Dummy);
                            sim.spawn_hoarder(a + vec3(3.4, 0.0, -4.6), std::f32::consts::PI, Mode::Dummy);
                        }
                        arm = if f < 190 { Arm::Punch } else { Arm::Scraper };
                        fire = matches!(f, 45 | 95 | 140) || (230..300).contains(&f);
                        target = c + if f > 120 && f < 200 { vec3(3.4, 0.2, -4.6) } else { vec3(-0.5, -0.45, -2.9) };
                    }
                    if clip == 27 {
                        // le ferite: si rompono una alla volta, poi una garza
                        arm = Arm::Punch;
                        let p = &mut v.sim.players[0];
                        for (k, at) in [(0, 60), (2, 100), (1, 140), (3, 180)] {
                            if f == at {
                                p.hurt.part[k] = 1.0;
                                (p.hp, p.since_hurt) = (p.hp - 18.0, 0.0);
                            }
                        }
                        p.since_hurt = p.since_hurt.min(2.5);
                        l.bind = f == 215;
                    }
                    // 31: le armi si cambiano, una dopo l'altra
                    if clip == 31 {
                        arm = [Arm::Boiler, Arm::Punch, Arm::Scraper, Arm::Boiler][(f as usize / 70).min(3)];
                    }
                    // 28, 29 e 30: chi aspetta fermo, con ognuna delle tre armi
                    if (28..31).contains(&clip) {
                        arm = [Arm::Boiler, Arm::Punch, Arm::Scraper][(clip - 28).min(2)];
                    }
                    if clip == 24 {
                        mv = if f > 120 { Vec2::Y } else { Vec2::ZERO };
                        let k = super::motion::span(f as f32, 40.0, 90.0) * (1.0 - super::motion::span(f as f32, 240.0, 280.0));
                        target = c + vec3(0.0, 0.45 - 20.0 * (k * 1.1).tan(), -20.0);
                    }
                }
                if clip == 12 {
                    fire = (50..=66).contains(&f) || (100..=150).contains(&f);
                    let p = &mut v.sim.players[0];
                    // da davanti piano, da destra, da dietro, e uno forte in faccia
                    let blows = [(190, vec3(0.0, 0.0, 1.2), 8.0), (225, vec3(-1.8, 0.0, 0.3), 16.0), (262, vec3(0.6, 0.0, -2.0), 20.0), (300, vec3(0.8, 0.6, 3.4), 30.0)];
                    if let Some((_, push, dmg)) = blows.iter().find(|b| b.0 == f) {
                        p.vel += *push;
                        p.hp = (p.hp - dmg).max(5.0);
                        p.since_hurt = 0.0;
                        p.bite = (-*push).with_y(0.0).normalize_or_zero();
                    }
                }
            }
            // i nemici: 7 = scorticato sano accanto a uno ferito, 8 = Rigattiere, 9 = tranquilli
            if (7..=9).contains(&clip) {
                (mv, fire, sprint) = (Vec2::ZERO, false, false);
                let sim = &mut v.sim;
                if f == 1 {
                    sim.players[0].pos = vec3(
                        0.0,
                        0.0,
                        match clip {
                            7 => 70.0,
                            9 => 40.0,
                            _ => 9.0,
                        },
                    );
                    match clip {
                        7 => [-1.9, 1.9].iter().for_each(|x| {
                            sim.spawn_flayed(vec3(*x * 0.8, 0.0, -7.8 + x * 0.9), std::f32::consts::PI, Mode::Fight)
                        }),
                        8 => sim.spawn_hoarder(vec3(0.0, 0.0, -2.0), std::f32::consts::PI, Mode::Fight),
                        _ => {
                            [-1.7, 1.5].iter().for_each(|x| {
                                sim.spawn_flayed(vec3(*x, 0.0, 0.5), std::f32::consts::PI - x * 0.2, Mode::Dummy)
                            });
                            [-0.4, 0.4].iter().for_each(|x| {
                                _ = sim.spawn_flea(vec3(*x, 0.0, 2.1), std::f32::consts::PI, Mode::Dummy)
                            });
                        }
                    }
                    if clip < 9 {
                        sim.rouse();
                    }
                }
                sim.players[0].hp = 100.0;
                // tre zampe dello stesso lato prese di striscio, e un colpo al fianco
                if clip == 7 && (8..40).contains(&f) && f % 4 == 0 && sim.pack.len() > 1 {
                    let k = [1, 3, 5, 3][(f as usize / 4) % 4];
                    if let Some(at) =
                        sim.pack[1].part(Bit::Low(k)).map(|b| b.pose.transform_point(vec3(0.0, -0.08, 0.0)))
                    {
                        sim.test_shot(at + Vec3::X * 1.0, Vec3::NEG_X, &BURST);
                    }
                }
                if clip == 7 && f == 44 && sim.pack.len() > 1 {
                    sim.pack[1].pool = 0.2;
                }
                let (c, o) = match clip {
                    8 => (sim.hoard.first().map_or(Vec3::ZERO, |h| h.pos), vec3(4.4, 1.5, 4.4)),
                    9 => (vec3(0.0, 0.0, 0.9), vec3(1.2, 1.1, 4.6)),
                    // la camera sta col ferito: quello sano lo supera
                    _ => (sim.pack.last().map_or(Vec3::ZERO, |f| f.pos) - Vec3::X * 0.8, vec3(0.6, 1.5, 4.9)),
                };
                let c = c + Vec3::Y * if clip == 8 { 0.9 } else { 0.55 };
                l.fixed = Some((Transform::from_translation(c + o).looking_at(c, Vec3::Y), 0.80));
            }
        }
        "ferri" => {
            let k = (f.saturating_sub(17) as usize / 4).min(super::forge::LIST.len() - 1);
            let c = super::forge::hook(k);
            let (_, _, s) = super::forge::LIST[k];
            // da lontano e con poco angolo, così il pezzo si vede quasi piatto; il riquadro è sempre di 16:9
            let tall = (s.y + 2.0 * super::forge::EDGE).max((s.x + 2.0 * super::forge::EDGE) * 9.0 / 16.0);
            let (fov, tall) = (0.30f32, tall * super::forge::METRE);
            let away = tall * 0.5 / (fov * 0.5).tan();
            l.fixed = Some((Transform::from_translation(c + Vec3::Z * away).looking_at(c, Vec3::Y), fov));
        }
        "corazza" => {
            let p = &v.sim.players[0];
            let c = p.pos + Vec3::Y * 1.18;
            arm = if nest() == 1 { Arm::Punch } else { Arm::Boiler };
            let (o, at, fov) = match (f.max(41) - 41) / 6 {
                0 => (vec3(0.0, 0.10, -4.6), 0.0, 0.62),
                1 => (vec3(-3.0, 0.20, -3.4), 0.0, 0.62),
                2 => (vec3(4.6, 0.10, 0.0), 0.0, 0.62),
                3 => (vec3(1.6, 0.35, 4.3), 0.0, 0.62),
                4 => (vec3(-1.5, 0.25, -2.4), 0.45, 0.50),
                5 => (vec3(1.9, 0.5, -1.9), 0.45, 0.50),
                6 => (vec3(-1.3, -0.1, -2.2), -0.55, 0.60),
                _ => (vec3(2.0, 0.1, 1.9), -0.45, 0.60),
            };
            l.fixed = Some((Transform::from_translation(c + o).looking_at(c + Vec3::Y * at, Vec3::Y), fov));
            target = c + vec3(0.6, 0.1, -9.0);
        }
        "figura" => {
            let p = &v.sim.players[0];
            let c = p.prev.lerp(p.pos, v.alpha) + Vec3::Y * 1.24;
            arm = match f {
                ..=230 => Arm::Boiler,
                231..=264 => Arm::Scraper,
                265..=310 => Arm::Punch,
                _ => Arm::Boiler,
            };
            aim = f > 280;
            mv = match f {
                62..=128 => vec2(0.0, 1.0),
                136..=158 => vec2(1.0, 0.0),
                _ => Vec2::ZERO,
            };
            sprint = f > 95 && f < 130;
            jump = f == 166;
            dash = f == 206;
            let o = match f {
                ..=40 => vec3(0.7, 0.55, 3.3),
                41..=46 => vec3(-1.6, 0.25, -3.0),
                47..=52 => vec3(3.4, 0.15, 0.4),
                61..=122 => vec3(3.6, 0.1, -0.6),
                123..=160 => vec3(0.6, 0.5, 3.4),
                161..=200 => vec3(1.8, 0.1, 3.3),
                201..=230 => vec3(0.8, 0.9, 3.9),
                231..=266 => vec3(1.9, 0.35, -3.0),
                267..=280 => vec3(-1.9, 0.35, -2.9),
                _ => Vec3::ZERO,
            };
            l.fixed = (o != Vec3::ZERO).then(|| (Transform::from_translation(c + o).looking_at(c, Vec3::Y), 0.72));
            target = c + vec3(0.6, 0.1, -9.0);
        }
        "campione" => {
            // con `--nido` si vede un posto solo, e la camera ci sta da subito
            let one = std::env::args().any(|a| a == "--nido");
            let k = if one { nest() } else { (f.saturating_sub(31) / 10) as usize };
            let hurt = a_ferite();
            // `--mantice --film`: cammina, si punta, si apre, si riempie, risoffia, si richiude
            if a_mantice() && std::env::args().any(|a| a == "--film") {
                use crate::sim::mantice::{REST, STRIDE, Stance};
                const LAP: f32 = 2.5;
                let t = (f as f32 - 40.0).max(0.0) / 30.0;
                let ease = |a: f32, b: f32| {
                    let u = ((t - a) / (b - a)).clamp(0.0, 1.0);
                    u * u * (3.0 - 2.0 * u)
                };
                let yaw = std::f32::consts::PI - 0.55;
                let ahead = Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
                // rallenta nell'ultimo passo
                let gone = if t < 6.0 { t } else { 6.0 + 0.5 * (1.0 - (1.0 - (t - 6.0).min(1.0)).powi(2)) };
                let blast = ease(12.6, 12.9);
                let shake = if (8.0..12.0).contains(&t) { 0.015 * (t * 41.0).sin() } else { 0.0 };
                let how = Stance {
                    walk: gone / LAP,
                    plant: ease(6.6, 8.0) - ease(14.6, 15.6),
                    gape: (ease(7.7, 8.4) - 0.85 * ease(11.7, 12.2) + 0.55 * ease(12.5, 12.7) - 0.70 * ease(13.6, 14.6)).max(0.0) + shake,
                    full: (0.17 - 0.17 * (gone / LAP * std::f32::consts::TAU * 2.0).cos()) * (1.0 - ease(6.4, 7.0)) + ease(8.4, 11.4) - blast,
                    ..default()
                };
                let at = FOE - ahead * 9.0 + ahead * (gone * STRIDE / REST / LAP) - ahead * 0.5 * (blast - ease(13.2, 14.4));
                v.sim.move_mantice(0, at, yaw, how);
                let turn = 1.10 - 0.42 * ease(5.5, 8.5);
                let from = at + Quat::from_rotation_y(turn) * ahead * (19.0 - 2.0 * ease(6.0, 9.0)) + Vec3::Y * 3.2;
                let from = from.with_y(from.y.max(v.sim.soil.on(from).y + 1.6));
                l.fixed = Some((Transform::from_translation(from).looking_at(at + Vec3::Y * 4.6, Vec3::Y), 0.70));
                return;
            }
            if a_bestie() && (62..80).contains(&f) {
                // le ferite arrivano dopo le prime tre vedute, un colpo per fotogramma, dal punto da cui si guarda
                let (eye, _, _) = BEASTS[2];
                let hits: [(Vec3, &crate::sim::Shot); 17] = [
                    (vec3(-3.6, 0.32, 0.0), &BURST),
                    (vec3(0.05, 1.05, 0.0), &BURST),
                    (vec3(-0.25, 1.15, 0.0), &BURST),
                    (vec3(0.30, 0.95, 0.0), &BURST),
                    (vec3(-0.70, 0.95, 0.1), &BURST),
                    (vec3(-0.75, 0.80, 0.1), &BURST),
                    (vec3(-0.50, 1.25, 0.0), &SLUG),
                    (vec3(-0.45, 1.20, 0.0), &SLUG),
                    (vec3(0.15, 1.25, 0.0), &SLUG),
                    (vec3(0.70, 0.90, 0.1), &BURST),
                    (vec3(-0.10, 0.85, 0.0), &BURST),
                    (vec3(-0.05, 0.75, 0.0), &BURST),
                    (vec3(0.0, 0.80, 0.0), &SLUG),
                    (vec3(-0.30, 0.95, 0.0), &BURST),
                    (vec3(-0.90, 0.60, 0.3), &BURST),
                    (vec3(0.45, 1.20, 0.0), &BURST),
                    (vec3(0.50, 1.15, 0.0), &BURST),
                ];
                if let Some((to, shot)) = hits.get(f as usize - 62) {
                    v.sim.try_shot(FOE + eye, FOE + *to, shot);
                }
            }
            if hurt && f == 12 {
                use crate::sim::SLUG;
                // il primo resta intero, il secondo prende una raffica, il terzo è ridotto male
                let hits: [(usize, Vec3, &crate::sim::Shot); 13] = [
                    (1, vec3(0.12, 0.66, 0.0), &BURST),
                    (1, vec3(-0.22, 0.60, 0.0), &BURST),
                    (1, vec3(-0.18, 0.68, 0.0), &BURST),
                    (1, vec3(0.36, 0.64, 0.0), &BURST),
                    (2, vec3(-0.16, 0.66, 0.0), &SLUG),
                    (2, vec3(0.12, 0.70, 0.0), &BURST),
                    (2, vec3(0.20, 0.62, 0.0), &BURST),
                    (2, vec3(0.15, 0.66, 0.0), &BURST),
                    (2, vec3(0.40, 0.64, 0.0), &BURST),
                    (2, vec3(0.38, 0.62, 0.0), &BURST),
                    (2, vec3(-0.40, 0.62, 0.0), &BURST),
                    (2, vec3(0.02, 0.50, 0.0), &BURST),
                    (2, vec3(-0.05, 0.72, 0.0), &BURST),
                ];
                // colpi veri: dritti dagli occhi di chi sta a dieci metri
                let eye = vec3(60.0, 1.75, 72.0);
                for (i, to, shot) in hits {
                    let e = &v.sim.pack[i];
                    let d = (e.pos + to - eye).normalize();
                    let Some((t, bit, ..)) = e.raycast(eye, d, 40.0) else { continue };
                    let off = e.part(bit).unwrap().pose.inverse_transform_point(eye + d * t);
                    v.sim.test_wound(i, bit, off, d, shot);
                }
            }
            let k = if a_reliquie() { (f.saturating_sub(16) / 3) as usize } else if a_armi() { (f.saturating_sub(36) / 5) as usize } else { k };
            let list: &[(Vec3, Vec3, f32)] = if a_armi() {
                &IRONS
            } else if a_reliquie() {
                &RELICS
            } else if a_mantice() {
                &MANTICI
            } else if a_macina() {
                &MACINE
            } else if a_aquilone() {
                &KITES
            } else if a_bestie() {
                &BEASTS
            } else if a_crollate() {
                &RUINS
            } else if a_alberi() {
                &GROVE
            } else if hurt {
                &WOUNDS
            } else {
                &SAMPLE
            };
            let (mut from, mut to, mut fov) = list[k.min(list.len() - 1)];
            if a_nuove() {
                let n = (f.saturating_sub(36) / 5).min(17) as usize;
                (from, to, fov) = portrait(n / 2, n % 2 == 1);
                l.fixed = Some((Transform::from_translation(from).looking_at(to, Vec3::Y), fov));
                return;
            }
            if a_sputo() {
                // da sopra la spalla dell'angelo: prima sta fermo e si vede ogni tiro, poi si sposta e risponde
                let me = FOE + vec3(28.0, 0.0, 8.0);
                v.sim.players[0].hp = 100.0;
                if f < 40 {
                    let at = v.sim.soil.on(me);
                    let p = &mut v.sim.players[0];
                    (p.pos, p.prev, p.vel) = (at, at, Vec3::ZERO);
                }
                if f < 440 {
                    // restano a tiro: qui si guarda come sparano
                    for (k, b) in v.sim.pack.iter_mut().enumerate() {
                        let x = FOE.x + 25.1 + 2.9 * k as f32;
                        b.pos.x = b.pos.x.clamp(x - 0.4, x + 0.4);
                        b.pos.z = b.pos.z.min(FOE.z - 7.0);
                    }
                }
                let me = v.sim.players[0].pos;
                let near = v.sim.pack.iter().filter(|b| b.alive).map(|b| b.pos).min_by(|a, b| a.distance(me).total_cmp(&b.distance(me))).unwrap_or(me - Vec3::Z * 9.0);
                (l.yaw, l.pitch) = ((me.x - near.x).atan2(me.z - near.z), -0.06);
                l.arm = Arm::Boiler;
                let side = if f < 230 { 0.0 } else if f / 80 % 2 == 0 { 0.8 } else { -0.8 };
                l.cmd = Input { yaw: l.yaw, pitch: l.pitch, arm: l.arm, fire: f > 410 && f % 60 < 46, mv: vec2(side, 0.0), ..default() };
                let (a, b, fov) = (me + vec3(2.6, 2.6, 5.2), me + vec3(-0.4, 0.7, -5.0), 0.90);
                l.fixed = Some((Transform::from_translation(a).looking_at(b, Vec3::Y), fov));
                return;
            }
            if a_razze() && film().is_some() {
                // di fianco al branco che corre, poi da sopra la spalla dell'angelo che spara
                let me = FOE + vec3(28.0, 0.0, 8.0);
                v.sim.players[0].hp = 100.0;
                if f < 40 {
                    let at = v.sim.soil.on(me);
                    let p = &mut v.sim.players[0];
                    (p.pos, p.prev, p.vel) = (at, at, Vec3::ZERO);
                }
                let me = v.sim.players[0].pos;
                let run: Vec<Vec3> = v.sim.pack.iter().filter(|b| b.alive).map(|b| b.pos).collect();
                let mid = run.iter().sum::<Vec3>() / run.len().max(1) as f32;
                let near = run.iter().copied().min_by(|a, b| a.distance(me).total_cmp(&b.distance(me))).unwrap_or(me - Vec3::Z * 9.0);
                (l.yaw, l.pitch) = ((me.x - near.x).atan2(me.z - near.z), -0.13);
                l.arm = Arm::Boiler;
                l.cmd = Input { yaw: l.yaw, pitch: l.pitch, arm: l.arm, fire: f > 120 && f % 60 < 46, mv: vec2(0.0, if f > 120 { -0.7 } else { 0.0 }), ..default() };
                let (a, b, fov) = if mid.z < me.z - 13.0 {
                    (vec3(FOE.x + 37.5, 1.5, mid.z + 6.5), mid + vec3(0.0, 0.6, 1.0), 0.80)
                } else {
                    (me + vec3(4.6, 2.5, 3.8), me + vec3(-0.6, 0.7, -4.0), 0.95)
                };
                l.fixed = Some((Transform::from_translation(a).looking_at(b, Vec3::Y), fov));
                return;
            }
            if a_razze() {
                let who;
                (from, to, fov, who) = BREEDS[k.min(BREEDS.len() - 1)];
                (from, to) = (from + FOE, to + FOE);
                let at = v.sim.soil.on(FOE + who);
                let p = &mut v.sim.players[0];
                (p.pos, p.prev, p.vel) = (at, at, Vec3::ZERO);
            }
            let works = &*WORKS;
            if !works.is_empty() {
                let k = (f.saturating_sub(37) / 4) as usize;
                let (at, g) = &works[(k / 4).min(works.len() - 1)];
                // davanti, dietro, da vicino, e da dentro
                let hi = g.origin + g.home + g.dims.as_vec3() * g.size;
                let (r, h) = (vec2(hi.x, hi.z).length(), hi.y);
                (from, to) = [
                    (vec3(r * 1.3, h * 0.15 + 1.2, r * 1.9), vec3(0.0, h * 0.42, 0.0)),
                    (vec3(-r * 1.1, h * 0.35 + 1.2, -r * 1.2), vec3(0.0, h * 0.42, 0.0)),
                    (vec3(r * 0.35, 1.8, -r * 1.0), vec3(0.0, h * 0.18, 0.0)),
                    (vec3(1.5, 1.7, -1.2), vec3(-1.5, 3.4, 1.0)),
                ][k % 4];
                (from, to) = a_occhio().unwrap_or((from, to));
                let at = if a_schiera().is_some() { FOE } else { *at };
                (from, to) = (from + at, to + at);
            }

            if !works.is_empty() {
            } else if a_alberi() || a_bestie() || a_aquilone() || a_mantice() || a_macina() || a_crollate() {
                (from, to) = (from + FOE, to + FOE);
            } else if a_armi() || a_reliquie() {
                (from, to) = (from + HERO, to + HERO);
            }
            l.fixed = Some((Transform::from_translation(from).looking_at(to, Vec3::Y), fov));
        }
        "pustole" => {
            let (o, to) = match f {
                ..=6 => (vec3(0.25, 0.62, 3.1), vec3(0.0, 0.62, 1.0)),
                7..=9 => (vec3(4.4, 2.5, 4.3), vec3(5.0, 0.95, 1.2)),
                _ => (vec3(-9.2, 1.5, 5.6), vec3(-10.0, 1.55, 1.0)),
            };
            let c = vec3(-10.0, 0.0, 1.0);
            let (o, to) = a_occhio().map_or((o, to), |(a, b)| (c + a, c + b));
            l.fixed = Some((Transform::from_translation(o).looking_at(to, Vec3::Y), 0.80));
        }
        "scorticato" => {
            let c = vec3(0.0, 0.62, 1.0);
            let (o, to, fov) = match f {
                ..=48 => (vec3(-2.0, 0.75, 2.7), c, 0.72),
                49..=54 => (vec3(0.0, 0.10, 3.2), c, 0.72),
                55..=60 => (vec3(3.3, 0.25, 0.0), c, 0.72),
                61..=66 => (vec3(1.0, 2.9, -1.6), c, 0.72),
                _ => (vec3(0.35, 0.12, 1.55), c + vec3(0.0, -0.02, 0.4), 0.72),
            };
            l.fixed = Some((Transform::from_translation(c + o).looking_at(to, Vec3::Y), fov));
        }
        "corsa" => {
            if let Some(e) = v.sim.pack.first() {
                let c = e.pos + Vec3::Y * 0.6;
                l.fixed = Some((Transform::from_translation(c + vec3(3.2, 0.7, 1.6)).looking_at(c, Vec3::Y), 0.8));
            }
        }
        "moncone" => {
            if let Some(e) = v.sim.pack.first() {
                let c = e.pos + Vec3::Y * 0.5;
                l.fixed = Some((Transform::from_translation(c + vec3(-2.6, 0.6, 2.2)).looking_at(c, Vec3::Y), 0.8));
                if let Some(b) = e.part(Bit::Low(0)).filter(|_| e.leg(0) > 0.9) {
                    target = b.pose.transform_point(vec3(0.0, -0.35, 0.0));
                    fire = f > 40;
                }
            }
        }
        "centinaia" => {
            let p = v.sim.players[0].pos;
            let at =
                Transform::from_translation(p + vec3(7.0, 12.0, 13.0)).looking_at(p + vec3(0.0, 0.0, -1.5), Vec3::Y);
            l.fixed = Some((at, 1.0));
            // conta come si dispongono, non il rosso ai bordi
            (v.sim.players[0].hp, v.sim.players[0].since_hurt) = (100.0, 9.0);
            v.sim.calm = 9.0;
        }
        "scala" => {
            let eye = l.orda_way.unwrap_or_default();
            let spot = *l.eye.get_or_insert(v.sim.players[0].pos);
            v.sim.calm = 9.0;
            let me = &mut v.sim.players[0];
            (me.hp, me.kit.endless) = (me.hp.max(40.0), true);
            // resta lassù: se lo spingono di sotto si rimette al suo posto
            if me.pos.distance(spot) > 1.2 {
                (me.pos, me.vel) = (spot, Vec3::ZERO);
            }
            let p = me.pos;
            let f = if brisk() { f * 2 } else { f };
            // largo mentre arrivano, poi si stringe su chi sale
            let u = ((f as f32 - 130.0) / 170.0).clamp(0.0, 1.0);
            let u = u * u * (3.0 - 2.0 * u);
            let from = eye.lerp(spot + (eye - spot) * if nest() == 1 { 0.78 } else { 0.55 }, u);
            let look = spot - Vec3::Y * (spot.y - eye.y).max(2.0) * if nest() == 1 { 0.32 } else { 0.45 - 0.05 * u };
            l.fixed = Some((Transform::from_translation(from).looking_at(look, Vec3::Y), 1.0));
            let foes = v.sim.pack.iter().map(|e| (e.center(), e.grip.wall())).chain(v.sim.fleas.iter().map(|e| (e.center(), false)));
            // prima li lascia salire, poi stacca dalla parete chi è più vicino
            let near = foes.filter(|q| f > 420 && (q.1 || q.0.distance(p) < 4.0)).map(|q| q.0);
            arm = Arm::Boiler;
            target = p + (eye - p).with_y(0.0).normalize_or(Vec3::X) * 9.0 - Vec3::Y * 3.0;
            if let Some(q) = near.min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))) {
                target = l.orda.unwrap_or(q).lerp(q, 0.12);
                l.orda = Some(target);
                fire = target.distance(q) < 1.2;
            }
        }
        "otre" => {
            let p = v.sim.players[0].pos;
            let ahead = Quat::from_rotation_y(v.sim.players[0].yaw) * Vec3::NEG_Z;
            let ahead = l.orda_way.get_or_insert(ahead).to_owned();
            v.sim.calm = 9.0;
            v.sim.players[0].hp = v.sim.players[0].hp.max(40.0);
            // il primo cade in volo; il secondo lo si lascia andare
            if v.sim.otri.is_empty() && v.sim.stirred == 0 {
                l.orda_from += 1;
                if l.orda_from == 70 {
                    v.sim.spawn_otre(p + ahead * 8.0, Mode::Fight);
                    v.sim.otri[0].pos.y += 12.0;
                    v.sim.otri[0].act = Act::Buzz(1.5);
                }
            }
            // da dietro le spalle, voltandosi con chi gira in cielo o vola via
            let seen = v.sim.otri.first().map(|o| (o.center() - p).with_y(0.0)).filter(|d| d.length() > 3.0);
            let was = l.eye.unwrap_or(ahead);
            let dir = was.lerp(seen.map_or(was, Vec3::normalize), 0.05).normalize_or(ahead);
            l.eye = Some(dir);
            let mut at = Transform::from_translation(p - dir * 16.0 + dir.cross(Vec3::Y) * 3.0 + Vec3::Y * 4.5);
            let look = p + dir * 10.0 + Vec3::Y * 8.5;
            let mut look = look;
            if f % 60 == 0 && f > 1200 {
                let near = |r: f32| {
                    let all = v.sim.pack.iter().map(|e| e.pos).chain(v.sim.fleas.iter().map(|e| e.pos));
                    all.filter(|q| q.distance(p) < r).count()
                };
                println!("ORDA {f}: entro 12 m {}, 25 m {}, vivi {}, vita {:.0}", near(12.0), near(25.0), near(999.0), v.sim.players[0].hp);
            }
            if f > 2000 {
                // l'orda arriva da ogni parte: dall'alto, con chi gioca al centro
                (at, look) = (Transform::from_translation(p - ahead * 10.5 + Vec3::Y * 8.5), p + ahead * 2.0);
            }
            l.fixed = Some((at.looking_at(look, Vec3::Y), 1.0));
            let eye = p + Vec3::Y * 1.62;
            target = p + ahead * 12.0 + Vec3::Y * 1.6;
            arm = Arm::Boiler;
            if let Some(o) = v.sim.otri.first() {
                target = o.center() + o.vel * 0.02;
                fire = l.orda_from < 70 && matches!(o.act, Act::Flee(_)) && o.t > 3.2;
            } else {
                let foes = v.sim.pack.iter().map(|e| e.center()).chain(v.sim.fleas.iter().map(|e| e.center()));
                let near = foes.min_by(|a, b| a.distance(eye).total_cmp(&b.distance(eye)));
                if let Some(near) = near.filter(|n| n.distance(eye) < 30.0) {
                    target = l.orda.unwrap_or(near).lerp(near, 0.09);
                    l.orda = Some(target);
                    fire = target.distance(near) < 2.0;
                }
            }
        }
        "aquilone" => {
            use crate::sim::kiting::Act;
            let p = v.sim.players[0].pos;
            (v.sim.calm, v.sim.due) = (9.0, vec![]);
            arm = Arm::Boiler;
            let phase = l.orda_from;
            let eye = p + Vec3::Y * 1.62;
            let sim = &mut v.sim;
            if let Some(k) = sim.kites.first_mut() {
                target = k.pos;
                let next = match phase {
                    // prima lo si guarda girare
                    0 => f > 520,
                    // tira: ci si butta di lato appena parte
                    1 => {
                        if matches!(k.act, Act::Throw(_)) {
                            (mv, dash) = (vec2(1.0, 0.0), k.t < 0.04);
                        }
                        k.act == Act::Wind && k.t > 0.7
                    }
                    // fermi: aggancia, trascina, e dopo un po' gli si taglia il tendine
                    2 => {
                        if matches!(k.act, Act::Hook(_)) && k.t > 3.3 {
                            target = k.on_line(0.45);
                            fire = true;
                        }
                        k.act == Act::Reel
                    }
                    3 => k.act == Act::Circle && k.t > 0.4,
                    4 => {
                        let n = (f / 7) as usize;
                        target = k.on_skin(n % 4, 0.55 + 0.1 * (n / 4 % 4) as f32, (0.15 + 0.31 * (n / 4) as f32).fract()) + k.vel * 0.02;
                        fire = true;
                        k.lift() < 0.80
                    }
                    5 => {
                        k.pos.y < sim.soil.at(k.pos) + 10.3 && f % 90 == 0
                    }
                    6 => {
                        target = k.on_wing(0, 0.35) + k.vel * 0.02;
                        fire = true;
                        matches!(k.act, Act::Fall)
                    }
                    7 => k.grounded() && k.t > 5.0,
                    _ => {
                        fire = true;
                        false
                    }
                };
                l.orda_from += next as u32;
                // si decide qui quando può tirare
                match (phase, k.act) {
                    (1, Act::Circle) => k.rest = k.rest.min(0.0),
                    (2, Act::Circle) => k.rest = k.rest.min(0.4),
                    (0 | 3..=6, Act::Circle) => k.rest = 9.0,
                    _ => {}
                }
                let d = (k.pos - p).with_y(0.0).normalize_or(Vec3::Z);
                let was = l.eye.unwrap_or(d);
                let dir = was.lerp(d, 0.06).normalize_or(d);
                l.eye = Some(dir);
                let side = dir.cross(Vec3::Y);
                // da vicino mentre prende la mira, e mentre l'artiglio fa girare il rocchetto
                let close = match k.act {
                    Act::Aim => Some((k.pos + (eye - k.pos).normalize() * 3.6 + side * 3.0 - Vec3::Y * 0.9, k.pos - Vec3::Y * 0.3)),
                    Act::Hook(_) if (1.0..2.6).contains(&k.t) => {
                        Some((k.pos + (eye - k.pos).normalize() * 2.0 + side * 3.0 - Vec3::Y * 1.3, k.pos - Vec3::Y * 0.35))
                    }
                    _ => None,
                };
                let far = p - dir * 8.5 + side * 2.6 + Vec3::Y * 1.3;
                let far = far.with_y(far.y.max(sim.soil.at(far) + 1.0));
                // da lontano lo sguardo gli resta indietro: se lo seguisse esatto, sembrerebbe fermo
                let look = l.orda.unwrap_or(k.pos).lerp(k.pos, if phase == 0 && f < 290 { 0.07 } else { 0.16 });
                l.orda = Some(look);
                // quando si guarda come reagisce ai colpi, gli si va sotto; a terra gli si sta di lato
                let near = look - dir * 10.5 + side * 5.0 - Vec3::Y * if k.grounded() { 0.0 } else { 3.0 };
                let near = near.with_y(near.y.max(sim.soil.at(near) + 1.5));
                let plain = if phase > 3 || phase == 0 && f > 290 { (near, look, 0.80) } else { (far, far + (p + Vec3::Y * 1.2 - far).normalize() + (look - far).normalize(), 0.66) };
                let (at, to, wide) = close.map_or(plain, |c| (c.0, c.1, 0.85));
                l.fixed = Some((Transform::from_translation(at).looking_at(to, Vec3::Y), wide));
                if f % 30 == 0 {
                    println!("AQUILONE {f}: fase {phase} {:?} {:?} a {:.1} m, quota {:.1}, regge {:.2}, vita {:.2}, chi gioca {:.0}", k.act, k.air, k.pos.distance(p), k.pos.y - p.y, k.lift(), k.pool, sim.players[0].hp);
                }
            } else if f > 200 && l.orda_from < 100 {
                l.orda_from = 100;
                println!("AQUILONE {f}: morto");
            }
        }
        "macina" => {
            use crate::sim::wheel::Act;
            let p = v.sim.players[0].pos;
            (v.sim.calm, v.sim.due) = (9.0, vec![]);
            v.sim.players[0].hp = v.sim.players[0].hp.max(60.0);
            arm = Arm::Boiler;
            let sim = &mut v.sim;
            if let Some(m) = sim.wheels.first() {
                let d = flat_of(m.pos - p);
                let gap = d.length();
                let side = vec3(m.way.cos(), 0.0, -m.way.sin());
                target = m.pos;
                match m.act {
                    Act::Roll => {
                        // di lato all'ultimo, poi le spara nei fianchi
                        let near = gap < 15.0 && d.dot(vec3(m.way.sin(), 0.0, m.way.cos())) < 0.0;
                        (mv, dash) = if near { (vec2(1.0, 0.0), gap < 9.0) } else { (mv, dash) };
                        let s = if (p - m.pos).dot(side) > 0.0 { 0 } else { 1 };
                        if let Some(n) = (0..3).find(|n| m.knot[*n] > 0.0) {
                            target = m.on_knot(n, s);
                            fire = f > 255 && gap < 32.0;
                        }
                    }
                    Act::Coil | Act::Clamp | Act::Rise if m.rounds > 0 => {
                        target = m.on_cord(0.5);
                        fire = m.act != Act::Coil || m.t > 1.2;
                    }
                    _ => {}
                }
                // la si guarda di lato, abbastanza da tenerci dentro lei e chi gioca
                let calm = matches!(m.act, Act::Burst | Act::Daze | Act::Flip | Act::Seek | Act::Coil | Act::Clamp | Act::Rise | Act::Dying);
                let subject = if calm { m.gut.lerp(m.pos, 0.4) } else { m.pos };
                let look = l.orda.unwrap_or(subject).lerp(subject, 0.10);
                l.orda = Some(look);
                let dir = flat_of(look - p).normalize_or(Vec3::Z);
                let dir = l.eye.unwrap_or(dir).lerp(dir, 0.05).normalize_or(dir);
                l.eye = Some(dir);
                let across = dir.cross(Vec3::Y);
                let (at, to, wide) = if calm {
                    // di fianco alla spina, ferma: si deve vedere tutta, e lo stomaco davanti
                    let (at, to) = *l.still.get_or_insert_with(|| {
                        let s = if (p - m.pos).dot(side) > 0.0 { side } else { -side };
                        let ahead = vec3(m.way.sin(), 0.0, m.way.cos());
                        let c = sim.soil.on(m.pos + ahead * 4.0);
                        (c + s * 21.0 + ahead * 5.0 + Vec3::Y * 8.5, c + Vec3::Y * 0.8)
                    });
                    // poi si stringe attorno allo stomaco
                    let k = if matches!(m.act, Act::Daze | Act::Flip) { 0.0 } else { (l.close + 1.0 / 90.0).min(1.0) };
                    l.close = k;
                    let k = k * k * (3.0 - 2.0 * k);
                    let near = m.gut + (at - m.gut).with_y(0.0).normalize_or(side) * 12.5 + Vec3::Y * 6.0;
                    (at.lerp(near, k), to.lerp(m.gut + Vec3::Y * 1.2, k), 0.85)
                } else {
                    (l.still, l.close) = (None, 0.0);
                    let far = p - dir * 9.0 + across * 3.4 + Vec3::Y * 2.6;
                    (far, far + (p + Vec3::Y * 1.6 - far).normalize() + (look - far).normalize() * 1.4, 0.85)
                };
                let at = at.with_y(at.y.max(sim.soil.at(at) + 1.4));
                l.fixed = Some((Transform::from_translation(at).looking_at(to, Vec3::Y), wide));
                if f % 30 == 0 {
                    println!("MACINA {f}: {:?} {:.1}s a {gap:.1} m, {:.1} m/s, nodi {:?}, teso {:.2}, chi gioca {:.0}", m.act, m.t, m.speed, m.knot, m.sinew, sim.players[0].hp);
                }
            } else if f > 200 && l.orda_from < 100 {
                l.orda_from = 100;
                println!("MACINA {f}: morta");
            }
        }
        "mantice" => {
            use crate::sim::bellows::Act;
            let p = v.sim.players[0].pos;
            (v.sim.calm, v.sim.due) = (9.0, vec![]);
            v.sim.players[0].hp = v.sim.players[0].hp.max(60.0);
            arm = Arm::Boiler;
            let sim = &mut v.sim;
            // `orda_from` conta i respiri: al primo si scappa, al secondo si sgonfia, al terzo un miracolo in gola
            if let Some(m) = sim.bellows.first() {
                let d = flat_of(m.pos - p);
                let gap = d.length();
                // dispari = sta respirando
                if m.act == [Act::Plant, Act::Stalk][l.orda_from as usize % 2] {
                    l.orda_from += 1;
                }
                let turn = l.orda_from.div_ceil(2);
                target = m.gola();
                match (turn, m.act) {
                    // corre via, poi esce di lato quando sta per soffiare
                    (1, Act::Suck) => (mv, dash) = if m.t > 1.2 { (vec2(0.35, -1.0), false) } else { (Vec2::ZERO, false) },
                    (1, Act::Hold) => (mv, dash) = (vec2(1.0, 0.0), m.t > 0.2 && m.t < 0.3),
                    (2, Act::Plant | Act::Suck | Act::Hold) => {
                        let side = if (p - m.pos).dot(m.ahead().cross(Vec3::Y)) > 0.0 { 0 } else { 1 };
                        mv = if m.act == Act::Plant { vec2(1.0, 0.0) } else { vec2(0.0, -1.0) };
                        dash = m.act == Act::Plant && m.t > 0.3 && m.t < 0.36;
                        if let Some(k) = (0..2).find(|k| m.boil[side][*k] > 0.0) {
                            target = m.on_boil(side, k);
                            fire = true;
                        }
                    }
                    // la spallata la vede arrivare e la schiva all'indietro; fra un respiro e l'altro tiene le distanze
                    (_, Act::Slam) => (mv, dash) = (vec2(0.0, -1.0), m.t > 0.5 && m.t < 0.56),
                    // dopo il secondo respiro gli spezza un ginocchio
                    (2, Act::Stalk) if m.wind > 0.8 => {
                        let side = if (p - m.pos).dot(m.ahead().cross(Vec3::Y)) > 0.0 { 0 } else { 1 };
                        if m.knee[side][0] > 0.0 {
                            (target, fire) = (m.on_knee(side, 0), true);
                        }
                        mv = if gap < 13.0 { vec2(0.0, -1.0) } else { mv };
                    }
                    (1.., Act::Stalk) if m.wind < 3.5 && gap < 15.0 => mv = vec2(0.0, -1.0),
                    _ => {}
                }
                let look = l.orda.unwrap_or(m.gola()).lerp(m.gola(), 0.10);
                l.orda = Some(look);
                let dir = flat_of(look - p).normalize_or(Vec3::Z);
                let dir = l.eye.unwrap_or(dir).lerp(dir, 0.05).normalize_or(dir);
                l.eye = Some(dir);
                let across = dir.cross(Vec3::Y);
                let far = p - dir * 8.0 + across * 4.4 + Vec3::Y * 2.8;
                let to = far + (p + Vec3::Y * 1.8 - far).normalize() + (look - far).normalize() * 1.6;
                let far = far.with_y(far.y.max(sim.soil.at(far) + 1.4));
                l.fixed = Some((Transform::from_translation(far).looking_at(to, Vec3::Y), 0.85));
                // finché cammina lo si guarda di fianco, dal basso; e di fianco quando muore
                let side = m.ahead().cross(Vec3::Y);
                if turn == 0 || m.act == Act::Dying {
                    let at = m.pos - side * 13.5 + m.ahead() * if turn == 0 { 5.0 } else { 8.5 };
                    let at = at.with_y(sim.soil.at(at) + 2.2);
                    let at = Transform::from_translation(at).looking_at(m.pos + Vec3::Y * 4.4 + m.ahead() * 0.8, Vec3::Y);
                    l.fixed = Some((at, 0.85));
                }
                if std::env::args().any(|a| a == "--respiro") {
                    let at = m.pos - side * 11.5 + m.ahead() * (1.5 + 0.004 * f as f32);
                    let at = at.with_y(sim.soil.at(at) + 5.2);
                    l.fixed = Some((Transform::from_translation(at).looking_at(m.pos + Vec3::Y * 5.2 + m.ahead() * 0.2, Vec3::Y), 0.80));
                }
                if f % 30 == 0 {
                    println!("MANTICE {f}: respiro {turn} {:?} {:.1}s a {gap:.1} m, {:.1} m/s, pustole {:?}, vita {:.2}, ingoiati {}, chi gioca {:.0}", m.act, m.t, m.speed, m.boil, m.pool, m.eaten, sim.players[0].hp);
                }
                // `--morte`: solo quella, subito
                let soon = std::env::args().any(|a| a == "--morte") && (f == 30 || f == 75);
                if soon || turn == 3 && m.act == Act::Suck && m.t > 2.0 {
                    let (id, at) = (m.id, m.gola());
                    let foe = sim.foes().into_iter().find(|f| f.id == id);
                    sim.ev.push(crate::sim::Ev::Bolt(at));
                    foe.into_iter().for_each(|f| sim.strike_down(f));
                }
            } else if f > 200 && l.orda_from < 100 {
                l.orda_from = 100;
                println!("MANTICE {f}: morto");
            }
        }
        "pustola" => {
            if let Some(o) = v.sim.otri.first_mut() {
                (o.full, o.vel) = ((f / 30).saturating_sub(1) as f32 / 4.0, Vec3::ZERO);
                let c = o.center();
                l.fixed = Some((Transform::from_translation(c + vec3(0.9, 0.1, 2.1)).looking_at(c - Vec3::Y * 0.25, Vec3::Y), 0.8));
            }
        }
        "bomba" => {
            let p = v.sim.players[0].pos;
            let c = vec3(-3.0, 0.0, 10.0);
            v.sim.calm = 9.0;
            // dal basso: chi cade dal cielo si deve vedere arrivare
            let at = Transform::from_translation(c + vec3(8.0, 6.0, 21.0));
            l.fixed = Some((at.looking_at(c + vec3(0.0, 9.0, 0.0), Vec3::Y), 1.0));
            target = p + vec3(0.0, 1.6, -10.0);
            arm = Arm::Boiler;
            if v.sim.otri.is_empty() {
                l.orda_from += 1;
                if l.orda_from == 80 {
                    // il secondo: abbattuto quando è già gonfio, in mezzo ai suoi
                    v.sim.spawn_otre(vec3(-3.0, 0.0, 3.5), Mode::Fight);
                    v.sim.otri[0].pos.y += 12.0;
                    v.sim.otri[0].act = Act::Buzz(1.9);
                }
            }
            let second = l.orda_from >= 80;
            if let Some(o) = v.sim.otri.first() {
                target = o.center() + o.vel * 0.02;
                // il primo lo schiva di lato all'ultimo; il secondo lo scoppia prima che parta
                let dive = matches!(o.act, Act::Dive(_));
                (mv, dash) = if dive && !second { (vec2(1.0, 0.0), true) } else { (mv, dash) };
                fire = second && o.act == Act::Swell && o.t > 1.1;
                if second && o.act == Act::Swell && l.orda.is_none() {
                    l.orda = Some(o.pos);
                    let at = v.sim.soil.on(o.pos);
                    for k in 0..7 {
                        let a = k as f32 * 0.9;
                        v.sim.spawn_flea(at + vec3(a.cos(), 0.0, a.sin()) * 1.3, a, Mode::Fight);
                    }
                }
            }
        }
        "sterminio" => {
            let p = v.sim.players[0].pos;
            let foes = v.sim.pack.iter().map(|e| e.center()).chain(v.sim.fleas.iter().map(|e| e.center()));
            let foes: Vec<Vec3> = foes.collect();
            let eye = p + Vec3::Y * 1.62;
            let mut near = foes.iter().copied().min_by(|a, b| a.distance(eye).total_cmp(&b.distance(eye)));
            arm = Arm::KIT[nest().min(2)];
            if arm == Arm::Scraper {
                // prima una raffica di colpi leggeri, poi la carica nel mucchio finché dura il fiato
                let beat = f % 400;
                fire = (30..130).contains(&beat);
                heavy = beat > 136;
                mv = if fire { Vec2::Y } else { Vec2::ZERO };
                let close: Vec<Vec3> = foes.iter().copied().filter(|c| c.distance(p) < 12.0).collect();
                if heavy && !close.is_empty() {
                    near = Some(close.iter().sum::<Vec3>() / close.len() as f32);
                }
            } else {
                mv = vec2(0.6 * (f as f32 * 0.012).sin().signum(), -0.6);
                // circondato e in rosso: sfiata
                let close = foes.iter().filter(|c| c.distance(eye) < 4.0).count();
                reload = arm == Arm::Boiler && v.sim.players[0].kit.press > 0.85 && close > 5;
                // spara nel mucchio che ha davanti, non a chi ha tra i piedi
                let ahead = |c: &&Vec3| {
                    let d = **c - eye;
                    -d.z > 0.75 * d.with_y(0.0).length()
                };
                let far = |c: &Vec3| (c.distance(eye) - 6.0).abs();
                near = foes.iter().filter(ahead).copied().min_by(|a, b| far(a).total_cmp(&far(b))).or(near);
            }
            if let Some(near) = near {
                // la carica va dritta: la direzione è quella che aveva partendo
                let to = l.orda.unwrap_or(near);
                let on = v.sim.players[0].kit.push.is_some();
                target = if on { p + (to - p).with_y(0.0).normalize_or(Vec3::NEG_Z) * 9.0 } else { to.lerp(near, 0.10) };
                l.orda = Some(target);
                if arm != Arm::Scraper {
                    fire = f > 30 && target.distance(near) < 3.0 && (arm == Arm::Boiler || f % 6 < 3);
                }
            }
            // di spalle e dall'alto: si deve vedere la folla che cade
            let eye = Transform::from_translation(p + vec3(2.4, 4.6, 6.6));
            l.fixed = Some((eye.looking_at(p + vec3(0.0, 0.2, -4.6), Vec3::Y), 1.0));
            (v.sim.players[0].hp, v.sim.players[0].since_hurt) = (100.0, 9.0);
            v.sim.calm = 9.0;
        }
        "orda" => {
            // chi gioca spara al più vicino con mano umana, si sposta di lato e ricarica da solo quando è a secco
            let eye = v.sim.players[0].pos + Vec3::Y * 1.62;
            let foes = v.sim.pack.iter().map(|e| e.center()).chain(v.sim.fleas.iter().map(|e| e.center()));
            if let Some(near) = foes.min_by(|a, b| a.distance(eye).total_cmp(&b.distance(eye))) {
                let to = l.orda.unwrap_or(near);
                target = to.lerp(near, 0.07);
                l.orda = Some(target);
                fire = f > 110 && target.distance(near) < 2.0;
            }
            arm = Arm::Boiler;
            mv = vec2(0.6 * (f as f32 * 0.008).sin().signum(), 0.0);
            v.sim.calm = 9.0;
        }
        "scatto" | "scatto-fuori" => {
            let p = v.sim.players[0].pos;
            arm = Arm::Boiler;
            // avanti dove si guarda, di lato e indietro coi tasti, poi in alto
            target = p + match f {
                400..=600 => vec3(0.0, 12.0, -12.0),
                _ => vec3(0.0, 1.5, -12.0),
            };
            v.sim.players[0].hp = 100.0;
            dash = matches!(f, 48 | 100 | 152 | 436 | 488);
            mv = match f {
                48..=80 | 436..=500 => Vec2::Y,
                96..=130 => Vec2::X,
                148..=175 => Vec2::NEG_Y,
                _ => Vec2::ZERO,
            };
            if s.name == "scatto-fuori" {
                let (at, to) = if f < 400 { (vec3(15.0, 7.0, 8.0), vec3(1.0, 0.5, 0.0)) } else { (p.with_y(0.0) + vec3(17.0, 6.0, 4.0), p.with_y(4.5)) };
                l.fixed = Some((Transform::from_translation(at).looking_at(to, Vec3::Y), 1.05));
            }
        }
        "caccia" | "feriti" | "sassata" => {
            let p = v.sim.players[0].pos;
            let at = Transform::from_translation(p + vec3(5.0, 7.5, 7.5)).looking_at(p + vec3(0.4, 0.0, -3.4), Vec3::Y);
            l.fixed = Some((at, 0.95));
            v.sim.players[0].hp = 100.0;
            target = p + vec3(0.0, 0.8, -10.0);
            if s.name == "feriti" && (100..260).contains(&f) && f % 5 == 0 {
                // uno perde due zampe dello stesso lato, un altro quasi tutta la carne; il terzo resta intero
                let next = v.sim.pack.iter().enumerate().find_map(|(i, e)| match i {
                    0 => [0, 2].into_iter().find(|&k| e.leg(k) > 0.6).map(|k| (i, Bit::Low(k), -0.3, e.pos)),
                    1 if e.pool > 0.4 => Some((i, Bit::Body, 0.0, e.pos)),
                    _ => None,
                });
                if let Some((i, bit, y, at)) = next {
                    v.sim.test_wound(i, bit, vec3(0.0, y, 0.0), (at - p).normalize(), &BURST);
                }
            }
            if s.name == "sassata" {
                // dopo l'avviso gli va incontro lo stesso
                let base = vec3(-3.0, 0.0, 12.0);
                let at = Transform::from_translation(base + vec3(6.0, 6.5, 5.0))
                    .looking_at(base + vec3(0.6, 0.3, -5.5), Vec3::Y);
                l.fixed = Some((at, 0.95));
                mv = if (150..290).contains(&f) { Vec2::Y } else { Vec2::ZERO };
            }
        }
        "mucchio" => {
            l.fixed = Some((Transform::from_xyz(3.4, 1.7, 1.2).looking_at(vec3(0.0, 0.35, -4.6), Vec3::Y), 0.85));
            arm = Arm::Slug;
            v.sim.players[0].hp = 100.0;
            if f < 780 && f % 14 == 1 {
                let x = ((f / 14 % 5) as f32 - 2.0) * 0.4;
                v.sim.spawn_flayed(vec3(x, 0.0, -13.0), std::f32::consts::PI, Mode::Fight);
                v.sim.pack.last_mut().unwrap().pool = 0.02;
                v.sim.rouse();
            }
            let near = v.sim.pack.iter().map(|k| k.center()).filter(|c| c.z > -6.2).max_by(|a, b| a.z.total_cmp(&b.z));
            // qui conta la carne, non l'arma: un colpo a fotogramma
            v.sim.players[0].cd = 0.0;
            fire = near.is_some();
            target = near.unwrap_or(vec3(0.0, 0.6, -6.0));
        }
        "branco" => {
            let p = v.sim.players[0].pos;
            l.fixed = Some((
                Transform::from_translation(p + vec3(-2.6, 1.5, 3.0)).looking_at(p + vec3(1.6, 0.4, -4.0), Vec3::Y),
                0.95,
            ));
            if let Some(e) = v.sim.pack.iter().min_by(|a, b| a.pos.z.total_cmp(&b.pos.z).reverse()) {
                target = e.center();
                fire = f > 40;
                arm = if f % 80 < 40 { Arm::Slug } else { Arm::Burst };
            }
        }
        "pulce" => {
            let c = vec3(0.0, 0.34, 1.0);
            let (o, to, fov) = match f {
                ..=48 => (vec3(-0.75, 0.30, 0.95), c, 0.72),
                49..=54 => (vec3(0.0, 0.02, 1.2), c, 0.72),
                55..=60 => (vec3(1.2, 0.05, 0.0), c, 0.72),
                61..=66 => (vec3(0.7, 0.55, -0.9), c, 0.72),
                _ => (vec3(-2.2, 0.9, 3.6), c + Vec3::Y * 0.5, 0.72),
            };
            l.fixed = Some((Transform::from_translation(c + o).looking_at(to, Vec3::Y), fov));
        }
        "sciame" => {
            let p = v.sim.players[0].pos;
            let o = vec3(-3.2, 3.4, 5.0);
            l.fixed = Some((Transform::from_translation(p + o).looking_at(p + vec3(0.0, 0.3, -1.0), Vec3::Y), 0.95));
            if let Some(e) = v.sim.fleas.iter().min_by(|a, b| a.pos.distance(p).total_cmp(&b.pos.distance(p))) {
                target = e.center();
                fire = f > 300;
            }
        }
        "palo" => {
            if let Some(m) = v.sim.marks().next() {
                let side = (v.sim.players[0].pos - m.at).normalize_or(Vec3::Z);
                let o = side * 2.3 + side.cross(Vec3::Y) * 0.8 + Vec3::Y * 0.75;
                l.fixed = Some((Transform::from_translation(m.at + o).looking_at(m.at + Vec3::Y * 0.6, Vec3::Y), 0.9));
            }
        }
        "rito" => {
            if let Some(m) = v.sim.marks().next() {
                let p = v.sim.players[0].pos;
                let side = (p - m.at).normalize_or(Vec3::Z);
                let o = side * 5.2 + side.cross(Vec3::Y) * 1.6 + Vec3::Y * 2.7;
                l.fixed = Some((Transform::from_translation(m.at + o).looking_at(m.at + Vec3::Y * 0.7, Vec3::Y), 0.95));
            }
        }
        "portale" | "scoppio" => {
            let p = v.sim.players[0].pos;
            let to = vec3(-10.0, 1.2, 1.0);
            let o = if s.name == "portale" { vec3(-2.4, 0.4, -2.2) } else { vec3(-1.6, 0.2, -3.0) };
            l.fixed = Some((Transform::from_translation(p + o + Vec3::Y).looking_at(to, Vec3::Y), 0.95));
            if let Some(q) = v.sim.portals.first() {
                target = q.mid();
            }
            if s.name == "scoppio" && (f == 30 || f == 33) {
                let mut out = Out::default();
                v.sim.blast(vec3(-10.7, 2.3, 1.3), &mut out);
                v.sim.ev.append(&mut out.ev);
            }
        }
        "rigattiere" => {
            let c = vec3(0.0, 0.85, 0.6);
            let (o, to, fov) = match f {
                ..=48 => (vec3(-2.9, 0.9, 3.6), c, 0.80),
                49..=54 => (vec3(0.0, 0.2, 4.4), c, 0.80),
                55..=60 => (vec3(4.6, 0.3, -0.4), c, 0.80),
                61..=66 => (vec3(1.7, 3.6, -2.8), c, 0.80),
                67..=72 => (vec3(-2.4, 1.6, -3.8), c, 0.80),
                _ => (vec3(0.9, 1.3, -1.6), vec3(0.0, 1.0, 0.0), 0.70),
            };
            l.fixed = Some((Transform::from_translation(c + o).looking_at(to, Vec3::Y), fov));
        }
        "raccolta" => {
            if let Some(h) = v.sim.hoard.first() {
                let c = h.pos + Vec3::Y * 0.9;
                let to = c.with_x(c.x * 0.97);
                l.fixed = Some((Transform::from_translation(c + vec3(4.4, 1.5, 4.2)).looking_at(to, Vec3::Y), 0.85));
            }
        }
        "corazza" => {
            if let Some(h) = v.sim.hoard.first() {
                let c = h.pos + Vec3::Y * 0.95 - h.forward() * 0.5;
                let r = Quat::from_rotation_y(h.yaw);
                let o = match f {
                    ..=48 => vec3(-3.2, 1.0, -4.2),
                    49..=54 => vec3(0.0, 0.3, -5.6),
                    55..=60 => vec3(5.4, 0.4, 0.2),
                    61..=66 => vec3(1.6, 4.4, 3.2),
                    _ => vec3(3.6, 1.2, -4.0),
                };
                l.fixed = Some((Transform::from_translation(c + r * o).looking_at(c, Vec3::Y), 0.85));
                // prima il fuoco, poi colpi pieni, poi l'esplosivo
                if f > 76 && f % 3 == 0 {
                    let d = -(r * vec3(3.6, 1.2, -4.0)).normalize();
                    let w = f as f32 * 0.7;
                    let from = c - d * 4.0 + vec3(w.sin() * 0.5, 0.2 + w.cos() * 0.35, 0.0);
                    if f < 140 {
                        v.sim.test_shot(from, d, &FLAME);
                    } else if f % 9 == 0 && f < 210 {
                        v.sim.test_shot(from, d, &SLUG);
                    }
                }
            }
        }
        _ => {}
    }
    let o = l.cam.translation;
    let d = (target - o).normalize_or(Vec3::NEG_Z);
    l.yaw = (-d.x).atan2(-d.z);
    l.pitch = d.y.asin();
    l.recoil = 0.0;
    l.arm = arm;
    l.cmd = Input { aim, fire, heavy, dash, reload, halo, mv, sprint, jump, turn: turns, ..default() };
}

/// Cosa ha deciso ognuno, con il punto dello schermo in cui sta: serve a scriverlo sopra un filmato di prova.
/// Un mondo con chi gioca in cima a qualcosa e un branco che parte da sotto; e da dove guardarlo.
fn heights(which: usize) -> (Sim, Vec3) {
    use crate::sim::flora::Kind;
    use crate::sim::mind::Mind;
    let zone = zone();
    let plan = zone.plan();
    let stop = std::sync::atomic::AtomicBool::new(false);
    let foul = |p: Vec2| zone.nests.iter().map(|n| n.at.distance(p)).fold(f32::MAX, f32::min);
    let good = |k: Kind| match which {
        0 => matches!(k, Kind::House(_) if k.home().unwrap().fall.is_none()),
        1 => matches!(k, Kind::Bale),
        2 => matches!(k, Kind::Elder | Kind::Beech),
        _ => matches!(k, Kind::Church(_)),
    };
    let far = plan.items.iter().filter(|i| good(i.kind) && gloom::depth(i.at) < -70.0);
    let mut far: Vec<Vec2> = far.map(|i| i.at).collect();
    far.sort_by(|a, b| foul(*b).min(150.0).total_cmp(&foul(*a).min(150.0)));
    let mut sim = Sim::shift(zone, 1, &stop).unwrap();
    if let Some(s) = &mut sim.shift {
        (s.next, s.camps) = (1.0e9, vec![true; s.camps.len()]);
    }
    let round = |k: usize| Quat::from_rotation_y(k as f32 * 0.2618) * Vec3::X;
    // il posto più alto della struttura dove si sta in piedi, e il lato da cui si vede tutta
    let scout = |c: Vec2| {
        let mid = vec3(c.x, 0.0, c.y);
        let mut top = sim.soil.on(mid);
        for i in 0..30 * 30 {
            let q = mid + vec3((i % 30) as f32 - 15.0, 0.0, (i / 30) as f32 - 15.0) * 0.4;
            let g = sim.soil.at(q);
            let y = sim.props.near(q, 0.3).filter_map(|p| p.floor(q.with_y(g), 0.3, 0.0, 40.0)).fold(g, f32::max);
            if y > top.y + 0.3 {
                top = q.with_y(y);
            }
        }
        let tall = top.y - sim.soil.at(top);
        let back = 9.0 + tall * 1.1;
        let see = |k: usize| {
            let eye = sim.soil.on(top + round(k) * back) + Vec3::Y * (1.8 + tall * 0.30);
            let clear = |to: Vec3| (sim.raycast(eye, (to - eye).normalize(), eye.distance(to)).0 / eye.distance(to)).min(1.0);
            let mut all = clear(top + Vec3::Y * 1.2) * 3.0;
            for h in 1..4 {
                all += clear(top.with_y(top.y - tall * 0.2 * h as f32) + round(k) * 4.5);
            }
            (all, eye)
        };
        let best = (0..24).map(see).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        (best.0, top, best.1)
    };
    let (_, top, eye) = far.iter().take(24).map(|c| scout(*c)).max_by(|a, b| a.0.total_cmp(&b.0)).expect("una struttura");
    let (mut top, mut eye) = (top, eye);
    if which == 1 {
        let c = vec2(top.x, top.z);
        sim.quarry(c, 11.0, 8.5);
        let d = round(3);
        // sul ciglio, dove si vede
        let mid = vec3(c.x, 0.0, c.y);
        let level = sim.soil.at(mid - d * 18.0);
        let r = (80..180).map(|k| k as f32 * 0.1).find(|r| sim.soil.at(mid - d * *r) > level - 0.25).unwrap_or(15.0);
        top = sim.soil.on(mid - d * (r + 0.2));
        eye = sim.soil.on(vec3(c.x, 0.0, c.y) + d * 5.0) + Vec3::Y * 3.6;
    }
    (sim.pack, sim.fleas) = (vec![], vec![]);
    let d = (eye - top).with_y(0.0).normalize();
    for k in 0..36 {
        let a = (k as f32 * 0.618).fract() * 2.0 - 1.0;
        let r = if which == 1 { 9.0 } else { top.distance(eye) * 0.9 } + (k % 6) as f32 * 1.3;
        let at = sim.soil.on(top + Quat::from_rotation_y(a * 1.3) * d * r);
        if k < 9 {
            sim.spawn_flayed(at, 0.0, Mode::Fight);
            sim.pack.last_mut().unwrap().mind = Mind::sent();
        } else {
            let i = sim.spawn_flea(at, 0.0, Mode::Fight);
            sim.fleas[i].mind = Mind::sent();
        }
    }
    let p = &mut sim.players[0];
    (p.pos, p.prev, p.drop, p.vel) = (top, top, false, Vec3::ZERO);
    println!("SCALA chi gioca in {top}, occhio in {eye}");
    (sim, eye)
}
fn tell(s: Res<Script>, v: Res<View>, cam: Single<(&Camera, &GlobalTransform), With<super::Cam>>) {
    use crate::sim::mind::{Mind, Mood, Plan};
    use crate::sim::{flayed, flea, hoarder};
    if !matches!(s.name.as_str(), "caccia" | "feriti" | "sassata" | "orda" | "centinaia" | "sterminio" | "otre" | "bomba") || !s.shots.contains(&s.frame)
    {
        return;
    }
    let plan = |m: &Mind| match (m.mood, m.plan) {
        (Mood::Calm, _) => "tranquillo",
        (Mood::Alert, _) => "ti ha notato",
        (Mood::Hunt, _) | (_, Plan::Charge) => "ATTACCA",
        (_, Plan::Circle) => "gira attorno",
        (_, Plan::Feint) => "finta",
        (_, Plan::Lurk) => "in agguato",
    };
    let mut all: Vec<(Vec3, String)> = vec![];
    for e in &v.sim.pack {
        let hurt = if e.mad() {
            ", furioso"
        } else if e.legs() < 0.8 {
            ", zoppo"
        } else {
            ""
        };
        let word = if e.act == flayed::Act::Alarm { "CHIAMA GLI ALTRI" } else { plan(&e.mind) };
        all.push((e.center() + Vec3::Y * 1.0, format!("{word}{hurt}")));
    }
    for e in &v.sim.fleas {
        let word = if e.act == flea::Act::Alarm {
            "CHIAMA LE ALTRE"
        } else if e.biting() {
            "ATTACCA"
        } else {
            plan(&e.mind)
        };
        all.push((e.center() + Vec3::Y * 0.6, word.into()));
    }
    for e in &v.sim.otri {
        let word = match e.act {
            Act::Float => "tranquillo",
            Act::Buzz(_) => "ti gira attorno",
            Act::Swell => "SI GONFIA",
            Act::Flee(_) => "CHIAMA IL NIDO",
            Act::Dive(_) => "ATTACCA",
        };
        all.push((e.center() + Vec3::Y * 0.7, word.into()));
    }
    for e in &v.sim.hoard {
        let word = match e.act {
            hoarder::Act::Warn => "AVVERTE",
            hoarder::Act::Hurl(_) => "SCAGLIA UN PEZZO",
            _ if e.mind.mood == Mood::Hunt => "viene avanti",
            _ => plan(&e.mind),
        };
        all.push((e.center() + Vec3::Y * 1.9, word.into()));
    }
    let path = format!("{}/etichette.txt", s.dir);
    let Ok(mut out) = std::fs::OpenOptions::new().create(true).append(true).open(path) else { return };
    for (at, word) in all {
        if let Ok(p) = cam.0.world_to_viewport(cam.1, at) {
            _ = std::io::Write::write_fmt(&mut out, format_args!("{:03}\t{:.0}\t{:.0}\t{word}\n", s.frame, p.x, p.y));
        }
    }
}

/// Disegna solo i fotogrammi da salvare e quelli appena prima: il resto è simulazione, e costa poco.
fn spare(s: Res<Script>, mut cam: Single<&mut Camera, With<super::Cam>>) {
    // nei filmati i fotogrammi sono fitti: basta quello subito prima
    let run_up = if matches!(s.name.as_str(), "moto" | "scatto" | "scatto-fuori" | "caccia" | "feriti" | "sassata" | "orda" | "centinaia" | "sterminio" | "otre" | "bomba" | "tremolio") { 2 } else { 6 };
    let near = film().is_some_and(|_| (every() == 1 || s.frame % every() as u32 == from() % every() as u32) && s.frame + 8 >= from())
        || s.frame < 5
        || film().is_none() && s.shots.iter().any(|k| (s.frame..s.frame + run_up).contains(k));
    if cam.is_active != near {
        cam.is_active = near;
    }
}

/// Si disegna solo ciò che finisce in un'immagine: senza scheda grafica è quasi tutto il tempo che ci vuole.
fn blink(s: Res<Script>, mut cam: Query<&mut Camera, With<super::Cam>>) {
    // servono fotogrammi di fila: i materiali nuovi si preparano, e le luci si distribuiscono guardando quello prima
    let on = s.frame < 20 || s.shots.iter().any(|f| (s.frame..=s.frame + 2).contains(f));
    cam.iter_mut().filter(|c| c.is_active != on).for_each(|mut c| c.is_active = on);
}

/// Con `--conta`: triangoli in vista a ogni fotogramma salvato, per distanza vera e per genere.
#[allow(clippy::type_complexity)]
fn count(
    s: Res<Script>,
    meshes: Res<Assets<Mesh>>,
    seen: Query<(
        &Mesh3d,
        &ViewVisibility,
        Has<MeshMaterial3d<super::skin::Ink>>,
        Has<super::nest::Floor>,
        Has<super::style::Bare>,
        &GlobalTransform,
        Option<&bevy::camera::primitives::Aabb>,
        Has<bevy::camera::visibility::RenderLayers>,
    )>,
    eye: Single<&GlobalTransform, With<super::Cam>>,
    suns: Query<&bevy::camera::visibility::CascadesVisibleEntities>,
) {
    if !*super::mesh::COUNT || !s.shots.contains(&s.frame) {
        return;
    }
    // genere: contorni, terreno, sporco, tutto il resto; distanza: fino a 14, 28, 45 m e oltre
    let mut sums = [[0usize; 4]; 4];
    let mut n = 0;
    for (m, v, ink, floor, bare, at, b, layer) in &seen {
        let Some(m) = meshes.get(&m.0).filter(|_| v.get() && !layer) else { continue };
        let mid = b.map_or(at.translation(), |b| at.transform_point(b.center.into()));
        let d = mid.distance(eye.translation());
        let kind = if ink {
            0
        } else if floor {
            1
        } else if bare {
            2
        } else {
            3
        };
        let ring = [14.0, 28.0, 45.0].iter().filter(|r| d > **r).count();
        sums[kind][ring] += m.indices().map_or(m.count_vertices(), |i| i.len()) / 3;
        n += 1;
    }
    let tris = |m: &Mesh| m.indices().map_or(m.count_vertices(), |i| i.len()) / 3;
    // le ombre ridisegnano la scena una volta per fascia: terreno e tutto il resto
    for fan in suns.iter().flat_map(|s| s.entities.values()) {
        for (k, list) in fan.iter().enumerate() {
            let mut sum = [0usize; 2];
            for e in &list.entities {
                if let Ok((m, _, _, floor, ..)) = seen.get(*e) {
                    sum[!floor as usize] += meshes.get(&m.0).map_or(0, tris);
                }
            }
            eprintln!("  OMBRE fascia {k}: terreno {}k, resto {}k", sum[0] / 1000, sum[1] / 1000);
        }
    }
    let (bytes, held) = meshes.iter().fold((0, 0), |(b, t), (_, m)| (b + m.get_vertex_buffer_size() + tris(m) * 12, t + tris(m)));
    eprintln!("  MESH in memoria {} MB, {}k triangoli", bytes / 1_000_000, held / 1000);
    let all: usize = sums.iter().flatten().sum();
    eprintln!("CONTA {}: {n} pezzi, {}k triangoli", s.frame, all / 1000);
    for (name, r) in ["contorni", "terreno", "sporco", "resto"].iter().zip(sums) {
        eprintln!("  {name}: {:?}k", r.map(|x| x / 1000));
    }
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

/// Dove guarda chi vola cercando cose da sfondare: la rotta con più strutture davanti, lontano da nidi e bordo.
fn pilot(sim: &Sim, at: Vec3, yaw: f32) -> f32 {
    let worth = |a: f32| {
        let dir = vec3(-a.sin(), 0.0, -a.cos());
        let mut sum = -(a - yaw).abs() * 1.2;
        for d in [9.0, 15.0, 21.0, 28.0, 36.0, 45.0] {
            let q = sim.soil.on(at + dir * d) + Vec3::Y * 1.2;
            sum += 0.8 * sim.props.touched(q, 1.2).len().min(2) as f32;
            let nest = sim.nests.iter().any(|n| !n.lone() && n.inside(q) > -12.0);
            sum -= if nest || gloom::depth(vec2(q.x, q.z)) > -40.0 { 6.0 } else { 0.0 };
            // una salita ripida è una rupe
            sum -= (sim.soil.at(q) - at.y - 0.35 * d).max(0.0) * 2.0;
        }
        sum
    };
    (-8..=8).map(|k| yaw + 0.13 * k as f32).max_by(|a, b| worth(*a).total_cmp(&worth(*b))).unwrap()
}
/// Da dove parte: il posto con più strutture sfondabili attorno, tra quelli sparsi per la zona.
fn pad(sim: &Sim) -> Vec3 {
    let spots = (0..400).map(|k| {
        let (r, a) = (60.0 + 0.9 * k as f32, k as f32 * 2.4);
        sim.soil.on(vec3(a.cos() * r, 0.0, a.sin() * r))
    });
    let free = |q: &Vec3| {
        sim.props.touched(*q + Vec3::Y, 2.5).is_empty() && sim.nests.iter().all(|n| n.inside(*q) < -40.0)
    };
    let rich = |q: &Vec3| {
        let way = q.x.atan2(q.z);
        let dir = vec3(-way.sin(), 0.0, -way.cos());
        (2..14).map(|d| sim.props.touched(sim.soil.on(*q + dir * d as f32 * 6.0) + Vec3::Y, 2.0).len().min(2)).sum::<usize>()
    };
    spots.filter(free).max_by_key(rich).unwrap_or(Vec3::ZERO)
}

/// Dove si vede la forma della mappa: dal basso verso la cima più alta, dalla cima verso il nido più vicino, a volo
/// d'uccello, e dalla strada che sale di più.
fn vistas(sim: &Sim, k: usize) -> (Vec3, Vec3) {
    let zone = &sim.shift.as_ref().unwrap().zone;
    let at = |p: Vec2, up: f32| sim.soil.on(vec3(p.x, 0.0, p.y)) + Vec3::Y * up;
    let high = |p: Vec2| at(p, 0.0).y;
    let clear = |p: Vec2, r: f32| sim.props.near(at(p, 1.0), r).all(|w| w.low);
    let all = (0..220 * 220).map(|i| vec2((i % 220) as f32 - 110.0, (i / 220) as f32 - 110.0) * 4.0);
    let best = |f: &dyn Fn(Vec2) -> f32, from: &mut dyn Iterator<Item = Vec2>| from.max_by(|a, b| f(*a).total_cmp(&f(*b))).unwrap();
    let top = best(&high, &mut all.clone().filter(|p| clear(*p, 7.0)));
    let round = |c: Vec2, r: f32| (0..72).map(move |i| c + Vec2::from_angle(i as f32 * 0.0873) * r);
    let foot = best(&|p| -high(p) - if clear(p, 9.0) { 0.0 } else { 60.0 }, &mut round(top, 150.0));
    let nest = zone.nests.iter().map(|n| n.at).min_by(|a, b| a.distance(top).total_cmp(&b.distance(top))).unwrap_or(Vec2::ZERO);
    match k {
        0 => (at(foot, 3.0), at(top, 1.0)),
        1 => (at(top, 3.4), at(nest, 6.0)),
        2 => {
            let from = top + (foot - top).normalize() * 300.0;
            (vec3(from.x, high(top) + 26.0, from.y), at(top, -6.0))
        }
        _ => {
            let road = |p: Vec2| [crate::sim::voxel::mat::TRACK, crate::sim::voxel::mat::COBBLE].contains(&sim.soil.skin(at(p, 0.0)));
            let rise = |p: Vec2| best(&|q| high(q) - high(p) - if road(q) { 0.0 } else { 90.0 }, &mut round(p, 60.0));
            let from = best(&|p| high(rise(p)) - high(p), &mut all.clone().filter(|p| road(*p)).step_by(3));
            (at(from, 3.0), at(rise(from), 2.0))
        }
    }
}

/// Dove guardare per vedere una causa: roccia, conca bagnata, canaletto, riva, strada sul fianco, terrazza o gradoni, soglia di
/// casa, pendio aperto. Restituisce da dove e verso che cosa.
fn footing(sim: &Sim, k: usize) -> (Vec3, Vec3) {
    use crate::sim::flora::Kind;
    let soil = &sim.soil;
    let hard = |p: Vec3| matches!(soil.skin(p), mat::TRACK | mat::COBBLE);
    // dal più adatto: su un po' di pendio, con davanti prato o strada, e la vista libera
    let mut best: Option<(f32, Vec3, Vec3)> = None;
    for p in sim.props.iter() {
        let Some((kind, _)) = Kind::of(&p.body.grid) else { continue };
        let fits = match k % 4 {
            0 | 3 => kind.home().is_some_and(|h| h.fall.is_none()),
            1 => kind == Kind::Oak || kind == Kind::Beech,
            _ => kind == Kind::Drywall,
        };
        let c = p.body.pose.translation;
        if !fits || crate::sim::gloom::depth(c.xz()) > -40.0 {
            continue;
        }
        // un muretto si giudica in fila, non un tratto solo
        let row = if kind == Kind::Drywall {
            sim.props.iter().filter(|o| o.body.pose.translation.distance(c) < 9.5 && Kind::of(&o.body.grid).is_some_and(|k| k.0 == kind)).count() as f32
        } else {
            0.0
        };
        let r = kind.home().map_or(0.3, |h| h.plot.y * 0.5);
        for i in 0..8 {
            let a = i as f32 * std::f32::consts::FRAC_PI_4;
            let d = p.body.pose.rotation * vec3(a.cos(), 0.0, a.sin());
            let to = soil.on(c + d * r);
            let eye = soil.on(c + d * (r + if k < 4 { 3.4 } else { 9.0 }) + d.cross(Vec3::Y) * 1.6);
            let free = (1..10).all(|j| sim.props.probe(soil.on(to.lerp(eye, 0.25 + j as f32 * 0.083)), 0.3, 0.3, 2.5).is_none());
            if !free {
                continue;
            }
            let road = hard(soil.on(c + d * (r + 1.5))) as i32 as f32;
            let score = if k % 4 == 3 { road * 3.0 } else { -road * 3.0 } + row + soil.slope(to).length().min(0.35) * 3.0 - c.length() * 0.0005;
            if best.is_none_or(|b| score > b.0) {
                best = Some((score, eye + Vec3::Y * if k < 4 { 1.7 } else { 2.2 }, to + Vec3::Y * if k < 4 { 0.35 } else { 0.9 }));
            }
        }
    }
    let (_, eye, to) = best.unwrap_or((0.0, Vec3::new(5.0, 3.0, 5.0), Vec3::ZERO));
    (eye, to)
}
fn reasons(sim: &Sim, k: usize) -> (Vec3, Vec3) {
    use crate::sim::soil::HALF;
    let soil = &sim.soil;
    let at = |p: Vec2| soil.on(vec3(p.x, 0.0, p.y));
    let why = |p: Vec2| soil.why(p);
    let clear = |p: Vec2| crate::sim::gloom::depth(p) < -40.0;
    let mean = |p: Vec2, c: usize, r: f32| (0..12).map(|i| why(p + Vec2::from_angle(i as f32 * 2.4) * r * (i as f32 / 12.0).sqrt())[c]).sum::<f32>() / 12.0;
    let score = |p: Vec2| -> f32 {
        let s = soil.slope(at(p).with_y(0.0)).length();
        let skin = soil.skin(at(p));
        match k {
            0 => mean(p, 1, 5.0),
            1 => mean(p, 0, 4.0) - (skin == mat::WATER) as i32 as f32 - s,
            2 => why(p)[0] - 1.5 * mean(p, 0, 7.0) + s,
            3 => (skin == mat::WATER) as i32 as f32 + mean(p, 1, 9.0),
            4 => (skin == mat::TRACK) as i32 as f32 * (0.2 + s) + 0.5 * (at(p + 6.0).y - at(p - 6.0).y).abs().min(3.0),
            5 => (0..10).map(|i| soil.slope(at(p + Vec2::from_angle(i as f32 * 2.4) * i as f32)).length()).filter(|s| *s > 0.6).count() as f32,
            6 => mean(p, 2, 4.0) - (matches!(skin, mat::TRACK | mat::COBBLE)) as i32 as f32,
            _ => (at(p + 14.0).y - at(p - 14.0).y).abs() + 2.0 * mean(p, 3, 8.0),
        }
    };
    let n = (HALF / 3.0) as i32;
    let all = (0..4 * n * n).map(|i| vec2((i % (2 * n) - n) as f32 + 0.4, (i / (2 * n) - n) as f32 + 0.7) * 3.0);
    let far = |p: Vec2| sim.nests.iter().all(|n| n.inside(at(p)) < -45.0);
    let to = all.filter(|p| clear(*p) && far(*p)).max_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap();
    let to = at(to);
    // da valle, dove la vista è libera
    let open = |d: Vec3| (1..=8).filter(|i| sim.props.probe(at((to + d * *i as f32 * 1.7).xz()), 0.5, 0.3, 3.0).is_none()).count() as f32;
    let dir = (0..16)
        .map(|i| Quat::from_rotation_y(i as f32 * 0.3927) * Vec3::X)
        .max_by(|a, b| {
            let v = |d: &Vec3| open(*d) - 0.35 * (at((to + *d * 13.0).xz()).y - to.y);
            v(a).total_cmp(&v(b))
        })
        .unwrap();
    let eye = at((to + dir * 13.0).xz()) + Vec3::Y * 3.2;
    (eye.with_y(eye.y.max(to.y + 1.6)), to + Vec3::Y * 0.5)
}

/// Quanto dura ogni ripresa della scena `scavi`: 0 una bocca da cui esce un branco, 1 la discesa nella galleria, 2 la
/// tana, 3 le buche del Punzone, 4 un albero a cui si toglie la terra, 5 la Stella sopra una tana, 6 il Punzone che si apre la strada sotto terra.
const SHOTS: [u32; 7] = [150, 210, 60, 260, 260, 190, 330];
/// La Stella si fa aspettare: si chiama mentre si gira ancora la ripresa prima.
const EARLY: u32 = 110;

/// La ripresa e il fotogramma dentro la ripresa.
fn shot_at(mut t: u32) -> (usize, u32) {
    if std::env::args().any(|x| x == "--nido") {
        return (nest(), t);
    }
    for (k, n) in SHOTS.into_iter().enumerate() {
        if t < n {
            return (k, t);
        }
        t -= n;
    }
    (6, SHOTS[6] + t)
}
fn digging(k: usize, t: u32, v: &mut View, l: &mut Look) {
    let war = v.sim.warrens.iter().max_by_key(|w| w.runs.iter().filter(|r| r.room.is_some()).count()).unwrap().clone();
    let run = war.runs.iter().position(|r| r.room.is_some()).unwrap();
    let line: Vec<Vec3> = war.tubes[run].line.iter().map(|p| p.0).collect();
    let (den, (mouth, out)) = (war.dens[run].0, war.mouths[run]);
    let side = out.cross(Vec3::Y);
    let put = |v: &mut View, q: Vec3| {
        let p = &mut v.sim.players[0];
        (p.pos, p.prev, p.drop, p.vel) = (q, q, false, Vec3::ZERO);
    };
    let face = |l: &mut Look, d: Vec3| {
        let d = d.normalize();
        (l.yaw, l.pitch) = ((-d.x).atan2(-d.z), d.y.asin());
    };
    // dalla telecamera di chi gioca, che sta di lato
    let aim = |l: &mut Look, at: Vec3| face(l, at - l.cam.translation);
    let still = |l: &mut Look, eye: Vec3, to: Vec3| l.fixed = Some((Transform::from_translation(eye).looking_at(to, Vec3::Y), 1.1));
    let top = |v: &View, p: Vec3| v.sim.soil.bare_on(p);
    // dove è arrivato l'ultimo colpo
    let hole = |v: &View| v.sim.soil.cuts.last().map(|(a, b)| top(v, vec3(a.x + b.x, 0.0, a.y + b.y) * 0.5));
    let star = |v: &mut View| {
        let at = top(v, den.at);
        v.sim.call_star(0, at);
    };
    if t == 0 {
        (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
        println!("SCAVI {k}: bocca {mouth}, tana {}", den.at);
        if k == 5 && std::env::args().any(|x| x == "--nido") {
            star(v);
        }
    }
    if k == 4 && t + EARLY == SHOTS[4] && !std::env::args().any(|x| x == "--nido") {
        star(v);
    }
    match k {
        0 => {
            let eye = top(v, mouth + out * 18.0 + side * 1.5) + Vec3::Y * 4.2;
            still(l, eye, mouth + Vec3::Y * 0.8 - out * 3.0);
            if t == 0 {
                put(v, top(v, mouth + out * 14.0 - side * 4.5));
                l.yaw = out.x.atan2(out.z);
                let n = line.len();
                for i in 0..12 {
                    let at = line[n - 1 - (6 + i / 2).min(n - 1)] + vec3(0.0, 0.2, 0.0) + side * (i % 2) as f32 * 1.4;
                    v.sim.spawn_flayed(at, 0.0, Mode::Fight);
                }
                v.sim.rouse();
            }
        }
        1 => {
            // dalla bocca verso il fondo, sempre girato lungo la galleria
            l.fixed = None;
            if t == 0 {
                put(v, line[line.len() - 4]);
            }
            let me = v.sim.players[0].pos;
            let near = (0..line.len()).min_by(|a, b| line[*a].distance(me).total_cmp(&line[*b].distance(me))).unwrap();
            let to = line[near.saturating_sub(4)];
            face(l, (to - me).with_y(-0.05 * (to - me).length()));
            (l.cmd.mv, l.cmd.sprint) = (if near > 1 { Vec2::Y } else { Vec2::ZERO }, true);
        }
        2 => {
            if t == 0 {
                put(v, den.at + vec3(1.5, 0.1, 1.5));
                (0..3).for_each(|i| v.sim.spawn_flayed(den.at + vec3(-2.0 - i as f32, 0.2, i as f32 * 2.2 - 3.0), 0.0, Mode::Dummy));
            }
            let d = (line[0] - den.at).with_y(0.0).normalize();
            still(l, den.at - d * (den.r - 1.6) + Vec3::Y * 2.6, den.at + d * 3.0 + Vec3::Y * 1.3);
        }
        3 => {
            let from = mouth + out * 30.0;
            if t == 0 {
                put(v, top(v, from));
                still(l, top(v, from + out * 12.0 + side * 11.0) + Vec3::Y * 5.0, top(v, from + out * 7.0));
            }
            // tre buche in fila, poi si insiste sull'ultima
            let (shot, me) = (t / 30, v.sim.players[0].pos);
            aim(l, top(v, from + out * 7.0 + side * [-3.6, 0.0, 3.6][shot.min(2) as usize]));
            l.arm = Arm::Punch;
            l.cmd.fire = t % 30 == 16 && shot < 8;
            if let Some(at) = hole(v).filter(|p| p.distance(me) < 25.0 && t == 60) {
                still(l, at + out * 4.0 + side * 5.6 + Vec3::Y * 4.4, at + Vec3::Y * -0.8);
            }
        }
        4 => {
            use crate::sim::flora::Kind::*;
            let plan = v.sim.shift.as_ref().unwrap().zone.plan();
            let far = |p: Vec2| p.distance(vec2(mouth.x, mouth.z));
            let tree = plan.items.iter().filter(|i| matches!(i.kind, Cypress | Poplar | Oak | Beech | Fir) && far(i.at) > 30.0);
            let Some(tree) = tree.min_by(|a, b| far(a.at).total_cmp(&far(b.at))) else { return };
            let foot = top(v, vec3(tree.at.x, 0.0, tree.at.y));
            let d = (foot - mouth).with_y(0.0).normalize();
            if t == 0 {
                put(v, top(v, foot - d * 8.0));
            }
            still(l, top(v, foot - d * 6.0 + d.cross(Vec3::Y) * 9.0) + Vec3::Y * 3.0, foot + Vec3::Y * 2.6);
            let to = d.cross(Vec3::Y) * [0.5, -0.5, 0.0][(t / 24 % 3) as usize] - d * 0.6;
            aim(l, foot + to);
            l.arm = Arm::Punch;
            l.cmd.fire = t % 24 == 12;
        }
        5 => {
            let up = top(v, den.at);
            let eye = top(v, up + out * 25.0 + side * 10.0) + Vec3::Y * 9.0;
            let fell = if std::env::args().any(|x| x == "--nido") { 195 } else { 195 - EARLY };
            still(l, eye, up + Vec3::Y * if t < fell + 30 { 3.0 } else { -1.5 });
            if t == 0 {
                put(v, top(v, up + out * 40.0));
            }
        }
        _ => {
            l.fixed = None;
            let d = (line[0] - den.at).with_y(0.0).normalize().cross(Vec3::Y);
            if t == 0 {
                put(v, den.at + d * (den.r - 3.2) + Vec3::Y * 0.1);
            }
            (v.sim.pack, v.sim.fleas) = (vec![], vec![]);
            
            l.arm = Arm::Punch;
            l.cmd.fire = t % 26 == 12;
            // avanza nel buco che ha appena fatto
            let me = v.sim.players[0].pos;
            aim(l, me + d * 4.0 + Vec3::Y * if (t / 26) % 2 == 0 { 1.5 } else { 0.5 });
            l.cmd.mv = if v.sim.soil.room(me + d * 1.6 + Vec3::Y) > 0.3 { Vec2::Y } else { Vec2::ZERO };
            l.jump |= t % 52 == 40;
        }
    }
}
/// La stessa bestia prende una raffica di Caldaia, che non le fa niente, e poi un colpo di lama: sale in cielo.
fn blessed(v: &mut View, l: &mut Look, f: u32) {
    l.hand = false;
    l.arm = if f < 366 { Arm::Boiler } else { Arm::Scraper };
    // da lì in poi si guarda in su, a vederla andare
    let up = ((f.max(400) - 400) as f32 / 40.0).min(1.0);
    (l.yaw, l.pitch) = (-std::f32::consts::FRAC_PI_2 - 0.12, -0.30 + 0.75 * up * up * (3.0 - 2.0 * up));
    let fire = (316..352).contains(&f) || (394..398).contains(&f);
    l.cmd = Input { yaw: l.yaw, pitch: l.pitch, arm: l.arm, fire, ..default() };
    if f % 20 == 0 {
        let near = v.sim.fauna.beasts.iter().filter(|b| b.down.is_some()).map(|b| (b.down, b.at.distance(v.sim.players[0].pos))).collect::<Vec<_>>();
        println!("CIELO f {f}: {near:?}");
    }
}
/// Quattro bestie davanti a una casa che viene giù.
fn squished(v: &mut View, l: &mut Look, f: u32, zone: &crate::sim::shift::Zone) {
    use crate::sim::flora::Kind;
    static PICK: std::sync::OnceLock<(Vec3, Vec3, Vec3)> = std::sync::OnceLock::new();
    let (at, dir, eye) = *PICK.get_or_init(|| {
        let plan = zone.plan();
        let homes = plan.items.iter().filter(|i| matches!(i.kind, Kind::Farm(_) | Kind::House(_)) && gloom::depth(i.at) < -80.0);
        let mut best = (f32::MIN, (Vec3::ZERO, Vec3::X, Vec3::ZERO));
        for (i, s) in homes.flat_map(|i| [(i, 1.0), (i, -1.0)]) {
            let d = Vec2::from_angle(-i.turn).rotate(Vec2::Y * s);
            let p = i.at + d * i.kind.plot().1 * 0.5;
            let (at, dir) = (v.sim.soil.on(vec3(p.x, 0.0, p.y)), vec3(d.x, 0.0, d.y));
            for a in [-0.9f32, -0.6, 0.6, 0.9] {
                let eye = v.sim.soil.on(at + Quat::from_rotation_y(a) * dir * 9.5) + Vec3::Y * 2.0;
                let look = [at + dir * 2.0 + Vec3::Y * 0.8, at + dir * 4.0 + Vec3::Y * 0.8, at + dir + Vec3::Y * 4.0];
                let seen = look.map(|q| (v.sim.raycast(eye, (q - eye).normalize(), q.distance(eye)).0 / q.distance(eye)).powi(2));
                let score = seen.iter().sum::<f32>() - v.sim.soil.slope(at + dir * 3.0).length() * 2.0;
                if score > best.0 {
                    best = (score, (at, dir, eye));
                }
            }
        }
        println!("CROLLO visibile {:.2} a {}", best.0, best.1.0);
        best.1
    });
    let sim = &mut v.sim;
    (sim.pack, sim.fleas, sim.hoard) = (vec![], vec![], vec![]);
    let across = dir.cross(Vec3::Y);
    if f <= 318 {
        for k in 0..5.min(sim.fauna.beasts.len()) {
            let q = sim.soil.on(at + dir * (1.1 + 0.7 * (k % 2) as f32) + across * (k as f32 - 2.0) * 1.3);
            let b = &mut sim.fauna.beasts[k];
            (b.at, b.prev, b.yaw) = (q, q, k as f32 * 1.7);
        }
        let q = sim.soil.on(eye + (eye - at).with_y(0.0).normalize() * 1.5);
        let p = &mut sim.players[0];
        (p.pos, p.prev, p.drop, p.vel) = (q, q, false, Vec3::ZERO);
    }
    let h = sim.fauna.beasts[0].herd;
    sim.fauna.herds[h].at = Vec2::new(at.x + dir.x * 2.0, at.z + dir.z * 2.0);
    // non scappano: qui si guarda solo che cosa gli cade addosso
    sim.fauna.herds.iter_mut().for_each(|h| h.fear = 0.0);
    l.fixed = Some((Transform::from_translation(eye).looking_at(at + dir * 1.5 + Vec3::Y * 2.4, Vec3::Y), 1.0));
    l.cmd = Input::default();
    if f >= 322 && f % 2 == 0 && f < 372 {
        let foot = |b: &crate::sim::Body| b.pose.translation.with_y(0.0).distance(at.with_y(0.0));
        let w = (0..sim.props.len()).filter(|w| sim.props[*w].body.grid.count > 4000).min_by(|a, b| foot(&sim.props[*a].body).total_cmp(&foot(&sim.props[*b].body))).unwrap();
        // tutto il piede della facciata, da un capo all'altro
        for s in 0..9 {
            sim.strike(w, at + Vec3::Y * 0.8 + across * ((s as f32 - 4.0) * 1.7 + (f % 5) as f32 * 0.34), -dir, &BLAST);
        }
    }
    if f % 10 == 0 {
        println!("CROLLO f {f}: {:?} pezzi {}", sim.fauna.beasts.iter().take(5).map(|b| b.down).collect::<Vec<_>>(), sim.chunks.len());
    }
}
/// Una bestia davanti a chi gioca: la accarezza, poi si allontana e lei gli va dietro.
fn caress(v: &mut View, l: &mut Look, f: u32, own: bool) {
    let sim = &mut v.sim;
    if f == 300 {
        let land = sim.players[0].pos;
        let far = |b: &crate::sim::fauna::Beast| b.at.distance(land);
        // quella col posto più libero e più piano attorno
        let open = |sim: &crate::sim::World, p: Vec3| (0..12).filter(|i| sim.raycast(p + Vec3::Y * 0.9, Quat::from_rotation_y(*i as f32 * 0.52) * Vec3::Z, 9.0).0 > 8.0).count() as f32 - sim.soil.slope(p).length() * 20.0;
        let k = (0..sim.fauna.beasts.len())
            .map(|k| (k, open(sim, sim.fauna.beasts[k].at) - far(&sim.fauna.beasts[k]) * 0.004))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
            .0;
        let at = sim.fauna.beasts[k].at;
        // il sole di fianco, se no si vede solo la sagoma
        let d = Vec3::X;
        sim.fauna.beasts[k].yaw = (d.x).atan2(d.z);
        let h = sim.fauna.beasts[k].herd;
        sim.fauna.herds[h].fear = 0.0;
        let q = sim.soil.on(at - d * 2.0);
        let p = &mut sim.players[0];
        (p.pos, p.prev, p.drop, p.vel, p.yaw) = (q, q, false, Vec3::ZERO, (-d.x).atan2(-d.z));
        (l.yaw, l.pitch) = (p.yaw, -0.22);
        if !own {
            let mid = sim.soil.on(at - d * 1.0) + Vec3::Y * 1.05;
            let eye = sim.soil.on(at + d * 0.9 + d.cross(Vec3::Y) * 3.6) + Vec3::Y * 1.7;
            l.fixed = Some((Transform::from_translation(eye).looking_at(mid, Vec3::Y), 0.85));
        }
        println!("CAREZZA {k} a {at}: {:?}", sim.fauna.breed);
    }
    // qui niente deve spaventarle
    sim.hoard.clear();
    if let Some(s) = &mut sim.shift {
        s.bands.clear();
    }
    sim.fauna.herds.iter_mut().for_each(|h| h.fear = 0.0);
    (l.yaw, l.pitch) = (-std::f32::consts::FRAC_PI_2, -0.22);
    // qualche pacca con calma, poi a raffica, poi camminando
    l.hand |= matches!(f, 318 | 340 | 358) || (374..470).contains(&f) && f % 5 == 0;
    l.cmd = Input { mv: vec2(0.0, (f > 446) as i32 as f32), yaw: l.yaw, pitch: l.pitch, arm: l.arm, ..default() };
    if f > 446 {
        (l.yaw, l.pitch) = (-std::f32::consts::FRAC_PI_2 - 1.9 * ((f - 446) as f32 / 40.0).min(1.0), -0.12);
    }
    if f > 318 && f % 30 == 0 {
        println!("CAREZZA f {f}: {:?}", sim.fauna.pet.map(|p| (p.beast, p.combo, sim.fauna.beasts[p.beast].squash.0)));
    }
}
fn flat_of(v: Vec3) -> Vec3 {
    v.with_y(0.0)
}
