// Requires prepare_pair's accepted-action checkpoint in the QA slot.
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
    for (let i = 0; i < 120; i++) {
      const s = await snap();
      if (s && !s.computer_pending && predicate(s)) {
        await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor(); return s;
      }
      await page.waitForTimeout(100);
    }
    throw Error('Pair checkpoint did not stabilize');
  }
  async function attack(attacker, defender) {
    const before = await snap();
    await page.locator(`.minion[data-handle="${attacker.handle}"]`).click();
    await page.locator(`.minion[data-handle="${defender.handle}"].targetable`).click();
    return stable(s => s.game_id === before.game_id && BigInt(s.observation.revision) > BigInt(before.observation.revision));
  }
  await page.keyboard.press('Escape');
  await page.waitForTimeout(200);
  const previous = await snap(); await click('读取存档');
  const before = await stable(s => s.game_id !== previous?.game_id && s.observation.release.release_id === 'tgt-9786-deathrattle-pair-v1');
  const v = before.observation;
  const stalagg = v.players[0].board.find(m => m.card_id === 'FP1_014');
  const feugen = v.players[0].board.find(m => m.card_id === 'FP1_015');
  const maexxna = v.players[1].board.find(m => m.card_id === 'FP1_010');
  if (!stalagg || !feugen || !maexxna) throw Error('Wrong pair checkpoint');
  if (!stalagg.can_attack || !feugen.can_attack || v.players[0].board.length !== 2 || v.players[1].board.length !== 1) throw Error('Pair checkpoint is not ready');
  if (v.minions_died_this_turn !== 0 || v.players[0].health !== 30 || v.players[1].health !== 30) throw Error('Pair checkpoint must start clean');
  if (maexxna.attack !== 2 || maexxna.health !== 8) throw Error('Maexxna must be able to trade twice');
  const defs = boot.releases.find(r => r.id === 'tgt-9786-deathrattle-pair-v1').cards;
  const stalaggDef = defs.find(c => c.id === 'FP1_014');
  if (stalaggDef.cost !== 5 || stalaggDef.attack !== 7 || stalaggDef.health !== 4 || stalaggDef.rarity !== 'Legendary') throw Error('Stalagg stats differ');
  if (!isDeepStrictEqual(stalaggDef.deathrattle, [{ op: 'SummonTokenIfDied', card: 'FP1_014t', count: 1, requires: 'FP1_015' }])) throw Error('Stalagg deathrattle differs');
  const feugenDef = defs.find(c => c.id === 'FP1_015');
  if (feugenDef.cost !== 5 || feugenDef.attack !== 4 || feugenDef.health !== 7) throw Error('Feugen stats differ');
  if (!isDeepStrictEqual(feugenDef.deathrattle, [{ op: 'SummonTokenIfDied', card: 'FP1_014t', count: 1, requires: 'FP1_014' }])) throw Error('Feugen deathrattle differs');
  const thaddiusDef = defs.find(c => c.id === 'FP1_014t');
  if (thaddiusDef.collectible || thaddiusDef.cost !== 10 || thaddiusDef.attack !== 11 || thaddiusDef.health !== 11) throw Error('Thaddius differs');
  // The deck panel renders the conditional wording for both halves of the pair.
  await page.locator('#hero-class').selectOption('Warrior');
  await click('编辑开局牌组');
  const modal = page.getByRole('dialog', { name: '编辑开局牌组' }); await modal.waitFor();
  const search = modal.getByRole('textbox', { name: '搜索卡牌' });
  for (const [id, phrase] of [['FP1_014', '如果费尔根也在本局对战中死亡'], ['FP1_015', '如果斯塔拉格也在本局对战中死亡']]) {
    await search.fill(defs.find(c => c.id === id).name);
    if (!(await modal.locator(`[data-card-id="${id}"] p`).textContent())?.includes(phrase)) throw Error(`Card text missing for ${id}`);
    if (!(await modal.locator(`[data-card-id="${id}"] p`).textContent())?.includes('塔迪乌斯')) throw Error(`Token name missing for ${id}`);
  }
  await page.keyboard.press('Escape'); await modal.waitFor({ state: 'hidden' });
  // First trade: Stalagg dies to Maexxna's poison while Feugen is still alive.
  const first = await attack(stalagg, maexxna);
  const firstEvents = first.log.at(-1).events;
  if (!isDeepStrictEqual(firstEvents.filter(e => e.Died).map(e => e.Died.card), ['FP1_014'])) throw Error('Only Stalagg must die to the first trade');
  if (firstEvents.some(e => e.Summoned?.card === 'FP1_014t')) throw Error('Thaddius must not appear while Feugen is alive');
  if (!isDeepStrictEqual(first.observation.died_this_game, ['FP1_014'])) throw Error('The death list must be public');
  if (first.observation.players[1].board[0].health !== 1) throw Error('Maexxna must survive the first trade with one health');
  // Second trade: Feugen dies as well, so the cache check succeeds.
  const second = await attack(feugen, first.observation.players[1].board[0]);
  const secondEvents = second.log.at(-1).events;
  const summoned = secondEvents.filter(e => e.Summoned).map(e => e.Summoned.card);
  if (!isDeepStrictEqual(summoned, ['FP1_014t'])) throw Error(`Conditional summon differs: ${summoned}`);
  const bodies = second.observation.players[0].board;
  if (bodies.length !== 1 || bodies[0].card_id !== 'FP1_014t' || bodies[0].attack !== 11 || bodies[0].max_health !== 11) throw Error('Thaddius must stand as an 11/11');
  if (!bodies[0].summoning_sick) throw Error('The summoned body must be summoning sick');
  if (second.observation.players[1].board.length !== 0) throw Error('Maexxna must die to the second trade');
  if (second.observation.minions_died_this_turn !== 3) throw Error('Three deaths must be counted this turn');
  if (!(await page.locator('.event-log').textContent())?.includes('召唤了')) throw Error('Summon log line is missing');
  await page.screenshot({ path: resolve('artifacts/desktop-pair.png'), fullPage: true });
  await click('保存对局'); await page.locator('.file-toolbar').getByText('已保存：', { exact: false }).waitFor();
  await click('读取存档'); const restored = await stable(s => s.game_id !== second.game_id);
  if (!isDeepStrictEqual(restored.observation, second.observation) || !isDeepStrictEqual(restored.log, second.log)) throw Error('Pair restore drift');
  await invoke('export_replay'); await click('观看回放'); await click('跳到结尾');
  await expect(page.getByTestId('replay-position')).toHaveText(`${second.observation.revision} / ${second.observation.revision}`);
  const frame = await invoke('seek_replay', { position: Number(second.observation.revision), viewer: 'One' });
  if (!isDeepStrictEqual(frame.observation, { ...second.observation, legal_actions: [] })) throw Error('Pair replay drift');
  await click('返回牌桌');
  if (errors.length) throw Error(errors.join('\n'));
  const report = { version: boot.app_version, before: v.revision, after: second.observation.revision, checks: ['conditional card text for both halves', 'no summon while the partner lives', 'public death list', 'conditional summon after the partner died', 'save/load and replay'], errors };
  await writeFile(resolve('artifacts/desktop-pair-qa.json'), JSON.stringify(report, null, 2));
  console.log('Native pair QA passed:', JSON.stringify(report));
} finally { await browser.close(); }
