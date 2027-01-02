# 120 FPS: a che punto è (30/12, sera)
- Seconda misura sulla 4070: 12,1 ms (83 fps) in campagna, 75-81 in combattimento. Numeri per voce nella memoria, `prestazioni-120.md`.
- Dopo la misura, stessa immagine, NON misurati: nascosti non più saltati (`tier.rs`), luce `whole_light` e terreno in due passate
  (`skin.wesl`). I conti di prima restano nelle voci 26 e 27 di `--prova pesi`.
- Chiesto a Marco: bordi con quattro campioni (ora) oppure ripassati alla fine (voce 28, SMAA; 29, FXAA). Se dice sì: in `tier.rs`
  `msaa: Msaa::Off` al grado medio e `Smaa` sulla camera in `wear`. Foto in `project-files/bordi-morbidi`.
- Terza misura: voci 0,4,26,27,28,29 più la folla. Solo col suo via.
- Botte sulla carne (`dent.rs`): ora stanno in un `ShaderBuffer` e non nel materiale. Prima ogni colpo cambiava il materiale di tutto,
  e Bevy rimandava alla scheda ogni oggetto a ogni fotogramma. Regola: mai toccare `Assets<Skin>` a ogni fotogramma. Resta
  `style::wear`, due volte al secondo mentre cambia il tempo: possibile causa di scatti.
- Poi: processore in combattimento (pezzi 2 ms, simulazione, ammaccature 1,15; filo del disegno 9-10 ms, scatti fino a 128 ms).
