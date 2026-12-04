/*
 * UZ: Zamonaviy Telegram TL obyekti (umumiy: nom + maydonlar). Sxema: assets/tl_schema.txt (225-qatlam).
 * EN: Generic modern Telegram TL object (name + fields). Schema: assets/tl_schema.txt (layer 225).
 * RU: Obshchiy obyekt sovremennogo Telegram TL (imya + polya). Skhema: assets/tl_schema.txt (sloy 225).
 */
package org.telegram.tl2;

import java.util.ArrayList;
import java.util.LinkedHashMap;

public class TObj {
    public String name;
    public int id;
    public LinkedHashMap<String, Object> f = new LinkedHashMap<String, Object>();

    public TObj(String name) {
        this.name = name;
        Schema.Entry e = Schema.byName(name);
        this.id = e == null ? 0 : e.id;
    }

    public static TObj of(String name) {
        return new TObj(name);
    }

    public TObj put(String k, Object v) {
        if (v != null) {
            f.put(k, v);
        }
        return this;
    }

    public boolean is(String n) {
        return name.equals(n);
    }

    public boolean has(String k) {
        return f.containsKey(k);
    }

    public Object get(String k) {
        return f.get(k);
    }

    public int i(String k) {
        Object o = f.get(k);
        return o instanceof Number ? ((Number) o).intValue() : 0;
    }

    public long l(String k) {
        Object o = f.get(k);
        return o instanceof Number ? ((Number) o).longValue() : 0;
    }

    public String s(String k) {
        Object o = f.get(k);
        return o instanceof String ? (String) o : null;
    }

    public boolean b(String k) {
        Object o = f.get(k);
        return o instanceof Boolean && (Boolean) o;
    }

    public TObj o(String k) {
        Object o = f.get(k);
        return o instanceof TObj ? (TObj) o : null;
    }

    @SuppressWarnings("unchecked")
    public ArrayList<Object> list(String k) {
        Object o = f.get(k);
        return o instanceof ArrayList ? (ArrayList<Object>) o : new ArrayList<Object>();
    }

    @Override
    public String toString() {
        return name + f;
    }
}
