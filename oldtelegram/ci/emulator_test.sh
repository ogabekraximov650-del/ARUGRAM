#!/bin/bash
# Emulator (Android 10, x86) ichida: APK o'rnatish (xato matni), ochish, skrinshot, logcat. Natija: $OUT papkasida.
APK="$1"; OUT="$2"; PKG=uz.arumediatv.oldtelegram
mkdir -p "$OUT"
{
  echo "== APK"; ls -la "$APK"
  echo "== aapt2 badging"
  AAPT2=$(ls "$ANDROID_HOME"/build-tools/*/aapt2 | sort -V | tail -1)
  "$AAPT2" dump badging "$APK" 2>&1 | grep -E "^package|sdkVersion|targetSdk|native-code|uses-permission: name='android.permission.(READ|WRITE)_EXT" | head -10
  echo "== e'lon qilingan ruxsatlar (permission:) va provider/authority"
  "$AAPT2" dump xmltree --file AndroidManifest.xml "$APK" 2>&1 | grep -E "E: permission |E: provider|authorities|sharedUserId|A: android:name=\"org.telegram" | head -20
  echo "== install"
  adb install -r "$APK" 2>&1
  echo "== paket"
  adb shell pm list packages | grep -i oldtelegram
} 2>&1 | tee "$OUT/install.txt"
adb logcat -c
adb shell monkey -p "$PKG" -c android.intent.category.LAUNCHER 1 2>&1 | tee -a "$OUT/install.txt"
sleep 12
adb exec-out screencap -p > "$OUT/screen1.png"
# "Start messaging" tugmasini bosish (matn bo'yicha, topilmasa pastki markaz)
adb shell uiautomator dump /sdcard/ui.xml >/dev/null 2>&1; adb pull /sdcard/ui.xml "$OUT/ui1.xml" >/dev/null 2>&1
SZ=$(adb shell wm size | grep -oE '[0-9]+x[0-9]+' | tail -1); W=${SZ%x*}; H=${SZ#*x}
XY=$(python3 - "$OUT/ui1.xml" <<'PY'
import re,sys
try: t=open(sys.argv[1],encoding='utf8').read()
except Exception: sys.exit()
for m in re.finditer(r'<node[^>]*>',t):
    n=m.group(0)
    if re.search(r'(?i)start messaging|text="[^"]*boshlash',n):
        b=re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"',n)
        if b:
            x1,y1,x2,y2=map(int,b.groups()); print((x1+x2)//2,(y1+y2)//2); break
PY
)
[ -n "$XY" ] || XY="$((W/2)) $((H*88/100))"
echo "== tap: $XY (ekran $SZ)" | tee -a "$OUT/install.txt"
adb logcat -c
adb shell input tap $XY
sleep 10
adb exec-out screencap -p > "$OUT/screen2.png"
# soxta (yaroqsiz) raqam kiritib "Next" bosish: SMS ketmaydi, faqat server javobi tekshiriladi
# mamlakat kodini +44 (Buyuk Britaniya, soxta Ofcom-diapazon) ga almashtirish: boshqa DC'ga ko'chish (PHONE_MIGRATE) yo'lini sinash
adb shell uiautomator dump /sdcard/ui.xml >/dev/null 2>&1; adb pull /sdcard/ui.xml "$OUT/ui1b.xml" >/dev/null 2>&1
CXY=$(python3 - "$OUT/ui1b.xml" <<'PY'
import re,sys
try: t=open(sys.argv[1],encoding='utf8').read()
except Exception: sys.exit()
for m in re.finditer(r'<node[^>]*>',t):
    n=m.group(0)
    if 'text="+1"' in n:
        b=re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"',n)
        if b:
            x1,y1,x2,y2=map(int,b.groups()); print((x1+x2)//2,(y1+y2)//2); break
PY
)
echo "== kod maydoni: $CXY" | tee -a "$OUT/install.txt"
if [ -n "$CXY" ]; then
  adb shell input tap $CXY; sleep 1
  adb shell input keyevent KEYCODE_MOVE_END
  for i in 1 2 3 4; do adb shell input keyevent KEYCODE_DEL; done
  adb shell input text 44; sleep 1
  adb shell input keyevent KEYCODE_TAB; sleep 1
fi
adb shell input text 7700900123; sleep 1
adb shell uiautomator dump /sdcard/ui.xml >/dev/null 2>&1; adb pull /sdcard/ui.xml "$OUT/ui2.xml" >/dev/null 2>&1
NXY=$(python3 - "$OUT/ui2.xml" <<'PY'
import re,sys
try: t=open(sys.argv[1],encoding='utf8').read()
except Exception: sys.exit()
for m in re.finditer(r'<node[^>]*>',t):
    n=m.group(0)
    if 'text="Next"' in n:
        b=re.search(r'bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"',n)
        if b:
            x1,y1,x2,y2=map(int,b.groups()); print((x1+x2)//2,(y1+y2)//2); break
PY
)
echo "== next: $NXY" | tee -a "$OUT/install.txt"
[ -n "$NXY" ] && adb shell input tap $NXY
sleep 25
adb exec-out screencap -p > "$OUT/screen3.png"
adb logcat -d -v time > "$OUT/logcat_full.txt"
grep -E "tmessages|wrap in layer|Handshake|MTProto" "$OUT/logcat_full.txt" | cut -c1-240 | head -120 > "$OUT/logcat_tm.txt"
grep -E "AndroidRuntime|FATAL|Exception|Error|UnsatisfiedLink|ActivityManager.*($PKG|Displayed)" "$OUT/logcat_full.txt" | head -80 > "$OUT/logcat.txt"
echo "== oxirgi faol oyna"; adb shell dumpsys activity activities | grep -E "mResumedActivity|topResumedActivity" | head -2 | tee -a "$OUT/install.txt"
exit 0
