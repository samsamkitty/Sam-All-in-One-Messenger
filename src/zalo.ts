import { ZaloTools } from './zalo_tools';
import { ChatMedia, type Attachment } from "./telegram_media";
import "./zalo.css";

// Static paths only. Keep native button titles and accessible names.
type ChatTag = {id:string; name:string; start:number};
type Person = {id:string; name:string; username?:string; phone?:string};
const chatIcons = {
  "z-new": "M15 21v-2a5 5 0 0 0-5-5H7a5 5 0 0 0-5 5v2M13 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0M19 7v6m-3-3h6",
  "z-groups": "M15 21v-2a5 5 0 0 0-5-5H7a5 5 0 0 0-5 5v2M13 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0M16 3a4 4 0 0 1 0 8M18 14q4 1 4 6",
  "z-people": "M5 3h15v18H5zM3 8h3M3 16h3M15 9a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0M9 17q3.5-6 7 0",
  "z-file": "M21 11 12 20a6 6 0 0 1-8.5-8.5L13 2a4 4 0 0 1 5.7 5.7L9 17.4a2 2 0 0 1-2.8-2.8L16 5",
  "tg-search": "M18 10.5a7.5 7.5 0 1 1-15 0 7.5 7.5 0 0 1 15 0ZM16 16l5 5",
  "tg-info": "M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0ZM12 11v6M12 7v.5",
  "tg-send-album": "M3 4h18v16H3zM3 17l6-6 4 4 3-3 5 5M17 8a1 1 0 1 1-2 0 1 1 0 0 1 2 0Z",
  "tg-send-options": "M3 7h5m4 0h9M3 17h9m4 0h5M8 5h4v4H8zM12 15h4v4h-4z",
  "tg-choose": "M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0ZM8 10v.5M16 10v.5M8 15q4 4 8 0",
  "tg-inline": "M4 7h16v13H4zM12 3v4M9 12v1M15 12v1M9 17h6M2 12v3M22 12v3",
  "z-send": "M2 3l20 9-20 9 4-9zM6 12h16",
  "z-refresh": "M20 10a8 8 0 1 0 0 5M20 4v6h-6",
  "z-exit": "M12 2v10M7 5a9 9 0 1 0 10 0",
};

function renderChatIcons(root: HTMLElement) {
  for (const [name, path] of Object.entries(chatIcons)) {
    const button = root.querySelector<HTMLButtonElement>("button." + name);
    if (!button || button.classList.contains("wa-sync-chat")) continue;
    if (!button.title) button.title = button.textContent?.trim() ?? "";
    if (!button.hasAttribute("aria-label")) button.setAttribute("aria-label", button.title);
    if (name !== "z-send" && !button.closest(".z-shortcuts")) button.classList.add("z-icon");
    const label = button.closest(".z-shortcuts") ? button.textContent : "";
    button.innerHTML = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5"
      stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${path}"/></svg>`;
    if (label) {
      const caption = document.createElement("span");
      caption.className = "z-shortcut-label";
      caption.textContent = label;
      button.append(caption);
    }
  }
}

type TelegramLinkCard = {
  id?: string; title?: string; joined?: boolean; direct?: boolean;
  approval?: boolean; pending?: boolean; paid?: boolean; count?: number;
};

function telegramChatTarget(url: URL): string | undefined {
  if (!["https:", "http:"].includes(url.protocol) || url.port || url.username || url.password ||
      !["t.me", "telegram.me", "www.t.me", "www.telegram.me"].includes(url.hostname)) return;
  const path = url.pathname.replace(/\/$/, "");
  // Preserve bot starts, share links, posts and other Telegram actions outside the join flow.
  if (url.search && !url.searchParams.has("single")) return;
  if (/^\/(?:\+|joinchat\/)[a-zA-Z0-9_-]{1,128}$/.test(path)) {
    if (/^\/\+\d+$/.test(path)) return;
    return "https://t.me" + path;
  }
  if (!/^\/[a-zA-Z][a-zA-Z0-9_]{0,63}$/.test(path) ||
      /^\/(?:share|joinchat|addstickers|proxy|socks|login|addemoji|boost|contact|settings|support|iv|s|c)$/i.test(path)) return;
  return "https://t.me" + path;
}

export type Thread = {
  id: string;
  name: string;
  avatar?: string;
  last: string;
  lastTs: number;
  bot?: boolean;
  username?: string;
  canFetch?: boolean;
  group: boolean;
  kind?: "direct" | "channel" | "group";
  unread: number;
  pinned: boolean;
  archived?: boolean;
  muted?: boolean;
  unreadMark?: boolean;
  status?: {onlineUntil?:number; lastSeen?:number; label?:string};
  forum?: boolean;
  contact?: boolean;
};
type TelegramFolder = {
  id:number; name:string; include?:string[]; exclude?:string[]; pinned?:string[];
  contacts?:boolean; nonContacts?:boolean; groups?:boolean; channels?:boolean; bots?:boolean;
  excludeMuted?:boolean; excludeRead?:boolean; excludeArchived?:boolean;
};
type BotButton = { kind: "text" | "callback" | "copy" | "url" | "miniApp" | "inline" | "unsupported"; text: string; data?: string; description?: string };
type FileInfo = {name:string;size?:number;index?:number};
type SignalItem = Omit<Attachment,"kind"> & {kind:Attachment["kind"]|"file";index:number;name?:string;preview?:number|null};
export type Message = {
  content?: unknown; quote?: unknown; reactions?:unknown; senderUid?:string; thread_id?:string;
  notice?: string;
  mentionsMe?: boolean;
  signalTags?: (ChatTag & {length:number; isMe:boolean})[];
  edited?: boolean;
  editable?: boolean;
  sharedLink?: string;
  album?: string;
  web?: {url:string; title?:string; site?:string; description?:string};
  replyMid?: string;
  reply?: {text:string|null; author?:string|null; ts:number};
  pinned?: boolean;
  links?: {start:number;length:number;url?:string}[];
  wa?: Omit<Attachment,"kind"> & {kind:Attachment["kind"]|"file";caption:string;name?:string};
  file?: {name:string;size?:number};
  signal?: {items:SignalItem[]; links:{url:string;title?:string;description?:string}[]};
  tg?: Attachment;
  tgPoll?: { question: string; allowMultiple: boolean; quiz: boolean; closed: boolean; totalVotes: number; options: { option: string; text: string; votes: number; mine: boolean; correct: boolean }[] };
  media?: {kind:"sticker"|"gif"|"video";src?:string;thumb?:string;sid?:number};
  msgId?: string;
  cliMsgId?: string;
  markup?: { type:"inline" | "keyboard" | "hide"; rows: BotButton[][]; once?:boolean };
  mid?: string;
  from: string;
  sender: string;
  ts: number;
  text: string;
  msg_type: string;
  delivered?: boolean;
  seen: boolean;
  poll?: { question: string; allowMultiple: boolean; closed: boolean; totalVotes: number; options: { index: number; text: string; votes: number; mine: boolean }[] };
};
type Packet = { event: string; data: any };
type SignalUpload = { bps?: number; connecting?: boolean; waiting?: number; name?: string; index?: number; total?: number; attempt?: number; bytes?: number; size?: number; uploaded?: boolean };
type Request = { upload?: (data: SignalUpload) => void; parts?: BlobPart[]; progress?: (percent:number)=>void; resolve: (v: any) => void; reject: (e: Error) => void };
const labels: Record<string, string> = {
  waiting: "Mở Zalo trên điện thoại và quét mã QR",
  scanned: "Xác nhận đăng nhập trên điện thoại",
  confirmed: "Đang xác nhận…",
  transferring: "Đang nhận lịch sử Signal. Giữ điện thoại kết nối và chờ hoàn tất…",
  expired: "Mã đã hết hạn",
  cancelled: "Đã hủy đăng nhập",
  error: "Không thể đăng nhập",
};
function node<K extends keyof HTMLElementTagNameMap>(tag: K, cls: string, text: string): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  el.className = cls;
  el.textContent = text;
  return el;
}
export class NativeChatView {
  root = document.createElement("section");
  private get = <T extends HTMLElement = HTMLElement>(sel: string) =>
    this.root.querySelector<T>(sel)!;
  private threads: Thread[] = [];
  private currentId = "";
  private get current() { return this.currentId; }
  private set current(id: string) {
    this.currentId = id;
    this.root.classList.toggle("has-thread", Boolean(id));
  }
  private messages: Message[] = [];
  private drafts = new Map<string, string>();
  private pending = new Map<number, Request>();
  private seq = 0;
  private alive = true;
  private ready = false;
  private samuncAll = false;
  private samuncPriority = "";
  private groupModes = new Map<string, {mode:string; style:string; status:string}>();
  private modeNames = new Map([["off","Tắt"],["mention","Khi được @tag"],["reply","Khi được trả lời"],["auto","Tự động"],["priority","Ưu tiên · Bật cùng SamUNC"]]);
  private timer = 0;
  private wakePoll?: () => void;
  private typingTimer = 0;
  private pauseTimer = 0;
  private lastTyping = 0;
  private dirty = false;
  private pendingZaloRefresh = false;
  private busy = false;
  private historyVersion = 0;
  private extra?:ZaloTools;
  private closeDirectory?: () => void;
  private concealed=new Set<string>();
  private recent = new Map<string, Message[]>();
  private telegramRows = new Map<string, {sig: string; row: HTMLElement; unread: number}>();
  private hoverPrefetchTimer = 0;
  private prefetching = new Set<string>();
  private telegramFrame = 0;
  private telegramSuspended = false;
  private replyTarget?: Message;
  private telegramTransfer = false;
  private telegramJumpVersion = 0;
  private telegramFolder?: TelegramFolder;
  private telegramNotifyAt = 0;
  private telegramSelection?: Set<string>;
  private lastSelectedId?: string;
  private ctxMenu?: HTMLElement;
  private signalExpire = 0;
  private signalViewOnce = false;
  private bubbleCache = new Map<string, HTMLElement>();
  private sending = new Map<HTMLElement, {chat: string; ts?: number}>();
  private unlistenDrop?: () => void;
  private unlistenWake?: () => void;
  private cacheHistory(id: string, rows: Message[]) {
    this.recent.delete(id);
    this.recent.set(id, rows.slice(-60));
    if (this.recent.size > 30) this.recent.delete(this.recent.keys().next().value!);
  }
  private schedulePrefetch(t: Thread) {
    if (!this.ready || !this.alive || t.id === this.current || !t.lastTs || this.recent.has(t.id) || this.prefetching.has(t.id)) return;
    clearTimeout(this.hoverPrefetchTimer);
    const id = t.id;
    const lastTs = t.lastTs;
    const revision = this.waRevision;
    const gen = this.generation;
    this.hoverPrefetchTimer = window.setTimeout(() => {
      if (!this.alive || !this.ready || this.generation !== gen || this.current === id || this.recent.has(id) || this.prefetching.has(id)) return;
      this.prefetching.add(id);
      const page = this.call<Message[]>("history", { id });
      if (this.platform === "telegram" && !this.telegramWarm) {
        this.telegramWarm = { id, timestamp: lastTs, page };
      }
      void page.then(rows => {
        if (revision === this.waRevision && this.generation === gen && this.current !== id && !this.recent.has(id) &&
            this.threads.some(row => row.id === id && row.lastTs === lastTs)) {
          this.cacheHistory(id, rows);
        }
      }).catch(() => {}).finally(() => {
        this.prefetching.delete(id);
        if (this.telegramWarm?.page === page) this.telegramWarm = undefined;
      });
    }, 45);
  }
  private telegramWarm?: {id:string; timestamp:number; page:Promise<Message[]>};

  private async warmTelegram(rows: Thread[], gen: number) {
    if (this.telegramWarm || (this.telegramSuspended && this.recent.size)) return;
    const eligible = rows.filter(row => row.lastTs > 0 && !row.archived && row.id !== this.current && !this.recent.has(row.id));
    eligible.sort((a,b) => Number(b.unread > 0) - Number(a.unread > 0) || b.lastTs - a.lastTs);
    const version = this.historyVersion;
    for (const chat of eligible.slice(0,this.current ? 2 : 4)) {
      if (!this.alive || !this.ready || gen !== this.generation || version !== this.historyVersion) return;
      const page = this.call<Message[]>("history",{id:chat.id});
      this.telegramWarm = {id:chat.id,timestamp:chat.lastTs,page};
      try {
        const messages = await page;
        if (gen === this.generation && version === this.historyVersion && chat.id !== this.current &&
            this.threads.some(row => row.id === chat.id && row.lastTs === chat.lastTs))
          this.cacheHistory(chat.id,messages);
      } catch { /* Opening the conversation retries the request. */ }
      finally {
        if (this.telegramWarm?.page === page) this.telegramWarm = undefined;
      }
    }
  }

