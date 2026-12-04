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
adb logcat -d -v time > "$OUT/logcat_full.txt"
grep -E "AndroidRuntime|FATAL|Exception|Error|UnsatisfiedLink|ActivityManager.*($PKG|Displayed)" "$OUT/logcat_full.txt" | head -60 > "$OUT/logcat.txt"
echo "== oxirgi faol oyna"; adb shell dumpsys activity activities | grep -E "mResumedActivity|topResumedActivity" | head -2 | tee -a "$OUT/install.txt"
exit 0
