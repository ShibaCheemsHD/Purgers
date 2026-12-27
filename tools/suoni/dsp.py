"""Gli attrezzi con cui si montano i suoni: leggere le registrazioni, filtri, sale, voci."""

import functools, os, subprocess
import numpy as np
from scipy import signal as sg

QUI = os.path.dirname(os.path.abspath(__file__))
FONTI = QUI + '/fonti/'


@functools.cache
def raw(n, ch=1):
    "una registrazione di fonti/ com'e', a 48 kHz"
    b = subprocess.run(
        ['ffmpeg', '-v', 'error', '-i', f'{FONTI}{n}.flac', '-ac', str(ch), '-ar', '48000', '-f', 'f32le', '-'],
        capture_output=True,
        check=True,
    ).stdout
    x = np.frombuffer(b, np.float32).astype(np.float64)
    return x if ch == 1 else x.reshape(-1, ch)


R = 48000


def get(n, sp=1.0, at=0.04, dur=None):
    p, r = n.split(':')
    x = raw(p + '-' + r).astype(np.float64)
    a = abs(x)
    s = max(int(np.argmax(a > at * a.max())) - 24, 0)
    x = x[s:]
    if sp != 1.0:
        x = warp(x, np.arange(0, len(x) - 1, sp))
    if dur:
        x = x[: int(dur * R)]
        x = x * np.minimum(1, np.linspace(6, 0, len(x)))
    return x / (abs(x).max() + 1e-9)


def bp(x, lo=None, hi=None, o=2):
    if lo and hi:
        s = sg.butter(o, [lo, hi], 'band', fs=R, output='sos')
    elif lo:
        s = sg.butter(o, lo, 'high', fs=R, output='sos')
    else:
        s = sg.butter(o, hi, 'low', fs=R, output='sos')
    return sg.sosfilt(s, x)


def follow(x, up, dn):
    a = abs(x)
    n = 48
    m = np.maximum.reduceat(a, np.arange(0, len(a), n))
    e = np.zeros(len(m))
    v = 0
    U = np.exp(-n / R / up)
    D = np.exp(-n / R / dn)
    for i, q in enumerate(m):
        v = q + (v - q) * (U if q > v else D)
        e[i] = v
    return np.interp(np.arange(len(x)), np.arange(len(m)) * n, e)


def warp(x, pos):
    "legge x alle posizioni pos senza sporcare: prima si infittisce, e se si accelera si taglia cio' che non ci sta"
    x = np.asarray(x, np.float64)
    sp = (pos[-1] - pos[0]) / max(len(pos) - 1, 1) if len(pos) > 1 else 1
    if sp > 1.02 and len(x) > 64:
        x = sg.sosfiltfilt(sg.butter(8, min(21000 / sp, 23000), 'low', fs=R, output='sos'), x)
    u = sg.resample_poly(x, 4, 1)
    return np.interp(pos * 4, np.arange(len(u)), u)


def mix(*l, n=None):
    n = n or max(int(t * R) + len(x) for x, g, t in l)
    o = np.zeros(n)
    for x, g, t in l:
        i = int(t * R)
        m = min(len(x), n - i)
        o[i : i + m] += x[:m] * g
    return o


rng = np.random.default_rng(7)


def noise(t):
    return rng.standard_normal(int(t * R)) * 0.35


def g(n, sp=1.0, at=0.06, dur=None, pre=24):
    "registrazione: parte dal colpo, a velocita' sp, tagliata a dur"
    if ':' in n:
        return get(n, sp, at, dur)
    x = raw(n).astype(np.float64)
    a = abs(x)
    s = max(int(np.argmax(a > at * a.max())) - pre, 0)
    x = x[s:]
    x = x / (abs(x).max() + 1e-9)
    e = follow(x, 0.002, 0.03)
    x = x * np.clip(e / 0.022, 0, 1) ** 1.5  # il fruscio della registrazione si chiude con la coda
    if sp != 1.0:
        x = warp(x, np.arange(0, len(x) - 1, sp))
    if dur:
        x = x[: int(dur * R)].copy()
        x *= np.minimum(1, np.linspace(6, 0, len(x)))
    return x / (abs(x).max() + 1e-9)


