// Rasmlarni `vd` tizimidan ko'rsatish (eski `tg/images.ts` ning Telegram'siz nusxasi).
//
// `api.js -> imageUrl` `<img>`ga 1x1 rasm va fayl nomini beradi (`#aru=`, tarmoq
// so'rovi ketmaydi): shu modul uni kuzatib, haqiqiy rasmni `vdImageInfo` ->
// `vdImageBytes` bilan ochib (deshifrlab) blob URL qilib qo'yadi. `vd` tizimida
// topilmasa — `o=` dagi oddiy (worker) manzilga qaytadi (eski rasmlar uchun).
// To'g'ridan-to'g'ri `/api/image|media` manzilli `<img>`lar ham ko'riladi
// (worker'dan ochiq bayt keladigan eski fayllar).

import { vdImageInfo, vdImageBytes } from './store.js';
import { guessType } from '../tg/ctr.js';
import { fileGet, filePut } from '../tg/chunk-cache.js';

const queue = new Map<any, any>(); // nom -> [{img, orig}]
let timer = 0;

const nameOf = (src: any) => { const m = /\/api\/(?:image|media)\/([^?#]+)/.exec(src || ''); return m ? decodeURIComponent(m[1]) : ''; };

function consider(img) {
  if (!(img instanceof HTMLImageElement) || img.dataset.aru) return;
  const src = img.getAttribute('src') || '';
  let name = ''; let orig = '';
  const i = src.indexOf('#aru=');
  if (src.startsWith('data:') && i > 0) {
    const p = new URLSearchParams(src.slice(i + 1));
    name = p.get('aru') || ''; orig = p.get('o') || '';
  } else if (/\/api\/(image|media)\//.test(src)) {
    name = nameOf(src); orig = src;
  }
  if (!name) return;
  img.dataset.aru = '1';
  img.decoding = 'async';
  if (!queue.has(name)) queue.set(name, []);
  queue.get(name).push({ img, orig });
  clearTimeout(timer);
  timer = setTimeout(flush, 120);
}

// ── Yangi tizim (`vd`): rasm shifrlangan holda Cloudflare keshidan keladi, brauzer ochadi; ochilgani qurilma kaliti bilan diskda saqlanadi ──
const vdUrls = new Map<any, any>(); // nom -> objectURL

async function vdCached(name: any) {
  if (vdUrls.has(name)) return vdUrls.get(name);
  const hit = await fileGet(`vd:${name}`);
  if (!hit) return null;
  const u = URL.createObjectURL(new Blob([hit.bytes], { type: hit.type || guessType(name) }));
  vdUrls.set(name, u);
  return u;
}

function setSrc(list: any, url: any) { list.forEach(({ img }: any) => { if (img.isConnected) img.src = url; }); }

async function flush() {
  let batch = [...queue.entries()];
  queue.clear();
  if (!batch.length) return;
  // Avval DISK keshi: bor rasmlar tarmoqqa umuman so'rovsiz, darhol chiqadi.
  const rest: any[] = [];
  const need: any[] = [];
  await Promise.all(batch.map(async (b) => {
    const u = await vdCached(b[0]).catch(() => null);
    if (u) setSrc(b[1], u); else need.push(b);
  }));
  if (!need.length) return;
  const infos = await vdImageInfo(need.map((b) => b[0])).catch(() => need.map(() => null));
  let i = 0;
  const worker = async () => {
    while (i < need.length) {
      const k = i++; const b = need[k]; const inf = infos[k];
      if (!inf) { rest.push(b); continue; } // vd tizimida yo'q — eski oddiy rasm
      try {
        const bytes = await vdImageBytes(inf);
        const type = guessType(b[0]);
        const u = URL.createObjectURL(new Blob([bytes], { type }));
        vdUrls.set(b[0], u);
        filePut(`vd:${b[0]}`, bytes, type);
        setSrc(b[1], u);
      } catch (_) { rest.push(b); }
    }
  };
  await Promise.all([worker(), worker(), worker(), worker()]);
  // `vd` dan chiqmaganlar (eski oddiy rasmlar) — oddiy (worker) manzilga qaytadi.
  batch = rest;
  if (!batch.length) return;
  batch.forEach(([, list]) => list.forEach(({ img, orig }: any) => { if (img.isConnected && orig) img.src = orig; }));
}

/** Ekrandagi barcha rasmlarni bir marta ko'rib chiqadi. */
export function scanImages(root = document) { root.querySelectorAll('img').forEach((img) => consider(img)); }

/** Sahifa dinamik o'zgarganda ham yangi `<img>`lar kuzatiladi. */
export function watchImages(root = document) {
  new MutationObserver((muts) => {
    for (const m of muts) {
      if (m.type === 'attributes') consider(m.target);
      m.addedNodes.forEach((n) => {
        if (n.nodeType !== 1) return;
        if (n.tagName === 'IMG') consider(n); else n.querySelectorAll?.('img').forEach(consider);
      });
    }
  }).observe(root, { childList: true, subtree: true, attributes: true, attributeFilter: ['src'] });
  scanImages(root);
}
