#!/usr/bin/env python3
"""L'affresco della cupola in assets/affresco.png: la guerra senza fine tra angeli e bozze scartate, in otto spicchi.

Uso: python3 tools/affresco.py [uscita.png] [spicchi...]
Stessa bottega dei segni dei miracoli (xilo.py), ma a tre tinte: le bestie sono nere coi tagli chiari, gli angeli il loro
rovescio, avorio coi tagli neri, così si distinguono da terra a trenta metri; il cinabro è la forza che agisce. Ogni
spicchio è un foglio da 200 per 420 unità, disteso: in basso è largo quanto la cupola all'imposta, in alto si stringe
verso l'occhio. Dal basso: l'inferno, la scena, i serafini, la gloria. I nomi delle scene stanno nella fascia in fondo.
"""
import math
import sys
from multiprocessing import Pool

import cairosvg, cv2, io
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import binary_dilation, distance_transform_edt, gaussian_filter

import xilo

WIDE, TALL, RES = 200, 420, 6
xilo.U, xilo.N = RES, TALL * RES
xilo.noise.__defaults__ = (xilo.N, xilo.N)
from xilo import FORCE, GAP, INK, at, cut, dot, face, feather, fill, line, move, ray, tongue, tooth, turn
import segni

LEFT = (TALL - WIDE) / 2
# quanto è largo lo spicchio a quest'altezza (0 in fondo, 1 all'occhio): lo stesso arco di `duomo.rs`
Q, LAST = 1.6, math.acos((2.6 / 19 + 0.6) / 1.6)


def half(y):
    f = LAST * (1 - y / TALL)
    return 100 * (1 - Q + Q * math.cos(f))


def put(what, x, y, s=1.0, deg=0.0, mirror=False):
    """Una figura da 100x100 col centro in (x, y)."""
    m = "scale(-1 1)" if mirror else ""
    return f'<g transform="translate({x} {y}) rotate({deg}) scale({s}) {m} translate(-50 -50)">{what}</g>'


# ---- gli angeli
def wing(x, y, n, a0, a1, l0, l1, w):
    """Mezza ala: penne a ventaglio dalla più corta alla più lunga, e sopra le copritrici."""
    o = "".join(feather(x + k * 2.2, y - k * 1.6, l0 + (l1 - l0) * k / (n - 1), w, a0 + (a1 - a0) * k / (n - 1), 1.5) for k in range(n))
    return o + "".join(feather(x + k * 2.6, y - k * 1.2, l0 * 0.55, w * 0.85, a0 + (a1 - a0) * (k + 0.4) / n, 1.3) for k in range(n - 1))


def both(f):
    return f + segni.flip(f)


def helm(x, y, s=1.0):
    o = fill("M0 -12Q10 -12 10 -1V6Q6 13 0 13Q-6 13 -10 6V-1Q-10 -12 0 -12Z", INK, 1.7)
    return move(o + line("M-6 0H6M0 0V9", 2.8, GAP, cap="butt"), x, y, s)


def nimbus(x, y, r, n=14):
    return dot(x, y, r, FORCE) + "".join(ray(x, y, r + 2, r + 10, k * 360 / n, 4) for k in range(n))


def sword(x1, y1, x2, y2, w=6):
    n = math.hypot(x2 - x1, y2 - y1)
    a = math.degrees(math.atan2(x2 - x1, y1 - y2))
    o = fill(f"M{-w / 2} -14L{-w / 2} {-n + w}L0 {-n}L{w / 2} {-n + w}L{w / 2} -14Z", INK, 1.6) + line(f"M0 -18V{-n + w * 1.6}", 1.5, GAP)
    o += fill("M-13 -15Q0 -10 13 -15V-9Q0 -5 -13 -9Z", INK, 1.4) + line("M0 -9V4", 4.6, INK, 1) + dot(0, 6, 4, INK, 1)
    return f'<g transform="translate({x1} {y1}) rotate({a:.1f})">{o}</g>'


