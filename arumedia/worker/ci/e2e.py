"""UZ: ARUmedia worker E2E: seed -> lenta -> (sinov foydalanuvchisi) yuklash 18 MiB oqimi -> lentada ko'rinadi -> tozalash.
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
            body = r.read(); return r.status, (json.loads(body) if body[:1] in (b"{", b"[") else body)
    except urllib.error.HTTPError as e:
        body = e.read(); return e.code, (json.loads(body) if body[:1] in (b"{", b"[") else body)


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
st, r = call("POST", f"{W}/api/seed"); check(st == 401, "seed adminsiz 401")

# 2) namunaviy ma'lumot va lenta
st, r = call("POST", f"{W}/api/seed", {"X-Admin-Key": AK}); check(st == 200 and r.get("count") == 14, f"seed 14 ta ({st} {r})")
st, r = call("GET", f"{W}/api/feed?kind=0"); check(st == 200 and len(r["items"]) >= 8, "oddiy lenta >= 8")
st, r = call("GET", f"{W}/api/feed?kind=1"); check(st == 200 and len(r["items"]) >= 6, "qisqa lenta >= 6")
st, r = call("GET", f"{W}/api/feed?kind=0&q=toshkent"); check(st == 200 and len(r["items"]) == 1, "qidiruv 'toshkent' = 1")

# 3) sinov foydalanuvchisi va sessiya (Google o'rniga bazaga to'g'ridan-to'g'ri)
uid = "ue2e" + secrets.token_hex(6)  # 16 belgi
token = secrets.token_hex(32); th = hashlib.sha256(token.encode()).hexdigest(); now = int(time.time() * 1000)
sql([{"sql": "insert into am_users (id, google_sub, email, name, picture, created_at, last_login_at) values (?,?,?,?,?,?,?)",
      "args": [t(uid), t("e2e-" + uid), t("e2e@example.com"), t("E2E Sinov"), t(""), i(now), i(now)]},
     {"sql": "insert into am_sessions (token_hash, user_id, created_at, expires_at) values (?,?,?,?)",
      "args": [t(th), t(uid), i(now), i(now + 3600000)]}])
H = {"Authorization": f"Bearer {token}"}
st, r = call("GET", f"{W}/api/me", H); check(st == 200 and r["user"]["id"] == uid, "/api/me sessiya bilan")

name = None
try:
    # 4) yuklash: 1000 bayt = 1 bo'lak
    st, r = call("POST", f"{W}/api/up/init", H, {"size": 1000, "key": secrets.token_hex(16)})
    check(st == 200 and r["chunk"] == 18 * 1024 * 1024 and r["done"] == 0, f"up/init ({st} {r})")
    name = r["name"]
    st, r = call("PUT", f"{W}/api/up/chunk?name={name}&i=1", {**H, "Content-Type": "application/octet-stream"}, secrets.token_bytes(1000))
    check(st == 409, f"tartibsiz bo'lak 409 ({st})")
    st, r = call("PUT", f"{W}/api/up/chunk?name={name}&i=0", {**H, "Content-Type": "application/octet-stream"}, secrets.token_bytes(999))
    check(st == 422, f"noto'g'ri hajm 422 ({st})")
    st, r = call("PUT", f"{W}/api/up/chunk?name={name}&i=0", {**H, "Content-Type": "application/octet-stream"}, secrets.token_bytes(1000), 120)
    check(st == 200 and r["done"] == 1, f"up/chunk Telegram'ga ({st} {r})")
    st, r = call("POST", f"{W}/api/up/complete", H, {"name": name, "title": "E2E sinov video", "kind": 0, "secs": 5})
    check(st == 200 and r.get("ok"), f"up/complete ({st} {r})")
    st, r = call("GET", f"{W}/api/feed?kind=0&q=e2e%20sinov")
    check(st == 200 and any(v["id"] == name for v in r["items"]), "yuklangan video lentada")
finally:
    # 5) tozalash: Telegram xabarlari, video, fayl, sessiya, foydalanuvchi
    try:
        mids = []
        if name:
            res = sql([{"sql": "select msg_ids from am_files where name = ?", "args": [t(name)]}])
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
