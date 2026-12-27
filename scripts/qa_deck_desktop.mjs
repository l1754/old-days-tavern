import { assertTarget } from './qa_target.mjs';
// Real WebView2 + Rust IPC. Run before qa_desktop.mjs full to play this custom deck.
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { isDeepStrictEqual } from 'node:util';
const root = process.cwd(), require = createRequire(resolve(root, 'apps/desktop/package.json'));
const { chromium, expect } = require('@playwright/test');
const browser = await chromium.connectOverCDP('http://127.0.0.1:9223');
const page = browser.contexts().flatMap(c => c.pages()).find(p => p.url().includes('tauri.localhost')) ?? browser.contexts()[0].pages()[0] ?? await browser.contexts()[0].waitForEvent('page');
await page.waitForURL(/tauri\.localhost/);
await assertTarget(page);
const errors = []; page.on('pageerror', e => errors.push(e.message));
const invoke = (name, args) => page.evaluate(({ name, args }) => window.__TAURI_INTERNALS__.invoke(name, args), { name, args });
const snap = () => invoke('get_snapshot');
const click=async name=>{if(['保存对局','读取存档','恢复上一份','导出回放','观看回放'].includes(name)){const s=page.locator('details.battle-menu:not([open])>summary');if(await s.count())await s.click();}await page.getByRole('button',{name,exact:true}).click();};
async function stable() {
  for (let i = 0; i < 100; i++) {
    const s = await snap();
    if (s && !s.computer_pending) { await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor(); return s; }
    await page.waitForTimeout(100);
  }
  throw Error('Snapshot did not stabilize');
}
await page.getByRole('heading', { name: '旧日酒馆', exact: true }).waitFor();
await page.keyboard.press('Escape');
const releaseId = process.argv[2] ?? 'tgt-9786-battle-rage-v1';
const boot = await invoke('bootstrap');
const release = boot.releases.find(r => r.id === releaseId);
if (!release) throw Error('Missing QA catalog');
const modern = releaseId !== 'classic-4944-expanded-v1';
const magePreset = release.presets.find(p => p.rules.class === 'Mage');
const copies = new Map();
for (const id of magePreset.cards) copies.set(id, (copies.get(id) ?? 0) + 1);
const removedId = magePreset.cards.find(id => copies.get(id) === 2);
if (!removedId) throw Error('QA requires a two-copy card in the actual Mage preset');
const addedId = modern ? 'CS2_141' : 'EX1_405';
const removedName = release.cards.find(c => c.id === removedId).name;
const addedName = release.cards.find(c => c.id === addedId).name;
await page.locator('#release-id').selectOption(releaseId);
await page.locator('#hero-class').selectOption('Mage');
await page.getByRole('button', { name: /^(编辑开局牌组|自定义牌组)$/ }).click();
let modal = page.getByRole('dialog', { name: '编辑开局牌组' });
await modal.waitFor();
if (await modal.locator('.deck-card').count() !== release.presets.find(p => p.rules.class === 'Mage').rules.choices.length) throw Error('Wrong class-filtered catalog');
await click('恢复推荐牌组');
await click(`移除${removedName}`);
await click('使用这副牌组');
await modal.getByRole('alert').getByText('牌组需要 30 张，当前 29 张。', { exact: true }).waitFor();
await click(`移除${removedName}`);
await modal.getByRole('textbox', { name: '搜索卡牌' }).fill(addedName);
await expect(modal.locator('.deck-card')).toHaveCount(modern ? 1 : 2);
await click(`加入${addedName}`); await click(`加入${addedName}`);
if (!await page.getByRole('button', { name: `加入${addedName}`, exact: true }).isDisabled()) throw Error('Copy limit not shown');
await modal.getByRole('textbox', { name: '搜索卡牌' }).fill('');
for (let i = 0; i < 35; i++) {
  await page.keyboard.press('Tab');
  if (!await page.evaluate(() => !!document.activeElement?.closest('dialog[open]'))) throw Error('Modal focus escaped');
}
await page.setViewportSize({ width: 1000, height: 800 });
await mkdir(resolve(root, 'artifacts'), { recursive: true });
await page.screenshot({ path: resolve(root, 'artifacts/desktop-deck-builder-1000px.png') });
await page.setViewportSize({ width: 1440, height: 1000 });
await click('使用这副牌组'); await modal.waitFor({ state: 'hidden' });
await page.locator('#hero-class').selectOption('Warrior'); await click('编辑开局牌组');
modal = page.getByRole('dialog', { name: '编辑开局牌组' }); await modal.waitFor();
if (await modal.locator('[data-card-id="CS2_029"]').count()) throw Error('Foreign Mage card exposed as choice');
await page.keyboard.press('Escape'); await modal.waitFor({ state: 'hidden' });
await page.locator('#hero-class').selectOption('Mage');
await click('自定义牌组'); await modal.waitFor();
if (await modal.getByLabel(`${addedName}数量`, { exact: true }).textContent() !== '2') throw Error('Draft lost after class switch');
await click('返回牌桌');
await click(await snap() ? '重新开始' : '开始对局');
const before = await stable();
let rejected = false;
try { await invoke('new_game', { heroClass: 'Mage', releaseId, deck: [] }); }
catch { rejected = true; }
if (!rejected || !isDeepStrictEqual(await snap(), before)) throw Error('Invalid deck replaced live match');
await click('保存对局'); await page.locator('.file-toolbar').getByText('已保存：', { exact: false }).waitFor();
// Explicit offline export is allowed to contain full information; normal snapshots never do.
const receipt = await invoke('export_replay');
const envelope = JSON.parse(await readFile(receipt.path, 'utf8'));
const savedDeck = envelope.payload.replay.config.decks[0];
if (savedDeck.length !== 30 || savedDeck.filter(c => c === addedId).length !== 2 || savedDeck.includes(removedId)) throw Error('Custom deck not persisted');
await click('读取存档'); await page.locator('.file-toolbar').getByText('存档已恢复', { exact: false }).waitFor();
const restored = await stable();
if (before.game_id === restored.game_id || !isDeepStrictEqual(before.observation, restored.observation)) throw Error('Custom deck restore drift');
if (errors.length) throw Error(errors.join('\n'));
await writeFile(resolve(root, 'artifacts/desktop-deck-qa.json'), JSON.stringify({ releaseId, checks: ['class-filtered choices', '29-card engine rejection', 'search and copy limit', '35 Tab focus containment', '1000px layout', 'class-filtered drafts', 'invalid start preserves match', 'custom deck export and restore'], errors }, null, 2));
console.log('Native custom deck validation, modal interaction, start and restore QA passed');
await browser.close();

