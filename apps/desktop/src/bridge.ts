import type { Status, battlePayload } from "./BattleModels";
import { invoke } from "@tauri-apps/api/core";
import type {
  Ack,
  Bootstrap,
  Command,
  Snapshot,
  ReplayFrame,
  PlayerId,
  DeckIssue,
  HeroClass,
  SavedDeckView,
  DeckLibraryInfo,
  DeckLibraryEntry,
  DeckExportReceipt,
  DeckImportReceipt,
} from "./types";
export const bridge = {
  async toggleFullscreen() {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    const win = getCurrentWindow();
    const next = !(await win.isFullscreen());
    await win.setFullscreen(next);
    return next;
  },
  bootstrap: () => invoke<Bootstrap>("bootstrap"),
  start: (
    heroClass: HeroClass,
    releaseId: string,
    deck?: string[],
    opponentClass?: HeroClass | null,
    presetId?: string | null,
    opponentDeck?: string[] | { presets: string[] } | null,
    ai?: ReturnType<typeof battlePayload>,
  ) =>
    invoke<Snapshot>("new_game", {
      heroClass,
      releaseId,
      deck: deck ?? null,
      opponentClass: opponentClass ?? null,
      opponentDeck: opponentDeck ?? null,
      ai: ai ?? null,
      presetId: presetId ?? null,
    }),
  saveDeck: (
    name: string,
    releaseId: string,
    heroClass: HeroClass,
    cards: string[],
  ) =>
    invoke<SavedDeckView[]>("save_deck", {
      name,
      releaseId,
      heroClass,
      cards,
    }),
  updateDeck: (
    id: string,
    name: string,
    releaseId: string,
    heroClass: HeroClass,
    cards: string[],
  ) =>
    invoke<SavedDeckView[]>("update_deck", {
      id,
      name,
      releaseId,
      heroClass,
      cards,
    }),
  listDecks: () => invoke<SavedDeckView[]>("list_saved_decks"),
  deckLibraryInfo: () => invoke<DeckLibraryInfo>("deck_library_info"),
  deduplicateDecks: (directory: string, groups: DeckLibraryEntry["deck"][][]) =>
    invoke<{ backup: DeckExportReceipt; library: DeckLibraryInfo }>(
      "deduplicate_decks",
      { directory, groups },
    ),
  setDeckDirectory: (path: string) =>
    invoke<DeckLibraryInfo>("set_deck_directory", { path }),
  exportDecks: (ids: string[] | null) =>
    invoke<DeckExportReceipt>("export_decks", { ids }),
  importDecks: (path: string) =>
    invoke<DeckImportReceipt>("import_decks", { path }),
  openDeckLibraryDirectory: () => invoke<void>("open_deck_library_directory"),
  deleteDeck: (id: string) =>
    invoke<SavedDeckView[]>("delete_saved_deck", { id }),
  validateDeck: (releaseId: string, heroClass: HeroClass, cards: string[]) =>
    invoke<DeckIssue[]>("validate_deck", { releaseId, heroClass, cards }),
  battleStatus: (gameId: string) =>
    invoke<Status | null>("battle_status", { gameId }),
  duelView: (gameId: string, viewer: PlayerId) =>
    invoke<{
      snapshot: Snapshot;
      notes: { turn: number; model: string; lines: string[] }[];
    }>("duel_view", { gameId, viewer }),
  battleControl: (gameId: string, stop: boolean) =>
    invoke<void>("battle_control", { gameId, stop }),
  snapshot: () => invoke<Snapshot | null>("get_snapshot"),
  submit: (command: Command) => invoke<Ack>("submit_action", { command }),
  save: () => invoke<{ path: string; revision: string }>("save_game"),
  load: (backup = false) => invoke<Snapshot>("load_game", { backup }),
  exportReplay: () =>
    invoke<{ path: string; revision: string }>("export_replay"),
  openReplay: (current = false) =>
    invoke<ReplayFrame>("open_replay", { current }),
  setPaused: (paused: boolean) => invoke<Snapshot>("set_paused", { paused }),
  pollTimer: () => invoke<Snapshot | null>("poll_timer"),
  seekReplay: (position: number, viewer: PlayerId) =>
    invoke<ReplayFrame>("seek_replay", { position, viewer }),
};
