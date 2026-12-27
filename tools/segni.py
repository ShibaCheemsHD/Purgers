#!/usr/bin/env python3
"""Disegna i segni dei miracoli in assets/segni.png: xilografie medievali a due inchiostri.

Uso: python3 tools/segni.py   (servono numpy, scipy, pillow, cairosvg e opencv-python-headless)
Regola: ogni miracolo ha il soggetto con cui lo si dipingeva davvero (la mano di Dio dalla nube, la colonna di fuoco
dell'Esodo, la locusta incoronata dell'Apocalisse). L'arancio è solo la forza che agisce. Prima si disegna pulito, in
caselle da 100x100 più 6 di margine; poi `press` lo intaglia e lo stampa: bordi a colpi di coltello, ombre a tratti,
secondo inchiostro fuori posto. Nell'immagine la sagoma sta nel rosso e la forza nel verde, come distanza dal bordo. I
segni sono nell'ordine di `CARDS` in src/sim/deck.rs, sette per riga: la metà sopra è per le figure grandi, quella sotto,
senza tratti, per le piccole.
"""
import math
from multiprocessing import Pool

from PIL import Image

from xilo import FORCE, GAP, INK, SIDE, at, cell, cut, dot, face, far, feather, fill, flip, line, move, press, ray, tongue, tooth, turn


# ---- i soggetti
def finger(x1, y1, x2, y2, w1, w2, bend=0.0):
    """Un dito affusolato, col polpastrello tondo e una piega leggera."""
    n = math.hypot(x2 - x1, y2 - y1)
    a, b = -(y2 - y1) / n, (x2 - x1) / n
    mx, my, w = (x1 + x2) / 2 + a * bend, (y1 + y2) / 2 + b * bend, (w1 + w2) / 2 * 1.04
    p = lambda x, y, k: f"{x + a * k:.2f} {y + b * k:.2f}"
    return fill(f"M{p(x1, y1, w1 / 2)}Q{p(mx, my, w / 2)} {p(x2, y2, w2 / 2)}A{w2 / 2} {w2 / 2} 0 0 0 {p(x2, y2, -w2 / 2)}Q{p(mx, my, -w / 2)} {p(x1, y1, -w1 / 2)}Z")


def hand():
    """Manus Dei: scende dalla nube, il palmo in giù, coi raggi della gloria."""
    glory = "".join(ray(50, 46, 22, away, 180 + d, w) for d, away, w in ((-98, 54, 9), (-74, 57, 10), (-50, 60, 10), (-21, 60, 9), (21, 60, 9), (50, 60, 10), (74, 57, 10), (98, 54, 9)))
    o = ""
    # dita: indice, medio, anulare, mignolo; poi il pollice
    base = [(37.4, 52), (46, 54.5), (54.6, 54.5), (62.4, 52)]
    tip = [(30.4, 77), (44.2, 86.5), (58, 84.5), (70.4, 73)]
    o += "".join(finger(a, b, x, y, w, w * 0.70, k) for (a, b), (x, y), w, k in zip(base, tip, (9.4, 9.8, 9.6, 8.6), (1.2, 0.8, -0.8, -1.4)))
    o += finger(42.5, 37, 19.5, 60, 11.5, 6.6, -3)
    o += fill("M40 26H60Q61 33 65.5 41Q68 48 66.4 54L50 59.5L32.8 54Q32.5 49 33.5 45L34.5 38Q38.5 33 40 26Z")
    for (a, b), (c, d) in zip(base, base[1:]):
        o += line(f"M{(a + c) / 2:.2f} {(b + d) / 2 - 1.5}V{(b + d) / 2 + 5}", 1.8, GAP)
    # le pieghe del palmo
    o += cut(42.5, 31, 44, 53, 3.4, -6) + cut(50, 48, 64.5, 42.5, 2.6, 2.5)
    # il polsino, col gallone
    o += fill("M37 16H63L66.5 29.5Q50 35.5 33.5 29.5Z", INK, 1.8) + line("M37 24.6Q50 29.4 63 24.6", 2.2, GAP, cap="butt")
    o = glory + move(f'<g stroke="{GAP}" stroke-width="3.4">{o.replace(INK, GAP)}</g>' + o, -9, -5, 1.18)
    # la nube, a volute sopra e sotto: piccola, che non rubi la scena
    o += "".join(dot(x, y, r) for x, y, r in ((38, 1.6, 6), (50, 1.4, 6.6), (62, 1.6, 6)))
    c = [(25, 6, 6.4), (75, 6, 6.4), (36.6, 9.4, 7), (63.4, 9.4, 7), (50, 11, 7.4)]
    o += "".join(dot(x, y, r, INK, 1.5) for x, y, r in c) + fill("M27 1H73V8H27Z")
    for x, y, r in c:
        o += line(f"M{x - r * 0.48:.2f} {y + r * 0.1:.2f}A{r * 0.48:.2f} {r * 0.48:.2f} 0 0 0 {x + r * 0.48:.2f} {y + r * 0.1:.2f}", 2.0, GAP)
    return o


