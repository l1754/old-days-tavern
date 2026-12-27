import { beforeEach, expect, test, vi } from "vitest";
import { readFileSync } from "node:fs";
const hooks = vi.hoisted(() => ({ values: [] as any[], cursor: 0 }));
vi.mock("react", async (original) => ({
  ...(await original<typeof import("react")>()),
  useState(initial: any) {
    const i = hooks.cursor++;
    if (!(i in hooks.values))
      hooks.values[i] = typeof initial === "function" ? initial() : initial;
    return [
      hooks.values[i],
      (v: any) => {
        hooks.values[i] = typeof v === "function" ? v(hooks.values[i]) : v;
      },
    ];
  },
  useMemo(fn: () => any) {
    return fn();
  },
}));
import { PublicEvidencePanel } from "./PublicEvidencePanel";
import type { EvidenceView } from "./publicEvidence";
function nodes(v: any): any[] {
  if (Array.isArray(v)) return v.flatMap(nodes);
  if (!v || typeof v !== "object" || !("props" in v)) return [];
  return [v, ...nodes(v.props.children)];
}
function text(v: any): string {
  if (Array.isArray(v)) return v.map(text).join("");
  if (v && typeof v === "object" && "props" in v) return text(v.props.children);
  return typeof v === "string" || typeof v === "number" ? String(v) : "";
}
let view: EvidenceView, root: any;
const pin = vi.fn(),
  close = vi.fn();
function render() {
  hooks.cursor = 0;
  root = PublicEvidencePanel({ view, onPin: pin, onClose: close });
}
const find = (p: (n: any) => boolean) => {
  const n = nodes(root).find(p);
  if (!n) throw Error("missing panel element");
  return n;
};
const button = (name: string) =>
  find((n) => n.type === "button" && text(n) === name);
const area = () => find((n) => n.type === "textarea");
const select = () => find((n) => n.type === "select");
beforeEach(() => {
  hooks.values = [];
  vi.clearAllMocks();
  view = {
    lastAttempt: "idle",
    session: 1,
    documents: [
      {
        id: "current",
        token: "current:1",
        sequence: "1",
        label: "当前状态",
        text: JSON.stringify({
          schema: "one-public-evidence-v1",
          kind: "current",
          document_sequence: 1,
          snapshot: { safe: "中文" },
        }),
      },
    ],
  };
  render();
});

const meta = () =>
  find(
    (n) =>
      n.type === "input" &&
      n.props["aria-label"] === "公开证据分页元数据（只读）",
  );
