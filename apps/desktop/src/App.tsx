import { MatchRecords } from "./MatchRecordsPanel";
import { started, saveOrigin, resumeOrigin, finishMatch } from "./matchRecords";
import { BattleHistory } from "./BattleHistory";
import { remember, restoreError } from "./modelMemory";
import { Crest, Swords, Lantern } from "./TavernArt";
import "./tavern.css";
import {
  BattleModels,
  ModelProgress,
  battlePayload,
  initialSettings,
  modes,
  type Status as ModelStatus,
} from "./BattleModels";
import { DeckAssistant } from "./DeckAssistant";
import { heroNames as CLASS_NAMES, type Draft } from "./deckChat";
import { useBattleDrag } from "./battleDrag";
import { preferences, rememberMatch, styles, styleOf } from "./playPreferences";
import { CLASS_ICONS } from "./classIcons";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties } from "react";
import { bridge } from "./bridge";
import { ReplayPanel } from "./ReplayPanel";
import { PublicEvidencePanel } from "./PublicEvidencePanel";
import {
  PublicEvidenceStore,
  cardMachineLabel,
  handOccurrences,
} from "./publicEvidence";
import { DeckBuilder } from "./DeckBuilder";
import { DeckLibraryPanel } from "./DeckLibraryPanel";
import { BattleMedia } from "./BattleMedia";
import { groupDecks } from "./deckLibrary";
import { displayCardText } from "./cardText";
import {
  choiceLabel,
  description,
  modelDescription,
  heroPowerCard,
  heroCard,
  keywordChips,
  raceLabel,
  referenceLabel,
} from "./cards";
import { CardWatermark, RaceBadge } from "./CardArt";
import { LiveLog } from "./LogLines";
import { renderLog, turnTally } from "./logText";
import {
  actionTarget,
  newerSnapshot,
  playChoices,
  resultLabel,
  sameTarget,
  selectedActions,
} from "./actions";
import type {
  SavedDeckView,
  Action,
  Bootstrap,
  HeroClass,
  MinionView,
  PlayerId,
  PlayerView,
  Selection,
  Snapshot,
  Target,
  ReplayFrame,
} from "./types";

const activeIds = [
  "classic-4944-classes-v48",
  "naxx-6284-classes-v2",
  "gvg-7234-classes-v1",
];
const POWER_NAMES: Record<HeroClass, string> = {
  Neutral: "英雄技能",
  Druid: "变形",
  Hunter: "稳固射击",
  Mage: "火焰冲击",
  Paladin: "援军",
  Priest: "次级治疗术",
  Rogue: "匕首精通",
  Shaman: "图腾召唤",
  Warlock: "生命分流",
  Warrior: "全副武装！",
};
const HERO_NAMES: Record<HeroClass, string> = {
  Neutral: "旅店老板",
  Druid: "玛法里奥·怒风",
  Hunter: "雷克萨",
  Mage: "吉安娜·普罗德摩尔",
  Paladin: "乌瑟尔·光明使者",
  Priest: "安度因·乌瑞恩",
  Rogue: "瓦莉拉·萨古纳尔",
  Shaman: "萨尔",
  Warlock: "古尔丹",
  Warrior: "加尔鲁什·地狱咆哮",
};
const className = (c: HeroClass) => CLASS_NAMES[c] ?? c;
const errors: Record<string, string> = {
  StaleRevision: "局面已更新，请重新选择操作。",
  WrongGame: "这场对局已变更，请刷新局面。",
  DuplicateConflict: "操作编号冲突，请重新选择。",
  IllegalAction: "当前不能执行这个操作。",
  Finished: "对局已经结束。",
};

