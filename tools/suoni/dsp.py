"""Gli attrezzi con cui si montano i suoni: leggere le registrazioni, filtri, sale, strumenti, voci."""

import ctypes, functools, hashlib, os, struct, subprocess, tempfile
import numpy as np
from scipy import signal as sg

QUI = os.path.dirname(os.path.abspath(__file__))
FONTI = QUI + '/fonti/'
NOTE = tempfile.gettempdir() + '/purgers-note'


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


def _svf():
    os.makedirs(NOTE, exist_ok=True)
    so = f'{NOTE}/svf.so'
    subprocess.run(['cc', '-O2', '-shared', '-fPIC', QUI + '/svf.c', '-o', f'{so}.{os.getpid()}', '-lm'], check=True)
    os.replace(f'{so}.{os.getpid()}', so)
    d = np.ctypeslib.ndpointer(np.float64)
    s = ctypes.CDLL(so)
    s.svf.argtypes = [d, d, ctypes.c_double, ctypes.c_int, d, ctypes.c_int]
    return s


_s = _svf()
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


def dec(x, t, hold=0.0):
    k = np.arange(len(x)) / R
    return x * np.exp(-np.maximum(k - hold, 0) / t)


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


def tnh(x):
    "saturazione a frequenza quadrupla: niente armoniche ripiegate, che si sentono come sporco"
    x = np.asarray(x, np.float64)
    if len(x) < 32:
        return np.tanh(x)
    return sg.resample_poly(np.tanh(sg.resample_poly(x, 4, 1, axis=0)), 1, 4, axis=0)[: len(x)]


def drive(x, g):
    return tnh(x * g) / np.tanh(g)


def crush(x, hz, bits=16):
    'il colore del campionatore vecchio senza il suo rumore: solo la banda stretta'
    return sg.sosfilt(sg.butter(4, min(hz * 0.55, 22000), 'low', fs=R, output='sos'), x)


def mix(*l, n=None):
    n = n or max(int(t * R) + len(x) for x, g, t in l)
    o = np.zeros(n)
    for x, g, t in l:
        i = int(t * R)
        m = min(len(x), n - i)
        o[i : i + m] += x[:m] * g
    return o


def sub(f0, f1, k, t, dur=0.4):
    "peso: seno che cade d'intonazione"
    q = np.arange(int(dur * R)) / R
    f = f1 + (f0 - f1) * np.exp(-q * k)
    return np.sin(2 * np.pi * np.cumsum(f) / R) * np.exp(-q / t) * np.minimum(1, q * 1500)


rng = np.random.default_rng(7)


def noise(t):
    return rng.standard_normal(int(t * R)) * 0.35


def steam(t, f0, f1, k):
    q = np.arange(int(t * 6 * R)) / R
    x = noise(t * 6)[: len(q)]
    a = bp(x, f0 * 0.6, min(f0 * 1.8, 20000))
    b = bp(x, f1 * 0.6, f1 * 1.8)
    w = np.exp(-q * k)
    return (a * w + b * (1 - w)) * np.exp(-q / t) * np.minimum(1, q * 900)


def peq(x, f, g, q=0.8):
    A = 10 ** (g / 40)
    w = 2 * np.pi * f / R
    al = np.sin(w) / (2 * q)
    b = [1 + al * A, -2 * np.cos(w), 1 - al * A]
    a = [1 + al / A, -2 * np.cos(w), 1 - al / A]
    return sg.lfilter(np.array(b) / a[0], np.array(a) / a[0], x)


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


def clip(x, d):
    "tosatura morbida asimmetrica: d in dB dentro il tetto"
    y = sg.resample_poly(np.asarray(x, np.float64) * 10 ** (d * 0.8 / 20), 4, 1)
    y = np.where(y > 0, np.tanh(y), np.tanh(y * 0.82) / 0.9)
    y = sg.resample_poly(y, 1, 4)[: len(x)]
    return y - np.mean(y[-100:])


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
    x = raw('coro/' + best[2][:-5], 2)[3840:]
    s = 2 ** ((midi - best[1]) / 12)
    i = np.arange(0, len(x) - 1, s)
    return np.stack([warp(x[:, c], i) for c in (0, 1)], 1)


