// Requires prepare_polymorph's accepted-action checkpoint in the QA slot.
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
    throw Error('Polymorph checkpoint did not stabilize');
  }
  await page.keyboard.press('Escape');
  await page.waitForTimeout(200);
  const previous = await snap(); await click('读取存档');
  const before = await stable(s => s.game_id !== previous?.game_id && s.observation.release.release_id === 'tgt-9786-polymorph-v1');
  const v = before.observation;
  const golem = v.players[1].board.find(m => m.card_id === 'EX1_556');
  const spell = v.hand.find(c => c.card_id === 'CS2_022');
  if (!golem || !spell) throw Error('Wrong polymorph checkpoint');
  if (v.players[1].board.length !== 1 || v.players[0].board.length !== 0 || v.minions_died_this_turn !== 0) throw Error('Polymorph checkpoint is not minimal');
  if (v.players[0].mana < 4) throw Error('Not enough mana for Polymorph');
  const defs = boot.releases.find(r => r.id === 'tgt-9786-polymorph-v1').cards;
  const spellDef = defs.find(c => c.id === 'CS2_022');
  if (!isDeepStrictEqual(spellDef.effects, [{ op: 'Transform', into: 'CS2_tk1' }])) throw Error('Polymorph data differs');
  if (spellDef.targeting?.kind !== 'Minion' || spellDef.targeting?.requirement !== 'Required') throw Error('Polymorph targeting differs');
  const sheepDef = defs.find(c => c.id === 'CS2_tk1');
  if (sheepDef.attack !== 1 || sheepDef.health !== 1 || sheepDef.collectible) throw Error('Sheep token data differs');
  await page.locator('#hero-class').selectOption('Mage');
  await click('编辑开局牌组');
  const modal = page.getByRole('dialog', { name: '编辑开局牌组' }); await modal.waitFor();
  await modal.getByRole('textbox', { name: '搜索卡牌' }).fill('变形术');
  if (!(await modal.locator('[data-card-id="CS2_022"] p').textContent())?.includes('变形')) throw Error('Polymorph card text is missing');
  await page.keyboard.press('Escape'); await modal.waitFor({ state: 'hidden' });
  const play = v.legal_actions.find(a => a.action.type === 'PlayCard' && a.action.card === spell.handle && a.action.target?.Minion === golem.handle);
  if (!play) throw Error('Polymorph cannot target the golem');
  await page.locator(`.hand-card[data-handle="${spell.handle}"]`).click();
  await page.locator(`.minion[data-handle="${golem.handle}"].targetable`).click();
  const after = await stable(s => BigInt(s.observation.revision) > BigInt(v.revision));
  const events = after.log.at(-1).events;
  const transformed = events.find(e => e.Transformed);
  const died = events.filter(e => e.Died).length;
  const summoned = events.filter(e => e.Summoned).length;
  if (!transformed || transformed.Transformed.from !== 'EX1_556' || transformed.Transformed.to !== 'CS2_tk1') throw Error('Transformation event differs');
  if (died !== 0 || summoned !== 0) throw Error('Transformation must be neither a death nor a summon');
  const board = after.observation.players[1].board;
  if (board.length !== 1 || board[0].card_id !== 'CS2_tk1') throw Error('The golem must become a sheep in place');
  if (board[0].attack !== 1 || board[0].health !== 1 || board[0].max_health !== 1) throw Error('Sheep stats differ');
  if (board.some(m => m.card_id === 'skele21')) throw Error('The golem deathrattle must not fire');
  if (after.observation.minions_died_this_turn !== 0) throw Error('Transformation must not count as a minion death');
  if (after.observation.players[0].mana !== v.players[0].mana - 4) throw Error('Polymorph must cost four mana');
  if (!(await page.locator('.event-log').textContent())?.includes('变形为 绵羊')) throw Error('Transform log line is missing');
  await page.screenshot({ path: resolve('artifacts/desktop-polymorph.png'), fullPage: true });
  await click('保存对局'); await page.locator('.file-toolbar').getByText('已保存：', { exact: false }).waitFor();
  await click('读取存档'); const restored = await stable(s => s.game_id !== after.game_id);
  if (!isDeepStrictEqual(restored.observation, after.observation) || !isDeepStrictEqual(restored.log, after.log)) throw Error('Polymorph restore drift');
  await invoke('export_replay'); await click('观看回放'); await click('跳到结尾');
  await expect(page.getByTestId('replay-position')).toHaveText(`${after.observation.revision} / ${after.observation.revision}`);
  const frame = await invoke('seek_replay', { position: Number(after.observation.revision), viewer: 'One' });
  if (!isDeepStrictEqual(frame.observation, { ...after.observation, legal_actions: [] })) throw Error('Polymorph replay drift');
  await click('返回牌桌');
  if (errors.length) throw Error(errors.join('\n'));
  const report = { version: boot.app_version, before: v.revision, after: after.observation.revision, checks: ['polymorph card text', 'minion target required', 'in-place replacement', 'no death event', 'no deathrattle', 'no summon event', 'sheep stats', 'log line', 'save/load and replay'], errors };
  await writeFile(resolve('artifacts/desktop-polymorph-qa.json'), JSON.stringify(report, null, 2));
  console.log('Native polymorph QA passed:', JSON.stringify(report));
} finally { await browser.close(); }