def star():
    """La cometa delle cronache: otto punte sfaccettate, il bottone al centro e la coda di fuoco."""
    o, x, y = "", 35, 64
    for d, long, wide, s in ((19, 70, 10, 0.5), (45, 86, 12, -0.45), (71, 70, 10, -0.5)):
        o += tongue(*at(x, y, 14, d), long - 14, wide, d, s, FORCE, 1.4)
        o += cut(*at(x, y, 34, d - 1), *at(x, y, long * 0.70, d + 1), 2.2, 1.5 * s)
    long = lambda d: 32 if d % 90 else 38
    edge = "".join(fill("M" + "L".join("%.2f %.2f" % q for q in ((x, y), at(x, y, 19, d - 22.5), at(x, y, long(d), d), at(x, y, 19, d + 22.5))) + "Z", GAP, 2) for d in range(0, 360, 45))
    o += edge.replace(f'fill="{GAP}" fill-rule', f'fill="{INK}" fill-rule')
    o += "".join(fill("M" + "L".join("%.2f %.2f" % q for q in ((x, y), at(x, y, 19, d - 22.5), at(x, y, long(d), d), at(x, y, 19, d + 22.5))) + "Z") for d in range(0, 360, 45))
    # la faccia in luce di ogni punta: resta il filo del contorno
    for d in range(0, 360, 45):
        o += fill("M" + "L".join("%.2f %.2f" % q for q in (at(x, y, 17, d + 3), at(x, y, long(d) - 6, d + 1.6), at(x, y, 17.4, d + 14))) + "Z", GAP)
    return o + dot(x, y, 15.5, INK, 1.4) + face(x, y - 0.6, 1.16)




def organ():
    """L'organo portativo: sette canne in scala, e una fiamma per canna."""
    o = ""
    for k in range(7):
        x, top = 13.6 + k * 10.5, 47 - k * 4.0
        o += tongue(x + 4.4, top - 3, 20, 7.4, 0, 0.18 if k % 2 else -0.18)
        o += fill(f"M{x} {top}H{x + 8.8}V68L{x + 6.4} 76H{x + 2.4}L{x} 68Z")
        o += fill(f"M{x + 2} 66V61.6Q{x + 4.4} 56.4 {x + 6.8} 61.6V66Z", GAP)
    # traversa e montanti coi pomoli
    o += fill("M8 53L92 44V50.4L8 59.4Z", INK, 1.3)
    o += "".join(fill(f"M{x} {y}h5V78h-5Z", INK, 1.2) + dot(x + 2.5, y - 2, 3.8, INK, 1.0) for x, y in ((6, 42), (89, 14)))
    # la cassa: tasti e quadrilobi
    o += fill("M3 76H97V83H94V94H97V99H3V94H6V83H3Z", INK, 1.5) + line("M6 83.4H94", 1.8, GAP, cap="butt")
    for x in (18, 34, 50, 66, 82):
        o += "".join(dot(x + a, 90.4 + b, 2.1, GAP) for a, b in ((-2.2, 0), (2.2, 0), (0, -2.0), (0, 2.0)))
    return o


def chariot():
    """Il carro di Elia: la ruota a otto razze, borchiata, dentro le fiamme."""
    x, y, o = 57, 58, ""
    for d, long, wide, s in ((-128, 24, 12, 0.3), (-103, 34, 14, 0.3), (-78, 30, 13, 0.3), (-54, 42, 15, 0.3), (-30, 32, 14, 0.3), (-7, 34, 13, 0.3), (15, 22, 11, 0.3), (36, 16, 9, 0.3)):
        o += tongue(*at(x, y, 37, d), long, wide, d - 12, -s)
    o += dot(x, y, 41, INK, 1.8) + dot(x, y, 30.5, GAP)
    o += "".join(dot(*at(x, y, 35.8, d), 1.9, GAP) for d in range(0, 360, 30))
    for d in range(0, 360, 45):
        s = f"M{x - 1.9} {y - 8}L{x - 1.9} {y - 14}L{x - 3.6} {y - 19}L{x - 1.9} {y - 24}L{x - 2.6} {y - 32}H{x + 2.6}L{x + 1.9} {y - 24}L{x + 3.6} {y - 19}L{x + 1.9} {y - 14}V{y - 8}Z"
        o += turn(fill(s), d + 22.5, x, y)
    o += dot(x, y, 10.5, INK, 1.2) + dot(x, y, 5.4, GAP) + dot(x, y, 2.6)
    return move(o, 6, 4, 0.94)


def bolt(points, w):
    """Una folgore a zigzag: grossa in mezzo, a punta ai due capi."""
    n, up, down = len(points) - 1, [], []
    for k, (x, y) in enumerate(points):
        (a, b), (c, d) = points[max(k - 1, 0)], points[min(k + 1, n)]
        q, t = math.hypot(c - a, d - b), w * math.sin(math.pi * k / n) ** 0.6 / 2
        up.append((x - (d - b) / q * t, y + (c - a) / q * t))
        down.append((x + (d - b) / q * t, y - (c - a) / q * t))
    return shape(up + down[::-1], FORCE, 1.6)


def shape(points, c=INK, edge=0.0):
    return fill("M" + "L".join(f"{x:.2f} {y:.2f}" for x, y in points) + "Z", c, edge)


