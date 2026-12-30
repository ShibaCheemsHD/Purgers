# Da riprendere: 120 FPS (30/12, ferma per limite di Marco)
- Provato: tutto. Unita la 38c; a 360 righe immagine uguale alla 38c (scarto medio 0,8 su 255). Vecchia nota: fino al commit "Distanza prima del colore..." (misurato sulla RTX 4070), il commit dopo
  ritocco finale una volta per quadretto (`last.rs`, `finish.wesl`), niente copia della distanza (`tier.rs::spare_copy`),
  fermi non ricontrollati (`mod.rs::sync`), rumori con metà conti e stessi numeri, ombra saltata sulle facce voltate (`skin.wesl`).
- Prossimi passi: 1) fatto; 2) a 1080 righe (a 360 i quadretti sono da un punto): `--prova pesi --bioma campagna --righe 360 --nemici 40
  --avvio 14 --campioni 1 --voci 24,26 --immagini cartella`, confronto con prima, nessun ERROR nel log; 3) tavolo della guerra
  alleggerito da guardare in immagine (la prova `tavolo` lo apre tardi); 4) suite intera; 5) seconda misura sul PC di Marco, solo col suo via.
