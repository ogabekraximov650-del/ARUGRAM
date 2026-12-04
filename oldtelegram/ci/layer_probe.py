"""Server qaysi TL qatlamlarini (layer) qabul qilishini tekshiradi. Natija: layer_probe.txt (oddiy getConfig, zararsiz)."""
import asyncio, os, sqlite3, sys
from pyrogram import Client
from pyrogram.raw import functions, types

async def main(session, out):
    c = sqlite3.connect(f"file:{session}.session?mode=ro", uri=True)
    api_id = int(c.execute("SELECT api_id FROM sessions").fetchone()[0] or 0) or int(os.environ["TG_API_ID"])
    app = Client(session, api_id=api_id, api_hash=os.environ["TG_API_HASH"], no_updates=True)
    lines = []
    async with app:
        for n in list(range(8, 40)) + list(range(40, 200, 4)):
            q = functions.InvokeWithLayer(layer=n, query=functions.InitConnection(
                api_id=api_id, device_model="Android", system_version="10", app_version="1.2.4",
                system_lang_code="en", lang_pack="", lang_code="en", query=functions.help.GetConfig()))
            try:
                r = await app.invoke(q)
                lines.append(f"{n}: OK {type(r).__name__}")
            except Exception as e:
                lines.append(f"{n}: {type(e).__name__} {str(e)[:90]!r}")
    open(out, "w").write("\n".join(lines))
    print("\n".join(lines))

asyncio.run(main(sys.argv[1], sys.argv[2]))
