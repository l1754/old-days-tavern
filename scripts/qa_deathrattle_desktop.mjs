// Requires prepare_deathrattle's accepted-action checkpoint in the backed-up QA slot.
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
    throw Error('Deathrattle checkpoint did not stabilize');
  }
  const previous = await snap(); await click('读取存档');
  const before = await stable(s => s.game_id !== previous?.game_id && s.observation.release.release_id === 'tgt-9786-deathrattle-v1');
  const v = before.observation;
  const gnome = v.players[0].board.find(m => m.card_id === 'EX1_029');
  const hoarder = v.players[1].board.find(m => m.card_id === 'EX1_096');
  const whirlwind = v.hand.find(c => c.card_id === 'EX1_400');
  if (!gnome || !hoarder || !whirlwind || v.players[0].mana < 1) throw Error('Wrong deathrattle checkpoint');
  if (gnome.play_order >= hoarder.play_order) throw Error('Public play order differs from the checkpoint');
  const defs = boot.releases.find(r => r.id === 'tgt-9786-deathrattle-v1').cards;
  if (!isDeepStrictEqual(defs.find(c => c.id === 'EX1_029').deathrattle, [{ op: 'Damage', amount: 2, target: 'OpposingHero' }])) throw Error('Gnome deathrattle data differs');
  if (!isDeepStrictEqual(defs.find(c => c.id === 'EX1_096').deathrattle, [{ op: 'Draw', count: 1 }])) throw Error('Hoarder deathrattle data differs');
  for (const minion of [gnome, hoarder]) {
    await expect(page.locator(`.minion[data-handle="${minion.handle}"] .minion-tag`)).toContainText('亡语');
  }
  const heroTwo = v.players[1].health, handTwo = v.players[1].hand_count, deckTwo = v.players[1].deck_count;
  const choices = v.legal_actions.filter(a => a.action.type === 'PlayCard' && a.action.card === whirlwind.handle);
  if (!choices.length) throw Error('Whirlwind is not legal');
  await page.locator(`.hand-card[data-handle="${whirlwind.handle}"]`).click();
  const after = await stable(s => BigInt(s.observation.revision) > BigInt(v.revision));
  const events = after.log.at(-1).events;
  const deathIndex = id => events.findIndex(e => e.Died?.card === id);
  if (deathIndex('EX1_029') < 0 || deathIndex('EX1_096') < 0) throw Error('Both rattlers must die');
  if (deathIndex('EX1_029') > deathIndex('EX1_096')) throw Error('Deaths must follow public play order');
  const gnomeHit = events.findIndex(e => e.Damaged?.target?.Hero === 'Two' && e.Damaged.amount === 2);
  if (gnomeHit < deathIndex('EX1_029')) throw Error('The gnome rattle must resolve after its death');
  if (after.observation.players[1].health !== heroTwo - 2) throw Error('Gnome damage to the enemy hero differs');
  if (after.observation.players[1].hand_count !== handTwo + 1 || after.observation.players[1].deck_count !== deckTwo - 1) throw Error('Hoarder draw differs');
  if (after.observation.minions_died_this_turn !== 2) throw Error('Death count must include both rattlers');
  if (after.observation.players[0].health !== v.players[0].health) throw Error('Own hero must not be hit by the gnome');
  await page.screenshot({ path: resolve('artifacts/desktop-deathrattle.png'), fullPage: true });
  await click('保存对局'); await page.locator('.file-toolbar').getByText('已保存：', { exact: false }).waitFor();
  await click('读取存档'); const restored = await stable(s => s.game_id !== after.game_id);
  if (!isDeepStrictEqual(restored.observation, after.observation) || !isDeepStrictEqual(restored.log, after.log)) throw Error('Deathrattle restore drift');
  await invoke('export_replay'); await click('观看回放'); await click('跳到结尾');
  await expect(page.getByTestId('replay-position')).toHaveText(`${after.observation.revision} / ${after.observation.revision}`);
  const frame = await invoke('seek_replay', { position: Number(after.observation.revision), viewer: 'One' });
  if (!isDeepStrictEqual(frame.observation, { ...after.observation, legal_actions: [] })) throw Error('Deathrattle replay drift');
  await click('返回牌桌');
  if (errors.length) throw Error(errors.join('\n'));
  const report = { version: boot.app_version, before: v.revision, after: after.observation.revision, checks: ['public play order', 'deathrattle card text', 'play order death resolution', 'gnome hits the enemy hero', 'hoarder draws for its owner', 'two counted deaths', 'save/load and replay'], errors };
  await writeFile(resolve('artifacts/desktop-deathrattle-qa.json'), JSON.stringify(report, null, 2));
  console.log('Native deathrattle QA passed:', JSON.stringify(report));
} finally { await browser.close(); }
