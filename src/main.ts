import { QQMailView } from "./qqmail";
import { NativeChatView } from "./zalo";
import type { SamToolItem } from "./sam_tools";
let SAM_TOOLS: SamToolItem[] = [];

declare global {
  interface Window {
    __TAURI__: {
      core: { invoke: <T>(cmd: string, args?: Record<string, unknown> | Uint8Array) => Promise<T> };
      event: { listen: <T>(event: string, cb: (e: { payload: T }) => void) => Promise<() => void> };
    };
  }
}

interface Account { id: string; platform: string; name: string; url: string; sort_order: number; }
interface UnifiedMessage {
  account_id: string; account_name: string; platform: string;
  chat_key: string; sender: string; preview: string; count: number;
}
interface Note { id: number; source: string; content: string; created_at: string; }

const { invoke } = window.__TAURI__.core;

let accounts: Account[] = [];
let activeId = "";
let toolMode = false;
let noteOpen = false;
let allNotes: Note[] = [];
let unreadCounts: Record<string, number> = {};

type Theme = "light" | "dark";
const THEME_KEY = "sam_theme";
let currentTheme: Theme = "light";
try {
  const savedTheme = localStorage.getItem(THEME_KEY);
  if (savedTheme === "light" || savedTheme === "dark") currentTheme = savedTheme;
} catch { /* Ignore malformed preferences. */ }

const THEME_ICONS: Record<Theme, string> = {
  light: '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79Z"/></svg>',
  dark: '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.93 4.93l1.42 1.42M17.65 17.65l1.42 1.42M2 12h2M20 12h2M4.93 19.07l1.42-1.42M17.65 6.35l1.42-1.42"/></svg>',
};

function applyTheme(theme: Theme) {
  document.documentElement.dataset.theme = theme;
  const button = document.getElementById("btn-theme");
  if (!button) return;
  const label = theme === "light" ? "Chuyển sang giao diện tối" : "Chuyển sang giao diện sáng";
  button.title = label;
  button.setAttribute("aria-label", label);
  button.innerHTML = THEME_ICONS[theme];
}


let selectedCategory = "Tất cả";
let favTools: string[] = [];
try {
  const saved = JSON.parse(localStorage.getItem("sam_fav_tools") || "[]");
  if (Array.isArray(saved)) favTools = saved.filter(id => typeof id === "string");
} catch { /* Ignore malformed preferences. */ }

function reportError(error: unknown) {
  console.error(error);
  let box = document.getElementById("shell-error");
  if (!box) {
    box = document.createElement("button");
    box.id = "shell-error";
    box.onclick = () => box?.remove();
    document.body.append(box);
  }
  box.textContent = String(error) + "   ×";
}

function escapeText(value: string) {
  const el = document.createElement("span");
  el.textContent = value;
  return el.innerHTML;
}

