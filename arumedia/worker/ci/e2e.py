"""UZ: ARUmedia worker E2E: himoya -> (sinov foydalanuvchisi) yuklash 18 MiB oqimi -> lentada ko'rinadi -> tozalash.
EN: ARUmedia worker E2E: seed, feed, upload flow with a throw-away user, then cleanup. Env: WORKER, AMPLE, STORE_KEY, ADMIN_KEY, BOT."""
import hashlib, json, os, secrets, sys, time, urllib.request, urllib.error

W, A, SK, AK, BOT = (os.environ[k] for k in ("WORKER", "AMPLE", "STORE_KEY", "ADMIN_KEY", "BOT"))
UA = {"User-Agent": "arumedia-ci"}


def call(method, url, headers=None, data=None, timeout=60):
    h = dict(UA); h.update(headers or {})
    if isinstance(data, (dict, list)):
        data = json.dumps(data).encode(); h["Content-Type"] = "application/json"
    req = urllib.request.Request(url, data=data, method=method, headers=h)
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            body = r.read(); js = "json" in (r.headers.get("Content-Type") or ""); return r.status, (json.loads(body) if js else body)
    except urllib.error.HTTPError as e:
        body = e.read(); js = "json" in (e.headers.get("Content-Type") or ""); return e.code, (json.loads(body) if js else body)


def sql(stmts):
    st, r = call("POST", f"{A}/sql", {"Authorization": f"Bearer {SK}"}, {"stmts": stmts, "journal": True})
    assert st == 200, (st, r)
    for x in r["results"]:
        assert x.get("ok"), x
    return r["results"]


def t(v): return {"type": "text", "value": v}
def i(v): return {"type": "integer", "value": str(v)}


def check(cond, msg):
    print(("OK   " if cond else "XATO ") + msg)
    if not cond:
        sys.exit(1)


# 1) holat va himoya
st, r = call("GET", f"{W}/"); check(st == 200 and r.get("service") == "arumedia-api", "GET / holat")
st, r = call("GET", f"{W}/api/me"); check(st == 401, "/api/me tokensiz 401")
st, r = call("POST", f"{W}/api/auth/google", None, {"id_token": "yaroqsiz"}); check(st == 401, "google tokeni yaroqsiz 401")
st, r = call("POST", f"{W}/api/video", None, {"title": "x", "channel": "y"}); check(st == 401, "video qo'shish adminsiz 401")

st, r = call("GET", f"{W}/api/feed?kind=0"); check(st == 401, "lenta tokensiz 401")
st, r = call("GET", f"{W}/api/chunk?name=x&i=0"); check(st == 401, "bo'lak tokensiz 401")

# 3) sinov foydalanuvchisi va sessiya (Google o'rniga bazaga to'g'ridan-to'g'ri)
uid = "ue2e" + secrets.token_hex(6)  # 16 belgi
token = secrets.token_hex(32); th = hashlib.sha256(token.encode()).hexdigest(); now = int(time.time() * 1000)
sql([{"sql": "insert into am_users (id, google_sub, email, name, picture, created_at, last_login_at) values (?,?,?,?,?,?,?)",
      "args": [t(uid), t("e2e-" + uid), t("e2e@example.com"), t("E2E Sinov"), t(""), i(now), i(now)]},
     {"sql": "insert into am_sessions (token_hash, user_id, created_at, expires_at) values (?,?,?,?)",
      "args": [t(th), t(uid), i(now), i(now + 3600000)]}])
H = {"Authorization": f"Bearer {token}"}
st, r = call("GET", f"{W}/api/me", H); check(st == 200 and r["user"]["id"] == uid, "/api/me sessiya bilan")

st, r = call("GET", f"{W}/api/feed?kind=0", H)
check(st == 200 and isinstance(r["items"], list) and not any(v["id"] in ("v1", "s1") for v in r["items"]), "lenta javob beradi, namunaviy ma'lumot yo'q")
st, r = call("GET", f"{W}/api/my", H); check(st == 200 and r["items"] == [], "yangi foydalanuvchining videolari yo'q")

