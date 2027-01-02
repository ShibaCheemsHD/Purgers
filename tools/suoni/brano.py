"""«With All His Might»: il brano della sala da ballo. Gabber a 190 battiti con ciò che si trova in una chiesa.
Tutto calcolato qui, tranne il coro (fonti/coro, CC BY 4.0: vedi FONTI.md). Melodia e armonia originali.
    python3 tools/suoni/brano.py uscita.wav
"""
import os, sys, subprocess
import numpy as np
from scipy.signal import butter, sosfilt, fftconvolve, resample_poly
R = 44100
BEAT = 60 / 190
HERE = os.path.dirname(os.path.abspath(__file__))
rng = np.random.default_rng(614)
NAMES = {'C': 0, 'D': 2, 'E': 4, 'F': 5, 'G': 7, 'A': 9, 'B': 11}
def midi(s):
    o = int(s[-1]); a = s[1:-1]
    return 12 * (o + 1) + NAMES[s[0]] + (a == '#') - (a == 'b')
def hz(m): return 440 * 2 ** ((m - 69) / 12)
def band(x, lo=None, hi=None, o=2):
    if lo and hi: s = butter(o, [lo, hi], 'band', fs=R, output='sos')
    elif lo: s = butter(o, lo, 'high', fs=R, output='sos')
    else: s = butter(o, hi, 'low', fs=R, output='sos')
    return sosfilt(s, x, axis=0)
def secs(t): return np.arange(int(t * R)) / R

# ---------------------------------------------------------------- la forma: battute da quattro battiti
FORM = [('intro', 8), ('salita', 4), ('uno', 16), ('due', 16), ('coro', 8), ('salita', 4), ('tre', 16), ('quattro', 16), ('fine', 4)]
BARS = sum(n for _, n in FORM)
LONG = BARS * 4 * BEAT + 5.0
N = int(LONG * R)
bus = {k: np.zeros((N, 2), np.float32) for k in ('cassa', 'organo', 'coro', 'campane', 'ferri', 'basso')}
def put(name, x, t, gain=1.0, pan=0.0):
    i = int(t * R)
    if i >= N: return
    if x.ndim == 1:
        a = (pan + 1) * np.pi / 4
        x = np.stack([x * np.cos(a), x * np.sin(a)], 1) * 1.414
    n = min(len(x), N - i)
    bus[name][i:i + n] += (x[:n] * gain).astype(np.float32)

# otto battute, col secondo grado abbassato: il colore cupo del modo frigio
CHORDS = [('D', 'F', 'A'), ('Eb', 'G', 'Bb'), ('D', 'F', 'A'), ('C', 'E', 'G'), ('Bb', 'D', 'F'), ('G', 'Bb', 'D'), ('A', 'C#', 'E'), ('A', 'C#', 'E')]
ROOT = [38, 39, 38, 36, 34, 31, 33, 33]
# otto crome a battuta; il punto tiene la nota di prima
TUNE = ['D5 . . F5 . . E5 .', 'Eb5 . . G5 . . F5 Eb5', 'D5 . . A5 . . G5 F5', 'E5 . . G5 . . E5 .',
        'D5 . . Bb4 . . D5 F5', 'G5 . F5 . D5 . Bb4 .', 'C#5 . . E5 . . G5 .', 'A5 . Bb5 . A5 G5 E5 C#5']

# ---------------------------------------------------------------- gli strumenti
def pipe(f, t, stops, chiff=0.05):
    """Un tasto d'organo: canne vere, ognuna un filo stonata, col soffio all'attacco."""
    s = secs(t + 0.09)
    x = np.zeros(len(s))
    for mul, g in stops:
        for k in (1, 2, 3, 4, 5, 6):
            h = f * mul * k
            if h > 9000: break
            x += g / k ** 1.25 * np.sin(2 * np.pi * h * (1 + rng.normal(0, 0.0009)) * s + rng.uniform(0, 6.28))
    env = np.minimum(1, s / 0.012) * np.minimum(1, np.maximum(0, (t + 0.085 - s) / 0.08))
    puff = band(rng.normal(0, 1, len(s)), f * 1.5, min(f * 6, 9000)) * np.exp(-s * 45) * chiff * 6
    return (x + puff) * env
PLENO = [(0.5, .55), (1, 1), (2, .8), (3, .35), (4, .5), (6, .22), (8, .2)]
FLAUTI = [(0.5, .5), (1, 1), (2, .3)]
ANCIA = [(1, 1), (2, .9), (3, .7), (4, .6), (5, .45), (6, .4), (7, .3), (8, .28)]
memo = {}
def key(m, t, kind):
    k = (m, round(t, 3), kind)
    if k not in memo:
        stops = {'pleno': PLENO, 'flauti': FLAUTI, 'ancia': ANCIA}[kind]
        x = pipe(hz(m), t, stops)
        memo[k] = np.tanh(x * 1.1) * 0.5 if kind == 'ancia' else x * 0.22
    return memo[k]

