#!/usr/bin/env python3
"""L'affresco della cupola in assets/affresco.png: la guerra senza fine, in otto pannelli da leggere in ordine.

Uso: python3 tools/affresco.py [uscita.png] [--schizzo]
  I la mano della luce modella la prima creatura, storta     V   l'Angelo trafigge la Bestia (di fronte a chi entra)
  II la butta nel pozzo delle bozze                          VI  la Bestia muore, ma l'Angelo cade con lei
  III al buio la Bestia fa uova e risale: la città brucia    VII un altro angelo raccoglie mantello e spada
  IV sull'altare il raggio crea l'Angelo                     VIII sotto l'altare è rimasto un uovo, e si apre
Due protagonisti sempre uguali: l'Angelo col mantello rosso e la Bestia coi tre occhi rossi. Un pannello, un'azione.
Stessa bottega dei miracoli (xilo.py). Ogni pannello è largo 200 alla base e alto 423, come lo spicchio steso di `duomo.rs`.
"""
import io
import math
import sys
from multiprocessing import Pool

import cairosvg, cv2
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import gaussian_filter

import xilo

H = 423
RES = 2.4 if "--schizzo" in sys.argv else 4.84
xilo.N = int(H * RES)
xilo.U = RES * 1.6
xilo.noise.__defaults__ = (xilo.N, xilo.N)
from xilo import FORCE, GAP, INK, fill, line, dot

A = lambda *p: np.array(p, float)
unit = lambda v: v / max(1e-6, np.hypot(*v))
side = lambda v: A(-v[1], v[0])
way = lambda d: A(math.sin(math.radians(d)), -math.cos(math.radians(d)))
P = lambda p: f"{p[0]:.1f} {p[1]:.1f}"


# ---- i pezzi, in unità dove un angelo è alto 200
def limb(a, b, wa, wb, belly=0.18, edge=2.6, c=INK):
    """Un osso con la sua carne: più pieno verso l'attacco."""
    a, b = A(*a), A(*b)
    d, s = b - a, side(unit(b - a))
    k = [a + s * wa, a + d * 0.35 + s * (wa * (1 + belly)), a + d * 0.75 + s * wb * 1.1, b + s * wb]
    q = [b - s * wb, a + d * 0.75 - s * wb * 1.1, a + d * 0.35 - s * (wa * (1 + belly)), a - s * wa]
    o = f"M{P(k[0])}C{P(k[1])} {P(k[2])} {P(k[3])}Q{P(b + unit(d) * wb * 1.1)} {P(q[0])}C{P(q[1])} {P(q[2])} {P(q[3])}Q{P(a - unit(d) * wa * 0.9)} {P(k[0])}Z"
    return fill(o, c, edge)


def smooth(pts, n=12):
    """Curva morbida per i punti dati."""
    p = [A(*q) for q in pts]
    p = [2 * p[0] - p[1]] + p + [2 * p[-1] - p[-2]]
    out = []
    for i in range(1, len(p) - 2):
        for k in range(n):
            t = k / n
            out.append(0.5 * (2 * p[i] + (p[i + 1] - p[i - 1]) * t + (2 * p[i - 1] - 5 * p[i] + 4 * p[i + 1] - p[i + 2]) * t * t + (3 * p[i] - p[i - 1] - 3 * p[i + 1] + p[i + 2]) * t ** 3))
    return np.array(out + [p[-2]])


def tube(pts, widths, c=INK, edge=2.6, n=12):
    """Un corpo lungo: la mezzeria, e quanto è largo in ogni suo punto."""
    p = smooth(pts, n)
    w = np.interp(np.linspace(0, 1, len(p)), np.linspace(0, 1, len(widths)), widths)
    t = np.gradient(p, axis=0)
    s = np.stack([-t[:, 1], t[:, 0]], 1) / np.maximum(1e-6, np.hypot(*t.T))[:, None]
    a, b = p + s * w[:, None], p - s * w[:, None]
    return fill("M" + "L".join(map(P, [*a, *b[::-1]])) + "Z", c, edge), p, s, w


def wedge(p, tip, w, c=INK, edge=1.8):
    """Uno spuntone appena curvo."""
    p, tip = A(*p), A(*tip)
    d, s = tip - p, side(unit(tip - p))
    m = p + d * 0.55 + s * np.hypot(*d) * 0.10
    return fill(f"M{P(p + s * w)}Q{P(m + s * w * 0.5)} {P(tip)}Q{P(m - s * w * 0.6)} {P(p - s * w)}Z", c, edge)


def plume(p, d, long, w, bend=0.12, edge=2.2):
    """Una penna col calamo inciso."""
    p, v = A(*p), way(d)
    s = side(v)
    q = lambda t, x: p + v * long * t + s * (x * w + bend * long * t * t)
    o = f"M{P(q(0, 0.25))}C{P(q(0.3, 0.75))} {P(q(0.8, 0.70))} {P(q(1, 0.02))}C{P(q(0.86, -0.62))} {P(q(0.35, -0.66))} {P(q(0, -0.25))}Z"
    return fill(o, INK, edge) + line(f"M{P(q(0.12, 0))}Q{P(q(0.5, 0))} {P(q(0.86, 0))}", 1.5, GAP)


def wing(root, wrist, tip, droop, long=92, w=15, n=(9, 7)):
    """Ala aperta: l'osso va dall'attacco al polso e alla punta; le penne ruotano da `tip` (punta) a `droop` (corpo)."""
    root, wrist = A(*root), A(*wrist)
    o, ang = "", lambda u: tip + (droop - tip) * u
    # remiganti, dalla punta al corpo; poi le secondarie, poi le piccole sull'osso
    total = sum(n)
    for k in range(total - 1, -1, -1):
        u = k / (total - 1)
        at = wrist + (root - wrist) * max(0.0, (k - 3) / (total - 4))
        o += plume(at, ang(u), long * (1.18 - 0.55 * u ** 1.2), w * (1 - 0.15 * u), 0.10 if tip > droop else -0.10)
    for row, (f, m) in enumerate(((0.55, 9), (0.30, 8))):
        for k in range(m - 1, -1, -1):
            u = k / (m - 1)
            at = wrist + (root - wrist) * max(0.0, u * 1.1 - 0.1)
            o += plume(at, ang(0.08 + u * 0.9), long * f * (1.1 - 0.35 * u), w * (0.9 - 0.12 * row), 0.05)
    return o + limb(root, wrist, 9, 6.5, 0.1) + dot(*wrist, 8, INK, 2)


def helm(p, tilt=0.0, s=1.0):
    """La testa: niente volto, un elmo con la croce."""
    o = fill("M-15 -6Q-15 -24 0 -25Q15 -24 15 -6L12 12Q6 21 0 22Q-6 21 -12 12Z", INK, 2.6)
    o += line("M-9 -3H9", 4.4, GAP, cap="butt") + line("M0 -3V15", 3.6, GAP, cap="butt") + line("M0 -25V-12", 2, GAP)
    return f'<g transform="translate({P(p)}) rotate({tilt}) scale({s})">{o}</g>'


