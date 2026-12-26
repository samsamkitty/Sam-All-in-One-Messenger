import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import ts from "typescript";

// Use the project's TypeScript compiler so these tests also work on Node 20.
const source = readFileSync(new URL("../src/sam_tools.ts", import.meta.url), "utf8");
const { outputText } = ts.transpileModule(source, {
  compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext },
});
const { SAM_TOOLS } = await import("data:text/javascript;base64," + Buffer.from(outputText).toString("base64"));

// Exercise the actual button handlers without a browser or Tauri account.
function mount(t, id, values = {}) {
  const elements = new Map();
  const buttons = [];
  const notes = [];
  const root = {
    querySelector(selector) {
      if (!elements.has(selector)) {
        assert.ok(root.innerHTML.includes('id="' + selector.slice(1) + '"'), selector);
        elements.set(selector, {
          value: values[selector] ?? "",
          addEventListener(event, fn) { this[event] = fn; },
          appendChild(button) { buttons.push(button); },
        });
      }
      return elements.get(selector);
    },
  };
  globalThis.document = {
    createElement: tag => tag === "span" ? { get innerHTML() { return this.textContent; } } : {},
  };
  t.after(() => { delete globalThis.document; });
  SAM_TOOLS.find(tool => tool.id === id).render(root, text => notes.push(text));
  const get = selector => root.querySelector(selector);
  const run = async (value, action = 0) => {
    get("#st-in").value = value;
    await buttons[action].onclick();
    return get("#st-out").textContent;
  };
  return { get, run, notes };
}

test("catalog has unique IDs and complete metadata", () => {
  assert.ok(SAM_TOOLS.length > 0);
  assert.equal(new Set(SAM_TOOLS.map(t => t.id)).size, SAM_TOOLS.length);
  for (const tool of SAM_TOOLS) {
    for (const key of ["id", "cat", "title", "desc"]) assert.ok(tool[key].trim());
    assert.equal(typeof tool.render, "function");
  }
});

test("Vietnamese, URL and time conversions", async t => {
  assert.equal(await mount(t, "vn-remove-tones").run("Đà Nẵng"), "Da Nang");
  assert.equal(await mount(t, "vn-slug-url").run("  Đà Nẵng! "), "da-nang");
  const { run } = mount(t, "dev-url-encode");
  const text = "Hà Nội / Thành phố Hồ Chí Minh";
  assert.equal(await run(await run(text), 1), text);
  assert.match(await mount(t, "qc-calc-time-add").run("01:02:03"), /3723 giây/);
});

test("VND normalizes zeros, accepts grouped amounts and rejects unsupported values", async t => {
  const { run } = mount(t, "vn-read-money");
  assert.equal(await run("0000"), "Không đồng");
  assert.equal(await run("0015"), "Mười lăm đồng");
  assert.equal(await run("12.000 VNĐ"), "Mười hai nghìn đồng");
  assert.match(await run("999999999999999999"), /triệu tỷ/);
  assert.match(await run("1000000000000000000"), /18 chữ số/);
  for (const input of ["", "-1", "2.5", "1e5"]) assert.match(await run(input), /^Lỗi/);
});

test("password generation enforces bounds and never saves an error as a note", t => {
  const { get, notes } = mount(t, "sec-password", { "#pw-len": "20", "#pw-cnt": "5" });
  const generate = (length, count) => {
    get("#pw-len").value = String(length);
    get("#pw-cnt").value = String(count);
    get("#pw-gen").click();
    get("#pw-save").click();
  };
  for (const pair of [[7, 1], [65, 1], [8.5, 1], [20, 0], [20, 21], [20, 1.5]]) {
    generate(...pair);
    assert.equal(get("#pw-save").disabled, true);
  }
  assert.deepEqual(notes, []);
  for (const [length, count] of [[8, 1], [64, 20]]) {
    generate(length, count);
    const passwords = notes.at(-1).split("\n");
    assert.equal(passwords.length, count);
    assert.ok(passwords.every(password => password.length === length));
  }
});

test("print cleans up after both early afterprint and failed native invocation", async t => {
  const { run } = mount(t, "pdf-md-print");
  const receipt = mount(t, "vn-receipt-maker", { "#rc-amt": "123456789012345678" });
  const events = new EventTarget();
  let page, printed;
  document.getElementById = () => page;
  document.body = { append(el) { page = el; el.remove = () => { page = undefined; }; } };
  globalThis.requestAnimationFrame = fn => fn();
  globalThis.window = events;
  t.after(() => { delete globalThis.requestAnimationFrame; delete globalThis.window; });
  events.__TAURI__ = { core: { invoke: async op => {
    assert.equal(op, "sam_print");
    assert.equal(page.id, "sam-print");
    printed = page.innerHTML;
    events.dispatchEvent(new Event("afterprint"));
  } } };
  assert.match(await run("Hello"), /Đã mở/);
  assert.equal(page, undefined);
  receipt.get("#rc-print").click();
  await new Promise(resolve => setImmediate(resolve));
  assert.ok(printed.includes("123.456.789.012.345.678 VNĐ"));
  assert.equal(page, undefined);
  events.__TAURI__.core.invoke = async () => { throw Error("print failed"); };
  assert.match(await run("Hello"), /print failed/);
  assert.equal(page, undefined);
});
