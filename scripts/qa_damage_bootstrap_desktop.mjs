import { assertTarget } from './qa_target.mjs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { writeFile } from 'node:fs/promises';
const require = createRequire(resolve('apps/desktop/package.json'));
const { chromium, expect } = require('@playwright/test');
const browser = await chromium.connectOverCDP('http://127.0.0.1:9223');
try {
  const pages = browser.contexts().flatMap(c => c.pages());
  const page = pages.find(p => p.url().includes('tauri.localhost')) ?? pages[0] ?? await browser.contexts()[0].waitForEvent('page');
  await page.waitForURL(/tauri\.localhost/);
  const boot = await assertTarget(page);
  if (boot.releases.length !== 65) throw Error('Expected 65 catalogs');
  await expect(page.locator('#release-id')).toHaveValue('tgt-9786-damage-triggers-v1');
  if (await page.locator('#release-id optgroup').count() !== 5) throw Error('Expected five eras');
  for (const release of ['classic-4944-damage-triggers-v1', 'tgt-9786-damage-triggers-v1']) {
    const cards = boot.releases.find(r => r.id === release)?.cards;
    for (const [id, cost, attack, field] of [['EX1_402', 2, 1, 'friendly_minion_damage_armor'], ['EX1_604', 3, 2, 'minion_damage_attack']]) {
      const c = cards?.find(c => c.id === id);
      if (!c || c.rarity !== 'Rare' || c.cost !== cost || c.attack !== attack || c.health !== 4 || c[field] !== 1) throw Error(`Wrong metadata ${id}`);
    }
  }
  const mode = process.argv[2] ?? 'installed';
  await page.screenshot({ path: resolve(`artifacts/desktop-049-${mode}.png`), fullPage: true });
  const report = { version: boot.app_version, catalogs: boot.releases.length, default_release: 'tgt-9786-damage-triggers-v1', eras: 5, two_new_cards_verified: true, cold_start: true };
  await writeFile(resolve(`artifacts/desktop-049-${mode}-qa.json`), JSON.stringify(report, null, 2));
  console.log(JSON.stringify(report));
} finally { await browser.close(); }

