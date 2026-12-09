// Pleyer ekrani — `lib/screens/video_player_screen.dart` ning onlayn nusxasi.
//
// Tepada pleyer (inline / to'liq ekran), tagida "hozir ko'rilmoqda" qatori,
// tablar (Ma'lumot | Qismlar | Bo'limlar | Izohlar) va qism navigatsiyasi.
// Yuklab olish / o'chirish / kesh YO'Q (faqat onlayn). Video fMP4 bo'lib
// Telegram orqali keladi (`source.js` + `engine.js`).

import { createEnhancer } from './enhance.js';
import { api, imageUrl, currentUser, API_BASE } from '../api.js';
import { openBilling } from '../screens/billing.js';
import { onSettings } from '../services/user-settings.js';
import { push, back as routerBack } from '../router.js';
import { hooks } from '../hooks.js';
import { icon, spinner, toast, promptDialog, bindTap, mdDialog } from '../ui.js';
import { dlStat, dlStart, dlPause, dlRemove, dlRefresh } from '../vd/downloads.js';
import { uploadFile as vdUpload } from '../vd/upload.js';
import { thumbOfEpisode } from '../vd/thumb.js';
import { formatBytes } from '../screens/stats.js';
import { esc, formatCount } from '../format.js';
import { seasonsRepo } from '../seasons.js';
import { billing } from '../services/billing.js';
import { channelGate, setVideoBusy } from '../services/channel-gate.js';
import { watchHistory, watchProgress } from '../services/history.js';
import { createCommentsTab } from '../comments.js';
import { channelConsent, ratingSheet, qualityDialog, subRequired } from './gates.js';
import { loadSeasonInfo, seasonFromDisk, rateSeason, setSeasonFavorite, SeasonInfo } from './season-info.js';
import {
  QUALITIES, fileNameOf, mp4Qualities, fmp4Qualities, requestFmp4, waitForFmp4, chooseSource,
  startPlayback, releasePlayback, explainError,
} from './source.js';
import {
  formatHours, formatMomentYmd, formatRating, fileSizeLabel, fmtDur, introRangesOf,
  seasonIsFree, playerSettings,
} from './util.js';

const HIDE_MS = 5000;
const SPEEDS = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 1.75, 2];
const toI = (v) => { const n = parseInt(`${v ?? 0}`, 10); return Number.isFinite(n) ? n : 0; };
const epNum = (e) => toI(e?.epizod_number);
const epId = (e) => toI(e?.epizod_id);
const epKey = (e) => `${e?.epizod_id ?? e?.epizod_number ?? ''}`;
const playable = (e) => fmp4Qualities(e).length > 0 || mp4Qualities(e).length > 0;
const qualitiesOf = (e) => {
  const set = new Set([...fmp4Qualities(e), ...mp4Qualities(e)]);
  return QUALITIES.filter((q) => set.has(q));
};

export function openSeason(season, opts = {}) {
  if (!season) return;
  push((el, route) => buildScreen(el, route, season, opts), { transition: 'fade' });
}

/** Faqat ID bilan (tarix, statistika, kutubxona). */
export function openSeasonIds(animeId: any, seasonId: any, epizodId: any, extra: any = {}) {
  const a = toI(animeId); const s = toI(seasonId);
  const season = extra.season || seasonsRepo.find(a, s) || { anime_id: a, season_id: s };
  openSeason({ ...season, anime_id: a, season_id: s }, {
    startEpizodId: epizodId ? toI(epizodId) : null,
    startAtMs: extra.startAtMs ?? null,
  });
}

function buildScreen(el, route, season, opts) {
  el.classList.add('pl');
  let mode = '';
  let gateOff = null;
  let player = null;

  // Sahifa hamma uchun ochiq: pullik qism qism darajasida cheklanadi (pleyer oynasida "Obuna sotib olish"), pastdagi ma'lumot/qismlar/bo'limlar/izohlar ko'rinib turadi.
  const canWatch = () => !needsConsent();
  const needsConsent = () => !billing.active && seasonIsFree(season) && channelGate.needsConsent;

  function decide() {
    if (player && canWatch()) return;
    const next = needsConsent() ? 'consent' : 'player';
    if (next === mode) return;
    mode = next;
    gateOff?.(); gateOff = null;
    if (next === 'player') { el.innerHTML = ''; player = buildPlayer(el, route, season, opts); }
    else if (next === 'consent') gateOff = channelConsent(el);
    else subRequired(el);
  }
  billing.load({ force: true }).catch(() => {});
  const offB = billing.listen(decide);
  const offC = channelGate.listen(decide);
  decide();

  return {
    onBack: () => (player ? player.onBack() : true),
    dispose() { offB(); offC(); gateOff?.(); player?.dispose(); },
  };
}

