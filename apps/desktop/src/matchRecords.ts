import type { Snapshot } from "./types";

type Origin = {
  id: string;
  deck: string;
  mode: string;
  version: string;
  session: string;
  list?: string[];
};
export type RecordRow = Omit<Origin, "session"> & {
  time: number;
  turn: number;
  result: string;
  hero: string;
  opponent: string;
};
const key = "old-days.results.v1";
const slots = key + ".saves";

export function started(
  game: Snapshot,
  deck: string,
  mode: string,
  version: string,
  list?: string[],
): Origin {
  return {
    id: game.game_id,
    session: game.game_id,
    deck,
    mode,
    version,
    list: list?.slice().sort(),
  };
}
function readSlots() {
  return JSON.parse(localStorage.getItem(slots) ?? "{}");
}
function checkpoint(game: Snapshot, revision: string) {
  const o = game.observation;
  return JSON.stringify([
    o.release.release_id,
    ...o.players.map((p) => p.class),
    revision,
  ]);
}
export function saveOrigin(
  game: Snapshot,
  origin: Origin | null,
  revision: string,
) {
  const previous = readSlots().primary;
  const primary =
    origin?.session === game.game_id
      ? { origin, stamp: checkpoint(game, revision) }
      : null;
  localStorage.setItem(slots, JSON.stringify({ primary, backup: previous }));
}
export function resumeOrigin(
  game: Snapshot,
  backup: boolean,
  version: string,
): Origin | null {
  if (game.observation.phase === "Finished") return null;
  const slot = backup ? "backup" : "primary";
  const data = readSlots();
  const stamp = checkpoint(game, game.observation.revision);
  const saved = data[slot];
  if (
    saved?.stamp === stamp &&
    saved.origin &&
    ["id", "deck", "mode", "version"].every(
      (k) => typeof saved.origin[k] === "string",
    )
  )
    return { ...saved.origin, session: game.game_id };
  const origin = started(game, "读档对局", "传统 AI", version);
  localStorage.setItem(
    slots,
    JSON.stringify({ ...data, [slot]: { origin, stamp } }),
  );
  return origin;
}
export function clearResults() {
  localStorage.removeItem(key);
}
export function results(): RecordRow[] {
  const list = JSON.parse(localStorage.getItem(key) ?? "[]");
  if (!Array.isArray(list)) throw Error("战绩数据异常");
  return list.filter(
    (row) =>
      row &&
      ["id", "deck", "mode", "version", "hero", "opponent", "result"].every(
        (k) => typeof row[k] === "string",
      ) &&
      ["胜利", "失败", "平局"].includes(row.result) &&
      Number.isFinite(row.time) &&
      Number.isInteger(row.turn),
  );
}
export function finishMatch(
  game: Snapshot,
  origin: Origin | null,
  hero: string,
  opponent: string,
) {
  const o = game.observation;
  if (
    !origin ||
    origin.session !== game.game_id ||
    o.phase !== "Finished" ||
    !o.outcome
  )
    return;
  const rows = results();
  if (rows.some((row) => row.id === origin.id)) return;
  const { id, deck, mode, version } = origin;
  const result =
    o.outcome === "Draw"
      ? "平局"
      : o.outcome.Winner === "One"
        ? "胜利"
        : "失败";
  rows.unshift({
    id,
    deck,
    list: origin.list,
    mode,
    version,
    result,
    turn: o.turn,
    time: Date.now(),
    hero,
    opponent,
  });
  localStorage.setItem(key, JSON.stringify(rows.slice(0, 500)));
}

export function summarizeResults(rows: RecordRow[]) {
  const total = rows.length;
  let wins = 0,
    losses = 0,
    turns = 0,
    best = 0,
    streak = 0;
  for (const row of rows) {
    turns += row.turn;
    if (row.result === "胜利") {
      wins++;
      best = Math.max(best, ++streak);
    } else {
      streak = 0;
      if (row.result === "失败") losses++;
    }
  }
  return {
    total,
    wins,
    losses,
    draws: total - wins - losses,
    net: wins - losses,
    best,
    rate: total ? wins / total : null,
    average: total ? turns / total : null,
  };
}
export function deckGroup(row: RecordRow) {
  return JSON.stringify([row.version, row.hero, row.deck]);
}
export function groupResults(rows: RecordRow[], by: "deck" | "opponent") {
  const groups = new Map<string, RecordRow[]>();
  for (const row of rows) {
    const key = by === "deck" ? deckGroup(row) : row.opponent;
    const group = groups.get(key);
    if (group) group.push(row);
    else groups.set(key, [row]);
  }
  return Array.from(groups, ([key, items]) => ({
    key,
    row: items[0],
    ...summarizeResults(items),
  }));
}

export function recentForm(rows: RecordRow[]) {
  const last = rows.slice(0, 10);
  const current = summarizeResults(last);
  const previous =
    rows.length >= 20 ? summarizeResults(rows.slice(10, 20)) : null;
  return {
    last: last.reverse(),
    current,
    change:
      previous?.rate != null && current.rate != null
        ? Math.round((current.rate - previous.rate) * 100)
        : null,
  };
}
