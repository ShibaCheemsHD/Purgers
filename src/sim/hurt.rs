//! Le ferite di chi gioca, parte per parte, e le garze. La vita resta un numero solo, ma ogni colpo va anche su gambe, braccia,
//! torso o testa: una parte che cede cambia ciò che si riesce a fare. In zona, passato un po' senza colpi, la vita risale da sola
//! fino a metà e lì si ferma: il resto e le parti rotte li chiude una garza, la stazione o un miracolo.
use super::*;
use bevy::math::vec2;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part {
    /// Rotte: non si corre.
    Legs,
    /// Rotte: la mira ondeggia (`waver`).
    Arms,
    /// Rotto: la corazza è spaccata, e i colpi lì fanno più male.
    Torso,
    /// Rotta: i miracoli partono in ritardo.
    Head,
}
impl Part {
    pub const ALL: [Part; 4] = [Part::Legs, Part::Arms, Part::Torso, Part::Head];
    /// Quanto danno regge.
    fn holds(self) -> f32 {
        [34.0, 32.0, 42.0, 28.0][self as usize]
    }
}

/// Garze che si portano, e secondi per avvolgerne una.
pub const GAUZE: u8 = 5;
pub const MEND: f32 = 2.0;
/// Dopo quanti secondi senza colpi la vita risale da sola, quanto in fretta, e fino a dove.
pub const REST: f32 = 5.0;
const KNIT: f32 = 7.0;
pub const NOTCH: f32 = 50.0;
/// Quanto in più fa male un colpo sulla corazza spaccata.
const CRACK: f32 = 1.35;
/// Ritardo dei miracoli con la testa rotta, in secondi.
pub const DAZE: f32 = 0.55;

#[derive(Clone, Debug)]
pub struct Wounds {
    /// Quanti colpi ha preso: da qui il sorteggio della parte.
    hits: u32,
    /// Quanto è ferita ogni parte: a uno cede.
    pub part: [f32; 4],
    pub gauze: u8,
    /// Da quanti secondi si sta avvolgendo una garza.
    pub mend: Option<f32>,
    /// Quanto hanno tolto gli ultimi colpi, sommati finché arrivano uno sull'altro.
    pub last: f32,
    /// La vita al passo prima: chi la recupera, comunque lo faccia, risana anche le parti.
    was: f32,
    /// Il clic di un miracolo che la testa rotta tiene indietro.
    daze: Option<f32>,
}
impl Default for Wounds {
    fn default() -> Wounds {
        Wounds { hits: 0, part: [0.0; 4], gauze: GAUZE, mend: None, last: 0.0, was: 100.0, daze: None }
    }
}
impl Wounds {
    pub fn broken(&self, p: Part) -> bool {
        self.part[p as usize] >= 1.0
    }
    pub fn full(&self) -> bool {
        self.gauze >= GAUZE
    }
    /// Un colpo da `dmg` su una parte: restituisce quanto toglie davvero, e se la parte ha ceduto adesso.
    fn take(&mut self, p: Part, dmg: f32) -> (f32, bool) {
        let was = self.broken(p);
        let k = &mut self.part[p as usize];
        *k = (*k + dmg / p.holds()).min(1.0);
        let real = if was && p == Part::Torso { dmg * CRACK } else { dmg };
        (real, !was && self.broken(p))
    }
    /// L'aureola rialza, ma non cancella tutto: le parti restano ferite a metà.
    pub fn risen(&mut self) {
        self.part = self.part.map(|k| k * 0.5);
        (self.was, self.mend, self.daze) = (100.0, None, None);
    }
    /// Quanto ondeggia la mira con le braccia rotte: giro e alzata, in radianti al secondo. La sposta chi guarda, così il mirino
    /// dice sempre il vero.
    pub fn waver(&self, now: f32, aim: bool) -> Vec2 {
        if !self.broken(Part::Arms) {
            return Vec2::ZERO;
        }
        let v = vec2((now * 2.3).cos() * 0.055 + (now * 5.1).cos() * 0.045, (now * 2.9).cos() * 0.045 + (now * 6.3).cos() * 0.035);
        v * if aim { 0.7 } else { 1.0 }
    }
}

/// Dove arriva un colpo: chi è piccolo morde in basso, chi è grosso prende il busto. Più i danni sono forti, più in alto.
fn aim_of(dmg: f32, r: f32) -> Part {
    let odds = match dmg {
        d if d < 8.0 => [0.48, 0.32, 0.12, 0.08],
        d if d < 22.0 => [0.24, 0.28, 0.32, 0.16],
        _ => [0.18, 0.20, 0.42, 0.20],
    };
    let mut left = r;
    for (p, k) in Part::ALL.into_iter().zip(odds) {
        left -= k;
        if left < 0.0 {
            return p;
        }
    }
    Part::Torso
}

