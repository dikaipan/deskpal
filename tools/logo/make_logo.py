"""Gambar logo Deskpal (3D): layar bermata di atas alas. Keluaran: PNG 1024, ICO, pratinjau."""
import sys
from PIL import Image, ImageChops, ImageDraw, ImageFilter

S = 2048
K = S / 64  # kanvas 64 x 64


def mask(box, r):
    m = Image.new("L", (S, S), 0)
    ImageDraw.Draw(m).rounded_rectangle([v * K for v in box], r * K, fill=255)
    return m


def gradient(c0, c1, box, diagonal=0.0):
    """Gradasi dari c0 (atas/kiri) ke c1 (bawah/kanan) di dalam box."""
    x0, y0, x1, y1 = box
    n = 128
    small = Image.new("RGB", (n, n))
    px = small.load()
    for j in range(n):
        for i in range(n):
            x, y = (i + 0.5) / n * 64, (j + 0.5) / n * 64
            t = (1 - diagonal) * (y - y0) / (y1 - y0) + diagonal * (x - x0) / (x1 - x0)
            t = min(1.0, max(0.0, t))
            px[i, j] = tuple(round(a + (b - a) * t) for a, b in zip(c0, c1))
    return small.resize((S, S), Image.BILINEAR)


def paint(canvas, m, fill, opacity=1.0):
    if opacity < 1:
        m = m.point(lambda v: round(v * opacity))
    layer = fill if isinstance(fill, Image.Image) else Image.new("RGB", (S, S), fill)
    canvas.paste(layer, (0, 0), m)


def blurred(m, radius):
    return m.filter(ImageFilter.GaussianBlur(radius * K))


def extrude(canvas, box, r, depth, c0, c1):
    """Sisi tebal: tumpukan bentuk yang digeser ke bawah-kanan."""
    steps = int(depth * K / 3)
    side = gradient(c0, c1, (box[0], box[1], box[2] + depth, box[3] + depth), 0.35)
    stack = Image.new("L", (S, S), 0)
    for i in range(steps, -1, -1):
        d = depth * i / steps
        stack = ImageChops.lighter(stack, mask((box[0] + d * 0.6, box[1] + d, box[2] + d * 0.6, box[3] + d), r))
    paint(canvas, stack, side)


def draw():
    full = (0, 0, 64, 64)
    im = gradient((24, 178, 160), (3, 62, 60), full, 0.5)
    glow = Image.new("L", (S, S), 0)
    ImageDraw.Draw(glow).ellipse([v * K for v in (-14, -20, 46, 32)], fill=255)
    paint(im, blurred(glow, 8), (130, 245, 220), 0.35)

    floor = Image.new("L", (S, S), 0)
    ImageDraw.Draw(floor).ellipse([v * K for v in (12, 50.5, 58, 61)], fill=255)
    paint(im, blurred(floor, 1.6), (0, 24, 24), 0.55)

    # Alas dan leher
    base = (17, 49, 45, 54)
    extrude(im, base, 2.5, 2.4, (120, 165, 160), (64, 112, 110))
    paint(im, mask(base, 2.5), gradient((255, 255, 255), (196, 222, 218), base))
    neck = (27, 42, 35, 51)
    paint(im, mask(neck, 1.5), gradient((110, 155, 150), (214, 233, 230), neck))

    # Badan layar
    body = (9, 9, 51, 43)
    shadow = mask((13, 15, 56, 50), 10)
    paint(im, blurred(shadow, 2.2), (0, 30, 30), 0.45)
    extrude(im, body, 10, 3.6, (150, 196, 190), (58, 108, 106))
    paint(im, mask(body, 10), gradient((255, 255, 255), (203, 228, 224), body, 0.3))
    rim = ImageChops.subtract(mask(body, 10), mask((body[0] + 0.5, body[1] + 0.7, body[2] + 0.5, body[3] + 0.7), 10))
    paint(im, rim, (255, 255, 255))

    # Kaca cekung
    glass = (13, 13, 47, 39)
    paint(im, mask(glass, 7), gradient((2, 30, 30), (12, 84, 78), glass, 0.3))
    inner = ImageChops.subtract(mask(glass, 7), mask((13, 14.4, 47, 40.4), 7))
    paint(im, ImageChops.multiply(blurred(inner, 0.5), mask(glass, 7)), (0, 10, 12), 0.8)
    shine = Image.new("L", (S, S), 0)
    ImageDraw.Draw(shine).polygon([(x * K, y * K) for x, y in ((13, 13), (33, 13), (20, 39), (13, 39))], fill=255)
    paint(im, ImageChops.multiply(shine, mask(glass, 7)), (190, 255, 242), 0.09)

    # Mata menyala
    for box in ((20, 19.5, 26.5, 32), (33.5, 19.5, 40, 32)):
        eye = mask(box, 3.25)
        paint(im, blurred(eye, 1.7), (60, 255, 212), 0.75)
        paint(im, eye, gradient((214, 255, 244), (48, 226, 192), box))
        dot = (box[0] + 1.4, box[1] + 1.5, box[0] + 3.4, box[1] + 4.2)
        paint(im, mask(dot, 1.0), (255, 255, 255))
    return im.resize((1024, 1024), Image.LANCZOS).convert("RGBA")


def rounded(im, radius_ratio=0.22):
    n = im.width
    m = Image.new("L", (n * 4, n * 4), 0)
    ImageDraw.Draw(m).rounded_rectangle([0, 0, n * 4 - 1, n * 4 - 1], n * 4 * radius_ratio, fill=255)
    out = im.copy()
    out.putalpha(m.resize((n, n), Image.LANCZOS))
    return out


if __name__ == "__main__":
    art = draw()
    logo = rounded(art)
    mode, out = sys.argv[1], sys.argv[2]
    if mode == "preview":
        sheet = Image.new("RGB", (760, 560), "white")
        for size, pos in ((512, (20, 24)), (128, (580, 40)), (64, (612, 210)), (32, (628, 320)), (16, (636, 400))):
            small = logo.resize((size, size), Image.LANCZOS)
            sheet.paste(small, pos, small)
        sheet.save(out)
    else:
        # Jalankan dari akar proyek: python tools/logo/make_logo.py apply -
        art.convert("RGB").resize((432, 432), Image.LANCZOS).save("android-host/app/src/main/res/drawable-nodpi/ic_launcher.png")
        logo.resize((512, 512), Image.LANCZOS).save("docs/assets/logo.png")
        logo.save("rust/crates/client-win/deskpal.ico", sizes=[(n, n) for n in (16, 20, 24, 32, 48, 64, 256)])