def nimbus(p, r=25, n=16):
    """Il disco della luce, coi raggi a punta."""
    o = ""
    for k in range(n):
        a = way(k * 360 / n)
        o += fill(f"M{P(A(*p) + a * (r - 2) + side(a) * 4)}L{P(A(*p) + a * (r + (17 if k % 2 else 10)))}L{P(A(*p) + a * (r - 2) - side(a) * 4)}Z", INK, 1.4)
    return o + dot(*p, r, INK, 2) + f'<circle cx="{p[0]}" cy="{p[1]}" r="{r - 5}" fill="none" stroke="{GAP}" stroke-width="2"/>'


def blade(hilt, tip, w=7):
    hilt, tip = A(*hilt), A(*tip)
    v, n = unit(tip - hilt), np.hypot(*(tip - hilt))
    s = side(v)
    o = fill(f"M{P(hilt + v * 12 + s * w)}L{P(tip - v * w * 2 + s * w * 0.8)}L{P(tip)}L{P(tip - v * w * 2 - s * w * 0.8)}L{P(hilt + v * 12 - s * w)}Z", INK, 2.4)
    o += line(f"M{P(hilt + v * 20)}L{P(hilt + v * n * 0.8)}", 2, GAP)
    o += fill(f"M{P(hilt + v * 7 + s * 20)}L{P(hilt + v * 14 + s * 19)}Q{P(hilt + v * 10)} {P(hilt + v * 14 - s * 19)}L{P(hilt + v * 7 - s * 20)}Q{P(hilt + v * 3)} {P(hilt + v * 7 + s * 20)}Z", INK, 2)
    return o + line(f"M{P(hilt + v * 6)}L{P(hilt - v * 15)}", 6.5, INK, 2) + dot(*(hilt - v * 18), 6, INK, 2)


def lance(a, b, hot=True):
    a, b = A(*a), A(*b)
    v, s = unit(b - a), side(unit(b - a))
    o = line(f"M{P(a)}L{P(b - v * 30)}", 7, INK, 2.4) + line(f"M{P(b - v * 46 + s * 11)}L{P(b - v * 46 - s * 11)}", 5, INK, 2)
    return o + fill(f"M{P(b)}L{P(b - v * 26 + s * 11)}L{P(b - v * 40)}L{P(b - v * 26 - s * 11)}Z", FORCE if hot else INK, 2)


def shield(p, tilt=0, s=1.0):
    o = fill("M-26 -34Q0 -42 26 -34V2Q23 28 0 44Q-23 28 -26 2Z", INK, 3) + line("M0 -30V32M-18 -8H18", 6.5, GAP, cap="butt")
    return f'<g transform="translate({P(p)}) rotate({tilt}) scale({s})">{o}</g>'