# --- organo, timpani, campane, ottoni: campioni di FluidR3 (MIT)
def midi(prog, notes, dur, vel=110, chan=0, tail=2.0):
    key = hashlib.md5(repr((prog, notes, dur, vel, chan, tail)).encode()).hexdigest()
    f = f'{NOTE}/{key}'
    os.makedirs(NOTE, exist_ok=True)
    if not os.path.exists(f + '.wav'):

        def vl(n):
            b = [n & 127]
            n >>= 7
            while n:
                b.insert(0, n & 127 | 128)
                n >>= 7
            return bytes(b)

        ev = [(0, bytes([0xC0 | chan, prog]))]
        for nt in notes:
            m, t0 = nt if isinstance(nt, tuple) else (nt, 0)
            ev += [(int(t0 * 960), bytes([0x90 | chan, m, vel])), (int((t0 + dur) * 960), bytes([0x80 | chan, m, 0]))]
        ev.sort(key=lambda a: a[0])
        b = b''
        l = 0
        for t, e in ev:
            b += vl(t - l) + e
            l = t
        b += vl(int(tail * 960)) + b'\xff\x2f\x00'
        open(f + '.mid', 'wb').write(
            b'MThd' + struct.pack('>IHHH', 6, 0, 1, 480) + b'MTrk' + struct.pack('>I', len(b)) + b
        )
        subprocess.run(
            [
                'fluidsynth',
                '-ni',
                '-q',
                '-R',
                '0',
                '-C',
                '0',
                '-g',
                '0.8',
                '-r',
                '48000',
                '-F',
                f + '.wav',
                '/usr/share/sounds/sf2/FluidR3_GM.sf2',
                f + '.mid',
            ],
            capture_output=True,
        )
    r = subprocess.run(
        ['ffmpeg', '-v', 'error', '-i', f + '.wav', '-f', 'f32le', '-ac', '2', '-'], capture_output=True
    ).stdout
    x = np.frombuffer(r, np.float32).reshape(-1, 2).astype(np.float64)
    return x / (abs(x).max() + 1e-9)


def spento(x, db=7.0, da=220):
    "toglie le note: ogni riga che spunta sulle frequenze vicine torna in mezzo a loro. Resta il rumore della materia"
    from scipy.ndimage import median_filter

    n = len(x)
    f, _, S = sg.stft(np.concatenate([x, np.zeros(2048)]), R, nperseg=1024, noverlap=768)
    P = abs(S) ** 2 + 1e-12
    k = np.minimum(1, np.sqrt(10 ** (db / 10) * median_filter(P, size=(25, 1)) / P))
    k[f < da] = 1
    return sg.istft(S * k, R, nperseg=1024, noverlap=768)[1][:n]


def grains(names, n, span, sp=(0.8, 1.6), fall=0.4, dur=0.05, seed=0):
    r = np.random.default_rng(seed)
    return mix(
        *[
            (g(names[r.integers(len(names))], r.uniform(*sp), dur=dur), r.uniform(0.3, 1) * np.exp(-t / fall), t)
            for t in span * r.random(int(n)) ** 1.6
        ]
    )


S16 = 0.11667  # un sedicesimo = un colpo della Caldaia: tutto il gioco batte a 128,6
hz = lambda m: 440 * 2 ** ((m - 69) / 12)


def Q(t):
    return np.arange(int(t * R)) / R


def svf(x, f, q=4.0, m=0):
    x = np.ascontiguousarray(x, np.float64)
    f = np.ascontiguousarray(np.broadcast_to(f, x.shape), np.float64)
    o = np.empty_like(x)
    _s.svf(x, f, q, m, o, len(x))
    return o


def wah(x, f0, f1, t, q=4.0, m=0, dry=0.25):
    "filtro a inviluppo: il timbro del funk"
    k = np.arange(len(x)) / R
    y = svf(x, f1 + (f0 - f1) * np.exp(-k / t), q, m)
    return y + x * dry


def saw(f, n=None, w=0.0):
    f = np.broadcast_to(f, (n,)) if n else f
    d = f / R
    p = np.cumsum(d) % 1
    y = 2 * p - 1
    a = p < d
    b = p > 1 - d
    t = p / d
    y = y - np.where(a, 2 * t - t * t - 1, 0)
    t = (p - 1) / d
    y = y - np.where(b, t * t + 2 * t + 1, 0)
    return y


def sq(f):
    d = f / R
    p = np.cumsum(d) % 1
    return drive(np.where(p < 0.5, 1.0, -1.0), 1)


def zap(f0, f1, k, t, dur=0.3, w='saw', g=2.5):
    "voce da sala giochi: nota che crolla"
    q = Q(dur)
    f = f1 + (f0 - f1) * np.exp(-q * k)
    y = saw(f) if w == 'saw' else sq(f) if w == 'sq' else np.sin(2 * np.pi * np.cumsum(f) / R)
    return tnh(y * g) * np.exp(-q / t) * np.minimum(1, q * 2000)


def fall(x, st, t):
    "la registrazione parte piu' acuta di st semitoni e crolla"
    q = np.arange(len(x) * 2) / R
    i = np.cumsum(2 ** (st * np.exp(-q / t) / 12))
    i = i[i < len(x) - 1]
    return warp(x, i)


