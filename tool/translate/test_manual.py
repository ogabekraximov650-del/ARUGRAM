"""Sinov: `python3 tool/translate/test_manual.py` — qo'lda tarjima: `sahifa.raqam#` matnini tahlil qilish va pufakchalarni JSON'ga saqlash/o'qish."""
import ast, json, re
from pathlib import Path

src = Path(__file__).with_name("translate.py").read_text()
tree = ast.parse(src)
want_f = {"tidy_uz", "parse_manual", "serialize_groups", "load_groups", "keep_group"}
body = [n for n in tree.body if (isinstance(n, ast.FunctionDef) and n.name in want_f)
        or (isinstance(n, ast.Assign) and any(getattr(t, "id", "") in ("MARK_RE", "JUNK_WORDS", "SFX_WORDS", "SHORT_OK", "_TIDY", "GLOSSARY") for t in n.targets))]
ns = {"re": re, "json": json}
exec(compile(ast.Module(body, []), "translate.py", "exec"), ns)

text = "1.1# salom\n1.2# qayerga\nketyapsan?\n2.1 bilmayman\n  3.10 :  oxirgi\nmarker yo'q qator"
m = ns["parse_manual"](text)
assert m[(1, 1)] == "salom", m
assert m[(1, 2)] == "qayerga ketyapsan?", m
assert m[(2, 1)] == "bilmayman", m
assert m[(3, 10)] == "oxirgi marker yo'q qator", m
groups = [[{"box": (1, 2, 30, 40), "boxes": [(1, 2, 10, 20), (12, 22, 30, 40)], "text": "x"}], []]
back = ns["load_groups"](json.dumps(ns["serialize_groups"](groups)))
assert back[0][0]["box"] == (1, 2, 30, 40) and back[0][0]["boxes"][1] == (12, 22, 30, 40) and back[1] == [], back
kg = ns["keep_group"]
assert not kg({"text": "26 {o", "conf": 0.6}), "shovqin saqlanib qoldi"
assert not kg({"text": "Merakiscans.com Translator YuJJun", "conf": 0.9}), "kredit saqlanib qoldi"
assert not kg({"text": "HAAH", "conf": 0.1}), "past ishonch"
assert not kg({"text": "Haah", "conf": 0.9}), "ovoz effekti saqlanib qoldi"
assert not kg({"text": "Yz", "conf": 0.9}), "1-2 harfli shovqin"
assert kg({"text": "No", "conf": 0.9}) and kg({"text": "I NEVER EXPECTED THIS", "conf": 0.9}) and kg({"text": "E-RANK HUNTER;", "conf": 0.8}) and kg({"text": "", "conf": 0.0})
assert ns["tidy_uz"]("e\u2011rank \u201cJin\u2011Woo\u201d o\u2018zi") == 'E-rank "Jin-Woo" o\'zi', ns["tidy_uz"]("e\u2011rank")
print("test_manual: OK")

# group_dets: oq pufakcha matni va boshqa fondagi matn alohida guruh (taxta matniga "WHAT'S THIS?" qo'shilib ketmasin)
src2 = Path(__file__).with_name("translate.py").read_text()
tree2 = ast.parse(src2)
want2 = {"group_dets", "_rot_quad"}
body2 = [n for n in tree2.body if isinstance(n, ast.FunctionDef) and n.name in want2]
import os
ns2 = {"re": re, "json": json, "os": os}
exec(compile(ast.Module(body2, []), "translate.py", "exec"), ns2)
dets = [{"box": (100, 100, 300, 130), "text": "DAILY QUEST", "conf": 0.9, "white": False},
        {"box": (110, 140, 310, 170), "text": "PUSH UP", "conf": 0.9, "white": False},
        {"box": (120, 180, 320, 210), "text": "WHAT'S THIS", "conf": 0.9, "white": True}]
gg = ns2["group_dets"](dets, "english")
assert len(gg) == 2, gg
assert sorted(g["text"] for g in gg) == ["DAILY QUEST PUSH UP", "WHAT'S THIS"], gg
dets2 = [{"box": (100, 100, 300, 130), "text": "HELLO THERE", "conf": 0.9}, {"box": (110, 140, 310, 170), "text": "MY FRIEND", "conf": 0.9}]
assert len(ns2["group_dets"](dets2, "english")) == 1   # eski xatti-harakat (white yo'q) saqlanadi
print("test_manual (group_dets white): OK")
