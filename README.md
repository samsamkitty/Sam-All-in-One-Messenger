<div align="center">

<img src="assets/banner.svg" alt="Sam-AIO — All-in-One Native Desktop Messenger, Mail & Offline Utilities" width="100%" />

<br />
<br />

[![Download DMG](https://img.shields.io/badge/Download-v0.2.7_.dmg-5E8BFF?style=for-the-badge&logo=apple&logoColor=FFFFFF&labelColor=181C23)](https://github.com/samsamkitty/Sam-All-in-One-Messenger/releases/download/v0.2.7/Sam-AIO_0.2.7_aarch64.dmg)
[![macOS Apple Silicon](https://img.shields.io/badge/macOS_12%2B-Apple_Silicon-0B0D10?style=for-the-badge&logo=apple&logoColor=FFFFFF&labelColor=181C23)](https://github.com/samsamkitty/Sam-All-in-One-Messenger/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-Tauri_v2-5E8BFF?style=for-the-badge&logo=rust&logoColor=FFFFFF&labelColor=181C23)](https://tauri.app)
[![SQLCipher](https://img.shields.io/badge/At--rest-SQLCipher_%2B_AES--256--GCM-1B2C4E?style=for-the-badge&logo=sqlite&logoColor=7AA6FF&labelColor=181C23)](#-mô-hình-bảo-mật)
[![RustSec](https://img.shields.io/badge/cargo_audit-0_advisories-1F7A4D?style=for-the-badge&logo=rust&logoColor=FFFFFF&labelColor=181C23)](#-mô-hình-bảo-mật)
[![License: GPL v3](https://img.shields.io/badge/License-GPL--3.0-5E8BFF?style=for-the-badge&labelColor=181C23)](LICENSE)

<p><b>🇻🇳 Tiếng Việt</b> &nbsp;|&nbsp; <a href="README.en.md">🇺🇸 English</a></p>

<h3>Một cửa sổ. Sáu nền tảng chat. Không Electron. Không rò rỉ.</h3>

<p>
Zalo · Telegram · Signal · WhatsApp · Messenger · QQ Mail · Ghi chú · 111 công cụ offline<br/>
— gói gọn trong một app macOS viết bằng <b>Rust</b>, chạy giao thức gốc, mã hóa mọi thứ nằm trên đĩa.
</p>

<p>
  <a href="#-vì-sao-sam-aio">Vì sao</a> &nbsp;·&nbsp;
  <a href="#-tính-năng">Tính năng</a> &nbsp;·&nbsp;
  <a href="#-mô-hình-bảo-mật">Bảo mật</a> &nbsp;·&nbsp;
  <a href="#-kiến-trúc">Kiến trúc</a> &nbsp;·&nbsp;
  <a href="#-cài-đặt">Cài đặt</a> &nbsp;·&nbsp;
  <a href="#-build-từ-source">Build</a> &nbsp;·&nbsp;
  <a href="#-ghi-công">Ghi công</a>
</p>

</div>

## Có gì mới trong v0.2.7

- **Nhắc tên trong nhóm.** Gõ `@` hoặc bấm nút **@** trên Zalo, Telegram, WhatsApp và Signal. Gõ tên không dấu, rồi chọn thành viên bằng chuột hoặc phím ↑ ↓ và Enter. Zalo hỗ trợ `@all`.
- **WhatsApp.** Nút **Đồng bộ chat** kiểm tra khoảng trống trong cuộc trò chuyện đang mở và yêu cầu lịch sử 7 ngày gần nhất. Ứng dụng hiển thị thời gian chờ và kết quả. Số tin khôi phục phụ thuộc vào dữ liệu WhatsApp trả về.
- **Telegram.** Bấm liên kết nhóm công khai hoặc liên kết mời để mở cuộc trò chuyện đã tham gia hoặc xem thông tin trước khi tham gia.
- **Signal.** Tag giữ đúng ID khi nhiều người trùng tên và khi có emoji trước tên. Có thể nhắc tên trong chú thích tệp và bấm vào tag đã nhận để nhắc lại.
- **Ảnh và video.** WhatsApp gửi MP4 dưới dạng video. Zalo tránh gửi trùng ảnh khi dán từ clipboard.

| Nền tảng | Giới hạn gửi của Sam-AIO |
| --- | --- |
| Zalo | Ảnh 10 MiB, video và tệp thông thường 1 GiB mỗi tệp |
| Telegram | 2 GB mỗi tệp gốc. Album gồm 2–10 ảnh, tối đa 10 MiB mỗi ảnh |
| WhatsApp | 25 MiB mỗi tệp, một tệp mỗi tin |
| Signal | 100 MiB mỗi tệp, tối đa 10 tệp mỗi tin |

---

<table>
  <tr>
    <td align="center" width="25%"><h2>6</h2><sub>nền tảng chat &amp; mail</sub></td>
    <td align="center" width="25%"><h2>4</h2><sub>lõi giao thức thuần Rust</sub></td>
    <td align="center" width="25%"><h2>111</h2><sub>công cụ chạy offline</sub></td>
    <td align="center" width="25%"><h2>0</h2><sub>lỗ hổng RustSec đã biết</sub></td>
  </tr>
</table>

> [!NOTE]
> Hỗ trợ **macOS Apple Silicon** (`aarch64`, macOS 12+). Gọi thoại/video bị cắt bỏ có chủ đích — Sam-AIO sinh ra để nhắn tin, gửi file và làm việc, không để ôm cả thế giới.

---

## ⚡ Vì sao Sam-AIO?

<table>
  <tr>
    <td width="50%" valign="top">
      <h4>🦀 Giao thức gốc, không phải 6 tab trình duyệt</h4>
      Zalo (<code>zalux</code>), Telegram (<code>grammers</code>), Signal (<code>presage</code>) và WhatsApp (<code>wa-rs</code>) nói chuyện thẳng với máy chủ bằng Rust. Không Chromium nhân sáu, không quạt rú.
    </td>
    <td width="50%" valign="top">
      <h4>🔐 Khóa từ IPC tới ổ đĩa</h4>
      Trang web ngoài không chạm được vào app. Mọi lệnh kiểm tra người gọi. CSP chặt. Dữ liệu lúc nghỉ mã hóa bằng <code>SQLCipher</code> / <code>AES-256-GCM</code>, quyền tệp <code>0700/0600</code>.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h4>🎯 Nhanh từng cú click</h4>
      Chuyển hội thoại <code>O(1)</code>, render một lần bằng <code>DocumentFragment</code>, cache 30 cuộc trò chuyện, tải trước khi rê chuột. Gửi tin Signal không bao giờ chặn vòng nhận tin.
    </td>
    <td width="50%" valign="top">
      <h4>🎨 Obsidian Signal</h4>
      Một giao diện tối duy nhất cho mọi nền tảng — <code>#0B0D10</code> · <code>#111419</code> · <code>#5E8BFF</code>. Kéo-thả, <code>⌘V</code> dán ảnh, trình xem album với dock zoom/xoay nổi dưới đáy.
    </td>
  </tr>
</table>

---

## 🧩 Tính năng

| Nền tảng | Lõi | Làm được gì |
| :--- | :--- | :--- |
| **Zalo** | `zalux-r` · Rust | QR tự xoay vòng · chat 1-1 & nhóm · trả lời trích dẫn · thu hồi / xóa · reaction · sticker / GIF · gửi nhiều tệp · voice E2EE · nhãn phân loại · bình chọn · nhắc hẹn · danh thiếp · VietQR · kho nội dung · ẩn hội thoại bằng PIN |
| **Telegram** | `grammers` · MTProto | QR + 2FA · Folders · Topics · Poll & Quiz · dịch tin nhắn · chuyển tiếp ẩn nguồn / ẩn chú thích (kiểu Nicegram) · hẹn giờ gửi · Saved Messages & GIFs · Cloud Drafts · Auto-Delete · quản lý phiên · Stories · tìm toàn cục · phát media mã hóa |
| **Signal** | `presage` + `libsignal` · sidecar | Liên kết QR + chuyển lịch sử · **@tag thành viên nhóm** · biên nhận đã gửi/đã xem · GroupsV2 đầy đủ · poll · sticker · tin thoại · Stories · tự hủy & xem một lần · **gửi không trùng tin** · **tự nối lại khi máy ngủ dậy** |
| **WhatsApp** | `wa-rs` · Multi-Device | QR Multi-Device · đồng bộ + nhập `.txt`/`.zip` · reaction · sửa & thu hồi · chuyển tiếp · tìm kiếm · voice PTT · poll · tự hủy 24h/7d/90d · ghim / lưu trữ / chưa đọc · chặn · quản lý nhóm |
| **Messenger** | WebView cô lập | `messenger.com` chạy riêng từng hồ sơ — đủ E2EE, gửi/nhận, ảnh/video, poll; **không có quyền IPC** vào app |
| **QQ Mail** | `qqmail-cli` | Đọc thư 2 cột ngay trong app, lọc thư mục / chưa đọc / tiêu đề, mã ủy quyền nằm trong macOS Keychain |
| **Ghi chú** | Rust + `SQLCipher` | Ghi nhanh theo nguồn, ghim, tìm tức thì, mã hóa cục bộ |

<details>
<summary><b>🧰 Sam-Tool — 111 công cụ offline, 10 nhóm</b></summary>

<br />

Chạy hoàn toàn trên máy (`lopdf`, `image`, `csv`, `zip`, `webp` + TypeScript). Không gửi dữ liệu đi đâu cả — trừ VietQR, có ghi rõ trước khi bấm.

| Nhóm | Ví dụ |
| :--- | :--- |
| **Việt Nam** | Đọc số tiền thành chữ, bỏ dấu, TCVN3/VNI ↔ Unicode, VietQR, ảnh thẻ 3×4/4×6, lương Gross ↔ Net, tiền điện EVN 6 bậc, chia tiền nhóm, giải mã CCCD, phiếu thu/báo giá A4 |
| **Ảnh & Thiết kế** | Nén & đổi định dạng JPG/PNG/WebP, đổi kích thước theo pixel/% |
| **PDF & Tài liệu** | Đọc, tách, ghép, trích xuất văn bản PDF |
| **Dữ liệu & CSV** | Định dạng, chuyển đổi, kiểm tra CSV/JSON |
| **Lập trình** | Format/minify, Regex, Base64/URL/JWT |
| **Bảo mật & Tiện ích** | Mật khẩu mạnh, SHA/HMAC, mã QR |
| **Văn bản** | Đếm từ, so sánh, chuẩn hóa, lọc HTML |
| **Tính toán & Đổi đơn vị** | Quy đổi, tính nhanh |
| **Phong thủy & Âm lịch** | Can Chi, Ngũ Hành, Cung Mệnh, hướng hợp tuổi, Kim Lâu – Hoang Ốc – Tam Tai, thần số học, biển số |

</details>

---

## 🛡 Mô hình bảo mật

Sam-AIO chạy cả **trang web của bên thứ ba** (Messenger, ChatGPT, Gemini, DeepSeek, Drive) bên cạnh **tin nhắn riêng tư của bạn**. Thiết kế giả định trang ngoài là không đáng tin, và đặt nhiều lớp chặn giữa chúng với dữ liệu của bạn.

| Mối đe dọa | Bị chặn ở đâu |
| :--- | :--- |
| Trang web trong app gọi lệnh đọc ghi chú, tài khoản, tin nhắn | **Không có IPC** — capability chỉ cấp cho giao diện gốc `shell`; trang ngoài không có kênh nào vào backend |
| Lớp trên bị vượt | **Mọi lệnh Tauri (18/18)** kiểm tra người gọi: đúng webview `shell` *và* đang ở origin nội bộ của app |
| XSS trong khung chat | **CSP chặt**: chỉ script của app, không inline, không iframe/object, kết nối chỉ qua IPC; nội dung tin nhắn luôn render bằng `textContent` |
| Giao diện bị chiếm rồi gửi `~/.ssh/id_rsa` qua chat | **Cấp quyền theo đường dẫn**: chỉ tệp bạn thật sự kéo-thả hoặc dán (trong 15 phút) mới được đính kèm |
| Giao diện bị dẫn sang trang khác | `on_navigation` khóa `shell` trong UI đóng gói |
| User khác trên cùng máy đọc dữ liệu | `umask 077` cho app và mọi worker; dữ liệu cũ tự siết về `0700/0600` khi khởi động |
| Đánh cắp ổ đĩa / bản sao lưu | `SQLCipher` cho DB chính, WhatsApp, Signal, Zalo (kể cả bản sao lưu cũ); `AES-256-GCM` cho phiên và cache media Telegram |
| Lỗ hổng trong thư viện | `cargo audit`: **0 advisory** ở cả `src-tauri` và `signal-worker`; `npm audit`: **0** |

<details>
<summary><b>Chi tiết mã hóa lúc nghỉ</b></summary>

<br />

| Thành phần | Cơ chế |
| :--- | :--- |
| `localchat.db` (ghi chú, tài khoản) | SQLCipher, xác thực `cipher_version` mỗi lần mở; DB cũ tự chuyển sang dạng mã hóa kèm `integrity_check` |
| WhatsApp `session.db` / `archive.db` | SQLCipher; khóa 32 byte truyền qua `stdin`, không bao giờ nằm trên dòng lệnh |
| Signal `signal.db` | SQLCipher (`presage-store-sqlite`), WAL + `busy_timeout(30s)` |
| Zalo | SQLCipher, khóa dẫn xuất HKDF theo từng tài khoản; bản sao lưu dạng thô cũ được mã hóa tại chỗ |
| Telegram | Phiên và cache media seekable bằng AES-256-GCM |
| Tệp tạm (clipboard, ghi âm) | Thư mục `0700`, tệp `0600`, tự dọn |

Dữ liệu nằm ngoài gói ứng dụng (`~/Library/Application Support/com.sam.aio/`, `~/Library/WebKit/com.sam.aio/`). File `.dmg` **không chứa** ghi chú, tin nhắn, tài khoản hay khóa của bất kỳ ai.

</details>

---

## 🏗 Kiến trúc

<div align="center">
  <img src="assets/architecture.svg" alt="Kiến trúc bảo mật và lõi Rust của Sam-AIO" width="100%" />
</div>

- **Frontend tối giản** — chỉ 2 thư viện runtime (`lottie-web` cho sticker, `qrcode`).
- **Signal là sidecar riêng** — `presage` và SQLCipher của app cần hai bản `libsqlite3-sys` khác nhau, nên Signal chạy ở tiến trình con, nói chuyện qua `stdio` JSON.
- **Signal worker không chặn** — mọi lệnh có gọi mạng (typing, receipt, reaction, sửa tin, poll, sticker, gửi tin) đi qua một hàng đợi tuần tự có timeout từng lệnh; reconnect và ping chạy nền; mỗi tin mang một `timestamp` cố định để gửi lại không bao giờ tạo bản trùng.

---

## 📦 Cài đặt

1. Tải trực tiếp [**Sam-AIO_0.2.7_aarch64.dmg**](https://github.com/samsamkitty/Sam-All-in-One-Messenger/releases/download/v0.2.7/Sam-AIO_0.2.7_aarch64.dmg) hoặc xem toàn bộ các bản phát hành tại [**Releases**](https://github.com/samsamkitty/Sam-All-in-One-Messenger/releases/latest) (Apple Silicon, macOS 12+).
2. Mở `.dmg`, kéo **Sam-AIO.app** vào **Applications**.

> [!TIP]
> Bản ký ad-hoc (chưa notarize) có thể bị Gatekeeper hỏi ở lần mở đầu tiên.
> **Không cần Terminal:** mở app → **Done** → **System Settings → Privacy & Security** → **Open Anyway** (chỉ một lần).
> **Hoặc:** `xattr -cr /Applications/Sam-AIO.app`

---

## 🔧 Build từ source

**Cần có:** macOS 12+ · Xcode Command Line Tools · Rust stable (Edition 2024) · Node.js 20+ · `brew install cmake`

<details>
<summary><b>Tùy chọn: Telegram & QQ Mail</b></summary>

<br />

- **Telegram:** lấy `api_id` + `api_hash` tại [my.telegram.org/apps](https://my.telegram.org/apps), lưu 2 dòng vào `~/Library/Application Support/Sam-AIO-Developer/api.conf` (`chmod 600`). `build.rs` nhúng vào bản build, không bao giờ đưa vào git.
- **QQ Mail:** đặt `qqmail-cli` tại `~/.local/bin/qqmail-cli`, `build.rs` tự đóng gói thành sidecar.

</details>

```bash
npm install
npm run tauri dev                      # chạy dev

npx tsc --noEmit -p . && npm run build # kiểm tra frontend
(cd src-tauri && cargo test)           # 48 test backend
(cd signal-worker && cargo test)       # 16 test Signal
(cd src-tauri && cargo audit)          # quét lỗ hổng thư viện

npm run tauri build                    # xuất .app + .dmg (LTO + strip)
```

Có chứng chỉ Apple Developer ID? Đặt `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` rồi `npm run tauri build` — Tauri tự ký và notarize.

<details>
<summary><b>Cấu trúc thư mục</b></summary>

```text
.
├── .github/
│   ├── workflows/signal-ci.yml   # CI macOS: test, release build & smoke test Signal
│   └── signal-smoke.py           # kiểm thử kết nối lấy QR Signal trên hồ sơ trống
├── assets/
│   ├── banner.svg
│   ├── architecture.svg
│   └── architecture.en.svg
├── index.html
├── src/                    # Frontend TypeScript + CSS
│   ├── main.ts             # rail, hồ sơ, hộp thư chung, ghi chú
│   ├── zalo.ts             # UI chat chung (Zalo / Telegram / Signal / WhatsApp)
│   ├── zalo_tools.ts       # tiện ích Zalo & album ảnh
│   ├── telegram_media.ts   # media, sticker Lottie, lightbox
│   ├── qqmail.ts           # QQ Mail 2 cột
│   └── sam_tools.ts        # 111 công cụ offline
├── signal-worker/          # sidecar Signal (sam-signal)
│   ├── src/{main,groups,media,transfer}.rs
│   └── vendor/libsignal-service-rs/  # bản vá cooldown 429 theo thành viên nhóm
└── src-tauri/              # backend Rust (Tauri v2)
    ├── build.rs            # build sam-signal, nhúng qqmail-cli & cấu hình Telegram
    ├── capabilities/       # IPC chỉ cho shell UI
    ├── tauri.conf.json     # CSP, bundle, sidecar
    ├── zalux/              # giao thức Zalo (derived from zalux-r)
    └── src/
        ├── main.rs · signal9.rs (shell guard) · chat9.rs · clip.rs (path grants)
        ├── db.rs · vault.rs · local_key.rs
        ├── zalo.rs · telegram*.rs · whatsapp*.rs · wa_*.rs
        └── qqmail.rs · tools.rs · sam_bridge.rs
```

</details>

---

## 📝 Nhật ký thay đổi

| Phiên bản | Điểm chính |
| :--- | :--- |
| **0.2.7** | Gợi ý @ trong nhóm trên bốn nền tảng, đồng bộ WhatsApp, mở liên kết Telegram và sửa lỗi gửi ảnh, video. |
| **0.2.6** | Signal tải song song hai tệp, tự kết nối lại và giải phóng DB khi app thoát đột ngột. Cập nhật giao diện chat và Sam-Tool. |
| **0.2.5** | Bổ sung **cooldown HTTP 429 theo từng thành viên nhóm** ngay trong `libsignal-service-rs` (`signal-worker/vendor/libsignal-service-rs`, tuân thủ `Retry-After` `PT600S`, bỏ qua thành viên đang cooldown mà không spam `get_pre_key` hay làm kẹt nhóm) · dừng retry mù 500ms khi dính `RateLimitExceeded` |
| **0.2.4** | Sửa lỗi gửi & sửa tin nhóm Signal bị kẹt `Chưa xác nhận` dù đã sang mobile (xử lý lỗi cục bộ 1 thành viên trong `send_group_body`, tự `clear_sessions` khi `UntrustedIdentity`, lưu cục bộ & ghi đầy đủ lỗi gốc ra `worker.log`) |
| **0.2.3** | Chẩn đoán Signal worker (`worker.log` quyền `0600`, xoay vòng `1 MB`, không ghi tin/khóa/QR) · phân tách rõ lỗi khởi động (mở DB vs đọc phiên) · lỗi `purge`/JSON hỏng không làm sập worker · GitHub Actions CI macOS (`15` test + release build + smoke test QR) — đóng góp bởi [@kng1394](https://github.com/kng1394) (`Ti`) |
| **0.2.2** | Signal nhận diện thiết bị bị ngắt liên kết (`401`/`403`) & mất mạng lúc khởi động: vẫn mở đọc lịch sử cũ, hiện cảnh báo rõ + nút **Đăng xuất** để quét QR lại, không sập màn hình lỗi hay spam reconnect |
| **0.2.1** | Signal **@tag thành viên** · Signal worker không chặn, phát hiện ngủ bằng đồng hồ wall vs monotonic, gửi không trùng tin · khóa IPC cho trang ngoài + `shell()` trên 18/18 lệnh · CSP · cấp quyền theo đường dẫn tệp · `umask 077` · mã hóa bản sao lưu Zalo cũ · vá toàn bộ RustSec (`rusqlite 0.43`, `tungstenite 0.30`, `zip 9`, `curve25519-dalek 5`, `jxl-oxide 0.12`, `serde_json 1.0.157`) |
| **0.2.0** | 4 lõi chat Rust · giao diện Obsidian Signal · chuyển hội thoại `O(1)` · trình xem ảnh dock dưới · WhatsApp Desktop parity · Telegram + Nicegram features · Messenger WebView cô lập · 111 công cụ Sam-Tool |

---

## 🙏 Ghi công

### Người đóng góp

| Tác giả | Đóng góp |
| :--- | :--- |
| **[@kng1394](https://github.com/kng1394)** (`Ti`) | Hệ thống log chẩn đoán `worker.log` (`0600`, xoay vòng `1 MB`), tách thông báo lỗi theo giai đoạn khởi động Signal, chống sập worker khi `purge`/JSON lỗi, cùng GitHub Actions CI macOS & smoke test kết nối Signal (`c5a5088`, `d9e81d6`). |

### Dự án & thư viện nguồn mở

Sam-AIO đứng trên vai những người khổng lồ. Xin cảm ơn và tôn trọng đầy đủ các tác giả:

| Dự án / Thư viện | Tác giả / Nguồn | Vai trò trong Sam-AIO | Giấy phép gốc |
| :--- | :--- | :--- | :--- |
| **[zalux-r](https://github.com/todo-laterx/zalux-r)** | Zalux contributors (`todo-laterx`) | Lõi giao thức & ứng dụng Zalo bằng Rust (`src-tauri/zalux/`, kế thừa từ `d4e486d` kèm bản vá tới `b731a62` — xem [NOTICE.md](src-tauri/zalux/NOTICE.md)). | `GPL-3.0-only` |
| **[grammers](https://github.com/Lonami/grammers)** | Lonami & contributors (`v0.12.0`) | Thư viện MTProto thuần Rust cho Telegram (`grammers-client`, `grammers-session`). | `MIT` / `Apache-2.0` |
| **[presage](https://github.com/whisperfish/presage)** & **[libsignal-service-rs](https://github.com/whisperfish/libsignal-service-rs)** | Whisperfish & Presage contributors (`81815abf`, `e4b545d5`) | Client Signal thuần Rust (`presage`, `presage-store-sqlite`), fork `rusqlite` SQLCipher & bản vá cooldown 429 cục bộ tại `signal-worker/vendor/libsignal-service-rs`. | `AGPL-3.0` |
| **[libsignal](https://github.com/signalapp/libsignal)** & **[SparsePostQuantumRatchet](https://github.com/signalapp/SparsePostQuantumRatchet)** | Signal Messenger (`v0.108.2`, `v1.7.0`) | Mật mã đầu cuối, backup & giải mã khóa tài khoản Signal, kèm **[signalapp/boring](https://github.com/signalapp/boring)** (`signal-v5.4.0`). | `AGPL-3.0` |
| **[homun-app/wa-rs](https://github.com/homun-app/wa-rs)** *(từ **[oxidezap/whatsapp-rust](https://github.com/oxidezap/whatsapp-rust)**)* | Homun & OxideZap contributors (`e305789`) | Lõi giao thức WhatsApp Multi-Device thuần Rust (`whatsapp-rust`, `whatsapp-rust-sqlite-storage`). | Theo repo gốc |
| **[qqmail-cli](https://github.com/situker/qqmail-cli)** | `situker` | Công cụ đọc thư QQ Mail (JSON schema v1 + Keychain). | Theo repo gốc |
| **[Tauri v2](https://github.com/tauri-apps/tauri)** | Tauri Programme | Khung ứng dụng desktop nhẹ thay thế Electron. | `MIT` / `Apache-2.0` |
| **[rusqlite](https://github.com/rusqlite/rusqlite)** & **[SQLCipher](https://github.com/sqlcipher/sqlcipher)** | rusqlite contributors & Zetetic LLC | Lưu trữ và mã hóa toàn bộ cơ sở dữ liệu SQLite cục bộ. | `MIT` / `BSD-3-Clause` |
| **[tungstenite-rs](https://github.com/snapview/tungstenite-rs)** & **[rustls](https://github.com/rustls/rustls)** | Snapview & rustls contributors | WebSocket + TLS cho kết nối Zalo. | `MIT` / `Apache-2.0` / ISC |
| **[RustCrypto](https://github.com/RustCrypto)** & **[ring](https://github.com/briansmith/ring)** | RustCrypto & Brian Smith | `AES-256-GCM` cho phiên/cache Telegram và mật mã TLS. | `MIT` / `Apache-2.0` / ISC |
| **[image-rs](https://github.com/image-rs/image)**, **[lopdf](https://github.com/J-F-Liu/lopdf)**, **[zip-rs](https://github.com/zip-rs/zip2)**, **[objc2](https://github.com/madsmtm/objc2)** | Cộng đồng Rust | Xử lý ảnh, PDF, ZIP và `NSPasteboard` trên macOS. | `MIT` / `Apache-2.0` |
| **[lottie-web](https://github.com/airbnb/lottie-web)**, **[node-qrcode](https://github.com/soldair/node-qrcode)**, **[Vite](https://github.com/vitejs/vite)** | Airbnb, soldair, Evan You & contributors | Sticker TGS, mã QR và build frontend. | `MIT` |

> Tác giả nào muốn bổ sung hay chỉnh thông tin ghi công, cứ mở Issue hoặc Pull Request.

---

## ⚖ Giấy phép & miễn trừ

- **Giấy phép:** [GNU GPL v3.0](LICENSE), tương thích với các thành phần copyleft bên trong (`zalux-r` `GPL-3.0-only`, `presage` / `libsignal` `AGPL-3.0` — xem [NOTICE.md](src-tauri/zalux/NOTICE.md)).
- **Miễn trừ:** Sam-AIO là dự án độc lập, **không liên kết, tài trợ hay được chứng thực** bởi Zalo (VNG), Telegram, Signal Foundation, WhatsApp / Facebook (Meta) hay Tencent (QQ Mail). Mọi nhãn hiệu thuộc về chủ sở hữu tương ứng. Bạn tự chịu trách nhiệm khi dùng tài khoản cá nhân với phần mềm bên thứ ba.

<div align="center">
<br />
<sub>Built with 🦀 Rust · Tauri v2 · SQLCipher — on Apple Silicon.</sub>
</div>