function getBrandLogoSVG(platform: string): string {
  switch (platform) {
    case "zalo":
      return '<img src="/zalo.png" alt="Zalo" width="24" height="24">';
    case "telegram":
      return `<svg width="24" height="24" viewBox="0 0 48 48" fill="none">
        <circle cx="24" cy="24" r="22" fill="#26A5E4"/>
        <path d="M11.2 23.6L33.5 14.9C34.5 14.5 35.4 15.2 35.1 16.7L31.3 34.6C31 35.9 30.2 36.2 29.1 35.6L22.9 31L19.9 33.9C19.6 34.2 19.3 34.5 18.6 34.5L19.1 28.1L30.7 17.6C31.2 17.2 30.6 16.9 29.9 17.4L15.6 26.4L9.4 24.5C8.1 24.1 8.1 23.2 9.7 22.6L11.2 23.6Z" fill="white"/>
      </svg>`;
    case "whatsapp":
      return `<svg width="24" height="24" viewBox="0 0 48 48" fill="none">
        <rect width="48" height="48" rx="12" fill="#25D366"/>
        <path d="M24 10C16.3 10 10 16.1 10 23.7C10 26.2 10.7 28.6 11.9 30.7L10 38L17.5 36.1C19.5 37.2 21.7 37.7 24 37.7C31.7 37.7 38 31.6 38 24C38 16.1 31.7 10 24 10ZM31.8 29.5C31.5 30.4 29.9 31.2 29.1 31.3C28.4 31.4 27.5 31.5 24.4 30.2C20.4 28.5 17.9 24.4 17.7 24.1C17.5 23.8 16.1 22 16.1 20.1C16.1 18.2 17.1 17.3 17.4 16.9C17.8 16.5 18.2 16.4 18.5 16.4H19.3C19.6 16.4 19.9 16.5 20.2 17.2C20.5 18 21.3 19.9 21.4 20.1C21.5 20.3 21.5 20.6 21.3 20.9C21.1 21.2 21 21.4 20.7 21.7C20.4 22 20.1 22.4 20.4 22.9C20.7 23.4 21.7 25 23.2 26.3C25.1 28 26.7 28.5 27.2 28.8C27.7 29 28 29 28.3 28.6C28.6 28.2 29.6 27.1 29.9 26.6C30.2 26.1 30.6 26.2 31 26.3C31.5 26.5 33.4 27.4 33.8 27.6C34.2 27.8 34.5 27.9 34.6 28.1C34.7 28.4 34.7 29.1 31.8 29.5Z" fill="white"/>
      </svg>`;
    case "messenger":
      return `<svg width="24" height="24" viewBox="0 0 48 48" fill="none">
        <rect width="48" height="48" rx="12" fill="url(#msgr)"/>
        <defs><linearGradient id="msgr" x1="8" y1="42" x2="40" y2="6" gradientUnits="userSpaceOnUse"><stop stop-color="#0099FF"/><stop offset=".6" stop-color="#A033FF"/><stop offset="1" stop-color="#FF5280"/></linearGradient></defs>
        <path d="M24 10C16.1 10 10 15.7 10 23.3C10 27.4 11.7 30.9 14.5 33.3V38L19.1 35.5C20.6 35.9 22.3 36.2 24 36.2C31.9 36.2 38 30.5 38 22.9C38 15.7 31.9 10 24 10ZM25.5 27.4L21.9 23.6L15 27.4L22.6 19.3L26.2 23.1L33 19.3L25.5 27.4Z" fill="white"/>
      </svg>`;
    case "signal":
      return `<svg width="24" height="24" viewBox="0 0 48 48" fill="none">
        <rect width="48" height="48" rx="12" fill="#3A76F0"/>
        <path d="M24 11C16.8 11 11 16.6 11 23.5C11 26.5 12.1 29.2 13.9 31.4L12.2 37L18.1 35.4C19.9 36.1 21.9 36.5 24 36.5C31.2 36.5 37 30.9 37 24C37 16.6 31.2 11 24 11Z" stroke="white" stroke-width="2.6" stroke-dasharray="4 2.5"/>
        <path d="M24 14.5C18.8 14.5 14.5 18.5 14.5 23.5C14.5 25.9 15.5 28.1 17.1 29.7L16 33.4L19.9 32.3C21.2 32.8 22.6 33 24 33C29.2 33 33.5 29 33.5 24C33.5 18.5 29.2 14.5 24 14.5Z" fill="white"/>
      </svg>`;
    case "qqmail_cli":
      return `<svg width="24" height="24" viewBox="0 0 48 48" fill="none">
        <rect width="48" height="48" rx="12" fill="#1E88E5"/>
        <path d="M24 9C18.5 9 15 13.2 15 18.5C15 20.2 15.3 21.8 15.8 23.2L12.5 27.5C12 28.2 12.5 29.2 13.4 29.2H16.2C16.8 31.8 18.5 34 20.5 35.2L17.5 37.5C16.8 38 17.2 39.2 18.1 39.2H29.9C30.8 39.2 31.2 38 30.5 37.5L27.5 35.2C29.5 34 31.2 31.8 31.8 29.2H34.6C35.5 29.2 36 28.2 35.5 27.5L32.2 23.2C32.7 21.8 33 20.2 33 18.5C33 13.2 29.5 9 24 9Z" fill="#111827"/>
        <path d="M18.5 24C18.5 20.5 20.8 18 24 18C27.2 18 29.5 20.5 29.5 24C29.5 28.5 27.2 32.5 24 32.5C20.8 32.5 18.5 28.5 18.5 24Z" fill="white"/>
        <path d="M15 21.5H33V24.5H15V21.5Z" fill="#EF4444"/>
        <ellipse cx="24" cy="17.5" rx="3.5" ry="1.8" fill="#F59E0B"/>
      </svg>`;
    case "gdrive":
      return `<svg width="24" height="24" viewBox="0 0 48 48" fill="none">
        <rect width="48" height="48" rx="12" fill="#181824"/>
        <path d="M19.5 11H28.5L39 29H30L19.5 11Z" fill="#FFC107"/>
        <path d="M9 29L19.5 11L24 18.8L13.5 36.8L9 29Z" fill="#0F9D58"/>
        <path d="M13.5 36.8H34.5L39 29H18L13.5 36.8Z" fill="#4285F4"/>
      </svg>`;
    case "gemini":
      return `<svg width="24" height="24" viewBox="0 0 48 48" fill="none">
        <rect width="48" height="48" rx="12" fill="#131629"/>
        <path d="M24 8C24.8 17.5 30.5 23.2 40 24C30.5 24.8 24.8 30.5 24 40C23.2 30.5 17.5 24.8 8 24C17.5 23.2 23.2 17.5 24 8Z" fill="url(#gem_g)"/>
        <defs><linearGradient id="gem_g" x1="8" y1="8" x2="40" y2="40" gradientUnits="userSpaceOnUse">
          <stop stop-color="#4E82EE"/><stop offset="0.5" stop-color="#9B72CB"/><stop offset="1" stop-color="#D96570"/>
        </linearGradient></defs>
      </svg>`;
    case "deepseek":
      return `<svg width="24" height="24" viewBox="0 0 48 48" fill="none">
        <rect width="48" height="48" rx="12" fill="#4D6BFE"/>
        <path d="M35 23.5C35 17.7 30.1 13 24 13C17.9 13 13 17.7 13 23.5C13 28.4 16.5 32.5 21.3 33.7C21.8 35.4 23.4 36.5 25.3 36.5C27.6 36.5 29.5 34.7 29.5 32.4C29.5 32.1 29.5 31.8 29.4 31.6C32.8 29.9 35 26.9 35 23.5Z" fill="white"/>
        <circle cx="20.5" cy="22.5" r="2.2" fill="#4D6BFE"/>
        <path d="M33 15L38 12L36 18" stroke="white" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>
      </svg>`;
    case "chatgpt":
    default:
      return `<svg width="24" height="24" viewBox="0 0 48 48" fill="none">
        <rect width="48" height="48" rx="12" fill="#10A37F"/>
        <path d="M24 11.5C20.6 11.5 17.7 13.7 16.7 16.8C13.6 17.5 11.5 20.2 11.5 23.5C11.5 26.3 13.1 28.8 15.5 29.9C15.8 33.1 18.5 35.5 21.8 35.5C23.5 35.5 25.1 34.8 26.3 33.7C29.4 34.2 32.5 32.3 33.4 29.2C35.5 27.9 36.8 25.6 36.8 23C36.8 19.7 34.6 16.9 31.4 16.1C30.3 13.3 27.4 11.5 24 11.5Z" stroke="white" stroke-width="2.4"/>
        <circle cx="24" cy="23.5" r="3.5" stroke="white" stroke-width="2.2"/>
      </svg>`;
  }
}


