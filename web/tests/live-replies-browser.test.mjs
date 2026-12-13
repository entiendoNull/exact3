import {expect, test} from 'bun:test';
import {mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {suiteBrowser} from '../../tools/browser/launch.mjs';
import {staticPublication} from '../serve/static-publication.mjs';
import {webPublisher} from './support/browser.mjs';

const fixture=join(import.meta.dir,'fixtures/live-replies');
const cli=webPublisher(process.env.EXACT_WEB_PUBLISHER);
const frame=(text,snapshot=false)=>'data: '+JSON.stringify({text,snapshot})+'\r\n\r\n';
const encode=value=>new TextEncoder().encode(value);
async function until(predicate,description){
  for(let i=0;i<400;i++){
    if(await predicate())return;
    await Bun.sleep(10);
  }
  throw Error('No '+description);
}

test('a target without an event reader refuses the declared stream',()=>{
  for(const target of ['--strict','ios','android','macos']){
    const checked=Bun.spawnSync([cli,'check',target,'--json'],{cwd:fixture});
    expect(checked.exitCode).toBe(1);
    expect(checked.stdout.toString()).toContain('event-stream-target');
  }
},30000);

for(const dev of [false,true])test('ordered live replies and selected Markdown dev='+dev,async()=>{
  const root=mkdtempSync(join(tmpdir(),'exact-live-replies-'));
  const out=join(root,'site');
  let browser,server;
  const requests=[],errors=[],warnings=[];
  try{
    const built=Bun.spawnSync([cli,'--static-web','build',fixture,...dev?['--dev']:[],'--out',out,'--json']);
    expect(built.exitCode,built.stdout.toString().slice(0,1300)).toBe(0);
    writeFileSync(out+'.json',built.stdout);
    const serve=staticPublication(out);
    let strict=false;
    server=Bun.serve({hostname:'127.0.0.1',port:0,fetch:async req=>{
      if(new URL(req.url).pathname==='/changes'){
        let control;
        const body=new ReadableStream({start(c){control=c;c.enqueue(encode(': heartbeat\n\n'));}});
        const call={accept:req.headers.get('accept'),send:text=>control.enqueue(encode(text)),
          close:()=>control.close(),aborted:false};
        req.signal.addEventListener('abort',()=>call.aborted=true);
        requests.push(call);
        return new Response(body,{headers:{'Content-Type':'text/event-stream; charset=UTF-8'}});
      }
      const {found}=await serve('/');
      return new Response(found.body,{headers:{'Content-Type':'text/html; charset=utf-8',
        'Content-Security-Policy':strict?found.policy.replace(" 'wasm-unsafe-eval'",''):found.policy}});
    }});
    browser=await suiteBrowser();
    const page=await browser.newPage();
    page.on('pageerror',error=>errors.push(error.message));
    page.on('console',msg=>{if(msg.type()==='warning')warnings.push(msg.text());});
    page.setDefaultTimeout(4000);
    const click=name=>page.getByRole('button',{name,exact:true}).click();
    const show=(id,text)=>until(async()=>await page.getByTestId(id).textContent()===text,id+'='+text);
    const next=async n=>{await until(()=>requests.length>n,'request '+n);return requests[n];};
    try{
      await page.goto(server.url.href,{waitUntil:'domcontentloaded'});
      const first=await next(0);
      expect(first.accept).toBe('text/event-stream');
      await show('opens','1');
      await show('status','waiting');
      first.send(frame('first',true)+frame('**second**'));
      await show('history','first, **second**');
      await show('selected','second');
      await show('status','ready');
      first.send(frame('pause')+frame('late'));
      await show('history','first, **second**, pause');
      await until(()=>first.aborted,'cancelled reader');
      await click('Follow');
      const second=await next(1);
      await show('opens','2');
      await show('history','first, **second**, pause');
      second.send(frame('new',true)+'data: {}\n\n'+frame('late'));
      await show('status','failed');
      await show('history','new');
      await show('ends','1');
      await click('Reconnect');
      const third=await next(2);
      third.send(frame('[link](https://example.org)'));
      await show('selected','[link](https://example.org)');
      third.send(frame('**formatted again**'));
      await show('selected','formatted again');
      third.send(frame('![inert](image.png)')+'data: partial');
      third.close();
      await show('ends','2');
      await show('selected','![inert](image.png)');
      expect(await page.locator('a,img').count()).toBe(0);
      await click('Reconnect');
      const fourth=await next(3);
      fourth.send(':'+('x'.repeat(65536)));
      await show('status','failed');
      await show('ends','3');
      await click('Reconnect');
      await next(4);
      await show('status','failed');
      await show('ends','4');
      await click('Reconnect');
      const reopened=await next(5);
      await click('Reconnect');
      const last=await next(6);
      await until(()=>reopened.aborted,'retired request on refresh');
      const other=await browser.newPage();
      await other.goto(server.url.href,{waitUntil:'domcontentloaded'});
      const peer=await next(7);
      await other.close();
      await until(()=>peer.aborted,'retired observer');
      last.send(frame('still here',true));
      await show('selected','still here');
      await show('ends','4');
      strict=true;
      await page.reload({waitUntil:'domcontentloaded'});
      await until(()=>last.aborted,'retired page');
      (await next(8)).send(frame('**literal**'));
      await show('selected','**literal**');
      await until(()=>warnings.some(w=>w.includes('literal text')),'policy fallback');
      expect(errors).toEqual([]);
    }catch(error){
      console.error({errors,warnings,requests:requests.length,text:(await page.locator('body').innerText()).slice(0,200)});
      throw error;
    }
  }finally{
    await browser?.close();
    server?.stop(true);
    rmSync(root,{recursive:true,force:true});
  }
},45000);

// One byte per read forces the decoder through every split regardless of TCP buffering.
test('a split event upgrades only the current text after the reader loads',async()=>{
  const root=mkdtempSync(join(tmpdir(),'exact-live-split-'));
  const out=join(root,'site');
  let browser;
  try{
    const built=Bun.spawnSync([cli,'--static-web','build',fixture,'--out',out,'--json']);
    expect(built.exitCode).toBe(0);
    browser=await suiteBrowser();
    const page=await browser.newPage();
    await page.route('https://replies.example/',route=>route.fulfill({path:join(out,'index.html')}));
    await page.addInitScript(()=>{
      const original=WebAssembly.instantiate.bind(WebAssembly);
      const ready=new Promise(resolve=>globalThis.loadReader=resolve);
      WebAssembly.instantiate=async(...args)=>{await ready;return original(...args);};
      const bytes=new TextEncoder();
      globalThis.fetch=async()=>new Response(new ReadableStream({start(c){
        const bytewise=s=>{for(const n of bytes.encode(s))c.enqueue(Uint8Array.of(n));};
        bytewise('\uFEFF: beat\revent: change\r\ndata: {"snapshot":true,\ndata: "text":"old"}\r\r');
        bytewise('data:{"snapshot":false,"text":"**café ☕**"}\r\n\r\n');
        globalThis.sendText=value=>c.enqueue(bytes.encode('data: '+JSON.stringify({text:value,snapshot:true})+'\n\n'));
        globalThis.badUTF8=()=>c.enqueue(Uint8Array.of(100,97,116,97,58,255,10,10));
      }}),{headers:{'Content-Type':'text/event-stream'}});
    });
    await page.goto('https://replies.example/');
    const shows=(id,text)=>until(async()=>await page.getByTestId(id).textContent()===text,id+' current text');
    await shows('history','old, **café ☕**');
    await shows('selected','**café ☕**');
    await page.evaluate(()=>loadReader());
    await shows('selected','café ☕');
    for(const value of ['**'+('é'.repeat(8200))+'**','**x** '.repeat(514),'**literal** [x](https://example.org)','<i>inert</i>']){
      await page.evaluate(text=>sendText(text),value);
      await shows('selected',value);
    }
    expect(await page.locator('i,a,img').count()).toBe(0);
    await page.evaluate(()=>badUTF8());
    await shows('status','failed');
    await shows('selected','<i>inert</i>');
  }finally{
    await browser?.close();
    rmSync(root,{recursive:true,force:true});
  }
},30000);

test('publication checks callbacks and ships no unused reader',()=>{
  const app=mkdtempSync(join(tmpdir(),'exact-stream-declaration-'));
  const options=JSON.parse(readFileSync(join(fixture,'app.json')));
  let n=0;
  const build=()=>{
    writeFileSync(join(app,'app.json'),JSON.stringify(options));
    const out=join(app,'build-'+(++n));
    const result=Bun.spawnSync([cli,'--static-web','build',app,'--out',out,'--json']);
    return {out,result,json:JSON.parse(result.stdout)};
  };
  try{
    writeFileSync(join(app,'app.contract'),readFileSync(join(fixture,'app.contract')));
    options.event_streams.event.on_end='reconnect';
    expect(build().result.stdout.toString()).toContain('never refresh');
    options.event_streams.event.on_end='absent';
    expect(build().result.stdout.toString()).toContain('Missing stream action');
    delete options.event_streams;
    writeFileSync(join(app,'app.contract'),'component App:\n  view:\n    text "**ready**" markup="markdown"\n');
    const unused=build();
    expect(unused.result.exitCode).toBe(0);
    expect(unused.json.result.reader_policies).toBeUndefined();
    delete options.web_live_markdown;
    const original=build();
    expect(readFileSync(join(unused.out,'index.html'))).toEqual(readFileSync(join(original.out,'index.html')));
  }finally{rmSync(app,{recursive:true,force:true});}
},30000);

test('a standalone state edit updates the selected preview without a stream',async()=>{
  const app=mkdtempSync(join(tmpdir(),'exact-selected-preview-'));
  const out=join(app,'site');
  let browser;
  try{
    writeFileSync(join(app,'app.json'),JSON.stringify({app:{id:'dev.exact.selected',name:'Preview'},name:'Preview',web_live_markdown:true}));
    writeFileSync(join(app,'app.contract'),`component Preview:
  state body = "**first**"
  action changeText:
    body = "*another*"
  view:
    column:
      text body markup="markdown" testId="doc"
      button "Replace" press=changeText
`);
    const built=Bun.spawnSync([cli,'--static-web','build',app,'--out',out,'--json']);
    expect(built.exitCode,built.stdout.toString().slice(0,700)).toBe(0);
    const html=readFileSync(join(out,'index.html'),'utf8');
    expect(html).not.toContain('text/event-stream');
    browser=await suiteBrowser();
    const page=await browser.newPage();
    await page.route('https://preview.example/',route=>route.fulfill({body:html,contentType:'text/html'}));
    await page.goto('https://preview.example/');
    const doc=page.getByTestId('doc');
    await until(async()=>await doc.textContent()==='first','strong text');
    expect(Number(await doc.locator('span').evaluate(el=>getComputedStyle(el).fontWeight))).toBeGreaterThan(500);
    await page.getByRole('button',{name:'Replace'}).click();
    await until(async()=>await doc.textContent()==='another','new text');
    expect(await doc.locator('span').evaluate(el=>getComputedStyle(el).fontStyle)).toBe('italic');
  }finally{
    await browser?.close();
    rmSync(app,{recursive:true,force:true});
  }
},30000);