// ═════════════════════════════════════════════════════════════════════
function buildPlayer(el, route, season, opts) {
  const A = toI(season.anime_id);
  const S = toI(season.season_id);
  let info = seasonFromDisk(A, S);
  let eps = [];
  let loadingEps = true;
  let cur = null;
  let curName = '';
  let selQ = null;
  let userChose = false;
  let eng = null;
  let token = 0;
  let intended = true; // foydalanuvchi niyati: ijro yoki pauza
  let busy = false;
  let waiting = '';
  let errShown = false;
  let showCtl = true;
  let hideT = 0;
  let locked = false;
  let fs = false;
  let tab = 0;
  let ranges = [];
  let introIdx = -1;
  let introTries = {};
  let lastSkip = 0;
  let sleepLeft = 0;
  let sleepMin = 0;
  let sleepT = 0;
  let abort = null;
  let lastSave = 0;
  let lastTick = 0;
  let rate = 1;
  let drag = null;
  let disposed = false;
  let commentsCtl = null;
  let seasonsList = null;
  let noticeT = 0;

  const sStr = (k) => `${info?.season?.[k] ?? season[k] ?? ''}`;
  const sNum = (k) => { const v = info?.season?.[k] ?? season[k]; return toI(v); };
  const bolim = () => (sNum('bolim_id') > 0 ? sNum('bolim_id') : sNum('season_id') > 0 ? sNum('season_id') : 1);

  el.innerHTML = `
    <div class="pl-main">
      <div class="pl-top-part">
        <div class="pl-head">
          <div class="gbtn pl-back">${icon('arrow_back', { size: 24, color: '#fff' })}</div>
          <div class="nm"></div>
        </div>
        <div class="pl-boxwrap">${boxHtml()}</div>
        <div class="pl-now"></div>
        <div class="pl-tabs">
          ${['Ma\'lumot', 'Qismlar', 'Bo\'limlar', 'Izohlar'].map((t, i) => `<div class="pl-tab" data-i="${i}">${t}</div>`).join('')}
        </div>
      </div>
      <div class="pl-pages">
        <div class="pl-pane" data-p="0"></div>
        <div class="pl-pane" data-p="1"></div>
        <div class="pl-pane" data-p="2"></div>
        <div class="pl-pane cm-pane" data-p="3"></div>
      </div>
      <div class="pl-epnav">
        <button class="prev">${icon('skip_previous', { size: 26 })}<span class="lb">Oldingi</span></button>
        <button class="next"><span class="lb">Keyingi</span>${icon('skip_next', { size: 26 })}</button>
      </div>
    </div>`;

  const $ = (s) => el.querySelector(s);
  const box = $('.pl-box');
  const video = $('video');
  $('.pl-subbtn').addEventListener('click', () => openBilling({ startPage: 1 }));
  // Obuna holati yoki sozlama o'zgarsa: qulf, ro'yxat va pleyer oynasi yangilanadi.
  const refreshAccess = () => {
    if (disposed) return;
    if (cur && !isLocked(cur)) showSubBox(false);
    paintEps(); paintNav();
    if (!cur) autoOpen();
  };
  const offBill = billing.listen(refreshAccess);
  const offSet = onSettings(refreshAccess);

  // ── Tasvirni yaxshilash (MX Pleyerdagi "Smart Enhance" kabi, lekin anime uchun sozlangan) ──
  // WebGL shader (ilovadagi bilan bir xil: deband/denoise, o'tkirlik, chiziqlar, rang). WebGL bo'lmasa — CSS filtri.
  const ENH_LABEL = ["O'chiq", 'Yengil', 'Kuchli', 'Maksimal', 'Anime HD'];
  const enhancer = createEnhancer(video, box);
  // CSS zaxirasi FAQAT rang (SVG konvolyutsiya CPU'da ishlab qotirardi — olib tashlandi).
  function cssEnhance(lv) {
    video.style.filter = lv === 1 ? 'saturate(1.18) contrast(1.07) brightness(1.02)'
      : lv === 2 ? 'saturate(1.35) contrast(1.14) brightness(1.03)'
      : lv >= 3 ? 'saturate(1.4) contrast(1.17) brightness(1.03)' : '';
  }
  function applyEnhance() {
    const lv = playerSettings.enhance;
    if (lv === 0) { enhancer.stop(); cssEnhance(0); return; }
    if (enhancer.start(lv)) cssEnhance(0); else cssEnhance(lv);
  }
  const onEnhFail = () => cssEnhance(Math.min(1, playerSettings.enhance));
  window.addEventListener('aru-enhance-failed', onEnhFail);
  applyEnhance();
  const panes = [...el.querySelectorAll('.pl-pane')];
  const tabEls = [...el.querySelectorAll('.pl-tab')];

  function boxHtml() {
    return `<div class="pl-box show">
      <video playsinline webkit-playsinline preload="auto"></video>
      <div class="pl-empty"><span class="ic" style="font-size:52px;width:52px;height:52px;color:rgba(255,255,255,0.24)">play_circle</span><span>Ko'rmoqchi bo'lgan qismni tanlang</span></div>
      <div class="pl-err"><span class="ic" style="font-size:40px;width:40px;height:40px;color:rgba(255,255,255,0.38)">error</span><div class="et"></div><div class="rt">Qayta urinish</div></div>
      <div class="pl-gest"></div>
      <div class="pl-ctrl">
        <div class="pl-top pl-fs-only">
          <button class="fsback">${icon('arrow_back', { size: 24 })}</button>
          <div class="tt"><div class="t1"></div><div class="t2"></div></div>
          <button class="lock">${icon('lock_open', { size: 22 })}</button>
          <button class="gear">${icon('settings', { size: 22 })}</button>
          <button class="eplist">${icon('playlist_play', { size: 22 })}</button>
          <button class="fsexit">${icon('fullscreen_exit', { size: 22 })}</button>
        </div>
        <div class="pl-bottom">
          <div class="pl-brow pl-fsbtns pl-fs-only">
            <button class="pl-fsb prev2">${icon('skip_previous', { size: 24 })}</button>
            <button class="pl-fsb main pp2">${icon('play_arrow', { size: 30 })}</button>
            <button class="pl-fsb next2">${icon('skip_next', { size: 24 })}</button>
          </div>
          <div class="pl-brow">
            <div class="pl-track"><div class="tr"></div><div class="bf"></div><div class="pd"></div><div class="th"></div></div>
            <div class="pl-time">0:00/0:00</div>
            <button class="pl-fsx pl-nfs-only gearn">${icon('settings', { size: 22 })}</button>
            <button class="pl-fsx pl-nfs-only fsbtn"><svg width="22" height="22" viewBox="0 0 24 24" fill="#fff"><path d="M6 14c-.55 0-1 .45-1 1v3c0 .55.45 1 1 1h3c.55 0 1-.45 1-1s-.45-1-1-1H7v-2c0-.55-.45-1-1-1zm0-4c.55 0 1-.45 1-1V7h2c.55 0 1-.45 1-1s-.45-1-1-1H6c-.55 0-1 .45-1 1v3c0 .55.45 1 1 1zm11 7h-2c-.55 0-1 .45-1 1s.45 1 1 1h3c.55 0 1-.45 1-1v-3c0-.55-.45-1-1-1s-1 .45-1 1v2zM14 7c0 .55.45 1 1 1h2v2c0 .55.45 1 1 1s1-.45 1-1V6c0-.55-.45-1-1-1h-3c-.55 0-1 .45-1 1z"/></svg></button>
          </div>
        </div>
      </div>
      <div class="pl-center"><div class="ring"><div class="pl-ring"></div></div><div class="pp">${icon('play_arrow', { size: 40, color: '#fff' })}</div></div>
      <div class="pl-wait"></div>
      <div class="pl-subbox"><b>Obuna kerak</b><span>Bu qismni ko'rish uchun obuna sotib oling</span><button class="pl-subbtn">Obuna sotib olish</button></div>
      <div class="pl-thin"><div class="bf"></div><div class="pd"></div></div>
      <div class="pl-badge l"></div><div class="pl-badge r"></div>
      <div class="pl-notice"><span></span></div>
      <div class="pl-intro">${icon('fast_forward', { size: 15, color: '#fff' })}<span>O'tkazish</span></div>
      <div class="pl-unlock">${icon('lock', { size: 20, color: '#E2620F' })}</div>
      <div class="pl-scrim"></div>
      <div class="pl-pan pl-menu"></div>
      <div class="pl-pan pl-speed"></div>
      <div class="pl-pan pl-eplist"></div>
      <div class="pl-pan pl-menu pl-set" style="top:50px;right:8px"></div>
      <div class="pl-sleep"><div class="pn"></div></div>
    </div>`;
  }

  // ── Umumiy yordamchilar ─────────────────────────────────────────
  // Obuna (yoki admin). Obunasiz faqat bepul qism (`free`) ochiladi. Sozlama "Animelarni account holatiga qarab ko'rsatish" YOQILGAN bo'lsa
  // va obuna yo'q bo'lsa pullik qismlar ro'yxatda ko'rinmaydi; o'chiq bo'lsa hammasi ko'rinadi, lekin pullik qism ochilmaydi.
  const isSub = () => billing.active || currentUser()?.is_admin === true;
  const isLocked = (e) => !isSub() && e?.free === false;
  const hidePaid = () => currentUser()?.acct_filter === true && !isSub();
  const ordered = () => eps.filter((e) => playable(e) && !(hidePaid() && isLocked(e))).sort((a, b) => epNum(b) - epNum(a));
  const curIndex = () => { const k = cur ? epKey(cur) : null; return k == null ? -1 : ordered().findIndex((e) => epKey(e) === k); };

  function notice(text, ms = 2600) {
    const n = $('.pl-notice');
    n.querySelector('span').textContent = text;
    n.classList.add('on');
    clearTimeout(noticeT);
    noticeT = setTimeout(() => n.classList.remove('on'), ms);
  }

  function paintBusy() {
    const b = busy || !!waiting;
    box.classList.toggle('busy', b);
    const w = $('.pl-wait');
    const txt = waiting;
    w.textContent = txt;
    w.classList.toggle('on', !!txt);
  }

  function paintPP() {
    const playing = intended;
    const ic = playing ? 'pause' : 'play_arrow';
    el.querySelectorAll('.pl-center .pp .ic, .pp2 .ic').forEach((n) => { n.textContent = ic; });
    $('.lock .ic').textContent = locked ? 'lock' : 'lock_open';
    $('.lock .ic').style.color = locked ? '#E2620F' : '#fff';
  }

  function paintShow() {
    box.classList.toggle('show', showCtl);
    box.classList.toggle('locked', locked);
  }

  function scheduleHide() {
    clearTimeout(hideT);
    hideT = setTimeout(() => { showCtl = false; paintShow(); }, HIDE_MS);
  }
  function keepShown() { showCtl = true; paintShow(); scheduleHide(); }
  function holdShown() { showCtl = true; paintShow(); clearTimeout(hideT); }

  // ── Sarlavhalar, ro'yxatlar ────────────────────────────────────
  function paintTitle() {
    const name = sStr('nomi');
    $('.pl-head .nm').textContent = `${bolim()}-bo'lim  ${name}`;
    $('.t1').textContent = name || (cur?.epizod_name ?? '');
    if (cur) {
      const en = `${cur.epizod_name ?? ''}`;
      $('.t2').textContent = `${bolim()}-bo'lim · ${epNum(cur)}-qism${en ? ` · ${en}` : ''}`;
    } else $('.t2').textContent = '';
  }

  function paintNow() {
    const host = $('.pl-now');
    if (!cur) { host.innerHTML = ''; return; }
    const views = toI(cur.views_total); const wm = toI(cur.watch_ms_total); const added = toI(cur.ready_at) || toI(cur.created_at); // birinchi sifat joylangan vaqt
    const stat = (ic, t) => `<span class="s">${icon(ic, { size: 11.5, fill: false, color: 'rgba(255,255,255,0.45)' })}${esc(t)}</span>`;
    host.innerHTML = `<div class="in"><span class="a">${bolim()}-bo'lim · ${epNum(cur)}-qism</span>
      ${stat('visibility', formatCount(views))}${stat('schedule', formatHours(wm))}${added > 0 ? stat('event_available', formatMomentYmd(added)) : ''}</div>`;
  }

  function paintNav() {
    const list = ordered(); const i = curIndex();
    const hasNext = i > 0; const hasPrev = i >= 0 && i < list.length - 1;
    $('.pl-epnav .prev .lb').textContent = hasPrev ? `${epNum(list[i + 1])}-qism` : 'Oldingi';
    $('.pl-epnav .next .lb').textContent = hasNext ? `${epNum(list[i - 1])}-qism` : 'Keyingi';
    $('.pl-epnav .prev').disabled = !hasPrev;
    $('.pl-epnav .next').disabled = !hasNext;
    $('.prev2').disabled = !hasPrev;
    $('.next2').disabled = !hasNext;
  }

  const emptyHtml = (ic, text) => `<div class="pl-empty">${icon(ic, { size: 48, color: 'rgba(255,255,255,0.2)' })}<div class="m">${text}</div></div>`;
  const clock = (ms) => {
    const t = Math.max(0, Math.floor(ms / 1000));
    const h = Math.floor(t / 3600); const m = Math.floor((t % 3600) / 60); const sec = t % 60;
    return h > 0 ? `${h}:${String(m).padStart(2, '0')}:${String(sec).padStart(2, '0')}` : `${m}:${String(sec).padStart(2, '0')}`;
  };

  /** Qism qatori (Android `EpisodeTile`): raqam/play belgisi, "N-qism", holat matni, ulashish. */
  function epTile(e) {
    const isCur = !!cur && epKey(e) === epKey(cur);
    const h = watchHistory.findEpisode(A, S, epId(e));
    const pos = toI(h?.positionMs); const dur = toI(h?.durationMs);
    const frac = dur > 0 ? Math.min(1, Math.max(0, pos / dur)) : 0;
    const finished = dur > 0 && pos > dur - 5000;
    const resumable = dur > 0 && pos >= 3000 && !finished;
    const seen = !isCur && finished;
    const status = isLocked(e) ? 'Obuna kerak' : resumable ? `${clock(pos)} dan davom etasiz` : finished ? "Ko'rildi \u2713" : isCur ? 'Hozir ijro etilmoqda' : "Ko'rilmagan";
    const en = `${e.epizod_name ?? ''}`.trim();
    return `<div class="pl-ep${isCur ? ' cur' : ''}${seen ? ' seen' : ''}" data-k="${esc(epKey(e))}">
      <div class="row">
        <div class="main"><div class="bx" data-tk="${esc(epKey(e))}">${isCur ? icon('play_arrow', { size: 26, color: '#fff' }) : `<span>${epNum(e)}</span>`}</div>
          <div class="tx"><div class="t">${epNum(e)}-qism</div><div class="st">${esc(en ? `${status} \u00B7 ${en}` : status)}</div></div></div>
        <div class="share" data-k="${esc(epKey(e))}">${icon('share', { size: 22, color: 'rgba(255,255,255,0.6)' })}</div>
        <div class="frm" data-k="${esc(epKey(e))}">${icon('photo_library', { size: 22, color: 'rgba(255,255,255,0.6)' })}</div>
        <div class="dlb" data-k="${esc(epKey(e))}"></div>
      </div>
      <div class="dlq" hidden></div>
      <div class="frq" hidden></div>
      ${resumable ? `<div class="bar"><div class="fill" style="width:${(frac * 100).toFixed(1)}%"></div></div>` : ''}
    </div>`;
  }

  /** Qism kadrlari (Telegram slaydshou kadrlari): qator ostida ochiladi, o'ngga-chapga surib ko'riladi. */
  async function showFrames(e, box) {
    box.dataset.ok = '1';
    box.innerHTML = '<div class="frs">Kadrlar yuklanmoqda\u2026</div>';
    let urls = [];
    try {
      const r = await fetch(`${API_BASE}/api/epizods/${A}/${S}/${epId(e)}/frames`);
      if (r.ok) {
        const b = new Uint8Array(await r.arrayBuffer());
        for (let p = 0; p + 4 <= b.length;) {
          const n = ((b[p] << 24) | (b[p + 1] << 16) | (b[p + 2] << 8) | b[p + 3]) >>> 0; p += 4;
          if (n < 3 || p + n > b.length) break;
          urls.push(URL.createObjectURL(new Blob([b.slice(p, p + n)], { type: 'image/jpeg' }))); p += n;
        }
      }
    } catch (_) { /* */ }
    if (disposed) return;
    if (!urls.length) { box.dataset.ok = ''; box.innerHTML = '<div class="frs">Bu qism uchun kadrlar hali tayyor emas</div>'; return; }
    box.innerHTML = `<div class="frp">${urls.map((u) => `<img src="${u}" alt="">`).join('')}</div><div class="frc">1/${urls.length}</div>`;
    const sc = box.querySelector('.frp'); const cn = box.querySelector('.frc');
    sc.addEventListener('scroll', () => { cn.textContent = `${Math.round(sc.scrollLeft / sc.clientWidth) + 1}/${urls.length}`; }, { passive: true });
  }

  function shareEpisode(e) {
    const link = `https://arumediatvuz.pages.dev/s/${A}/${S}/${epId(e)}`;
    const text = `${sStr('nomi')} \u00B7 ${epNum(e)}-qism`;
    if (navigator.share) { navigator.share({ text: `${text}\n${link}` }).catch(() => {}); return; }
    const tg = window.Telegram?.WebApp;
    const u = `https://t.me/share/url?url=${encodeURIComponent(link)}&text=${encodeURIComponent(text)}`;
    try { if (tg?.openTelegramLink) { tg.openTelegramLink(u); return; } } catch (_) { /* */ }
    window.open(u, '_blank');
  }

  /** Qism kadrlari: ko'rinishga kirganda yasaladi, FAQAT brauzer keshida saqlanadi (`vd/thumb.js`). */
  let thumbIO = null;
  function lazyThumbs(pane, list) {
    thumbIO?.disconnect();
    if (!('IntersectionObserver' in window)) return;
    thumbIO = new IntersectionObserver((entries) => {
      entries.forEach((en) => {
        if (!en.isIntersecting) return;
        const n = en.target; thumbIO.unobserve(n);
        const e = list.find((x) => epKey(x) === n.dataset.tk);
        if (!e || n.classList.contains('th')) return;
        thumbOfEpisode(e).then((u) => { if (u && !disposed && n.isConnected) { n.style.backgroundImage = `url(${u})`; n.classList.add('th'); } }).catch(() => {});
      });
    }, { rootMargin: '120px' });
    pane.querySelectorAll('.bx[data-tk]').forEach((n) => thumbIO.observe(n));
  }

  function paintEps() {
    const pane = panes[1];
    const list = ordered();
    if (loadingEps && list.length === 0) { pane.innerHTML = `<div class="pl-empty">${spinner(32, 2)}</div>`; return; }
    if (!list.length) {
      pane.innerHTML = emptyHtml('play_arrow', hidePaid() && eps.length ? "Bu bo'limda bepul qism yo'q \u2014 ko'rish uchun obuna oling" : 'Qismlar mavjud emas');
      if (!loadingEps && !eps.length && !cur) { const t = $('.pl-empty span:last-child'); if (t) t.textContent = 'Qismlar mavjud emas'; }
      return;
    }
    pane.innerHTML = `<div class="pl-eptiles">${list.map(epTile).join('')}</div>`;
    pane.querySelectorAll('.pl-ep').forEach((n) => {
      const e = list.find((x) => epKey(x) === n.dataset.k);
      n.querySelector('.main').addEventListener('click', () => {
        if (!e) return;
        if (cur && epKey(e) === epKey(cur)) togglePlay();
        else playEpisode(e, { resumeMs: savedPosMs(e) });
      });
      n.querySelector('.share').addEventListener('click', () => e && shareEpisode(e));
      n.querySelector('.frm').addEventListener('click', () => {
        const q = n.querySelector('.frq');
        q.hidden = !q.hidden;
        if (!q.hidden && e && !q.dataset.ok) showFrames(e, q);
      });
      n.querySelector('.dlb').addEventListener('click', () => {
        const q = n.querySelector('.dlq');
        q.hidden = !q.hidden;
        if (!q.hidden && e) qualitiesOf(e).forEach((x) => dlRefresh(fileNameOf(e[`url_${x}`]), toI(e[`size_${x}`])));
        paintDl();
      });
    });
    paintDl();
    lazyThumbs(pane, list);
  }

  const dlBtn = (st) => {
    if (st.done) return icon('check', { size: 24, color: '#4ADE80' });
    if (st.run || st.queued) {
      const pct = st.total > 0 ? Math.min(100, Math.floor((st.got / st.total) * 100)) : 0;
      return `<div class="dlring" style="--p:${pct}"><span>${pct}</span></div>`;
    }
    return icon('download', { size: 24, color: 'rgba(255,255,255,0.6)' });
  };
  /** Yuklash holati: tugma (hamma sifat bo'yicha) va ochilgan sifat qatorlari — ro'yxatni qayta chizmasdan. */
  function paintDl() {
    const list = ordered();
    panes[1].querySelectorAll('.pl-ep').forEach((n) => {
      const e = list.find((x) => epKey(x) === n.dataset.k);
      if (!e) return;
      const qs = qualitiesOf(e);
      const sts = qs.map((x) => dlStat(fileNameOf(e[`url_${x}`])));
      const agg = { done: sts.some((x) => x.done), run: sts.some((x) => x.run || x.queued), got: 0, total: 0 };
      sts.filter((x) => x.run || x.queued).forEach((x) => { if (x.total && x.got / x.total >= (agg.total ? agg.got / agg.total : 0)) { agg.got = x.got; agg.total = x.total; } });
      if (!agg.done || agg.run) n.querySelector('.dlb').innerHTML = dlBtn(agg.run ? { ...agg, done: false } : agg);
      else n.querySelector('.dlb').innerHTML = dlBtn(agg);
      const box = n.querySelector('.dlq');
      if (!box.hidden) renderDlBox(box, e);
    });
  }

  /** Sifat qatorlari (foiz, hajm, tezlik, pauza, tozalash) — qism qatorida va sozlamalar oynasida bir xil. */
  function renderDlBox(box, e) {
    const qs = qualitiesOf(e);
    box.innerHTML = qs.map((x) => {
      const name = fileNameOf(e[`url_${x}`]); const st = dlStat(name);
      const total = st.total || toI(e[`size_${x}`]);
      const pct = total > 0 ? Math.min(100, Math.floor((st.got / total) * 100)) : 0;
      const chips = `${st.queued && !st.run ? '<i class="dlc">navbatda</i>' : ''}${st.run && st.speed ? `<i class="dlc a">${formatBytes(st.speed)}/s</i>` : ''}${st.retry ? '<i class="dlc w">qayta urinilmoqda</i>' : ''}${st.error && !st.run ? `<i class="dlc w">xato</i>` : ''}`;
      return `<div class="dlr" data-q="${x}"><div class="in"><div class="h"><b class="q">${x}</b><b class="p${st.done ? ' ok' : ''}">${st.done ? 100 : pct}%</b><span class="b">${formatBytes(st.done ? st.total : st.got)} / ${total > 0 ? formatBytes(total) : '\u2014'}</span></div>
        ${chips ? `<div class="ch">${chips}</div>` : ''}<div class="pb"><div style="width:${st.done ? 100 : pct}%"></div></div></div>
        ${st.done ? '' : `<button class="sq go">${icon(st.run || st.queued ? 'pause' : 'download', { size: 20, color: st.run || st.queued ? '#E2620F' : '#fff' })}</button>`}
        <button class="sq rm">${icon('delete', { fill: false, size: 20, color: 'rgba(255,255,255,0.7)' })}</button></div>`;
    }).join('');
    box.querySelectorAll('.dlr').forEach((r) => {
      const x = r.dataset.q; const name = fileNameOf(e[`url_${x}`]);
      r.querySelector('.q').addEventListener('click', () => playEpisode(e, { resumeMs: savedPosMs(e) }));
      r.querySelector('.go')?.addEventListener('click', () => { const st = dlStat(name); if (st.run || st.queued) dlPause(name); else dlStart(name); });
      r.querySelector('.rm').addEventListener('click', async () => {
        const ok = await mdDialog({ title: 'Tozalash', html: `Rostanham ${x} sifatidagi videoni tozalab tashlaysizmi?`, confirm: { label: 'Tozalash', color: '#F87171' }, dismiss: 'Bekor qilish' });
        if (ok) { await dlRemove(name); paintDl(); }
      });
    });

  }
  const onDl = () => {
    if (disposed) return;
    paintDl();
    const d = sheetEl?.querySelector('.shdl');
    if (d && cur) renderDlBox(d, cur);
  };
  window.addEventListener('aru-dl', onDl);
  // Ko'rish paytida ham keshga tushgan hajm (foiz, MB) jonli yangilanadi: ochiq sifat qatorlari sekundiga bir marta keshdan o'qiladi.
  const dlPoll = setInterval(() => {
    if (disposed) return;
    const want = new Map<any, any>();
    const add = (e) => { if (e) qualitiesOf(e).forEach((x) => want.set(fileNameOf(e[`url_${x}`]), toI(e[`size_${x}`]))); };
    if (sheetEl && cur) add(cur);
    panes[1].querySelectorAll('.dlq:not([hidden])').forEach((b) => { const k = b.closest('.pl-ep')?.dataset.k; add(ordered().find((x) => epKey(x) === k)); });
    want.forEach((t, n) => { if (n) dlRefresh(n, t); });
  }, 1000);

  function centerOnCur() {
    requestAnimationFrame(() => {
      const n = panes[1].querySelector('.pl-ep.cur');
      if (n && panes[1].clientHeight) panes[1].scrollTop = n.offsetTop - (panes[1].clientHeight - n.offsetHeight) / 2;
    });
  }

  async function loadSeasons() {
    const key = `aru_seasons_${A}`;
    try { const c = JSON.parse(localStorage.getItem(key) || 'null'); if (Array.isArray(c)) { seasonsList = c; paintSeasons(); } } catch (_) { /* */ }
    try {
      const fresh = await api(`/api/seasons/anime/${A}`);
      if (Array.isArray(fresh)) { seasonsList = fresh; try { localStorage.setItem(key, JSON.stringify(fresh)); } catch (_) { /* */ } }
    } catch (_) { /* */ }
    if (seasonsList == null) seasonsList = [];
    if (!disposed) paintSeasons();
  }

  function paintSeasons() {
    const pane = panes[2];
    if (seasonsList == null) { pane.innerHTML = `<div class="pl-empty">${spinner(32, 2)}</div>`; return; }
    if (!seasonsList.length) { pane.innerHTML = emptyHtml('play_arrow', "Bo'limlar topilmadi"); return; }
    pane.innerHTML = '<div class="pl-snlist">' + seasonsList.map((s, i) => {
      const isCur = `${s.season_id}` === `${S}`;
      const b = s.bolim_id ?? s.season_id ?? '';
      const nm = `${s.nomi ?? ''}`;
      const u = imageUrl(s.photo_url);
      return `<div class="pl-sn${isCur ? ' cur' : ''}" data-i="${i}">
        <div class="ph">${u ? `<img src="${esc(u)}" alt="" loading="lazy" onerror="this.remove()">` : ''}</div>
        <div class="tx"><div class="n1">${esc(nm || `${b}-bo'lim`)}</div><div class="n2">${esc(b)}-bo'lim \u00B7 ${toI(s.epizod_count)} qism</div></div>
        ${isCur ? icon('play_arrow', { size: 24, color: '#E2620F' }) : ''}</div>`;
    }).join('') + '</div>';
    pane.querySelectorAll('.pl-sn').forEach((n) => n.addEventListener('click', () => {
      const s = seasonsList[+n.dataset.i];
      if (!s || `${s.season_id}` === `${S}`) return;
      route.close();
      setTimeout(() => hooks.openSeason(s), 60);
    }));
  }

  function paintInfo() {
    const pane = panes[0];
    const mine = info?.myStars || 0;
    const fav = !!info?.isFav;
    const rc = sNum('rating_count');
    const line = (ic, l, v) => `<div class="pl-stat">${icon(ic, { fill: false, size: 16, color: 'rgba(255,255,255,0.45)' })}<span class="l">${l}:</span><span class="v">${esc(v)}</span></div>`;
    const inf = (l, v) => (v ? `<div class="pl-inf"><div class="l">${l}</div><div class="v">${esc(v)}</div></div>` : '');
    const tav = sStr('tavsif');
    const created = sNum('created_at');
    const trName = sStr('tr_name');
    const trPhoto = sStr('tr_photo');
    const trBio = sStr('tr_bio');
    pane.innerHTML = `
      <div class="pl-acts">
        <div class="pl-act rate">${icon('star', { fill: mine > 0, size: 22, color: '#FFC93C' })}<span class="lb">${mine > 0 ? `Bahoyingiz: ${mine}` : 'Baholash'}</span></div>
        <div class="pl-act fav">${icon('favorite', { fill: fav, size: 22, color: '#E2620F' })}<span class="lb">${fav ? 'Sevimlilarda' : "Sevimlilarga qo'shish"}</span></div>
      </div>
      <div class="pl-card">
        ${line('visibility', "Ko'rishlar", formatCount(sNum('views_total')))}
        ${line('schedule', 'Tomosha vaqti', `${formatHours(sNum('watch_ms_total'))} soat`)}
        ${line('favorite', "Sevimlilarga qo'shilgan", formatCount(sNum('fav_count')))}
        ${line('star', 'Reyting', rc > 0 ? `${formatRating(info?.rating || 0)}  (${formatCount(rc)} ta baho)` : 'hali baholanmagan')}
        ${line('movie_creation', "Bo'lim", `${bolim()}-bo'lim \u00B7 ${formatCount(sNum('epizod_count'))} qism`)}
        ${created > 0 ? line('event_available', "Qo'shilgan sana", formatMomentYmd(created)) : ''}
      </div>
      <div class="pl-card">
        ${inf('Turi', sStr('turi'))}${inf('Yili', sStr('yili'))}${inf('Janri', sStr('janri'))}
        ${inf('Studio', sStr('studio'))}${inf('Holati', sStr('holati'))}
        ${tav ? `<div class="pl-desc-t">Tavsif</div><div class="pl-desc">${esc(tav)}</div>` : ''}
      </div>
      ${trName ? `<div class="pl-card">
        <div class="pl-tr-l">Tarjimon</div>
        <div class="pl-tr-row"><span class="pl-tr-ava">${trPhoto ? `<img src="${esc(imageUrl(trPhoto))}" alt="" onerror="this.remove()">` : ''}<span class="in">${esc(trName.slice(0, 1).toUpperCase())}</span></span>
          <span class="pl-tr-n">${esc(trName)}</span></div>
        ${trBio ? `<div class="pl-desc pl-tr-bio">${esc(trBio)}</div>` : ''}
      </div>` : ''}
      <div style="height:24px"></div>`;
    pane.querySelector('.rate').addEventListener('click', async () => {
      const v = await ratingSheet(info?.myStars || 0);
      if (v == null) return;
      info = rateSeason(A, S, v, baseInfo());
      paintInfo();
    });
    pane.querySelector('.fav').addEventListener('click', () => {
      info = setSeasonFavorite(A, S, !(info?.isFav), baseInfo());
      paintInfo();
    });
  }
  const baseInfo = () => info || new SeasonInfo({ season: { ...season }, rating: 0, myStars: 0, isFav: false });

  let tpT = 0;
  function setTab(i) {
    tab = i;
    el.classList.toggle('et', i === 1);
    panes.forEach((p, k) => p.classList.toggle('on', k === i));
    tabEls.forEach((t, k) => t.classList.toggle('on', k === i));
    if (i === 1) centerOnCur();
    if (i === 3 && !commentsCtl) {
      commentsCtl = createCommentsTab(panes[3], {
        animeId: A, seasonId: S, expanded: false,
        onExpanded: (v) => {
          // Haqiqiy balandlikdan silliq animatsiya (ilovadagi AnimatedAlign 220 ms): max-height 1000 px dan emas.
          const tp = $('.pl-top-part');
          tp.style.setProperty('--tp-h', `${tp.scrollHeight}px`);
          el.classList.toggle('cx', !!v); commentsCtl?.setExpanded(!!v);
          clearTimeout(tpT); if (!v) tpT = setTimeout(() => tp.style.removeProperty('--tp-h'), 300);
        },
      });
    }
    if (i !== 3) { el.classList.remove('cx'); commentsCtl?.setExpanded(false); }
  }

  // ── Qismlarni yuklash ─────────────────────────────────────────
  const epsKey = `aru_eps_${A}_${S}`;
  let epsFresh = false; // ro'yxat serverdan keldimi (keshdagisi eskirgan bo'lishi mumkin)
  async function loadEpisodes() {
    try {
      const c = JSON.parse(localStorage.getItem(epsKey) || 'null');
      if (Array.isArray(c) && c.length) { eps = c; loadingEps = false; afterEps(); }
    } catch (_) { /* */ }
    try {
      const fresh = await api(`/api/epizods/${A}/${S}`);
      if (Array.isArray(fresh)) {
        eps = fresh;
        try { localStorage.setItem(epsKey, JSON.stringify(fresh)); } catch (_) { /* */ }
        if (cur) { // ochiq qism yangi qatori bilan almashtiriladi (intro, sifatlar)
          const f = fresh.find((e) => epId(e) === epId(cur));
          if (f) { Object.assign(cur, f); ranges = introRangesOf(cur); introIdx = -1; introTries = {}; }
        }
      }
    } catch (_) { /* */ }
    loadingEps = false;
    epsFresh = true;
    if (!disposed) afterEps();
  }

  function afterEps() { paintEps(); paintNav(); autoOpen(); }

  // To'xtagan joy kaliti qism bo'yicha — sifat o'zgarsa ham bitta.
  // (Avval fayl nomi bo'yicha edi: formatni tanlash kiritilgach saqlash va o'qish turli kalit
  // ishlatib, eski nuqtadan boshlanardi.)
  const progKey = (e) => `pg:${toI(e?.anime_id) || A}:${toI(e?.season_id) || S}:${epId(e)}`;
  function savedPosMs(e) {
    const own = watchProgress.positionOf(progKey(e));
    if (own != null) return own;
    // Eski yozuvlar (fayl nomi bo'yicha): hamma sifat va format ichidan eng kattasi.
    let best = null;
    for (const q of QUALITIES) {
      for (const f of ['url_', 'fmp4_url_']) {
        const n = fileNameOf(e[`${f}${q}`]);
        const p = n ? watchProgress.positionOf(n) : null;
        if (p != null && (best == null || p > best)) best = p;
      }
    }
    if (best != null) return best;
    const h = watchHistory.findEpisode(A, S, epId(e));
    return h && h.positionMs > 0 ? h.positionMs : null;
  }

  /** Pullik qism (yoki bepul qism yo'q): pleyer oynasida "Obuna sotib olish" (ekran almashmaydi). */
  function showSubBox(on) {
    const b = $('.pl-subbox');
    if (!b) return;
    b.classList.toggle('on', on);
    if (on) { try { video.pause(); } catch (_) { /* */ } intended = false; paintPP(); $('.pl-empty').style.display = 'none'; }
  }

  function autoOpen() {
    if (cur || disposed) return;
    const list = ordered();
    if (!list.length) return;
    let target = null; let at = null;
    if (opts.startEpizodId) {
      target = list.find((e) => epId(e) === opts.startEpizodId) || null;
      if (target) at = opts.startAtMs ?? null;
    }
    // So'ralgan qism keshdagi (eski) ro'yxatda yo'q — yangi ro'yxatni kutamiz,
    // aks holda boshqa qism ochilib qolardi (yangi qo'shilgan qism e'lonidan kirganda).
    if (!target && opts.startEpizodId && !epsFresh) return;
    if (!target) {
      const last = watchHistory.lastOfSeason(A, S);
      if (last) { target = list.find((e) => epId(e) === last.epizodId) || null; if (target) at = savedPosMs(target); }
    }
    if (!target) target = list.filter((e) => !isLocked(e)).pop() || null;
    if (!target) { showSubBox(true); return; }
    playEpisode(target, { resumeMs: at, playing: true });
  }

  // ── Ijro ───────────────────────────────────────────────────────
  function pickQuality(e) {
    const av = qualitiesOf(e);
    if (selQ && av.includes(selQ)) return selQ;
    if (!userChose) {
      const sv = watchHistory.qualityOf(A, S, epId(e));
      if (sv && av.includes(sv)) return sv;
    }
    return fmp4Qualities(e)[0] || av[0] || '';
  }

  function destroyEngine() {
    abort?.abort(); abort = null;
    try { eng?.destroy(); } catch (_) { /* */ }
    eng = null;
  }

  function showError(e) {
    const x = explainError(e);
    const er = $('.pl-err');
    er.querySelector('.et').innerHTML = `<b style="color:#fff">${esc(x.title)}</b><br>${esc(x.text)}`;
    er.classList.add('on');
    errShown = true; busy = false; waiting = ''; paintBusy();
  }
  function clearError() { $('.pl-err').classList.remove('on'); errShown = false; }

  let autoRetry = 0;
  let lastDown = 0;
  /** Internet sekin (qayta-qayta qotyapti) — keyingi pastroq tayyor sifatga o'tadi. */
  function maybeDowngrade(e, { count, kbps, needKbps }) {
    if (userChose || cur !== e || Date.now() - lastDown < 30000) return;
    const slow = kbps > 0 && needKbps > 0 && kbps < needKbps * 1.15;
    if (!(count >= 3 || (count >= 2 && slow))) return;
    const have = fmp4Qualities(e);
    const curQ = pickQuality(e);
    const lower = have.filter((x) => QUALITIES.indexOf(x) > QUALITIES.indexOf(curQ))[0];
    if (!lower) return;
    lastDown = Date.now();
    selQ = lower;
    toast(`Internet sekin — ${lower} ga o'tildi`);
    playEpisode(e, { resumeMs: (pendingT ?? video.currentTime) * 1000, playing: intended, recovery: true, auto: true });
  }

  async function playEpisode(e, { resumeMs = null, playing = true, recovery = false, auto = false } = {}) {
    if (!auto) autoRetry = 0;
    const q = pickQuality(e);
    if (isLocked(e)) { showSubBox(true); return; }
    showSubBox(false);
    if (!q) { toast('Bu qism hali tayyor emas'); return; }
    const my = ++token;
    pendingT = null; seekTok++;
    destroyEngine();
    clearError();
    watchHistory.flush();
    cur = e; curName = '';
    intended = playing;
    busy = true; waiting = ''; paintBusy();
    $('.pl-empty').style.display = 'none';
    ranges = introRangesOf(e); introIdx = -1; introTries = {}; lastSkip = 0;
    $('.pl-intro').classList.remove('on');
    paintTitle(); paintNow(); paintNav(); paintEps(); paintPP();
    centerOnCur();
    setVideoBusy(true);
    holdShown();

    const urlOf = (qq) => e[`url_${qq}`] || e[`fmp4_url_${qq}`];
    watchHistory.startEpisode({
      animeId: A, seasonId: S, bolimId: toI(season.bolim_id), epizodId: epId(e), epizodNumber: epNum(e),
      quality: q, seasonName: `${season.nomi ?? ''}`, animeName: `${season.anime_name ?? ''}`,
      seasonPhoto: `${season.photo_url ?? ''}`, videoUrl: urlOf(q) || '', thumbUrl: urlOf(q) || '',
    });

    try {
      let start = resumeMs;
      if (start == null && !recovery) start = savedPosMs(e);
      if (!(await chooseSource(e, q))) {
        waiting = 'Video tayyorlanyabdi...'; paintBusy();
        const r = await (requestFmp4 as any)(e).catch(() => null);
        if (my !== token) return;
        if (!(r && (r.ready || []).includes(q))) {
          abort = new AbortController();
          await waitForFmp4(e, q, { signal: abort.signal });
          if (my !== token) return;
        }
        waiting = '';
      }
      curName = progKey(e);
      const secs = start && start > 0 ? start / 1000 : 0;
      eng = await startPlayback(video, e, q, {
        startAt: secs,
        onState: ({ state }) => { if (my !== token) return; busy = intended && (state === 'buffering' || state === 'loading'); paintBusy(); },
        shouldPlay: () => my === token && intended && !document.hidden,
        onStall: (info) => { if (my === token) maybeDowngrade(e, info); },
        onError: (er) => {
          if (my !== token) return;
          if (/^cancelled$/i.test(`${er?.message || er}`)) return; // sek tufayli bekor qilingan so'rov — xato emas
          // Media/append yoki tarmoq xatosi — pleyerni joriy joydan o'zi qayta ishga tushiradi (3 martagacha).
          if (autoRetry < 3 && /appendBuffer|append_error|MEDIA_ERR|HTMLMediaElement|chunk_timeout|chunk_short|warm_failed|http_5\d\d|NO_WINDOW|no-window|download_failed|timeout|network|connect|fetch|socket|Failed to fetch|Load failed/i.test(`${er?.message || er?.text || er}`)) {
            autoRetry += 1;
            playEpisode(e, { resumeMs: (pendingT ?? video.currentTime) * 1000, playing: intended, recovery: true, auto: true });
            return;
          }
          showError(er);
        },
      });
      if (my !== token) { eng?.destroy(); return; }
      await eng.ready;
      if (my !== token) return;
      // Sahifa pauzada ochiladi; yetarli bayt yuklangach (~3 s) o'zi boshlanadi.
      if (intended) {
        await waitEnoughBuffer(my);
        if (my !== token) return;
        busy = false; paintBusy();
        if (intended) {
          try { await video.play(); } catch (e) {
            // Avto-boshlash bloklandi (bot tugmasidan ochilganda foydalanuvchi bosishi yo'q): "pauza" belgisi va
            // aylanish chalkashtirmasin — pauzada ko'rsatiladi, ▶ bitta bosilsa boshlanadi.
            if (my === token && video.paused) { intended = false; paintPP(); paintEps(); keepShown(); }
          }
        }
      }
      busy = false; paintBusy();
      video.playbackRate = rate;
      scheduleHide();
    } catch (er) {
      if (my !== token || `${er?.message}` === 'aborted') return;
      showError(er);
    }
  }

  /** Joriy joydan oldinga kamida ~3 s (yoki fayl oxirigacha) bufer to'lguncha kutadi (20 s dan ko'p emas). */
  function waitEnoughBuffer(my) {
    return new Promise((resolve) => {
      const t0 = Date.now();
      const check = () => {
        if (my !== token || !intended) { done(); return; }
        const d = video.duration || 0;
        const ahead = bufferedEnd() - video.currentTime;
        // Sekin internetda 1.5 s bilan boshlansa darhol qotadi — kamida 3 s kutiladi.
        if (ahead >= Math.min(3, Math.max(0.5, d - video.currentTime - 0.3)) || Date.now() - t0 > 25000) done();
        else { busy = true; paintBusy(); }
      };
      const iv = setInterval(check, 150);
      function done() { clearInterval(iv); (resolve as any)(); }
      check();
    });
  }

  function stepEpisode(delta) {
    const list = ordered(); const i = curIndex();
    const t = i < 0 ? 0 : i - delta;
    if (t < 0 || t >= list.length) return;
    playEpisode(list[t], { resumeMs: savedPosMs(list[t]), playing: intended });
    keepShown();
  }

  function togglePlay() {
    if (!cur) return;
    if (errShown) return;
    // Qotgani uchun pauzada ushlab turilgan bo'lsa ham — bu "o'ynayapti" holati.
    if (pendingT != null) { intended = !intended; }
    else if ((!video.paused && !video.ended) || eng?.holding) { intended = false; eng?.cancelHold?.(); video.pause(); }
    else {
      intended = true;
      if (video.ended || (video.duration && video.duration - video.currentTime < 3)) video.currentTime = 0;
      video.play().catch(() => {});
    }
    paintPP(); paintEps(); keepShown();
  }

  // Sek: video eski joyda PAUZADA turadi (kadr qotgan), nishon atrofida bufer yig'ilgach
  // birdaniga o'sha joyga sakraydi va (o'ynayotgan bo'lsa) davom etadi.
  let pendingT = null; let seekTok = 0;
  function bufferedAtPlayer(t) {
    const r = video.buffered;
    for (let i = 0; i < r.length; i++) if (r.start(i) <= t + 0.05 && r.end(i) >= t) return r.end(i) - t;
    return 0;
  }
  function seekTo(sec) {
    const d = video.duration || 0;
    const t = Math.max(0, Math.min(sec, d > 1 ? d - 1 : sec));
    const tok = ++seekTok;
    if (!eng?.requestSeek || bufferedAtPlayer(t) >= 1.5) { pendingT = null; video.currentTime = t; return; }
    pendingT = t; paintProgress();
    eng.cancelHold?.();
    if (!video.paused) video.pause();
    busy = true; paintBusy();
    eng.requestSeek(t).then((ok) => {
      if (!ok || tok !== seekTok) return;
      pendingT = null; video.currentTime = t; paintProgress();
      busy = false; paintBusy();
      if (intended && !document.hidden) video.play().catch(() => {});
    });
  }

  // ── Video hodisalari ──────────────────────────────────────────
  function bufferedEnd() {
    const t = video.currentTime; const r = video.buffered;
    for (let i = 0; i < r.length; i++) if (r.start(i) <= t + 0.3 && r.end(i) >= t) return r.end(i);
    return r.length ? r.end(r.length - 1) : 0;
  }

  function paintProgress() {
    const d = video.duration || 0;
    const t = drag != null ? drag * d : (pendingT ?? video.currentTime);
    const p = d > 0 ? Math.min(1, Math.max(0, t / d)) : 0;
    const b = d > 0 ? Math.min(1, bufferedEnd() / d) : 0;
    const tr = $('.pl-track');
    tr.querySelector('.pd').style.width = `${p * 100}%`;
    tr.querySelector('.bf').style.width = `${b * 100}%`;
    tr.querySelector('.th').style.left = `${p * 100}%`;
    $('.pl-thin .pd').style.width = `${p * 100}%`;
    $('.pl-thin .bf').style.width = `${b * 100}%`;
    $('.pl-thin').classList.toggle('on', d > 0);
    $('.pl-time').textContent = `${fmtDur(t * 1000)}/${fmtDur(d * 1000)}`;
  }

  function updateIntro(posMs) {
    const idx = ranges.findIndex(([a, b]) => posMs >= a && posMs < b);
    if (idx < 0) {
      if (introIdx !== -1) { introIdx = -1; $('.pl-intro').classList.remove('on'); }
      return;
    }
    const entered = idx !== introIdx;
    introIdx = idx;
    if (playerSettings.autoSkipIntro && (introTries[idx] || 0) < 3) {
      if (entered || Date.now() - lastSkip >= 1200) {
        introTries[idx] = (introTries[idx] || 0) + 1;
        lastSkip = Date.now();
        seekTo((ranges[idx][1] + 400) / 1000);
      }
      $('.pl-intro').classList.remove('on');
      return;
    }
    $('.pl-intro').classList.add('on');
  }

  video.addEventListener('timeupdate', () => {
    paintProgress();
    if (!cur || !curName || !video.duration) return;
    const pos = video.currentTime * 1000; const dur = video.duration * 1000;
    updateIntro(pos);
    const now = Date.now();
    if (now - lastSave >= 1000) {
      lastSave = now;
      watchProgress.save(curName, pos, dur);
      watchHistory.note(pos, dur);
    }
    if (!video.paused && rate === 1 && !video.seeking) {
      if (lastTick) { const dt = now - lastTick; if (dt > 0 && dt < 1500) watchHistory.addWatched(dt); }
      lastTick = now;
    } else lastTick = 0;
  });
  video.addEventListener('progress', paintProgress);
  video.addEventListener('durationchange', paintProgress);
  video.addEventListener('waiting', () => { busy = true; paintBusy(); });
  video.addEventListener('playing', () => { busy = false; paintBusy(); });
  video.addEventListener('seeking', () => { lastTick = 0; });
  video.addEventListener('pause', () => { if (!video.ended && intended === false) paintPP(); });
  video.addEventListener('ended', () => {
    intended = false; paintPP(); paintEps();
    if (playerSettings.autoNextEpisode && curIndex() > 0) { intended = true; stepEpisode(1); }
  });

  // ── Progress chizig'ini surish ─────────────────────────────────
  const track = $('.pl-track');
  const isRot = () => box.classList.contains('rot');
  const ratioAt = (e) => {
    const r = track.getBoundingClientRect();
    const v = isRot() ? (e.clientY - r.top) / r.height : (e.clientX - r.left) / r.width;
    return Math.min(1, Math.max(0, v));
  };
  track.addEventListener('pointerdown', (e) => {
    if (!video.duration) return;
    track.setPointerCapture(e.pointerId);
    drag = ratioAt(e); clearTimeout(hideT); paintProgress();
  });
  track.addEventListener('pointermove', (e) => { if (drag != null) { drag = ratioAt(e); paintProgress(); } });
  const endDrag = () => {
    if (drag == null) return;
    const v = drag; drag = null;
    seekTo(v * (video.duration || 0));
    paintProgress(); scheduleHide();
  };
  track.addEventListener('pointerup', endDrag);
  track.addEventListener('pointercancel', endDrag);

  // ── Gesturalar: bitta bosish — boshqaruv, ikki bosish — ±5 s ────
  let lastTap = 0; let lastSide = ''; let singleT = 0;
  const TAP_GAP = 500; // ikki marta bosish oralig'i (va bitta bosishni kutish)
  let accL = 0; let accR = 0; const badgeT = {};
  let contUntil = 0; let contSide = ''; let pendSeek = null; let pendT = 0;
  const gest = $('.pl-gest');
  let gdown = null;
  gest.addEventListener('pointerdown', (e) => { gdown = { x: e.clientX, y: e.clientY, t: Date.now() }; });
  gest.addEventListener('pointercancel', () => { gdown = null; });
  gest.addEventListener('pointerup', (e) => {
    const g = gdown; gdown = null;
    if (!g || !cur) return;
    if (Math.abs(e.clientX - g.x) > 24 || Math.abs(e.clientY - g.y) > 24 || Date.now() - g.t > 600) return;
    if (locked) { showCtl = !showCtl; paintShow(); if (showCtl) { clearTimeout(hideT); hideT = setTimeout(() => { showCtl = false; paintShow(); }, 3000); } return; }
    const r = gest.getBoundingClientRect();
    const side = (isRot() ? e.clientY - r.top < r.height / 2 : e.clientX - r.left < r.width / 2) ? 'l' : 'r';
    const now = Date.now();
    // Ikki marta bosib sek boshlangach, tez-tez bosishlar sekni davom ettiradi (boshqaruv chiqmaydi).
    if (now < contUntil && side === contSide) { clearTimeout(singleT); lastTap = now; lastSide = side; doubleSeek(side); return; }
    if (lastSide === side && now - lastTap < TAP_GAP) {
      // Ikkinchi bosish: kutilayotgan "boshqaruvni almashtirish" bekor qilinadi — pleyer tugmalari
      // umuman chiqmaydi, faqat sek bo'ladi.
      clearTimeout(singleT); lastTap = now;
      doubleSeek(side);
    } else {
      lastTap = now; lastSide = side;
      clearTimeout(singleT);
      singleT = setTimeout(() => {
        lastTap = 0;
        if (errShown) return;
        showCtl = !showCtl; paintShow();
        if (showCtl) scheduleHide(); else clearTimeout(hideT);
      }, TAP_GAP);
    }
  });

  const SEEK_STEP = 10; // ikki marta bosish: ±10 s
  function doubleSeek(side) {
    const d = video.duration || 0;
    const base = video.currentTime;
    const from = pendSeek ?? base;
    contUntil = Date.now() + 700; contSide = side;
    if (side === 'l') accL = Math.min(accL + SEEK_STEP, Math.floor(base)); else accR = Math.min(accR + SEEK_STEP, Math.max(0, Math.floor(d - 1 - base)));
    const b = $(`.pl-badge.${side}`);
    const acc = side === 'l' ? accL : accR;
    const chev = [0, 1, 2].map((k) => `<i style="animation-delay:${(side === 'l' ? 2 - k : k) * 0.135}s">${icon(side === 'l' ? 'arrow_left' : 'arrow_right', { size: 13, color: '#fff' })}</i>`).join('');
    b.innerHTML = `<div class="ch">${chev}</div><span>${acc}s</span>`;
    b.classList.add('on');
    // Sek qisqa tinchlikdan keyin BITTA marta bajariladi (har bosishda dvigatel qayta ishga tushmasin).
    pendSeek = Math.max(0, Math.min(from + (side === 'l' ? -SEEK_STEP : SEEK_STEP), d > 1 ? d - 1 : from + SEEK_STEP));
    clearTimeout(pendT);
    pendT = setTimeout(() => { const t = pendSeek; pendSeek = null; if (t != null) seekTo(t); }, 250);
    try { window.Telegram?.WebApp?.HapticFeedback?.impactOccurred('light'); } catch (_) { /* */ }
    clearTimeout(badgeT[side]);
    badgeT[side] = setTimeout(() => { b.classList.remove('on'); if (side === 'l') accL = 0; else accR = 0; }, 700);
    if (showCtl) scheduleHide();
  }

  // ── Tugmalar ──────────────────────────────────────────────────
  // Tugma bosilib turganda boshqaruv avto-yashirilmasin (yashirilsa `pointer-events: none` bo'lib,
  // bosish yo'qolardi); qo'yib yuborilgach yashirish taymeri qayta ishga tushadi.
  const ctrlEl = $('.pl-ctrl');
  ctrlEl.addEventListener('pointerdown', () => { clearTimeout(hideT); }, true);
  const ctrlRelease = () => { if (showCtl && !locked) scheduleHide(); };
  ctrlEl.addEventListener('pointerup', ctrlRelease, true);
  ctrlEl.addEventListener('pointercancel', ctrlRelease, true);
  $('.pl-back').addEventListener('click', () => routerBack());
  $('.pl-center .pp').addEventListener('click', togglePlay);
  $('.pp2').addEventListener('click', togglePlay);
  $('.pl-epnav .prev').addEventListener('click', () => stepEpisode(-1));
  $('.pl-epnav .next').addEventListener('click', () => stepEpisode(1));
  $('.prev2').addEventListener('click', () => stepEpisode(-1));
  $('.next2').addEventListener('click', () => stepEpisode(1));
  $('.pl-err .rt').addEventListener('click', () => { if (cur) playEpisode(cur, { resumeMs: video.currentTime * 1000 || savedPosMs(cur) }); });
  tabEls.forEach((t) => t.addEventListener('click', () => setTab(+t.dataset.i)));
  $('.pl-intro').addEventListener('click', () => {
    if (introIdx < 0) return;
    introTries[introIdx] = 3;
    const to = ranges[introIdx][1];
    introIdx = -1; $('.pl-intro').classList.remove('on');
    seekTo((to + 400) / 1000);
  });
  $('.fsbtn').addEventListener('click', () => setFs(true));
  $('.fsexit').addEventListener('click', () => setFs(false));
  $('.fsback').addEventListener('click', () => setFs(false));
  $('.lock').addEventListener('click', () => {
    locked = !locked;
    if (locked) { closePanels(); showCtl = false; } else keepShown();
    paintPP(); paintShow();
  });
  $('.pl-unlock').addEventListener('click', () => { locked = false; keepShown(); paintPP(); });

  async function openQuality() {
    if (!cur) return;
    holdShown();
    const have = qualitiesOf(cur);
    const sel = pickQuality(cur);
    const q = await qualityDialog(have.map((x) => ({
      q: x, title: x, size: fileSizeLabel(cur[`size_${x}`]), sel: x === sel,
    })), fs ? box : undefined);
    scheduleHide();
    if (!q || q === sel) return;
    selQ = q; userChose = true;
    playEpisode(cur, { resumeMs: video.currentTime * 1000, playing: intended, recovery: true });
  }

  // ── Panellar (menyu, tezlik, qismlar, sozlamalar, uxlash) ─────
  const scrim = $('.pl-scrim');
  const pMenu = $('.pl-menu:not(.pl-set)'); const pSet = $('.pl-set');
  const pSpeed = $('.pl-speed'); const pEps = $('.pl-eplist');
  function closePanels() {
    [pMenu, pSet, pSpeed, pEps, scrim].forEach((n) => n.classList.remove('on'));
    if (!locked) scheduleHide();
  }
  scrim.addEventListener('click', closePanels);

  const toggleRow = (id, ic, label, on) => `<div class="pl-row" data-id="${id}">${icon(ic, { size: 20, color: 'rgba(255,255,255,0.7)' })}<span class="lb">${label}</span>${icon(on ? 'toggle_on' : 'toggle_off', { size: 30, color: on ? '#C2410C' : 'rgba(255,255,255,0.3)' })}</div>`;
  function settingsHtml() {
    const enh = playerSettings.enhance;
    return `<div class="pl-row${enh ? ' acc' : ''}" data-id="enh">${icon('auto_awesome', { size: 20, color: enh ? '#C2410C' : 'rgba(255,255,255,0.7)' })}<span class="lb">Tasvirni yaxshilash: ${ENH_LABEL[enh]}</span></div><div class="pl-hr"></div>
      ${toggleRow('skip', 'fast_forward', "Avto intro o'tkazish", playerSettings.autoSkipIntro)}<div class="pl-hr"></div>
      ${toggleRow('next', 'skip_next', "Avto qism o'tkazish", playerSettings.autoNextEpisode)}<div class="pl-hr"></div>
      <div class="pl-row${sleepMin > 0 ? ' acc' : ''}" data-id="sleep">${icon('schedule', { size: 20, color: sleepMin > 0 ? '#C2410C' : 'rgba(255,255,255,0.7)' })}<span class="lb">${sleepMin > 0 ? `Uxlash: ${sleepLabel()}` : 'Uxlash vaqti'}</span></div>`;
  }
  function bindSettings(p) {
    p.innerHTML = settingsHtml();
    p.querySelectorAll('.pl-row').forEach((r) => r.addEventListener('click', () => {
      const id = r.dataset.id;
      if (id === 'skip') {
        const on = !playerSettings.autoSkipIntro;
        playerSettings.setAutoSkipIntro(on);
        if (on) { introTries = {}; lastSkip = 0; if (introIdx >= 0) { introTries[introIdx] = 1; lastSkip = Date.now(); seekTo((ranges[introIdx][1] + 400) / 1000); $('.pl-intro').classList.remove('on'); } }
        bindSettings(p);
      } else if (id === 'enh') { playerSettings.setEnhance((playerSettings.enhance + 1) % 5); applyEnhance(); bindSettings(p); }
      else if (id === 'next') { playerSettings.setAutoNextEpisode(!playerSettings.autoNextEpisode); bindSettings(p); }
      else if (id === 'sleep') { closePanels(); openSleep(); }
    }));
  }
  // ── Sozlamalar va qismlar ro'yxati oynalari (Android `PlayerSheetHost`: tik — pastki oyna, to'liq ekranda — o'ngdagi panel) ──
  let sheetEl = null;
  function closeSheet() {
    if (!sheetEl) return;
    const n = sheetEl; sheetEl = null; n.classList.remove('in');
    setTimeout(() => n.remove(), 240);
    if (!locked) scheduleHide();
  }
  function openSheet(title, build) {
    closePanels(); closeSheet(); holdShown();
    const host = fs ? box : el;
    const n = document.createElement('div');
    n.className = `plsh${fs ? ' fs' : ''}`;
    n.innerHTML = `<div class="shp"><div class="sht"><span>${esc(title)}</span><b class="shx">\u2715</b></div><div class="shb"></div></div>`;
    n.addEventListener('click', (e) => { if (e.target === n) closeSheet(); });
    n.querySelector('.shx').addEventListener('click', closeSheet);
    host.appendChild(n);
    sheetEl = n;
    const body = n.querySelector('.shb');
    build(body);
    requestAnimationFrame(() => n.classList.add('in'));
  }
  const chip = (t, on, attrs = '') => `<button class="shc${on ? ' on' : ''}" ${attrs}>${esc(t)}</button>`;
  const toggle = (id, label, on) => `<div class="sht2" data-id="${id}"><span>${label}</span><label class="switch"><input type="checkbox"${on ? ' checked' : ''}><span class="tr"></span><span class="th"></span></label></div>`;
  const SPEED_OPTS = [0.5, 0.75, 1, 1.25, 1.5, 2];
  function openSettings() {
    openSheet('Sozlamalar', (body) => {
      const paint = () => {
        const have = cur ? qualitiesOf(cur) : [];
        const sel = cur ? pickQuality(cur) : '';
        body.innerHTML = `${have.length ? `<div class="shl">SIFAT</div><div class="shg">${have.map((x) => {
          const sz = toI(cur[`size_${x}`]);
          return chip(`${x}${sz > 0 ? ` \u00B7 ${formatBytes(sz)}` : ''}`, x === sel, `data-q="${x}"`);
        }).join('')}</div>
        <div class="shl">YUKLAB OLISH</div><div class="shdl"></div>` : ''}
        <div class="shl">TEZLIK</div><div class="shg">${SPEED_OPTS.map((v) => chip(v === 1 ? 'Oddiy' : `${v}x`, rate === v, `data-s="${v}"`)).join('')}</div>
        <div class="shl">AVTOMATIK</div>
        ${toggle('next', 'Keyingi qismni avto ochish', playerSettings.autoNextEpisode)}
        ${toggle('skip', "Introni avto o'tkazish", playerSettings.autoSkipIntro)}
        <div class="shl">UYQU TAYMERI${sleepMin > 0 ? ` \u00B7 ${Math.floor(sleepLeft / 60) + 1} daqiqa qoldi` : ''}</div>
        <div class="shg">${chip("O'chiq", sleepMin <= 0, 'data-m="0"')}${[15, 30, 45, 60, 90].map((m) => chip(`${m} daqiqa`, false, `data-m="${m}"`)).join('')}</div>
        <div class="shl">TASVIRNI YAXSHILASH</div>
        <div class="shg">${ENH_LABEL.map((l, i) => chip(l, playerSettings.enhance === i, `data-e="${i}"`)).join('')}</div>`;
        const dl = body.querySelector('.shdl');
        if (dl && cur) renderDlBox(dl, cur);
        body.querySelectorAll('[data-q]').forEach((b) => b.addEventListener('click', () => {
          const q = b.dataset.q; closeSheet();
          if (!cur || q === pickQuality(cur)) return;
          selQ = q; userChose = true;
          playEpisode(cur, { resumeMs: video.currentTime * 1000, playing: intended, recovery: true });
        }));
        body.querySelectorAll('[data-s]').forEach((b) => b.addEventListener('click', () => { rate = +b.dataset.s; video.playbackRate = rate; paint(); }));
        body.querySelectorAll('[data-m]').forEach((b) => b.addEventListener('click', () => { const m = +b.dataset.m; setSleep(m); if (m > 0) closeSheet(); else paint(); }));
        body.querySelectorAll('[data-e]').forEach((b) => b.addEventListener('click', () => { playerSettings.setEnhance(+b.dataset.e); applyEnhance(); paint(); }));
        body.querySelectorAll('.sht2').forEach((r) => r.addEventListener('click', (ev) => {
          ev.preventDefault();
          const id = r.dataset.id;
          if (id === 'next') playerSettings.setAutoNextEpisode(!playerSettings.autoNextEpisode);
          else {
            const on = !playerSettings.autoSkipIntro;
            playerSettings.setAutoSkipIntro(on);
            if (on) { introTries = {}; lastSkip = 0; if (introIdx >= 0) { introTries[introIdx] = 1; lastSkip = Date.now(); seekTo((ranges[introIdx][1] + 400) / 1000); $('.pl-intro').classList.remove('on'); } }
          }
          paint();
        }));
      };
      paint();
      body._repaint = paint;
    });
  }
  function openEpisodeSheet() {
    openSheet('Qismlar', (body) => {
      const list = ordered();
      body.innerHTML = `<div class="shep">${list.map((e) => {
        const c = cur && epKey(e) === epKey(cur);
        const en = `${e.epizod_name ?? ''}`;
        return `<div class="it${c ? ' cur' : ''}" data-k="${esc(epKey(e))}"><b>${epNum(e)}-qism</b>${en ? `<span>${esc(en)}</span>` : ''}</div>`;
      }).join('')}</div>`;
      body.querySelectorAll('.it').forEach((n) => n.addEventListener('click', () => {
        const e = list.find((x) => epKey(x) === n.dataset.k);
        closeSheet();
        if (e && !(cur && epKey(e) === epKey(cur))) playEpisode(e, { resumeMs: savedPosMs(e), playing: intended });
      }));
      const c = body.querySelector('.it.cur'); if (c) body.scrollTop = Math.max(0, c.offsetTop - 70);
    });
  }
  $('.gear').addEventListener('click', openSettings);
  $('.gearn').addEventListener('click', openSettings);
  $('.eplist').addEventListener('click', openEpisodeSheet);

  // Uxlash vaqti
  const sleepEl = $('.pl-sleep');
  function sleepLabel() { const m = Math.floor(sleepLeft / 60); return `${String(m).padStart(2, '0')}:${String(sleepLeft % 60).padStart(2, '0')}`; }
  function setSleep(min) {
    clearInterval(sleepT);
    sleepMin = min; sleepLeft = min * 60;
    if (min > 0) {
      sleepT = setInterval(() => {
        sleepLeft -= 1;
        if (sleepLeft <= 0) { clearInterval(sleepT); sleepMin = 0; sleepLeft = 0; intended = false; video.pause(); paintPP(); paintEps(); }
      }, 1000);
    }
    sleepEl.classList.remove('on');
  }
  function openSleep() {
    const opts2 = [[0, "O'chirish"], [15, '15 daqiqa'], [30, '30 daqiqa'], [60, '60 daqiqa'], [120, '120 daqiqa']];
    sleepEl.querySelector('.pn').innerHTML = `<div class="h">Uxlash vaqti</div>${sleepMin > 0 ? `<div class="left">${sleepLabel()}</div>` : ''}
      <div class="opts">${opts2.map(([m, l]: any) => `<div class="o${m > 0 && m === sleepMin ? ' sel' : ''}" data-m="${m}">${l}</div>`).join('')}<div class="o" data-m="x">Qo'lda kiritish</div></div>`;
    sleepEl.querySelectorAll('.o').forEach((o) => o.addEventListener('click', async () => {
      if (o.dataset.m === 'x') {
        sleepEl.classList.remove('on');
        const v = await promptDialog('Daqiqa kiriting', { type: 'number', placeholder: '0', ok: 'OK', maxLength: 4 });
        const n = toI(v);
        if (n > 0) setSleep(n);
      } else setSleep(+o.dataset.m);
    }));
    sleepEl.classList.add('on');
    sleepEl.onclick = (e) => { if (e.target === sleepEl) sleepEl.classList.remove('on'); };
  }

  // ── To'liq ekran ──────────────────────────────────────────────
  // To'liq ekran: avval haqiqiy (element) to'liq ekran + gorizontal qulf; bo'lmasa
  // Telegram to'liq ekrani va portretda videoni 90° AYLANTIRIB gorizontal qilamiz.
  function applyRot() {
    const portrait = window.innerHeight > window.innerWidth;
    const rot = fs && portrait;
    box.classList.toggle('rot', rot);
    if (rot) {
      box.style.width = `${window.innerHeight}px`;
      box.style.height = `${window.innerWidth}px`;
      box.style.transform = `translateX(${window.innerWidth}px) rotate(90deg)`;
    } else { box.style.width = ''; box.style.height = ''; box.style.transform = ''; }
  }
  window.addEventListener('resize', applyRot);
  const onFsChange = () => { if (fs && nativeFs && !document.fullscreenElement) setFs(false); };
  document.addEventListener('fullscreenchange', onFsChange);
  let nativeFs = false;

  async function setFs(on) {
    if (fs === on) return;
    fs = on;
    box.classList.toggle('fs', on);
    closePanels();
    const tg = window.Telegram?.WebApp;
    try {
      if (on) {
        nativeFs = false;
        // Avval pleyer ramkasi (video kabi — Android'da tizim tugmalari yashirinib, faqat surganda chiqadi), keyin butun sahifa.
        try { await box.requestFullscreen?.({ navigationUI: 'hide' }); nativeFs = !!document.fullscreenElement; } catch (_) { /* */ }
        if (!nativeFs) { try { await document.documentElement.requestFullscreen?.({ navigationUI: 'hide' }); nativeFs = !!document.fullscreenElement; } catch (_) { /* */ } }
        if (nativeFs) await screen.orientation?.lock?.('landscape').catch(() => {});
        else tg?.requestFullscreen?.();
        await new Promise((r) => setTimeout(r, 250));
      } else {
        const was = nativeFs; nativeFs = false;
        try { screen.orientation?.unlock?.(); } catch (_) { /* */ }
        if (was && document.fullscreenElement) await document.exitFullscreen().catch(() => {});
        else tg?.exitFullscreen?.();
      }
    } catch (_) { /* */ }
    applyRot();
    setTimeout(applyRot, 350);
    keepShown();
  }

  // ── Tablar bo'yicha surish ────────────────────────────────────
  let sx = 0; let sy = 0;
  const pages = $('.pl-pages');
  pages.addEventListener('touchstart', (e) => { sx = e.touches[0].clientX; sy = e.touches[0].clientY; }, { passive: true });
  pages.addEventListener('touchend', (e) => {
    const dx = e.changedTouches[0].clientX - sx; const dy = e.changedTouches[0].clientY - sy;
    if (Math.abs(dx) < 70 || Math.abs(dx) < Math.abs(dy) * 1.6) return;
    const n = tab + (dx < 0 ? 1 : -1);
    if (n >= 0 && n < 4) setTab(n);
  }, { passive: true });

  // ── Ilova fonga ketsa ─────────────────────────────────────────
  const onVis = () => {
    if (document.hidden) { if (!video.paused) video.pause(); watchHistory.flush(); watchProgress.flush(); }
    else if (intended && cur && !errShown) video.play().catch(() => {});
  };
  document.addEventListener('visibilitychange', onVis);
  // Izohdagi GIF ovozi yoqilsa pleyer pauza bo'ladi, o'chirilsa davom etadi.
  let pausedByPack = false;
  const onPackSound = (e) => {
    if (e.detail?.on) {
      if (cur && ((!video.paused && !video.ended) || eng?.holding)) { eng?.cancelHold?.(); pausedByPack = true; intended = false; video.pause(); paintPP(); paintEps(); }
    } else if (pausedByPack) {
      pausedByPack = false; intended = true; video.play().catch(() => {}); paintPP(); paintEps();
    }
  };
  window.addEventListener('aru-packsound', onPackSound);
  // Pleyer ijro etilsa izohdagi GIF ovozi o'chadi.
  video.addEventListener('play', () => { pausedByPack = false; window.dispatchEvent(new Event('aru-playerplay')); });

  // ── Boshlash ──────────────────────────────────────────────────
  paintTitle(); paintNav(); paintInfo(); paintEps(); paintSeasons();
  setTab(0); paintPP(); paintShow(); paintBusy();
  loadEpisodes();
  loadSeasons();
  loadSeasonInfo(A, S).then((i) => { if (i && !disposed) { info = i; paintInfo(); paintTitle(); } });
  watchHistory.loadFromDisk?.();
  watchHistory.load?.().catch?.(() => {});

  // ── To'xtagan kadr ── chiqishda ekrandagi kadr (nol qo'shimcha trafik) JPEG
  // qilib vd tizimiga yuklanadi: tarix ro'yxatida (boshqa qurilmalarda ham)
  // bo'lim posteri o'rniga shu kadr ko'rinadi. `dispose()` bu funksiyani
  // sinxron chaqiradi — `drawImage` engine yo'qotilishidan OLDIN ishlaydi.
  let thumbKey = '';
  function saveThumbNow() {
    try {
      if (!cur || !video.videoWidth || video.readyState < 2) return;
      const ms = Math.round(video.currentTime * 1000);
      if (ms < 15000) return; // kirish joyidagi kadr foydasiz
      const eid = toI(epId(cur));
      if (eid <= 0) return;
      const key = `${A}_${S}_${eid}`;
      if (thumbKey === key) return;
      thumbKey = key;
      const cv = document.createElement('canvas');
      const k = Math.min(1, 480 / (video.videoWidth || 480));
      cv.width = Math.max(1, Math.round(video.videoWidth * k));
      cv.height = Math.max(1, Math.round(video.videoHeight * k));
      cv.getContext('2d')?.drawImage(video, 0, 0, cv.width, cv.height);
      const job = (async () => {
        const blob = await new Promise((r) => cv.toBlob(r, 'image/jpeg', 0.82));
        if (!blob || disposed) return;
        const uid = currentUser()?.id || 0;
        const name = `frame_${uid}_${eid}_${ms}.jpg`;
        const up = await vdUpload(blob, name).catch(() => null);
        if (!up || disposed) return;
        watchHistory.setThumb({ file: name, ms, src: curName });
      })();
      job.catch(() => {});
    } catch (_) { /* kadr — muhim emas */ }
  }

  return {
    onBack() {
      if (sleepEl.classList.contains('on')) { sleepEl.classList.remove('on'); return false; }
      if (scrim.classList.contains('on')) { closePanels(); return false; }
      if (fs) { setFs(false); return false; }
      if (el.classList.contains('cx')) { el.classList.remove('cx'); commentsCtl?.setExpanded(false); return false; }
      return true;
    },
    dispose() {
      saveThumbNow();
      disposed = true;
      offBill(); offSet();
      token += 1;
      clearTimeout(hideT); clearTimeout(noticeT); clearTimeout(singleT); clearInterval(sleepT);
      document.removeEventListener('visibilitychange', onVis);
      window.removeEventListener('aru-packsound', onPackSound);
      window.removeEventListener('aru-enhance-failed', onEnhFail);
      window.removeEventListener('aru-dl', onDl);
      clearInterval(dlPoll);
      thumbIO?.disconnect();
      enhancer.destroy();
      window.removeEventListener('resize', applyRot);
      document.removeEventListener('fullscreenchange', onFsChange);
      try { if (document.fullscreenElement) document.exitFullscreen(); } catch (_) { /* */ }
      try { if (curName && video.duration) watchProgress.save(curName, video.currentTime * 1000, video.duration * 1000); } catch (_) { /* */ }
      watchProgress.flush();
      watchHistory.flush();
      destroyEngine();
      commentsCtl?.dispose?.();
      releasePlayback();
      setVideoBusy(false);
      try { screen.orientation?.unlock?.(); if (fs) window.Telegram?.WebApp?.exitFullscreen?.(); } catch (_) { /* */ }
    },
  };
}
