#!/usr/bin/env python3
"""Draws assets/icon-1024.png: the mark of the «Apuntes» guides, a microchip seen in 3D with
the rune Jera on it, in white on the control-engineering blue (#1f4fd1). Same geometry as the
drawing in the guides' index and as the one the app paints (apps/jerasim/src/logo.rs).
Needs Pillow. Run from the repository root: python3 packaging/icon/make_icon.py"""
import math
from PIL import Image, ImageDraw, ImageFilter

S = 3  # supersampling
N = 1024 * S
K = N / 394  # the chip takes about six tenths of the width, as in the guides' icon
BLUE, WHITE, BLACK = (0x1F, 0x4F, 0xD1), (255, 255, 255), (0, 0, 0)


def P(x, y):
    return (N / 2 + x * K, N / 2 + y * K)


def mix(a, b, t):
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3))


img = Image.new("RGB", (N, N), BLUE)
# The glow under the chip.
glow = Image.new("L", (N, N), 0)
ImageDraw.Draw(glow).ellipse([*P(-120, -38), *P(120, 118)], fill=120)
glow = glow.filter(ImageFilter.GaussianBlur(26 * K))
img.paste(Image.new("RGB", (N, N), WHITE), (0, 0), glow)
d = ImageDraw.Draw(img)


def poly(pts, fill, width):
    pts = [P(*p) for p in pts]
    d.polygon(pts, fill=fill)
    d.line(pts + [pts[0]], fill=WHITE, width=round(width * K), joint="curve")


# Legs.
for i in range(5):
    x, y = 109.1 - 24.25 * i, 31 + 14 * i
    for s in (-1, 1):
        d.line([P(s * x, y), P(s * (x + 13.9), y + 8)], fill=WHITE, width=round(4 * K))
# Body: two sides and the top; then the raised die, black, with the rune.
poly([(-121.2, 14), (0, 84), (0, 100), (-121.2, 30)], mix(BLUE, WHITE, 0.25), 3)
poly([(121.2, 14), (0, 84), (0, 100), (121.2, 30)], mix(BLUE, WHITE, 0.45), 3)
poly([(0, -56), (121.2, 14), (0, 84), (-121.2, 14)], BLUE, 3)
poly([(-95.3, 11), (0, 66), (0, 69), (-95.3, 14)], mix(BLUE, WHITE, 0.45), 1.5)
poly([(95.3, 11), (0, 66), (0, 69), (95.3, 14)], mix(BLUE, WHITE, 0.45), 1.5)
poly([(0, -44), (95.3, 11), (0, 66), (-95.3, 11)], BLACK, 1.5)


def iso(x, y):
    x, y = x * 0.265, y * 0.265
    return (0.866 * x - 0.866 * y, 0.5 * x + 0.5 * y + 11)


def stroke(p0, p1, p2, w=30):
    def normal(a, b):
        dx, dy = b[0] - a[0], b[1] - a[1]
        n = math.hypot(dx, dy)
        return (-dy / n, dx / n)

    n1, n2 = normal(p0, p1), normal(p1, p2)
    k = w / (1 + n1[0] * n2[0] + n1[1] * n2[1])
    m = ((n1[0] + n2[0]) * k, (n1[1] + n2[1]) * k)
    a = [(p0[0] + n1[0] * w, p0[1] + n1[1] * w), (p1[0] + m[0], p1[1] + m[1]), (p1[0] - m[0], p1[1] - m[1]), (p0[0] - n1[0] * w, p0[1] - n1[1] * w)]
    b = [(p1[0] + m[0], p1[1] + m[1]), (p2[0] + n2[0] * w, p2[1] + n2[1] * w), (p2[0] - n2[0] * w, p2[1] - n2[1] * w), (p1[0] - m[0], p1[1] - m[1])]
    for q in (a, b):
        d.polygon([P(*iso(*p)) for p in q], fill=WHITE)


stroke((18, 191), (122, 64), (47, -65))
stroke((-18, -191), (-122, -64), (-47, 65))

img.resize((1024, 1024), Image.LANCZOS).save("assets/icon-1024.png")
print("assets/icon-1024.png")
