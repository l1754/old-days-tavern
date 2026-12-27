import { assertTarget } from './qa_target.mjs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { writeFile } from 'node:fs/promises';
import { isDeepStrictEqual } from 'node:util';
const require = createRequire(resolve('apps/desktop/package.json'));
const { chromium, expect } = require('@playwright/test');
const mode = process.argv[2];
if (!['mirror','execute'].includes(mode)) throw Error('Pass mirror or execute');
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
  const before = await stable(s => s.game_id !== previous?.game_id && s.observation.release.release_id === 'tgt-9786-class-spells-v1');
  const view = before.observation;
  const id = mode === 'mirror' ? 'CS2_027' : 'CS2_108';
  const card = view.hand.find(c=>c.card_id===id);
  if (!card) throw Error('Wrong class spell checkpoint');
  const handCard = page.locator(`.hand-card[data-handle="${card.handle}"]`);
  await expect(handCard).toContainText(mode==='mirror' ? '召唤 2 个镜像' : '消灭一个受伤的敌方随从');
  await handCard.click();
  if (mode==='execute') {
    const legal = view.legal_actions.find(a=>a.action.type==='PlayCard' && a.action.card===card.handle);
    if (!legal?.action.target || !('Minion' in legal.action.target)) throw Error('Missing damaged target');
    await page.locator(`.minion[data-handle="${legal.action.target.Minion}"].targetable`).click();
  }
  const after = await stable(s=>BigInt(s.observation.revision)>BigInt(view.revision));
  if (mode==='mirror') {
    const bodies=after.observation.players[0].board;
    if (bodies.length!==2 || bodies.some(m=>m.card_id!=='CS2_mirror' || m.attack!==0 || m.health!==2 || !m.taunt || m.can_attack)) throw Error('Mirror bodies mismatch');
  } else {
    if (after.observation.minions_died_this_turn!==view.minions_died_this_turn+1 || after.observation.players[1].board.length!==view.players[1].board.length-1) throw Error('Execute death mismatch');
  }
  await page.screenshot({path:resolve(`artifacts/desktop-${mode}.png`),fullPage:true});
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
  const report = {version:boot.app_version,before:view.revision,after:after.observation.revision,checks:[mode,'card text','resolution','save/load','replay'],errors};
  await writeFile(resolve(`artifacts/desktop-${mode}-qa.json`),JSON.stringify(report,null,2));
  console.log('Native class spell QA passed:',JSON.stringify(report));
} finally { await browser.close(); }
