/*
 * UZ: Ulanish voqealarini xotirada saqlaydi (qotib qolsa ekranda ko'rsatish uchun).
 * EN: Keeps recent connection events in memory (to show on screen if the app hangs).
 * RU: Khranit nedavnie sobytiya soedineniya v pamyati (chtoby pokazat na ekrane, esli prilozhenie zavislo).
 */
package org.telegram.tl2;

import android.util.Log;

import java.util.ArrayList;

public class DebugLog {
    private static final ArrayList<String> lines = new ArrayList<String>();

    public static synchronized void add(String s) {
        lines.add(new java.text.SimpleDateFormat("HH:mm:ss").format(new java.util.Date()) + " " + s);
        while (lines.size() > 14) {
            lines.remove(0);
        }
    }

    public static void d(String tag, String s) {
        Log.d(tag, s);
        add(s);
    }

    public static void e(String tag, String s) {
        Log.e(tag, s);
        add("E " + s);
    }

    public static synchronized String tail() {
        StringBuilder b = new StringBuilder();
        for (String l : lines) {
            String x = l.replace("org.telegram.messenger.", "");
            b.append(x.length() > 110 ? x.substring(0, 110) : x).append("\n");
        }
        return b.toString();
    }
}