def pillar():
    """La colonna di fuoco dell'Esodo: tortile, col capitello, e il fuoco che le si avvolge e scoppia a terra."""
    o = "".join(tongue(50 + s * x, 97, l, w, s * d, s * k, FORCE, 1.3) for s in (-1, 1) for x, l, w, d, k in ((20, 74, 17, 9, 0.24), (27, 52, 16, 20, 0.28), (33, 31, 13, 36, 0.24)))
    o += fill("M34 20H66L64 84H36Z", INK, 2.4)
    for y in (22, 38, 54, 70):
        o += line(f"M33 {y + 12}Q52 {y + 10} 67 {y - 2}", 10.6, GAP, cap="butt") + line(f"M33 {y + 12.2}Q52 {y + 10} 67 {y - 2.2}", 6.6, FORCE, cap="butt")
    o += fill("M22 0H78V8H74Q72 18 65 23H35Q28 18 26 8H22Z", INK, 2) + line("M25 8.6H75", 2, GAP, cap="butt")
    o += "".join(line(f"M{50 + s * 17} 12Q{50 + s * 8} 11 {50 + s * 9} 16.5Q{50 + s * 12} 19 {50 + s * 14} 16", 2.2, GAP) for s in (-1, 1))
    return o + fill("M32 80H68V86H74V92H80V100H20V92H26V86H32Z", INK, 2) + line("M27 92.4H73M33 86.4H67", 1.8, GAP, cap="butt")


def spill():
    """La coppa dell'ira rovesciata: quello che versa è una serpe, e a terra cerca la strada da sé."""
    o = line("M57 22Q76 34 58 47Q28 56 20 70Q16 89 40 90Q60 89 68 75", 15, FORCE)
    o += cut(61, 28, 57, 44, 2.6, -5) + cut(48, 52, 27, 66, 2.6, 4) + cut(26, 80, 52, 85, 2.6, 7)
    # la lingua, le fauci, i denti
    h = line("M22 1H34M34 1L41 -4M34 1L41 5", 2.6, INK) + fill("M-14 8Q-13 -12 4 -16Q18 -17 33 -8Q35 -5 32 -3L13 0L30 9Q31 14 24 15Q12 19 1 15Q-10 14 -14 8Z", FORCE, 1.6)
    h += "".join(tooth(*q) for q in ((27, -4, 8, 184, 2.2, FORCE), (20, -3, 6, 184, 1.8, FORCE))) + fill("M3 -8Q9 -13 15 -7Q9 -4 3 -8Z", GAP) + cut(-8, 8, 8, 10, 1.6, -2)
    o += f'<g transform="translate(70 70) rotate(-24)">{h}</g>'
    c = fill("M-21 -15H21Q22 10 5 15L4 25Q14 27 15 33H-15Q-14 27 -4 25L-5 15Q-22 10 -21 -15Z", INK, 1.8)
    c += line("M-20 -8.4H20", 2, GAP, cap="butt") + dot(0, 20, 5.4, INK, 1) + "".join(dot(x, 1.4, 2.4, GAP) for x in (-10, 0, 10))
    o += f'<g transform="translate(34 19) rotate(74)">{c}</g>'
    return o + "".join(dot(*q, FORCE) for q in ((82, 28, 3.4), (87, 41, 2.4), (9, 54, 3)))


def beam():
    """Il sole in maestà, e un raggio solo: passa il muro da parte a parte."""
    x, y = 20, 50
    o = "".join(tooth(*at(x, y, 17, d), 10 if k % 2 else 16, d, 5.4) for k, d in enumerate(range(130, 411, 28)))
    w = fill("M53 -2H80V102H53Z")
    w += "".join(line(f"M53 {k}H80", 2, GAP, cap="butt") for k in (10, 22, 34, 66, 78, 90)) + "".join(line(f"M{a} {b}V{b + 12}", 2, GAP, cap="butt") for a, b in ((63, -2), (72, 10), (61, 22), (72, 66), (62, 78), (71, 90)))
    o += w + fill("M49 37L57 33L63 36L71 28L84 25V75L73 71L66 64L58 67L49 63Z", GAP)
    o += fill("M30 41L106 31V69L30 59Z", FORCE) + cut(46, 45, 102, 38.6, 3) + cut(46, 55, 102, 61.4, 3) + cut(60, 50, 104, 50, 2.6)
    o += dot(x, y, 20, INK, 1.8) + face(x, y, 1.36)
    return o + "".join(shape(q, INK) for q in (((87, 14), (95, 10), (99, 19), (91, 24)), ((88, 77), (97, 75), (99, 85), (90, 88)), ((84, 92), (91, 92), (90, 99), (83, 98)), ((85, 2), (91, 3), (90, 9), (84, 8))))