export function App() {
  const [boot, setBoot] = useState<Bootstrap | null>(null);
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [heroClass, setHeroClass] = useState<HeroClass>("Mage");
  const [opponentClass, setOpponentClass] = useState<"Random" | HeroClass>(
    "Random",
  );
  const [assistant, setAssistant] = useState(false);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [releaseId, setReleaseId] = useState("classic-4944-classes-v48");
  const [opponentId, setOpponentId] = useState("");
  const [deckOpen, setDeckOpen] = useState(false);
  const [libraryOpen, setLibraryOpen] = useState(false);
  const [setupOpen, setSetupOpen] = useState(false);
  const [opponentPanel, selectOpponent] = useState(false);
  const [historyOpen, showHistory] = useState(false);
  const [pastModel, past] = useState(false);
  useEffect(() => {
    if (restoreError) setError("无法恢复本机模型凭据");
    const warn = () => setError("无法保存本机模型凭据");
    window.addEventListener("model-storage-error", warn);
    return () => window.removeEventListener("model-storage-error", warn);
  }, []);
  const [logOpen, setLogOpen] = useState(true);
  const [preview, setPreview] = useState<{
    id: string;
    left?: boolean;
    silenced?: boolean;
    stats?: string;
    cost?: number;
  } | null>(null);
  const pointerRight = useRef(false);
  const previewTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const previewHideTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [selectedDeckId, setSelectedDeckId] = useState<string | null>(null);
  const [savedDecks, setSavedDecks] = useState<SavedDeckView[]>([]);
  const [deckMode, setDeckMode] = useState<"new" | "edit">("new");
  const [modelStatus, setModelStatus] = useState<ModelStatus | null>(null);
  const [timerEnd, setTimerEnd] = useState<number | null>(null);
  const [timerPaused, setTimerPaused] = useState(false);
  const [clock, setClock] = useState(() => Date.now());
  const release = boot?.releases.find((r) => r.id === releaseId);
  useEffect(() => {
    if (!boot) return;
    setSavedDecks(boot.saved_decks);
    try {
      const saved = localStorage.getItem("olddays.version");
      if (
        saved &&
        saved !== preferences().last?.release &&
        boot.releases.some((r) => r.id === saved && activeIds.includes(saved))
      ) {
        setReleaseId(saved);
        return;
      }
    } catch {
      /* Session only. */
    }
    const last = preferences().last;
    const previous =
      last &&
      boot.saved_decks.find(
        (d) => d.id === last.id && d.release_id === last.release,
      );
    const pool = boot.releases.find((r) => r.id === previous?.release_id);
    if (
      last &&
      previous &&
      pool?.presets.some((p) => p.rules.class === previous.class)
    ) {
      setReleaseId(previous.release_id);
      setHeroClass(previous.class);
      setSelectedDeckId(previous.id);
      setOpponentClass(
        pool.presets.find((p) => p.rules.class === last.opponent)?.rules
          .class ?? "Random",
      );
      setOpponentId(last.opponentId);
      return;
    }
    const initial = boot.saved_decks.find(
      (deck) => deck.release_id === releaseId && deck.class === heroClass,
    );
    if (initial) setSelectedDeckId(initial.id);
  }, [boot]);
  useEffect(() => {
    if (
      savedDecks.some(
        (deck) =>
          deck.id === selectedDeckId &&
          deck.release_id === releaseId &&
          deck.class === heroClass,
      )
    )
      return;
    setSelectedDeckId(
      savedDecks.find(
        (deck) => deck.release_id === releaseId && deck.class === heroClass,
      )?.id ?? null,
    );
  }, [savedDecks, releaseId, heroClass, selectedDeckId]);
  useEffect(() => {
    if (!release) return;
    const classes = release.presets.map((p) => p.rules.class);
    if (!classes.includes(heroClass)) {
      const next = classes[0];
      if (next) setHeroClass(next);
    }
    if (opponentClass !== "Random" && !classes.includes(opponentClass)) {
      setOpponentClass("Random");
    }
  }, [boot, releaseId, heroClass, opponentClass, release]);
  function chooseVersion(id: string) {
    if (id !== releaseId) setOpponentId("");
    setReleaseId(id);
    try {
      localStorage.setItem("olddays.version", id);
    } catch {
      /* Session only. */
    }
  }
  const versions = activeIds.flatMap((id, index) =>
    boot?.releases.some((r) => r.id === id)
      ? [{ id, index, label: ["经典", "纳克萨玛斯", "地精大战侏儒"][index] }]
      : [],
  );
  const preset = release?.presets.find((p) => p.rules.class === heroClass);
  const selectedDeck = savedDecks.find(
    (deck) => deck.id === selectedDeckId && deck.release_id === releaseId,
  );
  const classDecks = useMemo(
    () =>
      groupDecks(
        savedDecks
          .filter(
            (deck) => deck.release_id === releaseId && deck.class === heroClass,
          )
          .map((deck) => ({ deck, usable: true, problem: null })),
        releaseId,
        selectedDeckId,
      ).map((group) => group[0].deck),
    [savedDecks, releaseId, heroClass, selectedDeckId],
  );
  const rivals = useMemo(
    () =>
      savedDecks.filter(
        (d) =>
          d.release_id === releaseId &&
          (opponentClass === "Random" || d.class === opponentClass),
      ),
    [savedDecks, releaseId, opponentClass],
  );
  const rivalChoices = useMemo(
    () =>
      groupDecks(
        rivals.map((deck) => ({ deck, usable: true, problem: null })),
        releaseId,
        opponentId,
      ).map((group) => group[0].deck),
    [rivals, releaseId, opponentId],
  );
  const rival = rivals.find((d) => d.id === opponentId);
  const strategy = styles.find(
    (t) => "style:" + t === opponentId && rivals.some((d) => styleOf(d) === t),
  );
  const opponentName =
    rival?.name ?? (strategy ? "随机" + strategy : "随机卡组");
  const opponentLabel =
    opponentClass === "Random" ? "随机职业" : className(opponentClass);
  const waitingForModel =
    !!snapshot &&
    modelStatus?.waiting_revision === snapshot.observation.revision;
  const secondsLeft =
    waitingForModel && modelStatus?.remaining_ms != null
      ? Math.ceil(modelStatus.remaining_ms / 1000)
      : timerPaused && snapshot
        ? Math.ceil(snapshot.timer.remaining_ms / 1000)
        : timerEnd === null
          ? null
          : Math.max(0, Math.ceil((timerEnd - clock) / 1000));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [replayFrame, setReplayFrame] = useState<ReplayFrame | null>(null);
  const [selection, setSelection] = useState<Selection | null>(null);
  const [target, setTarget] = useState<Target | null>(null);
  const [branch, setBranch] = useState<string | null>(null);
  const [mulligan, setMulligan] = useState<number[]>([]);
  const alive = useRef(true);
  const locked = useRef(false);
  const currentGame = useRef<string | null>(null);

  const [menuOpen, setMenuOpen] = useState(false);
  const [fullscreen, setFullscreen] = useState(false);
  const resizing = useRef(false);
  const toggleFullscreen = useCallback(async () => {
    if (resizing.current) return;
    resizing.current = true;
    setMenuOpen(false);
    try {
      setFullscreen(await bridge.toggleFullscreen());
    } catch {
      setError("无法切换全屏");
    } finally {
      resizing.current = false;
    }
  }, []);
  useEffect(() => {
    const key = (event: KeyboardEvent) => {
      if (event.key !== "F11" || event.ctrlKey || event.metaKey || event.altKey)
        return;
      event.preventDefault();
      if (!event.repeat) void toggleFullscreen();
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  }, [toggleFullscreen]);
  const [evidenceOpen, setEvidenceOpen] = useState(false);
  const [, setEvidenceVersion] = useState(0);
  const menuTrigger = useRef<HTMLButtonElement>(null);
  const evidenceWasOpen = useRef(false);
  const evidence = useRef<PublicEvidenceStore | null>(null);
  const [home, setHome] = useState<"resume" | "keep" | null>(null);
  if (!evidence.current) evidence.current = new PublicEvidenceStore();
  function recordEvidence<T>(
    operation: (store: PublicEvidenceStore) => T,
  ): T | undefined {
    if (!alive.current) return undefined;
    try {
      const result = operation(evidence.current!);
      setEvidenceVersion((v) => v + 1);
      return result;
    } catch {
      evidence.current!.markUnavailable();
      setEvidenceVersion((v) => v + 1);
      return undefined;
    }
  }
  useEffect(() => {
    if (
      snapshot &&
      (!currentGame.current || currentGame.current === snapshot.game_id) &&
      evidence.current!.observe(snapshot)
    )
      setEvidenceVersion((v) => v + 1);
  }, [snapshot]);
  useEffect(() => () => evidence.current!.invalidate(), []);
  useEffect(() => {
    if (evidenceWasOpen.current && !evidenceOpen) menuTrigger.current?.focus();
    evidenceWasOpen.current = evidenceOpen;
  }, [evidenceOpen]);
  async function refreshSavedDecks() {
    try {
      const next = await bridge.listDecks();
      if (alive.current) setSavedDecks(next);
    } catch (e) {
      if (alive.current) setError(`无法刷新卡组库：${String(e)}`);
    }
  }
  const cards = useMemo(
    () =>
      new Map(
        boot?.releases
          .find(
            (r) =>
              r.id === (snapshot?.observation.release.release_id ?? releaseId),
          )
          ?.cards.map((c) => [c.id, c]),
      ),
    [boot, snapshot?.observation.release.release_id, releaseId],
  );
  const logGroups = useMemo(
    () => renderLog(snapshot?.log ?? [], cards, snapshot?.observation.viewer),
    [snapshot?.log, snapshot?.observation.viewer, cards],
  );
  /** Current-turn damage totals, read off the log rather than the snapshot. */
  const tally = useMemo(
    () => turnTally(snapshot?.log ?? [], snapshot?.observation.viewer),
    [snapshot?.log, snapshot?.observation.viewer],
  );
  const receive = useCallback((next: Snapshot) => {
    if (
      !alive.current ||
      (currentGame.current && currentGame.current !== next.game_id)
    )
      return;
    setTimerEnd(Date.now() + next.timer.remaining_ms);
    setTimerPaused(next.timer.paused);
    setSnapshot((previous) =>
      newerSnapshot(previous, next) ? next : previous,
    );
  }, []);
  useEffect(() => {
    const tick = window.setInterval(() => setClock(Date.now()), 250);
    const poll = window.setInterval(() => {
      if (!alive.current) return;
      void bridge
        .pollTimer()
        .then((next) => {
          if (next) receive(next);
        })
        .catch(() => undefined);
    }, 500);
    return () => {
      window.clearInterval(tick);
      window.clearInterval(poll);
    };
  }, [receive]);

  useEffect(() => {
    alive.current = true;
    bridge
      .bootstrap()
      .then((b) => {
        if (alive.current) {
          setBoot(b);
          if (b.deck_library_error) setError(b.deck_library_error);
        }
      })
      .catch((e) => {
        if (alive.current) setError(`无法连接桌面引擎：${String(e)}`);
      });
    bridge
      .snapshot()
      .then((s) => {
        if (s && alive.current && currentGame.current === null) {
          currentGame.current = s.game_id;
          recordEvidence((store) =>
            store.beginSession(s.game_id, s, "bootstrap-snapshot-return"),
          );
          receive(s);
        }
      })
      .catch(() => {});
    const timer = setInterval(() => {
      if (!locked.current)
        bridge
          .snapshot()
          .then((s) => {
            if (s) receive(s);
          })
          .catch(() => {});
    }, 400);
    return () => {
      alive.current = false;
      clearInterval(timer);
    };
  }, [receive]);
  useEffect(() => {
    setSelection(null);
    setTarget(null);
  }, [snapshot?.game_id, snapshot?.observation.revision]);
  useEffect(() => {
    setMulligan([]);
  }, [snapshot?.game_id, snapshot?.observation.phase]);
  useEffect(() => {
    const escape = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setSelection(null);
        setTarget(null);
        setSetupOpen(false);
        if (previewTimer.current) clearTimeout(previewTimer.current);
        if (previewHideTimer.current) clearTimeout(previewHideTimer.current);
        setPreview(null);
      }
    };
    window.addEventListener("keydown", escape);
    return () => window.removeEventListener("keydown", escape);
  }, []);
  useEffect(
    () => () => {
      if (previewTimer.current) clearTimeout(previewTimer.current);
      if (previewHideTimer.current) clearTimeout(previewHideTimer.current);
    },
    [],
  );
  function showPreview(
    id: string,
    silenced = false,
    stats?: string,
    cost?: number,
  ) {
    if (previewTimer.current) clearTimeout(previewTimer.current);
    if (previewHideTimer.current) clearTimeout(previewHideTimer.current);
    previewTimer.current = setTimeout(
      () =>
        setPreview({ id, silenced, stats, cost, left: pointerRight.current }),
      220,
    );
  }
  function hidePreview() {
    if (previewTimer.current) clearTimeout(previewTimer.current);
    if (previewHideTimer.current) clearTimeout(previewHideTimer.current);
    previewHideTimer.current = setTimeout(() => setPreview(null), 90);
  }
  const [settings, configure] = useState(initialSettings);
  const [modelOpen, showModels] = useState(false);
  const spectating = modelStatus?.mode === "duel";
  const gameId = snapshot?.game_id;
  useEffect(() => {
    showHistory(false);
    past(false);
  }, [gameId]);
  useEffect(() => {
    if (!gameId || !bridge.battleStatus) return;
    let live = true;
    let timer: ReturnType<typeof setTimeout>;
    async function poll() {
      if (!live || !gameId) return;
      try {
        const status = await bridge.battleStatus(gameId);
        if (!live || currentGame.current !== gameId) return;
        if (status?.waiting_revision && status.remaining_ms != null) {
          setTimerEnd(Date.now() + status.remaining_ms);
        }
        setModelStatus(status);
        if (!status || snapshot?.observation.phase === "Finished") return;
      } catch {
        /* Preserve spectator restrictions during temporary IPC loss. */
      }
      if (live) timer = setTimeout(poll, 700);
    }
    void poll();
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [gameId, snapshot?.observation.phase]);
  async function modelControl(stop: boolean) {
    if (!gameId || busy) return;
    setBusy(true);
    try {
      await bridge.battleControl(gameId, stop);
      if (stop) {
        setModelStatus(null);
        past(true);
        configure({ ...settings, mode: "classic" });
      } else setModelStatus(await bridge.battleStatus(gameId));
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }
  async function start() {
    if (locked.current) return;
    if (!selectedDeck) {
      setError("请先在「我的卡组」中新建或选择一副卡组。");
      selectOpponent(false);
      setSetupOpen(true);
      return;
    }
    locked.current = true;
    setBusy(true);
    setError("");
    try {
      const config = battlePayload(settings);
      const pool = release?.cards ?? [];
      const names = new Map(pool.map((c) => [c.id, c.name]));
      const ai = config
        ? {
            ...config,
            descriptions: Object.fromEntries(
              pool.map((c) => [
                c.id,
                modelDescription(c, (id) => names.get(id) ?? id),
              ]),
            ),
          }
        : null;
      const next = await bridge.start(
        selectedDeck.class,
        selectedDeck.release_id,
        selectedDeck.cards,
        rival?.class ?? (opponentClass === "Random" ? null : opponentClass),
        null,
        rival?.cards ??
          (strategy
            ? {
                presets: rivals
                  .filter((d) => styleOf(d) === strategy)
                  .map((d) => d.id),
              }
            : null),
        ...(ai ? ([ai] as const) : ([] as const)),
      );
      origin.current = started(
        next,
        selectedDeck.name,
        modes[settings.mode],
        versionLabel(next.observation.release.release_id),
        selectedDeck.cards.map((id) => displayCardText(names.get(id) ?? id)),
      );
      setModelStatus(
        config
          ? {
              mode: config.mode,
              requests: 0,
              limit: config.limit,
              message: "",
              blocked: false,
            }
          : null,
      );
      if (
        !rememberMatch(
          selectedDeck,
          opponentClass,
          rival || strategy ? opponentId : "",
        )
      )
        setNotice("无法保存本次开局偏好");
      currentGame.current = next.game_id;
      recordEvidence((store) =>
        store.beginSession(next.game_id, next, "new-game-return"),
      );
      receive(next);
      setHome(null);
      setSetupOpen(false);
    } catch (e) {
      setError(String(e));
    } finally {
      locked.current = false;
      setBusy(false);
    }
  }
  async function submit(action: Action) {
    if (spectating) return;
    if (!snapshot || locked.current) return;
    if (timerPaused) {
      setError("对局已暂停");
      return;
    }
    locked.current = true;
    setBusy(true);
    setError("");
    const gameId = snapshot.game_id;
    const expectedRevision = snapshot.observation.revision;
    const attempt = recordEvidence((store) =>
      store.beginAttempt(snapshot, action),
    );
    try {
      const ack = await bridge.submit({
        protocol_version: 1,
        game_id: gameId,
        request_id: crypto.randomUUID(),
        expected_revision: expectedRevision,
        action,
      });
      recordEvidence((store) => store.complete(attempt, ack));
      receive(ack.snapshot);
    } catch (e) {
      recordEvidence((store) => store.reject(attempt));
      setError(errors[String(e)] ?? String(e));
      const next = await bridge.snapshot().catch(() => null);
      if (next) receive(next);
    } finally {
      locked.current = false;
      setBusy(false);
    }
  }
  async function switchHome() {
    if (!snapshot || locked.current) return;
    locked.current = true;
    setBusy(true);
    setError("");
    try {
      const pause =
        !home &&
        (snapshot.observation.phase === "Playing" ||
          (!!modelStatus && snapshot.observation.phase === "Mulligan")) &&
        !timerPaused;
      if (pause || home === "resume") {
        receive(await bridge.setPaused(pause));
      }
      setHome(home ? null : pause ? "resume" : "keep");
      setMenuOpen(false);
      setSetupOpen(false);
      setSelection(null);
      setTarget(null);
      setBranch(null);
      if (previewTimer.current) clearTimeout(previewTimer.current);
      setPreview(null);
      setNotice("");
    } catch (e) {
      setError(String(e));
    } finally {
      locked.current = false;
      setBusy(false);
    }
  }
  async function togglePause() {
    if (locked.current) return;
    locked.current = true;
    setBusy(true);
    setError("");
    try {
      receive(await bridge.setPaused(!timerPaused));
    } catch (e) {
      setError(String(e));
    } finally {
      locked.current = false;
      setBusy(false);
    }
  }
  async function fileAction(
    kind: "save" | "load" | "backup" | "replay" | "watch" | "current",
  ) {
    if (locked.current) return;
    locked.current = true;
    setBusy(true);
    setError("");
    setNotice("");
    try {
      if (kind === "watch" || kind === "current") {
        setReplayFrame(await bridge.openReplay(kind === "current"));
      } else if (kind === "load" || kind === "backup") {
        const next = await bridge.load(kind === "backup");
        setModelStatus(null);
        currentGame.current = next.game_id;
        recordEvidence((store) =>
          store.beginSession(
            next.game_id,
            next,
            kind === "backup" ? "backup-return" : "load-return",
          ),
        );
        setHome(null);
        setReleaseId(next.observation.release.release_id);
        receive(next);
        origin.current = null;
        try {
          origin.current = resumeOrigin(
            next,
            kind === "backup",
            versionLabel(next.observation.release.release_id),
          );
          setNotice(kind === "backup" ? "已恢复备份" : "已读档");
        } catch {
          setNotice("已读档，无法关联历史战绩");
        }
      } else {
        const result = await (kind === "save"
          ? bridge.save()
          : bridge.exportReplay());
        setNotice(
          `${kind === "save" ? "已保存" : "已导出全信息回放"}：${result.path}`,
        );
        if (kind === "save" && snapshot) {
          try {
            saveOrigin(snapshot, origin.current, result.revision);
          } catch {
            setNotice("已保存，无法关联历史战绩");
          }
        }
        const latest = await bridge.snapshot();
        if (latest) receive(latest);
      }
    } catch (e) {
      setError(String(e));
    } finally {
      locked.current = false;
      setBusy(false);
    }
  }
  const obs = snapshot?.observation;
  const legal = spectating ? [] : (obs?.legal_actions ?? []);
  const candidates = selectedActions(legal, selection);
  // A Choose One card must be played with exactly one branch. Until the branch
  // is picked no target is offered, and afterwards only that branch's own
  // legal pairs remain: the engine, not this client, decides what is legal.
  const branches = playChoices(candidates);
  const awaitingBranch = branches.length > 0 && branch === null;
  const active = awaitingBranch
    ? []
    : branches.length
      ? candidates.filter(
          (a) => a.action.type === "PlayCard" && a.action.choice === branch,
        )
      : candidates;
  const targets = active
    .map((a) => actionTarget(a.action))
    .filter((t): t is Target => t !== null);
  const targetNeeded = targets.length > 0;
  const placements = active.filter(
    (a) =>
      a.action.type === "PlayCard" &&
      (!targetNeeded || sameTarget(a.action.target, target)),
  );
  const positions = [
    ...new Set(
      placements.flatMap((a) =>
        a.action.type === "PlayCard" && a.action.position !== null
          ? [a.action.position]
          : [],
      ),
    ),
  ];
  const canTarget = (t: Target) =>
    !busy && targets.some((candidate) => sameTarget(candidate, t));
  const textOf = (cardId: string) => {
    const def = cards.get(cardId);
    return def ? description(def, (id) => referenceLabel(cards, id)) : "";
  };
  const titleOf = (cardId: string) => {
    const def = cards.get(cardId);
    if (!def) return undefined;
    const text = textOf(cardId);
    return displayCardText(text ? `${def.name}：${text}` : def.name);
  };
  function select(s: Selection) {
    if (busy) return;
    const options = selectedActions(legal, s);
    if (!options.length) return;
    setTarget(null);
    setBranch(null);
    if (playChoices(options).length) {
      // Ask for the branch first; the engine only ever supplies whole pairs.
      setSelection(s);
      return;
    }
    if (
      options.length === 1 &&
      actionTarget(options[0].action) === null &&
      !(
        options[0].action.type === "PlayCard" &&
        options[0].action.position !== null
      )
    )
      void submit(options[0].action);
    else setSelection(s);
  }
  function chooseTarget(t: Target) {
    if (!canTarget(t)) return;
    const options = active.filter((a) => sameTarget(actionTarget(a.action), t));
    if (options.length === 1) void submit(options[0].action);
    else setTarget(t);
  }
  function chooseBranch(choice: string) {
    if (busy) return;
    setBranch(choice);
    setTarget(null);
    const options = candidates.filter(
      (a) => a.action.type === "PlayCard" && a.action.choice === choice,
    );
    // A branch that needs no target and no placement is complete on its own.
    if (
      options.length === 1 &&
      actionTarget(options[0].action) === null &&
      !(
        options[0].action.type === "PlayCard" &&
        options[0].action.position !== null
      )
    )
      void submit(options[0].action);
  }
  function place(position: number) {
    const option = placements.find(
      (a) => a.action.type === "PlayCard" && a.action.position === position,
    );
    if (option) void submit(option.action);
  }
  const drag = useBattleDrag(
    [snapshot?.game_id, obs?.revision, timerPaused, home, busy].join("/"),
    {
      options: (s) => selectedActions(legal, s),
      begin: (s) => {
        setSelection(s);
        setTarget(null);
        setBranch(null);
        if (previewTimer.current) clearTimeout(previewTimer.current);
        setPreview(null);
      },
      finish: (decision) => {
        if (decision.kind === "pick") {
          setTarget(decision.target);
          return;
        }
        setSelection(null);
        setTarget(null);
        setBranch(null);
        if (decision.kind === "submit") void submit(decision.action);
      },
    },
  );
  function board(p: PlayerId) {
    if (!obs) return null;
    const isMine = p === "One";
    const player = obs.players[isMine ? 0 : 1];
    return (
      <div
        className={`board-row ${isMine ? "mine" : "enemy"}`}
        aria-label={isMine ? "己方战场" : "对方战场"}
      >
        {isMine && positions.includes(0) && (
          <button
            data-nearest={drag.gesture?.position === 0}
            className="insert"
            data-position={0}
            aria-label="放在最左侧"
            onClick={() => place(0)}
          >
            ＋
          </button>
        )}
        {player.board.map((m: MinionView, i) => {
          const text = m.silenced ? "已沉默：卡牌效果无效" : textOf(m.card_id);
          const def = cards.get(m.card_id);
          const badges = m.silenced
            ? ["已沉默"]
            : [
                m.taunt ? "嘲讽" : "",
                m.divine_shield ? "圣盾" : "",
                m.immune_this_turn ? "免疫" : "",
                m.stealth ? "潜行" : "",
                m.windfury ? "风怒" : "",
                m.granted_windfury ? "已授予风怒" : "",
                m.granted_charge || def?.keywords.includes("Charge")
                  ? "冲锋"
                  : "",
                def?.deathrattle?.length ? "亡语" : "",
                m.spell_damage ? `法强 +${m.spell_damage}` : "",
              ].filter(Boolean);
          const status = [
            m.frozen ? "冻结" : "",
            ...(m.temporary_control ?? []).map(
              (layer) =>
                `临时控制 #${layer.sequence}：第${layer.expires_turn}回合结束归还${layer.return_to === obs.viewer ? "己方" : "对方"}`,
            ),
            m.original_owner
              ? `原主：${m.original_owner === obs.viewer ? "己方" : "对方"}`
              : "",
            m.nightmare_casters?.length
              ? `噩梦：${Array.from(new Set(m.nightmare_casters))
                  .map((caster) => (caster === obs.viewer ? "己方" : "对方"))
                  .join("或")}下回合开始消灭`
              : "",
            m.corruption_casters?.length
              ? `腐蚀：${Array.from(new Set(m.corruption_casters))
                  .map((caster) => (caster === obs.viewer ? "己方" : "对方"))
                  .join("或")}下回合开始消灭`
              : "",
            m.expires_this_turn ? "本回合结束消灭" : "",
            m.granted_charge ? "本回合获得冲锋" : "",
            m.ancestral_spirits ? `先祖之魂 ×${m.ancestral_spirits}` : "",
            m.cost_reduction ? `实例减费 ${m.cost_reduction}` : "",
            m.minimum_health_one ? "本回合生命不低于1" : "",
            m.set_max_health === 1 ? "基础生命设为1" : "",
            m.windfury && m.attacks_used ? `已攻击 ${m.attacks_used}/2` : "",
          ]
            .filter(Boolean)
            .join(" · ");
          const attackSelected =
            selection?.kind === "attack" &&
            sameTarget(selection.attacker, { Minion: m.handle });
          const attackReady =
            isMine &&
            !busy &&
            legal.some(
              (a) =>
                a.action.type === "Attack" &&
                sameTarget(a.action.attacker, { Minion: m.handle }),
            );
          return (
            <div
              className="minion-slot"
              key={m.handle}
              onMouseEnter={() =>
                showPreview(m.card_id, m.silenced, `${m.attack}/${m.health}`)
              }
              onMouseLeave={hidePreview}
              onFocusCapture={() =>
                showPreview(m.card_id, m.silenced, `${m.attack}/${m.health}`)
              }
              onBlurCapture={hidePreview}
            >
              <button
                {...drag.bind(
                  { kind: "attack", attacker: { Minion: m.handle } },
                  attackReady && !timerPaused,
                )}
                data-handle={m.handle}
                data-fx-card={m.card_id}
                data-fx-owner={p}
                title={`${displayCardText(m.name)} · ${m.attack}/${m.max_health}${def?.race ? ` · ${raceLabel(def.race)}` : ""}${text ? `\n${text}` : ""}`}
                aria-label={
                  attackReady
                    ? `${displayCardText(m.name)}，${attackSelected ? "已选中，可攻击" : "可攻击"}，攻击 ${m.attack}，生命 ${m.health}`
                    : undefined
                }
                aria-pressed={attackReady ? attackSelected : undefined}
                data-rattle={!!def?.deathrattle?.length}
                className={`card-face minion ${m.stealth ? "stealthed" : ""} ${m.frozen ? "frozen" : ""} ${m.divine_shield ? "divine-shield" : ""} ${m.taunt ? "taunt" : ""} ${attackReady ? "ready" : ""} ${canTarget({ Minion: m.handle }) ? "targetable" : ""} ${attackSelected ? "selected" : ""}`}
                onMouseEnter={() =>
                  showPreview(m.card_id, m.silenced, `${m.attack}/${m.health}`)
                }
                onMouseLeave={hidePreview}
                onFocus={() =>
                  showPreview(m.card_id, m.silenced, `${m.attack}/${m.health}`)
                }
                onBlur={hidePreview}
                disabled={
                  busy || !(canTarget({ Minion: m.handle }) || attackReady)
                }
                onClick={() =>
                  canTarget({ Minion: m.handle })
                    ? chooseTarget({ Minion: m.handle })
                    : select({ kind: "attack", attacker: { Minion: m.handle } })
                }
              >
                <strong>{displayCardText(m.name)}</strong>
                {def?.race && <RaceBadge race={def.race} />}
                <span className="card-art board-art" aria-hidden="true">
                  <CardWatermark kind="Minion" race={def?.race} />
                </span>
                <span className="keys">
                  {badges.slice(0, 3).map((label) => (
                    <span key={label} className="chip">
                      {label}
                    </span>
                  ))}
                  {badges.length > 3 && (
                    <span
                      className="chip more"
                      title={badges.slice(3).join("、")}
                    >
                      +{badges.length - 3}
                    </span>
                  )}
                  {status && (
                    <span className="chip status" title={status}>
                      {status.slice(0, 6)}
                    </span>
                  )}
                </span>
                <span
                  className="corner attack"
                  aria-label={`攻击力 ${m.attack}`}
                >
                  {m.attack}
                </span>
                <span
                  className={`corner health ${m.health < m.max_health ? "hurt" : ""}`}
                  aria-label={`生命值 ${m.health}`}
                >
                  {m.health}
                </span>
              </button>
              {isMine && positions.includes(i + 1) && (
                <button
                  data-nearest={drag.gesture?.position === i + 1}
                  className="insert"
                  data-position={i + 1}
                  aria-label={`放在${displayCardText(m.name)}右侧`}
                  onClick={() => place(i + 1)}
                >
                  ＋
                </button>
              )}
            </div>
          );
        })}
      </div>
    );
  }
  function hero(p: PlayerId, player: PlayerView) {
    const mine = p === "One";
    const currentHero = heroCard(cards, player);
    const heroName = player.hero_card_id
      ? displayCardText(currentHero?.name ?? "未知英雄")
      : HERO_NAMES[player.class];
    const heroIcon = player.hero_card_id
      ? CLASS_ICONS[
          currentHero?.class === "Dream"
            ? "Neutral"
            : (currentHero?.class ?? "Neutral")
        ]
      : CLASS_ICONS[player.class];
    const maxHealth = player.hero_max_health ?? 30;
    const powerDef = heroPowerCard(cards, player);
    const powerName =
      powerDef?.name ??
      (player.hero_power_card_id ? "未知英雄技能" : POWER_NAMES[player.class]);
    const attack =
      mine &&
      legal.some(
        (a) =>
          a.action.type === "Attack" &&
          sameTarget(a.action.attacker, { Hero: p }),
      );
    const targetable = canTarget({ Hero: p });
    const attacking =
      selection?.kind === "attack" &&
      sameTarget(selection.attacker, { Hero: p });
    const handCount = mine ? (obs?.hand.length ?? 0) : player.hand_count;
    const lockedMana = player.overload_locked ?? 0;
    const pendingMana = player.overload_pending ?? 0;
    const overload = (lockedLabel: string, separator: string) =>
      [
        lockedMana > 0 && `${lockedLabel} ${lockedMana}`,
        pendingMana > 0 && `待过载 ${pendingMana}`,
      ]
        .filter(Boolean)
        .join(separator);
    const overloadText = overload("锁定过载", " · ");
    const powerUsable =
      mine && !busy && legal.some((a) => a.action.type === "UseHeroPower");
    const heroAttack =
      obs?.active_player === p
        ? (player.weapon?.attack ?? 0) + (player.hero_attack_bonus ?? 0)
        : 0;
    return (
      <div className={`hero-row ${mine ? "mine" : "enemy"}`}>
        <div className="hero-cluster">
          <span
            className={`hero-stock ${player.deck_count === 0 ? "exhausted" : ""}`}
            aria-label={`牌库 ${player.deck_count}，手牌 ${handCount}`}
          >
            <span className="stock-item">
              <small>牌库</small>
              <b>{player.deck_count}</b>
            </span>
            <span className="stock-item">
              <small>手牌</small>
              <b>{handCount}</b>
            </span>
          </span>
          <div
            className={`hero-plate ${targetable ? "targetable" : ""} ${attacking ? "selected" : ""} ${player.frozen ? "frozen" : ""} ${attack && !targetable && !attacking ? "ready" : ""}`}
          >
            <button
              {...drag.bind(
                { kind: "attack", attacker: { Hero: p } },
                !!attack && !timerPaused && !busy,
              )}
              data-player={p}
              className="hero"
              aria-label={`${mine ? "你" : "对手"}：${heroName}，生命 ${player.health}/${maxHealth}，护甲 ${player.armor}，${obs?.active_player === p ? "本回合攻击力" : "武器攻击"} ${obs?.active_player === p ? heroAttack : (player.weapon?.attack ?? 0)}，法力 ${player.mana}/${player.max_mana}，牌库 ${player.deck_count}，手牌 ${handCount}${attack ? "，可攻击" : ""}`}
              disabled={busy || !(targetable || attack)}
              onClick={() =>
                targetable
                  ? chooseTarget({ Hero: p })
                  : select({ kind: "attack", attacker: { Hero: p } })
              }
            >
              <span className="hero-portrait">
                <span className="hero-emblem" aria-hidden="true">
                  {heroIcon}
                </span>
              </span>
              <span className="hero-identity">
                <strong>{heroName}</strong>
                <small>
                  {player.hero_card_id
                    ? `${raceLabel(player.hero_race ?? undefined)} · 起始职业：`
                    : ""}
                  {className(player.class)} · {mine ? "你" : "对手"}
                </small>
              </span>
              <span className="hero-vitals">
                <span
                  className="vital health"
                  title={`生命值 ${player.health}/${maxHealth}`}
                >
                  ♥{" "}
                  <b>
                    {player.health}
                    <small>/{maxHealth}</small>
                  </b>
                </span>
                {player.armor > 0 && (
                  <span className="vital armor" title="护甲">
                    ⛨ <b>{player.armor}</b>
                  </span>
                )}
                {heroAttack > 0 && (
                  <span
                    className={`vital attack ${attack ? "ready" : ""}`}
                    title="本回合英雄攻击力"
                  >
                    ⚔ <b>{heroAttack}</b>
                  </span>
                )}
              </span>
            </button>
          </div>
          <span
            className="power-slot"
            onMouseEnter={() => powerDef && showPreview(powerDef.id)}
            onMouseLeave={hidePreview}
          >
            <button
              className={`power ${mine && selection?.kind === "power" ? "selected" : ""}`}
              title={powerDef ? titleOf(powerDef.id) : undefined}
              aria-label={`英雄技能：${displayCardText(powerName)}，消耗 ${powerDef?.cost ?? 2} 点法力${mine ? cardMachineLabel(player.hero_power_card_id, 1) : ""}`}
              disabled={!powerUsable}
              onClick={() => mine && select({ kind: "power" })}
            >
              <span className="power-name">{displayCardText(powerName)}</span>
              <span className="power-cost">{powerDef?.cost ?? 2}</span>
            </button>
          </span>
        </div>
        <div className="hero-resources">
          <span
            className="hero-mana"
            title={[`${player.mana} / ${player.max_mana} 法力`, overloadText]
              .filter(Boolean)
              .join(" · ")}
          >
            <span className="resource-label">法力</span>
            <b className="mana-count">
              {player.mana}
              <i>/{player.max_mana}</i>
            </b>
            <span className="mana-gems" aria-hidden="true">
              {Array.from({ length: player.max_mana }, (_, i) => (
                <span
                  key={i}
                  className={`mana-gem ${i >= player.max_mana - lockedMana ? "locked" : i < player.mana ? "filled" : "spent"}`}
                />
              ))}
            </span>
          </span>
          {overloadText && (
            <span
              className="overload-readout"
              aria-label={`${mine ? "己方" : "对方"}过载：${overload("锁定", "，")}`}
            >
              {overloadText}
            </span>
          )}
          {player.weapon && (
            <button
              className="weapon-readout"
              title={titleOf(player.weapon.card_id)}
              aria-label={`武器：攻击 ${player.weapon.attack}，耐久 ${player.weapon.durability}；点击查看详情`}
              onMouseEnter={() => showPreview(player.weapon!.card_id)}
              onMouseLeave={hidePreview}
              onFocus={() => showPreview(player.weapon!.card_id)}
              onBlur={hidePreview}
              onContextMenu={(event) => event.preventDefault()}
            >
              武器 ⚔ {player.weapon.attack} / ◈ {player.weapon.durability}
            </button>
          )}
        </div>
        <div
          className="status-row"
          aria-label={mine ? "己方持续状态" : "对方持续状态"}
        >
          {player.secrets?.map((secret) => (
            <span
              key={secret.play_order}
              className="status-chip secret-chip"
              title={secret.card_id ? titleOf(secret.card_id) : "未知奥秘"}
            >
              ◇{" "}
              {secret.card_id
                ? displayCardText(cards.get(secret.card_id)?.name ?? "奥秘")
                : "奥秘 ？"}
            </span>
          ))}
          {player.spell_damage > 0 && (
            <span className="status-chip" title="你的法术伤害提高">
              ✦ 法强 +{player.spell_damage}
            </span>
          )}
          {(player.hero_attack_bonus ?? 0) > 0 && (
            <span className="status-chip" title="本回合英雄获得的攻击力">
              ⚔ 攻击 +{player.hero_attack_bonus}
            </span>
          )}
          {player.frozen && (
            <span
              className="status-chip frozen-label"
              title="冻结：本回合无法攻击"
            >
              ❄ 冻结
            </span>
          )}
          {player.immune && (
            <span
              className="status-chip immune-label"
              title="本回合不会受到伤害"
            >
              ✧ 免疫
            </span>
          )}
          {player.commanding_shout && (
            <span
              className="status-chip"
              title="本回合随从生命值不会降至 1 以下"
            >
              ⛨ 命令怒吼
            </span>
          )}
          {player.spells_free_this_turn && (
            <span className="status-chip" title="本回合法术费用为（0）">
              ✦ 法术免费
            </span>
          )}
          {player.spells_free_next_turn && (
            <span className="status-chip" title="下回合法术费用为（0）">
              ✦ 下回合免费
            </span>
          )}
          {player.next_secret_free && (
            <span className="status-chip" title="本回合下一张奥秘费用为（0）">
              ◇ 下个奥秘免费
            </span>
          )}
          {player.deck_count === 0 && (
            <span
              className="status-chip fatigue-label"
              title="牌库已空，抽牌时受到伤害"
            >
              下次疲劳 {player.fatigue + 1}
            </span>
          )}
        </div>
      </div>
    );
  }
  const [recordsOpen, showRecords] = useState(false);
  const origin = useRef<ReturnType<typeof started> | null>(null);
  const versionLabel = (id: string) =>
    versions.find((v) => v.id === id)?.label ?? id;
  useEffect(() => {
    if (
      !snapshot ||
      snapshot.observation.phase !== "Finished" ||
      !origin.current
    )
      return;
    const [one, two] = snapshot.observation.players;
    try {
      finishMatch(
        snapshot,
        origin.current,
        className(one.class),
        className(two.class),
      );
      if (origin.current.session === snapshot.game_id) origin.current = null;
    } catch {
      setNotice("无法保存历史战绩");
    }
  }, [snapshot]);
  const continuing = !!home && snapshot?.observation.phase !== "Finished";

  const activeRequest =
    modelStatus?.live &&
    !modelStatus.blocked &&
    modelStatus.live.revision === obs?.revision
      ? modelStatus.live
      : null;
  const turnClock = obs?.phase === "Playing" && (
    <button
      type="button"
      className="turn-timer"
      data-paused={timerPaused}
      disabled={busy}
      title={timerPaused ? "点击计时继续" : "点击计时暂停"}
      aria-label={timerPaused ? "点击计时继续" : "点击计时暂停"}
      aria-describedby="turn-countdown"
      onClick={() => void togglePause()}
    >
      {activeRequest && <ModelProgress live={activeRequest} />}
      <span id="turn-countdown" role="timer" aria-live="off">
        {timerPaused
          ? "已暂停 · 剩余"
          : activeRequest
            ? "回合剩余"
            : waitingForModel
              ? "等待模型 · 剩余"
              : "本回合"}{" "}
        {secondsLeft ?? "—"} 秒
      </span>
    </button>
  );
  return (
    <div
      className="app-shell"
      onContextMenuCapture={(event) => {
        if (!selection) return;
        event.preventDefault();
        setSelection(null);
        setTarget(null);
        setBranch(null);
        hidePreview();
      }}
    >
      <header className="topbar">
        <div className="header-start">
          <div className="brand">
            <span className="brand-mark">♜</span>
            <div>
              <h1>旧日酒馆</h1>
            </div>
          </div>
          <nav className="file-toolbar" aria-label="对局操作">
            {snapshot && !home && (
              <button
                type="button"
                className="home-button"
                disabled={
                  busy ||
                  (!modelStatus &&
                    obs?.phase === "Playing" &&
                    obs.active_player === "Two")
                }
                onClick={() => void switchHome()}
              >
                回到首页
              </button>
            )}
            <div
              className="battle-menu"
              onKeyDown={(event) => {
                if (event.key === "Escape") {
                  setMenuOpen(false);
                  menuTrigger.current?.focus();
                }
              }}
            >
              <button
                ref={menuTrigger}
                className="battle-menu-toggle"
                type="button"
                aria-expanded={menuOpen}
                aria-controls="battle-menu-items"
                onClick={() => setMenuOpen((open) => !open)}
              >
                对局菜单
              </button>
              {menuOpen && (
                <div
                  className="battle-menu-items"
                  id="battle-menu-items"
                  role="group"
                  aria-label="对局菜单操作"
                >
                  <button
                    type="button"
                    aria-keyshortcuts="F11"
                    onClick={() => void toggleFullscreen()}
                  >
                    {fullscreen ? "退出全屏" : "全屏"} · F11
                  </button>
                  <button
                    disabled={busy || !snapshot}
                    onClick={() => void fileAction("save")}
                  >
                    保存对局
                  </button>
                  <button
                    disabled={busy || !boot}
                    onClick={() => void fileAction("load")}
                  >
                    读取存档
                  </button>
                  <button
                    disabled={busy || !boot}
                    onClick={() => void fileAction("backup")}
                  >
                    恢复上一份
                  </button>
                  <button
                    disabled={busy || !snapshot}
                    onClick={() => void fileAction("replay")}
                  >
                    导出回放
                  </button>
                  <button
                    disabled={busy || !boot}
                    onClick={() => void fileAction("watch")}
                  >
                    观看回放
                  </button>
                  <button
                    type="button"
                    disabled={!snapshot}
                    onClick={() => {
                      setMenuOpen(false);
                      setEvidenceOpen(true);
                    }}
                  >
                    查看己方公开状态
                  </button>
                </div>
              )}
            </div>
          </nav>
        </div>
        <div className="header-actions">
          <span className="file-notice" aria-live="polite" title={notice}>
            {notice}
          </span>
          {(!snapshot || home) && (
            <button onClick={() => showRecords(true)}>历史战绩</button>
          )}
          <BattleMedia
            players={obs?.players}
            seconds={
              obs?.phase === "Playing" && obs.active_player === obs.viewer
                ? secondsLeft
                : null
            }
            gameId={snapshot?.game_id}
            log={snapshot?.log}
            viewer={obs?.viewer}
            paused={
              !!home ||
              timerPaused ||
              !!replayFrame ||
              obs?.phase === "Finished"
            }
            cards={cards}
          />
          <button
            disabled={busy || deckOpen}
            title={deckOpen ? "请先保存或关闭正在编辑的卡组" : undefined}
            onClick={() => setLibraryOpen(true)}
          >
            卡组库
          </button>
          {gameId &&
            !home &&
            obs?.phase !== "Finished" &&
            (modelStatus || pastModel) && (
              <button onClick={() => showHistory(true)}>模型对话</button>
            )}
        </div>
      </header>
      {recordsOpen && <MatchRecords close={() => showRecords(false)} />}
      {gameId && historyOpen && (
        <BattleHistory
          gameId={gameId}
          finished={obs?.phase === "Finished"}
          close={() => showHistory(false)}
        />
      )}
      {modelOpen && (
        <BattleModels
          value={settings}
          close={() => showModels(false)}
          save={(next) => {
            void remember("battle", next);
            configure(next);
            showModels(false);
          }}
        />
      )}
      {setupOpen && (
        <div className="setup-scrim" onClick={() => setSetupOpen(false)} />
      )}
      <div
        id="setup-panel"
        className={`setup-bar ${setupOpen ? "open" : ""}`}
        role="group"
        aria-label={opponentPanel ? "对手卡组" : "我的卡组"}
        data-side={opponentPanel ? "opponent" : "mine"}
        aria-hidden={!setupOpen}
      >
        <label className="field">
          <span>开局职业</span>
          <select
            id="hero-class"
            value={heroClass}
            onChange={(e) => setHeroClass(e.target.value as HeroClass)}
          >
            {(release?.presets ?? []).map((p) => (
              <option key={p.rules.class} value={p.rules.class}>
                {className(p.rules.class)}
              </option>
            ))}
          </select>
        </label>
        <label className="field">
          <span>对手职业</span>
          <select
            id="opponent-class"
            value={opponentClass}
            onChange={(e) => {
              setOpponentId("");
              setOpponentClass(e.target.value as "Random" | HeroClass);
            }}
          >
            <option value="Random">随机（AI 自选）</option>
            {(release?.presets ?? []).map((p) => (
              <option key={p.rules.class} value={p.rules.class}>
                {className(p.rules.class)}
              </option>
            ))}
          </select>
        </label>
        <label className="field deck-field">
          <span>我的卡组</span>
          <select
            id="deck-preset"
            value={selectedDeckId ?? ""}
            disabled={!boot || busy}
            onChange={(e) => setSelectedDeckId(e.target.value || null)}
          >
            {!classDecks.length && (
              <option value="">还没有卡组，先新建一副</option>
            )}
            {classDecks.map((deck) => (
              <option key={deck.id} value={deck.id}>
                {deck.name}
              </option>
            ))}
          </select>
        </label>
        <label className="field deck-field">
          <span>对手卡组</span>
          <select
            id="opponent-deck"
            value={strategy || rival ? opponentId : ""}
            disabled={busy}
            onChange={(e) => {
              const id = e.target.value;
              setOpponentId(id);
              const deck = rivals.find((d) => d.id === id);
              if (deck) setOpponentClass(deck.class);
            }}
          >
            <option value="">随机预设</option>
            <optgroup label="按流派随机">
              {styles
                .filter((t) => rivals.some((d) => styleOf(d) === t))
                .map((t) => (
                  <option key={t} value={"style:" + t}>
                    随机 · {t}
                  </option>
                ))}
            </optgroup>
            <optgroup label="指定卡组">
              {rivalChoices.map((d) => (
                <option key={d.id} value={d.id}>
                  {className(d.class)} · {d.name}
                </option>
              ))}
            </optgroup>
          </select>
        </label>
        <button
          className="deck-edit"
          disabled={!preset || busy || !selectedDeck}
          onClick={() => {
            setDeckMode("edit");
            setDeckOpen(true);
          }}
        >
          编辑当前卡组
        </button>
        <button
          className="deck-new"
          disabled={!preset || busy}
          onClick={() => {
            setDeckMode("new");
            setDeckOpen(true);
          }}
        >
          新建卡组
        </button>
        <button
          disabled={busy || !release || deckOpen}
          onClick={() => setAssistant(true)}
        >
          智能组牌
        </button>
        <button
          onClick={() => {
            setSetupOpen(false);
            setLibraryOpen(true);
          }}
        >
          管理卡组
        </button>{" "}
        <button
          className="primary confirm-deck"
          onClick={() => setSetupOpen(false)}
        >
          完成选择
        </button>
      </div>
      {error && (
        <div className="error" role="alert">
          {error}
          <button onClick={() => setError("")} aria-label="关闭错误提示">
            ×
          </button>
        </div>
      )}
      {evidenceOpen && (
        <PublicEvidencePanel
          view={evidence.current!.view()}
          onPin={() => recordEvidence((store) => store.pin())}
          onClose={() => setEvidenceOpen(false)}
        />
      )}
      {replayFrame && (
        <ReplayPanel
          initial={replayFrame}
          cards={cards}
          onClose={() => setReplayFrame(null)}
        />
      )}
      {assistant && release && (
        <DeckAssistant
          pool={release}
          decks={savedDecks}
          hero={heroClass}
          close={() => setAssistant(false)}
          useDraft={(next) => {
            setDraft(next);
            setHeroClass(next.hero);
            setDeckMode("new");
            setAssistant(false);
            setDeckOpen(true);
          }}
        />
      )}
      {libraryOpen && (
        <DeckLibraryPanel
          releases={boot?.releases}
          currentRelease={releaseId}
          selectedId={selectedDeckId}
          onBuild={
            release
              ? () => {
                  setLibraryOpen(false);
                  setAssistant(true);
                }
              : undefined
          }
          onClose={() => setLibraryOpen(false)}
          onChanged={() => void refreshSavedDecks()}
          onSelectDeck={(deck, mode) => {
            if (deckOpen) {
              setError("请先保存或关闭正在编辑的卡组，再选择卡组。");
              return;
            }
            setSavedDecks((current) => [
              ...current.filter((item) => item.id !== deck.id),
              deck,
            ]);
            chooseVersion(deck.release_id);
            setHeroClass(deck.class);
            setSelectedDeckId(deck.id);
            setLibraryOpen(false);
            setSetupOpen(false);
            if (mode) {
              setDeckMode(mode);
              setDeckOpen(true);
            }
          }}
        />
      )}
      {deckOpen && release && preset && (
        <DeckBuilder
          releaseId={releaseId}
          releaseName={release.name}
          heroClass={heroClass}
          rules={preset.rules}
          cards={release.cards}
          initial={
            deckMode === "new"
              ? (draft?.cards ?? preset.cards)
              : (selectedDeck?.cards ?? [])
          }
          initialName={
            draft?.name ??
            (deckMode === "edit" ? (selectedDeck?.name ?? "") : "")
          }
          mode={deckMode}
          deckId={deckMode === "edit" ? (selectedDeck?.id ?? null) : null}
          existingIds={savedDecks.map((deck) => deck.id)}
          onSaved={(decks, saved) => {
            setSavedDecks(decks);
            setSelectedDeckId(saved.id);
            setDraft(null);
            setDeckOpen(false);
            setSetupOpen(false);
            window.dispatchEvent(new Event("deck-saved"));
            setNotice(`已保存「${saved.name}」`);
          }}
          onClose={() => {
            setDeckOpen(false);
            setDraft(null);
          }}
        />
      )}
      {!snapshot || home ? (
        <main className="tavern" aria-label="酒馆首页">
          <div className="tavern-frame" aria-hidden="true">
            <Lantern />
            <Lantern />
          </div>
          <div className="tavern-center">
            <div className="tavern-heading">
              <i />
              <h2>旧日酒馆</h2>
              <i />
            </div>
            <div role="group" aria-label="游戏版本" className="tavern-versions">
              {versions.map(({ id, label, index }) => (
                <button
                  type="button"
                  key={id}
                  data-version={id}
                  data-edition={index}
                  aria-current={releaseId === id ? "true" : undefined}
                  aria-label={label}
                  disabled={busy || deckOpen}
                  onClick={() => chooseVersion(id)}
                >
                  <Crest index={index} />
                  <span>{label}</span>
                </button>
              ))}
            </div>
            {release && !activeIds.includes(releaseId) && (
              <div className="legacy-edition">历史版本 · {release.name}</div>
            )}
            <div className="tavern-pair">
              <button
                type="button"
                disabled={busy}
                onClick={() => {
                  selectOpponent(false);
                  setSetupOpen(true);
                }}
                aria-label="选择我的卡组"
              >
                <i aria-hidden="true">{CLASS_ICONS[heroClass]}</i>
                <span>
                  <small>我方 · {className(heroClass)}</small>
                  <strong title={selectedDeck?.name}>
                    {selectedDeck?.name ?? "选择卡组"}
                  </strong>
                </span>
                <b aria-hidden="true">›</b>
              </button>
              <Swords />
              <button
                type="button"
                disabled={busy}
                onClick={() => {
                  selectOpponent(true);
                  setSetupOpen(true);
                }}
                aria-label="选择对手卡组"
              >
                <i aria-hidden="true">
                  {opponentClass === "Random"
                    ? "?"
                    : CLASS_ICONS[opponentClass]}
                </i>
                <span>
                  <small>对手 · {opponentLabel}</small>
                  <strong title={opponentName}>{opponentName}</strong>
                </span>
                <b aria-hidden="true">›</b>
              </button>
            </div>
            <button
              className="tavern-mode"
              disabled={busy}
              onClick={() => showModels(true)}
            >
              对战模式 <strong>{modes[settings.mode]}</strong>
              <span aria-hidden="true">⌄</span>
            </button>
            {continuing ? (
              <div className="tavern-resume">
                <button
                  className="tavern-play"
                  disabled={busy}
                  onClick={() => void switchHome()}
                >
                  继续对局
                </button>
                <button
                  className="tavern-link"
                  onClick={() => void start()}
                  disabled={busy}
                >
                  开始新对局
                </button>
              </div>
            ) : (
              <>
                <button
                  aria-label="首页开始对局"
                  className="tavern-play"
                  onClick={() => void start()}
                  disabled={!boot || busy}
                >
                  {busy ? "准备中…" : boot ? "开始对局" : "载入中…"}
                </button>
                {home && (
                  <button
                    className="tavern-link"
                    onClick={() => void switchHome()}
                    disabled={busy}
                  >
                    查看上局
                  </button>
                )}
              </>
            )}
          </div>
        </main>
      ) : (
        <main className={`game-layout ${logOpen ? "log-open" : "log-closed"}`}>
          <section
            className={`table${drag.gesture ? " dragging" : ""}${targetNeeded && !target ? " targeting" : ""}`}
            onPointerMove={(ev) => {
              const r = ev.currentTarget.getBoundingClientRect();
              pointerRight.current = ev.clientX > r.left + r.width / 2;
            }}
            data-game-id={snapshot.game_id}
            data-revision={obs!.revision}
            aria-label="对战牌桌"
          >
            {modelStatus?.blocked && obs!.phase !== "Finished" && (
              <div className="model-blocked" role="alert">
                <strong>{modelStatus.message}</strong>
                <button onClick={() => showHistory(true)}>查看记录</button>
                {(!modelStatus.limit ||
                  modelStatus.requests < modelStatus.limit) && (
                  <button
                    disabled={busy}
                    onClick={() => void modelControl(false)}
                  >
                    重试
                  </button>
                )}
                <button disabled={busy} onClick={() => void modelControl(true)}>
                  {spectating ? "接管对局" : "切回传统 AI"}
                </button>
              </div>
            )}
            {timerPaused &&
              !modelStatus?.blocked &&
              obs!.phase === "Playing" && (
                <div
                  className="pause-overlay"
                  role="dialog"
                  aria-label="对局已暂停"
                >
                  <div>
                    <span className="pause-icon">⏸</span>
                    <h2>暂停中</h2>
                    {turnClock}

                    <button
                      className="primary"
                      disabled={busy}
                      onClick={() => void togglePause()}
                    >
                      继续对局
                    </button>
                  </div>
                </div>
              )}
            <div
              className="opponent-hand"
              aria-label={`对方手牌 ${obs!.players[1].hand_count} 张`}
            >
              {Array.from({ length: obs!.players[1].hand_count }, (_, i) => (
                <span className="card-back" key={i}>
                  ✦
                </span>
              ))}
            </div>
            {hero("Two", obs!.players[1])}
            {board("Two")}
            <div className={awaitingBranch ? "turn-bar choosing" : "turn-bar"}>
              <div className="turn-info">
                <span>第 {obs!.turn} 回合</span>
              </div>
              {obs!.phase === "Mulligan" && activeRequest && (
                <ModelProgress live={activeRequest} />
              )}
              {!timerPaused && turnClock}
              <div className="turn-actions">
                {awaitingBranch && (
                  <div
                    className="branch-pick"
                    role="group"
                    aria-label="抉择分支"
                  >
                    {branches.map((choice) => (
                      <button
                        key={choice}
                        className="quiet"
                        disabled={busy}
                        title={choiceLabel(choice)}
                        onClick={() => chooseBranch(choice)}
                      >
                        {choiceLabel(choice)}
                      </button>
                    ))}
                  </div>
                )}
                {selection && (
                  <button
                    className="quiet"
                    onClick={() => {
                      setSelection(null);
                      setTarget(null);
                      setBranch(null);
                    }}
                  >
                    取消选择
                  </button>
                )}
                {spectating ? (
                  <span>内战观战</span>
                ) : awaitingBranch ? null : obs!.phase === "Mulligan" ? (
                  <button
                    className="primary"
                    disabled={
                      busy || !legal.some((a) => a.action.type === "Mulligan")
                    }
                    onClick={() => {
                      const match = legal.find(
                        (a) =>
                          a.action.type === "Mulligan" &&
                          JSON.stringify(a.action.cards) ===
                            JSON.stringify(mulligan),
                      );
                      if (match) void submit(match.action);
                    }}
                  >
                    确认换牌{mulligan.length ? ` (${mulligan.length})` : ""}
                  </button>
                ) : (
                  <button
                    className="end-turn"
                    disabled={
                      busy || !legal.some((a) => a.action.type === "EndTurn")
                    }
                    onClick={() => void submit({ type: "EndTurn" })}
                  >
                    {obs!.phase === "Finished"
                      ? "对局结束"
                      : obs!.active_player === "Two"
                        ? "对手回合"
                        : "结束回合"}
                  </button>
                )}
              </div>
            </div>
            {!spectating && !!obs!.tracking_candidates?.length && (
              <div className="tracking-choice" aria-label="追踪术私有选牌">
                <strong>追踪术：选择一张加入手牌（其余弃掉）</strong>
                {obs!.tracking_candidates.map((candidate) => {
                  const action = legal.find(
                    (item) =>
                      item.action.type === "ChooseTracking" &&
                      item.action.card === candidate.handle,
                  );
                  return (
                    <button
                      key={candidate.handle}
                      disabled={busy || !action}
                      title={titleOf(candidate.card_id)}
                      onClick={() => {
                        if (action) void submit(action.action);
                      }}
                    >
                      {displayCardText(candidate.name)} · {candidate.cost}费
                    </button>
                  );
                })}
              </div>
            )}
            {board("One")}
            {hero("One", obs!.players[0])}
            <div
              className="hand"
              aria-label="你的手牌"
              style={
                { "--cards": Math.max(1, obs!.hand.length) } as CSSProperties
              }
            >
              {obs!.hand.map((c, index) => {
                const base = cards.get(c.card_id);
                const bonus = obs!.hand_attack_bonuses?.find(
                  ([handle]) => handle === c.handle,
                )?.[1];
                const def =
                  base && bonus
                    ? { ...base, attack: base.attack + bonus }
                    : base;
                const chips = keywordChips(def);
                const selected =
                  selection?.kind === "card" && selection.handle === c.handle;
                const replacing =
                  obs!.phase === "Mulligan" && mulligan.includes(c.handle);
                const playable = legal.some(
                  (a) =>
                    a.action.type === "PlayCard" && a.action.card === c.handle,
                );
                return (
                  <span
                    className="hand-slot"
                    key={c.handle}
                    tabIndex={
                      busy || (obs!.phase !== "Mulligan" && !playable)
                        ? 0
                        : undefined
                    }
                    onMouseEnter={() =>
                      showPreview(
                        c.card_id,
                        false,
                        def?.kind === "Minion"
                          ? `${def.attack}/${def.health}`
                          : undefined,
                        c.cost,
                      )
                    }
                    onMouseLeave={hidePreview}
                    onFocusCapture={() =>
                      showPreview(
                        c.card_id,
                        false,
                        def?.kind === "Minion"
                          ? `${def.attack}/${def.health}`
                          : undefined,
                        c.cost,
                      )
                    }
                    onBlurCapture={hidePreview}
                    onContextMenu={(event) => event.preventDefault()}
                  >
                    <button
                      {...drag.bind(
                        { kind: "card", handle: c.handle },
                        playable &&
                          !timerPaused &&
                          !busy &&
                          obs!.phase === "Playing",
                      )}
                      data-handle={c.handle}
                      data-fx-card={c.card_id}
                      aria-label={`${displayCardText(c.name)}，${c.cost}费，${def?.kind === "Minion" ? `随从，攻击力 ${def.attack}，生命值 ${def.health}` : def?.kind === "Weapon" ? `武器，攻击力 ${def.attack}，耐久度 ${def.durability}` : "法术"}${cardMachineLabel(c.card_id, handOccurrences(obs!.hand)[index])}`}
                      aria-pressed={
                        obs!.phase === "Mulligan" ? replacing : selected
                      }
                      className={`card-face hand-card ${selected ? "selected" : ""} ${playable ? "playable" : ""} ${replacing ? "replacing" : ""}`}
                      title={displayCardText(c.name)}
                      onMouseEnter={() =>
                        showPreview(
                          c.card_id,
                          false,
                          def?.kind === "Minion"
                            ? `${def.attack}/${def.health}`
                            : undefined,
                          c.cost,
                        )
                      }
                      onMouseLeave={hidePreview}
                      onFocus={() =>
                        showPreview(
                          c.card_id,
                          false,
                          def?.kind === "Minion"
                            ? `${def.attack}/${def.health}`
                            : undefined,
                          c.cost,
                        )
                      }
                      onBlur={hidePreview}
                      disabled={
                        busy ||
                        !(obs!.phase === "Mulligan"
                          ? legal.some((a) => a.action.type === "Mulligan")
                          : playable)
                      }
                      onClick={() =>
                        obs!.phase === "Mulligan"
                          ? setMulligan((old) =>
                              obs!.hand
                                .filter((h) =>
                                  h.handle === c.handle
                                    ? !old.includes(h.handle)
                                    : old.includes(h.handle),
                                )
                                .map((h) => h.handle),
                            )
                          : select({ kind: "card", handle: c.handle })
                      }
                    >
                      <span
                        className={`cost ${def && c.cost < def.cost ? "reduced-cost" : ""} ${def && c.cost > def.cost ? "increased-cost" : ""}`}
                        title={
                          def && c.cost !== def.cost
                            ? `原始费用 ${def.cost}，当前费用 ${c.cost}${c.cost > def.cost ? "（有提高费用的效果）" : ""}`
                            : undefined
                        }
                      >
                        {c.cost}
                      </span>
                      <strong>{displayCardText(c.name)}</strong>
                      {!!c.cost_reduction && (
                        <span className="instance-reduction">
                          实例减费 {c.cost_reduction}
                        </span>
                      )}
                      <span className="card-art" aria-hidden="true">
                        <CardWatermark
                          kind={def?.kind ?? "Minion"}
                          race={def?.race}
                        />
                      </span>
                      <span className="keys">
                        {chips.slice(0, 3).map((label) => (
                          <span key={label} className="chip">
                            {label}
                          </span>
                        ))}
                        {chips.length > 3 && (
                          <span
                            className="chip more"
                            title={chips.slice(3).join("、")}
                          >
                            +{chips.length - 3}
                          </span>
                        )}
                      </span>
                      {def?.kind === "Minion" ? (
                        <>
                          <span
                            className="corner attack"
                            title={`攻击力 ${def.attack}`}
                            aria-label={`攻击力 ${def.attack}`}
                          >
                            {def.attack}
                          </span>
                          <span
                            className="corner health"
                            title={`生命值 ${def.health}`}
                            aria-label={`生命值 ${def.health}`}
                          >
                            {def.health}
                          </span>
                        </>
                      ) : def?.kind === "Weapon" ? (
                        <>
                          <span
                            className="corner attack"
                            title={`攻击力 ${def.attack}`}
                            aria-label={`攻击力 ${def.attack}`}
                          >
                            {def.attack}
                          </span>
                          <span
                            className="corner durability"
                            title={`耐久度 ${def.durability}`}
                            aria-label={`耐久度 ${def.durability}`}
                          >
                            {def.durability}
                          </span>
                        </>
                      ) : (
                        <span className="card-kind">法术</span>
                      )}
                      {def?.kind === "Minion" && def.race && (
                        <RaceBadge race={def.race} />
                      )}
                    </button>
                    {replacing && <span className="replace-tag">换出</span>}
                  </span>
                );
              })}
            </div>
            {obs!.phase === "Finished" && (
              <div
                className="result-overlay"
                role="dialog"
                aria-label="对局结果"
              >
                <div>
                  <span className="result-icon">
                    {obs!.outcome !== "Draw" && obs!.outcome?.Winner === "One"
                      ? "♛"
                      : "♜"}
                  </span>
                  <h2>
                    {spectating
                      ? obs!.outcome === "Draw"
                        ? "平局"
                        : obs!.outcome?.Winner === "One"
                          ? "我方模型获胜"
                          : "对方模型获胜"
                      : resultLabel(obs!.outcome)}
                  </h2>
                  <button
                    className="primary"
                    onClick={() => void start()}
                    disabled={busy}
                  >
                    再来一局
                  </button>
                  <div className="result-actions">
                    {(modelStatus || pastModel) && (
                      <button onClick={() => showHistory(true)}>
                        模型对话
                      </button>
                    )}

                    <button
                      disabled={busy}
                      onClick={() => setLibraryOpen(true)}
                    >
                      更换卡组
                    </button>
                    <button
                      disabled={busy}
                      onClick={() => void fileAction("current")}
                    >
                      查看回放
                    </button>
                    <button disabled={busy} onClick={() => void switchHome()}>
                      返回首页
                    </button>
                  </div>
                </div>
              </div>
            )}
          </section>
          <button
            className="log-toggle"
            aria-expanded={logOpen}
            aria-controls="battle-log"
            onClick={() => setLogOpen((open) => !open)}
            title={logOpen ? "收起对局记录" : "展开对局记录"}
          >
            {logOpen ? "›" : "‹"}
            <span>对局记录</span>
          </button>
          <aside
            id="battle-log"
            className={`sidebar ${logOpen ? "open" : ""}`}
            aria-hidden={!logOpen}
          >
            <div className="aside-heading">
              <h2>对局记录</h2>
              <button
                className="quiet"
                onClick={() => setLogOpen(false)}
                aria-label="收起对局记录"
              >
                ×
              </button>
            </div>

            <p className="turn-tally" data-testid="turn-tally">
              <span>
                {tally.turn === undefined ? "本回合" : `第 ${tally.turn} 回合`}
              </span>
              <span>
                造成 <b className="tone-damage">{tally.dealt}</b> / 承受{" "}
                <b className="tone-life">{tally.taken}</b>
              </span>
            </p>
            <LiveLog
              cards={cards}
              key={snapshot.game_id}
              groups={logGroups}
              open={logOpen}
            />
            {modelStatus && obs!.phase !== "Finished" && (
              <div className="model-live">
                <span>
                  {modes[modelStatus.mode]} · {modelStatus.requests}/
                  {modelStatus.limit || "∞"}
                </span>
                <small>
                  {activeRequest ? (
                    <ModelProgress live={activeRequest} />
                  ) : (
                    modelStatus.message
                  )}
                </small>
                <button disabled={busy} onClick={() => void modelControl(true)}>
                  {spectating ? "接管对局" : "切回传统 AI"}
                </button>
              </div>
            )}
            <div className="aside-footer">
              <span>
                {modelStatus?.blocked
                  ? "等待处理"
                  : spectating && obs!.phase !== "Finished"
                    ? "模型内战"
                    : snapshot.computer_pending
                      ? "◌ AI 正在行动"
                      : "● 牌桌已就绪"}
              </span>
              <button
                className="quiet"
                disabled={busy || spectating || obs!.phase === "Finished"}
                onClick={() => void submit({ type: "Concede" })}
              >
                认输
              </button>
            </div>
          </aside>
          {drag.line}
          {!drag.gesture &&
            preview &&
            cards.has(preview.id) &&
            (() => {
              const def = cards.get(preview.id)!;
              return (
                <section
                  className={
                    preview.left ? "card-preview on-left" : "card-preview"
                  }
                  aria-label="卡牌详情"
                  style={{ pointerEvents: "none" }}
                >
                  <div className="preview-heading">
                    <span className="preview-cost">
                      {preview.cost ?? def.cost}
                    </span>
                    <span className="preview-kind">
                      {[
                        {
                          Minion: "随从",
                          Spell: "法术",
                          Weapon: "武器",
                          HeroPower: "英雄技能",
                          Hero: "英雄",
                        }[def.kind],
                        def.race ? raceLabel(def.race) : "",
                      ]
                        .filter(Boolean)
                        .join(" · ")}
                    </span>
                  </div>
                  <h2>{displayCardText(def.name)}</h2>
                  <p className="preview-class">
                    {def.class === "Neutral"
                      ? "中立"
                      : def.class === "Dream"
                        ? "梦境"
                        : className(def.class)}{" "}
                    · {def.rarity}
                  </p>
                  <div className="preview-effect">
                    {description(def, (id) => referenceLabel(cards, id))}
                  </div>
                  {preview.silenced && (
                    <p className="preview-silenced">已被沉默</p>
                  )}
                  {(preview.stats ||
                    def.kind === "Minion" ||
                    def.kind === "Weapon") && (
                    <p className="preview-stats">
                      ⚔{" "}
                      {preview.stats ??
                        `${def.attack}/${def.kind === "Weapon" ? def.durability : def.health}`}
                    </p>
                  )}
                </section>
              );
            })()}
        </main>
      )}
    </div>
  );
}
