"""Sinov: `python3 tool/translate/test_whitebg.py` — pufaksiz (oq sahifa foni) yozuvlar: eski matn IZSIZ o'chadi (kulrang dog'/yo'l qolmaydi).
Ideal = shu o'zbekcha matnni BO'SH oq sahifaga yozish; natija ideal bilan deyarli bir xil bo'lishi shart (har sahifa uchun)."""
import ast, functools, re, sys
from pathlib import Path

import cv2
import numpy as np
from PIL import Image, ImageDraw, ImageFont

src = Path(__file__).with_name("translate.py").read_text()
tree = ast.parse(src)
funcs = {"smooth_fill", "_med1d", "inpaint_texture", "inpaint_mask", "_balanced_lines", "layout_in_bubble", "_font", "font_path", "wrap_lines",
         "_word_ok", "fit_text", "find_bubble", "_clean_and_draw_rect", "clean_and_draw"}
body = [n for n in tree.body if (isinstance(n, ast.FunctionDef) and n.name in funcs)
        or (isinstance(n, ast.Assign) and any(getattr(t, "id", "") == "FONT_CANDIDATES" for t in n.targets))]
ns = {"Path": Path, "log": print, "cv2": cv2, "np": np, "functools": functools, "re": re, "__builtins__": __builtins__}
exec(compile(ast.Module(body, []), "translate.py", "exec"), ns)
clean_and_draw = ns["clean_and_draw"]

BOLD = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"
CASES = [  # (eski matn qatorlari, o'zbekcha matn, shrift o'lchami, y boshi)
    (["BUT, I'M JUST", "A HUNTER THAT", "GOES INTO THE", "WEAKEST DUNGEON,"], "Lekin men eng zaif zindonlarga kiradigan oddiy ovchiman", 34, 120),
    (["AN E RANK", "HUNTER"], "E-darajali ovchi", 34, 520),
    (["IN THE END, I CAN'T", "ESCAPE FROM DEATH"], "Oxirida o'limdan qocha olmayman", 26, 820),
    (["MY NAME IS SUNG JIN-WOO"], "Mening ismim Sung Jin-woo", 30, 1020),
]
W, H = 900, 1200


def draw(page, lines, size, y0):
    pil = Image.fromarray(page)
    d = ImageDraw.Draw(pil)
    f = ImageFont.truetype(BOLD, size)
    boxes = []
    y = y0
    for ln in lines:
        w = int(f.getlength(ln))
        x = (W - w) // 2
        d.text((x, y), ln, font=f, fill=(0, 0, 0))
        bb = d.textbbox((x, y), ln, font=f)
        boxes.append((bb[0], bb[1], bb[2], bb[3]))
        y += int(size * 1.35)
    page[:] = np.asarray(pil)
    return boxes


def group(boxes):
    return {"box": (min(b[0] for b in boxes), min(b[1] for b in boxes), max(b[2] for b in boxes), max(b[3] for b in boxes)), "boxes": boxes, "text": "x", "conf": 0.9}


page = np.full((H, W, 3), 255, np.uint8)
ideal = page.copy()
groups = []
for lines, uz, size, y0 in CASES:
    groups.append((group(draw(page, lines, size, y0)), uz))
# Ideal: shu guruhlar (qutilar), lekin sahifada eski matn YO'Q.
bad = 0
for g, uz in groups:
    clean_and_draw(page, g, uz)
    clean_and_draw(ideal, g, uz)
diff = np.abs(page.astype(np.int16) - ideal.astype(np.int16)).max(axis=2)
Image.fromarray(page).save("/tmp/whitebg_result.png")
Image.fromarray(ideal).save("/tmp/whitebg_ideal.png")
Image.fromarray(np.clip(diff * 4, 0, 255).astype(np.uint8)).save("/tmp/whitebg_diff.png")
n = int((diff > 24).sum())
print("farq piksellari (>24):", n, "max:", int(diff.max()))
assert n < 60, f"eski yozuv izi qolgan: {n} piksel"
print("test_whitebg: OK")
