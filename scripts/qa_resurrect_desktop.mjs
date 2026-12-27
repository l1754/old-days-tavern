// Requires prepare_resurrect's accepted-action checkpoint in the QA slot.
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
  const boot = await assertTarget(page), errors = []; page.on('pageerror', e => errors.push(e.message));
  const invoke = (name, args) => page.evaluate(({ name, args }) => window.__TAURI_INTERNALS__.invoke(name, args), { name, args });
  const snap = () => invoke('get_snapshot'), click = name => page.getByRole('button', { name, exact: true }).click();
  async function stable(predicate) {
    for (let i = 0; i < 150; i++) {
      const s = await snap();
      if (s && !s.computer_pending && predicate(s)) {
        await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor(); return s;
      }
      await page.waitForTimeout(100);
    }
    throw Error('Resurrect checkpoint did not stabilize');
  }
  await page.keyboard.press('Escape');
  await page.waitForTimeout(200);
  const previous = await snap(); await click('读取存档');
  const before = await stable(s => s.game_id !== previous?.game_id && s.observation.release.release_id === 'tgt-9786-resurrect-v1');
  const v = before.observation;
  const kel = v.players[0].board.find(m => m.card_id === 'FP1_013');
  const bluegill = v.players[0].board.find(m => m.card_id === 'CS2_173');
  const croc = v.players[1].board.find(m => m.card_id === 'CS2_120');
  if (!kel || !bluegill || !croc) throw Error('Wrong resurrect checkpoint');
  if (!bluegill.can_attack || v.players[0].board.length !== 2 || v.players[1].board.length !== 1) throw Error('Resurrect checkpoint is not ready');
  if (v.minions_died_this_turn !== 0 || v.players[0].health !== 30 || v.players[1].health !== 30) throw Error('Resurrect checkpoint must start clean');
  const defs = boot.releases.find(r => r.id === 'tgt-9786-resurrect-v1').cards;
  const kelDef = defs.find(c => c.id === 'FP1_013');
  if (kelDef.cost !== 8 || kelDef.attack !== 6 || kelDef.health !== 8 || kelDef.rarity !== 'Legendary') throw Error('Kel\u0027Thuzad stats differ');
  if (!isDeepStrictEqual(kelDef.end_of_turn, [{ op: 'SummonMinionsDiedThisTurn' }])) throw Error('Kel\u0027Thuzad trigger differs');
  if (kelDef.deathrattle || (kelDef.effects ?? []).length) throw Error('Kel\u0027Thuzad must not carry other effects');
  // The deck panel renders the trigger wording (Phase 4AF lesson).
  await page.locator('#hero-class').selectOption('Warrior');
  await click('编辑开局牌组');
  const modal = page.getByRole('dialog', { name: '编辑开局牌组' }); await modal.waitFor();
  const search = modal.getByRole('textbox', { name: '搜索卡牌' });
  await search.fill(kelDef.name);
  const text = await modal.locator('[data-card-id="FP1_013"] p').textContent();
  if (!text?.includes('在每个回合结束时，召唤所有在本回合中死亡的友方随从')) throw Error('Trigger text missing for FP1_013');
  if (!text?.includes('传说')) throw Error('Legendary marker missing');
  await page.keyboard.press('Escape'); await modal.waitFor({ state: 'hidden' });
  // The trade kills our Bluegill Warrior while Kel'Thuzad watches.
  await page.locator(`.minion[data-handle="${bluegill.handle}"]`).click();
  await page.locator(`.minion[data-handle="${croc.handle}"].targetable`).click();
  const traded = await stable(s => BigInt(s.observation.revision) > BigInt(v.revision));
  const tradeEvents = traded.log.at(-1).events;
  if (!isDeepStrictEqual(tradeEvents.filter(e => e.Died).map(e => e.Died.card), ['CS2_173'])) throw Error('Only the Bluegill must die');
  if (tradeEvents.some(e => e.Summoned?.card === 'CS2_173')) throw Error('Nothing revives during the turn');
  if (!isDeepStrictEqual(traded.observation.died_this_game, ['CS2_173'])) throw Error('The death list must be public');
  if (traded.observation.players[0].board.length !== 1) throw Error('The board must hold only Kel\u0027Thuzad');
  // Ending the turn runs the trigger.
  await click('结束回合');
  const ended = await stable(s => s.game_id === traded.game_id && BigInt(s.observation.revision) > BigInt(traded.observation.revision));
  const batch = ended.log.find(b => b.actor === 'One' && BigInt(b.sequence) >= BigInt(traded.log.at(-1).sequence) && b.events.some(e => e.Summoned));
  if (!batch) throw Error('The end of turn must summon the fallen body');
  const summoned = batch.events.filter(e => e.Summoned).map(e => e.Summoned.card);
  if (!isDeepStrictEqual(summoned, ['CS2_173'])) throw Error(`Revival differs: ${summoned}`);
  if (!batch.events.some(e => e.TurnStarted)) throw Error('The trigger resolves before the next turn starts');
  const revived = batch.events.findIndex(e => e.Summoned);
  const nextTurn = batch.events.findIndex(e => e.TurnStarted);
  if (revived > nextTurn) throw Error('The revival must happen at the end of the ending turn');
  if (!(await page.locator('.event-log').textContent())?.includes('召唤了')) throw Error('Summon log line is missing');
  const after = await stable(s => s.game_id === ended.game_id && s.observation.active_player === 'One' && s.observation.players[0].board.some(m => m.card_id === 'CS2_173'));
  if (!after.observation.players[0].board.some(m => m.card_id === 'FP1_013')) throw Error('Kel\u0027Thuzad must survive his own trigger');
  if (after.observation.players[0].board.filter(m => m.card_id === 'CS2_173').length < 1) throw Error('A revived Bluegill must stand');
  await page.screenshot({ path: resolve('artifacts/desktop-resurrect.png'), fullPage: true });
  await click('保存对局'); await page.locator('.file-toolbar').getByText('已保存：', { exact: false }).waitFor();
  await click('读取存档'); const restored = await stable(s => s.game_id !== after.game_id);
  if (!isDeepStrictEqual(restored.observation, after.observation) || !isDeepStrictEqual(restored.log, after.log)) throw Error('Resurrect restore drift');
  await invoke('export_replay'); await click('观看回放'); await click('跳到结尾');
  await expect(page.getByTestId('replay-position')).toHaveText(`${after.observation.revision} / ${after.observation.revision}`);
  const frame = await invoke('seek_replay', { position: Number(after.observation.revision), viewer: 'One' });
  if (!isDeepStrictEqual(frame.observation, { ...after.observation, legal_actions: [] })) throw Error('Resurrect replay drift');
  await click('返回牌桌');
  if (errors.length) throw Error(errors.join('\n'));
  const report = { version: boot.app_version, before: v.revision, after: after.observation.revision, checks: ['trigger card text', 'nothing revives during the turn', 'public death list', 'the end of turn revives the fallen body', 'save/load and replay'], errors };
  await writeFile(resolve('artifacts/desktop-resurrect-qa.json'), JSON.stringify(report, null, 2));
  console.log('Native resurrect QA passed:', JSON.stringify(report));
} finally { await browser.close(); }
