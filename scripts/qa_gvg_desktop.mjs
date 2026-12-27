// Load prepare_gvg's public-action checkpoint into the QA slot before running.
import { assertTarget } from './qa_target.mjs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { writeFile } from 'node:fs/promises';
import { isDeepStrictEqual } from 'node:util';
const root = process.cwd(), require = createRequire(resolve(root, 'apps/desktop/package.json'));
const { chromium } = require('@playwright/test');
const browser = await chromium.connectOverCDP('http://127.0.0.1:9223');
try {
  const page = browser.contexts().flatMap(c => c.pages()).find(p => p.url().includes('tauri.localhost'));
  await assertTarget(page);
  const errors = []; page.on('pageerror', e => errors.push(e.message));
  const invoke = name => page.evaluate(name => window.__TAURI_INTERNALS__.invoke(name), name);
  const snap = () => invoke('get_snapshot');
  const click=async name=>{if(['保存对局','读取存档','恢复上一份','导出回放','观看回放'].includes(name)){const s=page.locator('details.battle-menu:not([open])>summary');if(await s.count())await s.click();}await page.getByRole('button',{name,exact:true}).click();};
  async function stable(predicate) {
    for (let i=0;i<100;i++) {
      const s = await snap();
      if(s && !s.computer_pending && predicate(s)) {
        await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor();
        return s;
      }
      await page.waitForTimeout(100);
    }
    throw Error('State did not stabilize');
  }
  await click('读取存档');
  await page.locator('.file-toolbar').getByText('存档已恢复', {exact:false}).waitFor();
  const before = await stable(s => s.observation.release.release_id === 'gvg-7234-slice-v1');
  const v = before.observation;
  const own = v.players[0].board.find(m => m.card_id === 'GVG_081' && m.stealth && m.can_attack);
  const enemy = v.players[1].board.find(m => m.card_id === 'GVG_081' && m.stealth);
  if(!own || !enemy || v.active_player !== 'One') throw Error('Wrong public checkpoint');
  for(const {action} of v.legal_actions) {
    const target = action.type === 'Attack' ? action.defender : action.target;
    if(target && 'Minion' in target && target.Minion === enemy.handle) throw Error('Enemy Stealth is targetable');
  }
  const attack = v.legal_actions.find(({action:a}) => a.type === 'Attack' && a.attacker.Minion === own.handle)?.action;
  if(!attack) throw Error('Stalker cannot attack');
  await page.locator(`.minion[data-handle="${own.handle}"]`).click();
  if(await page.locator(`.minion[data-handle="${enemy.handle}"].targetable`).count()) throw Error('Enemy Stealth highlighted');
  await page.screenshot({path:resolve(root,'artifacts/desktop-gvg-stealth-before.png'),fullPage:true});
  const target = attack.defender;
  await ('Hero' in target ? page.locator(`.hero[data-player="${target.Hero}"]`) : page.locator(`.minion[data-handle="${target.Minion}"]`)).click();
  const after = await stable(s => BigInt(s.observation.revision) > BigInt(v.revision));
  const survivor = after.observation.players[0].board.find(m => m.handle === own.handle);
  if(survivor?.stealth) throw Error('Attacking Stalker kept Stealth');
  if(!after.log.flatMap(b => b.events).some(e => e.Revealed)) throw Error('Missing reveal event');
  if(!after.observation.players[1].board.some(m => m.handle === enemy.handle && m.stealth)) throw Error('Uninvolved enemy lost Stealth');
  await click('保存对局'); await page.locator('.file-toolbar').getByText('已保存', {exact:false}).waitFor();
  await click('读取存档');
  const restored = await stable(s => s.game_id !== after.game_id);
  if(!isDeepStrictEqual(restored.observation,after.observation) || !isDeepStrictEqual(restored.log,after.log)) throw Error('Stealth restore differs');
  await page.screenshot({path:resolve(root,'artifacts/desktop-gvg-stealth-after.png'),fullPage:true});
  if(errors.length) throw Error(errors.join('\n'));
  const report={release:v.release.release_id,revision:restored.observation.revision,checks:['both Stalkers public','enemy target protection','UI highlight protection','own attack reveals','uninvolved enemy stays hidden','save/load observations and logs'],errors};
  await writeFile(resolve(root,'artifacts/desktop-gvg-qa.json'),JSON.stringify(report,null,2));
  console.log('Native GvG Stalker checkpoint QA passed:',JSON.stringify(report));
} finally { await browser.close(); }
