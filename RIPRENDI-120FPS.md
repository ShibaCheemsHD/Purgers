# Da riprendere: 120 FPS (30/12, ferma per limite di Marco)
- Provato: tutto fino al commit "Distanza prima del colore..." (misurato sulla RTX 4070). Il commit dopo compila soltanto, non è mai stato visto girare:
  ritocco finale una volta per quadretto (`last.rs`, `finish.wesl`), niente copia della distanza (`tier.rs::spare_copy`),
  fermi non ricontrollati (`mod.rs::sync`), rumori con metà conti e stessi numeri, ombra saltata sulle facce voltate (`skin.wesl`).
- Prossimi passi: 1) unire 02504b2 (prova 38: tocca finish.wesl, skin.wesl, mod.rs); 2) `--prova pesi --bioma campagna --righe 360 --nemici 40
  --avvio 14 --campioni 1 --voci 24,26 --immagini cartella`, confronto con prima, nessun ERROR nel log; 3) tavolo della guerra
  alleggerito da guardare in immagine (la prova `tavolo` lo apre tardi); 4) suite intera; 5) seconda misura sul PC di Marco, solo col suo via.
