import pathlib, struct, sys, time

racine = pathlib.Path(sys.argv[1])
JEUX = [(99000001, "Course de Karts", 5400, 1, True), (99000002, "Les Tours Sombres", 2100, 6, True), (99000003, "Pixel Farm", 640, 12, True),
        (99000004, "Mini Golf Galaxie", 95, 30, True), (99000005, "Bataille des Plaines", 12300, 2, True), (99000006, "Escape Lab", 0, 0, True),
        (99000007, "Jungle Runner", 780, 45, True), (99000008, "Station Orbitale", 3300, 8, True),
        (99000009, "Rivages Perdus", 0, 0, False), (99000010, "Forge Mécanique", 0, 0, False), (99000011, "Les Nuits de Brume", 0, 0, False)]
COMPTE = 1833512308
STEAMID = str(COMPTE + 76_561_197_960_265_728)

for d in ("steamapps/common", "config", f"userdata/{COMPTE}/config", "appcache/librarycache"):
    (racine / d).mkdir(parents=True, exist_ok=True)

(racine / "steamapps/libraryfolders.vdf").write_text(
    '"libraryfolders"\n{\n\t"0"\n\t{\n\t\t"path"\t\t"%s"\n\t}\n}\n' % str(racine).replace("\\", "\\\\"), encoding="utf-8")
(racine / "config/loginusers.vdf").write_text(
    '"users"\n{\n\t"%s"\n\t{\n\t\t"AccountName"\t\t"essai"\n\t\t"PersonaName"\t\t"Joueur d\'essai"\n\t\t"MostRecent"\t\t"1"\n\t}\n}\n' % STEAMID, encoding="utf-8")

maintenant = int(time.time())
apps = ""
for appid, nom, minutes, jours, installe in JEUX:
    dernier = maintenant - jours * 86400 if minutes else 0
    if installe:
        (racine / f"steamapps/common/jeu{appid}").mkdir(exist_ok=True)
        (racine / f"steamapps/appmanifest_{appid}.acf").write_text(
            '"AppState"\n{\n\t"appid"\t\t"%d"\n\t"name"\t\t"%s"\n\t"StateFlags"\t\t"4"\n\t"installdir"\t\t"jeu%d"\n\t"LastOwner"\t\t"%s"\n\t"SizeOnDisk"\t\t"%d"\n\t"LastPlayed"\t\t"%d"\n}\n'
            % (appid, nom, appid, STEAMID, 4_000_000_000 + appid % 1000 * 1000, dernier), encoding="utf-8")
        apps += '\t\t\t\t\t"%d"\n\t\t\t\t\t{\n\t\t\t\t\t\t"LastPlayed"\t\t"%d"\n\t\t\t\t\t\t"Playtime"\t\t"%d"\n\t\t\t\t\t}\n' % (appid, dernier, minutes)
AMIS = [(70000001, "Léa", "a1"), (70000002, "Tom_42", "b2"), (70000003, "Nadia", "c3"), (70000004, "Kevin le Grand", "d4"),
        (70000005, "Sacha", "e5"), (70000006, "Inès", "f6"), (70000007, "Hugo", "07"), (70000008, "Mila", "")]
def avatar(code):
    return (code * 20)[:40] if code else "0" * 40
amis = "".join('\t\t"%d"\n\t\t{\n\t\t\t"name"\t\t"%s"\n\t\t\t"avatar"\t\t"%s"\n\t\t}\n' % (n, nom, avatar(c)) for n, nom, c in AMIS)
amis += '\t\t"%d"\n\t\t{\n\t\t\t"name"\t\t"Joueur d\'essai"\n\t\t\t"avatar"\t\t"%s"\n\t\t}\n\t\t"PersonaName"\t\t"Joueur d\'essai"\n' % (COMPTE, "9" * 40)
(racine / f"userdata/{COMPTE}/config/localconfig.vdf").write_text(
    '"UserLocalConfigStore"\n{\n\t"friends"\n\t{\n%s\t}\n\t"Software"\n\t{\n\t\t"Valve"\n\t\t{\n\t\t\t"Steam"\n\t\t\t{\n\t\t\t\t"apps"\n\t\t\t\t{\n%s\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n' % (amis, apps), encoding="utf-8")

CLES = ["common", "type", "name"]
corps_apps, corps = [], b""
for appid, nom, *_ in JEUX:
    kv = bytes([0]) + struct.pack("<I", 0)
    kv += bytes([1]) + struct.pack("<I", 1) + b"game\0"
    kv += bytes([1]) + struct.pack("<I", 2) + nom.encode() + b"\0"
    kv += bytes([8]) + bytes([8])
    data = bytes(60) + kv
    corps += struct.pack("<II", appid, len(data)) + data
