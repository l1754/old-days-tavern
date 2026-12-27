// Requires prepare_weapon_deathrattle's accepted-action checkpoint in the QA slot.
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
    throw Error('Weapon deathrattle checkpoint did not stabilize');
  }
  // Any dialog left open by an earlier attempt would swallow later clicks.
  await page.keyboard.press('Escape');
  await page.waitForTimeout(200);
  const previous = await snap(); await click('读取存档');
  const before = await stable(s => s.game_id !== previous?.game_id && s.observation.release.release_id === 'tgt-9786-weapon-deathrattle-v1');
  const v = before.observation;
  const axe = v.players[0].weapon, egg = v.players[0].board.find(m => m.card_id === 'FP1_007');
  const creeper = v.players[1].board.find(m => m.card_id === 'FP1_002');
  if (!axe || !egg || !creeper) throw Error('Wrong weapon deathrattle checkpoint');
  if (axe.card_id !== 'FP1_021' || axe.durability !== 1 || axe.attack !== 4) throw Error('Death\'s Bite must be one swing from breaking');
  if (axe.play_order === 0 || axe.play_order >= creeper.play_order) throw Error('The weapon must enter play before the creeper');
  if (v.players[0].board.length !== 1 || v.players[1].board.length !== 1 || v.minions_died_this_turn !== 0) throw Error('Weapon checkpoint is not minimal');
  const defs = boot.releases.find(r => r.id === 'tgt-9786-weapon-deathrattle-v1').cards;
  const axeDef = defs.find(c => c.id === 'FP1_021');
  if (axeDef.kind !== 'Weapon' || axeDef.class !== 'Warrior' || axeDef.durability !== 2) throw Error('Death\'s Bite data differs');
  if (!isDeepStrictEqual(axeDef.deathrattle, [{ op: 'DamageMinions', amount: 1, scope: 'All' }])) throw Error('Death\'s Bite deathrattle differs');
  // Death's Bite is a Warrior card, so the deck panel needs the Warrior list.
  await page.locator('#hero-class').selectOption('Warrior');
  await click('编辑开局牌组');
  const modal = page.getByRole('dialog', { name: '编辑开局牌组' }); await modal.waitFor();
  await modal.getByRole('textbox', { name: '搜索卡牌' }).fill('死亡之咬');
  if (!(await modal.locator('[data-card-id="FP1_021"] p').textContent())?.includes('对所有随从造成 1 点伤害')) throw Error('Death\'s Bite card text is missing');
  await page.keyboard.press('Escape'); await modal.waitFor({ state: 'hidden' });
  const attack = v.legal_actions.find(a => a.action.type === 'Attack' && a.action.attacker.Hero === 'One' && a.action.defender.Minion === creeper.handle);
  if (!attack) throw Error('The hero cannot swing into the creeper');
  await page.locator('.hero[data-player="One"]').click();
  await page.locator(`.minion[data-handle="${creeper.handle}"].targetable`).click();
  const after = await stable(s => BigInt(s.observation.revision) > BigInt(v.revision));
  const events = after.log.at(-1).events;
  const died = events.filter(e => e.Died).map(e => e.Died.card);
  const broken = events.findIndex(e => e.WeaponBroken);
  // The hero's retaliation also deals one, so look for the sweep after the break.
  const sweep = events.findIndex((e, i) => i > broken && e.Damaged?.amount === 1);
  const spider = events.findIndex(e => e.Summoned?.card === 'FP1_002t');
  if (!isDeepStrictEqual(died, ['FP1_002'])) throw Error(`Deaths differ: ${died}`);
  if (broken < 0 || sweep < 0) throw Error('The axe must break and sweep');
  // The axe entered play first, so its sweep resolves before the spiders hatch.
  if (!(events.findIndex(e => e.Damaged?.amount === 4) < broken && broken < sweep && sweep < spider)) throw Error('Weapon sweep must follow combat damage and precede the spiders');
  if (after.observation.players[0].weapon) throw Error('The weapon must leave play');
  const own = after.observation.players[0].board;
  if (own.length !== 1 || own[0].card_id !== 'FP1_007' || own[0].health !== 1) throw Error('The sweep must leave the egg at one health');
  const spiders = after.observation.players[1].board;
  if (spiders.length !== 2 || spiders.some(m => m.card_id !== 'FP1_002t' || m.health !== 1 || !m.summoning_sick)) throw Error('Fresh spiders must be untouched and sick');
  if (after.observation.minions_died_this_turn !== 1) throw Error('Only the creeper must count as a minion death');
  if (after.observation.players[0].health !== v.players[0].health - 1) throw Error('The 1/2 creeper must retaliate for one');
  if (after.observation.players[1].health !== v.players[1].health) throw Error('The enemy hero must not take the swing');
  const log = await page.locator('.event-log').textContent();
  if (!log?.includes('的武器被摧毁') || !log?.includes('召唤了 鬼灵蜘蛛')) throw Error('Log lines are missing');
  await page.screenshot({ path: resolve('artifacts/desktop-weapon-deathrattle.png'), fullPage: true });
  await click('保存对局'); await page.locator('.file-toolbar').getByText('已保存：', { exact: false }).waitFor();
  await click('读取存档'); const restored = await stable(s => s.game_id !== after.game_id);
  if (!isDeepStrictEqual(restored.observation, after.observation) || !isDeepStrictEqual(restored.log, after.log)) throw Error('Weapon deathrattle restore drift');
  await invoke('export_replay'); await click('观看回放'); await click('跳到结尾');
  await expect(page.getByTestId('replay-position')).toHaveText(`${after.observation.revision} / ${after.observation.revision}`);
  const frame = await invoke('seek_replay', { position: Number(after.observation.revision), viewer: 'One' });
  if (!isDeepStrictEqual(frame.observation, { ...after.observation, legal_actions: [] })) throw Error('Weapon deathrattle replay drift');
  await click('返回牌桌');
  if (errors.length) throw Error(errors.join('\n'));
  const report = { version: boot.app_version, before: v.revision, after: after.observation.revision, checks: ['weapon card text', 'public weapon play order', 'break on last durability point', 'sweep before the spiders', 'egg chipped to one health', 'weapon is not a minion death', 'log lines', 'save/load and replay'], errors };
  await writeFile(resolve('artifacts/desktop-weapon-deathrattle-qa.json'), JSON.stringify(report, null, 2));
  console.log('Native weapon deathrattle QA passed:', JSON.stringify(report));
} finally { await browser.close(); }
