import {chromium} from '@playwright/test';
import {mkdir,readFile,writeFile} from 'node:fs/promises';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
import path from 'node:path';
const root=path.resolve(import.meta.dirname,'..');
const data=JSON.parse(await readFile(path.join(root,'public/data.json'),'utf8'));
assert.equal(data.parts.length,8);assert.equal(data.suites.reduce((a,s)=>a+s.n,0),197);assert.equal(data.suites.reduce((a,s)=>a+s.calibrated,0),182);
for(const s of data.sources)assert.equal(createHash('sha256').update(await readFile(path.join(root,'public',s.url))).digest('hex'),s.sha256);
for(const p of data.parts){const m=JSON.parse(await readFile(path.join(root,`public/meshes/${p.id}.json`),'utf8'));assert.equal(m.triangles.length,p.triangles[0]);assert.equal(m.normals.length,m.triangles.length);for(const t of m.triangles)for(const i of t)assert.ok(i>=0&&i<m.points.length);}
const url=process.env.DEMO_URL||'http://127.0.0.1:58317';await mkdir(path.join(root,'artifacts'),{recursive:true});
const browser=await chromium.launch({headless:true,args:['--use-angle=metal','--enable-webgl']});
const context=await browser.newContext({viewport:{width:1920,height:1080}}),page=await context.newPage(),errors=[];
page.on('pageerror',e=>errors.push(e.message));
await page.goto(url);await page.locator('#hero-stage[data-ready=true]').waitFor();await page.waitForTimeout(3000);await page.screenshot({path:path.join(root,'artifacts/launch-hero.png')});
await page.locator('.gallery-layout').scrollIntoViewIfNeeded();
for(let i=0;i<8;i++){await page.locator(`[data-part="${i}"]`).click();await page.locator('#viewer[data-ready=true]').waitFor();}
for(const name of ['Wireframe','Section view']){const btn=page.getByRole('button',{name,exact:true});await btn.click();assert.equal(await btn.getAttribute('aria-pressed'),'true');await btn.click();}
await page.getByRole('button',{name:'Reset view',exact:true}).click();await page.locator('[data-part="1"]').click();await page.locator('#viewer[data-ready=true]').waitFor();await page.waitForTimeout(3000);await page.screenshot({path:path.join(root,'artifacts/launch-gallery.png')});
await page.goto(`${url}/#parity`);assert.equal(await page.locator('.suite-row').count(),9);await page.waitForTimeout(1600);await page.screenshot({path:path.join(root,'artifacts/launch-parity.png')});await page.getByRole('button',{name:'Strict',exact:true}).click();assert.equal(await page.locator('.suite-row strong').first().textContent(),'23/24');await page.getByRole('button',{name:'Calibrated',exact:true}).click();await page.locator('#native-record').selectOption('9');
await page.goto(`${url}/#race`);await page.locator('#duel-ok[data-ready=true]').waitFor();await page.waitForFunction(()=>document.querySelector('#race-status')?.textContent.startsWith('Replay complete'));assert.equal(await page.locator('#timer-ok').textContent(),'6.185');assert.equal(await page.locator('#timer-occt').textContent(),'63.792');await page.screenshot({path:path.join(root,'artifacts/launch-race.png')});
await page.locator('#race-part').selectOption('3');await page.getByRole('button',{name:'Mesh',exact:true}).click();await page.waitForFunction(()=>document.querySelector('#timer-occt')?.textContent==='162.616');assert.equal(await page.locator('#timer-ok').textContent(),'3.096');
const mobile=await browser.newContext({viewport:{width:390,height:844},isMobile:true,reducedMotion:'reduce'}),mp=await mobile.newPage();mp.on('pageerror',e=>errors.push(e.message));
for(const route of ['gallery','parity','race']){await mp.goto(`${url}/#${route}`);await mp.locator('h1').first().waitFor();if(route==='gallery'){await mp.locator('#hero-stage[data-ready=true]').waitFor();assert.equal(await mp.locator('#hero-spin').getAttribute('aria-pressed'),'false');}if(route==='race')await mp.waitForFunction(()=>document.querySelector('#timer-occt')?.textContent==='63.792');assert.ok(await mp.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),`${route} overflows mobile`);await mp.screenshot({path:path.join(root,`artifacts/mobile-${route}.png`),fullPage:true});}
await browser.close();assert.deepEqual(errors,[]);await writeFile(path.join(root,'artifacts/verification.json'),JSON.stringify({checkedAt:new Date().toISOString(),parts:8,nativeRecords:data.native.length,suites:9,desktop:[1920,1080],mobile:[390,844],reducedMotion:true,sourceHashes:true,raceEndpoints:true,browserErrors:errors},null,2)+'\n');console.log('Passed: source hashes, eight meshes, gallery controls, cached parity, exact replay endpoints, mobile and reduced motion.');
