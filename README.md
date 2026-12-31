<div align="center">

<img src="assets/banner.svg" alt="Sam Messenger — cửa sổ chat Liquid Glass Light trên macOS Apple Silicon" width="100%" />

<h1>Sam Messenger</h1>

[![Download DMG](https://img.shields.io/badge/Download-v0.2.12_.dmg-5E8BFF?style=for-the-badge&logo=apple&logoColor=FFFFFF&labelColor=181C23)](https://github.com/samsamkitty/Sam-All-in-One-Messenger/releases/download/v0.2.12/Sam-Messenger_0.2.12_aarch64.dmg)
[![macOS Apple Silicon](https://img.shields.io/badge/macOS_12%2B-Apple_Silicon-0B0D10?style=for-the-badge&logo=apple&logoColor=FFFFFF&labelColor=181C23)](https://github.com/samsamkitty/Sam-All-in-One-Messenger/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-Tauri_v2-5E8BFF?style=for-the-badge&logo=rust&logoColor=FFFFFF&labelColor=181C23)](https://tauri.app)
[![SQLCipher](https://img.shields.io/badge/At--rest-SQLCipher_%2B_AES--256--GCM-1B2C4E?style=for-the-badge&logo=sqlite&logoColor=7AA6FF&labelColor=181C23)](#-mô-hình-bảo-mật)
[![RustSec](https://img.shields.io/badge/RustSec-Scan_results-1F7A4D?style=for-the-badge&logo=rust&logoColor=FFFFFF&labelColor=181C23)](#-mô-hình-bảo-mật)
[![License: GPL v3](https://img.shields.io/badge/License-GPL--3.0-5E8BFF?style=for-the-badge&labelColor=181C23)](LICENSE)

<p><b>🇻🇳 Tiếng Việt</b> &nbsp;|&nbsp; <a href="README.en.md">🇺🇸 English</a></p>

<h3>Một cửa sổ cho tin nhắn, thư và công cụ trên macOS.</h3>

<p>
Zalo · Telegram · Signal · WhatsApp · Messenger · QQ Mail · Ghi chú · 117 tiện ích<br/>
Ứng dụng cho Apple Silicon, viết bằng <b>Rust</b> và Tauri.
</p>

<p>
  <a href="#-vì-sao-sam-messenger">Vì sao</a> &nbsp;·&nbsp;
  <a href="#-tính-năng">Tính năng</a> &nbsp;·&nbsp;
  <a href="#-mô-hình-bảo-mật">Bảo mật</a> &nbsp;·&nbsp;
  <a href="#-kiến-trúc">Kiến trúc</a> &nbsp;·&nbsp;
  <a href="#-cài-đặt">Cài đặt</a> &nbsp;·&nbsp;
  <a href="#-build-từ-source">Build</a> &nbsp;·&nbsp;
  <a href="#-ghi-công">Ghi công</a>
</p>

</div>

## Có gì mới trong v0.2.12

- **Thông tin hội thoại** và **Danh bạ** dùng nền đặc để tin nhắn phía sau không hiện xuyên qua khi cửa sổ hẹp.
- **Menu, hộp thoại và thông báo nổi** cũng dùng nền đặc ở cả chế độ sáng và tối.

## Những thay đổi đã phát hành trong v0.2.11

- **Chuyển hội thoại** trên Zalo, Telegram, Signal và WhatsApp mượt hơn. Trong lúc tải, ứng dụng giữ cuộc trò chuyện hiện tại trên màn hình. Nếu bấm liên tiếp, ứng dụng mở cuộc trò chuyện bạn chọn cuối cùng.
- **Danh sách hội thoại** giữ nguyên các hàng không thay đổi khi có tin mới hoặc số tin chưa đọc thay đổi.

## Những thay đổi đã phát hành trong v0.2.10

- **Giao diện Liquid Glass** với bề mặt kính sáng, viền băng và điểm nhấn xanh trên các màn hình chat tích hợp.
- **Chuyển Light/Dark** bằng nút trăng hoặc mặt trời nằm trước nút **+** trên dock; lựa chọn được lưu lại cho lần mở sau.
- **Dock** sửa lỗi logo Sam Messenger chồng lên nội dung dock.
- **Signal** bỏ SamUNC (trợ lý AI cục bộ) khỏi giao diện và sửa lỗi xóa tin nhắn Signal ở máy này.

## Những thay đổi đã phát hành trong v0.2.9

- **Sam Messenger** là tên mới của ứng dụng. Logo S xanh xuất hiện phía trên ô tìm hội thoại và trên biểu tượng app macOS.
- **Giao diện industrial** dùng nền graphite, đường chia màu thép và điểm nhấn xanh. Các tab tài khoản và nút tiện ích nằm chung một hàng dưới cùng, có số tin chưa đọc và hỗ trợ kéo để đổi thứ tự tab. Nhấn `⌘K` để tìm hội thoại.
- **Ghi chú nhanh** cho nhập tiêu đề tự do và sửa cả tiêu đề lẫn nội dung đã lưu. Ghi chú mới nhất hiện trước, có thể tìm kiếm, sao chép và xóa.

## Những thay đổi đã phát hành trong v0.2.8

- **Signal** hiển thị tiến độ, MB/s và thời gian còn lại khi gửi tệp. Thời hạn chờ được tính theo tiến độ. Nếu mạng gián đoạn, ứng dụng thử tiếp tục từ vị trí máy chủ xác nhận trong cùng phiên tải. Thoát ứng dụng sẽ kết thúc phiên.
- **Telegram** hỗ trợ kéo tệp vào khung chat và kiểm tra thời gian tự xóa trước khi gửi yêu cầu. **WhatsApp và Signal** chuyển ghi âm qua tệp riêng, giảm sao chép dữ liệu trong bộ nhớ.
- **Sam-Tool** đọc đúng số tiền có số 0 ở đầu, kiểm tra giới hạn 18 chữ số và độ dài mật khẩu, xóa nội dung khỏi giao diện khi đóng công cụ.
- **Bảo mật** giới hạn nguồn gọi lệnh nội bộ trên macOS, lược bỏ chi tiết lỗi thô khỏi log Signal và cập nhật bốn gói Rust có phiên bản bị rút.

| Nền tảng | Giới hạn gửi của Sam Messenger |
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
    <td align="center" width="25%"><h2>117</h2><sub>tiện ích Sam-Tool</sub></td>
    <td align="center" width="25%"><h2>482</h2><sub>bài kiểm thử đã qua</sub></td>
  </tr>
</table>

> [!NOTE]
> Hỗ trợ **macOS Apple Silicon** (`aarch64`, macOS 12+). Gọi thoại/video bị cắt bỏ có chủ đích — Sam Messenger sinh ra để nhắn tin, gửi file và làm việc, không để ôm cả thế giới.

---

## ⚡ Vì sao Sam Messenger?

<table>
  <tr>
    <td width="50%" valign="top">
      <h4>🦀 Bốn giao thức gốc</h4>
      Zalo (<code>zalux</code>), Telegram (<code>grammers</code>), Signal (<code>presage</code>) và WhatsApp (<code>wa-rs</code>) kết nối trực tiếp với máy chủ bằng Rust.
    </td>
    <td width="50%" valign="top">
      <h4>🔐 Khóa từ IPC tới ổ đĩa</h4>
      Sam Messenger kiểm tra nguồn gọi IPC, giới hạn quyền truy cập tệp và mã hóa cơ sở dữ liệu bằng <code>SQLCipher</code>.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h4>🎯 Nhanh từng cú click</h4>
      Giao diện dùng <code>DocumentFragment</code>, lưu đệm hội thoại và tải trước khi rê chuột. Signal có hàng đợi gửi riêng.
    </td>
    <td width="50%" valign="top">
      <h4>🎨 Giao diện Liquid Glass</h4>
      Bề mặt kính sáng, viền băng và điểm nhấn xanh trên các màn hình chat tích hợp, có chuyển Light/Dark và ghi nhớ lựa chọn. Kéo-thả, <code>⌘V</code> dán ảnh, trình xem album với dock zoom/xoay nổi dưới đáy.
    </td>
  </tr>
</table>

---

## 🧩 Tính năng

| Nền tảng | Lõi | Làm được gì |
| :--- | :--- | :--- |
| **Zalo** | `zalux-r` · Rust | QR tự xoay vòng · chat 1-1 & nhóm · trả lời trích dẫn · thu hồi / xóa · reaction · sticker / GIF · gửi nhiều tệp · voice E2EE · nhãn phân loại · bình chọn · nhắc hẹn · danh thiếp · VietQR · kho nội dung · ẩn hội thoại bằng PIN |
| **Telegram** | `grammers` · MTProto | QR + 2FA · Folders · Topics · Poll & Quiz · dịch tin nhắn · chuyển tiếp ẩn nguồn / ẩn chú thích (kiểu Nicegram) · hẹn giờ gửi · Saved Messages & GIFs · Cloud Drafts · Auto-Delete · quản lý phiên · Stories · tìm toàn cục · phát media mã hóa |
| **Signal** | `presage` + `libsignal` · sidecar | Liên kết QR · chuyển lịch sử · @tag · biên nhận · GroupsV2 · bình chọn · sticker · ghi âm · Stories · tin tự hủy và xem một lần · tự kết nối lại |
| **WhatsApp** | `wa-rs` · Multi-Device | QR Multi-Device · đồng bộ + nhập `.txt`/`.zip` · reaction · sửa & thu hồi · chuyển tiếp · tìm kiếm · voice PTT · poll · tự hủy 24h/7d/90d · ghim / lưu trữ / chưa đọc · chặn · quản lý nhóm |
| **Messenger** | WebView cô lập | `messenger.com` chạy riêng từng hồ sơ — đủ E2EE, gửi/nhận, ảnh/video, poll; **không có quyền IPC** vào app |
| **QQ Mail** | `qqmail-cli` | Đọc thư 2 cột ngay trong app, lọc thư mục / chưa đọc / tiêu đề, mã ủy quyền nằm trong macOS Keychain |
| **Ghi chú** | Rust + `SQLCipher` | Tiêu đề nhập tự do, chỉnh sửa, tìm kiếm, sao chép và xóa, mã hóa cục bộ |

<details>
<summary><b>🧰 Sam-Tool — 117 tiện ích, 10 nhóm</b></summary>

<br />

Phần lớn công cụ xử lý dữ liệu ngay trên máy. VietQR gửi thông tin thanh toán đã nhập tới `img.vietqr.io` để tạo ảnh mã QR.

| Nhóm | Ví dụ |
| :--- | :--- |
| **Việt Nam** | Đọc số tiền thành chữ, bỏ dấu, TCVN3/VNI ↔ Unicode, VietQR, ảnh thẻ 3×4/4×6, lương Gross ↔ Net, tiền điện EVN 6 bậc, chia tiền nhóm, giải mã CCCD, phiếu thu/báo giá A4 |
| **Ảnh & Thiết kế** | Nén & đổi định dạng JPG/PNG/WebP, đổi kích thước theo pixel/% |
| **PDF & Tài liệu** | Đọc, tách, ghép, trích xuất văn bản PDF |
| **Dữ liệu & CSV** | Định dạng, chuyển đổi, kiểm tra CSV/JSON |
| **Lập trình** | Format/minify, Regex, Base64/URL/JWT |
| **Bảo mật & Tiện ích** | Mật khẩu mạnh, SHA/HMAC, mã QR |
| **Văn bản** | Đếm từ, so sánh, chuẩn hóa, lọc HTML |
| **Tính toán** | Lãi kép, điểm hòa vốn, thời lượng |
| **Đổi đơn vị** | Quy đổi đơn vị và nhiệt độ |
| **Phong thủy & Âm lịch** | Can Chi, Ngũ Hành, Cung Mệnh, hướng hợp tuổi, Kim Lâu – Hoang Ốc – Tam Tai, thần số học, biển số |

</details>

---

## 🛡 Mô hình bảo mật

Sam Messenger chạy cả **trang web của bên thứ ba** (Messenger, ChatGPT, Gemini, DeepSeek, Drive) bên cạnh **tin nhắn riêng tư của bạn**. Thiết kế giả định trang ngoài là không đáng tin, và đặt nhiều lớp chặn giữa chúng với dữ liệu của bạn.

| Mối đe dọa | Bị chặn ở đâu |
| :--- | :--- |
| Trang ngoài gọi lệnh ứng dụng | Tauri cấp quyền cho webview `shell`. Trên macOS, `shell()` kiểm tra nhãn và nguồn `tauri://localhost`. Bản debug cho phép thêm `http://127.0.0.1:1426`. |
| Nội dung web trong khung chat | CSP chỉ cho chạy script đóng gói, chặn iframe và object. `on_navigation` giới hạn điều hướng của `shell`. |
| Truy cập tệp đính kèm | Đường dẫn kéo thả hoặc dán có hiệu lực trong 15 phút. |
| Truy cập từ tài khoản macOS khác | `umask 077` cho ứng dụng và worker, thư mục riêng `0700`, tệp riêng `0600`. |
| Dữ liệu lưu trên đĩa | SQLCipher cho DB chính, WhatsApp, Signal và Zalo. AES-256-GCM cho phiên và cache media Telegram. |

**Kiểm tra phụ thuộc v0.2.8.** `npm audit` và `cargo audit` báo 0 mục trong nhóm lỗ hổng. RustSec vẫn báo 9 cảnh báo `unsound` của `heapless 0.7.17` trong cây phụ thuộc Signal và 4 thư viện ngừng bảo trì trên hai tệp khóa (`atomic-polyfill`, `bincode`, `chrono`, `proc-macro-error2`).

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

Hồ sơ và dữ liệu tài khoản được lưu riêng ngoài gói ứng dụng trong `~/Library/Application Support/com.sam.aio/` và `~/Library/WebKit/com.sam.aio/`.

</details>

---

## 🏗 Kiến trúc

<div align="center">
  <img src="assets/architecture.svg" alt="Kiến trúc bảo mật và lõi Rust của Sam Messenger" width="100%" />
</div>

- **Frontend tối giản** — chỉ 2 thư viện runtime (`lottie-web` cho sticker, `qrcode`).
- **Signal là sidecar riêng** — `presage` và SQLCipher của app cần hai bản `libsqlite3-sys` khác nhau, nên Signal chạy ở tiến trình con, nói chuyện qua `stdio` JSON.
- **Kết nối Signal** — worker gửi tuần tự, dùng lại timestamp khi thử lại để giảm trùng tin. Sau khi máy thức dậy hoặc luồng nhận đóng, worker thử kết nối lại. Thiết bị bị gỡ liên kết cần quét lại QR.

---

## 📦 Cài đặt


1. Tải [**Sam-Messenger_0.2.12_aarch64.dmg**](https://github.com/samsamkitty/Sam-All-in-One-Messenger/releases/download/v0.2.12/Sam-Messenger_0.2.12_aarch64.dmg) cho Apple Silicon (macOS 12 trở lên). [Trang phát hành](https://github.com/samsamkitty/Sam-All-in-One-Messenger/releases/tag/v0.2.12) có kèm [tệp SHA-256](https://github.com/samsamkitty/Sam-All-in-One-Messenger/releases/download/v0.2.12/Sam-Messenger_0.2.12_aarch64.dmg.sha256).
2. Thoát Sam Messenger, mở DMG và kéo **Sam Messenger.app** vào **Applications**. Chọn thay thế khi được hỏi. Bản nâng cấp dùng lại hồ sơ, ghi chú hiện có.

> [!NOTE]
> Ứng dụng được ký ad hoc và chưa qua công chứng Apple.

### Thiết lập Telegram

Cả bản DMG và bản tự build đều cần tệp `~/Library/Application Support/Sam-AIO-Developer/api.conf` trên từng máy để dùng Telegram. Từ v0.2.8, ứng dụng đọc thông tin này lúc chạy. Bộ cài không chứa thông tin API Telegram. Nếu đã có tệp hợp lệ, hãy giữ nguyên khi nâng cấp.

Lấy thông tin ứng dụng từ [my.telegram.org/apps](https://my.telegram.org/apps). Tạo thư mục nếu cần, lưu `api_id` ở dòng 1 và `api_hash` ở dòng 2 dưới dạng văn bản thuần. Đặt quyền tệp `0600` rồi mở lại Sam Messenger. Không chia sẻ tệp này.

---

## 🔧 Build từ source

**Cần có:** macOS 12+ · Xcode Command Line Tools · Rust stable (Edition 2024) · Node.js 20+ · `brew install cmake`

Để dùng Telegram, làm theo [hướng dẫn thiết lập](#thiết-lập-telegram). Để đóng gói QQ Mail, đặt `qqmail-cli` tại `~/.local/bin/qqmail-cli` trước khi build.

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

**482 bài kiểm thử đã qua** trong đợt kiểm tra v0.2.8, gồm 60 backend, 58 Signal, 308 Zalo App, 38 Zalo Core và 5 Sam-Tool. Các lệnh mặc định ở trên chỉ chạy một phần. Đợt thử dùng dữ liệu giả và hàng đợi mô phỏng, bỏ qua 8 bài Zalo App cần tài khoản thật.

Có chứng chỉ Apple Developer ID? Đặt `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` rồi `npm run tauri build` — Tauri tự ký và notarize.

<details>
<summary><b>Cấu trúc thư mục</b></summary>

```text
.
├── .github/
│   ├── workflows/signal-ci.yml   # CI macOS: test, release build & smoke test Signal
│   └── signal-smoke.py           # kiểm thử kết nối lấy QR Signal trên hồ sơ trống
├── assets/
│   ├── banner.svg         # ảnh bìa dự án
│   ├── architecture.svg
│   └── architecture.en.svg
├── index.html
├── src/                    # Frontend TypeScript + CSS
│   ├── main.ts             # thanh tab dưới, hồ sơ, hộp thư chung, ghi chú
│   ├── zalo.ts             # UI chat chung (Zalo / Telegram / Signal / WhatsApp)
│   ├── zalo_tools.ts       # tiện ích Zalo & album ảnh
│   ├── telegram_media.ts   # media, sticker Lottie, lightbox
│   ├── qqmail.ts           # QQ Mail 2 cột
│   └── sam_tools.ts        # 117 tiện ích
├── signal-worker/          # sidecar Signal (sam-signal)
│   ├── src/{main,groups,media,transfer,upload}.rs
│   └── vendor/libsignal-service-rs/  # bản vá cooldown 429 theo thành viên nhóm
└── src-tauri/              # backend Rust (Tauri v2)
    ├── build.rs            # build sam-signal, đóng gói qqmail-cli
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
| **0.2.12** | Nền đặc cho thông tin hội thoại, danh bạ, menu, hộp thoại và thông báo nổi ở cả chế độ sáng và tối. |
| **0.2.11** | Giảm chớp khi chuyển cuộc trò chuyện và cập nhật danh sách trên Zalo, Telegram, Signal và WhatsApp. |
| **0.2.10** | Giao diện Liquid Glass, chuyển Light/Dark trước nút **+** và lưu lựa chọn, sửa lỗi logo chồng trong dock, bỏ SamUNC khỏi Signal và sửa lỗi xóa tin nhắn Signal ở máy này. |
| **0.2.9** | Tên và logo Sam Messenger, giao diện industrial, tab tài khoản dưới cùng và ghi chú có thể sửa với tiêu đề tự đặt. |
| **0.2.8** | Tải tệp Signal có tiến độ và tiếp tục khi mạng gián đoạn, kéo thả Telegram, cải thiện ghi âm, Sam-Tool và kiểm tra quyền IPC. |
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

Sam Messenger đứng trên vai những người khổng lồ. Xin cảm ơn và tôn trọng đầy đủ các tác giả:

| Dự án / Thư viện | Tác giả / Nguồn | Vai trò trong Sam Messenger | Giấy phép gốc |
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
- **Miễn trừ:** Sam Messenger là dự án độc lập, **không liên kết, tài trợ hay được chứng thực** bởi Zalo (VNG), Telegram, Signal Foundation, WhatsApp / Facebook (Meta) hay Tencent (QQ Mail). Mọi nhãn hiệu thuộc về chủ sở hữu tương ứng. Bạn tự chịu trách nhiệm khi dùng tài khoản cá nhân với phần mềm bên thứ ba.

<div align="center">
<br />
<sub>Built with 🦀 Rust · Tauri v2 · SQLCipher — on Apple Silicon.</sub>
</div>