def champion():
    """L'angelo in armatura, ali spalancate, la spada alta e lo scudo davanti."""
    o = nimbus(50, 22, 17)
    o += both(wing(62, 46, 7, 128, 28, 34, 66, 13))
    # gambe in affondo, gonna di lamiera
    o += fill("M44 74L30 92L22 112H35L42 97L53 80Z", INK, 1.6) + fill("M54 76L70 90L73 112H86L82 86L66 70Z", INK, 1.6) + line("M29 95L39 99M71 92L82 88", 2, GAP)
    o += fill("M18 111H37L36 118H12Z", INK, 1.4) + fill("M72 111H88L96 118H72Z", INK, 1.4)
    o += fill("M36 60H64L74 84Q50 93 27 84Z", INK, 1.8) + "".join(cut(50 + d * 0.45, 64, 50 + d, 87, 2.2) for d in (-17, -6, 6, 17))
    o += fill("M33 38Q50 31 67 38L63 62Q50 67 37 62Z", INK, 1.8) + line("M37 60Q50 65 63 60", 2, GAP) + cut(50, 39, 50, 58, 2.6) + cut(40, 44, 46, 50, 2) + cut(60, 44, 54, 50, 2)
    o += sword(84, 22, 112, -42, 8) + line("M64 41L80 44L84 24", 9.5, INK, 1.7) + dot(67, 41, 8.4, INK, 1.4)
    o += line("M36 42L24 54", 9.5, INK, 1.7) + dot(33, 41, 8.4, INK, 1.4)
    o += fill("M6 42Q20 36 34 42V60Q32 76 20 84Q8 76 6 60Z", INK, 2) + line("M20 44V78M9 56H31", 4, GAP)
    return o + helm(50, 22, 1.05)


def diver():
    """Scende a testa in giù con la lancia."""
    o = both(wing(60, 52, 6, 58, 6, 34, 64, 12))
    o += fill("M44 46L38 14L46 4L50 44L55 2L63 12L57 46Z", INK, 1.4) + fill("M38 44H62L66 62L60 74H40L34 62Z", INK, 1.8) + line("M39 50H61", 2, GAP) + cut(50, 54, 50, 72, 2.4)
    o += line("M50 20V128", 4.4, INK, 1.5) + fill("M50 146L42 124H58Z", FORCE, 1.2) + line("M37 66L44 88M63 66L54 98", 7.6, INK, 1.4)
    return o + turn(helm(50, 82, 0.95), 180, 50, 82)


def seraph():
    """Un volto e sei ali."""
    o = nimbus(50, 50, 15, 12)
    o += both(wing(56, 44, 5, 62, 12, 32, 46, 11)) + both(wing(60, 52, 4, 112, 80, 32, 42, 11)) + both(wing(55, 62, 4, 172, 140, 26, 40, 10))
    return o + dot(50, 51, 14, INK, 1.8) + face(50, 50, 1.15)


def herald():
    """L'angelo con la tromba, dalla cintola in su."""
    o = nimbus(50, 24, 13, 12) + both(wing(60, 44, 6, 120, 22, 28, 50, 11))
    o += fill("M38 40Q50 34 62 40L72 96Q50 104 28 96Z", INK, 1.8) + "".join(cut(50 + d * 0.5, 58, 50 + d, 98, 2.4) for d in (-15, -5, 5, 15))
    o += line("M58 28L100 12", 4.4, INK, 1.6) + fill("M98 7L122 -4L118 28L102 17Z", FORCE, 1.4) + line("M62 44L76 42L80 24M40 44L54 50L68 30", 7, INK, 1.5)
    return o + dot(50, 25, 11, INK, 1.7) + face(50, 24, 0.95)


def kneeling():
    """Chi aspetta di alzarsi: in ginocchio, le mani giunte."""
    o = both(wing(56, 46, 5, 160, 120, 30, 48, 11)) + nimbus(50, 20, 12, 12)
    o += fill("M36 40Q50 34 62 40L68 74L88 82V94H24Q26 70 36 40Z", INK, 1.8) + "".join(cut(*q, 2.4) for q in ((44, 60, 36, 90), (54, 62, 54, 91), (62, 74, 74, 92)))
    return o + line("M58 46L70 54L76 40", 7, INK, 1.5) + helm(50, 22, 0.95)


def fallen():
    """Riverso, un'ala spezzata, la spada lasciata."""
    o = "".join(feather(40 + k * 9, 62, l, 13, d, 1.5) for k, (d, l) in enumerate(((-70, 48), (-48, 56), (-24, 40), (8, 46), (34, 30))))
    o += fill("M18 62Q34 50 66 56L104 64L126 60L128 70L104 78L64 80Q30 84 18 74Z", INK, 1.8) + "".join(cut(*q, 2.4) for q in ((40, 62, 62, 76), (58, 60, 78, 76), (84, 66, 104, 72)))
    return o + line("M36 74L24 92L4 96", 7.4, INK, 1.5) + turn(helm(8, 66, 1.05), -80, 8, 66) + line("M9 51A15 5 -20 0 0 -14 62", 3, FORCE)


