import { assertTarget } from './qa_target.mjs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { writeFile } from 'node:fs/promises';
import { isDeepStrictEqual } from 'node:util';
const require = createRequire(resolve('apps/desktop/package.json'));
const { chromium, expect } = require('@playwright/test');
const releaseId = process.argv[2] ?? 'tgt-9786-class-minion-v2';
const expectedRarity = releaseId.endsWith('-v1') ? 'Free' : 'Common';
const browser = await chromium.connectOverCDP('http://127.0.0.1:9223');
try {
  const page = browser.contexts().flatMap(c => c.pages()).find(p => p.url().includes('tauri.localhost'));
  const boot = await assertTarget(page), errors = [];
  page.on('pageerror', error => errors.push(error.message));
  const invoke = (name, args) => page.evaluate(({ name, args }) => window.__TAURI_INTERNALS__.invoke(name, args), { name, args });
  const click=async name=>{if(['保存对局','读取存档','恢复上一份','导出回放','观看回放'].includes(name)){const s=page.locator('details.battle-menu:not([open])>summary');if(await s.count())await s.click();}await page.getByRole('button',{name,exact:true}).click();};
  async function stable(predicate) {
    for (let i = 0; i < 150; i++) {
      const state = await invoke('get_snapshot');
      if (state && !state.computer_pending && predicate(state)) {
        await page.locator(`.table[data-game-id="${state.game_id}"][data-revision="${state.observation.revision}"]`).waitFor();
        return state;
      }
      await page.waitForTimeout(100);
    }
    throw Error('Class-minion checkpoint did not stabilize');
  }
  await page.keyboard.press('Escape');
  const previous = await invoke('get_snapshot');
  await click('读取存档');
  const before = await stable(s => s.game_id !== previous?.game_id && s.observation.release.release_id === releaseId);
  const view = before.observation;
  const sylvanas = view.players[0].board.find(m => m.card_id === 'EX1_016');
  const enemy = view.players[1].board.find(m => m.card_id === 'NEW1_011');
  const fireball = view.hand.find(c => c.card_id === 'CS2_029');
  if (!sylvanas || !enemy || !fireball || view.players[1].board.length !== 1) throw Error('Wrong class-minion checkpoint');
  const definition = boot.releases.find(r => r.id === view.release.release_id).cards.find(c => c.id === 'NEW1_011');
  if (definition.class !== 'Warrior' || definition.cost !== 4 || definition.attack !== 4 || definition.health !== 3 || definition.rarity !== expectedRarity || !isDeepStrictEqual(definition.keywords, ['Charge'])) throw Error('Wrong class-minion definition');
  await page.locator('#release-id').selectOption(view.release.release_id);
  for (const [className, expected] of [['Mage', 0], ['Warrior', 1]]) {
    await page.locator('#hero-class').selectOption(className);
    await page.getByRole('button', { name: /^(编辑开局牌组|自定义牌组)$/ }).click();
    const modal = page.getByRole('dialog', { name: '编辑开局牌组' });
    await modal.getByRole('textbox', { name: '搜索卡牌' }).fill(definition.name);
    await expect(modal.locator('[data-card-id="NEW1_011"]')).toHaveCount(expected);
    if (expected) await expect(modal.locator('[data-card-id="NEW1_011"] p')).toContainText('冲锋');
    await page.keyboard.press('Escape');
    await modal.waitFor({ state: 'hidden' });
  }
  await page.locator(`.hand-card[data-handle="${fireball.handle}"]`).click();
  await page.locator(`.minion[data-handle="${sylvanas.handle}"].targetable`).click();
  const stolen = await stable(s => BigInt(s.observation.revision) > BigInt(view.revision));
  const events = stolen.log.at(-1).events;
  if (!events.some(e => e.ControlChanged?.card === 'NEW1_011' && e.ControlChanged.from === 'Two' && e.ControlChanged.to === 'One')) throw Error('Class body did not change control');
  if (events.some(e => e.Summoned?.card === 'NEW1_011')) throw Error('Control change was treated as a summon');
  const body = stolen.observation.players[0].board[0];
  if (body.card_id !== 'NEW1_011' || !body.can_attack || body.health !== 3 || stolen.observation.players[1].board.length) throw Error('Stolen charge body is not usable');
  const healthBefore = stolen.observation.players[1].health;
  await page.locator(`.minion[data-handle="${body.handle}"]`).click();
  await page.locator('.hero-row.enemy .hero-plate.targetable').click();
  const after = await stable(s => BigInt(s.observation.revision) > BigInt(stolen.observation.revision));
  if (after.observation.players[1].health !== healthBefore - 4 || after.observation.players[0].board[0].can_attack) throw Error('Stolen body attack did not exhaust normally');
  await page.screenshot({ path: resolve('artifacts/desktop-class-minion.png'), fullPage: true });
  await click('保存对局');
  await page.locator('.file-toolbar').getByText('已保存：', { exact: false }).waitFor();
  await click('读取存档');
  const restored = await stable(s => s.game_id !== after.game_id);
  if (!isDeepStrictEqual(restored.observation, after.observation)) throw Error('Class-minion save/load drift');
  await invoke('export_replay');
  await click('观看回放');
  await click('跳到结尾');
  const frame = await invoke('seek_replay', { position: Number(after.observation.revision), viewer: 'One' });
  if (!isDeepStrictEqual(frame.observation, { ...after.observation, legal_actions: [] })) throw Error('Class-minion replay drift');
  await click('返回牌桌');
  if (errors.length) throw Error(errors.join('\n'));
  const report = { version: boot.app_version, before: view.revision, after: after.observation.revision, checks: ['class-filtered deck builder', `${expectedRarity} rarity and Charge text`, 'real cross-class control', 'charge body attack', 'save/load and replay'], errors };
  await writeFile(resolve('artifacts/desktop-class-minion-qa.json'), JSON.stringify(report, null, 2));
  console.log('Native class-minion QA passed:', JSON.stringify(report));
} finally { await browser.close(); }
