// Telegram WebApp obyekti va foydalanuvchi yordamchilari.
export const tg = window.Telegram.WebApp;

export function tgUser() {
  return tg.initDataUnsafe && tg.initDataUnsafe.user ? tg.initDataUnsafe.user : null;
}
