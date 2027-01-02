"""«With All His Might»: il brano della sala da ballo. Gabber a 190 battiti con ciò che si trova in una chiesa.
Cassa, turibolo e leggio sono calcolati qui. Il coro è di voci vere (fonti/coro, CC BY 4.0: vedi FONTI.md). Ottoni, archi,
organo, timpani e campane vengono da MuseScore_General (licenza MIT). Riff, tema e armonia sono originali.
Serve: apt install fluidsynth musescore-general-soundfont-lossless; pip install mido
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
FORM = [('notte', 8), ('marcia', 8), ('salita', 4), ('uno', 16), ('due', 16), ('veglia', 8), ('salita', 4), ('tre', 16), ('quattro', 16), ('fine', 4)]
BARS = sum(n for _, n in FORM)
LONG = BARS * 4 * BEAT + 5.0
N = int(LONG * R)
OWN = ('cassa', 'coro', 'urla', 'ferri')
bus = {k: np.zeros((N, 2), np.float32) for k in OWN}
def put(name, x, t, gain=1.0, pan=0.0):
    i = int(t * R)
    if i >= N or i < 0: return
    if x.ndim == 1:
        a = (pan + 1) * np.pi / 4
        x = np.stack([x * np.cos(a), x * np.sin(a)], 1) * 1.414
    n = min(len(x), N - i)
    bus[name][i:i + n] += (x[:n] * gain).astype(np.float32)

# ---------------------------------------------------------------- gli strumenti campionati: una fila per ognuno
PROG = {'tromboni': 57, 'tuba': 58, 'corni': 60, 'ottoni': 61, 'organo': 19, 'archi': 48, 'bassi': 43, 'campane': 14, 'timpani': 47, 'taiko': 116, 'colpo': 55, 'voci': 52}
notes = {k: [] for k in PROG}
def play(name, m, t, d, v=100):
    # due note uguali attaccate: la prima si chiude un attimo prima
    notes[name].append((t, max(.03, d - .008), int(m), int(min(127, v))))
def render(name):
    import mido, tempfile
    f = mido.MidiFile(ticks_per_beat=9600); tr = mido.MidiTrack(); f.tracks.append(tr)
    tr.append(mido.MetaMessage('set_tempo', tempo=500000)); tr.append(mido.Message('program_change', program=PROG[name]))
    ev = [(t, 1, m, v) for t, d, m, v in notes[name]] + [(t + d, 0, m, 0) for t, d, m, v in notes[name]]
    last = 0
    for t, on, m, v in sorted(ev):
        tick = round(t * 19200)
        tr.append(mido.Message('note_on' if on else 'note_off', note=m, velocity=v, time=tick - last)); last = tick
    with tempfile.TemporaryDirectory() as d:
        f.save(d + '/a.mid')
        subprocess.run(['fluidsynth', '-ni', '-q', '-R', '0', '-C', '0', '-g', '0.6', '-r', str(R), '-F', d + '/a.wav', '/usr/share/sounds/sf2/MuseScore_General_Full.sf2', d + '/a.mid'], check=True, capture_output=True)
        raw = subprocess.run(['ffmpeg', '-v', 'error', '-i', d + '/a.wav', '-f', 'f32le', '-ac', '2', '-ar', str(R), '-'], capture_output=True).stdout
    x = np.frombuffer(raw, np.float32).reshape(-1, 2)[:N]
    return np.pad(x, ((0, N - len(x)), (0, 0)))

def kick(long=.80, hard=1.0, low=51.0):
    """La cassa: scivola da 210 a 50 Hz e resta piena per quasi tutto il battito, schiacciata tre volte."""
    s = secs(BEAT * long)
    f = low + 160 * np.exp(-s * 27) + 1500 * np.exp(-s * 420)
    x = np.sin(2 * np.pi * np.cumsum(f) / R)
    # prima stretta: quadra. Poi si toglie il fondo, si stringe ancora, e torna il fondo pulito sotto
    y = np.tanh(x * 7 * hard)
    grit = np.tanh(band(y + .22 * np.sin(2 * np.pi * np.cumsum(f * 2.01) / R), 170, 4200) * 5)
    y = .80 * y + .42 * grit * np.exp(-s * 3.5)
    y = np.tanh(y * 2.2)
    y = band(y, None, 7800)
    y += band(rng.normal(0, 1, len(s)), 2200, 11000) * np.exp(-s * 420) * 1.0
    y += .5 * np.sin(2 * np.pi * 1750 * s) * np.exp(-s * 260)
    y *= 1 - .72 / (1 + np.exp(-(s / BEAT - .60) * 26))
    return y * np.minimum(1, s / .0006) * np.minimum(1, np.maximum(0, (BEAT * long - s) / .022)) * .62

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
def scream(ms, t, v='ah'):
    """Il coro strozzato nella distorsione, che sale: l'urlo prima della ripartenza."""
    n = int((t + .25) * R)
    x = sum(sing(m, t * 1.15, v, True, 4)[:n] for m in ms)
    pos = np.cumsum(1 + .10 * (np.arange(n) / n) ** 2)
    x = np.stack([np.interp(np.minimum(pos, n - 1), np.arange(n), x[:, c]) for c in (0, 1)], 1)
    return band(np.tanh(x * 9) * .32, 260, 7000)