def rubble():
    """Pezzi di chiesa presi in un mulinello: un concio, un capitello, un pezzo d'arco."""
    rim = lambda k: [at(50, 50, 5 + 33 * t / 50 + k * (0.8 + 9 * math.sin(math.pi * min(t / 62, 1))), 20 + t * 15) for t in range(51)]
    o = shape(rim(0.5) + rim(-0.5)[::-1], FORCE)
    k = fill("M-17 -9H15V13H-17Z", INK, 2.6) + fill("M-17 -10L-9 -19H24L15 -10Z", INK, 1.4) + fill("M16.4 -9L25 -17.6V4L16.4 13Z", INK, 1.2) + cut(-12, 6, 9, -3, 2.2)
    o += f'<g transform="translate(17 22) rotate(-17) scale(1.05)">{k}</g>'
    c = fill("M-20 -17H20V-9Q16 2 10 5V20H-10V5Q-16 2 -20 -9Z", INK, 2.6) + line("M-19 -9.6H19M-10 6H10", 2.2, GAP, cap="butt") + line("M-3.6 8V21M3.6 8V21", 2, GAP, cap="butt")
    o += f'<g transform="translate(81 22) rotate(26)">{c}</g>'
    a = fill("M-22 13Q-21 -14 0 -19Q21 -14 22 13H10Q9 -1 0 -5Q-9 -1 -10 13Z", INK, 2.6) + line("M-15 -11L-6 0M15 -11L6 0M0 -19V-6", 2.1, GAP, cap="butt")
    o += f'<g transform="translate(82 82) rotate(132)">{a}</g>'
    return o + shape(((-1, 78), (8, 64), (25, 66), (33, 80), (25, 97), (8, 97)), INK, 2.6) + cut(7, 76, 23, 88, 3, -2) + cut(17, 70, 27, 80, 2)