const metadata = () => JSON.parse(meta().props.value);
test("normal Modal and both readonly non-disabled controls have exact shared names", () => {
  expect(root.props.label).toBe("己方公开状态（只读）");
  for (const c of [area(), meta()]) {
    expect(c.props.readOnly).toBe(true);
    expect(c.props.disabled).not.toBe(true);
    expect(c.props.onChange).toBeUndefined();
  }
  expect(area().props["aria-label"]).toBe("己方公开证据 JSON（只读）");
  expect(meta().props["aria-label"]).toBe("公开证据分页元数据（只读）");
  expect(select().props["aria-label"]).toBe("公开证据视图");
  expect(metadata()).toEqual({
    schema: 1,
    document_id: "current:1",
    sequence: "1",
    utf16_length: area().props.value.length,
    page: 1,
    pages: 1,
  });
});
test("panel operations do not import or call backend APIs", () => {
  const source = readFileSync(
    new URL("./PublicEvidencePanel.tsx", import.meta.url),
    "utf8",
  );
  expect(source).not.toMatch(/from ["'].*(bridge|tauri)|invoke\(/);
  button("固定当前文档").props.onClick();
  button("固定当前公开状态").props.onClick();
  expect(pin).toHaveBeenCalledOnce();
  button("返回牌桌").props.onClick();
  root.props.onClose();
  expect(close).toHaveBeenCalledTimes(2);
});
test("current stays fixed until explicit local document refresh", () => {
  const original = area().props.value;
  view.documents = [
    {
      ...view.documents[0],
      token: "current:2",
      sequence: "2",
      text: "new-current",
    },
  ];
  render();
  expect(area().props.value).toBe(original);
  expect(metadata().document_id).toBe("current:1");
  button("固定当前文档").props.onClick();
  render();
  expect(area().props.value).toBe("new-current");
  expect(metadata().document_id).toBe("current:2");
});
test("all pages and metadata freeze one source despite later polls, with exact UTF16 joins", () => {
  const original = "a".repeat(16383) + "😀" + "中文".repeat(20000) + "  ";
  view.documents = [{ ...view.documents[0], text: original }];
  render();
  button("固定当前文档").props.onClick();
  render();
  const first = metadata();
  expect(first.pages).toBeGreaterThan(2);
  view.documents = [
    {
      ...view.documents[0],
      token: "current:99",
      sequence: "99",
      text: "later-poll",
    },
  ];
  render();
  const chunks = [];
  for (let i = 0; i < 10; i++) {
    const info = metadata();
    expect(info).toEqual({ ...first, page: i + 1 });
    expect(area().props.value.length).toBeLessThanOrEqual(16384);
    chunks.push(area().props.value);
    const next = button("下一页");
    if (next.props.disabled) break;
    next.props.onClick();
    render();
  }
  expect(chunks.join("")).toBe(original);
  expect(first.utf16_length).toBe(original.length);
  expect(button("下一页").props.disabled).toBe(true);
  button("上一页").props.onClick();
  render();
  expect(metadata().page).toBe(first.pages - 1);
});
test("switching document clears valid metadata until that document is fixed", () => {
  view.documents.push({
    id: "initial",
    token: "initial:1",
    sequence: "1",
    label: "本会话初始",
    text: "initial-full",
  });
  select().props.onChange({ target: { value: "initial" } });
  render();
  expect(meta().props.value).toBe("");
  expect(JSON.parse(area().props.value).kind).toBe("unavailable");
  button("固定当前文档").props.onClick();
  render();
  expect(area().props.value).toBe("initial-full");
  expect(metadata().document_id).toBe("initial:1");
});
test("fixed-current delegates local pin then requires a normal document fixation", () => {
  button("固定当前公开状态").props.onClick();
  view.documents.push({
    id: "pinned",
    token: "pinned:1",
    sequence: "1",
    label: "固定当前",
    text: "pinned-document",
  });
  render();
  expect(meta().props.value).toBe("");
  button("固定当前文档").props.onClick();
  render();
  expect(area().props.value).toBe("pinned-document");
  expect(pin).toHaveBeenCalledOnce();
});
test("an evicted selected receipt cannot retain valid metadata or another action", () => {
  view.documents.push({
    id: "receipt:1:1",
    token: "receipt-token",
    sequence: "1",
    label: "玩家动作回执#1",
    text: "receipt-original",
  });
  render();
  select().props.onChange({ target: { value: "receipt:1:1" } });
  render();
  button("固定当前文档").props.onClick();
  render();
  view.documents = view.documents.filter((d) => d.id === "current");
  render();
  expect(area().props.value).toContain("RECEIPT_EVICTED");
  expect(area().props.value).not.toContain("receipt-original");
  expect(meta().props.value).toBe("");
});
test("rejected attempt status stays distinct from older retained success", () => {
  view.lastAttempt = "rejected";
  render();
  expect(text(root)).toContain("操作被拒绝");
  expect(text(root)).not.toContain("BASIC通过");
});
test("sequence strings never become lossy numbers, original body revisions stay unchanged", () => {
  const seq = "18446744073709551615",
    body = JSON.stringify({ revision: seq, originalNumber: 1 });
  view.documents = [{ ...view.documents[0], sequence: seq, text: body }];
  render();
  button("固定当前文档").props.onClick();
  render();
  expect(metadata().sequence).toBe(seq);
  expect(typeof metadata().sequence).toBe("string");
  expect(area().props.value).toBe(body);
});
test("unavailable current and changed session cannot fake valid pagination", () => {
  view.session++;
  render();
  expect(meta().props.value).toBe("");
  expect(JSON.parse(area().props.value).kind).toBe("unavailable");
  view.documents = [
    {
      ...view.documents[0],
      sequence: "",
      text: JSON.stringify({ kind: "unavailable", code: "SCHEMA_MISMATCH" }),
    },
  ];
  render();
  button("固定当前文档").props.onClick();
  render();
  expect(meta().props.value).toBe("");
  expect(area().props.value).toContain("SCHEMA_MISMATCH");
  expect(button("下一页").props.disabled).toBe(true);
});
