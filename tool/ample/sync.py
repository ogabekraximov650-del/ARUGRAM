#!/usr/bin/env python3
"""UZ: Ample (libSQL) <-> Supabase sinxronlash. Ample ASOSIY baza, Supabase — bir tomonlama ZAXIRA.
EN: Ample (libSQL) is the primary DB, Supabase is a one-way backup.
RU: Ample - osnovnaya baza, Supabase - odnostoronnyaya rezervnaya kopiya.

Rejimlar / modes:
  schema        worker/src/*.rs dagi CREATE TABLE/INDEX ni Ample'da yaratadi
  to-ample      Supabase -> Ample (dastlabki ko'chirish, yoki Supabase'ga qaytgandan keyin)
  to-supabase   Ample -> Supabase (davriy zaxira; Supabase'da ortiqcha qatorlar o'chiriladi)
  check         ikkala bazada qatorlar sonini solishtiradi
  fix-seq       Supabase identity ketma-ketliklarini max(id) ga o'rnatadi (psycopg2 kerak)
Env: ENCODE_TOKEN (kalit). Hech qanday sir chop etilmaydi / secrets are never printed.
"""
import base64, json, os, re, subprocess, sys, time, urllib.request, urllib.error, glob

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
SKIP = {"aru_errlog", "sqlite_sequence", "kv_conf", "kv_marks", "jr_state"}  # xato jurnali ko'chirilmaydi / error log is not copied
UA = "arumediatv-sync/1.0"


def dec(name):
    k = os.environ.get("ENCODE_TOKEN", "").strip()
    if not k:
        sys.exit("ENCODE_TOKEN yo'q")
    out = subprocess.run(["openssl", "enc", "-d", "-aes-256-cbc", "-pbkdf2", "-iter", "200000", "-pass", "env:K",
                          "-in", os.path.join(ROOT, "tool/migrate", name)], capture_output=True, text=True, env={**os.environ, "K": k})
    try:
        return json.loads(out.stdout)
    except Exception:
        sys.exit(f"{name} ochilmadi")


class Db:
    def __init__(self, kind):
        self.kind = kind
        if kind == "ample":
            c = dec("ample.enc")
            self.url, self.tok = c["url"].rstrip("/"), c["token"]
        else:
            c = dec("supabase_rpc.enc")
            self.url, self.anon, self.k = c["url"].rstrip("/"), c["anon"], c["k"]

    def run(self, stmts, tries=4):
        reqs = [{"type": "execute", "stmt": {"sql": s, "args": a}} for s, a in stmts] + [{"type": "close"}]
        for i in range(tries):
            try:
                if self.kind == "ample":
                    body = json.dumps({"requests": reqs}).encode()
                    r = urllib.request.Request(self.url + "/v2/pipeline", data=body, headers={
                        "Authorization": "Bearer " + self.tok, "Content-Type": "application/json", "User-Agent": UA})
                else:
                    body = json.dumps({"k": self.k, "req": {"requests": reqs}}).encode()
                    r = urllib.request.Request(self.url + "/rest/v1/rpc/aru_pipeline", data=body, headers={
                        "apikey": self.anon, "Authorization": "Bearer " + self.anon, "Content-Type": "application/json", "User-Agent": UA})
                with urllib.request.urlopen(r, timeout=120) as f:
                    d = json.loads(f.read().decode())
                out = []
                for item in d["results"][:len(stmts)]:
                    if item["type"] == "error":
                        raise RuntimeError(item["error"]["message"][:300])
                    out.append(item["response"]["result"])
                return out
            except RuntimeError:
                raise
            except Exception as e:
                if i == tries - 1:
                    raise RuntimeError(f"{self.kind}: {str(e)[:200]}")
                time.sleep(2 * (i + 1))

    def one(self, sql, args=None):
        return self.run([(sql, args or [])])[0]


def val(c):
    t = c.get("type")
    if t == "null":
        return None
    return c.get("value") if t != "blob" else base64.b64decode(c.get("base64", ""))


def rows(res):
    return [[c for c in row] for row in res["rows"]]


