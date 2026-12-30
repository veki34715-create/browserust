// Playwright fixtures. Every request is fulfilled in memory, including player responses.
const {chromium} = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
const source = require('node:fs').readFileSync('src/blocker/layout.js','utf8');
const assert = require('node:assert/strict');
const run = '(' + source + ')(null)';
const finish = '(' + source + ')(".late-ad{display:none!important}")';
const stop = () => document.dispatchEvent(new Event('browserust-filter-stop'));
const metadata = {
  videoDetails:{title:'Normal video'}, streamingData:{formats:[{url:'media'}]},
  captions:{track:'cc'}, playerAds:[{ad:1}], adPlacements:[{ad:2}], adSlots:[{ad:3}],
  adBreakHeartbeatParams:'ad'
};
const clean = {videoDetails:metadata.videoDetails,streamingData:metadata.streamingData,captions:metadata.captions};
(async()=>{
  const browser = await chromium.launch({executablePath:process.env.CHROMIUM_PATH});
  try {
    for (const host of ['www.youtube.com','m.youtube.com','www.youtube-nocookie.com',
                         'youtube.com.example.org','example.org','www.reddit.com','www.google.com']) {
      const yt = host.endsWith('youtube.com') || host.endsWith('youtube-nocookie.com');
      const page = await browser.newPage();
      const errors = [];
      page.on('pageerror', e => errors.push(e.message));
      await page.route('**/*', route => {
        if (route.request().url().includes('/youtubei/'))
          return route.fulfill({contentType:'application/json',body:JSON.stringify(metadata)});
        return route.fulfill({contentType:'text/html',body:
          '<!doctype html><script>window.skips=0;window.ytInitialPlayerResponse='+JSON.stringify(metadata)+'</script>'+
          '<div class="ad-slot">ad</div><ytd-ad-slot-renderer>promo</ytd-ad-slot-renderer>'+
          '<shreddit-ad-post>promotion</shreddit-ad-post><div id="tads">search ad</div>'+
          '<article class="advice">No ads in this guide</article><button id="outside" class="ytp-skip-ad-button" onclick="window.skips+=99">Outside</button>'});
      });
      // Simulate content-loading and load-complete events, including duplicated events.
      await page.addInitScript({content:'window.originalJson=Response.prototype.json;'+run});
      await page.goto('https://'+host+'/watch');
      await page.evaluate(finish);
      await page.evaluate(finish);
      assert.deepEqual(await page.evaluate(()=>window.ytInitialPlayerResponse),yt?clean:metadata);
      assert.deepEqual(await page.evaluate(()=>fetch('/youtubei/v1/player?key=test').then(r=>r.json())),yt?clean:metadata);
      assert.deepEqual(await page.evaluate(()=>fetch('/youtubei/v1/player').then(r=>r.text()).then(JSON.parse)),yt?clean:metadata);
      assert.deepEqual(await page.evaluate(()=>fetch('/youtubei/v1/other').then(r=>r.json())),metadata);
      assert.equal(await page.locator('.ad-slot').isVisible(),false);
      assert.equal(await page.locator('ytd-ad-slot-renderer').isVisible(),!yt);
      assert.equal(await page.locator('shreddit-ad-post').isVisible(),host!=='www.reddit.com');
      assert.equal(await page.locator('#tads').isVisible(),host!=='www.google.com');
      assert.equal(await page.locator('article').isVisible(),true);
      await page.evaluate(()=>{
        document.body.insertAdjacentHTML('beforeend','<div class="late-ad">Late</div>'+
          '<div id="movie_player"><video></video><button hidden class="ytp-skip-ad-button" onclick="window.skips+=99">Hidden</button>'+
          '<button disabled class="ytp-ad-skip-button-modern" onclick="window.skips++">Skip</button></div>');
        document.querySelector('video').playbackRate = 1.25;
      });
      assert.equal(await page.locator('.late-ad').isVisible(),false);
      await page.evaluate(()=>document.querySelector('#movie_player').className='ad-showing');
      await page.waitForTimeout(70);
      assert.equal(await page.evaluate(()=>window.skips),0);
      await page.evaluate(()=>document.querySelector('button[disabled]').disabled=false);
      if (yt) await page.waitForFunction(()=>window.skips===1,null,{timeout:2000});
      await page.waitForTimeout(70);
      assert.equal(await page.evaluate(()=>window.skips),yt?1:0);
      assert.deepEqual(await page.evaluate(()=>{
        const video = document.querySelector('video');
        return [video.currentTime,video.muted,video.playbackRate];
      }),[0,false,1.25]);
      await page.evaluate(()=>document.querySelector('#movie_player').outerHTML=
        '<div id="movie_player" class="ad-interrupting"><button class="ytp-skip-ad-button" onclick="window.skips++">Skip</button></div>');
      if (yt) await page.waitForFunction(()=>window.skips===2,null,{timeout:2000});
      // During ordinary playback controls can change every frame. Verify
      // that the cheap class-only observer still handles a later ad and move.
      await page.evaluate(()=>{
        const p = document.getElementById('movie_player');
        p.className = 'playing-mode';
        const destination = document.body.appendChild(document.createElement('section'));
        destination.append(p);
        p.querySelector('button').remove();
      });
      await page.waitForTimeout(70);
      await page.evaluate(()=>{
        const p = document.getElementById('movie_player');
        p.insertAdjacentHTML('beforeend','<button inert class="ytp-skip-ad-button" onclick="window.skips++">Skip</button>');
        p.className = 'ad-showing';
      });
      await page.waitForTimeout(70);
      assert.equal(await page.evaluate(()=>window.skips),yt?2:0);
      await page.evaluate(()=>document.querySelector('#movie_player button').removeAttribute('inert'));
      if (yt) await page.waitForFunction(()=>window.skips===3,null,{timeout:2000});
      await page.evaluate(stop);
      assert.equal(await page.evaluate(()=>Response.prototype.json===window.originalJson),true);
      assert.deepEqual(await page.evaluate(()=>fetch('/youtubei/v1/player').then(r=>r.json())),metadata);
      assert.equal(await page.locator('.ad-slot').isVisible(),true);
      assert.equal(await page.locator('.late-ad').isVisible(),true);
      assert.equal(await page.evaluate(()=>window.skips),yt?3:0);
      assert.deepEqual(errors,[]);
      console.log('passed',host);
      await page.close();
    }
  } finally { await browser.close(); }
})().catch(err=>{console.error(err); process.exitCode=1;});
