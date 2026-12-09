// "Yengil rejim": kuchsiz telefonlarda animatsiya, soya va o'tish effektlari o'chiriladi (`css/lite.css`).
//
// Qaror tartibi: (1) foydalanuvchi Sozlamalarda qo'lda tanlagan bo'lsa (`aru_lite_m`) — o'sha; (2) oldingi o'lchovdan
// saqlangan natija (`aru_lite_a`); (3) qurilma tavsifi (xotira <= 3 GB yoki yadro <= 4). Ochilgandan keyin kadr tezligi
// o'lchanadi: sekin bo'lsa avtomatik yoqiladi (keyingi ochilishda darhol), tez bo'lsa o'chadi.

const M = 'aru_lite_m';
const A = 'aru_lite_a';
const get = (k) => { try { return localStorage.getItem(k); } catch (_) { return null; } };
const put = (k, v) => { try { localStorage.setItem(k, v); } catch (_) { /* */ } };

const root = document.documentElement;

export function isLite() { return root.classList.contains('lite'); }

function apply(on) { root.classList.toggle('lite', !!on); }

/** Qo'lda tanlash (Sozlamalar). */
export function setLiteManual(on) { put(M, on ? '1' : '0'); apply(on); }

/** Qo'lda tanlangan bo'lsa true/false, aks holda null (avtomatik). */
export function liteManual() { const m = get(M); return m === null ? null : m === '1'; }

function weakDevice() {
  const mem = navigator.deviceMemory;
  const cores = navigator.hardwareConcurrency;
  return (mem && mem <= 3) || (cores && cores <= 4) || false;
}

/** Kadrlar orasidagi o'rtacha (median) vaqt, ms. Yashirin yorliqda o'lchanmaydi. */
function probe(frames = 40): Promise<any> {
  return new Promise<any>((resolve) => {
    const dts = [];
    let last = 0;
    let n = 0;
    const tick = (t) => {
      if (document.hidden) { resolve(null); return; }
      if (last) dts.push(t - last);
      last = t;
      if (++n > frames) {
        dts.sort((a, b) => a - b);
        resolve(dts[Math.floor(dts.length / 2)]);
        return;
      }
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  });
}

export function initLite() {
  const m = get(M);
  if (m !== null) { apply(m === '1'); return; }
  const a = get(A);
  apply(a !== null ? a === '1' : weakDevice());
  // Ochilish og'irligi o'tgach (4 s) kadr tezligi o'lchanadi.
  setTimeout(async () => {
    if (get(M) !== null) return;
    const dt = await probe();
    if (dt === null) return;
    // 60 fps ~ 16.7 ms; 26 ms dan sekin (~38 fps dan past) — kuchsiz. Tez (< 19 ms) bo'lsa yengil rejim kerak emas.
    if (dt > 26) { put(A, '1'); apply(true); } else if (dt < 19) { put(A, '0'); apply(false); }
  }, 4000);
}
