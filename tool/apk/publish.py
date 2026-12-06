#!/usr/bin/env python3
"""UZ: Ommaviy APK'ni shifrlab 18 MiB bo'laklarda VD kanaliga yuklaydi va workerga ro'yxatdan o'tkazadi.
EN: Encrypts the public APK, uploads it in 18 MiB parts to the VD channel and registers it with the worker.
RU: Шифрует публичный APK, загружает частями по 18 MiB в канал VD и регистрирует в воркере.

Usage: publish.py <apk> <version_name> <version_code> <build>
Env: BOT_TOKEN, VD_CHANNEL_ID, API_BASE, ENCODE_TOKEN
"""
import json, os, sys, time, secrets, urllib.request, urllib.error
from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes

CHUNK = 18 * 1024 * 1024


def post_multipart(url, fields, name, data):
    b = "----" + secrets.token_hex(12)
    body = b""
    for k, v in fields.items():
        body += f'--{b}\r\nContent-Disposition: form-data; name="{k}"\r\n\r\n{v}\r\n'.encode()
    body += (f'--{b}\r\nContent-Disposition: form-data; name="document"; filename="{name}"\r\n'
             f'Content-Type: application/octet-stream\r\n\r\n').encode() + data + f'\r\n--{b}--\r\n'.encode()
    req = urllib.request.Request(url, body, {"Content-Type": f"multipart/form-data; boundary={b}"})
    with urllib.request.urlopen(req, timeout=300) as r:
        return json.load(r)


def send_part(token, chan, name, data):
    for i in range(5):
        try:
            j = post_multipart(f"https://api.telegram.org/bot{token}/sendDocument", {"chat_id": chan}, name, data)
            if j.get("ok"):
                m = j["result"]
                return m["document"]["file_id"], m["message_id"]
            print("telegram:", j, file=sys.stderr)
        except Exception as e:
            print("xato:", e, file=sys.stderr)
        time.sleep(3 * (i + 1))
    sys.exit("bo'lak yuklanmadi")


def main():
    apk, ver, code, build = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
    token, chan = os.environ["BOT_TOKEN"], os.environ["VD_CHANNEL_ID"].strip()
    base, enc = os.environ["API_BASE"].rstrip("/"), os.environ["ENCODE_TOKEN"].strip()
    raw = open(apk, "rb").read()
    key = secrets.token_bytes(16)
    # Bitta uzluksiz AES-128-CTR oqimi (IV=0): i-bo'lak worker'da seek(i*CHUNK) bilan ochiladi.
    ct = Cipher(algorithms.AES(key), modes.CTR(b"\0" * 16)).encryptor().update(raw)
    parts = []
    for i in range(0, len(ct), CHUNK):
        piece = ct[i:i + CHUNK]
        fid, mid = send_part(token, chan, f"arumediatv_apk_{build}_{i // CHUNK}.bin", piece)
        parts.append({"id": fid, "size": len(piece), "msg": mid})
        print(f"bo'lak {len(parts)}: {len(piece)} bayt")
    body = json.dumps({"key": key.hex(), "size": len(raw), "parts": parts, "version": ver, "code": code, "build": build}).encode()
    # Worker deploy hali tugamagan bo'lishi mumkin — bir necha daqiqa qayta uriniladi.
    for i in range(30):
        req = urllib.request.Request(base + "/api/app/apk/register", body,
                                     {"Content-Type": "application/json", "X-Encode-Token": enc, "User-Agent": "arumediatv-ci/1.0"})
        try:
            with urllib.request.urlopen(req, timeout=60) as r:
                print("ro'yxatga olindi:", r.read().decode())
                return
        except urllib.error.HTTPError as e:
            print("register", e.code, e.read()[:200])
            if e.code not in (404, 405, 500, 502, 503, 530):  # 403 (1010) — UA bloki, qayta urinilmaydi
                sys.exit(1)
        except Exception as e:
            print("register xato:", e)
        time.sleep(20)
    sys.exit("register muvaffaqiyatsiz")


main()