function hideRemoveButtons() {
  document.querySelectorAll<HTMLElement>(".rail-remove").forEach(button => button.hidden = true);
}
document.addEventListener("pointerdown", event => {
  if (!(event.target as Element)?.closest?.(".rail-remove")) hideRemoveButtons();
}, true);
document.addEventListener("keydown", event => {
  if (event.key === "Escape") hideRemoveButtons();
});
window.addEventListener("blur", hideRemoveButtons);

function renderRail() {
  const rail = document.getElementById("account-list")!;
  const scrollLeft = rail.scrollLeft;
  rail.innerHTML = "";
  const platformCount: Record<string, number> = {};

  accounts.forEach((acc, idx) => {
    platformCount[acc.platform] = (platformCount[acc.platform] || 0) + 1;
    const samePlatformTotal = accounts.filter((a) => a.platform === acc.platform).length;

    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `rail-btn ${!toolMode && acc.id === activeId ? "active" : ""}`;
    btn.dataset.id = acc.id;
    btn.setAttribute("aria-label", profileLabel(acc));
    btn.setAttribute("aria-pressed", String(btn.classList.contains("active")));
    btn.title = `${acc.name} (Cmd+${idx + 1}) — Giữ & kéo để đổi vị trí`;
    btn.innerHTML = getBrandLogoSVG(acc.platform);
    const label = document.createElement("span");
    label.textContent = acc.name;
    btn.append(label);

    if (samePlatformTotal > 1) {
      const sub = document.createElement("span");
      sub.className = "sub-idx";
      sub.textContent = String(platformCount[acc.platform]);
      btn.appendChild(sub);
    }

    const unread = unreadCounts[acc.id] || 0;
    if (unread > 0) {
      const dot = document.createElement("span");
      dot.className = "dot";
      dot.textContent = String(unread);
      btn.appendChild(dot);
    }

    attachHoldAndDrag(btn, acc.id, idx);
    const slot = document.createElement("div");
    slot.className = "rail-slot";
    const remove = document.createElement("button");
    remove.type = "button";
    remove.className = "rail-remove";
    remove.textContent = "X";
    remove.title = "Gỡ " + profileLabel(acc);
    remove.setAttribute("aria-label", remove.title);
    remove.hidden = true;
    remove.onclick = () => {
      if (remove.hidden) return;
      hideRemoveButtons();
      confirmRemoval(acc);
    };
    btn.oncontextmenu = event => {
      event.preventDefault();
      hideRemoveButtons();
      remove.hidden = false;
      remove.focus({preventScroll:true});
    };
    slot.append(btn, remove);
    rail.append(slot);
  });

  rail.scrollLeft = scrollLeft;
  const tools = document.getElementById("btn-open-tools")!;
  tools.classList.toggle("active", toolMode);
  tools.setAttribute("aria-pressed", String(toolMode));
}

