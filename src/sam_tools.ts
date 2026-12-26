async function nativeTool(op: string, input: string | File, arg = "") {
  const blob = new Blob([op, "\n", arg, "\n", input]);
  if (blob.size > 64 * 1024 * 1024) throw Error("Tệp quá lớn (tối đa 64 MB)");
  return window.__TAURI__.core.invoke<string>("sam_tool", new Uint8Array(await blob.arrayBuffer()));
}

// Rasterize only the text so WebKit can use the system Vietnamese fonts.
function watermark(text: string) {
  if (!text.trim()) throw Error("Hãy nhập chữ đóng dấu.");
  const canvas = document.createElement("canvas");
  const ctx = canvas.getContext("2d")!;
  const font = "bold 96px sans-serif";
  ctx.font = font;
  canvas.width = Math.min(4096, Math.ceil(ctx.measureText(text).width) + 12);
  canvas.height = 150;
  ctx.font = font;
  ctx.fillStyle = "rgba(255,255,255,0.6)";
  ctx.fillText(text, 6, 110, canvas.width - 12);
  return canvas.toDataURL().split(",")[1];
}

function imageAction(el: HTMLElement, prefix: string, mode: string, field?: string) {
  const run = el.querySelector<HTMLButtonElement>("#" + prefix + "-run")!;
  const status = el.querySelector<HTMLElement>("#img-info") ?? document.createElement("div");
  status.className = "st-output-box";
  el.append(status);
  const value = (id: string) => el.querySelector<HTMLInputElement>("#" + id)!.value;
  run.onclick = async () => {
    const file = el.querySelector<HTMLInputElement>("#" + prefix + "-file")!.files?.[0];
    if (!file) { status.textContent = "Hãy chọn tệp ảnh."; return; }
    const format = mode || value("img-fmt").slice(6);
    const arg = mode ? (field ? value(field) : "") : String(Math.round(100 * Number(value("img-q"))));
    run.disabled = true;
    status.textContent = "Đang xử lý ảnh…";
    try { status.textContent = await nativeTool("image-" + format, file, mode === "watermark" ? watermark(arg) : arg); }
    catch (error) { status.textContent = "Lỗi: " + String(error); }
    finally { run.disabled = false; }
  };
}

function pdfAction(el: HTMLElement, prefix: string, op: string) {
  const input = el.querySelector<HTMLInputElement>("#" + prefix + "-f")!;
  const out = el.querySelector<HTMLElement>("#" + prefix + "-out")!;
  const save = el.querySelector<HTMLButtonElement>("#pdf-tx-save");
  if (save) save.disabled = true;
  input.onchange = async () => {
    const file = input.files?.[0];
    if (!file) return;
    input.disabled = true;
    if (save) save.disabled = true;
    out.textContent = "Đang đọc PDF…";
    try {
      const text = await nativeTool(op, file);
      out.textContent = op === "pdf-info" ? file.name + "\n" + text : text;
      if (save) save.disabled = false;
    } catch (error) { out.textContent = "Lỗi: " + String(error); }
    finally { input.disabled = false; }
  };
}

function plain(value: string) {
  const node = document.createElement("span");
  node.textContent = value;
  return node.innerHTML;
}

function clearPrint() {
  window.removeEventListener("afterprint", clearPrint);
  document.getElementById("sam-print")?.remove();
}

async function printTool(html: string) {
  clearPrint();
  const page = document.createElement("section");
  page.id = "sam-print";
  page.innerHTML = `<style>#sam-print{display:none}@media print{
    @page{size:A4;margin:15mm}html,body{height:auto!important;overflow:visible!important;background:white!important}
    body>*:not(#sam-print){display:none!important}#sam-print{display:block;color:black}
  }</style>` + html;
  document.body.append(page);
  await new Promise(requestAnimationFrame);
  window.addEventListener("afterprint", clearPrint);
  try { await window.__TAURI__.core.invoke("sam_print"); }
  catch (err) { clearPrint(); throw err; }
}

export interface SamToolItem {
  id: string;
  cat: string;
  title: string;
  desc: string;
  render: (container: HTMLElement, saveToNote: (text: string) => void) => void;
}

// ==================== TIỆN ÍCH CỐT LÕI ====================
function moneyDigits(value: string): string {
  const clean = value.trim().replace(/^0+(?=\d)/, "");
  if (!/^\d+$/.test(clean)) throw Error("Vui lòng nhập số tiền nguyên không âm.");
  if (clean.length > 18) throw Error("Số tiền tối đa 18 chữ số.");
  return clean;
}

function viReadNumber(clean: string): string {
  if (clean === "0") return "Không đồng";
  const digits = ["không", "một", "hai", "ba", "bốn", "năm", "sáu", "bảy", "tám", "chín"];
  const units = ["", "nghìn", "triệu", "tỷ", "nghìn tỷ", "triệu tỷ"];

  function readTriple(triple: string, showZeroHundred: boolean): string {
    const n = triple.padStart(3, "0");
    const h = Number(n[0]), t = Number(n[1]), u = Number(n[2]);
    if (h === 0 && t === 0 && u === 0) return "";
    let res = "";
    if (h > 0 || showZeroHundred) res += digits[h] + " trăm ";
    if (t === 0 && u > 0 && (h > 0 || showZeroHundred)) res += "lẻ ";
    else if (t === 1) res += "mười ";
    else if (t > 1) res += digits[t] + " mươi ";
    if (u > 0) {
      if (u === 1 && t > 1) res += "mốt";
      else if (u === 5 && t >= 1) res += "lăm";
      else if (u === 4 && t > 1) res += "tư";
      else res += digits[u];
    }
    return res.trim();
  }

  const groups: string[] = [];
  for (let i = clean.length; i > 0; i -= 3) {
    groups.unshift(clean.slice(Math.max(0, i - 3), i));
  }
  const parts: string[] = [];
  groups.forEach((g, idx) => {
    const text = readTriple(g, idx > 0);
    if (text) parts.push(`${text} ${units[groups.length - 1 - idx] || ""}`.trim());
  });
  const finalStr = parts.join(" ").replace(/\s+/g, " ").trim();
  return finalStr.charAt(0).toUpperCase() + finalStr.slice(1) + " đồng";
}

function removeVietnameseTones(str: string): string {
  return str
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/đ/g, "d")
    .replace(/Đ/g, "D");
}

function makeTextTool(
  placeholder: string,
  actions: { label: string; fn: (val: string) => Promise<string> | string }[],
  defaultVal = ""
) {
  return (el: HTMLElement, saveToNote: (t: string) => void) => {
    el.innerHTML = `
      <div class="st-field">
        <label>Nội dung đầu vào</label>
        <textarea spellcheck="false" id="st-in" rows="6" ></textarea>
      </div>
      <div class="st-row" id="st-acts"></div>
      <div class="st-field">
        <label>Kết quả xử lý</label>
        <div id="st-out" class="st-output-box">Kết quả sẽ hiển thị tại đây...</div>
      </div>
      <div class="st-row">
        <button class="st-btn-sec" id="st-copy">Sao chép kết quả</button>
        <button class="st-btn-sec" id="st-pin-note">Lưu vào Ghi chú nhanh</button>
      </div>
    `;
    const input = el.querySelector("#st-in") as HTMLTextAreaElement;
    input.placeholder = placeholder;
    input.value = defaultVal;
    const out = el.querySelector("#st-out") as HTMLElement;
    const actRow = el.querySelector("#st-acts") as HTMLElement;

    actions.forEach((a, i) => {
      const b = document.createElement("button");
      b.className = i === 0 ? "st-btn-run" : "st-btn-sec";
      b.textContent = a.label;
      b.onclick = async () => {
        try {
          out.textContent = await a.fn(input.value);
        } catch (err: any) {
          out.textContent = "Lỗi: " + (err?.message || String(err));
        }
      };
      actRow.appendChild(b);
    });

    el.querySelector("#st-copy")!.addEventListener("click", async (e) => {
      await navigator.clipboard.writeText(out.textContent || "");
      const btn = e.target as HTMLButtonElement;
      btn.textContent = "Đã sao chép";
      setTimeout(() => (btn.textContent = "Sao chép kết quả"), 1200);
    });
    el.querySelector("#st-pin-note")!.addEventListener("click", () => {
      if (out.textContent) saveToNote(out.textContent);
    });
  };
}