# ---- le bozze scartate
def head():
    """Un muso sbagliato: troppi denti e troppi occhi."""
    o = fill("M-6 62Q-10 30 10 18L6 0L24 14L30 -6L42 14Q74 14 104 34Q108 42 100 46L52 50L96 66Q100 74 90 78Q58 84 40 76Q16 84 -6 62Z", INK, 2)
    for x, y, l, d in ((97, 44, 18, 178), (85, 46, 12, 182), (73, 47, 15, 178), (61, 49, 10, 180), (91, 67, 15, -4), (78, 62, 11, 2), (66, 57, 11, 0)):
        o += tooth(x, y, l, d, 3.8)
    for x, y, r in ((50, 29, 6.6), (34, 27, 4.6), (64, 31, 3.8), (38, 40, 3.4)):
        o += dot(x, y, r, GAP) + dot(x + r * 0.2, y, r * 0.45, FORCE)
    return o + cut(20, 34, 10, 58, 3, 4) + cut(30, 52, 24, 70, 3, 3) + cut(94, 36, 84, 34, 2)


def claw(x, y, deg, s=1.0):
    o = "".join(tooth(k * 5, 0, 15, 180 + k * 16, 3.2) for k in (-1, 0, 1)) + dot(0, 0, 7.5)
    return f'<g transform="translate({x} {y}) rotate({deg}) scale({s})">{o}</g>'


def brute():
    """La bestia grande, ritta sulle zampe di dietro: costole fuori, aculei sul dorso, coda."""
    o = line("M8 104Q-26 110 -34 84Q-38 64 -20 62", 9, INK, 1.8) + tooth(-20, 62, 18, 60, 6)
    o += "".join(tooth(x, y, l, d, 6) for x, y, l, d in ((-4, 78, 24, -74), (2, 60, 27, -62), (12, 42, 28, -48), (24, 28, 26, -30)))
    o += fill("M4 112Q-12 74 14 44Q34 18 62 30Q72 44 62 62Q52 84 56 112Z", INK, 2)
    for k in range(5):
        o += line(f"M{24 + k * 1.5} {50 + k * 9}Q{44 + k} {46 + k * 9} {58 - k * 2.4} {58 + k * 9}", 2.5, GAP)
    o += fill("M6 100Q0 124 12 132L8 146H26L30 128Q38 112 30 96Z", INK, 1.8) + fill("M38 102Q48 122 42 134L44 146H62L60 124Q62 108 54 96Z", INK, 1.8) + claw(18, 148, 0, 1.1) + claw(54, 148, 0, 1.1)
    o += line("M50 52Q74 62 88 50L100 58", 10.5, INK, 1.8) + claw(104, 60, -70, 1.1) + line("M44 70Q66 88 84 82L94 92", 10, INK, 1.8) + claw(98, 95, -50, 1.1)
    return o + f'<g transform="translate(38 -12) rotate(-8) scale(0.82)">{head()}</g>'


def crawler():
    """Una bestia piccola che corre a quattro zampe."""
    o = "".join(tooth(x, y, l, d, 5) for x, y, l, d in ((12, 50, 20, -50), (26, 42, 22, -28), (42, 40, 20, -10)))
    o += line("M10 60L-10 52L-22 62", 6, INK, 1.5) + "".join(line(p, 7.4, INK, 1.5) for p in ("M16 62L6 80L16 96", "M28 64L34 82L26 98", "M52 62L62 78L54 96", "M60 58L78 72L76 92"))
    o += "".join(claw(x, y, 0, 0.6) for x, y in ((16, 97), (26, 99), (54, 97), (76, 93)))
    o += fill("M4 62Q10 44 40 42Q66 42 70 56Q62 72 40 70Q14 74 4 62Z", INK, 1.8) + "".join(cut(*q, 2.4, 3) for q in ((24, 50, 26, 66), (36, 48, 38, 66), (48, 48, 50, 64)))
    return o + f'<g transform="translate(56 24) scale(0.52)">{head()}</g>'


def tumbling():
    """Chi viene buttato via: a gambe all'aria."""
    return turn(crawler(), 160, 45, 65)