  private async preloadHistory(rows: Thread[], gen: number) {
    if (this.platform === "telegram") return this.warmTelegram(rows,gen);
    const revision = this.waRevision;
    const queue = rows.filter(t => t.lastTs > 0).slice(0, this.platform === "zalo" ? 5 : 8);
    // History does not send a read receipt. Only an explicit open does.
    const worker = async () => {
      while (this.alive && this.ready && this.generation === gen && queue.length) {
        const chat = queue.shift()!;
        if (this.current === chat.id || this.recent.has(chat.id)) continue;
        try {
          const page = await this.call<Message[]>("history", {id:chat.id});
          if (revision === this.waRevision && this.generation === gen && this.current !== chat.id && !this.recent.has(chat.id)
            && this.threads.some(t => t.id === chat.id && t.lastTs === chat.lastTs))
            this.cacheHistory(chat.id, page);
        } catch { /* Opening the conversation will retry normally. */ }
      }
    };
    if (this.platform === "zalo") return worker();
    await Promise.all([worker(), worker()]);
  }
  private telegramPage(rows: Thread[]) {
    const merged = new Map(this.threads.map(t => [t.id,t]));
    const notify = !document.hasFocus() && Date.now() - this.telegramNotifyAt > 3000 &&
      localStorage.getItem("telegram-notifications:" + this.profile) === "on" &&
      rows.find(row => {
        const old = merged.get(row.id);
        return !!old && !row.muted && row.unread > old.unread && row.lastTs > old.lastTs;
      });
    if (notify) {
      this.telegramNotifyAt = Date.now();
      void this.bridge("tgNotify",{text:notify.name}).catch(() => {});
    }
    for (const t of rows) {
      const old = merged.get(t.id);
      if (!old || old.lastTs <= t.lastTs) {
        if (old && old.lastTs === t.lastTs && old.last === t.last && old.name === t.name &&
          old.unread === t.unread && old.bot === t.bot && old.pinned === t.pinned && old.kind === t.kind &&
          old.archived === t.archived && old.muted === t.muted && old.unreadMark === t.unreadMark &&
          old.forum === t.forum && old.contact === t.contact && JSON.stringify(old.status) === JSON.stringify(t.status)) continue;
        merged.set(t.id, t);
      }
    }
    this.threads = [...merged.values()];
    if (!this.get(".z-list").childElementCount && rows.length) this.renderTelegramList();
    else if (!this.telegramFrame) this.telegramFrame = requestAnimationFrame(() => this.renderTelegramList());
  }
  private renderTelegramList() {
    cancelAnimationFrame(this.telegramFrame);
    this.telegramFrame = 0;
    this.threads.sort((a,b) => Number(!!b.pinned)-Number(!!a.pinned) || b.lastTs-a.lastTs);
    this.list();
    this.notify();
  }
  private filter = "all";
  private generation = 0;
  private get input() { return this.get<HTMLTextAreaElement>("textarea"); }
  constructor(
    private profile: string,
    private name: string,
    private notify: () => void,
    private platform: string,
  ) {
    const wa = platform === "whatsapp";
    const brand = platform === "telegram" ? "Telegram" : wa ? "WhatsApp" : platform === "signal" ? "Signal" : "Zalo";
    this.root.className = "zalo" + (platform === "telegram" ? " telegram" : wa ? " whatsapp" : platform === "signal" ? " signal" : "");
    this.root.innerHTML = `
      <div class="z-login">
        <strong></strong><img alt="Mã QR đăng nhập ${brand}" hidden>
        <p aria-live="polite">Đang kết nối…</p><button hidden>Tạo mã QR</button>
        <form class="z-password" hidden>
          <input type="password" aria-label="Mật khẩu hai bước Telegram" required autocomplete="off">
          <button type="submit">Xác nhận</button>
        </form>
      </div>
      <div class="z-layout" hidden>
        <aside>
          <header>
            <div class="z-account">
              <img src="/sam-messenger.svg" width="34" height="34" alt="">
              <div class="z-account-label">
                <h1>Sam Messenger</h1>
                <span></span>
              </div>
            </div>
            <div class="z-acts">
              ${wa ? '<button class="z-refresh wa-sync-chat" type="button" aria-label="Đồng bộ chat">Đồng bộ chat</button>'
                : '<button class="z-refresh" title="Đồng bộ hội thoại" aria-label="Đồng bộ hội thoại">↻</button>'}
              <button class="z-exit" title="Đăng xuất ${brand}" aria-label="Đăng xuất">⏻</button>
            </div>
          </header>
          <label class="z-search"><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>
            <input type="search" placeholder="Tìm hội thoại" aria-label="Tìm cuộc trò chuyện" aria-keyshortcuts="Meta+k Control+k">
            <kbd aria-hidden="true">⌘K</kbd>
          </label>
          <nav class="z-shortcuts" aria-label="Liên hệ và nhóm">
            <button class="z-new" title="Nhắn tin mới">Tin mới</button>
            <button class="z-groups" title="Quản lý nhóm">Nhóm</button>
            <button class="z-people" title="Danh bạ">Danh bạ</button>
          </nav>
          <div class="z-chips">
            <button data-filter="all" class="on">Tất cả</button>
            <button data-filter="unread">Chưa đọc</button>
          </div>
          <div class="z-sync-info" role="status" hidden></div>
          <button class="wa-import" hidden title="Nhập bản xuất WhatsApp dạng .txt hoặc .zip để xem trên máy">Nhập lịch sử .txt / .zip</button>
          <div class="z-list"></div>
        </aside>
        <article>
          <header class="z-chead"><i class="z-av">·</i>
            <div class="z-who"><b>Chọn cuộc trò chuyện</b><span></span></div>
          </header>
          <div class="wa-history" hidden>
            <span role="status"></span>
            <button type="button">Lấy tin cũ từ điện thoại</button>
          </div>
          <div class="z-idle">
            <svg viewBox="0 0 180 132" fill="none" stroke="currentColor" aria-hidden="true">
              <path stroke-opacity=".32" stroke-dasharray="2 4" d="M12 24h156M12 108h156M38 6v120M142 6v120"/>
              <path d="M9 24h10m-5-5v10m147-5h10m-5-5v10M9 108h10m-5-5v10m147-5h10m-5-5v10"/>
              <g stroke-linejoin="round" stroke-width="2">
                <path fill="var(--z-panel)" d="M38 34l10-10h64v46l-9 9H66L48 94V79H38Z"/>
                <path d="M51 40h45M51 50h30M51 60h13"/>
                <path fill="var(--accent)" stroke="#75b6ff" d="M76 66l10-10h56v42h-11v13l-17-13H76Z"/>
              </g>
              <path stroke="#fff" stroke-width="5" stroke-dasharray="5 8" d="M94 77h31"/>
            </svg>
            <h2>Chọn cuộc trò chuyện</h2>
            <div>
              <button type="button" class="z-find-chat">Tìm hội thoại</button>
              <button type="button" class="z-start-chat">${platform === "zalo" ? "Thêm bạn" : "Tin nhắn mới"}</button>
            </div>
          </div>
          <div class="z-log"></div>
          <div class="z-dropzone" hidden>Thả tệp để gửi</div>
          <dialog class="z-logout modal glass-surface">
            <form method="dialog">
              <p>Đăng xuất khỏi ${brand} trên máy này?</p>
              <div class="modal-actions">
                <button class="btn-ghost" value="cancel" autofocus>Hủy</button>
                <button class="btn-primary" value="logout">Đăng xuất</button>
              </div>
            </form>
          </dialog>
          <dialog class="z-viewer"></dialog>
          <div class="tg-picker" hidden></div>
          <div class="z-commands" hidden></div>
          <div class="z-replies" hidden></div>
          <footer hidden>
            <div class="z-cbox">
              ${platform !== "zalo" ? `<div class="zt-bar chat-reply" hidden>
                <span role="status"></span>
                <button type="button" class="zt-button" aria-label="Hủy trả lời" title="Hủy trả lời">×</button>
              </div>` : ""}
              <div class="z-tools">
                <button class="sig-at" type="button" title="Nhắc thành viên" hidden>@</button>
                <button class="z-menu" hidden>Menu</button>
                <button class="z-keyboard" hidden>Bàn phím</button>
                <button class="tg-choose" hidden>Sticker</button>
                <button class="z-file" title="${platform === "telegram" ? "Gửi nhiều tệp (tối đa 2 GB/tệp)" : platform === "signal" ? "Gửi nhiều tệp (tối đa 100 MiB/tệp)" : platform === "zalo" ? "Gửi ảnh hoặc tệp" : "Gửi ảnh hoặc tệp (tối đa 25 MB)"}" aria-label="Gửi tệp">＋</button>
                ${platform === "telegram" ? '<button class="tg-search" type="button">Tìm tin</button><button class="tg-global-search" type="button">Tìm toàn cục</button><button class="tg-saved" type="button">Đã lưu</button><button class="tg-record" type="button">Ghi âm/video</button><button class="tg-poll" type="button">Bình chọn</button><button class="tg-gif" type="button">GIF</button><button class="tg-scheduled" type="button">Hẹn giờ</button><button class="tg-stories" type="button">Stories</button><button class="tg-inline" type="button">Inline bot</button><button class="tg-send-album" type="button">Gửi album</button><button class="tg-send-options" type="button">Tùy chọn gửi</button><button class="tg-sessions" type="button">Phiên & TTL</button><button class="tg-transfer-selection" type="button" hidden>Chuyển tiếp đã chọn</button><button class="tg-delete-selection" type="button" hidden>Xóa đã chọn</button><button class="tg-cancel-selection" type="button" hidden>Bỏ chọn</button><button class="tg-info" type="button">Thông tin</button><button class="tg-cancel" type="button" hidden>Hủy gửi</button><span class="tg-progress" role="status"></span>' : platform === "signal" ? '<button class="sig-sticker" type="button">Sticker</button><button class="sig-record" type="button">Ghi âm</button><button class="sig-poll" type="button">Bình chọn</button><button class="sig-options" type="button">Tùy chọn</button><button class="sig-stories" type="button">Stories</button><button class="tg-search" type="button">Tìm tin</button><button class="tg-transfer-selection" type="button" hidden>Chuyển tiếp đã chọn</button><button class="tg-delete-selection" type="button" hidden>Xóa đã chọn</button><button class="tg-cancel-selection" type="button" hidden>Bỏ chọn</button><button class="tg-info" type="button">Thông tin</button>' : wa ? '<button class="wa-record" type="button">Ghi âm</button><button class="wa-poll" type="button">Bình chọn</button><button class="wa-search" type="button">Tìm tin</button><button class="wa-options" type="button">Tùy chọn</button><button class="tg-info" type="button">Thông tin</button>' : ''}
              </div>
              <div class="z-row">
                <textarea rows="1" placeholder="Nhập tin nhắn" aria-label="Nội dung tin nhắn"></textarea>
                <button class="z-send" title="Gửi" aria-label="Gửi">Gửi</button>
              </div>
            </div>
            <div class="z-hint"><kbd>Enter</kbd> gửi · <kbd>⇧</kbd><kbd>Enter</kbd> xuống dòng</div>
          </footer>
        </article>
      </div>
      <div class="z-error" role="alert" hidden></div>`;
    renderChatIcons(this.root);
    const account = this.get(".z-account-label span");
    account.textContent = name.toLowerCase() === brand.toLowerCase() ? brand : `${brand} · ${name}`;
    account.title = account.textContent;
    this.get(".z-find-chat").onclick = () => {
      const search = this.get<HTMLInputElement>(".z-search input");
      search.focus();
      search.select();
    };
    this.get(".z-start-chat").onclick = () => this.get(".z-new").click();
    if (platform !== "zalo") {
      this.root.classList.add("chat-quotes");
      this.get(".chat-reply button").onclick = () => {
        this.setReply();
        this.input.focus();
      };
    }
    this.get(".z-login strong").textContent = name;
    document.getElementById("center-stage")!.append(this.root);
    if(platform==="zalo") this.extra=new ZaloTools({
      root:this.root,input:this.input,current:()=>this.current,threads:()=>this.threads,
      call:(op,data)=>this.call(op,data),refresh:remote=>this.refresh(remote),list:()=>this.list(),
      profile:(p,t)=>this.infoProfile(p,t),shared:(p,close)=>this.sharedItems(p,close),
      clearHistory:thread=>this.confirmClearHistory(thread),
      error:this.error,jump:(id,ts,mid)=>this.jumpTo(id,ts,mid),
      open:(id,name)=>{
        if(this.concealed.has(id))return this.error("Hội thoại đang ẩn");
        if(!this.threads.some(t=>t.id===id))this.threads.unshift({id,name:name||id,last:"",lastTs:0,unread:0,group:false,pinned:false});
        this.open(id)
      },hide:id=>this.hideChat(id)
    });
    const form = this.get<HTMLFormElement>(".z-password");
    form.onsubmit = async event => {
      event.preventDefault();
      const input = this.get<HTMLInputElement>(".z-password input");
      const button = this.get<HTMLButtonElement>(".z-password button");
      if (!input.value || button.disabled) return;
      button.disabled = true;
      const result = this.call("password", {text: input.value});
      input.value = "";
      try { await result; }
      catch (error) {
        if (!form.hidden) this.get(".z-login p").textContent = String(error);
      } finally { button.disabled = false; }
    };
    this.get(".z-new").onclick = () => this.extra ? this.extra.addFriend() : this.newPerson();
    this.get(".z-groups").onclick = () => this.groupDirectory();
    this.get(".z-people").onclick = () => {
      if (this.extra) void this.extra.contacts().catch(this.error);
      else if (this.get(".z-people").getAttribute("aria-expanded") === "true") this.closeDirectory?.();
      else this.directory();
    };
    this.get(".z-search input").oninput = () => this.list();
    if (platform === "telegram") {
      const join = node("button","","Tham gia");
      join.onclick = () => this.telegramJoin();
      const create = node("button","","Tạo nhóm/kênh");
      create.onclick = () => this.telegramCreate();
      join.className = create.className = "tg-list-action";
      const folders = node("button","tg-list-action","Thư mục");
      folders.onclick = () => void this.telegramFolders();
      const notifications = node("button","tg-list-action","");
      const key = "telegram-notifications:" + this.profile;
      const updateNotifications = () => {
        const enabled = localStorage.getItem(key) === "on";
        notifications.textContent = enabled ? "Thông báo Mac: Bật" : "Thông báo Mac: Tắt";
        notifications.setAttribute("aria-pressed",String(enabled));
      };
      updateNotifications();
      notifications.onclick = () => {
        localStorage.setItem(key,localStorage.getItem(key) === "on" ? "off" : "on");
        updateNotifications();
      };
      const actions = node("div", "tg-list-actions", "");
      actions.append(join, create, folders, notifications);
      const menu = node("details", "tg-sidebar-menu", "");
      const toggle = node("summary", "", "");
      toggle.innerHTML = `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true"><path d="M4 7h16M4 12h16M4 17h16"/></svg>`;
      toggle.title = "Menu Telegram";
      toggle.setAttribute("aria-label", toggle.title);
      actions.prepend(this.get(".z-groups"));
      actions.append(this.get(".z-refresh"), this.get(".z-exit"));
      menu.append(toggle, actions);
      this.get(".z-acts").replaceWith(this.get(".z-new"), menu);
      this.get(".z-shortcuts").append(folders);
      actions.addEventListener("click", () => { menu.open = false; });
      this.root.addEventListener("pointerdown", event => {
        if (!menu.contains(event.target as Node)) menu.open = false;
      });
      const search = this.get<HTMLInputElement>(".z-search input");
      search.placeholder = "Tên hoặc @username";
      search.onkeydown = event => {
        if (event.isComposing) return;
        if (event.key === "Enter") {
          event.preventDefault();
          this.root.querySelector<HTMLButtonElement>(".z-list > button")?.click();
        } else if (event.key === "Escape") {
          search.value = "";
          this.list();
          search.blur();
        }
      };
      const header = this.get(".z-chead");
      header.append(this.get(".tg-search"), this.get(".tg-info"));
      const row = this.get(".z-row");
      const transfer = node("div", "tg-file-status", "");
      transfer.append(this.get(".tg-progress"), this.get(".tg-cancel"));
      row.before(transfer);
      row.prepend(this.get(".z-file"));
      this.get(".z-send").before(this.get(".tg-choose"));
      this.root.addEventListener("keydown", event => {
        if (event.isComposing || this.root.querySelector("dialog[open]")) return;
        if (event.key === "Escape" && menu.open) {
          menu.open = false;
          toggle.focus();
        }
        if (!(event.metaKey || event.ctrlKey) || event.altKey || event.shiftKey) return;
        const key = event.key.toLowerCase();
        if (key === "k") {
          event.preventDefault();
          menu.open = false;
          search.focus();
          search.select();
        } else if (key === "f" && this.current) {
          event.preventDefault();
          void this.searchTelegram();
        }
      });
      for (const [kind, label] of [["direct", "Cá nhân"], ["group", "Nhóm"], ["channel", "Kênh"], ["archived", "Lưu trữ"]]) {
        const chip = node("button", "", label);
        chip.dataset.filter = kind;
        this.get(".z-chips").append(chip);
      }
    }
    if (platform === "signal") {
      const ai = node("button", "samunc-toggle", "SamUNC");
      ai.hidden = true;
      ai.onclick = () => this.samuncDialog();
      this.get(".z-chead").append(ai);
      const groupBar = node("div","samunc-group","");
      groupBar.hidden = true;
      groupBar.setAttribute("role","status");
      const stop = node("button","","Tắt");
      stop.onclick = async () => {
        const id = this.current;
        if (!this.groupModes.has(id)) return;
        stop.disabled = true;
        try { await this.setGroupBot(id,"off",this.groupModes.get(id)!.style); }
        catch (e) { this.error(e); }
        finally { stop.disabled = false; }
      };
      groupBar.append(node("span","",""),stop);
      this.get(".z-chead").after(groupBar);
      const banner = node("div", "samunc-status", "");
      banner.hidden = true;
      banner.setAttribute("role", "status");
      const off = node("button", "", "Bật");
      off.onclick = async () => {
        off.disabled = true;
        try { await this.call("samuncSet", {input:this.samuncAll ? false : "all"}); }
        catch (e) { this.error(e); }
        finally { off.disabled = false; }
      };
      banner.append(node("span", "", ""), off);
      this.get(".z-list").before(banner);
      const archive = node("button", "", "Lưu trữ");
      archive.dataset.filter = "archived";
      this.get(".z-chips").append(archive);
      this.get(".z-acts").prepend(this.get(".z-new"));
      this.get(".z-chead").append(this.get(".tg-search"), this.get(".tg-info"));
      this.get(".z-row").prepend(this.get(".z-file"));
      const search = this.get<HTMLInputElement>(".z-search input");
      search.onkeydown = event => {
        if (event.isComposing) return;
        if (event.key === "Escape") {
          search.value = "";
          this.list();
          search.blur();
        } else if (event.key === "Enter") {
          event.preventDefault();
          this.root.querySelector<HTMLButtonElement>(".z-list > button")?.click();
        }
      };
      this.root.addEventListener("keydown", event => {
        if (event.isComposing || event.altKey || !(event.metaKey || event.ctrlKey) ||
            !this.ready || this.root.querySelector("dialog[open]")) return;
        const key = event.key.toLowerCase();
        if (!event.shiftKey && key === "f") {
          search.focus();
          search.select();
        } else if (!event.shiftKey && key === "n") {
          this.newPerson();
        } else if (!event.shiftKey && /^[1-9]$/.test(key)) {
          const row = this.root.querySelectorAll<HTMLButtonElement>(".z-list > button")[Number(key)-1];
          if (!row) return;
          row.click();
          this.get(".z-list > .selected")?.scrollIntoView({block:"nearest"});
        } else if (this.current && event.shiftKey && key === "f") {
          void this.searchTelegram();
        } else if (this.current && event.shiftKey && key === "t") {
          this.input.focus();
        } else if (this.current && event.shiftKey && key === "l") {
          void this.telegramInfo();
        } else return;
        event.preventDefault();
      });
    }
    this.root.querySelectorAll<HTMLButtonElement>(".z-chips button[data-filter]").forEach((chip) => {
      chip.setAttribute("aria-pressed", String(chip.classList.contains("on")));
      chip.onclick = () => {
        this.telegramFolder = undefined;
        this.filter = chip.dataset.filter || "all";
        this.root
          .querySelectorAll(".z-chips button[data-filter]")
          .forEach((c) => {
            c.classList.toggle("on", c === chip);
            c.setAttribute("aria-pressed", String(c === chip));
          });
        this.list();
      };
    });
    if (wa) {
      const info = node("button", "tg-info", "Thông tin");
      info.onclick = () => void this.telegramInfo();
      this.get(".z-chead").append(info);
      this.get(".z-row").prepend(this.get(".z-file"));
      const button = this.get<HTMLButtonElement>(".wa-import");
      button.hidden = false;
      button.onclick = async () => {
        button.disabled = true;
        try {
          const id = await this.call<string>("waImport");
          await this.refresh(false);
          this.open(id);
        } catch (error) {
          if (!(error instanceof Error && error.message === "Đã hủy chọn tệp")) this.error(error);
        } finally { button.disabled = false; }
      };
    }
    this.get(".wa-history button").onclick = () => void this.fetchWaHistory();
    this.get(".z-refresh").onclick = () => {
      if (wa) {
        void this.syncWaGroups(true);
        void this.startWaSync();
      }
      this.pictures.clear();
      void this.refresh(true);
    };
    const logout = this.get<HTMLDialogElement>(".z-logout");
    this.get(".z-exit").onclick = () => {
      logout.returnValue = "";
      logout.showModal();
    };
    logout.onclose = () => {
      if (logout.returnValue === "logout" && this.ready)
        void this.call("logout").catch(this.error);
    };
    this.get(".z-send").onclick = () => void this.send(false);
    this.get(".z-menu").onclick = () => void this.botMenu();
    this.get(".z-keyboard").onclick = () => {
      this.get(".z-commands").hidden = true;
      this.keyboardClosed = !this.get(".z-replies").hidden;
      this.keyboardUsed = false;
      this.botKeyboard();
    };
    this.watchHistory();
    if (wa || platform === "telegram" || platform === "signal") {
      this.chatMedia = new ChatMedia((op, detail, progress)=>this.call(wa?"waMedia":op,{id:this.current,detail},progress),this.photos,this.get<HTMLDialogElement>(".z-viewer"),platform==="telegram");
    }
    if (platform === "telegram") {
      const toggle=this.get(".tg-choose");
      toggle.hidden=false;
      toggle.onclick=()=>void this.pickSticker();
    }
    this.get(".z-file").onclick = () => void this.send(true);
    this.bindFileDrop();
    window.__TAURI__.event?.listen<string>("sam-chat-wake", e => {
      if (this.alive && e.payload === this.profile) this.wakePoll?.();
    }).then(stop => {
      if (this.alive) this.unlistenWake = stop;
      else stop();
    }).catch(() => console.warn("Chat wake unavailable, using polling"));
    if (platform === "telegram" || platform === "signal") {
      if (platform === "telegram") {
        this.get(".tg-global-search").onclick = () => this.telegramGlobalSearch();
        this.get(".tg-saved").onclick = () => void this.telegramOpenSaved();
        this.get(".tg-record").onclick = () => this.telegramRecord();
        this.get(".tg-poll").onclick = () => this.telegramCreatePoll();
        this.get(".tg-gif").onclick = () => void this.telegramSavedGifs();
        this.get(".tg-scheduled").onclick = () => void this.telegramScheduled();
        this.get(".tg-stories").onclick = () => void this.telegramStories();
        this.get(".tg-inline").onclick = () => this.telegramInline();
        this.get(".tg-send-album").onclick = () => void this.send(true,{album:true});
        this.get(".tg-send-options").onclick = () => this.telegramSendOptions();
        this.get(".tg-sessions").onclick = () => void this.telegramSessionsAndTtl();
        this.get(".tg-cancel").onclick = () => {
          void this.bridge("tgCancel").catch(e => this.error(e));
        };
      }
      if (platform === "signal") {
        this.get(".sig-sticker").onclick = () => void this.signalPickSticker();
        this.get(".sig-record").onclick = () => this.signalRecordVoice();
        this.get(".sig-poll").onclick = () => this.signalCreatePoll();
        this.get(".sig-options").onclick = () => this.signalSendOptions();
        this.get(".sig-stories").onclick = () => void this.signalStories();
      }
      this.get(".tg-search").onclick = () => void this.searchTelegram();
      this.get(".tg-transfer-selection").onclick = () => {
        if (this.telegramSelection?.size) this.telegramForward(this.current,[...this.telegramSelection]);
      };
      this.get(".tg-delete-selection").onclick = () => void this.deleteSelectedMessages();
      this.get(".tg-cancel-selection").onclick = () => {
        this.clearTelegramSelection();
        this.renderMessages(false,false,this.messages.length);
      };
      this.get(".tg-info").onclick = () => void this.telegramInfo();
    }
    if (wa) {
      this.get(".wa-record").onclick = () => this.waRecordVoice();
      this.get(".wa-poll").onclick = () => this.waCreatePoll();
      this.get(".wa-search").onclick = () => void this.searchTelegram();
      this.get(".wa-options").onclick = () => this.waOptionsDialog();
      this.get(".tg-info").onclick = () => void this.telegramInfo();
    }
    // ⌘V with files or an image (Finder copy, ⌘⇧⌃4 screenshot) sends them like a drop.
    this.input.onpaste = event => {
      if (event.defaultPrevented) return;
      const data = event.clipboardData;
      if (!data?.types.includes("Files") || !this.current || !this.ready) return;
      const photo = Array.from(data.files).find(file => /^image\/(png|jpeg|webp)$/.test(file.type));
      event.preventDefault();
      if (platform === "telegram" && photo && data.files.length === 1) return this.confirmTelegramPhoto(photo);
      const text = data.getData("text/plain");
      void this.bridge<string[]>("clipboardFiles").then(paths => {
        if (paths.length) return this.sendPaths(paths);
        if (text) {
          this.input.setRangeText(text, this.input.selectionStart, this.input.selectionEnd, "end");
          this.input.dispatchEvent(new Event("input"));
        }
      }).catch(this.error);
    };
    if (wa || platform === "telegram" || platform === "signal") {
      this.input.oninput = () => {
        if (!this.input.value || !this.current || !this.ready) return this.pauseTyping();
        if (Date.now() - this.lastTyping > 3500) {
          this.lastTyping = Date.now();
          void this.call("typing", {id: this.current, input: true}).catch(() => {});
        }
        clearTimeout(this.pauseTimer);
        this.pauseTimer = window.setTimeout(() => this.pauseTyping(), 4000);
      };
      this.input.onblur = () => this.pauseTyping();
    }
    this.input.onkeydown = (e) => {
      if (this.mentionBox && this.mentionKey(e)) return;
      if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
        e.preventDefault();
        void this.send(false);
      }
    };
    this.get(".sig-at").onclick = () => {
      this.input.focus();
      const before = this.input.value.slice(0, this.input.selectionStart);
      this.input.setRangeText(/\S$/.test(before) ? " @" : "@", this.input.selectionStart, this.input.selectionEnd, "end");
      this.input.dispatchEvent(new Event("input"));
    };
    this.input.addEventListener("input", () => void this.suggestMentions());
    this.input.addEventListener("blur", () => {
      const box=this.mentionBox;
      window.setTimeout(() => { if (box===this.mentionBox) this.closeMentions(); }, 150);
    });
    this.get(".z-error").onclick = () => (this.get(".z-error").hidden = true);
    void this.start();
  }
  private pauseTyping() {
    clearTimeout(this.pauseTimer);
    if (this.lastTyping && this.ready && this.current)
      void this.call("typing", {id: this.current, input: false}).catch(() => {});
    this.lastTyping = 0;
  }
  private bridge<T>(op: string, data: object = {}) {
    return window.__TAURI__.core.invoke<T>("sam_chat", {
      profile: this.profile,
      op,
      data,
    });
  }
  private call<T = unknown>(op: string, data: object = {}, progress?: (percent:number)=>void, upload?: Request["upload"]) {
    const seq = ++this.seq;
    return new Promise<T>((resolve, reject) => {
      this.pending.set(seq, { resolve, reject, progress, upload });
      this.wakePoll?.();
      this.bridge<boolean>(op, { ...data, seq })
        .then((sent) => {
          if (!sent) {
            this.pending.delete(seq);
            reject(new Error("Đã hủy chọn tệp"));
          }
        })
        .catch((e) => {
          this.pending.delete(seq);
          reject(e);
        });
    });
  }
  private waRevision = 0;
  private waConnectDeadline = 0;

  private async start(link = false) {
    if (this.platform === "whatsapp") this.waConnectDeadline = Date.now() + 30_000;
    this.get(".z-login button").hidden = true;
    this.get(".z-login p").textContent = "Đang kết nối…";
    try {
      await this.bridge("restart");
      if (link) await this.bridge("signin");
      while (this.alive) {
        const batch = await this.bridge<Packet[]>("poll");
        if (!this.alive) return;
        for (const { event, data } of batch) {
          if ((event==="waPart" && this.platform==="whatsapp") || (event === "tgPart" && this.platform === "telegram") || (event === "signalPart" && this.platform === "signal")) {
            const req = this.pending.get(data.seq);
            if (req) {
              const raw=atob(data.data);
              const bytes=new Uint8Array(raw.length);
              for(let i=0;i<raw.length;i++) bytes[i]=raw.charCodeAt(i);
              (req.parts ??= []).push(bytes);
            }
          } else if (event === "tgDownload") {
            if (data.size > 0) this.pending.get(data.seq)?.progress?.(Math.floor(100 * data.bytes / data.size));
          } else if (event === "tgTransfer" && this.telegramTransfer && this.pending.has(data.seq)) {
            const percent = Math.floor(100 * data.bytes / data.size);
            this.get(".tg-progress").textContent = "Tệp " + data.index + "/" + data.total + " · " + percent + "%";
          } else if (event === "signalUpload" && this.pending.has(data.seq)) {
            const upload = this.pending.get(data.seq)?.upload;
            if (upload) upload(data);
            else if (data.name) this.syncInfo("Đang gửi " + data.name + (data.total > 1 ? " (" + data.index + "/" + data.total + ")" : "") + "…");
          } else if (event === "reply") {
            const req = this.pending.get(data.seq);
            this.pending.delete(data.seq);
            if (data.error) req?.reject(Object.assign(new Error(data.error), {unconfirmed: !!data.unconfirmed}));
            else if (req?.parts) req.resolve(new Blob(req.parts,{type:data.data.mime}));
            else req?.resolve(data.data);
          } else if (event === "ready") {
            this.waConnectDeadline = 0;
            this.ready = true;
            this.extra?.ready();
            this.get(".z-error").hidden = true;
            this.get(".z-password").hidden = true;
            this.get(".z-login").hidden = true;
            this.get(".z-login img").removeAttribute("src");
            this.get(".z-layout").hidden = false;
            void this.refresh(true);
            if (this.platform === "signal") this.updateSamunc();
            if (this.platform === "whatsapp") void this.syncWaGroups();
          } else if(event==="zSync"){this.extra?.progressEvent(data);
          } else if (event === "samuncPriority" && this.platform === "signal") {
            if (this.groupModes.get(this.samuncPriority)?.mode === "priority") this.groupModes.delete(this.samuncPriority);
            this.samuncPriority = data.id || "";
            if (data.id) this.groupModes.set(data.id,{mode:"priority",style:"",status:data.active ? "Đang theo dõi" : "Chờ bật SamUNC"});
            this.updateSamunc();
          } else if (event === "samuncGroup" && this.platform === "signal") {
            const settings = this.groupModes.get(data.id);
            if (settings) {
              settings.status = data.status;
              if (data.id === this.current) this.updateSamunc();
            }
          } else if (event === "samunc" && this.platform === "signal") {
            this.samuncAll = data.enabled === true;
            const name = data.id && this.threads.find(t => t.id === data.id)?.name;
            const tracked = this.groupModes.get(data.id);
            if (tracked?.mode === "priority") tracked.status = data.status;
            this.updateSamunc(name ? name + " · " + data.status : data.status);
          } else if (event === "signalHistory") {
            this.syncInfo(data);
          } else if (event === "waProgress") {
            if (data.inserted > 0) {
              this.waRevision++;
              this.recent.clear();
            }
            if ([2, 3, 9].includes(data.kind)) {
              const result = data.inserted ? "Đã lưu thêm " + data.inserted + " tin." : "Đã nhận lịch sử, không có tin mới trong đợt này.";
              this.endWaSync(result);
            } else if (this.waBusy && data.inserted > 0) {
              this.waAdded += data.inserted;
              this.syncInfo("Đã lưu thêm " + this.waAdded + " tin. Đang chờ lịch sử 7 ngày…");
            } else if (!this.waBusy) {
              this.syncInfo("Đã nhận " + data.chats + " hội thoại · " + data.inserted + " tin mới.");
            }
          } else if (event === "memoryOnly") {
            this.error(
              "Không mở được khóa cục bộ. Phiên Zalo chỉ được giữ trong bộ nhớ. Bạn sẽ cần quét QR lại sau khi thoát.",
            );
          } else if (event === "waHistoryResult" && this.platform === "whatsapp") {
            this.waResults.set(data.token, data.empty);
            if (this.waResults.size > 10) this.waResults.delete(this.waResults.keys().next().value!);
            this.finishWaHistory();
          } else if (event === "warning") {
            this.error(data);
          } else if (event === "relink") {
            this.reset();
            this.login(data || "Liên kết lại WhatsApp bằng mã QR", true);
            this.get(".z-login button").onclick = () => void this.start(true);
            return;
          } else if (event === "tgStatus" && this.current === data.id && !this.root.hidden) {
            const thread = this.threads.find(t => t.id === data.id);
            if (thread) thread.status = data.status ?? undefined;
            this.get(".z-who span").textContent = this.telegramStatus(thread);
          } else if (event === "typing" && this.current === data.id) {
            clearTimeout(this.typingTimer);
            const title = this.threads.find(t => t.id === data.id)?.name || data.id;
            const who = this.get(".z-who b");
            who.textContent = data.active ? title + " · đang nhập…" : title;
            this.typingTimer = window.setTimeout(() => {
              if (this.current === data.id) who.textContent = title;
            }, 6000);
          } else if (event === "waSyncStatus") {
            this.endWaSync(data);
          } else if (event === "waConnecting" && this.platform === "whatsapp") {
            this.waConnectDeadline = 0;
            if (this.ready) this.endWaSync(data);
            else this.get(".z-login p").textContent = data;
          } else if (event === "signedOut") {
            if (link) { link = false; continue; }
            this.waConnectDeadline = 0;
            this.reset();
            this.login(this.platform === "telegram" ? "Đăng nhập Telegram bằng mã QR" : this.platform === "signal" ? "Liên kết Signal bằng mã QR" : this.platform === "whatsapp" ? "Liên kết WhatsApp bằng mã QR" : "Đăng nhập Zalo bằng mã QR");
          } else if (event === "password" && this.platform === "telegram") {
            this.get(".z-login img").hidden = true;
            this.get(".z-login img").removeAttribute("src");
            this.get(".z-login p").textContent = "Nhập mật khẩu xác thực hai bước Telegram";
            this.get(".z-password").hidden = false;
            this.get(".z-password input").focus();
          } else if (event === "qr") {
            if (this.platform === "whatsapp") {
              this.waConnectDeadline = Date.now() + (data.state === "waiting" ? 180_000 : 45_000);
            }
            if (data.state === "transferring") this.get(".z-login img").hidden = true;
            if ((this.platform === "telegram" || this.platform === "signal") && data.uri) {
              const qr = await import("qrcode");
              data.image = await qr.toDataURL(data.uri, {width: 280});
            }
            if (data.image) {
              const img = this.get<HTMLImageElement>(".z-login img");
              img.src = "data:image/png;base64," + data.image.split(",").pop();
              img.hidden = false;
            }
            if (["cancelled", "expired", "error"].includes(data.state))
              this.login(labels[data.state]);
            else
              this.get(".z-login p").textContent =
                this.platform === "telegram" && data.state === "waiting" ? "Telegram → Cài đặt → Thiết bị → Liên kết thiết bị" : this.platform === "signal" && data.state === "waiting" ? "Quét bằng Signal → Thiết bị đã liên kết. Chọn Chuyển lịch sử tin nhắn trên điện thoại." : this.platform === "whatsapp" && data.state === "waiting" ? "Mở WhatsApp → Thiết bị liên kết → Liên kết thiết bị và quét mã QR" : labels[data.state] || "Đang tạo mã…";
          } else if (event === "telegramPage" && this.ready) {
            this.telegramPage(data);
          } else if (event === "telegramComplete" && this.ready) {
            const ids = new Set<string>(data);
            this.threads = this.threads.filter(t => ids.has(t.id));
            for (const id of this.recent.keys()) if (!ids.has(id)) this.recent.delete(id);
            this.telegramPage([]);
          } else if (event === "expiredMessages" && this.ready) {
            this.recent.clear();
            this.historyVersion++;
            this.get<HTMLDialogElement>(".z-viewer").close();
            this.chatMedia?.prune(true);
            this.messages = [];
            this.get(".z-log").replaceChildren();
            void this.refresh(false);
          } else if (event === "changed" && this.ready) {
            if (!this.timer)
              this.timer = window.setTimeout(() => {
                this.timer = 0;
                void this.refresh(false);
              }, this.platform === "signal" ? 50 : 180);
          } else if (event === "failed") throw new Error(data);
        }
        if (this.waConnectDeadline && Date.now() >= this.waConnectDeadline) {
          throw new Error("WhatsApp chưa kết nối được. Bấm Kết nối lại để thử lại.");
        }
        const wait = batch.length === 16 ? 10 : this.pending.size ? 35 : this.root.hidden && this.ready ? 900 : 220;
        await new Promise<void>(resolve => {
          const timer = window.setTimeout(resolve,wait);
          this.wakePoll = () => {clearTimeout(timer); resolve();};
        });
        this.wakePoll = undefined;
      }
    } catch (e) {
      if (this.platform === "whatsapp") {
        this.waConnectDeadline = 0;
        await this.bridge("stop").catch(() => {});
      }
      this.reset();
      this.login(String(e), true);
    }
  }
  private reset() {
    this.closeDirectory?.();
    this.extra?.reset();this.concealed.clear();
    this.chatMedia?.prune(true);
    this.closeContextMenu();
    if (this.platform !== "zalo") this.setReply();
    if (this.platform === "telegram" || this.platform === "signal") {
      this.telegramFolder = undefined;
      this.clearTelegramSelection();
      this.get(".tg-picker").hidden = true;
      this.get(".tg-picker").replaceChildren();
      this.root.querySelectorAll<HTMLDialogElement>(".tg-dialog[open]").forEach(dialog => dialog.close());
    }
    clearTimeout(this.typingTimer);
    this.ready = false;
    this.samuncAll = false;
    this.samuncPriority = "";
    this.groupModes.clear();
    if (this.platform === "signal") this.updateSamunc();
    this.clearWaHistory();
    this.waResults.clear();
    this.waRequested.clear();
    if (this.platform === "whatsapp") this.endWaSync("");
    this.syncInfo("");
    this.get<HTMLDialogElement>(".z-logout").close();
    this.get(".z-password").hidden = true;
    this.get<HTMLInputElement>(".z-password input").value = "";
    this.pauseTyping();
    this.generation++;
    this.get(".z-error").hidden = true;
    this.get(".z-login img").removeAttribute("src");
    this.current = "";
    this.messages = [];
    this.sending.clear();
    this.bubbleCache.clear();
    this.threads = [];
    this.pictureObserver.disconnect();
    this.visiblePictures.clear();
    this.loadingPictures.clear();
    this.pictures.clear();
    this.photos.disconnect();
    this.stickers.clear();
    this.previews.clear();
    this.recent.clear();
    clearTimeout(this.hoverPrefetchTimer);
    this.prefetching.clear();
    this.telegramWarm = undefined;
    this.telegramRows.clear();
    cancelAnimationFrame(this.telegramFrame);
    this.telegramFrame = 0;
    this.historyVersion++;
    this.get<HTMLDialogElement>(".z-viewer").close();
    this.get(".z-commands").hidden = this.get(".z-replies").hidden = true;
    this.drafts.clear();
    this.mentionDrafts.clear(); this.mentions = []; this.memberRequest = undefined; this.closeMentions();
    this.input.value = "";
    this.get(".z-log").replaceChildren();
    this.get(".z-list").replaceChildren();
    this.get<HTMLInputElement>(".z-search input").value = "";
    this.head("Chọn cuộc trò chuyện");
    this.get("footer").hidden = true;
    this.get(".z-layout").hidden = true;
    this.get(".z-login").hidden = false;
    this.pending.forEach((req) => req.reject(new Error("Phiên đã đóng")));
    this.pending.clear();
    this.notify();
  }
  private login(status: string, retry = false) {
    this.get(".z-login img").hidden = true;
    this.get(".z-login p").textContent = status;
    const btn = this.get(".z-login button");
    btn.hidden = false;
    btn.textContent = retry ? "Kết nối lại" : "Tạo mã QR";
    btn.onclick = () => {
      if (retry) return void this.start();
      btn.hidden = true;
      this.get(".z-login p").textContent = "Đang tạo mã…";
      if (this.platform === "whatsapp") this.waConnectDeadline = Date.now() + 30_000;
      void this.call("signin").catch(() => {
        this.waConnectDeadline = 0;
        this.login("Không tạo được mã QR. Kiểm tra kết nối rồi thử lại.");
      });
    };
  }
  private error = (e: unknown) => {
    const box = this.get(".z-error");
    box.hidden = false;
    box.textContent = String(e) + "  ×";
  };
  private syncInfo(text: string) {
    const info = this.get(".z-sync-info");
    info.hidden = !text;
    info.textContent = text;
  }
  private waBusy = false;
  private waAdded = 0;
  private waRun = 0;
  private waTick = 0;
  private endWaSync(message: string) {
    this.waRun++;
    this.waBusy = false;
    clearInterval(this.waTick);
    const button = this.get<HTMLButtonElement>(".wa-sync-chat");
    button.disabled = false;
    button.textContent = "Đồng bộ chat";
    this.syncInfo(message);
  }
  private countdownWaSync(ms: number, message: string, done: () => void) {
    clearInterval(this.waTick);
    const deadline = Date.now() + ms;
    const button = this.get<HTMLButtonElement>(".wa-sync-chat");
    this.syncInfo(message);
    const tick = () => {
      const seconds = Math.ceil((deadline - Date.now()) / 1000);
      if (seconds <= 0) {
        clearInterval(this.waTick);
        done();
      } else {
        button.textContent = "Đợi " + seconds + "s";
      }
    };
    this.waTick = window.setInterval(tick, 500);
    tick();
  }
  private async startWaSync() {
    if (!this.ready || this.waBusy) return;
    this.waBusy = true;
    this.waAdded = 0;
    const run = ++this.waRun;
    const button = this.get<HTMLButtonElement>(".wa-sync-chat");
    button.disabled = true;
    const id = this.current;
    if (id && !id.startsWith("export:") && this.threads.some(t => t.id === id && t.lastTs > 0)) {
      // Recheck gaps before the newest local message without moving the older-history cursor.
      void this.call("waHistory", {id, detail:{recent:true}}).catch(e => {
        if (this.waRun === run) this.error(e);
      });
    }
    const send = async () => {
      if (run !== this.waRun) return;
      this.countdownWaSync(45000, "Đang gửi yêu cầu đồng bộ…", () => this.endWaSync("Ứng dụng chưa phản hồi. Hãy thử lại."));
      try {
        const {retryMs} = await this.call<{retryMs:number}>("waRecover");
        if (run !== this.waRun) return;
        if (retryMs > 0) {
          this.countdownWaSync(retryMs, "Sẽ tự gửi lại khi hết thời gian chờ.", () => void send());
        } else {
          this.countdownWaSync(45000, "Đang chờ điện thoại gửi lịch sử 7 ngày…", () =>
            this.endWaSync(this.waAdded ? "Đã lưu thêm " + this.waAdded + " tin. Chưa nhận được lịch sử 7 ngày." : "Chưa nhận được lịch sử. Mở WhatsApp trên điện thoại rồi thử lại."));
        }
      } catch (e) {
        if (run === this.waRun) this.endWaSync(String(e));
      }
    };
    await send();
  }
  private waRequested = new Set<string>();
  private waGroupsBusy = false;
  private async syncWaGroups(quiet = false) {
    if (this.waGroupsBusy || !this.ready) return;
    this.waGroupsBusy = true;
    const generation = this.generation;
    if (!quiet && !this.waBusy) this.syncInfo("Đang lấy danh sách nhóm…");
    try {
      const count = await this.call<number>("waGroups");
      if (generation !== this.generation) return;
      if (this.get(".z-sync-info").textContent?.startsWith("Đang lấy"))
        this.syncInfo(count ? "Đã cập nhật " + count + " nhóm." : "");
      await this.refresh(false);
    } catch {
      if (generation === this.generation && !quiet && !this.waBusy) this.syncInfo("Chưa tải được danh sách nhóm. Bấm Đồng bộ chat để thử lại.");
    } finally { this.waGroupsBusy = false; }
  }
  private waToken = "";
  private waResults = new Map<string, boolean>();
  private waTimeout = 0;
  private waVersion = 0;
  private clearWaHistory() {
    this.waVersion++;
    clearTimeout(this.waTimeout);
    this.waToken = "";
    this.get(".wa-history").hidden = true;
    this.get(".wa-history span").textContent = "";
    this.get<HTMLButtonElement>(".wa-history button").disabled = false;
  }
  private finishWaHistory() {
    if (!this.waToken || !this.waResults.has(this.waToken)) return;
    const empty = this.waResults.get(this.waToken);
    this.waResults.delete(this.waToken);
    this.waToken = "";
    clearTimeout(this.waTimeout);
    this.get<HTMLButtonElement>(".wa-history button").disabled = false;
    const status = this.get(".wa-history span");
    if (empty) {
      status.textContent="Điện thoại không trả thêm tin.";
      return;
    }
    status.textContent="Đang nạp tin cũ…";
    const version=this.waVersion;
    void this.showWaHistory(version).catch(e=>{
      if(this.waVersion===version) status.textContent=String(e);
    });
  }
  private async showWaHistory(version:number) {
    const id=this.current;
    const first=this.messages[0];
    const page=await this.call<Message[]>("history",{id,before:first && {ts:first.ts,mid:first.mid}});
    if(version!==this.waVersion || id!==this.current) return;
    // A normal refresh may already have delivered the same history chunk.
    const seen=new Set(this.messages.map(m=>m.mid));
    const older=page.filter(m=>!seen.has(m.mid));
    if(older.length){
      this.messages=[...older,...this.messages];
      this.renderMessages(!first,!!first,older.length);
      // A short on-demand batch is not proof that the phone has no older messages.
      this.hasOlder=true;
    }
    this.get(".wa-history span").textContent=older.length
      ? "Đã nạp "+older.length+" tin. Cuộn lên để xem."
      : "Đã đồng bộ. Không có thêm tin cũ trong đợt này.";
  }
  private async fetchWaHistory() {
    const button = this.get<HTMLButtonElement>(".wa-history button");
    if (!this.current || button.disabled || this.platform !== "whatsapp") return;
    const version = this.waVersion;
    const status = this.get(".wa-history span");
    button.disabled = true;
    status.textContent = "Đang yêu cầu lịch sử…";
    try {
      const token = await this.call<string>("waHistory", {id:this.current});
      if (version !== this.waVersion) return;
      this.waToken = token;
      status.textContent = "Đang chờ WhatsApp trên điện thoại…";
      this.waTimeout = window.setTimeout(() => {
        status.textContent = "Chưa nhận thêm tin. Kiểm tra kết nối điện thoại rồi thử lại.";
        button.disabled = false;
        this.waToken = "";
      }, 45000);
      this.finishWaHistory();
    } catch (error) {
      if (version !== this.waVersion) return;
      status.textContent = error instanceof Error ? error.message : String(error);
      button.disabled = false;
    }
  }
  private async refresh(remote: boolean) {
    if (!this.ready) return;
    if (this.busy) {
      if (remote && this.platform === "zalo") this.pendingZaloRefresh = true;
      this.dirty = true;
      return;
    }
    this.busy = true;
    const gen = this.generation;
    try {
      for (const detail of remote && this.platform === "zalo" ? [false, true] : [false]) {
        const rows = await this.call<Thread[]>("list", { detail: this.platform === "telegram" ? remote : detail });
        if (gen !== this.generation) return;
        if (this.platform === "telegram") {
          this.telegramPage(rows);
          if (remote) void this.preloadHistory(rows, gen);
          continue;
        }
        if (detail || this.platform !== "zalo") {
          // Drop cached history only for conversations that actually changed.
          const before = new Map(this.threads.map(t => [t.id, t]));
          for (const row of rows) {
            const old = before.get(row.id);
            if (!old || old.lastTs !== row.lastTs || old.unread !== row.unread || old.last !== row.last) this.recent.delete(row.id);
          }
          this.threads = rows;
        }
        else {
          const all = new Map(this.threads.map((t) => [t.id, t]));
          for (const row of rows) {
            const old = all.get(row.id);
            if (!row.avatar) row.avatar = old?.avatar;
            if (!old || old.lastTs !== row.lastTs || old.unread !== row.unread || old.last !== row.last) this.recent.delete(row.id);
            all.set(row.id, row);
          }
          this.threads = [...all.values()];
        }
        if(this.extra)this.threads=this.threads.filter(t=>!this.concealed.has(t.id));
        this.threads.sort(
          (a, b) =>
            Number(!!b.pinned) - Number(!!a.pinned) || b.lastTs - a.lastTs,
        );
        this.list();
        if (this.platform === "signal" && this.samuncPriority) this.updateSamunc();
        this.notify();
        if (!detail && (remote || (this.platform !== "zalo" && !this.recent.size))) void this.preloadHistory(this.threads,gen);
      }
      if (this.current && !this.root.hidden && !this.extra?.browsing) {
        const unread = this.threads.find(t => t.id === this.current)?.unread;
        if (this.platform !== "zalo" && unread && document.hasFocus()) {
          await this.call("read", {id: this.current});
          if (this.platform !== "telegram") this.dirty = true;
        }
        await this.load(false);
      }
    } catch (e) {
      if (this.ready) this.error(e);
    } finally {
      this.busy = false;
      if (this.dirty) {
        this.dirty = false;
        const reload = this.pendingZaloRefresh;
        this.pendingZaloRefresh = false;
        void this.refresh(reload);
      }
    }
  }
  private tint(seed: string) {
    let h = 0;
    for (const ch of seed) h = (h * 31 + ch.charCodeAt(0)) % 997;
    return "g" + ((h % 6) + 1);
  }
  private clock(ts: number) {
    return new Date(ts).toLocaleTimeString("vi-VN", {
      hour: "2-digit",
      minute: "2-digit",
    });
  }
  private day(ts: number) {
    const d = new Date(ts);
    const now = new Date();
    const same = (a: Date, b: Date) => a.toDateString() === b.toDateString();
    if (same(d, now)) return "Hôm nay";
    const yesterday = new Date(now);
    yesterday.setDate(now.getDate() - 1);
    if (same(d, yesterday)) return "Hôm qua";
    return d.toLocaleDateString("vi-VN", {
      day: "2-digit",
      month: "2-digit",
      year: d.getFullYear() === now.getFullYear() ? undefined : "numeric",
    });
  }
  private pictures = new Map<string, { url: string | null; expires: number }>();
  private loadingPictures = new Set<string>();
  private visiblePictures = new Set<HTMLElement>();
  private pictureObserver = new IntersectionObserver(entries => {
    for (const entry of entries) {
      const el = entry.target as HTMLElement;
      if (entry.isIntersecting && this.root.contains(el)) this.visiblePictures.add(el);
      else this.visiblePictures.delete(el);
    }
    this.fetchPictures();
  });

  private showPicture(el: HTMLElement, url?: string | null) {
    if (!url || !((this.platform === "telegram" || this.platform === "signal") ? /^data:image\/(png|jpeg|webp);base64,/.test(url) : /^https:\/\//i.test(url)) || el.querySelector("img")) return;
    const img = new Image();
    img.alt = "";
    img.referrerPolicy = "no-referrer";
    img.loading = "lazy";
    img.onerror = () => img.remove();
    el.append(img);
    img.src = url;
  }

  private fetchPictures() {
    for (const el of this.visiblePictures) {
      const id = el.dataset.chat!;
      const cached = this.pictures.get(id);
      if (cached && cached.expires > Date.now()) {
        this.showPicture(el, cached.url);
        continue;
      }
      if (this.loadingPictures.has(id) || this.loadingPictures.size >= (this.platform === "telegram" ? 1 : 3)) continue;
      this.loadingPictures.add(id);
      const generation = this.generation;
      void this.call<string | null>("avatar", { id }).catch(() => null).then(url => {
        if (generation !== this.generation) return;
        this.loadingPictures.delete(id);
        if (this.platform === "telegram" && this.pictures.size >= 48)
          this.pictures.delete(this.pictures.keys().next().value!);
        this.pictures.set(id, { url, expires: Date.now() + (url ? 1800000 : 120000) });
        this.fetchPictures();
      });
    }
  }

  private avatar(t: Thread, header = false) {
    const name = t.name || t.id;
    const el = node("i", (header ? "z-av " : "z-ava ") + this.tint(name), name.slice(0, 1).toUpperCase());
    if (this.platform !== "zalo" && !t.id.startsWith("export:")) {
      el.dataset.chat = t.id;
      const cached = this.pictures.get(t.id);
      if (cached && cached.expires > Date.now()) this.showPicture(el, cached.url);
      else this.pictureObserver.observe(el);
    } else this.showPicture(el, t.avatar);
    return el;
  }

  private threadRowSig(t: Thread) {
    return `${t.name}|${t.last}|${t.lastTs}|${t.unread}|${t.muted ? 1 : 0}|${t.pinned ? 1 : 0}|${t.archived ? 1 : 0}|${t.unreadMark ? 1 : 0}|${t.avatar || ""}|${t.status?.onlineUntil || 0}`;
  }

  private selectSidebarRow(prevId: string, id: string, active?: Thread) {
    if (active) this.get(".z-av").replaceWith(this.avatar(active, true));
    if (this.platform === "telegram") {
      this.get(".z-menu").hidden = !active?.bot;
      if (active?.kind === "direct") this.get(".z-who span").textContent = this.telegramStatus(active);
    }
    if (this.filter === "unread") {
      this.list();
      return;
    }
    const prev = prevId ? this.telegramRows.get(prevId) : undefined;
    const next = this.telegramRows.get(id);
    if (!next || !next.row.isConnected) {
      this.list();
      return;
    }
    prev?.row.classList.remove("selected");
    next.row.classList.add("selected");
    if (next.unread > 0) {
      next.unread = 0;
      next.row.classList.remove("has-unread");
      next.row.querySelector(".z-edge em")?.remove();
      if (active) next.sig = this.threadRowSig(active);
    }
  }

  private head(title: string, status = "") {
    this.get(".z-who b").textContent = title;
    this.get(".z-who span").textContent = status;
    const av = this.get<HTMLElement>(".z-av");
    av.textContent = title.slice(0, 1).toUpperCase();
    av.className = "z-av " + this.tint(title);
  }
  private list() {
    this.extra?.updateCategory();
    const query = this.get<HTMLInputElement>(".z-search input")
      .value.trim()
      .toLocaleLowerCase();
    this.pictureObserver.disconnect();
    this.visiblePictures.clear();
    const active = this.threads.find(t => t.id === this.current);
    if (active) this.get(".z-av").replaceWith(this.avatar(active, true));
    if (this.platform === "telegram") {
      const folders = this.get(".z-shortcuts .tg-list-action");
      folders.textContent = this.telegramFolder?.name || "Thư mục";
      folders.setAttribute("aria-pressed", String(!!this.telegramFolder));
      this.get(".z-menu").hidden = !active?.bot;
      if (active?.kind === "direct") this.get(".z-who span").textContent = this.telegramStatus(active);
    }
    const list = this.get(".z-list");
    const fold = (value:string) => value.normalize("NFD").replace(/[\u0300-\u036f]/g,"").replaceAll("đ","d");
    const foldedQuery = this.extra ? fold(query) : query;
    const previous = this.telegramRows;
    this.telegramRows = new Map();
    const fragment = document.createDocumentFragment();
    for (const t of this.threads) {
      const name = t.name || t.id;
      if (this.extra&&!this.extra.matches(t)) continue;
      const matchesUsername = this.platform === "telegram" && t.username &&
        ("@" + t.username.toLowerCase()).includes(query);
      const lowerName = name.toLocaleLowerCase();
      if (query && !matchesUsername && !(this.extra ? fold(lowerName) : lowerName).includes(foldedQuery)) continue;
      if (this.telegramFolder && !this.inTelegramFolder(t,this.telegramFolder)) continue;
      if (!this.telegramFolder && (this.platform === "telegram" || this.platform === "signal") && !!t.archived !== (this.filter === "archived")) continue;
      if (this.filter === "unread" && t.unread <= 0 && !t.unreadMark) continue;
      if (!["all","unread","archived"].includes(this.filter) && this.filter !== t.kind) continue;
      const sig = this.extra ? "" : this.threadRowSig(t);
      const cached = previous.get(t.id);
      if (cached && !this.extra && cached.sig === sig && cached.unread === t.unread) {
        cached.row.classList.toggle("selected", t.id === this.current);
        cached.row.classList.toggle("has-unread", t.unread > 0);
        const ava = cached.row.querySelector<HTMLElement>(".z-ava");
        if (ava && !ava.querySelector("img") && this.platform !== "zalo" && !t.id.startsWith("export:")) {
          this.pictureObserver.observe(ava);
        }
        this.telegramRows.set(t.id, cached);
        fragment.append(cached.row);
        continue;
      }
      const row = node("button", (t.id === this.current ? "selected" : "") + (t.unread > 0 ? " has-unread" : ""), "");
      row.dataset.id = t.id;
      const summary = node("span", "z-mid", "");
      summary.append(
        node("b", "", name),
        node("small", "", t.last || (this.platform === "whatsapp" ? "Chưa nhận lịch sử" : t.group ? "Nhóm" : "Chưa có tin nhắn")),
      );
      const edge = node("span", "z-edge", "");
      edge.append(node("time", "", t.lastTs ? this.clock(t.lastTs) : ""));
      if (this.platform === "signal" && t.pinned) {
        const pin = node("span", "signal-pin", "Đã ghim");
        edge.append(pin);
      }
      if (t.unread > 0) edge.append(node("em", "", String(t.unread)));
      row.append(
        this.avatar(t),
        summary,
        edge,
      );
      if (t.muted) {
        row.classList.add("is-muted");
        const bell = node("span", "chat-muted", "");
        bell.title = "Đã tắt thông báo";
        bell.setAttribute("role", "img");
        bell.setAttribute("aria-label", bell.title);
        bell.innerHTML = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 3l18 18M10 4a6 6 0 0 1 8 6v3M6 7a7 7 0 0 0-1 4v3l-2 3h14M10 20q2 3 4 0"/></svg>';
        edge.prepend(bell);
      }
      if (this.extra) this.extra.row(t,row);
      else if (!t.id.startsWith("export:")) row.oncontextmenu = event => {
        event.preventDefault();
        event.stopPropagation();
        const menu = node("div", "tg-ctx-menu", "");
        menu.setAttribute("role", "menu");
        const toggle = node("button", "tg-ctx-item", t.muted ? "Bật lại thông báo" : "Tắt thông báo");
        toggle.onclick = () => {
          this.closeContextMenu();
          void this.toggleMute(t).catch(this.error);
        };
        if (this.platform === "signal") {
          const action = (label: string, op: string, detail: boolean) => {
            const item = node("button", "tg-ctx-item", label);
            item.onclick = async () => {
              this.closeContextMenu();
              try {
                await this.call(op, {id:t.id, detail});
                await this.refresh(true);
              } catch (error) { this.error(error); }
            };
            menu.append(item);
          };
          action(t.pinned ? "Bỏ ghim" : "Ghim hội thoại", "threadPin", !t.pinned);
          action(t.archived ? "Đưa ra khỏi lưu trữ" : "Lưu trữ", "threadArchive", !t.archived);
        }
        menu.append(toggle);
        if (this.platform !== "telegram" || (!t.group && t.kind !== "channel")) {
          const clear = node("button", "tg-ctx-item danger", "Xóa lịch sử trò chuyện");
          clear.onclick = () => {
            this.closeContextMenu();
            this.confirmClearHistory(t);
          };
          menu.append(clear);
        }
        this.showContextMenu(event, menu);
      };
      row.onclick = () => this.open(t.id);
      row.onpointerenter = () => this.schedulePrefetch(t);
      this.telegramRows.set(t.id, {sig, row, unread:t.unread});
      fragment.append(row);
    }
    list.replaceChildren(fragment);
    if (!list.childElementCount)
      list.append(
        node("p", "", query ? "Không có kết quả" : this.filter === "unread" ? "Không còn tin chưa đọc" : this.platform === "whatsapp" && this.filter === "all" ? "Chưa nhận hội thoại. Mở WhatsApp trên điện thoại hoặc nhập lịch sử từ tệp." : this.platform === "signal" && this.filter === "all" ? "Để nhận lịch sử, thêm profile Signal mới và chọn Chuyển lịch sử khi quét QR." : "Chưa có hội thoại"),
      );
  }
  private previews = new Map<string, Promise<string>>();
  private photos = new IntersectionObserver(entries => {
    for (const entry of entries) {
      if (!this.root.contains(entry.target)) continue;
      if (this.platform === "zalo" && entry.target.classList.contains("z-photo")) {
        entry.target.dispatchEvent(new Event(entry.isIntersecting ? "loadphoto" : "releasephoto"));
        continue;
      }
      if (this.platform === "telegram" && entry.target.matches(".tg-tile.photo,.tg-tile.sticker")) {
        entry.target.dispatchEvent(new Event(entry.isIntersecting ? "loadphoto" : "releasephoto"));
        continue;
      }
      if (!entry.isIntersecting) continue;
      this.photos.unobserve(entry.target);
      entry.target.dispatchEvent(new Event("loadphoto"));
    }
  }, {rootMargin: "160px"});

  private stickers = new Map<number, Promise<{src:string;frames:number}>>();
  private media(m:Message) {
    const info = m.media!;
    const box = node("div","z-media","");
    if (info.kind === "video" && info.src) {
      const video = document.createElement("video");
      video.controls = video.playsInline = true;
      video.preload = "none";
      if (info.thumb) video.poster = info.thumb;
      video.src = info.src;
      video.dataset.clip = m.msgId || info.src;
      video.onerror = () => {
        const retry = node("button","z-media-retry","Không phát được video · Thử lại");
        retry.onclick = () => {retry.remove();video.load();void video.play().catch(() => {});};
        box.querySelector(".z-media-retry")?.remove();
        box.append(retry);
      };
      box.append(video);
      return box;
    }
    const img = new Image();
    img.alt = info.kind === "video" ? "Video đã hết hạn" : "Sticker";
    img.referrerPolicy = "no-referrer";
    const urls = [info.src,info.thumb].filter((s):s is string => !!s);
    const fallback = () => {
      const url = urls.shift();
      if (url) img.src = url;
      else box.textContent = info.kind === "video" ? "Video không khả dụng" : "Sticker không khả dụng";
    };
    img.onerror = fallback;
    box.append(img);
    box.addEventListener("loadphoto",async () => {
      const sid = info.sid;
      if (!sid) { fallback(); return; }
      let task = this.stickers.get(sid);
      if (!task) {
        task = this.call("zaloSticker",{id:this.current, detail:{sid}});
        this.stickers.set(sid,task);
        if (this.stickers.size > (this.platform === "zalo" ? 6 : 32)) this.stickers.delete(this.stickers.keys().next().value!);
      }
      try {
        const sprite = await task;
        if (!this.root.contains(box)) return;
        img.src = sprite.src;
        if (sprite.frames > 1) {
          box.classList.add("sprite");
          img.style.width = (sprite.frames * 100) + "%";
          img.style.animation = "z-sticker " + Math.max(.5,sprite.frames/12) + "s steps(" + sprite.frames + ") infinite";
        }
      } catch {
        this.stickers.delete(sid);
        urls.unshift("https://zalo-api.zadn.vn/api/emoticon/sticker/webpc?eid="+sid+"&size=130");
        fallback();
      }
    }, {once:true});
    this.photos.observe(box);
    return box;
  }

  private photo(m: Message) {
    const id = this.current;
    const key = JSON.stringify([id, m.msgId, m.cliMsgId, m.ts]);
    const request = (large: boolean) => this.call<string>("zaloPhoto", {
      id, detail: {msgId: m.msgId, cliMsgId: m.cliMsgId, ts: m.ts, large},
    });
    const button = document.createElement("button");
    button.className = "z-photo";
    button.textContent = "Đang tải ảnh…";
    let generation = 0;
    let delay = 0;
    const load = async () => {
      const ticket = ++generation;
      const active = () => generation === ticket && this.root.contains(button) && !this.root.hidden;
      if (!active()) return;
      button.disabled = true;
      button.textContent = "Đang tải ảnh…";
      let preview = this.previews.get(key);
      if (!preview) {
        preview = request(false);
        this.previews.set(key, preview);
        // Share only requests in flight. The encrypted disk cache handles revisits.
        const forget = () => {
          if (this.previews.get(key) === preview) this.previews.delete(key);
        };
        void preview.then(forget, forget);
      }
      try {
        const url = await preview;
        if (!active()) return;
        const img = new Image();
        img.alt = "Ảnh Zalo";
        img.src = url;
        await img.decode();
        if (!active()) return;
        const log = this.get(".z-log");
        const atEnd = log.scrollHeight - log.scrollTop - log.clientHeight < 70;
        const above = button.getBoundingClientRect().bottom < log.getBoundingClientRect().top;
        const height = log.scrollHeight;
        button.style.height = "";
        button.replaceChildren(img);
        if (atEnd) log.scrollTop = log.scrollHeight;
        else if (above) log.scrollTop += log.scrollHeight - height;
        button.title = "Xem ảnh lớn";
        button.onclick = async () => {
          if(this.extra)return this.extra.album(this.messages,m,url);
          const viewer = this.get<HTMLDialogElement>(".z-viewer");
          const full = new Image();
          full.alt = img.alt;
          full.src = url;
          viewer.replaceChildren(full, node("button", "", "Đóng ×"));
          viewer.onclick = () => viewer.close();
          viewer.showModal();
          try {
            const large = await request(true);
            if (viewer.open && viewer.contains(full)) full.src = large;
          } catch { full.title = "Chỉ tải được ảnh xem trước"; }
        };
      } catch {
        if (!active()) return;
        button.textContent = "Không tải được ảnh · Thử lại";
        button.onclick = load;
      } finally { if (ticket === generation) button.disabled = false; }
    };
    button.addEventListener("loadphoto", () => {
      clearTimeout(delay);
      delay = window.setTimeout(load, 80);
    });
    button.addEventListener("releasephoto", () => {
      ++generation;
      clearTimeout(delay);
      const img = button.querySelector("img");
      if (img) {
        const height = button.offsetHeight;
        if (height) button.style.height = height + "px";
        img.removeAttribute("src");
      }
      button.onclick = null;
      button.disabled = true;
      button.textContent = "Đang tải ảnh…";
    });
    this.photos.observe(button);
    return button;
  }

  private keyboardId = "";
  private keyboardClosed = false;
  private keyboardUsed = false;
  private botActions = new Set<string>();

  private async botAction(b: BotButton, mid?: string) {
    const id = this.current;
    const key = JSON.stringify([id, mid, b]);
    if (this.botActions.has(key)) return;
    this.botActions.add(key);
    try {
      if (b.kind === "miniApp") {
        const url = new URL(b.data!);
        if (url.protocol !== "https:") throw Error("Mini App cần liên kết HTTPS.");
        if (confirm("Mở Mini App trong trình duyệt?\n" + url.host))
          await this.call("tgMiniApp",{id,text:b.data,detail:{mid}});
        return;
      }
      if (b.kind === "inline") {
        this.telegramInline(this.threads.find(thread => thread.id === id)?.username,b.data);
        return;
      }
      if (b.kind === "copy") {
        await navigator.clipboard.writeText(b.data!);
        return;
      }
      if (b.kind === "url") {
        const url = new URL(b.data!);
        if (!["https:", "http:"].includes(url.protocol)) throw new Error("Liên kết này cần ứng dụng Telegram.");
        if (confirm("Mở trong trình duyệt?\n" + url.href))
          await this.call("botLink", {id, text:url.href});
        return;
      }
      if (b.kind === "callback") {
        const answer = await this.call<{message?:string; url?:string; alert:boolean}>("botCallback", {id, detail:{mid, data:b.data}});
        if (this.current !== id) return;
        if (answer.message) {
          if (answer.alert) alert(answer.message);
          else {
            const note = node("div","z-bot-note",answer.message);
            this.get("article").append(note);
            setTimeout(() => note.remove(), 4500);
          }
        }
        if (answer.url) await this.botAction({kind:"url",text:"",data:answer.url});
      } else if (b.kind === "text") {
        await this.call("send", {id, text:b.text});
        if (id !== this.current) return;
        this.get(".z-commands").hidden = true;
        if (mid && mid === this.keyboardId && this.get(".z-replies").dataset.once === "true") {
          this.keyboardUsed = true;
          this.get(".z-replies").hidden = true;
        }
      } else throw new Error("Nút này cần ứng dụng Telegram.");
      void this.refresh(false);
    } catch (e) { if (this.current === id) this.error(e); }
    finally { this.botActions.delete(key); }
  }

  private botRows(rows: BotButton[][], mid?: string) {
    return rows.map(row => {
      const line = node("div", "z-button-row", "");
      for (const b of row) {
        const button = document.createElement("button");
        button.textContent = b.text + (b.kind === "url" ? " ↗" : b.kind === "copy" ? " ⧉" : "");
        if (b.description) button.append(node("span","",b.description));
        if (b.kind === "unsupported") {
          button.disabled = true;
          button.title = "Cần ứng dụng Telegram";
        }
        button.onclick = async () => {
          button.disabled = true;
          await this.botAction(b, mid);
          button.disabled = false;
        };
        line.append(button);
      }
      return line;
    });
  }

  private async botMenu() {
    const id = this.current;
    const panel = this.get(".z-commands");
    panel.hidden = !panel.hidden;
    if (panel.hidden) return this.botKeyboard();
    this.get(".z-replies").hidden = true;
    panel.textContent = "Đang tải lệnh…";
    let commands: BotButton[] = [];
    try { commands = await this.call<BotButton[]>("botMenu", {id}); }
    catch { if (id === this.current) this.error("Không tải được danh sách lệnh của bot."); }
    if (id !== this.current) return;
    if (!commands.some(c => c.text === "/start"))
      commands.unshift({kind:"text", text:"/start", description:"Bắt đầu"});
    panel.replaceChildren(...this.botRows(commands.map(c => [c])));
  }

  private botKeyboard() {
    const panel = this.get(".z-replies");
    const toggle = this.get(".z-keyboard");
    const m = [...this.messages].reverse().find(m => m.markup?.type === "keyboard" || m.markup?.type === "hide");
    if (!m || m.markup?.type !== "keyboard") {
      panel.hidden = toggle.hidden = true;
      return;
    }
    if (this.keyboardId !== m.mid) {
      this.keyboardId = m.mid!;
      this.keyboardClosed = this.keyboardUsed = false;
    }
    panel.dataset.once = String(!!m.markup.once);
    panel.replaceChildren(...this.botRows(m.markup.rows, m.mid));
    toggle.hidden = false;
    panel.hidden = !this.get(".z-commands").hidden || this.keyboardClosed || this.keyboardUsed;
  }

  private chatMedia?: ChatMedia;
  private async pickSticker() {
    const panel = this.get(".tg-picker"), id = this.current;
    panel.hidden = !panel.hidden;
    panel.replaceChildren();
    this.chatMedia?.prune();
    if (panel.hidden) return;
    const tabs = node("div","tg-picker-tabs","");
    const grid = node("div","tg-picker-grid","");
    const picker = node("select","","");
    picker.setAttribute("aria-label","Bộ sticker");
    picker.add(new Option("Sticker gần đây",""));
    const gif = node("button","","GIF đã lưu");
    const emoji = node("button","","Emoji");
    tabs.append(picker,gif,emoji);
    panel.append(tabs,grid);
    let version = 0;
    const load = async (kind?: string, pack?: string) => {
      const request = ++version;
      grid.textContent = "Đang tải…";
      this.chatMedia?.prune();
      try {
        const items = await this.call<Attachment[]>("tgStickers",{id,detail:{kind,pack}});
        if (!panel.contains(grid) || this.current !== id || request !== version) return;
        grid.textContent = items.length ? "" : kind === "gifs" ? "Chưa lưu GIF nào." : "Chưa có sticker.";
        for (const item of items) {
          grid.append(this.chatMedia!.tile(item,undefined,async () => {
            if (this.current !== id || panel.hidden) return;
            panel.hidden = true;
            panel.replaceChildren();
            this.chatMedia?.prune();
            try {
              await this.call("tgSendSticker",{id,detail:{key:item.key}});
              void this.refresh(false);
            } catch(e) { this.error(e); }
          }));
        }
      } catch { if (request === version) grid.textContent = "Không tải được. Thử lại."; }
    };
    picker.onchange = () => void load(undefined,picker.value || undefined);
    gif.onclick = () => void load("gifs");
    emoji.onclick = () => {
      version++;
      grid.replaceChildren();
      this.chatMedia?.prune();
      for (const glyph of ["😀","😂","🥰","😍","😭","😅","🤔","😮","😎","🙏","👍","👏","🎉","❤️","🔥","✨","✅","👋","💪","💯","🤣","🥳","👀","😊"]) {
        const button = node("button","",glyph);
        button.onclick = () => {
          this.input.setRangeText(glyph,this.input.selectionStart,this.input.selectionEnd,"end");
          this.input.dispatchEvent(new Event("input"));
          this.input.focus();
        };
        grid.append(button);
      }
    };
    void load();
    try {
      const packs = await this.call<{name:string;shortName:string}[]>("tgStickerPacks",{id});
      if (panel.contains(picker)) for (const pack of packs) picker.add(new Option(pack.name,pack.shortName));
    } catch { /* Recent and saved items remain available. */ }
  }

  private hasOlder = false;
  private paging?: symbol;
  private lastScrollTop=0;

  private watchHistory() {
    const log=this.get(".z-log");
    log.addEventListener("scroll",()=>{
      const up=log.scrollTop<this.lastScrollTop;
      this.lastScrollTop=log.scrollTop;
      if(up && log.scrollTop<150) void this.older();
    },{passive:true});
    // A short page may not have a scrollbar yet.
    log.addEventListener("wheel",e=>{
      if(e.deltaY<0 && log.scrollTop<=1) void this.older();
    },{passive:true});
  }
  private async older(){
    if(this.root.hidden || !this.ready || !this.current || this.paging || !this.messages.length) return;
    if(!this.hasOlder) return;
    const first=this.messages[0];
    const ticket=this.paging=Symbol();
    const log=this.get(".z-log");
    log.setAttribute("aria-busy","true");
    try{
      await this.load(false, first.mid?{ts:first.ts,mid:first.mid}:first.ts);
    }catch(e){
      if(this.paging===ticket) this.error(e);
    }finally{
      if(this.paging===ticket){
        this.paging=undefined;
        log.removeAttribute("aria-busy");
      }
    }
  }

  private confirmClearHistory(thread: Thread) {
    const {id} = thread;
    const {dialog,content} = this.telegramDialog("Xóa lịch sử trò chuyện?");
    const scope = this.platform === "telegram" ? "phía tài khoản Telegram của bạn"
      : this.platform === "zalo" ? "phía bạn trên Zalo" : "trong Localchat trên máy này";
    const warning = node("p", "", "Xóa toàn bộ tin nhắn với " + (thread.name || id) +
      " " + scope + "? Người khác vẫn giữ lịch sử của họ.");
    const error = node("p", "edit-error", "");
    const confirm = node("button", "clear-history", "Xóa lịch sử");
    const cancel = dialog.querySelector("button")!;
    cancel.textContent = "Hủy";
    content.append(warning, error, confirm);
    cancel.focus();
    confirm.onclick = async () => {
      confirm.disabled = cancel.disabled = true;
      dialog.oncancel = event => event.preventDefault();
      try {
        await this.call("clearHistory", {id});
      } catch (reason) {
        error.textContent = String(reason);
        confirm.disabled = cancel.disabled = false;
        dialog.oncancel = null;
        return;
      }
      dialog.close();
      this.recent.delete(id);
      this.telegramRows.delete(id);
      if (this.telegramWarm?.id === id) this.telegramWarm = undefined;
      this.threads = this.threads.map(t => t.id === id
        ? {...t, last:"", lastTs:0, unread:0, unreadMark:false} : t);
      if (this.current === id) {
        this.drafts.set(id, this.input.value);
        this.extra?.switchChat(false);
        this.photos.disconnect();
        this.get<HTMLDialogElement>(".z-viewer").close();
        this.closeTelegramThread();
      }
      this.list();
      this.notify();
      await this.refresh(true);
    };
  }

  private hideChat(id:string){
    if(!id){this.concealed.clear();return}
    this.concealed.add(id);this.threads=this.threads.filter(t=>t.id!==id);
    this.recent.delete(id);this.drafts.delete(id);this.mentionDrafts.delete(id);this.previews.clear();this.pictures.clear();
    if(this.current===id){
      this.historyVersion++;this.current="";this.messages=[];this.input.value="";
      this.photos.disconnect();this.get(".z-log").replaceChildren();this.get("footer").hidden=true;
      this.get<HTMLDialogElement>(".z-viewer").close();this.extra?.switchChat(false);
      this.get(".z-av").replaceWith(node("i","z-av","·"));this.head("Chọn cuộc trò chuyện");
    }
    this.list();this.notify();
  }
  private async jumpTo(id:string,ts:number,mid?:string){
    if(!id||this.concealed.has(id))return;
    if(!ts)ts=this.messages.find(m=>m.msgId===mid)?.ts||0;
    if(!ts)throw Error("Chưa tìm thấy thời gian tin gốc");
    const version=this.historyVersion;
    const v=await this.call<{rows:Message[],older:boolean}>("zTools",{id,detail:{action:"around",num:ts}});
    if(version!==this.historyVersion||this.concealed.has(id))return;
    if(!v.rows.length)throw Error("Không tìm thấy tin trên máy");
    this.open(id,v.rows);this.hasOlder=v.older;
    const log=this.get(".z-log");
    const hit=Array.from(log.querySelectorAll<HTMLElement>(".z-bubble")).find(b=>mid?b.dataset.mid===mid:b.dataset.ts===String(ts))||log.querySelector<HTMLElement>('[data-ts="'+ts+'"]');
    if(hit){hit.classList.add("zt-hit");hit.scrollIntoView({block:"center"})}
  }
  private open(id: string, snapshot?:Message[]) {
    if(this.concealed.has(id))return;
    if (!snapshot && this.current === id && this.messages.length) {
      this.closeDirectory?.();
      this.input.focus();
      return;
    }
    const prevId = this.current;
    this.closeDirectory?.();
    this.extra?.switchChat();
    this.memberRequest = undefined;
    this.closeMentions();
    this.historyVersion++;
    this.hasOlder=false;
    this.paging=undefined;
    this.get(".z-log").removeAttribute("aria-busy");
    this.get(".tg-picker").hidden=true;
    this.get(".tg-picker").replaceChildren();
    if (prevId) {
      const prevDraft = this.input.value;
      this.drafts.set(prevId, prevDraft);
      this.trackMentions(prevDraft);
      this.mentionDrafts.set(prevId, this.mentions);
      if (this.platform === "telegram" && this.ready) {
        void this.call("tgDraft", { id: prevId, text: prevDraft }).catch(() => {});
      }
    }
    this.closeContextMenu();
    if (this.platform !== "zalo" && prevId !== id) {
      this.setReply();
      this.pauseTyping();
    }
    if ((this.platform === "telegram" || this.platform === "signal") && prevId !== id) {
      this.telegramJumpVersion++;
      this.clearTelegramSelection();
    }
    this.current = id;
    if (this.platform === "signal") this.updateSamunc();
    const archived = this.platform === "whatsapp" && id.startsWith("export:");
    if (this.platform === "whatsapp") {
      this.clearWaHistory();
      this.get(".wa-history").hidden = archived;
    }
    this.input.value = this.drafts.get(id) || "";
    const t = this.threads.find((t) => t.id === id);
    this.get(".sig-at").hidden = !t?.group || archived;
    this.mentions = this.mentionDrafts.get(id) || [];
    this.mentionText = this.input.value;
    const hadUnread = !!t?.unread;
    if (t) t.unread = 0;
    this.photos.disconnect();
    this.get<HTMLDialogElement>(".z-viewer").close();
    this.get(".z-commands").hidden = this.get(".z-replies").hidden = true;
    this.get(".z-keyboard").hidden = true;
    this.get(".z-menu").hidden = !(this.platform === "telegram" && t?.bot);
    this.keyboardId = "";
    this.head(
      t?.name || id,
      archived ? "Bản nhập trên máy · Chỉ đọc" : t?.kind === "channel" ? "Kênh Telegram" : t?.group ? "Nhóm trò chuyện" : this.telegramStatus(t),
    );
    this.get("footer").hidden = archived;
    this.selectSidebarRow(prevId, id, t);
    if (hadUnread) queueMicrotask(() => this.notify());
    this.input.focus();
    if (prevId !== id) this.chatMedia?.prune(true);
    if(snapshot){
      this.extra?.snapshot();
      this.messages=snapshot;
      this.renderMessages(true,false,snapshot.length);
      return;
    }
    const recent = this.recent.get(id);
    if (recent) {
      this.messages = recent;
      this.renderMessages(true, false, recent.length);
    } else {
      this.messages = [];
      this.bubbleCache.clear();
      this.get(".z-log").replaceChildren();
    }
    void this.load(true).catch(this.error);
  }
  private async load(open: boolean, before?: number | {ts: number; mid: string}) {
    const id = this.current;
    const version = before ? this.historyVersion : ++this.historyVersion;
    const warm = this.telegramWarm;
    let rows: Message[] | undefined;
    if (open && warm?.id === id && this.threads.find(row => row.id === id)?.lastTs === warm.timestamp) {
      rows = await warm.page.catch(() => undefined);
      if (version !== this.historyVersion || id !== this.current || this.telegramSuspended) return;
      if (rows) void this.call("read",{id}).catch(this.error);
    }
    rows ??= await this.call<Message[]>(open ? "open" : "history", {id,before});
    if (id !== this.current || version !== this.historyVersion || this.telegramSuspended) return;
    if (this.platform === "whatsapp" && rows.length < 60 && !id.startsWith("export:") &&
      this.threads.find(t => t.id === id)?.canFetch && (before || !this.waRequested.has(id))) {
      this.waRequested.add(id);
      void this.fetchWaHistory();
    }
    const previous = this.messages;
    if (open || before || previous.length<60) this.hasOlder=rows.length===60;
    if (before) {
      const ids=new Set(this.messages.map(m=>m.mid || m.msgId || m.cliMsgId || String(m.ts)));
      const fresh=rows.filter(m=>!ids.has(m.mid || m.msgId || m.cliMsgId || String(m.ts)));
      if(!fresh.length){this.hasOlder=false;return;}
      this.messages=[...fresh,...this.messages];
    }
    else if (open || !rows.length) this.messages = rows;
    else
      this.messages = [
        ...this.messages.filter((m) => m.ts < rows[0].ts || (m.ts === rows[0].ts && m.mid && rows[0].mid && m.mid < rows[0].mid)),
        ...rows,
      ];
    if (this.platform === "telegram" && this.messages.length > 240) {
      this.messages = before ? this.messages.slice(0,240) : this.messages.slice(-240);
      this.cacheHistory(id, this.messages);
      this.renderMessages(!before, false, this.messages.length);
      return;
    }
    this.cacheHistory(id, this.messages);
    // Skip re-rendering or do append-only when newly loaded messages match what is already painted.
    if (!before && previous.length &&
      this.messages.length >= previous.length && (open || previous.length >= 60 || this.messages.length < 60) &&
      previous.every((m, i) => m === this.messages[i] || JSON.stringify(m) === JSON.stringify(this.messages[i]))) {
      if (previous.length !== this.messages.length) this.renderMessages(false, false, rows.length, previous.length);
      return;
    }
    this.renderMessages(open, !!before, before ? this.messages.length - previous.length : rows.length, 0, !before);
  }
  private fileButton(m:Message, file:FileInfo=m.file!,compact=false) {
    const id=this.current;
    const {name,size,index}=file;
    const card=node("div","z-document","");
    const label=node("div","","");
    label.append(node("strong","",name || "Tệp đính kèm"));
    if (size) label.append(node("small","",size<1048576 ? Math.ceil(size/1024)+" KB" : (size/1048576).toFixed(1)+" MB"));
    const save=document.createElement("button");
    save.textContent="↓ Lưu";
    save.onclick=async()=>{
      save.disabled=true;
      save.textContent="Đang lưu…";
      try{
        await this.call("save",{id,detail:{mid:m.mid,msgId:m.msgId,cliMsgId:m.cliMsgId,ts:m.ts,name,index}},
          percent => { save.textContent = "Đang lưu · " + percent + "%"; });
        save.textContent="✓ Đã lưu";
      } catch(e){
        save.textContent="↓ Lưu";
        if(String(e)!=="Error: Đã hủy chọn tệp") this.error(e);
      } finally {save.disabled=false;}
    };
    if(compact) card.classList.add("z-save-media");
    else card.append(label);
    card.append(save);
    return card;
  }

  private linkedContent(bubble: HTMLElement, m:Message) {
    const items=m.signal?.items || [];
    const tile=(a:SignalItem)=>this.chatMedia!.tile(a as Attachment,String(m.ts)+":"+a.index,undefined,{ts:m.ts,index:a.index});
    for (const item of items) {
      if(item.preview!=null) continue;
      if(item.kind!=="file") bubble.append(tile(item));
      if(item.kind!=="sticker") bubble.append(this.fileButton(m,{name:item.name||"Signal.bin",index:item.index,size:item.size},item.kind!=="file"));
    }
    const p=node("p","","");
    const links=new Map<string,URL>();
    const open=(url:URL)=>void this.openChatLink(url.href).catch(this.error);
    if (this.platform==="zalo" && m.sharedLink) {
      const url=new URL(m.sharedLink);
      const link=document.createElement("a");
      link.href=url.href;
      link.className="z-shared-link";
      link.title=url.href;
      link.append(node("strong","",m.text || url.href),node("span","",url.host+" ↗"));
      link.onclick=e=>{e.preventDefault(); open(url);};
      bubble.append(link);
      return;
    }
    if (!m.text) return;
    let offset=0;
    // Telegram uses UTF-16 offsets, the same units as String.slice.
    const ranges: {start:number; length:number; url?:string; id?:string; isMe?:boolean}[] =
      [...(m.links || []), ...(this.platform === "signal" ? m.signalTags || [] : [])];
    for(const match of m.text.matchAll(/(?:https?:\/\/|www\.|t\.me\/)[^\s<>"']+/gi)){
      const text=match[0].replace(/[.,!?;:，。]+$/,"").replace(/\)$/,s=>match[0].includes("(")?s:"");
      ranges.push({start:match.index!,length:text.length});
    }
    for(const {start,length,url:target,id,isMe} of ranges.sort((a,b)=>a.start-b.start)){
      if(start<offset || length<=0 || start+length>m.text.length) continue;
      const text=m.text.slice(start,start+length);
      if (id && this.platform === "signal") {
        const tag=node("button","sig-mention-tag",text);
        tag.type="button";
        tag.title=isMe ? "Bạn" : "Nhắc lại " + text;
        tag.onclick=() => {
          const {dialog,content}=this.telegramDialog(text);
          content.append(node("p","",isMe ? "Bạn" : id.slice(0,8)));
          const chat=this.current;
          if (!isMe && this.threads.some(t=>t.id===chat && t.group)) {
            const again=node("button","","Nhắc lại");
            again.onclick=async () => {
              again.disabled=true;
              try {
                const who=(await this.groupMembers(chat)).find(x=>x.id===id);
                if (!dialog.open || chat!==this.current) return;
                if (!who) { again.textContent="Đã rời nhóm"; return; }
                dialog.close();
                this.insertMention(who,this.input.value.length,this.input.value.length);
              } catch (e) { again.disabled=false; this.error(e); }
            };
            content.append(again);
          }
        };
        p.append(m.text.slice(offset,start),tag);
        offset=start+length;
        continue;
      }
      const raw=target || text;
      let url:URL;
      try { url=new URL(/^[a-z][a-z0-9+.-]*:/i.test(raw)?raw:"https://"+raw); } catch { continue; }
      if (!["https:","http:"].includes(url.protocol) || !url.hostname || url.username || url.password) continue;
      const a=document.createElement("a");
      a.href=url.href;
      a.title=url.href;
      a.textContent=text;
      if (target && target!==text) a.append(node("small","link-target"," ↗ "+url.host));
      a.onclick=e=>{e.preventDefault();open(url);};
      p.append(m.text.slice(offset,start),a);
      offset=start+length;
      links.set(url.href,url);
    }
    p.append(m.text.slice(offset));
    bubble.append(p);
    if(this.platform!=="signal") return;
    for(const url of [...links.values()].slice(0,3)){
      const index=m.signal?.links.findIndex(link=>{
        try {return new URL(link.url).href===url.href;}catch{return false;}
      }) ?? -1;
      const info=m.signal?.links[index];
      const card=node("div","signal-preview","");
      const image=items.find(a=>a.preview===index);
      if (image) card.append(tile(image));
      const link=document.createElement("button");
      link.onclick=()=>open(url);
      link.append(node("strong","",url.host));
      if(info?.title) link.append(node("span","",info.title));
      if(info?.description) link.append(node("span","",info.description.slice(0,240)));
      if(!info?.title && url.pathname!=="/") link.append(node("span","",url.pathname));
      card.append(link);
      bubble.append(card);
    }
  }

  private renderMessages(open:boolean, before:boolean, count:number, start = 0, reuse = false) {
    const log = this.get(".z-log");
    const bottom = log.scrollHeight - log.scrollTop - log.clientHeight < 70;
    const height = log.scrollHeight;
    const oldTop=log.scrollTop;
    if(open) this.hasOlder=count>=60;
    // Refreshes reuse unchanged bubbles so loaded photos keep their size and do not flicker.
    const cached = reuse ? this.bubbleCache : new Map<string, HTMLElement>();
    const rendered = new Map<string, HTMLElement>();
    const playing = new Map<string, HTMLElement>();
    const target = document.createDocumentFragment();
    if (!start && !before) {
      for (const video of log.querySelectorAll("video")) {
        if (video.src && video.dataset.clip) playing.set(video.dataset.clip, video.parentElement!);
      }
      this.photos.disconnect();
    }
    if (this.platform === "signal" && !this.messages.length)
      target.append(node("p","z-day","Chưa có tin trên máy. Để nhận lịch sử, thêm profile Signal mới và chọn Chuyển lịch sử khi quét QR."));
    if (this.platform === "whatsapp" && !this.messages.length)
      target.append(node("p", "z-day", this.threads.find(t=>t.id===this.current)?.canFetch
        ? "Mở WhatsApp trên điện thoại và giữ kết nối để nhận tin cũ."
        : "Chưa có mốc tin nhắn từ điện thoại. Mở WhatsApp trên điện thoại và chờ đồng bộ. Không cần bật Chat Backup."));
    const conversation = this.threads.find(thread => thread.id === this.current);
    const headerPhoto = !conversation?.group ? this.root.querySelector<HTMLImageElement>(".z-chead .z-av img") : null;
    let originals: Map<string, Message> | undefined;
    let day = start ? this.day(this.messages[start-1].ts) : "";
    for (const m of this.messages.slice(start, before ? count : undefined)) {
      const label = this.day(m.ts);
      if (label !== day) {
        day = label;
        target.append(node("div", "z-day", label));
      }
      if (m.notice) {
        target.append(node("div","tg-notice",m.notice));
        continue;
      }
      const mine = m.from === "me";
      const signature = this.current + "\u0000" + JSON.stringify(m);
      const kept = cached.get(signature);
      if (kept && !kept.dataset.album) {
        cached.delete(signature);
        rendered.set(signature, kept);
        target.append(kept);
        continue;
      }
      const bubble = node("div", mine ? "z-bubble mine" : "z-bubble", "");
      bubble.dataset.time = String(m.ts);
      if (m.mentionsMe) bubble.classList.add("z-mention-me");
      if (m.media) bubble.dataset.media = m.media.kind;
      if (!mine && !m.album) {
        const sender = conversation?.group ? m.sender : conversation?.name || m.sender;
        if (sender) {
          const portrait = node("i", "message-portrait " + this.tint(sender), "");
          portrait.setAttribute("aria-hidden", "true");
          portrait.dataset.initial = Array.from(sender)[0].toUpperCase();
          if (headerPhoto) portrait.append(headerPhoto.cloneNode());
          bubble.append(portrait);
        }
      }
      if (!mine && m.sender && (m.sender !== this.current)) bubble.append(node("b", "", m.sender));
      if (this.platform === "telegram" || this.platform === "signal" ||
          (this.platform === "whatsapp" && !this.current.startsWith("export:") && m.mid)) {
        const msgId = this.msgIdOf(m);
        if (msgId) bubble.dataset.mid = msgId;
        if (this.platform === "telegram" && m.album && m.tg?.kind === "photo") bubble.dataset.album = m.album;
        if (msgId && this.telegramSelection) {
          const on = this.telegramSelection.has(msgId);
          bubble.classList.toggle("selected", on);
          const check = node("input","tg-select-cb","");
          check.type = "checkbox";
          check.checked = on;
          check.setAttribute("aria-label","Chọn tin nhắn");
          check.onclick = e => e.stopPropagation();
          check.onchange = () => this.toggleMessageSelect(msgId, false);
          bubble.prepend(check);
        }
        const quotedId = this.platform === "signal" ? m.reply?.ts?.toString() : m.replyMid;
        if (quotedId) {
          originals ??= new Map(this.messages.map(row => [this.msgIdOf(row), row]));
          const original = originals.get(quotedId);
          const quote = node("button", "zt-button zt-quote", this.quoteLabel(original, m.reply?.author, m.reply?.text));
          quote.title = "Xem tin gốc";
          quote.onclick = () => this.platform === "telegram"
            ? void this.jumpTelegram(this.current, quotedId)
            : void this.jumpQuote(quotedId);
          bubble.append(quote);
        }
        if (m.pinned) bubble.append(node("small","tg-pinned-badge","Đã ghim"));
        const actions = node("button","tg-message-actions","⋯");
        actions.setAttribute("aria-label","Thao tác tin nhắn");
        actions.onpointerdown = e => e.stopPropagation();
        actions.onclick = e => {
          e.stopPropagation();
          this.openMessageMenu(e, m, m.pinned ?? false);
        };
        bubble.oncontextmenu = event => {
          event.preventDefault();
          event.stopPropagation();
          this.openMessageMenu(event, m, m.pinned ?? false);
        };
        bubble.onclick = event => {
          if (!this.telegramSelection || !msgId) return;
          if ((event.target as HTMLElement).closest("button,a,input,video,audio")) return;
          this.toggleMessageSelect(msgId, event.shiftKey);
        };
        bubble.ondblclick = event => {
          if (this.telegramSelection) return;
          if ((event.target as HTMLElement).closest("button,a,input,video,audio")) return;
          this.setReply(m);
        };
        bubble.append(actions);
      }
      const photo = this.platform === "zalo" && ["chat.photo","chat.doodle"].includes(m.msg_type);
      if (m.wa && this.chatMedia) {
        if(m.wa.kind!=="file") bubble.append(this.chatMedia.tile(m.wa as Attachment,m.mid));
        if(m.wa.kind!=="sticker") bubble.append(this.fileButton(m,{name:m.wa.name||"WhatsApp.bin",size:m.wa.size},m.wa.kind!=="file"));
      }
      else if (m.tg && this.chatMedia) bubble.append(this.chatMedia.tile(m.tg,m.mid));
      else if (photo) bubble.append(this.photo(m));
      else if (m.media) {
        const existing = m.media.kind === "video" && playing.get(m.msgId || m.media.src || "");
        bubble.append(existing && existing.querySelector("video")?.src === m.media.src ? existing : this.media(m));
      }
      if (m.file) bubble.append(this.fileButton(m));
      else if (photo || m.tg?.kind==="photo" || m.media?.kind==="video" || m.media?.kind==="gif") {
        const ext=m.media?.kind==="video"?"mp4":m.media?.kind==="gif"?"gif":"jpg";
        bubble.append(this.fileButton(m,{name:this.name+"-"+m.ts+"."+ext},true));
      }
      if (this.platform!=="zalo" || (!photo && !m.file && !m.media))
        this.linkedContent(bubble,m.wa ? {...m,text:m.wa.caption} : m);
      else if (!m.file && m.text && !/^\[?(Ảnh|Hình ảnh|Photo|Video|Sticker|GIF|Hình vẽ)\]?$/i.test(m.text.trim()))
        this.linkedContent(bubble,m);
      if (this.platform === "telegram" && m.web && /^https?:\/\//i.test(m.web.url)) {
        const preview = node("button","tg-link-preview","");
        preview.append(node("strong","",m.web.title || m.web.site || m.web.url));
        if (m.web.description) preview.append(node("span","",m.web.description.slice(0,180)));
        preview.onclick = () => void this.openChatLink(m.web!.url).catch(this.error);
        bubble.append(preview);
      }
      if ((this.platform === "telegram" || this.platform === "signal" || this.platform === "whatsapp") && Array.isArray(m.reactions) && m.reactions.length) {
        const bar = node("div","tg-reactions","");
        if (this.platform === "telegram") {
          for (const reaction of m.reactions as {emoji:string;count:number;mine:boolean}[]) {
            const button = node("button","",reaction.emoji + " " + reaction.count);
            button.setAttribute("aria-pressed",String(reaction.mine));
            button.onclick = () => void this.telegramReact(this.current,m.mid!,reaction.mine ? "" : reaction.emoji);
            bar.append(button);
          }
        } else if (this.platform === "whatsapp") {
          for (const emoji of m.reactions as unknown as string[]) {
            const button = node("button","",emoji);
            button.title = "Bấm để gỡ reaction";
            button.onclick = () => void this.call("react",{id:this.current,detail:{mid:m.mid,emoji:""}}).then(() => this.refresh(false)).catch(this.error);
            bar.append(button);
          }
        } else {
          for (const emoji of m.reactions as unknown as string[]) {
            const button = node("button","",emoji);
            button.title = "Bấm để gỡ reaction";
            button.onclick = () => void this.signalReact(this.current, m, emoji, true);
            bar.append(button);
          }
        }
        bubble.append(bar);
      }
      if (this.platform === "telegram" && m.tgPoll && m.mid) {
        const p = m.tgPoll;
        const card = node("div", "sig-poll-card", "");
        card.append(node("strong", "", (p.quiz ? "Đố vui · " : "Bình chọn · ") + p.question));
        const selected = new Set(p.options.filter(o => o.mine).map(o => o.option));
        for (const opt of p.options) {
          const btn = node("button", "sig-poll-opt" + (opt.mine ? " mine" : ""), "");
          btn.type = "button";
          btn.disabled = p.closed;
          const pct = p.totalVotes ? Math.round((opt.votes / p.totalVotes) * 100) : 0;
          btn.style.setProperty("--pct", pct + "%");
          const mark = opt.correct ? "✓ " : opt.mine ? "• " : "";
          btn.append(node("span", "", mark + opt.text), node("em", "", String(opt.votes)));
          btn.onclick = () => {
            const next = new Set(selected);
            if (p.allowMultiple) {
              if (next.has(opt.option)) next.delete(opt.option); else next.add(opt.option);
            } else {
              next.clear();
              if (!opt.mine) next.add(opt.option);
            }
            void this.call("tgPollVote", { id: this.current, detail: { mid: m.mid, options: [...next] } })
              .then(() => this.refresh(false))
              .catch(this.error);
          };
          card.append(btn);
        }
        card.append(node("div", "sig-poll-meta", (p.closed ? "Đã kết thúc · " : "") + p.totalVotes + " lượt bình chọn"));
        bubble.append(card);
      }
      if (this.platform === "signal" && m.poll) {
        const card = node("div", "sig-poll-card", "");
        card.append(node("strong", "", "Bình chọn · " + m.poll.question));
        const selected = new Set(m.poll.options.filter(o => o.mine).map(o => o.index));
        for (const opt of m.poll.options) {
          const btn = node("button", "sig-poll-opt" + (opt.mine ? " mine" : ""), "");
          btn.type = "button";
          btn.disabled = m.poll.closed;
          const pct = m.poll.totalVotes ? Math.round((opt.votes / m.poll.totalVotes) * 100) : 0;
          btn.style.setProperty("--pct", pct + "%");
          btn.append(node("span", "", (opt.mine ? "✓ " : "") + opt.text), node("em", "", String(opt.votes)));
          btn.onclick = () => {
            const next = new Set(selected);
            if (m.poll!.allowMultiple) {
              if (next.has(opt.index)) next.delete(opt.index); else next.add(opt.index);
            } else {
              next.clear();
              if (!opt.mine) next.add(opt.index);
            }
            void this.call("signalPollVote", {
              id: this.current,
              detail: { ts: m.ts, author: m.from === "me" ? undefined : m.from, indexes: [...next] },
            }).then(() => this.refresh(false)).catch(this.error);
          };
          card.append(btn);
        }
        const meta = node("div", "sig-poll-meta", m.poll.closed ? "Đã kết thúc · " + m.poll.totalVotes + " lượt" : m.poll.totalVotes + " lượt bình chọn");
        if (mine && !m.poll.closed) {
          const endBtn = node("button", "zt-button", "Kết thúc");
          endBtn.type = "button";
          endBtn.onclick = () => void this.call("signalPollEnd", { id: this.current, detail: { ts: m.ts } }).then(() => this.refresh(false)).catch(this.error);
          meta.append(endBtn);
        }
        card.append(meta);
        bubble.append(card);
      }
      const receipt = mine && m.seen ? " · ✓✓ Đã xem" : mine && m.delivered ? " · ✓✓" : mine && this.platform === "signal" ? " · ✓" : "";
      bubble.append(node("small", "", (m.edited ? "Đã sửa · " : "") + this.clock(m.ts) + receipt));
      if (this.platform === "telegram" && m.markup?.type === "inline") {
        bubble.classList.add("with-buttons");
        bubble.append(...this.botRows(m.markup.rows, m.mid));
      }
      this.extra?.decorate(m,bubble);
      if (bubble.dataset.album) {
        const previous = target.lastElementChild as HTMLElement | null;
        if (previous?.dataset.albumGroup === bubble.dataset.album) previous.append(bubble);
        else {
          const album = node("div","tg-album " + (mine ? "mine" : ""),"");
          album.dataset.albumGroup = bubble.dataset.album;
          album.append(bubble);
          target.append(album);
        }
      } else {
        if (start && !before) bubble.classList.add("z-arrive");
        target.append(bubble);
        rendered.set(signature, bubble);
      }
    }
    if (!start && !before) {
      this.bubbleCache = rendered;
      log.replaceChildren(target, ...this.pendingBubbles());
    } else if (before) {
      for (const [key, el] of rendered) this.bubbleCache.set(key, el);
      // Preserve loaded media and active players when prepending a page.
      if (this.messages[count] && day === this.day(this.messages[count].ts) &&
        log.firstElementChild?.classList.contains("z-day")) log.firstElementChild.remove();
      log.prepend(target);
    } else {
      for (const [key, el] of rendered) this.bubbleCache.set(key, el);
      log.append(target, ...this.pendingBubbles());
    }
    if (this.chatMedia) {
      this.chatMedia.prune();
      this.root.querySelectorAll(".tg-picker [data-wait]").forEach(el=>this.photos.observe(el));
    }
    if (this.platform === "telegram") this.botKeyboard();
    if (before) log.scrollTop = oldTop + log.scrollHeight - height;
    else if (start && bottom) log.scrollTo({top: log.scrollHeight, behavior: "smooth"});
    else if (open || bottom) log.scrollTop = log.scrollHeight;
    else log.scrollTop=oldTop;
    this.lastScrollTop=log.scrollTop;
    this.root.querySelector(".info-library")?.dispatchEvent(new Event("refresh"));
  }
  private telegramDialog(title: string) {
    const dialog = node("dialog","tg-dialog","");
    const content = node("section","","");
    const close = node("button","","Đóng");
    close.onclick = () => dialog.close();
    content.append(node("h3","",title));
    dialog.append(content, close);
    dialog.onclose = () => dialog.remove();
    this.root.append(dialog);
    dialog.showModal();
    return {dialog, content};
  }

  private quoteLabel(original?: Message, author?: string | null, text?: string | null) {
    const id = original?.from || author;
    const direct = this.threads.find(t => t.id === this.current && !t.group);
    const sender = original?.sender && original.sender !== id ? original.sender
      : id === "peer" ? direct?.name : id && this.threads.find(t => t.id === id)?.name;
    const name = id === "me" ? "Bạn" : sender && sender !== id ? sender : "Tin nhắn";
    const preview = text || original?.text || original?.signal?.items?.[0]?.name ||
      original?.file?.name || original?.wa?.name || (original ? "Tệp đính kèm" : "Xem tin gốc");
    return "↩ " + name + " · " + preview.slice(0, 160).replace(/\s+/g, " ");
  }

  private async jumpQuote(mid: string) {
    const id = this.current;
    const find = () => this.get(".z-log").querySelector<HTMLElement>(`[data-mid="${CSS.escape(mid)}"]`);
    const canPage = () => this.hasOlder && (this.platform === "whatsapp" || Number(mid) < this.messages[0]?.ts);
    let hit = find();
    if (!hit && canPage()) {
      await this.older();
      if (this.current !== id) return;
      hit = find();
    }
    if (!hit) {
      this.error(canPage()
        ? "Tin gốc còn ở xa hơn. Bấm lại để tải thêm." : "Không tìm thấy tin gốc trên máy.");
      return;
    }
    hit.scrollIntoView({block: "center"});
    hit.classList.add("zt-hit");
    setTimeout(() => hit.classList.remove("zt-hit"), 1200);
  }

  private setReply(message?: Message) {
    this.replyTarget = message;
    this.get(".chat-reply").hidden = !message;
    this.get(".chat-reply span").textContent = message ? this.quoteLabel(message) : "";
    if (message) this.input.focus();
  }

  private async jumpTelegram(id: string, mid: string) {
    const version = ++this.telegramJumpVersion;
    try {
      const normalize = (value: string) => value.replace(/^0+/,"");
      const find = () => Array.from(this.root.querySelectorAll<HTMLElement>("[data-mid]"))
        .find(row => normalize(row.dataset.mid!) === normalize(mid));
      if (!find()) {
        const rows = await this.call<Message[]>("tgJump",{id,detail:{mid}});
        if (this.current !== id || version !== this.telegramJumpVersion) return;
        if (!rows.some(row => normalize(row.mid ?? "") === normalize(mid))) throw Error("Tin nhắn không còn khả dụng.");
        this.messages = rows;
        this.renderMessages(true,false,rows.length);
      }
      const target = find();
      target?.scrollIntoView({block:"center"});
      target?.animate([{outline:"2px solid #2d8de0"},{outline:"2px solid transparent"}],1000);
    } catch (e) { this.error(e); }
  }

  private msgIdOf(m: Message): string {
    return this.platform !== "signal" ? (m.mid || "") : (m.ts ? String(m.ts) : "");
  }

  private updateSelectionBar() {
    const count = this.telegramSelection?.size || 0;
    const transfer = this.get(".tg-transfer-selection");
    const del = this.get(".tg-delete-selection");
    const cancel = this.get(".tg-cancel-selection");
    if (!transfer) return;
    const active = !!this.telegramSelection;
    transfer.hidden = !active || !count;
    cancel.hidden = !active;
    const deletable = active && [...this.telegramSelection!].some(id => {
      const m = this.messages.find(row => this.msgIdOf(row) === id);
      return m?.from === "me";
    });
    if (del) {
      del.hidden = !deletable;
      del.textContent = "Xóa (" + count + ")";
    }
    transfer.textContent = "Chuyển tiếp (" + count + ")";
  }

  private toggleMessageSelect(id: string, shift = false) {
    if (!this.telegramSelection) this.telegramSelection = new Set();
    if (shift && this.lastSelectedId && this.lastSelectedId !== id) {
      const nodes = Array.from(this.root.querySelectorAll<HTMLElement>(".z-log .z-bubble[data-mid]"));
      const a = nodes.findIndex(n => n.dataset.mid === this.lastSelectedId);
      const b = nodes.findIndex(n => n.dataset.mid === id);
      if (a >= 0 && b >= 0) {
        const [from, to] = a < b ? [a, b] : [b, a];
        for (let i = from; i <= to; i++) {
          const mid = nodes[i].dataset.mid;
          if (mid) this.telegramSelection.add(mid);
        }
        this.lastSelectedId = id;
        this.syncSelectionDom();
        this.updateSelectionBar();
        return;
      }
    }
    if (this.telegramSelection.has(id)) this.telegramSelection.delete(id);
    else this.telegramSelection.add(id);
    this.lastSelectedId = id;
    this.syncSelectionDom();
    this.updateSelectionBar();
  }

  private syncSelectionDom() {
    this.root.querySelectorAll<HTMLElement>(".z-log .z-bubble[data-mid]").forEach(bubble => {
      const mid = bubble.dataset.mid!;
      const on = !!this.telegramSelection?.has(mid);
      bubble.classList.toggle("selected", on);
      const cb = bubble.querySelector<HTMLInputElement>(".tg-select-cb");
      if (cb) cb.checked = on;
    });
  }

  private async deleteSelectedMessages() {
    if (!this.telegramSelection?.size) return;
    const id = this.current;
    const own = [...this.telegramSelection].map(mid => this.messages.find(m => this.msgIdOf(m) === mid)).filter((m): m is Message => !!m && m.from === "me");
    if (!own.length) { this.error("Chỉ xóa được tin nhắn của bạn."); return; }
    const {dialog, content} = this.telegramDialog("Xóa " + own.length + " tin nhắn đã chọn?");
    const confirm = node("button","","Xóa tin");
    confirm.onclick = async () => {
      confirm.disabled = true;
      try {
        for (const m of own) {
          if (this.platform === "telegram") await this.call("tgDelete",{id,detail:{mid:m.mid}});
          else await this.call("delete",{id,detail:{ts:m.ts}});
        }
        dialog.close();
        this.clearTelegramSelection();
        await this.load(false);
        await this.refresh(false);
      } catch (e) { this.error(e); }
      finally { confirm.disabled = false; }
    };
    content.append(confirm);
  }

  private menuEvents?: AbortController;
  private closeContextMenu() {
    this.menuEvents?.abort();
    this.menuEvents = undefined;
    this.ctxMenu?.remove();
    this.ctxMenu = undefined;
  }

  private async searchTelegram() {
    const id = this.current;
    if (!id) return;
    const {dialog, content} = this.telegramDialog("Tìm trong hội thoại");
    const form = node("form","","");
    const input = node("input","","");
    input.type = "search";
    input.placeholder = "Nội dung tin nhắn";
    input.required = true;
    const submit = node("button","","Tìm");
    const results = node("div","tg-dialog-results","");
    form.append(input,submit);
    content.append(form,results);
    form.onsubmit = async event => {
      event.preventDefault();
      submit.disabled = true;
      results.textContent = "Đang tìm…";
      try {
        const rows = await this.call<Message[]>("search",{id,text:input.value});
        if (!dialog.open) return;
        results.textContent = rows.length ? "" : "Không tìm thấy tin nhắn.";
        for (const m of rows) {
          const button = node("button","",this.day(m.ts) + " · " + (m.text.slice(0,150) || "Tệp đính kèm"));
          button.onclick = () => {
            dialog.close();
            if (this.platform === "telegram" && m.mid) void this.jumpTelegram(id,m.mid);
            else {
              const target = this.root.querySelector<HTMLElement>(`[data-mid="${m.ts}"]`);
              if (target) {
                target.scrollIntoView({block:"center"});
                target.animate([{outline:"2px solid #2d8de0"},{outline:"2px solid transparent"}],1000);
              } else this.error("Tin nhắn nằm ngoài trang lịch sử đang mở.");
            }
          };
          results.append(button);
        }
      } catch (e) { results.textContent = String(e); }
      finally { submit.disabled = false; }
    };
    input.focus();
  }

  private openMessageMenu(event: MouseEvent, m: Message, pinned: boolean) {
    this.closeContextMenu();
    const id = this.current;
    const msgId = this.msgIdOf(m);
    const selectedText = window.getSelection()?.toString() || "";
    const menu = node("div","tg-ctx-menu","");
    menu.setAttribute("role","menu");
    const reactRow = node("div","tg-ctx-reacts","");
    for (const emoji of ["👍","❤️","🔥","😂","😮","😢","✕"]) {
      const b = node("button","",emoji);
      b.title = emoji === "✕" ? "Gỡ reaction" : emoji;
      b.onclick = () => {
        this.closeContextMenu();
        const val = emoji === "✕" ? "" : emoji;
        if (this.platform === "telegram") void this.telegramReact(id, m.mid!, val);
        else if (this.platform === "whatsapp") void this.call("react",{id,detail:{mid:m.mid,emoji:val}}).then(() => this.refresh(false)).catch(this.error);
        else void this.signalReact(id, m, val || ((m.reactions as unknown as string[] | undefined)?.[0] || "👍"), !val);
      };
      reactRow.append(b);
    }
    menu.append(reactRow);
    const action = (label: string, run: () => unknown, danger = false) => {
      const button = node("button",danger ? "tg-ctx-item danger" : "tg-ctx-item",label);
      button.onclick = async () => {
        this.closeContextMenu();
        try { await run(); } catch (e) { this.error(e); }
      };
      menu.append(button);
    };
    const mutate = async (op: string, options: object = {}) => {
      if (this.platform === "telegram" || this.platform === "whatsapp") {
        await this.call(op,{id,detail:{mid:m.mid,pinned},...options});
        if ((op === "tgDelete" || op === "waDelete") && this.current === id) {
          this.messages = this.messages.filter(row => row.mid !== m.mid);
          this.renderMessages(false,false,this.messages.length);
        }
      } else {
        await this.call(op,{id,detail:{ts:m.ts},...options});
        if (op === "delete" && this.current === id) {
          this.messages = this.messages.filter(row => row.ts !== m.ts);
          this.renderMessages(false,false,this.messages.length);
        }
      }
      this.recent.delete(id);
      await this.refresh(false);
    };
    action("Trả lời",() => this.setReply(m));
    if (selectedText || m.text) action("Sao chép",() => navigator.clipboard.writeText(selectedText || m.text));
    if (this.platform === "telegram" && m.mid && m.text) {
      action("Dịch sang Tiếng Việt", () => void this.telegramTranslate(id, m.mid!, "vi"));
      action("Dịch sang Tiếng Anh", () => void this.telegramTranslate(id, m.mid!, "en"));
    }
    if (this.platform === "telegram") {
      action(pinned ? "Bỏ ghim" : "Ghim",() => mutate("tgPinMessage"));
    } else if (this.platform === "signal") {
      action(pinned ? "Bỏ ghim" : "Ghim",() => mutate(pinned ? "unpin" : "pin"));
    }
    action("Chuyển tiếp",() => this.telegramForward(id,[msgId]));
    if (this.platform !== "whatsapp") {
      action(this.telegramSelection?.has(msgId) ? "Bỏ chọn" : "Chọn nhiều tin",() => {
        const hadBar = !!this.telegramSelection;
        if (!this.telegramSelection) this.telegramSelection = new Set([msgId]);
        else this.toggleMessageSelect(msgId, false);
        this.lastSelectedId = msgId;
        this.updateSelectionBar();
        if (!hadBar) this.renderMessages(false,false,this.messages.length);
      });
    }
    if (this.platform === "telegram" && this.threads.find(thread => thread.id === id)?.kind === "channel")
      action("Bình luận",() => this.telegramThread(id,m.mid!,"Bình luận",true));
    if (m.from === "me") {
      if (m.text && m.editable !== false) action("Sửa",() => {
        const editor = this.telegramDialog("Sửa tin nhắn");
        const input = node("textarea","","");
        input.value = m.text;
        const save = node("button","","Lưu");
        const error = node("div","edit-error","");
        error.setAttribute("role","alert");
        input.setAttribute("aria-label","Nội dung tin nhắn đã sửa");
        const validate = () => { save.disabled = !input.value.trim() || input.value === m.text; };
        input.oninput = validate;
        validate();
        save.onclick = async () => {
          if (save.disabled) return;
          const text = input.value;
          save.disabled = input.disabled = true;
          save.textContent = "Đang lưu…";
          error.textContent = "";
          try {
            if (this.platform === "signal") {
              await this.call("edit", {id, detail:{ts:m.ts}, text});
              this.recent.delete(id);
              // A refresh only fetches the latest page. Update older visible rows too.
              if (this.current === id) {
                const row = this.messages.find(row => row.ts === m.ts && row.from === "me");
                if (row) {
                  row.text = text;
                  row.edited = true;
                  this.renderMessages(false,false,this.messages.length);
                }
              }
              void this.refresh(false);
            } else if (this.platform === "whatsapp") {
              await mutate("waEdit",{text});
            } else {
              await mutate("tgEdit",{text});
            }
            editor.dialog.close();
          } catch (e) {
            error.textContent = e instanceof Error ? e.message : String(e);
            input.disabled = false;
            save.textContent = "Lưu";
            validate();
            input.focus();
          }
        };
        editor.content.append(input,error,save);
        input.focus();
      });
      action("Xóa",() => {
        const confirmation = this.telegramDialog("Xóa tin nhắn cho mọi người?");
        const button = node("button","","Xóa tin");
        button.onclick = () => {
          confirmation.dialog.close();
          void mutate(this.platform === "telegram" ? "tgDelete" : this.platform === "whatsapp" ? "waDelete" : "delete").catch(e => this.error(e));
        };
        confirmation.content.append(button);
      }, true);
    }
    this.showContextMenu(event, menu);
  }

  private showContextMenu(event: MouseEvent, menu: HTMLElement) {
    this.closeContextMenu();
    const layout = this.get(".z-layout");
    const controller = new AbortController();
    this.menuEvents = controller;
    const options = { capture: true, signal: controller.signal };
    layout.append(menu);
    this.ctxMenu = menu;
    const rect = layout.getBoundingClientRect();
    menu.style.left = Math.max(6, Math.min(event.clientX - rect.left, rect.width - menu.offsetWidth - 8)) + "px";
    menu.style.top = Math.max(6, Math.min(event.clientY - rect.top, rect.height - menu.offsetHeight - 8)) + "px";
    const closeOutside = (e: Event) => {
      if (!menu.contains(e.target as Node)) this.closeContextMenu();
    };
    window.addEventListener("pointerdown", closeOutside, options);
    window.addEventListener("keydown", e => {
      if (e.key === "Escape") this.closeContextMenu();
    }, options);
    layout.addEventListener("scroll", closeOutside, options);
  }

  private async telegramReact(id: string, mid: string, emoji: string) {
    try {
      await this.call("react",{id,detail:{mid,emoji}});
      if (this.current === id) await this.load(false);
    } catch(e) { this.error(e); }
  }

  private async signalReact(id: string, m: Message, emoji: string, remove: boolean) {
    try {
      await this.call("react",{id,detail:{ts:m.ts,author:m.from === "me" ? "" : m.from,emoji,remove}});
      if (this.current === id) await this.load(false);
    } catch(e) { this.error(e); }
  }

  private async signalPickSticker() {
    const picker = this.get(".tg-picker");
    if (!picker.hidden) { picker.hidden = true; picker.replaceChildren(); return; }
    picker.hidden = false;
    picker.replaceChildren(node("p", "", "Đang tải gói sticker Signal…"));
    try {
      const packs = await this.call<{id:string;key:string;title:string;author:string;stickers:{id:number;emoji?:string}[]}[]>("signalStickerPacks");
      if (!packs?.length) {
        picker.replaceChildren(node("p", "", "Chưa có gói sticker Signal nào được cài trên tài khoản. Cài gói sticker trên điện thoại rồi đồng bộ."));
        return;
      }
      const tabs = node("div", "tg-picker-tabs", "");
      const grid = node("div", "tg-picker-grid", "");
      const renderPack = (pack: typeof packs[number]) => {
        grid.replaceChildren();
        for (const s of pack.stickers.slice(0, 48)) {
          const btn = node("button", "sig-sticker-btn", s.emoji || "●");
          btn.type = "button";
          btn.title = s.emoji || "Gửi sticker";
          btn.onclick = () => {
            picker.hidden = true;
            picker.replaceChildren();
            if (!this.current) return;
            void this.call("signalSendSticker", {
              id: this.current,
              detail: {
                packId: pack.id,
                packKey: pack.key,
                stickerId: s.id,
                emoji: s.emoji,
                ...(this.signalExpire ? { expire: this.signalExpire } : {}),
              },
            }).then(() => this.refresh(false)).catch(this.error);
          };
          grid.append(btn);
          void this.call<string | null>("signalStickerImg", { detail: { packId: pack.id, packKey: pack.key, stickerId: s.id } }).then(url => {
            if (!url || !btn.isConnected) return;
            const img = new Image();
            img.src = url;
            img.alt = s.emoji || "Sticker";
            btn.replaceChildren(img);
          }).catch(() => {});
        }
      };
      packs.forEach((pack, i) => {
        const tab = node("button", "", pack.title || ("Gói " + (i + 1)));
        tab.type = "button";
        tab.onclick = () => renderPack(pack);
        tabs.append(tab);
      });
      picker.replaceChildren(tabs, grid);
      renderPack(packs[0]);
    } catch (e) {
      picker.replaceChildren(node("p", "", String(e)));
    }
  }

  private signalRecordVoice() {
    const id = this.current;
    if (!id) return;
    if (typeof MediaRecorder === "undefined" || !navigator.mediaDevices?.getUserMedia) {
      this.error("Trình duyệt không hỗ trợ ghi âm trực tiếp.");
      return;
    }
    const { dialog, content } = this.telegramDialog("Ghi âm tin nhắn thoại Signal");
    const status = node("p", "", "Bấm Bắt đầu để thu âm (tối đa 5 phút).");
    status.setAttribute("role", "status");
    const start = node("button", "primary", "● Bắt đầu ghi âm");
    const stop = node("button", "", "■ Dừng & gửi");
    stop.disabled = true;
    let recorder: MediaRecorder | undefined;
    let stream: MediaStream | undefined;
    let timer = 0;
    let sec = 0;
    const chunks: BlobPart[] = [];
    const cleanup = () => {
      clearInterval(timer);
      stream?.getTracks().forEach(t => t.stop());
      stream = undefined;
    };
    dialog.onclose = cleanup;
    start.onclick = async () => {
      start.disabled = true;
      try {
        stream = await navigator.mediaDevices.getUserMedia({ audio: true });
        const mime = ["audio/webm;codecs=opus", "audio/mp4", "audio/webm", "audio/ogg"].find(m => MediaRecorder.isTypeSupported(m)) || "";
        recorder = mime ? new MediaRecorder(stream, { mimeType: mime }) : new MediaRecorder(stream);
        recorder.ondataavailable = e => { if (e.data.size) chunks.push(e.data); };
        recorder.onstop = async () => {
          cleanup();
          const blob = new Blob(chunks, { type: recorder?.mimeType || "audio/webm" });
          if (!blob.size) { dialog.close(); return; }
          status.textContent = "Đang gửi tin nhắn thoại…";
          try {
            const bytes = new Uint8Array(await blob.arrayBuffer());
            let bin = "";
            for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
            await this.call("signalVoice", {
              id,
              detail: {
                base64: btoa(bin),
                mime: blob.type.split(";")[0] || "audio/webm",
                ...(this.signalExpire ? { expire: this.signalExpire } : {}),
              },
            });
            dialog.close();
            void this.refresh(false);
          } catch (e) { status.textContent = String(e); start.disabled = false; }
        };
        recorder.start();
        stop.disabled = false;
        sec = 0;
        status.textContent = "Đang ghi âm… 0:00";
        timer = window.setInterval(() => {
          sec++;
          status.textContent = "Đang ghi âm… " + Math.floor(sec / 60) + ":" + String(sec % 60).padStart(2, "0");
          if (sec >= 300) stop.click();
        }, 1000);
      } catch (e) {
        cleanup();
        status.textContent = "Không mở được micro: " + String(e);
        start.disabled = false;
      }
    };
    stop.onclick = () => {
      stop.disabled = true;
      if (recorder && recorder.state !== "inactive") recorder.stop();
    };
    content.append(status, start, stop);
  }

  private signalCreatePoll() {
    const id = this.current;
    if (!id) return;
    const { dialog, content } = this.telegramDialog("Tạo bình chọn Signal");
    const qInput = node("input", "", "") as HTMLInputElement;
    qInput.placeholder = "Câu hỏi bình chọn…";
    const optsWrap = node("div", "sig-poll-inputs", "");
    const inputs: HTMLInputElement[] = [];
    const addOpt = (ph: string) => {
      const inp = node("input", "", "") as HTMLInputElement;
      inp.placeholder = ph;
      inputs.push(inp);
      optsWrap.append(inp);
    };
    addOpt("Lựa chọn 1");
    addOpt("Lựa chọn 2");
    addOpt("Lựa chọn 3 (tùy chọn)");
    const addMore = node("button", "", "+ Thêm lựa chọn");
    addMore.type = "button";
    addMore.onclick = () => { if (inputs.length < 10) addOpt("Lựa chọn " + (inputs.length + 1)); };
    const multiWrap = node("label", "sig-check", "");
    const multi = node("input", "", "") as HTMLInputElement;
    multi.type = "checkbox";
    multiWrap.append(multi, " Cho phép chọn nhiều đáp án");
    const submit = node("button", "primary", "Gửi bình chọn");
    const status = node("p", "", "");
    submit.onclick = async () => {
      const question = qInput.value.trim();
      const options = inputs.map(i => i.value.trim()).filter(Boolean);
      if (!question || options.length < 2) { status.textContent = "Nhập câu hỏi và ít nhất 2 lựa chọn."; return; }
      submit.disabled = true;
      try {
        await this.call("signalPollCreate", {
          id,
          detail: {
            question,
            options,
            allowMultiple: multi.checked,
            ...(this.signalExpire ? { expire: this.signalExpire } : {}),
          },
        });
        dialog.close();
        void this.refresh(false);
      } catch (e) { status.textContent = String(e); submit.disabled = false; }
    };
    content.append(qInput, optsWrap, addMore, multiWrap, submit, status);
    qInput.focus();
  }

  private updateSamunc(status?: string) {
    const active = this.samuncAll;
    const button = this.get(".samunc-toggle");
    const chat = this.threads.find(t => t.id === this.current);
    button.hidden = !this.ready || !chat?.group;
    button.textContent = "SamUNC";
    button.setAttribute("aria-pressed", "false");
    const group = this.groupModes.get(this.current);
    const groupBar = this.get(".samunc-group");
    groupBar.hidden = !group;
    if (group) {
      button.setAttribute("aria-pressed",String(active));
      this.get(".samunc-group span").textContent = "SamUNC · " + this.modeNames.get(group.mode) + " · " + (active ? group.status : "Chờ bật SamUNC");
    }
    const bar = this.get(".samunc-status");
    bar.hidden = !this.ready;
    bar.classList.toggle("enabled", active);
    const toggle = this.get(".samunc-status button");
    toggle.textContent = active ? "Tắt" : "Bật";
    toggle.setAttribute("aria-pressed", String(active));
    toggle.setAttribute("aria-label", "SamUNC quét chat đầu tiên và tự trả lời chat riêng");
    bar.title = this.samuncPriority ? "Bật chat riêng và nhóm ưu tiên. SamUNC đọc 10 tin mới nhất của nhóm và xử lý ngay tin đến." : "Khi bật, SamUNC đọc tối đa 10 tin ở hội thoại đầu tiên, kể cả nhóm, và trả lời nếu tin cuối của người khác. Sau đó tự trả lời chat riêng. Tắt khi thoát app.";
    const label = this.get(".samunc-status span");
    if (this.samuncPriority) {
      const name = this.threads.find(t => t.id === this.samuncPriority)?.name || "Nhóm ưu tiên";
      const state = this.groupModes.get(this.samuncPriority)?.status;
      toggle.setAttribute("aria-label", "SamUNC · Chat riêng và nhóm ưu tiên " + name);
      label.textContent = "SamUNC · Chat riêng + " + name + " · " + (active ? state || "Đang theo dõi" : "Đã tắt");
    } else if (!active || status || !label.textContent) {
      label.textContent = active ? "SamUNC · Chat riêng" + (status ? " · " + status : "") : "SamUNC · Quét chat đầu (kể cả nhóm) + tự trả lời chat riêng";
    }
  }

  private async setGroupBot(id:string, mode:string, style:string) {
    await this.call("samuncSet",{id,input:{mode,style}});
    if (mode === "off") this.groupModes.delete(id);
    else this.groupModes.set(id,{mode,style,status:mode === "priority" ? (this.samuncAll ? "Đang theo dõi" : "Chờ bật SamUNC") : mode === "auto" ? "Nhắn trực tiếp · chờ 6 giây" : "Sẵn sàng"});
    this.updateSamunc();
  }

  private groupBotDialog(chat: Thread) {
    const id = chat.id;
    const settings = this.groupModes.get(id);
    const key = "samunc.style." + this.profile + "." + id;
    const {dialog,content} = this.telegramDialog("SamUNC · " + (chat.name || "Nhóm Signal"));
    const mode = node("select","","");
    mode.setAttribute("aria-label","Chế độ trả lời");
    for (const [value,name] of this.modeNames) mode.add(new Option(name,value));
    mode.value = settings?.mode || "off";
    const hint = node("p","","");
    const descriptions: Record<string,string> = {
      priority:"Theo dõi một nhóm cùng công tắc SamUNC. Thay nhóm ưu tiên trước đó. Đọc tối đa 10 tin và soạn ngay khi người khác nhắn. Tắt công tắc chung sẽ dừng nhóm này.",
      off:"Không đọc tin nhóm bằng AI và không tự gửi.",
      mention:"Chỉ trả lời khi thành viên @tag anh trong tin nhắn.",
      reply:"Chỉ trả lời khi thành viên trích dẫn tin của anh.",
      auto:"Bot trả lời cả tin anh gửi trong nhóm mà không cần gọi tên. Mọi thành viên đều thấy câu trả lời. Với tin của người khác, SamUNC tự quyết định khi nào cần trả lời."
    };
    const style = node("textarea","","");
    style.rows = 3;
    style.maxLength = 240;
    style.placeholder = "Ví dụ: Xưng mình, gọi mọi người là bạn, vui vẻ và ngắn gọn.";
    style.setAttribute("aria-label","Tính cách riêng của nhóm");
    try { style.value = (settings?.mode === "priority" ? undefined : settings?.style) ?? localStorage.getItem(key) ?? ""; }
    catch { style.value = settings?.style || ""; }
    const save = node("button","primary","");
    const error = node("p","","");
    const render = () => {
      hint.textContent = descriptions[mode.value];
      style.disabled = mode.value === "priority";
      save.textContent = mode.value === "off" ? "Lưu và tắt" : !this.samuncAll ? "Lưu · chờ bật SamUNC" : "Lưu và bật tự trả lời";
    };
    mode.onchange = render;
    render();
    save.onclick = async () => {
      const selected = mode.value, persona = style.value.trim();
      save.disabled = true;
      try {
        await this.setGroupBot(id,selected,persona);
        try { if (selected !== "priority") localStorage.setItem(key,persona); }
        catch { this.error("Đã áp dụng, nhưng không lưu được tính cách trên máy."); }
        dialog.close();
      } catch (e) { error.textContent = String(e); save.disabled = false; }
    };
    const timing = node("p","","Gom tin riêng từng người. Sau 6 giây không có tin mới từ người đó, bot trả lời một lần. Dùng tối đa 20 tin văn bản gồm cả ngữ cảnh. Giới hạn 1 câu mỗi 30 giây và 3 câu mỗi 5 phút. Mở lại app sẽ tắt bot và giữ tính cách.");
    timing.hidden = mode.value === "priority";
    mode.addEventListener("change",()=>{ timing.hidden = mode.value === "priority"; });
    content.append(mode,hint,node("strong","","Tính cách riêng của nhóm"),style,timing,save,error);
  }

  private samuncDialog() {
    const id = this.current;
    const chat = this.threads.find(t => t.id === id);
    if (!chat) return;
    if (chat.group) this.groupBotDialog(chat);
  }

  private signalSendOptions() {
    const { dialog, content } = this.telegramDialog("Tùy chọn gửi Signal");
    const sel = document.createElement("select");
    const presets: [number, string][] = [
      [0, "Tắt tin nhắn tự hủy"],
      [30, "30 giây"],
      [300, "5 phút"],
      [3600, "1 giờ"],
      [28800, "8 giờ"],
      [86400, "1 ngày"],
      [604800, "1 tuần"],
      [2419200, "4 tuần"],
    ];
    for (const [val, label] of presets) {
      const opt = document.createElement("option");
      opt.value = String(val);
      opt.textContent = label;
      if (val === this.signalExpire) opt.selected = true;
      sel.append(opt);
    }
    const voWrap = node("label", "sig-check", "");
    const vo = node("input", "", "") as HTMLInputElement;
    vo.type = "checkbox";
    vo.checked = this.signalViewOnce;
    voWrap.append(vo, " Xem một lần (áp dụng khi gửi ảnh/video)");
    const save = node("button", "primary", "Áp dụng");
    save.onclick = () => {
      this.signalExpire = Number(sel.value) || 0;
      this.signalViewOnce = vo.checked;
      const btn = this.root.querySelector<HTMLButtonElement>(".sig-options");
      if (btn) btn.textContent = this.signalExpire || this.signalViewOnce ? "Tùy chọn ●" : "Tùy chọn";
      dialog.close();
    };
    content.append(node("p", "", "Tin nhắn tự hủy cho các tin gửi tiếp theo:"), sel, voWrap, save);
  }

  private async signalStories() {
    const { dialog, content } = this.telegramDialog("Stories Signal");
    const status = node("p", "", "Đang tải Stories…");
    content.append(status);
    try {
      const stories = await this.call<{sender:string;name:string;ts:number;viewed:boolean;kind:string;text:string;bg?:string}[]>("signalStories");
      if (!dialog.open) return;
      if (!stories?.length) { status.textContent = "Chưa có Story nào từ danh bạ."; return; }
      status.remove();
      for (const st of stories) {
        const card = node("div", "sig-story" + (st.viewed ? " viewed" : ""), "");
        if (st.bg) card.style.background = st.bg;
        card.append(node("strong", "", st.name + (st.viewed ? " · Đã xem" : " · Mới")), node("p", "", st.text || "[Story]"), node("small", "", this.clock(st.ts)));
        card.onclick = () => {
          if (st.viewed) return;
          st.viewed = true;
          card.classList.add("viewed");
          void this.call("signalStoryView", { detail: { sender: st.sender, ts: st.ts } }).catch(() => {});
        };
        content.append(card);
      }
    } catch (e) { status.textContent = String(e); }
  }

  private signalGroupCreateDialog() {
    const { dialog, content } = this.telegramDialog("Tạo nhóm Signal mới");
    const title = node("input", "", "") as HTMLInputElement;
    title.placeholder = "Tên nhóm…";
    const list = node("div", "directory-list", "");
    const selected = new Set<string>();
    const contacts = this.threads.filter(t => !t.group);
    for (const c of contacts) {
      const row = node("label", "sig-check", "");
      const cb = node("input", "", "") as HTMLInputElement;
      cb.type = "checkbox";
      cb.onchange = () => { if (cb.checked) selected.add(c.id); else selected.delete(c.id); };
      row.append(cb, " " + (c.name || c.id));
      list.append(row);
    }
    const status = node("p", "", contacts.length ? "" : "Chưa có liên hệ nào. Bạn vẫn có thể tạo nhóm trống rồi thêm sau.");
    const submit = node("button", "primary", "Tạo nhóm");
    submit.onclick = async () => {
      if (!title.value.trim()) { status.textContent = "Nhập tên nhóm."; return; }
      submit.disabled = true;
      status.textContent = "Đang tạo nhóm trên Signal…";
      try {
        const created = await this.call<{id:string;name:string}>("signalGroupCreate", {
          detail: { title: title.value.trim(), members: [...selected] },
        });
        dialog.close();
        await this.refresh(false);
        if (created?.id) this.open(created.id);
      } catch (e) { status.textContent = String(e); submit.disabled = false; }
    };
    content.append(title, list, submit, status);
    title.focus();
  }

  private signalGroupJoinDialog() {
    const { dialog, content } = this.telegramDialog("Tham gia nhóm Signal");
    const input = node("input", "", "") as HTMLInputElement;
    input.placeholder = "https://signal.group/#…";
    const status = node("p", "", "");
    const submit = node("button", "primary", "Tham gia");
    submit.onclick = async () => {
      if (!input.value.trim()) return;
      submit.disabled = true;
      status.textContent = "Đang tham gia nhóm…";
      try {
        const joined = await this.call<{id:string;name:string}>("signalGroupJoin", { text: input.value.trim() });
        dialog.close();
        await this.refresh(false);
        if (joined?.id) this.open(joined.id);
      } catch (e) { status.textContent = String(e); submit.disabled = false; }
    };
    content.append(input, submit, status);
    input.focus();
  }

  private async signalGroupManageDialog(active: Thread) {
    const { dialog, content } = this.telegramDialog("Quản lý nhóm · " + active.name);
    const status = node("p", "", "Đang tải thành viên…");
    content.append(status);
    try {
      const info = await this.call<{title:string;members:{id:string;name:string;admin:boolean;isMe:boolean}[]}>("signalGroupMembers", { id: active.id });
      if (!dialog.open || !info) return;
      status.textContent = "";
      const renameRow = node("div", "sig-inline-row", "");
      const renameInput = node("input", "", "") as HTMLInputElement;
      renameInput.value = info.title || active.name;
      const renameBtn = node("button", "", "Đổi tên");
      renameBtn.onclick = async () => {
        if (!renameInput.value.trim()) return;
        renameBtn.disabled = true;
        try {
          await this.call("signalGroupRename", { id: active.id, detail: { title: renameInput.value.trim() } });
          status.textContent = "Đã đổi tên nhóm.";
          void this.refresh(false);
        } catch (e) { status.textContent = String(e); }
        finally { renameBtn.disabled = false; }
      };
      renameRow.append(renameInput, renameBtn);

      const list = node("div", "directory-list", "");
      const memberIds = new Set(info.members.map(m => m.id));
      for (const m of info.members) {
        const row = node("div", "sig-member-row", "");
        row.append(node("span", "", m.name + (m.admin ? " · Quản trị" : "") + (m.isMe ? " (Bạn)" : "")));
        if (!m.isMe) {
          const kick = node("button", "", "Xóa");
          kick.onclick = async () => {
            kick.disabled = true;
            try {
              await this.call("signalGroupRemove", { id: active.id, detail: { member: m.id } });
            this.memberRequest = undefined;
              row.remove();
              status.textContent = "Đã xóa " + m.name;
            } catch (e) { status.textContent = String(e); kick.disabled = false; }
          };
          row.append(kick);
        }
        list.append(row);
      }

      const addable = this.threads.filter(t => !t.group && !memberIds.has(t.id));
      const addWrap = node("div", "sig-inline-row", "");
      if (addable.length) {
        const sel = document.createElement("select");
        for (const c of addable) {
          const o = document.createElement("option");
          o.value = c.id;
          o.textContent = c.name || c.id;
          sel.append(o);
        }
        const addBtn = node("button", "", "+ Thêm vào nhóm");
        addBtn.onclick = async () => {
          addBtn.disabled = true;
          try {
            await this.call("signalGroupAdd", { id: active.id, detail: { members: [sel.value] } });
            this.memberRequest = undefined;
            status.textContent = "Đã thêm thành viên.";
            dialog.close();
            void this.refresh(false);
          } catch (e) { status.textContent = String(e); addBtn.disabled = false; }
        };
        addWrap.append(sel, addBtn);
      }

      const leave = node("button", "clear-history", "Rời khỏi nhóm");
      leave.onclick = async () => {
        leave.disabled = true;
        try {
          await this.call("signalGroupLeave", { id: active.id });
          this.groupModes.delete(active.id);
          this.updateSamunc();
          dialog.close();
          void this.refresh(false);
        } catch (e) { status.textContent = String(e); leave.disabled = false; }
      };

      content.append(renameRow, node("strong", "", "Thành viên (" + info.members.length + ")"), list, addWrap, leave, status);
    } catch (e) { status.textContent = String(e); }
  }

  private waRecordVoice() {
    const id = this.current;
    if (!id) return;
    if (typeof MediaRecorder === "undefined" || !navigator.mediaDevices?.getUserMedia) {
      this.error("Trình duyệt không hỗ trợ ghi âm trực tiếp.");
      return;
    }
    const { dialog, content } = this.telegramDialog("Ghi âm tin nhắn thoại WhatsApp");
    const status = node("p", "", "Bấm Bắt đầu để thu âm (tối đa 5 phút).");
    status.setAttribute("role", "status");
    const start = node("button", "primary", "● Bắt đầu ghi âm");
    const stop = node("button", "", "■ Dừng & gửi");
    stop.disabled = true;
    let recorder: MediaRecorder | undefined;
    let stream: MediaStream | undefined;
    let timer = 0;
    let sec = 0;
    const chunks: BlobPart[] = [];
    const cleanup = () => {
      clearInterval(timer);
      stream?.getTracks().forEach(t => t.stop());
      stream = undefined;
    };
    dialog.onclose = cleanup;
    start.onclick = async () => {
      start.disabled = true;
      try {
        stream = await navigator.mediaDevices.getUserMedia({ audio: true });
        const mime = ["audio/ogg;codecs=opus", "audio/webm;codecs=opus", "audio/mp4", "audio/webm"].find(m => MediaRecorder.isTypeSupported(m)) || "";
        recorder = mime ? new MediaRecorder(stream, { mimeType: mime }) : new MediaRecorder(stream);
        recorder.ondataavailable = e => { if (e.data.size) chunks.push(e.data); };
        recorder.onstop = async () => {
          cleanup();
          const blob = new Blob(chunks, { type: recorder?.mimeType || "audio/ogg" });
          if (!blob.size) { dialog.close(); return; }
          status.textContent = "Đang gửi tin nhắn thoại…";
          try {
            const bytes = new Uint8Array(await blob.arrayBuffer());
            let bin = "";
            for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
            await this.call("waVoice", {
              id,
              detail: {
                base64: btoa(bin),
                mime: blob.type.split(";")[0] || "audio/ogg",
              },
            });
            dialog.close();
            void this.refresh(false);
          } catch (e) { status.textContent = String(e); start.disabled = false; }
        };
        recorder.start();
        stop.disabled = false;
        sec = 0;
        status.textContent = "Đang ghi âm… 0:00";
        timer = window.setInterval(() => {
          sec++;
          status.textContent = "Đang ghi âm… " + Math.floor(sec / 60) + ":" + String(sec % 60).padStart(2, "0");
          if (sec >= 300) stop.click();
        }, 1000);
      } catch (e) {
        cleanup();
        status.textContent = "Không mở được micro: " + String(e);
        start.disabled = false;
      }
    };
    stop.onclick = () => {
      stop.disabled = true;
      if (recorder && recorder.state !== "inactive") recorder.stop();
    };
    content.append(status, start, stop);
  }

  private waCreatePoll() {
    const id = this.current;
    if (!id) return;
    const { dialog, content } = this.telegramDialog("Tạo bình chọn WhatsApp");
    const qInput = node("input", "", "") as HTMLInputElement;
    qInput.placeholder = "Câu hỏi bình chọn…";
    const optsWrap = node("div", "sig-poll-inputs", "");
    const inputs: HTMLInputElement[] = [];
    const addOpt = (placeholder: string) => {
      if (inputs.length >= 12) return;
      const inp = node("input", "", "") as HTMLInputElement;
      inp.placeholder = placeholder;
      inputs.push(inp);
      optsWrap.append(inp);
    };
    addOpt("Lựa chọn 1");
    addOpt("Lựa chọn 2");
    const more = node("button", "", "+ Thêm lựa chọn");
    more.type = "button";
    more.onclick = () => {
      addOpt("Lựa chọn " + (inputs.length + 1));
      if (inputs.length >= 12) more.disabled = true;
    };
    const multi = node("input", "", "") as HTMLInputElement;
    multi.type = "checkbox";
    const multiLabel = node("label", "sig-check", "");
    multiLabel.append(multi, " Cho phép chọn nhiều đáp án");
    const status = node("p", "", "");
    const send = node("button", "primary", "Gửi bình chọn");
    send.onclick = async () => {
      const question = qInput.value.trim();
      const options = inputs.map(i => i.value.trim()).filter(Boolean);
      if (!question || options.length < 2) {
        status.textContent = "Nhập câu hỏi và ít nhất 2 lựa chọn.";
        return;
      }
      send.disabled = true;
      try {
        await this.call("waPollCreate", { id, detail: { question, options, allowMultiple: multi.checked } });
        dialog.close();
        void this.refresh(false);
      } catch (e) { status.textContent = String(e); send.disabled = false; }
    };
    content.append(qInput, optsWrap, more, multiLabel, send, status);
    qInput.focus();
  }

  private waOptionsDialog() {
    const id = this.current;
    if (!id) return;
    const active = this.threads.find(t => t.id === id);
    const { dialog, content } = this.telegramDialog("Tùy chọn WhatsApp · " + (active?.name || id));
    const status = node("p", "", "");
    const ttlRow = node("div", "sig-inline-row", "");
    const sel = document.createElement("select");
    for (const [label, sec] of [
      ["Tin nhắn tự hủy: Tắt", 0],
      ["Tin nhắn tự hủy: 24 giờ", 86400],
      ["Tin nhắn tự hủy: 7 ngày", 604800],
      ["Tin nhắn tự hủy: 90 ngày", 7776000],
    ] as const) {
      const o = document.createElement("option");
      o.value = String(sec);
      o.textContent = label;
      sel.append(o);
    }
    const applyTtl = node("button", "primary", "Áp dụng");
    applyTtl.onclick = async () => {
      applyTtl.disabled = true;
      status.textContent = "Đang cập nhật…";
      try {
        await this.call("waEphemeral", { id, detail: { seconds: Number(sel.value) } });
        status.textContent = "Đã cập nhật thời gian tự hủy.";
      } catch (e) { status.textContent = String(e); }
      finally { applyTtl.disabled = false; }
    };
    ttlRow.append(sel, applyTtl);
    content.append(ttlRow);

    if (!active?.group) {
      const blockRow = node("div", "sig-inline-row", "");
      const blockBtn = node("button", "clear-history", "Chặn liên hệ");
      const unblockBtn = node("button", "", "Bỏ chặn");
      blockBtn.onclick = async () => {
        blockBtn.disabled = true;
        try {
          await this.call("waBlock", { id, detail: { block: true } });
          status.textContent = "Đã chặn liên hệ.";
        } catch (e) { status.textContent = String(e); }
        finally { blockBtn.disabled = false; }
      };
      unblockBtn.onclick = async () => {
        unblockBtn.disabled = true;
        try {
          await this.call("waBlock", { id, detail: { block: false } });
          status.textContent = "Đã bỏ chặn liên hệ.";
        } catch (e) { status.textContent = String(e); }
        finally { unblockBtn.disabled = false; }
      };
      blockRow.append(blockBtn, unblockBtn);
      content.append(blockRow);
    }
    content.append(status);
    void dialog;
  }

  private async waGroupManageDialog(active: Thread) {
    const { dialog, content } = this.telegramDialog("Quản lý nhóm WhatsApp · " + active.name);
    const status = node("p", "", "Đang tải thông tin nhóm…");
    content.append(status);
    try {
      const info = await this.call<{title:string;members:{id:string;displayId:string;name:string;admin:boolean;isMe:boolean}[]}>("waGroupInfo", { id: active.id });
      if (!dialog.open || !info) return;
      status.textContent = "";

      const renameRow = node("div", "sig-inline-row", "");
      const renameInput = node("input", "", "") as HTMLInputElement;
      renameInput.value = info.title || active.name;
      const renameBtn = node("button", "", "Đổi tên");
      renameBtn.onclick = async () => {
        if (!renameInput.value.trim()) return;
        renameBtn.disabled = true;
        try {
          await this.call("waGroupRename", { id: active.id, detail: { title: renameInput.value.trim() } });
          status.textContent = "Đã đổi tên nhóm.";
          void this.refresh(false);
        } catch (e) { status.textContent = String(e); }
        finally { renameBtn.disabled = false; }
      };
      renameRow.append(renameInput, renameBtn);

      const inviteBtn = node("button", "", "Sao chép liên kết mời nhóm");
      inviteBtn.onclick = async () => {
        inviteBtn.disabled = true;
        try {
          const link = await this.call<string>("waGroupInviteLink", { id: active.id });
          if (link) {
            await navigator.clipboard.writeText(link);
            status.textContent = "Đã sao chép: " + link;
          }
        } catch (e) { status.textContent = String(e); }
        finally { inviteBtn.disabled = false; }
      };

      const addMemberBtn = node("button", "", "+ Mời thành viên");
      addMemberBtn.onclick = () => {
        dialog.close();
        this.directory("invite", active.id);
      };

      const list = node("div", "directory-list", "");
      for (const m of info.members) {
        const row = node("div", "sig-member-row", "");
        const label = node("span", "", m.name + (m.admin ? " · Quản trị" : "") + (m.isMe ? " (Bạn)" : ""));
        row.append(label);
        if (!m.isMe) {
          const roleBtn = node("button", "", m.admin ? "Hạ quyền" : "Quản trị");
          roleBtn.onclick = async () => {
            roleBtn.disabled = true;
            try {
              await this.call(m.admin ? "waGroupDemote" : "waGroupPromote", { id: active.id, detail: { member: m.id } });
              m.admin = !m.admin;
              label.textContent = m.name + (m.admin ? " · Quản trị" : "");
              roleBtn.textContent = m.admin ? "Hạ quyền" : "Quản trị";
              status.textContent = "Đã cập nhật quyền cho " + m.name;
            } catch (e) { status.textContent = String(e); }
            finally { roleBtn.disabled = false; }
          };
          const kick = node("button", "", "Xóa");
          kick.onclick = async () => {
            kick.disabled = true;
            try {
              await this.call("waGroupRemove", { id: active.id, detail: { member: m.id } });
              row.remove();
              status.textContent = "Đã xóa " + m.name;
            } catch (e) { status.textContent = String(e); kick.disabled = false; }
          };
          row.append(roleBtn, kick);
        }
        list.append(row);
      }

      const leave = node("button", "clear-history", "Rời khỏi nhóm");
      leave.onclick = async () => {
        leave.disabled = true;
        try {
          await this.call("waGroupLeave", { id: active.id });
          dialog.close();
          void this.refresh(false);
        } catch (e) { status.textContent = String(e); leave.disabled = false; }
      };

      content.append(renameRow, inviteBtn, addMemberBtn, node("strong", "", "Thành viên (" + info.members.length + ")"), list, leave, status);
    } catch (e) { status.textContent = String(e); }
  }

  private telegramForward(id: string, ids: string[]) {
    if (ids.length > 100) { this.error("Chọn tối đa 100 tin mỗi lần."); return; }
    const {dialog,content} = this.telegramDialog("Chuyển tiếp " + ids.length + " tin đến…");
    const search = node("input","","");
    search.type = "search";
    search.placeholder = "Tìm hội thoại…";
    const dropAuthor = node("input", "", "") as HTMLInputElement;
    dropAuthor.type = "checkbox";
    const dropCaption = node("input", "", "") as HTMLInputElement;
    dropCaption.type = "checkbox";
    const silentFwd = node("input", "", "") as HTMLInputElement;
    silentFwd.type = "checkbox";
    const optsWrap = node("div", "sig-poll-inputs", "");
    if (this.platform === "telegram") {
      const l1 = node("label", "sig-check", ""); l1.append(dropAuthor, " Ẩn tên người gửi (Nicegram)");
      const l2 = node("label", "sig-check", ""); l2.append(dropCaption, " Ẩn chú thích ảnh/video");
      const l3 = node("label", "sig-check", ""); l3.append(silentFwd, " Chuyển tiếp im lặng");
      optsWrap.append(l1, l2, l3);
    }
    const results = node("div","tg-dialog-results","");
    const sendTo = async (targetId: string, btn: HTMLButtonElement) => {
      btn.disabled = true;
      try {
        if (this.platform === "telegram") {
          await this.call("tgForward",{id,detail:{ids,target:targetId,dropAuthor:dropAuthor.checked,dropCaption:dropCaption.checked,silent:silentFwd.checked}});
        } else {
          for (const key of ids) {
            const msg = this.messages.find(m => this.msgIdOf(m) === key || String(m.ts) === key);
            const body = msg?.text?.trim() || "[Tệp đính kèm]";
            await this.call("forward",{id:targetId,text:body});
          }
        }
        dialog.close();
        this.clearTelegramSelection();
        this.renderMessages(false,false,this.messages.length);
        await this.refresh(false);
      } catch(e) { this.error(e); }
      finally { btn.disabled = false; }
    };
    const renderTargets = () => {
      const q = search.value.trim().toLowerCase();
      results.replaceChildren();
      const rows = this.threads.filter(t => !q || t.name.toLowerCase().includes(q));
      if (!rows.length) { results.textContent = "Không có hội thoại phù hợp."; return; }
      for (const row of rows) {
        const b = node("button","",row.name);
        b.onclick = () => void sendTo(row.id, b);
        results.append(b);
      }
    };
    search.oninput = renderTargets;
    renderTargets();
    const clear = node("button","","Bỏ chọn");
    clear.onclick = () => {
      dialog.close();
      this.clearTelegramSelection();
      this.renderMessages(false,false,this.messages.length);
    };
    content.append(search, ...(this.platform === "telegram" ? [optsWrap] : []), results, clear);
    search.focus();
  }

  private async telegramTranslate(id: string, mid: string, lang: string) {
    const { dialog, content } = this.telegramDialog("Dịch tin nhắn (" + lang.toUpperCase() + ")");
    const box = node("p", "", "Đang dịch bằng Telegram MTProto…");
    content.append(box);
    try {
      const text = await this.call<string>("tgTranslate", { id, detail: { mid, lang } });
      if (!dialog.open) return;
      box.textContent = text || "Không có nội dung dịch.";
      const copy = node("button", "primary", "Sao chép bản dịch");
      copy.onclick = () => { void navigator.clipboard.writeText(text || ""); dialog.close(); };
      content.append(copy);
    } catch (e) { box.textContent = String(e); }
  }

  private telegramGlobalSearch() {
    const { dialog, content } = this.telegramDialog("Tìm kiếm toàn bộ Telegram");
    const input = node("input", "", "") as HTMLInputElement;
    input.type = "search";
    input.placeholder = "Nhập từ khóa tìm trên tất cả hội thoại…";
    const go = node("button", "primary", "Tìm");
    const results = node("div", "tg-dialog-results", "");
    const run = async () => {
      const q = input.value.trim();
      if (!q) return;
      go.disabled = true;
      results.replaceChildren(node("p", "", "Đang tìm trên máy chủ Telegram…"));
      try {
        const rows = await this.call<{chatId:string;bareId:string;chatName:string;mid:string;text:string;ts:number}[]>("tgSearchGlobal", { text: q });
        if (!dialog.open) return;
        results.replaceChildren();
        if (!rows?.length) { results.append(node("p", "", "Không tìm thấy kết quả nào.")); return; }
        for (const r of rows) {
          const btn = node("button", "", "");
          btn.append(node("strong", "", r.chatName + " · " + this.day(r.ts) + " " + this.clock(r.ts)), node("div", "", r.text.slice(0, 140)));
          btn.onclick = () => {
            dialog.close();
            const match = this.threads.find(t => t.id === r.chatId || t.id.endsWith(":" + r.bareId) || t.id === r.bareId);
            if (match) void this.jumpTelegram(match.id, r.mid);
            else this.error("Mở hội thoại " + r.chatName + " trước khi nhảy tới tin #" + r.mid);
          };
          results.append(btn);
        }
      } catch (e) { results.replaceChildren(node("p", "", String(e))); }
      finally { go.disabled = false; }
    };
    go.onclick = () => void run();
    input.onkeydown = e => { if (e.key === "Enter") { e.preventDefault(); void run(); } };
    const row = node("div", "sig-inline-row", "");
    row.append(input, go);
    content.append(row, results);
    input.focus();
  }

  private async telegramOpenSaved() {
    try {
      const me = await this.call<{id:string;name:string;bareId:string}>("tgSaved");
      if (!me?.id) return;
      const existing = this.threads.find(t => t.id === me.id || t.id.endsWith(":" + me.bareId));
      if (existing) { this.open(existing.id); return; }
      await this.refresh(true);
      const after = this.threads.find(t => t.id === me.id || t.id.endsWith(":" + me.bareId));
      if (after) this.open(after.id);
      else this.error("Chưa thấy mục Tin nhắn đã lưu trong danh sách hội thoại.");
    } catch (e) { this.error(e); }
  }

  private telegramCreatePoll() {
    const id = this.current;
    if (!id) return;
    const { dialog, content } = this.telegramDialog("Tạo Bình chọn / Quiz Telegram");
    const qInput = node("input", "", "") as HTMLInputElement;
    qInput.placeholder = "Câu hỏi…";
    const optsWrap = node("div", "sig-poll-inputs", "");
    const inputs: HTMLInputElement[] = [];
    const addOpt = (ph: string) => {
      const inp = node("input", "", "") as HTMLInputElement;
      inp.placeholder = ph;
      inputs.push(inp);
      optsWrap.append(inp);
    };
    addOpt("Đáp án 1");
    addOpt("Đáp án 2");
    addOpt("Đáp án 3 (tùy chọn)");
    const addMore = node("button", "", "+ Thêm đáp án");
    addMore.type = "button";
    addMore.onclick = () => { if (inputs.length < 10) addOpt("Đáp án " + (inputs.length + 1)); };
    const multi = node("input", "", "") as HTMLInputElement; multi.type = "checkbox";
    const lMulti = node("label", "sig-check", ""); lMulti.append(multi, " Chọn nhiều đáp án");
    const pub = node("input", "", "") as HTMLInputElement; pub.type = "checkbox";
    const lPub = node("label", "sig-check", ""); lPub.append(pub, " Hiện tên người bình chọn");
    const quiz = node("input", "", "") as HTMLInputElement; quiz.type = "checkbox";
    const lQuiz = node("label", "sig-check", ""); lQuiz.append(quiz, " Chế độ Quiz (đáp án 1 là đáp án đúng)");
    const submit = node("button", "primary", "Gửi bình chọn");
    const status = node("p", "", "");
    submit.onclick = async () => {
      const question = qInput.value.trim();
      const options = inputs.map(i => i.value.trim()).filter(Boolean);
      if (!question || options.length < 2) { status.textContent = "Nhập câu hỏi và ít nhất 2 đáp án."; return; }
      submit.disabled = true;
      try {
        await this.call("tgPollCreate", {
          id,
          detail: { question, options, allowMultiple: multi.checked, publicVoters: pub.checked, quiz: quiz.checked, correct: 0 },
        });
        dialog.close();
        void this.refresh(false);
      } catch (e) { status.textContent = String(e); submit.disabled = false; }
    };
    content.append(qInput, optsWrap, addMore, lMulti, lPub, lQuiz, submit, status);
    qInput.focus();
  }

  private async telegramSavedGifs() {
    const id = this.current;
    if (!id) return;
    const { dialog, content } = this.telegramDialog("GIF đã lưu");
    const status = node("p", "", "Đang tải GIF đã lưu…");
    content.append(status);
    try {
      const gifs = await this.call<{docId:string;accessHash:string;fileRef:string;name:string;size:number}[]>("tgSavedGifs");
      if (!dialog.open) return;
      if (!gifs?.length) { status.textContent = "Chưa có GIF nào đã lưu."; return; }
      status.remove();
      const list = node("div", "tg-dialog-results", "");
      for (const g of gifs) {
        const btn = node("button", "", "GIF · " + g.name + " (" + Math.max(1, Math.round(g.size / 1024)) + " KB)");
        btn.onclick = async () => {
          btn.disabled = true;
          try {
            await this.call("tgSendGif", { id, detail: { docId: g.docId, accessHash: g.accessHash, fileRef: g.fileRef } });
            dialog.close();
            void this.refresh(false);
          } catch (e) { this.error(e); btn.disabled = false; }
        };
        list.append(btn);
      }
      content.append(list);
    } catch (e) { status.textContent = String(e); }
  }

  private async telegramScheduled() {
    const id = this.current;
    if (!id) return;
    const { dialog, content } = this.telegramDialog("Tin nhắn hẹn giờ");
    const status = node("p", "", "Đang tải danh sách hẹn giờ…");
    content.append(status);
    try {
      const rows = await this.call<{mid:string;text:string;ts:number}[]>("tgScheduled", { id });
      if (!dialog.open) return;
      if (!rows?.length) { status.textContent = "Không có tin nhắn hẹn giờ nào. Dùng 'Tùy chọn gửi' để hẹn giờ."; return; }
      status.remove();
      for (const r of rows) {
        const row = node("div", "sig-member-row", "");
        const info = node("span", "", this.day(r.ts) + " " + this.clock(r.ts) + " · " + r.text.slice(0, 60));
        const sendNow = node("button", "", "Gửi ngay");
        const del = node("button", "", "Hủy");
        sendNow.onclick = async () => {
          sendNow.disabled = true;
          try { await this.call("tgScheduledSendNow", { id, detail: { mid: r.mid } }); row.remove(); void this.refresh(false); }
          catch (e) { this.error(e); sendNow.disabled = false; }
        };
        del.onclick = async () => {
          del.disabled = true;
          try { await this.call("tgScheduledDelete", { id, detail: { mid: r.mid } }); row.remove(); }
          catch (e) { this.error(e); del.disabled = false; }
        };
        row.append(info, sendNow, del);
        content.append(row);
      }
    } catch (e) { status.textContent = String(e); }
  }

  private async telegramStories() {
    const { dialog, content } = this.telegramDialog("Stories Telegram");
    const status = node("p", "", "Đang tải Stories…");
    content.append(status);
    try {
      const rows = await this.call<{id:number;name:string;ts:number;viewed:boolean;caption:string}[]>("tgStories");
      if (!dialog.open) return;
      if (!rows?.length) { status.textContent = "Chưa có Story nào từ danh bạ/kênh."; return; }
      status.remove();
      for (const st of rows) {
        const card = node("div", "sig-story" + (st.viewed ? " viewed" : ""), "");
        card.append(node("strong", "", st.name + (st.viewed ? " · Đã xem" : " · Mới")), node("p", "", st.caption), node("small", "", this.day(st.ts) + " " + this.clock(st.ts)));
        content.append(card);
      }
    } catch (e) { status.textContent = String(e); }
  }

  private async telegramSessionsAndTtl() {
    const id = this.current;
    const { dialog, content } = this.telegramDialog("Nicegram · Peer ID, Tự hủy & Phiên đăng nhập");
    const status = node("p", "", "Đang tải thông tin…");
    content.append(status);
    try {
      const [meta, sessions] = await Promise.all([
        id ? this.call<{id:string;peerId:string;name:string;username?:string;phone?:string;bot:boolean;verified:boolean;scam:boolean;fake:boolean}>("tgPeerMeta", { id }).catch(() => null) : Promise.resolve(null),
        this.call<{hash:string;current:boolean;device:string;platform:string;system:string;app:string;ip:string;country:string;active:number}[]>("tgSessions").catch(() => []),
      ]);
      if (!dialog.open) return;
      status.textContent = "";
      if (meta) {
        const badges = [meta.verified ? "Đã xác minh" : "", meta.bot ? "Bot" : "", meta.scam ? "Cảnh báo lừa đảo" : "", meta.fake ? "Giả mạo" : ""].filter(Boolean).join(" · ");
        const metaCard = node("div", "sig-story viewed", "");
        metaCard.append(
          node("strong", "", meta.name + (badges ? " · " + badges : "")),
          node("p", "", "ID: " + meta.id + (meta.username ? " · @" + meta.username : "") + (meta.phone ? " · +" + meta.phone : "")),
        );
        const copyId = node("button", "", "Sao chép ID (" + meta.id + ")");
        copyId.onclick = () => { void navigator.clipboard.writeText(meta.id); status.textContent = "Đã sao chép ID: " + meta.id; };
        metaCard.append(copyId);
        content.append(metaCard);
      }
      if (id) {
        const ttlRow = node("div", "sig-inline-row", "");
        const sel = document.createElement("select");
        for (const [sec, label] of [[0, "Tắt tự hủy tin nhắn"], [86400, "Tự hủy sau 1 ngày"], [604800, "Tự hủy sau 1 tuần"], [2678400, "Tự hủy sau 1 tháng"]] as const) {
          const o = document.createElement("option");
          o.value = String(sec);
          o.textContent = label;
          sel.append(o);
        }
        const applyTtl = node("button", "primary", "Áp dụng TTL");
        applyTtl.onclick = async () => {
          applyTtl.disabled = true;
          try {
            await this.call("tgTtl", { id, detail: { seconds: Number(sel.value) } });
            status.textContent = "Đã cập nhật thời gian tự hủy cho hội thoại.";
          } catch (e) { status.textContent = String(e); }
          finally { applyTtl.disabled = false; }
        };
        ttlRow.append(sel, applyTtl);
        content.append(ttlRow);
      }
      if (sessions?.length) {
        content.append(node("strong", "", "Phiên đang hoạt động (" + sessions.length + ")"));
        const list = node("div", "directory-list", "");
        for (const s of sessions) {
          const row = node("div", "sig-member-row", "");
          row.append(node("span", "", (s.current ? "● " : "") + s.device + " (" + s.app + ") · " + s.country + " · " + s.ip));
          if (!s.current) {
            const kill = node("button", "", "Đăng xuất");
            kill.onclick = async () => {
              kill.disabled = true;
              try { await this.call("tgSessionKill", { detail: { hash: s.hash } }); row.remove(); status.textContent = "Đã đá phiên " + s.device; }
              catch (e) { status.textContent = String(e); kill.disabled = false; }
            };
            row.append(kill);
          }
          list.append(row);
        }
        content.append(list);
      }
    } catch (e) { status.textContent = String(e); }
  }

  private clearTelegramSelection() {
    this.telegramSelection = undefined;
    this.lastSelectedId = undefined;
    const transfer = this.get(".tg-transfer-selection");
    const del = this.get(".tg-delete-selection");
    const cancel = this.get(".tg-cancel-selection");
    if (transfer) transfer.hidden = true;
    if (del) del.hidden = true;
    if (cancel) cancel.hidden = true;
  }

  private inTelegramFolder(thread: Thread, folder: TelegramFolder) {
    if (folder.exclude?.includes(thread.id)) return false;
    if (folder.include?.includes(thread.id) || folder.pinned?.includes(thread.id)) return true;
    if (folder.excludeMuted && thread.muted || folder.excludeRead && !thread.unread && !thread.unreadMark ||
        folder.excludeArchived && thread.archived) return false;
    return !!(thread.kind === "group" ? folder.groups : thread.kind === "channel" ? folder.channels :
      thread.bot ? folder.bots : thread.contact ? folder.contacts : folder.nonContacts);
  }

  private async telegramFolders() {
    const {dialog,content} = this.telegramDialog("Thư mục Telegram");
    const results = node("div","tg-dialog-results","Đang tải…");
    content.append(results);
    try {
      const folders = await this.call<TelegramFolder[]>("tgFolders");
      if (!dialog.open) return;
      results.textContent = folders.length ? "" : "Chưa có thư mục trên Telegram.";
      for (const folder of folders) {
        const button = node("button","",folder.name);
        button.onclick = () => {
          this.telegramFolder = folder;
          this.filter = "all";
          this.get<HTMLInputElement>(".z-search input").value = "";
          for (const chip of this.root.querySelectorAll(".z-chips button[data-filter]")) {
            chip.classList.remove("on");
            chip.setAttribute("aria-pressed", "false");
          }
          this.list();
          dialog.close();
        };
        results.append(button);
      }
    } catch(e) { results.textContent = String(e); }
  }

  private async telegramTopics(id: string) {
    const {dialog,content} = this.telegramDialog("Chủ đề");
    const result = node("div","tg-dialog-results","Đang tải…");
    content.append(result);
    try {
      const topics = await this.call<{id:number;name:string;closed:boolean}[]>("tgTopics",{id});
      if (!dialog.open) return;
      result.textContent = topics.length ? "" : "Chưa có chủ đề.";
      for (const topic of topics) {
        const button = node("button","",topic.name);
        button.onclick = () => {
          dialog.close();
          void this.telegramThread(id,String(topic.id),topic.name,false,topic.closed);
        };
        result.append(button);
      }
    } catch(e) { result.textContent = String(e); }
  }

  private async telegramThread(id: string, mid: string, title: string, discussion: boolean, closed = false) {
    const {dialog,content} = this.telegramDialog(title);
    const rows = node("div","tg-dialog-results","");
    const status = node("p","","");
    const form = node("form","","");
    const input = node("input","","");
    input.placeholder = "Nhập nội dung";
    input.required = true;
    const send = node("button","","Gửi");
    form.append(input,send);
    form.hidden = true;
    content.append(rows,status,form);
    const load = async () => {
      status.textContent = "Đang tải…";
      try {
        const result = await this.call<{text:string;sender:string;ts:number}[]>("tgThread",{id,detail:{mid,discussion}});
        if (!dialog.open) return;
        rows.replaceChildren();
        for (const row of result) {
          const item = node("article","","");
          item.append(node("small","",row.sender + " · " + this.clock(row.ts)),node("p","",row.text || "Tệp đính kèm"));
          rows.append(item);
        }
        rows.scrollTop = rows.scrollHeight;
        status.textContent = result.length ? "" : "Chưa có tin nhắn.";
        form.hidden = closed;
      } catch(e) { status.textContent = String(e); }
    };
    form.onsubmit = async event => {
      event.preventDefault();
      if (!input.value.trim()) return;
      send.disabled = true;
      try {
        await this.call("tgThreadSend",{id,text:input.value,detail:{mid,discussion}});
        input.value = "";
        await load();
      } catch(e) { status.textContent = String(e); }
      finally { send.disabled = false; }
    };
    await load();
  }

  private telegramInline(username = "", initialQuery = "") {
    const id = this.current;
    const {dialog,content} = this.telegramDialog("Tìm bằng inline bot");
    const form = node("form","","");
    const bot = node("input","","");
    bot.placeholder = "@tên_bot";
    bot.value = username;
    bot.required = true;
    const query = node("input","","");
    query.placeholder = "Nội dung tìm";
    query.value = initialQuery;
    const search = node("button","","Tìm");
    const results = node("div","tg-dialog-results","");
    form.append(bot,query,search);
    content.append(form,results);
    form.onsubmit = async event => {
      event.preventDefault();
      search.disabled = true;
      results.textContent = "Đang tìm…";
      try {
        const response = await this.call<{query:string;rows:{id:string;title?:string;description?:string;type:string}[]}>(
          "tgInlineQuery",{id,text:query.value,detail:{bot:bot.value}});
        if (!dialog.open) return;
        results.textContent = response.rows.length ? "" : "Không có kết quả.";
        for (const row of response.rows) {
          const button = node("button","",(row.title || row.description || row.type));
          button.onclick = async () => {
            button.disabled = true;
            try {
              await this.call("tgInlineSend",{id,detail:{query:response.query,result:row.id}});
              dialog.close();
              await this.refresh(false);
            } catch(e) { this.error(e); }
            finally { button.disabled = false; }
          };
          results.append(button);
        }
      } catch(e) { results.textContent = String(e); }
      finally { search.disabled = false; }
    };
  }

  private telegramSendOptions() {
    const {dialog,content} = this.telegramDialog("Tùy chọn gửi");
    const silent = node("button","","Gửi im lặng");
    silent.onclick = () => { dialog.close(); void this.send(false,{silent:true}); };
    const form = node("form","","");
    const schedule = node("input","","");
    schedule.type = "datetime-local";
    schedule.required = true;
    schedule.setAttribute("aria-label","Giờ gửi");
    const submit = node("button","","Hẹn giờ");
    const note = node("p","","");
    form.append(schedule,submit,note);
    content.append(silent,form);
    form.onsubmit = event => {
      event.preventDefault();
      const time = new Date(schedule.value).getTime();
      if (!Number.isFinite(time) || time <= Date.now()) { note.textContent = "Chọn thời điểm trong tương lai."; return; }
      dialog.close();
      void this.send(false,{schedule:Math.floor(time/1000)});
    };
  }

  private telegramBlobLimit = 2 * 1024 * 1024;

  private async sendTelegramBlob(id: string, blob: Blob, options: object = {}) {
    if (!blob.size || blob.size > this.telegramBlobLimit) throw Error("Media phải từ 1 byte đến 2 MiB.");
    const encoded = await new Promise<string>((resolve,reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result).split(",",2)[1]);
      reader.onerror = () => reject(reader.error);
      reader.readAsDataURL(blob);
    });
    const reply = this.current === id ? this.replyTarget : undefined;
    await this.call("tgInlineFile",{id,detail:{mime:blob.type.split(";")[0],base64:encoded,mid:reply?.mid,...options}});
    if (reply && reply === this.replyTarget) this.setReply();
    await this.refresh(false);
  }

  private confirmTelegramPhoto(file: File) {
    if (!file.size || file.size > this.telegramBlobLimit) {
      this.error("Ảnh dán tối đa 2 MiB. Dùng nút Gửi tệp để gửi ảnh lớn hơn.");
      return;
    }
    const id = this.current;
    const {dialog,content} = this.telegramDialog("Gửi ảnh");
    const url = URL.createObjectURL(file);
    const preview = node("img","","");
    preview.alt = "Ảnh để gửi";
    preview.src = url;
    dialog.addEventListener("close",() => URL.revokeObjectURL(url),{once:true});
    const send = node("button","","Gửi");
    send.onclick = async () => {
      send.disabled = true;
      try {
        await this.sendTelegramBlob(id,file);
        dialog.close();
      } catch (e) { this.error(e); }
      finally { send.disabled = false; }
    };
    content.append(preview,send);
  }

  private telegramRecord() {
    const id = this.current;
    const {dialog,content} = this.telegramDialog("Ghi âm hoặc video");
    const audio = node("button","","Ghi âm");
    const video = node("button","","Quay video");
    const stop = node("button","","Dừng");
    const send = node("button","","Gửi");
    const status = node("p","","Tối đa 30 giây");
    stop.hidden = send.hidden = true;
    content.append(audio,video,stop,status,send);
    let stream: MediaStream | undefined;
    let recorder: MediaRecorder | undefined;
    let recording: Blob | undefined;
    let duration = 0, dimension = 0, timeout = 0;
    const clear = () => {
      clearTimeout(timeout);
      stream?.getTracks().forEach(track => track.stop());
      stream = undefined;
    };
    dialog.addEventListener("close",() => {
      if (recorder?.state === "recording") recorder.stop();
      clear();
    },{once:true});
    stop.onclick = () => { if (recorder?.state === "recording") recorder.stop(); };
    const start = async (camera: boolean) => {
      audio.disabled = video.disabled = true;
      try {
        const formats = camera ? ["video/mp4"] : ["audio/ogg;codecs=opus","audio/mp4"];
        const mimeType = formats.find(format => window.MediaRecorder?.isTypeSupported(format));
        if (!mimeType) throw Error("WebView chưa hỗ trợ định dạng ghi Telegram.");
        stream = await navigator.mediaDevices.getUserMedia({
          audio:true, video:camera ? {width:{ideal:240,max:360},height:{ideal:240,max:360},aspectRatio:{exact:1},frameRate:{max:20}} : false,
        });
        if (!dialog.open) { clear(); return; }
        const settings = stream.getVideoTracks()[0]?.getSettings();
        dimension = settings?.width || 0;
        if (camera && (!dimension || dimension !== settings.height)) throw Error("Camera không hỗ trợ khung hình vuông.");
        recorder = new MediaRecorder(stream,{mimeType,audioBitsPerSecond:32000,videoBitsPerSecond:350000});
        const chunks: Blob[] = [];
        let size = 0;
        const started = performance.now();
        recorder.ondataavailable = event => {
          size += event.data.size;
          if (size <= this.telegramBlobLimit) chunks.push(event.data);
          else if (recorder?.state === "recording") recorder.stop();
        };
        recorder.onerror = () => { status.textContent = "Không ghi được media."; clear(); };
        recorder.onstop = () => {
          clear();
          stop.hidden = true;
          if (!dialog.open) return;
          duration = Math.max(1,Math.round((performance.now() - started) / 1000));
          if (!size || size > this.telegramBlobLimit) status.textContent = "Bản ghi vượt giới hạn hoặc trống.";
          else {
            recording = new Blob(chunks,{type:mimeType});
            status.textContent = "Đã ghi " + duration + " giây";
            send.hidden = false;
          }
          audio.disabled = video.disabled = false;
        };
        recording = undefined;
        send.hidden = true;
        recorder.start(500);
        timeout = window.setTimeout(() => stop.click(),30000);
        status.textContent = camera ? "Đang quay…" : "Đang ghi âm…";
        stop.hidden = false;
      } catch(e) {
        clear();
        status.textContent = String(e);
        audio.disabled = video.disabled = false;
      }
    };
    audio.onclick = () => void start(false);
    video.onclick = () => void start(true);
    send.onclick = async () => {
      if (!recording) return;
      send.disabled = true;
      try {
        await this.sendTelegramBlob(id,recording,{duration,dimension});
        dialog.close();
      } catch(e) { status.textContent = String(e); }
      finally { send.disabled = false; }
    };
  }

  private enterChat(person: Person, group=false) {
    if (!this.threads.some(t => t.id === person.id)) {
      this.threads.unshift({...person, group, pinned:false, unread:0, last:"", lastTs:0});
    }
    this.get<HTMLInputElement>(".z-search input").value = "";
    this.get<HTMLButtonElement>('[data-filter="all"]').click();
    this.open(person.id);
  }

  private async choosePerson(person: Person, dialog: { readonly open: boolean; close(): void }) {
    let target = person;
    if (!this.threads.some(t => t.id === person.id)) {
      if (this.platform === "telegram") {
        dialog.close();
        this.firstTelegramMessage(person);
        return;
      }
      if (this.platform === "whatsapp") target = await this.call<Person>("newPeer",{text:person.id});
    }
    if (!dialog.open) return;
    dialog.close();
    this.enterChat(target);
  }

  private firstTelegramMessage(person: Person) {
    const {dialog,content} = this.telegramDialog("Nhắn cho " + (person.name || person.username || person.id));
    if (person.username) content.append(node("p","","@"+person.username));
    const input = node("textarea","","");
    input.placeholder = "Tin nhắn đầu tiên";
    const send = node("button","","Gửi");
    const status = node("p","edit-error","");
    send.onclick = async () => {
      if (!input.value.trim()) return;
      send.disabled = true;
      try {
        await this.call("tgIntro",{id:person.id,text:input.value});
        dialog.close();
        this.syncInfo("Đã gửi tin nhắn cho " + (person.name || person.username));
        await this.refresh(true);
        if (this.threads.some(t => t.id === person.id)) this.enterChat(person);
      } catch(e) { status.textContent = String(e); send.disabled = false; }
    };
    content.append(input,send,status);
    input.focus();
  }

  private newPerson() {
    const {dialog,content} = this.telegramDialog("Nhắn tin mới");
    const form = node("form","","");
    const input = node("input","","");
    const wa = this.platform === "whatsapp";
    input.placeholder = wa ? "Số quốc tế, ví dụ +849…" : this.platform === "telegram" ? "@username" : "username.12 hoặc +849…";
    input.required = true;
    const submit = node("button","",wa ? "Mở chat" : "Tìm");
    const out = node("div","directory-list","");
    form.append(input,submit);
    form.onsubmit = async e => {
      e.preventDefault();
      submit.disabled = true;
      out.textContent = "Đang tìm…";
      try {
        const value = input.value.trim();
        const text = wa || value.startsWith("+") ? value.replace(/[ ()-]/g,"") : value;
        if (wa && !/^\+?[1-9]\d{6,14}$/.test(text)) throw Error("Nhập số có mã nước, ví dụ +849…");
        const person = await this.call<Person|null>("newPeer",{text});
        if (!dialog.open) return;
        if (!person) { out.textContent = "Không tìm thấy tài khoản."; return; }
        if (wa) { dialog.close(); this.enterChat(person); return; }
        const chat = node("button","", "Nhắn cho " + (person.name || person.username || person.id));
        chat.onclick = () => void this.choosePerson(person,dialog).catch(this.error);
        out.replaceChildren(chat);
        if (this.platform==="telegram" && !this.threads.some(t=>t.id===person.id && t.contact)) {
          const add = node("button","","Lưu vào danh bạ Telegram");
          add.onclick = async () => {
            add.disabled=true;
            try {
              await this.call("tgAddContact",{id:person.id,text:person.name || person.username || text});
              add.textContent="Đã lưu liên hệ";
            } catch(e) { add.disabled=false; add.textContent="Thử lưu lại"; out.append(node("p","edit-error",String(e))); }
          };
          out.append(add);
        }
      } catch(e) { out.textContent = String(e); }
      finally { submit.disabled = false; }
    };
    const people = node("button","","Chọn từ danh bạ");
    people.onclick = () => { dialog.close(); this.directory(); };
    content.append(form,out,people);
    input.focus();
  }

  private directoryPanel(title = "Danh bạ", trigger = this.get(".z-people")) {
    this.closeDirectory?.();
    const layout = this.get(".z-layout");
    const panel = node("section", "zt-panel z-directory-panel", "");
    panel.setAttribute("aria-label", title);
    const header = node("header", "zt-nav", "");
    const content = node("div", "zt-body", "");
    const dismiss = node("button", "zt-button", "Đóng");
    dismiss.type = "button";
    const close = () => {
      if (!panel.isConnected) return;
      panel.remove();
      layout.classList.remove("zt-layout", "zt-expanded");
      trigger.setAttribute("aria-expanded", "false");
      this.closeDirectory = undefined;
    };
    const dismissAndFocus = () => {
      close();
      trigger.focus();
    };
    dismiss.onclick = dismissAndFocus;
    panel.onkeydown = event => {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      dismissAndFocus();
    };
    header.append(node("strong", "", title), dismiss);
    panel.append(header, content);
    layout.append(panel);
    layout.classList.add("zt-layout", "zt-expanded");
    trigger.setAttribute("aria-expanded", "true");
    this.closeDirectory = close;
    return { dialog: { get open() { return panel.isConnected; }, close }, content };
  }

  private directory(mode: "chat"|"create"|"invite"|"groups"="chat", groupId="") {
    const {dialog,content} = mode === "chat"
      ? this.directoryPanel()
      : this.telegramDialog({create:"Tạo nhóm",invite:"Mời thành viên",groups:"Nhóm của bạn"}[mode]);
    const multi = mode==="create" || mode==="invite";
    const title = node("input","","");
    title.placeholder = "Tên nhóm";
    if (mode==="create") content.append(title);
    const filter = node("input","","");
    filter.type = "search";
    filter.placeholder = mode==="groups" ? "Tìm nhóm" : this.platform==="telegram" ? "Tìm tên hoặc @username" : "Tìm tên hoặc số điện thoại";
    const status = node("p","","");
    filter.setAttribute("aria-label", filter.placeholder);
    status.setAttribute("role","status");
    const list = node("div","directory-list","");
    const scroll = mode === "chat" ? content : list;
    const selected = new Set<string>();
    const submit = node("button","","");
    const people = new Map<string,Person>();
    const addThreads = (threads: Thread[]) => {
      for (const t of threads) {
        if (t.id.startsWith("export:") || t.kind==="channel" || t.bot || !!t.group !== (mode==="groups")) continue;
        people.set(t.id,t);
      }
    };
    addThreads(this.threads);
    const update = () => {
      submit.textContent = (mode==="invite"?"Mời":"Tạo nhóm")+" ("+selected.size+")";
      submit.disabled = !selected.size || (mode==="create" && !title.value.trim());
    };
    const normalize = (s:string) => s.normalize("NFD").replace(/[\u0300-\u036f]/g,"").toLowerCase().replaceAll("đ","d");
    const draw = () => {
      const query = normalize(filter.value.trim().replace(/^@/,""));
      const rows = Array.from(people.values()).filter(p => !query || normalize([p.name,p.username,p.phone,this.platform==="whatsapp"?p.id.split("@")[0]:""].join(" ")).includes(query));
      list.replaceChildren();
      scroll.scrollTop = 0;
      scroll.onscroll = null;
      if (!rows.length) list.textContent = "Chưa có kết quả.";
      const showAll = node("button", mode === "chat" ? "zt-button wide" : "", "Hiện tất cả");
      showAll.type = "button";
      let start = 0;
      const more = (end: number) => {
        showAll.remove();
        for (const p of rows.slice(start, end)) {
          const button = node("button",mode === "chat" ? "zt-button wide" : "",p.name || p.username || p.id);
          if (p.username) button.append(node("small",""," @"+p.username));
          if (this.platform==="whatsapp" && p.id.endsWith("@s.whatsapp.net") && !p.name?.startsWith("+"))
            button.append(node("small",""," +"+p.id.split("@")[0]));
          if (multi) button.setAttribute("aria-pressed", String(selected.has(p.id)));
          button.onclick = () => {
            if (!multi) { void this.choosePerson(p,dialog).catch(e => status.textContent=String(e)); return; }
            if (selected.has(p.id)) selected.delete(p.id); else selected.add(p.id);
            button.setAttribute("aria-pressed",String(selected.has(p.id)));
            update();
          };
          list.append(button);
        }
        start = Math.min(end, rows.length);
        if (start < rows.length) list.append(showAll);
        else scroll.onscroll = null;
      };
      showAll.onclick = () => more(rows.length);
      scroll.onscroll = () => {
        if (scroll.scrollHeight - scroll.scrollTop - scroll.clientHeight <= 64) more(start + 50);
      };
      more(50);
    };
    filter.oninput=draw;
    content.append(filter,status,list);
    if (multi) {
      title.oninput=update;
      update();
      submit.onclick=async()=>{
        const items=[...selected];
        submit.disabled=true;
        try {
          const result=await this.call<Person & {added?:number}>(mode==="create"?"waCreate":"waInvite",{id:groupId,text:title.value.trim(),detail:{items}});
          if (mode==="invite") {
            status.textContent="Đã thêm "+result.added+"/"+items.length+" thành viên.";
            selected.clear(); draw(); update();
          } else if (dialog.open) { dialog.close(); this.enterChat(result,true); }
        } catch(e) {status.textContent=String(e); update();}
      };
      content.append(submit);
    }
    draw();
    const retry = node("button", mode === "chat" ? "zt-button" : "", "Tải lại danh bạ");
    retry.hidden = true;
    content.append(retry);
    const load = async () => {
      retry.hidden = true;
      status.textContent = "Đang tải danh bạ…";
      try {
        if (this.platform === "signal" || mode === "groups") {
          // Signal's local list includes synced contacts without message history.
          const threads = await this.call<Thread[]>("list");
          if (!dialog.open) return;
          addThreads(threads);
        } else {
          const rows = await this.call<Person[]>("people");
          if (!dialog.open) return;
          for (const p of rows) {
            if (!p.id) continue;
            const existing = people.get(p.id);
            people.set(p.id, {
              ...existing, ...p,
              name: p.name || existing?.name || p.username || p.id,
            });
          }
        }
        status.textContent = people.size ? "" : "Chưa có liên hệ đã đồng bộ.";
        retry.hidden = people.size > 0;
        draw();
      } catch (error) {
        if (!dialog.open) return;
        status.textContent = people.size
          ? "Đang hiện liên hệ từ hội thoại. Không tải được danh bạ: " + String(error)
          : "Không tải được danh bạ: " + String(error);
        retry.hidden = false;
      }
    };
    retry.onclick = () => void load();
    if (mode !== "groups" || !people.size) void load();
    (mode==="create"?title:filter).focus();
  }

  private groupDirectory() {
    const {dialog,content}=this.telegramDialog("Nhóm");
    const active=this.threads.find(t=>t.id===this.current && t.group && !t.id.startsWith("export:"));
    const action=(label:string,run:()=>void)=>{
      const btn=node("button","",label);
      btn.onclick=()=>{dialog.close();run();};
      content.append(btn);
    };
    action("Nhóm của bạn",()=>this.directory("groups"));
    if (this.platform==="signal") {
      action("Tạo nhóm mới", () => this.signalGroupCreateDialog());
      action("Tham gia nhóm bằng liên kết", () => this.signalGroupJoinDialog());
      if (active) {
        action("Thành viên & quản lý · " + active.name, () => void this.signalGroupManageDialog(active));
        const link = node("button","","Sao chép liên kết mời · "+active.name);
        const info = node("p","","");
        info.setAttribute("role","status");
        link.onclick = async () => {
          link.disabled=true;
          try {
            const url=await this.call<string|null>("signalInviteLink",{id:active.id});
            if (!dialog.open) return;
            if (!url) { info.textContent="Chưa có liên kết mời khả dụng."; return; }
            await navigator.clipboard.writeText(url);
            info.textContent="Đã sao chép liên kết mời.";
          } catch(e) { info.textContent=String(e); }
          finally { link.disabled=false; }
        };
        content.append(link,info);
      }
    } else {
      action(this.platform==="telegram"?"Tạo nhóm/kênh":"Tạo nhóm",()=>{
        if (this.extra) void this.extra.contacts("create").catch(this.error);
        else if (this.platform==="telegram") this.telegramCreate();
        else this.directory("create");
      });
      if (active) action("Mời vào "+active.name,()=>{
        if (this.extra) void this.extra.contacts("invite").catch(this.error);
        else if (this.platform==="telegram") void this.telegramInfo();
        else this.directory("invite",active.id);
      });
      if (this.platform==="whatsapp" && active) {
        action("Thành viên & quản lý · " + active.name, () => void this.waGroupManageDialog(active));
      }
    }
    action(this.platform==="telegram" || this.platform==="whatsapp" ? "Tham gia bằng liên kết" : "Mở liên kết mời bên ngoài",()=>{
      if (this.platform==="telegram") this.telegramJoin();
      else this.joinByLink();
    });
  }

  private joinByLink() {
    const {dialog,content}=this.telegramDialog("Liên kết mời nhóm");
    const input=node("input","","");
    const wa=this.platform==="whatsapp";
    const prefix=wa?"https://chat.whatsapp.com/":this.platform==="signal"?"https://signal.group/#":"https://zalo.me/g/";
    input.placeholder=prefix+"…";
    const submit=node("button","",wa?"Tham gia":"Mở liên kết");
    const status=node("p","","");
    submit.onclick=async()=>{
      const text=input.value.trim();
      if (!text.startsWith(prefix) || text.length===prefix.length) {status.textContent="Cần liên kết bắt đầu bằng "+prefix;return;}
      submit.disabled=true;
      try {
        if (!wa) { await this.bridge("openLink",{text}); dialog.close(); return; }
        const result=await this.call<Person & {pending?:boolean}>("waJoin",{text});
        if (result.pending) {status.textContent="Đã gửi yêu cầu, đang chờ duyệt.";return;}
        if (dialog.open) {dialog.close(); this.enterChat({...result,name:result.name||"Nhóm WhatsApp"},true);}
        void this.syncWaGroups();
      } catch(e) {status.textContent=String(e);submit.disabled=false;}
    };
    content.append(input,submit,status);
    input.focus();
  }

  private telegramCreate() {
    const {dialog,content} = this.telegramDialog("Tạo nhóm hoặc kênh");
    const form = node("form","","");
    const name = node("input","","");
    name.placeholder = "Tên nhóm hoặc kênh";
    name.required = true;
    name.maxLength = 128;
    const kind = node("select","","");
    kind.setAttribute("aria-label","Loại hội thoại");
    kind.add(new Option("Nhóm","group"));
    kind.add(new Option("Kênh","channel"));
    const submit = node("button","","Tạo");
    form.append(name,kind,submit);
    content.append(form);
    form.onsubmit = async event => {
      event.preventDefault();
      submit.disabled = true;
      try {
        await this.call("tgCreateChat",{text:name.value,detail:{group:kind.value === "group"}});
        dialog.close();
        await this.refresh(true);
      } catch(e) { this.error(e); }
      finally { submit.disabled = false; }
    };
    name.focus();
  }

  private async openChatLink(href: string) {
    const target = this.platform === "telegram" && telegramChatTarget(new URL(href));
    if (!target) return this.bridge("openLink", {text:href});
    const {dialog,content} = this.telegramDialog("Nhóm hoặc kênh Telegram");
    const status = node("p","","Đang tìm trên Telegram…");
    const external = node("button","","Mở bên ngoài");
    external.onclick = () => {
      void this.bridge("openLink",{text:href}).then(() => dialog.close()).catch(e => status.textContent = String(e));
    };
    content.append(status,external);
    try {
      const card = await this.call<TelegramLinkCard>("tgResolveLink",{text:target});
      if (!dialog.open) return;
      if (card.direct) {
        dialog.close();
        return this.bridge("openLink",{text:href});
      }
      if (card.joined) return await this.openTelegramMember(card,dialog,status);
      content.querySelector("h3")!.textContent = card.title || "Nhóm hoặc kênh Telegram";
      status.textContent = (card.count != null ? card.count.toLocaleString("vi-VN")+" thành viên · " : "") +
        (target.includes("/+") || target.includes("/joinchat/") ? "Liên kết mời riêng" : target);
      if (card.paid) {
        status.textContent += " · Mở Telegram để xem điều kiện đăng ký.";
        return;
      }
      const join = node("button","tg-confirm-join",card.approval ? "Gửi yêu cầu tham gia" : "Tham gia");
      content.insertBefore(join,external);
      join.onclick = () => void this.joinTelegramTarget(target,dialog,status,join,card.id);
    } catch(e) {
      if (dialog.open) status.textContent = "Không thể mở nhóm. " + String(e);
    }
  }

  private async openTelegramMember(card: TelegramLinkCard, dialog: HTMLDialogElement, status: HTMLElement) {
    if (!dialog.open) return;
    if (card.pending) {
      status.textContent = "Đã gửi yêu cầu. Đang chờ quản trị viên duyệt.";
      return;
    }
    if (!card.id) {
      status.textContent = "Đã tham gia. Đang cập nhật danh sách hội thoại.";
      await this.refresh(true);
      return;
    }
    if (!this.threads.some(t => t.id === card.id)) {
      status.textContent = "Đang tải hội thoại…";
      const rows = await this.call<Thread[]>("list",{detail:true});
      if (!dialog.open) return;
      this.telegramPage(rows);
      // The worker returns the first page, then emits further pages asynchronously.
      const deadline = Date.now()+15000;
      while (dialog.open && Date.now()<deadline && !this.threads.some(t => t.id === card.id))
        await new Promise(resolve => setTimeout(resolve,100));
    }
    if (!dialog.open) return;
    if (!this.threads.some(t => t.id === card.id)) {
      status.textContent = "Chưa tải được hội thoại. Hãy mở lại liên kết sau khi Telegram đồng bộ.";
      return;
    }
    dialog.close();
    this.open(card.id);
  }

  private async joinTelegramTarget(text:string, dialog:HTMLDialogElement, status:HTMLElement,
                                   button:HTMLButtonElement, expected?:string) {
    button.disabled = true;
    status.textContent = "Đang tham gia…";
    try {
      const result = await this.call<TelegramLinkCard>("tgJoin",{text,detail:{expected}});
      button.hidden = true;
      await this.openTelegramMember(result,dialog,status);
    } catch(e) {
      if (dialog.open) status.textContent = String(e);
      button.disabled = false;
    }
  }

  private telegramJoin() {
    const {dialog,content} = this.telegramDialog("Tham gia nhóm hoặc kênh");
    const form = node("form","","");
    const input = node("input","","");
    input.placeholder = "https://t.me/… hoặc @tên";
    input.required = true;
    const submit = node("button","","Tham gia");
    const status = node("p","","");
    form.append(input,submit);
    content.append(form,status);
    form.onsubmit = event => {
      event.preventDefault();
      if (!submit.disabled) void this.joinTelegramTarget(input.value,dialog,status,submit);
    };
    input.focus();
  }

  private muting = new Set<string>();
  private async toggleMute(thread: Thread) {
    const id = thread.id;
    if (this.muting.has(id)) return;
    this.muting.add(id);
    const enabled = !thread.muted;
    const signal = this.platform === "signal";
    try {
      await this.call(signal ? "threadMute" : "mute", {id, detail: signal ? enabled : {enabled}});
      this.threads = this.threads.map(row => row.id === id ? {...row, muted: enabled} : row);
      this.list();
      this.notify();
      await this.refresh(true);
    } finally {
      this.muting.delete(id);
    }
  }

  private async telegramInfo() {
    const thread = this.threads.find(row => row.id === this.current);
    if (!thread) return;
    const trigger = this.get(".tg-info");
    if (trigger.getAttribute("aria-expanded") === "true") {
      this.closeDirectory?.();
      return;
    }
    const {dialog,content} = this.directoryPanel("Thông tin hội thoại", trigger);
    this.infoProfile(content,thread);
    const search = node("button","","Tìm tin nhắn");
    search.onclick = () => { dialog.close(); void this.searchTelegram(); };
    if (!thread.id.startsWith("export:")) content.append(search);
    const signal = this.platform === "signal";
    const wa = this.platform === "whatsapp";
    const action = (label: string, op: string, key: "pinned" | "archived" | "unreadMark", enabled: boolean) => {
      const button = node("button","",label);
      button.onclick = async () => {
        button.disabled = true;
        try {
          await this.call(op,{id:thread.id,detail:signal ? (key === "unreadMark" ? true : enabled) : {enabled}});
          if (key === "unreadMark" && enabled && this.current === thread.id) this.closeTelegramThread();
          thread[key] = enabled;
          dialog.close();
          if (this.platform === "telegram") this.renderTelegramList();
          else this.list();
          await this.refresh(true);
        } catch(e) { this.error(e); }
        finally { button.disabled = false; }
      };
      content.append(button);
    };
    if (!thread.id.startsWith("export:")) {
      action(thread.pinned ? "Bỏ ghim hội thoại" : "Ghim hội thoại", signal ? "threadPin" : "pin", "pinned", !thread.pinned);
      const mute = node("button", "", thread.muted ? "Bật lại thông báo" : "Tắt thông báo");
      mute.onclick = () => {
        dialog.close();
        void this.toggleMute(thread).catch(this.error);
      };
      content.append(mute);
      action(thread.archived ? "Đưa ra khỏi lưu trữ" : "Lưu trữ", signal ? "threadArchive" : wa ? "waArchive" : "tgArchive", "archived", !thread.archived);
      action("Đánh dấu chưa đọc", signal ? "unread" : wa ? "waUnread" : "tgUnread", "unreadMark", true);
    }
    if (wa) {
      if (thread.group && !thread.id.startsWith("export:")) {
        const manage = node("button", "", "Thành viên & quản lý nhóm");
        manage.onclick = () => { dialog.close(); void this.waGroupManageDialog(thread); };
        content.append(manage);
      }
      if (!thread.id.startsWith("export:")) {
        const opts = node("button", "", "Tin nhắn tự hủy & Chặn");
        opts.onclick = () => { dialog.close(); this.waOptionsDialog(); };
        content.append(opts);
      }
      this.sharedItems(content);
      return;
    }
    if (!signal && thread.kind !== "direct") {
      if (thread.forum) {
        const topics = node("button","","Chủ đề");
        topics.onclick = () => { dialog.close(); void this.telegramTopics(thread.id); };
        content.append(topics);
      }
      const invite = node("button","","Mời thành viên");
      invite.onclick = () => {
        const panel = this.telegramDialog("Mời thành viên");
        const form = node("form","","");
        const username = node("input","","");
        username.required = true;
        username.placeholder = "@tên_người_dùng";
        const submit = node("button","","Mời");
        const status = node("p","","");
        form.append(username,submit,status);
        panel.content.append(form);
        form.onsubmit = async event => {
          event.preventDefault();
          submit.disabled = true;
          try {
            await this.call("tgInvite",{id:thread.id,text:username.value});
            panel.dialog.close();
          } catch(e) { status.textContent = String(e); }
          finally { submit.disabled = false; }
        };
      };
      const kick = node("button","","Mời ra khỏi nhóm/kênh");
      kick.onclick = () => {
        const panel = this.telegramDialog("Mời ra khỏi " + thread.name);
        const form = node("form","","");
        const username = node("input","","");
        username.required = true;
        username.placeholder = "@tên_người_dùng";
        const submit = node("button","","Xác nhận mời ra");
        const status = node("p","","");
        form.append(username,submit,status);
        panel.content.append(form);
        form.onsubmit = async event => {
          event.preventDefault();
          submit.disabled = true;
          try {
            await this.call("tgKick",{id:thread.id,text:username.value});
            panel.dialog.close();
          } catch(e) { status.textContent = String(e); }
          finally { submit.disabled = false; }
        };
      };
      content.append(invite,kick);
      const members = node("button","","Xem thành viên");
      members.onclick = async () => {
        members.disabled = true;
        try {
          const names = await this.call<string[]>("tgInfo",{id:thread.id});
          if (!dialog.open) return;
          const list = node("ul","tg-dialog-results","");
          for (const name of names) list.append(node("li","",name));
          members.replaceWith(node("p","",names.length === 30 ? "30 thành viên đầu tiên" : names.length + " thành viên"),list);
        } catch(e) { this.error(e); }
        finally { members.disabled = false; }
      };
      const leave = node("button","","Rời nhóm hoặc kênh");
      leave.onclick = () => {
        dialog.close();
        const confirm = this.telegramDialog("Rời " + thread.name + "?");
        const button = node("button","","Xác nhận rời");
        button.onclick = async () => {
          button.disabled = true;
          try {
            await this.call("tgLeave",{id:thread.id});
            confirm.dialog.close();
            if (this.current === thread.id) this.closeTelegramThread();
            this.threads = this.threads.filter(row => row.id !== thread.id);
            this.telegramPage([]);
            await this.refresh(true);
          } catch(e) { this.error(e); }
          finally { button.disabled = false; }
        };
        confirm.content.append(button);
      };
      content.append(members,leave);
    }
    this.sharedItems(content);
  }

  private infoProfile(content:HTMLElement, t:Thread) {
    const profile = node("div","info-profile","");
    const kind = t.bot ? "Bot" : t.kind==="channel" ? "Kênh" : t.group || t.kind==="group" ? "Nhóm" : "Trò chuyện cá nhân";
    const phone = this.platform==="whatsapp" && /^\d+@s\.whatsapp\.net$/.test(t.id) ? "+"+t.id.split("@")[0] : "";
    profile.append(this.avatar(t),node("strong","",t.name),
      node("span","",[kind,this.telegramStatus(t)].filter(Boolean).join(" · ")));
    if (t.username || phone) profile.append(node("span","",t.username ? "@"+t.username.replace(/^@/,"") : phone));
    const states = [t.muted ? "Đã tắt thông báo" : t.muted===false ? "Đang bật thông báo" : "",t.pinned && "Đã ghim",t.archived && "Đã lưu trữ",t.contact && "Trong danh bạ"];
    if (states.some(Boolean)) profile.append(node("small","",states.filter(Boolean).join(" · ")));
    if (t.lastTs>0) profile.append(node("small","","Tin gần nhất · "+this.day(t.lastTs)+" "+this.clock(t.lastTs)));
    content.append(profile);
  }

  private sharedItems(content:HTMLElement, close=()=>this.closeDirectory?.()) {
    const log = this.get(".z-log");
    const id = this.current;
    const library = node("div","info-library","");
    content.append(library);
    const expanded = new Set<string>();
    const groups = [
      ["Ảnh và video", ".tg-tile.photo, .tg-tile.video, .tg-tile.gif, .z-photo, [data-media=video] .z-media, [data-media=gif] .z-media"],
      ["Tệp đã chia sẻ", ".z-document:not(.z-save-media)"],
      ["Liên kết", ".z-bubble a[href^='http']"],
      ["Tin thoại và âm thanh", ".tg-tile.audio, .z-bubble[data-voice]"],
    ];
    const render = () => {
      if (id!==this.current) return;
      library.replaceChildren(node("small","","Trong "+log.querySelectorAll(".z-bubble").length+" tin nhắn đang hiển thị"));
      for (const [title,selector] of groups) {
        const items = Array.from(log.querySelectorAll<HTMLElement>(selector))
          .filter(item=>item.closest(".z-bubble") && !item.closest(".signal-preview") && !item.parentElement?.closest(selector)).reverse();
        const section = node("section","shared-items","");
        const head = node("div","info-heading","");
        head.append(node("strong","",title+" · "+items.length));
        section.append(head);
        const media = selector===groups[0][1];
        const limit = media ? 4 : 3;
        const list = node("div",media ? "info-grid" : "info-rows","");
        if (items.length>limit) {
          const all = node("button","",expanded.has(title) ? "Thu gọn" : "Xem tất cả");
          all.setAttribute("aria-expanded",String(expanded.has(title)));
          all.onclick = () => {
            if (expanded.has(title)) expanded.delete(title); else expanded.add(title);
            render();
          };
          head.append(all);
        }
        if (!items.length) section.append(node("small","","Chưa có trong phần đã tải"));
        for (const item of items.slice(0,expanded.has(title)?items.length:limit)) {
          const bubble = item.closest<HTMLElement>(".z-bubble")!;
          const button = node("button","","");
          const date = Number(bubble.dataset.time);
          const stamp = this.day(date)+" "+this.clock(date);
          const video = item.matches(".video") || bubble.dataset.media==="video";
          const link = item instanceof HTMLAnchorElement ? item : null;
          const label = link?.href || (media ? (video ? "Video" : "Ảnh") : item.querySelector("strong")?.textContent || "Âm thanh");
          button.title = label+" · "+stamp;
          button.setAttribute("aria-label",button.title);
          if (media) {
            const src = item.querySelector("img")?.getAttribute("src") || item.querySelector("video")?.poster;
            if (src) {
              const img = node("img","","");
              img.alt = ""; img.loading = "lazy"; img.src = src;
              button.append(img);
            } else button.append(node("span","",label));
            if (video && src) button.append(node("i","","▶"));
          } else {
            const text = node("div","","");
            const size = item.querySelector(".z-document small")?.textContent;
            text.append(node("span","",label),node("small","",[link?.hostname || size,stamp].filter(Boolean).join(" · ")));
            button.append(text);
          }
          button.onclick = () => {
            if (this.get(".z-layout").clientWidth<=960) close();
            bubble.scrollIntoView({block:"center"});
            bubble.animate([{outline:"2px solid #5e8bff"},{outline:"2px solid transparent"}],1000);
          };
          list.append(button);
        }
        section.append(list);
        library.append(section);
      }
    };
    library.addEventListener("refresh",render);
    render();
  }

  private telegramStatus(thread?: Thread) {
    const status = thread?.status;
    if (!status) return "";
    if (status.onlineUntil && Date.now() < status.onlineUntil * 1000) return "Đang online";
    if (status.lastSeen) return "Truy cập " + this.day(status.lastSeen * 1000) + " " + this.clock(status.lastSeen * 1000);
    return status.label || "";
  }

  private closeTelegramThread() {
    this.closeDirectory?.();
    this.historyVersion++;
    this.current = "";
    this.messages = [];
    this.chatMedia?.prune(true);
    if (!this.extra) this.setReply();
    this.clearTelegramSelection();
    this.get(".z-log").replaceChildren();
    this.get("footer").hidden = true;
    this.get(".z-av").replaceWith(node("i","z-av","·"));
    this.head("Chọn cuộc trò chuyện");
  }

  private mentions: ChatTag[] = [];
  private mentionText = "";
  private mentionDrafts = new Map<string, ChatTag[]>();
  private memberRequest?: {id:string; promise:Promise<Person[]>};
  private mentionBox?: HTMLElement;
  private mentionIndex = 0;
  private mentionPick?: (i: number) => void;

  private groupMembers(id:string) {
    if (this.memberRequest?.id === id) return this.memberRequest.promise;
    const promise:Promise<Person[]> = this.extra ? this.extra.mentionMembers(id)
      : this.platform==="telegram" ? this.call<Person[]>("tgInfo",{id,detail:{mentions:true}})
          .then(list=>list.map(m=>({...m,name:m.name.trim() || m.username || m.id})))
      : this.call<{members:(Person & {isMe:boolean;displayId?:string})[]}>(
          this.platform==="whatsapp" ? "waGroupInfo" : "signalGroupMembers",{id})
        .then(info=>info.members.filter(m=>!m.isMe).map(m=>({
          id:m.id, name:m.name.trim() || m.id.slice(0,8), phone:m.displayId?.split("@")[0],
        })));
    this.memberRequest = {id,promise};
    const invalidate = () => { if (this.memberRequest?.promise === promise) this.memberRequest = undefined; };
    void promise.then(list=>{ if (!list.length) invalidate(); },invalidate);
    return promise;
  }

  // Keep tags outside the edited span. All textarea offsets are UTF-16.
  private trackMentions(text:string) {
    const old=this.mentionText;
    if (old===text) return;
    this.mentionText=text;
    if (!this.mentions.length) return;
    let left=0, end=old.length;
    const delta=text.length-old.length;
    // The caret disambiguates deleting the first of two identical labels.
    const caret=this.input.selectionStart;
    if (text===this.input.value && caret>=Math.max(0,delta) &&
        old.slice(caret-delta)===text.slice(caret) &&
        old.slice(0,Math.min(caret,caret-delta))===text.slice(0,Math.min(caret,caret-delta))) {
      left=Math.min(caret,caret-delta);
      end=caret-delta;
    } else {
      const intact=delta>0 ? text.indexOf(old) : -1;
      if (intact>=0 && intact===text.lastIndexOf(old)) {
        this.mentions=this.mentions.map(tag=>({...tag,start:tag.start+intact}));
        return;
      }
      while (left<Math.min(old.length,text.length) && old[left]===text[left]) left++;
      while (end>left && end+delta>left && old[end-1]===text[end+delta-1]) end--;
    }
    this.mentions=this.mentions.flatMap(tag=>{
      if (tag.start+1+tag.name.length<=left) return [tag];
      if (tag.start>=end) return [{...tag,start:tag.start+delta}];
      return [];
    });
  }

  private insertMention(who:Person, start:number, end:number) {
    this.closeMentions();
    this.trackMentions(this.input.value);
    if (this.platform==="signal" && this.mentions.length>=50) return this.error("Tối đa 50 tag mỗi tin.");
    const space=start && /\S/.test(this.input.value[start-1]) ? " " : "";
    this.input.setRangeText(space+"@"+who.name+" ",start,end,"end");
    this.trackMentions(this.input.value);
    this.mentions.push({id:who.id,name:who.name,start:start+space.length});
    this.input.focus();
    this.input.dispatchEvent(new Event("input"));
  }

  private closeMentions() {
    this.mentionBox?.remove();
    this.mentionBox = undefined;
    this.mentionPick = undefined;
  }
  private mentionKey(e: KeyboardEvent) {
    const items = this.mentionBox!.querySelectorAll<HTMLButtonElement>("button");
    if (e.isComposing) return false;
    if (e.key === "Escape") this.closeMentions();
    else if (!items.length) {
      if (e.key !== "Enter" || !this.mentionBox!.hasAttribute("aria-busy")) return false;
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      this.mentionIndex = (this.mentionIndex + (e.key === "ArrowDown" ? 1 : items.length - 1)) % items.length;
      items.forEach((b, i) => b.classList.toggle("on", i === this.mentionIndex));
      items[this.mentionIndex].scrollIntoView({block:"nearest"});
    } else if ((e.key === "Enter" && !e.shiftKey) || e.key === "Tab") {
      this.mentionPick?.(this.mentionIndex);
    } else return false;
    e.preventDefault();
    return true;
  }

  private async suggestMentions() {
    this.closeMentions();
    this.trackMentions(this.input.value);
    const id=this.current, end=this.input.selectionStart;
    const match=/(?:^|\s)@([^\s@]*)$/.exec(this.input.value.slice(0,end));
    if (!match || id.startsWith("export:") || !this.threads.some(t=>t.id===id && t.group)) return;
    const at=end-match[1].length-1;
    const box=node("div","sig-mentions","Đang tải thành viên…");
    this.mentionBox=box;
    this.get(".z-cbox").append(box);
    box.setAttribute("aria-busy","true");
    let members:Person[];
    try { members=await this.groupMembers(id); }
    catch { box.textContent="Không tải được thành viên. Gõ lại @ để thử lại."; return; }
    finally { box.removeAttribute("aria-busy"); }
    if (box!==this.mentionBox || id!==this.current) return;
    const fold=(s:string)=>s.toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g,"").replace(/đ/g,"d");
    const query=fold(match[1]);
    let list=members.filter(x=>fold(x.name).includes(query) || x.id.startsWith(query) || x.username?.toLowerCase().includes(query) || x.phone?.includes(query));
    if (!list.length && this.platform==="telegram" && members.length>=199 && query) {
      box.setAttribute("aria-busy","true");
      try {
        await new Promise(resolve=>setTimeout(resolve,300));
        if (box!==this.mentionBox || id!==this.current) return;
        list=await this.call<Person[]>("tgInfo",{id,detail:{mentions:true,query:match[1]}});
        if (box!==this.mentionBox || id!==this.current) return;
        list=list.filter(x=>fold(x.name).includes(query) || x.username?.toLowerCase().includes(query))
          .map(x=>({...x,name:x.name.trim() || x.username || x.id}));
      } catch { box.textContent="Không tìm được thành viên trên Telegram."; return; }
      finally { box.removeAttribute("aria-busy"); }
    }
    if (!list.length) { box.textContent="Không tìm thấy thành viên"; return; }
    box.replaceChildren();
    box.setAttribute("role","listbox");
    this.mentionIndex=0;
    this.mentionPick=i=>{
      if (this.input.selectionStart!==end || this.current!==id) return this.closeMentions();
      this.insertMention(list[i],at,end);
    };
    const names=new Set<string>(), duplicates=new Set<string>();
    for (const {name} of list) { if (names.has(name)) duplicates.add(name); names.add(name); }
    list.forEach((who,i)=>{
      const b=node("button",i===0?"on":"","");
      b.type="button";
      b.setAttribute("role","option");
      b.append(node("i","message-portrait "+this.tint(who.name),Array.from(who.name)[0]?.toUpperCase() || "?"),node("span","",who.name));
      if (duplicates.has(who.name)) b.append(node("small","",who.username || who.phone || who.id.slice(0,8)));
      b.onpointerdown=e=>e.preventDefault();
      b.onclick=()=>this.mentionPick?.(i);
      box.append(b);
    });
  }
  private chatPayload(text:string) {
    const tags=[...this.mentions].filter(t=>text.startsWith("@"+t.name,t.start)).sort((a,b)=>a.start-b.start);
    if (!tags.length) return {text,detail:{}};
    if (this.platform==="zalo") {
      const trim=text.length-text.trimStart().length;
      const mentions=tags.map(t=>({uid:t.id,pos:t.start-trim,len:t.name.length+1,type:t.id==="-1"?1:0}));
      return {text,detail:{mentions}};
    }
    if (this.platform==="telegram") {
      const mentions=tags.map(t=>({id:t.id,start:t.start,length:t.name.length+1}));
      return {text,detail:{mentions}};
    }
    if (this.platform==="whatsapp") {
      for (const t of tags.slice().reverse()) {
        text=text.slice(0,t.start)+"@"+t.id.split("@")[0]+text.slice(t.start+t.name.length+1);
      }
      return {text,detail:{mentions:tags.map(t=>t.id)}};
    }
    return {text,detail:{}};
  }

  private encodeMentions(text:string) {
    this.trackMentions(text);
    const mentions:{start:number;aci:string}[]=[];
    let body="", offset=0;
    for (const tag of [...this.mentions].sort((a,b)=>a.start-b.start)) {
      if (tag.start<offset || !text.startsWith("@"+tag.name,tag.start)) continue;
      body+=text.slice(offset,tag.start);
      mentions.push({start:body.length,aci:tag.id});
      body+="\uFFFC";
      offset=tag.start+1+tag.name.length;
    }
    return {body:body+text.slice(offset),mentions};
  }
  /** Pending bubbles of the open chat; drops those whose real message has arrived. */
  private pendingBubbles() {
    const sent = new Set(this.messages.filter(m => m.from === "me").map(m => m.ts));
    const out: HTMLElement[] = [];
    for (const [el, p] of this.sending) {
      if (p.ts && sent.has(p.ts)) { this.sending.delete(el); el.remove(); }
      else if (p.chat === this.current) out.push(el);
    }
    return out;
  }
  /** Signal text send. One timestamp per message, reused by every retry. */
  private async signalSend(id: string, text: string, body: string, detail: object) {
    const ts = Date.now();
    const el = node("div", "z-bubble mine z-sending", "");
    el.append(node("p", "", text), node("small", "", this.clock(ts)));
    this.sending.set(el, {chat: id, ts});
    if (this.current === id) {
      const log = this.get(".z-log");
      log.append(el);
      log.scrollTo({ top: log.scrollHeight, behavior: "smooth" });
    }
    const deliver = async () => {
      el.querySelector(".z-retry")?.remove();
      el.classList.replace("z-unconfirmed", "z-sending");
      try {
        await this.call("send", { id, text: body, detail: {...detail, ts} });
        // The refresh swaps in the real message; this is only a fallback.
        window.setTimeout(() => { if (this.sending.delete(el)) el.remove(); }, 15000);
        void this.refresh(false);
      } catch (e) {
        if (!(e as {unconfirmed?: boolean}).unconfirmed) {
          this.sending.delete(el);
          el.remove();
          throw e;
        }
        el.classList.replace("z-sending", "z-unconfirmed");
        const retry = node("button", "z-retry", "Chưa xác nhận · Gửi lại");
        retry.type = "button";
        retry.onclick = () => void deliver().catch(this.error);
        el.append(retry);
      }
    };
    await deliver();
  }
  private async signalFile(id: string, detail: object, text = "", filename?: string) {
    const rows = new Map<number, {title:HTMLElement;bar:HTMLProgressElement;status:HTMLElement;last:number}>();
    const bubble = node("div","z-bubble mine sig-upload","");
    const rowFor = (index:number) => {
      const existing = rows.get(index);
      if (existing) return existing;
      const title = node("div","sig-upload-name",filename || "Tệp đính kèm");
      const bar = node("progress","","");
      bar.max = 100;
      bar.value = 0;
      bar.setAttribute("aria-label","Tiến độ tải lên Signal");
      const status = node("div","sig-upload-status","Đang chuẩn bị");
      const row = {title,bar,status,last:0};
      rows.set(index,row);
      bubble.append(title,bar,status);
      if (!this.sending.has(bubble)) this.sending.set(bubble,{chat:id});
      if (this.current===id) {
        const log=this.get(".z-log");
        if (!bubble.isConnected) log.append(bubble);
        log.scrollTop=log.scrollHeight;
      }
      return row;
    };
    if (filename) rowFor(1);
    const timer=window.setInterval(()=>{
      for (const row of rows.values()) {
        if (row.last && Date.now()-row.last>5000) {
          row.status.textContent=row.bar.value+"% · Đang chờ kết nối…";
          row.last=0;
        }
      }
    },1000);
    try {
      await this.call("file",{id,detail,text},undefined,data=>{
        const row=rowFor(data.index || 1);
        const {title,bar,status}=row;
        row.last=0;
        if (data.name) {
          title.textContent=(data.total && data.total>1 ? data.index+"/"+data.total+" · " : "")+data.name;
        } else if (data.uploaded) {
          bar.value=100;
          status.textContent="100% · Đã tải lên";
        } else if (data.waiting) {
          status.textContent=bar.value+"% · Thử lại sau "+data.waiting+" giây";
        } else if (data.connecting) {
          status.textContent=data.attempt===1 ? "Đang mã hóa và kết nối…" : "Đang kiểm tra phần đã tải…";
        } else if (data.size) {
          const bytes=data.bytes || 0;
          const rate=data.bps || 0;
          bar.value=Math.min(99,Math.floor(100*bytes/data.size));
          if (bytes>=data.size) {
            status.textContent="99% · Chờ máy chủ xác nhận";
            return;
          }
          row.last=Date.now();
          const label=bytes && !rate && (data.attempt || 1)>1 ? "Tiếp tục" : "Đang tải";
          if (!rate) {
            status.textContent=bar.value+"% · "+label;
            return;
          }
          const seconds=Math.ceil((data.size-bytes)/rate);
          const eta=seconds<60 ? seconds+" giây" : Math.floor(seconds/60)+" phút "+seconds%60+" giây";
          const speed=rate<10000 ? "<0.01" : (rate/1e6).toFixed(2);
          status.textContent=bar.value+"% · "+speed+" MB/s · còn "+eta;
        }
      });
    } finally {
      window.clearInterval(timer);
      this.sending.delete(bubble);
      bubble.remove();
    }
  }
  private bindFileDrop() {
    const zone = this.get(".z-dropzone");
    const article = this.get(".z-layout > article");
    let preparing = false;
    const active = () => this.alive && !this.root.hidden && article.getClientRects().length > 0;
    const problem = () => !this.ready ? "Chat chưa kết nối"
      : !this.current || this.current.startsWith("export:") ? "Chọn cuộc trò chuyện để gửi tệp"
      : preparing || this.telegramTransfer ? "Telegram đang gửi tệp, hãy đợi gửi xong" : "";
    const hover = (inside: boolean) => {
      zone.hidden = !inside;
      if (inside) {
        const label = problem() || "Thả tệp để gửi";
        if (zone.textContent !== label) zone.textContent = label;
      }
    };
    const onDrop = async (paths: string[], files: File[] = []) => {
      hover(false);
      if (!active()) return;
      const reason = problem();
      if (reason) return this.error(reason);
      if (paths.length) return this.sendPaths(paths);
      if (!files.length) return this.error("Không đọc được tệp. Hãy kéo tệp từ Finder hoặc bấm đính kèm.");
      if (files.length > 30 || files.some(f => !f.size || f.size > 2_000_000_000))
        return this.error("Telegram nhận tối đa 30 tệp, mỗi tệp từ 1 byte đến 2 GB.");
      const chat = this.current;
      const ids: number[] = [];
      const { invoke } = window.__TAURI__.core;
      const progress = this.get(".tg-progress");
      preparing = true;
      try {
        const check = () => {
          if (!active() || !this.ready || chat !== this.current || this.telegramTransfer)
            throw new Error("Cuộc trò chuyện đã thay đổi hoặc đang bận. Chưa gửi tệp.");
        };
        for (const file of files) {
          check();
          progress.textContent = "Đang chuẩn bị " + (ids.length + 1) + "/" + files.length;
          const id = await invoke<number>("stage_drop", {name: file.name, size: file.size});
          ids.push(id);
          const chunk = 1024 * 1024;
          for (let offset = 0; offset < file.size; offset += chunk) {
            check();
            const bytes = await file.slice(offset, offset + chunk).arrayBuffer();
            const packet = new Uint8Array(4 + bytes.byteLength);
            new DataView(packet.buffer).setUint32(0, id, true);
            packet.set(new Uint8Array(bytes), 4);
            const path = await invoke<string | null>("drop_chunk", packet);
            if (path) paths.push(path);
          }
        }
        check();
        if (paths.length !== files.length) throw new Error("Chưa đọc đủ tệp.");
        await this.sendPaths(paths);
      } catch (e) {
        if (this.alive) this.error(e);
      } finally {
        preparing = false;
        if (!this.telegramTransfer) progress.textContent = "";
        if (ids.length) await invoke("release_drop", {ids}).catch(() => console.warn("Cannot release dropped files"));
      }
    };
    const native = (event: Event) => {
      const {kind, paths, position} = (event as CustomEvent).detail;
      if (!active() || !position) return hover(false);
      const {x, y} = position;
      const inside = article.contains(document.elementFromPoint(x, y));
      if (kind === "over") hover(inside);
      else if (kind === "drop" && inside) void onDrop(paths);
      else hover(false);
    };
    window.addEventListener("sam-drag-drop", native);
    this.unlistenDrop = () => window.removeEventListener("sam-drag-drop", native);
    // Wry consumes native drops. WebKit's alternate DOM route supplies File objects only.
    if (this.platform !== "telegram") return;
    article.ondragover = e => {
      if (!e.dataTransfer?.types.includes("Files")) return;
      e.preventDefault();
      e.dataTransfer.dropEffect = "copy";
      hover(true);
    };
    article.ondragleave = e => {
      if (!(e.relatedTarget instanceof Node) || !article.contains(e.relatedTarget)) hover(false);
    };
    article.ondrop = e => {
      e.preventDefault();
      if (e.isTrusted) void onDrop([], Array.from(e.dataTransfer?.files || []));
    };
  }

  /** Files dropped or pasted into the composer, routed per platform. */
  private async sendPaths(paths: string[]) {
    const id = this.current;
    if (!id || !paths.length || !this.ready || id.startsWith("export:")) return;
    if (this.platform === "telegram") return this.send(true, { paths });
    const name = paths[0].split("/").pop() || "tệp";
    if (this.platform === "signal") {
      try {
        for (let i = 0; i < paths.length; i += 10) {
          await this.signalFile(id, {paths: paths.slice(i, i + 10)}, "", paths[i].split("/").pop());
        }
        void this.refresh(false);
      } catch (e) { this.error(e); }
      return;
    }
    const pending = node("div", "z-bubble mine z-sending", paths.length > 1 ? "Đang gửi " + paths.length + " tệp…" : "Đang gửi " + name + "…");
    const log = this.get(".z-log");
    this.sending.set(pending, {chat: id});
    log.append(pending);
    log.scrollTop = log.scrollHeight;
    try {
      if (this.platform === "zalo") await this.call("zTools", { id, detail: { action: "files", paths } });
      else {
        // WhatsApp sends one file per message.
        for (const path of paths) await this.call("file", { id, detail: { paths: [path] } });
      }
      void this.refresh(false);
    } catch (e) {
      this.error(e);
    } finally {
      this.sending.delete(pending);
      pending.remove();
    }
  }
  private async send(file: boolean, telegramOptions: object = {}) {
    const id = this.current,
      text = this.input.value;
    if (!id || id.startsWith("export:") || (!file && !text.trim())) return;
    const telegramFile = file && this.platform === "telegram";
    if (telegramFile && this.telegramTransfer) return this.error("Telegram đang gửi tệp, hãy đợi gửi xong.");
    const replyTarget = !file ? this.replyTarget : undefined;
    const detail = this.platform === "telegram" ? {mid:replyTarget?.mid,...telegramOptions}
      : this.platform === "whatsapp" && replyTarget ? {mid:replyTarget.mid}
      : this.platform === "signal" ? {
          ...( !file && replyTarget ? {replyTs:replyTarget.ts,replyAuthor:replyTarget.from === "me" ? undefined : replyTarget.from,replyText:replyTarget.text} : {} ),
          ...( this.signalExpire ? {expire:this.signalExpire} : {} ),
          ...( file && this.signalViewOnce ? {viewOnce:true} : {} ),
        }
      : !file ? this.extra?.sendData(text) : undefined;
    if (telegramFile) {
      this.telegramTransfer = true;
      this.get(".tg-progress").textContent = "Đang chuẩn bị gửi…";
      this.get<HTMLButtonElement>(".z-file").disabled = true;
      this.get<HTMLButtonElement>(".tg-send-album").disabled = true;
      this.get(".tg-cancel").hidden = false;
    }
    if (!file) {
      this.trackMentions(text);
      const tagged = this.mentions;
      const payload = this.chatPayload(text);
      const signal = this.platform==="signal" ? this.encodeMentions(text) : undefined;
      this.pauseTyping();
      this.input.value = "";
      this.closeMentions();
      this.mentionText = "";
      this.mentions = [];
      try {
        if (signal) {
          await this.signalSend(id,text,signal.body,{...detail,mentions:signal.mentions});
        } else {
          await this.call("send",{id,text:payload.text,detail:{...detail,...payload.detail}});
          if (this.current===id) this.extra?.sent();
          void this.refresh(false);
        }
        if (replyTarget && replyTarget === this.replyTarget) this.setReply();
      } catch (e) {
        if (this.ready) {
          const restore = (rest:ChatTag[]) => tagged.concat(rest.map(t=>({...t,start:t.start+text.length})));
          if (id === this.current) {
            this.trackMentions(this.input.value);
            this.mentionText = this.input.value = text + this.input.value;
            this.mentions = restore(this.mentions);
          } else {
            this.drafts.set(id, text + (this.drafts.get(id) || ""));
            this.mentionDrafts.set(id,restore(this.mentionDrafts.get(id) || []));
          }
        }
        this.error(e);
      }
      return;
    }
    try {
      if(this.extra)await this.call("zTools",{id,detail:{action:"files"}});
      else if (this.platform === "signal") {
        const {body,mentions}=this.encodeMentions(text);
        await this.signalFile(id,{...detail,mentions},body);
      }
      else await this.call("file", { id, text,detail });
      // Signal sends the composer text as the attachment caption.
      if (file && this.platform === "signal" && text.trim() && this.current === id && this.input.value === text) {
        this.input.value = "";
        this.trackMentions("");
        this.closeMentions();
      }
      void this.refresh(false);
    } catch (e) {
      if (String(e) !== "Error: Đã hủy chọn tệp") this.error(e);
    } finally {
      if (file && this.platform === "signal") this.syncInfo("");
      if (telegramFile) {
        this.telegramTransfer = false;
        this.get<HTMLButtonElement>(".z-file").disabled = false;
        this.get<HTMLButtonElement>(".tg-send-album").disabled = false;
        this.get(".tg-cancel").hidden = true;
        this.get(".tg-progress").textContent = "";
      }
    }
  }
  hide() {
    this.root.hidden = true;
    this.closeContextMenu();
    this.get(".z-dropzone").hidden = true;
    this.root.querySelectorAll<HTMLDialogElement>(".tg-dialog[open]").forEach(dialog => dialog.close());
    this.root.querySelectorAll<HTMLMediaElement>("video,audio").forEach(media => media.pause());
    if (this.platform !== "telegram" || this.telegramSuspended) return;
    this.telegramSuspended = true;
    this.historyVersion++;
    this.telegramJumpVersion++;
    this.pauseTyping();
    this.root.querySelectorAll<HTMLDialogElement>(".tg-dialog[open],.z-viewer[open]").forEach(dialog => dialog.close());
    this.get(".tg-picker").hidden = true;
    this.get(".tg-picker").replaceChildren();
    this.photos.disconnect();
    this.chatMedia?.prune(true);
    this.get(".z-log").replaceChildren();
    this.messages = this.messages.slice(-60);
    this.pictureObserver.disconnect();
    this.visiblePictures.clear();
    this.root.querySelectorAll(".z-ava img,.z-av img").forEach(image => image.remove());
  }

  show(id?: string) {
    this.root.hidden = false;
    this.wakePoll?.();
    if (this.platform === "telegram" && this.telegramSuspended) {
      this.telegramSuspended = false;
      if (this.ready) {
        this.list();
        if (!id && this.current) this.renderMessages(true,false,this.messages.length);
      }
    }
    if (this.platform === "telegram" && this.ready) {
      if (this.telegramFrame || !this.get(".z-list").childElementCount) this.renderTelegramList();
    }
    if (this.ready && id) this.open(id);
    else if (this.ready) void this.refresh(false);
  }
  feed() {
    return this.threads
      .filter((t) => t.unread > 0 && !t.muted)
      .map((t) => ({
        account_id: this.profile,
        account_name: this.name,
        platform: this.platform,
        chat_key: t.id,
        sender: t.name || t.id,
        preview: t.last || "",
        count: t.unread,
      }));
  }
  dispose() {
    this.closeDirectory?.();
    this.alive = false;
    void this.bridge("stop").catch(() => {});
    this.unlistenDrop?.();
    this.unlistenDrop = undefined;
    this.unlistenWake?.();
    this.unlistenWake = undefined;
    this.closeContextMenu();
    this.wakePoll?.();
    clearTimeout(this.hoverPrefetchTimer);
    this.prefetching.clear();
    clearTimeout(this.timer);
    this.root.remove();
    this.reset();
  }
}
