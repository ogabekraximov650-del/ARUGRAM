#!/usr/bin/env python3
"""UZ: Bir martalik tozalash — worker (`/api/bridge`, act=wipe) bo'lim va qismlarga tegishli
bazani o'chiradi va kanal xabarlarining ro'yxatini beradi; shu skript o'sha xabarlarni
ASOSIY Telegram hisobi (sessiya) bilan o'chiradi (Bot API eski xabarlarni o'chira olmaydi).
ANIMELAR (nom, poster) TEGILMAYDI — faqat bo'limlar, qismlar, sifatlar, asl videolar,
kollajlar, kadrlar va ularning fayllari. Hisoblar, sozlamalar, support chat, to'plamlar
saqlanadi. Bot API qismlari kanali (`ANIBLA_PARTS_CH`) keyingi qadamda partdel.py
(MIN_AGE_H=0) bilan supuriladi — baza tozalangach u yerda hamma "Bo'lak i/N" hujjatlari
bekerador bo'ladi va o'chiriladi.
EN: One-shot wipe — the worker deletes seasons/episodes (and related rows) from the DB and
returns the channel-message plan; this script deletes those messages using the MAIN account
session (Bot API cannot delete messages older than 48 h)."""
import asyncio
import json
import os
import sqlite3
import sys
import time
import urllib.request
from pathlib import Path

import pyrogram
from pyrogram import Client

API = os.environ["API_BASE"].rstrip("/")
TOKEN = "".join(os.environ["ENCODE_TOKEN"].split())
SESSION = str(Path(__file__).resolve().parent / "pyro_session")
DRY = os.environ.get("DRY_RUN", "").strip().lower() in ("1", "true", "yes", "y")
MAX_DELETE = int(os.environ.get("MAX_DELETE", "200000"))


def log(*a):
    print(time.strftime("%H:%M:%S"), *a, flush=True)


def call(body: dict) -> dict:
    req = urllib.request.Request(f"{API}/api/bridge", data=json.dumps(body).encode(), method="POST",
                                 headers={"X-Encode-Token": TOKEN, "Content-Type": "application/json",
                                          "User-Agent": "arumediatv-wipe"})
    with urllib.request.urlopen(req, timeout=120) as r:
        return json.loads(r.read() or b"{}")


def session_api_id() -> int:
    try:
        c = sqlite3.connect(f"file:{SESSION}.session?mode=ro", uri=True)
        return int(c.execute("SELECT api_id FROM sessions").fetchone()[0] or 0)
    except Exception:  # noqa: BLE001
        return 0


async def wipe_plan() -> dict:
    """Worker'dan tozalash rejasini oladi: R2 bosqichi tugaguncha qayta chaqiradi."""
    for _ in range(150):
        res = call({"act": "wipe", "confirm": "WIPE", "r2limit": 30})
        ph = res.get("phase")
        log(f"worker: phase={ph} left={res.get('left', '')} failed={res.get('failed', '')}")
        if ph == "done":
            return res
        await asyncio.sleep(2)
    raise RuntimeError("worker wipe rejasi tayyor bo'lmadi (R2 bosqichi tugamadi)")


async def main() -> int:
    plan = await wipe_plan()
    counts = plan.get("counts", {})
    log("baza holati:", json.dumps(counts, ensure_ascii=False))
    if plan.get("failed"):
        log(f"DIQQAT: worker'da {plan['failed']} ta SQL buyruq xato berdi:")
        for e in plan.get("failed_sqls", []):
            log(f"  - {e}")
    chans = plan.get("channels", [])
    total = sum(len(c.get("m", [])) for c in chans)
    log(f"kanal xabarlari: {total} ta ({len(chans)} kanal)")
    if DRY:
        log("DRY_RUN — hech narsa o'chirmadik")
        return 0
    if total > 0:
        pyrogram.utils.MIN_CHANNEL_ID = -1009999999999
        api_id = session_api_id() or int(os.environ["TG_API_ID"])
        app = Client(SESSION, api_id=api_id, api_hash=os.environ["TG_API_HASH"], no_updates=True)
        deleted = 0
        async with app:
            async for _ in app.get_dialogs():  # kanallar peer keshida bo'lsin
                pass
            for ch in chans:
                cid = int(ch.get("c") or 0)
                msgs = sorted({int(x) for x in ch.get("m", [])})
                if not cid or not msgs:
                    continue
                log(f"kanal {cid}: {len(msgs)} ta xabar")
                if len(msgs) > MAX_DELETE:
                    log(f"XATO: xabarlar juda ko'p ({len(msgs)}) — to'xtadim (chegara {MAX_DELETE})")
                    return 1
                for i in range(0, len(msgs), 100):
                    part = msgs[i:i + 100]
                    try:
                        n = await app.delete_messages(cid, part)
                        deleted += n if isinstance(n, int) and n > 0 else len(part)
                    except Exception as ex:  # noqa: BLE001  (ayrim xabarlar allaqachon yo'q bo'lishi mumkin)
                        log(f"  xato ({len(part)} ta): {ex}")
                        await asyncio.sleep(3)
                    if (i // 100) % 5 == 0 or i + 100 >= len(msgs):
                        log(f"  o'chirildi: {deleted}/{total}")
                    await asyncio.sleep(1.5)
        log(f"jami o'chirildi: {deleted}")
    else:
        log("o'chirish uchun kanal xabari yo'q")
    # Qolgan SQL o'chirishlari qayta uriniladi (to'liq byudjet bilan) va reja bo'shatiladi —
    # keyingi ishga tushirish toza holatdan boshlaydi.
    try:
        res = call({"act": "wipe", "confirm": "WIPE", "dbonly": True, "clear": "plan"})
        if res.get("failed"):
            log(f"DIQQAT: dbonly qayta urinishda ham {res['failed']} ta SQL xato:")
            for e in res.get("failed_sqls", []):
                log(f"  - {e}")
        else:
            log("dbonly: baza o'chirishlari to'liq tugadi")
    except Exception as ex:  # noqa: BLE001
        log("dbonly/dbplan amali bajarilmadi:", ex)
    # Faylli HAMMA narsa: support chat, profil rasmlari, anime/tarjimon rasmlari,
    # to'plamlar, emoji shrifti — kanal fayllari qo'lda tozalanadi, bu faqat baza.
    try:
        res = call({"act": "wipe", "confirm": "WIPE", "files": True})
        log("files qoldiq:", json.dumps(res.get("remaining", {}), ensure_ascii=False))
        if res.get("failed"):
            log(f"DIQQAT: files rejimda {res['failed']} ta SQL xato:")
            for e in res.get("failed_sqls", []):
                log(f"  - {e}")
    except Exception as ex:  # noqa: BLE001
        log("files rejim bajarilmadi:", ex)
    log("tayyor")
    return 0


if __name__ == "__main__":
    sys.exit(asyncio.run(main()))
