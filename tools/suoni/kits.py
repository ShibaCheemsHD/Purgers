"""Una funzione per suono: `i` e' la variante. I nomi sono quelli di `Cue` in src/view/sound/cue.rs."""

from dsp import *
import materie

c = lambda l, i: l[i % len(l)]
RIFF = [38, 38, 41, 38, 43, 38, 36, 33]
ACC = [1, 0.55, 0.7, 1, 0.6, 0.75, 1, 0.6]  # giro di basso re minore: uno per colpo, tre tre due


def fine(x, d, hi=2.0, mid=2.0, top=15000):
    "colore comune: poco bassissimo, poco altissimo, tutto nel mezzo, saturo"
    x = tnh(peq(peq(bp(x, 42, top), 900, mid, 0.5), 3200, hi, 0.8) / (abs(x).max() + 1e-9) * 1.6)
    x = x + bp(tnh(bp(x, 3000) * 3), min(7500, top * 0.8)) * 0.07 * (top > 9000)
    return trim(fat(x, d * 0.7), -50)


def shot(i, q):
    "la Caldaia come una batteria: ogni colpo una nota di basso, a tempo"
    n = RIFF[i % 8]
    a = ACC[i % 8]
    up = 2 ** ((0, 3, 7)[round(q * 2)] / 12)
    k = c(materie.SG, i)
    real = bit(fall(g(k, 0.85, dur=0.09), 9, 0.012), 14000, 7, 0.5)
    real = wah(real, 6500 * up, 700, 0.030, 2.5, 0, 0.35)
    x = mix(
        (real, 1.0, 0),
        (fall(perc(36, 25, 1.1), 14, 0.014)[: int(0.16 * R)], 1.0, 0),
        (gate(perc(38 if a > 0.9 else 39, 25, 1.0 * up), 0.07), 0.55 * a + 0.15, 0),
        (zap(hz(n + 36) * up * 2, hz(n) * up, 34, 0.055 + 0.03 * q, 0.22, 'saw', 3), 0.75, 0),
        (wah(zap(hz(n) * up, hz(n) * up, 1, 0.09, 0.16, 'saw', 2), 2600, 240, 0.045, 5, 0, 0), 0.65, 0.004),
        (perc(42 if i % 2 else 46, 25)[: int(0.05 * R)], 0.28, 0.058),
    )
    if q == 1:
        # in rosso arriva un colpo ogni 33 millesimi: corto e a punta, o diventa un ronzio
        x = fine(gate(x, 0.034, 0.012), 4)
        return end(x * np.exp(-np.maximum(np.arange(len(x)) / R - 0.007, 0) / 0.019), 6) * (0.8 + 0.2 * a)
    return fine(gate(x, (0.062, 0.072)[round(q * 2)], 0.035), 3 + q) * (0.72 + 0.28 * a)


def punch(i):
    k = 1 - 0.05 * i
    p = 0.026
    n = (38, 41, 36, 43)[i % 4]
    body = mix(
        (bit(fall(materie.punch(i)[int(0.022 * R) : int(0.40 * R)], 10, 0.03), 12000, 6, 0.6), 1, 0),
        (gated(perc(40, 24, 0.8 * k), 0.17, 1.2), 0.8, 0),
        (zap(hz(n + 48), hz(n - 3), 20, 0.16, 0.5, 'saw', 4), 0.9, 0),
        (fall(perc(36, 25, 0.85), 18, 0.03), 1.2, 0),
        (inst(55, [n + 12, n + 24], 0.18) * 1.0, 0.65, 0.004),
    )
    w = lambda t, f0, f1, a: (wah(inst(7, n + 12, 0.05), f0, f1, 0.04, 6, 1, 0), a, t)
    return fine(
        gate(
            mix(
                (zap(300, 900, -6, 0.02, 0.03, 'sq', 2), 0.3, 0),
                (body, 1.1, p),
                w(p + 2 * S16, 900, 3200, 0.45),
                w(p + 3 * S16, 3000, 600, 0.5),
            ),
            0.52,
            0.12,
        ),
        8,
        3,
    )


# --- materie: il rumore vero, colorato, fuso con uno strumento
def fuse(real, wet, tune, d=4, lim=0.22, **k):
    return fine(gate(mix((real / abs(real).max(), wet, 0), *tune), lim, 0.09), d, **k)


def stone(i, big=0):
    n = (50, 53, 48, 55, 50, 57)[i % 6] - 5 * big
    r = wah(bit(fall(materie.stone(i, big), 7, 0.02), 12000, 6, 0.6), 5200, 900, 0.05, 3)
    return fuse(
        r,
        0.9,
        [
            (fall(perc(c([45, 47, 43], i), 25, 1.0 - 0.25 * big), 10, 0.02), 1, 0),
            (zap(hz(n + 17), hz(n), 40, 0.05, 0.15, 'sq', 2), 0.35, 0),
            (chopm(materie.stone(i + 1, big), 3, 0.045), 0.45, 0.05),
        ],
        lim=0.24 + 0.25 * big,
    )


