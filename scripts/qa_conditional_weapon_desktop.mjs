import {assertTarget} from './qa_target.mjs';
import {createRequire} from 'node:module';
import {resolve,dirname} from 'node:path';
import {readFile,writeFile,copyFile} from 'node:fs/promises';
import {isDeepStrictEqual} from 'node:util';
const require=createRequire(resolve('apps/desktop/package.json'));
const {chromium,expect}=require('@playwright/test');
const fixtureData=resolve('.tools/qa-dev-conditional-weapon-data');
const installed=process.argv.includes('--installed');
const data=installed?JSON.parse(await readFile(resolve('.tools/qa-054-user-data-before.json'),'utf8')).data:fixtureData;
let browser;
for(let i=0;i<30;i++){try{browser=await chromium.connectOverCDP('http://127.0.0.1:9223');break;}catch(e){if(i===29)throw e;await new Promise(r=>setTimeout(r,250));}}
try {
 const page=browser.contexts().flatMap(c=>c.pages()).find(p=>p.url().includes('tauri.localhost'))??browser.contexts()[0].pages()[0]??await browser.contexts()[0].waitForEvent('page');
 await page.waitForURL(/tauri\.localhost/);const boot=await assertTarget(page);
 if(!boot.releases.some(r=>r.id==='tgt-9786-corsair-v1'))throw Error('Missing new profile');
 const errors=[];page.on('pageerror',e=>errors.push(e.message));
 const invoke=(name,args)=>page.evaluate(({name,args})=>window.__TAURI_INTERNALS__.invoke(name,args),{name,args});
 const click=async name=>{if(['保存对局','读取存档','恢复上一份','导出回放','观看回放'].includes(name)){const s=page.locator('details.battle-menu:not([open])>summary');if(await s.count())await s.click();}await page.getByRole('button',{name,exact:true}).click();};
 async function stable(predicate){for(let i=0;i<100;i++){const s=await invoke('get_snapshot');if(s&&!s.computer_pending&&predicate(s)){await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor();return s;}await page.waitForTimeout(100);}throw Error('State timeout');}
 await copyFile(resolve(fixtureData,'conditional-weapon.tavern.json'),resolve(data,'quicksave.tavern.json'));
 const beforeLoad=await invoke('get_snapshot');await click('读取存档');let state=await stable(s=>s.game_id!==beforeLoad?.game_id&&s.observation.players[0].board.length===1);
 async function play(id,position){const old=state.observation;const card=old.hand.find(c=>c.card_id===id);if(!card)throw Error('Missing '+id);await page.locator(`.hand-card[data-handle="${card.handle}"]`).click();await page.locator(`.insert[data-position="${position}"]`).click();state=await stable(s=>BigInt(s.observation.revision)>BigInt(old.revision));}
 const deckhand=state.observation.hand.find(c=>c.card_id==='CS2_146');await expect(page.locator(`.hand-card[data-handle="${deckhand.handle}"]`)).toContainText('当你装备武器时具有冲锋');
 await play('CS2_146',1);let body=state.observation.players[0].board.find(m=>m.card_id==='CS2_146');
 if(!body.can_attack||body.summoning_sick||body.granted_charge)throw Error('Conditional charge with weapon');
 await page.screenshot({path:resolve(installed?'artifacts/desktop-054-conditional-weapon-charged.png':'artifacts/dev-conditional-weapon-charged.png'),fullPage:true});
 const beforeAttack=state.observation;await page.locator('.hero[data-player="One"]').click();await page.locator('.hero[data-player="Two"]').click();state=await stable(s=>BigInt(s.observation.revision)>BigInt(beforeAttack.revision));body=state.observation.players[0].board.find(m=>m.card_id==='CS2_146');
 if(state.observation.players[0].weapon!==null||body.can_attack||!body.summoning_sick||body.attacks_used!==0)throw Error('Weapon loss did not restore sickness');
 await page.screenshot({path:resolve(installed?'artifacts/desktop-054-conditional-weapon-sick.png':'artifacts/dev-conditional-weapon-sick.png'),fullPage:true});
 const beforeCorsair=state.observation;const pirate=beforeCorsair.hand.find(c=>c.card_id==='NEW1_025');await expect(page.locator(`.hand-card[data-handle="${pirate.handle}"]`)).toContainText('使对手的武器失去1点耐久度');
 await play('NEW1_025',0);const own=state.observation.players[0];
 if(state.observation.players[1].weapon!==null||own.board.length!==2||own.board.some(m=>m.card_id==='CS2_146')||!own.board.some(m=>m.card_id==='NEW1_025'&&m.health===1)||own.armor!==beforeCorsair.players[0].armor+3||own.health!==beforeCorsair.players[0].health||state.observation.minions_died_this_turn!==2)throw Error('Corsair last durability/deathrattle/damage triggers mismatch');
 const after=state.observation;
 await page.screenshot({path:resolve(installed?'artifacts/desktop-054-conditional-weapon.png':'artifacts/dev-conditional-weapon.png'),fullPage:true});
 await click('保存对局');await page.locator('.file-toolbar').getByText('已保存：',{exact:false}).waitFor();await click('读取存档');state=await stable(s=>s.game_id!==state.game_id);
 if(!isDeepStrictEqual(state.observation,after))throw Error('Save/load mismatch');
 const receipt=await invoke('export_replay');if(dirname(resolve(receipt.path))!==data)throw Error('Storage isolation');
 const bytes=await readFile(receipt.path);await writeFile(resolve(installed?'artifacts/desktop-054-conditional-weapon-replay.json':'artifacts/dev-conditional-weapon-replay.json'),bytes);
 await click('观看回放');await click('跳到结尾');const frame=await invoke('seek_replay',{position:Number(after.revision),viewer:'One'});
 if(!isDeepStrictEqual(frame.observation,{...after,legal_actions:[]}))throw Error('Replay drift');
 if(errors.length||(await page.locator('body').textContent()).includes('undefined'))throw Error('UI errors');
 await writeFile(resolve(installed?'artifacts/desktop-054-conditional-weapon-qa.json':'artifacts/dev-conditional-weapon-qa.json'),JSON.stringify({build_kind:installed?'installed-release-candidate':'debug-test-executable',release_status:installed?'candidate':'unreleased',catalogs:boot.releases.length,steps:after.revision,checksum:JSON.parse(bytes).checksum,checks:['Deckhand initially charges from equipped weapon','hero last durability break immediately restores sickness without resetting attacks','Corsair removes enemy last durability','Deathsbite damage trigger armor and two actual minion deaths','conditional keyword and durability descriptions','save load and replay equality',(installed?'backed-up installed storage; runner verifies four-slot restoration':'isolated project storage')],errors},null,2));
}finally{await browser.close();}