function attachHoldAndDrag(btn: HTMLButtonElement, id: string, fromIdx: number) {
  let startX = 0;
  let dragging = false;
  let targetIdx = fromIdx;
  let dropAfter = false;

  btn.addEventListener("click", async (e) => {
    if (dragging && e.detail !== 0) {
      dragging = false;
      return;
    }
    e.stopPropagation();
    await selectAccount(id);
  });

  btn.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) return;
    startX = e.clientX;
    dragging = false;
    targetIdx = fromIdx;
    try { btn.setPointerCapture(e.pointerId); } catch (_) {}
  });

  btn.addEventListener("pointermove", (e) => {
    if (!btn.hasPointerCapture(e.pointerId)) return;
    const dx = e.clientX - startX;
    if (!dragging && Math.abs(dx) > 8) {
      dragging = true;
      btn.classList.add("dragging");
    }
    if (!dragging) return;

    const rail = document.getElementById("account-list")!;
    const siblings = Array.from(rail.querySelectorAll<HTMLButtonElement>(".rail-btn"));
    siblings.forEach((el) => el.classList.remove("drop-before", "drop-after"));

    for (let i = 0; i < siblings.length; i++) {
      const rect = siblings[i].getBoundingClientRect();
      if (e.clientX >= rect.left - 2 && e.clientX <= rect.right + 2) {
        targetIdx = i;
        dropAfter = e.clientX > rect.left + rect.width / 2;
        if (i !== fromIdx) {
          siblings[i].classList.add(dropAfter ? "drop-after" : "drop-before");
        }
        break;
      }
    }
  });

  const endDrag = async (e: PointerEvent) => {
    try {
      if (btn.hasPointerCapture(e.pointerId)) {
        btn.releasePointerCapture(e.pointerId);
      }
    } catch (_) {}
    const rail = document.getElementById("account-list")!;
    rail.querySelectorAll(".rail-btn").forEach((el) =>
      el.classList.remove("dragging", "drop-before", "drop-after")
    );

    if (!dragging) return;

    if (e.type === "pointercancel") { dragging = false; return; }
    let insertIdx = dropAfter ? targetIdx + 1 : targetIdx;
    if (insertIdx > fromIdx) insertIdx -= 1;

    if (insertIdx !== fromIdx && insertIdx >= 0 && insertIdx < accounts.length) {
      const [moved] = accounts.splice(fromIdx, 1);
      accounts.splice(insertIdx, 0, moved);
      renderRail();
      await invoke("reorder_accounts", { orderedIds: accounts.map((a) => a.id) });
    }
  };

  btn.addEventListener("pointerup", endDrag);
  btn.addEventListener("pointercancel", endDrag);
}

let inboxVisible = false;
let transitions = Promise.resolve();

function updateInbox() {
  document.getElementById("inbox-panel")?.classList.toggle("hidden", !toolMode || !inboxVisible);
  const toggle = document.getElementById("st-toggle-inbox");
  if (toggle) toggle.textContent = inboxVisible ? "Ẩn hộp thư" : "Hiện hộp thư";
}

function navigate(id: string | null, message?: UnifiedMessage) {
  transitions = transitions.then(async () => {
    const account = accounts.find(a => a.id === id);
    if (id !== null && !account) return;
    document.getElementById("shell-error")?.remove();
    const signal = account?.platform === "signal";
    const unsupported = account && !signal && account.url === "native://signal";
    const nativeChat = !!account && nativePlatforms.has(account.platform);
    const local = !account || nativeChat || !!unsupported;
    await invoke("set_modal_open", { open: true });
    if (!account && !SAM_TOOLS.length) {
      SAM_TOOLS = (await import("./sam_tools")).SAM_TOOLS;
      closeToolWorkspace();
      renderSamTools();
    }
    toolMode = !account;
    if (account) activeId = account.id;
    document.getElementById("sam-tool-view")!.classList.toggle("hidden", !toolMode);
    for (const [key, view] of nativeChatViews) {
      if (!nativeChat || key !== id) {
        if (view instanceof NativeChatView) view.hide();
        else {
          view.root.hidden = true;
          view.root.querySelectorAll("video").forEach(video => video.pause());
        }
      }
    }
    if (nativeChat && account) {
      chatView(account).show(message?.chat_key);
    }
    updateInbox();
    renderRail();
    if (unsupported) throw new Error("Tài khoản " + account.name + " đang trỏ nhầm tới Signal. Cần cấu hình lại dịch vụ.");
    if (!local) {
      await invoke("switch_account", { accountId: id });
      if (!document.getElementById("add-modal")?.hasAttribute("open")) {
        await invoke("set_modal_open", { open: false });
      }
    }
  }).catch(reportError);
  return transitions;
}

