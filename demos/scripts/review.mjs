import {chromium} from '@playwright/test';
import {mkdir} from 'node:fs/promises';
import path from 'node:path';
const out=path.resolve(import.meta.dirname,'../artifacts');
await mkdir(out,{recursive:true});
const browser=await chromium.launch({headless:true,args:['--use-angle=metal','--enable-webgl']});
const page=await browser.newPage({viewport:{width:1920,height:1080}});
page.on('pageerror',e=>console.log('ERROR',e.message));
await page.goto('http://127.0.0.1:58317');await page.locator('#hero-stage[data-ready=true]').waitFor();await page.waitForTimeout(4500);await page.screenshot({path:path.join(out,'launch-hero.png')});console.log('hero captured');
await page.locator('.gallery-layout').scrollIntoViewIfNeeded();await page.waitForTimeout(2500);await page.screenshot({path:path.join(out,'launch-gallery.png')});console.log('gallery captured');
await page.goto('http://127.0.0.1:58317/#parity');await page.waitForTimeout(2000);await page.screenshot({path:path.join(out,'launch-parity.png')});
await page.goto('http://127.0.0.1:58317/#race');await page.waitForTimeout(8000);await page.screenshot({path:path.join(out,'launch-race.png')});console.log('race captured');
await page.setViewportSize({width:390,height:844});await page.goto('http://127.0.0.1:58317/#gallery');await page.waitForTimeout(4000);await page.screenshot({path:path.join(out,'launch-mobile.png')});
for(const route of ['gallery','parity','race']){await page.goto('http://127.0.0.1:58317/#'+route);await page.waitForTimeout(1000);console.log(route,'overflow',await page.evaluate(()=>document.documentElement.scrollWidth-innerWidth));}
await browser.close();
