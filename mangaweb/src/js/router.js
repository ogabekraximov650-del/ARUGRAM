// Eng oddiy router: `push(create, opts)` — yangi ekran ochadi, `back()` — orqaga.
// `create(el)` funksiyasi ekran elementini to'ldiradi va {onBack()} qaytarishi mumkin.
const transitions = {
  slide: ['mw-slide-in', ''],
  fade: ['mw-fade-in', ''],
};

function applyTransition(el, name) {
  const [cls] = transitions[name] || transitions.fade;
  if (cls) el.classList.add(cls);
  el.addEventListener('animationend', () => el.classList.remove(cls), { once: true });
}

export const router = (() => {
  const stack = [];
  let rootEl = null;

  function root() {
    rootEl = document.createElement('div');
    rootEl.className = 'mw-router';
    return rootEl;
  }

  function push(create, opts = {}) {
    const el = document.createElement('div');
    el.className = 'page';
    const screen = create(el) || {};
    const entry = { el, screen };
    stack.push(entry);
    rootEl.appendChild(el);
    applyTransition(el, opts.transition || 'slide');
    if (stack.length > 1) tg_back(true);
    return entry;
  }

  function back() {
    const entry = stack.pop();
    if (!entry) return false;
    entry.el.remove();
    if (typeof entry.screen.dispose === 'function') entry.screen.dispose();
    if (stack.length) {
      const top = stack[stack.length - 1];
      if (typeof top.screen.onShow === 'function') top.screen.onShow();
    }
    if (stack.length <= 1) tg_back(false);
    return true;
  }

  function tg_back(show) {
    const t = window.Telegram && window.Telegram.WebApp;
    if (!t || !t.BackButton) return;
    if (show) {
      t.BackButton.show();
    } else {
      t.BackButton.hide();
    }
  }

  window.addEventListener('DOMContentLoaded', () => {
    const t = window.Telegram && window.Telegram.WebApp;
    if (t) t.onEvent('backButtonClicked', () => {
      const top = stack[stack.length - 1];
      if (top && typeof top.screen.onBack === 'function' && top.screen.onBack() === true) return;
      back();
    });
  });

  return { root, push, back, depth: () => stack.length };
})();