def cloth(pts, widths, folds=3):
    """Un panno nel vento."""
    o, p, s, w = tube(pts, widths)
    for k in range(folds):
        x = (k + 1) / (folds + 1) * 2 - 1
        q = p + s * (w * x)[:, None]
        o += line("M" + "L".join(map(P, q[len(q) // 7: -2])), 1.9, GAP)
    return o


def trunk(neck, pelvis, w=(23, 16, 20)):
    """Busto in corazza: petto, vita, fianchi, con le piastre incise."""
    neck, pelvis = A(*neck), A(*pelvis)
    d = pelvis - neck
    s = side(unit(d))
    q = lambda t, x: neck + d * t + s * x
    o = fill(f"M{P(q(-0.02, 9))}C{P(q(0.02, w[0] + 4))} {P(q(0.30, w[0] + 3))} {P(q(0.66, w[1]))}L{P(q(1, w[2]))}Q{P(q(1.14, 0))} {P(q(1, -w[2]))}L{P(q(0.66, -w[1]))}C{P(q(0.30, -w[0] - 3))} {P(q(0.02, -w[0] - 4))} {P(q(-0.02, -9))}Z", INK, 2.8)
    o += line(f"M{P(q(0.08, 0))}L{P(q(0.60, 0))}", 2.6, GAP) + line(f"M{P(q(0.44, w[0] - 2))}Q{P(q(0.60, 0))} {P(q(0.44, 2 - w[0]))}", 2.4, GAP)
    return o + line(f"M{P(q(0.70, w[1]))}Q{P(q(0.78, 0))} {P(q(0.70, -w[1]))}M{P(q(0.84, w[1] + 1))}Q{P(q(0.92, 0))} {P(q(0.84, -w[1] - 1))}", 2, GAP)


def skirt(pelvis, knees, flare=26, drift=(0, 0)):
    """Le falde di lamiera e panno sopra le cosce."""
    pelvis, k = A(*pelvis), (A(*knees[0]) + A(*knees[1])) / 2 + A(*drift)
    d, s = k - pelvis, side(unit(k - pelvis))
    o = ""
    for x in (-1, 1, -0.5, 0.5, 0):
        a, b = pelvis + s * x * 15, pelvis + d * (0.95 - 0.10 * abs(x)) + s * x * flare
        o += fill(f"M{P(a + s * 8)}L{P(b + s * 10)}L{P(b + unit(d) * 9)}L{P(b - s * 10)}L{P(a - s * 8)}Z", INK, 2)
    return o


def arm(sh, el, ha):
    d = unit(A(*ha) - A(*el))
    e, s = A(*el), side(unit(A(*ha) - A(*el)))
    cuff = line(f"M{P(e + d * 13 + s * 7)}Q{P(e + d * 17)} {P(e + d * 13 - s * 7)}M{P(A(*ha) - d * 11 + s * 6)}Q{P(A(*ha) - d * 8)} {P(A(*ha) - d * 11 - s * 6)}", 2, GAP)
    hand = limb(ha, A(*ha) + d * 9, 6.5, 5, 0.3)
    return limb(sh, el, 11, 8.5, 0.3) + limb(el, ha, 9.5, 5.5, 0.35) + hand + cuff + wedge(e - s * 3, e - d * 15, 6)


def leg(hip, kn, ft, toe):
    k, d, u = A(*kn), unit(A(*ft) - A(*kn)), unit(A(*kn) - A(*hip))
    o = limb(hip, kn, 16, 10, 0.3) + limb(kn, ft, 11.5, 6, 0.4)
    o += fill(f"M{P(k + u * 15)}L{P(k + side(u) * 11)}L{P(k - u * 12)}L{P(k - side(u) * 11)}Z", INK, 2)
    o += line(f"M{P(k + d * 20)}L{P(k + d * np.hypot(*(A(*ft) - k)) * 0.85)}", 2, GAP)
    return o + limb(A(*ft), toe, 7.5, 4.5, 0.1)


def pad(p, r=14):
    """Spallaccio a tre lame, la punta in fuori."""
    x, y = p
    k = -1 if x < 0 else 1
    o = ""
    for n in (2, 1, 0):
        a, h = r * (0.95 + 0.16 * n), y + n * r * 0.55
        o += fill(f"M{x - k * a * 0.9:.1f} {h - r * 0.2:.1f}Q{x:.1f} {h - r * 1.15:.1f} {x + k * a * 1.25:.1f} {h + r * 0.45:.1f}Q{x + k * a * 0.3:.1f} {h + r * 0.25:.1f} {x - k * a * 0.8:.1f} {h + r * 0.55:.1f}Z", INK, 2.2)
    return o



# ---- la mano della luce
def hand(pose):
    """Una mano enorme che scende: il polso in alto, le dita in giù. Indica, oppure si apre e lascia cadere."""
    cuff = cloth(((6, -150), (0, -110), (-2, -78)), (44, 40, 34), 5)
    palm = fill("M-27 -84Q-36 -46 -34 -14Q-30 12 -8 14Q22 16 30 -6Q36 -44 25 -84Z", INK, 3)
    palm += line("M-14 -60Q-20 -34 -16 -12M4 -62Q2 -34 4 -12M20 -58Q22 -36 20 -14", 2.2, GAP)
    if pose == "indica":
        tips = [((-24, 0), (-32, 42), (-25, 84)), ((-6, 6), (2, 40), (-10, 58)), ((11, 4), (20, 32), (8, 50)), ((25, -6), (34, 18), (24, 36))]
        thumb = ((-30, -42), (-56, -14), (-50, 20))
    else:
        tips = [((-26, 2), (-46, 34), (-58, 70)), ((-9, 8), (-16, 48), (-20, 88)), ((10, 8), (17, 46), (24, 82)), ((26, -2), (42, 30), (58, 58))]
        thumb = ((-30, -46), (-64, -34), (-88, -8))
    o = ""
    for a, b, c in tips[::-1] + [thumb]:
        o += limb(b, c, 9.5, 6.5, 0.2) + limb(a, b, 11.5, 9.5, 0.15)
        d = unit(A(*c) - A(*b))
        o += line(f"M{P(A(*c) - d * 3 + side(d) * 4)}Q{P(A(*c) + d * 4)} {P(A(*c) - d * 3 - side(d) * 4)}", 1.8, GAP)
        o += line(f"M{P(A(*b) + side(d) * 7)}Q{P(A(*b) + d * 5)} {P(A(*b) - side(d) * 7)}", 1.8, GAP)
    return o + palm + cuff


# ---- le bozze scartate
def maw(gape=34, s=1.0, eyes=3):
    """Testa di profilo che guarda a sinistra, la gola in (0, 0): mascelle aperte di `gape` gradi, denti fitti, occhi a caso."""
    def jaw(up):
        k = -1 if up else 1
        top = [(20, k * 30), (-20, k * 44), (-70, k * 36), (-118, k * 22), (-150, k * 4)]
        low = [(-146, k * -4), (-100, k * 2), (-50, k * 3), (4, k * 4)]
        p, q = smooth(top, 8), smooth(low, 8)
        o = "".join(wedge(q[i] , q[i] + A(-3, -k * (17 + 11 * ((i * 7) % 3))), 4.6, INK, 1.4) for i in range(1, len(q) - 2, 3))
        o += fill("M" + "L".join(map(P, [*p, *q])) + "Z", INK, 3)
        return o
    up = jaw(True) + "".join(wedge((x, y), (x + a, y - b), 7) for x, y, a, b in ((-60, -36, 22, 26), (-28, -42, 30, 40), (4, -38, 44, 46)))
    for x, y, r in ((-52, -22, 11), (-26, -26, 9), (-78, -18, 8))[:eyes]:
        up += dot(x, y, r, GAP) + dot(x - r * 0.15, y, r * 0.68, FORCE)
    up += line("M-92 -20L-128 -10M-96 -12L-120 -6", 2, GAP) + line("M-62 -34Q-50 -38 -38 -36", 2.4, GAP)
    lo = jaw(False) + line("M-20 24Q-60 30 -100 16M-8 16Q-40 20 -70 14", 2, GAP)
    o = f'<g transform="rotate({-gape * 0.55})">{lo}</g><g transform="rotate({gape * 0.45})">{up}</g>' + dot(6, 0, 34, INK)
    return f'<g transform="scale({s})">{o}</g>'


def paw(p, d, s=1.0):
    o = "".join(wedge(A(0, 0), way(a) * 30, 5.5, INK, 1.6) for a in (-42, -14, 14, 42)) + dot(0, 0, 10, INK, 1.6)
    return f'<g transform="translate({P(p)}) rotate({d}) scale({s})">{o}</g>'


def climber(gape=30):
    """Una bestia che si arrampica in su, verso chi scende: tutta muscolo, costole e dorso a lame."""
    o = tube(((20, 74), (66, 92), (84, 142), (50, 170), (22, 150)), (14, 10, 7, 5, 1))[0]
    o += limb((34, 62), (78, 52), 17, 9) + limb((78, 52), (88, 106), 9, 6) + paw((88, 110), 165) + limb((16, -40), (64, -66), 15, 9) + limb((64, -66), (46, -124), 9, 6) + paw((45, -128), -14)
    b, p, s, w = tube(((24, 84), (34, 40), (14, -6), (4, -52), (-18, -84)), (14, 30, 26, 31, 18))
    n = len(p)
    o += "".join(wedge(p[i] - s[i] * w[i] * 0.8, p[i] - s[i] * (w[i] + 30 + 8 * (i % 2)) + A(8, 16), 8) for i in range(4, n - 4, 5)) + b
    for i in range(10, n - 8, 4):
        o += line(f"M{P(p[i] + s[i] * w[i] * 0.85)}Q{P(p[i] + A(0, 6))} {P(p[i] - s[i] * w[i] * 0.25)}", 2.6, GAP)
    o += limb((18, 64), (-32, 66), 18, 10) + limb((-32, 66), (-46, 116), 10, 7) + paw((-48, 120), 190) + limb((-6, -44), (-62, -28), 16, 10) + limb((-62, -28), (-88, -78), 10, 7) + paw((-90, -82), -24)
    return o + f'<g transform="translate(-16 -88) rotate(52)">{maw(gape, 0.62)}</g>'


def grabber():
    """Una bestia che si allunga e afferra: collo lungo, due braccia."""
    b, p, s, w = tube(((70, 120), (40, 60), (20, 0), (-10, -50)), (40, 34, 22, 15))
    o = "".join(wedge(p[i] - s[i] * w[i] * 0.8, p[i] - s[i] * (w[i] + 30) + A(10, 12), 8) for i in range(3, len(p) - 4, 5)) + b
    o += "".join(line(f"M{P(p[i] + s[i] * w[i] * 0.8)}Q{P(p[i] + A(0, 5))} {P(p[i] - s[i] * w[i] * 0.2)}", 2.6, GAP) for i in range(4, len(p) - 6, 4))
    o += limb((34, 50), (-24, 30), 17, 10) + limb((-24, 30), (-64, -18), 10, 7) + paw((-66, -22), -40, 1.1)
    return o + f'<g transform="translate(-8 -54) rotate(38)">{maw(48, 0.66)}</g>'


def egg(p, s=1.0, d=0, open=False):
    o = fill("M0 -40Q30 -24 28 10Q24 38 0 38Q-24 38 -28 10Q-30 -24 0 -40Z", INK, 2.6) + fill("M-16 4Q0 -22 16 4Q0 24 -16 4Z", GAP) + dot(0, 3, 8, FORCE)
    if open:
        o += fill("M-30 -6L-14 -16L-4 -4L8 -18L30 -4L24 -46H-24Z", GAP) + f'<g transform="translate(4 -8) rotate(60)">{maw(40, 0.36)}</g>'
    return f'<g transform="translate({P(p)}) rotate({d}) scale({s})">{o}</g>'



def serpent(pts, widths, flip=1):
    """Il corpo della Bestia: placche sul ventre, lame sul dorso."""
    b, p, s, w = tube(pts, widths, n=10)
    o = "".join(wedge(p[i] + s[i] * w[i] * 0.8 * flip, p[i] + s[i] * (w[i] * 1.7 + 9) * flip - (p[min(i + 4, len(p) - 1)] - p[i]) * 0.8, w[i] * 0.30 + 2) for i in range(5, len(p) - 5, 5)) + b
    for i in range(4, len(p) - 3, 3):
        k = (p[i + 2] - p[i]) * 1.1
        o += line(f"M{P(p[i] + s[i] * w[i] * 0.95)}Q{P(p[i] + k)} {P(p[i] - s[i] * w[i] * 0.95)}", 2.4, GAP)
    return o


# ---- figure: liste di (materia, disegno), dal fondo in avanti
def put(layers, x, y, s=1.0, turn=0.0, mirror=False):
    m = "scale(-1 1)" if mirror else ""
    return [(k, f'<g transform="translate({x} {y}) rotate({turn}) scale({s}) {m}">{o}</g>') for k, o in layers]


def champion():
    w = wing((-14, -62), (-62, -128), -34, -172, 112, 18) + wing((14, -62), (66, -122), 38, 174, 112, 18)
    red = cloth(((0, -58), (30, 0), (56, 50), (108, 70), (132, 116)), (22, 30, 34, 28, 8), 5)
    body = leg((12, 8), (52, 44), (40, 98), (56, 112)) + leg((-12, 8), (-38, 62), (-70, 98), (-88, 92))
    body += skirt((0, 2), ((40, 40), (-32, 52)), 34, (4, 6)) + trunk((0, -72), (0, 4), (27, 18, 22))
    fore = lance((56, -160), (-52, 160)) + arm((-27, -62), (-50, -20), (-8, 34)) + arm((27, -62), (62, -74), (32, -88)) + pad((-28, -62), 17) + pad((28, -62), 17)
    return [("angeli", w), ("manto", red), ("oro", nimbus((-6, -98), 31)), ("angeli", body), ("manto", collar(0, -74)), ("angeli", fore + helm((-6, -98), -14, 1.15))]


def collar(x, y, s=1.0):
    return f'<g transform="translate({x} {y}) scale({s})">' + fill("M-26 2Q0 -14 26 2Q30 14 18 18Q0 30 -18 18Q-30 14 -26 2Z", INK, 2.4) + line("M-18 6Q0 20 18 6", 2, GAP) + "</g>"


def newborn():
    """Nasce nel raggio: braccia larghe, in piedi sull'aria."""
    w = wing((-12, -56), (-58, -118), -12, -168, 104, 17) + wing((12, -56), (58, -118), 12, 168, 104, 17)
    red = cloth(((0, -60), (6, 0), (-4, 60), (8, 122)), (24, 32, 42, 50), 6)
    body = leg((9, 8), (14, 62), (10, 112), (14, 128)) + leg((-9, 8), (-16, 60), (-9, 108), (-12, 124)) + skirt((0, 2), ((14, 52), (-14, 52)), 26) + trunk((0, -70), (0, 8))
    fore = arm((-25, -60), (-50, -28), (-82, -48)) + arm((25, -60), (50, -28), (82, -48)) + pad((-26, -60)) + pad((26, -60)) + helm((0, -96), 0, 1.1)
    return [("angeli", w), ("manto", red), ("oro", nimbus((0, -96), 32, 20)), ("angeli", body), ("manto", collar(0, -70)), ("angeli", fore)]


def fallen():
    """Morto, riverso sulla schiena della Bestia: la testa ciondola, un braccio penzola, un'ala resta ritta e spezzata."""
    up = wing((-26, -6), (-44, -86), -24, 62, 104, 17, (8, 6))
    red = cloth(((-30, 10), (-26, 44), (-44, 84), (-34, 126), (-54, 158)), (20, 26, 24, 19, 7), 4)
    body = leg((16, -2), (64, -22), (86, 36), (102, 44)) + leg((14, 8), (58, 8), (70, 66), (84, 78))
    body += skirt((8, 2), ((58, -14), (52, 16)), 24) + trunk((-50, 8), (10, 2), (24, 17, 21))
    fore = arm((-46, 24), (-62, 62), (-52, 104)) + arm((-40, -12), (-14, -30), (4, -8)) + pad((-46, 24), 15) + helm((-84, 26), -118, 1.05)
    return [("angeli", up), ("manto", red), ("angeli", body), ("manto", collar(-52, 2, 0.9)), ("angeli", fore)]


def vigil():
    """L'erede in ginocchio, di fronte: le mani sulla spada del caduto piantata a terra, il mantello attorno come una tenda."""
    w = wing((-12, -56), (-56, -112), -20, -166, 100, 17) + wing((12, -56), (56, -112), 20, 166, 100, 17)
    red = fill("M-30 -62Q-62 -10 -74 46Q-84 80 -98 100Q-50 112 0 104Q50 112 98 100Q84 80 74 46Q62 -10 30 -62Q0 -40 -30 -62Z", INK, 3)
    red += "".join(line(f"M{x * 24} -50Q{x * 44} 20 {x * b} 98", 2.2, GAP) for x in (-1, 1) for b in (84, 66, 46))
    body = limb((-12, 12), (-44, 40), 16, 12) + limb((-44, 40), (-40, 96), 12, 8) + limb((-40, 96), (-54, 101), 8, 5)
    body += limb((12, 12), (36, 74), 16, 13) + limb((36, 74), (40, 98), 12, 9) + dot(-44, 40, 12, INK, 2) + dot(36, 78, 12, INK, 2)
    body += skirt((0, 4), ((-30, 42), (26, 58)), 30) + trunk((0, -62), (0, 8))
    sword = blade((0, -14), (0, 108), 9)
    fore = arm((-26, -52), (-40, -12), (-7, -28)) + arm((26, -52), (40, -12), (7, -24)) + pad((-27, -52), 16) + pad((27, -52), 16)
    return [("angeli", w), ("manto", red), ("angeli", body + sword), ("manto", collar(0, -62)), ("angeli", fore + helm((0, -82), 0, 1.1))]


# ---- le cose
def altar(y, w=62):
    o = ""
    for k in range(3):
        a = w - k * 13
        o += fill(f"M{-a} {y - k * 11}H{a}V{y - k * 11 + 11}H{-a}Z", INK, 2.4) + line(f"M{-a + 5} {y - k * 11 + 7}H{a - 5}", 1.8, GAP)
    return o


def tower(x, y, w, h, burnt=0):
    top = f"L{x + w} {y - h}L{x + w * 0.66:.1f} {y - h + 12}L{x + w * 0.4:.1f} {y - h - 4}L{x} {y - h + 16}" if burnt else f"V{y - h}L{x + w / 2} {y - h - w * 0.8:.1f}L{x} {y - h}"
    o = fill(f"M{x} {y}H{x + w}{top}Z", INK, 2)
    for j in range(int(h // 20)):
        o += fill(f"M{x + w * 0.38:.1f} {y - 10 - j * 20}h{w * 0.26:.1f}v-9h{-w * 0.26:.1f}Z", GAP)
    return o


def duomo(x, y, s):
    """La nostra cattedrale da fuori: la cupola di cotto coi costoloni bianchi, il tamburo cogli occhi, la lanterna."""
    at = lambda o: f'<g transform="translate({x} {y}) scale({s})">{o}</g>'
    wall = fill("M-86 0V-34L-52 -46V0ZM86 0V-34L52 -46V0Z", INK, 2.4) + fill("M-52 0V-52H52V0Z", INK, 2.6)
    wall += "".join(dot(a, -36, 8, INK, 1.4) + dot(a, -36, 6, GAP) for a in (-32, 0, 32)) + line("M-52 -20H52M-52 -24H52", 1.6, GAP)
    wall += fill("M-10 0V-10Q0 -22 10 -10V0Z", GAP) + "".join(fill(f"M{a - 5} 0V-12Q{a} -19 {a + 5} -12V0Z", GAP) for a in (-68, 68))
    roof = fill("M-50 -52Q-50 -104 -10 -122H10Q50 -104 50 -52Z", INK, 2.6)
    ribs = "".join(line(f"M{a} -52Q{a} -104 {a * 0.2:.0f} -122", 5, INK, 1.6) for a in (-49, -19, 19, 49))
    ribs += fill("M-56 -58H56V-50H-56Z", INK, 2) + fill("M-9 -121V-138L0 -154L9 -138V-121Z", INK, 2) + line("M0 -154V-168M-5 -162H5", 2.6, INK, 1)
    return [("pietra", at(wall)), ("argilla", at(roof)), ("avorio", at(ribs))]


def flame(x, y, s, lean=0):
    o = f"M{x - 12 * s:.1f} {y}C{x - 22 * s:.1f} {y - 22 * s:.1f} {x - 4 * s + lean:.1f} {y - 30 * s:.1f} {x - 5 * s + lean:.1f} {y - 58 * s:.1f}C{x + 12 * s + lean:.1f} {y - 38 * s:.1f} {x + 20 * s:.1f} {y - 20 * s:.1f} {x + 11 * s:.1f} {y}Z"
    return f'<path d="{o}" fill="#e2702a"/><path d="M{x - 6 * s:.1f} {y}Q{x - 8 * s:.1f} {y - 16 * s:.1f} {x + lean * 0.5:.1f} {y - 34 * s:.1f}Q{x + 9 * s:.1f} {y - 14 * s:.1f} {x + 6 * s:.1f} {y}Z" fill="#f6c65a"/>'


def rays(x, y, n, r, c, a0=0, a1=360, k=0.5):
    o = ""
    for j in range(n):
        a = a0 + (a1 - a0) * (j + 0.5) / n
        d = (a1 - a0) / n * k / 2
        o += f'<path d="M{x} {y}L{P(A(x, y) + way(a - d) * r)}L{P(A(x, y) + way(a + d) * r)}Z" fill="{c}"/>'
    return o


def box(y0, y1, c):
    return f'<path d="M-220 {y0}H220V{y1}H-220Z" fill="{c}"/>'


def wavy(y, c, amp=7, seed=0, k=0.06):
    p = "L".join(f"{x} {y + amp * math.sin(x * k + seed) + amp * 0.5 * math.sin(x * k * 2.7 + seed * 2):.1f}" for x in range(-220, 221, 5))
    return f'<path d="M{p}L220 430H-220Z" fill="{c}"/>'


# ---- gli otto pannelli: il fondo a tinte piatte, poi le figure
def mistake():
    sky = box(0, 430, "#1d2b47") + "".join(f'<circle cx="{x}" cy="{y}" r="{r}" fill="#d9c48a"/>' for x, y, r in ((-70, 196, 1.6), (62, 176, 2), (-52, 158, 1.3), (80, 240, 1.5), (-84, 262, 2), (48, 128, 1.3), (-36, 112, 1.5), (72, 300, 1.6), (-78, 318, 1.4)))
    sky += rays(0, -30, 9, 470, "#3a4a63", 140, 220) + f'<path d="M-30 0H30L66 372H-78Z" fill="#8f7c4c"/><path d="M-18 0H18L38 372H-50Z" fill="#cda95a"/>'
    sky += wavy(352, "#5b3a26", 4, 1) + wavy(372, "#40281c", 3, 3)
    beast = put([("argilla", climber(22))], 4, 306, 0.68, 8)
    lumps = "".join(dot(x, y, r, INK, 2.4) for x, y, r in ((-74, 372, 13), (-52, 378, 9), (74, 374, 15), (54, 380, 8)))
    return sky, beast + [("argilla", lumps)] + put([("oro", hand("indica"))], 10, 128, 0.84, 6)


def cast():
    sky = box(0, 430, "#5f5a6d") + rays(0, -20, 11, 300, "#a59a86", 130, 230)
    sky += '<path d="M-220 150L-60 168L-34 430H-220ZM220 150L60 168L40 430H220Z" fill="#332c38"/><path d="M-60 168L60 168L40 430H-34Z" fill="#1b1620"/>'
    sky += "".join(f'<path d="M-220 {y}L-{58 - k * 4} {y + 8}M220 {y}L{58 - k * 3} {y + 8}" stroke="#4d4453" stroke-width="3"/>' for k, y in enumerate((186, 226, 268, 312)))
    heap = put([("bestie", climber(20))], -62, 378, 0.46, -64) + put([("bestie", grabber())], 66, 372, 0.50, 38, True) + put([("bestie", climber(44))], 6, 388, 0.50, 20) + put([("bestie", grabber())], -20, 372, 0.52, 8)
    return sky, heap + put([("argilla", climber(46))], 0, 254, 0.70, 164) + put([("oro", hand("apre"))], 0, 88, 0.74, 0)


def brood():
    sky = box(0, 430, "#7e2d1e") + "".join(f'<ellipse cx="{x}" cy="{y}" rx="{r}" ry="{r * 0.55}" fill="#3d1c1c"/>' for x, y, r in ((-30, 30, 40), (26, 52, 44), (-34, 80, 42), (40, 100, 38)))
    sky += '<circle cx="4" cy="118" r="20" fill="#e9b04e"/>' + "".join(flame(x, y, s, l) for x, y, s, l in ((-56, 176, 1.1, 5), (-22, 164, 1.5, 8), (18, 170, 1.2, 4), (52, 176, 1.4, 7), (76, 186, 0.9, 3)))
    sky += wavy(190, "#2a1716", 3, 2) + wavy(198, "#140d10", 3, 2)
    sky += '<ellipse cx="0" cy="306" rx="108" ry="98" fill="#6b2f20"/><ellipse cx="0" cy="304" rx="88" ry="78" fill="#a84e28"/><ellipse cx="-14" cy="280" rx="58" ry="44" fill="#d07c38"/>'
    city = "".join(tower(*t) for t in ((-72, 190, 20, 40, 1), (-46, 190, 16, 62, 0), (-24, 190, 22, 44, 1), (4, 190, 15, 74, 0), (24, 190, 24, 36, 1), (54, 190, 18, 54, 0)))
    out = [("bestie", serpent(((84, 366), (40, 384), (-30, 384), (-74, 352), (-62, 312), (-10, 318), (40, 332), (76, 300), (62, 264), (34, 258)), (5, 12, 18, 21, 22, 23, 23, 22, 20, 18), -1) + f'<g transform="translate(34 260) rotate(-8) scale(0.66)">{maw(40, 1.0)}</g>')]
    eggs = "".join(egg((x, y), s, d, o) for x, y, s, d, o in ((-64, 364, 0.62, -12, True), (-32, 374, 0.56, 8, False), (36, 372, 0.60, -8, False), (66, 366, 0.70, 14, True), (4, 378, 0.64, 0, False)))
    small = put([("bestie", climber())], -62, 196, 0.26, 20) + put([("bestie", climber(44))], 72, 188, 0.28, -20, True)
    return sky, [("pietra", city)] + small + out + [("uova", eggs)]


def answer():
    sky = box(0, 430, "#16233f") + '<path d="M-92 430V236Q-92 130 0 112Q92 130 92 236V430Z" fill="#2c3f5e"/><path d="M-76 430V240Q-76 146 0 130Q76 146 76 240V430Z" fill="#203150"/>'
    sky += '<path d="M-20 0H20L70 372H-70Z" fill="#a98436"/><path d="M-13 0H13L46 372H-46Z" fill="#e0b552"/><path d="M-7 0H7L22 372H-22Z" fill="#f8e3a4"/>' + wavy(376, "#101a2e", 1, 0)
    cols = "".join(fill(f"M{x - 8} 376V236H{x + 8}V376ZM{x - 12} 236V226H{x + 12}V236Z", INK, 2.4) + line(f"M{x - 2} 370V242M{x + 4} 370V242", 1.6, GAP) for x in (-84, 84))
    return sky, [("pietra", cols + altar(366, 66))] + put(newborn(), 0, 246, 0.76)


def war():
    sky = box(0, 430, "#c9853a") + rays(0, 120, 14, 420, "#e5b35a") + '<circle cx="0" cy="112" r="46" fill="#f3d68c"/>'
    sky += wavy(286, "#8f3520", 9, 1) + wavy(326, "#5a1c18", 8, 4) + wavy(366, "#30100f", 5, 2)
    coil = serpent(((-92, 386), (-50, 392), (10, 392), (66, 384), (86, 346), (50, 332), (4, 346)), (14, 20, 26, 30, 31, 30, 27), -1)
    head = f'<g transform="translate(-12 352) rotate(96) scale(0.82)">{maw(62, 1.0)}</g>'
    return sky, [("bestie", coil + head)] + put(champion(), 20, 196, 0.70, 4)


def pierced():
    """L'istante della morte: sollevato da terra, inarcato sul pungiglione che gli esce dal petto."""
    w = wing((-12, -52), (-52, -30), -128, -184, 84, 15) + wing((12, -56), (52, -112), 20, 150, 92, 16)
    red = cloth(((6, -58), (10, 0), (22, 56), (6, 110), (16, 156)), (22, 28, 27, 20, 6), 5)
    body = leg((10, 8), (30, 56), (10, 104), (16, 122)) + leg((-10, 8), (-12, 66), (-34, 108), (-36, 126)) + skirt((0, 2), ((26, 46), (-12, 54)), 27) + trunk((4, -68), (0, 8), (26, 17, 21))
    fore = arm((-24, -58), (-50, -22), (-58, 26)) + arm((28, -58), (56, -86), (42, -130)) + pad((-25, -60)) + pad((30, -60)) + helm((20, -94), 38, 1.1)
    return [("angeli", w), ("manto", red)], [("angeli", body), ("manto", collar(5, -68)), ("angeli", fore)]


def price():
    sky = box(0, 430, "#4e5f6e") + rays(0, 84, 16, 320, "#5d6f7c") + '<circle cx="0" cy="84" r="34" fill="#cfc7a6"/><circle cx="0" cy="84" r="26" fill="#27303a"/>'
    sky += wavy(318, "#3f4d58", 7, 3) + wavy(352, "#2c363f", 5, 1)
    # un corpo solo, da seguire con l'occhio: dalla testa trafitta, su per la coda, dentro la schiena e fuori dal petto
    tail = serpent(((-4, 384), (34, 378), (68, 366), (80, 326), (76, 278), (62, 236), (36, 214), (0, 208)), (27, 27, 25, 21, 17, 14, 11, 9), -1)
    head = f'<g transform="translate(8 362) rotate(-4) scale(0.64)">{maw(26, 1.0)}</g>'
    spear = line("M-74 252L-46 326", 6.5, INK, 2.4) + line("M-60 312L-38 304", 5, INK, 2)
    gash = fill("M-60 326Q-46 316 -34 322L-36 334L-40 356L-45 338L-50 362L-54 336Z", INK, 1.6)
    # il pungiglione: esce a sinistra, uncinato, più largo della ferita
    sting = fill("M4 199L-22 197Q-22 190 -27 182Q-44 192 -63 193Q-44 202 -29 219Q-24 212 -22 208L4 215Z", INK, 2.4) + line("M-8 206L-28 202L-50 195", 2.2, GAP)
    lips = fill("M2 190L-5 196L-1 201L-7 206L-2 211L-6 219L2 222L7 216L10 207L8 196Z", INK, 1.6)
    wound = fill("M4 189L12 194L18 207L12 218L8 224L6 252L2 228L-2 240L-5 226L-10 276L-13 222L-15 210L-12 198L-4 192Z", INK, 1.8)
    drops = "".join(fill(f"M{x} {y - 9}Q{x + 7} {y + 3} {x} {y + 6}Q{x - 7} {y + 3} {x} {y - 9}Z", INK, 1.4) for x, y in ((-50, 214), (-62, 234), (-34, 232)))
    back, front = pierced()
    # l'aureola spaccata: due metà che cadono
    half = lambda k: fill("M0 -27A27 27 0 0 {0} 0 27L{1} 14L{2} 3L{1} -8L0 -19Z".format(1 if k > 0 else 0, k * 7, k * 14), INK, 2) + "".join(fill(f"M{P(way(a * k) * 25 + side(way(a)) * 4)}L{P(way(a * k) * 39)}L{P(way(a * k) * 25 - side(way(a)) * 4)}Z", INK, 1.4) for a in (20, 48, 76, 104, 132, 160))
    halo = f'<g transform="translate(6 142) rotate(-24) scale(0.66)">{half(-1)}</g><g transform="translate(26 146) rotate(30) scale(0.66)">{half(1)}</g>'
    drift = "".join(plume(p, d, l, 8) for p, d, l in (((-58, 296), 65, 24), ((-34, 142), 30, 20), ((44, 340), -50, 22)))
    return sky, put(back, 0, 234, 0.74) + [("oro", halo), ("bestie", tail)] + put(front, 0, 234, 0.74) + [("sangue", wound), ("bestie", sting), ("sangue", lips), ("sangue", drops), ("bestie", head), ("angeli", spear), ("sangue", gash), ("angeli", drift)]


def heritage():
    """L'investitura: la mano della luce, la stessa del primo pannello, posa l'aureola. Dietro, le spade di chi c'era prima."""
    sky = box(0, 430, "#244a4c") + rays(0, 20, 9, 460, "#2f5f5d", 128, 232) + '<path d="M-22 0H22L92 388H-92Z" fill="#b08f4a"/><path d="M-14 0H14L60 388H-60Z" fill="#e6c678"/><path d="M-7 0H7L30 388H-30Z" fill="#f9ebb8"/>'
    sky += wavy(330, "#1b3536", 4, 1) + wavy(372, "#102223", 3, 2)
    graves = "".join(blade((x, y), (x + a, y + 46 * s), 5 * s) for x, y, a, s in ((-86, 292, -2, 1.0), (-62, 276, 2, 0.8), (64, 276, -2, 0.8), (88, 294, 2, 1.0), (-46, 268, 1, 0.62), (47, 268, -1, 0.62)))
    rags = "".join(cloth(((x, y + 3), (x + 5 * k, y + 14), (x + 3 * k, y + 28)), (4, 6, 2), 1) for x, y, k in ((-86, 292, 1), (64, 276, -1), (88, 294, -1), (-62, 276, 1)))
    crown = nimbus((0, 0), 30, 18) + dot(0, 0, 20, GAP)
    return sky, [("pietra", graves), ("manto", rags)] + put([("oro", hand("apre"))], 0, 84, 0.62) + put([("oro", crown)], 0, 176, 0.92) + put(vigil(), 0, 286, 0.94)


def remains():
    """Di sopra l'altare del quarto pannello, in pace. Di sotto, fra le radici e le ossa, la Bestia è già rannicchiata nell'uovo."""
    sky = box(0, 176, "#2c3f5e") + '<path d="M-10 0H10L40 176H-40Z" fill="#c69f48"/><path d="M-5 0H5L20 176H-20Z" fill="#f5dfa0"/>'
    sky += box(176, 430, "#16100f") + '<ellipse cx="0" cy="300" rx="106" ry="112" fill="#35150f"/><ellipse cx="0" cy="302" rx="84" ry="92" fill="#6a2413"/>'
    cols = "".join(fill(f"M{x - 5} 176V104H{x + 5}V176ZM{x - 8} 104V98H{x + 8}V104Z", INK, 2) for x in (-46, 46))
    steps = f'<g transform="translate(0 72) scale(0.62)">{altar(166, 62)}</g>'
    lights = "".join(line(f"M{x} 153V141", 3, INK, 1.4) + f'<path d="M{x - 2.4} 139Q{x} 125 {x + 2.4} 139Z" fill="{FORCE}"/>' for x in (-15, -5, 5, 15))
    slab = fill("M-110 176H110V190H62L54 198H-40L-52 190H-110Z", INK, 2.6) + line("M-74 176V190M-30 176V196M22 176V198M70 176V190", 2, GAP)
    bones = "".join(limb(a, b, 4, 4, 0) + dot(*a, 5.5, INK, 1.4) + dot(*b, 5.5, INK, 1.4) for a, b in (((-86, 378), (-54, 384)), ((58, 384), (90, 374)), ((-70, 366), (-84, 386)), ((72, 364), (80, 386))))
    bones += f'<g transform="translate(-66 372) rotate(-20) scale(0.62)">{helm((0, 0))}</g>'
    roots = "".join(tube(p, w, n=8)[0] for p, w in ((((-84, 186), (-92, 240), (-70, 300), (-84, 356)), (9, 7, 5, 2)), (((86, 186), (80, 236), (94, 290), (76, 350)), (9, 7, 5, 2)), (((-34, 194), (-46, 222), (-66, 236)), (6, 4, 1)), (((40, 196), (56, 222), (50, 246)), (6, 4, 1))))
    # l'uovo è trasparente: la luce dentro, e la sagoma nera arrotolata
    egg = fill("M0 -94Q64 -58 66 16Q58 86 0 88Q-58 86 -66 16Q-64 -58 0 -94Z", INK, 3.4)
    glow = "".join(f'<ellipse cx="0" cy="8" rx="{a}" ry="{b}" fill="{GAP}"/>' for a, b in ((55, 72),))
    curl = tube(((34, -26), (46, 12), (26, 50), (-14, 58), (-42, 32), (-36, 0), (-12, -4), (4, 16), (-10, 30)), (15, 19, 20, 18, 14, 10, 7, 4, 1), n=10)
    b, p, sd, w = curl
    back = "".join(wedge(p[i] - sd[i] * w[i] * 0.8, p[i] - sd[i] * (w[i] + 11) - (p[min(i + 4, len(p) - 1)] - p[i]) * 0.5, 4) for i in range(4, 52, 6))
    ribs = "".join(line(f"M{P(p[i] + sd[i] * w[i] * 0.9)}L{P(p[i] - sd[i] * w[i] * 0.3)}", 2, GAP) for i in range(8, 62, 5))
    young = back + b + ribs + f'<g transform="translate(30 -30) rotate(-14) scale(0.52)">{maw(16, 1.0)}</g>'
    crack = line("M-50 -46L-34 -34L-40 -18L-22 -12", 3.4, INK) + line("M58 -14L44 -4L52 12L38 22", 3.4, INK) + line("M4 -92L-4 -74L8 -64", 3.4, INK)
    claw = f'<g transform="translate(60 8) rotate(70)">{limb((-4, 8), (-2, -12), 6, 5) + paw((-2, -14), 0, 0.72)}</g>'
    shell = fill("M0 -106Q76 -66 78 18Q68 100 0 102Q-68 100 -78 18Q-76 -66 0 -106Z", INK, 3.4)
    return sky, [("pietra", cols + steps), ("avorio", lights), ("pietra", slab), ("avorio", bones), ("bestie", roots)] + put([("uova", shell), ("ambra", egg), ("bestie", young), ("crepa", crack), ("bestie", claw)], 0, 298, 0.88)


STORY = [("I", "THE MISTAKE", mistake), ("II", "CAST OUT", cast), ("III", "THE BROOD", brood), ("IV", "THE ANSWER", answer),
         ("V", "THE WAR", war), ("VI", "THE PRICE", price), ("VII", "THE HEIR", heritage), ("VIII", "THE EGG", remains)]
# il lato 0 della cupola è a sud, alle spalle di chi entra, e i lati girano verso levante: chi guarda in giro da sinistra a
# destra li incontra al contrario
SIDES = [0, 7, 6, 5, 4, 3, 2, 1]
LOOK = {"bestie": ("191317", "c98a52", 0), "angeli": ("eadfc2", "1a1416", 1), "manto": ("b3291a", "2a0b0c", 1), "sangue": ("e0220f", "4a0808", 1), "oro": ("f2cf7c", "7a4314", 1),
        "argilla": ("a8693f", "2c1712", 1), "pietra": ("9a8f78", "1f1a1a", 1), "avorio": ("eadfc2", "1a1416", 1), "ambra": ("e08a2c", "3a140c", 1), "crepa": ("2a0f0c", "2a0f0c", 1), "uova": ("c9a27c", "2a1014", 1)}


# ---- la stampa
def half(y):
    """Mezza larghezza dello spicchio a quell'altezza."""
    a, q, eye = 19.0, 1.6, 2.6
    last = math.acos((eye - a * (1 - q)) / (a * q))
    return 100 * (a * (1 - q) + a * q * np.cos(last * (1 - y / H))) / a


def raster(body, n, back=GAP):
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{-H / 2} 0 {H} {H}"><path d="M-900 -900H900V900H-900Z" fill="{back}"/>{body}</svg>'
    return np.array(Image.open(io.BytesIO(cairosvg.svg2png(bytestring=svg.encode(), output_width=n, output_height=n))).convert("RGB"))


def panel(job):
    at, (number, title, draw) = job
    n = xilo.N
    col = lambda h: np.array([int(h[i:i + 2], 16) for i in (0, 2, 4)], "f4")
    rng = np.random.default_rng(50 + at)
    big, mid, fine = xilo.noise(rng, 26), xilo.noise(rng, 7), xilo.noise(rng, 0.8)
    sky, figures = draw()
    # il fondo: tinte piatte tirate a mano, con l'orlo mosso e la venatura del legno
    yy, xx = np.mgrid[0:n, 0:n].astype("f4")
    flat = raster(sky, n)
    c = cv2.remap(flat, xx + xilo.noise(rng, 4) * 1.1 * RES, yy + xilo.noise(rng, 4) * 1.1 * RES, cv2.INTER_NEAREST, borderMode=cv2.BORDER_REPLICATE).astype("f4")
    grain = (yy / RES / 7 + 1.6 * gaussian_filter(rng.normal(size=(n // 8 + 1, n // 8 + 1)), (1.6, 9)).repeat(8, 0).repeat(8, 1)[:n, :n] * 14) % 1
    c[(grain < 0.14) & (mid > -0.6)] *= 0.84
    c[(grain > 0.5) & (grain < 0.56) & (mid > 0.4)] *= 1.14
    k = lambda u: cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (int(u * RES) | 1,) * 2)
    for j, (kind, body) in enumerate(figures):
        if not body:
            continue
        m = raster(body, n)
        ink, hot = m[..., 0] > 127, m[..., 1] > 127
        a, b = xilo.press(ink, hot, 60 + at * 20 + j, "--schizzo" not in sys.argv, False)
        whole = (ink | hot).astype("u1")
        shape = cv2.morphologyEx(whole, cv2.MORPH_CLOSE, k(5)) > 0
        skin, cut, rimmed = LOOK[kind]
        # l'ombra che la figura butta su ciò che ha dietro: stacca i piani
        fall = np.roll(cv2.GaussianBlur(cv2.dilate(shape.astype("f4"), k(4)), (0, 0), 2.2 * RES), (int(5 * RES), int(3 * RES)), (0, 1))
        c *= (1 - 0.42 * np.clip(fall, 0, 1))[..., None]
        if rimmed:
            c[cv2.dilate(shape.astype("u1"), k(3.6)) > 0] = col("150f12")
        else:
            c[cv2.dilate(shape.astype("u1"), k(2.4)) > 0] = col("d79a58") * 0.8
        # il volume: la luce viene dall'alto a sinistra, l'ombra è una tinta più scura con l'orlo netto
        soft = cv2.GaussianBlur(shape.astype("f4"), (0, 0), 3.4 * RES)
        lean = (cv2.Sobel(soft, cv2.CV_32F, 1, 0) * 0.6 + cv2.Sobel(soft, cv2.CV_32F, 0, 1)) * RES
        dark = np.where(lean < -0.55 + 0.12 * mid, 0.66, np.where(lean < -0.18 + 0.1 * mid, 0.84, 1.0))
        grit = (1 + 0.035 * mid + 0.04 * fine) * dark
        c[shape] = col(cut)
        c = np.where((a & shape)[..., None], col(skin) * grit[..., None], c)
        c = np.where((b & shape)[..., None], col("d8331a"), c)
    # la cornice d'oro lungo i costoloni, e il cartiglio col numero
    y = yy / RES
    gap = half(y) - np.abs(xx / RES - H / 2)
    c = np.where((gap < 8.5)[..., None], col("231814"), c)
    c = np.where(((gap > 2.2) & (gap < 6.6))[..., None], col("a87a34") * (0.8 + 0.1 * mid + 0.3 * ((y + 2 * np.sign(xx / RES - H / 2)) % 9 < 7.6))[..., None], c)
    c[(y > 388) & (gap > 6.6)] = col("231814")
    c[(y > 391) & (y < 420) & (gap > 9)] = col("d9c596") * 0.95
    page = Image.fromarray(np.clip(c, 0, 255).astype("u1"))
    pen = ImageDraw.Draw(page)
    font = ImageFont.truetype("assets/Purgers.ttf", int(21 * RES))
    words = f"{number} . {title}"
    wide = pen.textlength(words, font)
    if wide > 170 * RES:
        font = ImageFont.truetype("assets/Purgers.ttf", int(21 * RES * 170 * RES / wide))
    pen.text((n / 2, 405.5 * RES), words, font=font, fill=(34, 18, 16), anchor="mm")
    c = np.asarray(page).astype("f4") * (1 + 0.03 * mid + 0.03 * fine)[..., None]
    c = age(c, rng, big, mid, fine)
    return c[:, int((H / 2 - 100) * RES):int((H / 2 + 100) * RES)]


def age(c, rng, big, mid, fine):
    """Gli anni: pigmento svanito, crepe, intonaco caduto lontano dai protagonisti."""
    n = xilo.N
    col = lambda h: np.array([int(h[i:i + 2], 16) for i in (0, 2, 4)], "f4")
    c = c + (c.mean(-1, keepdims=True) * 0.6 + col("a89a80") * 0.4 - c) * np.clip(0.08 + 0.06 * big, 0, 1)[..., None]
    lost = big * 0.5 + mid * 0.6 + fine * 0.14
    gone = lost > 2.5
    gone[int(384 * RES):] = False
    c[gone] = col("8d806a") * (1 + 0.05 * fine[gone])[..., None]
    d = cv2.Subdiv2D((-10, -10, n + 20, n + 20))
    d.insert([tuple(map(float, p)) for p in rng.uniform(0, n, (26, 2))])
    crack = np.zeros((n, n), "u1")
    for f in d.getVoronoiFacetList([])[0]:
        for a, b in zip(f, np.roll(f, -1, 0)):
            if (a[0] + b[0]) % 7 < 2.4:
                cv2.line(crack, tuple(int(v) for v in np.clip(a, -9999, 9999)), tuple(int(v) for v in np.clip(b, -9999, 9999)), 255, max(1, int(RES / 2)))
    gx, gy = (xilo.noise(rng, 5) * 3 * RES for _ in range(2))
    yy, xx = np.mgrid[0:n, 0:n].astype("f4")
    return np.clip(c * (1 - 0.45 * cv2.remap(crack, xx + gx, yy + gy, cv2.INTER_LINEAR) / 255.0)[..., None], 0, 255).astype("u1")


if __name__ == "__main__":
    with Pool(4) as pool:
        all = pool.map(panel, list(enumerate(STORY)), 1)
    to = next((a for a in sys.argv[1:] if not a.startswith("-")), "assets/affresco.png")
    if to != "assets/affresco.png":
        # da guardare: in ordine di lettura, ognuno tagliato com'è sulla volta
        h, w = all[0].shape[:2]
        y, x = np.mgrid[0:h, 0:w] / RES
        keep = np.abs(x - 100) < half(y)
        g = int(6 * RES)
        sheet = np.full((h * 2 + g * 3, w * 4 + g * 5, 3), 18, "u1")
        for i, p in enumerate(all):
            sheet[g + i // 4 * (h + g):][:h, g + i % 4 * (w + g):][:, :w] = np.where(keep[..., None], p, 18)
        Image.fromarray(sheet).save(to.replace(".png", "-pannelli.jpg"), quality=90)
    if "--schizzo" not in sys.argv:
        page = Image.new("RGB", (4096, 4096))
        for i, p in enumerate(all):
            k = SIDES[i]
            page.paste(Image.fromarray(p).resize((1024, 2048), Image.LANCZOS), (k % 4 * 1024, k // 4 * 2048))
        page.quantize(200, dither=0).save(to, optimize=True)
