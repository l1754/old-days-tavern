import {assertTarget} from './qa_target.mjs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {readFile,writeFile} from 'node:fs/promises';
import {isDeepStrictEqual} from 'node:util';
const require=createRequire(resolve('apps/desktop/package.json'));const {chromium,expect}=require('@playwright/test');
let browser;for(let i=0;i<30;i++){try{browser=await chromium.connectOverCDP('http://127.0.0.1:9223');break;}catch(e){if(i===29)throw e;await new Promise(r=>setTimeout(r,250));}}
try{
 const pages=browser.contexts().flatMap(c=>c.pages());const page=pages.find(p=>p.url().includes('tauri.localhost'))??pages[0]??await browser.contexts()[0].waitForEvent('page');await page.waitForURL(/tauri\.localhost/);const boot=await assertTarget(page);
 if(boot.releases.length!==89)throw Error('Expected89 catalogs');await expect(page.locator('#release-id')).toHaveValue('tgt-9786-shattered-sun-v1');if(await page.locator('#release-id optgroup').count()!==5)throw Error('Expected five eras');
 for(const release of boot.releases){const source=JSON.parse(await readFile(resolve('content/cards',release.id+'.json'),'utf8'));if(source.length!==release.cards.length)throw Error('Card count '+release.id);for(const c of source){if(!isDeepStrictEqual(c,release.cards.find(d=>d.id===c.id)))throw Error('Card definition drift '+release.id+'/'+c.id);}}
 for(const id of ['classic-4944-shattered-sun-v1','tgt-9786-shattered-sun-v1']){const cards=boot.releases.find(r=>r.id===id).cards;for(const [card,cost,rarity]of[['EX1_277',1,'Free'],['EX1_275',4,'Common'],['EX1_411',7,'Epic'],['EX1_407',5,'Epic'],['CS2_103',3,'Free'],['CS2_104',2,'Common'],['EX1_019',3,'Common']]){const c=cards.find(c=>c.id===card);if(!c||c.cost!==cost||c.rarity!==rarity)throw Error('Wrong milestone metadata '+card);}}
 const mode=process.argv[2]??'installed';await page.screenshot({path:resolve(`artifacts/desktop-051-${mode}.png`),fullPage:true});const report={version:boot.app_version,catalogs:89,default_release:'tgt-9786-shattered-sun-v1',eras:5,seven_new_cards_verified:true,all_89_catalog_definitions_equal_source:true,cold_start:true};await writeFile(resolve(`artifacts/desktop-051-${mode}-qa.json`),JSON.stringify(report,null,2));console.log(JSON.stringify(report));
}finally{await browser.close();}
