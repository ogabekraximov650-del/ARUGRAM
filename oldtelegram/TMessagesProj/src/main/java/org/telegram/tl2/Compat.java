/*
 * UZ: Eski (2013) so'rov/javob obyektlari <-> zamonaviy Telegram (225-qatlam) o'rtasidagi tarjimon. Ekranlar o'zgarmaydi.
 * EN: Translator between the old (2013) request/response objects and modern Telegram (layer 225). Screens stay unchanged.
 * RU: Perevodchik mezhdu starymi (2013) obyektami zaprosov/otvetov i sovremennym Telegram (sloj 225). Ekrany ne menyayutsya.
 */
package org.telegram.tl2;

import android.util.Log;

import org.telegram.TL.TLObject;
import org.telegram.TL.TLRPC;
import org.telegram.messenger.ConnectionsManager;
import org.telegram.messenger.SerializedData;

import java.util.ArrayList;
import java.util.HashMap;

public class Compat {
    private static final HashMap<Integer, Long> exportIds = new HashMap<Integer, Long>();

    // ---------------------------------------------------------------- so'rovlar / requests

    /** UZ: eski so'rovni zamonaviyga o'giradi; yo'q bo'lsa null / EN: converts an old request; null if unsupported */
    public static TObj toModern(TLObject old) {
        if (old instanceof TLRPC.TL_auth_sendCode) {
            TLRPC.TL_auth_sendCode r = (TLRPC.TL_auth_sendCode) old;
            return TObj.of("auth.sendCode").put("phone_number", r.phone_number).put("api_id", r.api_id)
                    .put("api_hash", r.api_hash).put("settings", TObj.of("codeSettings"));
        } else if (old instanceof TLRPC.TL_auth_signIn) {
            TLRPC.TL_auth_signIn r = (TLRPC.TL_auth_signIn) old;
            return TObj.of("auth.signIn").put("phone_number", r.phone_number).put("phone_code_hash", r.phone_code_hash)
                    .put("phone_code", r.phone_code);
        } else if (old instanceof TLRPC.TL_auth_signUp) {
            TLRPC.TL_auth_signUp r = (TLRPC.TL_auth_signUp) old;
            return TObj.of("auth.signUp").put("phone_number", r.phone_number).put("phone_code_hash", r.phone_code_hash)
                    .put("first_name", r.first_name).put("last_name", r.last_name);
        } else if (old instanceof TLRPC.TL_auth_sendCall) {
            TLRPC.TL_auth_sendCall r = (TLRPC.TL_auth_sendCall) old;
            return TObj.of("auth.resendCode").put("phone_number", r.phone_number).put("phone_code_hash", r.phone_code_hash);
        } else if (old instanceof TLRPC.TL_help_getConfig) {
            return TObj.of("help.getConfig");
        } else if (old instanceof TLRPC.TL_auth_exportAuthorization) {
            return TObj.of("auth.exportAuthorization").put("dc_id", ((TLRPC.TL_auth_exportAuthorization) old).dc_id);
        } else if (old instanceof TLRPC.TL_auth_importAuthorization) {
            TLRPC.TL_auth_importAuthorization r = (TLRPC.TL_auth_importAuthorization) old;
            Long full = exportIds.get(r.id);
            return TObj.of("auth.importAuthorization").put("id", full == null ? (long) r.id : full).put("bytes", r.bytes);
        }
        return null;
    }

    /** UZ: so'rovni invokeWithLayer(initConnection(...)) ga o'raydi / EN: wraps into invokeWithLayer(initConnection(...)) */
    public static TLObject wrap(TLObject old) {
        TObj q = toModern(old);
        if (q == null) {
            Log.e("tmessages", "Compat: so'rov qo'llab-quvvatlanmaydi: " + old.getClass().getSimpleName());
            return null;
        }
        Log.d("tmessages", "Compat: yuborildi " + q.name);
        TObj init = TObj.of("initConnection").put("api_id", ConnectionsManager.API_ID).put("device_model", "Android")
                .put("system_version", "SDK " + android.os.Build.VERSION.SDK_INT).put("app_version", "1.2.4")
                .put("system_lang_code", "en").put("lang_pack", "").put("lang_code", "en").put("query", q);
        TObj inv = TObj.of("invokeWithLayer").put("layer", Schema.LAYER).put("query", init);
        return new ModernRequest(inv);
    }

    public static boolean isModernRequest(TLObject rawRequest) {
        return rawRequest != null && toModern(rawRequest) != null;
    }

    // ---------------------------------------------------------------- javoblar / responses

