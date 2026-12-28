import type { CardDef } from "./types";
import { displayCardText } from "./cardText";
import { raceLabel } from "./cards";

export function DeckCardName({
  name,
  race,
}: {
  name: string;
  race?: CardDef["race"];
}) {
  return (
    <>
      {name}
      {race && <span className="deck-tribe">{raceLabel(race)}</span>}
    </>
  );
}

export function summarizeDeck(deck: string[], cardMap: Map<string, CardDef>) {
  const counts = new Map<string, number>();
  for (const id of deck) counts.set(id, (counts.get(id) ?? 0) + 1);
  const selected = [...counts]
    .map(([id, count]) => {
      const card = cardMap.get(id);
      return {
        id,
        count,
        cost: card?.cost,
        race: card?.kind === "Minion" ? card.race : undefined,
        name: card ? displayCardText(card.name) : id,
      };
    })
    .sort(
      (a, b) =>
        (a.cost ?? Infinity) - (b.cost ?? Infinity) ||
        a.name.localeCompare(b.name, "zh-CN"),
    );
  return { counts, selected };
}

export function ManaCurve({
  selected,
}: {
  selected: ReturnType<typeof summarizeDeck>["selected"];
}) {
  const curve = Array<number>(8).fill(0);
  let unknown = 0;
  for (const { cost, count } of selected) {
    if (cost === undefined) unknown += count;
    else curve[Math.min(cost, 7)] += count;
  }
  const peak = Math.max(1, ...curve);
  return (
    <>
      {" "}
      <ol className="mana-curve" aria-label="费用曲线">
        {curve.map((count, i) => {
          const label = i === 7 ? "7+" : String(i);
          return (
            <li key={i} aria-label={`${label}费 ${count} 张`}>
              <b>{count}</b>
              <span>
                <i style={{ height: `${(count / peak) * 100}%` }} />
              </span>
              <small>{label}</small>
            </li>
          );
        })}
      </ol>
      {unknown > 0 && <small>另有 {unknown} 张费用未知</small>}
    </>
  );
}