def chopm(x, m, st):
    n = int(st * R)
    return np.concatenate([gate(x[:n], st * 0.6, 0.008).copy()[:n] * (0.8**j) for j in range(m) if len(x) >= n])


def concrete(i, big=0):
    n = (33, 36, 31, 38, 33, 35)[i % 6]
    r = svf(bit(materie.concrete(i, big), 9000, 6, 0.6), 1500, 1.5)
    return fuse(
        r,
        0.9,
        [
            (fall(perc(41, 25, 0.8), 12, 0.035), 1.1, 0),
            (zap(hz(n + 12), hz(n), 18, 0.09, 0.25, 'sin', 3), 1.0, 0),
            (wah(bp(noise(0.14), 400, 3000) * np.exp(-Q(0.14) / 0.05), 900, 3500, 0.05, 3, 1, 0), 0.35, 0.03),
        ],
        lim=0.26,
        hi=-4,
        top=4200,
    )


def wood(i, big=0):
    n = (62, 65, 60, 67, 62, 69)[i % 6] - 7 * big
    r = wah(bit(fall(materie.wood(i, big), 5, 0.02), 14000, 7, 0.5), 3800, 900, 0.05, 2.5)
    l = [
        (inst(12, n, 0.12), 0.9, 0),
        (perc(c([62, 63, 60], i), 25, 1.0), 0.8, 0),
        (wah(inst(7, n - 12, 0.06), 2800, 700, 0.03, 5), 0.5, 0),
    ]
    if big:
        l += [(inst(12, n + 3, 0.1), 0.7, S16 / 2), (inst(12, n - 2, 0.1), 0.7, S16)]
    return fuse(r, 0.8, l, lim=0.20 + 0.35 * big, hi=0)


def glass(i, big=0):
    r = bit(fall(materie.glass(i, big), 6 + 3 * big, 0.12), 16000, 5, 0.65)
    q = Q(0.22 + 0.3 * big)
    fm = np.sin(
        2 * np.pi * np.cumsum(5200 * np.exp(-q * 7) + 700) / R + 3 * np.exp(-q * 20) * np.sin(2 * np.pi * 1370 * q)
    ) * np.exp(-q / (0.05 + 0.07 * big))
    return fuse(
        bp(r, 900),
        1.0,
        [(bp(fm, 900), 0.42, 0), (gate(perc(39, 25, 1.5), 0.05), 0.5, 0), (bp(chopm(r, 5, 0.032), 1800), 0.6, 0.045)],
        lim=0.24 + 0.35 * big,
        hi=1,
        mid=0,
        top=17000,
    )


def metal(i):
    n = (50, 53, 48, 55, 50, 45)[i % 6]
    m = materie.metal(i)
    q = np.arange(len(m)) / R
    r = wah(m * (0.5 + 0.5 * np.sin(2 * np.pi * hz(n) * q)), 2600, 420, 0.09, 5, 0, 0.3)
    return fuse(
        r,
        1,
        [
            (wah(inst(7, [n, n + 7], 0.14), 3200, 500, 0.07, 6), 0.9, 0),
            (perc(c([65, 66], i), 0, 0.7), 0.5, 0),
            (zap(hz(n + 12) * 1.41, hz(n) * 1.41, 20, 0.10, 0.25, 'sq', 2), 0.30, 0),
        ],
        lim=0.32,
        hi=0,
        top=10000,
    )


def flesh(i):
    n = (38, 41, 43, 36, 38, 45, 33, 40)[i % 8]
    r = wah(bit(materie.flesh(i), 14000, 7, 0.4), 400, 2600, 0.05, 5, 0, 0.4)
    return fuse(
        r,
        1,
        [
            (wah(inst(37, n, 0.07), 700, 3000, 0.03, 4), 0.8, 0),
            (wah(zap(hz(n + 12), hz(n + 12), 1, 0.07, 0.14, 'saw', 2), 350, 2400, 0.035, 9, 0, 0), 0.55, 0.006),
            (perc(36, 25, 1.3)[: int(0.06 * R)], 0.6, 0),
        ],
        lim=0.14,
        hi=0,
        top=12000,
    )


def meat(i):
    n = (38, 36, 33, 41, 31)[i % 5]
    return fuse(
        wah(bit(materie.meat(i), 12000, 6, 0.5), 300, 2200, 0.10, 5, 0, 0.5),
        1,
        [
            (fall(inst(37, n, 0.2), 7, 0.05), 0.9, 0),
            (gated(perc(39, 24, 0.9), 0.12, 0.8), 0.6, 0),
            (wah(zap(hz(n + 19), hz(n), 12, 0.13, 0.3, 'saw', 3), 2600, 250, 0.09, 7, 0, 0), 0.8, 0),
        ],
        6,
        0.32,
    )


