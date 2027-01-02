//! I segni dell'interfaccia: armi, luoghi, nemici, comandi. Li intaglia `tools/icone.py` in `assets/icone.png`; qui si
//! ritagliano e si colorano. I miracoli hanno le loro figure: vedi `ui::Panel::figure`.
//!
//! Il contorno nero ha la stessa regola dei modelli: più grosso in basso a destra. Il pieno è bianco, così a schermo
//! prende il colore che serve.

/// Nell'ordine in cui stanno nell'immagine.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Icon {
    Crate,
    Drop,
    // armi
    Boiler,
    Punch,
    Scraper,
    // luoghi
    Womb,
    Ossuary,
    Crypt,
    Lift,
    Site,
    Me,
    // nemici
    Flayed,
    Flea,
    Hoarder,
    Portal,
    // chi gioca
    Spare,
    Wing,
    // comandi
    Check,
    MouseLeft,
    MouseRight,
    Clock,
    /// La creatura enorme.
    Beast,
    // la guerra
    Charge,
    Bell,
    Shield,
    Eye,
    Medal,
    Horde,
    Tower,
    Horn,
    Moon,
    Flame,
    // le armi nuove
    Mixer,
    Seraph,
    Storm,
    Grasp,
    Eclipse,
    Jack,
    Founder,
    // le classi dell'aureola
    Surge,
    Snare,
}
impl Icon {
    pub const COUNT: usize = Icon::Snare as usize + 1;
}
pub const WOOD: &[u8] = include_bytes!("../../assets/icone.png");
/// I tre modi di stampare un segno.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    /// Chiaro, col contorno nero: sta su qualunque fondo.
    Rimmed,
    /// Scuro sullo smalto: solo inchiostro, i tagli lasciano vedere sotto.
    Bare,
    /// Come `Bare`, con le ombre a tratti: da grande.
    Shaded,
}
/// Il segno numero `k`, pronto: RGBA, e il lato in punti. `wood` è `assets/icone.png` aperta, coi suoi punti RGBA e la
/// larghezza.
pub fn printed(k: usize, how: Ink, (wood, wide): (&[u8], u32)) -> (Vec<u8>, u32) {
    let n = wide / Icon::COUNT as u32;
    let row = if how == Ink::Shaded { 0 } else { n };
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let at = (((row + y) * wide + k as u32 * n + x) * 4) as usize;
            let (fill, rim) = (wood[at], wood[at + 1]);
            let a = if how == Ink::Rimmed { rim.max(fill) } else { fill };
            let v = if how != Ink::Rimmed { 255 } else { (fill as u32 * 255 / a.max(1) as u32) as u8 };
            out.extend([v, v, v, a]);
        }
    }
    (out, n)
}

#[test]
fn ogni_segno_si_vede_e_sta_nel_suo_quadrato() {
    let (wood, wide) = super::ui::open(WOOD);
    assert_eq!(wood.len(), (wide / Icon::COUNT as u32 * 2 * wide * 4) as usize, "un'altra quantità di segni");
    for k in 0..Icon::COUNT {
        let (v, n) = printed(k, Ink::Rimmed, (&wood, wide));
        let n = n as usize;
        let a = |x: usize, y: usize| v[(y * n + x) * 4 + 3];
        let full = v.chunks(4).filter(|c| c[0] > 128 && c[3] > 128).count();
        assert!(full > n * n / 20, "il {k} è quasi vuoto: {full}");
        assert!((0..n).all(|k| a(k, 0) < 200 && a(0, k) < 200), "il {k} tocca il bordo");
    }
}