def wire():
    """Due picchetti di ferro, e il filo che fa scintille dove lo si tocca."""
    o = line("M14 32Q50 41 86 32", 4.6, FORCE) + line("M14 66Q50 74 86 66", 4.6, FORCE)
    for x, y, r, n, d in ((50, 36.4, 25, 8, 6), (32, 70, 13, 6, 20), (69, 70, 13, 6, -8)):
        star = [at(x, y, r * (0.34 if k % 2 else (1, 0.66)[k // 2 % 2]), d + k * 180 / n) for k in range(n * 2)]
        o += shape(star, FORCE, 1.8) + dot(x, y, r * 0.15, GAP)
    for g in (lambda q: q, flip):
        s = fill("M9.4 12H20.6L19.4 82L15 100L10.6 82Z", INK, 2) + fill("M15 -6L24 6L15 18L6 6Z", INK, 1.8) + dot(15, 6, 2.8, GAP)
        s += "".join(line(f"M7 {y + 5}L23 {y - 1}M7 {y}L23 {y - 6}", 3.4, FORCE, 1.1) for y in (34, 68))
        s += fill("M-4 101Q-3 89 5 87Q15 82 25 87Q33 90 35 101Z", INK, 2) + cut(4, 95, 26, 94, 2, 1.4)
        o += g(turn(s, -7, 15, 90))
    return o


def crow():
    """Un corvo che piomba verso sinistra: ali alte, remiganti all'indietro, becco pesante."""
    o = "".join(feather(40 - k * 1.5, 54 - k * 2, l, 13, d, 1.4) for k, (d, l) in enumerate(((4, 40), (-9, 48), (-22, 50), (-36, 45))))
    o += "".join(feather(72, 63, l, 13, d) for d, l in ((82, 29), (98, 33), (114, 30)))
    o += fill("M82 66Q66 82 44 76Q30 72 25 61Q14 60 1 67Q8 51 21 46Q34 39 45 49Q68 48 82 66Z", INK, 1.8)
    # l'ala davanti: le penne partono lungo il braccio, dalla spalla alla punta
    o += "".join(feather(x, y, l, 13, d, 1.4) for x, y, l, d in ((50, 62, 30, 94), (50, 55, 35, 83), (50, 47, 39, 73), (51, 39, 42, 63), (53, 32, 43, 52), (55, 26, 42, 40), (56, 22, 36, 26)))
    o += fill("M46 66Q38 44 54 17Q60 12 62 20Q55 38 58 60Q54 70 46 66Z", INK, 1.6)
    o += dot(26, 53.4, 3.6, GAP) + dot(25.6, 53.6, 1.6) + line("M4 64Q13 58 22 59.4", 1.7, GAP) + cut(40, 69, 62, 73, 2.6, -3)
    return o + line("M50 76L44 86M60 76L58 87", 4.4, INK, 1) + "".join(line(p, 3) for p in ("M44 86L36 87M44 86L41 94M44 86L50 92", "M58 87L51 86M58 87L56 96M58 87L65 91"))


def crows():
    """Il corvo dei campi di battaglia, col boccone strappato nel becco."""
    b = fill("M-3 -4Q-12 -6 -12 3Q-13 10 -5 11L-4 24Q-14 25 -11 33Q-8 39 -1 35Q6 41 11 34Q13 27 5 24L4 11Q12 9 11 1Q8 -6 -3 -4Z", FORCE, 1.6)
    return move(crow() + f'<g transform="translate(9 67) rotate(14) scale(0.86)">{b}</g>', 5, 6, 0.93)


def locust():
    """La locusta dell'Apocalisse: corona d'oro, denti di leone, coda di scorpione."""
    o = line("M66 60Q92 62 93 38Q92 20 76 20", 9, INK) + tooth(80, 20, 20, -112, 6.4) + "".join(line(p, 1.9, GAP, cap="butt") for p in ("M80 55L84 65M88 50L97 53M89 38L98 37M85 27L91 20",))
    o += line("M34 64L26 80L17 82M46 68L42 86L33 90", 5) 
    o += fill("M28 44Q50 28 90 58Q70 78 40 70Q28 64 28 44Z", INK, 1.4) + "".join(cut(46 + k * 9, 66 + k * 0.6, 49 + k * 9, 73 - k, 2.2) for k in range(4))
    # le ali, e la zampa da salto
    o += fill("M36 44Q52 8 82 4Q78 34 46 54Z", INK, 1.8) + cut(44, 44, 74, 13, 2.8, -3) + cut(47, 48, 74, 24, 2.4, -2)
    o += fill("M50 66Q56 44 72 36L78 42Q74 58 58 74Z", INK, 1.8) + line("M74 40L83 88L94 95", 6, INK, 1.4) + "".join(tooth(*q) for q in ((78, 56, 9, 74, 2.6), (80, 67, 9, 74, 2.6), (82, 78, 9, 74, 2.6)))
    # il capo
    o += fill("M14 38Q30 30 40 44Q44 58 36 68Q26 76 14 72Q18 66 12 62Q4 56 8 48Z", INK, 1.8) + dot(24, 48, 5, GAP) + dot(23.4, 48.4, 2.4)
    o += fill("M11 61L30 58L27 69L15 70Z", GAP) + "".join(tooth(*q) for q in ((15, 60.4, 5.6, 178, 1.9), (20, 59.6, 5.6, 178, 1.9), (25, 58.8, 5.6, 178, 1.9), (18, 71, 5, 0, 1.9), (23, 70.6, 5, 0, 1.9)))
    c = fill("M-16 0L-19 -20L-9 -10L0 -25L9 -10L19 -20L16 0Z", FORCE, 1.6) + "".join(dot(*q, FORCE) for q in ((-19, -21, 2.8), (0, -26, 3), (19, -21, 2.8))) + cut(-13, -4, 13, -4, 1.7)
    return o + f'<g transform="translate(24 35) rotate(-12)">{c}</g>'


def merlons(x, y, w, base, c, edge):
    """Una cortina merlata: tre merli larghi `w`."""
    top = "".join(f"V{y}H{x + w * (2 * k + 1)}V{y + 11}" + (f"H{x + w * (2 * k + 2)}" if k < 2 else "") for k in range(3))
    return fill(f"M{x} {base}{top}V{base}Z", c, edge)


def wall():
    """La cortina merlata che esce dalla terra, e già ne spunta un'altra."""
    o = merlons(38, 4, 13, 90, FORCE, 0) + line("M38 27H104M75 39H104M75 51H104M75 63H104M75 75H104M90 27V39M96 39V51M87 51V63M96 63V75M58 15V27M71 15V27M90 15V27", 2.2, GAP, cap="butt")
    o += merlons(0, 26, 15, 90, INK, 3)
    o += "".join(line(f"M0 {y}H75", 2.1, GAP, cap="butt") for y in (46, 58, 70, 82))
    o += "".join(line(f"M{x} {y}V{y + 12}", 2.1, GAP, cap="butt") for y, xs in ((46, (12, 62)), (58, (22, 53)), (70, (11, 63)), (34, (15, 60))) for x in xs)
    o += fill("M29 44H46V73H29Z") + line("M37.5 47V70M30.5 56H44.5", 4.6, GAP, cap="butt")
    o += fill("M-6 101L-3 88L6 92L11 82L20 90L30 84L38 91L48 82L55 90L66 83L73 90L84 85L90 92L101 87L106 101Z", INK, 2.2)
    return o + cut(8, 96, 36, 95.6, 1.9) + cut(52, 96.4, 86, 95.6, 1.9)


def circle():
    """L'orante delle catacombe, a braccia alzate, dentro la gloria che lo guarisce."""
    o = "".join(tooth(*at(50, 50, 42, d), 12, d, 4.6, FORCE) for d in range(0, 360, 20))
    o += dot(50, 50, 45, FORCE) + dot(50, 50, 36, GAP) + "".join(cut(*at(50, 50, 40.4, d - 6), *at(50, 50, 40.4, d + 6), 1.5) for d in range(0, 360, 20))
    b = fill("M50 42Q60 42 62 50L69 86Q50 92 31 86L38 50Q40 42 50 42Z", INK, 1.2)
    for g in (lambda q: q, flip):
        # manica larga, e la mano aperta
        b += g(fill("M41 44L33 44L30 34L20 37Q19 57 38 61Z", INK, 1.2) + fill("M21.4 32Q18 25 19.6 17Q21 14 23 17L24 24L26.4 16.4Q29 15 29.4 18L28.6 25L31.6 23.6Q33.4 25 31 28L28 35L22 36Z", INK))
    b += cut(50, 54, 50, 86, 2.4) + cut(43, 58, 39.6, 84, 2) + cut(57, 58, 60.4, 84, 2)
    return o + move(b + dot(50, 30, 11.6, INK, 1.4) + face(50, 30.4, 0.88), 3.5, 3, 0.93)


def shield():
    """Lo scudo crociato, e le folgori che ne schizzano indietro."""
    side = bolt(((34, 40), (17, 24), (19, 35), (-4, 5)), 15) + bolt(((30, 72), (11, 61), (13, 71), (-6, 60)), 13)
    o = side + flip(side) + bolt(((48, 32), (41, 13), (57, 15), (50, -7)), 14)
    o += fill("M18 30Q34 34 50 25Q66 34 82 30Q86 78 50 102Q14 78 18 30Z", INK, 2.4)
    o += line("M23.4 35.4Q38 37 50 31Q62 37 76.6 35.4Q78 74 50 95.4Q22 74 23.4 35.4Z", 2, GAP)
    return o + fill("M43 38H57L53.6 55L71 50.6V65.4L53.6 61L57 86L50 91L43 86L46.4 61L29 65.4V50.6L46.4 55Z", GAP)


def lazarus():
    """Il cavaliere d'ossa delle danze macabre, col nimbo acceso e lo spadone dritto."""
    x = 40
    o = dot(x, 24, 26, FORCE) + "".join(cut(*at(x, 24, 17, d), *at(x, 24, 26, d), 2.8) for d in range(-120, 121, 30))
    # la gabbia: spina, costole, bacino
    o += fill(f"M{x - 4.6} 44H{x + 4.6}V88H{x - 4.6}Z", INK, 1.4)
    for s in (-1, 1):
        for y, w in ((54, 18), (64, 17), (74, 13)):
            o += line(f"M{x + s * 3} {y - 2}Q{x + s * (w + 5)} {y - 5} {x + s * w} {y + 7}", 5.6, INK, 1.1)
    o += fill(f"M{x - 21} 88Q{x} 80 {x + 21} 88L{x + 14} 101H{x - 14}Z", INK, 1.8) + dot(x - 9, 93, 3, GAP) + dot(x + 9, 93, 3, GAP)
    # braccia, e spalle fatte di resti altrui
    o += line("M12 56L7 74L20 86", 7.6, INK, 1.4) + dot(7.6, 74, 5.6, INK, 1) + line("M67 56L72 72L86 74", 7.6, INK, 1.4) + dot(71.6, 72.6, 5.6, INK, 1)
    o += fill("M-4 58Q-2 38 15 38Q28 40 27 53L20 60L11 56L4 64Z", INK, 1.8) + tooth(5, 44, 17, -34, 5) + tooth(16, 40, 14, -8, 4.6) + cut(3, 53, 20, 48, 2, -3)
    o += fill("M82 57Q81 40 66 38Q53 40 53 53L60 60L69 56L77 64Z", INK, 1.8) + tooth(66, 40, 13, 6, 4.6) + cut(76, 53, 60, 48, 2, 3)
    # il teschio
    o += fill(f"M{x} 4Q{x + 19} 4 {x + 19} 23Q{x + 19} 32 {x + 13} 36V47H{x - 13}V36Q{x - 19} 32 {x - 19} 23Q{x - 19} 4 {x} 4Z", INK, 1.8)
    o += "".join(fill(f"M{x + s * 3} 28Q{x + s * 3.6} 19.6 {x + s * 14} 20Q{x + s * 16.4} 30 {x + s * 9} 31.4Q{x + s * 4} 32 {x + s * 3} 28Z", GAP) for s in (-1, 1)) + tooth(x, 38.4, 7, 0, 2.8, GAP)
    o += line(f"M{x - 7.6} 40V47M{x - 2.6} 40.6V47M{x + 2.6} 40.6V47M{x + 7.6} 40V47", 1.9, GAP, cap="butt")
    # lo spadone
    o += fill("M88 -5L95.4 5L94 64H82L80.6 5Z", INK, 2) + line("M88 5V58", 2.6, GAP) + fill("M72 62Q88 67 104 62V69.6Q88 74 72 69.6Z", INK, 1.8)
    return o + line("M88 72V94", 6, INK, 1.4) + dot(88, 97, 5.6, INK, 1.4) + fill("M81 75H95Q97.6 81 95 87H81Q78.6 81 81 75Z", INK, 1.6) + line("M83 79H94M83 83H94", 1.6, GAP, cap="butt")


def blood():
    """Il cuore trafitto che si svuota nel calice: la loro vita passa a te."""
    o = fill("M50 24Q58 40 56 62H44Q42 40 50 24Z", FORCE)
    o += "".join(line(f"M{50 + s * 15} 34Q{50 + s * 13} 48 {50 + s * 9} 62", 4.6, FORCE) for s in (-1, 1))
    h = fill("M50 42Q18 26 21 9Q25 -5 38 -3Q47 -1 50 8Q53 -1 62 -3Q75 -5 79 9Q82 26 50 42Z", INK, 1.8) + cut(28, 14, 38, 26, 2.4, 3)
    h += fill("M37 13Q52 12 63 27Q47 27 37 13Z", FORCE, 2.2)
    o += h + "".join(dot(*q, FORCE) for q in ((22, 44, 3.2), (78, 44, 3.2), (17, 34, 2.2), (83, 34, 2.2)))
    o += fill("M20 56H80Q82 76 58 80L57 86Q70 89 74 101H26Q30 89 43 86L42 80Q18 76 20 56Z", INK, 2) + dot(50, 84.4, 7, INK, 1.4)
    o += '<ellipse cx="50" cy="57" rx="30" ry="6.6" fill="%s"/><ellipse cx="50" cy="57" rx="25" ry="4" fill="%s"/>' % (INK, FORCE)
    o += fill("M44 46H56V58H44Z", FORCE)
    return o + "".join(fill(f"M{x - 3} 76Q{x - 3} 69 {x} 67Q{x + 3} 69 {x + 3} 76Z", GAP) for x in (34, 45, 55, 66)) + line("M32 96H68", 1.9, GAP, cap="butt")


def gate():
    """La porta che dà su un altro posto: ne esci con le ali aperte, contro luce."""
    o = fill("M8 100V44Q12 12 50 -6Q88 12 92 44V100Z", INK, 2) + fill("M18 100V46Q22 20 50 6Q78 20 82 46V100Z", GAP) + fill("M20.4 100V46.6Q24 22 50 8.8Q76 22 79.6 46.6V100Z", FORCE)
    for x in (13, 87):
        o += "".join(line(f"M{x - 6} {y}H{x + 6}", 2, GAP, cap="butt") for y in (50, 63, 76, 89))
    b = ""
    for g in (lambda q: q, flip):
        # ala mezza chiusa, braccio, gamba
        b += g("".join(feather(41 - k * 3.4, 52 - k * 4, l, 10.5, d, 1.3) for k, (d, l) in enumerate(((-172, 36), (-170, 42), (-167, 43), (-162, 38)))))
        b += g(fill("M42 54Q32 50 27 36Q24 38 25 46Q28 58 42 64Z", INK, 1.2) + fill("M49 72L48 100H36L40 72Z", INK, 0.8) + line("M39 52L35 66L39 75", 6, INK, 1.2))
    b += fill("M36 47Q50 40 64 47L59 66L61 82Q50 86 39 82L41 66Z", INK, 1.4) + line("M41 66H59", 2, GAP, cap="butt") + cut(50, 68, 50, 83, 1.8)
    b += fill("M50 25Q59 25 59 34V40Q56 46 50 46Q44 46 41 40V34Q41 25 50 25Z", INK, 1.6) + line("M44.6 35.4H55.4M50 35.4V43", 2.4, GAP, cap="butt")
    b += '<ellipse cx="50" cy="19.4" rx="11" ry="3.6" fill="none" stroke="%s" stroke-width="3.2"/>' % INK
    return o + b + fill("M0 96H100V105H0Z", INK, 1.8)


def rush():
    """L'ariete: testa bassa, e dietro il vento."""
    o = "".join(tongue(x, y, l, w, -90 + d, k) for x, y, l, w, d, k in ((56, 14, 58, 16, 4, 0.25), (52, 39, 58, 17, 1, -0.22), (54, 65, 59, 17, -4, 0.25), (58, 88, 50, 14, -4, -0.25)))
    o += fill("M44 98Q34 60 48 30Q60 12 78 22L98 56Q102 66 94 72Q88 78 80 74L70 68Q66 84 72 100Z", INK, 2) + dot(50, 38, 16, GAP)
    o += dot(81, 42, 3.6, GAP) + line("M88 66L95 62", 2.4, GAP) + dot(94, 57, 1.7, GAP) + cut(70, 72, 86, 70, 1.8)
    # il corno, a spirale
    o += line("M72 20Q44 4 32 28Q24 54 46 62Q66 64 66 46Q62 34 51 40", 13.4, INK, 2.2)
    for x, y, d in ((62, 13.6, 12), (50, 12.4, -10), (39.6, 18.6, -46), (33, 30, -72), (32, 43, -100), (37.6, 54.6, -140), (49, 61, 174), (60.6, 57.4, 132)):
        (a, b), (e, f) = at(x, y, 5.4, d), at(x, y, 5.4, d + 180)
        o += line(f"M{a:.2f} {b:.2f}L{e:.2f} {f:.2f}", 2.2, GAP, cap="butt")
    return o + "".join(cut(*q, 2) for q in ((50, 74, 52, 92), (57, 72, 61, 92)))


def dive():
    """L'angelo che precipita a testa in giù, coi pugni avanti e il fuoco dietro."""
    o = "".join(tongue(x, 34, l, w, d, k, FORCE, 1.2) for x, l, w, d, k in ((40, 38, 13, -7, -0.2), (60, 38, 13, 7, 0.2), (50, 42, 14, 0, 0.2)))
    for g in (lambda q: q, flip):
        # ali tirate indietro, da falco: il braccio dell'ala davanti, le penne in su
        o += g("".join(feather(38 - k * 5.4, 58 - k * 1.6, l, 12.4, d, 1.4) for k, (d, l) in enumerate(((-3, 30), (-5, 38), (-7, 46), (-10, 53), (-14, 55)))))
        o += g(fill("M44 60Q30 62 10 45Q4 47 7 54Q22 72 44 70Z", INK, 1.6))
        o += g(fill("M49 38L48 17L45 9H40L41 18L42 38Z", INK, 1) + line("M41 62L35 74L39 88", 6.6, INK, 1.4) + fill("M34 87L44 86L45 94L40 97L34 94Z", INK, 1.2))
    o += fill("M42 32H58L60 46L65 62Q50 72 35 62L40 46Z", INK, 1.8) + line("M41 46H59", 2, GAP, cap="butt") + cut(50, 48, 50, 64, 2.4)
    o += fill("M50 89Q40 89 40 78V72Q43 65 50 65Q57 65 60 72V78Q60 89 50 89Z", INK, 1.8) + line("M44 77.4H56M50 77.4V68.6", 2.8, GAP, cap="butt")
    return o + "".join(shape(q, INK, 1) for q in (((-2, 104), (6, 94), (24, 98), (35, 104)), ((102, 104), (94, 94), (76, 98), (65, 104)), ((10, 86), (19, 82), (21, 90), (13, 92)), ((90, 86), (81, 82), (79, 90), (87, 92))))


def beast():
    """Una testa di mastino che azzanna verso destra, col collo che scende."""
    o = fill("M-4 101Q-9 62 5 42Q0 32 7 18L17 29Q27 21 38 25L61 31Q67 34 65 42L60 47L37 49L55 67Q54 74 45 74L29 70Q24 82 31 101Z", INK, 2)
    o += "".join(tooth(*q) for q in ((59, 44, 13, 176, 3), (50, 45, 9, 178, 2.4), (43, 46, 7, 178, 2), (50, 68, 12, -4, 2.8), (43, 60, 8, 8, 2.2)))
    return o + fill("M24 38Q30 30 39 33Q34 42 24 38Z", GAP) + dot(32, 36, 1.8) + cut(14, 58, 4, 94, 3.2, 5) + cut(22, 68, 17, 96, 2.6, 3) + line("M60 35.6L62 38", 2, GAP)


def tares():
    """La zizzania cresciuta in mezzo al branco: due bestie dello stesso sangue si azzannano."""
    o = line("M50 100V16", 4.4, FORCE) + tooth(50, 14, 18, 0, 5, FORCE)
    for s in (-1, 1):
        for y, l in ((18, 17), (31, 19), (44, 17)):
            o += f'<g transform="translate(50 {y + 8}) rotate({s * 36})">{fill(f"M0 0Q-7 {-l * 0.5} 0 {-l}Q7 {-l * 0.5} 0 0Z", FORCE)}</g>'
        o += line(f"M50 98Q{50 + s * 8} 84 {50 + s * 15} 82", 4, FORCE)
    b = f'<g transform="translate(-2 14) scale(0.85)">{beast()}</g>'
    return o + b + flip(b)


def palm():
    """Una mano aperta e alta, col foro nel palmo."""
    o = "".join(finger(a, b, x, y, w, w * 0.74, k) for (a, b), (x, y), w, k in (((39, 52), (30, 21), 9.8, -1), ((47, 50), (43.6, 11), 10.2, -0.6), ((55.4, 50), (57.6, 12), 10, 0.6), ((63, 53), (70.6, 23), 9, 1)))
    o += finger(38, 72, 15, 48, 12, 7.4, 3) + fill("M34 50Q50 45 67.6 50Q69 66 62 78L61 99H39L38 80Q33 68 34 50Z")
    o += "".join(line(f"M{x} 46V53", 1.8, GAP) for x in (43, 51.2, 59.4)) + cut(38, 77, 47, 62, 2.4, -4)
    return o


def stigmata():
    """Le mani forate: sanguina quella davanti, e s'aprono le altre."""
    side = f'<g transform="translate(-13 41) rotate(-15 50 60) scale(0.53)">{palm()}{fill("M51 55L60 67L51 85L42 67Z", FORCE, 3)}</g>'
    o = side + flip(side)
    o += f'<g stroke="{GAP}" stroke-width="4">{palm().replace(INK, GAP)}</g>' + palm()
    o += fill("M51 53L60 64L51 75L42 64Z", FORCE, 2.4) + dot(51, 64, 2.6, GAP)
    return o + "".join(fill(f"M{x} {y}Q{x + r * 1.5} {y + r * 2} {x} {y + r * 3}Q{x - r * 1.5} {y + r * 2} {x} {y}Z", FORCE, 1.6) for x, y, r in ((51, 78, 3.6), (51, 91, 3)))


# ogni segno col suo seme: gli stessi colpi di coltello a ogni ristampa, anche se cambia di posto
SIGNS = [
    (hand, 3), (star, 4), (pillar, 20), (spill, 21), (beam, 22), (rubble, 23), (wire, 24), (crows, 25), (locust, 26), (wall, 27), (circle, 28),
    (shield, 29), (lazarus, 30), (blood, 31), (organ, 9), (chariot, 10), (gate, 32), (rush, 33), (dive, 34), (tares, 35), (stigmata, 36),
]
# quanti segni per riga: lo stesso in `figure`, panel.wesl
WIDE = 7


def one(k):
    draw, seed = SIGNS[k]
    c = cell(draw)
    return [Image.merge("RGB", (*map(far, press(*c, seed, rich)), Image.new("L", (SIDE, SIDE)))) for rich in (True, False)]


if __name__ == "__main__":
    high = -(-len(SIGNS) // WIDE)
    sheet = Image.new("RGB", (SIDE * WIDE, SIDE * high * 2))
    with Pool() as pool:
        for k, both in enumerate(pool.imap(one, range(len(SIGNS)))):
            for half, i in enumerate(both):
                sheet.paste(i, (SIDE * (k % WIDE), SIDE * (k // WIDE + half * high)))
    sheet.save("assets/segni.png")
