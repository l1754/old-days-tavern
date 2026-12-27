// Requires prepare_weapon_break's accepted-action checkpoint in the backed-up slot.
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
    throw Error('Weapon-break checkpoint did not stabilize');
  }
  const previous = await snap(); await click('读取存档');
  const before = await stable(s => s.game_id !== previous?.game_id && s.observation.release.release_id === 'tgt-9786-weapon-break-v1');
  const v = before.observation, card = v.hand.find(c => c.card_id === 'EX1_066');
  if (!card || v.players[0].weapon?.durability !== 2 || v.players[1].weapon?.durability !== 1) throw Error('Wrong weapon checkpoint');
  const choices = v.legal_actions.filter(a => a.action.type === 'PlayCard' && a.action.card === card.handle);
  if (!choices.length || choices.some(a => a.action.target !== null)) throw Error('Automatic battlecry requested target');
  await expect(page.locator(`.hand-card[data-handle="${card.handle}"]`)).toContainText('摧毁对手的武器');
  await page.locator(`.hand-card[data-handle="${card.handle}"]`).click();
  const action = choices[0].action;
  if ((await snap()).observation.revision === v.revision) await page.locator(`.insert[data-position="${action.position}"]`).click();
  const after = await stable(s => BigInt(s.observation.revision) > BigInt(v.revision)), own = after.observation.players[0], enemy = after.observation.players[1];
  if (enemy.weapon !== null || !isDeepStrictEqual(own.weapon, v.players[0].weapon) || own.mana !== v.players[0].mana - 2) throw Error('Weapon scope or payment differs');
  if (enemy.health !== v.players[1].health || own.health !== v.players[0].health || after.observation.minions_died_this_turn !== 0) throw Error('Weapon destruction damaged heroes or counted a minion');
  const events = after.log.at(-1).events;
  if (events.filter(e => e.WeaponBroken?.player === 'Two').length !== 1 || events.some(e => e.Damaged || e.Died || e.Drawn)) throw Error('Weapon destruction events differ');
  await page.screenshot({ path: resolve('artifacts/desktop-weapon-break.png'), fullPage: true });
  await click('保存对局'); await page.locator('.file-toolbar').getByText('已保存：', { exact: false }).waitFor();
  await click('读取存档'); const restored = await stable(s => s.game_id !== after.game_id);
  if (!isDeepStrictEqual(restored.observation, after.observation) || !isDeepStrictEqual(restored.log, after.log)) throw Error('Weapon restore drift');
  await invoke('export_replay'); await click('观看回放'); await click('跳到结尾');
  await expect(page.getByTestId('replay-position')).toHaveText(`${after.observation.revision} / ${after.observation.revision}`);
  const frame = await invoke('seek_replay', { position: Number(after.observation.revision), viewer: 'One' });
  if (!isDeepStrictEqual(frame.observation, { ...after.observation, legal_actions: [] })) throw Error('Weapon replay drift');
  await click('返回牌桌');
  if (errors.length) throw Error(errors.join('\n'));
  const report = { version: boot.app_version, before: v.revision, after: after.observation.revision, checks: ['automatic opposing weapon destruction', 'own weapon preserved', 'spent durability target', 'correct payment', 'no minion death or damage', 'save/load and replay'], errors };
  await writeFile(resolve('artifacts/desktop-weapon-break-qa.json'), JSON.stringify(report, null, 2));
  console.log('Native weapon-break QA passed:', JSON.stringify(report));
} finally { await browser.close(); }
