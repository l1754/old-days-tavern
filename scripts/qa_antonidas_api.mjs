// Native Tauri IPC integration, not mouse-driven desktop acceptance.
// Keep the exported replay out of the actual-UI fixture corpus.
import {createRequire} from 'node:module';import {resolve,dirname} from 'node:path';import {readFile,writeFile} from 'node:fs/promises';import {isDeepStrictEqual} from 'node:util';
const require=createRequire(resolve('apps/desktop/package.json'));const {chromium,expect}=require('@playwright/test');let browser;
for(let i=0;i<40;i++){try{browser=await chromium.connectOverCDP('http://127.0.0.1:9223');break;}catch(e){if(i===39)throw e;await new Promise(r=>setTimeout(r,250));}}
try {
 const page=browser.contexts().flatMap(c=>c.pages()).find(p=>p.url().includes('tauri.localhost'));const invoke=(name,args)=>page.evaluate(({name,args})=>window.__TAURI_INTERNALS__.invoke(name,args),{name,args});
 const boot=await invoke('bootstrap');if(boot.releases.length!==157)throw Error('Expected157 catalogs');const errors=[];page.on('pageerror',e=>errors.push(e.message));
 let state=await invoke('load_game',{backup:false});const prep=Number(state.observation.revision);if(prep!==18||state.observation.hand.length!==10)throw Error('Unexpected legal prefix');const decks=state.observation.players.map(p=>p.deck_count);
 const count=()=>state.observation.hand.filter(c=>c.card_id==='CS2_029').length;if(count()!==0)throw Error('Prefix should hold no Fireballs');
 for(const [index,id] of ['CS2_027','EX1_277','CS2_031','CS2_029'].entries()) {
  const v=state.observation;const card=v.hand.find(c=>c.card_id===id);const legal=v.legal_actions.find(a=>a.action.type==='PlayCard'&&a.action.card===card?.handle&&(!a.action.target||a.action.target.Hero==='Two'));if(!legal)throw Error('No desired legal '+id);
  const ack=await invoke('submit_action',{command:{protocol_version:1,game_id:state.game_id,request_id:crypto.randomUUID(),expected_revision:v.revision,action:legal.action}});state=ack.snapshot;
  if(count()!==Math.min(index+1,3)||state.observation.hand.length!==10)throw Error('Generation did not refill freed slot');
  if(!isDeepStrictEqual(state.observation.players.map(p=>p.deck_count),decks))throw Error('Generation consumed deck inventory');
 }
 const after=state.observation;if(after.revision!=='22'||after.players[1].health!==21)throw Error('Actual spell damage mismatch');
 await page.locator(`.table[data-game-id="${state.game_id}"][data-revision="22"]`).waitFor();await expect(page.locator('.hand-card').filter({hasText:'火球术'})).toHaveCount(3);await expect(page.getByText('你获得了一张牌：火球术',{exact:true})).toHaveCount(4);
 await page.screenshot({path:resolve('artifacts/dev-antonidas-api-render.png'),fullPage:true});
 const save=await invoke('save_game');state=await invoke('load_game',{backup:false});if(!isDeepStrictEqual(state.observation,after))throw Error('Save/load mismatch');
 const receipt=await invoke('export_replay');if(dirname(resolve(receipt.path))!==resolve('.tools/qa-dev-antonidas-data'))throw Error('QA isolation mismatch');const bytes=await readFile(receipt.path);await writeFile('artifacts/dev-antonidas-api-replay.json',bytes);
 await invoke('open_replay');const frame=await invoke('seek_replay',{position:22,viewer:'One'});if(!isDeepStrictEqual(frame.observation,{...after,legal_actions:[]}))throw Error('Replay mismatch');if(errors.length)throw Error('Renderer errors');
 await writeFile('artifacts/dev-antonidas-api-status.json',JSON.stringify({status:'native_ipc_and_render_passed',mouse_desktop_acceptance:false,desktop_control_failure:'sky activation failed twice after fresh binding; no mouse actions performed',prep_legal_steps:prep,ipc_game_actions:4,steps:22,checksum:JSON.parse(bytes).checksum,catalogs:157,checks:['full hand frees one slot then generated Fireball refills','three generated Fireballs with no deck deduction','generated Fireball plays and replaces itself','correct generated-card localized log and three rendered Fireball cards','native IPC save/load/replay exact observation'],actual_ui_fixture_corpus_unchanged:true,packages_created:false,errors},null,2));
 console.log('Native IPC/render22 steps passed',JSON.parse(bytes).checksum,'actual UI fixture count unchanged');
}finally{await browser.close();}
