"""La bottega di segni.py e icone.py: disegna figure a due inchiostri e le stampa come xilografie medievali.

Prima si disegna pulito, in caselle da 100x100 più 6 di margine, coi pezzi qui sotto; poi `press` intaglia e stampa:
bordi a colpi di coltello, ombre a tratti, secondo inchiostro fuori posto.
"""
import io
import math

import cairosvg
import cv2
import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt, gaussian_filter

# lato di una casella, sovracampionamento, e fin dove si misura la distanza dal bordo: gli stessi in `figure`, panel.wesl
SIDE, OVER, REACH = 448, 3, 8
N = SIDE * OVER
# punti per unità di disegno
U = N / 112
# i tre inchiostri con cui si disegna: sagoma, forza, e il taglio che toglie
INK, FORCE, GAP = "#f00", "#0f0", "#000"


# ---- la mano: pieni, linee e tagli
def fill(path, c=INK, edge=0.0):
    """Un pieno; con `edge` si stacca da ciò che ha sotto con un filo di vuoto."""
    rim = f'<path d="{path}" fill="{GAP}" stroke="{GAP}" stroke-width="{edge * 2}" stroke-linejoin="round"/>' if edge else ""
    return rim + f'<path d="{path}" fill="{c}" fill-rule="evenodd"/>'


def line(path, w, c=INK, edge=0.0, cap="round"):
    s = lambda w, c: f'<path d="{path}" fill="none" stroke="{c}" stroke-width="{w}" stroke-linecap="{cap}" stroke-linejoin="round"/>'
    return (s(w + edge * 2, GAP) if edge else "") + s(w, c)


def cut(x1, y1, x2, y2, w=2.8, bend=0.0, c=GAP):
    """Un colpo di sgorbia: entra sottile, si allarga, esce sottile."""
    dx, dy = x2 - x1, y2 - y1
    n = math.hypot(dx, dy)
    nx, ny = -dy / n, dx / n
    mx, my = (x1 + x2) / 2 + nx * bend, (y1 + y2) / 2 + ny * bend
    a, b = (mx + nx * w, my + ny * w), (mx - nx * w, my - ny * w)
    return fill(f"M{x1} {y1}Q{a[0]:.2f} {a[1]:.2f} {x2} {y2}Q{b[0]:.2f} {b[1]:.2f} {x1} {y1}Z", c)


def dot(x, y, r, c=INK, edge=0.0):
    return (f'<circle cx="{x:.2f}" cy="{y:.2f}" r="{r + edge}" fill="{GAP}"/>' if edge else "") + f'<circle cx="{x:.2f}" cy="{y:.2f}" r="{r}" fill="{c}"/>'


def turn(what, deg, x=50, y=50):
    return f'<g transform="rotate({deg:.2f} {x} {y})">{what}</g>'


def move(what, x, y, s=1.0):
    return f'<g transform="translate({x} {y}) scale({s})">{what}</g>'


def flip(what):
    """Lo stesso, a specchio sulla mezzeria."""
    return f'<g transform="translate(100 0) scale(-1 1)">{what}</g>'


def tongue(x, y, long, wide, deg=0.0, sway=0.25, c=FORCE, edge=0.0):
    """Una lingua di fuoco da miniatura: pancia in basso, punta che si piega."""
    k = wide * sway * 2
    p = (f"M0 0C{-wide * 0.75} {-long * 0.10} {-wide * 0.62} {-long * 0.45} {-wide * 0.05 + k * 0.2} {-long * 0.62}"
         f"C{k * 0.6} {-long * 0.78} {k * 0.9} {-long * 0.88} {k} {-long}"
         f"C{k + wide * 0.45} {-long * 0.70} {wide * 0.75} {-long * 0.55} {wide * 0.62} {-long * 0.30}C{wide * 0.52} {-long * 0.08} {wide * 0.2} 0 0 0Z")
    return f'<g transform="translate({x:.2f} {y:.2f}) rotate({deg:.2f})">{fill(p, c, edge)}</g>'


def feather(x, y, long, wide, deg, edge=1.3):
    """Una penna: il calamo in (x, y), la punta tonda."""
    p = f"M0 0C{-wide * 0.55} {-long * 0.3} {-wide * 0.6} {-long * 0.8} {-wide * 0.1} {-long}C{wide * 0.65} {-long * 0.92} {wide * 0.6} {-long * 0.35} 0 0Z"
    return f'<g transform="translate({x:.2f} {y:.2f}) rotate({deg:.2f})">{fill(p, INK, edge)}</g>'


