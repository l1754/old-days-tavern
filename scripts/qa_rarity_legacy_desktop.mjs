import { assertTarget } from './qa_target.mjs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { writeFile } from 'node:fs/promises';
import { isDeepStrictEqual } from 'node:util';
const require = createRequire(resolve('apps/desktop/package.json'));
const { chromium } = require('@playwright/test');
const browser = await chromium.connectOverCDP('http://127.0.0.1:9223');
try {
 const page = browser.contexts().flatMap(c => c.pages()).find(p => p.url().includes('tauri.localhost'));
 const invoke = (name,args) => page.evaluate(({name,args}) => window.__TAURI_INTERNALS__.invoke(name,args), {name,args});
 const boot = await assertTarget(page);
 for (const [id, rarity] of [['tgt-9786-class-minion-v1','Free'],['tgt-9786-class-minion-v2','Common']]) {
  if (boot.releases.find(r=>r.id===id).cards.find(c=>c.id==='NEW1_011').rarity!==rarity) throw Error('Snapshot rarity changed');
 }
 const before = await invoke('get_snapshot');
 await page.locator('details.battle-menu:not([open])>summary').click().catch(()=>{}).then(()=>page.getByRole('button',{name:'观看回放',exact:true}).click());
 await page.getByRole('dialog',{name:'全信息单机回放'}).waitFor();
 await page.getByRole('button',{name:'跳到结尾',exact:true}).click();
 const frame = await invoke('seek_replay',{position:18,viewer:'One'});
 if (frame.observation.release.release_id!=='tgt-9786-class-minion-v1') throw Error('Old replay silently migrated');
 await page.getByRole('button',{name:'返回牌桌',exact:true}).click();
 if (!isDeepStrictEqual(before,await invoke('get_snapshot'))) throw Error('Replay changed live game');
 const report={version:boot.app_version,legacy_release:frame.observation.release,steps:18,legacy_rarity:'Free',corrected_rarity:'Common',live_unchanged:true};
 await writeFile(resolve('artifacts/desktop-040-legacy-replay-qa.json'),JSON.stringify(report,null,2));
 console.log(JSON.stringify(report));
} finally { await browser.close(); }
