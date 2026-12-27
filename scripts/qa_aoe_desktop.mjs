// Requires prepare_aoe's accepted-action checkpoint in the backed-up QA slot.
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
    throw Error('Deathrattle sweep checkpoint did not stabilize');
  }
  const previous = await snap(); await click('读取存档');
  const before = await stable(s => s.game_id !== previous?.game_id && s.observation.release.release_id === 'tgt-9786-deathrattle-aoe-v1');
  const v = before.observation;
  const sheep = v.players[0].board.find(m => m.card_id === 'GVG_076');
  const ghoul = v.players[0].board.find(m => m.card_id === 'FP1_024');
  const creeper = v.players[1].board.find(m => m.card_id === 'FP1_002');
  if (!sheep || !ghoul || !creeper) throw Error('Wrong sweep checkpoint');
  if (!sheep.can_attack || v.players[0].board.length !== 2 || v.players[1].board.length !== 1) throw Error('Sweep checkpoint is not ready');
  if (v.minions_died_this_turn !== 0) throw Error('Sweep checkpoint already counted deaths');
  const defs = boot.releases.find(r => r.id === 'tgt-9786-deathrattle-aoe-v1').cards;
  if (!isDeepStrictEqual(defs.find(c => c.id === 'GVG_076').deathrattle, [{ op: 'DamageMinions', amount: 2, scope: 'All' }])) throw Error('Sheep sweep data differs');
  if (!isDeepStrictEqual(defs.find(c => c.id === 'FP1_024').deathrattle, [{ op: 'DamageMinions', amount: 1, scope: 'All' }])) throw Error('Ghoul sweep data differs');
  await expect(page.locator(`.minion[data-handle="${sheep.handle}"] .minion-tag`)).toContainText('亡语');
  await expect(page.locator(`.minion[data-handle="${ghoul.handle}"] .minion-tag`)).toContainText('嘲讽');
  await click('编辑开局牌组');
  const modal = page.getByRole('dialog', { name: '编辑开局牌组' }); await modal.waitFor();
  const search = modal.getByRole('textbox', { name: '搜索卡牌' });
  await search.fill('自爆绵羊');
  if (!(await modal.locator('[data-card-id="GVG_076"] p').textContent())?.includes('对所有随从造成 2 点伤害')) throw Error('Sheep card text is missing');
  await search.fill('蹒跚的食尸鬼');
  if (!(await modal.locator('[data-card-id="FP1_024"] p').textContent())?.includes('对所有随从造成 1 点伤害')) throw Error('Ghoul card text is missing');
  await page.keyboard.press('Escape'); await modal.waitFor({ state: 'hidden' });
  const attack = v.legal_actions.find(a => a.action.type === 'Attack' && a.action.attacker.Minion === sheep.handle && a.action.defender.Minion === creeper.handle);
  if (!attack) throw Error('The sheep cannot attack the creeper');
  await page.locator(`.minion[data-handle="${sheep.handle}"]`).click();
  await page.locator(`.minion[data-handle="${creeper.handle}"].targetable`).click();
  const after = await stable(s => BigInt(s.observation.revision) > BigInt(v.revision));
  const events = after.log.at(-1).events;
  const amounts = events.filter(e => e.Damaged).map(e => e.Damaged.amount);
  const deaths = events.filter(e => e.Died).map(e => e.Died.card);
  const summons = events.filter(e => e.Summoned).map(e => e.Summoned.card);
  if (!isDeepStrictEqual(amounts, [1, 1, 2, 2])) throw Error(`Sweep damage differs: ${amounts}`);
  if (!isDeepStrictEqual(deaths, ['GVG_076', 'FP1_002'])) throw Error(`Deaths differ: ${deaths}`);
  if (!isDeepStrictEqual(summons, ['FP1_002t', 'FP1_002t'])) throw Error(`Summons differ: ${summons}`);
  const lastDeath = events.map(e => e.Died ? 1 : 0).lastIndexOf(1);
  if (events.findIndex(e => e.Summoned) < lastDeath) throw Error('Spiders must appear in the phase after the last death');
  const board = after.observation.players[0].board;
  if (board.length !== 1 || board[0].card_id !== 'FP1_024') throw Error('The ghoul must survive the sweep');
  if (board[0].attack !== 1 || board[0].health !== 1) throw Error('The ghoul must sit at one health after two damage');
  const spiders = after.observation.players[1].board;
  if (spiders.length !== 2 || spiders.some(m => m.card_id !== 'FP1_002t')) throw Error('The creeper must hatch two spiders');
  if (spiders.some(m => m.attack !== 1 || m.health !== 1 || !m.summoning_sick)) throw Error('Fresh spiders must be untouched but sick');
  if (after.observation.minions_died_this_turn !== 2) throw Error('Death count must include the sheep and the creeper');
  if (after.observation.players[0].health !== 30 || after.observation.players[1].health !== 30) throw Error('Minion sweeps must not touch heroes');
  if (!(await page.locator('.event-log').textContent())?.includes('召唤了 鬼灵蜘蛛')) throw Error('Summon log line is missing');
  await page.screenshot({ path: resolve('artifacts/desktop-aoe.png'), fullPage: true });
  await click('保存对局'); await page.locator('.file-toolbar').getByText('已保存：', { exact: false }).waitFor();
  await click('读取存档'); const restored = await stable(s => s.game_id !== after.game_id);
  if (!isDeepStrictEqual(restored.observation, after.observation) || !isDeepStrictEqual(restored.log, after.log)) throw Error('Sweep restore drift');
  await invoke('export_replay'); await click('观看回放'); await click('跳到结尾');
  await expect(page.getByTestId('replay-position')).toHaveText(`${after.observation.revision} / ${after.observation.revision}`);
  const frame = await invoke('seek_replay', { position: Number(after.observation.revision), viewer: 'One' });
  if (!isDeepStrictEqual(frame.observation, { ...after.observation, legal_actions: [] })) throw Error('Sweep replay drift');
  await click('返回牌桌');
  if (errors.length) throw Error(errors.join('\n'));
  const report = { version: boot.app_version, before: v.revision, after: after.observation.revision, checks: ['sweep card text', 'damage order', 'two death phases', 'spiders hatch after the sweep', 'ghoul survives at one health', 'heroes untouched', 'log line', 'save/load and replay'], errors };
  await writeFile(resolve('artifacts/desktop-aoe-qa.json'), JSON.stringify(report, null, 2));
  console.log('Native deathrattle sweep QA passed:', JSON.stringify(report));
} finally { await browser.close(); }
