/*
 * UZ: TL umumiy o'qish/yozish dvigateli (sxema bo'yicha, flags bilan).
 * EN: Generic TL reader/writer driven by the schema (with flags).
 * RU: Obshchiy chitatel/pisatel TL po skheme (s flags).
 */
package org.telegram.tl2;

import org.telegram.messenger.SerializedData;
import org.telegram.messenger.AbsSerializedData;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.zip.GZIPInputStream;

public class Codec {
    static final int VECTOR = 0x1cb5c415;
    static final int GZIP = 0x3072cfa1;
    static final int BOOL_TRUE = 0x997275b5;
    static final int BOOL_FALSE = 0xbc799737;

    public static TObj readObject(AbsSerializedData s, int id) throws Exception {
        Schema.Entry e = Schema.byId(id);
        if (e == null) {
            throw new Exception(String.format("noma'lum konstruktor %x", id));
        }
        TObj o = new TObj(e.name);
        o.id = id;
        HashMap<String, Integer> flags = new HashMap<String, Integer>();
        for (int a = 0; a < e.pn.length; a++) {
            String t = e.pt[a];
            if (t.equals("#")) {
                flags.put(e.pn[a], s.readInt32());
                continue;
            }
            int q = t.indexOf('?');
            if (q > 0) {
                String fl = t.substring(0, q);
                int dot = fl.indexOf('.');
                String fname = fl.substring(0, dot);
                int bit = Integer.parseInt(fl.substring(dot + 1));
                Integer fv = flags.get(fname);
                if (fv == null || (fv & (1 << bit)) == 0) {
                    continue;
                }
                t = t.substring(q + 1);
            }
            Object v = readValue(s, t);
            if (v != null) {
                o.f.put(e.pn[a], v);
            }
        }
        return o;
    }

    public static Object readValue(AbsSerializedData s, String t) throws Exception {
        if (t.equals("int")) {
            return s.readInt32();
        } else if (t.equals("long")) {
            return s.readInt64();
        } else if (t.equals("double")) {
            return s.readDouble();
        } else if (t.equals("string")) {
            return s.readString();
        } else if (t.equals("bytes")) {
            return s.readByteArray();
        } else if (t.equals("int128")) {
            return s.readData(16);
        } else if (t.equals("int256")) {
            return s.readData(32);
        } else if (t.equals("true")) {
            return Boolean.TRUE;
        } else if (t.equals("Bool")) {
            int id = s.readInt32();
            return id == BOOL_TRUE;
        } else if (t.startsWith("Vector<")) {
            String inner = t.substring(7, t.length() - 1);
            s.readInt32();
            int n = s.readInt32();
            ArrayList<Object> list = new ArrayList<Object>(Math.max(0, Math.min(n, 4096)));
            for (int a = 0; a < n; a++) {
                list.add(readValue(s, inner));
            }
            return list;
        } else {
            int id = s.readInt32();
            if (id == GZIP) {
                byte[] z = s.readByteArray();
                SerializedData d = new SerializedData(gunzip(z));
                return readValue(d, t);
            }
            if (id == BOOL_TRUE) {
                return Boolean.TRUE;
            }
            if (id == BOOL_FALSE) {
                return Boolean.FALSE;
            }
            if (id == VECTOR) {
                int n = s.readInt32();
                ArrayList<Object> list = new ArrayList<Object>();
                for (int a = 0; a < n; a++) {
                    list.add(readValue(s, "Object"));
                }
                return list;
            }
            return readObject(s, id);
        }
    }

    public static byte[] gunzip(byte[] z) throws Exception {
        GZIPInputStream g = new GZIPInputStream(new ByteArrayInputStream(z));
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] buf = new byte[8192];
        int n;
        while ((n = g.read(buf)) > 0) {
            out.write(buf, 0, n);
        }
        return out.toByteArray();
    }

    public static void write(AbsSerializedData s, TObj o) {
        Schema.Entry e = Schema.byName(o.name);
        if (e == null) {
            throw new RuntimeException("sxemada yo'q: " + o.name);
        }
        s.writeInt32(e.id);
        HashMap<String, Integer> flags = new HashMap<String, Integer>();
        for (int a = 0; a < e.pn.length; a++) {
            String t = e.pt[a];
            int q = t.indexOf('?');
            if (q > 0) {
                String fl = t.substring(0, q);
                int dot = fl.indexOf('.');
                if (o.f.get(e.pn[a]) != null && !(t.endsWith("?true") && !o.b(e.pn[a]))) {
                    String fname = fl.substring(0, dot);
                    Integer cur = flags.get(fname);
                    flags.put(fname, (cur == null ? 0 : cur) | (1 << Integer.parseInt(fl.substring(dot + 1))));
                }
            }
        }
        for (int a = 0; a < e.pn.length; a++) {
            String t = e.pt[a];
            if (t.equals("#")) {
                Integer v = flags.get(e.pn[a]);
                s.writeInt32(v == null ? 0 : v);
                continue;
            }
            int q = t.indexOf('?');
            Object v = o.f.get(e.pn[a]);
            if (q > 0) {
                if (v == null) {
                    continue;
                }
                t = t.substring(q + 1);
                if (t.equals("true")) {
                    continue;
                }
            }
            writeValue(s, t, v);
        }
    }

    public static void writeValue(AbsSerializedData s, String t, Object v) {
        if (t.equals("int")) {
            s.writeInt32(v == null ? 0 : ((Number) v).intValue());
        } else if (t.equals("long")) {
            s.writeInt64(v == null ? 0 : ((Number) v).longValue());
        } else if (t.equals("double")) {
            s.writeDouble(v == null ? 0 : ((Number) v).doubleValue());
        } else if (t.equals("string")) {
            s.writeString(v == null ? "" : (String) v);
        } else if (t.equals("bytes")) {
            s.writeByteArray(v == null ? new byte[0] : (byte[]) v);
        } else if (t.equals("int128") || t.equals("int256")) {
            s.writeRaw((byte[]) v);
        } else if (t.equals("Bool")) {
            s.writeInt32(v != null && (Boolean) v ? BOOL_TRUE : BOOL_FALSE);
        } else if (t.startsWith("Vector<")) {
            String inner = t.substring(7, t.length() - 1);
            ArrayList<?> list = v == null ? new ArrayList<Object>() : (ArrayList<?>) v;
            s.writeInt32(VECTOR);
            s.writeInt32(list.size());
            for (Object x : list) {
                writeValue(s, inner, x);
            }
        } else {
            write(s, (TObj) v);
        }
    }
}
