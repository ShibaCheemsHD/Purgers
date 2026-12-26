#!/usr/bin/env python3
"""Disegna i segni dei miracoli in assets/segni.png: xilografie medievali a due inchiostri.

Uso: python3 tools/segni.py   (servono numpy, scipy, pillow, cairosvg e opencv-python-headless)
Regola: ogni miracolo ha il soggetto con cui lo si dipingeva davvero (la mano di Dio dalla nube, la fonte della vita,
il serafino a sei ali). L'arancio è solo la forza che agisce. Prima si disegna pulito, in caselle da 100x100 più 6 di
margine; poi `press` lo intaglia e lo stampa: bordi a colpi di coltello, ombre a tratti, secondo inchiostro fuori posto.
Nell'immagine la sagoma sta nel rosso e la forza nel verde, come distanza dal bordo; le colonne sono nell'ordine di
`CARDS` in src/sim/deck.rs, la prima riga è per le figure grandi, la seconda, senza tratti, per quelle piccole.
"""
import math

from PIL import Image

from xilo import FORCE, GAP, INK, SIDE, at, cell, cut, dot, face, far, feather, fill, flip, line, move, press, ray, tongue, turn


# ---- i nove soggetti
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


def jericho():
    """La tromba lunga col pennone, e la torre merlata che si spacca."""
    o = ""
    for r, w in ((12, 4.2), (20.5, 4.6)):
        (a, b), (e, f) = at(38, 43, r, 66), at(38, 43, r, 150)
        o += line(f"M{a:.2f} {b:.2f}A{r} {r} 0 0 1 {e:.2f} {f:.2f}", w, FORCE)
    # tromba: canna, nodi, campana, e il pennone appeso
    t = fill("M-4 -2.4H30Q41 -3 47 -11V11Q41 3 30 2.4H-4Z") + line("M43.2 -7V7", 1.8, GAP, cap="butt")
    t += "".join(fill(f"M{x} -4.6h4.4v9.2h-4.4Z", INK, 1.2) for x in (-6, 9, 25))
    o += f'<g transform="translate(4 22) rotate(21)">{t}</g>'
    p = "M9 32L28 39V74L22 68L16.5 73L9 64Z"
    o += fill(p, INK, 1.4) + line("M18.5 41V62M12.5 48L24.5 52.5", 2.8, GAP, cap="butt")
    # torre: sotto resta in piedi, sopra si ribalta
    low = "M63 94V58L70 62L76 55L83 61L93 54V94H97V99H59V94Z"
    o += fill(low, INK, 1.5) + fill("M74 94V80Q74 74 78 71Q82 74 82 80V94Z", GAP)
    o += "".join(line(q, 2, GAP, cap="butt") for q in ("M63 70H71", "M85 68H94", "M63 78H71", "M85 77H94", "M63 86H71", "M85 86H94", "M67 70V78", "M89.5 68V77", "M66.5 86V94", "M90 86V94"))
    up = fill("M60 12H67V18H73V12H81V18H87V12H94V27H91V52L83 58L76 51L70 58L63 53V27H60Z", INK, 1.8)
    up += line("M63 27.5H91", 2.2, GAP, cap="butt") + fill("M74 46V38Q74 34 77 32Q80 34 80 38V46Z", GAP)
    up += line("M63 35H71M83 34H91M63 43H72M82 43H91M67 27V35M87 34V43M67.5 43V52", 1.9, GAP, cap="butt")
    return o + turn(up, 13, 93, 54) + fill("M52 78L57 74L60 80L55 84Z") + fill("M46 91L52 88L55 95L48 98Z")


def ark():
    """L'arca dei manoscritti: scafo a fasciame, casa col tetto a scaglie, e la prua che si pianta."""
    s = fill("M33 40V22L50 8L67 22V40Z", INK) + line("M31.5 22.5L50 8L68.5 22.5", 3.6, INK, 1.4)
    s += line("M50 0V7", 3) + line("M46.5 3H53.5", 2.6)
    s += "".join(fill(f"M{x} 38V31Q{x} 27 {x + 3} 25Q{x + 6} 27 {x + 6} 31V38Z", GAP) for x in (37.5, 47, 56.5))
    s += line("M43 18.5H57", 2, GAP, cap="butt") + line("M35 39.5H65", 1.6, GAP, cap="butt")
    hull = "M4 22Q2 14 9 12Q15 12 14 18Q12 20 11 18Q8 24 17 36Q22 41 30 41H70Q78 41 83 36Q92 24 89 18Q88 20 86 18Q85 12 91 12Q98 14 96 22Q95 52 74 66Q62 72 50 72Q38 72 26 66Q5 52 4 22Z"
    s += fill(hull, INK, 1.6)
    s += line("M10 38Q22 50 36 50H64Q78 50 90 38", 2.2, GAP) + line("M15 51Q27 60 40 60H60Q73 60 85 51", 2.2, GAP)
    s += line("M27 50.5V60M46 50.5V60M66 50.5V60M36 60.5V68M56 60.5V70M18 41V51M82 41V51", 1.4, GAP, cap="butt")
    s += "".join(dot(x, y, 1.5, GAP) for x, y in ((26, 45), (42, 45.6), (58, 45.6), (74, 45)))
    o = "".join(tongue(x, y, l, w, d, k) for x, y, l, w, d, k in ((64, 88, 34, 13, 38, 0.35), (77, 91, 27, 11, 62, 0.3), (3, 80, 24, 9, -4, -0.1)))
    o += f'<g transform="translate(9 4) rotate(-42 50 50) scale(0.95)">{s}</g>'
    # la terra che si alza attorno alla prua
    o += fill("M0 99V84Q6 76 13 80Q20 73 28 79Q35 74 42 80Q50 77 55 85Q64 81 71 88Q84 84 100 90V99Z", INK, 2)
    return o + cut(7, 90, 34, 89, 2.2, 1.5) + cut(48, 94, 84, 94.5, 1.8, -1)


