// Requires prepare_random_summon's accepted-action checkpoint in the QA slot.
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
    throw Error('Random summon checkpoint did not stabilize');
  }
  await page.keyboard.press('Escape');
  await page.waitForTimeout(200);
  const previous = await snap(); await click('读取存档');
  const before = await stable(s => s.game_id !== previous?.game_id && s.observation.release.release_id === 'tgt-9786-random-summon-v1');
  const v = before.observation;
  const shredder = v.players[0].board.find(m => m.card_id === 'GVG_096');
  const belcher = v.players[1].board.find(m => m.card_id === 'FP1_012');
  if (!shredder || !belcher) throw Error('Wrong random summon checkpoint');
  if (!shredder.can_attack || v.players[0].board.length !== 1 || v.players[1].board.length !== 1 || v.minions_died_this_turn !== 0) throw Error('Random summon checkpoint is not ready');
  const defs = boot.releases.find(r => r.id === 'tgt-9786-random-summon-v1').cards;
  const shredderDef = defs.find(c => c.id === 'GVG_096');
  if (shredderDef.cost !== 4 || shredderDef.attack !== 4 || shredderDef.health !== 3) throw Error('Shredder stats differ');
  if (!isDeepStrictEqual(shredderDef.deathrattle, [{ op: 'SummonRandomMinion', cost: 2 }])) throw Error('Shredder deathrattle differs');
  const pool = defs.filter(c => c.collectible && c.kind === 'Minion' && c.cost === 2).map(c => c.id);
  if (pool.length < 8) throw Error('Two-cost candidate pool is too small');
  await expect(page.locator(`.minion[data-handle="${shredder.handle}"] .minion-tag`)).toContainText('亡语');
  const attack = v.legal_actions.find(a => a.action.type === 'Attack' && a.action.attacker.Minion === shredder.handle && a.action.defender.Minion === belcher.handle);
  if (!attack) throw Error('The shredder cannot attack the belcher');
  await page.locator(`.minion[data-handle="${shredder.handle}"]`).click();
  await page.locator(`.minion[data-handle="${belcher.handle}"].targetable`).click();
  const after = await stable(s => BigInt(s.observation.revision) > BigInt(v.revision));
  const events = after.log.at(-1).events;
  const died = events.filter(e => e.Died).map(e => e.Died.card);
  const summoned = events.filter(e => e.Summoned).map(e => e.Summoned.card);
  if (!isDeepStrictEqual(died, ['GVG_096'])) throw Error(`Deaths differ: ${died}`);
  if (summoned.length !== 1 || !pool.includes(summoned[0])) throw Error(`Random body differs: ${summoned}`);
  const board = after.observation.players[0].board;
  if (board.length !== 1 || board[0].card_id !== summoned[0]) throw Error('The random body must take the shredder slot');
  if (!board[0].summoning_sick || board[0].can_attack) throw Error('The fresh body must be sick');
  if (after.observation.minions_died_this_turn !== 1) throw Error('Only the shredder must count as a death');
  const belcherAfter = after.observation.players[1].board[0];
  if (belcherAfter.card_id !== 'FP1_012' || belcherAfter.health !== 1) throw Error('Belcher retaliation damage differs');
  const name = defs.find(c => c.id === summoned[0]).name;
  if (!(await page.locator('.event-log').textContent())?.includes(`召唤了 ${name}`)) throw Error('Summon log line is missing');
  await page.screenshot({ path: resolve('artifacts/desktop-random-summon.png'), fullPage: true });
  await click('保存对局'); await page.locator('.file-toolbar').getByText('已保存：', { exact: false }).waitFor();
  await click('读取存档'); const restored = await stable(s => s.game_id !== after.game_id);
  if (!isDeepStrictEqual(restored.observation, after.observation) || !isDeepStrictEqual(restored.log, after.log)) throw Error('Random summon restore drift');
  await invoke('export_replay'); await click('观看回放'); await click('跳到结尾');
  await expect(page.getByTestId('replay-position')).toHaveText(`${after.observation.revision} / ${after.observation.revision}`);
  const frame = await invoke('seek_replay', { position: Number(after.observation.revision), viewer: 'One' });
  if (!isDeepStrictEqual(frame.observation, { ...after.observation, legal_actions: [] })) throw Error('Random summon replay drift');
  await click('返回牌桌');
  if (errors.length) throw Error(errors.join('\n'));
  const report = { version: boot.app_version, before: v.revision, after: after.observation.revision, summoned: summoned[0], candidates: pool.length, checks: ['shredder deathrattle data', 'random body from the two-cost pool', 'remembered slot', 'sick body', 'single counted death', 'belcher retaliation', 'log line', 'save/load and replay'], errors };
  await writeFile(resolve('artifacts/desktop-random-summon-qa.json'), JSON.stringify(report, null, 2));
  console.log('Native random summon QA passed:', JSON.stringify(report));
} finally { await browser.close(); }