def tables(db):
    if db.kind == "ample":
        r = db.one("select name from sqlite_master where type='table' order by name")
    else:
        r = db.one("select table_name from information_schema.tables where table_schema='arumediatv' and table_type='BASE TABLE' order by 1")
    # `am_*` — Ample'dagi boshqa loyiha jadvallari; tegilmaydi / other project's tables, untouched.
    return [val(x[0]) for x in rows(r) if val(x[0]) not in SKIP and not val(x[0]).startswith(("sqlite_", "am_", "arch_"))]


def cols_types_pk(db, t):
    """([(ustun, tur)], [pk ustunlari]) / ([(column, type)], [pk columns])"""
    if db.kind == "ample":
        r = db.one(f"select name, type, pk from pragma_table_info('{t}')")
        ct = [(val(x[0]), val(x[1]) or "") for x in rows(r)]
        pk = [val(x[0]) for x in sorted(rows(r), key=lambda x: int(val(x[2]) or 0)) if int(val(x[2]) or 0) > 0]
        return ct, pk
    r = db.one(f"select column_name, data_type from information_schema.columns where table_schema='arumediatv' and table_name='{t}' order by ordinal_position")
    ct = [(val(x[0]), val(x[1])) for x in rows(r)]
    p = db.one(f"select a.attname from pg_index i join pg_attribute a on a.attrelid=i.indrelid and a.attnum=any(i.indkey) where i.indrelid='arumediatv.{t}'::regclass and i.indisprimary order by array_position(i.indkey::int2[], a.attnum)")
    return ct, [val(x[0]) for x in rows(p)]


def cols_pk(db, t):
    ct, pk = cols_types_pk(db, t)
    return [c for c, _ in ct], pk


def lite_type(t):
    t = (t or "").lower()
    if "int" in t:
        return "INTEGER"
    if any(x in t for x in ("double", "real", "float", "numeric")):
        return "REAL"
    if "bytea" in t or "blob" in t:
        return "BLOB"
    return "TEXT"


def ddl():
    out_t, out_i = [], []
    pat = re.compile(r'"(CREATE (?:UNIQUE )?(?:TABLE|INDEX) IF NOT EXISTS .*?)"\s*,', re.S)
    for f in sorted(glob.glob(os.path.join(ROOT, "worker/src/*.rs"))):
        for m in pat.finditer(open(f, encoding="utf-8").read()):
            sql = m.group(1).replace("\\n", "\n").replace('\\"', '"')
            sql = re.sub(r"\\\n\s*", " ", sql)
            if "{" in sql or "}" in sql:
                continue
            (out_t if " TABLE " in sql[:20] else out_i).append(sql)
    seen, res = set(), []
    for s in out_t + out_i:
        k = re.sub(r"\s+", " ", s)
        if k not in seen:
            seen.add(k)
            res.append(s)
    return res


def cmd_schema(a, su):
    n = 0
    for s in ddl():
        try:
            a.one(s)
            n += 1
        except RuntimeError:
            pass  # ustunlar quyida qo'shilgach indekslar qayta uriniladi
    have = set(tables(a))
    for t in tables(su):
        ct, pk = cols_types_pk(su, t)
        if t not in have:
            body = ", ".join('"%s" %s' % (c, lite_type(ty)) for c, ty in ct)
            if pk:
                body += ", PRIMARY KEY (" + ",".join('"%s"' % c for c in pk) + ")"
            a.one(f'CREATE TABLE IF NOT EXISTS "{t}" ({body})')
            print("jadval yaratildi (Supabase sxemasidan):", t)
            continue
        ac, _ = cols_pk(a, t)
        for c, ty in ct:
            if c not in ac:
                a.one(f'ALTER TABLE "{t}" ADD COLUMN "{c}" {lite_type(ty)}')
                print("ustun qo'shildi:", t, c)
    bad = 0
    for s in ddl():
        try:
            a.one(s)
        except RuntimeError as e:
            bad += 1
            print("DDL xato:", str(e)[:100], "|", re.sub(r"\s+", " ", s)[:60])
    print("DDL tayyor, xatolar:", bad)


