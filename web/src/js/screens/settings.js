// Sozlamalar — `lib/screens/settings_screen.dart`.
//
// Tugma YOQILGAN = statistika YASHIRILGAN (yangi hisobda hammasi
// o'chiq, ya'ni ochiq). Holat `services/user-settings.js` orqali
// (ilovadagi `AuthService.updateSettings`) darhol hisobga yoziladi va
// `sync.js` (`putSettings`) bilan serverga ketadi — yangi yozuv yo'li yo'q.
//
// "Kanallarga avtomatik obuna" ruxsati ham shu paketda
// (`chan_consent`). Ilovadagi `ChannelGate` ning orqa fondagi
// qo'shilishi (Telegram hisobi bilan) bu yerda yo'q — faqat sozlama.

import { currentUser } from '../api.js';
import { esc } from '../format.js';
import { push } from '../router.js';
import { C, icon, appBar, bindAppBar, toast } from '../ui.js';
import { updateSettings, hiddenStats, chanConsent, acctFilter } from '../services/user-settings.js';
import { STAT_KINDS } from './stats.js';
import { isLite, setLiteManual } from '../lite.js';

const ROWS = [
  { kind: 'anime', ic: 'movie_filter', hint: "Nechta anime ko'rganingiz" },
  { kind: 'episodes', ic: 'play_circle', fill: false, hint: "Nechta qism ko'rganingiz va ularning ro'yxati" },
  { kind: 'seasons', ic: 'grid_view', hint: "Ko'rgan bo'limlaringiz ro'yxati" },
  { kind: 'favorites', ic: 'bookmark', hint: 'Sevimlilarga saqlaganlaringiz' },
  { kind: 'rated', ic: 'star', hint: "Baho bergan bo'limlaringiz va bergan bahoyingiz" },
  { kind: 'comments', ic: 'mode_comment', hint: 'Yozgan izohlaringiz, javoblari va layklari' },
  { kind: 'watch', ic: 'schedule', hint: 'Jami necha soat tomosha qilganingiz' },
];

function rowHtml(id, title, hint, value) {
  return `<div class="ss-row">
    <div class="ss-main"><div class="ss-t">${title}</div><div class="ss-h">${hint}</div></div>
    <label class="switch"><input type="checkbox" data-id="${id}"${value ? ' checked' : ''}${currentUser() ? '' : ' disabled'}><span class="tr"></span><span class="th"></span></label>
  </div>`;
}

export function openSettings() {
  push((el) => {
    const u = currentUser();
    const hidden = hiddenStats();
    el.innerHTML = `${appBar({ title: 'Sozlamalar' })}
      <div class="scroll"><div class="ss">
        <div class="ss-sec">KO'RSATISH</div>
        <div style="height:6px"></div>
        ${rowHtml('__acct', "Animelarni account holatiga qarab ko'rsatish",
    "Yoqilsa: obunangiz bo'lsa hamma qism ko'rinadi, obuna bo'lmasa pleyer sahifasida faqat bepul qismlar ko'rinadi (kartada jami qismlar soni ko'rinib turadi). O'chiq bo'lsa: hamma qism va tugmalar ko'rinadi, lekin obunasiz pullik qism ochilmaydi. Tanlovingiz hisobda saqlanadi.",
    acctFilter())}
        <div class="ss-sec" style="margin-top:18px">MAXFIYLIK</div>
        <div class="ss-note" style="margin-top:6px">Statistikangiz odatda OCHIQ turadi. Yashirmoqchi bo'lganingizning tugmasini yoqing — yoqilgani boshqalarga umuman ko'rinmaydi.</div>
        <div style="height:4px"></div>
        ${ROWS.map((r) => rowHtml(r.kind, esc(STAT_KINDS[r.kind].label), r.hint, hidden.includes(r.kind))).join('')}
        <div class="ss-note" style="margin-top:10px">Profil rasmi, ismingiz, username va ID raqamingiz har doim ko'rinadi. Balansingiz va sarflagan trafigingiz esa HECH QACHON boshqalarga ko'rinmaydi.</div>
        <div class="ss-sec" style="margin-top:18px">BEPUL KO'RISH</div>
        <div style="height:6px"></div>
        ${rowHtml('__chan', 'Kanallarga avtomatik obuna',
    "Bepul bo'limlar uchun ilova Telegram hisobingiz bilan majburiy kanallarga qo'shiladi (yopiq kanalga so'rov yuboradi). O'chirsangiz, bepul bo'lim ochilganda ruxsat yana so'raladi.",
    chanConsent())}
        <div class="ss-sec" style="margin-top:18px">ISHLASH TEZLIGI</div>
        <div style="height:6px"></div>
        <div class="ss-row">
          <div class="ss-main"><div class="ss-t">Yengil rejim</div><div class="ss-h">Kuchsiz telefonlar uchun: animatsiya va soyalar o'chadi, ilova tezroq va silliqroq ishlaydi. Odatda o'zi aniqlanadi.</div></div>
          <label class="switch"><input type="checkbox" data-id="__lite"${isLite() ? ' checked' : ''}><span class="tr"></span><span class="th"></span></label>
        </div>
      </div></div>`;
    bindAppBar(el);

    el.querySelectorAll('.switch input').forEach((inp) => {
      inp.addEventListener('change', () => {
        const id = inp.dataset.id;
        const on = inp.checked;
        // Yengil rejim — faqat shu qurilmada (hisobga bog'liq emas)
        if (id === '__lite') { setLiteManual(on); toast(on ? 'Yengil rejim yoqildi' : "Yengil rejim o'chirildi"); return; }
        if (!currentUser()) return;
        if (id === '__acct') {
          updateSettings({ acctFilter: on });
          toast(on ? "Animelar account holatiga qarab ko'rsatiladi" : "Hamma qism ko'rsatiladi, pullik qism obunasiz ochilmaydi");
          return;
        }
        if (id === '__chan') {
          updateSettings({ chanConsent: on });
        } else {
          let list = hiddenStats();
          if (!on) list = list.filter((k) => k !== id);
          else if (!list.includes(id)) list.push(id);
          updateSettings({ hiddenStats: list });
        }
        if (id === '__chan') toast(on ? 'Ruxsat berildi' : "Ruxsat o'chirildi");
        else {
          const label = STAT_KINDS[id].label;
          toast(on ? `${label} yashirildi` : `${label} endi boshqalarga ko'rinadi`);
        }
      });
    });
    return {};
  });
}