function selectAccount(id: string) { return navigate(id); }
function openSamTool() { return navigate(null); }

function renderSamTools() {
  const catNav = document.getElementById("st-categories")!;
  const grid = document.getElementById("st-grid")!;
  const kw = (document.getElementById("st-search") as HTMLInputElement).value.toLowerCase().trim();

  const cats = ["Tất cả", "Yêu thích", ...Array.from(new Set(SAM_TOOLS.map((t) => t.cat)))];
  catNav.innerHTML = "";
  cats.forEach((c) => {
    const btn = document.createElement("button");
    btn.className = `st-cat-pill ${selectedCategory === c ? "active" : ""}`;
    btn.textContent = c;
    btn.onclick = () => {
      selectedCategory = c;
      closeToolWorkspace();
      renderSamTools();
    };
    catNav.appendChild(btn);
  });

  const filtered = SAM_TOOLS.filter((t) => {
    const matchCat =
      selectedCategory === "Tất cả" ||
      (selectedCategory === "Yêu thích" && favTools.includes(t.id)) ||
      t.cat === selectedCategory;
    const matchKw =
      !kw ||
      t.title.toLowerCase().includes(kw) ||
      t.desc.toLowerCase().includes(kw) ||
      t.cat.toLowerCase().includes(kw);
    return matchCat && matchKw;
  });

  grid.innerHTML = "";
  document.getElementById("st-grid-wrap")!.scrollTop = 0;
  if (!filtered.length) grid.textContent = "Không có công cụ phù hợp.";
  filtered.forEach((tool) => {
    const card = document.createElement("div");
    card.className = "st-card";
    card.dataset.tool = tool.id;
    card.tabIndex = 0;
    card.onkeydown = (event) => {
      if (event.target === card && (event.key === "Enter" || event.key === " ")) {
        event.preventDefault();
        card.click();
      }
    };
    const isFav = favTools.includes(tool.id);
    const starSvg = `<svg width="15" height="15" viewBox="0 0 24 24" fill="${isFav ? "currentColor" : "none"}" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m12 3.5 2.6 5.3 5.9.8-4.3 4.2 1 5.8L12 16.9 6.8 19.6l1-5.8-4.3-4.2 5.9-.8L12 3.5Z"/></svg>`;
    card.innerHTML = `
      <div>
        <div class="st-card-top">
          <span class="st-card-cat">${escapeText(tool.cat)}</span>
          <button type="button" class="st-fav-btn ${isFav ? "active" : ""}" title="Ghim công cụ yêu thích" aria-label="Ghim công cụ yêu thích">${starSvg}</button>
        </div>
        <h3>${escapeText(tool.title)}</h3>
        <p>${escapeText(tool.desc)}</p>
      </div>
    `;
    card.querySelector(".st-fav-btn")!.addEventListener("click", (e) => {
      e.stopPropagation();
      if (favTools.includes(tool.id)) {
        favTools = favTools.filter((id) => id !== tool.id);
      } else {
        favTools.push(tool.id);
      }
      localStorage.setItem("sam_fav_tools", JSON.stringify(favTools));
      renderSamTools();
    });
    card.onclick = () => openToolWorkspace(tool);
    grid.appendChild(card);
  });
}

async function openToolWorkspace(tool: SamToolItem) {
  document.getElementById("st-grid-wrap")!.classList.add("hidden");
  const ws = document.getElementById("st-workspace")!;
  ws.classList.remove("hidden");
  document.getElementById("st-ws-cat")!.textContent = tool.cat;
  document.getElementById("st-ws-title")!.textContent = tool.title;
  document.getElementById("st-ws-desc")!.textContent = tool.desc;

  const body = document.getElementById("st-ws-body")!;
  ws.scrollTop = 0;
  body.replaceChildren();
  try {
    await tool.render(body, async (textToSave) => {
      await invoke("add_note", { source: `Sam-Tool • ${tool.title}`, content: textToSave });
      await loadNotes();
    });
  } catch (error) {
    body.textContent = "Không mở được " + tool.title + ". " + String(error);
  }
}

