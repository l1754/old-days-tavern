// Requires prepare_fatigue's accepted-action checkpoint in the backed-up QA slot.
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
  await assertTarget(page);
  const errors = []; page.on('pageerror', e => errors.push(e.message));
  const invoke = (name, args) => page.evaluate(({ name, args }) => window.__TAURI_INTERNALS__.invoke(name, args), { name, args });
  const snap = () => invoke('get_snapshot');
  const click=async name=>{if(['保存对局','读取存档','恢复上一份','导出回放','观看回放'].includes(name)){const s=page.locator('details.battle-menu:not([open])>summary');if(await s.count())await s.click();}await page.getByRole('button',{name,exact:true}).click();};
  async function stable(predicate) {
    for (let i = 0; i < 100; i++) {
      const s = await snap();
      if (s && !s.computer_pending && predicate(s)) {
        await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor();
        return s;
      }
      await page.waitForTimeout(100);
    }
    throw Error('Fatigue state did not stabilize');
  }
  await click('读取存档');
  const before = await stable(s => s.observation.players[0].fatigue === 2 && s.observation.active_player === 'One');
  const view = before.observation, card = view.hand.find(c => c.card_id === 'CS2_023');
  if (!card || view.players[0].deck_count !== 0 || view.players[0].health !== 27) throw Error('Wrong fatigue checkpoint');
  await expect(page.locator('.hero-row.mine .fatigue-label')).toHaveText('下次疲劳 3');
  await page.locator(`.hand-card[data-handle="${card.handle}"]`).click();
  const after = await stable(s => BigInt(s.observation.revision) > BigInt(view.revision));
  const own = after.observation.players[0];
  if (own.fatigue !== 4 || own.health !== 20 || own.mana !== view.players[0].mana - 3 || own.deck_count !== 0) throw Error('Fatigue sequence differs');
  const amounts = after.log.at(-1).events.filter(e => e.Damaged?.target?.Hero === 'One').map(e => e.Damaged.amount);
  if (!isDeepStrictEqual(amounts, [3, 4]) || after.log.at(-1).events.some(e => e.Drawn)) throw Error('Fatigue draw events differ');
  await expect(page.locator('.hero-row.mine .fatigue-label')).toHaveText('下次疲劳 5');
  await page.setViewportSize({ width: 1000, height: 800 });
  const fits = await page.locator('.hero-row.mine .fatigue-label').evaluate(e => {
    const a = e.getBoundingClientRect(), b = e.parentElement.getBoundingClientRect();
    return a.left >= b.left && a.right <= b.right;
  });
  if (!fits) throw Error('Fatigue label overflows counter');
  await page.screenshot({ path: resolve('artifacts/desktop-fatigue.png'), fullPage: true });
  await page.setViewportSize({ width: 1440, height: 1000 });
  await click('保存对局');
  await page.locator('.file-toolbar').getByText('已保存：', { exact: false }).waitFor();
  await click('读取存档');
  const restored = await stable(s => s.game_id !== after.game_id);
  if (!isDeepStrictEqual(restored.observation, after.observation) || !isDeepStrictEqual(restored.log, after.log)) throw Error('Fatigue restore drift');
  await invoke('export_replay');
  await click('观看回放');
  await click('跳到结尾');
  await expect(page.getByTestId('replay-position')).toHaveText(`${after.observation.revision} / ${after.observation.revision}`);
  await expect(page.locator('.replay-boards section').first()).toContainText('下次疲劳 5');
  const frame = await invoke('seek_replay', { position: Number(after.observation.revision), viewer: 'One' });
  if (!isDeepStrictEqual(frame.observation, { ...after.observation, legal_actions: [] })) throw Error('Fatigue replay drift');
  await click('返回牌桌');
  if (errors.length) throw Error(errors.join('\n'));
  const report = { version: '0.21.0', revision: after.observation.revision, checks: ['public fatigue 2 to 4', 'sequential damage 3 and 4', 'empty deck has no drawn card', 'next fatigue UI 3 to 5', '1000px counter layout', 'save/load observations and events', 'full replay fatigue'], errors };
  await writeFile(resolve('artifacts/desktop-fatigue-qa.json'), JSON.stringify(report, null, 2));
  console.log('Native fatigue QA passed:', JSON.stringify(report));
} finally { await browser.close(); }