def gate(x, t, r=0.012):
    n = int(t * R)
    x = x[: n + int(r * R)].copy()
    k = max(len(x) - n, 0)
    if k:
        x[-k:] *= np.linspace(1, 0, k) if x.ndim == 1 else np.linspace(1, 0, k)[:, None]
    return x


def bit(x, h=11025, b=6, w=0.6):
    x = x / (abs(x).max() + 1e-9)
    return x * (1 - w * 0.6) + crush(x, h * 1.5, b) * w * 0.6


def inst(prog, note, dur=0.3, vel=118, chan=0):
    return trim(midi(prog, [note] if not isinstance(note, list) else note, dur, vel, chan, 0.8).mean(1), -45)


def perc(key, kit=25, sp=1.0):
    x = inst(kit, key, 0.4, 122, 9)
    a = abs(x)
    x = x[max(int(np.argmax(a > 0.05 * a.max())) - 24, 0) :]
    return warp(x, np.arange(0, len(x) - 1, sp))


def gated(x, t=0.20, wet=0.8):
    "riverbero tagliato di netto, anni ottanta"
    h = ir(1.2, 11, 250, 7000, 0.6).mean(1)
    y = sg.fftconvolve(x, h / np.sqrt((h**2).sum()))
    y = gate(y, t, 0.02)
    return mix((x, 1, 0), (y, wet, 0.004))


B22 = np.geomspace(140, 9500, 25)
ENV = sg.butter(2, 38, 'low', fs=R, output='sos')


def vocoder(mod, car, atk=0.004, rel=0.022):
    n = min(len(mod), len(car))
    o = np.zeros(n)
    for l, h in zip(B22[:-1], B22[1:]):
        e = np.maximum(sg.sosfiltfilt(ENV, abs(bp(mod[:n], l, h))), 0)
        c = bp(car[:n], l, h)
        o += c * e * ((l * h) ** 0.5 / 700) ** 0.22
    return o / (abs(o).max() + 1e-9)


def chord_saw(notes, n, glide=0.0, vib=0.0):
    o = np.zeros((n, 2))
    q = np.arange(n) / R
    r = np.random.default_rng(4)
    for j, m in enumerate(notes):
        for d in (-0.10, 0.0, 0.11):
            f = hz(m + d + glide * np.exp(-q / 0.05) + vib * np.sin(2 * np.pi * 6 * q))
            y = saw(f)
            p = 0.5 + 0.4 * np.sign(d) * (1 if j % 2 else -1)
            o[:, 0] += y * (1 - p)
            o[:, 1] += y * p
    return o / len(notes)


def vowels(path, n, sec='T', m=62):
    "voce vera che cambia vocale nel tempo: path=[(t,'oo'),(t,'ah')...]"
    o = np.zeros(n)
    q = np.arange(n) / R
    T = [p[0] for p in path]
    for v in {p[1] for p in path}:
        w = np.interp(q, T, [1.0 if p[1] == v else 0.0 for p in path])
        x = np.concatenate([voice(sec, v, 'mf', m).mean(1)] * (n // (6 * R) + 1))[4800 : 4800 + n]
        o += x / np.sqrt((x**2).mean()) * w
    return o


def robo(notes, path, dur, glide=-2.0, bright=0.25, low=True):
    "angeli robot: vocali vere che modellano un accordo di sintetizzatore, piu' un filo di coro intonato"
    n = int(dur * R)
    car = chord_saw(notes, n, glide) + 0.03 * np.random.default_rng(2).standard_normal((n, 2))
    mo = vowels(path, n)
    v = np.stack([vocoder(mo, car[:, c]) for c in (0, 1)], 1)
    hi = np.stack([vocoder(vowels(path, n, 'S', 74), car[:, c]) for c in (1, 0)], 1)
    o = v + hi * 0.6
    o = np.stack([peq(tnh(o[:, c] / (abs(o).max() + 1e-9) * 1.1), 2600, 4, 0.7) for c in (0, 1)], 1)
    if low:
        o += (
            tnh(saw(hz(min(notes) - 12 + glide * np.exp(-np.arange(n) / R / 0.05))) * 1.5) * 0.0
            + zap(hz(min(notes) - 12), hz(min(notes) - 12), 1, 99, dur, 'sq', 1.2)[:n] * 0.10
        )[:, None]
    return o / abs(o).max()


def chop(x, pat, step=S16, hold=0.72):
    "pat: intensita' per sedicesimo"
    n = int(step * R)
    o = np.zeros((n * len(pat), 2))
    q = np.arange(n) / n
    w = np.minimum(1, q * 60) * np.clip((hold - q) * 25, 0, 1)
    for i, a in enumerate(pat):
        s = x[i * n : (i + 1) * n]
        o[i * n : i * n + len(s)] += s * (w[: len(s), None] * a)
    return o
