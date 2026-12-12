# Modelni o'qitish — qisqacha

Maqsad: kichik modelni **o'zbekcha suhbat ohangiga** o'rgatish (Actions'da, GPU'siz).
Model ravonlikni saqlaydi; o'ziga xos bilim esa suhbat + xotira orqali qo'shiladi.

## 1. Nima kerak

- Repo + GitHub Actions (ochiq repo = bepul daqiqalar).
- GPU **shart emas** (CPU yetadi, 135M uchun ~20–40 daqiqa).
- API kaliti shart emas.

## 2. Ma'lumot formati (`jsonl`, har qator — bitta juftlik)

```json
{"instruction": "Salom", "output": "Assalomu alaykum! Yaxshimisiz?", "text": "### Savol:\nSalom\n\n### Javob:\nAssalomu alaykum! Yaxshimisiz?"}
```

`text` — model o'qiydigan yakuniy ko'rinish. `instruction`/`output` — odam o'qishi uchun.

## 3. Ma'lumot filtri (majburiy)

O'qitishdan **oldin** har juftlik tekshiriladi:

| Qoida | Amal |
|---|---|
| Dublikat (aniq/o'xshash) | olib tashlanadi |
| Uzunlik: savol 3–300, javob 5–500 belgi | chetdagilar chiqariladi |
| Til: o'zbekcha (lotin/kirill) ulushi ≥ 70% | boshqa til — chiqariladi |
| Telefon, email, URL, `@username`, token | **o'chiriladi** |
| Bir xil savolga ziddiyatli javob | oxirgisi yoki ko'p tanlangani qoladi |
| Siz tuzatgan javob | tuzatilgan varianti olinadi |
| Bo'sh/ma'nosiz javob | chiqariladi |

Filter `jsonl` ga qo'llanadi — modelga keyin "qo'shib" bo'lmaydi.

## 4. O'qitish (buyruq)

```bash
python3 tool/ai/make_data.py          # 1) ma'lumot yasash (shablonlardan)
python3 tool/ai/train_lora.py         # 2) LoRA o'qitish + namuna javoblar
```

Actions'da: `ci/ai_cmd.json` ni push qilish yoki **Actions → AI o'qitish → Run workflow**.
Sozlamalar: `AI_BASE` (poydevor model), `AI_EPOCHS` (epoch), `AI_MAXLEN` (token uzunligi).

Natija: `tool/ai/adapter/` (LoRA adapteri, ~5–20 MB) + `ci/ai_out.txt` (loss, namuna javoblar).

## 5. Sifatni tekshirish

`ci/ai_out.txt` oxiridagi namunalarga qarang:

```
>> Salom
Assalomu alaykum! Yaxshimisiz?
```

- Javob boshqa tilda/qandaydir harflar bo'lsa → ma'lumot ko'paytirish yoki model hajmini oshirish kerak.
- Bir xil gapni takrorlasa → **overfitting**: epoch kamaytiring (3 → 2), ma'lumot ko'paytiring.

## 6. Davriy takror (o'sish)

```
har xabar        → ai_xotira.md ga fakt/qoida yoziladi (darhol ta'sir)
har hafta        → suhbatlardan toza jsonl yig'iladi
har 2–4 hafta    → LoRA qayta o'qitiladi (20–40 daq), eski adapter almashtiriladi
```

## 7. Halol chegaralar

| Narsa | Holat |
|---|---|
| 135M model bilan qisqa javoblar ("Salom", "rahmat") | ✅ ishlaydi |
| 135M bilan erkin, aqlli suhbat | ❌ juda sodda |
| 0.5B–1B (CPU'da 1–3 soat) | ⚠️ yaxshiroq, lekin API darajasida emas |
| Har xabar bilan og'irliklarni yangilash | ❌ yo'q (GPU + model buzilishi) |
| Suhbatdan darhol o'rganish | ✅ xotira (retrieval) orqali |
