// Requires prepare_summon2's accepted-action checkpoint in the backed-up QA slot.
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
    for (let i = 0; i < 100; i++) {
      const s = await snap();
      if (s && !s.computer_pending && predicate(s)) {
        await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor(); return s;
      }
      await page.waitForTimeout(100);
    }
    throw Error('Summon II checkpoint did not stabilize');
  }
  const previous = await snap(); await click('读取存档');
  const before = await stable(s => s.game_id !== previous?.game_id && s.observation.release.release_id === 'tgt-9786-summon-v2');
  const v = before.observation;
  const cairne = v.players[0].board.find(m => m.card_id === 'EX1_110');
  const egg = v.players[0].board.find(m => m.card_id === 'FP1_007');
  const harrison = v.players[1].board.find(m => m.card_id === 'EX1_558');
  if (!cairne || !egg || !harrison) throw Error('Wrong summon II checkpoint');
  if (!cairne.can_attack || egg.can_attack) throw Error('Cairne must be ready and the zero-attack egg must not be');
  if (v.players[0].board.length !== 2 || v.players[1].board.length !== 1 || v.minions_died_this_turn !== 0) throw Error('Summon II checkpoint is not minimal');
  if (v.legal_actions.some(a => a.action.type === 'Attack' && a.action.attacker.Minion === egg.handle)) throw Error('The egg must never attack');
  const defs = boot.releases.find(r => r.id === 'tgt-9786-summon-v2').cards;
  if (!isDeepStrictEqual(defs.find(c => c.id === 'EX1_110').deathrattle, [{ op: 'SummonToken', card: 'EX1_110t', count: 1 }])) throw Error('Cairne summon data differs');
  if (!isDeepStrictEqual(defs.find(c => c.id === 'FP1_007').deathrattle, [{ op: 'SummonToken', card: 'FP1_007t', count: 1 }])) throw Error('Nerubian Egg summon data differs');
  const baine = defs.find(c => c.id === 'EX1_110t');
  if (baine.attack !== 4 || baine.health !== 5 || baine.cost !== 4) throw Error('Baine stats differ');
  const nerubian = defs.find(c => c.id === 'FP1_007t');
  if (nerubian.attack !== 4 || nerubian.health !== 4) throw Error('Nerubian stats differ');
  await expect(page.locator(`.minion[data-handle="${cairne.handle}"] .minion-tag`)).toContainText('亡语');
  await expect(page.locator(`.minion[data-handle="${egg.handle}"] .minion-tag`)).toContainText('亡语');
  await click('编辑开局牌组');
  const modal = page.getByRole('dialog', { name: '编辑开局牌组' }); await modal.waitFor();
  const search = modal.getByRole('textbox', { name: '搜索卡牌' });
  await search.fill('凯恩·血蹄');
  if (!(await modal.locator('[data-card-id="EX1_110"] p').textContent())?.includes('召唤 1 个贝恩·血蹄')) throw Error('Cairne card text is missing');
  await search.fill('蛛魔之卵');
  if (!(await modal.locator('[data-card-id="FP1_007"] p').textContent())?.includes('召唤 1 个蛛魔')) throw Error('Nerubian Egg card text is missing');
  await page.keyboard.press('Escape'); await modal.waitFor({ state: 'hidden' });
  const cairneIndex = v.players[0].board.findIndex(m => m.card_id === 'EX1_110');
  const cairneFirst = cairne.play_order < harrison.play_order;
  const attack = v.legal_actions.find(a => a.action.type === 'Attack' && a.action.attacker.Minion === cairne.handle && a.action.defender.Minion === harrison.handle);
  if (!attack) throw Error('Cairne cannot attack the 5/4');
  await page.locator(`.minion[data-handle="${cairne.handle}"]`).click();
  await page.locator(`.minion[data-handle="${harrison.handle}"].targetable`).click();
  const after = await stable(s => BigInt(s.observation.revision) > BigInt(v.revision));
  const events = after.log.at(-1).events;
  const diedCairne = events.findIndex(e => e.Died?.card === 'EX1_110');
  const diedHarrison = events.findIndex(e => e.Died?.card === 'EX1_558');
  const summoned = events.findIndex(e => e.Summoned?.card === 'EX1_110t');
  if (events.filter(e => e.Died).length !== 2) throw Error('Only Cairne and Harrison must die');
  const firstDeath = cairneFirst ? diedCairne : diedHarrison;
  const secondDeath = cairneFirst ? diedHarrison : diedCairne;
  if (firstDeath < 0 || secondDeath !== firstDeath + 1 || summoned !== secondDeath + 1) throw Error('Deaths then summons must follow public play order');
  // Baine reuses Cairne's remembered slot; the egg keeps its own body.
  const expected = v.players[0].board.map(m => m.card_id);
  expected.splice(cairneIndex, 1);
  expected.splice(Math.min(cairneIndex, expected.length), 0, 'EX1_110t');
  if (!isDeepStrictEqual(after.observation.players[0].board.map(m => m.card_id), expected)) throw Error('Baine must take the remembered slot');
  const board = after.observation.players[0].board;
  const baineAfter = board.find(m => m.card_id === 'EX1_110t');
  const eggAfter = board.find(m => m.card_id === 'FP1_007');
  if (board.length !== 2 || !baineAfter || !eggAfter) throw Error('Cairne must become Baine next to the egg');
  if (baineAfter.attack !== 4 || baineAfter.health !== 5 || baineAfter.max_health !== 5) throw Error('Baine stats differ on board');
  if (!baineAfter.summoning_sick || baineAfter.can_attack) throw Error('Baine must be sick');
  if (eggAfter.attack !== 0 || eggAfter.health !== 2 || eggAfter.can_attack || eggAfter.handle !== egg.handle) throw Error('The egg must survive untouched');
  if (board.findIndex(m => m.card_id === 'FP1_007') !== expected.indexOf('FP1_007')) throw Error('The egg must keep its relative slot');
  if (after.observation.players[1].board.length !== 0) throw Error('Harrison must leave the battlefield');
  if (after.observation.minions_died_this_turn !== 2) throw Error('Death count must include both bodies');
  if (!(await page.locator('.event-log').textContent())?.includes('召唤了 贝恩·血蹄')) throw Error('Summon log line is missing');
  await page.screenshot({ path: resolve('artifacts/desktop-summon2.png'), fullPage: true });
  await click('保存对局'); await page.locator('.file-toolbar').getByText('已保存：', { exact: false }).waitFor();
  await click('读取存档'); const restored = await stable(s => s.game_id !== after.game_id);
  if (!isDeepStrictEqual(restored.observation, after.observation) || !isDeepStrictEqual(restored.log, after.log)) throw Error('Summon II restore drift');
  await invoke('export_replay'); await click('观看回放'); await click('跳到结尾');
  await expect(page.getByTestId('replay-position')).toHaveText(`${after.observation.revision} / ${after.observation.revision}`);
  const frame = await invoke('seek_replay', { position: Number(after.observation.revision), viewer: 'One' });
  if (!isDeepStrictEqual(frame.observation, { ...after.observation, legal_actions: [] })) throw Error('Summon II replay drift');
  await click('返回牌桌');
  if (errors.length) throw Error(errors.join('\n'));
  const report = { version: boot.app_version, before: v.revision, after: after.observation.revision, checks: ['summon II card text', 'zero-attack egg never attacks', 'Cairne slot reuse', 'double death then summon order', 'sick 4/5 Baine', 'egg untouched', 'log line', 'save/load and replay'], errors };
  await writeFile(resolve('artifacts/desktop-summon2-qa.json'), JSON.stringify(report, null, 2));
  console.log('Native summon II QA passed:', JSON.stringify(report));
} finally { await browser.close(); }
