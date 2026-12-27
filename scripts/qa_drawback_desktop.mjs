// Requires prepare_drawback's accepted-action checkpoint in the QA slot.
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
    throw Error('Drawback checkpoint did not stabilize');
  }
  await page.keyboard.press('Escape');
  await page.waitForTimeout(200);
  const previous = await snap(); await click('读取存档');
  const before = await stable(s => s.game_id !== previous?.game_id && s.observation.release.release_id === 'tgt-9786-deathrattle-drawback-v1');
  const v = before.observation;
  const abomination = v.players[0].board.find(m => m.card_id === 'EX1_097');
  const harrison = v.players[1].board.find(m => m.card_id === 'EX1_558');
  if (!abomination || !harrison) throw Error('Wrong drawback checkpoint');
  if (!abomination.can_attack || v.players[0].board.length !== 1 || v.players[1].board.length !== 1 || v.minions_died_this_turn !== 0) throw Error('Drawback checkpoint is not ready');
  if (v.players[0].health !== 30 || v.players[1].health !== 30) throw Error('Both heroes must start at 30');
  const defs = boot.releases.find(r => r.id === 'tgt-9786-deathrattle-drawback-v1').cards;
  const abominationDef = defs.find(c => c.id === 'EX1_097');
  if (abominationDef.cost !== 5 || abominationDef.attack !== 4 || abominationDef.health !== 4 || abominationDef.rarity !== 'Rare') throw Error('Abomination stats differ');
  if (!isDeepStrictEqual(abominationDef.deathrattle, [
    { op: 'DamageMinions', amount: 2, scope: 'All' },
    { op: 'Damage', amount: 2, target: 'OpposingHero' },
    { op: 'Damage', amount: 2, target: 'ActingHero' },
  ])) throw Error('Abomination deathrattle differs');
  const chowDef = defs.find(c => c.id === 'FP1_001');
  if (!isDeepStrictEqual(chowDef.deathrattle, [{ op: 'Heal', amount: 5, target: 'OpposingHero' }])) throw Error('Zombie Chow data differs');
  const deathlordDef = defs.find(c => c.id === 'FP1_009');
  if (!isDeepStrictEqual(deathlordDef.deathrattle, [{ op: 'OpponentSummonsFromDeck' }]) || deathlordDef.health !== 8) throw Error('Deathlord data differs');
  const swordsDef = defs.find(c => c.id === 'FP1_029');
  if (!isDeepStrictEqual(swordsDef.deathrattle, [{ op: 'OpponentDraws', count: 1 }])) throw Error('Dancing Swords data differs');
  await expect(page.locator(`.minion[data-handle="${abomination.handle}"] .minion-tag`)).toContainText('亡语');
  // The deck panel renders every new drawback wording.
  await page.locator('#hero-class').selectOption('Warrior');
  await click('编辑开局牌组');
  const modal = page.getByRole('dialog', { name: '编辑开局牌组' }); await modal.waitFor();
  const search = modal.getByRole('textbox', { name: '搜索卡牌' });
  for (const [id, phrase] of [['FP1_001', '为敌方英雄恢复 5 点生命'], ['FP1_009', '你的对手从牌库置入一个随从'], ['FP1_029', '你的对手抽 1 张牌'], ['EX1_097', '对所有随从造成 2 点伤害']]) {
    await search.fill(defs.find(c => c.id === id).name);
    if (!(await modal.locator(`[data-card-id="${id}"] p`).textContent())?.includes(phrase)) throw Error(`Card text missing for ${id}`);
  }
  await page.keyboard.press('Escape'); await modal.waitFor({ state: 'hidden' });
  const attack = v.legal_actions.find(a => a.action.type === 'Attack' && a.action.attacker.Minion === abomination.handle && a.action.defender.Minion === harrison.handle);
  if (!attack) throw Error('The abomination cannot attack Harrison');
  await page.locator(`.minion[data-handle="${abomination.handle}"]`).click();
  await page.locator(`.minion[data-handle="${harrison.handle}"].targetable`).click();
  const after = await stable(s => BigInt(s.observation.revision) > BigInt(v.revision));
  const events = after.log.at(-1).events;
  const died = events.filter(e => e.Died).map(e => e.Died.card).sort();
  if (!isDeepStrictEqual(died, ['EX1_097', 'EX1_558'])) throw Error(`Deaths differ: ${died}`);
  const heroHits = events.filter(e => e.Damaged && e.Damaged.target.Hero).map(e => ({ hero: e.Damaged.target.Hero, amount: e.Damaged.amount }));
  if (heroHits.length !== 2 || heroHits.some(h => h.amount !== 2)) throw Error(`Hero damage differs: ${JSON.stringify(heroHits)}`);
  if (after.observation.players[0].health !== 28 || after.observation.players[1].health !== 28) throw Error('Both heroes must take two');
  if (after.observation.players[0].board.length !== 0 || after.observation.players[1].board.length !== 0) throw Error('Both bodies must leave the board');
  if (after.observation.minions_died_this_turn !== 2) throw Error('Both bodies must count as deaths');
  if (!(await page.locator('.event-log').textContent())?.includes('造成 2 点伤害')) throw Error('Sweep log line is missing');
  await page.screenshot({ path: resolve('artifacts/desktop-drawback.png'), fullPage: true });
  await click('保存对局'); await page.locator('.file-toolbar').getByText('已保存：', { exact: false }).waitFor();
  await click('读取存档'); const restored = await stable(s => s.game_id !== after.game_id);
  if (!isDeepStrictEqual(restored.observation, after.observation) || !isDeepStrictEqual(restored.log, after.log)) throw Error('Drawback restore drift');
  await invoke('export_replay'); await click('观看回放'); await click('跳到结尾');
  await expect(page.getByTestId('replay-position')).toHaveText(`${after.observation.revision} / ${after.observation.revision}`);
  const frame = await invoke('seek_replay', { position: Number(after.observation.revision), viewer: 'One' });
  if (!isDeepStrictEqual(frame.observation, { ...after.observation, legal_actions: [] })) throw Error('Drawback replay drift');
  await click('返回牌桌');
  if (errors.length) throw Error(errors.join('\n'));
  const report = { version: boot.app_version, before: v.revision, after: after.observation.revision, checks: ['drawback card text for all four cards', 'abomination hits minions and both heroes', 'two counted deaths', 'both boards empty', 'save/load and replay'], errors };
  await writeFile(resolve('artifacts/desktop-drawback-qa.json'), JSON.stringify(report, null, 2));
  console.log('Native drawback QA passed:', JSON.stringify(report));
} finally { await browser.close(); }