impl World {
    /// Il danno che `dmg` fa davvero a chi gioca, dopo averlo messo su una parte del corpo.
    pub(super) fn lodge(&mut self, who: usize, dmg: f32, out: &mut Out) -> f32 {
        if dmg <= 0.0 {
            return dmg;
        }
        // un sorteggio suo: quello del mondo resta com'era, colpiti o no
        let h = &mut self.players[who].hurt;
        h.hits = h.hits.wrapping_add(1);
        let r = ((h.hits as f32 * 12.9898 + who as f32 * 4.1).sin() * 43758.547).rem_euclid(1.0);
        let part = aim_of(dmg, r);
        let (real, gone) = self.players[who].hurt.take(part, dmg);
        if gone {
            out.ev.push(Ev::Label(
                match part {
                    Part::Legs => "Legs hurt: you cannot run",
                    Part::Arms => "Arms hurt: your aim wavers",
                    Part::Torso => "Chestplate cracked: hits there cut deeper",
                    Part::Head => "Head hurt: miracles come late",
                }
                .into(),
            ));
            out.ev.push(Ev::Sound(Snd::Metal, self.players[who].pos + Vec3::Y * 1.2, 0.9));
        }
        real
    }

    /// Garze e parti ferite, prima che chi gioca si muova. Restituisce i comandi che restano.
    pub(super) fn tend(&mut self, i: usize, inp: &Input, out: &mut Out) -> Input {
        let mut inp = *inp;
        let zone = self.shift.is_some();
        let p = &mut self.players[i];
        // chi recupera vita risana le parti, in proporzione a ciò che mancava
        let (hp, was) = (p.hp, p.hurt.was);
        if hp > was {
            let left = if hp > 99.5 { 0.0 } else { (100.0 - hp) / (100.0 - was).max(0.1) };
            p.hurt.part = p.hurt.part.map(|k| k * left);
        }
        let whole = hp > 99.5 && p.hurt.part.iter().all(|k| *k < 0.05);
        let free = p.leap.is_none() && p.fly.is_none() && !p.drop && p.halo.open.is_none() && p.kit.reload <= 0.0;
        if inp.mend && p.hurt.mend.is_none() && free {
            let no = if whole { Some("Nothing to bandage") } else if p.hurt.gauze == 0 { Some("No gauze left: the station has more") } else { None };
            match no {
                Some(t) => out.ev.push(Ev::Label(t.into())),
                None => {
                    p.hurt.mend = Some(0.0);
                    out.ev.push(Ev::Sound(Snd::Whoosh, p.pos + Vec3::Y, 0.4));
                }
            }
        }
        if let Some(t) = p.hurt.mend {
            // chi vuole sparare, chiamare un miracolo o scappare lascia perdere. Nella prima metà la garza non è spesa; nella
            // seconda sì, ma la vita già tornata resta
            if (inp.fire || inp.heavy || inp.halo || inp.dash) && t > 0.15 || !free {
                p.hurt.mend = None;
            } else if t + DT >= MEND {
                p.hurt.mend = None;
                (p.hp, p.hurt.part) = (100.0, [0.0; 4]);
                out.ev.push(Ev::Label("Wounds closed".into()));
            } else {
                p.hurt.mend = Some(t + DT);
                if t >= MEND * 0.5 {
                    p.hp += (100.0 - p.hp).max(0.0) * DT / (MEND - t);
                } else if t + DT >= MEND * 0.5 {
                    p.hurt.gauze -= 1;
                }
                (inp.sprint, inp.aim, inp.fire, inp.heavy, inp.reload, inp.halo) = (false, false, false, false, false, false);
            }
        }
        if p.hurt.broken(Part::Legs) {
            inp.sprint = false;
        }
        // nel deposito e al campo prova si guarisce da soli: lì si prova, non si sopravvive
        if !zone && p.since_hurt > 3.0 {
            p.hp = (p.hp + 25.0 * DT).min(100.0);
        }
        if zone && p.hp > 0.0 && p.hp < NOTCH && p.since_hurt > REST {
            p.hp = (p.hp + KNIT * DT).min(NOTCH);
        }
        p.hurt.was = p.hp;
        inp
    }

