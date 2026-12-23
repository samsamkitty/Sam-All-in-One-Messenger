type Address = { name?: string; email: string };
type Envelope = { id: string; subject?: string; from?: Address[]; date?: string };
type Message = Envelope & {
  body?: string;
  truncated?: boolean;
  attachments?: { filename: string }[];
};
type MailPage = { envelopes?: Envelope[]; page: { next_before_uid?: number } };

function senderLine(mail: Envelope) {
  const sender = mail.from?.map(({ name, email }) => name ? `${name} <${email}>` : email).join(", ");
  const date = mail.date ? new Date(mail.date) : null;
  return [sender, date && Number.isFinite(date.getTime()) && date.getFullYear() > 1
    ? date.toLocaleString("vi-VN") : ""].filter(Boolean).join(" · ");
}

export class QQMailView {
  root = document.createElement("section");
  private restore: (() => Promise<void>) | undefined;

  constructor(profile: string) {
    this.root.className = "qq-inbox";
    this.root.innerHTML = `
      <form class="qq-login" autocomplete="off" hidden>
        <h2>QQ Mail</h2>
        <p>Trên mail.qq.com, vào Cài đặt → Tài khoản, bật IMAP và tạo mã ủy quyền (授权码).</p>
        <input type="email" placeholder="Địa chỉ QQ Mail" aria-label="Email" required>
        <input type="password" placeholder="Mã ủy quyền 16 ký tự" aria-label="Mã ủy quyền" autocomplete="off" required>
        <button class="btn-primary">Mở hộp thư</button>
        <small>Chế độ chỉ đọc · Mã ủy quyền lưu trong Keychain</small>
      </form>
      <div class="qq-box" hidden>
        <header>
          <select aria-label="Thư mục"></select>
          <button class="btn-ghost" type="button" data-refresh>Làm mới</button>
          <button class="btn-ghost" type="button" data-logout>Đăng xuất</button>
          <form class="qq-filter">
            <input type="search" maxlength="250" placeholder="Tìm theo tiêu đề" aria-label="Tìm theo tiêu đề">
            <label><input type="checkbox"> Chưa đọc</label>
            <button class="btn-ghost">Tìm</button>
          </form>
        </header>
        <div class="qq-list">
          <div class="qq-rows"></div>
          <button type="button" data-more hidden>Thư cũ hơn</button>
        </div>
        <article aria-label="Nội dung thư"></article>
      </div>
      <p role="status"></p>`;
    document.getElementById("center-stage")!.append(this.root);
    const form = this.root.querySelector<HTMLFormElement>(".qq-login")!;
    const [email, code] = form.querySelectorAll("input");
    const status = this.root.querySelector<HTMLElement>("[role=status]")!;
    const box = this.root.querySelector<HTMLElement>(".qq-box")!;
    const folder = box.querySelector("select")!;
    const filter = box.querySelector("form")!;
    const [subject, unread] = filter.querySelectorAll("input");
    const rows = box.querySelector(".qq-rows")!;
    const more = box.querySelector<HTMLButtonElement>("[data-more]")!;
    const article = box.querySelector("article")!;

    const invoke = <T>(op: string, args: object = {}) =>
      window.__TAURI__.core.invoke<T>("qq_mail", { profile, request: { op, ...args } });

    const showMailbox = (connected: boolean) => {
      box.hidden = !connected;
      form.hidden = connected;
    };

    const run = async (action: () => Promise<void>) => {
      if (this.root.hasAttribute("aria-busy")) return;
      this.root.setAttribute("aria-busy", "true");
      status.textContent = "Đang xử lý…";
      try {
        await action();
        status.textContent = "";
      } catch (error) {
        status.textContent = String(error);
      } finally {
        this.root.removeAttribute("aria-busy");
      }
    };

    let next = 0;
    let query = { folder: "INBOX", subject: "", unread: false };
    const load = async (append = false) => {
      const page = await invoke<MailPage>("list", { ...query, before: append ? next : 0 });
      if (!append) {
        rows.replaceChildren();
        article.textContent = "Chọn thư để đọc";
      }
      for (const mail of page.envelopes ?? []) {
        const button = document.createElement("button");
        const title = document.createElement("strong");
        const sender = document.createElement("small");
        title.textContent = mail.subject || "(Không có tiêu đề)";
        sender.textContent = senderLine(mail);
        button.append(title, sender);
        button.onclick = () => void run(async () => {
          const message = await invoke<Message>("read", { id: mail.id });
          const heading = document.createElement("h2");
          const metadata = document.createElement("small");
          const body = document.createElement("div");
          heading.textContent = message.subject || title.textContent;
          metadata.textContent = senderLine(message) || sender.textContent;
          body.textContent = message.body || "Thư này không có nội dung văn bản";
          article.replaceChildren(heading, metadata, body);
          if (message.truncated) article.append("Nội dung vượt quá giới hạn hiển thị");
          if (message.attachments?.length) {
            const files = document.createElement("p");
            files.textContent = `Tệp đính kèm · ${message.attachments.map(file => file.filename).join(", ")}`;
            article.append(files);
          }
          article.scrollTop = 0;
          rows.querySelector("[aria-current]")?.removeAttribute("aria-current");
          button.setAttribute("aria-current", "true");
        });
        rows.append(button);
      }
      next = page.page.next_before_uid ?? 0;
      more.hidden = !next;
      if (!rows.childElementCount) article.textContent = "Không có thư phù hợp";
    };

    const reload = async () => {
      next = 0;
      more.hidden = true;
      rows.replaceChildren();
      article.replaceChildren();
      query = { folder: folder.value || "INBOX", subject: subject.value.trim(), unread: unread.checked };
      await load();
    };

    const loadFolders = async () => {
      const result = await invoke<{ folders?: { name: string; attributes?: string[] }[] }>("folders");
      const selected = folder.value;
      folder.replaceChildren(new Option("Hộp thư đến", "INBOX"));
      for (const item of result.folders ?? []) {
        if (item.name.toUpperCase() !== "INBOX" && !item.attributes?.includes("\\Noselect")) {
          folder.add(new Option(item.name, item.name));
        }
      }
      if (Array.from(folder.options).some(option => option.value === selected)) folder.value = selected;
    };

    const open = async () => {
      showMailbox(true);
      await reload();
      await loadFolders();
    };

    this.restore = () => run(async () => {
      showMailbox(false);
      if (await invoke<{ email: string } | null>("status")) await open();
    });
    form.onsubmit = event => {
      event.preventDefault();
      const credentials = { email: email.value, code: code.value };
      code.value = "";
      void run(async () => {
        await invoke("login", credentials);
        await open();
      });
    };
    filter.onsubmit = event => {
      event.preventDefault();
      void run(reload);
    };
    folder.onchange = () => {
      if (this.root.hasAttribute("aria-busy")) folder.value = query.folder;
      else void run(reload);
    };
    more.onclick = () => void run(() => load(true));
    box.querySelector("[data-refresh]")!.addEventListener("click", () => void run(async () => {
      await reload();
      await loadFolders();
    }));
    box.querySelector("[data-logout]")!.addEventListener("click", () => void run(async () => {
      await invoke("logout");
      showMailbox(false);
      form.reset();
      filter.reset();
      folder.replaceChildren(new Option("Hộp thư đến", "INBOX"));
      rows.replaceChildren();
      article.replaceChildren();
    }));
  }

  show() {
    this.root.hidden = false;
    const restore = this.restore;
    this.restore = undefined;
    void restore?.();
  }
  feed() { return []; }
  dispose() { this.root.remove(); }
}
