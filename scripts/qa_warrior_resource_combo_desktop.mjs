// Run only against the debug test executable with project-local QA storage.
import { assertTarget } from './qa_target.mjs';
import { createRequire } from 'node:module';
import { resolve, dirname } from 'node:path';
import { readFile, writeFile } from 'node:fs/promises';
import { isDeepStrictEqual } from 'node:util';
const require = createRequire(resolve('apps/desktop/package.json'));
const { chromium, expect } = require('@playwright/test');
const installed=process.argv.includes('--installed');
const releaseId=installed?'tgt-9786-ice-lance-v1':'tgt-9786-rage-buff-v1';
const expectedData=installed?JSON.parse(await readFile(resolve('.tools/qa-050-user-data-before.json'),'utf8')).data:resolve('.tools/qa-dev-warrior-data');
const prefix=installed?'desktop-050-warrior-resource-combo':'dev-warrior-resource-combo';
let browser;
for (let attempt = 0; attempt < 20; attempt++) {
  try { browser = await chromium.connectOverCDP('http://127.0.0.1:9223'); break; }
  catch (error) { if (attempt === 19) throw error; await new Promise(resolve => setTimeout(resolve, 250)); }
}
try {
  const pages = browser.contexts().flatMap(c => c.pages());
  const page = pages.find(p => p.url().includes('tauri.localhost')) ?? pages[0] ?? await browser.contexts()[0].waitForEvent('page');
  await page.waitForURL(/tauri\.localhost/);
  const boot = await assertTarget(page), errors = [];
  if (boot.releases.length < 71 || !boot.releases.some(r => r.id === 'tgt-9786-rage-buff-v1')) throw Error('Expected unreleased rage-buff test build');
  page.on('pageerror', e => errors.push(e.message));
  const invoke = (name, args) => page.evaluate(({ name, args }) => window.__TAURI_INTERNALS__.invoke(name, args), { name, args });
  const click=async name=>{if(['保存对局','读取存档','恢复上一份','导出回放','观看回放'].includes(name)){const s=page.locator('details.battle-menu:not([open])>summary');if(await s.count())await s.click();}await page.getByRole('button',{name,exact:true}).click();};
  async function stable(predicate) {
    for (let i = 0; i < 150; i++) {
      const s = await invoke('get_snapshot');
      if (s && !s.computer_pending && predicate(s)) {
        await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor();
        return s;
      }
      await page.waitForTimeout(100);
    }
    throw Error('Combined warrior checkpoint did not stabilize');
  }
  await click('读取存档');
  let state = await stable(s => s.observation.release.release_id === releaseId);
  const before = state.observation;
  if (before.players[0].health > 12 || before.players[0].armor !== 0 || before.players[0].mana < 9) throw Error('Invalid resource checkpoint');
  await page.locator('#release-id').selectOption(releaseId);
  await page.locator('#hero-class').selectOption('Warrior');
  await page.getByRole('button', { name: /^(编辑开局牌组|自定义牌组)$/ }).click();
  const modal = page.getByRole('dialog', { name: '编辑开局牌组' });
  for (const [id, name, text] of [
    ['EX1_607', '怒火中烧', '获得 +2 攻击力'], ['EX1_603', '严酷的监工', '战吼：'],
    ['EX1_410', '盾牌猛击', '等同于你的护甲值'], ['EX1_391', '猛击', '依然存活'], ['EX1_408', '致死打击', '不高于 12 点'],
  ]) {
    await modal.getByRole('textbox', { name: '搜索卡牌' }).fill(name);
    await expect(modal.locator(`[data-card-id="${id}"] p`)).toContainText(text);
  }
  await page.keyboard.press('Escape');
  await modal.waitFor({ state: 'hidden' });
  const berserker = before.players[0].board.find(m => m.card_id === 'EX1_604');
  const smith = before.players[0].board.find(m => m.card_id === 'EX1_402');
  if (!berserker?.silenced || berserker.attack !== 2 || berserker.health !== 4 || smith?.health !== 4) throw Error('Invalid silenced source checkpoint');
  const checks = [];
  for (const id of ['EX1_607', 'EX1_603', 'EX1_410', 'EX1_391', 'EX1_408']) {
    const old = state.observation, own = old.players[0];
    const card = old.hand.find(c => c.card_id === id);
    if (!card) throw Error(`Missing card ${id}`);
    let target;
    if (id === 'EX1_607' || id === 'EX1_603') target = { Minion: berserker.handle };
    else if (id === 'EX1_410') target = { Minion: old.players[1].board.find(m => !m.elusive && !m.stealth).handle };
    else if (id === 'EX1_391') target = { Minion: smith.handle };
    else target = { Hero: 'Two' };
    const legal = old.legal_actions.find(a => a.action.type === 'PlayCard' && a.action.card === card.handle && isDeepStrictEqual(a.action.target, target));
    if (!legal) throw Error(`No expected legal action ${id}`);
    await page.locator(`.hand-card[data-handle="${card.handle}"]`).click();
    await ('Hero' in target ? page.locator('.hero[data-player="Two"]') : page.locator(`.minion[data-handle="${target.Minion}"]`)).click();
    if (legal.action.position !== null && (await invoke('get_snapshot')).observation.revision === old.revision) {
      await page.locator(`.insert[data-position="${legal.action.position}"]`).click();
    }
    state = await stable(s => BigInt(s.observation.revision) > BigInt(old.revision));
    const events = state.log.at(-1).events;
    if (state.observation.players[0].mana !== own.mana - card.cost) throw Error(`Payment changed for ${id}`);
    if (id === 'EX1_410' && !events.some(e => e.Damaged?.amount === own.armor)) throw Error('Shield Slam did not snapshot armor');
    if (id === 'EX1_391' && (state.observation.players[0].deck_count !== own.deck_count - 1 || state.observation.hand.length !== old.hand.length)) throw Error('Slam failed survival draw');
    if (id === 'EX1_408' && !events.some(e => e.Damaged?.target?.Hero === 'Two' && e.Damaged.amount === 6)) throw Error('Mortal Strike failed low-health branch');
    checks.push(`${id} actual click, target, payment, resolution`);
  }
  const after = state.observation;
  const source = after.players[0].board.find(m => m.handle === berserker.handle);
  if (!source?.silenced || source.attack !== 6 || source.health !== 2 || after.players[0].armor !== 3) throw Error('Post-silence enchantment/armor state differs');
  if ((await page.locator('body').textContent()).includes('undefined')) throw Error('Undefined card text');
  await page.screenshot({ path: resolve(`artifacts/${prefix}.png`), fullPage: true });
  await click('保存对局');
  await page.locator('.file-toolbar').getByText('已保存：', { exact: false }).waitFor();
  await click('读取存档');
  const restored = await stable(s => s.game_id !== state.game_id);
  if (!isDeepStrictEqual(restored.observation, after)) throw Error('Combined save/load drift');
  const receipt = await invoke('export_replay');
  if (dirname(resolve(receipt.path)) !== resolve(expectedData)) throw Error('Debug QA did not use isolated project storage');
  const bytes = await readFile(receipt.path);
  await writeFile(resolve(`artifacts/${prefix}-replay.json`), bytes);
  await click('观看回放');
  await click('跳到结尾');
  const frame = await invoke('seek_replay', { position: Number(after.revision), viewer: 'One' });
  if (!isDeepStrictEqual(frame.observation, { ...after, legal_actions: [] })) throw Error('Combined replay drift');
  await click('返回牌桌');
  if (!isDeepStrictEqual((await invoke('get_snapshot')).observation, after)) throw Error('Replay mutated live state');
  if (errors.length) throw Error(errors.join('\n'));
  const envelope = JSON.parse(bytes);
  const report = { app_version: boot.app_version, build_kind: installed?'installed-release-candidate':'debug-test-executable', release_status: installed?'milestone-validation':'unreleased', catalogs: boot.releases.length, before: before.revision, after: after.revision, checksum: envelope.checksum, project_storage: receipt.path, checks: [...checks, 'five card texts', 'post-silence attack six', 'armor three', 'save/load', 'replay', 'live state isolation'], errors };
  await writeFile(resolve(`artifacts/${prefix}-qa.json`), JSON.stringify(report, null, 2));
  console.log(JSON.stringify(report));
} finally { await browser.close(); }

