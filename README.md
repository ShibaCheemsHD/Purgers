# Purgers

Un angelo della compagnia di pulizie parte dal deposito, si butta in una zona generata a caso, purifica i nidi e torna su col montacarichi.

## Come si gioca

1. **Menu**: inizia partita, comandi, opzioni, chiudi il gioco. Frecce e Invio, oppure il mouse; le barre delle opzioni si trascinano.
2. **Deposito**: ogni postazione si apre con E. Il tavolo mostra la mappa della prossima zona e permette di sceglierne un'altra; la rastrelliera spiega le tre armi; al banco dei miracoli si preparano i due elementi e il primo pezzo di ognuna delle quattro cartucce; la porta gialla e nera porta al campo prova; ci si butta nella botola per partire.
3. **Turno**: cinque nidi enormi (il Grembo è lungo 320 metri) su una mappa di circa un chilometro per lato, sempre di un solo bioma: campagna, borgo o foresta. In mezzo ci sono i punti di interesse: capsule con le casse, un sacello che cura, gole isolate, cantieri, carogne. Oltre il bordo c'è il buio: rallenta, consuma e in pochi secondi tira sotto, e costa un ricambio. Bastano due nidi purificati; il montacarichi si chiama con E e arriva dopo un minuto. Tre ricambi prima di perdere il turno. Il secondo attacco di ogni cartuccia si trova in giro: uno nel punto di interesse più vicino a dove si atterra, uno in fondo a ogni nido. Un nido purificato lascia un Anello, che apre un posto in più. Ogni miracolo consuma Grazia, la barra sopra le cartucce: elemento, attacchi e Piaga ne alzano insieme il consumo e la ricarica, in base alla potenza. La Grazia torna piano da sola e molto più in fretta uccidendo con le armi; i nemici uccisi dai soli miracoli non ne danno.

Le opzioni stanno in `purgers-opzioni.txt`, accanto all'eseguibile.

## Comandi

| Tasto | Cosa fa |
| --- | --- |
| WASD, Shift, Spazio | muoviti, corri (consuma fiato), salta |
| Ctrl | colpo d'ala: scatto dove vai, da fermo in alto; costa un quarto del fiato. **Tenuto premuto**, dopo 10 secondi senza ferite: volo raso terra, si va dove si guarda e si sfonda ciò che si ha davanti; Ctrl con A o D fa un avvitamento che sposta di quattro metri; un colpo preso, S, un clic o Ctrl da solo lo chiudono |
| 1 / 2 / 3 o rotella | Caldaia / Punzone / Raschiatoio |
| Q, poi un tasto a tempo | l'aureola lascia la testa e si stringe sul mirino; quando si chiude: clic sinistro o destro = attacchi, Spazio = difesa, Ctrl = movimento. A tempo il miracolo è pieno e torna parte della Grazia, fuori tempo esce più debole |
| 1 / 2 / 3 / 4 vicino a un pezzo, a una Piaga o a un Anello | lo monta in quella cartuccia (1 e 2 attacco, 3 difesa, 4 movimento) |
| Mouse sinistro | spara; col Raschiatoio un colpo leggero che si ripete finché vuoi e si interrompe in qualunque punto |
| Mouse destro | mira in prima persona; col Raschiatoio si tiene premuto per caricare a lama bassa: raschia, spinge via chi sta davanti e, lasciando il tasto, lancia il rotolo |
| R | ricarica; la Caldaia sfiata il vapore in avanti |
| T | in turno: chiama dal cielo la stazione che riempie le scorte e cura (la prima dopo un minuto, poi ogni tre); schiaccia chi ci sta sotto |
| E | nel deposito usa ciò che hai davanti, nel turno apre le casse di munizioni e chiama il montacarichi |
| Tab | in turno: mappa della zona e miracoli montati; il gioco non si ferma |
| Esc | pausa, o chiude il foglio aperto |
| 8 | campo prova: ricomincia davanti al prossimo nido (grembo, ossario, cripta) |
| 4 / 5 / 6 / 7 | campo prova: nemici fermi / branco / sciame / rigattiere |
| F1 / F2 / F5 | campo prova: tutti fermi / tutti all'attacco / ricomincia |
| V / B | campo prova: stile grafico / tratto |
| H | campo prova: nascondi i comandi |

I tasti di movimento e azione si cambiano dal menu, alla voce Comandi.

## Com'è fatto

