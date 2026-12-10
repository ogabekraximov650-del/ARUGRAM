#!/usr/bin/env python3
"""UZ: TAYYOR videolarni QAYTA KODLASHSSIZ vd omborga qo'shish (AniPeak va boshqa manbalar).

Spec — JSON (`IMPORT_SPEC` env yoki argv[1]):
    [{"url","name","anime","season","ep","quality","title"?,"intros"?[]}, ...]

Har fayl: yuklab olinadi -> yangi AES-128-CTR kalit -> `epizod_db` qatori (bridge `epadd`:
url/size/key + intro) -> 18 MiB shifrlangan bo'laklarga bo'linib R2 ga (`vdlib.stage_file`).
Bo'laklarni Telegram'ga `vdstore.yml` saqlaydi (worker o'zi uyg'otadi). Kodlash YO'Q.

Bitta fayl yiqilsa qolganlari davom etadi; oxirida `XATO` ro'yxati chiqadi (qayta
yuborish uchun faqat o'sha elementlarni spec qilib berish kifoya).

EN: import ready-made videos into the `vd` store without re-encoding.
RU: import gotovyh video v hranilishche `vd` bez perekodirovki.
"""
import json
import os
import secrets
import sys
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import vdlib  # noqa: E402

API_BASE = (os.environ.get("API_BASE") or "https://arumediatv.uzcom.workers.dev").rstrip("/")
TOKEN = "".join(os.environ.get("ENCODE_TOKEN", "").split())
BRIDGE = API_BASE + "/api/bridge"
RETRIES = 4


def bridge(act, payload):
    body = json.dumps({"act": act, **payload}).encode()
    req = urllib.request.Request(BRIDGE, data=body, headers={
        "Content-Type": "application/json", "X-Encode-Token": TOKEN,
        "User-Agent": getattr(vdlib, "UA", "arumediatv-vd")})
    with urllib.request.urlopen(req, timeout=180) as r:
        return json.loads(r.read())


def bridge_retry(act, payload, label=""):
    last = None
    for att in range(RETRIES):
        try:
            return bridge(act, payload)
        except Exception as e:
            last = e
            if isinstance(e, urllib.error.HTTPError):
                try:
                    print(f"   {act} javobi: {e.read()[:400].decode(errors='replace')}", flush=True)
                except Exception:
                    pass
            if att + 1 < RETRIES:
                print(f"   {act} xato ({e}), qayta {att + 2}/{RETRIES}", flush=True)
                time.sleep(6 * (att + 1))
    print(f"   {act} oxirgi xato: {label}: {last}", flush=True)
    return {}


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


def file_name(it):
    # Ilova qoidasi: `ep_<anime>_<bo'lim>_<qism>_<sifat>p_<vaqt>.mp4` — Telegram'da bo'laklar
    # `vid_720p_<anime>_<bo'lim>_<qism>` deb nomlanadi (worker `doc_stem`).
    if it.get("name"):
        return it["name"]
    return f"ep_{it['anime']}_{it['season']}_{it['ep']}_{it['quality']}_{int(time.time() * 1000)}.mp4"


def one(it, tmp):
    name = file_name(it)
    dst = Path(tmp) / ("vd_" + name)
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
    r = bridge_retry("epadd", payload, name)
    print("   epadd:", json.dumps(r, ensure_ascii=False)[:300], flush=True)
    if not r.get("ok"):
        try:
            dst.unlink()
        except OSError:
            pass
        return {"name": name, "error": "epadd"}
    st = vdlib.stage_file(dst, name, key,
                          progress=lambda c, t: print(f"   bo'lak {c}/{t}", flush=True)
                          if (c % 8 == 0 or c == t) else None)
    print(f"   stage: {st}", flush=True)
    try:
        dst.unlink()
    except OSError:
        pass
    return {"name": name, "anime": it["anime"], "season": it["season"], "ep": it["ep"],
            "quality": it["quality"], "size": n, "stage": st}


def main():
    raw = os.environ.get("IMPORT_SPEC") or ""
    spec = json.loads(raw) if raw.strip() else json.load(open(sys.argv[1]))
    vdlib.API, vdlib.TOKEN = API_BASE, TOKEN
    tmp = tempfile.gettempdir()
    done, failed = [], []
    for it in spec:
        try:
            r = one(it, tmp)
        except Exception as e:
            print(f"   XATO {it.get('name')}: {e}", flush=True)
            failed.append(it.get("name"))
            continue
        (failed if r.get("error") else done).append(r.get("name") if r.get("error") else r)
    print("== yakun:", json.dumps(done, ensure_ascii=False), flush=True)
    if failed:
        print("== XATO:", json.dumps(failed, ensure_ascii=False), flush=True)
        raise SystemExit(1)


if __name__ == "__main__":
    main()