def bone(i):
    n = (74, 77, 72, 79)[i % 4]
    ck = perc(75, 0, 0.8 + 0.06 * (i % 3))
    return fuse(
        bit(materie.bone(i), 16000, 6, 0.5),
        1,
        [
            (ck, 0.7, 0),
            (perc(37, 25, 1.1), 0.7, 0.022),
            (ck, 0.5, 0.044),
            (np.concatenate([zap(hz(n), hz(n - 12), 60, 0.012, 0.022, 'sq', 2) * (0.8**j) for j in range(3)]), 0.35, 0),
        ],
        lim=0.10,
        mid=1,
        top=13000,
    )


def snapb(i):
    return fuse(
        bit(fall(materie.snapb(i), 8, 0.03), 12000, 6, 0.5),
        1,
        [
            (gated(perc(37, 25, 0.8), 0.10, 1), 0.8, 0),
            (perc(73, 0, 1.2), 0.5, 0.02),
            (zap(900, 110, 22, 0.07, 0.2, 'saw', 3), 0.6, 0),
        ],
        5,
        0.26,
    )


def salt(i):
    return fuse(
        bp(bit(materie.salt(i), 9000, 4, 0.7), 700),
        1,
        [(perc(70, 0, 0.8), 0.7, 0), (perc(69, 0, 1.0), 0.6, 0.035), (chopm(materie.salt(i + 1), 4, 0.03), 0.6, 0.02)],
        lim=0.17,
        mid=0,
        hi=2,
        top=17000,
    )


def goo(i):
    n = (57, 60, 55, 62, 53, 58)[i % 6]
    q = Q(0.16)
    b = (
        np.sin(2 * np.pi * np.cumsum(hz(n - 12) * 2 ** (1.4 * (q / 0.16) ** 1.5)) / R)
        * np.exp(-q / 0.09)
        * np.minimum(1, q * 400)
    )
    return fuse(
        wah(materie.goo(i), 300, 2000, 0.08, 7, 0, 0.3),
        0.8,
        [(tnh(b * 2), 0.8, 0.0), (b[::1] * 0.6, 0.5, 0.07)],
        lim=0.22,
        hi=-3,
        top=8000,
    )


def dirt(i):
    return fuse(
        svf(bit(materie.dirt(i), 9000, 5, 0.5), 2600, 1.2),
        0.9,
        [(fall(perc(41, 25, 1.0), 9, 0.02)[: int(0.12 * R)], 0.9, 0), (perc(c([69, 70], i), 25, 0.8), 0.5, 0.025)],
        3,
        0.15,
        hi=-2,
        top=10000,
    )


def gore(i):
    "uccisione: colpo d'orchestra, basso che scivola giu', schizzo a tempo"
    n = (38, 41, 43, 36, 45)[i % 5]
    p = 0.028
    r = wah(bit(materie.gore(i)[int(0.03 * R) :], 12000, 6, 0.5), 500, 2800, 0.16, 5, 0, 0.5)
    b = fall(inst(37, n, 0.35), 19, 0.07)
    w = wah(zap(hz(n + 24), hz(n - 5), 9, 0.20, 0.55, 'saw', 4), 3200, 180, 0.12, 8, 0, 0)
    return fine(
        gate(
            mix(
                (r, 1, p),
                (b, 0.8, p),
                (w, 0.9, p),
                (gated(perc(39, 24, 0.85), 0.16, 1.1), 0.8, p),
                (fall(perc(36, 25, 0.9), 14, 0.03), 1.1, p),
                (inst(61, [n + 12, n + 19, n + 22], 0.10), 0.55, p),
                (inst(61, [n + 15, n + 22, n + 27], 0.07), 0.45, p + S16),
                (chopm(r[int(0.1 * R) :], 3, S16 / 2), 0.5, p + S16 * 1.5),
            ),
            0.50,
            0.10,
        ),
        7,
    )


def boom(i):
    n = (26, 29, 24)[i % 3] + 12
    p = 0.035
    r = bit(fall(materie.boom(i)[int(0.035 * R) :], 12, 0.08), 10000, 5, 0.55)
    q = Q(1.1)
    lz = wah(zap(hz(n + 42), hz(n - 7), 5, 0.45, 1.1, 'saw', 5), 7000, 120, 0.30, 5, 0, 0) * (
        1 + 0.5 * tnh(4 * np.sin(2 * np.pi * q / S16 * 2 * np.exp(-q * 1.2)))
    )
    return fine(
        mix(
            (gated(r[: int(0.8 * R)], 0.55, 0.8), 1.1, p),
            (lz, 0.75, p),
            (fall(perc(36, 25, 0.7), 24, 0.05), 1.4, p),
            (inst(55, [n, n + 12, n + 24], 0.35), 0.9, p),
            (gate(chopm(r[int(0.2 * R) :], 4, S16), 0.5), 0.5, p + 4 * S16),
        )[: int(1.5 * R)]
        * np.minimum(1, np.linspace(3, 0, int(1.5 * R))),
        9,
        2,
        3,
    )


