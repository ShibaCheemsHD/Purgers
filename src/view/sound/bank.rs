//! I suoni: `tools/suoni/fai.py` li monta da registrazioni libere e li chiude in `suoni.bin`.
use std::collections::HashMap;
use std::sync::Arc;

const PACK: &[u8] = include_bytes!("../../../assets/suoni.bin");
/// Tuoni, pioggia, vento e stormi (`tools/suoni/mondo.py`).
const WORLD: &[u8] = include_bytes!("../../../assets/suoni-mondo.bin");
pub const RATE: f32 = 48_000.0;

/// Un suono pronto. Le voci degli angeli sono larghe: hanno un secondo canale.
#[derive(Clone)]
pub struct Clip {
    pub left: Arc<[f32]>,
    pub right: Option<Arc<[f32]>>,
}

/// Per ogni nome le sue varianti. Il file è una fila di: nome (lunghezza, lettere), quante varianti, e per ognuna
/// quanti canali, quanti campioni per canale e i canali uno dopo l'altro, a 16 bit e 48 kHz.
pub fn open() -> HashMap<String, Vec<Clip>> {
    let mut all = read(PACK);
    all.extend(read(WORLD));
    all
}
fn read(mut rest: &'static [u8]) -> HashMap<String, Vec<Clip>> {
    let mut take = |n: usize| {
        let (a, b) = rest.split_at(n.min(rest.len()));
        rest = b;
        a
    };
    let mut all = HashMap::new();
    while let [n] = *take(1) {
        let name = String::from_utf8_lossy(take(n as usize)).into_owned();
        let many = take(1)[0];
        let list = (0..many).map(|_| {
            let two = take(1)[0] == 2;
            let len = u32::from_le_bytes(take(4).try_into().unwrap()) as usize;
            let mut side = || -> Arc<[f32]> {
                take(len * 2).chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0).collect()
            };
            Clip { left: side(), right: two.then(side) }
        });
        let list = list.collect();
        all.insert(name, list);
    }
    all
}