def bell(f, t=4.0, hard=1.0):
    """Campana: sussurro, prima, terza minore, quinta, nominale. La terza minore è ciò che la fa di bronzo."""
    s = secs(t); x = np.zeros(len(s))
    for r, g, d in [(0.5, .55, .5), (1, .9, .8), (1.19, .75, 1.1), (1.5, .35, 1.5), (2, 1, 1.3), (2.51, .35, 2.4), (2.66, .3, 2.6), (3.01, .45, 2.8), (4.1, .3, 4.2), (5.4, .2, 6), (6.8, .12, 8)]:
        for q in (-1, 1):
            x += .5 * g * np.sin(2 * np.pi * f * r * (1 + q * .0007) * s + rng.uniform(0, 6)) * np.exp(-s * d * (f / 300) ** .35)
    x += band(rng.normal(0, 1, len(s)), 2500, 9000) * np.exp(-s * 120) * .5 * hard
    return x * np.minimum(1, s / .0015) * .3

def kick(root, hard=1.0, long=BEAT * .98):
    """La cassa gabber: un tonfo che precipita, strozzato due volte nella distorsione, con la coda intonata al pedale."""
    while root < 31: root += 12
    f0 = hz(root)
    s = secs(long)
    f = f0 + (f0 * 5.5) * np.exp(-s * 60) + 900 * np.exp(-s * 300)
    x = np.sin(2 * np.pi * np.cumsum(f) / R)
    x = x * np.exp(-s * 3.2)
    y = np.tanh(x * 9 * hard) + .25 * np.tanh(x * 40)
    y = band(y, 42)
    y = y + .9 * band(y, 900, 3800) * np.exp(-s * 9)
    y = np.tanh(y * 1.9)
    y = band(y, None, 8200)
    y += band(rng.normal(0, 1, len(s)), 1800, 9500) * np.exp(-s * 330) * .7
    gate = np.minimum(1, s / .0008) * np.minimum(1, np.maximum(0, (long - s) / .018))
    return y * gate * .62

def voices():
    out = {}
    d = os.path.join(HERE, 'fonti/coro')
    for n in sorted(os.listdir(d)):
        sec, v, _, note = n[:-5].split('_')
        raw = subprocess.run(['ffmpeg', '-v', 'error', '-i', os.path.join(d, n), '-f', 'f32le', '-ac', '1', '-ar', str(R), '-'], capture_output=True).stdout
        x = np.frombuffer(raw, np.float32).astype(float)
        x = x / (np.sqrt(np.mean(x[R:3 * R] ** 2)) + 1e-9) * .12
        out.setdefault((sec, v), []).append((midi(note.replace('s', '#')), x))
    return out
VOX = voices()
def sing(m, t, v='ah', hard=False, width=3):
    """Una sezione di coro: la voce giusta per l'altezza, in più copie appena diverse."""
    sec = 'B' if m < 52 else 'T' if m < 61 else 'A' if m < 71 else 'S'
    base, x = min(VOX[(sec, v)], key=lambda p: abs(p[0] - m))
    n = int((t + .25) * R); out = np.zeros((n, 2))
    for k in range(width):
        q = 2 ** ((m - base + rng.normal(0, .07)) / 12)
        from_ = int((.10 if hard else .0) * R + rng.uniform(0, .05) * R)
        pos = from_ + np.arange(n) * q
        loop = len(x) - int(1.2 * R)
        pos = np.where(pos > loop, int(1.2 * R) + (pos - loop) % (loop - int(1.5 * R)), pos)
        y = np.interp(pos, np.arange(len(x)), x)
        s = np.arange(n) / R
        y = y * np.minimum(1, s / (.02 if hard else .22)) * np.minimum(1, np.maximum(0, (t + .24 - s) / (.12 if hard else .24)))
        late = int(rng.uniform(0, .012) * R)
        y = np.roll(y, late); y[:late] = 0
        p = (k / max(1, width - 1) * 2 - 1) * .8
        out[:, 0] += y * np.cos((p + 1) * np.pi / 4); out[:, 1] += y * np.sin((p + 1) * np.pi / 4)
    return out / width ** .6

def censer(t=.16):
    """Il turibolo scosso: catena e piattini, al posto del charleston."""
    s = secs(t); x = np.zeros(len(s))
    for d in (0, .012, .027):
        u = np.maximum(0, s - d)
        x += (s >= d) * sum(np.sin(2 * np.pi * f * u) for f in (5230, 6710, 7940, 9330)) * np.exp(-u * 70) * .18
    return x + band(rng.normal(0, 1, len(s)), 6500, 14000) * np.exp(-s * 38) * .5
