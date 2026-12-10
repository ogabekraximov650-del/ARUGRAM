#!/usr/bin/env python3
"""UZ: TAYYOR videolarni QAYTA KODLASHSSIZ vd omborga qo'shish (AniPeak va boshqa manbalar).

Spec — JSON (`IMPORT_SPEC` env yoki argv[1]):
    [{"url","name","anime","season","ep","quality","title"?,"intros"?[]}, ...]

Har fayl: yuklab olinadi -> yangi AES-128-CTR kalit -> `epizod_db` qatori (bridge `epadd`:
url/size/key + intro) -> 18 MiB shifrlangan bo'laklarga bo'linib R2 ga (`vdlib.stage_file`).
Bo'laklarni Telegram'ga `vdstore.yml` saqlaydi (worker o'zi uyg'otadi). Kodlash YO'Q.

EN: import ready-made videos into the `vd` store without re-encoding: download -> new
AES-128-CTR key -> episode row -> 18 MiB encrypted chunks to R2; `vdstore.yml` uploads them.
RU: import gotovyh video v hranilishche `vd` bez perekodirovki.
"""
import json
import os
import secrets
import sys
import tempfile
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import vdlib  # noqa: E402

API_BASE = (os.environ.get("API_BASE") or "https://arumediatv.uzcom.workers.dev").rstrip("/")
TOKEN = "".join(os.environ.get("ENCODE_TOKEN", "").split())
BRIDGE = API_BASE + "/api/bridge"


def bridge(act, payload):
    body = json.dumps({"act": act, **payload}).encode()
    req = urllib.request.Request(BRIDGE, data=body, headers={
        "Content-Type": "application/json", "X-Encode-Token": TOKEN,
        "User-Agent": getattr(vdlib, "UA", "arumediatv-vd")})
    with urllib.request.urlopen(req, timeout=180) as r:
        return json.loads(r.read())


def download(url, dst):
    n = 0
    req = urllib.request.Request(url, headers={"User-Agent": "arumediatv-importer"})
    with urllib.request.urlopen(req, timeout=3600) as r, open(dst, "wb") as f:
        while True:
            buf = r.read(1 << 20)
            if not buf:
                break
            f.write(buf)
            n += len(buf)
    return n


def main():
    raw = os.environ.get("IMPORT_SPEC") or ""
    spec = json.loads(raw) if raw.strip() else json.load(open(sys.argv[1]))
    vdlib.API, vdlib.TOKEN = API_BASE, TOKEN
    done = []
    for it in spec:
        name = it["name"]
        dst = Path(tempfile.gettempdir()) / ("vd_" + name)
        print(f"== {name}: yuklanmoqda -> {it['url'][:100]}", flush=True)
        n = download(it["url"], dst)
        print(f"   hajm: {n} bayt", flush=True)
        key = secrets.token_hex(16)
        payload = {"anime_id": it["anime"], "season_id": it["season"], "epizod_number": it["ep"],
                   "epizod_name": it.get("title", ""), "quality": it["quality"],
                   "url": name, "size": n, "key": key}
        for i, v in enumerate(it.get("intros") or [], 1):
            if v:
                payload[f"intro_{i}"] = str(v)
        r = bridge("epadd", payload)
        print("   epadd:", json.dumps(r, ensure_ascii=False)[:300], flush=True)
        if not r.get("ok"):
            raise SystemExit(f"epadd xato: {it}")
        st = vdlib.stage_file(dst, name, key,
                              progress=lambda c, t: print(f"   bo'lak {c}/{t}", flush=True)
                              if (c % 8 == 0 or c == t) else None)
        print(f"   stage: {st}", flush=True)
        try:
            dst.unlink()
        except OSError:
            pass
        done.append({"name": name, "anime": it["anime"], "season": it["season"],
                     "ep": it["ep"], "quality": it["quality"], "size": n, "stage": st})
    print("== yakun:", json.dumps(done, ensure_ascii=False), flush=True)


if __name__ == "__main__":
    main()
