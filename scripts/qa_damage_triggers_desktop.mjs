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
  const boot = await assertTarget(page), errors = [];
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
    throw Error('Damage trigger checkpoint did not stabilize');
  }
  if (boot.releases.length !== 65) throw Error('Expected 65 immutable catalogs');
  await page.keyboard.press('Escape');
  await click('读取存档');
  const before = await stable(s => s.observation.release.release_id === 'tgt-9786-damage-triggers-v1');
  const view = before.observation;
  await page.locator('#release-id').selectOption('tgt-9786-damage-triggers-v1');
  await page.locator('#hero-class').selectOption('Warrior');
  await page.getByRole('button', { name: /^(编辑开局牌组|自定义牌组)$/ }).click();
  const modal = page.getByRole('dialog', { name: '编辑开局牌组' });
  for (const [id, name, text] of [['EX1_402', '铸甲师', '友方随从受到伤害'], ['EX1_604', '暴乱狂战士', '随从受到伤害']]) {
    await modal.getByRole('textbox', { name: '搜索卡牌' }).fill(name);
    await expect(modal.locator(`[data-card-id="${id}"] p`)).toContainText(text);
  }
  await page.keyboard.press('Escape');
  await modal.waitFor({ state: 'hidden' });
  let state = before;
  for (const id of ['EX1_402', 'EX1_604', 'EX1_400']) {
    const old = state.observation, card = old.hand.find(c => c.card_id === id);
    if (!card) throw Error(`Missing card ${id}`);
    const legal = old.legal_actions.find(a => a.action.type === 'PlayCard' && a.action.card === card.handle);
    if (!legal) throw Error(`No legal action ${id}`);
    await page.locator(`.hand-card[data-handle="${card.handle}"]`).click();
    if ((await invoke('get_snapshot')).observation.revision === old.revision && legal.action.position !== null) {
      await page.locator(`.insert[data-position="${legal.action.position}"]`).click();
    }
    state = await stable(s => BigInt(s.observation.revision) > BigInt(old.revision));
    if (state.observation.players[0].mana !== old.players[0].mana - card.cost) throw Error(`Wrong payment ${id}`);
  }
  const after = state.observation, own = after.players[0];
  if (own.armor !== 2 || own.board.find(m => m.card_id === 'EX1_604')?.attack !== 4 || own.board.some(m => m.health !== 3)) throw Error('Damage trigger gains or wounds differ');
  const batch = state.log.at(-1).events;
  if (batch.filter(e => e.ArmorGained).length !== 2 || batch.filter(e => e.AttackGained).length !== 2) throw Error('Expected two armor and two attack events');
  await page.screenshot({ path: resolve('artifacts/desktop-damage-triggers.png'), fullPage: true });
  await click('保存对局');
  await page.locator('.file-toolbar').getByText('已保存：', { exact: false }).waitFor();
  await click('读取存档');
  const restored = await stable(s => s.game_id !== state.game_id);
  if (!isDeepStrictEqual(restored.observation, after)) throw Error('Save/load changed trigger state');
  await invoke('export_replay');
  await click('观看回放');
  await click('跳到结尾');
  const frame = await invoke('seek_replay', { position: Number(after.revision), viewer: 'One' });
  if (!isDeepStrictEqual(frame.observation, { ...after, legal_actions: [] })) throw Error('Replay changed trigger state');
  await click('返回牌桌');
  if (!isDeepStrictEqual((await invoke('get_snapshot')).observation, after)) throw Error('Replay mutated live game');
  if (errors.length) throw Error(errors.join('\n'));
  const report = { version: boot.app_version, before: view.revision, after: after.revision, checks: ['65 catalogs', 'two card texts', 'smith play and payment', 'berserker play and payment', 'whirlwind shared positive hits', 'two armor', 'two attack gains', 'save/load', 'replay', 'live state isolation'], errors };
  await writeFile(resolve('artifacts/desktop-damage-triggers-qa.json'), JSON.stringify(report, null, 2));
  console.log(JSON.stringify(report));
} finally { await browser.close(); }