function closeToolWorkspace() {
  document.getElementById("st-workspace")!.classList.add("hidden");
  document.getElementById("st-ws-body")!.replaceChildren();
  document.getElementById("st-grid-wrap")!.classList.remove("hidden");
}

const nativePlatforms = new Set(["qqmail_cli", "telegram", "zalo", "whatsapp", "signal"]);
const nativeChatViews = new Map<string, NativeChatView | QQMailView>();

function chatView(account: Account) {
  let view = nativeChatViews.get(account.id);
  if (!view) {
    view = account.platform === "qqmail_cli" ? new QQMailView(account.id) : new NativeChatView(account.id, account.name, renderUnifiedFeed, account.platform);
    nativeChatViews.set(account.id, view);
  }
  return view;
}

function renderUnifiedFeed() {
  const feed = Array.from(nativeChatViews.values()).flatMap(v => v.feed());
  const listEl = document.getElementById("unified-list")!;
  const totalEl = document.getElementById("unread-total")!;
  unreadCounts = {};

  let total = 0;
  for (const item of feed) {
    total += item.count;
    unreadCounts[item.account_id] = (unreadCounts[item.account_id] || 0) + item.count;
  }
  totalEl.textContent = String(total);
  renderRail();

  if (feed.length === 0) {
    listEl.innerHTML = `<div class="empty-hint">Không có tin nhắn chưa đọc</div>`;
    return;
  }

  listEl.innerHTML = "";
  for (const item of feed) {
    const card = document.createElement("div");
    card.className = "unified-item";
    card.innerHTML = `
      <div class="unified-meta">
        <span>${escapeText(item.account_name)}</span>
        <span>+${item.count}</span>
      </div>
      <div class="unified-sender">${escapeText(item.sender)}</div>
      <div class="unified-preview">${escapeText(item.preview)}</div>
    `;
    card.onclick = async () => {
      await navigate(item.account_id, item);
    };
    listEl.appendChild(card);
  }
}

async function loadNotes() {
  allNotes = await invoke<Note[]>("get_notes");
  renderNotes();
}

function renderNotes() {
  const keyword = (document.getElementById("note-search") as HTMLInputElement).value.toLowerCase();
  const listEl = document.getElementById("note-list")!;
  const filtered = allNotes.filter(
    (n) => n.content.toLowerCase().includes(keyword) || n.source.toLowerCase().includes(keyword)
  );

  listEl.innerHTML = "";
  document.getElementById("note-count")!.textContent = String(filtered.length);
  for (const note of filtered) {
    const card = document.createElement("div");
    card.className = "note-card";
    card.innerHTML = `
      <div class="note-top">
        <span class="note-title-label">${escapeText(note.source)}</span>
        <time>${escapeText(note.created_at.slice(0, 16))}</time>
      </div>
      <div class="note-body"></div>
      <div class="note-actions">
        <button type="button" data-act="copy">Sao chép</button>
        <button type="button" data-act="edit">Sửa</button>
        <button type="button" data-act="del">Xóa</button>
      </div>
    `;
    card.querySelector<HTMLElement>(".note-title-label")!.title = note.source;
    card.querySelector(".note-body")!.textContent = note.content;

    card.querySelector('[data-act="copy"]')!.addEventListener("click", async (e) => {
      await navigator.clipboard.writeText(note.content);
      const btn = e.target as HTMLButtonElement;
      btn.textContent = "Đã chép";
      setTimeout(() => (btn.textContent = "Sao chép"), 1000);
    });
    card.querySelector('[data-act="edit"]')!.addEventListener("click", () => openNoteEditor(note));
    card.querySelector('[data-act="del"]')!.addEventListener("click", async () => {
      await invoke("delete_note", { id: note.id });
      await loadNotes();
    });

    listEl.appendChild(card);
  }
}

function openNoteEditor(note: Note) {
  transitions = transitions.then(async () => {
    const dialog = document.querySelector<HTMLDialogElement>("#edit-note-modal")!;
    if (document.querySelector("dialog[open]")) return;

    const form = dialog.querySelector("form")!;
    const title = dialog.querySelector<HTMLInputElement>("#edit-note-title")!;
    const content = dialog.querySelector<HTMLTextAreaElement>("#edit-note-content")!;
    const submit = form.querySelector<HTMLButtonElement>('button[type="submit"]')!;
    const cancel = form.querySelector<HTMLButtonElement>(".btn-ghost")!;
    const error = form.querySelector<HTMLElement>('[role="alert"]')!;
    title.value = note.source;
    content.value = note.content;
    error.textContent = "";
    dialog.oncancel = event => { if (submit.disabled) event.preventDefault(); };
    cancel.onclick = () => dialog.close();
    dialog.onclose = () => {
      const current = accounts.find(account => account.id === activeId);
      if (!toolMode && current && !nativePlatforms.has(current.platform) && current.url !== "native://signal") {
        transitions = transitions.then(async () => {
          if (!toolMode && current.id === activeId && !document.querySelector("dialog[open]")) {
            await invoke("set_modal_open", { open: false });
          }
        }).catch(reportError);
      }
    };
    form.onsubmit = async event => {
      event.preventDefault();
      if (submit.disabled) return;
      error.textContent = "";
      submit.disabled = cancel.disabled = true;
      try {
        await invoke("update_note", { id: note.id, source: title.value, content: content.value });
      } catch (reason) {
        error.textContent = String(reason);
        return;
      } finally {
        submit.disabled = cancel.disabled = false;
      }
      dialog.close();
      await loadNotes().catch(reportError);
    };
    await invoke("set_modal_open", { open: true });
    dialog.showModal();
  }).catch(reportError);
}