def thud(i):
    return fuse(
        materie.thud(i), 0.8, [(fall(perc(c([41, 43, 45], i), 25, 0.9), 8, 0.03), 1, 0)], 3, 0.16, hi=-4, top=3500
    )


def swish(i, low=1.0):
    q = Q(0.24)
    return (
        fine(
            mix(
                (
                    svf(noise(0.24), (400 + 3800 * np.exp(-(((q - 0.11) / 0.05) ** 2))) * low, 3.5, 1)
                    * np.exp(-(((q - 0.11) / 0.05) ** 2))
                    * 4,
                    1,
                    0,
                ),
                (
                    svf(
                        saw(hz(38) * 2 ** (np.exp(-(((q - 0.11) / 0.06) ** 2)) * 1.2)),
                        (300 + 2600 * np.exp(-(((q - 0.11) / 0.05) ** 2))) * low,
                        6,
                    )
                    * np.exp(-(((q - 0.11) / 0.055) ** 2)),
                    0.5,
                    0,
                ),
            ),
            1,
        )
        * 0.8
    )


def latch(i):
    return fine(
        mix(
            (wah(inst(7, (50, 53)[i % 2], 0.05), 900, 3000, 0.03, 5, 1, 0), 0.8, 0),
            (perc(37, 25, 0.9), 0.8, 0.0),
            (perc(42, 25), 0.4, 0.045),
        ),
        2,
    )


def slam(i):
    return fine(
        mix(
            (materie.slam(i)[: int(0.3 * R)], 0.8, 0),
            (gated(perc(40, 24, 0.7), 0.2, 1.2), 0.9, 0),
            (zap(hz(62), hz(26), 14, 0.18, 0.5, 'saw', 4), 0.9, 0),
            (fall(perc(36, 25, 0.75), 18, 0.04), 1.2, 0),
            (inst(7, [38, 45], 0.2), 0.5, 0),
        ),
        7,
    )


def ric(i):
    q = Q(0.2)
    return fine(
        mix(
            (zap((900, 1100, 800)[i % 3], (300, 340, 260)[i % 3], 16, 0.05, 0.2, 'sq', 2), 0.6, 0),
            (perc(37, 25, 1.2), 0.7, 0),
        ),
        1,
        0,
        2,
        5000,
    )


def wing(i):
    q = Q(0.35)
    return fine(
        mix(
            (svf(noise(0.35), 300 + 2500 * np.exp(-q * 9), 3, 1) * np.exp(-q / 0.10) * np.minimum(1, q * 80) * 3, 1, 0),
            (zap(110, 300, 8, 0.12, 0.3, 'saw', 2), 0.5, 0),
            (perc(36, 25, 0.9), 0.8, 0),
        ),
        4,
        0,
    )


def vent(i):
    return fine(
        mix(
            (gated(perc(40, 24, 0.8), 0.15, 1), 0.8, 0),
            (steam(0.16, 6000, 900, 6), 0.7, 0.01),
            (wah(zap(hz(50), hz(38), 6, 0.3, 0.5, 'saw', 3), 3500, 200, 0.2, 8, 0, 0), 0.7, 0),
        ),
        4,
    )


def crumble(i):
    r = bit(materie.crumble(i), 9000, 5, 0.6)
    return fine(
        mix(
            (r[: int(0.3 * R)], 1, 0),
            *[(perc(c([45, 43, 41, 47], i + j), 25, 0.9), 0.7 * 0.85**j, j * S16 / 2) for j in range(5)],
        ),
        4,
    )


def collapse(i):
    return fine(mix((boom(i), 1, 0), (crumble(i), 0.8, 2 * S16), (crumble(i + 1), 0.7, 5 * S16)), 7)


def splash(i):
    return meat(i)


def pop(i):
    return goo(i)


def beast(i, k, lo, t):
    n = (38, 36, 41, 33, 43, 40)[i % 6] - lo
    x = k(i)
    x = x if x.ndim == 1 else x.mean(1)
    x = x[: int(t * R)]
    q = np.arange(len(x)) / R
    car = (
        saw(hz(n + 5 * np.exp(-q / 0.08) + 0.5 * np.sin(2 * np.pi * 7 * q)))
        + saw(hz(n + 12.1))
        + 0.1 * noise(t)[: len(x)]
        if len(noise(t)) >= len(x)
        else saw(hz(n) + 0 * q)
    )
    return fine(gate(mix((vocoder(x, car), 1, 0), (x / abs(x).max(), 0.35, 0)), t * 0.9, 0.08), 5)


