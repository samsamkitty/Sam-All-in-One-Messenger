<div align="center">

<img src="assets/banner.svg" alt="Sam-AIO — All-in-One Native Desktop Messenger, Mail & Offline Utilities" width="100%" />

<br />
<br />

[![Download DMG](https://img.shields.io/badge/Download-v0.2.7_.dmg-5E8BFF?style=for-the-badge&logo=apple&logoColor=FFFFFF&labelColor=181C23)](https://github.com/samsamkitty/Sam-All-in-One-Messenger/releases/download/v0.2.7/Sam-AIO_0.2.7_aarch64.dmg)
[![macOS Apple Silicon](https://img.shields.io/badge/macOS_12%2B-Apple_Silicon-0B0D10?style=for-the-badge&logo=apple&logoColor=FFFFFF&labelColor=181C23)](https://github.com/samsamkitty/Sam-All-in-One-Messenger/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-Tauri_v2-5E8BFF?style=for-the-badge&logo=rust&logoColor=FFFFFF&labelColor=181C23)](https://tauri.app)
[![SQLCipher](https://img.shields.io/badge/At--rest-SQLCipher_%2B_AES--256--GCM-1B2C4E?style=for-the-badge&logo=sqlite&logoColor=7AA6FF&labelColor=181C23)](#-security-model)
[![RustSec](https://img.shields.io/badge/cargo_audit-0_advisories-1F7A4D?style=for-the-badge&logo=rust&logoColor=FFFFFF&labelColor=181C23)](#-security-model)
[![License: GPL v3](https://img.shields.io/badge/License-GPL--3.0-5E8BFF?style=for-the-badge&labelColor=181C23)](LICENSE)

<p><a href="README.md">🇻🇳 Tiếng Việt</a> &nbsp;|&nbsp; <b>🇺🇸 English</b></p>

<h3>One window. Six messaging platforms. Zero Electron. Zero leaks.</h3>

<p>
Zalo · Telegram · Signal · WhatsApp · Messenger · QQ Mail · Quick Notes · 111 offline utilities<br/>
— packed into a single native macOS app written in <b>Rust</b>, speaking native protocols, encrypting everything at rest.
</p>

<p>
  <a href="#-why-sam-aio">Why</a> &nbsp;·&nbsp;
  <a href="#-features">Features</a> &nbsp;·&nbsp;
  <a href="#-security-model">Security</a> &nbsp;·&nbsp;
  <a href="#-architecture">Architecture</a> &nbsp;·&nbsp;
  <a href="#-installation">Install</a> &nbsp;·&nbsp;
  <a href="#-build-from-source">Build</a> &nbsp;·&nbsp;
  <a href="#-credits">Credits</a>
</p>

</div>

## What’s new in v0.2.7

- **Group mentions.** Type `@` or click **@** in Zalo, Telegram, WhatsApp or Signal. Search without Vietnamese accents, then click a member or use ↑ ↓ and Enter. Zalo also supports `@all`.
- **WhatsApp.** **Đồng bộ chat** checks the open conversation for gaps and requests the last seven days of history. The app shows the countdown and result. Recovery depends on the history WhatsApp returns.
- **Telegram.** Open public group links and invitations to go to a chat you already joined or preview the group before joining.
- **Signal.** Mentions retain the selected member’s ID even with duplicate names or emoji before a tag. Mention a member in an attachment caption or click a received tag to mention them again.
- **Photos and videos.** WhatsApp sends MP4 files as videos. Zalo avoids duplicate sends when pasting an image.

| Platform | Sam-AIO upload limits |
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
    <td align="center" width="25%"><h2>111</h2><sub>offline utilities</sub></td>
    <td align="center" width="25%"><h2>0</h2><sub>known RustSec advisories</sub></td>
  </tr>
</table>

> [!NOTE]
> Built for **macOS Apple Silicon** (`aarch64`, macOS 12+). Voice and video calling are intentionally omitted — Sam-AIO is focused on fast messaging, file workflows, and everyday productivity without bloat.

---

## ⚡ Why Sam-AIO?

<table>
  <tr>
    <td width="50%" valign="top">
      <h4>🦀 Native protocols, not six browser tabs</h4>
      Zalo (<code>zalux</code>), Telegram (<code>grammers</code>), Signal (<code>presage</code>), and WhatsApp (<code>wa-rs</code>) speak directly to their servers in Rust. No sixfold Chromium overhead, no spinning fans.
    </td>
    <td width="50%" valign="top">
      <h4>🔐 Hardened from IPC down to disk</h4>
      Third-party web views cannot reach app commands. Every command verifies its caller. Strict CSP. Data at rest is encrypted with <code>SQLCipher</code> / <code>AES-256-GCM</code> under <code>0700/0600</code> permissions.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h4>🎯 Instant on every click</h4>
      <code>O(1)</code> conversation switching, single-commit <code>DocumentFragment</code> rendering, 30-chat LRU cache, and hover prefetch. Outbound Signal sends never block the receive loop.
    </td>
    <td width="50%" valign="top">
      <h4>🎨 Obsidian Signal</h4>
      One cohesive dark palette across every platform — <code>#0B0D10</code> · <code>#111419</code> · <code>#5E8BFF</code>. Drag-and-drop, <code>⌘V</code> screenshot paste, and an album lightbox with a floating bottom dock.
    </td>
  </tr>
</table>

---

## 🧩 Features

| Platform | Core | Capabilities |
| :--- | :--- | :--- |
| **Zalo** | `zalux-r` · Rust | Auto-rotating QR login · 1-on-1 & group chat · quoted replies · recall / delete · reactions · stickers / GIFs · multi-file send · E2EE voice · category labels · polls · reminders · contact cards · VietQR · synced media vault · PIN-hidden chats |
| **Telegram** | `grammers` · MTProto | QR + 2FA · Folders · Topics · Polls & Quizzes · message translation · forward without sender/caption (Nicegram-style) · scheduled messages · Saved Messages & GIFs · Cloud Drafts · Auto-Delete · active sessions · Stories · global search · encrypted media playback |
| **Signal** | `presage` + `libsignal` · sidecar | QR linking + history transfer · **group `@mentions`** · delivery/read receipts · full GroupsV2 · polls · stickers · voice notes · Stories · disappearing & view-once messages · **dedup-safe retries** · **sleep-aware reconnect & graceful unlinked recovery** |
| **WhatsApp** | `wa-rs` · Multi-Device | Multi-Device QR · sync + `.txt`/`.zip` import · reactions · edit & revoke · forward · search · PTT voice · polls · disappearing 24h/7d/90d · pin / archive / mark unread · block · group management |
| **Messenger** | Isolated WebView | `messenger.com` per isolated profile — full E2EE, messaging, media, polls; **zero IPC access** to the app |
| **QQ Mail** | `qqmail-cli` | Two-pane native inbox inside Sam-AIO, folder/unread/subject filters, auth code stored in macOS Keychain |
| **Quick Notes** | Rust + `SQLCipher` | Source-tagged notes, pinning, instant search, encrypted locally |

<details>
<summary><b>🧰 Sam-Tool — 111 offline utilities across 10 categories</b></summary>

<br />

Runs completely offline (`lopdf`, `image`, `csv`, `zip`, `webp` + TypeScript). Nothing leaves your Mac — except VietQR, which is clearly labeled before generating.

| Category | Examples |
| :--- | :--- |
| **Vietnam** | Number-to-Vietnamese words, diacritic stripper, TCVN3/VNI ↔ Unicode, VietQR, 3×4/4×6 ID photos, Gross ↔ Net salary, 6-tier EVN electricity bill, group bill splitter, CCCD decoder, A4 receipt/quote builder |
| **Image & Design** | JPG/PNG/WebP compression & conversion, pixel/% resize |
| **PDF & Documents** | Inspect, split, merge, and extract text from PDFs |
| **Data & CSV** | Format, convert, and validate CSV/JSON |
| **Developer** | Format/minify, Regex tester, Base64/URL/JWT |
| **Security & Misc** | Strong password generator, SHA/HMAC, QR code |
| **Text** | Word counter, diff, normalizer, HTML stripper |
| **Math & Units** | Unit conversions and quick calculators |
| **Feng Shui & Lunar** | Sexagenary cycle, Five Elements, lunar calendar, numerology, license plate lookup |

</details>

---

## 🛡 Security Model

Sam-AIO hosts **third-party web pages** (Messenger, ChatGPT, Gemini, DeepSeek, Drive) alongside your **private messages**. The architecture treats every remote page as untrusted and enforces multiple independent barriers.

| Threat | Defense |
| :--- | :--- |
| Embedded web page invokes app commands to read notes, accounts, or chats | **Zero IPC** — Tauri capabilities are granted exclusively to the local `shell` webview; remote webviews have no bridge to the backend |
| Bypassing capability config | **All Tauri commands (18/18)** verify the caller via `shell()`: exact `shell` label *and* bundled local UI origin |
| XSS inside the chat UI | **Strict CSP**: bundled scripts only, no inline scripts, no frames/objects, IPC-only `connect-src`; message bodies render via `textContent` |
| Compromised UI exfiltrating arbitrary files (e.g. `~/.ssh/id_rsa`) | **Path grants allowlist**: attachments only accept paths genuinely dropped or pasted by the user within a 15-minute TTL |
| Navigating the trusted `shell` window to an external URL | `on_navigation` locks `shell` strictly to the bundled origin |
| Other local macOS accounts reading app files | Process-wide `umask 077` for app & workers; startup hardens existing trees to `0700/0600` |
| Disk theft or plaintext backups | `SQLCipher` for main DB, WhatsApp, Signal, and Zalo (including sealing legacy plaintext backups); `AES-256-GCM` for Telegram sessions & media cache |
| Known dependency vulnerabilities | `cargo audit`: **0 advisories** across `src-tauri` and `signal-worker`; `npm audit`: **0 vulnerabilities** |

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

User data lives strictly outside the app bundle (`~/Library/Application Support/com.sam.aio/`, `~/Library/WebKit/com.sam.aio/`). Published `.dmg` installers **never contain** personal accounts, messages, notes, or keys.

</details>

---

## 🏗 Architecture

<div align="center">
  <img src="assets/architecture.en.svg" alt="Sam-AIO Security Architecture & Rust Core" width="100%" />
</div>

- **Minimal frontend** — only 2 runtime dependencies (`lottie-web` for TGS stickers, `qrcode`).
- **Dedicated Signal sidecar** — `presage` and the main app's SQLCipher require different `libsqlite3-sys` versions, so Signal runs as an isolated child process over `stdio` JSON.
- **Non-blocking Signal worker** — all network operations (typing, receipts, reactions, edits, polls, stickers, sends) pass through a single ordered queue with per-command timeouts; reconnects and pings run in the background; retries reuse a fixed client timestamp so recipients deduplicate automatically.

---

## 📦 Installation

1. Download [**Sam-AIO_0.2.7_aarch64.dmg**](https://github.com/samsamkitty/Sam-All-in-One-Messenger/releases/download/v0.2.7/Sam-AIO_0.2.7_aarch64.dmg) directly or browse all versions on [**Releases**](https://github.com/samsamkitty/Sam-All-in-One-Messenger/releases/latest) (Apple Silicon, macOS 12+).
2. Open the `.dmg` and drag **Sam-AIO.app** into **Applications**.

> [!TIP]
> Ad-hoc signed builds (not Apple-notarized) may trigger macOS Gatekeeper on first launch.
> **No Terminal needed:** open app → **Done** → **System Settings → Privacy & Security** → **Open Anyway** (one-time).
> **Or via Terminal:** `xattr -cr /Applications/Sam-AIO.app`

---

## 🔧 Build from Source

**Prerequisites:** macOS 12+ · Xcode Command Line Tools · Rust stable (Edition 2024) · Node.js 20+ · `brew install cmake`

<details>
<summary><b>Optional: Telegram & QQ Mail setup</b></summary>

<br />

- **Telegram:** obtain `api_id` + `api_hash` at [my.telegram.org/apps](https://my.telegram.org/apps) and save them on 2 lines in `~/Library/Application Support/Sam-AIO-Developer/api.conf` (`chmod 600`). `build.rs` embeds them at compile time without ever committing them to git.
- **QQ Mail:** place `qqmail-cli` at `~/.local/bin/qqmail-cli`; `build.rs` bundles it automatically as a sidecar.

</details>

```bash
npm install
npm run tauri dev                      # run in dev mode

npx tsc --noEmit -p . && npm run build # typecheck + bundle frontend
(cd src-tauri && cargo test)           # 48 backend tests
(cd signal-worker && cargo test)       # 16 Signal worker tests
(cd src-tauri && cargo audit)          # RustSec vulnerability scan

npm run tauri build                    # build .app + .dmg (LTO + strip)
```

Have an Apple Developer ID certificate? Set `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, and `APPLE_TEAM_ID` before running `npm run tauri build` — Tauri handles signing and notarization automatically.

<details>
<summary><b>Repository layout</b></summary>

```text
.
├── .github/
│   ├── workflows/signal-ci.yml   # macOS CI: tests, release build & Signal QR smoke test
│   └── signal-smoke.py           # empty-profile Signal link-QR smoke check
├── assets/
│   ├── banner.svg
│   ├── architecture.svg
│   └── architecture.en.svg
├── index.html
├── src/                    # Frontend TypeScript + CSS
│   ├── main.ts             # rail, profiles, unified inbox, quick notes
│   ├── zalo.ts             # unified chat UI (Zalo / Telegram / Signal / WhatsApp)
│   ├── zalo_tools.ts       # Zalo tools & photo albums
│   ├── telegram_media.ts   # media, Lottie stickers, lightbox
│   ├── qqmail.ts           # two-pane QQ Mail reader
│   └── sam_tools.ts        # 111 offline utilities
├── signal-worker/          # Signal sidecar (sam-signal)
│   ├── src/{main,groups,media,transfer}.rs
│   └── vendor/libsignal-service-rs/  # per-recipient 429 group cooldown patch
└── src-tauri/              # Rust backend (Tauri v2)
    ├── build.rs            # builds sam-signal, bundles qqmail-cli & Telegram API config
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

Sam-AIO stands on the shoulders of giants. Full credit and gratitude to the upstream authors:

| Project / Crate | Author / Source | Role in Sam-AIO | Upstream License |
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
- **Disclaimer:** Sam-AIO is an independent open-source project and is **not affiliated with, sponsored by, or endorsed by** Zalo (VNG), Telegram, Signal Foundation, WhatsApp / Facebook (Meta), or Tencent (QQ Mail). All trademarks belong to their respective owners. You use third-party clients with your personal accounts at your own responsibility.

<div align="center">
<br />
<sub>Built with 🦀 Rust · Tauri v2 · SQLCipher — on Apple Silicon.</sub>
</div>
