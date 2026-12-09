// Emoji MATNNI ko'rsatish (`lib/widgets/emoji_text.dart`).
// Emoji yuborish paneli (TgEmoji.ttf, emoji oynasi, GIF/stiker tanlagich)
// FOYDALANUVCHI TALABI bilan olib tashlandi: emoji faqat qurilma klaviaturasi
// orqali yoziladi. Bu yerda faqat matnni HTML qilish qoldi.
//
//   richText(text)        — HTML: emoji to'liq rangda, \n -> <br>
//   plainEmojiText(text)  — eski `[ce:..]` / `[pe:..]` belgilarsiz oddiy matn
//   graphemes(s), isEmojiCluster(s)

import { esc } from '../format.js';

const CE = /\[ce:(-?\d{1,20}):([^\]]{1,16})\]/g;
const PE = /\[pe:(\d{1,16}):(\d{1,9}):([^\]]{0,16})\]/g;

/** Eski maxsus emoji va to'plam emojilari — oddiy emoji. */
export function plainEmojiText(text) {
  let t = `${text ?? ''}`;
  if (t.includes('[ce:')) t = t.replace(CE, (_, __, e) => e);
  if (t.includes('[pe:')) t = t.replace(PE, (_, __, ___, e) => e || '');
  return t;
}

const seg = typeof Intl !== 'undefined' && Intl.Segmenter ? new Intl.Segmenter(undefined, { granularity: 'grapheme' }) : null;

/** Grafema bo'laklari (emoji bitta belgi emas). */
export function graphemes(s) {
  if (!s) return [];
  if (seg) return [...seg.segment(s)].map((x) => x.segment);
  return Array.from(s);
}

/** `_isEmojiCluster` */
export function isEmojiCluster(cluster) {
  const cps = (Array.from(cluster) as any[]).map((c: any) => c.codePointAt(0));
  if (!cps.length) return false;
  if (cps.includes(0xFE0F) || cps.includes(0x20E3)) return true;
  const c = cps[0];
  if (c >= 0x1F1E6 && c <= 0x1F1FF) return true;
  if (c >= 0x1F300 && c <= 0x1FAFF) return true;
  if (c >= 0x1F000 && c <= 0x1F2FF) return true;
  if (c >= 0x2600 && c <= 0x27BF) return true;
  if (c >= 0x2B00 && c <= 0x2BFF) return true;
  return false;
}

/**
 * Matnni HTML qiladi: harflar berilgan rangda (alpha bilan), EMOJI esa
 * to'liq rangda (`.emj`) — "qoramtir emoji" bo'lmasin.
 */
export function richText(text) {
  const t = plainEmojiText(text);
  if (!t) return '';
  let out = '';
  let buf = '';
  let bufEmoji = null;
  const flush = () => {
    if (!buf) return;
    const h = esc(buf).replace(/\n/g, '<br>');
    out += bufEmoji ? `<span class="emj">${h}</span>` : h;
    buf = '';
  };
  for (const ch of graphemes(t)) {
    const e = isEmojiCluster(ch);
    if (bufEmoji !== null && bufEmoji !== e) flush();
    bufEmoji = e;
    buf += ch;
  }
  flush();
  return out;
}
