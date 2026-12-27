import { createRequire } from 'node:module';
import { mkdir, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { assertTarget } from './qa_target.mjs';
const root = resolve(import.meta.dirname, '..');
const require = createRequire(resolve(root, 'apps/desktop/package.json'));
const { chromium } = require('@playwright/test');
const browser = await chromium.connectOverCDP(`http://127.0.0.1:${process.env.DSH_WEBVIEW_PORT ?? '9223'}`);
const page = browser.contexts().flatMap(c => c.pages()).find(p => p.url().includes('tauri.localhost') || p.url().includes('127.0.0.1:1420'));
if (!page) throw Error('Desktop WebView not found');
await assertTarget(page);
await page.reload();
const out = resolve(root, 'artifacts/ui-refresh');
await mkdir(out, { recursive: true });
await page.getByRole('heading', { name: '旧日炉石', exact: true }).waitFor();
await page.setViewportSize({ width: 1440, height: 900 });
page.on('close', () => console.error('Desktop target closed during QA'));
page.on('pageerror', error => console.error('Desktop JS error:', error.message));
await page.screenshot({ path: resolve(out, 'welcome.png') });
await page.getByRole('button', { name: '⚙ 开局设置' }).click();
if (!await page.locator('#hero-class').isVisible()) throw Error('Setup failed to open');
await page.screenshot({ path: resolve(out, 'setup.png') });
await page.getByRole('button', { name: /开始对局|重新开始/, exact: true }).click();
await page.locator('.table').waitFor();
const confirmMulligan = page.getByRole('button', { name: /确认换牌/ });
for (let attempt = 0; attempt < 12 && await confirmMulligan.isVisible(); attempt++) {
  try { await confirmMulligan.click({ timeout: 3000 }); }
  catch (error) { if (!await confirmMulligan.isVisible()) break; throw error; }
  await page.waitForTimeout(500);
}
await page.waitForFunction(() => !document.querySelector('.turn-bar button.primary'));
await page.waitForFunction(async () => {
  const snapshot = await window.__TAURI_INTERNALS__.invoke('get_snapshot');
  return snapshot && !snapshot.computer_pending && snapshot.observation.phase === 'Playing' && snapshot.observation.active_player === 'One';
}, null, { timeout: 60000 });
await page.screenshot({ path: resolve(out, 'board-1440.png') });
const card = page.locator('.hand-slot').first();
await card.hover();
await page.locator('.card-preview').waitFor();
const preview = await page.locator('.card-preview').innerText();
if (!preview.trim()) throw Error('Card detail is blank');
await page.screenshot({ path: resolve(out, 'card-detail.png') });
// Hover-only preview: leaving the card must dismiss the detail.
await page.mouse.move(90, 110);
await page.waitForTimeout(400);
if (await page.locator('.card-preview').count()) throw Error('Detail stayed after leaving card');
if (await page.getByRole('button', { name: /固定详情|关闭详情/ }).count()) throw Error('Pin controls should be gone');
const unavailableCard = page.locator('.hand-card:disabled').first();
if (await unavailableCard.count()) {
  await unavailableCard.locator('..').focus();
  await page.locator('.card-preview').waitFor({ state: 'visible' });
  if (!await page.locator('.card-preview').isVisible()) throw Error('Unavailable hand card cannot show keyboard detail');
  await page.keyboard.press('Escape');
  if (await page.locator('.card-preview').count()) throw Error('Esc failed to dismiss keyboard detail');
}
await page.locator('.hand-slot').first().click({ button: 'right' });
await page.mouse.move(90, 110);
await page.waitForTimeout(400);
if (await page.locator('.card-preview').count()) throw Error('Right click should not pin detail');
// Archive actions live in one collapsed menu.
if (await page.getByRole('button', { name: '保存对局', exact: true }).isVisible()) throw Error('Battle menu should start collapsed');
await page.locator('details.battle-menu > summary').click();
if (!await page.getByRole('button', { name: '保存对局', exact: true }).isVisible()) throw Error('Battle menu did not open');
await page.locator('details.battle-menu > summary').click();
await page.screenshot({ path: resolve(out, 'log.png') });
await page.locator('.log-toggle').click();
await page.locator('.sidebar:not(.open)').waitFor({ state: 'hidden' });
const closedCenters = await page.evaluate(() => {
  const table = document.querySelector('.table').getBoundingClientRect();
  const cluster = document.querySelector('.hero-cluster').getBoundingClientRect();
  return { tableWidth: table.width, difference: Math.abs(cluster.left + cluster.width / 2 - table.left - table.width / 2) };
});
if (closedCenters.difference > 2 || closedCenters.tableWidth < 1000) throw Error('Closing log did not expand and recenter table');
await page.locator('.log-toggle').click();
await page.locator('.sidebar.open').waitFor({ state: 'visible' });
const metrics = [];
for (const [width, height] of [[1440, 900], [1180, 740], [1700, 900], [2125, 1326]]) {
  await page.setViewportSize({ width, height });
  await page.screenshot({ path: resolve(out, `board-${width}x${height}.png`) });
  const m = await page.evaluate(() => ({
    width: innerWidth, height: innerHeight,
    scrollWidth: document.documentElement.scrollWidth,
    scrollHeight: document.documentElement.scrollHeight,
    table: document.querySelector('.table')?.getBoundingClientRect().toJSON(),
    hand: document.querySelector('.hand')?.getBoundingClientRect().toJSON(),
    board: [...document.querySelectorAll('.board-row')].map(e => e.getBoundingClientRect().toJSON()),
    hero: [...document.querySelectorAll('.hero-row')].map(e => e.getBoundingClientRect().toJSON()),
    clusters: [...document.querySelectorAll('.hero-cluster')].map(e => e.getBoundingClientRect().toJSON()),
    parts: [...document.querySelectorAll('.hero-row')].map(row => {
      const rect = selector => row.querySelector(selector)?.getBoundingClientRect().toJSON();
      return { face: rect('.hero-plate .hero'), portrait: rect('.hero-portrait'), identity: rect('.hero-identity'), health: rect('.vital.health'), armor: rect('.vital.armor'), attack: rect('.vital.attack'), mana: rect('.hero-mana'), stock: rect('.hero-stock'), weapon: rect('.weapon-readout'), power: rect('.power'), cost: rect('.power-cost'), status: rect('.status-row') };
    }),
    opponentHand: document.querySelector('.opponent-hand')?.getBoundingClientRect().toJSON(),
    sidebar: document.querySelector('.sidebar.open')?.getBoundingClientRect().toJSON(),
    stocks: [...document.querySelectorAll('button.hero')].map(e => e.getAttribute('aria-label')),
    handCards: [...document.querySelectorAll('.hand-card')].map(e => e.getBoundingClientRect().toJSON()),
    cardSize: { width: Number.parseFloat(getComputedStyle(document.querySelector('.table')).getPropertyValue('--battle-card-width')), height: Number.parseFloat(getComputedStyle(document.querySelector('.table')).getPropertyValue('--battle-card-height')) },
    visibleMinions: [...document.querySelectorAll('.minion')].map(e => e.getBoundingClientRect().toJSON()),
    readyTags: document.querySelectorAll('.minion-ready-tag, .hero-ready-tag').length,
    handTextCount: document.querySelectorAll('.hand-card .card-description').length,
    manaPips: [...document.querySelectorAll('.hero-row')].map(row => row.querySelectorAll('.mana-gem').length),
    manaCapacity: [...document.querySelectorAll('.hero-row')].map(row => Number(row.querySelector('.mana-count i')?.textContent?.slice(1))),
  }));
  metrics.push(m);
  if (m.scrollHeight > height + 1 || m.scrollWidth > width + 1) throw Error(`Page overflow ${width}x${height}: ${m.scrollWidth}x${m.scrollHeight}`);
  if (m.hand.bottom > m.table.bottom - 4 || m.hero.some(e => e.top < m.table.top - 4) || m.board.some(e => e.bottom > m.table.bottom - 4)) throw Error(`Battle elements clipped at ${width}x${height}: hand ${m.hand.bottom}, table ${m.table.bottom}`);
  if (!m.sidebar || Math.abs(m.sidebar.left - m.table.right) > 18) throw Error(`Log must occupy a column beside table at ${width}x${height}`);
  const center = m.table.left + m.table.width / 2;
  if (m.clusters.some(e => Math.abs(e.left + e.width / 2 - center) > 2 || e.width > 521 || e.height > 55)) throw Error(`Hero cluster too wide or off-center at ${width}x${height}`);
  if (m.clusters.some(e => e.left < m.table.left + 15 || e.right > m.table.right - 15)) throw Error(`Hero island leaves table at ${width}x${height}`);
  m.parts.forEach((part, i) => {
    const cluster = m.clusters[i];
    if (!part.face || !part.portrait || !part.identity || !part.health || !part.mana || !part.stock || !part.power || !part.cost || !part.status) throw Error(`Hero island missing essentials at ${width}x${height}`);
    if (part.stock.right > part.face.left + 1 || part.face.right > part.power.left + 1) throw Error(`Hero controls overlap at ${width}x${height}`);
    if (part.portrait.right > part.identity.left + 1 || part.identity.right > part.health.left + 1 || (part.armor && part.health.right > part.armor.left + 1) || (part.attack && (part.armor ?? part.health).right > part.attack.left + 1)) throw Error(`Hero core numbers overlap at ${width}x${height}`);
    if (part.power.right > cluster.right + 1 || part.cost.right > part.power.right + 1 || part.cost.left < part.power.left || part.mana.top < cluster.bottom - 1 || (part.weapon && part.mana.right > part.weapon.left + 1)) throw Error(`Hero support elements overlap at ${width}x${height}`);
    if (part.status.height && part.status.top < part.mana.bottom - 1) throw Error(`Status row overlaps mana at ${width}x${height}`);
  });
  if (m.opponentHand.bottom > m.hero[0].top - 3) throw Error(`Opponent hand crowded against hero at ${width}x${height}`);
  if (!m.stocks.every(label => label?.includes('牌库') && label?.includes('手牌'))) throw Error('Deck/hand counts missing');
  if (m.manaPips.some((count, i) => count !== m.manaCapacity[i])) throw Error(`Mana gem count mismatches capacity at ${width}x${height}`);
  if (m.handTextCount || m.readyTags) throw Error(`Compact card contains obsolete text badge at ${width}x${height}`);
  if (m.handCards.some(e => Math.abs(e.width - m.cardSize.width) > 1 || Math.abs(e.height - m.cardSize.height) > 1) || m.visibleMinions.some(e => Math.abs(e.width - m.cardSize.width) > 1 || Math.abs(e.height - m.cardSize.height) > 1)) throw Error(`Hand and played card sizes differ at ${width}x${height}`);
}
await page.setViewportSize({ width: 1180, height: 740 });
const shared = await page.evaluate(() => {
  const board = document.querySelector('.board-row.mine');
  const field = document.createElement('button');
  field.className = 'card-face minion';
  field.innerHTML = '<strong>测试随从</strong><span class="minion-badges"><span class="keyword-placeholder">✦</span></span><span class="stats"><b>⚔ 3</b><b>♥ 2</b></span>';
  board.append(field);
  const hand = document.querySelector('.hand-card');
  const props = el => { const cs = getComputedStyle(el); const r = el.getBoundingClientRect(); return { width: r.width, height: r.height, radius: cs.borderRadius, background: cs.backgroundImage, padding: cs.padding }; };
  const result = { field: props(field), hand: props(hand) };
  field.remove();
  return result;
});
if (JSON.stringify(shared.field) !== JSON.stringify(shared.hand)) throw Error(`Hand and field frames differ: ${JSON.stringify(shared)}`);
const ten = await page.evaluate(() => {
  const hand = document.querySelector('.hand');
  const original = hand.querySelector('.hand-slot');
  while (hand.querySelectorAll('.hand-slot').length < 10) hand.append(original.cloneNode(true));
  hand.style.setProperty('--cards', 10);
  const frame = hand.getBoundingClientRect();
  const faces = [...hand.querySelectorAll('.hand-card')].map(e => e.getBoundingClientRect());
  const slots = [...hand.querySelectorAll('.hand-slot')];
  return { frame: frame.toJSON(), faceWidths: faces.map(e => e.width), right: faces.at(-1).right, slotWidths: slots.map(e => e.getBoundingClientRect().width), hits: faces.map((e, i) => document.elementFromPoint(e.left + 7, e.top + 36)?.closest('.hand-slot') === slots[i]) };
});
await page.screenshot({ path: resolve(out, 'hand-ten-1180.png') });
if (ten.faceWidths.some(w => Math.abs(w - 88) > 1) || ten.right > ten.frame.right + 1 || ten.slotWidths.every(w => w >= 87) || ten.hits.some(hit => !hit)) throw Error(`Ten hand cards shrink, overflow, or lose pointer access: ${JSON.stringify(ten)}`);
await page.reload();
await writeFile(resolve(out, 'metrics.json'), JSON.stringify(metrics, null, 2));
await browser.close();
console.log(JSON.stringify({ preview: preview.slice(0, 120), sizes: metrics.map(({ width, height, scrollHeight }) => ({ width, height, scrollHeight })) }, null, 2));
