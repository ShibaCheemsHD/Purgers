//! La direzione della luce e del colore (28/12): nove pezzi, tutti accesi. `--studio lettere` accende solo quelli, `--studio x` nessuno.
//! s il sole comanda (la luce d'ombra si dimezza) · n ombre delle nuvole · r raggi · l lontananza a quinte ·
//! c ombra di contatto · p poche tinte · m il male guasta i colori attorno ai nidi, e purificarli li riaccende · v vento sugli alberi
//! o orlo di sole su chi si muove: contro luce l'angelo e i nemici si staccano dall'ombra
use super::day::{Cast, Hour, Skies, Weather};
use super::style::Finish;
use super::{Cam, Look, View};
use bevy::prelude::*;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Quanto corre l'onda di colore di un nido purificato, metri al secondo.
const WAVE: f32 = 16.0;

fn after(name: &str) -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == name).and_then(|i| a.get(i + 1).cloned())
}
/// Tutte accese: scelta di Marco del 28/12. `--studio x` le spegne, per i confronti.
const ALL: &str = "snrlcpmov";
/// Più prove separate da virgole si danno il cambio nella stessa inquadratura, una ogni `--passo` fotogrammi (8) dal 300 in poi.
static TURN: AtomicUsize = AtomicUsize::new(0);
pub fn on(what: char) -> bool {
    static ON: LazyLock<Vec<String>> = LazyLock::new(|| after("--studio").unwrap_or(ALL.into()).split(',').map(String::from).collect());
    ON[TURN.load(Relaxed) % ON.len()].contains(what)
}
pub fn turn(script: Option<Res<super::prova::Script>>, mut style: ResMut<super::style::Style>, time: Res<Time<Real>>, mut clock: Local<Clock>) {
    let k = match script {
        _ if std::env::args().any(|a| a == "--cronometro") => clock.tick(time.delta_secs() * 1e3),
        Some(s) => {
            let each = after("--passo").and_then(|s| s.parse().ok()).unwrap_or(8);
            (s.now().saturating_sub(300) / each) as usize
        }
        None => return,
    };
    // con una prova sola non cambia niente: rivestire il mondo spegnerebbe il fumo dei nidi per un fotogramma
    let many = after("--studio").is_some_and(|s| s.contains(','));
    if TURN.swap(k, Relaxed) != k && many {
        style.set_changed();
    }
}
/// `--prova pesi --cronometro --studio x,s,n --campioni 9999`: quanto dura un fotogramma con ogni prova, a turno, stampato a ogni giro.
#[derive(Default)]
pub struct Clock {
    n: usize,
    times: Vec<Vec<f32>>,
}
impl Clock {
    fn tick(&mut self, ms: f32) -> usize {
        const EACH: usize = 4;
        let list = after("--studio").unwrap_or_default();
        let names: Vec<&str> = list.split(',').collect();
        let lead = after("--avvio").and_then(|s| s.parse().ok()).unwrap_or(60) + 6;
        self.n += 1;
        self.times.resize(names.len(), vec![]);
        let Some(n) = self.n.checked_sub(lead) else { return 0 };
        let k = n / EACH;
        // i primi due di ogni turno portano ancora il lavoro del turno prima
        if n % EACH >= 2 {
            self.times[k % names.len()].push(ms);
        }
        if (n + 1) % (EACH * names.len()) == 0 {
            let row = names.iter().zip(&self.times).map(|(name, t)| {
                let mut t = t.clone();
                t.sort_by(f32::total_cmp);
                format!("{name} {:.0}", t[t.len() / 2])
            });
            println!("CRONOMETRO {} {}", self.times[0].len(), row.collect::<Vec<_>>().join(" | "));
        }
        k
    }
}
/// `--guarito secondi`, anche più d'uno come le prove (0 = ancora vivo): come se il nido più vicino fosse stato purificato da tanto. Solo per le immagini.
fn healed(script: Option<&super::prova::Script>) -> Option<f32> {
    // `--onda`, nei filmati: muore due secondi dopo l'inizio
    if std::env::args().any(|a| a == "--onda") {
        return script.map(|s| s.now() as f32 / 30.0 - 12.0).filter(|t| *t > 0.0);
    }
    static T: LazyLock<Vec<f32>> = LazyLock::new(|| after("--guarito").unwrap_or_default().split(',').filter_map(|s| s.parse().ok()).collect());
    (!T.is_empty()).then(|| T[TURN.load(Relaxed) % T.len()]).filter(|t| *t > 0.0)
}

