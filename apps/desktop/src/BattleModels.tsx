import profiles from "./reasoningProfiles.json";
import { remembered } from "./modelMemory";
import { useState } from "react";
import { Modal } from "./Modal";
import { defaultModel, ModelFields, type ModelConfig } from "./ModelSettings";
import { deckModel } from "./DeckAssistant";

import { effortLabel } from "./effortLabel";
const autoLabels: Record<string, string> = {
  off: "2048",
  low: "8192",
  high: "16384",
  max: "32768",
  dynamic: "动态",
};
const presets = [2048, 4096, 6144, 8192, 16384, 32768];
const maxTokens = 393216;
function profileFor(config: ModelConfig) {
  const route = config.base.startsWith("chatgpt:")
    ? "chatgpt:"
    : config.base.trim().replace(/\/+$/, "");
  return profiles.find(
    (p) => p.routes.includes(route) && p.models.includes(config.model.trim()),
  );
}
function isCustom(config: ModelConfig) {
  return (
    !config.auto_tokens &&
    (config.custom_tokens ||
      (!!config.max_tokens && !presets.includes(config.max_tokens)))
  );
}
function invalidBudget(config: ModelConfig) {
  const n = config.max_tokens ?? 0;
  return (
    profileFor(config)?.style === "deepseek" &&
    isCustom(config) &&
    (!Number.isInteger(n) || n < 1 || n > maxTokens)
  );
}
function ReasoningPicker({
  config,
  seat,
  update,
  budget,
}: {
  config: ModelConfig;
  seat: "one" | "two";
  update: (v: ModelConfig["effort"]) => void;
  budget: (v: Partial<ModelConfig>) => void;
}) {
  const profile = profileFor(config);
  const custom = isCustom(config);
  const limit = config.max_tokens ?? 0;
  const autoLabel = autoLabels[config.effort ?? "default"] ?? "服务默认";
  if (!profile) return null;
  return (
    <>
      <label>
        思考强度
        <select
          aria-label={seat === "one" ? "我方思考强度" : "对手思考强度"}
          value={
            config.effort &&
            (config.effort === "dynamic" ||
              profile.levels.includes(config.effort))
              ? config.effort
              : "default"
          }
          onChange={(e) => update(e.target.value as ModelConfig["effort"])}
        >
          <option value="default">服务默认</option>
          <option value="dynamic">动态</option>
          {profile.levels.map((v) => (
            <option value={v} key={v}>
              {effortLabel(v, profile.style === "deepseek")}
            </option>
          ))}
        </select>
      </label>
      {profile.style === "deepseek" && (
        <label>
          单次输出上限
          <select
            aria-label={
              seat === "one" ? "我方单次输出上限" : "对手单次输出上限"
            }
            value={config.auto_tokens ? "auto" : custom ? "custom" : limit}
            onChange={(e) => {
              const v = e.target.value;
              budget({
                auto_tokens: v === "auto",
                custom_tokens: v === "custom",
                max_tokens:
                  v === "custom" ? limit || 8192 : v === "auto" ? 0 : Number(v),
              });
            }}
          >
            <option value="auto">跟随思考强度（{autoLabel}）</option>
            <option value={0}>服务默认</option>
            <option value="custom">自定义</option>
            {presets.map((n) => (
              <option key={n} value={n}>
                {n} Token
              </option>
            ))}
          </select>
        </label>
      )}
      {profile.style === "deepseek" && custom && (
        <label>
          自定义 Token（1–393216）
          <input
            type="number"
            min={1}
            max={maxTokens}
            step={1}
            aria-label={
              seat === "one" ? "我方自定义 Token" : "对手自定义 Token"
            }
            aria-invalid={!!invalidBudget(config)}
            value={Number.isNaN(limit) ? "" : limit}
            onChange={(e) => budget({ max_tokens: e.target.valueAsNumber })}
          />
        </label>
      )}
    </>
  );
}
export const modes = {
  classic: "传统 AI",
  hybrid: "混合 AI",
  pure: "纯 LLM",
  duel: "LLM 内战",
};
export type Settings = {
  mode: keyof typeof modes;
  one: ModelConfig;
  two: ModelConfig;
  delay_ms?: number;
  limit: number;
};
const phases = {
  preparing: "准备请求",
  connecting: "连接服务",
  waiting: "等待回复",
  receiving: "接收回复",
  checking: "校验动作",
};
type LiveRequest = {
  revision: string;
  elapsed_ms: number;
  stage: keyof typeof phases;
  review: boolean;
  retry: boolean;
};
export function ModelProgress({ live }: { live: LiveRequest }) {
  const current = live.review
    ? live.retry
      ? "复核重试"
      : "复核"
    : live.retry
      ? "重试"
      : "模型";
  return (
    <span className="model-progress">
      <span className="model-signal" aria-hidden="true" />
      <span role="status">
        {current} · {phases[live.stage]}
      </span>
      <span className="model-elapsed" aria-live="off">
        {Math.floor(live.elapsed_ms / 1000)} 秒
      </span>
    </span>
  );
}
export type Status = {
  live?: LiveRequest | null;
  mode: Exclude<Settings["mode"], "classic">;
  blocked: boolean;
  waiting_revision?: string | null;
  remaining_ms?: number;
  message: string;
  requests: number;
  limit: number;
};
export function initialSettings(): Settings {
  const previous = remembered("battle");
  if (previous) return { ...previous, mode: "classic" };
  return {
    mode: "classic",
    one: defaultModel(),
    two: defaultModel(),
    limit: 500,
  };
}
export function battlePayload(settings: Settings) {
  const { mode, two, one, limit } = settings;
  if (mode === "classic") return null;
  return {
    mode,
    two,
    one: mode === "duel" ? one : null,
    limit,
    delay_ms: settings.delay_ms ?? 1000,
  };
}
export function BattleModels({
  value,
  save,
  close,
}: {
  value: Settings;
  save: (next: Settings) => void;
  close: () => void;
}) {
  const [draft, set] = useState(value);
  const { mode, limit } = draft;
  const seats: ("one" | "two")[] = mode === "duel" ? ["one", "two"] : ["two"];
  const invalid =
    mode !== "classic" &&
    (!Number.isSafeInteger(limit) ||
      limit < 0 ||
      seats.some(
        (id) =>
          !draft[id].model.trim() ||
          !draft[id].base.trim() ||
          invalidBudget(draft[id]),
      ));
  const updateModel = (id: "one" | "two", c: ModelConfig) => {
    const fresh =
      profileFor(draft[id])?.style !== "deepseek" &&
      profileFor(c)?.style === "deepseek" &&
      c.auto_tokens === undefined &&
      c.max_tokens === undefined;
    set({ ...draft, [id]: fresh ? { ...c, auto_tokens: true } : c });
  };
  return (
    <Modal label="对战模型" onClose={close}>
      <section
        className={`replay-panel assistant model-dialog${seats.length === 2 ? " dual" : ""}`}
      >
        <header>
          <h2>对战模型</h2>
          <button onClick={close}>取消</button>
        </header>
        <nav aria-label="对战模式">
          {(Object.keys(modes) as Settings["mode"][]).map((m) => (
            <button
              key={m}
              aria-pressed={mode === m}
              onClick={() => set({ ...draft, mode: m })}
            >
              {modes[m]}
            </button>
          ))}
        </nav>
        {mode !== "classic" && (
          <>
            <div className="model-scroll">
              <div className="model-seats">
                {seats.map((id) => (
                  <section
                    key={id}
                    aria-label={id === "one" ? "我方模型" : "对手模型"}
                  >
                    <header>
                      <strong>{id === "one" ? "我方模型" : "对手模型"}</strong>
                      {deckModel() && (
                        <button onClick={() => updateModel(id, deckModel()!)}>
                          沿用组牌配置
                        </button>
                      )}
                    </header>
                    <div className="assistant-config">
                      <ModelFields
                        labels
                        config={draft[id]}
                        update={(c) => updateModel(id, c)}
                      />
                      <ReasoningPicker
                        config={draft[id]}
                        seat={id}
                        budget={(patch) =>
                          set({ ...draft, [id]: { ...draft[id], ...patch } })
                        }
                        update={(effort) =>
                          set({ ...draft, [id]: { ...draft[id], effort } })
                        }
                      />
                    </div>
                  </section>
                ))}
              </div>
              <div className="model-limits">
                <label>
                  出牌间隔{" "}
                  <select
                    aria-label="出牌间隔"
                    value={draft.delay_ms ?? 1000}
                    onChange={(e) =>
                      set({ ...draft, delay_ms: Number(e.target.value) })
                    }
                  >
                    <option value={600}>0.6 秒</option>
                    <option value={1000}>1 秒</option>
                    <option value={1500}>1.5 秒</option>
                    <option value={2000}>2 秒</option>
                  </select>
                </label>
                <label>
                  每局请求上限（0 不限）{" "}
                  <input
                    aria-label="每局请求上限"
                    type="number"
                    value={Number.isNaN(limit) ? "" : limit}
                    min="0"
                    onChange={(e) =>
                      set({ ...draft, limit: e.target.valueAsNumber })
                    }
                  />
                </label>
              </div>
            </div>
          </>
        )}
        <footer>
          {mode !== "classic" && (
            <small>发送可见局面、模型方牌组及手牌 · 按服务商计费</small>
          )}
          <button
            className="primary"
            disabled={invalid}
            onClick={() => save(draft)}
          >
            应用到下一局
          </button>
        </footer>
      </section>
    </Modal>
  );
}
