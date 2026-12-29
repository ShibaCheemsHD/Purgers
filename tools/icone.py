#!/usr/bin/env python3
"""Disegna le icone di armi, luoghi, nemici e comandi in assets/icone.png, a un inchiostro solo.

Uso: python3 tools/icone.py   (servono le stesse cose di tools/segni.py)
Stessa mano dei segni dei miracoli, ma quasi tutte si vedono grandi come un'unghia: una sagoma sola, tagli larghi e
pochi. Le colonne sono nell'ordine di `CARVED` in src/view/icons.rs; la prima riga è con le ombre a tratti, per le
figure grandi, la seconda senza. Nel rosso il pieno, nel verde il contorno nero, più grosso in basso a destra.
"""
import cv2
import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt

from xilo import GAP, INK, N, U, at, cell, cut, dot, feather, fill, flip, line, move, press, tooth, turn

SIDE = 192


# ---- armi, come sono modellate in src/view/tools.rs
def boiler():
    """La Caldaia: serbatoio, canna forata, e la bocca a tromba."""
    o = line("M30 60L25 82", 11) + line("M37 60V72H48", 4)
    o += line("M20 40Q24 24 44 30L56 40", 4.4, INK, 1.4)
    o += fill("M2 40H14V62H2Z") + fill("M12 38Q14 33 22 33H42Q50 34 51 41V59Q50 67 42 68H22Q14 67 12 62Z", INK, 1.6)
    o += line("M22 34V67M41 34V67", 2.4, GAP, cap="butt")
    o += fill("M52 39H78V62H52Z", INK, 1.6) + "".join(line(f"M{x} 45V56", 3.4, GAP) for x in (58, 65, 72))
    o += fill("M79 41Q88 38 95 24H100V77H95Q88 63 79 60Z", INK, 1.6) + line("M94 30V71", 2.2, GAP)
    o += dot(30, 23, 7.5, INK, 1.4) + line("M30 23L33 19.5", 2, GAP)
    return turn(o, -16)


def punch():
    """Il Punzone: tamburo, canna tozza, e la punta d'acciaio in cima."""
    o = fill("M14 50L30 52L22 84Q12 88 6 80Z") + line("M14 62L22 64M11 72L19 74", 2.2, GAP)
    o += line("M33 58Q36 70 46 62", 4)
    o += fill("M10 38L20 32H68V44H72V58H30L12 54Z", INK, 1.4)
    o += fill("M26 34H46Q49 46 46 59H26Q23 46 26 34Z", INK, 2) + line("M30 41H43M30 47.5H43M30 54H43", 2.4, GAP)
    o += line("M52 42H68", 2.4, GAP) + fill("M72 36H77V60H72ZM79 38H83.5V58H79Z", INK, 1.2)
    o += fill("M85 38L104 48L85 58Z", INK, 1.4) + line("M88 45L96 48.5", 1.8, GAP)
    return turn(o, -12)


def scraper():
    """Il Raschiatoio: manico lungo, collare, lama larga."""
    o = line("M10 50H64", 6.4) + dot(8, 50, 6) + "".join(line(f"M{x} 46.6V53.4", 2, GAP, cap="butt") for x in (20, 25, 30, 35))
    o += fill("M58 43H70V57H58Z", INK, 1.6)
    o += fill("M71 42L82 22L92 16L95 50L92 84L82 78L71 58Z", INK, 1.6) + line("M87.5 24L89.5 50L87.5 76", 2.4, GAP)
    return turn(o, -45)


# ---- luoghi
def womb():
    """Grembo: la bocca dell'inferno delle miniature, una bestia che spalanca le fauci."""
    o = tooth(22, 24, 26, -42, 7) + tooth(8, 50, 14, -86, 6) + tooth(14, 74, 16, -118, 6)
    o += fill("M97 18Q90 6 78 12Q64 0 44 5Q18 10 9 34Q2 58 14 78Q28 98 56 98Q82 98 97 82L94 72Q76 80 60 76Q42 70 38 54Q42 40 60 38Q80 38 95 34Q100 27 97 18Z")
    o += "".join(tooth(*q) for q in ((60, 36, 17, 184, 5.4), (74, 36, 20, 180, 5.4), (89, 33, 17, 176, 5), (62, 78, 16, -2, 5.4), (76, 79, 19, 2, 5.4), (90, 76, 16, 6, 5)))
    return o + fill("M34 28Q46 12 60 24Q48 36 34 28Z", GAP) + dot(47, 25, 4)


