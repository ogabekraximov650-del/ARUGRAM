/*
 * UZ: Eski fayl joylashuvi (volume_id, local_id, secret) <-> zamonaviy inputFileLocation (file_reference bilan).
 * EN: Maps old file locations (volume_id, local_id, secret) to modern inputFileLocation (with file_reference).
 * RU: Sopostavlyaet starye lokacii fajlov (volume_id, local_id, secret) s sovremennymi inputFileLocation (s file_reference).
 */
package org.telegram.tl2;

import org.telegram.messenger.TLRPC;

import java.util.HashMap;

public class FileLoc {
    static class Loc {
        int kind; // 1 photo, 2 peer photo, 3 document, 4 document thumb
        long id, hash;
        byte[] ref;
        String thumb;
        TObj peer;
        boolean big;
    }

    private static final HashMap<String, Loc> locs = new HashMap<String, Loc>();
    private static final HashMap<Long, Loc> docs = new HashMap<Long, Loc>();

    private static int localOf(int kind, String thumb, boolean big) {
        int t = thumb == null || thumb.length() == 0 ? 0 : thumb.charAt(0);
        return kind * 1000 + t + (big ? 500 : 0);
    }

    private static TLRPC.FileLocation put(Loc l, int dc) {
        TLRPC.TL_fileLocation f = new TLRPC.TL_fileLocation();
        f.dc_id = dc;
        f.volume_id = l.id;
        f.local_id = localOf(l.kind, l.thumb, l.big);
        f.secret = l.hash;
        synchronized (locs) {
            locs.put(f.volume_id + "_" + f.local_id, l);
        }
        return f;
    }

    public static TLRPC.FileLocation photo(long id, long hash, byte[] ref, int dc, String thumb) {
        Loc l = new Loc();
        l.kind = 1;
        l.id = id;
        l.hash = hash;
        l.ref = ref;
        l.thumb = thumb;
        return put(l, dc);
    }

    public static TLRPC.FileLocation peerPhoto(long photoId, int dc, TObj inputPeer, boolean big) {
        Loc l = new Loc();
        l.kind = 2;
        l.id = photoId;
        l.peer = inputPeer;
        l.big = big;
        return put(l, dc);
    }

    public static void document(long id, long hash, byte[] ref, int dc) {
        Loc l = new Loc();
        l.kind = 3;
        l.id = id;
        l.hash = hash;
        l.ref = ref;
        synchronized (locs) {
            docs.put(id, l);
        }
    }

    public static TLRPC.FileLocation docThumb(long id, long hash, byte[] ref, int dc, String thumb) {
        Loc l = new Loc();
        l.kind = 4;
        l.id = id;
        l.hash = hash;
        l.ref = ref;
        l.thumb = thumb;
        return put(l, dc);
    }

    public static TObj toInputLocation(TLRPC.InputFileLocation fl) {
        Loc l;
        synchronized (locs) {
            if (fl instanceof TLRPC.TL_inputVideoFileLocation) {
                l = docs.get(fl.id);
                if (l == null) {
                    return null;
                }
                return TObj.of("inputDocumentFileLocation").put("id", l.id).put("access_hash", l.hash)
                        .put("file_reference", l.ref == null ? new byte[0] : l.ref).put("thumb_size", "");
            }
            l = locs.get(fl.volume_id + "_" + fl.local_id);
        }
        if (l == null) {
            return null;
        }
        byte[] ref = l.ref == null ? new byte[0] : l.ref;
        if (l.kind == 1) {
            return TObj.of("inputPhotoFileLocation").put("id", l.id).put("access_hash", l.hash).put("file_reference", ref)
                    .put("thumb_size", l.thumb);
        } else if (l.kind == 2) {
            return TObj.of("inputPeerPhotoFileLocation").put("big", l.big).put("peer", l.peer).put("photo_id", l.id);
        } else if (l.kind == 4) {
            return TObj.of("inputDocumentFileLocation").put("id", l.id).put("access_hash", l.hash).put("file_reference", ref)
                    .put("thumb_size", l.thumb);
        }
        return null;
    }
}