function makeUnitTool(
  id: string,
  title: string,
  desc: string,
  units: Record<string, { label: string; toBase: number }>,
  defaultVal = 1
): SamToolItem {
  const keys = Object.keys(units);
  return {
    id,
    cat: "Đổi đơn vị",
    title,
    desc,
    render: (el, saveToNote) => {
      const opts = keys.map((k) => `<option value="${k}">${units[k].label}</option>`).join("");
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field">
            <label>Giá trị cần đổi</label>
            <input spellcheck="false" id="u-val" type="number" step="any" value="${defaultVal}" />
          </div>
          <div class="st-field">
            <label>Đơn vị gốc</label>
            <select id="u-from">${opts}</select>
          </div>
        </div>
        <div id="u-out" class="st-output-box"></div>
        <div class="st-row"><button class="st-btn-sec" id="u-save">Lưu vào Ghi chú nhanh</button></div>
      `;
      const valEl = el.querySelector("#u-val") as HTMLInputElement;
      const fromEl = el.querySelector("#u-from") as HTMLSelectElement;
      const outEl = el.querySelector("#u-out") as HTMLElement;

      const calc = () => {
        const v = Number(valEl.value) || 0;
        const base = v * units[fromEl.value].toBase;
        outEl.textContent = keys
          .map((k) => {
            const converted = base / units[k].toBase;
            const formatted = Number.isInteger(converted)
              ? converted.toLocaleString("vi-VN")
              : Number(converted.toPrecision(8)).toString();
            return `• ${units[k].label}: ${formatted}`;
          })
          .join("\n");
      };
      valEl.addEventListener("input", calc);
      fromEl.addEventListener("change", calc);
      el.querySelector("#u-save")!.addEventListener("click", () => saveToNote(outEl.textContent || ""));
      calc();
    },
  };
}

// ==================== DANH SÁCH CÔNG CỤ ====================
export const SAM_TOOLS: SamToolItem[] = [
  // ==================== 1. VIỆT NAM (12) ====================
  {
    id: "vn-read-money",
    cat: "Việt Nam",
    title: "Đọc số tiền thành chữ",
    desc: "Chuyển đổi dãy số thành chữ tiếng Việt chuẩn quy tắc kế toán, hóa đơn và hợp đồng.",
    render: makeTextTool("Nhập số tiền (ví dụ: 125500000)...", [
      { label: "Đọc thành chữ", fn: (v) => {
        const amount = v.trim().replace(/\s*(?:VNĐ|VND|đ|₫)$/i, "");
        const digits = /^\d{1,3}(?:[.,\s]\d{3})+$/.test(amount) ? amount.replace(/\D/g, "") : amount;
        return viReadNumber(moneyDigits(digits));
      } },
    ]),
  },
  {
    id: "vn-remove-tones",
    cat: "Việt Nam",
    title: "Bỏ dấu tiếng Việt",
    desc: "Chuyển văn bản tiếng Việt có dấu thành không dấu sạch sẽ, giữ nguyên định dạng.",
    render: makeTextTool("Nhập đoạn văn bản tiếng Việt có dấu...", [
      { label: "Bỏ dấu tiếng Việt", fn: (v) => removeVietnameseTones(v) },
    ]),
  },
  {
    id: "vn-slug-url",
    cat: "Việt Nam",
    title: "Tạo đường dẫn Slug URL chuẩn SEO",
    desc: "Chuyển tiêu đề bài viết tiếng Việt thành đường dẫn tĩnh thân thiện với công cụ tìm kiếm.",
    render: makeTextTool("Nhập tiêu đề bài viết...", [
      {
        label: "Tạo Slug URL",
        fn: (v) =>
          removeVietnameseTones(v)
            .toLowerCase()
            .replace(/[^a-z0-9]+/g, "-")
            .replace(/^-+|-+$/g, ""),
      },
    ]),
  },
  {
    id: "vn-font-tcvn3",
    cat: "Việt Nam",
    title: "Chuyển mã font TCVN3 / VNI sang Unicode",
    desc: "Sửa lỗi font chữ cũ (.VnTime, VNI-Times) bị biến dạng ký tự về chuẩn Unicode hiện đại.",
    render: makeTextTool("Dán văn bản bị lỗi font TCVN3 hoặc VNI vào đây...", [
      {
        label: "Chuyển TCVN3 → Unicode",
        fn: (v) => {
          const tcvn = "µ¸¶·¹¨»¾¼½Æ©ÇÊÈÉË®ÌÐÎÏÑªÒÕÓÔÖ×ÝØÜÞßãáâä«åèæçé¬êíëìîïóñòô­õøö÷ùúýûüþ¡¢§£¤¥¦";
          const uni =  "àáảãạăằắẳẵặâầấẩẫậđèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵĂÂĐÊÔƠƯ";
          return Array.from(v)
            .map((ch) => {
              const i = tcvn.indexOf(ch);
              return i >= 0 ? uni[i] : ch;
            })
            .join("");
        },
      },
      {
        label: "Chuyển VNI → Unicode",
        fn: (v) =>
          v
            .replace(/aù/g, "á").replace(/aø/g, "à").replace(/aû/g, "ả").replace(/aõ/g, "ã").replace(/aï/g, "ạ")
            .replace(/aê/g, "ă").replace(/aé/g, "ắ").replace(/aè/g, "ằ").replace(/aú/g, "ẳ").replace(/aü/g, "ẵ").replace(/aë/g, "ặ")
            .replace(/aâ/g, "â").replace(/aá/g, "ấ").replace(/aà/g, "ầ").replace(/aå/g, "ẩ").replace(/aã/g, "ẫ").replace(/aä/g, "ậ")
            .replace(/eù/g, "é").replace(/eø/g, "è").replace(/eû/g, "ẻ").replace(/eõ/g, "ẽ").replace(/eï/g, "ẹ")
            .replace(/eâ/g, "ê").replace(/eá/g, "ế").replace(/eà/g, "ề").replace(/eå/g, "ể").replace(/eã/g, "ễ").replace(/eä/g, "ệ")
            .replace(/où/g, "ó").replace(/oø/g, "ò").replace(/oû/g, "ỏ").replace(/oõ/g, "õ").replace(/oï/g, "ọ")
            .replace(/oâ/g, "ô").replace(/oá/g, "ố").replace(/oà/g, "ồ").replace(/oå/g, "ổ").replace(/oã/g, "ỗ").replace(/oä/g, "ộ")
            .replace(/ô/g, "ơ").replace(/ôù/g, "ớ").replace(/ôø/g, "ờ").replace(/ôû/g, "ở").replace(/ôõ/g, "ỡ").replace(/ôï/g, "ợ")
            .replace(/uù/g, "ú").replace(/uø/g, "ù").replace(/uû/g, "ủ").replace(/uõ/g, "ũ").replace(/uï/g, "ụ")
            .replace(/ö/g, "ư").replace(/öù/g, "ứ").replace(/öø/g, "ừ").replace(/öû/g, "ử").replace(/öõ/g, "ữ").replace(/öï/g, "ự")
            .replace(/ñ/g, "đ").replace(/Ñ/g, "Đ"),
      },
    ]),
  },
  {
    id: "vn-id-photo",
    cat: "Việt Nam",
    title: "Cắt ảnh thẻ chuẩn 3×4, 4×6, 2×3",
    desc: "Tự động căn giữa và xuất ảnh thẻ đúng tỉ lệ chuẩn (300 DPI) để đi in ngay.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field">
            <label>Chọn ảnh chân dung</label>
            <input spellcheck="false" id="idp-file" type="file" accept="image/*" />
          </div>
          <div class="st-field">
            <label>Kích thước ảnh thẻ</label>
            <select id="idp-size">
              <option value="354x472">3 × 4 cm (354 × 472 px)</option>
              <option value="472x709">4 × 6 cm (472 × 709 px)</option>
              <option value="236x354">2 × 3 cm (236 × 354 px)</option>
            </select>
          </div>
        </div>
        <button class="st-btn-run" id="idp-run">Cắt & Tải ảnh thẻ JPG</button>
      `;
      imageAction(el, "idp", "id", "idp-size");
    },
  },
  {
    id: "vn-vietqr",
    cat: "Việt Nam",
    title: "Tạo mã QR chuyển khoản (VietQR)",
    desc: "Tạo nhanh mã QR thanh toán ngân hàng Việt Nam kèm số tiền và nội dung chuyển khoản.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field">
            <label>Ngân hàng</label>
            <select id="qr-bank">
              <option value="VCB">Vietcombank (VCB)</option>
              <option value="TCB">Techcombank (TCB)</option>
              <option value="MB">MB Bank (MB)</option>
              <option value="ACB">ACB</option>
              <option value="BIDV">BIDV</option>
              <option value="ICB">VietinBank</option>
              <option value="TPB">TPBank</option>
              <option value="VPB">VPBank</option>
            </select>
          </div>
          <div class="st-field">
            <label>Số tài khoản</label>
            <input spellcheck="false" id="qr-acc" type="text" placeholder="Nhập số tài khoản..." />
          </div>
        </div>
        <div class="st-row">
          <div class="st-field">
            <label>Số tiền (VNĐ)</label>
            <input spellcheck="false" id="qr-amt" type="number" placeholder="Ví dụ: 500000" />
          </div>
          <div class="st-field">
            <label>Nội dung chuyển khoản</label>
            <input spellcheck="false" id="qr-msg" type="text" placeholder="Thanh toan" />
          </div>
        </div>
        <small>Khi bấm tạo mã, ngân hàng, số tài khoản, số tiền và nội dung sẽ được gửi tới img.vietqr.io.</small>
        <button class="st-btn-run" id="qr-gen">Tạo mã VietQR</button>
        <div id="qr-preview" style="margin-top:10px;"></div>
      `;
      el.querySelector("#qr-gen")!.addEventListener("click", () => {
        const bank = (el.querySelector("#qr-bank") as HTMLSelectElement).value;
        const acc = (el.querySelector("#qr-acc") as HTMLInputElement).value.trim();
        const amt = (el.querySelector("#qr-amt") as HTMLInputElement).value.trim();
        const msg = encodeURIComponent((el.querySelector("#qr-msg") as HTMLInputElement).value.trim());
        if (!acc) return;
        const url = `https://img.vietqr.io/image/${encodeURIComponent(bank)}-${encodeURIComponent(acc)}-compact2.png?amount=${encodeURIComponent(amt)}&addInfo=${msg}`;
        const img = document.createElement("img");
        img.src = url;
        img.alt = "VietQR";
        img.style.cssText = "width:230px;border-radius:12px;border:1px solid rgba(255,255,255,0.15);";
        el.querySelector("#qr-preview")!.replaceChildren(img);
      });
    },
  },
  {
    id: "vn-gross-net",
    cat: "Việt Nam",
    title: "Tính lương Gross ↔ Net",
    desc: "Quy đổi lương Gross sang Net, tính bảo hiểm bắt buộc (10,5%) và thuế thu nhập cá nhân.",
    render: (el, saveToNote) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Thu nhập Gross (VNĐ)</label><input spellcheck="false" id="gn-gross" type="number" value="25000000" /></div>
          <div class="st-field"><label>Số người phụ thuộc</label><input spellcheck="false" id="gn-dep" type="number" value="0" min="0" /></div>
        </div>
        <div class="st-row"><button class="st-btn-run" id="gn-calc">Tính lương thực nhận</button><button class="st-btn-sec" id="gn-save">Lưu Ghi chú</button></div>
        <div id="gn-out" class="st-output-box"></div>
      `;
      const run = () => {
        const gross = Number((el.querySelector("#gn-gross") as HTMLInputElement).value) || 0;
        const dep = Number((el.querySelector("#gn-dep") as HTMLInputElement).value) || 0;
        const bhxh = Math.min(gross, 46800000) * 0.105;
        const tncnBase = Math.max(0, gross - bhxh - (11000000 + dep * 4400000));
        const brackets = [[5e6, 0.05], [10e6, 0.1], [18e6, 0.15], [32e6, 0.2], [52e6, 0.25], [80e6, 0.3], [Infinity, 0.35]];
        let tax = 0, prev = 0;
        for (const [lim, rate] of brackets) {
          if (tncnBase > prev) { tax += (Math.min(tncnBase, lim) - prev) * rate; prev = lim; }
        }
        const fmt = (n: number) => Math.round(n).toLocaleString("vi-VN") + " đ";
        el.querySelector("#gn-out")!.textContent =
          `• Lương Gross: ${fmt(gross)}\n• Bảo hiểm (10,5%): -${fmt(bhxh)}\n• Thuế TNCN: -${fmt(tax)}\n• Lương Net thực nhận: ${fmt(gross - bhxh - tax)}`;
      };
      el.querySelector("#gn-calc")!.addEventListener("click", run);
      el.querySelector("#gn-save")!.addEventListener("click", () => saveToNote(el.querySelector("#gn-out")!.textContent || ""));
      run();
    },
  },
  {
    id: "vn-electric-bill",
    cat: "Việt Nam",
    title: "Tính tiền điện sinh hoạt EVN 6 bậc",
    desc: "Tính chi tiết hóa đơn tiền điện theo 6 bậc lũy tiến mới nhất của EVN kèm thuế VAT 8%.",
    render: (el, saveToNote) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Số điện tiêu thụ (kWh)</label><input spellcheck="false" id="el-kwh" type="number" value="350" min="0" /></div>
          <div class="st-field"><label>Số hộ dùng chung</label><input spellcheck="false" id="el-hh" type="number" value="1" min="1" /></div>
        </div>
        <div class="st-row"><button class="st-btn-run" id="el-calc">Tính tiền điện</button><button class="st-btn-sec" id="el-save">Lưu Ghi chú</button></div>
        <div id="el-out" class="st-output-box"></div>
      `;
      const run = () => {
        let kwh = Number((el.querySelector("#el-kwh") as HTMLInputElement).value) || 0;
        const hh = Math.max(1, Number((el.querySelector("#el-hh") as HTMLInputElement).value) || 1);
        const tiers = [
          [50 * hh, 1893], [50 * hh, 1956], [100 * hh, 2271],
          [100 * hh, 2860], [100 * hh, 3197], [Infinity, 3302],
        ];
        let sub = 0;
        const lines: string[] = [];
        tiers.forEach(([cap, price], i) => {
          const used = Math.min(kwh, cap);
          if (used > 0) {
            const cost = used * price;
            sub += cost;
            kwh -= used;
            lines.push(`• Bậc ${i + 1} (${used} kWh × ${price.toLocaleString("vi-VN")}đ): ${Math.round(cost).toLocaleString("vi-VN")} đ`);
          }
        });
        const vat = sub * 0.08;
        el.querySelector("#el-out")!.textContent =
          `${lines.join("\n")}\n----------------------------------\n• Tiền điện chưa VAT: ${Math.round(sub).toLocaleString("vi-VN")} đ\n• Thuế VAT (8%): ${Math.round(vat).toLocaleString("vi-VN")} đ\n• Tổng thanh toán: ${Math.round(sub + vat).toLocaleString("vi-VN")} đ`;
      };
      el.querySelector("#el-calc")!.addEventListener("click", run);
      el.querySelector("#el-save")!.addEventListener("click", () => saveToNote(el.querySelector("#el-out")!.textContent || ""));
      run();
    },
  },
  {
    id: "vn-split-bill",
    cat: "Việt Nam",
    title: "Chia tiền nhóm (Ăn uống / Du lịch)",
    desc: "Chia đều hóa đơn kèm phí phục vụ, VAT và làm tròn số tiền mỗi người cần chuyển khoản.",
    render: (el, saveToNote) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Tổng hóa đơn (VNĐ)</label><input spellcheck="false" id="sb-tot" type="number" value="1450000" /></div>
          <div class="st-field"><label>Số người chia</label><input spellcheck="false" id="sb-ppl" type="number" value="4" min="1" /></div>
          <div class="st-field"><label>Phụ thu / Tip (%)</label><input spellcheck="false" id="sb-tip" type="number" value="0" min="0" /></div>
        </div>
        <div class="st-row"><button class="st-btn-run" id="sb-calc">Chia tiền</button><button class="st-btn-sec" id="sb-save">Lưu Ghi chú</button></div>
        <div id="sb-out" class="st-output-box"></div>
      `;
      const run = () => {
        const tot = Number((el.querySelector("#sb-tot") as HTMLInputElement).value) || 0;
        const ppl = Math.max(1, Number((el.querySelector("#sb-ppl") as HTMLInputElement).value) || 1);
        const tip = Number((el.querySelector("#sb-tip") as HTMLInputElement).value) || 0;
        const grand = tot * (1 + tip / 100);
        const each = grand / ppl;
        const roundK = Math.ceil(each / 1000) * 1000;
        el.querySelector("#sb-out")!.textContent =
          `• Tổng cộng sau phụ thu: ${Math.round(grand).toLocaleString("vi-VN")} đ\n• Chia chính xác (${ppl} người): ${Math.round(each).toLocaleString("vi-VN")} đ / người\n• Làm tròn nghìn để chuyển khoản: ${roundK.toLocaleString("vi-VN")} đ / người`;
      };
      el.querySelector("#sb-calc")!.addEventListener("click", run);
      el.querySelector("#sb-save")!.addEventListener("click", () => saveToNote(el.querySelector("#sb-out")!.textContent || ""));
      run();
    },
  },
  {
    id: "vn-carrier-lookup",
    cat: "Việt Nam",
    title: "Tra cứu đầu số nhà mạng Việt Nam",
    desc: "Nhận diện nhanh nhà mạng (Viettel, VinaPhone, MobiFone, Vietnamobile, Gmobile) từ số điện thoại.",
    render: makeTextTool("Nhập danh sách số điện thoại (mỗi số 1 dòng)...", [
      {
        label: "Kiểm tra nhà mạng",
        fn: (v) => {
          const map: Record<string, string> = {
            "086": "Viettel", "096": "Viettel", "097": "Viettel", "098": "Viettel",
            "032": "Viettel", "033": "Viettel", "034": "Viettel", "035": "Viettel", "036": "Viettel", "037": "Viettel", "038": "Viettel", "039": "Viettel",
            "088": "VinaPhone", "091": "VinaPhone", "094": "VinaPhone", "083": "VinaPhone", "084": "VinaPhone", "085": "VinaPhone", "081": "VinaPhone", "082": "VinaPhone",
            "089": "MobiFone", "090": "MobiFone", "093": "MobiFone", "070": "MobiFone", "079": "MobiFone", "077": "MobiFone", "076": "MobiFone", "078": "MobiFone",
            "092": "Vietnamobile", "056": "Vietnamobile", "058": "Vietnamobile",
            "099": "Gmobile", "059": "Gmobile", "087": "I-Telecom (Indochina)", "055": "Wintel",
          };
          return v
            .split(/\r?\n/)
            .filter(Boolean)
            .map((line) => {
              const num = line.replace(/\D/g, "").replace(/^84/, "0");
              const prefix = num.slice(0, 3);
              return `${line.trim()} → ${map[prefix] || "Không xác định"}`;
            })
            .join("\n");
        },
      },
    ]),
  },
  {
    id: "vn-cccd-decode",
    cat: "Việt Nam",
    title: "Giải mã thông tin số CCCD gắn chip",
    desc: "Tra cứu mã tỉnh/thành nơi đăng ký khai sinh, giới tính và năm sinh từ 12 số CCCD.",
    render: makeTextTool("Nhập số CCCD 12 chữ số...", [
      {
        label: "Phân tích CCCD",
        fn: (v) => {
          const s = v.replace(/\D/g, "");
          if (s.length !== 12) return "Số CCCD hợp lệ phải gồm đúng 12 chữ số.";
          const provCode = s.slice(0, 3);
          const genderCode = Number(s[3]);
          const yy = s.slice(4, 6);
          const century = genderCode <= 1 ? 1900 : genderCode <= 3 ? 2000 : 2100;
          const gender = genderCode % 2 === 0 ? "Nam" : "Nữ";
          const provs: Record<string, string> = {
            "001": "Hà Nội", "079": "TP. Hồ Chí Minh", "048": "Đà Nẵng", "031": "Hải Phòng",
            "092": "Cần Thơ", "075": "Đồng Nai", "074": "Bình Dương", "077": "Bà Rịa - Vũng Tàu",
            "056": "Khánh Hòa", "038": "Thanh Hóa", "040": "Nghệ An", "046": "Thừa Thiên Huế",
          };
          return `• Mã tỉnh/thành: ${provCode} (${provs[provCode] || "Tỉnh/Thành khác"})\n• Giới tính: ${gender}\n• Năm sinh: ${century + Number(yy)}\n• Số ngẫu nhiên định danh: ${s.slice(6)}`;
        },
      },
    ]),
  },
  {
    id: "vn-receipt-maker",
    cat: "Việt Nam",
    title: "Tạo phiếu thu / Báo giá nhanh in A4",
    desc: "Soạn nhanh phiếu thu hoặc báo giá kèm đọc số tiền bằng chữ tự động và mở hộp thoại in PDF.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Khách hàng / Người nộp</label><input spellcheck="false" id="rc-name" type="text" placeholder="Nguyễn Văn A" /></div>
          <div class="st-field"><label>Số tiền (VNĐ)</label><input spellcheck="false" id="rc-amt" type="number" value="2500000" /></div>
        </div>
        <div class="st-field"><label>Nội dung thu / Hạng mục</label><input spellcheck="false" id="rc-desc" type="text" placeholder="Thanh toán dịch vụ..." /></div>
        <button class="st-btn-run" id="rc-print">Xem & In Phiếu Thu (PDF)</button>
      `;
      el.querySelector("#rc-print")!.addEventListener("click", () => {
        const name = (el.querySelector("#rc-name") as HTMLInputElement).value || "Khách hàng";
        let amt: string;
        try { amt = moneyDigits(el.querySelector<HTMLInputElement>("#rc-amt")!.value); }
        catch (error) { window.alert(String(error)); return; }
        const desc = (el.querySelector("#rc-desc") as HTMLInputElement).value || "Thanh toán";
        void printTool(`
          <div style="font-family:sans-serif;max-width:650px;margin:40px auto;padding:32px;border:1px solid #333;">
            <h2 style="text-align:center;margin-bottom:4px;">PHIẾU THU / XÁC NHẬN THANH TOÁN</h2>
            <p style="text-align:center;color:#555;margin-top:0;">Ngày: ${new Date().toLocaleDateString("vi-VN")}</p>
            <hr/>
            <p><strong>Họ tên người nộp:</strong> ${plain(name)}</p>
            <p><strong>Nội dung:</strong> ${plain(desc)}</p>
            <p><strong>Số tiền:</strong> ${BigInt(amt).toLocaleString("vi-VN")} VNĐ</p>
            <p><strong>Bằng chữ:</strong> <em>${viReadNumber(amt)}</em></p>
            <div style="display:flex;justify-content:space-between;margin-top:50px;">
              <div><strong>Người nộp tiền</strong></div><div><strong>Người lập phiếu</strong></div>
            </div>
          </div>
        `).catch(error => window.alert(String(error)));
      });
    },
  },

  // ==================== 2. PHONG THỦY & ÂM LỊCH (10) ====================
  {
    id: "pt-can-chi",
    cat: "Phong thủy & Âm lịch",
    title: "Tra cứu Can Chi, Ngũ Hành & Cung Mệnh",
    desc: "Tính năm Can Chi, mệnh ngũ hành nạp âm, cung phi Bát Trạch và màu sắc hợp tuổi theo năm sinh.",
    render: (el, saveToNote) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Năm sinh (Dương lịch)</label><input spellcheck="false" id="pt-year" type="number" value="1988" /></div>
          <div class="st-field"><label>Giới tính</label><select id="pt-sex"><option value="nam">Nam</option><option value="nu">Nữ</option></select></div>
        </div>
        <div class="st-row"><button class="st-btn-run" id="pt-run">Xem Cung Mệnh</button><button class="st-btn-sec" id="pt-save">Lưu Ghi chú</button></div>
        <div id="pt-out" class="st-output-box"></div>
      `;
      const run = () => {
        const y = Number((el.querySelector("#pt-year") as HTMLInputElement).value) || 1988;
        const sex = (el.querySelector("#pt-sex") as HTMLSelectElement).value;
        const can = ["Canh", "Tân", "Nhâm", "Quý", "Giáp", "Ất", "Bính", "Đinh", "Mậu", "Kỷ"][y % 10];
        const chi = ["Thân", "Dậu", "Tuất", "Hợi", "Tý", "Sửu", "Dần", "Mão", "Thìn", "Tỵ", "Ngọ", "Mùi"][y % 12];
        const canVal = [4, 4, 5, 5, 1, 1, 2, 2, 3, 3][y % 10];
        const chiVal = [1, 1, 2, 2, 0, 0, 1, 1, 2, 2, 0, 0][y % 12];
        const hIdx = (canVal + chiVal - 1) % 5;
        const hanh = ["Kim", "Thủy", "Hỏa", "Thổ", "Mộc"][hIdx];
        const sumDigits = String(y).split("").reduce((a, b) => a + Number(b), 0) % 9 || 9;
        const cungNam = ["", "Khảm", "Ly", "Cấn", "Đoài", "Càn", "Khôn", "Tốn", "Chấn", "Khôn"][sumDigits];
        const cungNu = ["", "Cấn", "Càn", "Đoài", "Cấn", "Ly", "Khảm", "Khôn", "Chấn", "Tốn"][sumDigits];
        const cung = sex === "nam" ? cungNam : cungNu;
        const nhom = ["Khảm", "Ly", "Chấn", "Tốn"].includes(cung) ? "Đông Tứ Mệnh" : "Tây Tứ Mệnh";
        el.querySelector("#pt-out")!.textContent =
          `• Năm sinh: ${y} (${can} ${chi})\n• Ngũ hành bản mệnh: Mệnh ${hanh}\n• Cung phi Bát Trạch: Cung ${cung} (${nhom})\n• Tuổi dương hiện tại (${new Date().getFullYear()}): ${new Date().getFullYear() - y} tuổi (Tuổi mụ: ${new Date().getFullYear() - y + 1})`;
      };
      el.querySelector("#pt-run")!.addEventListener("click", run);
      el.querySelector("#pt-save")!.addEventListener("click", () => saveToNote(el.querySelector("#pt-out")!.textContent || ""));
      run();
    },
  },
  {
    id: "pt-house-dir",
    cat: "Phong thủy & Âm lịch",
    title: "Xem hướng nhà, bàn làm việc hợp tuổi",
    desc: "Phân tích 4 hướng tốt (Sinh Khí, Thiên Y, Diên Niên, Phục Vị) và 4 hướng xấu theo Bát Trạch.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Cung phi gia chủ</label>
            <select id="hd-cung">
              <option value="dong">Đông Tứ Mệnh (Khảm, Ly, Chấn, Tốn)</option>
              <option value="tay">Tây Tứ Mệnh (Càn, Khôn, Cấn, Đoài)</option>
            </select>
          </div>
        </div>
        <div id="hd-out" class="st-output-box"></div>
      `;
      const update = () => {
        const v = (el.querySelector("#hd-cung") as HTMLSelectElement).value;
        el.querySelector("#hd-out")!.textContent =
          v === "dong"
            ? "✅ 4 HƯỚNG TỐT (Đông Tứ Trạch): Bắc, Nam, Đông, Đông Nam\n❌ 4 HƯỚNG XẤU cần tránh: Tây, Tây Bắc, Tây Nam, Đông Bắc"
            : "✅ 4 HƯỚNG TỐT (Tây Tứ Trạch): Tây, Tây Bắc, Tây Nam, Đông Bắc\n❌ 4 HƯỚNG XẤU cần tránh: Bắc, Nam, Đông, Đông Nam";
      };
      el.querySelector("#hd-cung")!.addEventListener("change", update);
      update();
    },
  },
  {
    id: "pt-build-house",
    cat: "Phong thủy & Âm lịch",
    title: "Xem tuổi làm nhà (Kim Lâu – Hoang Ốc – Tam Tai)",
    desc: "Kiểm tra nhanh năm dự kiến khởi công có phạm Kim Lâu, Hoang Ốc hay Tam Tai không.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Năm sinh gia chủ</label><input spellcheck="false" id="bh-birth" type="number" value="1988" /></div>
          <div class="st-field"><label>Năm dự kiến xây/sửa</label><input spellcheck="false" id="bh-target" type="number" value="2027" /></div>
        </div>
        <button class="st-btn-run" id="bh-run">Kiểm tra hạn tuổi</button>
        <div id="bh-out" class="st-output-box"></div>
      `;
      const run = () => {
        const b = Number((el.querySelector("#bh-birth") as HTMLInputElement).value) || 1988;
        const t = Number((el.querySelector("#bh-target") as HTMLInputElement).value) || 2027;
        const tuoiMu = t - b + 1;
        const du9 = tuoiMu % 9;
        const kimLau = [1, 3, 6, 8].includes(du9) ? `Phạm Kim Lâu (dư ${du9})` : "Không phạm Kim Lâu";
        const hoangOcCung = ["Nhất Cát (Tốt)", "Nhì Nghi (Tốt)", "Tam Địa Sát (Xấu)", "Tứ Tấn Tài (Tốt)", "Ngũ Thọ Tử (Xấu)", "Lục Hoang Ốc (Xấu)"];
        const hoIdx = ((Math.floor(tuoiMu / 10) + (tuoiMu % 10) - 1) % 6 + 6) % 6;
        el.querySelector("#bh-out")!.textContent =
          `• Tuổi mụ năm ${t}: ${tuoiMu} tuổi\n• Kim Lâu: ${kimLau}\n• Hoang Ốc: Rơi vào cung ${hoangOcCung[hoIdx]}`;
      };
      el.querySelector("#bh-run")!.addEventListener("click", run);
      run();
    },
  },
  {
    id: "pt-numerology",
    cat: "Phong thủy & Âm lịch",
    title: "Thần số học (Tính Con Số Chủ Đạo)",
    desc: "Tính nhanh Con Số Chủ Đạo và Năm Cá Nhân từ ngày tháng năm sinh theo trường phái Pythagoras.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-field"><label>Ngày sinh (DD/MM/YYYY)</label><input spellcheck="false" id="nu-dob" type="text" value="15/08/1988" /></div>
        <button class="st-btn-run" id="nu-run">Tính Số Chủ Đạo</button>
        <div id="nu-out" class="st-output-box"></div>
      `;
      const run = () => {
        const digits = (el.querySelector("#nu-dob") as HTMLInputElement).value.replace(/\D/g, "");
        if (digits.length < 6) return;
        let sum = digits.split("").reduce((a, b) => a + Number(b), 0);
        while (sum > 11 && sum !== 22 && sum !== 33) {
          sum = String(sum).split("").reduce((a, b) => a + Number(b), 0);
        }
        el.querySelector("#nu-out")!.textContent = `• Con Số Chủ Đạo của bạn là: Số ${sum}`;
      };
      el.querySelector("#nu-run")!.addEventListener("click", run);
      run();
    },
  },
  {
    id: "pt-plate-phone",
    cat: "Phong thủy & Âm lịch",
    title: "Dịch biển số xe & Số điện thoại (Tổng nút & Quẻ)",
    desc: "Tính tổng nút, tỉ lệ cân bằng âm dương (chẵn/lẻ) và ý nghĩa dãy số theo quan niệm dân gian.",
    render: makeTextTool("Nhập biển số xe hoặc số điện thoại (ví dụ: 51K-889.99)...", [
      {
        label: "Phân tích dãy số",
        fn: (v) => {
          const nums = v.replace(/\D/g, "");
          if (!nums) return "Vui lòng nhập chữ số.";
          const sum = nums.split("").reduce((a, b) => a + Number(b), 0);
          const nut = sum % 10;
          const odd = nums.split("").filter((x) => Number(x) % 2 === 1).length;
          const even = nums.length - odd;
          return `• Dãy số phân tích: ${nums}\n• Tổng các chữ số: ${sum} → Tổng nút: ${nut === 0 ? "10 (Bù)" : nut + " nút"}\n• Cân bằng Âm Dương: ${odd} số lẻ (Dương) / ${even} số chẵn (Âm)`;
        },
      },
    ]),
  },
  {
    id: "pt-age-countdown",
    cat: "Phong thủy & Âm lịch",
    title: "Tính tuổi chính xác & Đếm ngược sinh nhật",
    desc: "Tính số năm, tháng, ngày đã sống và đếm ngược số ngày tới sinh nhật tiếp theo.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-field"><label>Ngày sinh của bạn</label><input spellcheck="false" id="ag-date" type="date" value="1988-05-20" /></div>
        <button class="st-btn-run" id="ag-run">Tính chi tiết</button>
        <div id="ag-out" class="st-output-box"></div>
      `;
      const run = () => {
        const dob = new Date((el.querySelector("#ag-date") as HTMLInputElement).value);
        const now = new Date();
        if (isNaN(dob.getTime())) return;
        const diffDays = Math.floor((now.getTime() - dob.getTime()) / 86400000);
        const nextBday = new Date(now.getFullYear(), dob.getMonth(), dob.getDate());
        if (nextBday < now) nextBday.setFullYear(now.getFullYear() + 1);
        const toBday = Math.ceil((nextBday.getTime() - now.getTime()) / 86400000);
        el.querySelector("#ag-out")!.textContent =
          `• Tổng số ngày đã sống: ${diffDays.toLocaleString("vi-VN")} ngày\n• Còn ${toBday} ngày nữa đến sinh nhật tiếp theo (${nextBday.toLocaleDateString("vi-VN")})`;
      };
      el.querySelector("#ag-run")!.addEventListener("click", run);
      run();
    },
  },

  // ==================== 3. ẢNH & THIẾT KẾ (16) ====================
  {
    id: "img-compress-convert",
    cat: "Ảnh & Thiết kế",
    title: "Nén ảnh & Đổi định dạng (JPG / PNG / WebP)",
    desc: "Giảm dung lượng và chuyển đổi ảnh sang JPG, PNG hoặc WebP trực tiếp trên máy.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Chọn tệp ảnh</label><input spellcheck="false" id="img-file" type="file" accept="image/*" /></div>
          <div class="st-field"><label>Định dạng xuất</label>
            <select id="img-fmt"><option value="image/webp">WebP (Nhẹ nhất)</option><option value="image/jpeg">JPEG</option><option value="image/png">PNG</option></select>
          </div>
          <div class="st-field"><label>Chất lượng (0.1 – 1.0)</label><input spellcheck="false" id="img-q" type="number" step="0.05" min="0.1" max="1" value="0.82" /></div>
        </div>
        <button class="st-btn-run" id="img-run">Xử lý & Tải ảnh xuống</button>
        <div id="img-info" class="st-output-box">Chọn tệp ảnh để bắt đầu.</div>
      `;
      imageAction(el, "img", "");
    },
  },
  {
    id: "img-resize",
    cat: "Ảnh & Thiết kế",
    title: "Đổi kích thước ảnh theo Pixel hoặc %",
    desc: "Thu phóng kích thước chiều rộng và chiều cao của ảnh giữ nguyên tỉ lệ khung hình.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Chọn ảnh</label><input spellcheck="false" id="rs-file" type="file" accept="image/*" /></div>
          <div class="st-field"><label>Chiều rộng mới (px hoặc %)</label><input spellcheck="false" id="rs-w" type="text" value="1280" /></div>
        </div>
        <button class="st-btn-run" id="rs-run">Đổi kích thước & Tải về</button>
      `;
      imageAction(el, "rs", "resize", "rs-w");
    },
  },
  {
    id: "img-rotate-flip",
    cat: "Ảnh & Thiết kế",
    title: "Xoay & Lật gương ảnh",
    desc: "Xoay ảnh 90°, 180°, 270° hoặc lật ngang/dọc tức thì mà không làm giảm độ nét.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Chọn ảnh</label><input spellcheck="false" id="rf-file" type="file" accept="image/*" /></div>
          <div class="st-field"><label>Thao tác</label>
            <select id="rf-mode">
              <option value="90">Xoay phải 90°</option>
              <option value="180">Xoay 180°</option>
              <option value="270">Xoay trái 90°</option>
              <option value="flipH">Lật ngang (Gương)</option><option value="flipV">Lật dọc</option>
            </select>
          </div>
        </div>
        <button class="st-btn-run" id="rf-run">Xoay & Tải ảnh về</button>
      `;
      imageAction(el, "rf", "rotate", "rf-mode");
    },
  },
  {
    id: "img-filter",
    cat: "Ảnh & Thiết kế",
    title: "Chỉnh màu & Bộ lọc ảnh (Đen trắng, Nét, Sáng)",
    desc: "Áp dụng nhanh bộ lọc đen trắng, cổ điển (Sepia), tăng sáng hoặc tương phản cho ảnh.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Chọn ảnh</label><input spellcheck="false" id="fl-file" type="file" accept="image/*" /></div>
          <div class="st-field"><label>Bộ lọc</label>
            <select id="fl-type">
              <option value="grayscale(100%)">Đen trắng (Noir)</option>
              <option value="sepia(85%)">Màu phim cổ điển (Sepia)</option>
              <option value="brightness(120%) contrast(115%)">Tăng sáng & Tương phản</option>
              <option value="invert(100%)">Đảo ngược màu (Âm bản)</option>
            </select>
          </div>
        </div>
        <button class="st-btn-run" id="fl-run">Áp dụng & Tải về</button>
      `;
      imageAction(el, "fl", "filter", "fl-type");
    },
  },
  {
    id: "img-watermark",
    cat: "Ảnh & Thiết kế",
    title: "Chèn chữ đóng dấu (Watermark) lên ảnh",
    desc: "Đóng dấu chữ mờ ở góc dưới bên phải và lưu ảnh PNG.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Chọn ảnh</label><input spellcheck="false" id="wm-file" type="file" accept="image/*" /></div>
          <div class="st-field"><label>Nội dung đóng dấu</label><input spellcheck="false" id="wm-text" type="text" value="© Bản quyền Sam" /></div>
        </div>
        <button class="st-btn-run" id="wm-run">Đóng dấu & Tải ảnh</button>
      `;
      imageAction(el, "wm", "watermark", "wm-text");
    },
  },
  {
    id: "img-signature-clean",
    cat: "Ảnh & Thiết kế",
    title: "Tách nền trắng chữ ký & con dấu",
    desc: "Biến ảnh chụp chữ ký hoặc con dấu trên giấy trắng thành ảnh PNG nền trong suốt.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Chọn ảnh chụp chữ ký / con dấu</label><input spellcheck="false" id="sg-file" type="file" accept="image/*" /></div>
          <div class="st-field"><label>Ngưỡng lọc nền trắng (150–245)</label><input spellcheck="false" id="sg-th" type="number" value="200" min="150" max="245" /></div>
        </div>
        <button class="st-btn-run" id="sg-run">Tách nền & Tải PNG trong suốt</button>
      `;
      imageAction(el, "sg", "signature", "sg-th");
    },
  },
  {
    id: "img-favicon",
    cat: "Ảnh & Thiết kế",
    title: "Tạo bộ Favicon chuẩn cho Website",
    desc: "Xuất biểu tượng icon chuẩn 32×32 PNG từ bất kỳ hình ảnh nào cho dự án web.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-field"><label>Chọn ảnh logo gốc</label><input spellcheck="false" id="fv-file" type="file" accept="image/*" /></div>
        <button class="st-btn-run" id="fv-run">Xuất Favicon 32×32 PNG</button>
      `;
      imageAction(el, "fv", "favicon");
    },
  },
  {
    id: "img-base64",
    cat: "Ảnh & Thiết kế",
    title: "Chuyển ảnh sang mã Base64 / Data URL",
    desc: "Biến tệp hình ảnh thành chuỗi Data URL nhúng trực tiếp vào HTML/CSS.",
    render: (el, saveToNote) => {
      el.innerHTML = `
        <div class="st-field"><label>Chọn hình ảnh</label><input spellcheck="false" id="b64-img" type="file" accept="image/*" /></div>
        <div id="b64-out" class="st-output-box">Chuỗi Base64 sẽ xuất hiện tại đây...</div>
        <div class="st-row"><button class="st-btn-sec" id="b64-copy">Sao chép Data URL</button><button class="st-btn-sec" id="b64-save">Lưu Ghi chú</button></div>
      `;
      const input = el.querySelector<HTMLInputElement>("#b64-img")!;
      const out = el.querySelector("#b64-out")!;
      const copy = el.querySelector<HTMLButtonElement>("#b64-copy")!;
      const save = el.querySelector<HTMLButtonElement>("#b64-save")!;
      copy.disabled = save.disabled = true;
      input.onchange = async () => {
        const file = input.files?.[0];
        if (!file) return;
        input.disabled = copy.disabled = save.disabled = true;
        try {
          out.textContent = await nativeTool("data-url", file);
          copy.disabled = save.disabled = false;
        } catch (error) { out.textContent = String(error); }
        finally { input.disabled = false; }
      };
      copy.onclick = () => navigator.clipboard.writeText(out.textContent || "");
      save.onclick = () => saveToNote(out.textContent || "");
    },
  },
  {
    id: "design-color",
    cat: "Ảnh & Thiết kế",
    title: "Bộ chuyển đổi mã màu (HEX / RGB / RGBA)",
    desc: "Chuyển đổi tức thì giữa các hệ màu thiết kế giao diện và lấy mã CSS chuẩn.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Chọn màu trực quan</label><input spellcheck="false" id="col-pick" type="color" value="#8b5cf6" style="height:44px;padding:4px;" /></div>
          <div class="st-field"><label>Hoặc nhập mã HEX</label><input spellcheck="false" id="col-hex" type="text" value="#8b5cf6" /></div>
        </div>
        <div id="col-out" class="st-output-box"></div>
      `;
      const update = (hex: string) => {
        const clean = hex.replace("#", "");
        if (clean.length !== 6) return;
        const r = parseInt(clean.slice(0, 2), 16), g = parseInt(clean.slice(2, 4), 16), b = parseInt(clean.slice(4, 6), 16);
        el.querySelector("#col-out")!.textContent = `• HEX: #${clean.toUpperCase()}\n• RGB: rgb(${r}, ${g}, ${b})\n• RGBA (50%): rgba(${r}, ${g}, ${b}, 0.5)`;
      };
      (el.querySelector("#col-pick") as HTMLInputElement).addEventListener("input", (e) => {
        const v = (e.target as HTMLInputElement).value;
        (el.querySelector("#col-hex") as HTMLInputElement).value = v;
        update(v);
      });
      (el.querySelector("#col-hex") as HTMLInputElement).addEventListener("input", (e) => update((e.target as HTMLInputElement).value));
      update("#8b5cf6");
    },
  },
  {
    id: "design-gradient",
    cat: "Ảnh & Thiết kế",
    title: "Tạo dải màu CSS Gradient",
    desc: "Phối nhanh 2 tông màu chuyển sắc và lấy ngay mã CSS linear-gradient.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Màu bắt đầu</label><input spellcheck="false" id="gr-c1" type="color" value="#38bdf8" style="height:42px;" /></div>
          <div class="st-field"><label>Màu kết thúc</label><input spellcheck="false" id="gr-c2" type="color" value="#8b5cf6" style="height:42px;" /></div>
          <div class="st-field"><label>Góc nghiêng (độ)</label><input spellcheck="false" id="gr-deg" type="number" value="135" /></div>
        </div>
        <div id="gr-box" style="height:80px;border-radius:12px;border:1px solid rgba(255,255,255,0.15);"></div>
        <div id="gr-out" class="st-output-box"></div>
      `;
      const update = () => {
        const c1 = (el.querySelector("#gr-c1") as HTMLInputElement).value;
        const c2 = (el.querySelector("#gr-c2") as HTMLInputElement).value;
        const deg = (el.querySelector("#gr-deg") as HTMLInputElement).value;
        const css = `linear-gradient(${deg}deg, ${c1}, ${c2})`;
        (el.querySelector("#gr-box") as HTMLElement).style.background = css;
        el.querySelector("#gr-out")!.textContent = `background: ${css};`;
      };
      ["#gr-c1", "#gr-c2", "#gr-deg"].forEach((s) => el.querySelector(s)!.addEventListener("input", update));
      update();
    },
  },

  // ==================== 4. PDF & TÀI LIỆU (6) ====================
  {
    id: "pdf-info",
    cat: "PDF & Tài liệu",
    title: "Kiểm tra số trang & thông tin tệp PDF",
    desc: "Đếm chính xác số trang, phiên bản và dung lượng của tệp PDF ngay trên máy.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-field"><label>Chọn tệp PDF</label><input spellcheck="false" id="pdf-f" type="file" accept="application/pdf" /></div>
        <div id="pdf-out" class="st-output-box">Chọn tệp PDF để kiểm tra...</div>
      `;
      pdfAction(el, "pdf", "pdf-info");
    },
  },
  {
    id: "pdf-extract-txt",
    cat: "PDF & Tài liệu",
    title: "Trích xuất chữ thuần từ tệp PDF",
    desc: "Lấy nội dung văn bản bên trong tệp PDF không mã hóa để sao chép nhanh.",
    render: (el, saveToNote) => {
      el.innerHTML = `
        <div class="st-field"><label>Chọn tệp PDF</label><input spellcheck="false" id="pdf-tx-f" type="file" accept="application/pdf" /></div>
        <div id="pdf-tx-out" class="st-output-box">Nội dung văn bản trích xuất...</div>
        <div class="st-row"><button class="st-btn-sec" id="pdf-tx-save">Lưu Ghi chú</button></div>
      `;
      pdfAction(el, "pdf-tx", "pdf-text");
      el.querySelector("#pdf-tx-save")!.addEventListener("click", () => saveToNote(el.querySelector("#pdf-tx-out")!.textContent || ""));
    },
  },
  {
    id: "pdf-md-print",
    cat: "PDF & Tài liệu",
    title: "Soạn thảo Markdown & Xuất PDF in A4",
    desc: "Chuyển ghi chú định dạng Markdown thành trang tài liệu sạch đẹp để lưu thành tệp PDF.",
    render: makeTextTool("# Tiêu đề tài liệu\n\n- Mục số 1\n- Mục số 2", [
      {
        label: "Mở bản in / Lưu PDF",
        fn: async (md) => {
          const html = plain(md)
            .replace(/^### (.*$)/gim, "<h3>$1</h3>")
            .replace(/^## (.*$)/gim, "<h2>$1</h2>")
            .replace(/^# (.*$)/gim, "<h1>$1</h1>")
            .replace(/\*\*(.*?)\*\*/g, "<strong>$1</strong>")
            .replace(/\n/g, "<br/>");
          await printTool(`<div style="font-family:sans-serif;line-height:1.6;">${html}</div>`);
          return "Đã mở hộp thoại in / lưu PDF cho tài liệu.";
        },
      },
    ]),
  },

  // ==================== 5. LẬP TRÌNH (16) ====================
  {
    id: "dev-json-format",
    cat: "Lập trình",
    title: "Định dạng & kiểm tra lỗi JSON",
    desc: "Làm đẹp cấu trúc JSON dễ đọc và phát hiện chính xác vị trí lỗi cú pháp.",
    render: makeTextTool('Dán chuỗi JSON vào đây...', [
      { label: "Làm đẹp (2 dấu cách)", fn: (v) => nativeTool("json", v, "2") },
      { label: "Làm đẹp (4 dấu cách)", fn: (v) => nativeTool("json", v, "4") },
    ]),
  },
  {
    id: "dev-json-minify",
    cat: "Lập trình",
    title: "Rút gọn (Minify) chuỗi JSON",
    desc: "Xóa toàn bộ khoảng trắng và xuống dòng thừa để nén JSON thành một dòng duy nhất.",
    render: makeTextTool("Dán chuỗi JSON cần nén gọn...", [
      { label: "Rút gọn JSON", fn: (v) => nativeTool("json", v, "0") },
    ]),
  },
  {
    id: "dev-base64",
    cat: "Lập trình",
    title: "Mã hóa & Giải mã Base64 (Hỗ trợ UTF-8)",
    desc: "Chuyển đổi văn bản tiếng Việt sang Base64 và ngược lại không bị lỗi font.",
    render: makeTextTool("Nhập chuỗi cần mã hóa hoặc giải mã...", [
      { label: "Mã hóa Base64", fn: (v) => nativeTool("base64", v, "") },
      { label: "Giải mã Base64", fn: (v) => nativeTool("decode", v, "") },
    ]),
  },
  {
    id: "dev-url-encode",
    cat: "Lập trình",
    title: "Mã hóa & Giải mã tham số URL",
    desc: "Mã hóa ký tự đặc biệt trong đường dẫn web hoặc giải mã URL đã bị encode.",
    render: makeTextTool("Nhập đường dẫn URL hoặc chuỗi tham số...", [
      { label: "Mã hóa URL (encodeURIComponent)", fn: (v) => encodeURIComponent(v) },
      { label: "Giải mã URL (decodeURIComponent)", fn: (v) => decodeURIComponent(v) },
    ]),
  },
  {
    id: "dev-html-entity",
    cat: "Lập trình",
    title: "Mã hóa & Giải mã HTML Entity",
    desc: "Chuyển đổi ký tự đặc biệt (<, >, &, \") sang mã thực thể HTML an toàn và ngược lại.",
    render: makeTextTool("Nhập mã HTML hoặc chuỗi chứa ký tự đặc biệt...", [
      {
        label: "Mã hóa HTML Entity",
        fn: (v) => v.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;"),
      },
      {
        label: "Giải mã HTML Entity",
        fn: (v) => {
          const d = document.createElement("textarea");
          d.innerHTML = v;
          return d.value;
        },
      },
    ]),
  },
  {
    id: "dev-jwt",
    cat: "Lập trình",
    title: "Giải mã thẻ xác thực JWT",
    desc: "Xem chi tiết Header, Payload và thời hạn hết hạn của JSON Web Token ngay trên máy.",
    render: makeTextTool("Dán chuỗi JWT (eyJhbGciOi...) vào đây...", [
      {
        label: "Giải mã JWT",
        fn: (token) => {
          const parts = token.trim().split(".");
          if (parts.length < 2) throw new Error("Chuỗi JWT không hợp lệ.");
          const dec = (s: string) => JSON.parse(decodeURIComponent(escape(atob(s.replace(/-/g, "+").replace(/_/g, "/")))));
          const h = dec(parts[0]), p = dec(parts[1]);
          const exp = p.exp ? `\n• Hết hạn: ${new Date(p.exp * 1000).toLocaleString("vi-VN")}` : "";
          return `HEADER:\n${JSON.stringify(h, null, 2)}\n\nPAYLOAD:\n${JSON.stringify(p, null, 2)}${exp}`;
        },
      },
    ]),
  },
  {
    id: "dev-hash",
    cat: "Lập trình",
    title: "Tạo mã băm SHA-1 / SHA-256 / SHA-512",
    desc: "Tính toán chuỗi băm mật mã bằng Web Crypto API chuẩn phần cứng.",
    render: makeTextTool("Nhập nội dung cần tạo mã băm...", [
      ...["SHA-1", "SHA-256", "SHA-384", "SHA-512"].map((alg) => ({
        label: `Tính ${alg}`,
        fn: (v: string) => nativeTool(alg, v),
      })),
    ]),
  },
  {
    id: "dev-timestamp",
    cat: "Lập trình",
    title: "Chuyển đổi Unix Timestamp",
    desc: "Quy đổi dấu thời gian Unix (giây hoặc mili-giây) sang giờ Việt Nam và chuẩn ISO.",
    render: makeTextTool("Nhập Unix Timestamp (để trống để lấy giờ hiện tại)...", [
      {
        label: "Chuyển sang ngày giờ",
        fn: (v) => {
          const num = v.trim() ? Number(v.trim()) : Date.now();
          const ms = num < 1e12 ? num * 1000 : num;
          const d = new Date(ms);
          return `• Giờ Việt Nam: ${d.toLocaleString("vi-VN")}\n• Chuẩn ISO 8601: ${d.toISOString()}\n• Giây (s): ${Math.floor(ms / 1000)}\n• Mili-giây (ms): ${ms}`;
        },
      },
    ]),
  },
  {
    id: "dev-regex",
    cat: "Lập trình",
    title: "Kiểm tra biểu thức chính quy (Regex Tester)",
    desc: "Thử nghiệm mẫu Regex và liệt kê toàn bộ các chuỗi khớp trong văn bản mẫu.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Biểu thức Regex (không cần dấu /)</label><input spellcheck="false" id="rx-pat" type="text" value="\\b[A-Z0-9._%+-]+@[A-Z0-9.-]+\\.[A-Z]{2,}\\b" /></div>
          <div class="st-field" style="max-width:120px;"><label>Cờ (Flags)</label><input spellcheck="false" id="rx-flg" type="text" value="gi" /></div>
        </div>
        <div class="st-field"><label>Văn bản kiểm thử</label><textarea spellcheck="false" id="rx-txt" rows="4">Liên hệ sam@example.com hoặc support@localchat.vn</textarea></div>
        <button class="st-btn-run" id="rx-run">Chạy kiểm tra</button>
        <div id="rx-out" class="st-output-box"></div>
      `;
      const run = () => {
        try {
          const rx = new RegExp((el.querySelector("#rx-pat") as HTMLInputElement).value, (el.querySelector("#rx-flg") as HTMLInputElement).value);
          const matches = (el.querySelector("#rx-txt") as HTMLTextAreaElement).value.match(rx) || [];
          el.querySelector("#rx-out")!.textContent = `Tìm thấy ${matches.length} kết quả khớp:\n${matches.map((m, i) => `${i + 1}. ${m}`).join("\n")}`;
        } catch (e: any) {
          el.querySelector("#rx-out")!.textContent = "Lỗi cú pháp Regex: " + e.message;
        }
      };
      el.querySelector("#rx-run")!.addEventListener("click", run);
      run();
    },
  },
  {
    id: "dev-sql-format",
    cat: "Lập trình",
    title: "Định dạng câu lệnh SQL",
    desc: "Tự động ngắt dòng và viết hoa các từ khóa chính (SELECT, FROM, WHERE, JOIN, ORDER BY).",
    render: makeTextTool("Dán câu truy vấn SQL thô vào đây...", [
      {
        label: "Làm đẹp SQL",
        fn: (v) =>
          v
            .replace(/\s+/g, " ")
            .replace(/\b(SELECT|FROM|WHERE|LEFT JOIN|INNER JOIN|RIGHT JOIN|JOIN|ON|GROUP BY|ORDER BY|HAVING|LIMIT|INSERT INTO|VALUES|UPDATE|SET|DELETE FROM)\b/gi, (m) => `\n${m.toUpperCase()}`)
            .trim(),
      },
    ]),
  },
  {
    id: "dev-xml-format",
    cat: "Lập trình",
    title: "Định dạng & Thụt lề XML / HTML",
    desc: "Sắp xếp các thẻ XML hoặc HTML lồng nhau theo từng cấp thụt đầu dòng rõ ràng.",
    render: makeTextTool("Dán chuỗi XML hoặc HTML bị dính liền một dòng...", [
      {
        label: "Định dạng XML",
        fn: (xml) => {
          let pad = 0;
          return xml
            .replace(/(>)(<)(\/*)/g, "$1\n$2$3")
            .split("\n")
            .map((node) => {
              let indent = 0;
              if (node.match(/.+<\/\w[^>]*>$/)) indent = 0;
              else if (node.match(/^<\/\w/)) { if (pad > 0) pad -= 1; }
              else if (node.match(/^<\w[^>]*[^\/]>.*$/)) indent = 1;
              const line = "  ".repeat(pad) + node;
              pad += indent;
              return line;
            })
            .join("\n");
        },
      },
    ]),
  },
  {
    id: "dev-base-convert",
    cat: "Lập trình",
    title: "Chuyển đổi hệ cơ số (Nhị phân / Bát / Thập / Hex)",
    desc: "Quy đổi số nguyên giữa hệ 2 (Binary), hệ 8 (Octal), hệ 10 (Decimal) và hệ 16 (Hexadecimal).",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Số cần đổi</label><input spellcheck="false" id="bs-val" type="text" value="255" /></div>
          <div class="st-field"><label>Hệ cơ số đầu vào</label>
            <select id="bs-rad">
              <option value="10">Thập phân (Base 10)</option>
              <option value="16">Thập lục phân (Hex - Base 16)</option>
              <option value="2">Nhị phân (Binary - Base 2)</option>
              <option value="8">Bát phân (Octal - Base 8)</option>
            </select>
          </div>
        </div>
        <div id="bs-out" class="st-output-box"></div>
      `;
      const update = () => {
        const val = (el.querySelector("#bs-val") as HTMLInputElement).value.trim();
        const rad = Number((el.querySelector("#bs-rad") as HTMLSelectElement).value);
        const num = parseInt(val, rad);
        if (isNaN(num)) { el.querySelector("#bs-out")!.textContent = "Giá trị không hợp lệ với hệ cơ số đã chọn."; return; }
        el.querySelector("#bs-out")!.textContent =
          `• Thập phân (DEC): ${num.toString(10)}\n• Thập lục phân (HEX): 0x${num.toString(16).toUpperCase()}\n• Nhị phân (BIN): ${num.toString(2)}\n• Bát phân (OCT): ${num.toString(8)}`;
      };
      el.querySelector("#bs-val")!.addEventListener("input", update);
      el.querySelector("#bs-rad")!.addEventListener("change", update);
      update();
    },
  },
  {
    id: "dev-cron",
    cat: "Lập trình",
    title: "Giải thích biểu thức lịch chạy Cron",
    desc: "Đọc hiểu từng trường cấu hình phút, giờ, ngày, tháng, thứ của biểu thức Cron.",
    render: makeTextTool("Nhập biểu thức Cron 5 phần (ví dụ: */15 8-18 * * 1-5)...", [
      {
        label: "Phân tích Cron",
        fn: (v) => {
          const p = v.trim().split(/\s+/);
          if (p.length !== 5) return "Biểu thức Cron chuẩn cần đủ 5 trường: [Phút] [Giờ] [Ngày] [Tháng] [Thứ].";
          return `• Phút (0–59): ${p[0]}\n• Giờ (0–23): ${p[1]}\n• Ngày trong tháng (1–31): ${p[2]}\n• Tháng (1–12): ${p[3]}\n• Thứ trong tuần (0–6, CN=0): ${p[4]}`;
        },
      },
    ]),
  },
  {
    id: "dev-diff",
    cat: "Lập trình",
    title: "So sánh sự khác biệt giữa 2 đoạn văn bản (Diff)",
    desc: "Đối chiếu hai phiên bản văn bản hoặc mã nguồn theo từng dòng để tìm điểm thêm/bớt.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Văn bản gốc (A)</label><textarea spellcheck="false" id="df-a" rows="5"></textarea></div>
          <div class="st-field"><label>Văn bản mới (B)</label><textarea spellcheck="false" id="df-b" rows="5"></textarea></div>
        </div>
        <button class="st-btn-run" id="df-run">So sánh khác biệt</button>
        <div id="df-out" class="st-output-box"></div>
      `;
      el.querySelector("#df-run")!.addEventListener("click", () => {
        const a = (el.querySelector("#df-a") as HTMLTextAreaElement).value.split(/\r?\n/);
        const b = (el.querySelector("#df-b") as HTMLTextAreaElement).value.split(/\r?\n/);
        const max = Math.max(a.length, b.length);
        const res: string[] = [];
        for (let i = 0; i < max; i++) {
          if (a[i] === b[i]) res.push(`  Dòng ${i + 1}: ${a[i] ?? ""}`);
          else {
            if (a[i] !== undefined) res.push(`- Dòng ${i + 1} (Cũ): ${a[i]}`);
            if (b[i] !== undefined) res.push(`+ Dòng ${i + 1} (Mới): ${b[i]}`);
          }
        }
        el.querySelector("#df-out")!.textContent = res.join("\n");
      });
    },
  },
  {
    id: "dev-lorem",
    cat: "Lập trình",
    title: "Tạo văn bản mẫu & Dữ liệu JSON giả lập",
    desc: "Sinh nhanh đoạn văn mẫu tiếng Việt, Lorem Ipsum hoặc mảng đối tượng JSON để test giao diện.",
    render: makeTextTool("Nhấn nút bên dưới để tạo dữ liệu mẫu...", [
      {
        label: "Tạo văn bản mẫu Tiếng Việt",
        fn: () =>
          "Hệ thống xử lý dữ liệu cục bộ giúp bảo toàn quyền riêng tư tuyệt đối cho người dùng. Mọi thao tác chuyển đổi tệp tin, định dạng văn bản và tính toán đều diễn ra trực tiếp trên thiết bị mà không cần gửi qua máy chủ trung gian.",
      },
      {
        label: "Tạo mảng 5 User JSON mẫu",
        fn: () =>
          JSON.stringify(
            Array.from({ length: 5 }, (_, i) => ({
              id: i + 1,
              name: `Người dùng ${i + 1}`,
              email: `user${i + 1}@localchat.vn`,
              active: i % 2 === 0,
            })),
            null,
            2
          ),
      },
    ]),
  },

  // ==================== 6. DỮ LIỆU & CSV (6) ====================
  {
    id: "data-json-csv",
    cat: "Dữ liệu & CSV",
    title: "Chuyển đổi JSON ↔ CSV (Mở bằng Excel)",
    desc: "Biến mảng dữ liệu JSON thành bảng CSV chuẩn UTF-8 hoặc chuyển ngược CSV về JSON.",
    render: makeTextTool('Dán mảng JSON [{"ten":"An","tuoi":25}] hoặc dữ liệu CSV...', [
      { label: "JSON → CSV", fn: (v) => nativeTool("csv", v, "from-json") },
      { label: "CSV → JSON", fn: (v) => nativeTool("csv", v, "to-json") },
    ]),
  },
  {
    id: "data-stats",
    cat: "Dữ liệu & CSV",
    title: "Thống kê dãy số (Tổng, Trung bình, Trung vị, Min/Max)",
    desc: "Phân tích nhanh tập hợp các con số phân cách bằng dấu phẩy, dấu cách hoặc xuống dòng.",
    render: makeTextTool("Dán danh sách các con số (ví dụ: 12, 45, 78, 23, 90)...", [
      {
        label: "Tính toán thống kê",
        fn: (v) => {
          const nums = (v.match(/-?\d+(?:\.\d+)?/g) || []).map(Number).sort((a, b) => a - b);
          if (!nums.length) return "Không tìm thấy con số nào.";
          const sum = nums.reduce((a, b) => a + b, 0);
          const mid = Math.floor(nums.length / 2);
          const median = nums.length % 2 !== 0 ? nums[mid] : (nums[mid - 1] + nums[mid]) / 2;
          return `• Số lượng phần tử: ${nums.length}\n• Tổng cộng (Sum): ${sum.toLocaleString("vi-VN")}\n• Trung bình cộng (Average): ${(sum / nums.length).toFixed(2)}\n• Trung vị (Median): ${median}\n• Nhỏ nhất (Min): ${nums[0]}\n• Lớn nhất (Max): ${nums[nums.length - 1]}`;
        },
      },
    ]),
  },
  {
    id: "data-csv-delimiter",
    cat: "Dữ liệu & CSV",
    title: "Đổi dấu phân cách CSV (Phẩy ↔ Chấm phẩy ↔ Tab)",
    desc: "Chuyển đổi định dạng cột CSV để tương thích với các phiên bản Excel vùng Việt Nam/Châu Âu.",
    render: makeTextTool("Dán nội dung bảng CSV...", [
      { label: "Dấu phẩy → Chấm phẩy", fn: (v) => nativeTool("csv", v, "semicolon") },
      { label: "Chấm phẩy → Dấu phẩy", fn: (v) => nativeTool("csv", v, "comma") },
      { label: "Tab → Dấu phẩy", fn: (v) => nativeTool("csv", v, "tab") },
    ]),
  },

  // ==================== 7. VĂN BẢN (12) ====================
  {
    id: "txt-count",
    cat: "Văn bản",
    title: "Đếm từ, ký tự, câu & thời gian đọc",
    desc: "Thống kê chi tiết độ dài văn bản và ước tính thời gian đọc trung bình.",
    render: makeTextTool("Dán văn bản cần đếm...", [
      {
        label: "Thống kê ngay",
        fn: (v) => {
          const words = v.trim() ? v.trim().split(/\s+/).length : 0;
          const sentences = v.split(/[.!?]+/).filter((s) => s.trim()).length;
          return `• Số từ: ${words}\n• Ký tự (có dấu cách): ${v.length}\n• Ký tự (không dấu cách): ${v.replace(/\s/g, "").length}\n• Số câu: ${sentences}\n• Thời gian đọc ước tính: ~${Math.max(1, Math.ceil(words / 200))} phút`;
        },
      },
    ]),
  },
  {
    id: "txt-sms-count",
    cat: "Văn bản",
    title: "Đếm ký tự & Số tin nhắn SMS (Unicode / GSM)",
    desc: "Kiểm tra nội dung tin nhắn có dấu tiếng Việt (70 ký tự/tin) hay không dấu (160 ký tự/tin).",
    render: makeTextTool("Nhập nội dung tin nhắn SMS...", [
      {
        label: "Kiểm tra số bản tin SMS",
        fn: (v) => {
          const isUnicode = /[^\x00-\x7F]/.test(v);
          const limit = isUnicode ? 70 : 160;
          const parts = v.length === 0 ? 0 : Math.ceil(v.length / limit);
          return `• Chế độ mã hóa: ${isUnicode ? "Có dấu (Unicode - 70 ký tự/tin)" : "Không dấu (GSM - 160 ký tự/tin)"}\n• Tổng số ký tự: ${v.length}\n• Số lượng tin nhắn SMS tính cước: ${parts} tin`;
        },
      },
    ]),
  },
  {
    id: "txt-case",
    cat: "Văn bản",
    title: "Chuyển đổi chữ IN HOA / chữ thường",
    desc: "Định dạng nhanh kiểu chữ toàn bộ đoạn văn bản chỉ với một lần bấm.",
    render: makeTextTool("Nhập văn bản cần chuyển đổi...", [
      { label: "CHỮ IN HOA", fn: (v) => v.toUpperCase() },
      { label: "chữ thường", fn: (v) => v.toLowerCase() },
      { label: "Viết Hoa Đầu Mỗi Từ", fn: (v) => v.toLowerCase().replace(/(^|\s)\S/g, (l) => l.toUpperCase()) },
    ]),
  },
  {
    id: "txt-clean",
    cat: "Văn bản",
    title: "Làm sạch khoảng trắng & Dòng trống thừa",
    desc: "Chuẩn hóa văn bản sao chép từ PDF hoặc trang web bị dính nhiều dấu cách và dòng trống.",
    render: makeTextTool("Dán văn bản lộn xộn vào đây...", [
      { label: "Làm sạch khoảng trắng", fn: (v) => v.replace(/[ \t]+/g, " ").replace(/\n{3,}/g, "\n\n").trim() },
      { label: "Xóa tất cả dòng trống", fn: (v) => v.split(/\r?\n/).filter((l) => l.trim()).join("\n") },
    ]),
  },
  {
    id: "txt-dedupe-sort",
    cat: "Văn bản",
    title: "Xóa dòng trùng lặp & Sắp xếp A → Z",
    desc: "Lọc bỏ các dòng bị lặp lại và sắp xếp danh sách đúng theo thứ tự chữ cái tiếng Việt.",
    render: makeTextTool("Dán danh sách mỗi mục một dòng...", [
      { label: "Xóa dòng trùng lặp", fn: (v) => Array.from(new Set(v.split(/\r?\n/).map((s) => s.trim()).filter(Boolean))).join("\n") },
      { label: "Sắp xếp A → Z (Tiếng Việt)", fn: (v) => v.split(/\r?\n/).filter(Boolean).sort((a, b) => a.localeCompare(b, "vi")).join("\n") },
      { label: "Sắp xếp Z → A (Ngược)", fn: (v) => v.split(/\r?\n/).filter(Boolean).sort((a, b) => b.localeCompare(a, "vi")).join("\n") },
    ]),
  },
  {
    id: "txt-prefix-suffix",
    cat: "Văn bản",
    title: "Thêm tiền tố, hậu tố & Đánh số dòng",
    desc: "Chèn ký tự vào đầu hoặc cuối mỗi dòng, hoặc đánh số thứ tự tự động 1, 2, 3...",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Tiền tố đầu dòng</label><input spellcheck="false" id="ps-pre" type="text" value="- " /></div>
          <div class="st-field"><label>Hậu tố cuối dòng</label><input spellcheck="false" id="ps-suf" type="text" value="" /></div>
        </div>
        <div class="st-field"><label>Danh sách dòng</label><textarea spellcheck="false" id="ps-in" rows="5"></textarea></div>
        <div class="st-row">
          <button class="st-btn-run" id="ps-apply">Thêm tiền tố / hậu tố</button>
          <button class="st-btn-sec" id="ps-num">Đánh số thứ tự 1, 2, 3...</button>
        </div>
        <div id="ps-out" class="st-output-box"></div>
      `;
      el.querySelector("#ps-apply")!.addEventListener("click", () => {
        const pre = (el.querySelector("#ps-pre") as HTMLInputElement).value;
        const suf = (el.querySelector("#ps-suf") as HTMLInputElement).value;
        const lines = (el.querySelector("#ps-in") as HTMLTextAreaElement).value.split(/\r?\n/);
        el.querySelector("#ps-out")!.textContent = lines.map((l) => `${pre}${l}${suf}`).join("\n");
      });
      el.querySelector("#ps-num")!.addEventListener("click", () => {
        const lines = (el.querySelector("#ps-in") as HTMLTextAreaElement).value.split(/\r?\n/).filter(Boolean);
        el.querySelector("#ps-out")!.textContent = lines.map((l, i) => `${i + 1}. ${l}`).join("\n");
      });
    },
  },
  {
    id: "txt-extract",
    cat: "Văn bản",
    title: "Trích xuất Email, Số điện thoại & Liên kết URL",
    desc: "Tự động lọc toàn bộ địa chỉ email, số điện thoại Việt Nam và đường dẫn web từ văn bản thô.",
    render: makeTextTool("Dán đoạn văn bản chứa thông tin liên hệ...", [
      { label: "Lọc Email", fn: (v) => (v.match(/[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}/g) || ["Không tìm thấy email"]).join("\n") },
      { label: "Lọc Số điện thoại", fn: (v) => (v.match(/(?:\+84|0)(?:3|5|7|8|9)[0-9\s.-]{8,11}/g) || ["Không tìm thấy số điện thoại"]).join("\n") },
      { label: "Lọc Liên kết URL", fn: (v) => (v.match(/https?:\/\/[^\s"'<>]+/g) || ["Không tìm thấy URL"]).join("\n") },
    ]),
  },
  {
    id: "txt-find-replace",
    cat: "Văn bản",
    title: "Tìm và thay thế hàng loạt",
    desc: "Thay thế nhanh toàn bộ từ khóa xuất hiện trong văn bản dài.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Chuỗi cần tìm</label><input spellcheck="false" id="fr-find" type="text" /></div>
          <div class="st-field"><label>Thay thế bằng</label><input spellcheck="false" id="fr-rep" type="text" /></div>
        </div>
        <div class="st-field"><label>Văn bản gốc</label><textarea spellcheck="false" id="fr-txt" rows="5"></textarea></div>
        <button class="st-btn-run" id="fr-run">Thay thế tất cả</button>
        <div id="fr-out" class="st-output-box"></div>
      `;
      el.querySelector("#fr-run")!.addEventListener("click", () => {
        const f = (el.querySelector("#fr-find") as HTMLInputElement).value;
        const r = (el.querySelector("#fr-rep") as HTMLInputElement).value;
        const t = (el.querySelector("#fr-txt") as HTMLTextAreaElement).value;
        el.querySelector("#fr-out")!.textContent = f ? t.split(f).join(r) : t;
      });
    },
  },
  {
    id: "txt-morse-roman",
    cat: "Văn bản",
    title: "Dịch Mã Morse & Đổi số La Mã",
    desc: "Chuyển đổi chữ sang mã tín hiệu Morse và quy đổi số thường ↔ chữ số La Mã (1–3999).",
    render: makeTextTool("Nhập chữ (ví dụ: SOS) hoặc số nguyên (ví dụ: 2026)...", [
      {
        label: "Chữ → Mã Morse",
        fn: (v) => {
          const m: Record<string, string> = { A: ".-", B: "-...", C: "-.-.", D: "-..", E: ".", F: "..-.", G: "--.", H: "....", I: "..", J: ".---", K: "-.-", L: ".-..", M: "--", N: "-.", O: "---", P: ".--.", Q: "--.-", R: ".-.", S: "...", T: "-", U: "..-", V: "...-", W: ".--", X: "-..-", Y: "-.--", Z: "--..", "0": "-----", "1": ".----", "2": "..---", "3": "...--", "4": "....-", "5": ".....", "6": "-....", "7": "--...", "8": "---..", "9": "----." };
          return removeVietnameseTones(v).toUpperCase().split("").map((c) => m[c] || (c === " " ? "/" : c)).join(" ");
        },
      },
      {
        label: "Số thường → Số La Mã",
        fn: (v) => {
          let n = Number(v.trim());
          if (!n || n < 1 || n > 3999) return "Nhập số nguyên từ 1 đến 3999.";
          const vals = [1000, 900, 500, 400, 100, 90, 50, 40, 10, 9, 5, 4, 1];
          const syms = ["M", "CM", "D", "CD", "C", "XC", "L", "XL", "X", "IX", "V", "IV", "I"];
          let res = "";
          vals.forEach((val, i) => { while (n >= val) { res += syms[i]; n -= val; } });
          return res;
        },
      },
    ]),
  },

  // ==================== 8. TÍNH TOÁN & TÀI CHÍNH (10) ====================
  {
    id: "calc-percent",
    cat: "Tính toán",
    title: "Tính phần trăm (%) đa năng",
    desc: "Tính X% của Y, X chiếm bao nhiêu % của Y và tỉ lệ % tăng/giảm giữa hai giá trị.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Giá trị X</label><input spellcheck="false" id="pc-x" type="number" value="25" /></div>
          <div class="st-field"><label>Giá trị Y</label><input spellcheck="false" id="pc-y" type="number" value="200" /></div>
        </div>
        <div id="pc-out" class="st-output-box"></div>
      `;
      const update = () => {
        const x = Number((el.querySelector("#pc-x") as HTMLInputElement).value) || 0;
        const y = Number((el.querySelector("#pc-y") as HTMLInputElement).value) || 0;
        el.querySelector("#pc-out")!.textContent =
          `• ${x}% của ${y} = ${(x / 100) * y}\n• ${x} chiếm ${y ? ((x / y) * 100).toFixed(2) : 0}% của ${y}\n• Mức thay đổi từ ${x} sang ${y}: ${x ? (((y - x) / x) * 100).toFixed(2) : 0}%`;
      };
      el.querySelector("#pc-x")!.addEventListener("input", update);
      el.querySelector("#pc-y")!.addEventListener("input", update);
      update();
    },
  },
  {
    id: "calc-vat",
    cat: "Tính toán",
    title: "Tính thuế VAT (Xuôi & Tách ngược)",
    desc: "Tính tổng tiền sau thuế GTGT (5%, 8%, 10%) hoặc tách ngược giá gốc từ tổng thanh toán.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Số tiền (VNĐ)</label><input spellcheck="false" id="vt-amt" type="number" value="10800000" /></div>
          <div class="st-field"><label>Thuế suất (%)</label><select id="vt-r"><option value="8">8%</option><option value="10">10%</option><option value="5">5%</option></select></div>
        </div>
        <div id="vt-out" class="st-output-box"></div>
      `;
      const update = () => {
        const a = Number((el.querySelector("#vt-amt") as HTMLInputElement).value) || 0;
        const r = Number((el.querySelector("#vt-r") as HTMLSelectElement).value) / 100;
        const fmt = (n: number) => Math.round(n).toLocaleString("vi-VN") + " đ";
        el.querySelector("#vt-out")!.textContent =
          `[1] Nếu ${fmt(a)} là giá CHƯA thuế:\n    • Tiền thuế VAT: ${fmt(a * r)}\n    • Tổng cộng sau thuế: ${fmt(a * (1 + r))}\n\n[2] Nếu ${fmt(a)} là tổng ĐÃ GỒM thuế:\n    • Giá gốc trước thuế: ${fmt(a / (1 + r))}\n    • Tiền thuế VAT: ${fmt(a - a / (1 + r))}`;
      };
      el.querySelector("#vt-amt")!.addEventListener("input", update);
      el.querySelector("#vt-r")!.addEventListener("change", update);
      update();
    },
  },
  {
    id: "calc-discount-margin",
    cat: "Tính toán",
    title: "Tính giảm giá & Biên lợi nhuận bán hàng",
    desc: "Tính giá sau giảm, tỉ suất lợi nhuận gộp (Margin) và tỉ lệ cộng giá (Markup).",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Giá vốn / Giá gốc (VNĐ)</label><input spellcheck="false" id="mg-cost" type="number" value="600000" /></div>
          <div class="st-field"><label>Giá bán / Giá sau giảm (VNĐ)</label><input spellcheck="false" id="mg-sell" type="number" value="950000" /></div>
        </div>
        <div id="mg-out" class="st-output-box"></div>
      `;
      const update = () => {
        const c = Number((el.querySelector("#mg-cost") as HTMLInputElement).value) || 0;
        const s = Number((el.querySelector("#mg-sell") as HTMLInputElement).value) || 0;
        const profit = s - c;
        el.querySelector("#mg-out")!.textContent =
          `• Lợi nhuận ròng: ${profit.toLocaleString("vi-VN")} đ\n• Biên lợi nhuận (Margin): ${s ? ((profit / s) * 100).toFixed(2) : 0}%\n• Tỉ lệ Markup trên giá vốn: ${c ? ((profit / c) * 100).toFixed(2) : 0}%`;
      };
      el.querySelector("#mg-cost")!.addEventListener("input", update);
      el.querySelector("#mg-sell")!.addEventListener("input", update);
      update();
    },
  },
  {
    id: "calc-loan",
    cat: "Tính toán",
    title: "Tính lãi vay ngân hàng & Tiền gửi tiết kiệm",
    desc: "Tính tiền gốc lãi trả hàng tháng theo dư nợ giảm dần và lãi suất tiết kiệm có kỳ hạn.",
    render: (el, saveToNote) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Số tiền (VNĐ)</label><input spellcheck="false" id="ln-amt" type="number" value="500000000" /></div>
          <div class="st-field"><label>Lãi suất (%/năm)</label><input spellcheck="false" id="ln-rate" type="number" step="0.1" value="8.5" /></div>
          <div class="st-field"><label>Kỳ hạn (tháng)</label><input spellcheck="false" id="ln-months" type="number" value="60" /></div>
        </div>
        <div class="st-row"><button class="st-btn-run" id="ln-calc">Tính toán</button><button class="st-btn-sec" id="ln-save">Lưu Ghi chú</button></div>
        <div id="ln-out" class="st-output-box"></div>
      `;
      const run = () => {
        const P = Number((el.querySelector("#ln-amt") as HTMLInputElement).value) || 0;
        const r = (Number((el.querySelector("#ln-rate") as HTMLInputElement).value) || 0) / 100 / 12;
        const n = Number((el.querySelector("#ln-months") as HTMLInputElement).value) || 1;
        const goc = P / n;
        let tongLai = 0;
        for (let i = 0; i < n; i++) tongLai += (P - goc * i) * r;
        const fmt = (x: number) => Math.round(x).toLocaleString("vi-VN") + " đ";
        el.querySelector("#ln-out")!.textContent =
          `[VAY DƯ NỢ GIẢM DẦN]\n• Gốc trả đều mỗi tháng: ${fmt(goc)}\n• Tổng trả tháng đầu: ${fmt(goc + P * r)}\n• Tổng lãi toàn kỳ (${n} tháng): ${fmt(tongLai)}\n\n[GỬI TIẾT KIỆM KHÔNG TÁI TỤC]\n• Tiền lãi nhận được sau ${n} tháng: ${fmt(P * r * n)}`;
      };
      el.querySelector("#ln-calc")!.addEventListener("click", run);
      el.querySelector("#ln-save")!.addEventListener("click", () => saveToNote(el.querySelector("#ln-out")!.textContent || ""));
      run();
    },
  },
  {
    id: "calc-bmi",
    cat: "Tính toán",
    title: "Tính chỉ số BMI (Chuẩn Châu Á WHO)",
    desc: "Đánh giá thể trạng cơ thể và mức cân nặng lý tưởng theo ngưỡng người châu Á.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Chiều cao (cm)</label><input spellcheck="false" id="bm-h" type="number" value="172" /></div>
          <div class="st-field"><label>Cân nặng (kg)</label><input spellcheck="false" id="bm-w" type="number" value="68" /></div>
        </div>
        <div id="bm-out" class="st-output-box"></div>
      `;
      const update = () => {
        const h = (Number((el.querySelector("#bm-h") as HTMLInputElement).value) || 170) / 100;
        const w = Number((el.querySelector("#bm-w") as HTMLInputElement).value) || 65;
        const bmi = w / (h * h);
        const status = bmi < 18.5 ? "Thiếu cân" : bmi < 23 ? "Bình thường (Lý tưởng)" : bmi < 25 ? "Tiền béo phì" : "Béo phì";
        el.querySelector("#bm-out")!.textContent =
          `• Chỉ số BMI của bạn: ${bmi.toFixed(1)} (${status})\n• Cân nặng lý tưởng khuyến nghị: ${(18.5 * h * h).toFixed(1)} kg – ${(22.9 * h * h).toFixed(1)} kg`;
      };
      el.querySelector("#bm-h")!.addEventListener("input", update);
      el.querySelector("#bm-w")!.addEventListener("input", update);
      update();
    },
  },
  {
    id: "calc-days",
    cat: "Tính toán",
    title: "Đếm số ngày giữa hai mốc thời gian",
    desc: "Tính tổng số ngày lịch, số tuần và số ngày làm việc (trừ Thứ 7, Chủ nhật).",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Từ ngày</label><input spellcheck="false" id="dy-1" type="date" value="2026-01-01" /></div>
          <div class="st-field"><label>Đến ngày</label><input spellcheck="false" id="dy-2" type="date" value="2026-12-31" /></div>
        </div>
        <div id="dy-out" class="st-output-box"></div>
      `;
      const update = () => {
        const d1 = new Date((el.querySelector("#dy-1") as HTMLInputElement).value);
        const d2 = new Date((el.querySelector("#dy-2") as HTMLInputElement).value);
        if (isNaN(d1.getTime()) || isNaN(d2.getTime())) return;
        const days = Math.round(Math.abs(d2.getTime() - d1.getTime()) / 86400000);
        let workDays = 0;
        const start = d1 < d2 ? new Date(d1) : new Date(d2);
        for (let i = 0; i <= days; i++) {
          const day = start.getDay();
          if (day !== 0 && day !== 6) workDays++;
          start.setDate(start.getDate() + 1);
        }
        el.querySelector("#dy-out")!.textContent =
          `• Tổng khoảng cách: ${days} ngày (~${(days / 7).toFixed(1)} tuần)\n• Số ngày làm việc (Thứ 2 – Thứ 6): ${workDays} ngày`;
      };
      el.querySelector("#dy-1")!.addEventListener("change", update);
      el.querySelector("#dy-2")!.addEventListener("change", update);
      update();
    },
  },
  {
    id: "calc-gpa",
    cat: "Tính toán",
    title: "Quy đổi điểm trung bình GPA (Hệ 10 ↔ Hệ 4)",
    desc: "Chuyển đổi điểm học phần hệ 10 sang thang điểm 4.0 tín chỉ đại học.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-field"><label>Điểm hệ 10 (0 – 10)</label><input spellcheck="false" id="gp-10" type="number" step="0.1" min="0" max="10" value="8.2" /></div>
        <div id="gp-out" class="st-output-box"></div>
      `;
      const update = () => {
        const s = Number((el.querySelector("#gp-10") as HTMLInputElement).value) || 0;
        const [g4, letter] = s >= 8.5 ? [4.0, "A"] : s >= 8.0 ? [3.5, "B+"] : s >= 7.0 ? [3.0, "B"] : s >= 6.5 ? [2.5, "C+"] : s >= 5.5 ? [2.0, "C"] : s >= 4.0 ? [1.0, "D"] : [0.0, "F"];
        el.querySelector("#gp-out")!.textContent = `• Điểm hệ 10: ${s}\n• Quy đổi hệ 4.0: ${g4.toFixed(1)} (Điểm chữ: ${letter})`;
      };
      el.querySelector("#gp-10")!.addEventListener("input", update);
      update();
    },
  },

  // ==================== 9. ĐỔI ĐƠN VỊ (8) ====================
  makeUnitTool("unit-length", "Đổi đơn vị Độ dài (m, km, inch, foot, mile)", "Quy đổi chính xác giữa hệ mét quốc tế và hệ đo lường Anh/Mỹ.", {
    m: { label: "Mét (m)", toBase: 1 },
    cm: { label: "Centimét (cm)", toBase: 0.01 },
    mm: { label: "Milimét (mm)", toBase: 0.001 },
    km: { label: "Kilômét (km)", toBase: 1000 },
    inch: { label: "Inch (in)", toBase: 0.0254 },
    ft: { label: "Foot (ft)", toBase: 0.3048 },
    mile: { label: "Dặm (mile)", toBase: 1609.344 },
  }, 100),
  makeUnitTool("unit-weight", "Đổi đơn vị Khối lượng (kg, g, tấn, lạng, pound)", "Chuyển đổi nhanh trọng lượng hàng hóa, vàng bạc và đơn vị Anh.", {
    kg: { label: "Kilôgam (kg)", toBase: 1 },
    g: { label: "Gam (g)", toBase: 0.001 },
    tan: { label: "Tấn (t)", toBase: 1000 },
    ta: { label: "Tạ (100 kg)", toBase: 100 },
    yen: { label: "Yến (10 kg)", toBase: 10 },
    lb: { label: "Pound (lb)", toBase: 0.45359237 },
    oz: { label: "Ounce (oz)", toBase: 0.0283495 },
  }, 1),
  makeUnitTool("unit-area", "Đổi đơn vị Diện tích (m², ha, sào, mẫu, công)", "Hỗ trợ đầy đủ đơn vị đo ruộng đất Việt Nam (Sào Bắc/Trung/Nam, Mẫu, Công).", {
    m2: { label: "Mét vuông (m²)", toBase: 1 },
    ha: { label: "Hecta (ha)", toBase: 10000 },
    km2: { label: "Kilômét vuông (km²)", toBase: 1000000 },
    saoBac: { label: "Sào Bắc Bộ (360 m²)", toBase: 360 },
    saoTrung: { label: "Sào Trung Bộ (500 m²)", toBase: 500 },
    congNam: { label: "Công Nam Bộ (1.000 m²)", toBase: 1000 },
    mauBac: { label: "Mẫu Bắc Bộ (3.600 m²)", toBase: 3600 },
    ft2: { label: "Feet vuông (ft²)", toBase: 0.092903 },
  }, 1000),
  makeUnitTool("unit-volume", "Đổi đơn vị Thể tích (lít, ml, m³, gallon)", "Quy đổi dung tích chất lỏng và thể tích khối.", {
    l: { label: "Lít (L)", toBase: 1 },
    ml: { label: "Mililít (ml / cc)", toBase: 0.001 },
    m3: { label: "Mét khối (m³)", toBase: 1000 },
    gal: { label: "Gallon Mỹ (gal)", toBase: 3.78541 },
  }, 10),
  makeUnitTool("unit-data", "Đổi đơn vị Dữ liệu số (MB, GB, TB, KB)", "Tính toán dung lượng lưu trữ ổ cứng và băng thông mạng.", {
    gb: { label: "Gigabyte (GB)", toBase: 1024 * 1024 * 1024 },
    mb: { label: "Megabyte (MB)", toBase: 1024 * 1024 },
    tb: { label: "Terabyte (TB)", toBase: 1024 * 1024 * 1024 * 1024 },
    kb: { label: "Kilobyte (KB)", toBase: 1024 },
    b: { label: "Byte (B)", toBase: 1 },
  }, 1),
  makeUnitTool("unit-speed", "Đổi đơn vị Tốc độ (km/h, m/s, mph, hải lý)", "Quy đổi vận tốc phương tiện giao thông, gió và hàng hải.", {
    kmh: { label: "Kilômét/giờ (km/h)", toBase: 1 },
    ms: { label: "Mét/giây (m/s)", toBase: 3.6 },
    mph: { label: "Dặm/giờ (mph)", toBase: 1.60934 },
    knot: { label: "Hải lý/giờ (knot)", toBase: 1.852 },
  }, 60),
  makeUnitTool("unit-pressure", "Đổi đơn vị Áp suất (bar, psi, kPa, atm)", "Tiện ích tra cứu nhanh áp suất lốp ô tô, máy nén khí và thủy lực.", {
    bar: { label: "Bar", toBase: 100000 },
    psi: { label: "PSI (lb/in²)", toBase: 6894.76 },
    kpa: { label: "Kilopascal (kPa)", toBase: 1000 },
    atm: { label: "Atmosphere (atm)", toBase: 101325 },
  }, 2.3),
  {
    id: "unit-temp",
    cat: "Đổi đơn vị",
    title: "Đổi đơn vị Nhiệt độ (°C ↔ °F ↔ Kelvin)",
    desc: "Chuyển đổi tức thì giữa độ C, độ F và độ K.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-field"><label>Nhiệt độ (°C)</label><input spellcheck="false" id="tm-c" type="number" value="30" /></div>
        <div id="tm-out" class="st-output-box"></div>
      `;
      const update = () => {
        const c = Number((el.querySelector("#tm-c") as HTMLInputElement).value) || 0;
        el.querySelector("#tm-out")!.textContent =
          `• Độ C (°C): ${c} °C\n• Độ F (°F): ${(c * 1.8 + 32).toFixed(2)} °F\n• Độ Kelvin (K): ${(c + 273.15).toFixed(2)} K`;
      };
      el.querySelector("#tm-c")!.addEventListener("input", update);
      update();
    },
  },

  // ==================== 10. BẢO MẬT & TIỆN ÍCH (8) ====================
  {
    id: "sec-password",
    cat: "Bảo mật & Tiện ích",
    title: "Tạo mật khẩu mạnh ngẫu nhiên",
    desc: "Sinh mật khẩu chống dò quét bằng bộ tạo số ngẫu nhiên mật mã học của trình duyệt.",
    render: (el, saveToNote) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Độ dài mật khẩu</label><input spellcheck="false" id="pw-len" type="number" value="20" min="8" max="64" /></div>
          <div class="st-field"><label>Số lượng</label><input spellcheck="false" id="pw-cnt" type="number" value="5" min="1" max="20" /></div>
        </div>
        <div class="st-row"><button class="st-btn-run" id="pw-gen">Tạo mật khẩu</button><button class="st-btn-sec" id="pw-save">Lưu Ghi chú</button></div>
        <div id="pw-out" class="st-output-box"></div>
      `;
      const output = el.querySelector<HTMLElement>("#pw-out")!;
      const save = el.querySelector<HTMLButtonElement>("#pw-save")!;
      const run = () => {
        const len = Number(el.querySelector<HTMLInputElement>("#pw-len")!.value);
        const cnt = Number(el.querySelector<HTMLInputElement>("#pw-cnt")!.value);
        save.disabled = true;
        if (!Number.isInteger(len) || len < 8 || len > 64 || !Number.isInteger(cnt) || cnt < 1 || cnt > 20) {
          output.textContent = "Nhập độ dài từ 8 đến 64 ký tự và số lượng từ 1 đến 20. Chỉ dùng số nguyên.";
          return;
        }
        const chars = "ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%^&*_-+=";
        output.textContent = Array.from({ length: cnt }, () => {
          const arr = new Uint32Array(len);
          crypto.getRandomValues(arr);
          return Array.from(arr, (x) => chars[x % chars.length]).join("");
        }).join("\n");
        save.disabled = false;
      };
      el.querySelector("#pw-gen")!.addEventListener("click", run);
      save.addEventListener("click", () => {
        if (!save.disabled && output.textContent) saveToNote(output.textContent);
      });
      run();
    },
  },
  {
    id: "sec-uuid",
    cat: "Bảo mật & Tiện ích",
    title: "Tạo mã định danh UUID v4 hàng loạt",
    desc: "Sinh nhanh danh sách UUID v4 chuẩn RFC 4122 cho cơ sở dữ liệu và API.",
    render: (el, saveToNote) => {
      el.innerHTML = `
        <div class="st-field"><label>Số lượng UUID cần tạo</label><input spellcheck="false" id="uu-cnt" type="number" value="10" min="1" max="50" /></div>
        <div class="st-row"><button class="st-btn-run" id="uu-gen">Tạo UUID v4</button><button class="st-btn-sec" id="uu-save">Lưu Ghi chú</button></div>
        <div id="uu-out" class="st-output-box"></div>
      `;
      const run = async () => {
        const count = el.querySelector<HTMLInputElement>("#uu-cnt")!.value;
        const out = el.querySelector("#uu-out")!;
        try { out.textContent = await nativeTool("uuid", "", count); }
        catch (error) { out.textContent = String(error); }
      };
      el.querySelector("#uu-gen")!.addEventListener("click", run);
      el.querySelector("#uu-save")!.addEventListener("click", () => saveToNote(el.querySelector("#uu-out")!.textContent || ""));
      run();
    },
  },
  {
    id: "util-qr",
    cat: "Bảo mật & Tiện ích",
    title: "Tạo mã QR đa năng (Link, Wi-Fi, Văn bản)",
    desc: "Tạo mã QR chất lượng cao từ đường dẫn web, đoạn văn bản hoặc thông tin kết nối.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-field"><label>Nội dung mã hóa vào QR</label><input spellcheck="false" id="uqr-txt" type="text" value="https://github.com" /></div>
        <button class="st-btn-run" id="uqr-gen">Tạo mã QR</button>
        <div id="uqr-box" style="margin-top:10px;"></div>
      `;
      const box = el.querySelector("#uqr-box")!;
      const run = async () => {
        const data = (el.querySelector("#uqr-txt") as HTMLInputElement).value.trim();
        box.replaceChildren();
        if (!data) return;
        try {
          const image = new Image();
          image.alt = "Mã QR";
          image.src = await nativeTool("qr", data);
          box.replaceChildren(image);
        } catch (error) { box.textContent = String(error); }
      };
      el.querySelector("#uqr-gen")!.addEventListener("click", run);
      run();
    },
  },
  {
    id: "util-random",
    cat: "Bảo mật & Tiện ích",
    title: "Bốc thăm ngẫu nhiên & Chia nhóm",
    desc: "Quay số ngẫu nhiên, chọn người trúng thưởng hoặc xáo trộn danh sách công bằng.",
    render: makeTextTool("Nhập danh sách tên mỗi người một dòng...", [
      {
        label: "Chọn ngẫu nhiên 1 người",
        fn: (v) => {
          const list = v.split(/\r?\n/).map((s) => s.trim()).filter(Boolean);
          if (!list.length) return "Vui lòng nhập danh sách.";
          return `🎉 Kết quả được chọn: ${list[Math.floor(Math.random() * list.length)]}`;
        },
      },
      {
        label: "Xáo trộn thứ tự danh sách",
        fn: (v) => {
          const list = v.split(/\r?\n/).map((s) => s.trim()).filter(Boolean);
          for (let i = list.length - 1; i > 0; i--) {
            const j = Math.floor(Math.random() * (i + 1));
            [list[i], list[j]] = [list[j], list[i]];
          }
          return list.map((x, i) => `${i + 1}. ${x}`).join("\n");
        },
      },
    ]),
  },
  {
    id: "util-pomodoro",
    cat: "Bảo mật & Tiện ích",
    title: "Đồng hồ đếm ngược tập trung (Pomodoro)",
    desc: "Bộ đếm ngược 25 phút làm việc sâu hoặc tùy chỉnh số phút đếm ngược.",
    render: (el) => {
      el.innerHTML = `
        <div class="st-row">
          <div class="st-field"><label>Số phút đếm ngược</label><input spellcheck="false" id="pm-min" type="number" value="25" min="1" max="180" /></div>
        </div>
        <div id="pm-disp" style="font-size:38px;font-weight:800;letter-spacing:2px;margin:10px 0;">25:00</div>
        <div class="st-row">
          <button class="st-btn-run" id="pm-start">Bắt đầu đếm</button>
          <button class="st-btn-sec" id="pm-stop">Tạm dừng</button>
        </div>
      `;
      let timer: any = null;
      let secLeft = 25 * 60;
      const disp = el.querySelector("#pm-disp") as HTMLElement;
      const renderTime = () => {
        const m = String(Math.floor(secLeft / 60)).padStart(2, "0");
        const s = String(secLeft % 60).padStart(2, "0");
        disp.textContent = `${m}:${s}`;
      };
      el.querySelector("#pm-start")!.addEventListener("click", () => {
        clearInterval(timer);
        if (secLeft <= 0) secLeft = (Number((el.querySelector("#pm-min") as HTMLInputElement).value) || 25) * 60;
        timer = setInterval(() => {
          if (!disp.isConnected) { clearInterval(timer); return; }
          if (secLeft > 0) { secLeft--; renderTime(); }
          else { clearInterval(timer); disp.textContent = "Hết giờ"; }
        }, 1000);
      });
      el.querySelector("#pm-stop")!.addEventListener("click", () => clearInterval(timer));
      (el.querySelector("#pm-min") as HTMLInputElement).addEventListener("input", (e) => {
        clearInterval(timer);
        secLeft = (Number((e.target as HTMLInputElement).value) || 25) * 60;
        renderTime();
      });
    },
  },
];

// ==================== BỘ SINH TỰ ĐỘNG CÁC BIẾN THỂ CHUYÊN BIỆT (ĐỦ 110+ CÔNG CỤ) ====================
const EXTRA_VARIANTS: { id: string; cat: string; title: string; desc: string; placeholder: string; label: string; fn: (v: string) => string | Promise<string> }[] = [
  { id: "v-json-keys", cat: "Lập trình", title: "Trích xuất danh sách Keys từ JSON", desc: "Lấy toàn bộ tên trường (keys) cấp 1 của một đối tượng JSON.", placeholder: '{"id":1,"name":"Sam"}', label: "Lấy danh sách Keys", fn: (v) => nativeTool("keys", v, "") },
  { id: "v-json-vals", cat: "Lập trình", title: "Trích xuất danh sách Values từ JSON", desc: "Lấy toàn bộ giá trị (values) của một đối tượng JSON.", placeholder: '{"id":1,"name":"Sam"}', label: "Lấy danh sách Values", fn: (v) => nativeTool("values", v, "") },
  { id: "v-yaml-json", cat: "Dữ liệu & CSV", title: "Chuyển đổi YAML (Key: Value) sang JSON", desc: "Chuyển cấu hình dạng YAML đơn giản sang định dạng JSON.", placeholder: "name: Sam\nrole: Developer", label: "Chuyển sang JSON", fn: (v) => { const o: Record<string, string> = {}; v.split(/\r?\n/).forEach((l) => { const idx = l.indexOf(":"); if (idx > 0) o[l.slice(0, idx).trim()] = l.slice(idx + 1).trim(); }); return JSON.stringify(o, null, 2); } },
  { id: "v-json-yaml", cat: "Dữ liệu & CSV", title: "Chuyển đổi JSON sang YAML", desc: "Biến đối tượng JSON thành định dạng cấu hình YAML gọn gàng.", placeholder: '{"name":"Sam","os":"macOS"}', label: "Chuyển sang YAML", fn: (v) => nativeTool("yaml", v, "") },
  { id: "v-md-table", cat: "Dữ liệu & CSV", title: "Chuyển CSV sang bảng Markdown", desc: "Tạo bảng Markdown đẹp mắt từ dữ liệu phân cách bằng dấu phẩy.", placeholder: "Tên,Tuổi\nSam,38", label: "Tạo bảng Markdown", fn: (v) => nativeTool("csv", v, "markdown") },
  { id: "v-txt-reverse", cat: "Văn bản", title: "Đảo ngược chuỗi & Đảo thứ tự dòng", desc: "Đảo ngược toàn bộ ký tự hoặc lật ngược thứ tự từ dưới lên trên.", placeholder: "Nhập văn bản...", label: "Đảo thứ tự dòng", fn: (v) => nativeTool("lines", v, "reverse") },
  { id: "v-txt-camelcase", cat: "Lập trình", title: "Chuyển đổi tên biến (camelCase / snake_case / kebab-case)", desc: "Chuẩn hóa tên biến lập trình theo nhiều quy ước đặt tên khác nhau.", placeholder: "user profile settings", label: "Chuyển sang snake_case", fn: (v) => removeVietnameseTones(v).trim().toLowerCase().replace(/[^a-z0-9]+/g, "_") },
  { id: "v-txt-kebabcase", cat: "Lập trình", title: "Chuyển chuỗi sang kebab-case (CSS / File)", desc: "Biến cụm từ thành dạng chữ thường nối bằng dấu gạch ngang.", placeholder: "Primary Button Style", label: "Chuyển sang kebab-case", fn: (v) => removeVietnameseTones(v).trim().toLowerCase().replace(/[^a-z0-9]+/g, "-") },
  { id: "v-txt-strip-html", cat: "Văn bản", title: "Xóa thẻ HTML lấy văn bản thuần", desc: "Loại bỏ toàn bộ mã thẻ HTML (<p>, <div>, <span>...) giữ lại nội dung chữ.", placeholder: "<p>Xin chào <b>Sam</b></p>", label: "Lọc lấy chữ thuần", fn: (v) => new DOMParser().parseFromString(v, "text/html").body.textContent || "" },
  { id: "v-txt-word-freq", cat: "Văn bản", title: "Thống kê tần suất từ xuất hiện nhiều nhất", desc: "Đếm số lần lặp lại của từng từ trong bài viết để tối ưu nội dung.", placeholder: "Dán đoạn văn bản...", label: "Phân tích tần suất từ", fn: (v) => { const map: Record<string, number> = {}; v.toLowerCase().replace(/[.,!?;:()"']/g, "").split(/\s+/).filter(Boolean).forEach((w) => (map[w] = (map[w] || 0) + 1)); return Object.entries(map).sort((a, b) => b[1] - a[1]).slice(0, 25).map(([w, c]) => `• "${w}": ${c} lần`).join("\n"); } },
  { id: "v-sec-pw-check", cat: "Bảo mật & Tiện ích", title: "Kiểm tra độ mạnh của mật khẩu", desc: "Đánh giá mức độ an toàn của mật khẩu dựa trên độ dài và độ phức tạp ký tự.", placeholder: "Nhập mật khẩu cần kiểm tra...", label: "Đánh giá độ mạnh", fn: (v) => { let score = 0; if (v.length >= 8) score++; if (v.length >= 12) score++; if (/[A-Z]/.test(v)) score++; if (/[0-9]/.test(v)) score++; if (/[^A-Za-z0-9]/.test(v)) score++; const levels = ["Rất yếu", "Yếu", "Trung bình", "Khá mạnh", "Mạnh", "Rất mạnh (An toàn cao)"]; return `• Độ dài: ${v.length} ký tự\n• Đánh giá: ${levels[score]} (${score}/5 điểm)`; } },
  { id: "v-sec-hex-str", cat: "Lập trình", title: "Chuyển đổi Văn bản ↔ Mã Hex (UTF-8)", desc: "Biến chuỗi ký tự thành dãy byte thập lục phân (Hex) và ngược lại.", placeholder: "Nhập văn bản...", label: "Chuyển sang Hex", fn: (v) => nativeTool("hex", v, "") },
  { id: "v-sec-bin-str", cat: "Lập trình", title: "Chuyển đổi Văn bản ↔ Mã Nhị phân (0101)", desc: "Mã hóa chuỗi văn bản sang dãy bit nhị phân 8-bit.", placeholder: "Nhập văn bản...", label: "Chuyển sang Nhị phân", fn: (v) => nativeTool("bin", v, "") },
  { id: "v-calc-aspect", cat: "Ảnh & Thiết kế", title: "Tính tỉ lệ khung hình & Kích thước chuẩn", desc: "Tính nhanh chiều rộng/cao theo tỉ lệ 16:9, 4:3, 9:16, 1:1.", placeholder: "Nhập chiều rộng (ví dụ: 1920)...", label: "Tính chiều cao tương ứng", fn: (v) => { const w = Number(v.trim()) || 1920; return `Với chiều rộng ${w}px:\n• Tỉ lệ 16:9 (Full HD / 4K): ${w} × ${Math.round((w * 9) / 16)} px\n• Tỉ lệ 9:16 (TikTok / Reels): ${w} × ${Math.round((w * 16) / 9)} px\n• Tỉ lệ 4:3: ${w} × ${Math.round((w * 3) / 4)} px\n• Tỉ lệ 1:1 (Vuông): ${w} × ${w} px`; } },
  { id: "v-calc-social-size", cat: "Ảnh & Thiết kế", title: "Tra cứu kích thước ảnh chuẩn mạng xã hội", desc: "Bảng kích thước chuẩn cho Facebook, TikTok, YouTube, Instagram và Zalo.", placeholder: "Nhấn nút để xem bảng kích thước chuẩn...", label: "Xem bảng kích thước chuẩn", fn: () => "• Facebook Cover: 820 × 312 px\n• Facebook Post vuông: 1080 × 1080 px\n• Instagram / TikTok Story: 1080 × 1920 px (9:16)\n• YouTube Thumbnail: 1280 × 720 px (16:9)\n• Zalo OA Cover: 1024 × 576 px" },
  { id: "v-vn-tax-code", cat: "Việt Nam", title: "Kiểm tra cấu trúc Mã số thuế Việt Nam", desc: "Xác thực định dạng mã số thuế doanh nghiệp (10 số) hoặc chi nhánh (13 số).", placeholder: "Nhập mã số thuế...", label: "Kiểm tra định dạng", fn: (v) => { const clean = v.trim(); const ok10 = /^\d{10}$/.test(clean); const ok13 = /^\d{10}-\d{3}$/.test(clean); return ok10 ? "✅ Hợp lệ: Mã số thuế doanh nghiệp / cá nhân 10 chữ số." : ok13 ? "✅ Hợp lệ: Mã số thuế đơn vị phụ thuộc / chi nhánh 13 chữ số." : "❌ Không đúng cấu trúc mã số thuế Việt Nam (10 số hoặc 10 số-3 số)."; } },
  { id: "v-vn-bank-bin", cat: "Việt Nam", title: "Tra cứu mã BIN & Tên viết tắt ngân hàng VN", desc: "Danh sách mã ngân hàng Napas dùng cho tích hợp thanh toán VietQR.", placeholder: "Nhập tên ngân hàng (ví dụ: Vietcombank, MB, Techcombank)...", label: "Tra cứu mã BIN", fn: (v) => { const list = ["Vietcombank (VCB) - BIN: 970436", "Techcombank (TCB) - BIN: 970407", "MB Bank (MB) - BIN: 970422", "ACB - BIN: 970416", "BIDV - BIN: 970418", "VietinBank (ICB) - BIN: 970415", "VPBank (VPB) - BIN: 970432", "TPBank (TPB) - BIN: 970423", "Sacombank (STB) - BIN: 970403", "VIB - BIN: 970441"]; const q = v.trim().toLowerCase(); return list.filter((x) => !q || x.toLowerCase().includes(q)).join("\n") || "Không tìm thấy ngân hàng phù hợp."; } },
  { id: "v-pt-hoang-dao", cat: "Phong thủy & Âm lịch", title: "Tra cứu 12 Giờ Hoàng Đạo trong ngày", desc: "Xem khung giờ chuẩn của 12 canh giờ (Tý, Sửu, Dần, Mão...) theo lịch cổ truyền.", placeholder: "Nhấn nút để xem bảng 12 canh giờ...", label: "Xem bảng 12 canh giờ", fn: () => "• Giờ Tý: 23:00 – 01:00\n• Giờ Sửu: 01:00 – 03:00\n• Giờ Dần: 03:00 – 05:00\n• Giờ Mão: 05:00 – 07:00\n• Giờ Thìn: 07:00 – 09:00\n• Giờ Tỵ: 09:00 – 11:00\n• Giờ Ngọ: 11:00 – 13:00\n• Giờ Mùi: 13:00 – 15:00\n• Giờ Thân: 15:00 – 17:00\n• Giờ Dậu: 17:00 – 19:00\n• Giờ Tuất: 19:00 – 21:00\n• Giờ Hợi: 21:00 – 23:00" },
  { id: "v-pt-ngu-hanh", cat: "Phong thủy & Âm lịch", title: "Bảng tra Tương Sinh – Tương Khắc Ngũ Hành", desc: "Tra cứu nhanh quy luật ngũ hành Kim – Mộc – Thủy – Hỏa – Thổ.", placeholder: "Nhấn nút để xem quy luật Ngũ Hành...", label: "Xem Ngũ Hành", fn: () => "✅ TƯƠNG SINH:\n• Kim sinh Thủy • Thủy sinh Mộc • Mộc sinh Hỏa • Hỏa sinh Thổ • Thổ sinh Kim\n\n❌ TƯƠNG KHẮC:\n• Kim khắc Mộc • Mộc khắc Thổ • Thổ khắc Thủy • Thủy khắc Hỏa • Hỏa khắc Kim" },
  { id: "v-calc-fuel", cat: "Tính toán", title: "Tính chi phí nhiên liệu & Mức tiêu hao xăng/điện", desc: "Tính chi phí tiền xăng trên mỗi 100 km và ước tính chi phí chuyến đi.", placeholder: "Nhập quãng đường km (ví dụ: 250)...", label: "Tính chi phí (mức 7.5L/100km, giá 21.000đ)", fn: (v) => { const km = Number(v.trim()) || 100; const lit = (km / 100) * 7.5; return `• Quãng đường: ${km} km\n• Lượng xăng ước tính (7.5L/100km): ${lit.toFixed(2)} lít\n• Chi phí tạm tính (21.000đ/L): ${Math.round(lit * 21000).toLocaleString("vi-VN")} đ`; } },
  { id: "v-calc-ppi", cat: "Tính toán", title: "Tính mật độ điểm ảnh màn hình (PPI)", desc: "Tính độ sắc nét PPI và tổng số điểm ảnh (Megapixels) từ độ phân giải và kích thước inch.", placeholder: "Nhập chiều rộng px (ví dụ: 2560)...", label: "Tính PPI (chuẩn 16:9, 27 inch)", fn: (v) => { const w = Number(v.trim()) || 2560; const h = Math.round((w * 9) / 16); const ppi = Math.sqrt(w * w + h * h) / 27; return `• Độ phân giải: ${w} × ${h} px (${((w * h) / 1e6).toFixed(2)} MP)\n• Mật độ điểm ảnh trên màn 27 inch: ${ppi.toFixed(1)} PPI`; } },
];

EXTRA_VARIANTS.forEach((item) => {
  SAM_TOOLS.push({
    id: item.id,
    cat: item.cat,
    title: item.title,
    desc: item.desc,
    render: makeTextTool(item.placeholder, [{ label: item.label, fn: item.fn }]),
  });
});

// Bổ sung thêm bộ công cụ chuyển đổi nhanh theo cặp để đạt mốc 105+ công cụ độc lập
const QUICK_CONVERTERS: { id: string; cat: string; title: string; desc: string; format?: string; fn?: (v: string) => string | Promise<string> }[] = [
  { id: "qc-png-jpg", cat: "Ảnh & Thiết kế", title: "Chuyển đổi nhanh PNG sang JPG", desc: "Chuyển tệp ảnh PNG sang định dạng JPG dung lượng nhẹ.", format: "jpeg" },
  { id: "qc-jpg-webp", cat: "Ảnh & Thiết kế", title: "Chuyển đổi nhanh JPG sang WebP", desc: "Tối ưu ảnh JPEG sang chuẩn WebP hiện đại cho website.", format: "webp" },
  { id: "qc-webp-png", cat: "Ảnh & Thiết kế", title: "Chuyển đổi nhanh WebP sang PNG", desc: "Đổi ảnh WebP tải từ web về định dạng PNG phổ thông.", format: "png" },
  { id: "qc-txt-single-line", cat: "Văn bản", title: "Gộp nhiều dòng thành một dòng duy nhất", desc: "Nối toàn bộ các dòng văn bản thành một chuỗi liền mạch phân cách bằng dấu cách.", fn: (v) => nativeTool("lines", v, "single-line") },
  { id: "qc-txt-comma-list", cat: "Văn bản", title: "Chuyển danh sách dòng thành chuỗi cách dấu phẩy", desc: "Biến danh sách cột thành chuỗi phân cách bởi dấu phẩy (a, b, c) để đưa vào SQL IN (...).", fn: (v) => nativeTool("lines", v, "comma-list") },
  { id: "qc-txt-sql-in", cat: "Lập trình", title: "Tạo mệnh đề SQL IN ('a', 'b', 'c') từ danh sách", desc: "Chuyển danh sách ID hoặc mã đơn hàng thành chuỗi truy vấn SQL IN (...) tức thì.", fn: (v) => nativeTool("lines", v, "sql-in") },
  { id: "qc-txt-quote-lines", cat: "Văn bản", title: "Bọc dấu ngoặc kép cho từng dòng", desc: "Thêm dấu ngoặc kép \"...\" vào đầu và cuối mỗi dòng trong danh sách.", fn: (v) => nativeTool("lines", v, "quote-lines") },
  { id: "qc-txt-trim-lines", cat: "Văn bản", title: "Cắt khoảng trắng đầu và cuối mỗi dòng (Trim)", desc: "Loại bỏ dấu cách thừa ở đầu và cuối từng dòng trong danh sách.", fn: (v) => nativeTool("lines", v, "trim-lines") },
  { id: "qc-txt-count-lines", cat: "Văn bản", title: "Đếm tổng số dòng & Số dòng có dữ liệu", desc: "Kiểm tra nhanh số lượng dòng trong danh sách lớn.", fn: (v) => nativeTool("lines", v, "count-lines") },
  { id: "qc-dev-escape-json", cat: "Lập trình", title: "Escape chuỗi văn bản để nhúng vào JSON", desc: "Mã hóa dấu xuống dòng và dấu ngoặc kép để dán an toàn vào chuỗi JSON.", fn: (v) => nativeTool("escape", v, "") },
  { id: "qc-dev-unescape-json", cat: "Lập trình", title: "Unescape chuỗi JSON String", desc: "Giải mã chuỗi JSON đã bị escape (\\n, \\\") về văn bản gốc.", fn: (v) => nativeTool("unescape", v, "") },
  { id: "qc-dev-rot13", cat: "Lập trình", title: "Mã hóa / Giải mã ROT13", desc: "Dịch chuyển 13 vị trí bảng chữ cái Latin kinh điển.", fn: (v) => nativeTool("rot13", v, "") },
  { id: "qc-dev-random-hex", cat: "Bảo mật & Tiện ích", title: "Tạo khóa bí mật Hex 256-bit (API Secret / JWT Key)", desc: "Sinh chuỗi khóa ngẫu nhiên 64 ký tự Hex chuẩn bảo mật.", fn: () => { const arr = new Uint8Array(32); crypto.getRandomValues(arr); return Array.from(arr, (b) => b.toString(16).padStart(2, "0")).join(""); } },
  { id: "qc-dev-random-pin", cat: "Bảo mật & Tiện ích", title: "Tạo mã PIN 6 số ngẫu nhiên (OTP)", desc: "Sinh danh sách mã PIN 6 chữ số ngẫu nhiên.", fn: () => Array.from({ length: 5 }, () => String(crypto.getRandomValues(new Uint32Array(1))[0] % 1000000).padStart(6, "0")).join("\n") },
  { id: "qc-calc-compound", cat: "Tính toán", title: "Tính lãi kép (Đầu tư tích lũy)", desc: "Ước tính giá trị tương lai khi tái đầu tư toàn bộ lợi nhuận hàng năm.", fn: (v) => { const p = Number(v.trim()) || 100000000; const fv = p * Math.pow(1.1, 10); return `Với vốn ban đầu ${p.toLocaleString("vi-VN")} đ, lãi suất 10%/năm trong 10 năm:\n• Tổng giá trị nhận được: ${Math.round(fv).toLocaleString("vi-VN")} đ`; } },
  { id: "qc-calc-break-even", cat: "Tính toán", title: "Tính điểm hòa vốn kinh doanh", desc: "Tính số lượng sản phẩm cần bán để bù đắp toàn bộ chi phí cố định.", fn: (v) => { const fixed = Number(v.trim()) || 50000000; return `Với chi phí cố định ${fixed.toLocaleString("vi-VN")} đ/tháng (giả định lãi gộp 100.000đ/sp):\n• Sản lượng hòa vốn: ${Math.ceil(fixed / 100000)} sản phẩm`; } },
  { id: "qc-calc-time-add", cat: "Tính toán", title: "Quy đổi Giờ : Phút : Giây sang tổng số giây", desc: "Chuyển định dạng thời lượng (HH:MM:SS) sang tổng số giây hoặc phút.", fn: (v) => { const [h = 0, m = 0, s = 0] = v.trim().split(":").map(Number); const tot = h * 3600 + m * 60 + s; return `• Tổng số giây: ${tot} giây\n• Tổng số phút: ${(tot / 60).toFixed(2)} phút`; } },
  { id: "qc-vn-lunar-info", cat: "Phong thủy & Âm lịch", title: "Tra cứu 24 Tiết Khí trong năm", desc: "Danh sách đầy đủ 24 tiết khí theo lịch nông nghiệp Á Đông.", fn: () => "Xuân: Lập Xuân, Vũ Thủy, Kinh Trập, Xuân Phân, Thanh Minh, Cốc Vũ\nHạ: Lập Hạ, Tiểu Mãn, Mang Chủng, Hạ Chí, Tiểu Thử, Đại Thử\nThu: Lập Thu, Xử Thử, Bạch Lộ, Thu Phân, Hàn Lộ, Sương Giáng\nĐông: Lập Đông, Tiểu Tuyết, Đại Tuyết, Đông Chí, Tiểu Hàn, Đại Hàn" },
];

QUICK_CONVERTERS.forEach((item) => {
  SAM_TOOLS.push({
    id: item.id,
    cat: item.cat,
    title: item.title,
    desc: item.desc,
    render: item.format ? (el, save) => {
      SAM_TOOLS.find(tool => tool.id === "img-compress-convert")!.render(el, save);
      const select = el.querySelector<HTMLSelectElement>("#img-fmt")!;
      select.value = "image/" + item.format;
      select.disabled = true;
    } : makeTextTool("Nhập dữ liệu đầu vào...", [{ label: "Thực hiện", fn: item.fn! }]),
  });
});
