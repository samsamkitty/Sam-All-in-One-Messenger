<div align="center">

<img src="assets/banner.svg" alt="Sam Messenger — Liquid Glass Light chat window on macOS Apple Silicon" width="100%" />

<h1>Sam Messenger</h1>

[![Download DMG](https://img.shields.io/badge/Download-v0.2.12_.dmg-5E8BFF?style=for-the-badge&logo=apple&logoColor=FFFFFF&labelColor=181C23)](https://github.com/samsamkitty/Sam-All-in-One-Messenger/releases/download/v0.2.12/Sam-Messenger_0.2.12_aarch64.dmg)
[![macOS Apple Silicon](https://img.shields.io/badge/macOS_12%2B-Apple_Silicon-0B0D10?style=for-the-badge&logo=apple&logoColor=FFFFFF&labelColor=181C23)](https://github.com/samsamkitty/Sam-All-in-One-Messenger/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-Tauri_v2-5E8BFF?style=for-the-badge&logo=rust&logoColor=FFFFFF&labelColor=181C23)](https://tauri.app)
[![SQLCipher](https://img.shields.io/badge/At--rest-SQLCipher_%2B_AES--256--GCM-1B2C4E?style=for-the-badge&logo=sqlite&logoColor=7AA6FF&labelColor=181C23)](#-security-model)
[![RustSec](https://img.shields.io/badge/RustSec-Scan_results-1F7A4D?style=for-the-badge&logo=rust&logoColor=FFFFFF&labelColor=181C23)](#-security-model)
[![License: GPL v3](https://img.shields.io/badge/License-GPL--3.0-5E8BFF?style=for-the-badge&labelColor=181C23)](LICENSE)

<p><a href="README.md">🇻🇳 Tiếng Việt</a> &nbsp;|&nbsp; <b>🇺🇸 English</b></p>

<h3>Messages, mail and utilities in one macOS window.</h3>

<p>
Zalo · Telegram · Signal · WhatsApp · Messenger · QQ Mail · Quick Notes · 117 utilities<br/>
Built for Apple Silicon with <b>Rust</b> and Tauri.
</p>

<p>
  <a href="#-why-sam-messenger">Why</a> &nbsp;·&nbsp;
  <a href="#-features">Features</a> &nbsp;·&nbsp;
  <a href="#-security-model">Security</a> &nbsp;·&nbsp;
  <a href="#-architecture">Architecture</a> &nbsp;·&nbsp;
  <a href="#-installation">Install</a> &nbsp;·&nbsp;
  <a href="#-build-from-source">Build</a> &nbsp;·&nbsp;
  <a href="#-credits">Credits</a>
</p>

</div>

## What’s new in v0.2.12

- **Conversation info** and **Contacts** use solid backgrounds so messages behind do not show through when the window is narrow.
- **Menus, dialogs and popovers** also use solid backgrounds in both light and dark mode.

## What shipped in v0.2.11

- **Switching chats** in Zalo, Telegram, Signal and WhatsApp keeps the current conversation visible until the next one is ready. If you click several chats in a row, the last selection wins.
- **The conversation list** keeps unchanged rows in place when new messages arrive or unread counts change.

## What shipped in v0.2.10

- **Liquid Glass interface** with bright glass surfaces, ice borders and blue accents across the native chat views.
- **Light/Dark toggle** via the moon or sun button placed before the **+** button on the dock; your choice is saved for the next launch.
- **Dock** fixes the Sam Messenger logo overlapping dock content.
- **Signal** removes SamUNC (the local AI assistant) from the interface and fixes deleting Signal messages on this device.

## What shipped in v0.2.9

- **Sam Messenger** is the new app name. The blue S logo appears above conversation search and on the macOS app icon.
- **Industrial interface** pairs graphite panels with steel-toned dividers and blue selection accents. Account tabs and utility buttons share a compact bottom bar with unread counts and drag-to-reorder account tabs. Press `⌘K` to focus conversation search.
- **Quick Notes** supports free-text titles and editing existing titles and content. Notes are listed newest first, with search, copy and delete available.

## What shipped in v0.2.8

- **Signal** shows upload progress, MB/s and estimated time remaining. Timeouts track activity. After a network drop the worker tries to resume at the server-confirmed offset within the same upload session. Quitting the app ends the session.
- **Telegram** accepts files dropped into the chat and validates the auto-delete interval. **WhatsApp and Signal** pass voice notes through private files to reduce memory copies.
- **Sam-Tool** handles leading zeros in Vietnamese currency amounts, checks the 18-digit limit and password length, and clears the workspace when a tool closes.
- **Security** changes restrict the origin of macOS app commands, redact raw Signal errors from logs and replace four yanked Rust package versions.

| Platform | Sam Messenger upload limits |
| --- | --- |
| Zalo | 10 MiB per image, 1 GiB per video or regular file |
| Telegram | 2 GB per original file. Albums support 2–10 photos up to 10 MiB each |
| WhatsApp | 25 MiB per file, one file per message |
| Signal | 100 MiB per file, up to 10 files per message |

---

<table>
  <tr>
    <td align="center" width="25%"><h2>6</h2><sub>chat &amp; mail platforms</sub></td>
    <td align="center" width="25%"><h2>4</h2><sub>pure Rust protocol cores</sub></td>
    <td align="center" width="25%"><h2>117</h2><sub>Sam-Tool utilities</sub></td>
    <td align="center" width="25%"><h2>482</h2><sub>tests passed</sub></td>
  </tr>
</table>

> [!NOTE]
> Built for **macOS Apple Silicon** (`aarch64`, macOS 12+). Voice and video calling are intentionally omitted — Sam Messenger is focused on fast messaging, file workflows, and everyday productivity without bloat.

---

## ⚡ Why Sam Messenger?

<table>
  <tr>
    <td width="50%" valign="top">
      <h4>🦀 Four native protocols</h4>
      Zalo (<code>zalux</code>), Telegram (<code>grammers</code>), Signal (<code>presage</code>) and WhatsApp (<code>wa-rs</code>) connect directly to their services in Rust.
    </td>
    <td width="50%" valign="top">
      <h4>🔐 Hardened from IPC down to disk</h4>
      Sam Messenger checks the IPC caller, restricts file access and encrypts local databases with <code>SQLCipher</code>.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h4>🎯 Instant on every click</h4>
      The UI uses <code>DocumentFragment</code>, chat caching and hover prefetch. Signal has a separate outbound queue.
    </td>
    <td width="50%" valign="top">
      <h4>🎨 Liquid Glass interface</h4>
      Bright glass surfaces, ice borders and blue selection accents across the native chat views, with Light/Dark switching and a saved preference. Drag-and-drop, <code>⌘V</code> screenshot paste, and an album lightbox with a floating bottom dock.
    </td>
  </tr>
</table>

---

## 🧩 Features

| Platform | Core | Capabilities |
| :--- | :--- | :--- |
| **Zalo** | `zalux-r` · Rust | Auto-rotating QR login · 1-on-1 & group chat · quoted replies · recall / delete · reactions · stickers / GIFs · multi-file send · E2EE voice · category labels · polls · reminders · contact cards · VietQR · synced media vault · PIN-hidden chats |
| **Telegram** | `grammers` · MTProto | QR + 2FA · Folders · Topics · Polls & Quizzes · message translation · forward without sender/caption (Nicegram-style) · scheduled messages · Saved Messages & GIFs · Cloud Drafts · Auto-Delete · active sessions · Stories · global search · encrypted media playback |
| **Signal** | `presage` + `libsignal` · sidecar | QR linking · history transfer · @mentions · receipts · GroupsV2 · polls · stickers · voice notes · Stories · disappearing and view-once messages · reconnect |
| **WhatsApp** | `wa-rs` · Multi-Device | Multi-Device QR · sync + `.txt`/`.zip` import · reactions · edit & revoke · forward · search · PTT voice · polls · disappearing 24h/7d/90d · pin / archive / mark unread · block · group management |
| **Messenger** | Isolated WebView | `messenger.com` per isolated profile — full E2EE, messaging, media, polls; **zero IPC access** to the app |
| **QQ Mail** | `qqmail-cli` | Two-pane native inbox inside Sam Messenger, folder/unread/subject filters, auth code stored in macOS Keychain |
| **Quick Notes** | Rust + `SQLCipher` | Free-text titles, editing, instant search, copy and delete, encrypted locally |

<details>
<summary><b>🧰 Sam-Tool — 117 utilities across 10 categories</b></summary>

<br />

Most tools process data locally. VietQR sends the payment details you enter to `img.vietqr.io` to generate the QR image.

| Category | Examples |
| :--- | :--- |
| **Vietnam** | Number-to-Vietnamese words, diacritic stripper, TCVN3/VNI ↔ Unicode, VietQR, 3×4/4×6 ID photos, Gross ↔ Net salary, 6-tier EVN electricity bill, group bill splitter, CCCD decoder, A4 receipt/quote builder |
| **Image & Design** | JPG/PNG/WebP compression & conversion, pixel/% resize |
| **PDF & Documents** | Inspect, split, merge, and extract text from PDFs |
| **Data & CSV** | Format, convert, and validate CSV/JSON |
| **Developer** | Format/minify, Regex tester, Base64/URL/JWT |
| **Security & Misc** | Strong password generator, SHA/HMAC, QR code |
| **Text** | Word counter, diff, normalizer, HTML stripper |
| **Math** | Compound interest, break-even point, durations |
| **Unit conversions** | Units and temperatures |
| **Feng Shui & Lunar** | Sexagenary cycle, Five Elements, lunar calendar, numerology, license plate lookup |

</details>

---

## 🛡 Security Model

Sam Messenger hosts **third-party web pages** (Messenger, ChatGPT, Gemini, DeepSeek, Drive) alongside your **private messages**. The architecture treats every remote page as untrusted and enforces multiple independent barriers.

| Threat | Defense |
| :--- | :--- |
| Remote pages invoking app commands | Tauri grants capabilities to the `shell` webview. On macOS, `shell()` checks the label and `tauri://localhost` origin. Debug builds also allow `http://127.0.0.1:1426`. |
| Embedded content | CSP limits scripts to bundled assets and blocks frames and objects. `on_navigation` restricts shell navigation. |
| Attachment access | Dropped or pasted file paths receive a 15-minute grant. |
| Other macOS accounts reading app files | App and workers use `umask 077`, private directories `0700` and files `0600`. |
| Local data storage | SQLCipher for the main database, WhatsApp, Signal and Zalo. AES-256-GCM for Telegram sessions and media cache. |

**v0.2.8 dependency checks.** `npm audit` and `cargo audit` reported zero entries in the vulnerability category. RustSec still flagged nine `unsound` warnings for `heapless 0.7.17` in the Signal dependency tree and four unmaintained libraries across the two lockfiles (`atomic-polyfill`, `bincode`, `chrono`, `proc-macro-error2`).

<details>
<summary><b>Encryption at rest details</b></summary>

<br />

| Component | Mechanism |
| :--- | :--- |
| `localchat.db` (notes, accounts) | SQLCipher, verified via `cipher_version` on every open; legacy DBs auto-migrate with `integrity_check` |
| WhatsApp `session.db` / `archive.db` | SQLCipher; 32-byte key passed over `stdin`, never on CLI args |
| Signal `signal.db` | SQLCipher (`presage-store-sqlite`), WAL + `busy_timeout(30s)` |
| Zalo | SQLCipher with per-account HKDF-derived keys; legacy plaintext backups are sealed in place |
| Telegram | Seekable AES-256-GCM encrypted session & media playback cache |
| Temp files (clipboard, voice) | `0700` directories, `0600` files, auto-cleaned |

Profiles and account data live outside the application bundle in `~/Library/Application Support/com.sam.aio/` and `~/Library/WebKit/com.sam.aio/`.

</details>

---

## 🏗 Architecture

<div align="center">
  <img src="assets/architecture.en.svg" alt="Sam Messenger Security Architecture & Rust Core" width="100%" />
</div>

- **Minimal frontend** — only 2 runtime dependencies (`lottie-web` for TGS stickers, `qrcode`).
- **Dedicated Signal sidecar** — `presage` and the main app's SQLCipher require different `libsqlite3-sys` versions, so Signal runs as an isolated child process over `stdio` JSON.
- **Signal connectivity** — the worker queues sends and reuses the timestamp on retry to reduce duplicates. It tries to reconnect after wake or a closed receive stream. An unlinked device needs a new QR link.

---

## 📦 Installation


1. Download [**Sam-Messenger_0.2.12_aarch64.dmg**](https://github.com/samsamkitty/Sam-All-in-One-Messenger/releases/download/v0.2.12/Sam-Messenger_0.2.12_aarch64.dmg) for Apple Silicon (macOS 12+). The [release page](https://github.com/samsamkitty/Sam-All-in-One-Messenger/releases/tag/v0.2.12) also lists the [SHA-256 file](https://github.com/samsamkitty/Sam-All-in-One-Messenger/releases/download/v0.2.12/Sam-Messenger_0.2.12_aarch64.dmg.sha256).
2. Quit Sam Messenger, open the DMG and drag **Sam Messenger.app** to **Applications**. Replace the existing copy when prompted. The upgrade uses the existing profiles and notes.

> [!NOTE]
> The app uses ad hoc signing and has not been notarized by Apple.

### Telegram setup

Both the DMG and source builds require a local `~/Library/Application Support/Sam-AIO-Developer/api.conf` file on each Mac that uses Telegram. Starting with v0.2.8, the app reads the file at runtime. The installer excludes Telegram API credentials. Keep your existing file when upgrading.

Get your application credentials from [my.telegram.org/apps](https://my.telegram.org/apps). Create the directory if needed and save `api_id` on line 1 and `api_hash` on line 2 as plain text. Set file permissions to `0600` and restart Sam Messenger. Keep the file private.

---

## 🔧 Build from Source

**Prerequisites:** macOS 12+ · Xcode Command Line Tools · Rust stable (Edition 2024) · Node.js 20+ · `brew install cmake`

For Telegram, follow [Telegram setup](#telegram-setup). To bundle QQ Mail, place `qqmail-cli` at `~/.local/bin/qqmail-cli` before building.

```bash
npm ci
npx tsc --noEmit -p . && npm run build
node --test tests/sam_tools.test.mjs
(cd src-tauri && cargo test --locked)
(cd signal-worker && cargo test --locked)
npm audit
(cd src-tauri && cargo audit)
(cd signal-worker && cargo audit)
npm run tauri build
```

**482 checks passed** for v0.2.8, covering 60 backend tests, 58 Signal tests, 308 Zalo App tests, 38 Zalo Core tests and 5 Sam-Tool tests. The default commands above run a subset. Messaging tests used fixtures and simulated queues. Eight Zalo App tests requiring live accounts were skipped.

Have an Apple Developer ID certificate? Set `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, and `APPLE_TEAM_ID` before running `npm run tauri build` — Tauri handles signing and notarization automatically.

<details>
<summary><b>Repository layout</b></summary>

```text
.
├── .github/
│   ├── workflows/signal-ci.yml   # macOS CI: tests, release build & Signal QR smoke test
│   └── signal-smoke.py           # empty-profile Signal link-QR smoke check
├── assets/
│   ├── banner.svg         # project banner
│   ├── architecture.svg
│   └── architecture.en.svg
├── index.html
├── src/                    # Frontend TypeScript + CSS
│   ├── main.ts             # bottom navigation, profiles, unified inbox, quick notes
│   ├── zalo.ts             # unified chat UI (Zalo / Telegram / Signal / WhatsApp)
│   ├── zalo_tools.ts       # Zalo tools & photo albums
│   ├── telegram_media.ts   # media, Lottie stickers, lightbox
│   ├── qqmail.ts           # two-pane QQ Mail reader
│   └── sam_tools.ts        # 117 utilities
├── signal-worker/          # Signal sidecar (sam-signal)
│   ├── src/{main,groups,media,transfer,upload}.rs
│   └── vendor/libsignal-service-rs/  # per-recipient 429 group cooldown patch
└── src-tauri/              # Rust backend (Tauri v2)
    ├── build.rs            # builds sam-signal, bundles qqmail-cli
    ├── capabilities/       # IPC restricted strictly to shell UI
    ├── tauri.conf.json     # CSP, bundle, externalBin sidecars
    ├── zalux/              # Zalo protocol core (derived from zalux-r)
    └── src/
        ├── main.rs · signal9.rs (shell guard) · chat9.rs · clip.rs (path grants)
        ├── db.rs · vault.rs · local_key.rs
        ├── zalo.rs · telegram*.rs · whatsapp*.rs · wa_*.rs
        └── qqmail.rs · tools.rs · sam_bridge.rs
```

</details>

---

## 📝 Changelog

| Version | Highlights |
| :--- | :--- |
| **0.2.12** | Solid backgrounds for conversation info, contacts, menus, dialogs and popovers in both light and dark mode. |
| **0.2.11** | Reduced flicker when switching chats and refreshing the conversation list in Zalo, Telegram, Signal and WhatsApp. |
| **0.2.10** | Liquid Glass interface, Light/Dark toggle before **+** with saved preference, dock logo overlap fix, SamUNC removed from Signal, and a fix for deleting Signal messages on this device. |
| **0.2.9** | Sam Messenger name and logo, industrial UI, bottom account tabs, and editable notes with custom titles. |
| **0.2.8** | Signal upload progress and resume, Telegram file drops, voice note and Sam-Tool fixes, tighter IPC checks. |
| **0.2.7** | Group mentions across four platforms, WhatsApp history recovery, Telegram group links and media fixes. |
| **0.2.6** | Signal uploads two files concurrently, reconnects automatically and releases the database after an unexpected app exit. Updated chat and Sam-Tool interfaces. |
| **0.2.5** | Per-recipient **HTTP 429 cooldown** inside `libsignal-service-rs` (`signal-worker/vendor/libsignal-service-rs`, honors `Retry-After` `PT600S`, skips cooling-down group members with zero `get_pre_key` spam or stalls) · stop blind 500ms retries on `RateLimitExceeded` |
| **0.2.4** | Fix Signal group sends & edits getting stuck on `Unconfirmed` despite reaching mobile (handle single-member partial group errors in `send_group_body`, auto `clear_sessions` on `UntrustedIdentity`, save locally, and log raw errors to `worker.log`) |
| **0.2.3** | Signal worker diagnostics (`worker.log`, mode `0600`, rotated at `1 MB`, never logs messages/keys/QR) · stage-specific startup failure messages (DB vs saved session) · non-fatal `purge` & malformed JSON handling · macOS GitHub Actions CI (`15` tests + release build + live QR smoke test) — contributed by [@kng1394](https://github.com/kng1394) (`Ti`) |
| **0.2.2** | Graceful Signal handling for unlinked devices (`401`/`403`) & offline startups: local history stays readable, clear banner + one-click **Log Out** to re-scan QR, zero error-screen crashes or reconnect spam |
| **0.2.1** | Signal **group `@mentions`** · non-blocking Signal worker, wall-vs-monotonic sleep detection, dedup-safe sends · remote WebView IPC lockdown + `shell()` guard on 18/18 commands · strict CSP · attachment path grants · `umask 077` · legacy Zalo backup sealing · all RustSec advisories patched (`rusqlite 0.43`, `tungstenite 0.30`, `zip 9`, `curve25519-dalek 5`, `jxl-oxide 0.12`, `serde_json 1.0.157`) |
| **0.2.0** | 4 Rust protocol backends · Obsidian Signal dark UI · `O(1)` conversation switching · bottom-dock lightbox · WhatsApp Desktop parity · Telegram + Nicegram features · isolated Messenger WebView · 111 Sam-Tool utilities |

---

## 🙏 Credits

### Contributors

| Contributor | Contributions |
| :--- | :--- |
| **[@kng1394](https://github.com/kng1394)** (`Ti`) | Signal worker diagnostics (`worker.log`, `0600`, `1 MB` rotation), stage-specific startup error messages, non-fatal expiry purge & malformed command handling, and macOS Signal CI + live QR smoke test (`c5a5088`, `d9e81d6`). |

### Upstream Projects & Libraries

Sam Messenger stands on the shoulders of giants. Full credit and gratitude to the upstream authors:

| Project / Crate | Author / Source | Role in Sam Messenger | Upstream License |
| :--- | :--- | :--- | :--- |
| **[zalux-r](https://github.com/todo-laterx/zalux-r)** | Zalux contributors (`todo-laterx`) | Rust Zalo protocol & app core (`src-tauri/zalux/`, derived from `d4e486d` with patches up to `b731a62` — see [NOTICE.md](src-tauri/zalux/NOTICE.md)). | `GPL-3.0-only` |
| **[grammers](https://github.com/Lonami/grammers)** | Lonami & contributors (`v0.12.0`) | Pure Rust MTProto client for Telegram (`grammers-client`, `grammers-session`). | `MIT` / `Apache-2.0` |
| **[presage](https://github.com/whisperfish/presage)** & **[libsignal-service-rs](https://github.com/whisperfish/libsignal-service-rs)** | Whisperfish & Presage contributors (`81815abf`, `e4b545d5`) | Pure Rust Signal client (`presage`, `presage-store-sqlite`), SQLCipher `rusqlite` fork & local 429 cooldown patch at `signal-worker/vendor/libsignal-service-rs`. | `AGPL-3.0` |
| **[libsignal](https://github.com/signalapp/libsignal)** & **[SparsePostQuantumRatchet](https://github.com/signalapp/SparsePostQuantumRatchet)** | Signal Messenger (`v0.108.2`, `v1.7.0`) | Signal E2EE cryptography, backup & account key decryption, plus **[signalapp/boring](https://github.com/signalapp/boring)** (`signal-v5.4.0`). | `AGPL-3.0` |
| **[homun-app/wa-rs](https://github.com/homun-app/wa-rs)** *(fork of **[oxidezap/whatsapp-rust](https://github.com/oxidezap/whatsapp-rust)**)* | Homun & OxideZap contributors (`e305789`) | Pure Rust WhatsApp Multi-Device protocol core (`whatsapp-rust`, `whatsapp-rust-sqlite-storage`). | Per upstream |
| **[qqmail-cli](https://github.com/situker/qqmail-cli)** | `situker` | QQ Mail CLI reader (JSON schema v1 + Keychain). | Per upstream |
| **[Tauri v2](https://github.com/tauri-apps/tauri)** | Tauri Programme | Lightweight Rust desktop application framework. | `MIT` / `Apache-2.0` |
| **[rusqlite](https://github.com/rusqlite/rusqlite)** & **[SQLCipher](https://github.com/sqlcipher/sqlcipher)** | rusqlite contributors & Zetetic LLC | Local SQLite storage and full-database encryption. | `MIT` / `BSD-3-Clause` |
| **[tungstenite-rs](https://github.com/snapview/tungstenite-rs)** & **[rustls](https://github.com/rustls/rustls)** | Snapview & rustls contributors | WebSocket + TLS transport for Zalo. | `MIT` / `Apache-2.0` / ISC |
| **[RustCrypto](https://github.com/RustCrypto)** & **[ring](https://github.com/briansmith/ring)** | RustCrypto & Brian Smith | `AES-256-GCM` for Telegram session/media cache and TLS crypto. | `MIT` / `Apache-2.0` / ISC |
| **[image-rs](https://github.com/image-rs/image)**, **[lopdf](https://github.com/J-F-Liu/lopdf)**, **[zip-rs](https://github.com/zip-rs/zip2)**, **[objc2](https://github.com/madsmtm/objc2)** | Rust community | Image, PDF, ZIP processing, and macOS `NSPasteboard` bindings. | `MIT` / `Apache-2.0` |
| **[lottie-web](https://github.com/airbnb/lottie-web)**, **[node-qrcode](https://github.com/soldair/node-qrcode)**, **[Vite](https://github.com/vitejs/vite)** | Airbnb, soldair, Evan You & contributors | TGS stickers, QR rendering, and frontend bundling. | `MIT` |

> If any upstream author would like attribution adjusted or expanded, please open an Issue or Pull Request.

---

## ⚖ License & Disclaimer

- **License:** [GNU GPL v3.0](LICENSE), compatible with bundled copyleft components (`zalux-r` `GPL-3.0-only`, `presage` / `libsignal` `AGPL-3.0` — see [NOTICE.md](src-tauri/zalux/NOTICE.md)).
- **Disclaimer:** Sam Messenger is an independent open-source project and is **not affiliated with, sponsored by, or endorsed by** Zalo (VNG), Telegram, Signal Foundation, WhatsApp / Facebook (Meta), or Tencent (QQ Mail). All trademarks belong to their respective owners. You use third-party clients with your personal accounts at your own responsibility.

<div align="center">
<br />
<sub>Built with 🦀 Rust · Tauri v2 · SQLCipher — on Apple Silicon.</sub>
</div>
