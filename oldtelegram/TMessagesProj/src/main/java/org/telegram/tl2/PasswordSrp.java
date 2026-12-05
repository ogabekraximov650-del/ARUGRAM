/*
 * UZ: Ikki bosqichli parol (2FA) uchun SRP hisobi va so'rov/javob obyektlari.
 * EN: SRP computation and request/response objects for two-step verification (2FA).
 * RU: Raschet SRP i obekty zaprosa/otveta dlya dvuhetapnoj proverki (2FA).
 */
package org.telegram.tl2;

import org.telegram.messenger.TLObject;

import java.math.BigInteger;
import java.security.MessageDigest;
import java.security.SecureRandom;

import javax.crypto.Mac;
import javax.crypto.spec.SecretKeySpec;

public class PasswordSrp {

    /** UZ: account.getPassword so'rovi / EN: account.getPassword request */
    public static class GetPassword extends TLObject {
        @Override
        public Class<? extends TLObject> responseClass() {
            return Info.class;
        }
    }

    /** UZ: auth.checkPassword so'rovi / EN: auth.checkPassword request */
    public static class CheckPassword extends TLObject {
        public long srpId;
        public byte[] a;
        public byte[] m1;

        @Override
        public Class<? extends TLObject> responseClass() {
            return org.telegram.messenger.TLRPC.TL_auth_authorization.class;
        }
    }

    /** UZ: account.password javobi (SRP parametrlari) / EN: account.password response (SRP parameters) */
    public static class Info extends TLObject {
        public boolean hasPassword;
        public byte[] salt1;
        public byte[] salt2;
        public int g;
        public byte[] p;
        public byte[] srpB;
        public long srpId;
        public String hint;
    }

    private static byte[] sha256(byte[]... parts) throws Exception {
        MessageDigest md = MessageDigest.getInstance("SHA-256");
        for (byte[] b : parts) {
            md.update(b);
        }
        return md.digest();
    }

    private static byte[] sh(byte[] data, byte[] salt) throws Exception {
        return sha256(salt, data, salt);
    }

    private static byte[] pbkdf2(byte[] password, byte[] salt, int iter) throws Exception {
        Mac mac = Mac.getInstance("HmacSHA512");
        mac.init(new SecretKeySpec(password, "HmacSHA512"));
        mac.update(salt);
        mac.update(new byte[]{0, 0, 0, 1});
        byte[] u = mac.doFinal();
        byte[] res = u.clone();
        for (int i = 1; i < iter; i++) {
            u = mac.doFinal(u);
            for (int j = 0; j < res.length; j++) {
                res[j] ^= u[j];
            }
        }
        return res;
    }

    private static byte[] pad(BigInteger v) {
        byte[] b = v.toByteArray();
        byte[] r = new byte[256];
        if (b.length > 256) {
            System.arraycopy(b, b.length - 256, r, 0, 256);
        } else {
            System.arraycopy(b, 0, r, 256 - b.length, b.length);
        }
        return r;
    }

    private static byte[] pad(byte[] b) {
        return pad(new BigInteger(1, b));
    }

    /** UZ: parolni tekshirish so'rovini hisoblaydi (null — parametrlar noto'g'ri) / EN: builds the check request (null if params invalid) */
    public static CheckPassword compute(Info info, String password) throws Exception {
        BigInteger p = new BigInteger(1, info.p);
        BigInteger g = BigInteger.valueOf(info.g);
        BigInteger b = new BigInteger(1, info.srpB);
        if (p.bitLength() != 2048 || b.signum() <= 0 || b.compareTo(p) >= 0) {
            return null;
        }
        byte[] pw = password.getBytes("UTF-8");
        byte[] ph1 = sh(sh(pw, info.salt1), info.salt2);
        byte[] ph2 = sh(pbkdf2(ph1, info.salt1, 100000), info.salt2);
        BigInteger x = new BigInteger(1, ph2);
        byte[] gPad = pad(g);
        BigInteger k = new BigInteger(1, sha256(info.p, gPad));
        BigInteger v = g.modPow(x, p);
        byte[] ab = new byte[256];
        new SecureRandom().nextBytes(ab);
        BigInteger a = new BigInteger(1, ab);
        BigInteger ga = g.modPow(a, p);
        byte[] gaPad = pad(ga);
        byte[] gbPad = pad(b);
        BigInteger u = new BigInteger(1, sha256(gaPad, gbPad));
        BigInteger t = b.subtract(k.multiply(v).mod(p)).mod(p);
        BigInteger sa = t.modPow(a.add(u.multiply(x)), p);
        byte[] ka = sha256(pad(sa));
        byte[] hp = sha256(info.p);
        byte[] hg = sha256(gPad);
        byte[] xr = new byte[32];
        for (int i = 0; i < 32; i++) {
            xr[i] = (byte) (hp[i] ^ hg[i]);
        }
        byte[] m1 = sha256(xr, sha256(info.salt1), sha256(info.salt2), gaPad, gbPad, ka);
        CheckPassword r = new CheckPassword();
        r.srpId = info.srpId;
        r.a = gaPad;
        r.m1 = m1;
        return r;
    }
}
