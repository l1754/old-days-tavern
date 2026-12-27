// Native IPC/render integration, separate from mouse-driven acceptance fixtures.
import {createRequire} from 'node:module';
import {resolve,dirname} from 'node:path';
import {readFile,writeFile} from 'node:fs/promises';
import {isDeepStrictEqual} from 'node:util';
const require=createRequire(resolve('apps/desktop/package.json'));
const {chromium,expect}=require('@playwright/test');let browser;
for(let i=0;i<40;i++){try{browser=await chromium.connectOverCDP('http://127.0.0.1:9223');break;}catch(e){if(i===39)throw e;await new Promise(r=>setTimeout(r,250));}}
try {
 const page=browser.contexts().flatMap(c=>c.pages()).find(p=>p.url().includes('tauri.localhost'));
 const errors=[];page.on('pageerror',e=>errors.push(e.message));
 const invoke=(name,args)=>page.evaluate(({name,args})=>window.__TAURI_INTERNALS__.invoke(name,args),{name,args});
 const boot=await invoke('bootstrap');if(boot.releases.length!==159)throw Error('Expected159 catalogs');
 let state=await invoke('load_game',{backup:false});const prep=Number(state.observation.revision);
 const card=state.observation.hand.find(c=>c.card_id==='EX1_289');
 const legal=state.observation.legal_actions.find(a=>a.action.type==='PlayCard'&&a.action.card===card?.handle);
 if(!legal)throw Error('Missing legal Ice Barrier');
 const ack=await invoke('submit_action',{command:{protocol_version:1,game_id:state.game_id,request_id:crypto.randomUUID(),expected_revision:state.observation.revision,action:legal.action}});state=ack.snapshot;
 const after=state.observation;const steps=Number(after.revision);
 if(after.players[0].secrets?.[0]?.card_id!=='EX1_289'||after.players[0].armor!==0)throw Error('Secret was not delayed');
 await page.locator(`.table[data-game-id="${state.game_id}"][data-revision="${steps}"]`).waitFor();
 await expect(page.locator('.secrets')).toContainText('寒冰护体');
 await page.screenshot({path:resolve('artifacts/dev-ice-barrier-api-owner.png'),fullPage:true});
 await invoke('save_game');state=await invoke('load_game',{backup:false});
 if(!isDeepStrictEqual(state.observation,after))throw Error('Secret save/load drift');
 const receipt=await invoke('export_replay');
 if(dirname(resolve(receipt.path))!==resolve('.tools/qa-dev-ice-barrier-data'))throw Error('Isolation mismatch');
 const bytes=await readFile(receipt.path);await writeFile('artifacts/dev-ice-barrier-api-replay.json',bytes);
 await invoke('open_replay');
 const own=await invoke('seek_replay',{position:steps,viewer:'One'});
 if(!isDeepStrictEqual(own.observation,{...after,legal_actions:[]}))throw Error('Owner replay drift');
 const foe=await invoke('seek_replay',{position:steps,viewer:'Two'});
 if(foe.observation.players[0].secrets?.length!==1||foe.observation.players[0].secrets[0].card_id!==undefined)throw Error('Opponent identity leaked');
 // Replay has its own view update path; directly returned observation is the
 // assertion boundary. Do not claim a mouse perspective-switch acceptance.
 if(errors.length)throw Error('Renderer error: '+errors.join(';'));
 await writeFile('artifacts/dev-ice-barrier-api-status.json',JSON.stringify({status:'native_ipc_render_and_save_replay_passed',mouse_desktop_acceptance:false,prep_legal_steps:prep,ipc_game_actions:1,steps,checksum:JSON.parse(bytes).checksum,catalogs:159,checks:['secret name rendered only in holder view','cast does not immediately grant armor','native save/load retains secret','owner replay exact','opponent replay secret count/order without identity'],actual_ui_fixture_corpus_unchanged:true,packages_created:false,errors},null,2));
 console.log('Ice Barrier native IPC/render checks passed',steps,JSON.parse(bytes).checksum);
} finally {await browser.close();}
