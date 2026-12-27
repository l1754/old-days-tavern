// Verifies the personal deck library is the only source of a new game.
import { assertTarget } from './qa_target.mjs';
import { createRequire } from 'node:module';
import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
const require = createRequire(resolve('apps/desktop/package.json'));
const { chromium } = require('@playwright/test');
const browser = await chromium.connectOverCDP(`http://127.0.0.1:${process.env.DSH_WEBVIEW_PORT??'9223'}`);
try {
  const page = browser.contexts().flatMap(c => c.pages()).find(p => p.url().includes('tauri.localhost') || p.url().includes('127.0.0.1:1420'));
  if (!page) throw Error('Desktop target not found');
  await assertTarget(page);
  await page.reload();
  await page.getByRole('heading', { name: '旧日炉石', exact: true }).waitFor();
  const invoke = (name, args) => page.evaluate(({ name, args }) => window.__TAURI_INTERNALS__.invoke(name, args), { name, args });
  const boot = await invoke('bootstrap');
  const seeded = boot.saved_decks.filter(d => d.id.startsWith('builtin-classic-4944-classes-v23-'));
  if (seeded.length !== 4) throw Error('Expected four builtin decks, got ' + seeded.length);
  if (boot.preset_decks.length) console.log('legacy presets still exposed separately:', boot.preset_decks.length);

  await page.getByRole('button', { name: '⚙ 开局设置' }).click();
  const select = page.locator('#deck-preset');
  await select.waitFor();
  const optionCount = await select.locator('option').count();
  const mageDecks = seeded.filter(d => d.class === 'Mage');
  if (optionCount !== mageDecks.length) throw Error('Deck select must list only current-class decks, got ' + optionCount);
  const startButton = page.getByRole('button', { name: /开始对局|重新开始/, exact: true });
  if (await startButton.isDisabled()) throw Error('Start should be enabled with a seeded deck');

  const freeze = seeded.find(d => d.name.includes('冰法'));
  await select.selectOption(freeze.id);
  await startButton.click();
  await page.locator('.table').waitFor();
  for (let i = 0; i < 12 && await page.getByRole('button', { name: /确认换牌/ }).isVisible(); i++) {
    await page.getByRole('button', { name: /确认换牌/ }).click().catch(() => {});
    await page.waitForTimeout(400);
  }
  await page.waitForFunction(async () => {
    const s = await window.__TAURI_INTERNALS__.invoke('get_snapshot');
    return s && !s.computer_pending && s.observation.phase === 'Playing';
  }, null, { timeout: 60000 });
  const receipt = await invoke('export_replay');
  const replay = JSON.parse(await readFile(receipt.path, 'utf8'));
  const played = replay.payload.replay.config.decks[0];
  const expected = freeze.cards;
  if ([...played].sort().join() !== [...expected].sort().join()) throw Error('Started game did not use the selected deck');

  // Copy the selected deck into a new personal deck.
  await page.getByRole('button', { name: '⚙ 开局设置' }).click();
  await page.getByRole('button', { name: '复制一份' }).click();
  const nameInput = page.getByRole('textbox', { name: '卡组名称' });
  await nameInput.fill('QA 冰法副本');
  await page.getByRole('button', { name: '保存到我的卡组' }).click();
  await page.locator('.deck-builder').waitFor({ state: 'detached' });
  const afterCopy = await invoke('list_saved_decks');
  const copy = afterCopy.find(d => d.name === 'QA 冰法副本');
  if (!copy) throw Error('Copied deck missing');
  if (copy.id === freeze.id) throw Error('Copy reused the original id');
  if ((await select.inputValue()) !== copy.id) throw Error('New deck was not selected after save');

  // Edit the copy in place and rename it.
  await page.getByRole('button', { name: '编辑当前卡组' }).click();
  await page.getByRole('textbox', { name: '卡组名称' }).fill('QA 冰法改名');
  await page.getByRole('button', { name: '保存修改' }).click();
  await page.locator('.deck-builder').waitFor({ state: 'detached' });
  const afterEdit = await invoke('list_saved_decks');
  if (afterEdit.length !== afterCopy.length) throw Error('Edit created a new deck instead of updating');
  const renamed = afterEdit.find(d => d.id === copy.id);
  if (!renamed || renamed.name !== 'QA 冰法改名') throw Error('Rename did not persist on the same id');

  // Cost filter is exclusive: picking one cost clears the previous one.
  await page.getByRole('button', { name: '新建卡组' }).click();
  const costs = page.locator('.deck-filter-costs button');
  await costs.first().waitFor();
  await page.getByRole('button', { name: '4', exact: true }).click();
  await page.getByRole('button', { name: '2', exact: true }).click();
  const active = await page.locator('.deck-filter-costs button[aria-pressed="true"]').allInnerTexts();
  if (active.length !== 1 || active[0].trim() !== '2') throw Error('Cost filter must be exclusive, got ' + JSON.stringify(active));
  const listed = await page.locator('.deck-card').count();
  const anyOddCost = await page.evaluate(() => [...document.querySelectorAll('.deck-card .deck-cost')].some(e => e.textContent.trim() !== '2'));
  if (!listed || anyOddCost) throw Error('Cost filter leaked cards of other costs');
  await page.getByRole('button', { name: '全部', exact: true }).click();
  const allActive = await page.locator('.deck-filter-costs button[aria-pressed="true"]').allInnerTexts();
  if (allActive.length !== 1 || allActive[0].trim() !== '全部') throw Error('全部 should clear the cost filter');
  await page.getByRole('button', { name: '返回牌桌' }).click();

  // Delete returns to the seeded library and keeps markers so it is not re-seeded.
  await page.getByRole('button', { name: '删除该卡组' }).click();
  await page.waitForTimeout(500);
  const afterDelete = await invoke('list_saved_decks');
  if (afterDelete.some(d => d.id === copy.id)) throw Error('Delete did not remove the deck');
  if (afterDelete.length !== 4) throw Error('Delete should restore the four builtin decks');
  await page.reload();
  await page.getByRole('heading', { name: '旧日炉石', exact: true }).waitFor();
  const reboot = await invoke('bootstrap');
  if (reboot.saved_decks.length !== 4) throw Error('Seeding was not idempotent across restart');
  console.log(JSON.stringify({ seeded: seeded.map(d => d.name), copyIdStable: true, editedInPlace: true, remaining: afterDelete.length }));
} finally { await browser.close(); }