// Run against a served production build with Playwright: PW=playwright node review/journeys.cjs URL [shots].
// BEFORE=1 runs the same gestures on v0.6.0 without expecting the new controls. AXE optionally names axe.min.js.
const fs = require('node:fs'), path = require('node:path');
const [url, dest] = process.argv.slice(2), before = process.env.BEFORE === '1';
const fixture = fs.readFileSync(path.join(__dirname, 'mock.js'), 'utf8');
const results = [], errors = [], audit = {}, frames = {};
const check = (name, ok, detail = '') => { results.push([name, !!ok, detail]); if (!ok && !before) console.log('FAIL', name, detail); };
async function run(browser, theme) {
  const p = await browser.newPage({ viewport: { width: 1280, height: 800 }, colorScheme: theme });
  p.setDefaultTimeout(3200);
  p.on('pageerror', err => errors.push(err.message));
  await p.addInitScript(fixture + `\n;localStorage.setItem('tazuna.theme','${theme}');localStorage.setItem('tazuna.terminal-at','side');`);
  await p.goto(url);
  const wait = (ms = 240) => p.waitForTimeout(ms), key = async k => { await p.keyboard.press(k); await wait(); };
  const click = async el => { await el.first().click(); await wait(); };
  const by = s => p.locator(s).first(), named = (name, role = 'button') => p.getByRole(role, { name, exact: true }).first();
  const msg = by('textarea[aria-label=Message]');
  const open = async name => { await click(by(`aside a[title^="${name}"]`)); await wait(350); };
  const snap = async (name, inspect = false) => {
    await p.mouse.move(2, 2); await wait(150);
    if (dest) await p.screenshot({path:path.join(dest, `${theme}-${name}.png`)});
    if (inspect && process.env.AXE) {
      audit[theme+'-'+name] = await p.evaluate(async () => {
        const result = await axe.run({runOnly:{type:'tag',values:['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}});
        return result.violations.map(v => [v.id,v.nodes.length,v.nodes[0].target.join(' '),v.nodes[0].failureSummary]);
      });
    }
  };
  await msg.waitFor(); await wait(650);
  if (process.env.AXE) await p.addScriptTag({path:process.env.AXE});
  await p.evaluate(() => {
    const t = window.__TAURI_INTERNALS__, invoke=t.invoke.bind(t), view=t.view.bind(t), emit=t.emit.bind(t);
    window.calls=[];window.write='';
    Object.defineProperty(navigator,'clipboard',{value:{writeText:async text=>{if(window.refuse) throw Error('clipboard unavailable');window.write=text;}}});
    // (the old way round it is refused too, and never reaches the machine's clipboard)
    const exec=document.execCommand.bind(document);document.execCommand=(c,...a)=>c==='copy'?false:exec(c,...a);
    t.invoke=async (cmd,a)=>{
      if (cmd==='send' || cmd==='op') window.calls.push([cmd,a]);
      if (cmd==='send' && window.refuse) throw Error('offline');
      if (cmd==='op' && a.msg.op==='search_sessions') {
        const query=a.msg.query;
        if(query==='offline') throw Error('offline');
        setTimeout(()=>t.msg(a.tid,{type:'session_search',query,hits:query==='clock'?[{title:'Find the fake clock',snippet:'The clock has moved',id:'p1',dir:'/Users/x/api-gateway',at:Date.now()/1000}]:[]}),query==='clock'?20:420);return null;
      }
      if (cmd==='op' && a.msg.op==='review' && window.noDiff) throw Error('offline');
      return invoke(cmd,a);
    };
    t.view=(tid,v)=>{
      if(v.session_id==='c1') v.blocks[1].text='## Retrying a request\n\nUse a **bounded delay** and stop after the final attempt. The clock stays local to the test.\n\n```typescript\nconst retry = await client.request({ endpoint: "/v1/jobs/health", attempts: 3, delay: 125, timeout: 2500, signal: controller.signal });\n```\n\n| Command | Purpose |\n|---|---|\n| `git status | head` | Inspect changes |\n| `git diff` | Review edits |\n\n> A timeout is not proof that the request failed.';
      return view(tid,v);
    };
    t.emit=(ev,payload)=>{
      const v=payload?.msg;
      if(v?.type==='view' && v.session_id==='f1') v.blocks=[];
      if(v?.type==='models') {v.servers=[]; v.choices=[...v.choices, ...['http://localhost:8118/v1','http://192.0.2.30/v1'].map((url,i)=>({model:'sample-edit-32b',url,provider:i?'Office server':'Local studio',model_server:true,price:'model server',why_not:null,efforts:[]}))]; }
      if(v?.type==='review' && !v.path && v.text){
        const more=Array.from({length:4},(_,i)=>`diff --git a/src/helper${i}.ts b/src/helper${i}.ts\n--- a/src/helper${i}.ts\n+++ b/src/helper${i}.ts\n@@ -1 +1 @@\n-const retries = 2;\n+const retries = ${window.changed?4:3};\n`).join('');v.text+='\n'+more;
      }
      return emit(ev,payload);
    };
  });
  await snap('start',true);
  await msg.fill('Draft before searching'); await key('Control+k'); const field=by('[role=dialog] input');
  await field.fill('review'); await wait(); await snap('palette',true);
  await field.fill('noresultsplease'); await wait(); await snap('no-command');
  await click(named('Messages','radio')); await field.fill('clock'); await wait(410);
  check('message match loaded',await by('[data-i]').isVisible()); await field.fill('delayed'); await wait(65);
  check('stale hit not actionable',!(await by('[data-i]').isVisible())); await snap('pending');
  await field.fill('offline'); await wait(790); await snap('offline');
  check('transport failure is not empty search',(await by('[role=dialog]').innerText()).includes('Could not search'));
  await key('Escape'); check('palette kept the draft',await msg.inputValue()==='Draft before searching');await msg.fill('');
  await click(by('button:has-text("Settings")'));await click(named('Privacy & spend'));
  const cap=p.getByLabel('Cap in dollars per 24 hours'); const save=cap.locator('..').getByRole('button').first();
  for (const input of ['-1','0x10','1e999','Infinity','3.15','0','']) {
    await cap.fill(input); await wait(65); check('cap '+(input||'empty'),(await save.isDisabled())===['-1','0x10','1e999','Infinity'].includes(input));
    if(input==='Infinity') await snap('cap',true); if(input==='') await snap('uncap');
  }
  await key('Escape');await click(by('button[title="Model and effort"]'));await snap('models',true);
  for(const filter of ['Plan','Local','Servers']) {
    const tab=named(filter,'tab');if(await tab.isVisible()) await click(tab);
    const picker=by('.tz-pop:has(input[aria-label="Search models and providers"])');const text=await picker.locator('.scroll-pt-7').innerText();
    check('filter '+filter,await tab.isVisible() && (filter==='Plan' ? !text.includes('Office server') && text.includes('on your plan') : text.includes('Local studio') && text.includes('Office server')===(filter==='Servers')));
    await snap(filter.toLowerCase());
  }
  check('filter does not change model',await p.evaluate(()=>!window.calls.some(([,a])=>a.msg?.op==='model')));
  await click(named('Add model server…')); await p.getByLabel('Server name').fill('Preview');
  const endpoint=p.getByLabel('API base URL'); await endpoint.fill('localhost:8000'); await wait(); await snap('server-url');
  check('reject missing scheme',await named('Add server').isDisabled());
  await endpoint.fill('http://localhost:8000/v1'); check('accept loopback',await named('Add server').isEnabled()); await key('Escape');
  await open('Names for');await snap('answer',true);
  check('table pipeline preserved',await p.locator('.prose-answer tbody tr').first().locator('td').count()===2);
  const wrap=by('button[title="Wrap long lines"]');if(await wrap.isVisible())await click(wrap);await snap('wrap');
  check('wrap prevents horizontal scroll',await by('pre').evaluate(el=>el.scrollWidth<=el.clientWidth+1));
  await click(by('.code-head button:last-child'));check('copy preserves long line',await p.evaluate(()=>window.write.endsWith('signal });')&&!window.write.includes('\n')));
  await p.evaluate(()=>window.refuse=true);await wait(1300);await click(by('.code-head button:last-child'));await snap('copy');
  check('copy failure explained',(await by('body').innerText()).includes('Could not copy'));
  await p.evaluate(()=>window.refuse=false);
  await open('Fix the flaky');await snap('busy',true);const receipt=by('button[title^="The receipt:"]');await click(receipt); await wait(400);await snap('receipt');
  frames[theme]=await receipt.evaluate(el=>new Promise(resolve=>{
    const t=performance.now(), heights=[];
    el.click();setTimeout(()=>el.click(),55);
    function frame(now){
      const body=document.querySelector('.tz-slip-wrap')?.parentElement;
      heights.push([Math.round(now-t),Math.round(body?.getBoundingClientRect().height??0)]);
      if(now-t>360)resolve(heights);else requestAnimationFrame(frame);
    }
    requestAnimationFrame(frame);
  }));
  check('second click reverses close',await receipt.getAttribute('aria-expanded')==='true');await snap('reverse');
  if(await receipt.getAttribute('aria-expanded')==='true')await click(receipt);
  await click(named('Side chat')); await wait(450);const side=by('[data-side] textarea:not([aria-hidden])'); await side.fill('Keep my side question.'); await snap('side');
  await p.setViewportSize({width:1440,height:860});await wait(430);await snap('side-resize');check('side draft after docking',await side.inputValue()==='Keep my side question.');
  await side.fill('Keep my side question.');await click(named('Close the side chat'));await snap('side-close');
  check('warn before closing draft',await named('Keep').isVisible()); if(await named('Keep').isVisible()){await click(named('Keep'));await click(named('Close the side chat'));await click(p.locator('[data-side]').getByText('Close',{exact:true}));}
  await p.setViewportSize({width:1080,height:700});await wait(400);
  const review=by('section[aria-label="Review changes"]');const reOpen=async()=>{await click(p.locator('button:has-text("Review")'));await wait();};await reOpen(); await snap('review',true);
  const viewed=review.getByRole('checkbox').first(),helper=review.getByRole('checkbox').nth(1); await click(helper);await click(viewed);await snap('progress');await key('Escape');await reOpen();
  check('review progress restored',await viewed.getAttribute('aria-checked')==='true');await snap('reopened');
  await key('Escape'); await p.evaluate(()=>window.changed=true);await reOpen();check('a revision clears viewed where the file changed, and there alone',await helper.getAttribute('aria-checked')==='false'&&await viewed.getAttribute('aria-checked')==='true');await click(viewed);
  if(await named('Next unreviewed').isVisible()) await click(named('Next unreviewed'));
  await click(by('[aria-label^="Comment on line"]'));await review.locator('textarea').fill('Use a deterministic timeout');await key('Control+Enter');await snap('comment');
  check('toolbar fits', await review.evaluate(el=>el.firstElementChild.scrollWidth<=el.clientWidth+2));
  await p.evaluate(()=>window.noDiff=true);await click(review.getByText('Branch',{exact:true}));await snap('review-fail'); check('review load failure visible',await named('Retry').isVisible());
  await p.evaluate(()=>window.noDiff=false); if(await named('Retry').isVisible()){ await click(named('Retry'));check('diff recovers',await viewed.isVisible()); }
  await key('Escape');await p.setViewportSize({width:1440,height:900});await wait();
  await click(by('button[data-panel=true]'));await snap('work',true);
  await click(by('#tz-panel-tab-term'));await wait(440); await snap('terminal');
  await click(named('New terminal'));await wait();check('second terminal',await p.locator('[aria-label=Terminals] [role=tab]').count()===2);
  await key('F6');await key('ArrowLeft');await key('Delete');await wait();check('close leaves sibling',await p.locator('[aria-label=Terminals] [role=tab]').count()===1);
  await click(by('#tz-panel-tab-subs'));await wait();await snap('empty-agents');
  await click(by('button[data-panel=true]')); await open('Bump the TLS');await wait(720); await msg.fill('yes please wait');await snap('approval',true);
  check('typing never approves',await p.evaluate(()=>!window.calls.some(([,a])=>a.msg?.op==='answer')));
  await key('Shift+Tab');check('reverse tab enters approval',await p.evaluate(()=>!!document.activeElement.closest('[data-asking]')));
  await p.close();
}
(async()=>{
  if(dest)fs.mkdirSync(dest,{recursive:true});
  const b=require('./tiles.cjs')(await require(process.env.PW||'playwright')[process.env.ENGINE||'chromium'].launch(),check);
  try{for(const theme of ['light','dark']) await run(b,theme)}finally{
    await b.close();const n=results.filter(x=>x[1]).length;
    console.log(n+'/'+results.length,'checks',errors.length,'page errors',Object.keys(audit).length,'audits');
    if(dest)fs.writeFileSync(path.join(dest,'journeys.json'),JSON.stringify({results,errors,audit,frames},null,2));
    if(!before&&(n<results.length||errors.length))process.exitCode=1;
  }
})().catch(e=>{console.error(e);process.exitCode=1});