def hellmouth():
    """La bocca dell'inferno, com'era nei portali: larga quanto lo spicchio."""
    o = fill("M-4 118V50Q8 8 54 14Q78 -6 100 10Q122 -6 146 14Q192 8 204 50V118Z", INK)
    o += "".join(tooth(x, y, l, d, 9) for x, y, l, d in ((22, 24, 34, -26), (48, 14, 30, -12), (152, 14, 30, 12), (178, 24, 34, 26)))
    o += fill("M18 118Q20 70 60 60Q100 48 140 60Q180 70 182 118Z", GAP)
    o += "".join(tongue(x, 122, l, w, d, k) for x, l, w, d, k in ((36, 34, 17, -8, -0.3), (56, 48, 20, -4, 0.3), (78, 40, 18, 0, -0.3), (101, 56, 22, 0, 0.3), (122, 40, 18, 3, 0.3), (144, 50, 20, 6, -0.3), (165, 34, 17, 8, 0.3)))
    o += "".join(tooth(x, y, l, 180 + d, 7.5) for x, y, l, d in ((28, 82, 26, 8), (44, 67, 24, 5), (62, 60, 30, 3), (82, 55, 22, 1), (100, 53, 28, 0), (118, 55, 22, -1), (138, 60, 30, -3), (156, 67, 24, -5), (172, 82, 26, -8)))
    for s, x in ((-1, 58), (1, 142)):
        o += fill(f"M{x - 22} 40Q{x} 18 {x + 22} 40Q{x} 52 {x - 22} 40Z", GAP) + dot(x, 37, 9.5, FORCE) + dot(x, 37, 4, INK) + line(f"M{x - 24} {30 + s * -3}Q{x} 8 {x + 24} {30 + s * 3}", 4, GAP)
    return o + cut(92, 24, 90, 46, 3.4, 3) + cut(108, 24, 110, 46, 3.4, -3)


def blaze(y, seed, n=11, high=40):
    """Una siepe di fiamme da un bordo all'altro."""
    r = np.random.default_rng(seed)
    return "".join(tongue(100 + (k - n / 2 + 0.5) * 212 / n, y, high * r.uniform(0.6, 1.1), 20, r.uniform(-8, 8), r.choice([-0.3, 0.3]), FORCE, 1.4) for k in r.permutation(n))


def skulls(y, seed, n=9):
    o, r = "", np.random.default_rng(seed)
    for k in r.permutation(n):
        x, s = 100 + (k - n / 2 + 0.5) * 205 / n, r.uniform(0.85, 1.15)
        c = fill("M0 -13Q12 -13 12 -1Q12 5 7 7V14H-7V7Q-12 5 -12 -1Q-12 -13 0 -13Z", INK, 1.6) + dot(-5, -1, 3.6, GAP) + dot(5, -1, 3.6, GAP) + line("M-3.4 9V14M0 9V14M3.4 9V14", 1.4, GAP)
        o += f'<g transform="translate({x:.1f} {y + r.uniform(-3, 3):.1f}) rotate({r.uniform(-25, 25):.0f}) scale({s:.2f})">{c}</g>'
    return o


def eggs(y):
    o = ""
    for x, yy, s in ((24, 6, 1.0), (176, 8, 1.0), (62, 14, 0.8), (140, 14, 0.85), (100, 10, 1.1)):
        c = fill("M0 -24Q17 -14 16 6Q14 22 0 22Q-14 22 -16 6Q-17 -14 0 -24Z", INK, 1.8) + fill("M-9 2Q0 -14 9 2Q0 14 -9 2Z", GAP) + dot(0, 1, 4.4, FORCE)
        o += move(c, x, y + yy, s)
    return o


def city(x, y, s, broken=False):
    """Le case degli uomini, con la cupola in mezzo."""
    o = ""
    for a, b, h in ((-58, -38, 34), (-38, -22, 46), (22, 38, 42), (38, 58, 30)):
        o += fill(f"M{a} 0V{-h}L{(a + b) / 2} {-h - 12}L{b} {-h}V0Z", INK, 1.4) + fill(f"M{(a + b) / 2 - 3} {-h + 8}H{(a + b) / 2 + 3}V{-h + 18}H{(a + b) / 2 - 3}Z", GAP)
    o += fill("M-24 0V-34H24V0Z", INK, 1.6) + fill("M-21 -36Q-20 -66 0 -74Q20 -66 21 -36Z", INK, 1.6) + "".join(line(f"M{d} -37Q{d * 0.9} -60 0 -73", 1.8, GAP) for d in (-11, 0, 11))
    o += line("M0 -74V-86M-5 -81H5", 2.6, INK) + fill("M-7 0V-14Q0 -24 7 -14V0Z", FORCE, 1.2)
    if broken:
        o += fill("M6 -80L14 -52L4 -44L16 -28L30 -44L26 -70Z", GAP) + "".join(tongue(a, -b, 30, 13, d) for a, b, d in ((16, 30, 6), (-48, 36, -6), (34, 42, 8)))
    return move(o, x, y, s)


