/*
 * UZ: Eski (2013) so'rov/javob obyektlari <-> zamonaviy Telegram (225-qatlam) o'rtasidagi tarjimon. Ekranlar o'zgarmaydi.
 * EN: Translator between the old (2013) request/response objects and modern Telegram (layer 225). Screens stay unchanged.
 * RU: Perevodchik mezhdu starymi (2013) obyektami zaprosov/otvetov i sovremennym Telegram (sloj 225). Ekrany ne menyayutsya.
 */
package org.telegram.tl2;

import android.util.Log;

import org.telegram.messenger.TLObject;
import org.telegram.messenger.TLRPC;
import org.telegram.messenger.ConnectionsManager;
import org.telegram.messenger.BuildVars;
import org.telegram.messenger.SerializedData;
import org.telegram.messenger.AbsSerializedData;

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
        } else if (old instanceof PasswordSrp.GetPassword) {
            return TObj.of("account.getPassword");
        } else if (old instanceof PasswordSrp.CheckPassword) {
            PasswordSrp.CheckPassword r = (PasswordSrp.CheckPassword) old;
            return TObj.of("auth.checkPassword").put("password", TObj.of("inputCheckPasswordSRP")
                    .put("srp_id", r.srpId).put("A", r.a).put("M1", r.m1));
        } else if (old instanceof TLRPC.TL_help_getConfig) {
            return TObj.of("help.getConfig");
        } else if (old instanceof TLRPC.TL_auth_exportAuthorization) {
            return TObj.of("auth.exportAuthorization").put("dc_id", ((TLRPC.TL_auth_exportAuthorization) old).dc_id);
        } else if (old instanceof TLRPC.TL_auth_importAuthorization) {
            TLRPC.TL_auth_importAuthorization r = (TLRPC.TL_auth_importAuthorization) old;
            Long full = exportIds.get(r.id);
            return TObj.of("auth.importAuthorization").put("id", full == null ? IdMap.toLong(r.id) : full).put("bytes", r.bytes);
        }
        return toModern2(old);
    }

    /** UZ: javobni tarmoqsiz o'zimiz beramiz (zamonaviyda yo'q so'rovlar) / EN: answer locally for requests that no longer exist */
    public static TLObject localResponse(TLObject old) {
        if (old instanceof TLRPC.TL_account_registerDevice || old instanceof TLRPC.TL_account_unregisterDevice
                || old instanceof TLRPC.TL_account_updateNotifySettings || old instanceof TLRPC.TL_account_resetNotifySettings) {
            return new TLRPC.TL_boolTrue();
        } else if (old instanceof TLRPC.TL_account_getNotifySettings) {
            return new TLRPC.TL_peerNotifySettingsEmpty();
        } else if (old instanceof TLRPC.TL_account_getWallPapers || old instanceof TLRPC.TL_contacts_getStatuses
                || old instanceof TLRPC.TL_messages_receivedMessages) {
            return new TLRPC.Vector();
        }
        return null;
    }

    /** UZ: so'rovni invokeWithLayer(initConnection(...)) ga o'raydi / EN: wraps into invokeWithLayer(initConnection(...)) */
    public static TLObject wrap(TLObject old) {
        TObj q = toModern(old);
        if (q == null) {
            DebugLog.e("tmessages", "Compat: so'rov qo'llab-quvvatlanmaydi: " + old.getClass().getSimpleName());
            return null;
        }
        DebugLog.d("tmessages", "Compat: yuborildi " + q.name);
        TObj init = TObj.of("initConnection").put("api_id", BuildVars.APP_ID).put("device_model", "Android")
                .put("system_version", "SDK " + android.os.Build.VERSION.SDK_INT).put("app_version", "1.2.4")
                .put("system_lang_code", "en").put("lang_pack", "").put("lang_code", "en").put("query", q);
        TObj inv = TObj.of("invokeWithLayer").put("layer", Schema.LAYER).put("query", init);
        return new ModernRequest(inv);
    }

    /** UZ: server yuborgan yangilanishlar (eski belgi bilan bir xil raqam, boshqa tuzilma) / EN: server pushes sharing ids with old constructors */
    public static boolean isPushConstructor(int constructor) {
        Schema.Entry e = Schema.byId(constructor);
        if (e == null) {
            return false;
        }
        String n = e.name;
        return n.equals("updates") || n.equals("updatesCombined") || n.equals("updateShort") || n.equals("updatesTooLong")
                || n.equals("updateShortMessage") || n.equals("updateShortChatMessage") || n.equals("updateShortSentMessage");
    }

    public static TLObject readPush(AbsSerializedData stream, int constructor) throws Exception {
        TObj o = Codec.readObject(stream, constructor);
        TLObject r = updates(o);
        if (r == null) {
            DebugLog.e("tmessages", "Compat: yangilanish o'girilmadi: " + o.name);
        }
        return r;
    }

    public static boolean isModernRequest(TLObject rawRequest) {
        return rawRequest != null && toModern(rawRequest) != null;
    }

    // ---------------------------------------------------------------- javoblar / responses

    /** UZ: javobni o'qib, eski obyektga o'giradi / EN: reads the response and converts it to the old object */
    public static TLObject readResponse(AbsSerializedData stream, int constructor, TLObject request) throws Exception {
        DebugLog.d("tmessages", String.format("Compat: javob %x (%s)", constructor, request.getClass().getSimpleName()));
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
            DebugLog.e("tmessages", "Compat: javob o'girilmadi: " + v + " (so'rov " + request.getClass().getSimpleName() + ")");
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
        } else if (o.is("account.password")) {
            PasswordSrp.Info r = new PasswordSrp.Info();
            r.hasPassword = o.b("has_password");
            r.srpB = (byte[]) o.get("srp_B");
            r.srpId = o.l("srp_id");
            r.hint = o.s("hint");
            TObj algo = o.o("current_algo");
            if (algo != null) {
                r.salt1 = (byte[]) algo.get("salt1");
                r.salt2 = (byte[]) algo.get("salt2");
                r.g = algo.i("g");
                r.p = (byte[]) algo.get("p");
            }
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
        } else if (o.is("boolFalse")) {
            return new TLRPC.TL_boolFalse();
        }
        return toOld2(o, request);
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
        IdMap.setHash(u.l("id"), u.l("access_hash"));
        r.photo = userPhoto(u.o("photo"), u);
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
            r.expires = s.i("was_online");
            return r;
        } else if (s != null) {
            TLRPC.TL_userStatusOffline r = new TLRPC.TL_userStatusOffline();
            r.expires = (int) (System.currentTimeMillis() / 1000) - 86400;
            return r;
        }
        return new TLRPC.TL_userStatusEmpty();
    }

    // ================================================================ 2-qism: chatlar, xabarlar, kontaktlar, yangilanishlar

    static TObj inputPeer(TLRPC.InputPeer p) {
        if (p == null || p instanceof TLRPC.TL_inputPeerEmpty) {
            return TObj.of("inputPeerEmpty");
        } else if (p instanceof TLRPC.TL_inputPeerSelf) {
            return TObj.of("inputPeerSelf");
        } else if (p instanceof TLRPC.TL_inputPeerChat) {
            int c = p.chat_id;
            if (IdMap.isChannel(c)) {
                long raw = IdMap.chatRaw(c);
                return TObj.of("inputPeerChannel").put("channel_id", raw).put("access_hash", IdMap.getHash(raw | IdMap.CHANNEL_BIT));
            }
            return TObj.of("inputPeerChat").put("chat_id", IdMap.toLong(c));
        } else {
            long uid = IdMap.toLong(p.user_id);
            long h = p.access_hash != 0 ? p.access_hash : IdMap.getHash(uid);
            return TObj.of("inputPeerUser").put("user_id", uid).put("access_hash", h);
        }
    }

    static TObj inputUser(TLRPC.InputUser u) {
        if (u instanceof TLRPC.TL_inputUserSelf) {
            return TObj.of("inputUserSelf");
        }
        long uid = IdMap.toLong(u.user_id);
        long h = u.access_hash != 0 ? u.access_hash : IdMap.getHash(uid);
        return TObj.of("inputUser").put("user_id", uid).put("access_hash", h);
    }

    static TObj inputPeerOfUser(TLRPC.InputUser u) {
        if (u instanceof TLRPC.TL_inputUserSelf) {
            return TObj.of("inputPeerSelf");
        }
        long uid = IdMap.toLong(u.user_id);
        long h = u.access_hash != 0 ? u.access_hash : IdMap.getHash(uid);
        return TObj.of("inputPeerUser").put("user_id", uid).put("access_hash", h);
    }

    static ArrayList<Object> ids(ArrayList<Integer> a) {
        ArrayList<Object> r = new ArrayList<Object>();
        if (a != null) {
            for (Integer i : a) {
                r.add(i);
            }
        }
        return r;
    }

    static TObj toModern2(TLObject old) {
        if (old instanceof TLRPC.TL_updates_getState) {
            return TObj.of("updates.getState");
        } else if (old instanceof TLRPC.TL_updates_getDifference) {
            TLRPC.TL_updates_getDifference r = (TLRPC.TL_updates_getDifference) old;
            return TObj.of("updates.getDifference").put("pts", r.pts).put("date", r.date).put("qts", r.qts);
        } else if (old instanceof TLRPC.TL_messages_getDialogs) {
            TLRPC.TL_messages_getDialogs r = (TLRPC.TL_messages_getDialogs) old;
            return TObj.of("messages.getDialogs").put("offset_date", 0).put("offset_id", 0)
                    .put("offset_peer", TObj.of("inputPeerEmpty")).put("limit", r.offset + r.limit).put("hash", 0L);
        } else if (old instanceof TLRPC.TL_messages_getHistory) {
            TLRPC.TL_messages_getHistory r = (TLRPC.TL_messages_getHistory) old;
            return TObj.of("messages.getHistory").put("peer", inputPeer(r.peer)).put("offset_id", r.max_id).put("offset_date", 0)
                    .put("add_offset", r.offset).put("limit", r.limit).put("max_id", 0).put("min_id", 0).put("hash", 0L);
        } else if (old instanceof TLRPC.TL_messages_getMessages) {
            return TObj.of("messages.getMessages").put("id", msgIds(((TLRPC.TL_messages_getMessages) old).id));
        } else if (old instanceof TLRPC.TL_contacts_getContacts) {
            return TObj.of("contacts.getContacts").put("hash", 0L);
        } else if (old instanceof TLRPC.TL_account_updateStatus) {
            return TObj.of("account.updateStatus").put("offline", ((TLRPC.TL_account_updateStatus) old).offline);
        } else if (old instanceof TLRPC.TL_account_updateProfile) {
            TLRPC.TL_account_updateProfile r = (TLRPC.TL_account_updateProfile) old;
            return TObj.of("account.updateProfile").put("first_name", r.first_name).put("last_name", r.last_name);
        } else if (old instanceof TLRPC.TL_messages_sendMessage) {
            TLRPC.TL_messages_sendMessage r = (TLRPC.TL_messages_sendMessage) old;
            return TObj.of("messages.sendMessage").put("peer", inputPeer(r.peer)).put("message", r.message).put("random_id", r.random_id);
        } else if (old instanceof TLRPC.TL_messages_readHistory) {
            TLRPC.TL_messages_readHistory r = (TLRPC.TL_messages_readHistory) old;
            if (r.peer instanceof TLRPC.TL_inputPeerChat && IdMap.isChannel(r.peer.chat_id)) {
                long raw = IdMap.chatRaw(r.peer.chat_id);
                return TObj.of("channels.readHistory").put("channel", TObj.of("inputChannel").put("channel_id", raw)
                        .put("access_hash", IdMap.getHash(raw | IdMap.CHANNEL_BIT))).put("max_id", r.max_id);
            }
            return TObj.of("messages.readHistory").put("peer", inputPeer(r.peer)).put("max_id", r.max_id);
        } else if (old instanceof TLRPC.TL_messages_deleteHistory) {
            return TObj.of("messages.deleteHistory").put("peer", inputPeer(((TLRPC.TL_messages_deleteHistory) old).peer)).put("max_id", 0);
        } else if (old instanceof TLRPC.TL_messages_setTyping) {
            TLRPC.TL_messages_setTyping r = (TLRPC.TL_messages_setTyping) old;
            return TObj.of("messages.setTyping").put("peer", inputPeer(r.peer))
                    .put("action", TObj.of(r.typing ? "sendMessageTypingAction" : "sendMessageCancelAction"));
        } else if (old instanceof TLRPC.TL_messages_deleteMessages) {
            return TObj.of("messages.deleteMessages").put("id", ids(((TLRPC.TL_messages_deleteMessages) old).id));
        } else if (old instanceof TLRPC.TL_messages_getFullChat) {
            int c = ((TLRPC.TL_messages_getFullChat) old).chat_id;
            if (IdMap.isChannel(c)) {
                long raw = IdMap.chatRaw(c);
                return TObj.of("channels.getFullChannel").put("channel", TObj.of("inputChannel").put("channel_id", raw)
                        .put("access_hash", IdMap.getHash(raw | IdMap.CHANNEL_BIT)));
            }
            return TObj.of("messages.getFullChat").put("chat_id", IdMap.toLong(c));
        } else if (old instanceof TLRPC.TL_messages_getChats) {
            ArrayList<Object> l = new ArrayList<Object>();
            for (Integer i : ((TLRPC.TL_messages_getChats) old).id) {
                l.add(IdMap.toLong(i));
            }
            return TObj.of("messages.getChats").put("id", l);
        } else if (old instanceof TLRPC.TL_messages_forwardMessage) {
            TLRPC.TL_messages_forwardMessage r = (TLRPC.TL_messages_forwardMessage) old;
            // UZ: kimdan uzatilishi eski protokolda yo'q edi; hozircha o'zimizdan (Saqlangan xabarlar) emas, bir xil suhbatdan deb olinadi
            return null;
        } else if (old instanceof TLRPC.TL_upload_getFile) {
            TLRPC.TL_upload_getFile r = (TLRPC.TL_upload_getFile) old;
            TObj loc = FileLoc.toInputLocation(r.location);
            if (loc == null) {
                return null;
            }
            return TObj.of("upload.getFile").put("location", loc).put("offset", (long) r.offset).put("limit", r.limit);
        } else if (old instanceof TLRPC.TL_contacts_importContacts) {
            ArrayList<Object> l = new ArrayList<Object>();
            for (TLRPC.TL_inputPhoneContact c : ((TLRPC.TL_contacts_importContacts) old).contacts) {
                l.add(TObj.of("inputPhoneContact").put("client_id", c.client_id).put("phone", c.phone)
                        .put("first_name", c.first_name).put("last_name", c.last_name));
            }
            return TObj.of("contacts.importContacts").put("contacts", l);
        } else if (old instanceof TLRPC.TL_contacts_block) {
            return TObj.of("contacts.block").put("id", inputPeerOfUser(((TLRPC.TL_contacts_block) old).id));
        } else if (old instanceof TLRPC.TL_contacts_unblock) {
            return TObj.of("contacts.unblock").put("id", inputPeerOfUser(((TLRPC.TL_contacts_unblock) old).id));
        } else if (old instanceof TLRPC.TL_contacts_getBlocked) {
            TLRPC.TL_contacts_getBlocked r = (TLRPC.TL_contacts_getBlocked) old;
            return TObj.of("contacts.getBlocked").put("offset", r.offset).put("limit", r.limit);
        } else if (old instanceof TLRPC.TL_contacts_deleteContacts) {
            ArrayList<Object> l = new ArrayList<Object>();
            for (TLRPC.InputUser u : ((TLRPC.TL_contacts_deleteContacts) old).id) {
                l.add(inputUser(u));
            }
            return TObj.of("contacts.deleteContacts").put("id", l);
        } else if (old instanceof TLRPC.TL_upload_saveFilePart) {
            TLRPC.TL_upload_saveFilePart r = (TLRPC.TL_upload_saveFilePart) old;
            return TObj.of("upload.saveFilePart").put("file_id", r.file_id).put("file_part", r.file_part).put("bytes", r.bytes);
        }
        return null;
    }

    static ArrayList<Object> msgIds(ArrayList<Integer> a) {
        ArrayList<Object> r = new ArrayList<Object>();
        for (Integer i : a) {
            r.add(TObj.of("inputMessageID").put("id", i));
        }
        return r;
    }

    // ---------------------------------------------------------------- javoblar (2-qism)

    static final HashMap<Long, int[]> readState = new HashMap<Long, int[]>();

    static long dialogKey(TObj peer) {
        if (peer == null) {
            return 0;
        }
        if (peer.is("peerUser")) {
            return IdMap.toInt(peer.l("user_id"));
        } else if (peer.is("peerChat")) {
            return -IdMap.chat(peer.l("chat_id"), false);
        }
        return -IdMap.chat(peer.l("channel_id"), true);
    }

    static TLRPC.Peer peer(TObj p) {
        if (p != null && p.is("peerUser")) {
            TLRPC.TL_peerUser r = new TLRPC.TL_peerUser();
            r.user_id = IdMap.toInt(p.l("user_id"));
            return r;
        }
        TLRPC.TL_peerChat r = new TLRPC.TL_peerChat();
        if (p != null) {
            r.chat_id = p.is("peerChat") ? IdMap.chat(p.l("chat_id"), false) : IdMap.chat(p.l("channel_id"), true);
        }
        return r;
    }

    static TLRPC.Chat chat(TObj c) {
        if (c == null || c.is("chatEmpty")) {
            TLRPC.TL_chatEmpty e = new TLRPC.TL_chatEmpty();
            if (c != null) {
                e.id = IdMap.chat(c.l("id"), false);
            }
            return e;
        }
        boolean channel = c.is("channel") || c.is("channelForbidden");
        TLRPC.Chat r;
        if (c.is("chatForbidden") || c.is("channelForbidden")) {
            r = new TLRPC.TL_chatForbidden();
        } else {
            r = new TLRPC.TL_chat();
        }
        long raw = c.l("id");
        r.id = IdMap.chat(raw, channel);
        if (channel) {
            IdMap.setHash(raw | IdMap.CHANNEL_BIT, c.l("access_hash"));
        }
        r.title = c.s("title") == null ? "" : c.s("title");
        r.date = c.i("date");
        r.participants_count = c.i("participants_count");
        r.left = c.b("left");
        r.version = c.i("version");
        r.photo = chatPhoto(c.o("photo"), channel ? TObj.of("inputPeerChannel").put("channel_id", raw)
                .put("access_hash", c.l("access_hash")) : TObj.of("inputPeerChat").put("chat_id", raw));
        return r;
    }

    static TLRPC.ChatPhoto chatPhoto(TObj p, TObj inputPeer) {
        if (p == null || !p.is("chatPhoto")) {
            return new TLRPC.TL_chatPhotoEmpty();
        }
        TLRPC.TL_chatPhoto r = new TLRPC.TL_chatPhoto();
        r.photo_small = FileLoc.peerPhoto(p.l("photo_id"), p.i("dc_id"), inputPeer, false);
        r.photo_big = FileLoc.peerPhoto(p.l("photo_id"), p.i("dc_id"), inputPeer, true);
        return r;
    }

    static TLRPC.UserProfilePhoto userPhoto(TObj p, TObj u) {
        if (p == null || !p.is("userProfilePhoto")) {
            return new TLRPC.TL_userProfilePhotoEmpty();
        }
        TLRPC.TL_userProfilePhoto r = new TLRPC.TL_userProfilePhoto();
        r.photo_id = p.l("photo_id");
        TObj ip = TObj.of("inputPeerUser").put("user_id", u.l("id")).put("access_hash", u.l("access_hash"));
        r.photo_small = FileLoc.peerPhoto(p.l("photo_id"), p.i("dc_id"), ip, false);
        r.photo_big = FileLoc.peerPhoto(p.l("photo_id"), p.i("dc_id"), ip, true);
        return r;
    }

    static TLRPC.Photo photo(TObj p) {
        if (p == null || !p.is("photo")) {
            return new TLRPC.TL_photoEmpty();
        }
        TLRPC.TL_photo r = new TLRPC.TL_photo();
        r.id = p.l("id");
        r.access_hash = p.l("access_hash");
        r.date = p.i("date");
        r.caption = "";
        byte[] ref = (byte[]) p.get("file_reference");
        for (Object o : p.list("sizes")) {
            TObj sz = (TObj) o;
            TLRPC.PhotoSize ps = null;
            String type = sz.s("type");
            if (sz.is("photoSize") || sz.is("photoSizeProgressive")) {
                TLRPC.TL_photoSize x = new TLRPC.TL_photoSize();
                x.type = type;
                x.w = sz.i("w");
                x.h = sz.i("h");
                if (sz.is("photoSize")) {
                    x.size = sz.i("size");
                } else {
                    ArrayList<Object> sizes = sz.list("sizes");
                    x.size = sizes.isEmpty() ? 0 : ((Number) sizes.get(sizes.size() - 1)).intValue();
                }
                x.location = FileLoc.photo(r.id, r.access_hash, ref, p.i("dc_id"), type);
                ps = x;
            } else if (sz.is("photoCachedSize")) {
                TLRPC.TL_photoCachedSize x = new TLRPC.TL_photoCachedSize();
                x.type = type;
                x.w = sz.i("w");
                x.h = sz.i("h");
                x.bytes = (byte[]) sz.get("bytes");
                x.size = x.bytes == null ? 0 : x.bytes.length;
                x.location = FileLoc.photo(r.id, r.access_hash, ref, p.i("dc_id"), type);
                ps = x;
            }
            if (ps != null) {
                r.sizes.add(ps);
            }
        }
        return r;
    }

    static TLRPC.MessageMedia media(TObj m, String[] textOut) {
        if (m != null && m.is("messageMediaPhoto") && m.o("photo") != null) {
            TLRPC.TL_messageMediaPhoto r = new TLRPC.TL_messageMediaPhoto();
            r.photo = photo(m.o("photo"));
            return r;
        } else if (m != null && m.is("messageMediaGeo") && m.o("geo") != null && m.o("geo").is("geoPoint")) {
            TLRPC.TL_messageMediaGeo r = new TLRPC.TL_messageMediaGeo();
            TLRPC.TL_geoPoint g = new TLRPC.TL_geoPoint();
            g.lat = ((Number) m.o("geo").get("lat")).doubleValue();
            g._long = ((Number) m.o("geo").get("long")).doubleValue();
            r.geo = g;
            return r;
        } else if (m != null && m.is("messageMediaContact")) {
            TLRPC.TL_messageMediaContact r = new TLRPC.TL_messageMediaContact();
            r.phone_number = m.s("phone_number");
            r.first_name = m.s("first_name");
            r.last_name = m.s("last_name");
            r.user_id = IdMap.toInt(m.l("user_id"));
            return r;
        } else if (m != null && m.is("messageMediaDocument") && m.o("document") != null && m.o("document").is("document")) {
            TObj d = m.o("document");
            TObj vid = null;
            for (Object a : d.list("attributes")) {
                if (((TObj) a).is("documentAttributeVideo")) {
                    vid = (TObj) a;
                }
            }
            if (vid != null) {
                TLRPC.TL_messageMediaVideo r = new TLRPC.TL_messageMediaVideo();
                TLRPC.TL_video v = new TLRPC.TL_video();
                v.id = d.l("id");
                v.access_hash = d.l("access_hash");
                v.date = d.i("date");
                v.caption = "";
                v.duration = vid.i("duration");
                v.size = (int) d.l("size");
                v.w = vid.i("w");
                v.h = vid.i("h");
                v.dc_id = d.i("dc_id");
                FileLoc.document(v.id, v.access_hash, (byte[]) d.get("file_reference"), v.dc_id);
                TLRPC.TL_photoSizeEmpty th = new TLRPC.TL_photoSizeEmpty();
                th.type = "s";
                v.thumb = th;
                for (Object t : d.list("thumbs")) {
                    TObj th2 = (TObj) t;
                    if (th2.is("photoSize")) {
                        TLRPC.TL_photoSize x = new TLRPC.TL_photoSize();
                        x.type = th2.s("type");
                        x.w = th2.i("w");
                        x.h = th2.i("h");
                        x.size = th2.i("size");
                        x.location = FileLoc.docThumb(v.id, v.access_hash, (byte[]) d.get("file_reference"), v.dc_id, x.type);
                        v.thumb = x;
                        break;
                    }
                }
                r.video = v;
                return r;
            }
            if (textOut != null && (textOut[0] == null || textOut[0].length() == 0)) {
                textOut[0] = "[" + (d.s("mime_type") == null ? "file" : d.s("mime_type")) + "]";
            }
        } else if (m != null && !m.is("messageMediaEmpty") && textOut != null && (textOut[0] == null || textOut[0].length() == 0)) {
            textOut[0] = "[media]";
        }
        return new TLRPC.TL_messageMediaEmpty();
    }

    static TLRPC.MessageAction action(TObj a) {
        TLRPC.MessageAction r;
        if (a == null) {
            return new TLRPC.TL_messageActionEmpty();
        }
        if (a.is("messageActionChatCreate")) {
            r = new TLRPC.TL_messageActionChatCreate();
            r.title = a.s("title");
            r.users = new ArrayList<Integer>();
            for (Object o : a.list("users")) {
                r.users.add(IdMap.toInt(((Number) o).longValue()));
            }
        } else if (a.is("messageActionChatEditTitle")) {
            r = new TLRPC.TL_messageActionChatEditTitle();
            r.title = a.s("title");
        } else if (a.is("messageActionChatAddUser")) {
            r = new TLRPC.TL_messageActionChatAddUser();
            r.user_id = a.list("users").isEmpty() ? 0 : IdMap.toInt(((Number) a.list("users").get(0)).longValue());
        } else if (a.is("messageActionChatDeleteUser")) {
            r = new TLRPC.TL_messageActionChatDeleteUser();
            r.user_id = IdMap.toInt(a.l("user_id"));
        } else if (a.is("messageActionChatDeletePhoto")) {
            r = new TLRPC.TL_messageActionChatDeletePhoto();
        } else if (a.is("messageActionChatEditPhoto")) {
            r = new TLRPC.TL_messageActionChatEditPhoto();
            r.photo = photo(a.o("photo"));
        } else {
            r = new TLRPC.TL_messageActionEmpty();
        }
        return r;
    }

    static TLRPC.Message message(TObj m) {
        if (m == null || m.is("messageEmpty")) {
            TLRPC.TL_messageEmpty e = new TLRPC.TL_messageEmpty();
            if (m != null) {
                e.id = m.i("id");
            }
            return e;
        }
        TLRPC.Message r;
        if (m.is("messageService")) {
            r = new TLRPC.TL_messageService();
            r.action = action(m.o("action"));
        } else if (m.o("fwd_from") != null) {
            TLRPC.TL_messageForwarded f = new TLRPC.TL_messageForwarded();
            TObj fw = m.o("fwd_from");
            f.fwd_date = fw.i("date");
            f.fwd_from_id = fw.o("from_id") != null && fw.o("from_id").is("peerUser") ? IdMap.toInt(fw.o("from_id").l("user_id")) : 0;
            r = f;
        } else {
            r = new TLRPC.TL_message();
        }
        int me = org.telegram.messenger.UserConfig.getClientUserId();
        r.id = m.i("id");
        r.date = m.i("date");
        r.out = m.b("out");
        TObj to = m.o("peer_id");
        long dkey = dialogKey(to);
        r.dialog_id = dkey;
        TObj from = m.o("from_id");
        int fromId;
        if (from != null && from.is("peerUser")) {
            fromId = IdMap.toInt(from.l("user_id"));
        } else if (to != null && to.is("peerUser")) {
            fromId = r.out ? me : IdMap.toInt(to.l("user_id"));
        } else {
            fromId = 0;
        }
        r.from_id = fromId;
        if (to != null && to.is("peerUser")) {
            TLRPC.TL_peerUser pu = new TLRPC.TL_peerUser();
            pu.user_id = r.out ? IdMap.toInt(to.l("user_id")) : me;
            r.to_id = pu;
        } else {
            r.to_id = peer(to);
        }
        int[] rs = readState.get(dkey);
        if (rs != null) {
            r.unread = r.out ? r.id > rs[1] : r.id > rs[0];
        }
        String[] text = new String[]{m.s("message") == null ? "" : m.s("message")};
        if (!m.is("messageService")) {
            r.media = media(m.o("media"), text);
        } else {
            r.media = new TLRPC.TL_messageMediaEmpty();
        }
        r.message = text[0];
        return r;
    }

    static void lists(TObj o, ArrayList<TLRPC.Message> messages, ArrayList<TLRPC.Chat> chats, ArrayList<TLRPC.User> users) {
        // UZ: avval foydalanuvchi/chat (hash'lar), keyin xabarlar / EN: users/chats first (hashes), then messages
        for (Object c : o.list("chats")) {
            chats.add(chat((TObj) c));
        }
        for (Object u : o.list("users")) {
            users.add(user((TObj) u));
        }
        for (Object m : o.list("messages")) {
            messages.add(message((TObj) m));
        }
    }

    static TLRPC.TL_updates_state state(TObj s) {
        TLRPC.TL_updates_state r = new TLRPC.TL_updates_state();
        r.pts = s.i("pts");
        r.qts = s.i("qts");
        r.date = s.i("date");
        r.seq = s.i("seq");
        r.unread_count = s.i("unread_count");
        return r;
    }

    static TLRPC.Update update(TObj u) {
        int curPts = org.telegram.messenger.MessagesStorage.lastPtsValue;
        if (u.is("updateNewMessage") || u.is("updateNewChannelMessage")) {
            TLRPC.TL_updateNewMessage r = new TLRPC.TL_updateNewMessage();
            r.message = message(u.o("message"));
            r.pts = u.is("updateNewMessage") ? u.i("pts") : curPts;
            return r;
        } else if (u.is("updateMessageID")) {
            TLRPC.TL_updateMessageID r = new TLRPC.TL_updateMessageID();
            r.id = u.i("id");
            r.random_id = u.l("random_id");
            return r;
        } else if (u.is("updateDeleteMessages")) {
            TLRPC.TL_updateDeleteMessages r = new TLRPC.TL_updateDeleteMessages();
            r.messages = new ArrayList<Integer>();
            for (Object o : u.list("messages")) {
                r.messages.add(((Number) o).intValue());
            }
            r.pts = u.i("pts");
            return r;
        } else if (u.is("updateUserStatus")) {
            TLRPC.TL_updateUserStatus r = new TLRPC.TL_updateUserStatus();
            r.user_id = IdMap.toInt(u.l("user_id"));
            r.status = status(u.o("status"));
            return r;
        } else if (u.is("updateUserName")) {
            TLRPC.TL_updateUserName r = new TLRPC.TL_updateUserName();
            r.user_id = IdMap.toInt(u.l("user_id"));
            r.first_name = u.s("first_name");
            r.last_name = u.s("last_name");
            return r;
        } else if (u.is("updateUserTyping")) {
            TLRPC.TL_updateUserTyping r = new TLRPC.TL_updateUserTyping();
            r.user_id = IdMap.toInt(u.l("user_id"));
            return r;
        } else if (u.is("updateChatUserTyping")) {
            TLRPC.TL_updateChatUserTyping r = new TLRPC.TL_updateChatUserTyping();
            r.chat_id = IdMap.chat(u.l("chat_id"), false);
            TObj fr = u.o("from_id");
            r.user_id = fr != null && fr.is("peerUser") ? IdMap.toInt(fr.l("user_id")) : 0;
            return r;
        } else if (u.has("pts") && u.i("pts") > 0) {
            // UZ: tushunilmagan, lekin pts olib keladigan yangilanish — pts'ni oldinga suramiz / EN: unknown update carrying pts: only advance pts
            TLRPC.TL_updateReadMessages r = new TLRPC.TL_updateReadMessages();
            r.messages = new ArrayList<Integer>();
            r.pts = u.i("pts");
            return r;
        }
        return null;
    }

    static ArrayList<TLRPC.Update> updateList(ArrayList<Object> in) {
        ArrayList<TLRPC.Update> out = new ArrayList<TLRPC.Update>();
        for (Object o : in) {
            TLRPC.Update x = update((TObj) o);
            if (x != null) {
                out.add(x);
            }
        }
        return out;
    }

    static TLRPC.TL_updates_state stateOf(TObj o) {
        return o == null ? null : state(o);
    }

    static TLRPC.Updates updates(TObj o) {
        if (o.is("updates") || o.is("updatesCombined")) {
            TLRPC.Updates r = o.is("updates") ? new TLRPC.TL_updates() : new TLRPC.TL_updatesCombined();
            for (Object c : o.list("chats")) {
                r.chats.add(chat((TObj) c));
            }
            for (Object u : o.list("users")) {
                r.users.add(user((TObj) u));
            }
            r.updates = updateList(o.list("updates"));
            r.date = o.i("date");
            r.seq = o.i("seq");
            r.seq_start = o.has("seq_start") ? o.i("seq_start") : o.i("seq");
            return r;
        } else if (o.is("updateShort")) {
            TLRPC.TL_updateShort r = new TLRPC.TL_updateShort();
            r.update = update(o.o("update"));
            r.date = o.i("date");
            return r.update == null ? null : r;
        } else if (o.is("updatesTooLong")) {
            return new TLRPC.TL_updatesTooLong();
        } else if (o.is("updateShortMessage") || o.is("updateShortChatMessage")) {
            TObj m = TObj.of("message").put("id", o.i("id")).put("date", o.i("date")).put("message", o.s("message"))
                    .put("out", o.b("out"));
            if (o.is("updateShortMessage")) {
                m.put("peer_id", TObj.of("peerUser").put("user_id", o.l("user_id")));
                m.put("from_id", TObj.of("peerUser").put("user_id", o.b("out") ? (long) org.telegram.messenger.UserConfig.getClientUserId() : o.l("user_id")));
            } else {
                m.put("peer_id", TObj.of("peerChat").put("chat_id", o.l("chat_id")));
                m.put("from_id", TObj.of("peerUser").put("user_id", o.l("from_id")));
            }
            TLRPC.TL_updates r = new TLRPC.TL_updates();
            TLRPC.TL_updateNewMessage n = new TLRPC.TL_updateNewMessage();
            n.message = message(m);
            n.pts = o.i("pts");
            r.updates.add(n);
            r.date = o.i("date");
            r.seq = 0;
            r.seq_start = 0;
            return r;
        }
        return null;
    }

    static TLRPC.messages_SentMessage sent(TObj o) {
        TLRPC.TL_messages_sentMessage r = new TLRPC.TL_messages_sentMessage();
        if (o.is("updateShortSentMessage")) {
            r.id = o.i("id");
            r.date = o.i("date");
            r.pts = o.i("pts");
            return r;
        }
        for (Object x : o.list("updates")) {
            TObj u = (TObj) x;
            if (u.is("updateMessageID")) {
                r.id = u.i("id");
            } else if (u.is("updateNewMessage") || u.is("updateNewChannelMessage")) {
                TObj m = u.o("message");
                if (m != null) {
                    r.date = m.i("date");
                    if (r.id == 0) {
                        r.id = m.i("id");
                    }
                }
                if (u.has("pts")) {
                    r.pts = u.i("pts");
                }
            }
        }
        if (r.date == 0) {
            r.date = o.i("date");
        }
        return r;
    }

    static TLRPC.messages_StatedMessage stated(TObj o) {
        TLRPC.TL_messages_statedMessage r = new TLRPC.TL_messages_statedMessage();
        for (Object c : o.list("chats")) {
            r.chats.add(chat((TObj) c));
        }
        for (Object u : o.list("users")) {
            r.users.add(user((TObj) u));
        }
        for (Object x : o.list("updates")) {
            TObj u = (TObj) x;
            if (u.is("updateNewMessage") || u.is("updateNewChannelMessage")) {
                r.message = message(u.o("message"));
                if (u.has("pts")) {
                    r.pts = u.i("pts");
                }
            }
        }
        r.seq = 0;
        return r;
    }

    static TLRPC.TL_chatFull fullChat(TObj fc) {
        TLRPC.TL_chatFull r = new TLRPC.TL_chatFull();
        r.id = IdMap.chat(fc.l("id"), fc.is("channelFull"));
        TLRPC.TL_chatParticipants ps = new TLRPC.TL_chatParticipants();
        ps.chat_id = r.id;
        TObj parts = fc.o("participants");
        if (parts != null && parts.is("chatParticipants")) {
            ps.version = parts.i("version");
            for (Object x : parts.list("participants")) {
                TObj p = (TObj) x;
                TLRPC.TL_chatParticipant cp = new TLRPC.TL_chatParticipant();
                cp.user_id = IdMap.toInt(p.l("user_id"));
                cp.inviter_id = IdMap.toInt(p.l("inviter_id"));
                cp.date = p.i("date");
                ps.participants.add(cp);
                if (p.is("chatParticipantCreator")) {
                    ps.admin_id = cp.user_id;
                }
            }
        }
        r.participants = ps;
        r.chat_photo = photo(fc.o("chat_photo"));
        r.notify_settings = new TLRPC.TL_peerNotifySettingsEmpty();
        return r;
    }

    static TLObject toOld2(TObj o, TLObject request) {
        if (o.is("updates.state")) {
            return state(o);
        } else if (o.is("updates.difference") || o.is("updates.differenceSlice")) {
            TLRPC.updates_Difference r = o.is("updates.difference") ? new TLRPC.TL_updates_difference() : new TLRPC.TL_updates_differenceSlice();
            for (Object c : o.list("chats")) {
                r.chats.add(chat((TObj) c));
            }
            for (Object u : o.list("users")) {
                r.users.add(user((TObj) u));
            }
            TObj st = o.is("updates.difference") ? o.o("state") : o.o("intermediate_state");
            if (st != null) {
                int[] rs = null;
                r.state = state(st);
                r.intermediate_state = r.state;
                r.date = r.state.date;
                r.seq = r.state.seq;
            }
            for (Object m : o.list("new_messages")) {
                r.new_messages.add(message((TObj) m));
            }
            r.other_updates = updateList(o.list("other_updates"));
            return r;
        } else if (o.is("updates.differenceEmpty")) {
            TLRPC.TL_updates_differenceEmpty r = new TLRPC.TL_updates_differenceEmpty();
            r.date = o.i("date");
            r.seq = o.i("seq");
            return r;
        } else if (o.is("updates.differenceTooLong")) {
            TLRPC.TL_updates_differenceEmpty r = new TLRPC.TL_updates_differenceEmpty();
            r.date = org.telegram.messenger.MessagesStorage.lastDateValue;
            r.seq = org.telegram.messenger.MessagesStorage.lastSeqValue;
            if (o.has("pts")) {
                org.telegram.messenger.MessagesStorage.lastPtsValue = o.i("pts");
            }
            return r;
        } else if (o.is("messages.dialogs") || o.is("messages.dialogsSlice")) {
            TLRPC.messages_Dialogs r = o.is("messages.dialogs") ? new TLRPC.TL_messages_dialogs() : new TLRPC.TL_messages_dialogsSlice();
            for (Object c : o.list("chats")) {
                r.chats.add(chat((TObj) c));
            }
            for (Object u : o.list("users")) {
                r.users.add(user((TObj) u));
            }
            for (Object x : o.list("dialogs")) {
                TObj d = (TObj) x;
                if (!d.is("dialog")) {
                    continue;
                }
                readState.put(dialogKey(d.o("peer")), new int[]{d.i("read_inbox_max_id"), d.i("read_outbox_max_id")});
            }
            for (Object m : o.list("messages")) {
                r.messages.add(message((TObj) m));
            }
            int skip = request instanceof TLRPC.TL_messages_getDialogs ? ((TLRPC.TL_messages_getDialogs) request).offset : 0;
            int n = 0;
            for (Object x : o.list("dialogs")) {
                TObj d = (TObj) x;
                if (!d.is("dialog")) {
                    continue;
                }
                n++;
                if (n <= skip) {
                    continue;
                }
                TLRPC.TL_dialog dd = new TLRPC.TL_dialog();
                dd.peer = peer(d.o("peer"));
                dd.top_message = d.i("top_message");
                dd.unread_count = d.i("unread_count");
                dd.id = dialogKey(d.o("peer"));
                for (TLRPC.Message mm : r.messages) {
                    if (mm.id == dd.top_message && mm.dialog_id == dd.id) {
                        dd.last_message_date = mm.date;
                    }
                }
                r.dialogs.add(dd);
            }
            r.count = o.has("count") ? o.i("count") : o.list("dialogs").size();
            return r;
        } else if (o.is("messages.messages") || o.is("messages.messagesSlice") || o.is("messages.channelMessages")) {
            TLRPC.messages_Messages r = o.is("messages.messages") ? new TLRPC.TL_messages_messages() : new TLRPC.TL_messages_messagesSlice();
            lists(o, r.messages, r.chats, r.users);
            r.count = o.has("count") ? o.i("count") : r.messages.size();
            return r;
        } else if (o.is("contacts.contacts")) {
            TLRPC.TL_contacts_contacts r = new TLRPC.TL_contacts_contacts();
            for (Object u : o.list("users")) {
                r.users.add(user((TObj) u));
            }
            for (Object x : o.list("contacts")) {
                TLRPC.TL_contact c = new TLRPC.TL_contact();
                c.user_id = IdMap.toInt(((TObj) x).l("user_id"));
                c.mutual = ((TObj) x).b("mutual");
                r.contacts.add(c);
            }
            return r;
        } else if (o.is("contacts.importedContacts")) {
            TLRPC.TL_contacts_importedContacts r = new TLRPC.TL_contacts_importedContacts();
            for (Object u : o.list("users")) {
                r.users.add(user((TObj) u));
            }
            for (Object x : o.list("imported")) {
                TLRPC.TL_importedContact c = new TLRPC.TL_importedContact();
                c.user_id = IdMap.toInt(((TObj) x).l("user_id"));
                c.client_id = ((TObj) x).l("client_id");
                r.imported.add(c);
            }
            return r;
        } else if (o.is("contacts.blocked") || o.is("contacts.blockedSlice")) {
            TLRPC.contacts_Blocked r = o.is("contacts.blocked") ? new TLRPC.TL_contacts_blocked() : new TLRPC.TL_contacts_blockedSlice();
            for (Object u : o.list("users")) {
                r.users.add(user((TObj) u));
            }
            for (Object x : o.list("blocked")) {
                TObj b = (TObj) x;
                TObj pid = b.o("peer_id");
                if (pid != null && pid.is("peerUser")) {
                    TLRPC.TL_contactBlocked cb = new TLRPC.TL_contactBlocked();
                    cb.user_id = IdMap.toInt(pid.l("user_id"));
                    cb.date = b.i("date");
                    r.blocked.add(cb);
                }
            }
            r.count = o.has("count") ? o.i("count") : r.blocked.size();
            return r;
        } else if (o.is("contacts.contactsNotModified")) {
            return new TLRPC.TL_contacts_contactsNotModified();
        } else if (o.is("messages.affectedHistory") || o.is("messages.affectedMessages")) {
            if (request instanceof TLRPC.TL_messages_deleteMessages) {
                return new TLRPC.Vector();
            }
            TLRPC.TL_messages_affectedHistory r = new TLRPC.TL_messages_affectedHistory();
            r.pts = o.i("pts");
            r.seq = 0;
            r.offset = o.i("offset");
            return r;
        } else if (o.is("updateShortSentMessage") || o.is("updates") || o.is("updatesCombined") || o.is("updateShort")
                || o.is("updatesTooLong") || o.is("updateShortMessage") || o.is("updateShortChatMessage")) {
            if (request instanceof TLRPC.TL_contacts_deleteContacts) {
                return new TLRPC.TL_boolTrue();
            }
            if (request instanceof TLRPC.TL_messages_sendMessage) {
                return sent(o);
            } else if (request instanceof TLRPC.TL_messages_sendMedia || request instanceof TLRPC.TL_messages_createChat
                    || request instanceof TLRPC.TL_messages_editChatTitle || request instanceof TLRPC.TL_messages_editChatPhoto
                    || request instanceof TLRPC.TL_messages_addChatUser || request instanceof TLRPC.TL_messages_deleteChatUser
                    || request instanceof TLRPC.TL_messages_forwardMessage) {
                return stated(o);
            }
            return updates(o);
        } else if (o.is("user") || o.is("userEmpty")) {
            return user(o);
        } else if (o.is("messages.chatFull")) {
            TLRPC.TL_messages_chatFull r = new TLRPC.TL_messages_chatFull();
            for (Object c : o.list("chats")) {
                r.chats.add(chat((TObj) c));
            }
            for (Object u : o.list("users")) {
                r.users.add(user((TObj) u));
            }
            r.full_chat = fullChat(o.o("full_chat"));
            return r;
        } else if (o.is("messages.chats")) {
            TLRPC.TL_messages_chats r = new TLRPC.TL_messages_chats();
            for (Object c : o.list("chats")) {
                r.chats.add(chat((TObj) c));
            }
            return r;
        } else if (o.is("upload.file")) {
            TLRPC.TL_upload_file r = new TLRPC.TL_upload_file();
            r.type = new TLRPC.TL_storage_fileUnknown();
            r.mtime = o.i("mtime");
            byte[] raw = (byte[]) o.get("bytes");
            if (raw != null) {
                org.telegram.messenger.ByteBufferDesc bb = org.telegram.messenger.BuffersStorage.getInstance().getFreeBuffer(raw.length);
                bb.buffer.put(raw);
                bb.buffer.position(0);
                r.bytes = bb;
            }
            return r;
        }
        return null;
    }
}
