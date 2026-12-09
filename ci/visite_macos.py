import os, subprocess, sys, time
import Quartz

exe, sortie = sys.argv[1], sys.argv[2]
os.makedirs(sortie, exist_ok=True)
H_INT = 680


def fenetre():
    for w in Quartz.CGWindowListCopyWindowInfo(Quartz.kCGWindowListOptionOnScreenOnly, Quartz.kCGNullWindowID) or []:
        if str(w.get("kCGWindowOwnerName", "")).lower() == "lanceur" and w.get("kCGWindowLayer", 1) == 0:
            b = w["kCGWindowBounds"]
            return int(b["X"]), int(b["Y"]), int(b["Width"]), int(b["Height"])
    return None


journal = open(os.path.join(sortie, "lanceur.log"), "w")
app = subprocess.Popen([exe], stdout=journal, stderr=journal)
f = None
for _ in range(60):
    time.sleep(0.75)
    f = fenetre()
    if f or app.poll() is not None:
        break
if not f:
    print("Fenetre introuvable, appli", "arretee" if app.poll() is not None else "en marche")
    subprocess.run(["screencapture", "-x", os.path.join(sortie, "macos-ecran.png")])
    sys.exit(1)
time.sleep(3)
X, Y, W, Hf = fenetre()
# Si l'écran est trop petit, macOS rétrécit la fenêtre : la barre de titre
# standard (28 px) ne se déduit plus de la hauteur demandée.
haut_titre = Hf - H_INT if 20 <= Hf - H_INT <= 40 else 28
OX, OY, H = X, Y + haut_titre, Hf - haut_titre
print(f"Fenetre {W}x{H} a ({OX},{OY}), barre de titre {haut_titre}")
zone = f"{OX},{OY},{W},{H}"


def photo(nom):
    subprocess.run(["screencapture", "-x", "-R", zone, os.path.join(sortie, nom)])


pos = [300, 300]
appui = [False]


def souris(kind, x, y):
    e = Quartz.CGEventCreateMouseEvent(None, kind, (OX + x, OY + y), Quartz.kCGMouseButtonLeft)
    Quartz.CGEventPost(Quartz.kCGHIDEventTap, e)


def va(x, y, duree=0.35):
    n = max(2, int(duree / 0.016))
    x0, y0 = pos
    for i in range(1, n + 1):
        t = 1 - (1 - i / n) ** 3
        souris(Quartz.kCGEventLeftMouseDragged if appui[0] else Quartz.kCGEventMouseMoved, x0 + (x - x0) * t, y0 + (y - y0) * t)
        time.sleep(0.016)
    pos[:] = [x, y]


def bas():
    appui[0] = True
    souris(Quartz.kCGEventLeftMouseDown, *pos)


def haut():
    appui[0] = False
    souris(Quartz.kCGEventLeftMouseUp, *pos)


def clic(x, y, apres=0.7):
    va(x, y)
    time.sleep(0.15)
    bas()
    time.sleep(0.08)
    haut()
    time.sleep(apres)


def touche(code):
    for d in (True, False):
        Quartz.CGEventPost(Quartz.kCGHIDEventTap, Quartz.CGEventCreateKeyboardEvent(None, code, d))
        time.sleep(0.05)


photo("macos-jeux.png")
subprocess.run(["screencapture", "-x", os.path.join(sortie, "macos-bureau.png")])
video = subprocess.Popen(["screencapture", "-x", "-v", "-V", "52", "-R", zone, os.path.join(sortie, "macos-animations.mov")], stdin=subprocess.DEVNULL)
time.sleep(1.5)

hh = min(470, max(320, int(0.65 * H)))
jy, py, cy = hh - 67, hh + 34, (hh + 34 + 73 + H) // 2
va(171, jy, 0.6); time.sleep(0.6)
bas(); time.sleep(0.35); va(171, jy - 80, 0.2); haut(); time.sleep(0.6)
clic(326, jy, 0.9)
for x in (130, 230, 317):
    clic(x, 38, 1.0)
for x in (199, 421, 643, 865):
    va(x, cy, 0.3); time.sleep(0.45)
for x in (469, 549, 356):
    clic(x, py, 0.8)
clic(729, py, 1.0); clic(825, 101, 0.9); clic(643, 101, 1.2)
clic(W - 115, 38, 1.0)
photo("macos-amis.png")
for y in (110, 160, 210, 260):
    va(W - 200, y, 0.25); time.sleep(0.35)
clic(500, 300, 0.8)
clic(31, 148, 1.2); photo("macos-profil.png")
clic(31, H - 37, 1.2); photo("macos-reglages.png")
clic(31, 96, 1.2)
clic(31, 200, 1.5)
va(500, 300, 0.5); time.sleep(0.6)
touche(1); touche(17); time.sleep(1.0)
photo("macos-recherche.png")
touche(53); time.sleep(1.2)

try:
    video.wait(timeout=60)
except subprocess.TimeoutExpired:
    video.terminate()
vivante = app.poll() is None
print("Toujours vivante apres la visite" if vivante else "L'APPLI S'EST ARRETEE PENDANT LA VISITE")
app.terminate()
sys.exit(0 if vivante else 1)
