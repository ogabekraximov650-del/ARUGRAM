// ARUmediaTV — Telegram Mini App. Ilovaning onlayn nusxasi.
//
// Tuzilishi `lib/screens/root_screen.dart` dagidek: 5 ta sahifa bir
// vaqtda quriladi (IndexedStack), pastki panel faqat qaysi biri
// ko'rinishini almashtiradi. Boshqa ekranlar (pleyer, sozlamalar ...)
// `router.js` orqali ustiga ochiladi.
//
// Tab ekranlari: `createX(pageEl) -> { onShow?(), onHide?() }`.

import { bootstrap, tgUser } from './api.js';
import { createBottomNav } from './nav.js';
import { createHome } from './home.js';
import { initRouter } from './router.js';
import { hooks } from './hooks.js';
import { initLite } from './lite.js';
import { createSearch } from './screens/search.js';
import { createCatalog } from './screens/catalog.js';
import { createLibrary } from './screens/library.js';
import { createProfile } from './screens/profile.js';
import { openSeason, openSeasonIds } from './player/player-screen.js';
import { openPublicProfile } from './screens/public-profile.js';
import { startSync } from './sync.js';
import { channelGate } from './services/channel-gate.js';
import { checkTelegram, clearOldBotChat, telegramMe, telegramLogout } from './tg/media.js';
import { setStartup, withTimeout } from './tg/startup.js';
import { watchImages, rescanImages } from './tg/images.js';
import { unreadBadge, ChatController } from './services/support.js';

const tg = window.Telegram?.WebApp;
const app = document.getElementById('app');
initLite();

/** Tab ekrani birinchi marta ko'rsatilganda quriladi: ochilishda 5 ta ekran va ularning so'rovlari birdan ishlamasin. */
function lazyTab(make) {
  let inst: any = null;
  const ensure = () => (inst ||= make() || {});
  return {
    onShow() { ensure().onShow?.(); },
    onHide() { inst?.onHide?.(); },
  };
}

function applyInsets() {
  const root = document.documentElement.style;
  const full = !!tg?.isFullscreen;
  root.setProperty('--safe-top', `${full ? (tg.safeAreaInset?.top || 0) : 0}px`);
  root.setProperty('--content-top', `${full ? (tg.contentSafeAreaInset?.top || 0) : 0}px`);
}

function setupTelegram() {
  if (!tg) return;
  try {
    tg.ready();
    tg.expand();
    tg.setHeaderColor?.('#0A0A0C');
    tg.setBackgroundColor?.('#0A0A0C');
    tg.setBottomBarColor?.('#0A0A0C');
    // Ro'yxatni surganda Mini App yopilib ketmasin.
    tg.disableVerticalSwipes?.();
    tg.enableClosingConfirmation?.();
    applyInsets();
    ['fullscreenChanged', 'safeAreaChanged', 'contentSafeAreaChanged'].forEach((e) => tg.onEvent?.(e, applyInsets));
  } catch (_) { /* eski Telegram — e'tiborsiz */ }
}

function gate(html) {
  app.innerHTML = `<div class="gate"><img src="assets/aru-mark.png" alt="ARU"><div class="msg">${html}</div></div>`;
}