def cloud(y, seed, n=8, w=None):
    r, w = np.random.default_rng(seed), w or half(y)
    o = ""
    for k in r.permutation(n):
        x, q = 100 + (k - n / 2 + 0.5) * 2.1 * w / n, w / n * r.uniform(1.2, 1.5)
        o += dot(x, y + r.uniform(-3, 3), q, INK, 1.6) + line(f"M{x - q * 0.5:.1f} {y:.1f}A{q * 0.5:.1f} {q * 0.5:.1f} 0 0 1 {x + q * 0.5:.1f} {y:.1f}", 2, GAP)
    return o


def host(y, seed, n=7, s=0.7, w=None):
    """Una schiera in armi: elmi, nimbi e lance fitte."""
    r, w = np.random.default_rng(seed), w or half(y) * 0.9
    xs = [100 + (k - n / 2 + 0.5) * 2 * w / n for k in range(n)]
    o = "".join(line(f"M{x + 6 * s:.1f} {y + 20}L{x + r.uniform(2, 9) * s:.1f} {y - r.uniform(44, 60) * s:.1f}", 3, INK, 1.3) + fill(f"M{x + 6 * s - 4:.1f} {y - 50 * s:.1f}L{x + 6 * s:.1f} {y - 68 * s:.1f}L{x + 6 * s + 4:.1f} {y - 50 * s:.1f}Z", FORCE, 1) for x in xs)
    for k in r.permutation(n):
        x, v = xs[k], y + r.uniform(-4, 4)
        o += dot(x, v - 2, 17 * s, FORCE, 1) + fill(f"M{x - 17 * s} {v + 30 * s}Q{x - 15 * s} {v + 10 * s} {x} {v + 10 * s}Q{x + 15 * s} {v + 10 * s} {x + 17 * s} {v + 30 * s}Z", INK, 1.5) + helm(x, v, s)
    return o


def horde(y, seed, n=5, s=0.5, mirror=False):
    """Una schiera di musi, zampe in aria."""
    r, w, o = np.random.default_rng(seed), half(y) * 0.95, ""
    xs = [100 + (k - n / 2 + 0.5) * 2 * w / n for k in range(n)]
    o += "".join(line(f"M{x} {y + 20}L{x + r.uniform(-8, 8):.1f} {y - 26}", 6, INK, 1.4) + claw(x + r.uniform(-4, 4), y - 30, 180 + r.uniform(-25, 25), 0.75) for x in (v + w / n for v in xs[:-1]))
    for k in r.permutation(n):
        o += put(head(), xs[k], y + r.uniform(-5, 5), s * r.uniform(0.9, 1.12), r.uniform(-12, 8), mirror)
    return o


# ---- gli otto spicchi: (bestie e terra, angeli e cielo)
def glory(y=12):
    """In cima: i raggi che scendono dall'occhio."""
    return "".join(ray(100, -60, 62, 62 + (78 if k % 2 else 104), 180 + (k - 4) * 9, 7) for k in range(9))


def choir(n):
    """Il cielo: a spicchi alterni serafini, trombe, o una schiera pronta a scendere."""
    w = half(128)
    top = put(seraph(), 100, 62, 0.42)
    if n % 4 == 0:
        return top + host(152, n, 7, 0.78) + put(segni.star(), 100, 106, 0.46)
    if n % 2:
        return top + put(seraph(), 100, 114, 0.60) + "".join(put(seraph(), 100 + s * w * 0.62, 152, 0.54, s * 8) for s in (-1, 1))
    return top + "".join(put(herald(), 100 + s * w * 0.40, 138, 0.62, s * 5, s < 0) for s in (-1, 1)) + put(segni.star(), 100, 100, 0.36)


