import type { Action, LegalAction, Selection, Target } from "./types";
export function sameTarget(a: Target | null, b: Target | null) {
  return JSON.stringify(a) === JSON.stringify(b);
}
export function selectedActions(
  legal: LegalAction[],
  selection: Selection | null,
): LegalAction[] {
  if (!selection) return [];
  return legal.filter(({ action: a }) =>
    selection.kind === "card"
      ? a.type === "PlayCard" && a.card === selection.handle
      : selection.kind === "power"
        ? a.type === "UseHeroPower"
        : a.type === "Attack" && sameTarget(a.attacker, selection.attacker),
  );
}
/** Distinct public Choose One branches offered for the current selection. */
export function playChoices(actions: LegalAction[]): string[] {
  const seen: string[] = [];
  for (const { action } of actions) {
    const choice = action.type === "PlayCard" ? (action.choice ?? null) : null;
    if (choice && !seen.includes(choice)) seen.push(choice);
  }
  return seen;
}
export function actionTarget(a: Action): Target | null {
  return a.type === "Attack"
    ? a.defender
    : a.type === "PlayCard" || a.type === "UseHeroPower"
      ? a.target
      : null;
}
export function resultLabel(result: { Winner: "One" | "Two" } | "Draw" | null) {
  return result === "Draw"
    ? "平局"
    : result?.Winner === "One"
      ? "这局打得漂亮"
      : "再来一局";
}
export function newerSnapshot(
  current: { game_id: string; observation: { revision: string } } | null,
  next: { game_id: string; observation: { revision: string } },
) {
  return (
    !current ||
    current.game_id !== next.game_id ||
    BigInt(next.observation.revision) >= BigInt(current.observation.revision)
  );
}
