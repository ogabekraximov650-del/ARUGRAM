#!/usr/bin/env python3
"""UZ: taqqoslash natijalarini (har qatorda bitta JSON) jadvalga yig'adi. EN: collects benchmark JSON lines into a Markdown table. RU: собирает JSON-строки в таблицу Markdown.
Usage: summarize.py results.jsonl > summary.md"""
import json, sys

rows = [json.loads(l) for l in open(sys.argv[1]) if l.strip().startswith("{")]
label = lambda r: f'{r["backend"]} [{r["mode"]}]'
order = ["insert", "point_select", "index_select", "range_scan", "update", "aggregate", "delete"]
names = {"insert": "INSERT (1000 qator/tranzaksiya)", "point_select": "Nuqtali o'qish (PK)", "index_select": "Indeks bo'yicha qidiruv (~100 qator)",
         "range_scan": "Diapazon + ORDER BY + LIMIT 100", "update": "UPDATE (100/tranzaksiya)", "aggregate": "COUNT/SUM/MIN/MAX (butun jadval)", "delete": "DELETE (100/tranzaksiya)"}
base = next((r for r in rows if r["backend"] == "sqlite" and r["mode"].startswith("durable")), None)

print("## UZCODERSDB taqqoslash / benchmark (ops/sec — katta yaxshi / higher is better)\n")
print(f'Qatorlar soni / rows: **{rows[0]["n"] if rows else "?"}**. Qavs ichida: SQLite (fsync) ga nisbatan / relative to SQLite (fsync).\n')
print("| Yuklama | " + " | ".join(label(r) for r in rows) + " |")
print("|---|" + "---:|" * len(rows))
for w in order:
    cells = []
    for r in rows:
        x = r["results"].get(w)
        if not x: cells.append("—"); continue
        v = x["ops_per_sec"]
        rel = ""
        if base and base["results"].get(w):
            rel = f' ({v / base["results"][w]["ops_per_sec"]:.2f}×)'
        cells.append(f"{v:,.0f}{rel}")
    print(f"| {names[w]} | " + " | ".join(cells) + " |")
ci = []
for r in rows:
    x = r["results"].get("create_index")
    ci.append(f'{x["secs"] * 1000:.1f} ms' if x else "—")
print("| CREATE INDEX (ms, kichik yaxshi) | " + " | ".join(ci) + " |")
print("| Eng ko'p RAM (MB, faqat jarayon ichidagi) | " + " | ".join((f'{r["rss_mb"]:.1f}' if r["in_process"] else "n/a (server)") for r in rows) + " |")
print("\n> Eslatma: PostgreSQL/MySQL — alohida server (tarmoq orqali), UZCODERSDB/SQLite — jarayon ichida. Shuning uchun ularni to'g'ridan-to'g'ri solishtirish adolatsiz: so'rov boshiga tarmoq kechikishi bor. SQLite bilan solishtirish eng adolatli.")
print("> Note: PostgreSQL/MySQL are client-server (network round-trip per statement); UZCODERSDB and SQLite are in-process. The SQLite comparison is the fair one.")
