// Requires prepare_random_summon2's accepted-action checkpoint in the QA slot.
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
    throw Error('Random summon II checkpoint did not stabilize');
  }
  await page.keyboard.press('Escape');
  await page.waitForTimeout(200);
  const previous = await snap(); await click('读取存档');
  const before = await stable(s => s.game_id !== previous?.game_id && s.observation.release.release_id === 'tgt-9786-random-summon2-v1');
  const v = before.observation;
  const golem = v.players[0].board.find(m => m.card_id === 'GVG_105');
  const harrison = v.players[1].board.find(m => m.card_id === 'EX1_558');
  if (!golem || !harrison) throw Error('Wrong random summon II checkpoint');
  if (!golem.can_attack || v.players[0].board.length !== 1 || v.players[1].board.length !== 1 || v.minions_died_this_turn !== 0) throw Error('Random summon II checkpoint is not ready');
  const defs = boot.releases.find(r => r.id === 'tgt-9786-random-summon2-v1').cards;
  const golemDef = defs.find(c => c.id === 'GVG_105');
  if (golemDef.cost !== 6 || golemDef.attack !== 6 || golemDef.health !== 4 || golemDef.rarity !== 'Epic') throw Error('Sky golem stats differ');
  if (!isDeepStrictEqual(golemDef.deathrattle, [{ op: 'SummonRandomMinion', cost: 4 }])) throw Error('Sky golem deathrattle differs');
  const sneedDef = defs.find(c => c.id === 'GVG_114');
  if (sneedDef.rarity !== 'Legendary' || sneedDef.cost !== 8) throw Error('Sneed stats differ');
  if (!isDeepStrictEqual(sneedDef.deathrattle, [{ op: 'SummonRandomMinion', rarity: 'Legendary' }])) throw Error('Sneed deathrattle differs');
  const pool = defs.filter(c => c.collectible && c.kind === 'Minion' && c.cost === 4).map(c => c.id);
  if (pool.length < 8) throw Error('Four-cost candidate pool is too small');
  await expect(page.locator(`.minion[data-handle="${golem.handle}"] .minion-tag`)).toContainText('亡语');
  // The deck panel also shows the rarity-filtered twin.
  await page.locator('#hero-class').selectOption('Warrior');
  await click('编辑开局牌组');
  const modal = page.getByRole('dialog', { name: '编辑开局牌组' }); await modal.waitFor();
  await modal.getByRole('textbox', { name: '搜索卡牌' }).fill('斯尼德的伐木机');
  if (!(await modal.locator('[data-card-id="GVG_114"] p').textContent())?.includes('随机召唤一个传说随从')) throw Error('Sneed card text is missing');
  await page.keyboard.press('Escape'); await modal.waitFor({ state: 'hidden' });
  const attack = v.legal_actions.find(a => a.action.type === 'Attack' && a.action.attacker.Minion === golem.handle && a.action.defender.Minion === harrison.handle);
  if (!attack) throw Error('The sky golem cannot attack Harrison');
  await page.locator(`.minion[data-handle="${golem.handle}"]`).click();
  await page.locator(`.minion[data-handle="${harrison.handle}"].targetable`).click();
  const after = await stable(s => BigInt(s.observation.revision) > BigInt(v.revision));
  const events = after.log.at(-1).events;
  const died = events.filter(e => e.Died).map(e => e.Died.card).sort();
  const summoned = events.filter(e => e.Summoned).map(e => e.Summoned.card);
  if (!isDeepStrictEqual(died, ['EX1_558', 'GVG_105'])) throw Error(`Deaths differ: ${died}`);
  if (summoned.length !== 1 || !pool.includes(summoned[0])) throw Error(`Random body differs: ${summoned}`);
  const board = after.observation.players[0].board;
  if (board.length !== 1 || board[0].card_id !== summoned[0]) throw Error('The random body must take the golem slot');
  if (!board[0].summoning_sick || board[0].can_attack) throw Error('The fresh body must be sick');
  if (after.observation.minions_died_this_turn !== 2) throw Error('Both bodies must count as deaths');
  if (after.observation.players[1].board.length !== 0) throw Error('Harrison must leave the battlefield');
  const name = defs.find(c => c.id === summoned[0]).name;
  if (!(await page.locator('.event-log').textContent())?.includes(`召唤了 ${name}`)) throw Error('Summon log line is missing');
  await page.screenshot({ path: resolve('artifacts/desktop-random-summon2.png'), fullPage: true });
  await click('保存对局'); await page.locator('.file-toolbar').getByText('已保存：', { exact: false }).waitFor();
  await click('读取存档'); const restored = await stable(s => s.game_id !== after.game_id);
  if (!isDeepStrictEqual(restored.observation, after.observation) || !isDeepStrictEqual(restored.log, after.log)) throw Error('Random summon II restore drift');
  await invoke('export_replay'); await click('观看回放'); await click('跳到结尾');
  await expect(page.getByTestId('replay-position')).toHaveText(`${after.observation.revision} / ${after.observation.revision}`);
  const frame = await invoke('seek_replay', { position: Number(after.observation.revision), viewer: 'One' });
  if (!isDeepStrictEqual(frame.observation, { ...after.observation, legal_actions: [] })) throw Error('Random summon II replay drift');
  await click('返回牌桌');
  if (errors.length) throw Error(errors.join('\n'));
  const report = { version: boot.app_version, before: v.revision, after: after.observation.revision, summoned: summoned[0], candidates: pool.length, checks: ['cost-filtered deathrattle data', 'rarity-filtered card text', 'random body from the four-cost pool', 'remembered slot', 'sick body', 'two counted deaths', 'log line', 'save/load and replay'], errors };
  await writeFile(resolve('artifacts/desktop-random-summon2-qa.json'), JSON.stringify(report, null, 2));
  console.log('Native random summon II QA passed:', JSON.stringify(report));
} finally { await browser.close(); }