CENSER, SLAB = censer(.12), slab()

KICK, GHOST = kick(), kick(.23, .9)
# ---------------------------------------------------------------- il riff e il tema. Frigio: il secondo grado abbassato
STEP = BEAT / 2
# sedici crome: due battute
# quasi tutto in levare, secco, nel buco che lascia la cassa: è lì che un gabber salta
RIFF = {
    'a': '. D . D . D D Eb . D . D . F Eb C',
    'b': '. D . D . D D Eb . G . F . Eb D C',
    'c': '. Bb, . Bb, . Bb, Bb, C . A, . A, . C# A, E',
}
ORDER = 'abacabac'
def riff(k): return RIFF[ORDER[k // 2 % 8]].split()[8 * (k % 2):8 * (k % 2) + 8]
def tone(c):
    low = c.endswith(','); c = c.rstrip(',')
    return midi(c + '2') - (12 if low else 0)
# il tema lungo, in battiti: trentadue
THEME = [('D5', 4), ('F5', 2), ('Eb5', 2), ('D5', 4), ('C5', 2), ('Bb4', 2), ('A4', 4), ('Bb4', 2), ('C5', 2), ('D5', 5), ('E5', 1), ('C#5', 2)]
ROOTS = [38, 38, 38, 38, 38, 38, 34, 33]
def triad(m, k):
    """La triade sopra una nota del riff: minore sul re, maggiore altrove. Sul la, la sensibile."""
    return (m, m + 3, m + 7) if (m - UP) % 12 in (2, 7) else (m, m + 4, m + 7)

kicks = []
bar = 0
for name, count in FORM:
    # dopo la veglia tutto sale di un semitono
    UP = 1 if bar >= 64 else 0
    for b in range(count):
        t = (bar + b) * 4 * BEAT; k = b % 8; last = b == count - 1; root = ROOTS[k] + UP
        if name == 'notte':
            # corni di guerra, tamburi lontani, monaci su una nota sola
            if b % 2 == 0:
                m = 38 if b % 4 == 0 else 39
                for q in (m - 12, m, m + 7): play('tromboni', q if q > 27 else q + 12, t, 7 * BEAT, 78 + 5 * b); play('tuba', m - 12 + 12 * (m < 40), t, 7 * BEAT, 90)
                play('colpo', 38, t, BEAT, 92); play('campane', 62, t, 6, 120)
            for i, v in ((0, 110), (1.5, 70), (3, 95), (3.5, 80)): play('taiko', 40, t + i * BEAT, .4, v * (.55 + .05 * b))
            if b >= 2:
                for i, c in enumerate('D . D . D D Eb D'.split()):
                    if c != '.': put('coro', sing(tone(c) + 12, STEP * .95, 'oh', True, 4), t + i * STEP, .9); put('coro', sing(tone(c), STEP * .95, 'oh', True, 4), t + i * STEP, .8)
        if name == 'marcia':
            # solo il levare, come un esercito che arriva; gli archi accennano il riff
            for i in range(4):
                play('taiko', 38, t + (i + .5) * BEAT, .3, 118); play('timpani', 38, t + (i + .5) * BEAT, .3, 112)
                play('tuba', 38, t + (i + .5) * BEAT, BEAT * .4, 115); play('tromboni', 38, t + (i + .5) * BEAT, BEAT * .4, 110)
                put('ferri', CENSER, t + (i + .5) * BEAT, .35); put('ferri', SLAB, t + (i + .5) * BEAT, .22)
            play('taiko', 36, t, .6, 127)
            for i, c in enumerate(riff(k)):
                if c != '.' and i % 2:
                    m = tone(c)
                    for o in (12, 19, 24): play('organo', m + o, t + i * STEP, STEP * .8, 127)
                    for o in (0, 12): play('tromboni', m + o, t + i * STEP, STEP * .8, 127)
                    play('ottoni', m + 19, t + i * STEP, STEP * .8, 120)
                    for q in triad(m + 12, k): put('coro', sing(q, STEP * .8, 'ah', True, 3), t + i * STEP, .5 + .07 * b)
            for i, c in enumerate(riff(k)):
                if c != '.':
                    for o in (24, 12): play('archi', tone(c) + o, t + i * STEP, STEP * .7, 62 + 7 * b)
                    play('bassi', tone(c) + 12, t + i * STEP, STEP * .7, 60 + 7 * b)
            if b % 4 == 0: play('campane', 62, t, 5, 118); play('colpo', 38, t, BEAT, 100)
            if b >= 4:
                for m in (50, 53, 57): put('coro', sing(m, 4 * BEAT, 'oo' if b < 6 else 'oh'), t, .7)
        if name == 'salita':
            n = [4, 8, 8, 16][b]
            for i in range(n if b < 3 else 12):
                v = (b + i / n) / 4
                put('ferri', SLAB, t + i * 4 * BEAT / n, .30 + .55 * v); play('timpani', 45 + UP, t + i * 4 * BEAT / n, .2, 70 + 55 * v)
            top = [50, 51, 53, 55][b] + UP
            if b < 3:
                for m in (top, top + 7, top + 12): play('ottoni', m, t, 4 * BEAT, 85 + 14 * b); play('organo', m, t, 4 * BEAT, 100)
                for m in (top, top + 7, top + 12, top + 15): put('coro', sing(m, 4 * BEAT, 'ah'), t, .6 + .25 * b)
            else:
                # urlo, e un battito di vuoto
                put('urla', scream((57 + UP, 61 + UP, 64 + UP, 69 + UP), 2.9 * BEAT), t, 1.0)
                for m in (45, 57, 61, 64, 69): play('organo', m + UP, t, 3 * BEAT, 120); play('ottoni', m + UP, t, 3 * BEAT, 120)
                put('coro', sing(50 + UP, BEAT * .8, 'ah', True, 5), t + 3 * BEAT, 1.5); put('coro', sing(62 + UP, BEAT * .8, 'ah', True, 5), t + 3 * BEAT, 1.5)
        if name in ('uno', 'due', 'tre', 'quattro'):
            full = b >= 8 or name != 'uno'
            long = name in ('due', 'quattro')
            odd = b % 2 == 1
            for i in range(4):
                kicks.append((t + i * BEAT, 1.0)); put('cassa', KICK, t + i * BEAT)
                if not odd and i < 3: kicks.append((t + (i + .75) * BEAT, .45)); put('cassa', GHOST, t + (i + .75) * BEAT, .50)
                if odd or i == 3:
                    # il pugno in levare, una battuta sì e una no
                    play('taiko', 40, t + (i + .5) * BEAT, .25, 120); play('tuba', root if root > 35 else root + 12, t + (i + .5) * BEAT, BEAT * .32, 122)
                    put('ferri', SLAB, t + (i + .5) * BEAT, .30)
                put('ferri', CENSER, t + (i + .5) * BEAT, .62, .2)
                if full: put('ferri', CENSER, t + (i + .25) * BEAT, .24, -.4); put('ferri', CENSER, t + (i + .75) * BEAT, .24, -.4)
            if full: put('ferri', SLAB, t + BEAT, .50); put('ferri', SLAB, t + 3 * BEAT, .50)
            if k == 7:
                for i in (2.25, 2.5, 2.75, 3.25, 3.5, 3.75): kicks.append((t + i * BEAT, .8)); put('cassa', GHOST, t + i * BEAT, .85)
            for i, c in enumerate(riff(k)):
                if c == '.': continue
                m, at, d = tone(c) + UP, t + i * STEP, STEP * .66
                v = 127 if i % 2 else 104
                for o in (0, 12): play('tromboni', m + o, at, d, v)
                play('ottoni', m + 12, at, d, v); play('ottoni', m + 19, at, d, v - 8)
                for o in (12, 19, 24): play('organo', m + o, at, d, 127)
                for o in (24, 36): play('archi', m + o, at, d, v)
                if full:
                    for q in triad(m + 12, k): put('coro', sing(q, d, 'ah', True, 3), at, .95)
                    for q in triad(m + 24, k): play('voci', q, at, d, 120)
            if long and k == 0:
                at = t
                for c, d in THEME:
                    m = midi(c) + UP
                    for o in (0, -12): play('corni', m + o, at, d * BEAT * .96, 124); play('ottoni', m + o, at, d * BEAT * .96, 104)
                    put('coro', sing(m, d * BEAT, 'ah', False, 5), at, 1.5); put('coro', sing(m - 12, d * BEAT, 'ah', False, 4), at, 1.2)
                    play('archi', m + 12, at, d * BEAT, 105)
                    at += d * BEAT
            if b % 4 == 0: play('campane', 62 + UP, t, 4, 127); play('colpo', 38 + UP, t, BEAT, 122); play('timpani', 38 + UP, t, .8, 127)
            if b % 8 == 6: put('urla', scream((62 + UP, 65 + UP, 69 + UP), 2 * BEAT), t + 2 * BEAT, .42)
        if name == 'veglia':
            # una chiesa vuota: coro, un cuore di timpani, la campana
            play('timpani', 38, t, .5, 105); play('timpani', 38, t + .75 * BEAT, .5, 80)
            for m in ((50, 57, 62, 65), (50, 57, 62, 65), (51, 55, 58, 63), (51, 55, 58, 63), (46, 53, 58, 62), (48, 55, 60, 64), (45, 52, 57, 61), (45, 52, 57, 61))[b]:
                put('coro', sing(m, 4 * BEAT, 'ah' if b >= 4 else 'oh', width=5), t, 1.0)
            play('tromboni', ROOTS[k], t, 4 * BEAT, 60 + 6 * b); play('organo', ROOTS[k] + 12, t, 4 * BEAT, 90)
            if b == 0:
                at = t
                for c, d in THEME: put('coro', sing(midi(c), d * BEAT, 'ah', width=5), at, 1.7); at += d * BEAT
            if b % 2 == 0: play('campane', 62, t, 5, 120)
        if name == 'fine' and b == 0:
            kicks.append((t, 1)); put('cassa', kick(2.2), t); play('colpo', 38 + UP, t, 2, 127); play('taiko', 36, t, 2, 127)
            for m in (26, 38, 45, 50): play('tromboni', max(m, 34) + UP, t, 9 * BEAT, 118); play('organo', m + 12 + UP, t, 9 * BEAT, 120)
            for m in (50, 53, 57, 62, 65, 69): put('coro', sing(m + UP, 9 * BEAT, 'ah', width=5), t, 1.1)
            for i in (0, 4, 8, 12): play('campane', 62 + UP, t + i * BEAT, 5, 120)
    bar += count

# ---------------------------------------------------------------- la chiesa e il banco
def nave(t, seed):
    s = secs(t); g = np.random.default_rng(seed)
    ir = np.stack([g.normal(0, 1, len(s)) for _ in range(2)], 1) * np.exp(-s * 6.9 / t)[:, None]
    dark = band(ir, 180, 2600) * .8 + band(ir, 2600, 7500) * np.exp(-s * 3)[:, None] * .5
    dark[:int(.018 * R)] = 0
    return dark / np.sqrt((dark ** 2).sum(0))
WET = nave(3.4, 3)
def wet(x, g): return x + g * np.stack([fftconvolve(x[:, c], WET[:, c])[:N] for c in (0, 1)], 1)
def drive(x, g, lo=None, hi=7500):
    """Strozzato in un amplificatore: volume alla pari, poi schiacciato."""
    x = x / (np.percentile(np.abs(x), 99.5) + 1e-9)
    y = np.tanh(x * g)
    return band(y, lo, hi)
from concurrent.futures import ThreadPoolExecutor
with ThreadPoolExecutor(4) as pool: S = dict(zip(PROG, pool.map(render, PROG)))
def level(x, db):
    """Porta una fila al volume voluto, misurato dove suona."""
    e = np.sqrt((x ** 2).mean(1)); r = np.sqrt((x[e > e.max() * .05] ** 2).mean())
    return x / (r + 1e-9) * 10 ** (db / 20)
duck = np.ones(N)
s = secs(BEAT * .98)
dip = 1 - .96 * np.minimum(1, s / .002) * (1 - 1 / (1 + np.exp(-(s - BEAT * .56) * 55)))
for t, g in kicks:
    i = int(t * R); n = min(len(dip), N - i)
    duck[i:i + n] = np.minimum(duck[i:i + n], 1 - (1 - dip[:n]) * g)
duck = duck[:, None]
brass = level(drive(S['tromboni'] + .8 * S['tuba'] + .6 * S['ottoni'], 3.2, 60), -15)
organ = level(drive(S['organo'], 5.0, 120, 6000), -19)
horns = level(S['corni'], -19)
strings = level(drive(S['archi'] + S['bassi'], 1.6, 120), -21)
drums = level(drive(S['taiko'] + .8 * S['timpani'], 1.8, 40, 6000), -14)
stab = level(S['colpo'], -17); bells = level(S['campane'], -20)
choir = level(drive(bus['coro'] + .35 * level(S['voci'], -26), 1.5, 130, 9000), -15.5)
yell = level(bus['urla'], -15)
iron = level(bus['ferri'], -22)
body = wet(brass, .22) + wet(organ, .16) + wet(horns, .40) + wet(strings, .25) + wet(stab, .35) + wet(bells, .50) + wet(choir, .42) + wet(yell, .30)
hit = bus['cassa']
room = np.stack([fftconvolve(hit[:, c], WET[:int(.9 * R), c])[:N] for c in (0, 1)], 1)
def dance(): # 1 dove si balla o si marcia
    g = np.zeros(N); at = 0
    for name, n in FORM:
        g[int(at * 4 * BEAT * R):int((at + n) * 4 * BEAT * R)] = {'uno': 1, 'due': .8, 'tre': 1, 'quattro': .8, 'marcia': 1}.get(name, 0); at += n
    return g
# cancello: aperto in levare, chiuso sul battere
ph = (np.arange(N) / R / BEAT) % 1
gate = np.clip(np.minimum((ph - .44) / .03, (1.0 - ph) / .05), 0, 1)
body *= (1 - dance() * .90 * (1 - gate))[:, None]
mix = hit * .92 + .10 * band(room, 220) * duck + band(body, 70) * duck * 1.75 + wet(drums, .18) * (.25 + .75 * duck) + wet(iron, .08) * (.30 + .70 * duck)
mix = band(mix, 30)
# le parti senza cassa stanno sotto: la ripartenza deve pesare di piu'
ride = np.ones(N); at = 0
for name, n in FORM:
    a, z = {'notte': (.30, .42), 'marcia': (.50, .66), 'salita': (.48, .62), 'veglia': (.34, .46), 'fine': (.55, .5)}.get(name, (1, 1))
    i, j = int(at * 4 * BEAT * R), int((at + n) * 4 * BEAT * R) if name != 'fine' else N
    ride[i:j] = np.linspace(a, z, j - i); at += n
mix *= ride[:, None]
# brillantezza rifatta strozzando i medi: lo stridio che hanno i dischi gabber
mix = mix + 1.1 * band(mix, 2200) + .30 * band(np.tanh(band(mix, 900, 3500) * 6), 2600, 9500)
mix = np.tanh(mix * .98)
mix *= np.minimum(1, np.maximum(0, (N - np.arange(N)) / (2.5 * R)))[:, None]
mix = mix / np.abs(mix).max() * .95
import wave
w = wave.open(sys.argv[1], 'wb'); w.setnchannels(2); w.setsampwidth(2); w.setframerate(R)
w.writeframes((mix * 32767).astype('<i2').tobytes()); w.close()
if len(sys.argv) > 2:
    for k, v in dict(cassa=hit, ottoni=brass * duck, organo=organ * duck, coro=choir * duck, corni=horns * duck, tamburi=drums, ferri=iron).items(): print(k, round(20 * np.log10(np.sqrt((v[int(40 * R):int(60 * R)] ** 2).mean()) + 1e-9), 1))
print('durata', round(LONG, 1), 'battute', BARS, 'riparte a', 20 * 4 * BEAT, 64 * 4 * BEAT)