def at(x, y, r, deg):
    a = math.radians(deg)
    return x + r * math.sin(a), y - r * math.cos(a)


def ray(x, y, near, away, deg, w):
    """Un raggio di gloria: stretto vicino al santo, largo e a punta fuori."""
    p = [at(x, y, near, deg), at(x, y, away - w * 0.7, deg - math.degrees(w / 2 / away)), at(x, y, away, deg), at(x, y, away - w * 0.7, deg + math.degrees(w / 2 / away))]
    return fill("M" + "L".join(f"{a:.2f} {b:.2f}" for a, b in p) + "Z", FORCE)


def tooth(x, y, r, deg, w=4.0, c=INK):
    """Uno spuntone: la base in (x, y), la punta a `r`."""
    a, b, t = at(x, y, w, deg - 90), at(x, y, w, deg + 90), at(x, y, r, deg)
    return fill(f"M{a[0]:.2f} {a[1]:.2f}L{t[0]:.2f} {t[1]:.2f}L{b[0]:.2f} {b[1]:.2f}Z", c)


def face(x, y, s):
    """Un volto da intaglio: palpebre pesanti, naso e sopracciglio in un taglio solo, le ombre sulla guancia."""
    o = fill("M0 -10Q8.4 -9.6 8.6 -1Q8.2 7.6 0 11.4Q-8.2 7.6 -8.6 -1Q-8.4 -9.6 0 -10Z", GAP)
    o += line("M-7 -3.6Q-4 -6.4 -1.3 -4V3.4Q-1.6 5 0.4 4.8L1.8 4.2", 1.35) + line("M1.5 -4.2Q4.2 -6.4 7 -3.6", 1.35)
    for e in (-4.2, 4.2):
        o += fill(f"M{e - 2.9} -1Q{e} -4 {e + 2.9} -1Q{e} 1.7 {e - 2.9} -1Z") + fill(f"M{e - 1.9} -0.7Q{e} -2.2 {e + 1.9} -0.7Q{e} 0.8 {e - 1.9} -0.7Z", GAP) + dot(e, -0.9, 0.95)
    o += line("M-3 7.1Q0 6.3 3 7.1", 1.3) + line("M-1.2 9H1.3", 0.9)
    o += cut(7.6, 1.6, 4, 3.6, 0.9, 0, INK) + cut(7, 4, 4, 5.6, 0.9, 0, INK) + cut(6.8, -7.2, 3.6, -7.6, 0.9, 0, INK)
    return move(o, x, y, s)


def cell(draw):
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="-6 -6 112 112"><path d="M-6 -6H106V106H-6Z" fill="{GAP}"/>{draw()}</svg>'
    c = np.array(Image.open(io.BytesIO(cairosvg.svg2png(bytestring=svg.encode(), output_width=N, output_height=N))).convert("RGB"))
    return c[..., 0] > 127, c[..., 1] > 127


