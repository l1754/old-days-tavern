import { assertTarget } from './qa_target.mjs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { writeFile } from 'node:fs/promises';
const require = createRequire(resolve('apps/desktop/package.json'));
const { chromium, expect } = require('@playwright/test');
const browser = await chromium.connectOverCDP('http://127.0.0.1:9223');
try {
  const page = browser.contexts().flatMap(c => c.pages()).find(p => p.url().includes('tauri.localhost'));
  const boot = await assertTarget(page), releaseId = 'tgt-9786-legendary-v1';
  const release = boot.releases.find(r => r.id === releaseId), preset = release.presets.find(p => p.rules.class === 'Mage');
  const invoke = (name, args) => page.evaluate(({ name, args }) => window.__TAURI_INTERNALS__.invoke(name, args), { name, args });
  const click = name => page.getByRole('button', { name, exact: true }).click();
  const names = Object.fromEntries(release.cards.map(c => [c.id, c.name]));
  await page.locator('#release-id').selectOption(releaseId);
  await page.locator('#hero-class').selectOption('Mage');
  await click('编辑开局牌组');
  const modal = page.getByRole('dialog', { name: '编辑开局牌组' });
  await modal.getByRole('button', { name: `移除${names.EX1_170}`, exact: true }).click();
  for (const id of ['EX1_563', 'FP1_010']) {
    if (preset.rules.choices.find(c => c.card_id === id)?.max_copies !== 1) throw Error('Bootstrap singleton limit differs');
    const row = modal.locator(`[data-card-id="${id}"]`);
    await expect(row).toContainText('传说'); await expect(row).toContainText('最多 1 张');
    await expect(row.getByRole('button', { name: `加入${names[id]}`, exact: true })).toBeDisabled();
  }
  await expect(modal.getByRole('button', { name: `加入${names.EX1_170}`, exact: true })).toBeEnabled();
  await modal.getByRole('button', { name: `移除${names.EX1_563}`, exact: true }).click();
  await modal.getByRole('button', { name: `加入${names.EX1_563}`, exact: true }).click();
  await expect(modal.getByRole('button', { name: `加入${names.EX1_563}`, exact: true })).toBeDisabled();
  await modal.getByRole('button', { name: `加入${names.EX1_170}`, exact: true }).click();
  await modal.getByRole('button', { name: '使用这副牌组', exact: true }).click();
  await expect(modal).not.toBeVisible();
  await click(await invoke('get_snapshot') ? '重新开始' : '进入酒馆');
  await page.waitForFunction(async () => {
    const s = await window.__TAURI_INTERNALS__.invoke('get_snapshot');
    return s && !s.computer_pending && s.observation.release.release_id === 'tgt-9786-legendary-v1';
  });
  const before = await invoke('get_snapshot');
  for (const id of ['EX1_563', 'FP1_010']) {
    const bad = [...preset.cards]; bad[bad.findIndex(c => c !== id)] = id;
    const issues = await invoke('validate_deck', { releaseId, heroClass: 'Mage', cards: bad });
    if (!issues.some(i => i.type === 'TooManyCopies' && i.card === id && i.limit === 1 && i.count === 2)) throw Error('Rust duplicate validation differs');
    let rejected = false;
    try { await invoke('new_game', { releaseId, heroClass: 'Mage', deck: bad }); } catch { rejected = true; }
    if (!rejected) throw Error('Duplicate legendary started a match');
    const after = await invoke('get_snapshot');
    if (after.game_id !== before.game_id || after.observation.revision !== before.observation.revision) throw Error('Invalid deck replaced live match');
  }
  const report = { version: boot.app_version, checks: ['legendary cap one with room remaining', 'ordinary cap two', 'remove/re-add singleton', 'rarity and limit labels', 'Rust duplicate rejection', 'invalid start preserves match'] };
  await writeFile(resolve('artifacts/desktop-legendary-deck-qa.json'), JSON.stringify(report, null, 2));
  console.log('Native legendary deck QA passed:', JSON.stringify(report));
} finally { await browser.close(); }