name = None
try:
    # 4) yuklash: 1000 bayt = 1 bo'lak + muqova
    key = secrets.token_hex(16)
    st, r = call("POST", f"{W}/api/up/init", H, {"size": 1000, "key": key})
    check(st == 200 and r["chunk"] == 18 * 1024 * 1024 and r["done"] == 0, f"up/init ({st} {r})")
    name = r["name"]
    OCT = {**H, "Content-Type": "application/octet-stream"}
    st, r = call("PUT", f"{W}/api/up/chunk?name={name}&i=1", OCT, secrets.token_bytes(1000))
    check(st == 400, f"mavjud bo'lmagan bo'lak raqami 400 ({st})")
    st, r = call("PUT", f"{W}/api/up/chunk?name={name}&i=0", OCT, secrets.token_bytes(999))
    check(st == 422, f"noto'g'ri hajm 422 ({st})")
    chunk = secrets.token_bytes(1000)
    st, r = call("PUT", f"{W}/api/up/chunk?name={name}&i=0", OCT, chunk, 120)
    check(st == 200 and r["done"] == 1, f"up/chunk Telegram'ga ({st} {r})")
    cover = secrets.token_bytes(300)
    st, r = call("PUT", f"{W}/api/up/cover?name={name}", OCT, secrets.token_bytes(262145))
    check(st == 422, f"katta muqova 422 ({st})")
    st, r = call("PUT", f"{W}/api/up/cover?name={name}", OCT, cover, 120)
    check(st == 200 and r.get("ok"), f"up/cover ({st} {r})")
    st, r = call("POST", f"{W}/api/up/complete", H, {"name": name, "title": "E2E sinov video", "kind": 0, "secs": 5})
    check(st == 200 and r.get("ok"), f"up/complete ({st} {r})")

    # 5) ko'rish: lenta, muqova, bo'lak (Telegram'dan oqim), ko'rishlar soni
    st, r = call("GET", f"{W}/api/feed?kind=0&q=e2e%20sinov", H)
    item = next((v for v in (r.get("items", []) if st == 200 else []) if v["id"] == name), None)
    check(item is not None, "yuklangan video lentada")
    check(item["size"] == 1000 and item["key"] == key and item["cover"] == 1 and item["media"] == name, f"lenta maydonlari (hajm, kalit, muqova) {item}")
    st, r = call("GET", f"{W}/api/thumb?name={name}", H, None, 120)
    check(st == 200 and r == cover, f"muqova Telegram'dan aynan qaytdi ({st})")
    st, r = call("GET", f"{W}/api/chunk?name={name}&i=0", H, None, 120)
    check(st == 200 and r == chunk, f"bo'lak Telegram'dan aynan qaytdi ({st})")
    st, r = call("GET", f"{W}/api/chunk?name={name}&i=5", H); check(st == 400, f"mavjud bo'lmagan bo'lak 400 ({st})")
    st, r = call("GET", f"{W}/api/my", H)
    check(st == 200 and [v["id"] for v in r["items"]] == [name], "/api/my: faqat o'zining videosi")
    st, r = call("POST", f"{W}/api/view", H, {"id": name}); check(st == 200, "view +1")
    st, r = call("GET", f"{W}/api/feed?kind=0&q=e2e%20sinov", H)
    check(st == 200 and next(v for v in r["items"] if v["id"] == name)["views"] == 1, "ko'rishlar soni 1")
finally:
    # 5) tozalash: Telegram xabarlari, video, fayl, sessiya, foydalanuvchi
    try:
        mids = []
        if name:
            res = sql([{"sql": "select msg_ids || ',' || cover_msg from am_files where name = ?", "args": [t(name)]}])
            rows = res[0]["result"]["rows"]
            mids = [x for x in (rows[0][0]["value"].split(",") if rows else []) if x]
        for m in mids:
            call("POST", f"https://api.telegram.org/bot{BOT}/deleteMessage", None, {"chat_id": int(os.environ.get("STORAGE_CHANNEL_ID", "0")), "message_id": int(m)})
        sql([{"sql": "delete from am_videos where id = ?", "args": [t(name or "-")]},
             {"sql": "delete from am_files where name = ?", "args": [t(name or "-")]},
             {"sql": "delete from am_sessions where user_id = ?", "args": [t(uid)]},
             {"sql": "delete from am_users where id = ?", "args": [t(uid)]}])
        print("tozalandi")
    except Exception as e:  # tozalash xatosi sinovni yiqitmaydi
        print("tozalashda xato:", e)
print("hammasi yaxshi")
