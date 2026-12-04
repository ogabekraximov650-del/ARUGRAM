/*
 * UZ: Zamonaviy Telegram id'lari 64-bit; eski kod 32-bit ishlatadi. Katta id'lar kichik id'ga o'giriladi (faylda saqlanadi).
 * EN: Modern Telegram ids are 64-bit; the old code uses 32-bit. Big ids are mapped to small ones (persisted in a file).
 * RU: Id sovremennogo Telegram 64-bitnye; staryj kod ispolzuet 32-bitnye. Bolshie id sopostavlyayutsya malym (hranyatsya v fajle).
 */
package org.telegram.tl2;

import org.telegram.messenger.SerializedData;
import org.telegram.messenger.Utilities;

import java.io.File;
import java.io.FileOutputStream;
import java.util.HashMap;

public class IdMap {
    private static final int DIRECT_MAX = 1800000000;
    private static final HashMap<Long, Integer> toInt = new HashMap<Long, Integer>();
    private static final HashMap<Integer, Long> toLong = new HashMap<Integer, Long>();
    private static int next = DIRECT_MAX;
    private static boolean loaded = false;

    private static synchronized void load() {
        if (loaded) {
            return;
        }
        loaded = true;
        try {
            File f = new File(Utilities.applicationContext.getFilesDir(), "idmap.dat");
            if (f.exists()) {
                SerializedData d = new SerializedData(f);
                next = d.readInt32();
                int n = d.readInt32();
                for (int a = 0; a < n; a++) {
                    long l = d.readInt64();
                    int i = d.readInt32();
                    toInt.put(l, i);
                    toLong.put(i, l);
                }
            }
        } catch (Exception e) {
            e.printStackTrace();
        }
    }

    private static void save() {
        try {
            SerializedData d = new SerializedData();
            d.writeInt32(next);
            d.writeInt32(toInt.size());
            for (java.util.Map.Entry<Long, Integer> e : toInt.entrySet()) {
                d.writeInt64(e.getKey());
                d.writeInt32(e.getValue());
            }
            FileOutputStream o = new FileOutputStream(new File(Utilities.applicationContext.getFilesDir(), "idmap.dat"));
            o.write(d.toByteArray());
            o.close();
        } catch (Exception e) {
            e.printStackTrace();
        }
    }

    /** UZ: 64-bit id -> 32-bit / EN: 64-bit id -> 32-bit / RU: 64-bit id -> 32-bit */
    public static synchronized int toInt(long id) {
        if (id > 0 && id <= DIRECT_MAX) {
            return (int) id;
        }
        load();
        Integer i = toInt.get(id);
        if (i == null) {
            next++;
            i = next;
            toInt.put(id, i);
            toLong.put(i, id);
            save();
        }
        return i;
    }

    /** UZ: 32-bit id -> asl 64-bit / EN: 32-bit id -> original 64-bit / RU: 32-bit id -> iskhodnyj 64-bit */
    public static synchronized long toLong(int id) {
        if (id > 0 && id <= DIRECT_MAX) {
            return id;
        }
        load();
        Long l = toLong.get(id);
        return l == null ? id : l;
    }
}
