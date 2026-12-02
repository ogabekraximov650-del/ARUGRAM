"""Sinov: `python3 tool/translate/test_lama.py` — LaMa (ONNX, CPU) murakkab fondagi yozuvni o'chiradi: fon (gradient) tiklanadi, niqobdan tashqari o'zgarmaydi."""
import ast, functools, os, re, shutil, time, urllib.request
from pathlib import Path

import cv2
import numpy as np
from PIL import Image, ImageDraw, ImageFont

src = Path(__file__).with_name("translate.py").read_text()
tree = ast.parse(src)
body = [n for n in tree.body if (isinstance(n, ast.FunctionDef) and n.name in {"lama_session", "lama_inpaint"})
        or (isinstance(n, ast.Assign) and any(getattr(t, "id", "") in ("LAMA_URL", "_LAMA") for t in n.targets))]
ns = {"Path": Path, "log": print, "cv2": cv2, "np": np, "os": os, "time": time, "shutil": shutil, "urllib": urllib, "__builtins__": __builtins__}
exec(compile(ast.Module(body, []), "translate.py", "exec"), ns)

H, W = 600, 800
yy, xx = np.mgrid[0:H, 0:W]
bg = np.stack([40 + xx * 0.12, 60 + yy * 0.2, 150 - xx * 0.08], axis=2).clip(0, 255).astype(np.uint8)
img = bg.copy()
pil = Image.fromarray(img)
d = ImageDraw.Draw(pil)
f = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 44)
d.text((220, 260), "DUNGEON LAIR", font=f, fill=(250, 250, 250))
d.text((260, 320), "DUNGEON", font=f, fill=(200, 30, 30))
img = np.asarray(pil).copy()
diffm = (np.abs(img.astype(np.int16) - bg.astype(np.int16)).max(axis=2) > 10).astype(np.uint8)
mask = cv2.dilate(diffm, np.ones((5, 5), np.uint8), iterations=2) > 0
out = img.copy()
t = time.time()
assert ns["lama_inpaint"](out, mask), "LaMa ishlamadi"
print("LaMa vaqti:", round(time.time() - t, 1), "s")
err_in = float(np.abs(out.astype(np.int16) - bg.astype(np.int16))[mask].mean())
err_out = int(np.abs(out.astype(np.int16) - img.astype(np.int16))[~mask].max())
Image.fromarray(np.hstack([img, out])).save("/tmp/lama_result.png")
print("niqob ichida o'rtacha xato:", round(err_in, 1), "tashqarida o'zgarish:", err_out)
assert err_out == 0, "niqobdan tashqari o'zgargan"
assert err_in < 14, f"fon yaxshi tiklanmadi: {err_in}"
print("test_lama: OK")
