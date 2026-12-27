import { assertTarget } from './qa_target.mjs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { writeFile } from 'node:fs/promises';
import { isDeepStrictEqual } from 'node:util';
const require = createRequire(resolve('apps/desktop/package.json'));
const { chromium, expect } = require('@playwright/test');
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
    throw Error('Equip checkpoint did not stabilize');
  }
  await page.keyboard.press('Escape');
  const previous = await invoke('get_snapshot');
  await click('读取存档');
  const before = await stable(s => s.game_id !== previous?.game_id && s.observation.release.release_id === 'tgt-9786-equip-v1');
  const view = before.observation, card = view.hand.find(c => c.card_id === 'EX1_398');
  if (!card || view.players[0].weapon?.card_id !== 'FP1_021') throw Error('Wrong equip checkpoint');
  const handCard = page.locator(`.hand-card[data-handle="${card.handle}"]`);
  await expect(handCard).toContainText('装备战斧（2/2）');
  await handCard.click();
  await page.getByRole('button', {name:'放在最左侧',exact:true}).click();
  const after = await stable(s => BigInt(s.observation.revision) > BigInt(view.revision));
  const own = after.observation.players[0], body = own.board.find(m => m.card_id === 'EX1_398');
  if (own.weapon?.card_id !== 'EX1_398t' || own.weapon.attack !== 2 || own.weapon.durability !== 2 || body?.health !== 2) throw Error('Weapon replacement or deathrattle sweep mismatch');
  const events = after.log.at(-1).events;
  if (!events.some(e => e.WeaponEquipped?.card === 'EX1_398t')) throw Error('Missing equip event');
  await page.screenshot({path:resolve('artifacts/desktop-equip.png'),fullPage:true});
  await click('保存对局');
  await page.locator('.file-toolbar').getByText('已保存：',{exact:false}).waitFor();
  await click('读取存档');
  const restored = await stable(s => s.game_id !== after.game_id);
  if (!isDeepStrictEqual(restored.observation,after.observation)) throw Error('Equip save/load drift');
  await invoke('export_replay');
  await click('观看回放');
  await click('跳到结尾');
  const frame = await invoke('seek_replay',{position:Number(after.observation.revision),viewer:'One'});
  if (!isDeepStrictEqual(frame.observation,{...after.observation,legal_actions:[]})) throw Error('Equip replay drift');
  await click('返回牌桌');
  if (errors.length) throw Error(errors.join('\n'));
  const report = {version:boot.app_version,before:view.revision,after:after.observation.revision,checks:['equip text','weapon replacement','old weapon deathrattle hits new body','save/load','replay'],errors};
  await writeFile(resolve('artifacts/desktop-equip-qa.json'),JSON.stringify(report,null,2));
  console.log('Native equip QA passed:',JSON.stringify(report));
} finally { await browser.close(); }