def ossuary():
    """Ossario: la gabbia di costole."""
    o = ""
    for g in (lambda q: q, flip):
        o += g("".join(line(p, 7.4) for p in ("M48 20Q18 16 14 40", "M48 37Q12 34 9 62", "M48 54Q18 52 15 80", "M48 71Q30 70 27 91")))
    return o + "".join(fill(f"M42 {y}L50 {y - 5}L58 {y}L56 {y + 10}H44Z", INK, 1.8) for y in (12, 28, 44, 60, 76))


def crypt():
    """Cripta: l'arco a punta, e il teschio dentro."""
    o = fill("M10 94V48Q12 20 50 2Q88 20 90 48V94H76V50Q74 30 50 18Q26 30 24 50V94Z") + fill("M4 90H30V99H4ZM70 90H96V99H70Z", INK, 1.6)
    o += fill("M50 38Q70 38 70 57Q70 68 62 72V84H38V72Q30 68 30 57Q30 38 50 38Z")
    return o + dot(41.5, 58, 5.6, GAP) + dot(58.5, 58, 5.6, GAP) + tooth(50, 73, 7, 0, 3, GAP) + line("M46 78V85M54 78V85", 2.4, GAP, cap="butt")


def lift():
    """Il montacarichi: la gabbia appesa alle catene, e si va su."""
    o = line("M50 0V10M50 10L16 36M50 10L84 36", 5) + dot(50, 10, 7) + dot(50, 10, 2.6, GAP) + fill("M8 34H92V44H8Z", INK, 1.6)
    o += fill("M12 42H21V88H12ZM79 42H88V88H79Z") + fill("M6 86H94V98H6Z", INK, 1.6)
    return o + fill("M50 48L70 66H57V83H43V66H30Z", INK)


def site():
    """Da vedere: l'occhio nella losanga."""
    o = fill("M50 2L98 50L50 98L2 50Z") + fill("M18 50Q50 20 82 50Q50 80 18 50Z", GAP)
    return o + dot(50, 50, 12)


def me():
    """Chi gioca: la punta di lancia."""
    return fill("M50 1L88 96L50 74L12 96Z") + cut(50, 18, 50, 72, 5)


def crate():
    """La cassa di colpi: un forziere ferrato."""
    o = fill("M6 44V34Q8 16 26 16H74Q92 16 94 34V44Z") + fill("M6 48H94V90H6Z")
    o += line("M26 14V44M26 48V92M74 14V44M74 48V92", 4, GAP, cap="butt")
    return o + fill("M40 38H60V62Q50 70 40 62Z", INK, 3.4) + dot(50, 51, 4.4, GAP)


def drop():
    """La stazione che scende: la cassa appesa a un'aureola."""
    o = '<ellipse cx="50" cy="14" rx="36" ry="10" fill="none" stroke="%s" stroke-width="7"/>' % INK
    o += line("M17 18L22 48M83 18L78 48", 5) + fill("M10 46H90V98H10Z", INK, 2)
    return o + line("M10 59H90", 4, GAP, cap="butt") + line("M50 64V93M37 75H63", 6.5, GAP, cap="butt")


# ---- nemici
def flayed():
    """Lo Scorticato di fronte: la bocca, e le ossa su cui cammina."""
    o = ""
    for g in (lambda q: q, flip):
        o += g(line("M36 54L25 86", 5.6) + line("M34 42L14 24", 9) + fill("M2 18L18 16L25 34L20 46L24 52L19 62L15 97L7 62L1 56L6 48L0 38Z", INK, 1.6))
        o += g(tooth(38, 34, 20, -16, 5))
    o += tooth(50, 32, 24, 0, 5.4) + fill("M28 38Q50 22 72 38L74 56Q64 76 50 77Q36 76 26 56Z", INK, 1.2)
    o += fill("M31 51Q50 44 69 51Q63 70 50 70Q37 70 31 51Z", GAP)
    return o + "".join(tooth(x, 49, 12, 180, 3.2) for x in (38, 46, 54, 62)) + "".join(tooth(x, 70, 10, 0, 3) for x in (42, 50, 58))