function bindDockEdgeSync() {
  const stage = document.getElementById("center-stage")!;
  const html = document.documentElement;
  const resize = new ResizeObserver(() => syncDockEdge());
  let observedAside: Element | null = null;
  function syncDockEdge() {
    const aside = document.querySelector<HTMLElement>(".zalo:not([hidden]) .z-layout:not([hidden]) > aside");
    const edge = aside?.getClientRects().length ? aside.getBoundingClientRect().right + "px" : "";
    if (html.style.getPropertyValue("--dock-edge") !== edge) {
      if (edge) html.style.setProperty("--dock-edge", edge);
      else html.style.removeProperty("--dock-edge");
    }
  }
  function rescan() {
    syncDockEdge();
    const aside = document.querySelector(".zalo:not([hidden]) .z-layout:not([hidden]) > aside");
    if (aside !== observedAside) {
      if (observedAside) resize.unobserve(observedAside);
      observedAside = aside;
      if (aside) resize.observe(aside);
    }
  }
  resize.observe(stage);
  new MutationObserver(rescan).observe(stage, { childList: true });
  new MutationObserver(rescan).observe(stage, { subtree: true, attributes: true, attributeFilter: ["hidden"] });
  rescan();
}

async function enterApp() {
  for (const account of accounts) {
    if (["telegram","signal","zalo","whatsapp"].includes(account.platform)) chatView(account).root.hidden = true;
  }
  if (accounts.length) await selectAccount(accounts[0].id);
  else await openSamTool();
  void loadNotes().catch(reportError);
}

async function bootstrap() {
  bindShell();
  accounts = await invoke<Account[]>("get_accounts");
  renderRail();
  await enterApp();
}

