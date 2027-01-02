# 120 FPS: a che punto è (2/1)
- Seconda misura sulla 4070: 12,1 ms (83 fps) in campagna, 75-81 in combattimento. Numeri per voce nella memoria, `prestazioni-120.md`.
- Dopo la misura, stessa immagine, NON misurati: nascosti non più saltati (`tier.rs`), luce `whole_light` e terreno in due passate
  (`skin.wesl`). I conti di prima restano nelle voci 26 e 27 di `--prova pesi`.
- Bordi: scelto da Marco l'SMAA al grado medio (`Tier.trim` in `tier.rs`), già nella prova 48. Voce 28 di `pesi` = quattro campioni, 29 = FXAA.
- Contorni (2/1), nel ramo ma da approvare: quadretti piccoli oltre 2,2 m (`CLOSE`, `little` in `finish.wesl`), quadretti sui bordi
  dei pezzi grandi sullo schermo (`seam`, `--pixel 3`, NON di serie), linea sottile sui nemici (`ink.wesl`, `foe`). La distanza esatta
  arriva dal `ViewDepthStencilTexture` (`last.rs`). Foto in `project-files/pixel-modelli`.
- Terza misura: voci 0,4,26,27,28,29 più la folla. Solo col suo via ("Più tardi, te lo dico io", 2/1). Programma da ricompilare.
- Botte sulla carne (`dent.rs`): ora stanno in un `ShaderBuffer` e non nel materiale. Prima ogni colpo cambiava il materiale di tutto,
  e Bevy rimandava alla scheda ogni oggetto a ogni fotogramma. Regola: mai toccare `Assets<Skin>` a ogni fotogramma. Resta
  `style::wear`, due volte al secondo mentre cambia il tempo: possibile causa di scatti.
- Poi: processore in combattimento (pezzi 2 ms, simulazione, ammaccature 1,15; filo del disegno 9-10 ms, scatti fino a 128 ms).
