import { useMemo, useState } from "react";
import { Modal } from "./Modal";
import { splitEvidence } from "./publicEvidence";
import type { EvidenceDocument, EvidenceView } from "./publicEvidence";

type FixedDocument = {
  selection: string;
  id: string;
  sequence: string;
  text: string;
  session: number;
};
function fix(
  document: EvidenceDocument | undefined,
  session: number,
): FixedDocument | null {
  return document?.sequence
    ? Object.freeze({
        selection: document.id,
        id: document.token,
        sequence: document.sequence,
        text: document.text,
        session,
      })
    : null;
}
const unavailable = JSON.stringify({
  schema: "one-public-evidence-v1",
  kind: "unavailable",
  code: "NO_SESSION",
});
const attemptLabels = new Map([
  ["idle", "暂无操作"],
  ["ack-captured", "已收到回执"],
  ["pending", "等待回执"],
  ["rejected", "操作被拒绝"],
  ["STALE_SESSION", "对局已变更"],
]);
export function PublicEvidencePanel({
  view,
  onPin,
  onClose,
}: {
  view: EvidenceView;
  onPin: () => void;
  onClose: () => void;
}) {
  const [selected, setSelected] = useState("current");
  const document = view.documents.find((entry) => entry.id === selected);
  const [page, setPage] = useState(0);
  const [fixed, setFixed] = useState<FixedDocument | null>(() =>
    fix(document, view.session),
  );
  const active =
    fixed?.session === view.session &&
    fixed.selection === selected &&
    !(selected.startsWith("receipt:") && !document)
      ? fixed
      : null;
  const text =
    active?.text ??
    (!document && selected.startsWith("receipt:")
      ? JSON.stringify({
          schema: "one-public-evidence-v1",
          kind: "unavailable",
          code: "RECEIPT_EVICTED",
        })
      : document && !document.sequence
        ? document.text
        : unavailable);
  const chunks = useMemo(() => splitEvidence(text), [text]);
  const activePage = Math.min(page, chunks.length - 1);
  const metadata = active
    ? JSON.stringify({
        schema: 1,
        document_id: active.id,
        sequence: active.sequence,
        utf16_length: text.length,
        page: activePage + 1,
        pages: chunks.length,
      })
    : "";
  return (
    <Modal label="己方公开状态（只读）" onClose={onClose}>
      <section className="replay-panel evidence-panel">
        <header>
          <h2>己方公开状态</h2>
          <span role="status" title={view.lastAttempt}>
            {attemptLabels.get(view.lastAttempt) ?? view.lastAttempt}
          </span>
        </header>
        <div className="evidence-tools">
          <label>
            查看内容
            <select
              aria-label="公开证据视图"
              value={selected}
              onChange={(event) => {
                setSelected(event.target.value);
                setFixed(null);
                setPage(0);
              }}
            >
              {view.documents.map((entry) => (
                <option key={entry.id} value={entry.id}>
                  {entry.label}
                </option>
              ))}
            </select>
          </label>
          <button
            type="button"
            onClick={() => {
              onPin();
              setSelected("pinned");
              setFixed(null);
              setPage(0);
            }}
          >
            固定当前公开状态
          </button>
          <button
            type="button"
            onClick={() => {
              setFixed(fix(document, view.session));
              setPage(0);
            }}
          >
            固定当前文档
          </button>
        </div>
        <label className="evidence-meta">
          分页信息
          <input
            type="text"
            aria-label="公开证据分页元数据（只读）"
            readOnly
            value={metadata}
            size={88}
            spellCheck={false}
          />
        </label>
        <label className="evidence-body">
          状态数据
          <textarea
            aria-label="己方公开证据 JSON（只读）"
            readOnly
            value={chunks[activePage]}
            rows={18}
            cols={76}
            spellCheck={false}
          />
        </label>
        <footer>
          <div role="group" aria-label="证据分页导航">
            <button
              type="button"
              disabled={!active || activePage === 0}
              onClick={() => setPage(activePage - 1)}
            >
              上一页
            </button>{" "}
            <p>
              第 {active ? activePage + 1 : "—"}/{active ? chunks.length : "—"}{" "}
              页
            </p>
            <button
              type="button"
              disabled={!active || activePage + 1 >= chunks.length}
              onClick={() => setPage(activePage + 1)}
            >
              下一页
            </button>
          </div>
          <button type="button" onClick={onClose}>
            返回牌桌
          </button>
        </footer>
      </section>
    </Modal>
  );
}