corps += struct.pack("<I", 0)
table = struct.pack("<I", len(CLES)) + b"".join(c.encode() + b"\0" for c in CLES)
(racine / "appcache").mkdir(exist_ok=True)
(racine / "appcache/appinfo.vdf").write_bytes(struct.pack("<IIQ", 0x0756_4429, 1, 16 + len(corps)) + corps + table)

licences = b"".join(bytes([2]) + str(i).encode() + b"\0" + struct.pack("<I", appid) for i, (appid, *_r) in enumerate(JEUX))
kv = bytes([0]) + b"1\0" + bytes([0]) + b"appids\0" + licences + bytes([8, 8, 8])
(racine / "appcache/packageinfo.vdf").write_bytes(bytes(8) + struct.pack("<I", 1) + bytes(32) + kv + struct.pack("<I", 0xFFFFFFFF))

try:
    from PIL import Image, ImageDraw, ImageFont
    import colorsys
    for k, (appid, nom, *_r) in enumerate(JEUX):
        teinte = (k * 0.17 + 0.05) % 1
        haut = tuple(int(c * 255) for c in colorsys.hsv_to_rgb(teinte, 0.55, 0.85))
        bas = tuple(int(c * 255) for c in colorsys.hsv_to_rgb((teinte + 0.08) % 1, 0.7, 0.28))
        im = Image.new("RGB", (600, 900))
        px = im.load()
        for y in range(900):
            f = y / 899
            ligne = tuple(int(haut[i] * (1 - f) + bas[i] * f) for i in range(3))
            for x in range(600):
                px[x, y] = ligne
        d = ImageDraw.Draw(im)
        try:
            police = ImageFont.load_default(size=78)
        except TypeError:
            police = ImageFont.load_default()
        mots, lignes, cur = nom.split(), [], ""
        for m in mots:
            if len(cur + " " + m) > 11 and cur:
                lignes.append(cur); cur = m
            else:
                cur = (cur + " " + m).strip()
        lignes.append(cur)
        y = 450 - 50 * len(lignes)
        for l in lignes:
            largeur = d.textlength(l, font=police)
            d.text(((600 - largeur) / 2, y), l, fill=(255, 255, 255), font=police)
            y += 100
        dossier = racine / f"appcache/librarycache/{appid}"
        dossier.mkdir(exist_ok=True)
        im.save(dossier / "library_600x900.jpg", quality=88)
        if k in (0, 1, 4, 7):
            hero = Image.new("RGB", (1920, 620))
            hp = hero.load()
            for y in range(620):
                for x in range(0, 1920, 4):
                    f = 0.6 * y / 619 + 0.4 * x / 1919
                    c = tuple(int(haut[i] * (1 - f) + bas[i] * f) for i in range(3))
                    for dx in range(4):
                        hp[x + dx, y] = c
            hd = ImageDraw.Draw(hero)
            for j in range(7):
                cx, cy, r = 900 + j * 160, 120 + (j * 97) % 380, 60 + (j * 53) % 140
                hd.ellipse((cx - r, cy - r, cx + r, cy + r), fill=tuple(min(255, int(v * 1.25)) for v in haut))
            hd.polygon([(0, 620), (500, 330), (900, 520), (1400, 260), (1920, 480), (1920, 620)], fill=bas)
            sous = dossier / "a1b2c3"
            sous.mkdir(exist_ok=True)
            hero.save(sous / "library_hero.jpg", quality=86)
        if k in (0, 4):
            try:
                gros = ImageFont.load_default(size=120)
            except TypeError:
                gros = ImageFont.load_default()
            mots = nom.upper().split()
            logo = Image.new("RGBA", (1000, 300), (0, 0, 0, 0))
            ld = ImageDraw.Draw(logo)
            ld.text((8, 10), mots[0], fill=(255, 255, 255, 255), font=gros, stroke_width=4, stroke_fill=bas)
            ld.text((8, 150), " ".join(mots[1:]), fill=haut + (255,), font=gros, stroke_width=4, stroke_fill=(0, 0, 0))
            logo = logo.crop(logo.getbbox())
            logo.save(dossier / "logo.png")
    if len(sys.argv) > 2:
        covers = pathlib.Path(sys.argv[2])
        covers.mkdir(parents=True, exist_ok=True)
        for k, (n, nom, code) in enumerate(AMIS):
            if not code:
                continue
            teinte = (k * 0.13 + 0.55) % 1
            fond = tuple(int(c * 255) for c in colorsys.hsv_to_rgb(teinte, 0.45, 0.8))
            im = Image.new("RGB", (64, 64), fond)
            d = ImageDraw.Draw(im)
            d.ellipse((20, 10, 44, 34), fill=(255, 255, 255))
            d.ellipse((8, 38, 56, 86), fill=(255, 255, 255))
            im.save(covers / ("ava_%s.jpg" % avatar(code)), quality=90)
except ImportError:
    print("Pillow absent : pas de pochettes dessinées (des lettres à la place)")
print(f"faux Steam prêt dans {racine} : {len(JEUX)} jeux")
