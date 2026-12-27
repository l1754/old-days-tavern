import {assertTarget} from './qa_target.mjs';
import {createRequire} from 'node:module';
import {resolve} from 'node:path';
import {readFile,writeFile} from 'node:fs/promises';
import {isDeepStrictEqual} from 'node:util';
const require=createRequire(resolve('apps/desktop/package.json'));const {chromium,expect}=require('@playwright/test');
let browser;for(let i=0;i<30;i++){try{browser=await chromium.connectOverCDP('http://127.0.0.1:9223');break;}catch(e){if(i===29)throw e;await new Promise(r=>setTimeout(r,250));}}
try{
 const pages=browser.contexts().flatMap(c=>c.pages());const page=pages.find(p=>p.url().includes('tauri.localhost'))??pages[0]??await browser.contexts()[0].waitForEvent('page');await page.waitForURL(/tauri\.localhost/);const boot=await assertTarget(page);
 if(boot.releases.length!==137)throw Error('Expected137 catalogs');await expect(page.locator('#release-id')).toHaveValue('tgt-9786-giants-v1');if(await page.locator('#release-id optgroup').count()!==5)throw Error('Expected five eras');
 for(const release of boot.releases){const source=JSON.parse(await readFile(resolve('content/cards',release.id+'.json'),'utf8'));if(source.length!==release.cards.length)throw Error('Card count '+release.id);for(const c of source){if(!isDeepStrictEqual(c,release.cards.find(d=>d.id===c.id)))throw Error('Card definition drift '+release.id+'/'+c.id);}}
 for(const id of ['classic-4944-giants-v1','tgt-9786-giants-v1']){
  const release=boot.releases.find(r=>r.id===id);const cards=release.cards;
  for(const [card,cost,rarity]of[['CS2_196',3,'Common'],['EX1_025',4,'Common'],['EX1_506',2,'Common'],['CS2_151',5,'Common'],['CS2_226',5,'Common'],['NEW1_018',2,'Common'],['CS2_146',1,'Common'],['NEW1_025',1,'Rare'],['NEW1_022',4,'Common'],['EX1_044',3,'Rare'],['EX1_620',20,'Epic'],['EX1_586',10,'Epic']]){const c=cards.find(c=>c.id===card);if(!c||c.cost!==cost||c.rarity!==rarity)throw Error('Wrong milestone metadata '+card);}
 }
 const mode=process.argv[2]??'installed';await page.screenshot({path:resolve(`artifacts/desktop-054-${mode}.png`),fullPage:true});const report={version:boot.app_version,catalogs:137,default_release:'tgt-9786-giants-v1',eras:5,twelve_new_cards_verified:true,all_137_catalog_definitions_equal_source:true,cold_start:true};await writeFile(resolve(`artifacts/desktop-054-${mode}-qa.json`),JSON.stringify(report,null,2));
}finally{await browser.close();}