- `src/sim`: il gioco vero, a passo fisso, senza grafica. Riceve `Input` per ogni giocatore e produce eventi. È separato apposta per il futuro co-op.
  - `voxel.rs` griglie di cubetti, scavo, raggi · `matter.rs` materie · `prop.rs` strutture · `flayed.rs`, `flea.rs`, `hoarder.rs` nemici · `swarm.rs` sciame, rito, portale · `arms.rs` armi e colpo d'ala · `nest.rs` nidi e sporco · `plan.rs` piante dei nidi · `throat.rs` gole che partoriscono i nemici · `outpost.rs` punti di interesse · `mind.rs` come decidono i nemici · `lair.rs` forme dei nidi · `soil.rs` terreno con buche e colline · `path.rs` strade di chi insegue · `miracle.rs` miracoli: aureola, ruoli, elementi, pezzi, Piaghe, reazioni · `giant.rs` nemici ingigantiti da Golia · `shift.rs` zona generata, turno, montacarichi · `depot.rs` deposito · `tests.rs` prove
- `src/view`: disegno, telecamera, particelle, suoni, scritte. Legge la simulazione e basta.
  - `flow.rs` giro del gioco e cosa fa ogni voce · `sheet.rs` menu, opzioni, fogli del deposito, rapporto · `hud.rs` schermo in partita · `chart.rs` mappa e posti da indicare (`places`) · `ui.rs` e `panel.wesl` colori, caratteri e superfici comuni · `icons.rs` segni disegnati nel codice · `opts.rs` opzioni e tasti salvati · `load.rs` mondi costruiti in sottofondo · `scene.rs` scenografia di ogni mondo · `day.rs` ora e tempo di ogni zona, sole, nebbia, pioggia; il cielo lo dipingono `clouds.wesl` (nuvole, una volta sola quando si entra) e `sky.wesl` · `miracle.rs` miracoli a schermo · `burst.rs`, `burst.wesl` fumo, fuoco, sangue, scintille, onde · `fx.rs` cosa si vede a ogni evento · `sound/` mixer, scelta del suono e suoni (montati da registrazioni libere con `tools/suoni/fai.py`)

Per cambiare le regole del turno (nidi richiesti, ricambi, attesa): le costanti in cima a `src/sim/shift.rs`. Un pezzo nuovo di un miracolo è una voce di `Piece` e il suo ramo in `plan`, in `src/sim/miracle.rs`; lì in cima ci sono anche i tempi dell'aureola (`CLOSE`, `BEAT`, `WEAK`, `REFUND`). I costi dei miracoli sono `Element::worth`, `Piece::cost` e `Plague::cost`: `cargo test --release misura_quanto -- --ignored --nocapture` rimisura la potenza da cui vengono. Per cambiare il peso delle armi: le costanti in cima a `src/sim/arms.rs`. Il test `quanto_regge_uno_scorticato` stampa quanti colpi servono.

## Compilare

```
cargo run --release                                        # sul proprio sistema
cargo build --release --target x86_64-pc-windows-gnu       # Windows, da Linux con mingw-w64
cargo test                                                 # prove della simulazione
cargo run -- --prova deposito cartella                       # copione automatico che salva immagini
cargo run -- --prova schermate cartella                      # tutti i menu e i fogli; `interfaccia` per lo schermo in partita
cargo run -- --prova miracoli cartella --nido 3           # un miracolo dall'impronta alla fine, da 0 a 7
cargo run -- --prova spari cartella --film 566           # filma: 30 fotogrammi al secondo e il sonoro in un .wav
cargo run -- --prova gole cartella --film 400 --da 90   # una Gola che partorisce; `volo` attraversa un nido, `avamposti` i punti di interesse
cargo run -- --prova nidi cartella --conta             # quanti triangoli si disegnano a ogni immagine
cargo run -- --prova cielo cartella --cielo 30             # il cielo tutto intorno: decine l'ora (0 alba, 1 mattina, 2 pomeriggio, 3 tramonto, 4 notte), unità il tempo (0 sereno, 1 nuvoloso, 2 foschia, 3 temporale)
cargo run -- --prova paesaggio cartella --cielo 23         # la zona vera sotto quel cielo, da 8 punti (`--nido` ne sceglie uno)
cargo run -- --prova partita cartella --nido 1            # partita automatica dentro un nido, per scoprire i crash
```

Versioni fissate: Rust 1.101.0, Bevy 0.20.1, Rapier 0.36.1. Font: Purgers, nostro (lo disegna `tools/carattere.py`), e Grenze (licenza OFL, in `assets/OFL.txt`). I pezzi dell'interfaccia sono in `assets/ferri.png`: li scolpisce `--prova ferri` e li mette insieme `tools/ferri.py`.
