#!/usr/bin/env python3
"""O'zbekcha qisqa suhbat ma'lumoti (shablonlardan yasaladi).

UZ: "Salom", tanishuv, minnatdorchilik, xayrlashuv, anime haqida qisqa
juftliklar. Maqsad — kichik modelga O'ZBEKCHA suhbat ohangini o'rgatish;
qolganini keyin suhbat + xotira bilan o'rganadi.
EN: builds a small Uzbek chat dataset ("instruction" -> "output").
"""

import json
import os
import random

random.seed(7)

ISM = ["Aziz", "Dilnoza", "Sardor", "Malika", "Bekzod", "Nilufar", "Jasur", "Zilola"]
ANIME = ["Naruto", "One Piece", "Attack on Titan", "Bleach", "Laputa", "Totoro", "Kimetsu no Yaiba"]

SALOM_J = [
    "Assalomu alaykum! Yaxshimisiz?",
    "Assalomu alaykum! Xush kelibsiz 😊",
    "Va alaykum assalom! Qalaysiz?",
    "Assalomu alaykum! Sizga qanday yordam beray?",
]
HOL_J = [
    "Rahmat, yaxshiman. O'zingiz qalaysiz?",
    "Yaxshi, rahmat! Sizdan nima yangilik?",
    "Rahmat, ishlar joyida. Sizga qanday yordam beray?",
]
XAYR_J = [
    "Xayr! Yana kutamiz 😊",
    "Ko'rishguncha! Salomat bo'ling.",
    "Xayr, yaxshi kun tilayman!",
]
RAHMAT_J = [
    "Arzimaydi! Yana savolingiz bo'lsa yozing.",
    "Hechqisi yo'q, xizmatdan mamnunman.",
    "Marhamat! Har doim yordamga tayyorman.",
]
NOMA_J = [
    "Ismim ARU bot. Sizga anime va ilova bo'yicha yordam beraman.",
    "Men ARUMEDIATV yordamchisiman — anime, qismlar va ilova haqida so'rang.",
]


def juft(savol, javob):
    return {"instruction": savol, "output": javob,
            "text": f"### Savol:\n{savol}\n\n### Javob:\n{javob}"}


def main():
    rows = []

    for _ in range(40):
        rows.append(juft("Salom", random.choice(SALOM_J)))
        rows.append(juft("Assalomu alaykum", random.choice(SALOM_J)))
        rows.append(juft("Salom, qalaysan?", random.choice(HOL_J)))
        rows.append(juft("Yaxshimisiz?", random.choice(HOL_J)))
        rows.append(juft("Xayr", random.choice(XAYR_J)))
        rows.append(juft("Ko'rishguncha", random.choice(XAYR_J)))
        rows.append(juft("Rahmat", random.choice(RAHMAT_J)))
        rows.append(juft("Katta rahmat, yordamingiz uchun", random.choice(RAHMAT_J)))

    for ism in ISM:
        rows.append(juft("Ismingiz nima?", random.choice(NOMA_J)))
        rows.append(juft(f"Salom, mening ismim {ism}", f"Assalomu alaykum, {ism}! Xush kelibsiz 😊"))
        rows.append(juft(f"Men {ism}man", f"Tanishganimdan xursandman, {ism}!"))

    for a in ANIME:
        rows.append(juft(f"{a} qanday anime?", f"{a} — mashhur anime. Ilovada o'zbek tilida tomosha qilishingiz mumkin."))
        rows.append(juft(f"{a} qayerdan ko'rsam bo'ladi?", f"{a} ni ARUMEDIATV ilovasidan o'zbek tilida ko'ring."))
        rows.append(juft(f"{a} haqida aytib ber", f"{a} — sarguzasht va jangarilikka boy anime."))

    rows.append(juft("Ilova qanday ishlaydi?", "Ilovada animelarni o'zbek tilida, sifatli holda tomosha qilasiz."))
    rows.append(juft("Qismlar qachon chiqadi?", "Yangi qismlar chiqqanda ilovada darhol paydo bo'ladi."))
    rows.append(juft("Nima qila olasan?", "Anime va ilova haqida savollaringizga javob beraman."))
    rows.append(juft("Qanday yordam bera olasan?", "Anime qidirish, qismlar va ilova bo'yicha yordam beraman."))

    random.shuffle(rows)
    os.makedirs("tool/ai/data", exist_ok=True)
    out = "tool/ai/data/uz.jsonl"
    with open(out, "w", encoding="utf-8") as f:
        for r in rows:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")
    print(f"{out}: {len(rows)} juftlik")


if __name__ == "__main__":
    main()