def creation():
    clay = "".join(move(line("M-16 0Q0 -12 16 0M-12 8Q0 -2 12 8", 3.4), x, y, 1.2) for x, y in ((24, 388), (76, 392), (128, 388), (178, 392)))
    dark = put(crawler(), 150, 330, 0.66, 0, True) + put(crawler(), 142, 276, 0.34, 0, True) + clay
    return dark, put(segni.hand(), 100, 226, 1.12) + put(kneeling(), 52, 330, 0.80) + put(kneeling(), 50, 272, 0.38), "FIAT"


def discarded():
    dark = put(tumbling(), 64, 246, 0.60, -20) + put(tumbling(), 138, 262, 0.56, 50) + put(crawler(), 98, 288, 0.60, 110) + put(segni.locust(), 148, 214, 0.36, 150) + put(tumbling(), 46, 290, 0.42, 70) + put(tumbling(), 152, 298, 0.44, -40) + move(hellmouth(), 0, 306, 0.995)
    return dark, "".join(ray(100, 172, 8, 112, 180 + d, 9) for d in (-34, -12, 12, 34)) + put(herald(), 54, 212, 0.44), "ABIECTI"


def brood():
    dark = put(segni.locust(), 100, 234, 0.98) + put(crawler(), 44, 298, 0.60) + put(crawler(), 156, 302, 0.60, 0, True) + eggs(336) + horde(386, 5, 6, 0.44)
    return dark + blaze(424, 8, high=18), "", "PROLES"


def war():
    dark = f'<g transform="translate(168 226) scale(-0.74 0.74)">{brute()}</g>' + horde(384, 9, 6, 0.48, True) + blaze(424, 4, high=18)
    light = move(champion(), 12, 268, 0.80) + put(diver(), 64, 214, 0.38, -24)
    return dark, light, "BELLVM"


def ruin():
    dark = city(100, 344, 1.12, True) + put(segni.crow(), 50, 232, 0.50) + put(segni.crow(), 148, 220, 0.42, 0, True) + put(crawler(), 164, 346, 0.56, 0, True) + put(crawler(), 30, 344, 0.46) + put(segni.crow(), 166, 376, 0.34, 0, True) + skulls(404, 12)
    return dark, put(fallen(), 78, 374, 0.90) + put(diver(), 104, 226, 0.42, 200), "RVINA"


def altar():
    beam = fill("M82 176H118L132 330H68Z", FORCE) + "".join(line(f"M{100 + d} 180L{100 + d * 1.5} 330", 2, GAP) for d in (-12, 0, 12))
    steps = "".join(fill(f"M{100 - w} {y}H{100 + w}V{y + 12}H{100 - w}Z", INK, 1.6) for w, y in ((40, 348), (54, 360), (68, 372)))
    fires = "".join(line(f"M{x} 390V340", 4.4) + line(f"M{x - 7} 340H{x + 7}", 4) + "".join(tongue(x + d, 337, h, 7) for d, h in ((-5, 13), (5, 13), (0, 20))) for x in (20, 180))
    light = beam + put(champion(), 100, 296, 0.80) + put(kneeling(), 36, 318, 0.56) + put(kneeling(), 164, 318, 0.56, 0, True) + put(kneeling(), 46, 262, 0.36) + put(kneeling(), 154, 262, 0.36, 0, True)
    return steps + fires + line("M0 392H200", 6), light, "ALTARE"


def purge():
    dark = put(tumbling(), 48, 336, 0.62, 10) + put(crawler(), 150, 358, 0.62, 0) + put(tumbling(), 104, 366, 0.46, 70) + skulls(400, 21) + blaze(424, 14, high=32)
    light = put(diver(), 100, 244, 0.82) + put(diver(), 50, 232, 0.46, -14) + put(diver(), 150, 232, 0.46, 14) + put(segni.chariot(), 150, 312, 0.50) + put(diver(), 58, 290, 0.36, -8)
    return dark, light, "PVRGATIO"


def again():
    x, y, r = 100, 276, 60
    # il serpente che si morde la coda: dentro, sempre la stessa battaglia
    snake = line(f"M{x + 20} {y - r + 2}A{r} {r} 0 1 1 {x - 14} {y - r + 1}", 17, INK, 2)
    for k in range(20):
        a = 24 + k * 16.4
        (p, q), (u, v) = at(x, y, r - 7, a), at(x, y, r + 7, a + 5)
        snake += line(f"M{p:.1f} {q:.1f}L{u:.1f} {v:.1f}", 2, GAP)
    snake += f'<g transform="translate({x - 34} {y - r - 20}) scale(0.5)">{head()}</g>'
    dark = snake + skulls(402, 30) + blaze(424, 31, high=16) + put(crawler(), 120, 290, 0.52, 0, True) + put(crawler(), 170, 356, 0.40, 0, True)
    return dark, put(champion(), 80, 270, 0.52) + put(kneeling(), 32, 360, 0.50), "ITERVM"


