import { assertTarget } from './qa_target.mjs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { mkdir, writeFile } from 'node:fs/promises';
import { isDeepStrictEqual } from 'node:util';

// Real WebView2 acceptance for the battle log: starts a game through the UI,
// passes turns until the hero power is affordable, hits the enemy hero, and
// asserts the log line carries the source, the damage and the life change.
const root = resolve(import.meta.dirname, '..');
const require = createRequire(resolve(root, 'apps/desktop/package.json'));
const { chromium } = require('@playwright/test');
const port = process.env.DSH_WEBVIEW_PORT ?? '9223';

let browser;
for (let i = 0; i < 40; i++) {
  try { browser = await chromium.connectOverCDP('http://127.0.0.1:' + port); break; }
  catch (error) { if (i === 39) throw error; await new Promise((r) => setTimeout(r, 250)); }
}

try {
  const page = browser.contexts().flatMap((c) => c.pages()).find((p) => p.url().includes('tauri.localhost'));
  if (!page) throw Error('Desktop WebView not found');
  const back = page.getByRole('button', { name: '返回牌桌' });
  if (await back.count()) { await back.first().click(); await page.waitForTimeout(600); }
  const boot = await assertTarget(page);
  if (boot.releases.length !== 183) throw Error('Expected 183 catalogs, got ' + boot.releases.length);
  const errors = [];
  page.on('pageerror', (error) => errors.push(error.message));
  const invoke = (name, args) => page.evaluate(({ name, args }) => window.__TAURI_INTERNALS__.invoke(name, args), { name, args });
  const snapshot = () => invoke('get_snapshot');
  const submit = async (action) => {
    const state = await snapshot();
    const ack = await invoke('submit_action', {
      command: {
        protocol_version: 1,
        game_id: state.game_id,
        request_id: crypto.randomUUID(),
        expected_revision: state.observation.revision,
        action,
      },
    });
    return ack.snapshot;
  };
  const waitMine = async (timeout = 200) => {
    for (let i = 0; i < timeout; i++) {
      const state = await snapshot();
      if (!state.computer_pending && state.observation.phase === 'Playing' && state.observation.active_player === 'One') return state;
      await page.waitForTimeout(150);
    }
    throw Error('timed out waiting for the player turn');
  };

  await page.getByRole('button', { name: '⚙ 开局设置' }).click();
  // The hero power must deal damage, so pin the class instead of trusting whatever
  // the previous QA run left selected; the QA profile is reused between scripts.
  const classSelect = page.locator('#hero-class');
  if (await classSelect.count()) await classSelect.selectOption('Mage');
  await page.getByRole('button', { name: /开始对局|重新开始/, exact: true }).click();
  await page.locator('.table').waitFor();
  const confirmMulligan = page.getByRole('button', { name: /确认换牌/ });
  for (let attempt = 0; attempt < 12 && (await confirmMulligan.isVisible()); attempt++) {
    try { await confirmMulligan.click({ timeout: 3000 }); }
    catch (error) { if (!(await confirmMulligan.isVisible())) break; throw error; }
    await page.waitForTimeout(500);
  }
  let state = await waitMine();
  if (state.observation.players[0].class !== 'Mage') throw Error('Expected the Mage hero power, got ' + state.observation.players[0].class);

  // Pass turns until the hero power can target the enemy hero (turn 3+).
  let legal = null;
  let before = 0;
  for (let turn = 0; turn < 8 && !legal; turn++) {
    const obs = state.observation;
    const power = obs.legal_actions.find((entry) => entry.action.type === 'UseHeroPower' && entry.action.target && entry.action.target.Hero === 'Two');
    if (power) { legal = power.action; before = obs.players[1].health; break; }
    const end = obs.legal_actions.find((entry) => entry.action.type === 'EndTurn');
    if (!end) throw Error('No EndTurn action while the player is active');
    await submit(end.action);
    state = await waitMine();
  }
  if (!legal) throw Error('Hero power never became usable');
  if (before !== 30) throw Error('Unexpected enemy health before the hero power: ' + before);

  const after = await submit(legal);
  const damage = after.observation.players[1].health;
  if (damage !== before - 1) throw Error('Hero power did not deal one damage');

  await page.locator('.table[data-revision="' + after.observation.revision + '"]').waitFor();
  const log = page.locator('.event-log');
  const text = await log.innerText();
  const expected = ['造成 1 点伤害', '（' + before + ' → ' + damage + '）'];
  for (const needle of expected) if (!text.includes(needle)) throw Error('Log line is missing ' + JSON.stringify(needle) + ' :: ' + text);
  if (await log.locator('.tone-damage').count() === 0) throw Error('Damage is not toned');
  const tally = await page.locator('[data-testid="turn-tally"]').innerText();
  if (!tally.includes('造成') || !tally.includes('1')) throw Error('Turn tally is wrong: ' + tally);
  if ((await page.locator('body').innerText()).includes('undefined')) throw Error('UI shows undefined');
  await page.locator('.sidebar.open .event-log').screenshot({ path: resolve(root, 'artifacts/desktop-056-battle-log.png') });

  // The replay panel renders the same events through the same renderer.
  await invoke('export_replay');
  await page.locator('details.battle-menu > summary').click();
  await page.getByRole('button', { name: '观看回放' }).click();
  await page.locator('.replay-log').waitFor({ timeout: 20000 });
  await page.getByRole('button', { name: '跳到结尾' }).click();
  await page.waitForTimeout(600);
  const replayText = await page.locator('.replay-log').innerText();
  if (!replayText.includes('造成 1 点伤害')) throw Error('Replay log is missing the damage line: ' + replayText);
  await page.locator('.replay-log').screenshot({ path: resolve(root, 'artifacts/desktop-056-replay-log.png') });

  const report = {
    app_version: boot.app_version,
    catalogs: boot.releases.length,
    release_id: boot.releases.find((r) => r.id === state.observation.release.release_id)?.id ?? state.observation.release.release_id,
    checks: ['183 catalogs', 'hero power damage line', 'life change', 'damage tone', 'turn tally', 'replay log line', 'no undefined', 'renderer errors'],
    turn: after.observation.turn,
    revision: after.observation.revision,
    enemy_health: [before, damage],
    tally,
    log_tail: text.split('\n').slice(-6),
    replay_tail: replayText.split('\n').slice(-6),
    errors,
  };
  await mkdir(resolve(root, 'artifacts'), { recursive: true });
  await writeFile(resolve(root, 'artifacts/desktop-056-battle-log-qa.json'), JSON.stringify(report, null, 2));
  if (errors.length) throw Error('Renderer error: ' + errors.join('; '));
  console.log('battle log QA passed', JSON.stringify({ version: boot.app_version, enemy_health: [before, damage], tally }));
} finally {
  await browser.close();
}
