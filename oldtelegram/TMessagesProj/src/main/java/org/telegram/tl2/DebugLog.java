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
        while (lines.size() > 150) {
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

    /** UZ: oxirgi yozuvlarni ekranda (Toast) ko'rsatadi — qotib qolganda sababni ko'rish uchun / EN: shows the last lines on screen */
    public static void toast() {
        final String t = tail();
        org.telegram.messenger.Utilities.RunOnUIThread(new Runnable() {
            @Override
            public void run() {
                try {
                    android.widget.Toast.makeText(org.telegram.ui.ApplicationLoader.applicationContext, t, android.widget.Toast.LENGTH_LONG).show();
                } catch (Exception e) {
                }
            }
        });
    }

    /** UZ: butun log (nusxalash uchun) / EN: the whole log (for copying) */
    public static synchronized String all() {
        StringBuilder b = new StringBuilder();
        for (String l : lines) {
            b.append(l).append("\n");
        }
        return b.toString();
    }

    public static synchronized String tail() {
        StringBuilder b = new StringBuilder();
        for (int i = Math.max(0, lines.size() - 14); i < lines.size(); i++) {
            String l = lines.get(i);
            String x = l.replace("org.telegram.messenger.", "");
            b.append(x.length() > 110 ? x.substring(0, 110) : x).append("\n");
        }
        return b.toString();
    }
}
