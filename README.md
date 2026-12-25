# Purgers

Banco di prova: un demone a cubetti che si scava, perde pezzi e reagisce in modo diverso a seconda di cosa gli togli e di cosa stava facendo. Un'arma con due colpi, un muro che crolla.

## Comandi

| Tasto | Cosa fa |
| --- | --- |
| WASD, Shift, Spazio | muoviti, corri, salta |
| Mouse sinistro | spara |
| Mouse destro | mira in prima persona |
| Q o rotella | raffica / colpo pieno |
| V | cambia stile grafico (fusione media, fusione piena, strati a pixel) |
| 1 / 2 | il demone sta fermo / combatte |
| 3 | fallo caricare adesso |
| N / R | nuovo demone / ricomincia da capo |
| H / Esc | nascondi i comandi / libera il mouse |

## Com'è fatto

- `src/sim`: il gioco vero, a passo fisso, senza grafica. Riceve `Input` per ogni giocatore e produce eventi. È separato apposta per il futuro co-op.
  - `voxel.rs` griglie di cubetti, scavo, raggi · `model.rs` forma del demone · `demon.rs` scheletro, danni e reazioni · `wall.rs` muro e appoggi · `tests.rs` prove
- `src/view`: disegno, telecamera, particelle, suoni, scritte. Legge la simulazione e basta.

Per cambiare il peso delle armi: `BURST` e `SLUG` in `src/sim/mod.rs`. Il test `bilanciamento` stampa quanti colpi servono per ogni parte.

## Compilare

```
cargo run --release                                        # sul proprio sistema
cargo build --release --target x86_64-pc-windows-gnu       # Windows, da Linux con mingw-w64
cargo test                                                 # prove della simulazione
cargo run -- --prova carica cartella                       # copione automatico che salva immagini
```

Versioni fissate: Rust 1.101.0, Bevy 0.20.1, Rapier 0.36.1. Font: Chakra Petch (licenza OFL, in `assets/OFL.txt`).
