//! I suoni registrati: `tools/suoni/fai.py` li monta da registrazioni libere (CC0) e li chiude in `suoni.bin`.
//! Un suono che lì non c'è lo costruisce ancora `synth.rs`.
use std::collections::HashMap;
use std::sync::Arc;

const PACK: &[u8] = include_bytes!("../../../assets/suoni.bin");

/// Per ogni nome le sue varianti. Il file è una fila di: nome (lunghezza, lettere), quante varianti, e per ognuna
/// quanti campioni e i campioni a 16 bit, 48 kHz, un canale.
pub fn open() -> HashMap<String, Vec<Arc<[f32]>>> {
    let mut rest = PACK;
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
            let len = u32::from_le_bytes(take(4).try_into().unwrap()) as usize;
            take(len * 2).chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0).collect()
        });
        let list = list.collect();
        all.insert(name, list);
    }
    all
}