def spring():
    """Fons vitae: la fontana a due vasche con la croce in cima, e l'acqua che ricade."""
    o = ""
    for g in (lambda q: q, flip):
        j = line("M47 25Q26 15 22 37", 4.6, FORCE) + line("M31 46Q13 36 10 66", 5.2, FORCE) + line("M37 50Q25 47 23 66", 4.4, FORCE) + cut(12.4, 62, 25, 43.4, 1.1, -5) + cut(24.6, 63, 33, 50.6, 1.0, -3) + cut(24, 34, 40, 22.6, 1.0, -5)
        o += g(j)
    # croce patente
    o += fill("M46.5 0H53.5L52 6.2L58.5 4.7V11.3L52 9.8L53 17H47L48 9.8L41.5 11.3V4.7L48 6.2Z")
    o += fill("M45 18H55L53.5 24V34H46.5V24Z", INK)
    # vasca alta
    o += fill("M28 32H72L70 37Q64 47 54 48L55 66H45L46 48Q36 47 30 37Z", INK, 1.5) + line("M32 37.6H68", 2, GAP, cap="butt")
    o += dot(50, 54.5, 9.6, INK, 1.3) + face(50, 53.8, 0.76)
    # vasca bassa, ad archetti
    o += fill("M4 63H96V70H92L88 91H95V99H5V91H12L8 70H4Z", INK, 1.6) + line("M8.5 71H91.5", 2, GAP, cap="butt")
    for x in (19.5, 34.75, 50, 65.25, 80.5):
        o += fill(f"M{x - 4.4} 90V82Q{x - 4.4} 77 {x} 74.4Q{x + 4.4} 77 {x + 4.4} 82V90Z", GAP)
    return o + line("M10 93.6H90", 1.8, GAP, cap="butt")


def lazarus():
    """Lazzaro in piedi nel sepolcro, fasciato, col nimbo acceso: sta per uscirne."""
    o = fill("M10 99V42Q12 14 50 0Q88 14 90 42V99H78V44Q76 24 50 13Q24 24 22 44V99Z")
    for d in (-72, -46, -20, 20, 46, 72):
        (a, b), (e, f) = at(50, 42, 29, d), at(50, 42, 47, d)
        o += line(f"M{a:.2f} {b:.2f}L{e:.2f} {f:.2f}", 1.9, GAP, cap="butt")
    o += line("M10 60H22M10 78H22M78 60H90M78 78H90", 1.9, GAP, cap="butt")
    # il nimbo, coi raggi incisi
    o += dot(50, 34, 21.5, FORCE, 1.4)
    o += "".join(cut(*at(50, 34, 14.5, d), *at(50, 34, 21, d), 2.6) for d in range(-112, 113, 28))
    # il corpo nel sudario, e il volto scoperto
    o += fill("M50 19.5Q62.5 19.5 62.5 33Q62 42 58 46.5Q67 49 66.5 62Q66 80 59 99H41Q34 80 33.5 62Q33 49 42 46.5Q38 42 37.5 33Q37.5 19.5 50 19.5Z", INK, 1.8)
    o += face(50, 34, 0.98)
    o += line("M36 53L60 97M35 66L52 98M45 47.5L66 82", 2.1, GAP, cap="butt") + line("M64 53L40 97M65 66L48 98M55 47.5L34 82", 2.1, GAP, cap="butt")
    return o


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


def cherub():
    """Il serafino: sei ali, due in alto, due aperte, due a coprire il corpo, e il volto nel nimbo."""
    side = ""
    # ali aperte
    for k, (d, l) in enumerate(((-128, 34), (-114, 41), (-100, 46), (-86, 48))):
        side += feather(44 - k * 1.0, 53 - k * 1.8, l, 13, d)
    # ali basse
    for d, l in ((-158, 40), (-170, 46), (-182, 48)):
        side += feather(47, 58, l, 13, d)
    # ali alte
    for d, l in ((-58, 40), (-44, 48), (-30, 53), (-16, 52)):
        side += feather(46, 48, l, 13, d)
    o = side + flip(side)
    for g in (lambda q: q, flip):
        e = ""
        for ex, ey in ((20, 47), (28, 21), (38.5, 85)):
            e += fill(f"M{ex - 5.6} {ey}Q{ex} {ey - 6.4} {ex + 5.6} {ey}Q{ex} {ey + 6.4} {ex - 5.6} {ey}Z", GAP) + dot(ex, ey, 2.5, FORCE)
        o += g(e)
    o += dot(50, 45, 21, GAP) + dot(50, 45, 19.6, FORCE) + dot(50, 45, 15.8, GAP)
    # i capelli a boccoli attorno al volto
    o += "".join(dot(*at(50, 45, 10.8, d), 3.7) for d in range(-115, 116, 23)) + dot(50, 45, 10.5)
    o += "".join(dot(*at(50, 45, 11.6, d), 1.15, GAP) for d in range(-115, 116, 23)) + face(50, 46, 0.98)
    return move(o, 3, 1, 0.94)


SIGNS = [hand, star, jericho, ark, spring, lazarus, organ, chariot, cherub]


if __name__ == "__main__":
    sheet = Image.new("RGB", (SIDE * len(SIGNS), SIDE * 2))
    for k, draw in enumerate(SIGNS):
        for row, rich in enumerate((True, False)):
            a, b = press(*cell(draw), k + 3, rich)
            sheet.paste(Image.merge("RGB", (far(a), far(b), Image.new("L", (SIDE, SIDE)))), (SIDE * k, SIDE * row))
    sheet.save("assets/segni.png")
