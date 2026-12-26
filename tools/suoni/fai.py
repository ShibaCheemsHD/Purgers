"""Monta i suoni del gioco da registrazioni libere e li chiude in assets/suoni.bin (il formato è in bank.rs).

    python3 tools/suoni/fai.py [A|B|C]

Le registrazioni stanno in `fonti/` (tutte CC0, vedi FONTI.md), le ricette in `kits.py`, gli attrezzi in `dsp.py`.
Servono numpy, scipy e ffmpeg.
"""
import os, struct, sys
import numpy as np
from kits import kit
qui = os.path.dirname(os.path.abspath(__file__))
nome = sys.argv[1] if len(sys.argv) > 1 else 'A'
with open(f'{qui}/../../assets/suoni.bin', 'wb') as f:
    for cue, varianti in kit(nome).items():
        f.write(bytes([len(cue)]) + cue.encode() + bytes([len(varianti)]))
        for x in varianti:
            # la coda sotto i -60 dB non si sente: non la si porta dietro
            fine = np.where(abs(x) > 0.001)[0][-1] + 1
            f.write(struct.pack('<I', fine) + (np.clip(x[:fine], -1, 1) * 32767).astype('<i2').tobytes())
    print(cue, f.tell() // 1024, 'KB')
