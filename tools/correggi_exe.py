#!/usr/bin/env python3
"""Corregge l'exe di Windows dopo il link con mingw.

Il linker GNU mette nella tabella .reloc delle voci a 32 bit (HIGHLOW) sugli
offset delle variabili di thread. In un exe a 64 bit non devono esistere:
Windows vi somma l'indirizzo di caricamento e il gioco muore prima del main.
Le voci vengono annullate; l'exe finale viene ricontrollato.

Uso: correggi_exe.py ingresso.exe uscita.exe
"""
import struct
import sys


def apri(b):
    pe = struct.unpack_from("<I", b, 0x3C)[0]
    assert b[pe:pe + 4] == b"PE\0\0", "non è un exe"
    n, opt = struct.unpack_from("<H", b, pe + 6)[0], struct.unpack_from("<H", b, pe + 20)[0]
    o = pe + 24
    assert struct.unpack_from("<H", b, o)[0] == 0x20B, "non è un exe a 64 bit"
    sez = []
    for i in range(n):
        s = o + opt + 40 * i
        nome = b[s:s + 8].rstrip(b"\0").decode("latin1")
        vsz, va, rsz, raw = struct.unpack_from("<IIII", b, s + 8)
        sez.append((nome, va, max(vsz, rsz), raw))
    cartella = lambda i: struct.unpack_from("<II", b, o + 112 + 8 * i)

    def file(rva):
        for _, va, dim, raw in sez:
            if va <= rva < va + dim:
                return raw + rva - va
        raise ValueError(f"rva {rva:#x} fuori dalle sezioni")

    return o, sez, cartella, file


def voci(b):
    """(posizione nel file, tipo, rva) di ogni rilocazione."""
    _, _, cartella, file = apri(b)
    rva, dim = cartella(5)
    p = file(rva)
    fine = p + dim
    while p < fine:
        pagina, lung = struct.unpack_from("<II", b, p)
        assert lung >= 8, "blocco di rilocazioni rotto"
        for q in range(p + 8, p + lung, 2):
            e = struct.unpack_from("<H", b, q)[0]
            yield q, e >> 12, pagina + (e & 0xFFF)
        p += lung


def main():
    b = bytearray(open(sys.argv[1], "rb").read())
    o, sez, _, file = apri(b)
    tls = next((s[2] for s in sez if s[0] == ".tls"), 0)
    male = [(q, r) for q, t, r in voci(b) if t == 3]
    for q, r in male:
        # solo offset dentro .tls: qualunque altra cosa va capita, non annullata
        v = struct.unpack_from("<I", b, file(r))[0]
        assert v < tls, f"rilocazione a 32 bit inattesa: rva {r:#x} valore {v:#x}"
        struct.pack_into("<H", b, q, 0)
    struct.pack_into("<I", b, o + 64, 0)  # somma di controllo: non più valida, 0 = assente
    tipi = {}
    for _, t, _ in voci(b):
        tipi[t] = tipi.get(t, 0) + 1
    assert set(tipi) <= {0, 10}, f"tipi di rilocazione inattesi: {tipi}"
    open(sys.argv[2], "wb").write(b)
    print(f"annullate {len(male)} voci; rimaste per tipo: {tipi}")


main()
