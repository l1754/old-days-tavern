// Requires prepare_weapon_draw's accepted-action checkpoint in the backed-up QA slot.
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
    throw Error('Weapon-draw checkpoint did not stabilize');
  }
  const previous = await snap(); await click('读取存档');
  const before = await stable(s => s.game_id !== previous?.game_id && s.observation.release.release_id === 'tgt-9786-weapon-draw-v1');
  const v = before.observation, card = v.hand.find(c => c.card_id === 'EX1_558');
  if (!card || v.players[1].weapon?.durability !== 1 || v.players[0].weapon !== null) throw Error('Wrong weapon-draw checkpoint');
  const def = boot.releases.find(r => r.id === 'tgt-9786-weapon-draw-v1').cards.find(c => c.id === 'CS2_106');
  if (def.durability !== 2) throw Error('Printed durability differs from the captured remaining value');
  const choices = v.legal_actions.filter(a => a.action.type === 'PlayCard' && a.action.card === card.handle);
  if (!choices.length || choices.some(a => a.action.target !== null)) throw Error('Automatic battlecry requested target');
  await expect(page.locator(`.hand-card[data-handle="${card.handle}"]`)).toContainText('抽取等同于其耐久度');
  await expect(page.locator(`.hand-card[data-handle="${card.handle}"]`)).toContainText('传说');
  await page.locator(`.hand-card[data-handle="${card.handle}"]`).click();
  const action = choices[0].action;
  if ((await snap()).observation.revision === v.revision) await page.locator(`.insert[data-position="${action.position}"]`).click();
  const after = await stable(s => BigInt(s.observation.revision) > BigInt(v.revision)), own = after.observation.players[0], enemy = after.observation.players[1];
  if (enemy.weapon !== null || own.weapon !== null) throw Error('Weapon scope differs');
  if (own.mana !== v.players[0].mana - 5) throw Error('Harrison cost differs');
  if (own.hand_count !== v.players[0].hand_count || own.deck_count !== v.players[0].deck_count - 1) throw Error('Draw count does not match captured durability');
  if (own.health !== v.players[0].health || enemy.health !== v.players[1].health || after.observation.minions_died_this_turn !== 0) throw Error('Battlecry damaged heroes or counted a minion');
  const events = after.log.at(-1).events;
  if (events.filter(e => e.WeaponBroken?.player === 'Two').length !== 1) throw Error('Weapon break event differs');
  if (events.filter(e => e.Drawn?.player === 'One').length !== 1) throw Error('Drawn event count differs');
  if (events.some(e => e.Damaged || e.Died || e.Burned)) throw Error('Unexpected battlecry events');
  await page.screenshot({ path: resolve('artifacts/desktop-weapon-draw.png'), fullPage: true });
  await click('保存对局'); await page.locator('.file-toolbar').getByText('已保存：', { exact: false }).waitFor();
  await click('读取存档'); const restored = await stable(s => s.game_id !== after.game_id);
  if (!isDeepStrictEqual(restored.observation, after.observation) || !isDeepStrictEqual(restored.log, after.log)) throw Error('Weapon-draw restore drift');
  await invoke('export_replay'); await click('观看回放'); await click('跳到结尾');
  await expect(page.getByTestId('replay-position')).toHaveText(`${after.observation.revision} / ${after.observation.revision}`);
  const frame = await invoke('seek_replay', { position: Number(after.observation.revision), viewer: 'One' });
  if (!isDeepStrictEqual(frame.observation, { ...after.observation, legal_actions: [] })) throw Error('Weapon-draw replay drift');
  await click('返回牌桌');
  if (errors.length) throw Error(errors.join('\n'));
  const report = { version: boot.app_version, before: v.revision, after: after.observation.revision, checks: ['remaining durability one vs printed two', 'automatic opposing weapon destruction', 'single captured draw', 'historical hand-card text', 'correct payment', 'no minion death or damage', 'save/load and replay'], errors };
  await writeFile(resolve('artifacts/desktop-weapon-draw-qa.json'), JSON.stringify(report, null, 2));
  console.log('Native weapon-draw QA passed:', JSON.stringify(report));
} finally { await browser.close(); }