SCENES = [again, creation, discarded, brood, war, ruin, altar, purge]


# ---- la stampa
def masks(body):
    n = xilo.N
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{-LEFT} 0 {TALL} {TALL}"><path d="M-500 -500H900V900H-500Z" fill="{GAP}"/>{body}</svg>'
    c = np.array(Image.open(io.BytesIO(cairosvg.svg2png(bytestring=svg.encode(), output_width=n, output_height=n))).convert("RGB"))
    return c[..., 0] > 127, c[..., 1] > 127


def hull(m):
    o = np.zeros(m.shape, "u1")
    cv2.fillPoly(o, [c for c in cv2.findContours(m.astype("u1"), cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_NONE)[0]], 1)
    return o > 0


def title(word):
    im = Image.new("L", (xilo.N, xilo.N))
    f = ImageFont.truetype("assets/Purgers.ttf", 15 * RES)
    d = ImageDraw.Draw(im)
    w = d.textlength(word, font=f)
    d.text(((xilo.N - w) / 2, (TALL - 17) * RES), word, font=f, fill=255)
    return np.array(im) > 127


def one(k):
    n = xilo.N
    dark, light, word = SCENES[k]()
    light = glory() + choir(k) + cloud(180, k + 40, 9) + light
    dark, light = masks(dark), masks(light)
    band = np.zeros((n, n), bool)
    band[(TALL - 20) * RES:] = True
    light = [m & ~band for m in light]
    dark = [dark[0] & ~band, dark[1] & ~band]
    d0, d1 = xilo.press(*dark, 50 + k, True, False)
    l0, l1 = xilo.press(*light, 70 + k, True, False)
    body = hull(l0 | light[0])
    near = cv2.dilate(body.astype("u1"), cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (int(3.4 * RES) | 1,) * 2)) > 0
    rng = np.random.default_rng(k)
    y, x = np.mgrid[0:n, 0:n].astype("f4") / n
    big, mid, fine = xilo.noise(rng, 40), xilo.noise(rng, 9), xilo.noise(rng, 1.2)
    col = lambda h: np.array([int(h[i:i + 2], 16) for i in (0, 2, 4)], "f4")
    mix = lambda a, b, t: a + (b - a) * np.clip(t, 0, 1)[..., None]
    # il fondo: oro in alto, azzurro dietro la battaglia, terra rossa in fondo; sfumato a chiazze come si stende a fresco
    v = y + 0.006 * mid + 0.010 * big
    c = np.empty((n, n, 3), "f4")
    c[:] = col("c9a152")
    # campi piatti, uno sull'altro, col bordo steso a mano
    for edge, hue in ((0.16, "bd9348"), (0.30, "a89a68"), (0.345, "73909a"), (0.40, "5b7c90"), (0.62, "6d7f88"), (0.72, "96715c"), (0.80, "9a5740"), (0.90, "7e3f30")):
        c = mix(c, col(hue), (v - edge) / 0.004)
    # e solcati dalla sgorbia, a tratti
    warp = y * TALL / 4.2 + 0.35 * mid + 0.5 * np.sin(x * 9)
    groove = (np.abs(warp % 1 - 0.5) < 0.13 + 0.03 * fine) & (xilo.noise(rng, 7) + 0.5 * xilo.noise(rng, 2) > 0.75)
    c[groove] *= 1.16
    c = c * (1 + 0.035 * big + 0.03 * mid + 0.03 * fine)[..., None]
    ink, pale, red = col("1d1719"), col("e6d9b8"), col("b23a1c")
    for m, q in ((d1, red), (d0, ink), (l1, col("c8481e")), (near, ink), (l0 & body, pale), (l1 & body, red)):
        c[m] = q * (1 + 0.05 * mid[m] + 0.05 * fine[m])[..., None]
    lit = l1 & ~cv2.dilate((l0 & body).astype("u1"), np.ones((3, 3), "u1")).astype(bool)
    c[lit & near] = red
    # la fascia col nome
    c[band] = ink
    c[(TALL - 20) * RES:(TALL - 18) * RES] = col("b98a3c")
    c[title(word)] = col("d9b25c")
    # gli anni: pigmento svanito, fumo in basso, intonaco caduto, crepe, le giornate di chi dipingeva
    grey = c.mean(-1, keepdims=True)
    c = mix(c, grey * 0.55 + col("b3a58c") * 0.45, 0.16 + 0.10 * big + 0.05 * mid)
    c *= (1 - 0.30 * np.clip((y - 0.55) / 0.45, 0, 1) * (1 + 0.3 * big))[..., None]
    lost = big * 0.55 + mid * 0.6 + fine * 0.16
    c[lost > 2.05] = col("a3957d") * (1 + 0.05 * fine[lost > 2.05])[..., None]
    rim = (lost > 1.98) & (lost <= 2.05)
    c[rim] *= 0.55
    pts = rng.uniform(0, n, (70, 2))
    near1 = cv2.Subdiv2D((-10, -10, n + 20, n + 20))
    near1.insert([tuple(map(float, p)) for p in pts])
    crack = np.zeros((n, n), "u1")
    for f in near1.getVoronoiFacetList([])[0]:
        for a, b in zip(f, np.roll(f, -1, 0)):
            if (a[0] + b[0]) % 7 < 3.4:
                cv2.line(crack, tuple(int(v) for v in np.clip(a, -9999, 9999)), tuple(int(v) for v in np.clip(b, -9999, 9999)), 1, 2)
    gx, gy = (xilo.noise(rng, 5) * 2.4 * RES for _ in range(2))
    yy, xx = np.mgrid[0:n, 0:n].astype("f4")
    crack = cv2.remap(crack * 255, xx + gx, yy + gy, cv2.INTER_LINEAR) / 255.0
    c *= (1 - 0.62 * crack)[..., None]
    a = int(LEFT * RES)
    c = np.clip(c[:, a:a + WIDE * RES], 0, 255).astype("u1")
    return Image.fromarray(c).resize((1024, 2048), Image.LANCZOS)


