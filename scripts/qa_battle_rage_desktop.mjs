import { assertTarget } from './qa_target.mjs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { writeFile } from 'node:fs/promises';
import { isDeepStrictEqual } from 'node:util';
const require = createRequire(resolve('apps/desktop/package.json'));
const { chromium, expect } = require('@playwright/test');

const id='EX1_392', name='战斗怒火';
const browser = await chromium.connectOverCDP('http://127.0.0.1:9223');
try {
  const page = browser.contexts().flatMap(c => c.pages()).find(p => p.url().includes('tauri.localhost'));
  const boot = await assertTarget(page), errors = [];
  page.on('pageerror', e => errors.push(e.message));
  const invoke = (name, args) => page.evaluate(({name,args}) => window.__TAURI_INTERNALS__.invoke(name,args), {name,args});
  const click=async name=>{if(['保存对局','读取存档','恢复上一份','导出回放','观看回放'].includes(name)){const s=page.locator('details.battle-menu:not([open])>summary');if(await s.count())await s.click();}await page.getByRole('button',{name,exact:true}).click();};
  async function stable(predicate) {
    for (let i=0;i<150;i++) {
      const s = await invoke('get_snapshot');
      if (s && !s.computer_pending && predicate(s)) {
        await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor();
        return s;
      }
      await page.waitForTimeout(100);
    }
    throw Error('Class spell checkpoint did not stabilize');
  }
  await page.keyboard.press('Escape');
  const previous = await invoke('get_snapshot');
  await click('读取存档');
  const before = await stable(s => s.game_id !== previous?.game_id && s.observation.release.release_id === 'tgt-9786-battle-rage-v1');
  const view = before.observation;
  await page.locator('#release-id').selectOption('tgt-9786-battle-rage-v1');
  await page.locator('#hero-class').selectOption('Warrior');
  await page.getByRole('button',{name:/^(编辑开局牌组|自定义牌组)$/}).click();
  const modal=page.getByRole('dialog',{name:'编辑开局牌组'});
  await modal.getByRole('textbox',{name:'搜索卡牌'}).fill(name);
  await expect(modal.locator(`[data-card-id="${id}"] p`)).toContainText('每有一个受伤的友方角色，便抽一张牌');
  await page.keyboard.press('Escape');
  await modal.waitFor({state:'hidden'});
  const card=view.hand.find(c=>c.card_id===id), player=view.players[0];
  const count=Number(player.health<30)+player.board.filter(m=>m.health<m.max_health).length;
  if(!card || card.cost!==2 || count<2) throw Error('Invalid Battle Rage checkpoint');
  const legal=view.legal_actions.find(a=>a.action.type==='PlayCard' && a.action.card===card.handle);
  if(!legal || legal.action.target!==null) throw Error('Battle Rage must not expose target selection');
  await page.locator(`.hand-card[data-handle="${card.handle}"]`).click();
  const after=await stable(s=>BigInt(s.observation.revision)>BigInt(view.revision));
  if(after.observation.players[0].mana!==player.mana-2 || after.observation.players[0].deck_count!==player.deck_count-count || after.observation.hand.length!==view.hand.length-1+count) throw Error('Draw count/payment mismatch');
  const draws=after.log.at(-1).events.filter(e=>e.Drawn?.player==='One');
  if(draws.length!==count) throw Error('Draw events mismatch');
  await page.screenshot({path:resolve(`artifacts/desktop-battle-rage.png`),fullPage:true});
  await click('保存对局');
  await page.locator('.file-toolbar').getByText('已保存：',{exact:false}).waitFor();
  await click('读取存档');
  const restored = await stable(s => s.game_id !== after.game_id);
  if (!isDeepStrictEqual(restored.observation,after.observation)) throw Error('Class spell save/load drift');
  await invoke('export_replay');
  await click('观看回放');
  await click('跳到结尾');
  const frame = await invoke('seek_replay',{position:Number(after.observation.revision),viewer:'One'});
  if (!isDeepStrictEqual(frame.observation,{...after.observation,legal_actions:[]})) throw Error('Class spell replay drift');
  await click('返回牌桌');
  if (errors.length) throw Error(errors.join('\n'));
  const report = {version:boot.app_version,before:view.revision,after:after.observation.revision,checks:['damaged friendly count','no chosen target','draw count','cost and payment','save/load','replay'],errors};
  await writeFile(resolve(`artifacts/desktop-battle-rage-qa.json`),JSON.stringify(report,null,2));
  console.log('Native class spell QA passed:',JSON.stringify(report));
} finally { await browser.close(); }
