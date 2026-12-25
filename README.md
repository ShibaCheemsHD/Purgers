# Purgers

Un angelo della compagnia di pulizie parte dal deposito, si butta in una zona generata a caso, purifica i nidi e torna su col montacarichi.

## Come si gioca

1. **Menu**: inizia partita, opzioni, chiudi il gioco. Frecce e Invio, oppure il mouse.
2. **Deposito**: il tavolo mostra la prossima zona in miniatura (E ne sceglie un'altra); la porta gialla e nera porta al campo prova; saltando nella botola comincia il turno.
3. **Turno**: quattro nidi sparsi su una mappa di 280 metri. Bastano due nidi purificati; il montacarichi si chiama con E e arriva dopo un minuto. Tre ricambi prima di perdere il turno.

Le opzioni stanno in `purgers-opzioni.txt`, accanto all'eseguibile.

## Comandi

| Tasto | Cosa fa |
| --- | --- |
| WASD, Shift, Spazio | muoviti, corri, salta |
| Ctrl | colpo d'ala: scatto dove vai, da fermo in alto |
| 1 / 2 / 3, Q o rotella | Caldaia / Punzone / Raschiatoio |
| Mouse sinistro | spara, o falcia col Raschiatoio |
| Mouse destro | mira in prima persona; col Raschiatoio si tiene e si rilascia per fare leva |
| R | ricarica; la Caldaia sfiata il vapore in avanti |
| E | nel deposito usa ciò che hai davanti, nel turno chiama il montacarichi |
| Esc | pausa |
| 8 | campo prova: ricomincia davanti al prossimo nido (grembo, ossario, cripta) |
| 4 / 5 / 6 / 7 | campo prova: nemici fermi / branco / sciame / rigattiere |
| F1 / F2 / F5 | campo prova: tutti fermi / tutti all'attacco / ricomincia |
| V / B | stile grafico / tratto |
| H | nascondi i comandi |

## Com'è fatto

- `src/sim`: il gioco vero, a passo fisso, senza grafica. Riceve `Input` per ogni giocatore e produce eventi. È separato apposta per il futuro co-op.
  - `voxel.rs` griglie di cubetti, scavo, raggi · `matter.rs` materie · `prop.rs` strutture · `flayed.rs`, `flea.rs`, `hoarder.rs` nemici · `swarm.rs` sciame, rito, portale · `arms.rs` armi e colpo d'ala · `nest.rs` nidi e sporco · `plan.rs` piante dei nidi · `loom.rs` telai che tessono i nemici · `lair.rs` forme dei nidi · `soil.rs` terreno con buche e colline · `path.rs` strade di chi insegue · `shift.rs` zona generata, turno, montacarichi · `depot.rs` deposito · `tests.rs` prove
- `src/view`: disegno, telecamera, particelle, suoni, scritte. Legge la simulazione e basta.
  - `flow.rs` giro del gioco, menu, opzioni, rapporto · `load.rs` mondi costruiti in sottofondo · `scene.rs` scenografia di ogni mondo · `opts.rs` opzioni salvate

Per cambiare le regole del turno (nidi richiesti, ricambi, attesa): le costanti in cima a `src/sim/shift.rs`. Per cambiare il peso delle armi: le costanti in cima a `src/sim/arms.rs`. Il test `quanto_regge_uno_scorticato` stampa quanti colpi servono.

## Compilare

```
cargo run --release                                        # sul proprio sistema
cargo build --release --target x86_64-pc-windows-gnu       # Windows, da Linux con mingw-w64
cargo test                                                 # prove della simulazione
cargo run -- --prova deposito cartella                       # copione automatico che salva immagini
cargo run -- --prova partita cartella --nido 1            # partita automatica dentro un nido, per scoprire i crash
```

Versioni fissate: Rust 1.101.0, Bevy 0.20.1, Rapier 0.36.1. Font: Chakra Petch (licenza OFL, in `assets/OFL.txt`).