grunt = lambda i: beast(i, materie.grunt, 0, 0.3)
roar = lambda i: beast(i, materie.roar, 12, 1.1)
groan = lambda i: beast(i, materie.groan, 5, 0.6)
# --- angeli robot: accordi funk (settima e nona), a tempo con lo sparo
D9 = [50, 54, 60, 64, 65 + 0]
D79 = [50, 60, 66, 69, 77]
Dm9 = [50, 57, 60, 65, 76]
G13 = [43, 53, 59, 64, 69]
F9 = [41, 55, 57, 63, 67]
Bb9 = [46, 56, 62, 65, 72]
A79 = [45, 55, 61, 64, 72]
Dmaj9 = [50, 57, 61, 66, 76]
WOW = [(0, 'oo'), (0.07, 'ah'), (0.22, 'ah'), (0.34, 'oh')]
YEAH = [(0, 'ee'), (0.10, 'eh'), (0.24, 'ah')]
WA = [(0, 'oo'), (0.05, 'ah')]


def aria(x):
    return hall(end(x, 60), 1.0, 0.20, 0.01)


def st(x, t=0.18, wet=0.5):
    return np.stack([gated(x[:, k], t, wet) for k in (0, 1)], 1)


def hit(n, a=1.0):
    return [
        ((inst(61, [n + 12, n + 19, n + 24], 0.10)), 0.45 * a, 0),
        (fall(perc(36, 25, 0.9), 14, 0.03), 0.9 * a, 0),
        (gated(perc(39, 24, 1), 0.14, 1), 0.55 * a, 0),
        (inst(37, n, 0.12), 0.6 * a, 0),
    ]


def full(i):
    ch = (D79, G13)[i % 2]
    n = ch[0] - 12
    v = aria(robo(ch, WOW, 0.36))
    return trim(
        fat(
            tnh(
                smix(
                    (st(v), 1.0, 0),
                    *[(x, a * 0.7, t) for x, a, t in hit(n)],
                    (chop(robo(ch, WA, 3 * S16), [0, 0, 0.9]), 0.0, 0),
                )
                * 0.7
            ),
            3.5,
        )
    )


def hopen(i):
    "l'aureola si stringe in 0,55 secondi: il filtro si apre e finisce nell'istante giusto per premere"
    n = int(0.55 * R)
    q = np.arange(n) / n
    v = robo(Dm9, [(0, 'oo'), (0.25, 'oh'), (0.5, 'ah')], 0.55, -12)[:n]
    v = np.stack([svf(v[:, k], 300 + 4200 * q**2, 3) for k in (0, 1)], 1) * (0.15 + 0.85 * q)[:, None]
    return trim(fat(hall(end(v, 25), 0.35, 0.10, 0.005), 1.5)) * 0.8


def hweak(i):
    return trim(fat(robo([50, 53, 57], [(0, 'ah'), (0.12, 'oo')], 0.26, 3), 3))


def hempty(i):
    return trim(fat(robo([45, 48, 51], [(0, 'oh'), (0.3, 'oo')], 0.34, 5), 2)) * 0.8


ELP = {
    0: (A79, [1, 0.0, 0.8, 0.8, 0, 1, 0, 0.7], WA),
    2: (Dm9, [1, 0, 0, 1, 0, 0, 1, 0.0], WOW),
    4: (F9, [1, 1, 1, 1, 0.8, 0.6, 0.4, 0.3], [(0, 'oo'), (0.2, 'ee'), (0.5, 'ah'), (0.9, 'oo')]),
    7: (Dmaj9, [1, 0, 1, 0, 1, 0, 1, 1], YEAH),
    1: (Bb9, [1, 0, 1, 1, 0, 0, 0, 0], WA),
    3: (Bb9, [1, 1, 1, 1, 1, 1, 0.6, 0.3], WOW),
    5: ([38, 45, 50, 56, 60], [1, 0, 0, 0, 1, 0, 0, 0], WOW),
    6: ([45, 51, 55, 61, 66], [1, 0.8, 0, 1, 0.8, 0, 0.6, 0], YEAH),
}


def chops(ch, pat, path):
    "accordo che sale a ogni pezzetto, ogni sillaba riparte da capo"
    o = []
    n = int(S16 * R)
    for j, a in enumerate(pat):
        L = 1
        while j + L < len(pat) and pat[j + L] == 0 and L < 3:
            L += 1
        o.append(
            (
                robo(ch, [(t * 0.6, v) for t, v in path], S16 * L * 0.86, -3)
                * np.minimum(1, np.linspace(12 * L, 0, int(S16 * L * 0.86 * R)))[:, None],
                a,
                j * S16,
            )
            if a
            else (np.zeros((8, 2)), 0, j * S16)
        )
    return smix(*o)