def slab(t=.5):
    """Un libro pesante sbattuto sul leggio: il rullante."""
    s = secs(t)
    return band(rng.normal(0, 1, len(s)), 300, 5200) * (np.exp(-s * 26) + .6 * np.exp(-np.abs(s - .016) * 190)) * .8 + np.sin(2 * np.pi * (170 + 120 * np.exp(-s * 50)) * s) * np.exp(-s * 24) * .7
def anvil():
    s = secs(.5)
    return sum(g * np.sin(2 * np.pi * f * s) * np.exp(-s * d) for f, g, d in [(1180, 1, 14), (2714, .8, 20), (3920, .5, 26), (5602, .4, 34)]) * .25
CENSER, SLAB, ANVIL = censer(), slab(), anvil()

def chord(k, low, up):
    """Le note dell'accordo `k` tra due altezze."""
    pcs = {midi(n + '4') % 12 for n in CHORDS[k % 8]}
    return [m for m in range(low + up, low + 24 + up) if (m - up) % 12 in pcs]
def tune(bar, up, t0, hit, step=BEAT / 2):
    cells = TUNE[bar % 8].split(); i = 0
    while i < 8:
        j = i + 1
        while j < 8 and cells[j] == '.': j += 1
        hit(midi(cells[i]) + up, t0 + i * step, (j - i) * step)
        i = j

# ---------------------------------------------------------------- la partitura
bar = 0
second = 0
kicks = []
for name, count in FORM:
    # dalla seconda ripartenza tutto sale di un tono
    up = 2 if bar >= 56 else 0
    for b in range(count):
        t = (bar + b) * 4 * BEAT
        k = b % 8
        root = ROOT[k] + up
        last = b == count - 1
        if name == 'intro':
            if b % 2 == 0: put('campane', bell(hz(38 + 12), 6), t, 1.0, -.1)
            put('organo', key(root, 4 * BEAT, 'flauti'), t, .55)
            if b >= 2:
                for m in chord(k, 50, up)[:3]: put('coro', sing(m, 4 * BEAT, 'oo'), t, .9)
            if b >= 4: tune(b, up, t, lambda m, s, d: put('organo', key(m, d, 'flauti'), s, .42, .2))
        if name == 'salita':
            # tace la cassa; il libro batte sempre più fitto, l'organo sale, il coro apre
            n = [4, 8, 8, 16][b]
            for i in range(n): put('ferri', SLAB, t + i * 4 * BEAT / n, .28 + .42 * (b + i / n) / 4)
            put('organo', key(33 + up, 4 * BEAT, 'pleno'), t, .7)
            run = [57, 61, 64, 67, 69, 73, 76, 79]
            for i in range(8): put('organo', key(run[i] + up + (12 if b == 3 else 0), BEAT * .45, 'pleno'), t + i * BEAT / 2, .30 + .06 * b, (-1) ** i * .4)
            for m in (57, 61, 64, 69): put('coro', sing(m + up, 4 * BEAT, 'ah'), t, .5 + .25 * b)
            if b == 3:
                # l'ultimo battito è vuoto: solo un colpo di campana
                put('campane', bell(hz(57 + up), 3), t + 3 * BEAT, 1.2)
        if name in ('uno', 'due', 'tre', 'quattro'):
            big = name in ('due', 'quattro')
            for i in range(4):
                kicks.append((t + i * BEAT, 1.0)); put('cassa', kick(root), t + i * BEAT)
                # in levare: il pedale strozzato e il turibolo
                put('ferri', CENSER, t + (i + .5) * BEAT, .50, .25)
                if big or b >= 8: put('ferri', CENSER, t + (i + .25) * BEAT, .22, -.4); put('ferri', CENSER, t + (i + .75) * BEAT, .22, -.4)
                for m in chord(k, 50, up)[:4]: put('organo', key(m, BEAT * .30, 'ancia'), t + (i + .5) * BEAT, .30, .3 * (m % 3 - 1))
            if b >= 4 or name != 'uno':
                put('ferri', SLAB, t + BEAT, .42); put('ferri', SLAB, t + 3 * BEAT, .42)
            if last or b % 8 == 7:
                for i in (3.25, 3.5, 3.75):
                    kicks.append((t + i * BEAT, .8)); put('cassa', kick(root + 12 * (i == 3.75), 1, BEAT * .24), t + i * BEAT, .9)
            # il tema: prima solo ancia, poi col coro che lo martella, poi le campane sopra
            kind = 'ancia'
            tune(b, up, t, lambda m, s, d: put('organo', key(m, min(d, BEAT) * .88, kind), s, .50 if not big else .58, -.12))
            if name != 'uno': tune(b, up, t, lambda m, s, d: put('organo', key(m - 12, min(d, BEAT) * .88, 'pleno'), s, .34, .15))
            if b >= 8 or big:
                tune(b, up, t, lambda m, s, d: put('coro', sing(m - 12, d * .9, 'ah', True), s, 1.15))
            if big:
                tones = chord(k, 74, up)
                for i in range(16):
                    m = tones[[0, 2, 1, 3, 2, 4, 3, 1][i % 8] % len(tones)]
                    put('campane', bell(hz(m), .8), t + i * BEAT / 4, .17 + .05 * (i % 4 == 0), (-1) ** i * .55)
                for m in chord(k, 45, up)[:4]: put('coro', sing(m, 4 * BEAT, 'oh'), t, .50)
            if b % 4 == 0: put('campane', bell(hz(50 + up), 4), t, .75)
            if b % 8 == 4: put('ferri', ANVIL, t, .8, .3)
            put('basso', key(root + 12, 4 * BEAT, 'flauti'), t, .35)
        if name == 'coro':
            # solo voci, e le campane a distesa: qui l'angelo si copre il volto
            for m in chord(k, 45, up)[:6]: put('coro', sing(m, 4 * BEAT, 'ah' if b >= 4 else 'oh', width=4), t, .85)
            tune(b, up, t, lambda m, s, d: put('coro', sing(m, d, 'ah', width=4), s, 1.25))
            put('organo', key(root, 4 * BEAT, 'flauti'), t, .6)
            if b % 2 == 0: put('campane', bell(hz(50), 5), t, .8)
            if b >= 4:
                for i in range(4): put('ferri', CENSER, t + i * BEAT, .25)
        if name == 'fine':
            if b == 0:
                kicks.append((t, 1)); put('cassa', kick(38 + up, 1, .6), t)
                for m in (38, 45, 50, 54, 57, 62): put('organo', key(m + up, 8 * BEAT, 'pleno'), t, .42)
                for m in (50, 54, 57, 62, 66): put('coro', sing(m + up, 8 * BEAT, 'ah'), t, .9)
            if b in (0, 2, 3): put('campane', bell(hz(50 + up), 6), t, .9)
    bar += count