def fat(x, d, ceil=0.97, win=0.0015):
    "limitatore con anticipo: piu' d, piu' pieno"
    y = x / (abs(x).max() + 1e-9) * 10 ** (d / 20)
    n = int(win * R) | 1
    from scipy.ndimage import maximum_filter1d, uniform_filter1d

    e = maximum_filter1d(abs(y) if y.ndim == 1 else abs(y).max(1), n * 2 + 1)
    gr = np.minimum(1, ceil / np.maximum(e, 1e-9))
    # rilascio 60 ms
    o = np.empty_like(gr)
    v = 1.0
    k = 1 - np.exp(-1 / (R * 0.06))
    st = 16
    h = gr[::st]
    from math import exp

    K = 1 - exp(-st / (R * 0.06))
    hh = np.empty_like(h)
    for i, q in enumerate(h):
        v = q if q < v else v + (q - v) * K
        hh[i] = v
    o = np.minimum(np.interp(np.arange(len(gr)), np.arange(len(hh)) * st, hh), gr)
    o = uniform_filter1d(o, n)
    return y * (o if y.ndim == 1 else o[:, None])


def end(x, ms=8):
    n = min(int(ms * R / 1000), len(x))
    w = np.linspace(1, 0, n)
    x = x.copy()
    x[-n:] *= w if x.ndim == 1 else w[:, None]
    return x


def trim(x, db=-52):
    a = abs(x) if x.ndim == 1 else abs(x).max(1)
    j = np.where(a > a.max() * 10 ** (db / 20))[0]
    return end(x[: j[-1] + 240], 20)


def smix(*l):
    n = max(int(t * R) + len(x) for x, gg, t in l)
    o = np.zeros((n, 2))
    for x, gg, t in l:
        i = int(t * R)
        o[i : i + len(x)] += (x if x.ndim == 2 else x[:, None]) * gg
    return o


# --- cattedrale: riverbero stereo, coda scura e lunga
def ir(t, seed, lo=140, hi=6500, dark=2.2):
    r = np.random.default_rng(seed)
    n = int(t * 1.3 * R)
    q = np.arange(n) / R
    o = np.zeros((n, 2))
    for c in range(2):
        for f0, f1 in ((lo, 500), (500, 1500), (1500, 3500), (3500, hi)):
            T = t / (1 + dark * (f0 / 3500))
            o[:, c] += bp(r.standard_normal(n), f0, f1) * np.exp(-6.9 * q / T)
        o[:, c] *= np.minimum(1, q * 60)
    return o / np.sqrt((o**2).sum(0))


_ir = {}


def hall(x, t=2.6, wet=0.35, pre=0.02):
    if t not in _ir:
        _ir[t] = ir(t, 5)
    s = x if x.ndim == 2 else np.stack([x, x], 1)
    h = _ir[t]
    w = np.stack([sg.fftconvolve(s[:, c], h[:, c]) for c in (0, 1)], 1)
    p = int(pre * R)
    y = np.zeros((p + len(w), 2))
    y[p:] = w * wet
    y[: len(s)] += s
    return y


# --- coro vero (VocalSet, CC BY 4.0)
NN = {'C': 0, 'D': 2, 'E': 4, 'Fs': 6, 'Gs': 8, 'As': 10}


def voice(sec, v, dyn, midi):
    best = None
    for f in os.listdir(FONTI + 'coro'):
        if not f.startswith(sec + '_'):
            continue
        a = f[:-5].split('_')
        if a[1] != v or a[2] != dyn:
            continue
        n = a[3]
        m = NN[n[:-1]] + 12 * (int(n[-1]) + 1)
        d = abs(m - midi)
        if best is None or d < best[0]:
            best = (d, m, f)
    x = raw('coro/' + best[2][:-5], 2)
    s = 2 ** ((midi - best[1]) / 12)
    i = np.arange(0, len(x) - 1, s)
    return np.stack([warp(x[:, c], i) for c in (0, 1)], 1)


def spento(x, db=7.0, da=220):
    "toglie le note: ogni riga che spunta sulle frequenze vicine torna in mezzo a loro. Resta il rumore della materia"
    from scipy.ndimage import median_filter

    n = len(x)
    f, _, S = sg.stft(np.concatenate([x, np.zeros(2048)]), R, nperseg=1024, noverlap=768)
    P = abs(S) ** 2 + 1e-12
    k = np.minimum(1, np.sqrt(10 ** (db / 10) * median_filter(P, size=(25, 1)) / P))
    k[f < da] = 1
    return sg.istft(S * k, R, nperseg=1024, noverlap=768)[1][:n]


def Q(t):
    return np.arange(int(t * R)) / R


def gate(x, t, r=0.012):
    n = int(t * R)
    x = x[: n + int(r * R)].copy()
    k = max(len(x) - n, 0)
    if k:
        x[-k:] *= np.linspace(1, 0, k) if x.ndim == 1 else np.linspace(1, 0, k)[:, None]
    return x
