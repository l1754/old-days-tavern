// Requires prepare_poisonous's accepted-action checkpoint in the backed-up QA slot.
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
  const boot = await assertTarget(page);
  const errors = []; page.on('pageerror', e => errors.push(e.message));
  const invoke = (name, args) => page.evaluate(({ name, args }) => window.__TAURI_INTERNALS__.invoke(name, args), { name, args });
  const snap = () => invoke('get_snapshot');
  const click=async name=>{if(['保存对局','读取存档','恢复上一份','导出回放','观看回放'].includes(name)){const s=page.locator('details.battle-menu:not([open])>summary');if(await s.count())await s.click();}await page.getByRole('button',{name,exact:true}).click();};
  async function stable(predicate) {
    for (let i = 0; i < 100; i++) {
      const s = await snap();
      if (s && !s.computer_pending && predicate(s)) {
        await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor();
        return s;
      }
      await page.waitForTimeout(100);
    }
    throw Error('Poisonous checkpoint did not stabilize');
  }
  await click('读取存档');
  let state = await stable(s => s.observation.release.release_id === 'tgt-9786-poisonous-v1');
  const initial = state, cobras = state.observation.players[0].board.filter(m => m.poisonous && m.can_attack);
  const sunwalker = state.observation.players[1].board.find(m => m.card_id === 'EX1_032' && m.divine_shield);
  if (cobras.length !== 2 || !sunwalker || state.observation.minions_died_this_turn !== 0) throw Error('Wrong poisonous checkpoint');
  const target = { Minion: sunwalker.handle };
  for (let i = 0; i < 2; i++) {
    const view = state.observation, source = { Minion: cobras[i].handle };
    if (!view.legal_actions.some(a => a.action.type === 'Attack' && isDeepStrictEqual(a.action.attacker, source) && isDeepStrictEqual(a.action.defender, target))) throw Error('Missing attack action');
    await expect(page.locator(`.minion[data-handle="${cobras[i].handle}"] .minion-tag`)).toContainText('伤害消灭随从');
    await page.locator(`.minion[data-handle="${cobras[i].handle}"]`).click();
    await page.locator(`.minion[data-handle="${sunwalker.handle}"].targetable`).click();
    state = await stable(s => BigInt(s.observation.revision) > BigInt(view.revision));
    const events = state.log.at(-1).events;
    const damage = events.filter(e => e.Damaged).map(e => e.Damaged.amount);
    const deaths = events.filter(e => e.Died);
    const survivor = state.observation.players[1].board.find(m => m.handle === sunwalker.handle);
    if (i === 0) {
      if (!survivor || survivor.divine_shield || survivor.health !== 5 || deaths.length !== 1 || !events.some(e => e.ShieldLost) || !isDeepStrictEqual(damage, [4])) throw Error('Shielded hit incorrectly poisoned');
      if (state.observation.minions_died_this_turn !== 1) throw Error('First death count differs');
      await page.screenshot({ path: resolve('artifacts/desktop-poisonous-shield.png'), fullPage: true });
    } else {
      if (survivor || deaths.length !== 2 || !isDeepStrictEqual(damage, [2, 4]) || events.some(e => e.ShieldLost)) throw Error('Unshielded poison or retaliation differs');
      if (state.observation.minions_died_this_turn !== 3) throw Error('Poison death counted incorrectly');
    }
  }
  const view = state.observation, drake = view.hand.find(c => c.card_id === 'BRM_025');
  if (drake?.cost !== 3) throw Error('Poison deaths did not discount Drake');
  const action = view.legal_actions.find(a => a.action.type === 'PlayCard' && a.action.card === drake.handle)?.action;
  if (!action) throw Error('Discounted Drake is not legal');
  await page.locator(`.hand-card[data-handle="${drake.handle}"]`).click();
  if (action.position !== null) await page.locator(`.insert[data-position="${action.position}"]`).click();
  const after = await stable(s => BigInt(s.observation.revision) > BigInt(view.revision));
  if (after.observation.players[0].mana !== view.players[0].mana - 3) throw Error('Discounted payment differs');
  await page.screenshot({ path: resolve('artifacts/desktop-poisonous.png'), fullPage: true });
  await click('保存对局'); await page.locator('.file-toolbar').getByText('已保存：', { exact: false }).waitFor();
  await click('读取存档'); const restored = await stable(s => s.game_id !== after.game_id);
  if (!isDeepStrictEqual(restored.observation, after.observation) || !isDeepStrictEqual(restored.log, after.log)) throw Error('Poison restore drift');
  await invoke('export_replay'); await click('观看回放'); await click('跳到结尾');
  await expect(page.getByTestId('replay-position')).toHaveText(`${after.observation.revision} / ${after.observation.revision}`);
  const frame = await invoke('seek_replay', { position: Number(after.observation.revision), viewer: 'One' });
  if (!isDeepStrictEqual(frame.observation, { ...after.observation, legal_actions: [] })) throw Error('Poison replay drift');
  await click('返回牌桌');
  if (errors.length) throw Error(errors.join('\n'));
  const report = { version: boot.app_version, before: initial.observation.revision, after: after.observation.revision, checks: ['shield prevents poison', 'dying cobra still destroys', 'no fabricated damage', 'three actual deaths', 'discounted Drake payment', 'public poisonous label', 'save/load and replay'], errors };
  await writeFile(resolve('artifacts/desktop-poisonous-qa.json'), JSON.stringify(report, null, 2));
  console.log('Native poisonous QA passed:', JSON.stringify(report));
} finally { await browser.close(); }
