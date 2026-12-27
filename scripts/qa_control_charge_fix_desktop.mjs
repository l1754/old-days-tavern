import {assertTarget} from './qa_target.mjs';
import {createRequire} from 'node:module';
import {resolve,dirname} from 'node:path';
import {readFile,writeFile,copyFile} from 'node:fs/promises';
import {isDeepStrictEqual} from 'node:util';
const require=createRequire(resolve('apps/desktop/package.json'));
const {chromium,expect}=require('@playwright/test');
const fixtureData=resolve('.tools/qa-dev-control-charge-fix-data');
const installed=process.argv.includes('--installed');
const data=installed?JSON.parse(await readFile(resolve('.tools/qa-054-user-data-before.json'),'utf8')).data:fixtureData;
let browser;
for(let i=0;i<30;i++){try{browser=await chromium.connectOverCDP('http://127.0.0.1:9223');break;}catch(e){if(i===29)throw e;await new Promise(r=>setTimeout(r,250));}}
try {
 const page=browser.contexts().flatMap(c=>c.pages()).find(p=>p.url().includes('tauri.localhost'))??browser.contexts()[0].pages()[0]??await browser.contexts()[0].waitForEvent('page');
 await page.waitForURL(/tauri\.localhost/);const boot=await assertTarget(page);
 if(!boot.releases.some(r=>r.id==='tgt-9786-self-damage-decks-v2'))throw Error('Missing new profile');
 const errors=[];page.on('pageerror',e=>errors.push(e.message));
 const invoke=(name,args)=>page.evaluate(({name,args})=>window.__TAURI_INTERNALS__.invoke(name,args),{name,args});
 const click=async name=>{if(['保存对局','读取存档','恢复上一份','导出回放','观看回放'].includes(name)){const s=page.locator('details.battle-menu:not([open])>summary');if(await s.count())await s.click();}await page.getByRole('button',{name,exact:true}).click();};
 async function stable(predicate){for(let i=0;i<100;i++){const s=await invoke('get_snapshot');if(s&&!s.computer_pending&&predicate(s)){await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor();return s;}await page.waitForTimeout(100);}throw Error('State timeout');}
 await copyFile(resolve(fixtureData,'control-charge-fix.tavern.json'),resolve(data,'quicksave.tavern.json'));
 const beforeLoad=await invoke('get_snapshot');await click('读取存档');let state=await stable(s=>s.game_id!==beforeLoad?.game_id&&s.observation.players[0].board.some(m=>m.card_id==='EX1_414'&&m.control_changed_this_turn));
 const before=state.observation;const grom=before.players[0].board.find(m=>m.card_id==='EX1_414');if(!grom.can_attack||grom.attacks_used!==0||grom.silenced||grom.frozen)throw Error('Transferred Charge minion is not ready');
 await page.screenshot({path:resolve(installed?'artifacts/desktop-054-control-charge-fix-ready.png':'artifacts/dev-control-charge-fix-ready.png'),fullPage:true});
 const moves=before.legal_actions.filter(a=>a.action.type==='Attack'&&a.action.attacker.Minion===grom.handle);const move=moves.find(a=>a.action.defender.Hero==='Two')??moves[0];if(!move)throw Error('No actual Charge attack action');
 await page.locator(`.minion[data-handle="${grom.handle}"]`).click();const target=move.action.defender;await(target.Hero?page.locator(`.hero[data-player="${target.Hero}"]`):page.locator(`.minion[data-handle="${target.Minion}"]`)).click();state=await stable(s=>BigInt(s.observation.revision)>BigInt(before.revision));const now=state.observation.players[0].board.find(m=>m.card_id==='EX1_414');if(now&&(now.attacks_used!==1||now.can_attack))throw Error('Attack spent counter did not remain consumed');
 const after=state.observation;
 await page.screenshot({path:resolve(installed?'artifacts/desktop-054-control-charge-fix.png':'artifacts/dev-control-charge-fix.png'),fullPage:true});
 await click('保存对局');await page.locator('.file-toolbar').getByText('已保存：',{exact:false}).waitFor();await click('读取存档');state=await stable(s=>s.game_id!==state.game_id);
 if(!isDeepStrictEqual(state.observation,after))throw Error('Save/load mismatch');
 const receipt=await invoke('export_replay');if(dirname(resolve(receipt.path))!==data)throw Error('Storage isolation');
 const bytes=await readFile(receipt.path);await writeFile(resolve(installed?'artifacts/desktop-054-control-charge-fix-replay.json':'artifacts/dev-control-charge-fix-replay.json'),bytes);
 await click('观看回放');await click('跳到结尾');const frame=await invoke('seek_replay',{position:Number(after.revision),viewer:'One'});
 if(!isDeepStrictEqual(frame.observation,{...after,legal_actions:[]}))throw Error('Replay drift');
 if(errors.length||(await page.locator('body').textContent()).includes('undefined'))throw Error('UI errors');
 await writeFile(resolve(installed?'artifacts/desktop-054-control-charge-fix-qa.json':'artifacts/dev-control-charge-fix-qa.json'),JSON.stringify({build_kind:installed?'installed-release-candidate':'debug-test-executable',release_status:installed?'candidate':'unreleased',catalogs:boot.releases.length,steps:after.revision,checksum:JSON.parse(bytes).checksum,checks:['derived unchanged user opening through step46 under corrected profile','transferred Grommash is ready with zero current-turn attacks','actual UI attack succeeds and is consumed once','save load and replay equality',(installed?'backed-up installed storage; runner verifies four-slot restoration':'isolated project storage; original user files untouched')],errors},null,2));
}finally{await browser.close();}
