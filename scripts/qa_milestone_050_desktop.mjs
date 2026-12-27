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
  if (boot.releases.length !== 75) throw Error('Expected 75 catalogs');
  await expect(page.locator('#release-id')).toHaveValue('tgt-9786-ice-lance-v1');
  if (await page.locator('#release-id optgroup').count() !== 5) throw Error('Expected five eras');
  for (const release of ['classic-4944-ice-lance-v1', 'tgt-9786-ice-lance-v1']) {
    const cards = boot.releases.find(r => r.id === release)?.cards;
    for (const [id, cost, attack, field] of [['EX1_402', 2, 1, 'friendly_minion_damage_armor'], ['EX1_604', 3, 2, 'minion_damage_attack']]) {
      const c = cards?.find(c => c.id === id);
      if (!c || c.rarity !== 'Rare' || c.cost !== cost || c.attack !== attack || c.health !== 4 || c[field] !== 1) throw Error(`Wrong metadata ${id}`);
    }
  }
  for (const release of ['classic-4944-ice-lance-v1','tgt-9786-ice-lance-v1']) {
    const cards=boot.releases.find(r=>r.id===release).cards;
    for(const [id,cost,rarity] of [['EX1_410',1,'Epic'],['EX1_408',4,'Rare'],['EX1_391',2,'Common'],['EX1_607',0,'Common'],['EX1_603',2,'Common'],['EX1_414',8,'Legendary'],['EX1_393',2,'Common'],['CS2_031',1,'Common']]) {
      const c=cards.find(c=>c.id===id);if(!c||c.cost!==cost||c.rarity!==rarity)throw Error(`Wrong milestone metadata ${id}`);
    }
  }
  const mode = process.argv[2] ?? 'installed';
  await page.screenshot({ path: resolve(`artifacts/desktop-050-${mode}.png`), fullPage: true });
  const report = { version: boot.app_version, catalogs: boot.releases.length, default_release: 'tgt-9786-ice-lance-v1', eras: 5, eight_new_cards_verified: true, cold_start: true };
  await writeFile(resolve(`artifacts/desktop-050-${mode}-qa.json`), JSON.stringify(report, null, 2));
  console.log(JSON.stringify(report));
} finally { await browser.close(); }

