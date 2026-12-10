#!/usr/bin/env bash
# UZ: vd import uchun bitta buyruq. Ishlatish:
#     ci/vd.sh ci/specs/shounen_jack_1967.json
# Nima qiladi: spec -> `ci/agent_cmd.json` (mode=vdimport) -> commit+push -> ikkinchi
# akkaunt repo'sida `vdimport.yml` ishga tushadi -> navbat kuzatiladi va qisqa hisobot.
# Kodsiz (faqat video qo'shish) — kod sinxronlashini kutish shart emas.
set -euo pipefail
R=$(cd "$(dirname "$0")/.." && pwd)
REPO=ogabekraximov650-del/ARUGRAM
SPEC=${1:?spec fayli kerak: ci/vd.sh ci/specs/<nom>.json}

cd "$R"
python3 - "$SPEC" <<'PY'
import json, sys
spec = json.load(open(sys.argv[1]))
try:
    ts = int(json.load(open("ci/agent_cmd.json")).get("ts", 0))
except Exception:
    ts = 0
json.dump({"mode": "vdimport", "arg1": json.dumps(spec, separators=(",", ":")), "ts": ts + 1},
          open("ci/agent_cmd.json", "w"), separators=(",", ":"))
print(f"spec: {len(spec)} fayl, ts={ts + 1}")
PY

git add -- ci/agent_cmd.json
git commit -q -m "agent: vd import ($(basename "$SPEC"))"
git push -q origin main

agent_run() {
  gh run list -R "$REPO" --workflow anibla-agent.yml --limit 1 --json databaseId -q '.[0].databaseId'
}

sleep 20
RID=$(agent_run)
for _ in $(seq 1 22); do
  s=$(gh run view "$RID" -R "$REPO" --json status,conclusion -q '.status + "/" + (.conclusion // "-")')
  case "$s" in completed/*) break ;; esac
  sleep 15
done
echo "agent: $s (run $RID)"
gh run view "$RID" -R "$REPO" --log 2>/dev/null |
  sed 's/^[a-z]*\t[^\t]*\t[^ ]* //' |
  grep -E "dispatch ->|run [0-9]+: .*(failure|success)|== yakun|== XATO|stage: |epadd: " | tail -20
