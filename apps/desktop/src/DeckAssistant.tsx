import { useState, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Modal } from "./Modal";
import { compose, heroNames, legal, type Draft, type Pool } from "./deckChat";
import type { HeroClass, SavedDeckView } from "./types";
import "./assistant.css";

import { ModelFields, customProvider, defaultModel } from "./ModelSettings";
export { providers } from "./ModelSettings";
import { remembered, remember } from "./modelMemory";
export function deckModel() {
  const session = remembered("deck");
  return session ? { ...session } : undefined;
}
async function jpeg(file: File) {
  if (
    !["image/png", "image/jpeg", "image/webp"].includes(file.type) ||
    file.size > 16 * 1024 * 1024
  )
    throw Error("请选择 16 MB 以内的 PNG、JPG 或 WebP");
  const img = await createImageBitmap(file);
  try {
    const canvas = document.createElement("canvas");
    const scale = Math.min(1, 2560 / Math.max(img.width, img.height));
    canvas.width = Math.max(1, Math.round(img.width * scale));
    canvas.height = Math.max(1, Math.round(img.height * scale));
    const ctx = canvas.getContext("2d")!;
    ctx.fillStyle = "#fff";
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
    return canvas.toDataURL("image/jpeg", 0.93);
  } finally {
    img.close();
  }
}
export function DeckAssistant({
  pool,
  decks,
  hero,
  close,
  useDraft,
}: {
  pool: Pool;
  decks: SavedDeckView[];
  hero: HeroClass;
  close: () => void;
  useDraft: (d: Draft) => void;
}) {
  const [draft, setDraft] = useState<Draft>({
    hero,
    cards: [],
    name: heroNames[hero] + "组牌",
  });
  const [config, setConfig] = useState(deckModel() ?? defaultModel());
  const [text, setText] = useState("");
  const [history, setHistory] = useState<string[]>([]);
  const [missed, setMissed] = useState<string[]>([]);
  const [error, setError] = useState("");
  const [image, setImage] = useState("");
  const [busy, setBusy] = useState(false);
  const file = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (!deckModel())
      void invoke<[string, string]>("deck_settings")
        .then(([base, model]) => {
          if (model && !deckModel())
            setConfig({ provider: customProvider, base, model, key: "" });
        })
        .catch(() => {});
  }, []);
  function update(next: typeof config) {
    void remember("deck", next);
    setConfig(next);
  }
  const names = new Map(pool.cards.map((c) => [c.id, c.name]));
  const counts = new Map<string, number>();
  for (const id of draft.cards) counts.set(id, (counts.get(id) ?? 0) + 1);
  const rules = pool.presets.find((p) => p.rules.class === draft.hero)!.rules;
  async function attach(f: File) {
    setBusy(true);
    setImage("");
    setError("");
    try {
      setImage(await jpeg(f));
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }
  async function submit(model: boolean) {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      let input = text;
      if (model) {
        const requested =
          pool.presets.find((p) => text.includes(heroNames[p.rules.class]))
            ?.rules.class ??
          decks.find(
            (d) =>
              d.release_id === pool.id &&
              d.id.startsWith("builtin-") &&
              text.includes(d.name),
          )?.class ??
          draft.hero;
        const prompt = image
          ? "读取这张卡组截图。" + text
          : [
              pool.name,
              heroNames[requested],
              rules.required_size + "张",
              "可用卡牌及上限",
              legal(pool, requested)
                .map((c) => c.card.name + "×" + c.max_copies)
                .join("、"),
              "此前要求",
              ...history,
              "当前草稿",
              draft.cards.map((id) => names.get(id)).join("、"),
              "玩家要求",
              text,
            ].join("\n");
        input = await invoke<string>("suggest_deck", {
          base: config.base,
          model: config.model,
          key: config.key,
          prompt,
          image: image || null,
        });
      }
      const result = compose(
        pool,
        decks,
        draft,
        input,
        model || input.includes("\n"),
      );
      if (!result) throw Error("未匹配到可用牌表，请检查版本、职业和牌名");
      setHistory((h) => [
        ...h.slice(-4),
        (image ? "[截图] " : "") +
          text.slice(0, 80) +
          " · " +
          result.draft.cards.length +
          " 张",
      ]);
      setDraft(result.draft);
      setMissed(result.missed);
      setText("");
      setImage("");
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <Modal label="智能组牌" onClose={close}>
      <section className="replay-panel assistant">
        <header>
          <h2>智能组牌</h2>
          <span>{pool.name.replace("（九职业完整卡池）", "")}</span>
          <button onClick={close}>关闭</button>
        </header>
        <div className="assistant-body">
          <fieldset disabled={busy}>
            <div className="assistant-config">
              <select
                aria-label="组牌职业"
                value={draft.hero}
                onChange={(e) => {
                  const h = e.target.value as HeroClass;
                  setDraft({ hero: h, cards: [], name: heroNames[h] + "组牌" });
                  setHistory([]);
                  setMissed([]);
                }}
              >
                {pool.presets.map((p) => (
                  <option key={p.rules.class} value={p.rules.class}>
                    {heroNames[p.rules.class]}
                  </option>
                ))}
              </select>
              <ModelFields config={config} update={update} />
            </div>
            <div className="assistant-history">
              {history.map((h, i) => (
                <div key={i}>{h}</div>
              ))}
            </div>
            <textarea
              aria-label="组牌要求"
              value={text}
              maxLength={2000}
              rows={4}
              placeholder="组一套冰法，少带橙卡。也可粘贴牌表或截图。"
              onChange={(e) => setText(e.target.value)}
              onPaste={(e) => {
                const f = e.clipboardData.files[0];
                if (f) {
                  e.preventDefault();
                  void attach(f);
                }
              }}
            />
            <input
              hidden
              ref={file}
              type="file"
              accept="image/png,image/jpeg,image/webp"
              onChange={(e) => {
                const f = e.target.files?.[0];
                if (f) void attach(f);
                e.target.value = "";
              }}
            />
            <div className="assistant-controls">
              {image ? (
                <>
                  <img src={image} alt="待发送截图" />
                  <button onClick={() => setImage("")}>移除</button>
                </>
              ) : (
                <button onClick={() => file.current?.click()}>添加截图</button>
              )}
              {!image && (
                <button
                  disabled={!text.trim()}
                  onClick={() => void submit(false)}
                >
                  离线匹配
                </button>
              )}
              <button
                className="primary"
                disabled={!config.model.trim() || (!text.trim() && !image)}
                onClick={() => void submit(true)}
              >
                {busy ? "处理中…" : image ? "发送图片" : "发送"}
              </button>
            </div>
            {error && <p role="alert">{error}</p>}
          </fieldset>
          <section className="assistant-preview">
            <strong>
              {heroNames[draft.hero]} · {draft.cards.length} /{" "}
              {rules.required_size}
            </strong>
            <div>
              {[...counts].map(([id, n]) => (
                <div key={id}>
                  <span>{names.get(id)}</span> × {n}
                </div>
              ))}
              {missed.length > 0 && (
                <p role="alert">未加入 · {missed.join("、")}</p>
              )}
            </div>
            <button
              disabled={busy || !draft.cards.length}
              onClick={() => useDraft(draft)}
            >
              进入编辑
            </button>
          </section>
        </div>
      </section>
    </Modal>
  );
}
