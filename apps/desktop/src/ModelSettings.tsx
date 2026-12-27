import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Modal } from "./Modal";
type Plan = { route: string; models: [string, string][]; first: boolean };
const changed = "olddays-plan-changed";
export const providers = [
  ["OpenAI", "https://api.openai.com/v1", "gpt-4.1-mini"],
  [
    "通义千问 Qwen",
    "https://dashscope.aliyuncs.com/compatible-mode/v1",
    "qwen3-vl-plus",
  ],
  ["DeepSeek", "https://api.deepseek.com/v1", "deepseek-v4-flash"],
  ["Kimi", "https://api.moonshot.cn/v1", "kimi-k2.5"],
  ["MiniMax", "https://api.minimax.cn/v1", "MiniMax-M4"],
  ["智谱 GLM", "https://open.bigmodel.cn/api/paas/v4", "glm-4.6v"],
  [
    "Gemini",
    "https://generativelanguage.googleapis.com/v1beta/openai",
    "gemini-helium",
  ],
  ["Claude", "https://api.anthropic.com/v1", "claude-sonnet-4-6"],
  ["Grok", "https://api.grok.com/v1", "grok-4.7"],
  ["自定义 / 本机", "http://127.0.0.1:11434/v1", ""],
] as const;
export const customProvider = providers.length - 1;
export type ModelConfig = {
  provider: number;
  max_tokens?: number;
  auto_tokens?: boolean;
  custom_tokens?: boolean;
  effort?:
    | "default"
    | "dynamic"
    | "off"
    | "on"
    | "low"
    | "medium"
    | "high"
    | "xhigh"
    | "max";
  base: string;
  model: string;
  key: string;
};
export function defaultModel(): ModelConfig {
  return {
    provider: 0,
    base: providers[0][1],
    model: providers[0][2],
    key: "",
  };
}
function Field({
  show,
  name,
  children,
}: {
  show: boolean;
  name: string;
  children: React.ReactElement;
}) {
  return show ? (
    <label>
      {name}
      {children}
    </label>
  ) : (
    children
  );
}

export function ModelFields({
  labels = false,
  config,
  update,
}: {
  labels?: boolean;
  config: ModelConfig;
  update: (model: ModelConfig) => void;
}) {
  const subscription =
    config.provider === 0 && config.base.startsWith("chatgpt:");
  const [account, setAccount] = useState<Plan | null>(null);
  const [waiting, setWaiting] = useState(false);
  const [notice, setNotice] = useState("");
  const [welcome, setWelcome] = useState(false);
  useEffect(() => {
    if (!subscription) return;
    let active = true;
    const refresh = () => {
      void invoke<Plan | null>("plan_status")
        .then((p) => {
          if (active) setAccount(p);
        })
        .catch(() => {
          if (active) setAccount(null);
        });
    };
    refresh();
    window.addEventListener(changed, refresh);
    return () => {
      active = false;
      window.removeEventListener(changed, refresh);
    };
  }, [subscription]);
  function bind(p: Plan) {
    update({ provider: 0, base: p.route, model: p.models[0][0], key: "" });
  }
  async function login(newAccount: boolean) {
    setWaiting(true);
    setNotice("");
    try {
      const next = await invoke<Plan>("plan_login", { newAccount });
      setAccount(next);
      bind(next);
      setWelcome(next.first);
      window.dispatchEvent(new Event(changed));
    } catch (e) {
      setNotice(String(e));
    } finally {
      setWaiting(false);
    }
  }
  async function logout() {
    setWaiting(true);
    setNotice("");
    try {
      await invoke("plan_logout");
    } catch (e) {
      setNotice(String(e));
    } finally {
      setWaiting(false);
      setAccount(null);
      update({ provider: 0, base: "chatgpt:", model: "", key: "" });
      window.dispatchEvent(new Event(changed));
    }
  }
  function change(i: number) {
    setNotice("");
    const [, base, model] = providers[i];
    update({ provider: i, base, model, key: "" });
  }
  return (
    <>
      {" "}
      <Field show={labels} name="模型服务">
        <select
          aria-label="模型服务"
          disabled={waiting}
          value={config.provider}
          onChange={(e) => change(+e.target.value)}
        >
          {providers.map(([name], i) => (
            <option key={name} value={i}>
              {name}
            </option>
          ))}
        </select>
      </Field>
      {config.provider === 0 && (
        <Field show={labels} name="认证方式">
          <select
            aria-label="OpenAI 认证方式"
            disabled={waiting}
            value={subscription ? "plan" : "api"}
            onChange={(e) => {
              setNotice("");
              if (e.target.value === "api") change(0);
              else
                update({ provider: 0, base: "chatgpt:", model: "", key: "" });
            }}
          >
            <option value="api">API Key · 独立计费</option>
            <option value="plan">ChatGPT 订阅</option>
          </select>
        </Field>
      )}
      {subscription ? (
        <div className="plan-access">
          {waiting ? (
            <span role="status">等待 ChatGPT 授权…</span>
          ) : account ? (
            <>
              {account.route === config.base ? (
                <select
                  aria-label="订阅模型"
                  value={config.model}
                  onChange={(e) => update({ ...config, model: e.target.value })}
                >
                  {account.models.map(([id, name]) => (
                    <option key={id} value={id}>
                      {name}
                    </option>
                  ))}
                </select>
              ) : (
                <button type="button" onClick={() => bind(account)}>
                  使用当前 ChatGPT 账号
                </button>
              )}
              <button type="button" onClick={() => void logout()}>
                退出登录
              </button>
            </>
          ) : (
            <>
              <button
                type="button"
                className="continue-chatgpt"
                onClick={() => void login(false)}
              >
                Continue with ChatGPT
              </button>
              <button type="button" onClick={() => void login(true)}>
                其他账号
              </button>
            </>
          )}
          {notice && <span role="alert">{notice}</span>}
          {welcome && (
            <Modal label="ChatGPT 订阅已启用" onClose={() => setWelcome(false)}>
              <section className="replay-panel assistant">
                <h2>ChatGPT 订阅已启用</h2>
                <p>组牌与对战共用 ChatGPT 额度</p>
                <button onClick={() => setWelcome(false)}>知道了</button>
              </section>
            </Modal>
          )}
        </div>
      ) : (
        <>
          {" "}
          <Field show={labels} name="模型名称">
            <input
              aria-label="模型名称"
              placeholder="模型名称"
              value={config.model}
              onChange={(e) => update({ ...config, model: e.target.value })}
            />
          </Field>
          <Field show={labels} name="API 密钥">
            <input
              type="password"
              autoComplete="off"
              aria-label="API Key"
              placeholder="API Key"
              value={config.key}
              onChange={(e) => update({ ...config, key: e.target.value })}
            />
          </Field>
          <Field show={labels} name="接口地址">
            <input
              className="endpoint"
              aria-label="接口地址"
              value={config.base}
              onChange={(e) =>
                update({ ...config, base: e.target.value, key: "" })
              }
            />
          </Field>
        </>
      )}
    </>
  );
}
