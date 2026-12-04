# Stub servislarni (S<slot>x<k>) va manifest bloklarini yaratadi. Ishga tushirish: python3 gen_stub_services.py
import os, re
K, S = 24, 10
base = os.path.join(os.path.dirname(__file__), "..", "app", "src", "main")
d = os.path.join(base, "java/uz/aruspace/app/engine/svc"); os.makedirs(d, exist_ok=True)
L = ["package uz.aruspace.app.engine.svc", "", "import uz.aruspace.app.engine.StubService", ""]
L += [f"class S{s}x{k} : StubService()" for s in range(S) for k in range(K)]
open(os.path.join(d, "StubServices.kt"), "w").write("\n".join(L) + "\n")
mp = os.path.join(base, "AndroidManifest.xml"); m = open(mp).read()
m = re.sub(r"        <!-- BEGIN STUB SERVICES.*?END STUB SERVICES -->\n?", "", m, flags=re.S)
B = ["        <!-- BEGIN STUB SERVICES (avtomatik) -->"]
B += [f'        <service android:name="uz.aruspace.app.engine.svc.S{s}x{k}" android:exported="false" android:process=":p{s}" android:foregroundServiceType="dataSync|mediaPlayback" />' for s in range(S) for k in range(K)]
B.append("        <!-- END STUB SERVICES -->")
open(mp, "w").write(m.replace("    </application>", "\n".join(B) + "\n    </application>", 1))