async function main() {
  setupTelegram();
  if (!tg?.initData) {
    gate("ARUmediaTV'ni Telegram ichida oching:<br>botga /start yuboring va <b>«ARUmediaTV'ni ochish»</b> tugmasini bosing.");
    return;
  }
  try {
    await bootstrap();
  } catch (e) {
    if (e?.body?.error === 'banned') {
      gate(`🚫 ${(e.body.message || 'Hisobingiz bloklangan').replace(/</g, '&lt;')}<br><br>Savollaringiz bo'lsa adminga yozing.`);
    } else {
      gate("Ulanib bo'lmadi. Internetni tekshirib, Mini App'ni qayta oching.");
    }
    return;
  }

  initRouter(app);
  hooks.openSeason = openSeason;
  hooks.openSeasonIds = openSeasonIds;
  hooks.openUser = openPublicProfile;

  const pagesEl = document.createElement('div');
  pagesEl.className = 'pages';
  app.appendChild(pagesEl);
  const pages = [0, 1, 2, 3, 4].map((i) => {
    const p = document.createElement('div');
    p.className = 'page' + (i === 0 ? ' active' : '');
    pagesEl.appendChild(p);
    return p;
  });

  const tabs: any[] = [
    createHome(pages[0]),
    lazyTab(() => createSearch(pages[1])),
    lazyTab(() => createCatalog(pages[2])),
    lazyTab(() => createLibrary(pages[3])),
    lazyTab(() => createProfile(pages[4])),
  ];
  let current = 0;

  const nav = createBottomNav(app, (i) => {
    if (i === current) return;
    tabs[current]?.onHide?.();
    current = i;
    pages.forEach((p, k) => p.classList.toggle('active', k === i));
    tabs[i]?.onShow?.();
  });
  hooks.goTab = (i) => nav.go(i);

  // Profil tugmasidagi nuqta: admin yozishmasida o'qilmagan xabar bor (45 s da bir marta).
  const dot = app.querySelector('.nav-item[data-i="4"] .nav-dot');
  const paintDot = () => { if (dot) dot.style.display = unreadBadge.has ? 'block' : 'none'; };
  unreadBadge.listen(paintDot);
  unreadBadge.refresh();
  setInterval(() => {
    if (document.hidden || (ChatController.watchingCount || 0) > 0) return;
    unreadBadge.refresh();
  }, 45000);
  document.addEventListener('visibilitychange', () => { if (!document.hidden) unreadBadge.refresh(); });

  startSync();
  // Telegram (videolar) holati fonda tekshiriladi; kanallarga obuna —
  // ruxsat berilgan bo'lsa orqa fonda (`channel-gate.js`).
  // Ochilganda: Telegram hisobi (oldin ulangan bo'lsa) tekshiriladi, bot chatidagi eski nusxalar tozalanadi. Video va rasmlar
  // yangi tizimdan (`vd`) Telegram hisobisiz olinadi — kirish oynasi ochilmaydi; hisob faqat kerak bo'lganda (yuklash va h.k.) so'raladi.
  const boot = (async () => {
    let ok = await withTimeout(checkTelegram(), 30000).catch(() => false);
    if (ok) {
      // Boshqa Telegram hisobi bilan ochilgan bo'lsa (qurilmada avvalgi hisob
      // sessiyasi qolgan) — eski sessiya tugatiladi va kirish oynasi ochiladi.
      const me = await telegramMe().catch(() => null);
      const opener = tgUser()?.id;
      if (me && opener && `${me.id}` !== `${opener}`) { await telegramLogout().catch(() => {}); ok = false; }
    }
    if (ok) await withTimeout(clearOldBotChat(), 20000).catch(() => {});
    return ok;
  })();
  setStartup(boot);
  watchImages(app);
  // Kanal e'lonidagi "Tomosha qilish" (`worker/src/announce.rs`): `?w=<anime>_<bo'lim>_<qism>` —
  // aynan o'sha anime va qism ochiladi (pleyer). Bir marta: manzildan olib tashlanadi.
  try {
    const raw = new URLSearchParams(location.search).get('w')
      || `${window.Telegram?.WebApp?.initDataUnsafe?.start_param || ''}`.replace(/^w/, '');
    const m = /^(\d+)_(\d+)(?:_(\d+))?$/.exec(raw || '');
    if (m) {
      try { history.replaceState(history.state, '', location.pathname + location.hash); } catch (_) { /* */ }
      setTimeout(() => openSeasonIds(m[1], m[2], m[3] || null), 0);
    }
  } catch (_) { /* */ }
  boot.then((ok) => { if (ok) rescanImages(); })
    .finally(() => channelGate.start());
}

main();

// Uzoq bosilganda brauzer menyusi (rasm manzili va h.k.) chiqmasin; matn maydonlarida (joylash/nusxa) qoladi.
document.addEventListener('contextmenu', (e) => {
  if (e.target?.closest?.('input, textarea, [contenteditable="true"]')) return;
  e.preventDefault();
});
