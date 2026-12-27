import { useState } from "react";
import { description, raceLabel, referenceLabel } from "./cards";
import { displayCardText } from "./cardText";
import type { CardDef } from "./types";
type Tip = { id: string; left: number; top: number };
export function useCardTip() {
  const [tip, setTip] = useState<Tip>();
  function inspect(id: string, row: HTMLElement) {
    const box = row.getBoundingClientRect();
    const list = row
      .closest(".deck-picked,.library-cards")!
      .getBoundingClientRect();
    const pane = row
      .closest(".deck-summary,.library-preview")!
      .getBoundingClientRect();
    setTip({
      id,
      left: Math.max(8, pane.left - 300),
      top: Math.min(window.innerHeight - 235, Math.max(list.top, box.top - 45)),
    });
  }
  return { tip, setTip, inspect };
}
export function CardTip({
  tip,
  cards,
}: {
  tip: Tip;
  cards: Map<string, CardDef>;
}) {
  const c = cards.get(tip.id);
  if (!c) return null;
  return (
    <div
      id="picked-details"
      role="tooltip"
      style={{ left: tip.left, top: tip.top }}
    >
      <strong>
        {c.cost} 费 · {displayCardText(c.name)}
      </strong>
      <div>
        {c.kind === "Minion"
          ? `随从 · 攻击 ${c.attack} / 生命 ${c.health}${c.race ? " · " + raceLabel(c.race) : ""}`
          : c.kind === "Weapon"
            ? `武器 · 攻击 ${c.attack} / 耐久 ${c.durability}`
            : "法术"}
      </div>
      {displayCardText(description(c, (id) => referenceLabel(cards, id)))}
    </div>
  );
}