def elem(e, i, big):
    p = materie.elem(e, i, 'p')
    p = wah(bit(fall(p[: int(0.7 * R)], 10, 0.05), 12000, 6, 0.5), 6000, 500, 0.2, 3, 0, 0.4)
    if big != True:
        return fine(gate(p, 0.4 if big == 'p' else 0.25, 0.1), 5 if big == 'p' else 3)
    ch, pat, path = ELP[e]
    v = aria(st(chops(ch, pat, path), 0.10, 0.35))
    n = ch[0] - 12 if ch[0] > 42 else ch[0]
    return trim(
        fat(
            tnh(
                smix(
                    (v, 1.0, 0.02),
                    (fine(p, 5), 0.75, 0),
                    *[(x, a * 0.8, t) for x, a, t in hit(n)],
                    (gate(chopm(inst(37, n, 0.5), 1, S16), 0.1), 0.0, 0),
                    (inst(37, n + 12, 0.08), 0.5, 3 * S16),
                    (inst(37, n + 10, 0.08), 0.5, 5 * S16),
                    (inst(37, n + 7, 0.08), 0.45, 6 * S16),
                )
                * 0.7
            ),
            4,
        )
    )


def react(i):
    return trim(fat(smix((boom(i), 1, 0), (chops(D79, [1, 0, 1, 1], WA), 0.8, 0.03)), 7))


def parry(i):
    return trim(fat(smix((slam(i), 0.8, 0), (metal(i), 0.8, 0), (robo(D79, WA, 0.16), 0.7, 0)), 6))


def found(i):
    return trim(
        fat(
            smix(
                *[(robo(ch, WA, S16 * 0.9), 0.9, t * S16) for ch, t in ((Dm9, 0), (F9, 1), (G13, 2))],
                (st(robo(D79, WOW, 0.45)), 1, 4 * S16),
                *[(x, a * 0.6, t + 4 * S16) for x, a, t in hit(38)],
            ),
            4,
        )
    )


def dying(x):
    return hall(x * np.linspace(1, 0, len(x))[:, None] ** 0.8, 1.4, 0.35)


def purify(i):
    "due battute di funk celeste e un accordo finale"
    l = []
    s = S16
    for bar, (a, b) in enumerate(((Dm9, G13), (Bb9, A79))):
        t = bar * 16 * s
        for ch, off, pat in ((a, 0, [1, 0, 0, 1, 0, 0, 0.9, 0]), (b, 8, [0, 1, 0, 1, 1, 0, 1, 0.8])):
            l.append((st(chops(ch, pat, WOW if bar == 0 else YEAH), 0.08, 0.3), 0.9, t + off * s))
        for ch, off, pn in (
            (a, 0, [(0, 0), (2, 12), (3, 0), (5, 10), (7, 12)]),
            (b, 8, [(0, 0), (2, 0), (3, 12), (5, 7), (6, 10)]),
        ):
            r = ch[0] - 12 if ch[0] > 43 else ch[0]
            for z, d in pn:
                l.append((wah(inst(37, r + d, 0.09), 700, 2600, 0.03, 4, 0, 0.6), 0.62, t + (off + z) * s))
        for z in (0, 6, 10):
            l.append((fall(perc(36, 25, 1), 12, 0.02), 0.95, t + z * s))
        for z in (4, 12):
            l.append((gated(perc(38, 24, 1), 0.15, 1), 0.75, t + z * s))
            l.append((perc(39, 25), 0.6, t + z * s))
        for z in range(0, 16):
            l.append((perc(46 if z % 8 == 7 else 42, 25)[: int(0.09 * R)], 0.22 + 0.12 * (z % 4 == 2), t + z * s))
        for z in (3, 11):
            l.append((inst(61, [62, 65, 69], 0.07), 0.35, t + z * s))
    T = 32 * s
    l += [
        (dying(robo(D79 + [81], [(0, 'oo'), (0.12, 'ah'), (0.9, 'ah'), (1.8, 'ee')], 2.2, -5)), 1.1, T),
        (boom(0), 0.55, T - 0.035),
    ] + [(x, a, t + T) for x, a, t in hit(38)]
    return trim(fat(tnh(smix(*l) * 0.75), 1.5))


def gulp(i):
    q = Q(1.2)
    return fine(
        gate(
            mix(
                (wah(bit(materie.boom(0)[int(0.03 * R) :], 10000, 6), 200, 1800, 0.4, 6)[: int(1.2 * R)], 0.7, 0),
                (zap(hz(50), hz(21), 3.5, 0.6, 1.3, 'saw', 4), 1, 0),
                (chopm(goo(0), 4, S16), 0.6, 2 * S16),
            ),
            1.0,
            0.3,
        ),
        7,
    )


