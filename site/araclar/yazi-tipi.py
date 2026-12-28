#!/usr/bin/env python3
"""Sistemin 8x8 yazı tipini web yazı tipine, fare imlecini favicon'a çevirir.

Çıktılar depoda durur; yalnız FontStd.HC ya da imleç değişince çalıştır:
  pip install fonttools brotli && python3 araclar/yazi-tipi.py
"""
import pathlib, re
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

SITE = pathlib.Path(__file__).resolve().parent.parent
KOK = SITE.parent
PX = 128  # 8 piksel = 1024 birim = 1 em

font = b""
for satir in (KOK / "kernel/assets/FontStd.HC").read_bytes().split(b"\n"):
    if satir.startswith(b"0x"):
        for n in satir.split(b"//")[0].split(b","):
            if n.strip():
                font += int(n, 16).to_bytes(8, "little")
assert len(font) == 2048
tr = (KOK / "kernel/build.rs").read_text().split("const TR:")[1].split("];\n")[0]
tr = bytes(int(x, 16) for x in re.findall(r"0x([0-9A-F]{2})", tr))
assert len(tr) == 48
font = font[: 0xA0 * 8] + tr + font[0xA0 * 8 + 48 :]

gfx = (KOK / "kernel/src/gfx.rs").read_text()
ust = re.search(r'const HIGH: &str = "(.*?)";', gfx)[1]
kod = {chr(c): c for c in range(32, 127)} | {h: 0x80 + i for i, h in enumerate(ust)}
kod["’"] = kod["'"]


def ciz(g):
    pen = TTGlyphPen(None)
    for r in range(8):
        b, x = font[g * 8 + r], 0
        while x < 8:
            if not b >> x & 1:
                x += 1
                continue
            x0 = x
            while x < 8 and b >> x & 1:
                x += 1
            ust_, alt = (7 - r) * PX, (6 - r) * PX
            pen.moveTo((x0 * PX, alt))
            for p in ((x0 * PX, ust_), (x * PX, ust_), (x * PX, alt)):
                pen.lineTo(p)
            pen.closePath()
    return pen.glyph()


adlar, cmap, glifler = [".notdef"], {}, {".notdef": ciz(ord("?"))}
for h, g in kod.items():
    ad = f"g{g:02X}"
    if ad not in glifler:
        adlar.append(ad)
        glifler[ad] = ciz(g)
    cmap[ord(h)] = ad
cmap[0xA0] = "g20"
fb = FontBuilder(8 * PX, isTTF=True)
fb.setupGlyphOrder(adlar)
fb.setupCharacterMap(cmap)
fb.setupGlyf(glifler)
fb.setupHorizontalMetrics({a: (8 * PX, getattr(glifler[a], "xMin", 0) or 0) for a in adlar})
fb.setupHorizontalHeader(ascent=7 * PX, descent=-PX)
fb.setupNameTable({"familyName": "Katharsis Sistem", "styleName": "Regular"})
fb.setupOS2(sTypoAscender=7 * PX, sTypoDescender=-PX, usWinAscent=7 * PX, usWinDescent=PX, sxHeight=5 * PX, sCapHeight=7 * PX)
fb.setupPost(isFixedPitch=1)
fb.font.flavor = "woff2"
fb.save(SITE / "src/fonts/katharsis-sistem.woff2")

# İmleç: Alihan'ın çizdiği P.
satirlar = re.findall(r'b"([a-f ]{14})"', gfx.split("const POINTER:")[1].split("\n];")[0])
renk = re.findall(r"0x([0-9A-F]{6})", gfx.split("const POINTER_PAL")[1].split(";\n")[0])
kare = "".join(
    f'<path fill="#{renk[ord(c) - 97]}" d="M{x + 1} {y}h1v1h-1z"/>'
    for y, s in enumerate(satirlar) for x, c in enumerate(s) if c != " "
)
assert len(satirlar) == 16
(SITE / "public/favicon.svg").write_text(
    f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" shape-rendering="crispEdges">{kare}</svg>\n')
