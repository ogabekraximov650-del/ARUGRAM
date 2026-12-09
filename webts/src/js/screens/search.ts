// Qidiruv — `lib/screens/search_screen.dart`.
//
// Ilovada qidiruv TELEFONDA bajariladi: bo'limlar ro'yxati
// (`/api/seasons`) bir marta olinadi va Rust'dagi
// `rust_search_filter` (`rust/src/search.rs`) nom (`nomi`) bo'yicha,
// katta-kichik harfga qaramay, "ichida bormi" deb filtrlaydi. Bu yerda
// o'sha mantiq JS'da (`searchFilter`). Ro'yxat Bosh sahifa bilan
// umumiy `seasonsRepo` dan olinadi — qo'shimcha so'rov yo'q.

import { icon, spinner, bindTap, cardsHtml, bindCardsProgressive, cardWidth } from '../ui.js';
import { seasonsRepo } from '../seasons.js';
import { hooks } from '../hooks.js';

/** `rust/src/search.rs` -> `rust_search_filter` ning aynan nusxasi. */
export function searchFilter(list, query) {
  const q = `${query ?? ''}`.toLowerCase();
  if (!q.trim()) return [];
  return list.filter((s) => {
    const name = s?.nomi;
    return typeof name === 'string' && name.toLowerCase().includes(q);
  });
}

// Qidiruvdan ochilgan animelar (eng oxirgisi tepada, 40 tagacha) shu qurilmada eslab qolinadi (ilovadagi `SearchRecent` kabi).
const RECENT_KEY = 'aru_search_recent';
function loadRecent() {
  try { const a = JSON.parse(localStorage.getItem(RECENT_KEY) || '[]'); return Array.isArray(a) ? a.filter((x) => Array.isArray(x) && x.length === 2) : []; } catch (_) { return []; }
}
function rememberRecent(s) {
  const k = [Number(s.anime_id), Number(s.season_id)];
  const l = [k, ...loadRecent().filter((x) => !(x[0] === k[0] && x[1] === k[1]))].slice(0, 40);
  try { localStorage.setItem(RECENT_KEY, JSON.stringify(l)); } catch (_) { /* */ }
}
const rankOf = (s, rec) => { const i = rec.findIndex((x) => x[0] === Number(s.anime_id) && x[1] === Number(s.season_id)); return i < 0 ? Infinity : i; };

export function createSearch(page) {
  page.style.overflow = 'hidden';
  page.innerHTML = `
    <div class="srch-root">
      <div class="home-head p20">
        <div>
          <div class="ph-title">ARU<span class="m">MEDIATV</span></div>
          <div class="sub">Qidiruv</div>
        </div>
      </div>
      <div class="srch-box">
        ${icon('search', { size: 24, color: 'rgba(255,255,255,0.7)' })}
        <input class="srch-input" type="search" enterkeyhint="search" autocomplete="off"
          autocorrect="off" spellcheck="false" placeholder="Anime qidirish...">
        <div class="srch-clear">${icon('close', { size: 20, color: 'rgba(255,255,255,0.7)' })}</div>
      </div>
      <div class="srch-body"></div>
    </div>`;
  const input = page.querySelector('.srch-input');
  const clearBtn = page.querySelector('.srch-clear');
  const body = page.querySelector('.srch-body');

  let results = [];
  let searching = false;
  let hasSearched = false;
  let seq = 0;

  function render() {
    clearBtn.classList.toggle('on', input.value.length > 0);
    if (searching) {
      body.innerHTML = `<div class="srch-center">${spinner(32, 2)}</div>`;
      return;
    }
    if (results.length === 0) {
      const off = hasSearched;
      body.innerHTML = `<div class="srch-center">
        ${icon(off ? 'search_off' : 'search', { size: 48, color: 'rgba(255,255,255,0.24)' })}
        <div class="srch-msg">${off ? 'Qidiruv natijalari topilmadi' : 'Anime nomini yozib qidiruv qiling'}</div>
      </div>`;
      return;
    }
    const list = results;
    const w = cardWidth(page.clientWidth);
    body.innerHTML = `<div class="grid">${cardsHtml(list, w)}</div><div class="bottom-space"></div>`;
    bindCardsProgressive(body.querySelector('.grid'), list, w, (s) => { rememberRecent(s); hooks.openSeason(s); });
  }

  async function search(query) {
    const my = ++seq;
    if (!query.trim()) {
      // Bo'sh qidiruv — oxirgi ochilgan animelar (tarix).
      if (seasonsRepo.items.length === 0) { try { await seasonsRepo.load(); } catch (_) { /* */ } if (my !== seq) return; }
      const rec = loadRecent();
      results = seasonsRepo.items.filter((x) => rankOf(x, rec) !== Infinity).sort((x, y) => rankOf(x, rec) - rankOf(y, rec));
      hasSearched = false;
      render();
      return;
    }
    if (seasonsRepo.items.length === 0) {
      searching = true;
      render();
      try { await seasonsRepo.load(); } catch (_) { /* */ }
      if (my !== seq) return;
      searching = false;
    }
    { const rec = loadRecent(); results = searchFilter(seasonsRepo.items, query).sort((x, y) => rankOf(x, rec) - rankOf(y, rec)); }
    hasSearched = true;
    body.scrollTop = 0;
    render();
  }

  input.addEventListener('input', () => search(input.value));
  input.addEventListener('keydown', (e) => { if (e.key === 'Enter') input.blur(); });
  bindTap(clearBtn, () => {
    seq++;
    input.value = '';
    searching = false;
    search('');
  }, { scale: false });

  search('');
  return {
    onShow() { if (!input.value.trim()) search(''); },
    onHide() { input.blur(); },
  };
}
