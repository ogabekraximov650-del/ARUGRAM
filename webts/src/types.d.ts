// Global tiplar (Telegram Mini App API va qo'shimcha brauzer API'lari).

// DOM kengaytmalari: eski kod `querySelector` natijasini keng ishlatadi —
// a'zolar shu yerda yumshatiladi (migratsiya davomida `any`).
interface Element {
  style: any;
  dataset: any;
  closest(selectors?: string): any;
  click?(): void;
  disabled?: any;
  files?: any;
  muted?: any;
  value?: any;
  offsetHeight?: number;
  offsetTop?: number;
  offsetWidth?: number;
  [k: string]: any;
}

interface Node {
  style?: any;
  tagName?: string;
  querySelectorAll?(s: string): any;
}

interface Event {
  clientX?: number;
  clientY?: number;
  pointerId?: any;
  [k: string]: any;
}

interface EventTarget {
  closest?(selectors?: string): any;
  style?: any;
  dataset?: any;
}

interface Error {
  mime?: string;
}

declare namespace Intl {
  // ES2022 Intl.Segmenter (target ES2020'da yo'q)
  var Segmenter: any;
}

interface Navigator {
  deviceMemory?: number;
}

interface ScreenOrientation {
  lock?(o: any): Promise<void>;
}

interface TelegramWebAppUser {
  id: number;
  first_name?: string;
  last_name?: string;
  username?: string;
  language_code?: string;
  photo_url?: string;
  is_premium?: boolean;
}

interface TelegramWebApp {
  initData: string;
  initDataUnsafe?: { user?: TelegramWebAppUser; start_param?: string };
  version?: string;
  platform?: string;
  colorScheme?: string;
  isFullscreen?: boolean;
  safeAreaInset?: { top?: number; bottom?: number; left?: number; right?: number };
  contentSafeAreaInset?: { top?: number; bottom?: number; left?: number; right?: number };
  ready(): void;
  expand(): void;
  close(): void;
  setHeaderColor?(c: string): void;
  setBackgroundColor?(c: string): void;
  setBottomBarColor?(c: string): void;
  disableVerticalSwipes?(): void;
  enableClosingConfirmation?(): void;
  offEvent?(e: string, fn: (...a: any[]) => void): void;
  onEvent?(e: string, fn: (...a: any[]) => void): void;
  sendData?(data: string): void;
  openLink?(url: string, opts?: { try_instant_view?: boolean }): void;
  openTelegramLink?(url: string): void;
  showAlert?(msg: string, cb?: () => void): void;
  showConfirm?(msg: string, cb?: (ok: boolean) => void): void;
  showPopup?(p: any, cb?: (id: string) => void): void;
  HapticFeedback?: any;
  CloudStorage?: { set(k: string, v: string, cb?: (e: any, ok: boolean) => void): void; get(k: string, cb?: (e: any, v: string) => void): void };
  [k: string]: any;
}

interface Window {
  Telegram?: { WebApp?: TelegramWebApp };
  __aruCache?: any;
  ManagedMediaSource?: any;
  webkitAudioContext?: typeof AudioContext;
  [k: string]: any;
}