# ---- la stampa: dal disegno pulito alla matrice di legno
def noise(rng, size, high=N, wide=N):
    """Rumore morbido, con macchie larghe circa `size` unità."""
    k = max(1, int(size * U / 4))
    a = gaussian_filter(rng.normal(size=(high // k + 2, wide // k + 2)).astype("f4"), size * U / k)
    a = cv2.resize(a, (wide, high), interpolation=cv2.INTER_CUBIC)
    return a / a.std()


def edges(m):
    return cv2.findContours(m.astype("u1"), cv2.RETR_CCOMP, cv2.CHAIN_APPROX_NONE)[0]


def knife(m, dx, dy, bite=0.27):
    """La mano non è un compasso: il disegno ondeggia, e il bordo è fatto di colpi dritti di coltello."""
    y, x = np.mgrid[0:N, 0:N].astype("f4")
    m = cv2.remap(m.astype("f4"), x + dx, y + dy, cv2.INTER_LINEAR) > 0.5
    cuts = [cv2.approxPolyDP(c, bite * U, True) for c in edges(m) if cv2.contourArea(c) > 0.8 * U * U]
    o = np.zeros(m.shape, "u1")
    cv2.fillPoly(o, [c for c in cuts if len(c) > 2], 1)
    return o > 0


def shade(rng, m, gap, most, wide, part, rim):
    """Il lato in luce, a tratti di sgorbia: partono dentro il contorno, che resta intero (unità di disegno)."""
    gy, gx = np.gradient(gaussian_filter(distance_transform_edt(m), U * 0.8))
    light, o = np.array([0.62, 0.78]), np.zeros(m.shape, "u1")
    for c in edges(m):
        c, i = c[:, 0], rng.uniform(0, gap * U)
        while i < len(c):
            x, y = c[int(i)]
            i += gap * U * rng.uniform(0.65, 1.13)
            n = np.array([gx[y, x], gy[y, x]])
            q = np.hypot(*n)
            if q < 0.25 or n @ light < 0.2 * q:
                continue
            n /= q
            # quanto è spesso il pezzo da qui in dentro
            t = 0
            while t < 40 * U:
                a, b = int(x + n[0] * (t + 3)), int(y + n[1] * (t + 3))
                if not (0 <= a < N and 0 <= b < N and m[b, a]):
                    break
                t += 3
            if t < 4.5 * U:
                continue
            v = n * 0.45 + light * 0.55
            v /= np.hypot(*v)
            long = max(min(part * t, most * U) * rng.uniform(0.55, 1.05) * min(1, 0.45 + n @ light) - rim * U, 1.5 * U)
            w = wide * U * rng.uniform(0.37, 0.63) * min(1.15, 0.55 + long / (7 * U))
            s, p, b = np.array([-v[1], v[0]]), np.array([x, y]) + n * rim * U, rng.uniform(-0.6, 0.6) * long / 8
            k = [p + s * w * 0.6, p + v * long * 0.35 + s * (w * 0.72 + b), p + v * long + s * b * 0.5, p + v * long * 0.35 - s * (w * 0.72 - b), p - s * w * 0.6]
            cv2.fillPoly(o, [np.array(k).round().astype("i4")], 1)
    return o > 0


def ridges(rng, m):
    """Poche creste rimaste sul fondo, dove la sgorbia non ha pulito bene."""
    d, o = distance_transform_edt(~m), np.zeros(m.shape, "u1")
    for x, y in rng.integers(int(2 * U), int(N - 2 * U), (170, 2)):
        long, w, a = rng.uniform(1.1, 2.75) * U, rng.uniform(0.28, 0.6) * U, 0.66 + rng.normal() * 0.12
        v = np.array([math.cos(a), math.sin(a)])
        p, s = np.array([x, y], float), np.array([-v[1], v[0]])
        ends = [(p + v * k).astype(int) for k in (-long, long)]
        near = lambda e: not (0 <= e[0] < N and 0 <= e[1] < N) or d[e[1], e[0]] < 1.6 * U
        if 2.2 * U < d[y, x] < 5.5 * U and not any(map(near, ends)):
            cv2.fillPoly(o, [np.array([p - v * long, p + s * w, p + v * long, p - s * w]).round().astype("i4")], 1)
    return o > 0


def press(body, force, seed, rich, crumbs=True):
    """Il disegno com'esce dal torchio: `rich` con le ombre a tratti, `crumbs` con le creste sul fondo."""
    rng = np.random.default_rng(seed)
    k = U if rich else 0.7 * U
    dx, dy = ((noise(rng, 9) * 0.42 + noise(rng, 2.2) * 0.17) * k for _ in range(2))
    # il secondo inchiostro non cade mai proprio al suo posto
    body, force = knife(body, dx, dy), knife(force, dx + 0.5 * U, dy - 0.4 * U)
    if rich:
        lit, hot, rest = shade(rng, body, 2.2, 8, 1.15, 0.55, 1.25), shade(rng, force, 2.6, 6, 1.0, 0.5, 1.0), ridges(rng, body | force)
        # venature e vuoti d'inchiostro
        dry = cv2.resize(noise(rng, 3, N // 10), (N, N), interpolation=cv2.INTER_CUBIC) * 0.7 + noise(rng, 0.55) * 0.75 > 2.75
        body, force = body & ~lit & ~dry | rest & crumbs, force & ~hot & ~dry
    return body, force & ~body


def far(full):
    """Quanto dista il bordo, non quanto è pieno: così il taglio resta netto a ogni grandezza."""
    d = (distance_transform_edt(full) - distance_transform_edt(~full)) / OVER
    d = d.reshape(SIDE, OVER, SIDE, OVER).mean((1, 3))
    return Image.fromarray((np.clip(d / REACH * 0.5 + 0.5, 0, 1) * 255).round().astype("uint8"))
