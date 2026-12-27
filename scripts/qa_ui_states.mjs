import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { assertTarget } from './qa_target.mjs';
const root = resolve(import.meta.dirname, '..');
const require = createRequire(resolve(root, 'apps/desktop/package.json'));
const { chromium } = require('@playwright/test');
const browser = await chromium.connectOverCDP(`http://127.0.0.1:${process.env.DSH_WEBVIEW_PORT ?? '9223'}`);
try {
  const page = browser.contexts().flatMap(c => c.pages()).find(p => p.url().includes('tauri.localhost') || p.url().includes('127.0.0.1:1420'));
  if (!page) throw Error('Desktop QA target not found');
  await assertTarget(page);
  await page.setViewportSize({ width: 1180, height: 740 });
  const metrics = await page.evaluate(() => {
    for (const row of document.querySelectorAll('.hero-row')) {
      const vitals = row.querySelector('.hero-vitals');
      row.querySelector('.vital.health b').textContent = '100';
      vitals.insertAdjacentHTML('beforeend', '<span class="vital armor">⛨ <b>99</b></span><span class="vital attack ready">⚔ <b>12</b></span>');
      row.querySelector('.hero-plate').classList.add('ready');
      row.querySelector('.power-cost').textContent = '10';
      row.querySelector('.mana-count').innerHTML = '10<i>/10</i>';
      row.querySelector('.mana-gems').innerHTML = '<span class="mana-gem filled"></span>'.repeat(10);
      row.querySelector('.hero-stock').innerHTML = '<span class="stock-item"><small>牌库</small><b>30</b></span><span class="stock-item"><small>手牌</small><b>10</b></span>';
      row.querySelector('.hero-resources').insertAdjacentHTML('beforeend', '<button class="weapon-readout">武器 ⚔ 10 / ◈ 10</button>');
    }
    return [...document.querySelectorAll('.hero-row')].map(row => {
      const box = selector => row.querySelector(selector).getBoundingClientRect();
      const cluster = box('.hero-cluster'), face = box('.hero'), stock = box('.hero-stock'), power = box('.power'), cost = box('.power-cost'), mana = box('.hero-mana'), weapon = box('.weapon-readout');
      const health = box('.vital.health'), armor = box('.vital.armor'), attack = box('.vital.attack');
      return { cluster: cluster.toJSON(), face: face.toJSON(), overlaps: stock.right > face.left + 1 || face.right > power.left + 1 || health.right > armor.left + 1 || armor.right > attack.left + 1 || mana.right > weapon.left + 1 || cost.right > power.right + 1, spills: ['.vital.health', '.vital.armor', '.vital.attack', '.power-cost', '.weapon-readout'].filter(selector => { const el = row.querySelector(selector); return el.scrollWidth > el.clientWidth + 1; }), supportInside: power.right <= cluster.right + 1 && face.height <= 54 };
    });
  });
  await page.screenshot({ path: resolve(root, 'artifacts/ui-refresh/edge-states-1180.png') });
  await page.reload();
  if (metrics.some(m => m.overlaps || m.spills.length || !m.supportInside)) throw Error(`Hero stress layout overflow: ${JSON.stringify(metrics)}`);
  console.log(JSON.stringify(metrics));
} finally { await browser.close(); }
