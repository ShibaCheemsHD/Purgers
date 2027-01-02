# 120 FPS: a che punto è (2/1)
- Seconda misura sulla 4070: 12,1 ms (83 fps) in campagna, 75-81 in combattimento. Numeri per voce nella memoria, `prestazioni-120.md`.
- Dopo la misura, stessa immagine, NON misurati: nascosti non più saltati (`tier.rs`), luce `whole_light` e terreno in due passate
  (`skin.wesl`). I conti di prima restano nelle voci 26 e 27 di `--prova pesi`.
- Bordi: scelto da Marco l'SMAA al grado medio (`Tier.trim` in `tier.rs`), già nella prova 48. Voce 28 di `pesi` = quattro campioni, 29 = FXAA.
- Contorni (2/1), APPROVATI da Marco alle 11:01: quadretti piccoli oltre 2,2 m (`CLOSE`, `little` in `finish.wesl`), quadretti sui bordi
  dei pezzi grandi sullo schermo (`seam`, `Pixels::Parts`), linea sottile sui nemici (`ink.wesl`, `foe`). La distanza esatta
  arriva dal `ViewDepthStencilTexture` (`last.rs`). Foto in `project-files/pixel-modelli`.
- Terza misura: voci 0,4,26,27,28,29 più la folla. Solo col suo via ("Più tardi, te lo dico io", 2/1). Programma da ricompilare.
- Botte sulla carne (`dent.rs`): ora stanno in un `ShaderBuffer` e non nel materiale. Prima ogni colpo cambiava il materiale di tutto,
  e Bevy rimandava alla scheda ogni oggetto a ogni fotogramma. Regola: mai toccare `Assets<Skin>` a ogni fotogramma. Resta
  `style::wear`, due volte al secondo mentre cambia il tempo: possibile causa di scatti.
- Poi: processore in combattimento (pezzi 2 ms, simulazione, ammaccature 1,15; filo del disegno 9-10 ms, scatti fino a 128 ms).

## 02/01, dopo la terza misura
- Terza misura (d78defa): campagna 9,0 ms, 30 nemici 98-112 fps. Il limite è il filo del disegno (dati 2,5 + gruppi 2,6 + ordini 2,4), la scheda aspetta.
- Scatti: `spit::grids()` al caricamento, `BULKY` 40 in `mesh.rs`. Per rivederli senza scheda: `cargo test --release passi_lenti -- --ignored --nocapture`. Nel registro: `LENTO passo`, `LENTO pezzi`.
- Quarta misura pronta in `/mnt/project-files/misura-120e` (zip a pezzi, due exe): `Purgers-misura.exe` per fps e scatti, `Purgers-sistemi.exe` (`--features misura`, scrive `purgers-sistemi.txt`) per i tempi di ogni sistema. Stessi argomenti `--prova folla --bioma campagna --righe 1440 --tappa 5`. Solo col via di Marco.
- I tempi dei sistemi presi nel container sono falsi: il disegno finto occupa i processori.

## 02/01, dopo la quarta misura
- Quarta misura (2446d76): quiete 130 fps, 30 nemici 105-120, 60 nemici 93-114; scatti oltre 40 ms da 13 a 4. Filo del disegno 8,7 ms: 2,1 di `allocate_and_free_meshes`, 1,4 di invio ordini, 0,7 di `prepare_preprocess_bind_groups`, 0,45 di luci ripartite dalla scheda.
- Fatto dopo, non misurato: `view/fluid.rs` (effetti e corvi riscrivono i vertici nel posto che hanno), piedi, orda lontana, erba e nidi rifatti solo se serve. `--conti` scrive le mesh toccate a ogni fotogramma: in quiete zero.
- Da provare se non basta: luci ripartite dal processore (`GlobalClusterSettings::gpu_clustering = None`), `sync` (0,85 ms).
- Quinta misura pronta in `/mnt/project-files/misura-120f` (zip a pezzi, gli stessi due exe, ramo unito alla base e667c14). Tre giri: `Purgers-misura.exe`, lo stesso con `--luci-processore`, `Purgers-sistemi.exe`. Cartelle dei risultati diverse. Solo col via di Marco.

## 02/01, dopo la quinta misura
- Marco: i 120 devono reggere con Chrome, Discord e Wallpaper Engine aperti. Ora limita la scheda (era già al 30% per gli altri). Obiettivo mio: circa 6 ms di scheda a fotogramma.
- Corvi solo se inquadrati; luci ripartite dal processore di serie (`--luci-scheda` = come prima), immagine uguale.
- `--quota 0.85` (`tier::share`, `larger.wesl`): mondo con l'85% delle righe riportato a misura con Catmull-Rom. Aspetta il sì di Marco (foto in `project-files/quota-righe`), spento di serie.
- Sesta misura pronta sul PC in `purgers-misura\Misura120g\Purgers-misura.exe`, argomenti `--prova folla --bioma campagna --righe 1440 --tappa 5 --alterna`: intero e 85% a turno nello stesso combattimento. Solo col via di Marco. Nei conti scartare il primo secondo di ogni tappa.

## 02/01, dopo la sesta misura (16:10, scheda già al 31-45% a riposo per gli altri programmi)
- 30 nemici: righe intere 105-110 fps, 85% 122-131, 75% 144. 60 nemici: intere 105, 85% 111-114, 75% 114: lì limita il PROCESSORE (gioco 7 ms in media, punte 14), togliere punti non serve. Quiete: intere 105 (93-132), 85% 121 (99-133).
- L'85% è di serie al grado medio (`Tier.share`), come deciso da Marco ("Sì, se serve ai 120"). `--quota 1.0` lo toglie nelle prove.
- Facce girate via: già scartate in ogni passata, ombre comprese (`cull_mode` Back di serie; due lati solo per i pezzi rotti, il vetro e poco altro). Il colore solo sui punti visibili (`early`).
- Prossimo: processore con 60 nemici, poi `skin.wesl` in varianti più corte. Riscrivere la base del disegno: solo col sì di Marco.

## 02/01, settima misura (17:26: LTO + mimalloc + pelle corta; scheda allo 0% prima di partire, quindi NON vale come prova coi programmi aperti)
- 85%: 30 nemici 148 fps (peggiore secondo 139), 60 nemici 137 (123), quiete 154 (143). Intere: 124 (120), quiete 133 (125). Nessun secondo sotto 120.
- Gioco 5,3 ms con 60 nemici (era 7), filo del disegno circa 5 (era 6). Merito quasi tutto di `lto=fat`, `codegen-units=1`: lo fa `tools/build-windows.sh`, circa 20 minuti la prima volta.
- Pelle corta (`Ways::REAL`, `LAIR`, `SOIL`; terreno in `Mats.8`): 2-6 fps, immagine uguale. `--colore-prima` rimette i rami; `--alterna` li confronta nello stesso giro.
- Da fare: ripetere coi programmi che pesano davvero sulla scheda; fotogrammi singoli fino a 40 ms. Il blocco di 1-6 s al cambio di dettaglio è solo delle prove (`synchronous_pipeline_compilation` in `main.rs`): nel gioco vero i pezzi si compilano in sottofondo e per quel tempo non si vedono (mai guardato).
- Scartati dopo la ricerca in rete: DLSS, visibility buffer, geometria virtuale, VRS (wgpu non ce l'ha), altro motore fisico.