# ---------------------------------------------------------------- la chiesa e il banco
def nave(t, seed):
    s = secs(t); g = np.random.default_rng(seed)
    ir = np.stack([g.normal(0, 1, len(s)) for _ in range(2)], 1) * np.exp(-s * 6.9 / t)[:, None]
    dark = band(ir, 160, 2600) * .8 + band(ir, 2600, 7500) * np.exp(-s * 3)[:, None] * .5
    dark[:int(.018 * R)] = 0
    return dark / np.sqrt((dark ** 2).sum(0))
WET = nave(4.2, 3)
def wet(x, g): return x + g * np.stack([fftconvolve(x[:, c], WET[:, c])[:N] for c in (0, 1)], 1)
# ogni colpo spinge giù tutto il resto: è il respiro del gabber
duck = np.ones(N)
s = secs(BEAT)
dip = 1 - .80 * np.exp(-s * 9) * np.minimum(1, s / .002)
for t, g in kicks:
    i = int(t * R); n = min(len(dip), N - i)
    duck[i:i + n] = np.minimum(duck[i:i + n], dip[:n])
duck = duck[:, None]
rest = wet(bus['organo'], .32) * .95 + wet(bus['coro'], .55) * 1.35 + wet(bus['campane'], .45) * .95 + bus['basso'] * .8
rest = band(rest, 75)
iron = wet(bus['ferri'], .12)
hit = bus['cassa'] + .10 * band(np.stack([fftconvolve(bus['cassa'][:, c], WET[:int(1.2 * R), c])[:N] for c in (0, 1)], 1), 200) * duck
mix = hit * 1.25 + rest * duck * .95 + iron * (.35 + .65 * duck) * .55
mix = band(mix, 32)
# un filo d'aria: sotto la cassa le ance e il turibolo devono restare vivi
mix = mix + .55 * band(mix, 2200)
mix = np.tanh(mix / np.percentile(np.abs(mix), 99.5) * 1.15) 
mix *= np.minimum(1, np.maximum(0, (N - np.arange(N)) / (2.5 * R)))[:, None]
mix = mix / np.abs(mix).max() * .94
for k, v in bus.items(): print(k, round(float(np.sqrt((v ** 2).mean())), 4))
import wave
w = wave.open(sys.argv[1], 'wb'); w.setnchannels(2); w.setsampwidth(2); w.setframerate(R)
w.writeframes((mix * 32767).astype('<i2').tobytes()); w.close()
print('durata', LONG, 'battute', BARS)
