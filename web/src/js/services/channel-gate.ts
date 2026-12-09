// Majburiy obuna kanallari — `lib/services/channel_gate.dart` (Mini App).
//
// Bepul bo'limni ko'rishdan oldin foydalanuvchidan ruxsat so'raladi
// (`needsConsent`); ruxsat berilsa pleyer darhol ochiladi.
// Eski Telegram hisobi orqali avtomatik qo'shilish tizimi OLIB TASHLANDI
// (Telegram akkaunt ulash tizimi o'chirildi) — tick() endi no-op.
// Ruxsat bazada (`users_db.chan_consent`, `sync.js` -> putSettings).

import { api, currentUser } from '../api.js';
import { chanConsent, updateSettings } from './user-settings.js';

const EVERY = 5 * 60 * 1000;
const LIMIT_PAUSE = 30 * 60 * 1000;
const BUSY_POLL = 10 * 1000;
const LIST_TTL = 15 * 60 * 1000;
const subs = new Set<any>();

let list = null;
let listAt = 0;
let timer = 0;
let running = false;
let busy = false;
const skip = new Set<any>();

const ls = {
  get(k) { try { return JSON.parse(localStorage.getItem(`${k}_${currentUser()?.id || 0}`) || 'null'); } catch (_) { return null; } },
  set(k, v) { try { localStorage.setItem(`${k}_${currentUser()?.id || 0}`, JSON.stringify(v)); } catch (_) { /* */ } },
};
const done = () => new Set(ls.get('chan_done') || []);

export const channelGate = {
  listen(fn) { subs.add(fn); return () => subs.delete(fn); },
  emit() { subs.forEach((f) => { try { f(); } catch (_) { /* */ } }); },
  get consented() { return chanConsent(); },
  get channels() { if (!list) list = ls.get('chan_list'); return list; },
  /** Ruxsat so'ralishi kerakmi. */
  get needsConsent() {
    if (this.consented) return false;
    const l = this.channels;
    return l == null || l.length > 0;
  },
  async refresh({ force = false } = {}) {
    const now = Date.now();
    if (!force && list && now - listAt < LIST_TTL) return;
    try {
      const j = await api('/api/channels');
      list = (j?.items || []).map((c) => ({ id: c.id, kind: `${c.kind || ''}`, title: `${c.title || ''}`, url: `${c.url || ''}` }));
      listAt = now;
      ls.set('chan_list', list);
      this.emit();
    } catch (_) { /* */ }
  },
  grant() { updateSettings({ chanConsent: true }); this.emit(); arm(5000); },
  revoke() { updateSettings({ chanConsent: false }); clearTimeout(timer); this.emit(); },
  start() { if (this.consented) arm(5000); },
};

export function setVideoBusy(v) { busy = !!v; }

function arm(ms) {
  clearTimeout(timer);
  timer = setTimeout(tick, ms);
}

async function tick() {
  // Telegram akkaunt tizimi olib tashlandi — avtomatik qo'shilish yo'q.
}
