import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { effortLabel } from "./effortLabel";
import { Modal } from "./Modal";
type Entry = {
  turn: number;
  viewer: "One" | "Two";
  model: string;
  failed?: boolean;
  failure?: string;
  retry_reason?: string;
  elapsed_ms?: number;
  instruction?: string;
  public?: unknown;
  answer?: {
    dynamic_effort?: string;
    max_tokens?: number;
    timeout_seconds?: number;
    deepseek?: boolean;
    local_override?: number;
    follow_up?: (
      | number
      | { type: "PlayCard"; card: number }
      | { type: "Attack" | "UseHeroPower" | "EndTurn" }
    )[];
    usage?: { input?: number; output?: number; cached?: number };
    opening?: string;
    plan?: string;
    opponent?: string;
    reason?: string;
    adjustment?: string;
    review?: { proposed_id: number; warning: string };
    action_id?: number;
    error?: string;
  };
  messages?: { role: string; content: string }[];
};
export function summarizeCalls(rows: Entry[]) {
  let input = 0,
    output = 0,
    cacheBase = 0,
    cached = 0,
    elapsed = 0,
    retries = 0,
    inputs = 0,
    outputs = 0;
  for (const row of rows) {
    elapsed += row.elapsed_ms ?? 0;
    if (row.retry_reason) retries++;
    const usage = row.answer?.usage;
    if (usage?.input != null) {
      inputs++;
      input += usage.input;
      if (usage.cached != null) {
        cacheBase += usage.input;
        cached += usage.cached;
      }
    }
    if (usage?.output != null) {
      outputs++;
      output += usage.output;
    }
  }
  return {
    input: inputs ? input : null,
    output: outputs ? output : null,
    cacheBase,
    cached,
    elapsed,
    retries,
  };
}
function Message({ gameId, index }: { gameId: string; index: number }) {
  const [row, set] = useState<Entry>();
  const [error, fail] = useState(false);
  useEffect(() => {
    let live = true;
    void invoke<Entry>("battle_history", { gameId, index })
      .then((v) => {
        if (live) set(v);
      })
      .catch(() => {
        if (live) fail(true);
      });
    return () => {
      live = false;
    };
  }, [gameId, index]);
  if (!row) return <p>{error ? "读取失败" : "载入中…"}</p>;
  if (!row.answer)
    return (
      <div className="model-content">
        <b>对战指令</b>
        <pre>{row.instruction}</pre>
        <b>公开局面</b>
        <pre>{JSON.stringify(row.public, null, 2)}</pre>
        {!row.failed && <b>模型已回复 · 结算后可见</b>}
      </div>
    );
  return (
    <div className="model-content">
      {row.messages?.map((m, i) => (
        <div key={i}>
          <b>{m.role === "system" ? "对战指令" : "局面与候选动作"}</b>
          <pre>
            {m.role === "user"
              ? JSON.stringify(JSON.parse(m.content), null, 2)
              : m.content}
          </pre>
        </div>
      ))}
      {row.answer.opening && <p>开局策略 · {row.answer.opening}</p>}
      {row.answer.plan && <p>后续计划 · {row.answer.plan}</p>}
      {row.answer.opponent && <p>对手研判 · {row.answer.opponent}</p>}
      <b>模型回复</b>
      <pre>{JSON.stringify(row.answer, null, 2)}</pre>
    </div>
  );
}
export function BattleHistory({
  gameId,
  finished,
  close,
}: {
  gameId: string;
  finished: boolean;
  close: () => void;
}) {
  const [rows, set] = useState<Entry[]>([]);
  const stats = summarizeCalls(rows);
  const [onlyErrors, filter] = useState(false);
  const failures = rows.filter(
    (r) => r.failed || r.failure || r.answer?.error,
  ).length;
  const [opened, open] = useState<number | null>(null);
  const [error, fail] = useState(false);
  useEffect(() => {
    let active = true;
    let timer: ReturnType<typeof setTimeout>;
    async function load() {
      try {
        const data = await invoke<Entry[]>("battle_history", {
          gameId,
          index: null,
        });
        if (active) {
          set(data);
          fail(false);
        }
      } catch {
        if (active) fail(true);
      }
      if (active && !finished) timer = setTimeout(load, 1500);
    }
    void load();
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [gameId, finished]);
  return (
    <Modal label="模型对话" onClose={close}>
      <section className="replay-panel assistant model-history">
        <header>
          <h2>模型对话</h2>
          <button
            className="error-filter"
            aria-pressed={onlyErrors}
            onClick={() => {
              open(null);
              filter(!onlyErrors);
            }}
          >
            仅看报错（{failures}）
          </button>
          <button onClick={close}>关闭</button>
        </header>
        <div className="model-rows">
          {!!rows.length && (
            <div className="call-summary" aria-label="本局调用统计">
              <span>调用 {rows.length} 次</span>
              <span>累计 {(stats.elapsed / 1000).toFixed(1)} 秒</span>
              <span>重试 {stats.retries} 次</span>
              <span>
                已报告 Token · 输入 {stats.input ?? "—"} / 输出{" "}
                {stats.output ?? "—"}
              </span>
              <span>
                缓存命中{" "}
                {stats.cacheBase
                  ? ((100 * stats.cached) / stats.cacheBase).toFixed(1) +
                    "%（" +
                    stats.cached +
                    "/" +
                    stats.cacheBase +
                    "）"
                  : "—"}
              </span>
            </div>
          )}
          {error ? (
            <p role="alert">无法读取对话</p>
          ) : onlyErrors && !failures ? (
            <p>暂无报错</p>
          ) : !rows.length ? (
            <p>暂无记录</p>
          ) : (
            rows
              .map(
                (
                  { turn, viewer, model, answer, failure, elapsed_ms, failed },
                  i,
                ) =>
                  onlyErrors && !(failure || failed || answer?.error) ? null : (
                    <article
                      key={i}
                      className={
                        failure || failed || answer?.error
                          ? "failed"
                          : undefined
                      }
                    >
                      <strong>
                        {turn ? "第 " + turn + " 回合" : "换牌"} ·{" "}
                        {viewer === "One" ? "我方" : "对手"} · {model}
                        {answer?.dynamic_effort && (
                          <small>
                            {" "}
                            · 动态（
                            {effortLabel(
                              answer.dynamic_effort,
                              answer.deepseek,
                            )}
                            ）
                          </small>
                        )}
                        {elapsed_ms != null && (
                          <small> · {(elapsed_ms / 1000).toFixed(1)} 秒</small>
                        )}
                        {answer?.timeout_seconds && (
                          <small> · 响应时限 {answer.timeout_seconds} 秒</small>
                        )}
                        {answer?.max_tokens && (
                          <small> · 上限 {answer.max_tokens} Token</small>
                        )}
                        {answer?.usage && (
                          <small>
                            {" "}
                            · 输入 {answer.usage.input ?? "—"} / 输出{" "}
                            {answer.usage.output ?? "—"} Token
                            {answer.usage.cached != null &&
                              " · 缓存命中 " + answer.usage.cached}
                          </small>
                        )}
                      </strong>
                      {answer ? (
                        <>
                          <button
                            aria-expanded={opened === i}
                            onClick={() => open(opened === i ? null : i)}
                          >
                            {opened === i ? "收起" : "查看对话"}
                          </button>
                          <p>
                            {answer.error ??
                              "动作 " +
                                [
                                  answer.action_id,
                                  ...(answer.follow_up ?? []).map((step) =>
                                    typeof step === "number"
                                      ? step
                                      : step.type === "PlayCard"
                                        ? "打出手牌 #" + step.card
                                        : {
                                            Attack: "攻击",
                                            UseHeroPower: "英雄技能",
                                            EndTurn: "结束回合",
                                          }[step.type],
                                  ),
                                ].join(" → ") +
                                (answer.reason ? " · " + answer.reason : "")}
                          </p>
                          {answer.review && (
                            <p>复核 · {answer.review.warning}</p>
                          )}
                          {answer.adjustment && <p>{answer.adjustment}</p>}
                          {answer.local_override != null && (
                            <p>本地调整 · 动作 {answer.local_override}</p>
                          )}
                          {opened === i && (
                            <Message
                              gameId={gameId}
                              index={i}
                              key={String(finished)}
                            />
                          )}
                        </>
                      ) : (
                        <>
                          <button
                            aria-expanded={opened === i}
                            onClick={() => open(opened === i ? null : i)}
                          >
                            {opened === i ? "收起" : "公开请求"}
                          </button>
                          {failed ? (
                            <p>{failure ?? "请求失败"}</p>
                          ) : (
                            <span>结算后可见</span>
                          )}
                          {opened === i && (
                            <Message
                              gameId={gameId}
                              index={i}
                              key={String(finished)}
                            />
                          )}
                        </>
                      )}
                      {rows[i].retry_reason && (
                        <p>重试原因 · {rows[i].retry_reason}</p>
                      )}
                    </article>
                  ),
              )
              .reverse()
          )}
        </div>
      </section>
    </Modal>
  );
}
