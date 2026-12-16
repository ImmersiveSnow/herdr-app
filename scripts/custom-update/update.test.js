import { test, expect, mock } from "bun:test";
const memory = new Map();
globalThis.localStorage = {
  getItem: (k) => memory.get(k),
  setItem: (k, v) => memory.set(k, v),
};
let reply, machine, wsl, calls, tabs, notices, clicks;
function element() {
  const e = new Proxy(
    {},
    {
      get:
        (_, k) =>
        (...a) => {
          if (k === "id") e.key = a[0];
          if (k === "on_click") clicks.push(a[0]);
          return e;
        },
    },
  );
  return e;
}
mock.module("gpui-kit", () => ({ View: class {}, div: element }));
mock.module("gpui-base", () => ({ h_flex: element, v_flex: element }));
mock.module("herdr", () => ({
  appHome: () => "C:/Config",
  checking: () => false,
  exec: async (...args) => {
    calls.push(args);
    return reply;
  },
  nextCommand: () => new Promise(() => {}),
  notify: (n) => notices.push(n),
  run: (...a) => tabs.push(a),
  settings: () => ({ wsl }),
  spaces: () => [{ active: true, id: "my-local-space", machine }],
  theme: () => ({}),
  window: () => ({ platform: "windows" }),
}));
const Mod = (await import("./main.js")).default;
let pending = [];
const cx = { spawn: (f) => pending.push(f(cx)), notify() {} };
function start() {
  calls = [];
  tabs = [];
  notices = [];
  clicks = [];
  memory.clear();
  machine = null;
  wsl = null;
  return new Mod();
}
async function check(m, v, manual = false, installed = "0.1.9") {
  reply = {
    code: 0,
    stdout: `Custom release: v${v}. Installed: ${installed}.\r\n`,
  };
  m.check(cx, manual);
  await Promise.all(pending.splice(0));
}
test("numeric versions, only -Check runs automatically, ignore survives reload, manual check restores", async () => {
  const m = start();
  await check(m, "0.1.10");
  expect(m.offer.latest).toBe("0.1.10");
  expect(calls[0][1].at(-1)).toBe("-Check");
  expect(tabs).toHaveLength(0);
  m.render();
  clicks[1](null, cx);
  expect(m.offer).toBeNull();
  const copy = new Mod();
  await check(copy, "0.1.10");
  expect(copy.offer).toBeFalsy();
  await check(copy, "0.1.10", true);
  expect(copy.offer.latest).toBe("0.1.10");
  await check(copy, "0.2.0");
  expect(copy.offer.latest).toBe("0.2.0");
});
test("button opens one local tab with the exact updater and no check or rebuild flags", async () => {
  const m = start();
  await check(m, "0.1.22", false, "0.1.21");
  m.render();
  clicks[0](null, cx);
  clicks[0](null, cx);
  expect(tabs).toEqual([
    [
      "tab.new",
      {
        space: "my-local-space",
        name: "更新 Herdr 定制版",
        folder: "C:/Config/mods/custom-update",
        argv: [
          calls[0][0],
          ...calls[0][1].slice(0, -1),
          "-ExpectedVersion",
          "0.1.22",
        ],
      },
    ],
  ]);
  expect(tabs[0][1].argv.at(-3)).toEndWith("/install-custom-release.ps1");
});
test("remote or WSL cannot launch", async () => {
  const m = start();
  await check(m, "1.0.0");
  machine = "server";
  m.launch(cx);
  machine = null;
  wsl = "Ubuntu";
  m.launch(cx);
  expect(tabs).toHaveLength(0);
  expect(notices).toHaveLength(2);
});
test("invalid, equal and older releases never offered", async () => {
  const m = start();
  for (const v of ["1.0.0-rc1", "0.1.9", "0.1.8;echo", "0.0.20"]) {
    await check(m, v, true);
    expect(m.offer).toBeFalsy();
  }
  expect(notices.map((n) => n.level)).toEqual([
    "error",
    "success",
    "error",
    "success",
  ]);
});
test("manual check joining an automatic check sees the error", async () => {
  const m = start();
  reply = { code: 1, stderr: "offline", stdout: "" };
  m.check(cx, false);
  m.check(cx, true);
  await Promise.all(pending.splice(0));
  expect(calls).toHaveLength(1);
  expect(notices[0].level).toBe("error");
  expect(m.busy).toBe(false);
});
