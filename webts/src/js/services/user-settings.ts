// `AuthService.updateSettings` (ilova): statistikani yashirish va kanallarga
// obuna ruxsati. Hisobdagi qiymat darhol (shu sahifada) o'zgaradi, serverga
// esa yagona yozuv yo'li — `sync.js` (`putSettings`) orqali ketadi.
import { currentUser } from '../api.js';
import { putSettings } from '../sync.js';

const subs = new Set<any>();
export function onSettings(fn) { subs.add(fn); return () => subs.delete(fn); }

export function hiddenStats() { return (currentUser()?.hidden_stats || []).map((e) => `${e}`); }
export function chanConsent() { return currentUser()?.chan_consent === true; }
/** Animelarni account (obuna) holatiga qarab ko'rsatish. Bazada saqlanadi (`users_db.acct_filter`). */
export function acctFilter() { return currentUser()?.acct_filter === true; }

export function updateSettings(o: any = {}) { const { hiddenStats: hs, chanConsent: cc, acctFilter: af } = o;
  const u = currentUser();
  if (!u) return;
  if (hs !== undefined) u.hidden_stats = [...hs];
  if (cc !== undefined) u.chan_consent = !!cc;
  if (af !== undefined) u.acct_filter = !!af;
  putSettings(hiddenStats(), chanConsent(), acctFilter());
  subs.forEach((f) => { try { f(u); } catch (_) { /* */ } });
}