def flea():
    """La Pulce di profilo: cresta, zanne, e le zampe piegate per saltare."""
    o = line("M58 52L72 30", 7) + fill("M67 22L79 24L80 97L70 60Z", INK, 1.4)
    o += line("M62 50L86 20", 8, INK, 1.4) + fill("M80 10L94 14L103 90L89 52Z", INK, 1.4)
    o += line("M40 60L27 58", 7) + fill("M32 52L20 50L15 97L29 70Z", INK, 1.4)
    o += "".join(tooth(*q) for q in ((26, 28, 22, -34, 5), (38, 21, 23, -14, 5), (50, 21, 22, 8, 5), (61, 26, 18, 26, 4.6)))
    o += fill("M8 44Q14 20 40 18Q66 18 70 40Q70 62 50 66Q36 67 28 58Q20 54 8 44Z", INK, 1.2)
    o += fill("M4 42L18 49L6 66ZM18 50L29 57L18 72Z", INK, 1.2)
    return o + dot(23, 39, 3.4, GAP) + cut(34, 30, 36, 56, 3.4, -5) + cut(46, 27, 49, 58, 3.4, -5) + cut(57, 29, 59, 52, 3, -4)


def hoarder():
    """Il Rigattiere: la schiena di macerie, e i pugni a terra."""
    o = tooth(20, 30, 20, -34, 6) + tooth(80, 30, 20, 34, 6)
    o += turn(fill("M20 10H46V36H20Z"), -16, 33, 23) + turn(fill("M54 8H80V34H54Z", INK, 1.8), 13, 67, 21)
    for g in (lambda q: q, flip):
        o += g(line("M22 46L15 72", 19, INK, 1.4) + fill("M2 72H28L30 90Q28 97 20 97H8Q0 96 1 88Z", INK, 2) + line("M10 86V97M19 86V97", 2.6, GAP, cap="butt"))
    o += fill("M18 44Q22 24 50 24Q78 24 82 44L72 72Q62 82 50 82Q38 82 28 72Z", INK, 1.8)
    o += line("M36 47L45 51M64 47L55 51", 4.2, GAP)
    return o + fill("M35 60H65L60 72H40Z", GAP) + "".join(tooth(x, 59, 9, 180, 3) for x in (41, 50, 59))


def portal():
    """Il Portale: l'anello di carne e spuntoni, col vortice."""
    o = "".join(tooth(*at(50, 48, 34, d), 16, d, 5.4) for d in range(-112, 113, 32))
    o += line("M26 72L18 96M74 72L82 96", 10) + dot(50, 48, 37) + dot(50, 48, 26, GAP)
    return o + line("M50 48Q56 40 61 49Q61 62 48 62Q35 60 36 45Q40 32 53 33", 5.4)


# ---- chi gioca
def spare():
    """Un ricambio: l'angelo di riserva, elmo e aureola."""
    o = '<ellipse cx="50" cy="13" rx="25" ry="8.5" fill="none" stroke="%s" stroke-width="6"/>' % INK
    for g in (lambda q: q, flip):
        o += g(fill("M40 66Q24 58 8 34Q0 56 6 76Q12 92 26 98H40Z") + line("M10 56L30 74M12 74L30 86", 2.6, GAP))
    o += fill("M28 99Q28 72 50 70Q72 72 72 99Z", INK, 2) + fill("M50 24Q70 25 70 46V60Q64 72 50 72Q36 72 30 60V46Q30 25 50 24Z", INK, 2.4)
    return o + line("M36 47H64M50 47V64", 5.4, GAP, cap="butt")


def wing():
    """Il colpo d'ala."""
    f = ((176, 62), (167, 70), (157, 76), (147, 80), (137, 82), (126, 82), (114, 78))
    o = "".join(feather(15 + k * 5.4, 34 - k * 3.4, long, 15, d, 1.9) for k, (d, long) in enumerate(f))
    o += "".join(feather(16 + k * 7, 30 - k * 3.6, 34, 14, d, 1.9) for k, d in enumerate((172, 156, 140, 122)))
    o += fill("M3 46Q0 18 16 8Q34 -2 58 4Q66 8 62 15Q42 14 30 24Q20 34 16 48Q8 54 3 46Z", INK, 1.9)
    return move(o, 0, 4, 0.9)


