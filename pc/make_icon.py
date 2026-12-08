"""Génère l'icône d'OpenDeck (pc/assets/opendeck.ico + opendeck.png) : grille 3×3 de touches, mêmes couleurs que le logo animé."""
import os
from PIL import Image, ImageDraw

COLORS = ["#4fc3c7", "#5fb2d6", "#6ea0e4", "#5fb2d6", "#ffffff", "#7d8ef0", "#6ea0e4", "#7d8ef0", "#8b5cf6"]
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "assets")


def draw(size):
    k = 4                                  # suréchantillonnage pour des bords nets
    S = size * k
    im = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle([0, 0, S - 1, S - 1], radius=int(S * .24), fill="#111a24")
    pad, gap = S * .14, S * .065
    cell = (S - 2 * pad - 2 * gap) / 3
    for i, c in enumerate(COLORS):
        x, y = pad + (i % 3) * (cell + gap), pad + (i // 3) * (cell + gap)
        d.rounded_rectangle([x, y, x + cell, y + cell], radius=max(1, int(cell * .24)), fill=c)
    return im.resize((size, size), Image.LANCZOS)


os.makedirs(OUT, exist_ok=True)
big = draw(256)
big.save(os.path.join(OUT, "opendeck.png"))
big.save(os.path.join(OUT, "opendeck.ico"), sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
print("ok", OUT)