def below(all, n=2200):
    """Come si vede stando in mezzo alla sala col naso in su: il nord in alto."""
    y, x = np.mgrid[0:n, 0:n].astype("f4") / (n / 2) - 1
    x = -x
    out = np.zeros((n, n, 3), "u1")
    a = np.arctan2(-x, y)
    k = np.round(a / (np.pi / 4)).astype(int) % 8
    t = k * np.pi / 4
    ap = (y * np.cos(t) - x * np.sin(t)) * 1.02
    side = -(y * np.sin(t) + x * np.cos(t)) * 1.02
    # a che altezza dell'arco sta questa distanza dall'asse
    h = np.tan(0) + np.arange(0, 1.0001, 0.001)
    f = LAST * h
    px, py = 19 * (1 - Q + Q * np.cos(f)), 19 * Q * np.sin(f) + 20
    seen = px / py / (19 / 20)
    v = np.interp(-ap, -seen, h, left=-1, right=2)
    u = side / np.maximum(ap, 1e-4) / 0.41421 * (np.interp(v, h, px) / 19)
    for j, im in enumerate(all):
        im = np.array(im)
        m = (k == j) & (v >= 0) & (v <= 1)
        yy = ((1 - v[m]) * 2047).astype(int)
        xx = ((u[m] * 0.5 + 0.5).clip(0, 1) * 1023).astype(int)
        out[m] = im[yy, xx]
        rib = m & (np.abs(side) > np.abs(ap) * 0.41421 - 0.010)
        out[rib] = (168, 152, 124)
    out[(v > 1)] = (255, 244, 214)
    return Image.fromarray(out)


if __name__ == "__main__":
    which = [int(a) for a in sys.argv[2:]] or list(range(8))
    with Pool(4) as pool:
        all = pool.map(one, which)
    sheet = Image.new("RGB", (1024 * min(4, len(all)), 2048 * -(-len(all) // 4)))
    for k, i in enumerate(all):
        sheet.paste(i, (k % 4 * 1024, k // 4 * 2048))
    sheet.save(sys.argv[1] if len(sys.argv) > 1 else "assets/affresco.png")
    if len(all) == 8 and len(sys.argv) > 1:
        below(all).save(sys.argv[1].replace(".png", "-da-sotto.jpg"), quality=90)
