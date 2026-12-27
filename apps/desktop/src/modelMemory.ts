import { invoke } from "@tauri-apps/api/core";
import type { Settings } from "./BattleModels";
import type { ModelConfig } from "./ModelSettings";
type Slots = { battle: Settings; deck: ModelConfig };
const saved: Partial<Slots> = {};
export let restoreError = false;
export async function restoreModels() {
  await Promise.all(
    (["battle", "deck"] as const).map(async (slot) => {
      try {
        const value = await invoke("model_preferences", { slot, write: false });
        if (value) Object.assign(saved, { [slot]: value });
      } catch {
        restoreError = true;
      }
    }),
  );
}
export function remembered<K extends keyof Slots>(slot: K) {
  return saved[slot];
}
let pending = Promise.resolve();
export function remember<K extends keyof Slots>(slot: K, value: Slots[K]) {
  saved[slot] = value;
  pending = pending
    .then(() => invoke<void>("model_preferences", { slot, value, write: true }))
    .catch(() => {
      window.dispatchEvent(new Event("model-storage-error"));
    });
  return pending;
}
