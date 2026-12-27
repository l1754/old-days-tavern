import {assertTarget} from './qa_target.mjs';
import {createRequire} from 'node:module';
import {resolve,dirname} from 'node:path';
import {readFile,writeFile,copyFile} from 'node:fs/promises';
import {isDeepStrictEqual} from 'node:util';
const require=createRequire(resolve('apps/desktop/package.json'));const {chromium,expect}=require('@playwright/test');
const data=JSON.parse(await readFile(resolve('.tools/qa-055-user-data-before.json'),'utf8')).data;let browser;
for(let i=0;i<30;i++){try{browser=await chromium.connectOverCDP('http://127.0.0.1:9223');break;}catch(e){if(i===29)throw e;await new Promise(r=>setTimeout(r,250));}}
try {
 const page=browser.contexts().flatMap(c=>c.pages()).find(p=>p.url().includes('tauri.localhost'))??browser.contexts()[0].pages()[0]??await browser.contexts()[0].waitForEvent('page');await page.waitForURL(/tauri\.localhost/);const boot=await assertTarget(page);
 if(boot.releases.length!==147||!boot.releases.some(r=>r.id==='tgt-9786-adjacent-taunt-v1'))throw Error('Expected current experimental profiles');
 const errors=[];page.on('pageerror',e=>errors.push(e.message));
 const invoke=(name,args)=>page.evaluate(({name,args})=>window.__TAURI_INTERNALS__.invoke(name,args),{name,args});const click=async name=>{if(['保存对局','读取存档','恢复上一份','导出回放','观看回放'].includes(name)){const s=page.locator('details.battle-menu:not([open])>summary');if(await s.count())await s.click();}await page.getByRole('button',{name,exact:true}).click();};
 async function stable(predicate){for(let i=0;i<100;i++){const s=await invoke('get_snapshot');if(s&&!s.computer_pending&&predicate(s)){await page.locator(`.table[data-game-id="${s.game_id}"][data-revision="${s.observation.revision}"]`).waitFor();return s;}await page.waitForTimeout(100);}throw Error('State timeout');}
 await copyFile(resolve('.tools/qa-dev-adjacent-hand-data/adjacent-hand.tavern.json'),resolve(data,'quicksave.tavern.json'));const prior=await invoke('get_snapshot');await click('读取存档');let state=await stable(s=>s.game_id!==prior?.game_id&&s.observation.players[0].board.length===2);
 const mountain=s=>s.observation.hand.find(c=>c.card_id==='EX1_105');
 if(state.observation.hand.length!==10||mountain(state).cost!==3||state.observation.players[0].mana!==10)throw Error('Initial Mountain quote');
 async function play(id,position){const card=state.observation.hand.find(c=>c.card_id===id);if(!card)throw Error(`Missing ${id}`);const revision=state.observation.revision;await page.locator(`.hand-card[data-handle="${card.handle}"]`).click();await page.locator(`.insert[data-position="${position}"]`).click();state=await stable(s=>BigInt(s.observation.revision)>BigInt(revision));}
 await play('EX1_105',1);
 if(state.observation.players[0].mana!==7||mountain(state).cost!==4||state.observation.players[0].board[1].attack!==8)throw Error('Mountain payment must use pre-removal hand');
 await play('EX1_058',1);let b=state.observation.players[0].board;
 if(!b[0].granted_taunt||!b[2].granted_taunt||b[1].taunt||b[3].taunt||b[2].attack!==8||mountain(state).cost!==5)throw Error('Sunfury only adjacent taunt');
 await play('EX1_093',3);b=state.observation.players[0].board;
 if(b[2].attack!==9||b[2].health!==9||b[2].max_health!==9||!b[2].taunt||b[4].attack!==2||b[4].health!==2||!b[4].taunt||b[0].attack!==1||b[1].taunt||b[3].taunt||state.observation.players[0].mana!==1||mountain(state).cost!==6)throw Error('Argus adjacent stats or hand price');
 await expect(page.locator(`.minion[data-handle="${b[2].handle}"]`)).toHaveClass(/taunt/);await expect(page.locator(`.minion[data-handle="${b[2].handle}"]`)).toContainText('嘲讽');await expect(page.locator(`.hand-card[data-handle="${mountain(state).handle}"] .cost`)).toHaveText('6');await expect(page.locator('body')).toContainText(`${b[4].name} 获得了嘲讽`);
 const after=state.observation;await page.screenshot({path:resolve('artifacts/desktop-055-adjacent-hand.png'),fullPage:true});
 await click('保存对局');await page.locator('.file-toolbar').getByText('已保存：',{exact:false}).waitFor();await click('读取存档');state=await stable(s=>s.game_id!==state.game_id);if(!isDeepStrictEqual(state.observation,after))throw Error('Save/load mismatch');
 const receipt=await invoke('export_replay');if(dirname(resolve(receipt.path))!==data)throw Error('Storage isolation');const bytes=await readFile(receipt.path);await writeFile(resolve('artifacts/desktop-055-adjacent-hand-replay.json'),bytes);
 await click('观看回放');await click('跳到结尾');const frame=await invoke('seek_replay',{position:Number(after.revision),viewer:'One'});if(!isDeepStrictEqual(frame.observation,{...after,legal_actions:[]}))throw Error('Replay drift');if(errors.length||(await page.locator('body').textContent()).includes('undefined'))throw Error('UI errors');
 await writeFile(resolve('artifacts/desktop-055-adjacent-hand-qa.json'),JSON.stringify({build_kind:'installed055candidate',release_status:'candidate',catalogs:147,steps:after.revision,checksum:JSON.parse(bytes).checksum,checks:['Mountain pre-removal payment3 and second quote4','Sunfury only immediate neighbors and second Mountain quote5','Argus9/9 taunt Mountain and2/2 taunt Wisp with no source buff','remaining hand Mountain quote6 and mana1','taunt badge and event text','save load replay equality','backed-up installed storage; runner verifies restore'],errors},null,2));
}finally{await browser.close();}
