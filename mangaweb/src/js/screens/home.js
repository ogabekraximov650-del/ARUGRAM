export function createHome(el, user) {
  el.innerHTML = `
    <div class="mw-home">
      <div class="mw-home-logo">ARU<span>Manga</span></div>
      <div class="mw-home-sub">Manga o'qish Mini App — ishlayapti ✅</div>
      ${user ? `<div class="mw-home-user">Salom, <b>${esc(user.first_name || user.username || 'doʻst')}</b>!</div>` : ''}
    </div>
  `;
  return {};
}

export function esc(s) {
  return String(s == null ? '' : s)
    .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;').replace(/'/g, '&#39;');
}
