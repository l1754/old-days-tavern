// Requires prepare_control's accepted-action checkpoint in the QA slot.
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
    throw Error('Control checkpoint did not stabilize');
  }
  await page.keyboard.press('Escape');
  await page.waitForTimeout(200);
  const previous = await snap(); await click('读取存档');
  const before = await stable(s => s.game_id !== previous?.game_id && s.observation.release.release_id === 'tgt-9786-control-v1');
  const v = before.observation;
  const sylvanas = v.players[0].board.find(m => m.card_id === 'EX1_016');
  const shredder = v.players[1].board.find(m => m.card_id === 'GVG_114');
  if (!sylvanas || !shredder) throw Error('Wrong control checkpoint');
  if (!sylvanas.can_attack || v.players[0].board.length !== 1 || v.players[1].board.length !== 1 || v.minions_died_this_turn !== 0) throw Error('Control checkpoint is not ready');
  if (v.players[0].health !== 30 || v.players[1].health !== 30) throw Error('Both heroes must start at 30');
  if (shredder.attack !== 5 || shredder.health !== 7) throw Error('The shredder must be able to kill Sylvanas');
  const defs = boot.releases.find(r => r.id === 'tgt-9786-control-v1').cards;
  const sylvanasDef = defs.find(c => c.id === 'EX1_016');
  if (sylvanasDef.cost !== 6 || sylvanasDef.attack !== 5 || sylvanasDef.health !== 5 || sylvanasDef.rarity !== 'Legendary') throw Error('Sylvanas stats differ');
  if (!isDeepStrictEqual(sylvanasDef.deathrattle, [{ op: 'TakeControl' }])) throw Error('Sylvanas deathrattle differs');
  if (sylvanasDef.effects.length || sylvanasDef.keywords.length) throw Error('Sylvanas carries unexpected extras');
  await expect(page.locator(`.minion[data-handle="${sylvanas.handle}"] .minion-tag`)).toContainText('亡语');
  // The deck panel renders the new wording for both classes' lists.
  await page.locator('#hero-class').selectOption('Warrior');
  await click('编辑开局牌组');
  const modal = page.getByRole('dialog', { name: '编辑开局牌组' }); await modal.waitFor();
  const search = modal.getByRole('textbox', { name: '搜索卡牌' });
  await search.fill(sylvanasDef.name);
  if (!(await modal.locator('[data-card-id="EX1_016"] p').textContent())?.includes('随机获得一个敌方随从的控制权')) throw Error('Card text missing for EX1_016');
  if (!(await modal.locator('[data-card-id="EX1_016"] p').textContent())?.includes('传说')) throw Error('Legendary marker missing');
  await page.keyboard.press('Escape'); await modal.waitFor({ state: 'hidden' });
  const attack = v.legal_actions.find(a => a.action.type === 'Attack' && a.action.attacker.Minion === sylvanas.handle && a.action.defender.Minion === shredder.handle);
  if (!attack) throw Error('Sylvanas cannot attack the shredder');
  await page.locator(`.minion[data-handle="${sylvanas.handle}"]`).click();
  await page.locator(`.minion[data-handle="${shredder.handle}"].targetable`).click();
  const after = await stable(s => BigInt(s.observation.revision) > BigInt(v.revision));
  const events = after.log.at(-1).events;
  const died = events.filter(e => e.Died).map(e => e.Died.card);
  if (!isDeepStrictEqual(died, ['EX1_016'])) throw Error(`Deaths differ: ${died}`);
  const transfers = events.filter(e => e.ControlChanged).map(e => e.ControlChanged);
  if (transfers.length !== 1 || transfers[0].card !== 'GVG_114' || transfers[0].from !== 'Two' || transfers[0].to !== 'One') throw Error(`Control change differs: ${JSON.stringify(transfers)}`);
  if (events.some(e => e.Summoned?.card === 'GVG_114')) throw Error('A control change must not be a summon');
  const board = after.observation.players[0].board;
  if (board.length !== 1 || board[0].card_id !== 'GVG_114' || board[0].health !== 2) throw Error('The stolen body must keep its damage');
  if (after.observation.players[1].board.length !== 0) throw Error('The old side must be empty');
  if (after.observation.minions_died_this_turn !== 1) throw Error('Only Sylvanas must count as a death');
  if (!(await page.locator('.event-log').textContent())?.includes('的控制权转移给')) throw Error('Control log line is missing');
  await page.screenshot({ path: resolve('artifacts/desktop-control.png'), fullPage: true });
  await click('保存对局'); await page.locator('.file-toolbar').getByText('已保存：', { exact: false }).waitFor();
  await click('读取存档'); const restored = await stable(s => s.game_id !== after.game_id);
  if (!isDeepStrictEqual(restored.observation, after.observation) || !isDeepStrictEqual(restored.log, after.log)) throw Error('Control restore drift');
  await invoke('export_replay'); await click('观看回放'); await click('跳到结尾');
  await expect(page.getByTestId('replay-position')).toHaveText(`${after.observation.revision} / ${after.observation.revision}`);
  const frame = await invoke('seek_replay', { position: Number(after.observation.revision), viewer: 'One' });
  if (!isDeepStrictEqual(frame.observation, { ...after.observation, legal_actions: [] })) throw Error('Control replay drift');
  await click('返回牌桌');
  if (errors.length) throw Error(errors.join('\n'));
  const report = { version: boot.app_version, before: v.revision, after: after.observation.revision, checks: ['sylvanas card text and legendary marker', 'control change is not a death or a summon', 'stolen body keeps its damage', 'save/load and replay'], errors };
  await writeFile(resolve('artifacts/desktop-control-qa.json'), JSON.stringify(report, null, 2));
  console.log('Native control QA passed:', JSON.stringify(report));
} finally { await browser.close(); }