function bindShell() {
  updateInbox();
  bindDockEdgeSync();
  document.getElementById("btn-theme")!.onclick = () => {
    currentTheme = currentTheme === "light" ? "dark" : "light";
    applyTheme(currentTheme);
    try { localStorage.setItem(THEME_KEY, currentTheme); } catch { /* Ignore unavailable storage. */ }
  };
  document.getElementById("btn-open-tools")!.onclick = async () => {
    if (toolMode) {
      if (activeId) await selectAccount(activeId);
    } else {
      await openSamTool();
    }
  };
  document.getElementById("st-ws-close")!.onclick = closeToolWorkspace;
  document.getElementById("st-search")!.addEventListener("input", () => {
    closeToolWorkspace();
    renderSamTools();
  });
  document.getElementById("st-toggle-inbox")!.onclick = () => {
    inboxVisible = !inboxVisible;
    updateInbox();
  };

  const btnNote = document.getElementById("btn-toggle-note")!;
  const notePanel = document.getElementById("note-panel")!;
  notePanel.classList.toggle("hidden", !noteOpen);
  btnNote.classList.toggle("active", noteOpen);
  btnNote.onclick = async () => {
    noteOpen = !noteOpen;
    btnNote.setAttribute("aria-pressed",String(noteOpen));
    btnNote.classList.toggle("active", noteOpen);
    notePanel.classList.toggle("hidden", !noteOpen);
    await invoke("toggle_note_panel", { open: noteOpen });
  };

  const composer = document.querySelector<HTMLFormElement>("#note-composer")!;
  const noteInput = document.querySelector<HTMLTextAreaElement>("#note-input")!;
  const noteTitle = document.querySelector<HTMLInputElement>("#note-title")!;
  const saveNote = document.querySelector<HTMLButtonElement>("#btn-save-note")!;
  composer.onsubmit = async event => {
    event.preventDefault();
    const content = noteInput.value.trim();
    if (saveNote.disabled || !content) return;
    saveNote.disabled = true;
    try {
      await invoke("add_note", { source: noteTitle.value, content });
      composer.reset();
      document.querySelector<HTMLInputElement>("#note-search")!.value = "";
      await loadNotes();
      document.querySelector(".note-card")?.scrollIntoView({block:"nearest",inline:"nearest"});
    } catch (error) {
      reportError(error);
    } finally {
      saveNote.disabled = false;
    }
  };

  document.getElementById("note-search")!.addEventListener("input", renderNotes);

  const modal = document.getElementById("add-modal") as HTMLDialogElement;
  document.getElementById("btn-add-account")!.onclick = async () => {
    transitions = transitions.then(async () => {
      await invoke("set_modal_open", { open: true });
      modal.showModal();
    }).catch(reportError);
  };
  document.getElementById("btn-cancel-modal")!.onclick = () => modal.close();
  modal.addEventListener("close", () => {
    const current = accounts.find(a => a.id === activeId);
    if (!toolMode && current && !nativePlatforms.has(current.platform) && current.url !== "native://signal") {
      transitions = transitions.then(async () => {
        if (!toolMode && current.id === activeId && !modal.open) await invoke("set_modal_open", { open: false });
      }).catch(reportError);
    }
  });
  document.getElementById("add-form")!.addEventListener("submit", async (e) => {
    e.preventDefault();
    const platform = (document.getElementById("new-platform") as HTMLSelectElement).value;
    const name = (document.getElementById("new-name") as HTMLInputElement).value;
    let created: Account;
    try {
      created = await invoke<Account>("add_account", { platform, name });
    } catch (error) {
      window.alert("Không thể thêm tài khoản. " + String(error));
      return;
    }
    accounts.push(created);
    modal.close();
    await selectAccount(created.id);
  });

  window.addEventListener("keydown", (e) => {
    if (document.querySelector("dialog[open]")) return;
    if (!e.defaultPrevented && !e.isComposing && (e.metaKey || e.ctrlKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "k" && !toolMode) {
      const search = document.querySelector<HTMLInputElement>(".zalo:not([hidden]) .z-layout:not([hidden]) .z-search input");
      if (search?.getClientRects().length) {
        e.preventDefault();
        search.focus();
        search.select();
      }
      return;
    }
    if (e.metaKey && e.key >= "1" && e.key <= "9") {
      const idx = parseInt(e.key, 10) - 1;
      if (accounts[idx]) {
        e.preventDefault();
        selectAccount(accounts[idx].id);
      }
    }
  });
}

applyTheme(currentTheme);
bootstrap().catch(reportError);




function profileLabel(acc: Account) {
  const same = accounts.filter(a => a.platform === acc.platform);
  const index = same.findIndex(a => a.id === acc.id);
  return same.length > 1 ? acc.name + " · Profile " + (index + 1) : acc.name;
}

function confirmRemoval(acc: Account) {
  transitions = transitions.then(async () => {
    const dialog = document.querySelector<HTMLDialogElement>("#remove-modal")!;
    if (dialog.open || !accounts.some(a => a.id === acc.id)) return;
    await invoke("set_modal_open", {open:true});
    dialog.querySelector("h3")!.textContent = "Gỡ " + profileLabel(acc) + "?";
    const submit = dialog.querySelector<HTMLButtonElement>(".btn-primary")!;
    const error = dialog.querySelector<HTMLElement>("[role=alert]")!;
    error.textContent = "";
    submit.disabled = false;
    dialog.oncancel = event => { if (submit.disabled) event.preventDefault(); };
    dialog.querySelector<HTMLButtonElement>(".btn-ghost")!.onclick = () => {
      if (!submit.disabled) dialog.close();
    };
    dialog.onclose = () => {
      const current = accounts.find(a => a.id === activeId);
      if (!toolMode && current && !nativePlatforms.has(current.platform) && current.url !== "native://signal") {
        transitions = transitions.then(async () => {
          if (!toolMode && current.id === activeId && !dialog.open)
            await invoke("set_modal_open", {open:false});
        }).catch(reportError);
      }
    };
    submit.onclick = async () => {
      submit.disabled = true;
      try {
        await invoke("delete_account", {accountId:acc.id});
      } catch (e) {
        error.textContent = "Không gỡ được profile. " + String(e);
        submit.disabled = false;
        return;
      }
      const removedActive = activeId === acc.id;
      nativeChatViews.get(acc.id)?.dispose();
      nativeChatViews.delete(acc.id);
      accounts = accounts.filter(a => a.id !== acc.id);
      if (removedActive) activeId = accounts[0]?.id || "";
      dialog.close();
      renderUnifiedFeed();
      renderRail();
      if (removedActive && !toolMode) await navigate(activeId || null);
    };
    dialog.showModal();
  }).catch(reportError);
}
