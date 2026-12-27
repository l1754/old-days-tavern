// Requires prepare_legendary's accepted-action checkpoint in the backed-up QA slot.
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
    throw Error('Legendary checkpoint did not stabilize');
  }
  const targetElement = t => 'Hero' in t ? page.locator(`.hero[data-player="${t.Hero}"]`) : page.locator(`.minion[data-handle="${t.Minion}"]`);
  async function play(id, target = null) {
    const before = await snap(), v = before.observation, card = v.hand.find(c => c.card_id === id);
    const action = v.legal_actions.find(a => a.action.type === 'PlayCard' && a.action.card === card?.handle && isDeepStrictEqual(a.action.target, target))?.action;
    if (!action) throw Error(`Missing legal ${id}`);
    await page.locator(`.hand-card[data-handle="${card.handle}"]`).click();
    if (target) await targetElement(target).and(page.locator('.targetable')).click();
    if (action.position !== null && (await snap()).observation.revision === v.revision) await page.locator(`.insert[data-position="${action.position}"]`).click();
    return stable(s => BigInt(s.observation.revision) > BigInt(v.revision));
  }
  const previous = await snap();
  await click('读取存档');
  const before = await stable(s => s.game_id !== previous?.game_id && s.observation.release.release_id === 'tgt-9786-legendary-v1' && s.observation.phase === 'Playing');
  const v = before.observation, dragon = v.players[0].board.find(m => m.card_id === 'EX1_563'), spider = v.players[0].board.find(m => m.card_id === 'FP1_010');
  const ogre = v.players[1].board.find(m => m.card_id === 'CS2_200' && m.health === 7);
  if (!dragon || !spider?.poisonous || !ogre || v.players[0].spell_damage !== 5) throw Error('Wrong legendary checkpoint');
  await expect(page.locator(`.minion[data-handle="${dragon.handle}"]`)).toContainText('法术伤害 +5');
  await page.locator(`.minion[data-handle="${spider.handle}"]`).click();
  await page.locator(`.minion[data-handle="${ogre.handle}"].targetable`).click();
  let state = await stable(s => BigInt(s.observation.revision) > BigInt(v.revision));
  if (state.observation.players[1].board.some(m => m.handle === ogre.handle) || state.observation.players[0].board.find(m => m.handle === spider.handle)?.health !== 2) throw Error('Maexxna combat differs');
  if (!isDeepStrictEqual(state.log.at(-1).events.filter(e => e.Damaged).map(e => e.Damaged.amount), [2, 6])) throw Error('Spell power incorrectly boosted combat');
  state = await play('CS2_029', { Hero: 'Two' });
  if (!state.log.at(-1).events.some(e => e.Damaged?.amount === 11) || state.observation.players[1].health !== 19) throw Error('Malygos bonus differs');
  state = await play('CS2_203', { Minion: dragon.handle });
  if (state.observation.players[0].spell_damage !== 0 || !state.observation.players[0].board.find(m => m.handle === dragon.handle)?.silenced) throw Error('Silence retained legendary spell power');
  const after = await play('CS2_029', { Hero: 'Two' });
  if (!after.log.at(-1).events.some(e => e.Damaged?.amount === 6) || after.observation.players[1].health !== 13 || after.observation.players[0].mana !== 0) throw Error('Post-silence damage or mana differs');
  await page.screenshot({ path: resolve('artifacts/desktop-legendary.png'), fullPage: true });
  await click('保存对局'); await page.locator('.file-toolbar').getByText('已保存：', { exact: false }).waitFor();
  await click('读取存档'); const restored = await stable(s => s.game_id !== after.game_id);
  if (!isDeepStrictEqual(restored.observation, after.observation) || !isDeepStrictEqual(restored.log, after.log)) throw Error('Legendary restore drift');
  await invoke('export_replay'); await click('观看回放'); await click('跳到结尾');
  await expect(page.getByTestId('replay-position')).toHaveText(`${after.observation.revision} / ${after.observation.revision}`);
  const frame = await invoke('seek_replay', { position: Number(after.observation.revision), viewer: 'One' });
  if (!isDeepStrictEqual(frame.observation, { ...after.observation, legal_actions: [] })) throw Error('Legendary replay drift');
  await click('返回牌桌');
  if (errors.length) throw Error(errors.join('\n'));
  const report = { version: boot.app_version, before: v.revision, after: after.observation.revision, checks: ['singleton source definitions', 'Maexxna destroys high-health target', 'combat ignores spell power', 'Fireball 11 with Malygos', 'silence removes five', 'Fireball 6 after silence', 'correct mana', 'save/load and replay'], errors };
  await writeFile(resolve('artifacts/desktop-legendary-qa.json'), JSON.stringify(report, null, 2));
  console.log('Native legendary QA passed:', JSON.stringify(report));
} finally { await browser.close(); }