# ---- comandi
def check():
    return fill("M3 54L18 42L38 66L82 10L97 20L40 95Z")


def mouse(left):
    o = fill("M50 1Q86 2 86 42V62Q84 99 50 99Q16 99 14 62V42Q14 2 50 1Z") + fill("M50 11Q76 12 76 42V62Q74 89 50 89Q26 89 24 62V42Q24 12 50 11Z", GAP)
    o += line("M20 48H80M50 10V48", 6, INK, cap="butt")
    b = fill("M47 6V45H20V38Q22 10 47 6Z")
    return o + (b if left else flip(b))


def clock():
    """La clessidra."""
    o = fill("M12 2H88V15H12ZM12 85H88V98H12Z") + fill("M20 18H80Q80 40 58 50Q80 60 80 82H20Q20 60 42 50Q20 40 20 18Z")
    return o + fill("M30 21H70Q68 28 62 33H38Q32 28 30 21Z", GAP) + fill("M50 56L36 66Q31 71 30 79H34Q50 62 66 79H70Q69 71 64 66Z", GAP)


def beast():
    """La Prima Bozza: di profilo, il dorso con gli spuntoni, il teschio basso, le zampe a colonna."""
    o = "".join(tooth(*q) for q in ((33, 36, 24, -16, 7), (47, 30, 27, -5, 8), (61, 30, 26, 7, 8), (75, 38, 22, 22, 7)))
    o += fill("M84 44Q96 52 100 72Q90 62 80 62Z")
    o += fill("M24 46Q34 24 54 25Q78 26 86 48Q89 60 84 66H28Q20 58 24 46Z", INK, 1.6)
    for x in (30, 50, 72):
        o += fill(f"M{x} 58H{x + 13}L{x + 11} 80L{x + 15} 90H{x - 3}L{x + 1} 80Z", INK, 1.6)
    o += fill("M30 40Q14 38 4 52L0 62L8 64L10 70L16 66L20 71L26 65Q34 60 34 50Z", INK, 1.8)
    o += dot(17, 52, 4.2, GAP) + line("M6 62L24 60", 1.8, GAP)
    return o + "".join(line(p, 2.6, GAP) for p in ("M42 34Q38 46 42 58", "M54 31Q51 45 54 58", "M66 33Q65 46 67 58"))


CARVED = [
    crate, drop, boiler, punch, scraper, womb, ossuary, crypt, lift, site, me, flayed, flea, hoarder, portal, spare,
    wing, check, lambda: mouse(True), lambda: mouse(False), clock, beast,
]


def fit(m):
    """Ogni figura riempie la sua casella, e lascia intorno il posto per il contorno."""
    ys, xs = np.where(m)
    part = m[ys.min():ys.max() + 1, xs.min():xs.max() + 1].astype("u1") * 255
    k = (N - 15 * U) / max(part.shape)
    part = cv2.resize(part, None, fx=k, fy=k, interpolation=cv2.INTER_CUBIC) > 127
    o, (h, w) = np.zeros_like(m), part.shape
    y, x = int((N - h) / 2 - U), int((N - w) / 2 - U)
    o[y:y + h, x:x + w] = part
    return o


def plate(m):
    """Il pieno, e il nero che gli sta attorno: doppio in basso a destra."""
    down = np.zeros_like(m)
    x, y = int(2.4 * U), int(2.9 * U)
    down[y:, x:] = m[:-y, :-x]
    rim = (distance_transform_edt(~m) < 3.7 * U) | (distance_transform_edt(~down) < 3.7 * U)
    small = lambda a: Image.fromarray(cv2.resize((a * 255).astype("u1"), (SIDE, SIDE), interpolation=cv2.INTER_AREA))
    return Image.merge("RGB", (small(m), small(rim), Image.new("L", (SIDE, SIDE))))


if __name__ == "__main__":
    sheet = Image.new("RGB", (SIDE * len(CARVED), SIDE * 2))
    for k, draw in enumerate(CARVED):
        body, none = cell(lambda: move(draw(), 6, 6, 0.88))
        for row, rich in enumerate((True, False)):
            sheet.paste(plate(press(fit(body), none, k + 41, rich, False)[0]), (SIDE * k, SIDE * row))
    sheet.save("assets/icone.png")
