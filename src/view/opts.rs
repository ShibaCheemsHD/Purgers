//! Le opzioni di chi gioca, salvate in un file di testo accanto al gioco.
use crate::sim::miracle::Loadout;
use bevy::prelude::*;
use bevy::window::{MonitorSelection, PresentMode, WindowMode};
use std::path::PathBuf;

/// Ogni voce è un numero intero tra un minimo e un massimo; gli interruttori vanno da 0 a 1. In fondo, i miracoli
/// scelti al banco.
#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub struct Opts(pub [i32; 7], pub Loadout);
pub struct Entry {
    /// Nome nel file e a schermo.
    key: &'static str,
    pub name: &'static str,
    min: i32,
    max: i32,
    step: i32,
    usual: i32,
}
pub const LIST: [Entry; 7] = [
    Entry { key: "mouse", name: "Sensibilità del mouse", min: 1, max: 20, step: 1, usual: 10 },
    Entry { key: "visuale", name: "Campo visivo", min: 75, max: 110, step: 5, usual: 90 },
    Entry { key: "volume", name: "Volume", min: 0, max: 10, step: 1, usual: 8 },
    Entry { key: "scossoni", name: "Scossoni della visuale", min: 0, max: 10, step: 1, usual: 10 },
    Entry { key: "schermo", name: "Schermo intero", min: 0, max: 1, step: 1, usual: 0 },
    Entry { key: "sincronia", name: "Sincronia verticale", min: 0, max: 1, step: 1, usual: 1 },
    Entry { key: "ombre", name: "Ombre dei fari", min: 0, max: 1, step: 1, usual: 1 },
];

/// Nome nel file della riga dei miracoli.
const ROUNDS: &str = "miracoli";

impl Default for Opts {
    fn default() -> Opts {
        Opts(LIST.map(|e| e.usual), Loadout::default())
    }
}
fn file() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.with_file_name("purgers-opzioni.txt"))
}
impl Opts {
    pub fn parse(text: &str) -> Opts {
        let mut o = Opts::default();
        for l in text.lines() {
            let Some((k, v)) = l.split_once('=') else { continue };
            if k.trim() == ROUNDS {
                o.1 = Loadout::load(v).unwrap_or_default();
            }
            if let (Some(i), Ok(v)) = (LIST.iter().position(|e| e.key == k.trim()), v.trim().parse::<i32>()) {
                o.0[i] = v.clamp(LIST[i].min, LIST[i].max);
            }
        }
        o
    }
    fn write(&self) -> String {
        let list = LIST.iter().zip(self.0).map(|(e, v)| format!("{} = {v}\n", e.key));
        list.chain([format!("{ROUNDS} = {}\n", self.1.save())]).collect()
    }
    pub fn load() -> Opts {
        file().and_then(|f| std::fs::read_to_string(f).ok()).map_or(Opts::default(), |t| Opts::parse(&t))
    }
    pub fn save(&self) {
        // in una cartella protetta non si può scrivere: le opzioni valgono solo finché il gioco è aperto
        if let Some(f) = file() {
            _ = std::fs::write(f, self.write());
        }
    }
    /// Passa al valore dopo o prima; gli interruttori girano in tondo.
    pub fn turn(&mut self, k: usize, by: i32) {
        let e = &LIST[k];
        self.0[k] = if e.max - e.min == 1 { 1 - self.0[k] } else { (self.0[k] + by * e.step).clamp(e.min, e.max) };
    }
    pub fn show(&self, k: usize) -> String {
        let (e, v) = (&LIST[k], self.0[k]);
        match e.key {
            "visuale" => format!("{v}°"),
            _ if e.max == 1 => if v == 1 { "sì" } else { "no" }.into(),
            _ => v.to_string(),
        }
    }
    pub fn mouse(&self) -> f32 {
        self.0[0] as f32 / 10.0
    }
    /// Campo visivo verticale in radianti: quello mostrato è orizzontale, su uno schermo 16:9.
    pub fn fov(&self) -> f32 {
        2.0 * (((self.0[1] as f32).to_radians() * 0.5).tan() * 9.0 / 16.0).atan()
    }
    pub fn volume(&self) -> f32 {
        // l'orecchio sente a gradini, non in proporzione
        (self.0[2] as f32 / 8.0).powi(2)
    }
    pub fn shades(&self) -> bool {
        self.0[6] == 1
    }
    pub fn shake(&self) -> f32 {
        self.0[3] as f32 / 10.0
    }
}

/// Porta nella finestra le opzioni appena cambiate.
pub fn apply(opts: Res<Opts>, script: Option<Res<super::prova::Script>>, mut window: Single<&mut Window>) {
    if !opts.is_changed() || script.is_some() {
        return;
    }
    let mode =
        if opts.0[4] == 1 { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed };
    let sync = if opts.0[5] == 1 { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync };
    if window.mode != mode {
        window.mode = mode;
    }
    if window.present_mode != sync {
        window.present_mode = sync;
    }
}

#[test]
fn le_opzioni_si_salvano_e_si_rileggono() {
    let mut o = Opts::default();
    o.turn(0, 1);
    o.turn(1, -1);
    o.turn(4, 1);
    o.1.turn(3, 1);
    assert_eq!(Opts::parse(&o.write()), o);
    // righe rotte o fuori misura non fanno danni
    let odd = Opts::parse("volume = 999\nmouse\nboh = 3\nscossoni = ciao\n");
    assert_eq!((odd.0[2], odd.0[3]), (10, 10));
}