def flame(i):
    return fine(gate(wah(bit(materie.flame(i), 12000, 6), 600, 2600, 0.12, 3, 0, 0.4), 0.28, 0.1), 3)


def trill(i):
    "una pulce che avvisa: cuica a raffica"
    return fine(
        mix(
            *[
                (perc(c([78, 79, 78], i + j), 0, 1.15 + 0.12 * j)[: int(0.07 * R)], 0.9 - 0.12 * j, j * S16 / 2)
                for j in range(4)
            ]
        ),
        3,
        2,
        2,
    )


def call(i):
    "il richiamo del branco: una voce che sale e chiede risposta"
    q = Q(0.9)
    x = materie.roar(i).mean(1)[: len(q)]
    n = len(x)
    f = hz(45 + 7 * np.minimum(1, np.arange(n) / R / 0.35) ** 2 + 0.4 * np.sin(2 * np.pi * 6 * np.arange(n) / R))
    return fine(
        gate(
            mix(
                (vocoder(vowels([(0, 'oo'), (0.35, 'ah'), (0.7, 'oo')], n), saw(f) + saw(f * 1.505)), 1, 0),
                (x / abs(x).max(), 0.35, 0),
            ),
            0.75,
            0.14,
        ),
        5,
    )


def swarm(i):
    q = Q(0.6)
    return fine(
        svf(
            saw(hz(57 + i) * (1 + 0.06 * np.sin(2 * np.pi * 31 * q)))
            + saw(hz(64 + i) * (1 + 0.05 * np.sin(2 * np.pi * 23 * q))),
            1400 + 900 * np.sin(2 * np.pi * q / S16),
            4,
        )
        * (0.5 + 0.5 * np.sin(2 * np.pi * q / S16 * 2))
        * np.minimum(1, (0.6 - q) * 8)
        * np.minimum(1, q * 20),
        2,
        0,
        0,
    )


def caw(i):
    return fuse(
        wah(g('sp:misc_crow', (0.8, 0.9, 0.72, 1.0)[i % 4], dur=0.35), 500, 2800, 0.10, 5, 0, 0.4),
        1,
        [(perc(79, 0, 0.8 + 0.1 * i), 0.5, 0)],
        lim=0.25,
    )


def bell(i):
    return trim(
        fat(
            aria(
                smix(
                    (st(robo([38, 50, 57, 62], [(0, 'oo'), (0.08, 'oh'), (0.5, 'ah')], 0.8)), 1, 0),
                    *[(x, a * 0.7, t) for x, a, t in hit(38)],
                )
            ),
            3,
        )
    )


def winch(i):
    return fine(
        mix(
            *[
                (wah(inst(7, 45 + c([0, 0, 3, 5], j), 0.04), 700 + 250 * j, 2600, 0.03, 5, 1, 0), 0.8, j * S16)
                for j in range(8)
            ],
            *[(perc(37, 25, 0.8 + 0.03 * j), 0.5, j * S16 / 2) for j in range(16)],
        ),
        3,
    )


def ring(x, f=0.25):
    "giunta invisibile: la coda sfuma dentro la testa"
    n = int(f * R)
    w = np.linspace(0, 1, n) ** 0.5
    y = x[: len(x) - n].copy()
    y[:n] = y[:n] * w + x[-n:] * w[::-1]
    y = np.tanh(y / (np.sqrt((y**2).mean()) * 3.2))
    return y / abs(y).max() * 0.9


L18 = 18 * S16 + 0.25


def lfire(i):
    q = Q(L18)
    x = np.resize(raw('fw_loop')[4000:-4000], len(q))
    return ring(
        svf(x / abs(x).max() * 3 + noise(L18) * 0.25, 700 + 500 * np.sin(2 * np.pi * q / (S16 * 6)) ** 2, 1.6)
        + 0.25 * x / abs(x).max()
    )


def lhiss(i):
    q = Q(L18)
    return ring(svf(noise(L18), 4200 + 900 * np.sin(2 * np.pi * q / (S16 * 3)), 2.2, 1) * 2)


def larc(i):
    q = Q(L18)
    r = np.random.default_rng(5)
    e = np.repeat(r.choice([0.15, 0.5, 1], int(L18 / S16 * 4) + 2), int(S16 / 4 * R))[: len(q)]
    e = sg.sosfiltfilt(sg.butter(2, 120, 'low', fs=R, output='sos'), e)
    return ring(
        (svf(saw(hz(50) * (1 + 0 * q)) + saw(hz(57.1) * (1 + 0 * q)), 1800, 3) + svf(noise(L18), 5000, 2, 1)) * e
    )


def lhum(i):
    q = Q(L18)
    return ring(
        svf(
            robo(Dm9, [(0, 'oo'), (L18, 'oo')], L18, 0).mean(1)[: len(q)] * 2,
            520 + 260 * np.sin(2 * np.pi * q / (S16 * 9)),
            2,
        )
    )


