// Requires prepare_summon's accepted-action checkpoint in the backed-up QA slot.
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
    throw Error('Summon checkpoint did not stabilize');
  }
  const previous = await snap(); await click('读取存档');
  const before = await stable(s => s.game_id !== previous?.game_id && s.observation.release.release_id === 'tgt-9786-summon-v1');
  const v = before.observation;
  const golem = v.players[0].board.find(m => m.card_id === 'EX1_556');
  const belcher = v.players[1].board.find(m => m.card_id === 'FP1_012');
  if (!golem || !belcher || !golem.can_attack) throw Error('Wrong summon checkpoint');
  if (v.players[0].board.length !== 1 || v.players[1].board.length !== 1 || v.minions_died_this_turn !== 0) throw Error('Summon checkpoint is not minimal');
  const defs = boot.releases.find(r => r.id === 'tgt-9786-summon-v1').cards;
  if (!isDeepStrictEqual(defs.find(c => c.id === 'EX1_556').deathrattle, [{ op: 'SummonToken', card: 'skele21', count: 1 }])) throw Error('Harvest Golem summon data differs');
  if (!isDeepStrictEqual(defs.find(c => c.id === 'FP1_012').deathrattle, [{ op: 'SummonToken', card: 'FP1_012t', count: 1 }])) throw Error('Sludge Belcher summon data differs');
  const skele = defs.find(c => c.id === 'skele21');
  if (skele.attack !== 2 || skele.health !== 1 || skele.kind !== 'Minion') throw Error('Damage Golem token stats differ');
  await expect(page.locator(`.minion[data-handle="${golem.handle}"] .minion-tag`)).toContainText('亡语');
  await click('编辑开局牌组');
  const modal = page.getByRole('dialog', { name: '编辑开局牌组' }); await modal.waitFor();
  await modal.getByRole('textbox', { name: '搜索卡牌' }).fill('麦田傀儡');
  const golemText = await modal.locator('[data-card-id="EX1_556"] p').textContent();
  if (!golemText?.includes('召唤 1 个损坏的傀儡')) throw Error('SummonToken card text is missing');
  await page.keyboard.press('Escape'); await modal.waitFor({ state: 'hidden' });
  const attack = v.legal_actions.find(a => a.action.type === 'Attack' && a.action.attacker.Minion === golem.handle && a.action.defender.Minion === belcher.handle);
  if (!attack) throw Error('Golem cannot attack the belcher');
  await page.locator(`.minion[data-handle="${golem.handle}"]`).click();
  await page.locator(`.minion[data-handle="${belcher.handle}"].targetable`).click();
  const after = await stable(s => BigInt(s.observation.revision) > BigInt(v.revision));
  const events = after.log.at(-1).events;
  const died = events.findIndex(e => e.Died?.card === 'EX1_556');
  const summoned = events.findIndex(e => e.Summoned?.card === 'skele21');
  if (died < 0 || events.filter(e => e.Died).length !== 1) throw Error('Only the golem must die');
  if (summoned !== died + 1) throw Error('The token must be summoned right after the death');
  const board = after.observation.players[0].board;
  if (board.length !== 1 || board[0].card_id !== 'skele21') throw Error('Token must take the remembered board slot');
  if (board[0].attack !== 2 || board[0].health !== 1 || board[0].max_health !== 1) throw Error('Token stats differ');
  if (!board[0].summoning_sick || board[0].can_attack) throw Error('Summoned token must be sick');
  if (board[0].play_order <= golem.play_order) throw Error('Token play order must be public and newer');
  const belcherAfter = after.observation.players[1].board[0];
  if (belcherAfter.card_id !== 'FP1_012' || belcherAfter.health !== 3) throw Error('Belcher retaliation damage differs');
  if (after.observation.minions_died_this_turn !== 1) throw Error('Death count must include the golem');
  if (!(await page.locator('.event-log').textContent())?.includes('召唤了 损坏的傀儡')) throw Error('Summon log line is missing');
  await page.screenshot({ path: resolve('artifacts/desktop-summon.png'), fullPage: true });
  await click('保存对局'); await page.locator('.file-toolbar').getByText('已保存：', { exact: false }).waitFor();
  await click('读取存档'); const restored = await stable(s => s.game_id !== after.game_id);
  if (!isDeepStrictEqual(restored.observation, after.observation) || !isDeepStrictEqual(restored.log, after.log)) throw Error('Summon restore drift');
  await invoke('export_replay'); await click('观看回放'); await click('跳到结尾');
  await expect(page.getByTestId('replay-position')).toHaveText(`${after.observation.revision} / ${after.observation.revision}`);
  const frame = await invoke('seek_replay', { position: Number(after.observation.revision), viewer: 'One' });
  if (!isDeepStrictEqual(frame.observation, { ...after.observation, legal_actions: [] })) throw Error('Summon replay drift');
  await click('返回牌桌');
  if (errors.length) throw Error(errors.join('\n'));
  const report = { version: boot.app_version, before: v.revision, after: after.observation.revision, checks: ['SummonToken card text', 'remembered board slot', 'death-then-summon order', 'sick 2/1 token', 'belcher retaliation damage', 'single counted death', 'log line', 'save/load and replay'], errors };
  await writeFile(resolve('artifacts/desktop-summon-qa.json'), JSON.stringify(report, null, 2));
  console.log('Native summon QA passed:', JSON.stringify(report));
} finally { await browser.close(); }
