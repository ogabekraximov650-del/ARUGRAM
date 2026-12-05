/*
 * UZ: assets/tl_schema.txt ni o'qiydi (konstruktor va metodlar jadvali).
 * EN: Loads assets/tl_schema.txt (table of constructors and methods).
 * RU: Zagruzhaet assets/tl_schema.txt (tablitsa konstruktorov i metodov).
 */
package org.telegram.tl2;

import java.io.BufferedReader;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.util.HashMap;

public class Schema {
    public static final int LAYER = 225;

    public static class Entry {
        public int id;
        public String name;
        public String type;
        public String[] pn;
        public String[] pt;
    }

    private static HashMap<Integer, Entry> byId;
    private static HashMap<String, Entry> byName;

    public static synchronized void load(InputStream in) throws Exception {
        HashMap<Integer, Entry> ids = new HashMap<Integer, Entry>();
        HashMap<String, Entry> names = new HashMap<String, Entry>();
        BufferedReader r = new BufferedReader(new InputStreamReader(in, "UTF-8"));
        String line;
        while ((line = r.readLine()) != null) {
            if (line.length() < 4) {
                continue;
            }
            String[] p = line.split("\\|", -1);
            Entry e = new Entry();
            e.id = Integer.parseInt(p[1]);
            e.name = p[2];
            e.type = p[3];
            if (p.length > 4 && p[4].length() > 0) {
                String[] ps = p[4].split(";");
                e.pn = new String[ps.length];
                e.pt = new String[ps.length];
                for (int a = 0; a < ps.length; a++) {
                    int k = ps[a].indexOf(':');
                    e.pn[a] = ps[a].substring(0, k);
                    e.pt[a] = ps[a].substring(k + 1);
                }
            } else {
                e.pn = new String[0];
                e.pt = new String[0];
            }
            if (p[0].equals("C")) {
                ids.put(e.id, e);
            }
            names.put(e.name, e);
        }
        r.close();
        byId = ids;
        byName = names;
    }

    public static synchronized void ensureLoaded() {
        if (byId != null) {
            return;
        }
        try {
            InputStream in = org.telegram.messenger.org.telegram.ui.ApplicationLoader.applicationContext.getAssets().open("tl_schema.txt");
            load(in);
        } catch (Exception e) {
            throw new RuntimeException("tl_schema.txt o'qilmadi", e);
        }
    }

    public static Entry byId(int id) {
        ensureLoaded();
        return byId.get(id);
    }

    public static Entry byName(String name) {
        ensureLoaded();
        return byName.get(name);
    }

    public static boolean knowsConstructor(int id) {
        ensureLoaded();
        return byId.containsKey(id);
    }
}