def lscrape(i):
    q = Q(L18)
    x = np.resize(g('sabre-draw-slow-2', 0.6)[6000:-6000], len(q))
    x = x / (follow(x, 0.01, 0.1) + 0.05)
    return ring(
        svf(x, 700 + 900 * (0.5 + 0.5 * np.sin(2 * np.pi * q / (S16 * 2))), 2.5) + 0.5 * svf(noise(L18), 900, 1.5, 1)
    )


# nome: (ricetta, quante varianti, altri argomenti)
KIT = {
    'Boiler(0)': (shot, 8, (0,)),
    'Boiler(1)': (shot, 8, (0.5,)),
    'Boiler(2)': (shot, 8, (1.0,)),
    'Punch': (punch, 4, ()),
    'Flesh': (flesh, 8, ()),
    'Meat': (meat, 5, ()),
    'Bone': (bone, 6, ()),
    'Snap': (snapb, 5, ()),
    'Stone': (stone, 6, ()),
    'Concrete': (concrete, 6, ()),
    'Salt': (salt, 6, ()),
    'Wood': (wood, 6, ()),
    'Splinter': (wood, 4, (1,)),
    'Glass': (glass, 6, ()),
    'Shatter': (glass, 4, (1,)),
    'Metal': (metal, 6, ()),
    'Goo': (goo, 6, ()),
    'Dirt': (dirt, 6, ()),
    'Gore': (gore, 5, ()),
    'Thud': (thud, 4, ()),
    'Swish': (swish, 4, ()),
    'Heave': (swish, 2, (0.7,)),
    'Slam': (slam, 3, ()),
    'Boom': (boom, 3, ()),
    'Latch': (latch, 2, ()),
    'Drum': (latch, 2, ()),
    'Crumble': (crumble, 3, ()),
    'Collapse': (collapse, 2, ()),
    'Vent': (vent, 2, ()),
    'Ricochet': (ric, 6, ()),
    'Wing': (wing, 3, ()),
    'Splash': (splash, 3, ()),
    'Pop': (pop, 8, ()),
    'Roar': (roar, 4, ()),
    'Grunt': (grunt, 6, ()),
    'Groan': (groan, 4, ()),
    'HaloOpen': (hopen, 1, ()),
    'HaloFull': (full, 2, ()),
    'HaloWeak': (hweak, 1, ()),
    'HaloEmpty': (hempty, 1, ()),
    'React': (react, 2, ()),
    'Parry': (parry, 3, ()),
    'Gulp': (gulp, 1, ()),
    'Found': (found, 1, ()),
    'Purify': (purify, 1, ()),
    'Pulse': (hweak, 1, ()),
    'Bell': (bell, 1, ()),
    'Flame': (flame, 3, ()),
    'El(0, true)': (elem, 1, (0, True)),
    'El(0, false)': (elem, 3, (0, False)),
    'El(1, true)': (elem, 1, (1, True)),
    'El(1, false)': (elem, 3, (1, False)),
    'El(2, true)': (elem, 1, (2, True)),
    'El(2, false)': (elem, 3, (2, False)),
    'El(3, true)': (elem, 1, (3, True)),
    'El(3, false)': (elem, 3, (3, False)),
    'El(4, true)': (elem, 1, (4, True)),
    'El(4, false)': (elem, 3, (4, False)),
    'El(5, true)': (elem, 1, (5, True)),
    'El(5, false)': (elem, 3, (5, False)),
    'El(6, true)': (elem, 1, (6, True)),
    'El(6, false)': (elem, 3, (6, False)),
    'El(7, true)': (elem, 1, (7, True)),
    'El(7, false)': (elem, 3, (7, False)),
    'Trill': (trill, 4, ()),
    'Call': (call, 3, ()),
    'Swarm': (swarm, 2, ()),
    'Caw': (caw, 4, ()),
    'Winch': (winch, 1, ()),
    'LoopFire': (lfire, 1, ()),
    'LoopHiss': (lhiss, 1, ()),
    'LoopArc': (larc, 1, ()),
    'LoopHum': (lhum, 1, ()),
    'LoopScrape': (lscrape, 1, ()),
    'Blast(0)': (elem, 2, (0, 'p')),
    'Blast(1)': (elem, 2, (1, 'p')),
    'Blast(2)': (elem, 2, (2, 'p')),
    'Blast(3)': (elem, 2, (3, 'p')),
    'Blast(4)': (elem, 2, (4, 'p')),
    'Blast(5)': (elem, 2, (5, 'p')),
    'Blast(6)': (elem, 2, (6, 'p')),
    'Blast(7)': (elem, 2, (7, 'p')),
}


def make(k):
    f, n, a = KIT[k]
    return [f(a[0], i, a[1]) if f is elem else f(i, *a) for i in range(n)]
