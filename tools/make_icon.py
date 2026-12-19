import sys
from PIL import Image, ImageDraw, ImageFilter

S = 1024


def lerp(a, b, t):
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))


def gradient(c1, c2):
    img = Image.new("RGB", (S, S))
    px = img.load()
    for y in range(S):
        for x in range(S):
            px[x, y] = lerp(c1, c2, (x + y) / (2 * S))
    return img


def rounded_mask(box, r):
    m = Image.new("L", (S, S), 0)
    ImageDraw.Draw(m).rounded_rectangle(box, r, fill=255)
    return m


base = Image.new("RGBA", (S, S), (0, 0, 0, 0))
tile = rounded_mask((32, 32, S - 32, S - 32), 220)
bg = gradient((26, 30, 42), (12, 14, 20)).convert("RGBA")
base.paste(bg, (0, 0), tile)

rim = Image.new("L", (S, S), 0)
ImageDraw.Draw(rim).rounded_rectangle((32, 32, S - 32, S - 32), 220, outline=255, width=10)
base.paste(Image.new("RGBA", (S, S), (92, 141, 255, 90)), (0, 0), rim)

def disk(box, c1, c2):
    m = rounded_mask(box, 70)
    g = gradient(c1, c2).convert("RGBA")
    layer = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    layer.paste(g, (0, 0), m)
    x0, y0, x1, y1 = box
    w = x1 - x0
    over = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(over)
    d.rectangle((x0 + w * 0.2, y0, x0 + w * 0.8, y0 + w * 0.3), fill=(255, 255, 255, 70))
    d.rounded_rectangle((x0 + w * 0.22, y0 + w * 0.55, x0 + w * 0.78, y1 - 6), 24, fill=(0, 0, 0, 90))
    clipped = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    clipped.paste(over, (0, 0), m)
    return Image.alpha_composite(layer, clipped)

shadow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
ImageDraw.Draw(shadow).rounded_rectangle((300, 330, 860, 890), 70, fill=(0, 0, 0, 150))
shadow = shadow.filter(ImageFilter.GaussianBlur(26))

back = disk((170, 170, 730, 730), (255, 150, 60), (225, 90, 40))
front = disk((290, 290, 850, 850), (92, 141, 255), (56, 92, 220))
base = Image.alpha_composite(base, back)
base = Image.alpha_composite(base, shadow)
base = Image.alpha_composite(base, front)

out_dir = sys.argv[1]
base.resize((256, 256), Image.LANCZOS).save(f"{out_dir}/icon.png")
sizes = [16, 24, 32, 48, 64, 128, 256]
frames = [base.resize((s, s), Image.LANCZOS) for s in sizes]
frames[-1].save(f"{out_dir}/icon.ico", format="ICO", sizes=[(s, s) for s in sizes], append_images=frames[:-1])
