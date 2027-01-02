import { afterAll, beforeAll, describe, expect, test } from "vitest";
import { chromium, type Browser, type Page } from "@playwright/test";
import { createServer, type ViteDevServer } from "vite";
import react from "@vitejs/plugin-react";

// Synthetic browser-only harness. All bridge functions are replaced before mounting; no native IPC.
const html = `<!doctype html><html><head><meta charset="UTF-8"><link rel="icon" href="data:,"></head><body><div id="root"></div><script type="module">
import React from "/node_modules/.vite/deps/react.js";
import ReactDOM from "/node_modules/.vite/deps/react-dom_client.js";
const { createRoot } = ReactDOM;
import { DeckLibraryPanel } from "/src/DeckLibraryPanel.tsx";
import { DeckBuilder } from "/src/DeckBuilder.tsx";
import { DeckAssistant } from "/src/DeckAssistant.tsx";
import { BattleModels, initialSettings, battlePayload, ModelProgress } from "/src/BattleModels.tsx";
import "/src/style.css";
import { bridge } from "/src/bridge.ts";
import { LiveLog } from "/src/LogLines.tsx";
import { useBattleDrag } from "/src/battleDrag.tsx";
const mode = new URLSearchParams(location.search).get("mode");
const h = window.harness = { calls: [], changed: 0, selected: [], fail: mode === "error" };
const deck = { id: "saved", name: "$用户名称", release_id: "old-pool", class: "Mage", cards: ["OWN"] };
const info = { directory: "C:/synthetic/decks", exports_directory: "C:/synthetic/decks/exports", notices: ["已保留旧版来源"], entries: mode === "empty" ? [] : [{ deck, usable: true, problem: null }, { deck: { ...deck, id: "unknown", name: "历史记录", class: "Future" }, usable: false, problem: "历史职业不可用" }] };
bridge.deckLibraryInfo = async () => { await new Promise(r => setTimeout(r, 60)); if (h.fail) throw new Error("模拟加载失败"); return info; };
bridge.exportDecks = async ids => { h.calls.push(["export", ids]); if(h.fail) throw new Error("模拟导出失败"); return { json_path: "C:/synthetic/backup.json", text_path: "C:/synthetic/backup.txt", count: ids ? ids.length : info.entries.length }; };
bridge.importDecks = async path => { h.calls.push(["import", path]); return { imported: 1, skipped: 2, notices: ["ID 冲突已保留为新记录"], library: { ...info, entries: [...info.entries, { deck: { ...deck, id: "restored", name: "恢复卡组" }, usable: true, problem: null }] } }; };
bridge.openDeckLibraryDirectory = async () => { h.calls.push(["open"]); };
bridge.setDeckDirectory = async path => { h.calls.push(["directory", path]); return {...info, directory:path || "C:/Documents/decks"}; };
bridge.saveDeck = async () => { throw new Error("must not save implicitly"); };
bridge.updateDeck = async () => { throw new Error("must not update implicitly"); };
if(mode==="many"){
 info.entries=Array.from({length:30},(_,i)=>({deck:{...deck,id:"builtin-"+i,name:"预设"+i,class:i%2?"Mage":"Warrior",cards:["OWN","OWN","NEUTRAL","CARD"+i]},usable:true,problem:null}));
 info.entries.push({deck:{...deck,release_id:"classic",name:"我的牌组",cards:["NEUTRAL"]},usable:true,problem:null});
}
bridge.deleteDeck=async id=>{h.calls.push(["delete",id]);info.entries=info.entries.filter(e=>e.deck.id!==id);return []};
const root = createRoot(document.getElementById("root"));
h.log=(start,count)=>root.render(React.createElement("div",{style:{display:"flex",height:"180px",flexDirection:"column"}},React.createElement(LiveLog,{open:true,groups:Array.from({length:count},(_,i)=>({key:String(start+i),lines:[{kind:"detail",segments:[{text:"回合 "+(i+start)}]}]}))})));
function DragDemo(){
 const r=React.createElement;
 const attack={kind:"attack",attacker:{Minion:9}};
 const move={kind:"card",handle:7};
 const opts=s=>s.kind==="card"?[0,1].map(position=>({action:{type:"PlayCard",card:7,position,target:null}})):[{action:{type:"Attack",attacker:attack.attacker,defender:{Hero:"Two"}}}];
 const drag=useBattleDrag("match",{begin:()=>{},options:opts,finish:d=>h.calls.push(d)});
 return r("div",{className:"table",style:{height:500,width:700}},
 r("button",{className:"hero","data-player":"Two"},"enemy"),
 r("div",{className:"board-row mine"},r("button",{className:"minion","data-handle":"9",...drag.bind(attack,true)},"attack")),
 r("button",{className:"hand-card",onClick:()=>h.calls.push("click"),...drag.bind(move,true)},"play"),drag.line);
}
h.drag=()=>root.render(React.createElement(DragDemo));
const library = () => root.render(React.createElement(DeckLibraryPanel, { currentRelease:mode==="many"?"old-pool":undefined, releases:[{id:"old-pool",name:"纳克萨玛斯",cards},{id:"classic",name:"经典",cards}], onClose: () => root.unmount(), onChanged: () => h.changed++, onSelectDeck: (d,mode) => h.selected.push({...d,mode}) }));
const card = (id, cls, collectible=true) => ({ id, revision:"test", name:"$"+id, class:cls, kind:"Minion", cost:2, attack:2, health:2, durability:0, collectible, keywords:[], effects:[], card_text:"$描述" });
const cards = [card("OWN","Mage"),{...card("NEUTRAL","Neutral"),cost:10},card("OFF","Warrior"),card("TOKEN","Mage",false),card("NOT_CHOICE","Mage")];
h.home=async()=>{
 const {App}=await import("/src/App.tsx");
 await import("/src/gameInput.ts");await import("/src/battle-ui.css");
 const ids=["classic-4944-classes-v48","naxx-6284-classes-v2","gvg-7234-classes-v1"];
 bridge.bootstrap=async()=>({saved_decks:ids.map((id,i)=>({...deck,release_id:id,id:"builtin-"+i,name:["冰法","科学家冰法","机械法"][i]})),releases:ids.map(id=>({id,cards:[],presets:[{rules:{class:"Mage",required_size:30,choices:[]},cards:[]}]}))});
 bridge.snapshot=async()=>null;bridge.pollTimer=async()=>null;bridge.toggleFullscreen=async()=>h.fullscreen=!h.fullscreen;
 root.render(React.createElement(App));
};
h.evidence=async()=>{
 const {PublicEvidencePanel}=await import("/src/PublicEvidencePanel.tsx");
 const view={session:1,lastAttempt:"ack-captured",documents:[{id:"current",token:"current:1",sequence:"1",label:"当前状态",text:"x".repeat(7500)}]};
 root.render(React.createElement(PublicEvidencePanel,{view,onPin:()=>{},onClose:()=>{}}));
};
h.history=async()=>{
 const {BattleHistory}=await import("/src/BattleHistory.tsx");
 const a={viewer:"One",turn:3,model:"Synthetic",retry_reason:"输出截断",answer:{usage:{input:120,output:35,cached:90},action_id:7,follow_up:[10],local_override:5,reason:"保留法力"}};
 window.__TAURI_INTERNALS__={invoke:async(cmd,{index})=>index===null?[a,{viewer:"Two",turn:4,model:"Test"},{viewer:"Two",turn:5,model:"Test",failed:true,failure:"模型响应超时（HTTP 504）",elapsed_ms:60500}]:{...a,messages:[{role:"system",content:"测试指令"},{role:"user",content:JSON.stringify(Array(300).fill("x".repeat(220)))}]}};
 root.render(React.createElement(BattleHistory,{gameId:"test",finished:false,close:()=>{}}));
};
h.progress=async(stage,paused)=>{
 await import("/src/battle-ui.css");
 const live={stage,elapsed_ms:73042,review:true,retry:true,revision:"r"};
 root.render(React.createElement("div",{className:paused?"pause-overlay":"turn-bar"},
 React.createElement("div",{className:"turn-info"},"第 10 回合"),
 React.createElement("button",{className:"turn-timer"},React.createElement(ModelProgress,{live}),React.createElement("span",{id:"turn-countdown"},paused?"已暂停 · 剩余 75 秒":"回合剩余 75 秒")),
 React.createElement("div",{className:"turn-actions"},"结束回合")));
};
h.models=()=>root.render(React.createElement(BattleModels,{value:initialSettings(),close:()=>{},save:d=>h.selected.push(battlePayload(d))}));
h.assistant=()=>{
 window.__TAURI_INTERNALS__={invoke:async(cmd,args)=>{
 if(cmd==="model_preferences")return null;
 if(cmd==="deck_settings")return ["",""];
 if(cmd==="plan_status")return h.plan??null;
 if(cmd==="plan_login")return h.plan={route:"chatgpt:demo",first:true,models:[["test-plan-model","订阅模型 A"]]};
 if(cmd==="plan_logout"){h.plan=null;return;}
 if(cmd==="suggest_deck")h.lastConfig={base:args.base,key:args.key};

 if(cmd!=="suggest_deck")throw Error(cmd);
 h.calls.push([args.model,args.image?.startsWith("data:image/jpeg;base64,")??false,args.prompt.includes("$OWN")]);
 return "$OWN x2";
 }};
 root.render(React.createElement(DeckAssistant,{pool:{id:"classic",name:"经典",cards,presets:[{rules:{class:"Mage",required_size:2,choices:[{card_id:"OWN",max_copies:2}]}}]},decks:[],hero:"Mage",close:()=>root.unmount(),useDraft:d=>h.selected.push(d)}));
};
bridge.deduplicateDecks = async (directory,groups) => {
  h.calls.push(["cleanup",directory,groups]);
  return {backup:await bridge.exportDecks(null),library:info};
};
h.builder = (heroClass="Mage", releaseId="old-pool") => root.render(React.createElement(DeckBuilder, { releaseId, releaseName:releaseId, heroClass, rules:{ class:heroClass, required_size:30, choices:[{card_id:"OWN",max_copies:2},{card_id:"NEUTRAL",max_copies:1},{card_id:"OFF",max_copies:2},{card_id:"TOKEN",max_copies:2}] }, cards, initial:["OWN"], initialName:"$用户名称", mode:"new", deckId:null, existingIds:[], onSaved:()=>{},onClose:()=>root.unmount() }));
if(mode==="builder") h.builder(); else library();
</script></body></html>`;
let server: ViteDevServer;
let browser: Browser;
let base: string;
const browserEnabled = Boolean(
  (globalThis as { process?: { env: Record<string, string | undefined> } })
    .process?.env.DECK_UI_BROWSER,
);
beforeAll(async () => {
  if (!browserEnabled) return;
  server = await createServer({
    configFile: false,
    plugins: [
      react(),
      {
        name: "synthetic-deck-ui",
        configureServer(s) {
          s.middlewares.use((req, res, next) => {
            if (
              !(req as unknown as { url?: string }).url?.startsWith(
                "/__deck_ui_test__",
              )
            )
              return next();
            res.setHeader("Content-Type", "text/html; charset=utf-8");
            res.end(html);
          });
        },
      },
    ],
    server: { host: "127.0.0.1", port: 0, hmr: false },
    optimizeDeps: { include: ["react", "react-dom/client"] },
  });
  await server.listen();
  base = server.resolvedUrls!.local[0];
  browser = await chromium.launch({ headless: true, channel: "msedge" });
}, 30000);
afterAll(async () => {
  await browser?.close();
  await server?.close();
});
async function open(mode = "") {
  const page = await browser.newPage();
  page.setDefaultTimeout(4000);
  page.on("pageerror", (error) =>
    console.error("Synthetic page:", error.message),
  );
  page.on("console", (message) => {
    if (message.type() === "error")
      console.error("Synthetic console:", message.text());
  });
  await page.goto(base + "__deck_ui_test__?mode=" + mode, {
    waitUntil: "domcontentloaded",
    timeout: 15000,
  });
  await page.getByRole("dialog").waitFor();
  return page;
}
async function idle(page: Page) {
  await page.waitForFunction(
    () =>
      document
        .querySelector("section[aria-busy]")
        ?.getAttribute("aria-busy") === "false",
  );
}
describe.runIf(browserEnabled)("synthetic deck library browser", () => {
  test("live model stage remains centered alongside frozen clock", async () => {
    const page = await open("many");
    try {
      await idle(page);
      for (const width of [1040, 1920, 3840]) {
        await page.setViewportSize({ width, height: 720 });
        await page.evaluate(() =>
          (window as any).harness.progress("waiting", false),
        );
        await page.getByText("复核重试 · 等待回复").waitFor();
        expect(await page.locator(".model-elapsed").innerText()).toBe("73 秒");
        const bar = (await page.locator(".turn-bar").boundingBox())!;
        const row = (await page.locator(".model-progress").boundingBox())!;
        const clock = (await page.locator("#turn-countdown").boundingBox())!;
        expect(
          Math.abs(row.x + row.width / 2 - (bar.x + bar.width / 2)),
        ).toBeLessThan(2);
        expect(row.y + row.height).toBeLessThanOrEqual(clock.y);
        expect(clock.y + clock.height).toBeLessThanOrEqual(bar.y + bar.height);
      }
      await page.evaluate(() =>
        (window as any).harness.progress("receiving", true),
      );
      await page.getByText("复核重试 · 接收回复").waitFor();
      await page.getByText("已暂停 · 剩余 75 秒").waitFor();
    } finally {
      await page.close();
    }
  });
  test("model dialog sends only on request, clears credentials on switch and previews image draft", async () => {
    const page = await open("many");
    try {
      await idle(page);
      await page.evaluate(() => (window as any).harness.assistant());
      await page.getByLabel("API Key").fill("synthetic");
      await page.getByLabel("模型服务").selectOption("1");
      expect(await page.getByLabel("API Key").inputValue()).toBe("");
      await page.getByLabel("组牌要求").fill("组一套法师");
      await page.getByRole("button", { name: "发送", exact: true }).click();
      await page.getByText("法师 · 2 / 2").waitFor();
      await page.evaluate(() => {
        const c = document.createElement("canvas");
        c.width = 100;
        c.height = 80;
        c.toBlob((blob) => {
          const dt = new DataTransfer();
          dt.items.add(new File([blob!], "sample.png", { type: "image/png" }));
          const input = document.querySelector(
            "input[type=file]",
          ) as HTMLInputElement;
          input.files = dt.files;
          input.dispatchEvent(new Event("change", { bubbles: true }));
        });
      });
      await page.getByAltText("待发送截图").waitFor();
      await page.getByLabel("模型服务").selectOption({ label: "Grok" });
      expect(await page.getByLabel("接口地址").inputValue()).toBe(
        "https://api.grok.com/v1",
      );
      expect(
        await page.evaluate(() => (window as any).harness.calls.length),
      ).toBe(1);
      await page.getByRole("button", { name: "发送图片" }).click();
      await page.getByText("[截图] · 2 张").waitFor();
      await page.getByRole("button", { name: "进入编辑" }).click();
      const state = await page.evaluate(() => {
        const { calls, selected } = (window as any).harness;
        return { calls, selected };
      });
      expect(state.calls).toEqual([
        ["qwen3-vl-plus", false, true],
        ["grok-4.7", true, false],
      ]);
      expect(state.selected[0].cards).toEqual(["OWN", "OWN"]);
    } finally {
      await page.close();
    }
  }, 60000);
  test("ChatGPT login and logout share the plan across deck and duel without carrying over an API key", async () => {
    const page = await open("many");
    try {
      await idle(page);
      await page.evaluate(() => (window as any).harness.assistant());
      await page.getByLabel("API Key").fill("sample-key");
      await page.getByLabel("OpenAI 认证方式").selectOption("plan");
      await page.getByRole("button", { name: "Continue with ChatGPT" }).click();
      await page.getByRole("button", { name: "知道了" }).click();
      expect(await page.getByLabel("订阅模型").inputValue()).toBe(
        "test-plan-model",
      );
      await page.getByLabel("组牌要求").fill("测试");
      await page.getByRole("button", { name: "发送", exact: true }).click();
      await page.getByText("法师 · 2 / 2").waitFor();
      expect(
        await page.evaluate(() => (window as any).harness.lastConfig),
      ).toEqual({ base: "chatgpt:demo", key: "" });
      await page.evaluate(() => (window as any).harness.models());
      await page.getByRole("button", { name: "LLM 内战" }).click();
      const own = page.locator('[aria-label="我方模型"]');
      await own.getByText("沿用组牌配置").click();
      await own.getByLabel("订阅模型").waitFor();
      await own.getByRole("button", { name: "退出登录" }).click();
      await own.getByText("Continue with ChatGPT").waitFor();
      expect(await page.getByText("应用到下一局").isDisabled()).toBe(true);
      await own.getByLabel("OpenAI 认证方式").selectOption("api");
      expect(await own.getByLabel("API Key").inputValue()).toBe("");
    } finally {
      await page.close();
    }
  });
  test("battle setup keeps independent providers and applies request limits", async () => {
    const page = await open("many");
    try {
      await idle(page);
      await page.evaluate(() => (window as any).harness.models());
      const save = page.getByRole("button", { name: "应用到下一局" });
      await save.click();
      await page.getByRole("button", { name: "混合 AI" }).click();
      await page.getByLabel("模型服务").selectOption("1");
      await page.getByLabel("API Key").fill("test-two");
      async function checkModelLayout(width: number, height: number) {
        await page.setViewportSize({ width, height });
        const layout = await page.locator(".model-dialog").evaluate((el) => {
          const bounds = (selector: string) =>
            el.querySelector(selector)!.getBoundingClientRect();
          const scroll = el.querySelector(".model-scroll")!;
          return {
            fits:
              bounds("header").top >= 0 &&
              bounds("footer button").bottom <= innerHeight &&
              scroll.scrollWidth <= scroll.clientWidth + 1,
            aligned:
              Math.abs(
                bounds(".model-limits select").top -
                  bounds(".model-limits input").top,
              ) < 1,
            separated:
              bounds("footer small").right + 5 <=
                bounds("footer button").left &&
              bounds(".model-scroll").bottom <= bounds("footer").top,
            fields: [...el.querySelectorAll(".assistant-config input")].every(
              (input) => input.closest("label")?.textContent?.trim(),
            ),
          };
        });
        expect(layout).toEqual({
          fits: true,
          aligned: true,
          separated: true,
          fields: true,
        });
        if ((globalThis as any).process.env.MODEL_CAPTURE)
          await page.screenshot({
            path:
              (globalThis as any).process.env.MODEL_CAPTURE +
              "/" +
              width +
              ".png",
          });
      }
      await save.click();
      await page.getByRole("button", { name: "纯 LLM" }).click();
      await page.getByLabel("模型服务").selectOption({ label: "DeepSeek" });
      await page.getByLabel("对手思考强度").selectOption("dynamic");
      await page.getByLabel("API Key").fill("test-two");
      await checkModelLayout(1280, 800);
      await page.getByLabel("模型服务").selectOption("1");
      await page.getByLabel("API Key").fill("test-two");
      await save.click();
      await page.getByRole("button", { name: "LLM 内战" }).click();
      const own = page.locator('[aria-label="我方模型"]');
      await own.getByLabel("模型服务").selectOption({ label: "DeepSeek" });
      await own.getByLabel("我方思考强度").selectOption({ label: "动态" });
      await page.getByLabel("对手思考强度").selectOption("dynamic");
      await save.click();
      expect(await own.getByLabel("我方思考强度").inputValue()).toBe("dynamic");
      await own.getByLabel("我方思考强度").selectOption("max");
      const budget = own.getByLabel("我方单次输出上限");
      expect(await budget.inputValue()).toBe("auto");
      expect(await budget.locator("option:checked").textContent()).toContain(
        "32768",
      );
      await budget.selectOption("custom");
      const custom = own.getByLabel("我方自定义 Token");
      for (const bad of ["", "0", "-1", "1.5", "393217"]) {
        await custom.fill(bad);
        expect(await save.isDisabled()).toBe(true);
      }
      await custom.fill("12345");
      await checkModelLayout(850, 600);
      await checkModelLayout(1040, 620);
      await checkModelLayout(1920, 1080);
      await save.click();
      await budget.selectOption("0");
      await save.click();
      await budget.selectOption("6144");
      await page.getByLabel("出牌间隔").selectOption("1500");
      await save.click();
      await own.getByLabel("模型服务").selectOption({ label: "Grok" });
      expect(await own.getByLabel("我方思考强度").inputValue()).toBe("default");
      expect(await own.getByLabel("我方单次输出上限").count()).toBe(0);
      await own.getByLabel("我方思考强度").selectOption("xhigh");
      await page.getByLabel("对手思考强度").selectOption("on");
      expect(await own.getByLabel("API Key").inputValue()).toBe("");
      await page.getByLabel("每局请求上限").fill("-1");
      expect(await save.isDisabled()).toBe(true);
      await page.getByLabel("每局请求上限").fill("0");
      expect(await save.isDisabled()).toBe(false);
      await page.getByLabel("每局请求上限").fill("100000");
      await save.click();
      const [
        normal,
        hybrid,
        pure,
        dynamic,
        manual,
        serviceDefault,
        deepseek,
        duel,
      ] = await page.evaluate(() => (window as any).harness.selected);
      expect(manual.one).toMatchObject({
        auto_tokens: false,
        max_tokens: 12345,
      });
      expect(serviceDefault.one).toMatchObject({
        auto_tokens: false,
        max_tokens: 0,
      });
      expect(dynamic).toMatchObject({
        one: { effort: "dynamic", auto_tokens: true },
        two: { effort: "dynamic" },
      });
      expect(deepseek).toMatchObject({
        delay_ms: 1500,
        one: { effort: "max", max_tokens: 6144 },
      });
      expect(normal).toBeNull();
      expect(hybrid).toMatchObject({
        mode: "hybrid",
        one: null,
        two: { provider: 1 },
      });
      expect(pure).toMatchObject({ mode: "pure", one: null });
      expect(duel).toMatchObject({
        mode: "duel",
        one: {
          model: "grok-4.7",
          base: "https://api.grok.com/v1",
          key: "",
          effort: "xhigh",
        },
        two: { provider: 1, key: "test-two", effort: "on" },
        limit: 100000,
      });
    } finally {
      await page.close();
    }
  });
  test("result actions fit the table with and without model history", async () => {
    const page = await browser.newPage();
    try {
      await page.setContent(
        '<div class="app-shell"><header class="topbar"></header><main class="game-layout"><section class="table"><div class="result-overlay"><div><span class="result-icon">♛</span><h2>这局打得漂亮</h2><button class="primary">再来一局</button><div class="result-actions"><button>模型对话</button><button>更换卡组</button><button>查看回放</button><button>返回首页</button></div></div></div></section></main></div>',
      );
      for (const css of ["style", "battle-ui"])
        await page.addStyleTag({ url: base + "src/" + css + ".css?direct" });
      for (const count of [5, 4]) {
        if (count === 4)
          await page
            .locator(".result-actions button")
            .first()
            .evaluate((b) => b.remove());
        for (const [width, height] of [
          [1180, 700],
          [1920, 1080],
          [3840, 2054],
        ]) {
          await page.setViewportSize({ width, height });
          const ok = await page.evaluate(() => {
            const table = document
              .querySelector(".table")!
              .getBoundingClientRect();
            const buttons = [...document.querySelectorAll("button")].map((b) =>
              b.getBoundingClientRect(),
            );
            return buttons.every(
              (r, i) =>
                r.top > table.top &&
                r.bottom < table.bottom &&
                r.left > table.left &&
                r.right < table.right &&
                buttons
                  .slice(i + 1)
                  .every((b) => b.top - r.bottom >= 6 || b.left - r.right >= 6),
            );
          });
          expect(ok, [count, width].join("/")).toBe(true);
        }
      }
    } finally {
      await page.close();
    }
  });
  test("resizing open dialogs keeps actions visible and scrolls only the content", async () => {
    const page = await open("many");
    try {
      await idle(page);
      await page.addStyleTag({ url: base + "src/battle-ui.css?direct" });
      for (const mode of ["history", "evidence"]) {
        await page.evaluate((m) => (window as any).harness[m](), mode);
        if (mode === "history") {
          await page.getByRole("button", { name: "查看对话" }).click();
          await page.getByText("局面与候选动作").waitFor();
        } else await page.getByText("已收到回执").waitFor();
        for (const [width, height] of [
          [1180, 700],
          [1920, 1030],
          [2560, 1370],
          [3840, 2054],
          [1280, 720],
        ]) {
          await page.setViewportSize({ width, height });
          const issues = await page
            .locator("dialog[open]")
            .evaluate((dialog) => {
              const scroll = dialog.querySelector(".model-rows,textarea")!;
              scroll.scrollTop = scroll.scrollHeight;
              const failures: string[] = [];
              if (scroll.scrollTop === 0) failures.push("missing scroll");
              for (const item of [
                dialog,
                ...dialog.querySelectorAll(
                  ".replay-panel,header,button:not(.model-rows *),input,textarea,select,.model-rows",
                ),
              ]) {
                const r = item.getBoundingClientRect();
                if (
                  r.left < 0 ||
                  r.top < 0 ||
                  r.right > innerWidth + 1 ||
                  r.bottom > innerHeight + 1 ||
                  item.scrollWidth > item.clientWidth + 1
                )
                  failures.push(
                    item.tagName + item.className + JSON.stringify(r),
                  );
              }
              return failures;
            });
          expect(issues, mode + width).toEqual([]);
        }
      }
    } finally {
      await page.close();
    }
  }, 60000);
  test("history expands a public reply and hides the opponent", async () => {
    const page = await open("many");
    try {
      await idle(page);
      await page.evaluate(() => (window as any).harness.history());
      await page.getByText("结算后可见").waitFor();
      await page.getByText("缓存命中 75.0%（90/120）").waitFor();
      await page.getByText("重试原因 · 输出截断").waitFor();
      const errors = page.getByRole("button", { name: "仅看报错（1）" });
      await errors.click();
      expect(await page.locator(".model-history article").count()).toBe(1);
      await page.getByText("模型响应超时（HTTP 504）").waitFor();
      await page
        .locator(".model-history article")
        .getByText(/60.5 秒/)
        .waitFor();
      await errors.click();
      await page.getByRole("button", { name: "查看对话" }).click();
      await page.getByText("测试指令").waitFor();
      await page.getByText("本地调整 · 动作 5").waitFor();
      await page.getByText("动作 7 → 10 · 保留法力").waitFor();
      expect(await page.locator(".model-content").innerText()).toContain(
        "保留法力",
      );
    } finally {
      await page.close();
    }
  });
  test("home history filters records and requires confirmation to clear all", async () => {
    const page = await open("many");
    try {
      await idle(page);
      await page.evaluate(() => {
        localStorage.setItem(
          "old-days.results.v1",
          JSON.stringify(
            ["胜利", "失败", "平局"].map((result, i) => ({
              id: String(i),
              deck: i === 0 ? "冰法" : "机械法",
              list: i === 0 ? ["火球术", "火球术"] : undefined,
              hero: "法师",
              opponent: "猎人",
              mode: "传统 AI",
              version: "地精大战侏儒",
              result,
              turn: 8,
              time: Date.now(),
            })),
          ),
        );
        return (window as any).harness.home();
      });
      const button = (name: string) =>
        page.getByRole("button", { name, exact: true });
      await button("历史战绩").click();
      await page.getByText("共 3 局").waitFor();
      const summary = page.locator(".records-summary");
      expect(await summary.textContent()).toContain("33.3%");
      await page.getByLabel("战绩结果").selectOption("胜利");
      expect(await summary.textContent()).toContain("33.3%");
      await button("对阵表").click();
      await button("冰法 对阵 猎人 1 局").click();
      await page.getByText("当局牌表 · 2 张").click();
      await page.getByText("火球术 × 2").waitFor();
      await button("重置").click();
      await button("卡组表现").click();
      await page.getByLabel("战绩排序").selectOption("rate");
      const groups = page.locator("button.record-columns");
      expect(await groups.first().textContent()).toContain("冰法");
      if ((globalThis as any).process.env.MODEL_CAPTURE)
        await page.screenshot({
          path: (globalThis as any).process.env.MODEL_CAPTURE + "/records.png",
        });
      await groups.last().click();
      await page.getByText("共 2 局").waitFor();
      expect(await summary.textContent()).toContain("净胜场-1");
      await button("对阵职业").click();
      await groups.first().click();
      await page.getByText("共 2 局").waitFor();
      await button("重置").click();
      await page.getByLabel("搜索战绩").fill("冰法");
      await page.getByText("共 1 局").waitFor();
      for (const [width, height] of [
        [1180, 700],
        [3840, 2054],
      ]) {
        await page.setViewportSize({ width, height });
        await button("清空战绩").click();
        await page.getByText("清空全部 3 局战绩？").waitFor();
        await button("取消").click();
      }
      await button("清空战绩").click();
      await button("确认清空").click();
      await button("关闭").click();
      await button("历史战绩").click();
      await page.getByText("暂无战绩").waitFor();
    } finally {
      await page.close();
    }
  }, 60000);
  test("settings switch every theme live and restore the last choice", async () => {
    const page = await open("many");
    try {
      await page.setViewportSize({ width: 1180, height: 700 });
      const home = async () => {
        await idle(page);
        await page.evaluate(() => (window as any).harness.home());
        await page.locator(".tavern").waitFor();
      };
      await page.evaluate(() =>
        localStorage.setItem("old-days.theme.v1", "invalid"),
      );
      await home();
      const root = page.locator("html");
      expect(await root.getAttribute("data-theme")).toBe("D");
      await page.getByRole("button", { name: "设置", exact: true }).click();
      const picker = page.getByLabel("界面主题");
      const surfaces = new Set<string>();
      const layouts = new Set<string>();
      for (const id of "ABCDEFGHIJK") {
        await picker.selectOption(id);
        await page.waitForFunction(
          (key) => document.documentElement.dataset.theme === key,
          id,
        );
        layouts.add(
          await page.evaluate(() =>
            JSON.stringify(
              Array.from(
                document.querySelectorAll(
                  ".topbar button, .tavern h2, .tavern button, .tavern svg, .media-panel, .media-panel select",
                ),
                (el) => {
                  const { x, y, width, height } = el.getBoundingClientRect();
                  const { borderRadius, clipPath, font, writingMode } =
                    getComputedStyle(el);
                  return [
                    x,
                    y,
                    width,
                    height,
                    borderRadius,
                    clipPath,
                    font,
                    writingMode,
                  ];
                },
              ),
            ),
          ),
        );
        surfaces.add(
          await page
            .locator(".tavern")
            .evaluate((el) => getComputedStyle(el).backgroundImage),
        );
        expect(
          await page
            .locator(".tavern")
            .evaluate(
              (el) =>
                el.scrollHeight <= el.clientHeight + 1 &&
                el.scrollWidth <= el.clientWidth + 1,
            ),
        ).toBe(true);
      }
      expect(layouts.size).toBe(1);
      expect(surfaces.size).toBeGreaterThanOrEqual(8);
      await page.getByRole("button", { name: "完成", exact: true }).click();
      await page.reload();
      await home();
      expect(await root.getAttribute("data-theme")).toBe("K");
    } finally {
      await page.close();
    }
  }, 60000);
  test("home centers three versions and changes decks independently of setup", async () => {
    const page = await open("many");
    try {
      await idle(page);
      await page.evaluate(() => (window as any).harness.home());
      const group = page.getByRole("group", { name: "游戏版本" });
      await group.waitFor();
      expect(await group.getByRole("button").count()).toBe(3);
      expect(await page.locator(".topbar [data-version]").count()).toBe(0);
      for (const [width, height, label, name] of [
        [1180, 740, "经典", "冰法"],
        [1680, 1000, "纳克萨玛斯", "科学家冰法"],
        [2100, 1160, "地精大战侏儒", "机械法"],
        [3840, 2054, "经典", "冰法"],
      ] as const) {
        await page.setViewportSize({ width, height });
        await group.getByRole("button", { name: label, exact: true }).click();
        await page
          .locator(".tavern-pair")
          .getByText(name, { exact: true })
          .waitFor();
        expect(
          await group
            .locator('[aria-current="true"]')
            .getAttribute("aria-label"),
        ).toBe(label);
        expect(
          await page.locator("#setup-panel").getAttribute("aria-hidden"),
        ).toBe("true");
        if ((globalThis as any).process.env.OLDDAYS_HOME_QA)
          await page.screenshot({
            path:
              (globalThis as any).process.env.OLDDAYS_HOME_QA +
              "/home-" +
              width +
              ".png",
          });
        expect(await page.getByText("⚙ 开局设置").count()).toBe(0);
        for (const side of ["我的", "对手"]) {
          await page
            .getByRole("button", { name: "选择" + side + "卡组" })
            .click();
          expect(await page.locator("#hero-class").isVisible()).toBe(
            side === "我的",
          );
          expect(await page.locator("#opponent-class").isVisible()).toBe(
            side === "对手",
          );
          await page.getByRole("button", { name: "完成选择" }).click();
        }
        expect(
          await group.evaluate((el) => getComputedStyle(el).userSelect),
        ).toBe("none");
        expect(
          await group.evaluate((el) =>
            el.dispatchEvent(
              new MouseEvent("contextmenu", {
                cancelable: true,
                bubbles: true,
              }),
            ),
          ),
        ).toBe(false);
        await page.keyboard.press("F11");
        await page.waitForFunction(
          () => (window as any).harness.fullscreen === true,
        );
        await page.keyboard.press("F11");
        await page.waitForFunction(
          () => (window as any).harness.fullscreen === false,
        );
        const box = await group.boundingBox();
        expect(Math.abs(box!.x + box!.width / 2 - width / 2)).toBeLessThan(2);
        expect(
          await page
            .locator(".tavern")
            .evaluate(
              (el) =>
                el.scrollHeight <= el.clientHeight &&
                el.scrollWidth <= el.clientWidth,
            ),
        ).toBe(true);
      }
    } finally {
      await page.close();
    }
  }, 60000);
  test("real pointer drags submit one legal attack or insertion and preserve clicks", async () => {
    const page = await open("many");
    try {
      await page.addStyleTag({ url: base + "src/battle-ui.css?direct" });
      await page.evaluate(() => (window as any).harness.drag());
      const attack = page.locator(".minion"),
        card = page.locator(".hand-card");
      const move = async (
        source: typeof card,
        target: typeof card,
        offset?: number,
      ) => {
        await source.hover();
        const box = (await target.boundingBox())!;
        await page.mouse.down();
        await page.mouse.move(
          box.x + (offset ?? box.width / 2),
          box.y + box.height / 2,
          { steps: 8 },
        );
        await page
          .locator(".aim-line")
          .waitFor({ state: "attached", timeout: 1500 });
        await page.mouse.up();
      };
      await move(attack, page.locator(".hero"));
      await move(card, page.locator(".board-row"), 10);
      await move(card, page.locator(".board-row"), 510);
      await move(attack, card);
      await card.click();
      await page.setViewportSize({ width: 2560, height: 1370 });
      await page.locator(".table").evaluate((el) => {
        (el as HTMLElement).style.zoom = "1.5";
      });
      await move(attack, page.locator(".hero"));
      await move(card, page.locator(".board-row"), 10);
      const calls = await page.evaluate(() => (window as any).harness.calls);
      expect(calls).toMatchObject([
        {
          kind: "submit",
          action: { type: "Attack", defender: { Hero: "Two" } },
        },
        { kind: "submit", action: { position: 0 } },
        { kind: "submit", action: { position: 1 } },
        { kind: "cancel" },
        "click",
        {
          kind: "submit",
          action: { type: "Attack", defender: { Hero: "Two" } },
        },
        { kind: "submit", action: { position: 0 } },
      ]);
    } finally {
      await page.close();
    }
  }, 30000);
  test("favorite decks survive reopening and can be filtered", async () => {
    const page = await open("many");
    try {
      await page.getByRole("button", { name: "收藏卡组" }).click();
      await page.reload();
      await page.getByLabel("常用卡组").selectOption("stars");
      expect(await page.locator(".deck-library-entries li").count()).toBe(1);
      await page.getByRole("button", { name: "收藏卡组" }).click();
      expect(await page.locator(".deck-library-entries li").count()).toBe(0);
    } finally {
      await page.close();
    }
  }, 30000);
  test("live log follows replacements, waits while reading and resumes at the end", async () => {
    const page = await open("many");
    try {
      const change = async (start: number, count: number) => {
        await page.evaluate(
          ([start, count]) => (window as any).harness.log(start, count),
          [start, count],
        );
        await page
          .locator(".live-log .log-entry")
          .last()
          .getByText("回合 " + (start + count - 1), { exact: true })
          .waitFor({ state: "attached" });
      };
      const box = page.locator(".live-log");
      const gap = () =>
        box.evaluate((el) => el.scrollHeight - el.clientHeight - el.scrollTop);
      await change(0, 50);
      expect(await gap()).toBeLessThan(2);
      await box.evaluate((el) => (el.scrollTop = 80));
      await page.evaluate(
        () =>
          new Promise<void>((resolve) =>
            requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
          ),
      );
      await change(0, 60);
      expect(await box.evaluate((el) => el.scrollTop)).toBe(80);
      await box.evaluate((el) => (el.scrollTop = el.scrollHeight));
      await page.evaluate(
        () =>
          new Promise<void>((resolve) =>
            requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
          ),
      );
      await change(0, 70);
      expect(await gap()).toBeLessThan(2);
      await change(1, 70);
      expect(await gap()).toBeLessThan(2);
    } finally {
      await page.close();
    }
  }, 30000);
  test("model connection alert is centered on the scaled table with either log state", async () => {
    const page = await browser.newPage();
    try {
      await page.setContent(
        '<div class="app-shell"><header class="topbar"></header><main class="game-layout log-open"><section class="table"><div class="model-blocked" role="alert"><strong>模型等待响应 · 超时（WinHTTP 12002）</strong><button>重试</button><button>切回传统 AI</button></div></section></main></div>',
      );
      for (const css of ["style", "assistant", "battle-ui"])
        await page.addStyleTag({ url: base + "src/" + css + ".css?direct" });
      for (const [width, height] of [
        [1180, 740],
        [1920, 1080],
        [2560, 1370],
        [3840, 2160],
      ]) {
        await page.setViewportSize({ width, height });
        for (const open of [true, false]) {
          const ok = await page.evaluate((open) => {
            document.querySelector("main")!.className = open
              ? "game-layout log-open"
              : "game-layout log-closed";
            const rect = (s: string) =>
              document.querySelector(s)!.getBoundingClientRect();
            const table = rect(".table"),
              box = rect(".model-blocked");
            return (
              Math.abs((table.left + table.right - box.left - box.right) / 2) <
                1 &&
              Math.abs((table.top + table.bottom - box.top - box.bottom) / 2) <
                1 &&
              box.left > table.left &&
              box.right < table.right &&
              [...document.querySelectorAll("button")].every((b) => {
                const r = b.getBoundingClientRect();
                return (
                  document.elementFromPoint(
                    r.x + r.width / 2,
                    r.y + r.height / 2,
                  ) === b
                );
              })
            );
          }, open);
          expect(ok, [width, height, open].join("/")).toBe(true);
        }
      }
    } finally {
      await page.close();
    }
  }, 60000);
  test("choice controls stay in the middle row with full boards and varying window heights", async () => {
    const page = await browser.newPage();
    try {
      const hero =
        '<div class="hero-row"><div class="hero-cluster"><span class="hero-stock"><span class="stock-item"><small>牌库</small><b>5</b></span><span class="stock-item"><small>手牌</small><b>6</b></span></span></div><div class="hero-resources"></div><div class="status-row"></div></div>';
      const board =
        '<div class="board-row">' +
        '<div class="minion-slot"><button class="minion card-face">随从</button></div>'.repeat(
          7,
        ) +
        "</div>";
      const bar =
        '<div class="turn-bar choosing"><div class="turn-info"><span>第 17 回合</span></div><button class="turn-timer">本回合 90 秒</button><div class="turn-actions"><div class="branch-pick"><button class="quiet">使所有其他友方随从获得+2/+2</button><button class="quiet">召唤两个2/2并具有嘲讽的树人</button></div><button class="quiet">取消选择</button></div></div>';
      await page.setContent(
        '<div class="app-shell"><header class="topbar"></header><main class="game-layout"><section class="table"><div class="opponent-hand"></div>' +
          hero +
          board +
          bar +
          board +
          hero +
          '<div class="hand">' +
          '<div class="hand-slot"><button class="hand-card card-face">手牌</button></div>'.repeat(
            10,
          ) +
          "</div></section></main></div>",
      );
      for (const css of ["style", "battle-ui"])
        await page.addStyleTag({ url: base + "src/" + css + ".css?direct" });
      for (const [width, height] of [
        [1040, 740],
        [1180, 740],
        [1281, 740],
        [1366, 768],
        [1600, 900],
        [1920, 800],
        [1920, 1080],
        [2560, 1370],
        [2560, 1440],
        [3440, 1440],
        [3840, 2054],
        [3840, 2160],
      ]) {
        await page.setViewportSize({ width, height });
        for (const open of [true, false]) {
          const errors = await page.evaluate((open) => {
            document.querySelector("main")!.className =
              "game-layout log-" + (open ? "open" : "closed");
            const rect = (s: string) =>
              document.querySelector(s)!.getBoundingClientRect();
            const bar = rect(".turn-bar"),
              table = rect(".table");
            const problems: string[] = [];
            if (innerWidth >= 1920 && innerHeight >= 1080) {
              const card = rect(".minion"),
                first = rect(".opponent-hand"),
                last = rect(".hand");
              const scale = card.height / table.height;
              if (
                scale < 0.15 ||
                table.width < innerWidth * 0.79 ||
                last.bottom - first.top < table.height * 0.89 ||
                first.top < table.top ||
                last.bottom > table.bottom
              )
                problems.push(JSON.stringify({ table, card, first, last }));
            }
            const buttons = [...document.querySelectorAll(".turn-bar button")];
            for (const el of buttons) {
              const r = el.getBoundingClientRect();
              if (
                r.top < bar.top ||
                r.bottom > bar.bottom ||
                el.scrollWidth > el.clientWidth + 1 ||
                el.scrollHeight > el.clientHeight + 1 ||
                document.elementFromPoint(
                  r.x + r.width / 2,
                  r.y + r.height / 2,
                ) !== el
              )
                problems.push(el.textContent!);
            }
            for (const el of document.querySelectorAll(".minion,.hand-card")) {
              const r = el.getBoundingClientRect();
              if (
                r.top < table.top ||
                r.bottom > table.bottom ||
                r.left < table.left ||
                r.right > table.right ||
                (r.bottom > bar.top && r.top < bar.bottom)
              ) {
                problems.push(el.className);
                break;
              }
            }
            const mid = (s: string) => rect(s).top + rect(s).height / 2;
            if (Math.abs(mid(".stock-item small") - mid(".stock-item b")) > 0.5)
              problems.push("stock");
            return problems;
          }, open);
          expect(errors, [width, height, open].join("/")).toEqual([]);
        }
      }
    } finally {
      await page.close();
    }
  }, 60000);
  test("timer and heroes stay centered with symmetric resources and powers", async () => {
    const page = await browser.newPage();
    const hero = `<div class="hero-row"><div class="hero-cluster"><span class="hero-stock"><span class="stock-item"><small>牌库</small><b>30</b></span><span class="stock-item"><small>手牌</small><b>10</b></span></span><div class="hero-plate"><button class="hero">英雄</button></div><div class="power-slot"><button class="power">生命分流</button></div></div></div>`;
    try {
      await page.setContent(
        `<div class="app-shell"><main class="game-layout"><section class="table">${hero}<div class="turn-bar"><div class="turn-info"><span>第 17 回合</span></div><button class="turn-timer">本回合 90 秒</button><div class="turn-actions"><button>取消选择</button><button class="end-turn">结束回合</button></div></div>${hero}</section></main></div>`,
      );
      for (const css of ["style", "battle-ui"])
        await page.addStyleTag({ url: base + "src/" + css + ".css?direct" });
      for (const width of [1040, 1280, 1281, 1920, 2560]) {
        await page.setViewportSize({
          width,
          height: width === 1040 ? 740 : 900,
        });
        for (const open of [true, false]) {
          const errors = await page.evaluate((open) => {
            document.querySelector("main")!.className =
              "game-layout log-" + (open ? "open" : "closed");
            const mid = (b: DOMRect) => b.x + b.width / 2;
            const center = mid(
              document.querySelector(".table")!.getBoundingClientRect(),
            );
            const differences = [
              mid(
                document.querySelector(".turn-timer")!.getBoundingClientRect(),
              ) - center,
            ];
            for (const row of document.querySelectorAll(".hero-row")) {
              const rect = (name: string) =>
                row.querySelector(name)!.getBoundingClientRect();
              const stock = rect(".hero-stock"),
                power = rect(".power");
              differences.push(
                mid(rect(".hero")) - center,
                mid(stock) + mid(power) - 2 * center,
                stock.width - power.width,
                stock.height - power.height,
                stock.y - power.y,
                stock.y +
                  stock.height / 2 -
                  rect(".hero").y -
                  rect(".hero").height / 2,
              );
            }
            return differences;
          }, open);
          expect(errors).toHaveLength(13);
          expect(Math.max(...errors.map(Math.abs))).toBeLessThan(1);
        }
      }
    } finally {
      await page.close();
    }
  }, 30000);
  test("browse omits sources, copy and comparison", async () => {
    const page = await open("many");
    try {
      await idle(page);
      expect(await page.getByRole("button", { name: "GvG 牌表" }).count()).toBe(
        0,
      );
      await page.getByLabel("筛选卡池").selectOption("old-pool");
      await page.getByLabel("筛选职业").selectOption("Mage");
      expect(await page.getByText("卡组来源").count()).toBe(0);
      expect(await page.getByLabel("对比同职业牌表").count()).toBe(0);
      expect(await page.getByLabel("可复制牌表").count()).toBe(0);
    } finally {
      await page.close();
    }
  });
  test("search by card before grouping, preview, switch pools and confirm removal", async () => {
    const page = await open("many");
    await idle(page);
    const button = (name: string) =>
      page.getByRole("button", { name, exact: true });
    const list = page.locator(".deck-library-entries li");
    expect(await page.getByLabel("筛选来源").count()).toBe(0);
    expect(await page.getByLabel("筛选卡池").inputValue()).toBe("old-pool");
    expect(await list.count()).toBe(30);
    await page.getByLabel("筛选卡池").selectOption("");
    expect(await list.count()).toBe(31);
    await page.getByLabel("筛选卡池").selectOption("old-pool");
    await page.getByLabel("筛选职业").selectOption("Mage");
    expect(await list.count()).toBe(15);
    await page.getByLabel("搜索卡组或卡牌").fill("own");
    expect(await list.count()).toBe(15);
    await button("预览卡组：预设3").click();
    expect(await page.getByLabel("2费 2 张").count()).toBe(1);
    expect(await page.getByLabel("7+费 1 张").count()).toBe(1);
    expect(await page.evaluate(() => (window as any).harness.selected)).toEqual(
      [],
    );
    await button("选择卡组：预设3").click();
    expect(
      await page.evaluate(() => (window as any).harness.selected[0].id),
    ).toBe("builtin-3");
    await button("编辑").click();
    expect(await button("复制并编辑").count()).toBe(0);
    expect(
      await page.evaluate(() =>
        (window as any).harness.selected
          .slice(1)
          .map((d: { mode: string }) => d.mode),
      ),
    ).toEqual(["edit"]);
    await button("重置").click();
    expect(await page.getByLabel("筛选卡池").inputValue()).toBe("old-pool");
    await page.getByLabel("筛选卡池").selectOption("classic");
    expect(await list.count()).toBe(1);
    await page.locator(".library-extra summary").click();
    await button("删除").click();
    await button("取消").click();
    expect(await page.evaluate(() => (window as any).harness.calls)).toEqual(
      [],
    );
    await page.locator(".library-extra summary").click();
    await button("删除").click();
    await button("确认删除").click();
    await idle(page);
    expect(await page.evaluate(() => (window as any).harness.calls)).toEqual([
      ["delete", "saved"],
    ]);
    expect(await page.getByText("没有符合条件的卡组").count()).toBe(1);
    await button("重置").click();
    for (const width of [1280, 920, 680, 390]) {
      await page.setViewportSize({ width, height: 700 });
      expect(
        await page
          .locator(".deck-library")
          .evaluate((el) => el.scrollWidth <= el.clientWidth + 1),
      ).toBe(true);
    }
    await page.close();
  }, 35000);
  test("directory changes require an absolute path and allow returning to Documents", async () => {
    const page = await open();
    await idle(page);
    await page.getByRole("button", { name: "管理与备份" }).click();
    await page.getByText("更改卡组目录").click();
    const input = page.getByLabel("卡组文件夹完整路径");
    const apply = page.getByRole("button", { name: "切换到此目录" });
    await input.fill("relative");
    await apply.click();
    expect(await page.getByRole("alert").textContent()).toContain("完整路径");
    await input.fill("D:/自定义/卡组");
    await apply.click();
    await idle(page);
    expect(
      await page.getByText("D:/自定义/卡组", { exact: true }).count(),
    ).toBe(1);
    await page.getByRole("button", { name: "使用默认目录" }).click();
    await idle(page);
    expect(
      await page.getByText("C:/Documents/decks", { exact: true }).count(),
    ).toBe(1);
    expect(await page.evaluate(() => (window as any).harness.changed)).toBe(2);
    await page.close();
  }, 20000);
  test("cross-pool selection, paths, single/full export, restore counts and collision notices", async () => {
    const page = await open();
    await idle(page);
    expect(
      await page.getByText("C:/synthetic/decks", { exact: true }).count(),
    ).toBe(1);
    expect(await page.getByText("共 2 组，可用 1 组").count()).toBe(1);
    expect(await page.getByText("不可用：历史职业不可用").count()).toBe(1);
    expect(
      await page
        .getByRole("button", { name: "选择卡组：历史记录", exact: true })
        .isDisabled(),
    ).toBe(true);
    await page
      .getByRole("button", { name: "选择卡组：$用户名称", exact: true })
      .click();
    expect(
      await page.evaluate(() => (window as any).harness.selected[0]),
    ).toMatchObject({
      id: "saved",
      release_id: "old-pool",
      class: "Mage",
      name: "$用户名称",
    });
    await page.getByRole("button", { name: "预览卡组：历史记录" }).click();
    await page.locator(".library-extra summary").click();
    await page
      .getByRole("button", { name: "导出卡组：历史记录", exact: true })
      .click();
    await idle(page);
    expect(
      await page.evaluate(() => (window as any).harness.calls.at(-1)),
    ).toEqual(["export", ["unknown"]]);
    expect(
      await page.getByText("C:/synthetic/backup.json", { exact: true }).count(),
    ).toBe(1);
    expect(
      await page.getByText("C:/synthetic/backup.txt", { exact: true }).count(),
    ).toBe(1);
    await page.getByRole("button", { name: "管理与备份" }).click();
    await page
      .getByRole("button", {
        name: "导出整个卡组库（JSON + 文本）",
        exact: true,
      })
      .click();
    await idle(page);
    expect(
      await page.evaluate(() => (window as any).harness.calls.at(-1)),
    ).toEqual(["export", null]);
    expect(await page.getByText("已导出 2 组", { exact: true }).count()).toBe(
      1,
    );
    await page
      .getByRole("button", { name: "打开卡组目录", exact: true })
      .click();
    await page
      .getByLabel("备份文件绝对路径", { exact: true })
      .fill("relative.json");
    await page.getByRole("button", { name: "恢复备份", exact: true }).click();
    await idle(page);
    expect(await page.getByRole("alert").textContent()).toContain("绝对路径");
    await page
      .getByLabel("备份文件绝对路径", { exact: true })
      .fill("C:/synthetic/restore.json");
    await page.getByRole("button", { name: "恢复备份", exact: true }).click();
    await idle(page);
    expect(
      await page
        .getByText("恢复完成：导入 1 组，跳过重复 2 组。冲突详情见提示。")
        .count(),
    ).toBe(1);
    expect(await page.getByText("ID 冲突已保留为新记录").count()).toBe(1);
    expect(await page.getByText("共 2 组，可用 1 组").count()).toBe(1);
    await page.getByRole("button", { name: "浏览卡组" }).click();
    expect(await page.locator(".deck-library-entries li").count()).toBe(2);
    expect(await page.evaluate(() => (window as any).harness.changed)).toBe(1);
    expect(
      await page.evaluate(() => (window as any).harness.calls.at(-1)),
    ).toEqual(["import", "C:/synthetic/restore.json"]);
    await page.getByRole("button", { name: "管理与备份" }).click();
    await page.getByText("清理同卡池重复项（1 副）").click();
    await page.getByRole("button", { name: "备份并清理 1 副重复卡组" }).click();
    await idle(page);
    expect(await page.getByText(/已备份整个卡组库/).count()).toBe(1);
    expect(
      await page.evaluate(() =>
        (window as any).harness.calls
          .at(-2)[2][0]
          .map((d: { id: string }) => d.id),
      ),
    ).toEqual(["saved", "restored"]);
    await page.close();
  });
  test("empty, error, retry and Escape close remain accessible", async () => {
    const empty = await open("empty");
    await idle(empty);
    expect(
      await empty
        .getByText("卡组库为空。先保存卡组，或在「管理与备份」中恢复备份。")
        .count(),
    ).toBe(1);
    await empty.getByRole("button", { name: "管理与备份" }).click();
    expect(
      await empty
        .getByRole("button", {
          name: "导出整个卡组库（JSON + 文本）",
          exact: true,
        })
        .isDisabled(),
    ).toBe(true);
    await empty.close();
    const page = await open("error");
    await idle(page);
    expect(await page.getByRole("alert").textContent()).toContain(
      "模拟加载失败",
    );
    await page.evaluate(() => {
      (window as any).harness.fail = false;
    });
    await page.getByRole("button", { name: "刷新卡组库", exact: true }).click();
    await idle(page);
    expect(await page.getByText("共 2 组，可用 1 组").count()).toBe(1);
    await page.keyboard.press("Escape");
    await page.getByRole("dialog").waitFor({ state: "detached" });
    await page.close();
  });
  test("removal works with a filtered pool and updates the mana curve", async () => {
    const page = await open("builder");
    await page.setViewportSize({ width: 1180, height: 740 });
    const picked = page.getByRole("list", { name: "已选卡牌" });
    await page.getByLabel("加入OWN", { exact: true }).click();
    await page.getByLabel("加入NEUTRAL", { exact: true }).click();
    expect(await picked.locator("li").count()).toBe(2);
    expect(await page.getByLabel("2费 2 张").count()).toBe(1);
    expect(await page.getByLabel("7+费 1 张").count()).toBe(1);
    await page.getByLabel("职业筛选").selectOption("Neutral");
    expect(await page.locator("[data-card-id=OWN]").count()).toBe(0);
    const remove = picked.getByRole("button", {
      name: "从已选卡牌移除一张OWN",
    });
    await remove.hover();
    expect(await page.getByRole("tooltip").textContent()).toContain(
      "2 费 · OWN",
    );
    await remove.click();
    expect(await page.getByLabel("2费 1 张").count()).toBe(1);
    expect(await picked.locator("li").first().textContent()).toContain("×1");
    await remove.click();
    expect(await remove.count()).toBe(0);
    expect(await page.getByRole("tooltip").count()).toBe(0);
    expect(await page.getByLabel("2费 0 张").count()).toBe(1);
    expect(await page.getByText("已选 1 / 30 张").count()).toBe(1);
    expect(
      await page
        .locator(".deck-workspace")
        .evaluate((el) => el.scrollWidth <= el.clientWidth),
    ).toBe(true);
    await page
      .getByRole("button", { name: "从已选卡牌移除一张NEUTRAL" })
      .click();
    expect(await picked.textContent()).toContain("从卡池中加入卡牌");
    await page.close();
  }, 15000);
  test("class filtering leaves draft, name, required size and limits untouched and resets on class/release switch", async () => {
    const page = await open("builder");
    expect(await page.locator("[data-card-id]").count()).toBe(2);
    expect(await page.getByText("已选 1 / 30 张").count()).toBe(1);
    expect(
      await page.getByLabel("卡组名称", { exact: true }).inputValue(),
    ).toBe("$用户名称");
    expect(await page.locator("[data-card-id=OWN] strong").textContent()).toBe(
      "OWN",
    );
    await page.getByLabel("职业筛选", { exact: true }).selectOption("Neutral");
    expect(await page.locator("[data-card-id]").count()).toBe(1);
    expect(await page.locator("[data-card-id=NEUTRAL]").count()).toBe(1);
    expect(await page.getByText("已选 1 / 30 张").count()).toBe(1);
    await page.getByRole("button", { name: "清除筛选", exact: true }).click();
    expect(await page.locator("[data-card-id]").count()).toBe(2);
    await page.getByLabel("职业筛选", { exact: true }).selectOption("Own");
    await page.evaluate(() => {
      (window as any).harness.builder("Warrior", "other-pool");
    });
    await page.waitForFunction(
      () =>
        (
          document.querySelector(
            "select[aria-label=职业筛选]",
          ) as HTMLSelectElement
        )?.value === "OwnAndNeutral",
    );
    expect(await page.locator("[data-card-id=OFF]").count()).toBe(1);
    expect(await page.locator("[data-card-id=OWN]").count()).toBe(0);
    expect(await page.getByText("已选 1 / 30 张").count()).toBe(1);
    await page.close();
  });
});