    /// Vero se il miracolo di chi ha la testa rotta deve ancora aspettare.
    pub(super) fn dazed(&mut self, i: usize, fire: bool) -> bool {
        let h = &mut self.players[i].hurt;
        if !h.broken(Part::Head) {
            h.daze = None;
            return fire;
        }
        if fire && h.daze.is_none() {
            h.daze = Some(0.0);
        }
        match &mut h.daze {
            Some(t) if *t >= DAZE => {
                h.daze = None;
                true
            }
            Some(t) => {
                *t += DT;
                false
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(w: &mut World, dmg: f32) {
        let mut out = Out::default();
        out.hurt.push((Vec3::X * 0.1, dmg));
        w.wound(0, &mut out);
    }
    fn zone() -> World {
        let mut w = World::new(1);
        w.players[0].pos = Vec3::ZERO;
        w
    }

    #[test]
    fn ogni_parte_rotta_cambia_il_gioco() {
        let mut w = zone();
        for _ in 0..30 {
            w.step(&[Input::default()]);
        }
        let run = |w: &mut World| {
            for _ in 0..60 {
                w.step(&[Input { mv: vec2(0.0, 1.0), sprint: true, ..Default::default() }]);
            }
            w.players[0].vel.with_y(0.0).length()
        };
        assert!(run(&mut w) > RUN * 0.9);
        w.players[0].hurt.part[Part::Legs as usize] = 1.0;
        w.players[0].hp = 60.0;
        w.players[0].hurt.was = 60.0;
        w.players[0].since_hurt = -9.0;
        assert!(run(&mut w) < WALK * 1.05, "corre con le gambe rotte");
        // il torso rotto fa più male, le braccia fanno ondeggiare
        let mut h = Wounds { part: [0.0, 1.0, 1.0, 1.0], ..Default::default() };
        assert!(h.take(Part::Torso, 10.0).0 > 13.0 && h.take(Part::Legs, 10.0).0 == 10.0);
        let mean = (0..6000).map(|k| h.waver(k as f32 * DT, false) * DT).sum::<Vec2>().length();
        assert!(h.waver(0.0, false).length() > 0.05 && mean < 0.1, "la mira deve ondeggiare, non scappare: {mean}");
    }

    #[test]
    fn una_garza_cura_tutto() {
        let mut w = zone();
        w.players[0].since_hurt = -99.0;
        for _ in 0..6 {
            hit(&mut w, 12.0);
        }
        w.players[0].since_hurt = -99.0;
        assert!(w.players[0].hp < 40.0 && w.players[0].hurt.part.iter().sum::<f32>() > 1.5);
        // chi spara a metà la lascia perdere, e non la spende
        w.step(&[Input { mend: true, ..Default::default() }]);
        for _ in 0..30 {
            w.step(&[Input::default()]);
        }
        assert!(w.players[0].hurt.mend.is_some());
        w.step(&[Input { fire: true, ..Default::default() }]);
        assert!(w.players[0].hurt.mend.is_none() && w.players[0].hurt.gauze == GAUZE && w.players[0].hp < 45.0);
        w.step(&[Input { mend: true, ..Default::default() }]);
        for _ in 0..(MEND / DT) as usize + 2 {
            w.step(&[Input::default()]);
        }
        let p = &w.players[0];
        assert!(p.hp > 99.99 && p.hurt.part == [0.0; 4] && p.hurt.gauze == GAUZE - 1, "{} {:?}", p.hp, p.hurt);
    }

    #[test]
    fn meta_garza_cura_meta() {
        let mut w = zone();
        (w.players[0].hp, w.players[0].hurt.was, w.players[0].since_hurt) = (20.0, 20.0, -99.0);
        w.step(&[Input { mend: true, ..Default::default() }]);
        for _ in 0..(MEND * 0.75 / DT) as usize {
            w.step(&[Input::default()]);
        }
        w.step(&[Input { fire: true, ..Default::default() }]);
        let p = &w.players[0];
        assert!((50.0..75.0).contains(&p.hp) && p.hurt.gauze == GAUZE - 1 && p.hurt.mend.is_none(), "{} {:?}", p.hp, p.hurt);
    }

    #[test]
    fn i_piccoli_mordono_in_basso_i_grossi_al_petto() {
        let count = |dmg: f32| (0..1000).fold([0; 4], |mut n, k| { n[aim_of(dmg, k as f32 / 1000.0) as usize] += 1; n });
        let (small, big) = (count(4.0), count(40.0));
        assert!(small[0] > 400 && small[2] < 200 && big[2] > 350 && big[0] < 250, "{small:?} {big:?}");
    }

    #[test]
    fn la_testa_rotta_ritarda_il_miracolo() {
        let mut w = zone();
        assert!(w.dazed(0, true) && !w.dazed(0, false));
        w.players[0].hurt.part[Part::Head as usize] = 1.0;
        assert!(!w.dazed(0, true));
        let n = (0..200).position(|_| w.dazed(0, false)).unwrap() as f32 * DT;
        assert!((n - DAZE).abs() < 0.06, "{n}");
    }
}
