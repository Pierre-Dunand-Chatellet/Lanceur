# Image très colorée ouverte dans Aperçu derrière l'appli, pour voir la transparence.
import sys
from PIL import Image, ImageDraw, ImageFont

w, h = 1600, 1000
img = Image.new("RGB", (w, h))
px = img.load()
for y in range(h):
    for x in range(w):
        t = (x / w * 0.65 + y / h * 0.35)
        px[x, y] = (int(255 * (1 - t) + 61 * t), int(79 * (1 - t) + 200 * t), int(139 * (1 - t) + 255 * t))
d = ImageDraw.Draw(img)
d.ellipse((900, 80, 1200, 380), fill=(255, 210, 61))
try:
    f = ImageFont.truetype("/System/Library/Fonts/Supplemental/Arial Bold.ttf", 110)
except OSError:
    f = ImageFont.load_default()
d.text((260, 330), "DERRIÈRE", font=f, fill="white")
d.text((260, 520), "LA FENÊTRE", font=f, fill="white")
img.save(sys.argv[1])
