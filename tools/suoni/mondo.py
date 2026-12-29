"""I suoni del mondo (tuoni, pioggia, vento, stormi), in una banca a parte: assets/suoni-mondo.bin, stesso formato dell'altra.

    python3 tools/suoni/mondo.py

Il tuono e i corvi sono registrazioni (vedi FONTI.md); la pioggia è fatta goccia per goccia.
"""
import os
import numpy as np
from scipy import signal as sg
import dsp
from dsp import R, bp, mix, raw
from fai import chiudi
from kits import forza, onde, ring

BANCA = os.path.dirname(os.path.abspath(__file__)) + '/../../assets/suoni-mondo.bin'


def tratto(nome, sp=1.0):
    x = raw(nome).astype(np.float64)
    if sp != 1.0:
        x = dsp.warp(x, np.arange(0, len(x) - 1, sp))
    return x / abs(x).max()


def tuono(i):
    "lo schiocco, poi il cielo che rotola: la stessa registrazione a più velocità, ognuna più in ritardo"
    r = np.random.default_rng(40 + i)
    s = [(tratto('v2_thunder_01', 0.62 + 0.06 * i), 1.0, 0.0), (tratto('bang_0%d' % [4, 6, 8][i % 3], 0.5), 0.5, 0.0)]
    for k in range(5):
        x = bp(tratto('v2_thunder_01', r.uniform(0.28, 0.5)), 28, 420 - 50 * k)
        s.append((x / abs(x).max(), 0.75 * 0.78**k, 0.25 + 0.55 * k + r.uniform(0, 0.4)))
    x = mix(*s)
    x = x[: int(7.5 * R)]
    return x * np.minimum(1, np.linspace(4, 0, len(x)))


def pioggia(i):
    "gocce su terra e foglie: tante piccole e lontane, poche grosse e vicine"
    r = np.random.default_rng(9)
    t = 7.0
    n = int(t * R)
    fuori = np.zeros(n)
    for quante, dura, lo, hi, forte in [(9000, 0.004, 2200, 9000, 0.25), (1600, 0.010, 900, 5000, 0.6), (160, 0.022, 350, 2200, 1.0)]:
        colpi = np.zeros(n)
        colpi[r.integers(0, n, int(quante * t))] = r.uniform(0.2, 1, int(quante * t)) ** 2 * r.choice([-1, 1], int(quante * t))
        e = np.exp(-np.arange(int(dura * 5 * R)) / (dura * R)) * r.normal(size=int(dura * 5 * R))
        x = bp(sg.fftconvolve(colpi, e)[:n], lo, hi)
        fuori += x / np.sqrt((x**2).mean()) * forte
    return ring(fuori * onde(t, 1.2, 0.8, 4))


def bufera(i):
    "il vento largo di un temporale che arriva: si sente nei rami"
    t = 11.0
    r = dsp.rng.normal
    return ring(
        bp(r(size=int(t * R)), 60, 380) * onde(t, 0.6, 0.35, 5) + bp(r(size=int(t * R)), 900, 3800) * onde(t, 0.9, 0.05, 6) * 0.30,
        1.0,
    )


def stormo(i):
    "un branco di corvi che si alza: ali che sbattono fitte e versi sovrapposti"
    r = np.random.default_rng(70 + i)
    s = []
    for _ in range(9):
        s.append((tratto('sp-misc_crow', r.uniform(0.75, 1.15)), r.uniform(0.3, 1.0), r.uniform(0.05, 1.7)))
    for _ in range(70):
        t = r.uniform(0, 1.9)
        a = tratto(['axe-swing-1', 'axe-swing-2', 'axe-swing-4'][r.integers(3)], r.uniform(1.5, 2.4))[: int(0.11 * R)]
        s.append((bp(a, 250, 2600) * np.hanning(len(a)), r.uniform(0.2, 0.7) * (1 - 0.4 * t), t))
    x = mix(*s)
    return x * np.minimum(1, np.linspace(5, 0, len(x)))


def belato(i):
    "una pecora sola: si tiene la voce e si toglie il prato dietro"
    x = bp(tratto('sheep_%d' % (i + 1)), 260, 7000)
    n = int(0.04 * R)
    forma = np.sqrt(np.convolve(x**2, np.ones(n) / n, 'same'))
    return x * np.clip(forma / forma.max() * 3.2 - 0.35, 0, 1) ** 1.3


def sbuffo(i):
    "il cervo soffia dal naso, due colpi di fiato"
    r = np.random.default_rng(300 + i)
    s = []
    for forte, t, dura in [(1.0, 0.0, 0.16), (0.55, 0.26 + 0.05 * i, 0.24)]:
        n = int(dura * 3 * R)
        k = np.arange(n) / R
        x = r.normal(size=n)
        x = bp(x, 380, 1500) + 0.35 * bp(x, 1800, 5200)
        frullo = 1 + 0.5 * np.sin(2 * np.pi * (27 + 3 * i) * k)
        s.append((x * frullo * np.minimum(1, k / 0.018) * np.exp(-k / dura * 1.6), forte, t))
    return mix(*s)


def strizzo(i):
    "il verso corto di chi prende una pacca: l'attacco di un belato, che sale e si strozza"
    x = belato(i)
    da = int(np.argmax(abs(x) > 0.25 * abs(x).max()))
    x = x[da : da + int(0.62 * R)]
    # sale di tono mentre si schiaccia
    passo = np.interp(np.arange(len(x)), [0, 0.10 * R, 0.34 * R, len(x)], [1.15, 1.75, 1.35, 1.1])
    dove = np.cumsum(passo)
    x = dsp.warp(x, dove[dove < len(x) - 1])
    k = np.linspace(0, 1, len(x))
    return x * np.minimum(1, k / 0.02) * np.minimum(1, (1 - k) / 0.35)


def pelo(i):
    "una pacca sulla lana: un tonfo morbido"
    r = np.random.default_rng(330 + i)
    n = int(0.16 * R)
    k = np.arange(n) / R
    x = r.normal(size=n)
    return bp(x, 90, 420) * np.exp(-k / 0.035) * 1.4 + bp(x, 700, 3200) * np.exp(-k / 0.02) * 0.5


if __name__ == '__main__':
    tutti = {
        'Thunder': [forza(tuono(i), 0.30) for i in range(3)],
        'Flock': [forza(stormo(i), 0.24) for i in range(3)],
        'Bleat': [forza(belato(i), 0.24) for i in range(4)],
        'Squeak': [forza(strizzo(i), 0.26) for i in range(4)],
        'Snort': [forza(sbuffo(i), 0.20) for i in range(3)],
        'Fur': [forza(pelo(i), 0.16) for i in range(3)],
        'LoopRain': [pioggia(0)],
        'LoopGale': [bufera(0)],
    }
    with open(BANCA, 'wb') as f:
        f.write(b''.join(chiudi(n, v) for n, v in sorted(tutti.items())))
    for n, v in tutti.items():
        print(n, [round(len(x) / R, 1) for x in v])
    print(os.path.getsize(BANCA) // 1024, 'KB')