def cmd_copy(src, dst, delete_extra):
    total = 0
    for t in tables(dst):
        try:
            scols, _ = cols_pk(src, t)
        except RuntimeError:
            scols = []
        dcols, pk = cols_pk(dst, t)
        cols = [c for c in dcols if c in scols]
        if not cols:
            print(f"{t}: manbada yo'q, o'tkazib yuborildi")
            continue
        q = ",".join('"%s"' % c for c in cols)
        order = ",".join('"%s"' % c for c in (pk or cols[:1]))
        ph = ",".join("?" * len(cols))
        off, n, keys = 0, 0, set()
        while True:
            r = src.one(f'select {q} from "{t}" order by {order} limit 200 offset {off}')
            rs = rows(r)
            if not rs:
                break
            stm = [(f'insert or replace into "{t}" ({q}) values ({ph})', row) for row in rs]
            for i in range(0, len(stm), 50):
                dst.run(stm[i:i + 50])
            if pk:
                for row in rs:
                    keys.add(tuple(str(val(row[cols.index(c)])) for c in pk))
            n += len(rs)
            off += 200
            if len(rs) < 200:
                break
        gone = 0
        if delete_extra and pk and all(c in cols for c in pk):
            pq = ",".join('"%s"' % c for c in pk)
            ex = rows(dst.one(f'select {pq} from "{t}"'))
            dels = []
            for row in ex:
                kk = tuple(str(val(c)) for c in row)
                if kk not in keys:
                    dels.append((f'delete from "{t}" where ' + " and ".join('"%s"=?' % c for c in pk), list(row)))
            for i in range(0, len(dels), 50):
                dst.run(dels[i:i + 50])
            gone = len(dels)
        total += n
        print(f"{t}: {n} qator" + (f", {gone} ortiqcha o'chirildi" if gone else ""))
    print("jami qator:", total)


def cmd_check(am, su):
    bad = 0
    for t in tables(am):
        try:
            a = int(val(rows(am.one(f'select count(*) from "{t}"'))[0][0]))
            s = int(val(rows(su.one(f'select count(*) from "{t}"'))[0][0]))
        except RuntimeError as e:
            print(f"{t}: tekshirib bo'lmadi ({str(e)[:60]})")
            bad += 1
            continue
        flag = "" if a == s else "  <-- FARQ"
        bad += a != s
        print(f"{t}: ample={a} supabase={s}{flag}")
    print("farqli jadvallar:", bad)
    return bad


def cmd_fix_seq():
    """Supabase'da identity ketma-ketliklarini max(id) ga o'rnatadi (Ample'dan qaytishda id to'qnashmasligi uchun). Env: ENCODE_TOKEN."""
    import psycopg2
    cfg = dec("supabase_pg.enc")
    ref, region = cfg["ref"], cfg.get("region", "ap-northeast-1")
    cands = [(f"aws-0-{region}.pooler.supabase.com", f"{cfg['user']}.{ref}"), (f"aws-1-{region}.pooler.supabase.com", f"{cfg['user']}.{ref}"),
             (f"db.{ref}.supabase.co", cfg["user"])]
    conn = None
    for h, u in cands:
        try:
            conn = psycopg2.connect(host=h, port=5432, user=u, password=cfg["password"], dbname=cfg["db"], connect_timeout=15, sslmode="require")
            break
        except Exception:
            continue
    if not conn:
        sys.exit("Supabase'ga ulanib bo'lmadi")
    cur = conn.cursor()
    cur.execute("select table_name, column_name from information_schema.columns where table_schema='arumediatv' and is_identity='YES'")
    for t, c in cur.fetchall():
        cur.execute(f'select pg_get_serial_sequence(\'arumediatv."{t}"\', %s)', (c,))
        seq = cur.fetchone()[0]
        if not seq:
            continue
        cur.execute(f'select coalesce(max("{c}"),0) from arumediatv."{t}"')
        m = int(cur.fetchone()[0])
        cur.execute("select setval(%s, %s, true)", (seq, max(m, 1)))
        print(f"{t}.{c}: ketma-ketlik -> {max(m, 1)}")
    conn.commit()


if __name__ == "__main__":
    mode = sys.argv[1] if len(sys.argv) > 1 else ""
    if mode == "fix-seq":
        cmd_fix_seq()
        sys.exit(0)
    am, su = Db("ample"), Db("supa")
    if mode == "schema":
        cmd_schema(am, su)
    elif mode == "to-ample":
        cmd_copy(su, am, delete_extra=True)
    elif mode == "to-supabase":
        cmd_copy(am, su, delete_extra=True)
    elif mode == "check":
        sys.exit(1 if cmd_check(am, su) else 0)
    else:
        sys.exit(__doc__)
