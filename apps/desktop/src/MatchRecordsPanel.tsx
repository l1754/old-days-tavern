import { useState } from "react";
import { Modal } from "./Modal";
import {
  results,
  clearResults,
  summarizeResults,
  groupResults,
  deckGroup,
  recentForm,
  type RecordRow,
} from "./matchRecords";

const pct = (rate: number | null) =>
  rate === null ? "—" : Number((rate * 100).toFixed(1)) + "%";
const signed = (net: number) => (net > 0 ? "+" + net : String(net));
function Form({ rows }: { rows: RecordRow[] }) {
  const { last, current, change } = recentForm(rows);
  if (!last.length) return null;
  return (
    <div className="match-form">
      <b>近 {last.length} 局</b>
      <div aria-label="近期战果，从左到右由旧到新">
        {last.map((r) => (
          <span
            key={r.id}
            data-result={r.result}
            title={
              r.deck +
              " 对阵 " +
              r.opponent +
              " · " +
              r.result +
              " · " +
              new Date(r.time).toLocaleDateString()
            }
          >
            {r.result[0]}
          </span>
        ))}
      </div>
      <strong>{pct(current.rate)}</strong>
      {change !== null && <small>较前 10 局 {signed(change)} 个百分点</small>}
    </div>
  );
}
function Lineup({ list }: { list?: string[] }) {
  if (
    !Array.isArray(list) ||
    !list.length ||
    !list.every((item) => typeof item === "string")
  )
    return null;
  const counts = new Map<string, number>();
  for (const name of list) counts.set(name, (counts.get(name) ?? 0) + 1);
  return (
    <details className="record-lineup">
      <summary>当局牌表 · {list.length} 张</summary>
      <div>
        {Array.from(counts, ([name, count]) => (
          <span key={name}>
            {name} × {count}
          </span>
        ))}
      </div>
    </details>
  );
}
function Matchups({
  rows,
  decks,
  open,
}: {
  rows: RecordRow[];
  decks: ReturnType<typeof groupResults>;
  open: (row: RecordRow) => void;
}) {
  const columns = groupResults(rows, "opponent").sort(
    (a, b) => b.total - a.total,
  );
  const grid = new Map<string, RecordRow[]>();
  for (const row of rows) {
    const key = JSON.stringify([deckGroup(row), row.opponent]);
    const group = grid.get(key);
    if (group) group.push(row);
    else grid.set(key, [row]);
  }
  return (
    <table className="matchups">
      <thead>
        <tr>
          <th>卡组 / 对手</th>
          {columns.map((c) => (
            <th key={c.key}>{c.key}</th>
          ))}
        </tr>
      </thead>
      <tbody>
        {decks.map((d) => (
          <tr key={d.key}>
            <th scope="row">
              {d.row.deck}
              <small>
                {d.row.hero} · {d.row.version}
              </small>
            </th>
            {columns.map((c) => {
              const matches = grid.get(JSON.stringify([d.key, c.key]));
              if (!matches) return <td key={c.key}>—</td>;
              const stat = summarizeResults(matches);
              return (
                <td key={c.key}>
                  <button
                    data-tone={
                      stat.total < 3
                        ? "few"
                        : stat.net > 0
                          ? "up"
                          : stat.net < 0
                            ? "down"
                            : "even"
                    }
                    title={
                      stat.wins +
                      " 胜 " +
                      stat.losses +
                      " 负 " +
                      stat.draws +
                      " 平"
                    }
                    aria-label={
                      d.row.deck + " 对阵 " + c.key + " " + stat.total + " 局"
                    }
                    onClick={() => open(matches[0])}
                  >
                    {pct(stat.rate)}
                    <small>{stat.total} 局</small>
                  </button>
                </td>
              );
            })}
          </tr>
        ))}
      </tbody>
    </table>
  );
}
const views = {
  matches: "对局明细",
  matrix: "对阵表",
  deck: "卡组表现",
  opponent: "对阵职业",
};
export function MatchRecords({ close }: { close: () => void }) {
  const [confirm, ask] = useState(false);
  const [error, fail] = useState(false);
  const [all, setAll] = useState(() => {
    try {
      return results();
    } catch {
      return null;
    }
  });
  const [version, setVersion] = useState("");
  const [mode, setMode] = useState("");
  const [search, setSearch] = useState("");
  const [outcome, setOutcome] = useState("");
  const [view, show] = useState<keyof typeof views>("matches");
  const [sort, order] = useState<"total" | "rate" | "net">("total");
  const [filters, select] = useState<
    { kind: "deck" | "opponent"; key: string; label: string }[]
  >([]);
  const reset = () => {
    setSearch("");
    setMode("");
    setVersion("");
    setOutcome("");
    select([]);
  };
  const sample = (all ?? []).filter(
    (row) =>
      (!version || row.version === version) &&
      (!mode || row.mode === mode) &&
      filters.every(
        (focus) =>
          (focus.kind === "deck" ? deckGroup(row) : row.opponent) === focus.key,
      ) &&
      [row.deck, row.hero, row.opponent].some((s) =>
        s.toLowerCase().includes(search.trim().toLowerCase()),
      ),
  );
  const stats = summarizeResults(sample);
  const rows =
    view === "matches" && outcome
      ? sample.filter((row) => row.result === outcome)
      : sample;
  const groups =
    view === "matches"
      ? []
      : groupResults(sample, view === "matrix" ? "deck" : view).sort(
          (a, b) => (b[sort] ?? 0) - (a[sort] ?? 0) || b.total - a.total,
        );
  return (
    <Modal label="历史战绩" onClose={confirm ? () => ask(false) : close}>
      <section className="replay-panel records">
        <header>
          <h2>历史战绩</h2>
          <button onClick={close}>关闭</button>
        </header>
        <div className="records-summary">
          <div>
            <span>胜率</span>
            <strong>{pct(stats.rate)}</strong>
            <small>含平局</small>
          </div>
          <div>
            <span>胜 / 负 / 平</span>
            <strong>
              <em>{stats.wins}</em> / <em>{stats.losses}</em> / {stats.draws}
            </strong>
          </div>
          <div>
            <span>净胜场</span>
            <strong>{signed(stats.net)}</strong>
          </div>
          <div>
            <span>最高连胜</span>
            <strong>{stats.best}</strong>
          </div>
          <div>
            <span>平均回合</span>
            <strong>{stats.average?.toFixed(1) ?? "—"}</strong>
          </div>
        </div>
        <Form rows={sample} />
        <div className="records-filter">
          <input
            type="search"
            aria-label="搜索战绩"
            placeholder="搜索卡组或职业"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
          <select
            aria-label="战绩版本"
            value={version}
            onChange={(e) => setVersion(e.target.value)}
          >
            <option value="">全部版本</option>
            {[...new Set(all?.map((row) => row.version))].map((v) => (
              <option key={v}>{v}</option>
            ))}
          </select>
          <select
            aria-label="战绩模式"
            value={mode}
            onChange={(e) => setMode(e.target.value)}
          >
            <option value="">全部模式</option>
            {[...new Set(all?.map((row) => row.mode))].map((v) => (
              <option key={v}>{v}</option>
            ))}
          </select>
          <button
            disabled={!(version || mode || search || outcome || filters.length)}
            onClick={reset}
          >
            重置
          </button>
        </div>
        {filters.length > 0 && (
          <div className="records-filter">
            {filters.map((focus) => (
              <button
                key={focus.kind}
                className="record-focus"
                onClick={() => select(filters.filter((f) => f !== focus))}
              >
                {focus.label} ×
              </button>
            ))}
          </div>
        )}
        <div className="records-tabs">
          {(Object.keys(views) as (keyof typeof views)[]).map((key) => (
            <button
              key={key}
              aria-pressed={view === key}
              onClick={() => {
                show(key);
                setOutcome("");
              }}
            >
              {views[key]}
            </button>
          ))}
          {view === "matches" ? (
            <select
              aria-label="战绩结果"
              value={outcome}
              onChange={(e) => setOutcome(e.target.value)}
            >
              <option value="">全部结果</option>
              <option>胜利</option>
              <option>失败</option>
              <option>平局</option>
            </select>
          ) : (
            <select
              aria-label="战绩排序"
              value={sort}
              onChange={(e) => order(e.target.value as typeof sort)}
            >
              <option value="total">场次优先</option>
              <option value="rate">胜率优先</option>
              <option value="net">净胜场优先</option>
            </select>
          )}
        </div>
        <div
          className="records-list"
          key={JSON.stringify([
            version,
            mode,
            outcome,
            search,
            view,
            sort,
            filters,
          ])}
        >
          {!rows.length && (
            <p>
              {!all
                ? "无法读取战绩"
                : all.length
                  ? "没有匹配的对局"
                  : "暂无战绩"}
            </p>
          )}
          {view === "matrix" && groups.length > 0 && (
            <Matchups
              rows={sample}
              decks={groups}
              open={(row) => {
                select([
                  {
                    kind: "deck",
                    key: deckGroup(row),
                    label: row.deck + " · " + row.hero + " · " + row.version,
                  },
                  {
                    kind: "opponent",
                    key: row.opponent,
                    label: "对阵 " + row.opponent,
                  },
                ]);
                show("matches");
              }}
            />
          )}
          {view !== "matrix" && view !== "matches" && groups.length > 0 && (
            <div className="record-table">
              <div className="record-columns">
                <span>{view === "deck" ? "卡组" : "对手职业"}</span>
                <span>场次</span>
                <span>胜 / 负 / 平</span>
                <span>胜率</span>
                <span>净胜场</span>
                <span>平均回合</span>
              </div>
              {groups.map((g) => {
                const label = view === "deck" ? g.row.deck : g.row.opponent;
                const sub =
                  view === "deck" ? g.row.hero + " · " + g.row.version : "";
                return (
                  <button
                    className="record-columns"
                    key={g.key}
                    onClick={() => {
                      select([
                        ...filters.filter((f) => f.kind !== view),
                        {
                          kind: view,
                          key: g.key,
                          label: sub ? label + " · " + sub : label,
                        },
                      ]);
                      show("matches");
                    }}
                  >
                    <span>
                      <strong title={label}>{label}</strong>
                      {sub && <small>{sub}</small>}
                    </span>
                    <span>{g.total}</span>
                    <span>
                      {g.wins} / {g.losses} / {g.draws}
                    </span>
                    <span className="record-rate">
                      {pct(g.rate)}
                      <i style={{ width: pct(g.rate) }} />
                    </span>
                    <span>{signed(g.net)}</span>
                    <span>{g.average?.toFixed(1)}</span>
                  </button>
                );
              })}
            </div>
          )}
          {view === "matches" &&
            rows.map((row) => (
              <article key={row.id}>
                <b data-result={row.result}>{row.result}</b>
                <div>
                  <strong title={row.deck}>{row.deck}</strong>
                  <small>
                    {row.hero} 对阵 {row.opponent}
                  </small>
                </div>
                <div>
                  {row.version}
                  <small>{row.mode}</small>
                </div>
                <div>
                  第 {row.turn} 回合
                  <small>
                    {new Date(row.time).toLocaleString("zh-CN", {
                      hour12: false,
                    })}
                  </small>
                </div>
                <Lineup list={row.list} />{" "}
              </article>
            ))}
        </div>
        <footer>
          {error && <span role="alert">无法清空战绩</span>}
          {confirm ? (
            <>
              <strong>清空全部 {all?.length} 局战绩？</strong>
              <button autoFocus onClick={() => ask(false)}>
                取消
              </button>
              <button
                className="records-clear"
                onClick={() => {
                  try {
                    clearResults();
                    setAll([]);
                    reset();
                    show("matches");
                    ask(false);
                    fail(false);
                  } catch {
                    fail(true);
                  }
                }}
              >
                确认清空
              </button>
            </>
          ) : (
            <>
              <span>
                共 {rows.length} 局
                {outcome && view === "matches"
                  ? " · 统计基于全部结果 " + sample.length + " 局"
                  : ""}
              </span>
              <button
                className="records-clear"
                disabled={!all?.length}
                onClick={() => ask(true)}
              >
                清空战绩
              </button>
            </>
          )}
        </footer>
      </section>
    </Modal>
  );
}
