#!/usr/bin/env python3
"""Draws SkyCtrl's app icon: a golden sun behind a soft cloud with a purple underside, on the dark
   Ctrl launcher tile.   python3 -I scripts/make-icon.py data/icons/com.vknxworks.SkyCtrl.png"""
import math, sys
from PIL import Image, ImageDraw, ImageFilter
S = 1024
out = sys.argv[1]
top, bot = (0x3A, 0x3C, 0x42), (0x23, 0x24, 0x28)
tile = Image.new('RGBA', (S, S))
d = ImageDraw.Draw(tile)
for y in range(S):
    f = y / (S - 1)
    d.line([(0, y), (S, y)], fill=tuple(round(top[i] + (bot[i] - top[i]) * f) for i in range(3)) + (255,))

def vgrad(a, b, y0, y1):
    g = Image.new('RGBA', (S, S))
    gd = ImageDraw.Draw(g)
    for y in range(S):
        f = min(1, max(0, (y - y0) / (y1 - y0)))
        gd.line([(0, y), (S, y)], fill=tuple(round(a[i] + (b[i] - a[i]) * f) for i in range(3)) + (255,))
    return g

# The sun: a glow, rays and a disc, up and to the left.
cx, cy, r = 0.40 * S, 0.40 * S, 0.17 * S
glow = Image.new('RGBA', (S, S), (0, 0, 0, 0))
ImageDraw.Draw(glow).ellipse([cx - r * 1.9, cy - r * 1.9, cx + r * 1.9, cy + r * 1.9], fill=(0xFD, 0xB8, 0x13, 90))
tile.alpha_composite(glow.filter(ImageFilter.GaussianBlur(60)))
sun = Image.new('RGBA', (S, S), (0, 0, 0, 0))
sd = ImageDraw.Draw(sun)
for i in range(8):
    if i == 3:   # behind the cloud; only its tip would show, beside the cloud
        continue
    a = i * math.pi / 4 - math.pi / 8
    x0, y0 = cx + math.cos(a) * r * 1.32, cy + math.sin(a) * r * 1.32
    x1, y1 = cx + math.cos(a) * r * 1.72, cy + math.sin(a) * r * 1.72
    sd.line([(x0, y0), (x1, y1)], fill=(0xFD, 0xC0, 0x2E, 255), width=int(0.045 * S))
    for (x, y) in ((x0, y0), (x1, y1)):
        sd.ellipse([x - 0.0225 * S, y - 0.0225 * S, x + 0.0225 * S, y + 0.0225 * S], fill=(0xFD, 0xC0, 0x2E, 255))
disc = vgrad((0xFF, 0xD8, 0x4D), (0xF5, 0x9E, 0x0B), cy - r, cy + r)
mask = Image.new('L', (S, S), 0)
ImageDraw.Draw(mask).ellipse([cx - r, cy - r, cx + r, cy + r], fill=255)
sun.paste(disc, (0, 0), mask)
tile.alpha_composite(sun)

# The cloud: three puffs on a flat base, white on top, purple (#C084FC) underneath.
def cloud_mask(dx=0, dy=0):
    m = Image.new('L', (S, S), 0)
    md = ImageDraw.Draw(m)
    for (x, y, rr) in ((0.40, 0.64, 0.13), (0.56, 0.55, 0.18), (0.72, 0.65, 0.12)):
        md.ellipse([(x - rr) * S + dx, (y - rr) * S + dy, (x + rr) * S + dx, (y + rr) * S + dy], fill=255)
    md.rounded_rectangle([0.28 * S + dx, 0.62 * S + dy, 0.84 * S + dx, 0.77 * S + dy], radius=int(0.075 * S), fill=255)
    # The outer puffs run on into the base's round corners without a kink.
    for (x0, y0, r0), (x1, y1, r1) in (((0.40, 0.64, 0.13), (0.355, 0.695, 0.075)), ((0.72, 0.65, 0.12), (0.765, 0.695, 0.075))):
        t, b = math.atan2(y1 - y0, x1 - x0), math.acos((r0 - r1) / math.hypot(x1 - x0, y1 - y0))
        md.polygon([((x + rr * math.cos(t + q)) * S + dx, (y + rr * math.sin(t + q)) * S + dy)
                    for (x, y, rr, q) in ((x0, y0, r0, b), (x1, y1, r1, b), (x1, y1, r1, -b), (x0, y0, r0, -b))], fill=255)
    return m
shadow = Image.new('RGBA', (S, S), (0, 0, 0, 0))
shadow.paste((0, 0, 0, 130), (0, 0), cloud_mask(14, 26))
tile.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(26)))
body = vgrad((0xFF, 0xFF, 0xFF), (0xC0, 0x84, 0xFC), 0.42 * S, 0.80 * S)
layer = Image.new('RGBA', (S, S), (0, 0, 0, 0))
layer.paste(body, (0, 0), cloud_mask())
tile.alpha_composite(layer)

m = Image.new('L', (S, S), 0)
ImageDraw.Draw(m).rounded_rectangle([0, 0, S - 1, S - 1], radius=58 * 4, fill=255)
tile.putalpha(m)
tile.resize((256, 256), Image.LANCZOS).save(out)
