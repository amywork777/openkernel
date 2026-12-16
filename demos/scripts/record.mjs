import {chromium} from '@playwright/test';
import {mkdir,writeFile} from 'node:fs/promises';
import path from 'node:path';
const root=path.resolve(import.meta.dirname,'..'),out=path.join(root,'artifacts');await mkdir(out,{recursive:true});
const browser=await chromium.launch({headless:true,args:['--use-angle=metal','--enable-webgl']});
const context=await browser.newContext({viewport:{width:1920,height:1080},deviceScaleFactor:1,recordVideo:{dir:out,size:{width:1920,height:1080}}});
const page=await context.newPage(),start=Date.now(),chapters=[];
const url=process.env.DEMO_URL||'http://127.0.0.1:58317';
const hold=ms=>page.waitForTimeout(ms);
const chapter=name=>{chapters.push({seconds:+((Date.now()-start)/1000).toFixed(1),name});console.log(name);};
async function scroll(selector){await page.locator(selector).evaluate(el=>{const y=el.getBoundingClientRect().top+scrollY-65;const from=scrollY,start=performance.now();return new Promise(resolve=>{function tick(now){const t=Math.min(1,(now-start)/1400),e=t<.5?4*t*t*t:1-Math.pow(-2*t+2,3)/2;window.scrollTo(0,from+(y-from)*e);if(t<1)requestAnimationFrame(tick);else resolve();}requestAnimationFrame(tick);});});}
async function part(i){await page.locator(`[data-part="${i}"]`).click();await page.locator('#viewer[data-ready=true]').waitFor();}
chapter('Studio impeller / wire-to-metal');await page.goto(url);await page.locator('#hero-stage[data-ready=true]').waitFor();await hold(6500);
chapter('Measured evidence');await scroll('.impact');await hold(2500);
chapter('Heat sink / mesh and section');await scroll('.gallery-layout');await part(1);await hold(2700);await page.getByRole('button',{name:'Wireframe',exact:true}).click();await hold(2200);await page.getByRole('button',{name:'Wireframe',exact:true}).click();await hold(800);await page.getByRole('button',{name:'Section view',exact:true}).click();await hold(2500);await page.getByRole('button',{name:'Section view',exact:true}).click();await hold(1200);
chapter('Mechanical gallery');for(const i of [3,4,6,7]){await part(i);await hold(2500);}
chapter('Native parity / explicit limits');await page.goto(url+'/#parity');await hold(2800);await page.getByRole('button',{name:'Strict',exact:true}).click();await hold(1400);await page.getByRole('button',{name:'Calibrated',exact:true}).click();await hold(1400);await scroll('.native');await page.locator('#native-record').selectOption('9');await hold(2200);
chapter('Heat sink / build replay');await page.goto(url+'/#race');await page.locator('#duel-ok[data-ready=true]').waitFor();await page.waitForFunction(()=>document.querySelector('#race-status')?.textContent.startsWith('Replay complete'));await hold(1600);
chapter('Pin-fin cooler / mesh replay');await page.locator('#race-part').selectOption('3');await page.getByRole('button',{name:'Mesh',exact:true}).click();await page.waitForFunction(()=>document.querySelector('#timer-occt')?.textContent==='162.616');await hold(2200);
chapter('Closing studio view');await page.goto(url+'/#gallery');await page.locator('#hero-stage[data-ready=true]').waitFor();await hold(Math.max(4000,78000-(Date.now()-start)));
const duration=(Date.now()-start)/1000,video=page.video();await context.close();await video.saveAs(path.join(out,'openkernel-demo.webm'));await browser.close();
await writeFile(path.join(out,'walkthrough.json'),JSON.stringify({recordedAt:new Date().toISOString(),width:1920,height:1080,approximateSeconds:+duration.toFixed(1),chapters},null,2)+'\n');
if(duration>90)throw Error(`Walkthrough exceeded target: ${duration}s`);console.log(`Recorded ${duration.toFixed(1)}s at 1920 × 1080`);
