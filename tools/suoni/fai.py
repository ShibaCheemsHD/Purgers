"""Monta i suoni del gioco da registrazioni libere e li chiude in assets/suoni.bin (il formato è in bank.rs).

    python3 tools/suoni/fai.py [Nome ...]

Con dei nomi (Stone, 'El(2, true)') rifà solo quelli e lascia gli altri come stanno. Le registrazioni stanno in
`fonti/` (da dove vengono è in FONTI.md), le ricette in `kits.py` e `materie.py`, gli attrezzi in `dsp.py`.
Servono numpy, scipy, ffmpeg, cc e fluidsynth coi suoi strumenti (`apt install fluidsynth fluid-soundfont-gm`).
"""
import multiprocessing, os, struct, sys, zlib
import numpy as np
import dsp
from kits import KIT, make

BANCA = os.path.dirname(os.path.abspath(__file__)) + '/../../assets/suoni.bin'


def leggi():
    "la banca com'è adesso: nome -> i suoi byte"
    b = open(BANCA, 'rb').read()
    tutti, p = {}, 0
    while p < len(b):
        a, n = p, b[p]
        nome, varianti = b[p + 1 : p + 1 + n].decode(), b[p + 1 + n]
        p += n + 2
        for _ in range(varianti):
            canali, lungo = struct.unpack_from('<BI', b, p)
            p += 5 + canali * lungo * 2
        tutti[nome] = b[a:p]
    return tutti


def chiudi(nome, varianti):
    f = bytes([len(nome)]) + nome.encode() + bytes([len(varianti)])
    for x in varianti:
        # quasi uguale nelle due orecchie: il secondo canale non serve
        if x.ndim == 2 and ((x[:, 0] - x[:, 1]) ** 2).sum() < 1e-3 * ((x[:, 0] + x[:, 1]) ** 2).sum():
            x = x.mean(1)
        lati = np.atleast_2d(x.T)
        f += struct.pack('<BI', len(lati), lati.shape[1])
        f += (np.clip(lati, -1, 1) * 32767).round().astype('<i2').tobytes()
    return f


def uno(nome):
    # il caso dipende solo dal nome: rifare la banca senza cambiare ricette dà lo stesso file
    dsp.rng.bit_generator.state = np.random.default_rng(zlib.crc32(nome.encode())).bit_generator.state
    return nome, chiudi(nome, make(nome))


if __name__ == '__main__':
    nomi = sys.argv[1:] or list(KIT)
    tutti = leggi() if sys.argv[1:] else {}
    with multiprocessing.Pool() as p:
        tutti.update(p.imap_unordered(uno, nomi))
    with open(BANCA, 'wb') as f:
        f.write(b''.join(tutti[n] for n in sorted(tutti)))
    print(len(tutti), 'suoni,', os.path.getsize(BANCA) // 1024, 'KB')