/// Il sole è uno: ciò che non lo vede sta davvero in ombra, e l'ombra ha la tinta opposta alla luce.
pub fn sun(c: &mut Cast, hour: Hour, weather: Weather) {
    if !on('s') || hour == Hour::Night || weather == Weather::Storm {
        return;
    }
    let much = if weather == Weather::Haze { 0.5 } else { 1.0 };
    c.lift *= 1.0 - 0.42 * much;
    c.lux *= 1.0 + 1.30 * much;
    c.sun = c.sun.lerp(c.sun * c.sun, 0.6) * vec3(1.06, 1.0, 0.94);
    // luce calda, ombra fredda: quanto manca al colore del sole per fare bianco
    let away = (Vec3::splat(1.25) - c.sun * 0.62).normalize() * c.air.length();
    c.air = c.air.lerp(away, 0.52 * much);
}
/// Il controluce finto, che non fa ombre: col sole che comanda resta appena.
pub fn rim() -> f32 {
    if on('s') { 0.025 } else { 0.10 }
}

pub fn feed(cam: Single<&mut Finish, With<Cam>>, view: Res<View>, (look, opts): (Res<Look>, Res<super::opts::Opts>), now: Res<Skies>, time: Res<Time>, script: Option<Res<super::prova::Script>>) {
    let sick = healed(script.as_deref());
    let mut f = cam.into_inner();
    let k = |c| on(c) as u8 as f32;
    if !now.out {
        (f.art, f.air) = (Vec4::ZERO, Vec4::ZERO);
        return;
    }
    let (c, night, storm) = (now.day.cast(), now.day.hour == Hour::Night, now.day.weather == Weather::Storm);
    // di notte e nel temporale non c'è un sole che possa fare ombre di nuvole
    let sun = if night { 0.45 } else if storm { 0.0 } else { 1.0 };
    let cover = match now.day.weather {
        Weather::Clear => 0.34,
        Weather::Cloudy => 0.50,
        _ => 0.30,
    };
    // al dettaglio basso niente raggi né ombra di contatto: sono i due che leggono lo schermo tante volte
    let rich = (opts.detail() > 0) as u8 as f32;
    f.art = vec4(k('n') * sun, rich * k('r') * if night { 0.35 } else { sun }, k('l'), rich * k('c'));
    f.air = vec4(k('p'), k('m') * (1.0 - 0.75 * now.under()), cover, time.elapsed_secs());
    let me = view.sim.players[0].pos;
    f.sun = c.to.extend(night as u8 as f32);
    f.gold = (c.sun * if night { 0.25 } else { 1.0 }).extend(me.x);
    f.haze = c.haze.extend(me.z);
    let eye = look.eye();
    let close = view.sim.nests.iter().map(|n| n.at.distance(eye)).fold(f32::MAX, f32::min);
    f.nests = [Vec4::ZERO; 8];
    for (to, n) in f.nests.iter_mut().zip(&view.sim.nests) {
        let pure = n.pure.or(sick.filter(|_| n.at.distance(eye) <= close));
        // z fin dove arriva il guasto, w raggio dell'onda che lo guarisce
        *to = vec4(n.at.x, n.at.z, n.reach + 70.0, pure.map_or(0.0, |t| t * WAVE + 1.0));
    }
}