    /** UZ: javobni o'qib, eski obyektga o'giradi / EN: reads the response and converts it to the old object */
    public static TLObject readResponse(SerializedData stream, int constructor, TLObject request) throws Exception {
        Log.d("tmessages", String.format("Compat: javob %x (%s)", constructor, request.getClass().getSimpleName()));
        Object v;
        if (constructor == Codec.VECTOR) {
            int n = stream.readInt32();
            ArrayList<Object> list = new ArrayList<Object>();
            for (int a = 0; a < n; a++) {
                list.add(Codec.readValue(stream, "Object"));
            }
            v = list;
        } else {
            v = Codec.readObject(stream, constructor);
        }
        TLObject r = toOld(v, request);
        if (r == null) {
            Log.e("tmessages", "Compat: javob o'girilmadi: " + v + " (so'rov " + request.getClass().getSimpleName() + ")");
        }
        return r;
    }

    public static TLObject toOld(Object v, TLObject request) {
        if (!(v instanceof TObj)) {
            return null;
        }
        TObj o = (TObj) v;
        if (o.is("auth.sentCode")) {
            TLRPC.TL_auth_sentCode r = new TLRPC.TL_auth_sentCode();
            r.phone_registered = true;
            r.phone_code_hash = o.s("phone_code_hash");
            return r;
        } else if (o.is("auth.authorization")) {
            TLRPC.TL_auth_authorization r = new TLRPC.TL_auth_authorization();
            r.expires = 0;
            r.user = user(o.o("user"));
            return r;
        } else if (o.is("auth.authorizationSignUpRequired")) {
            TLRPC.TL_rpc_error e = new TLRPC.TL_rpc_error();
            e.error_code = 400;
            e.error_message = "PHONE_NUMBER_UNOCCUPIED";
            return e;
        } else if (o.is("config")) {
            TLRPC.TL_config c = new TLRPC.TL_config();
            c.date = o.i("date");
            c.test_mode = o.b("test_mode");
            c.this_dc = o.i("this_dc");
            c.chat_size_max = o.i("chat_size_max");
            HashMap<Integer, Boolean> seen = new HashMap<Integer, Boolean>();
            for (Object d : o.list("dc_options")) {
                TObj dc = (TObj) d;
                if (dc.b("ipv6") || dc.b("media_only") || dc.b("cdn") || dc.b("tcpo_only")) {
                    continue;
                }
                int id = dc.i("id");
                if (seen.containsKey(id)) {
                    continue;
                }
                seen.put(id, true);
                TLRPC.TL_dcOption x = new TLRPC.TL_dcOption();
                x.id = id;
                x.hostname = "";
                x.ip_address = dc.s("ip_address");
                x.port = dc.i("port");
                c.dc_options.add(x);
            }
            return c;
        } else if (o.is("auth.exportedAuthorization")) {
            TLRPC.TL_auth_exportedAuthorization r = new TLRPC.TL_auth_exportedAuthorization();
            long id = o.l("id");
            r.id = (int) id;
            exportIds.put(r.id, id);
            r.bytes = (byte[]) o.get("bytes");
            return r;
        } else if (o.is("boolTrue") || o.is("auth.loggedOut")) {
            return new TLRPC.TL_boolTrue();
        }
        return null;
    }

    // ---------------------------------------------------------------- foydalanuvchi / user

    public static TLRPC.User user(TObj u) {
        if (u == null || u.is("userEmpty")) {
            TLRPC.TL_userEmpty e = new TLRPC.TL_userEmpty();
            if (u != null) {
                e.id = IdMap.toInt(u.l("id"));
            }
            return e;
        }
        TLRPC.User r;
        boolean self = u.b("self");
        if (self) {
            r = new TLRPC.TL_userSelf();
        } else if (u.b("contact")) {
            r = new TLRPC.TL_userContact();
        } else if (u.has("phone")) {
            r = new TLRPC.TL_userRequest();
        } else {
            r = new TLRPC.TL_userForeign();
        }
        r.id = IdMap.toInt(u.l("id"));
        r.first_name = u.s("first_name") == null ? "" : u.s("first_name");
        r.last_name = u.s("last_name") == null ? "" : u.s("last_name");
        r.access_hash = u.l("access_hash");
        r.phone = u.s("phone") == null ? "" : u.s("phone");
        r.photo = new TLRPC.TL_userProfilePhotoEmpty();
        r.status = status(u.o("status"));
        return r;
    }

    public static TLRPC.UserStatus status(TObj s) {
        if (s != null && s.is("userStatusOnline")) {
            TLRPC.TL_userStatusOnline r = new TLRPC.TL_userStatusOnline();
            r.expires = s.i("expires");
            return r;
        } else if (s != null && s.is("userStatusOffline")) {
            TLRPC.TL_userStatusOffline r = new TLRPC.TL_userStatusOffline();
            r.was_online = s.i("was_online");
            return r;
        } else if (s != null) {
            TLRPC.TL_userStatusOffline r = new TLRPC.TL_userStatusOffline();
            r.was_online = (int) (System.currentTimeMillis() / 1000) - 86400;
            return r;
        }
        return new TLRPC.TL_userStatusEmpty();
    }
}
