# Purgers

Banco di prova: nemici che si scavano e perdono pezzi, strutture che crollano, tre armi e tre grandi nidi da assaltare e purificare.

## Comandi

| Tasto | Cosa fa |
| --- | --- |
| WASD, Shift, Spazio | muoviti, corri, salta |
| Ctrl | colpo d'ala: scatto dove vai, da fermo in alto |
| 1 / 2 / 3, Q o rotella | Caldaia / Punzone / Raschiatoio |
| Mouse sinistro | spara, o falcia col Raschiatoio |
| Mouse destro | mira in prima persona; col Raschiatoio si tiene e si rilascia per fare leva |
| R | ricarica; la Caldaia sfiata il vapore in avanti |
| 8 | ricomincia davanti al prossimo nido (grembo, ossario, cripta) |
| 4 / 5 / 6 / 7 | nemici fermi / branco / sciame / rigattiere |
| F1 / F2 / F5 | tutti fermi / tutti all'attacco / ricomincia |
| V / B | stile grafico / tratto |
| H / Esc | nascondi i comandi / libera il mouse |

## Com'è fatto

- `src/sim`: il gioco vero, a passo fisso, senza grafica. Riceve `Input` per ogni giocatore e produce eventi. È separato apposta per il futuro co-op.
  - `voxel.rs` griglie di cubetti, scavo, raggi · `matter.rs` materie · `prop.rs` strutture · `flayed.rs`, `flea.rs`, `hoarder.rs` nemici · `swarm.rs` sciame, rito, portale · `arms.rs` armi e colpo d'ala · `nest.rs` nidi e sporco · `plan.rs` piante dei nidi · `loom.rs` telai che tessono i nemici · `lair.rs` forme dei nidi · `soil.rs` terreno con buche e colline · `path.rs` strade di chi insegue · `tests.rs` prove
- `src/view`: disegno, telecamera, particelle, suoni, scritte. Legge la simulazione e basta.

Per cambiare il peso delle armi: le costanti in cima a `src/sim/arms.rs`. Il test `quanto_regge_uno_scorticato` stampa quanti colpi servono.

## Compilare

```
cargo run --release                                        # sul proprio sistema
cargo build --release --target x86_64-pc-windows-gnu       # Windows, da Linux con mingw-w64
cargo test                                                 # prove della simulazione
cargo run -- --prova nido cartella                       # copione automatico che salva immagini
cargo run -- --prova partita cartella --nido 1            # partita automatica dentro un nido, per scoprire i crash
```

Versioni fissate: Rust 1.101.0, Bevy 0.20.1, Rapier 0.36.1. Font: Chakra Petch (licenza OFL, in `assets/OFL.txt`).
