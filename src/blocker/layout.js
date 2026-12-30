(extra) => {
  if (!/^https?:$/.test(location.protocol)) return;
  const key = Symbol.for('browserust.filter');
  if (document[key]) {
    if (extra !== null) document[key](extra);
    return;
  }
  const host = location.hostname.toLowerCase().replace(/\.$/, '');
  const site = base => host === base || host.endsWith('.' + base);
  const youtube = site('youtube.com') || site('youtube-nocookie.com');
  const common = [
    'ins.adsbygoogle','[data-ad-slot]','[data-ad-client^="ca-pub-"]',
    '[id^="div-gpt-ad-"]','[id^="google_ads_iframe_"]','[id^="google_ads_frame"]',
    '[id^="taboola-"]','[data-google-query-id][id*="ad"]',
    'iframe[src*="doubleclick.net/"]','iframe[src*="googlesyndication.com/"]',
    'iframe[src*="/adserver/"]','iframe[title="Advertisement"]',
    '.ad-slot','.ad-banner','.ad-container','.advertisement','.sponsored-ad',
    '.ad-placement','.ad-leaderboard','.ad-unit','.dfp-ad','.taboola-ad',
    '.OUTBRAIN','#ad-banner','#ad-container','.advertising-banner','.adsbygoogle',
    '.ad-wrapper','.ad-box','.adblock-container[data-ad-unit]','.ad-placeholder',
    '.ad-panel','.ad-rectangle','.ad-sidebar','.ad-skyscraper','.ad-label',
    '[data-ad-unit]','[data-ad-unit-id]','[data-advertisement-id]','[data-ad-position]'
  ];
  if (youtube) common.push(
    'ytd-ad-slot-renderer','ytd-promoted-sparkles-web-renderer','ytd-promoted-video-renderer',
    'ytd-display-ad-renderer','ytd-in-feed-ad-layout-renderer','ytd-companion-slot-renderer',
    'ytd-banner-promo-renderer','ytd-video-masthead-ad-v3-renderer','ytd-engagement-panel-section-list-renderer[target-id="engagement-panel-ads"]',
    'ytm-promoted-sparkles-web-renderer','ytm-ad-slot-renderer','ytm-companion-ad-renderer',
    '#player-ads','#masthead-ad','#panels #ads','.ytp-ad-overlay-container',
    '.ytp-ad-image-overlay','.ytp-ad-survey','.ytp-ad-player-overlay-flyout-cta'
  );
  common.push(
    'amp-ad','amp-embed[type="taboola"]','ad-slot','dfp-ad','[data-ad-zone]',
    '[data-advert-slot]','[data-ad-manager-id]','[data-advertising-id]',
    '[data-ad-server]','[data-adunit]','[data-ad-unit-path]','.gpt-ad',
    'iframe[title="Ad"][id^="google"]','[id^="adfox_"]','[id^="yandex_rtb_"]',
    '.mgid-widget','[data-type="_mgwidget"]','.trc_rbox_container','[data-ad-status="filled"]'
  );
  if (site('reddit.com')) common.push('shreddit-ad-post','shreddit-comments-page-ad',
    'shreddit-dynamic-ad-link','[data-promoted="true"]','[data-testid="promoted-post"]');
  if (site('bing.com')) common.push('#b_results > .b_ad','.b_adTop','.b_adBottom');
  if (/^(www\.)?google\.(?:[a-z]{2,3}|(?:com|co)\.[a-z]{2})$/.test(host))
    common.push('#tads','#tadsb','#bottomads','#taw [data-text-ad]','.commercial-unit-desktop-top');
  if (youtube) common.push('ytm-promoted-video-renderer','ytm-promoted-sparkles-text-search-renderer',
    'ytd-search-pyv-renderer','ytd-promoted-sparkles-text-search-renderer',
    'ytd-ad-inline-playlist-entry-renderer','ytd-action-companion-ad-renderer',
    'ytm-companion-slot','ytm-ad-slot-renderer','ytm-display-ad-renderer',
    '.ytp-ad-overlay-slot','.ytp-ad-companion-slot','.ytp-ad-image-overlay',
    'yt-in-feed-ad-layout-renderer','yt-ad-slot-view-model','ytd-statement-banner-renderer[is-ad]');
  const base = common.join(',') + '{display:none!important}\n';
  const cleanup = [];
  let sheet, style;
  const apply = css => {
    try {
      if (!sheet) {
        sheet = new CSSStyleSheet();
        document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
      }
      sheet.replaceSync(base + (css || ''));
    } catch {
      if (!style) style = document.createElement('style');
      style.textContent = base + (css || '');
      if (!style.isConnected) (document.head || document.documentElement)?.append(style);
    }
  };
  document[key] = apply;
  apply(extra);
  document.addEventListener('browserust-filter-stop', () => {
    delete document[key];
    for (const stop of cleanup) stop();
    style?.remove();
    if (sheet && document.adoptedStyleSheets?.includes(sheet))
      document.adoptedStyleSheets = document.adoptedStyleSheets.filter(s => s !== sheet);
  }, {once:true});
  if (!youtube) return;

  // Remove only advertising fields on a player response. Do not edit the
  // streams, seek the video, mute the tab, or change the user's playback rate.
  let active = true;
  const clean = data => {
    if (!active || !data || typeof data !== 'object') return false;
    const player = data.playerResponse || data;
    if (!player.videoDetails && !player.streamingData && !player.playabilityStatus) return false;
    let changed = false;
    for (const field of ['adPlacements','playerAds','adSlots','adBreakHeartbeatParams']) {
      if (Object.hasOwn(player,field) && Reflect.deleteProperty(player,field)) changed = true;
    }
    return changed;
  };
  const initial = 'ytInitialPlayerResponse';
  const descriptor = Object.getOwnPropertyDescriptor(window, initial);
  if (!descriptor || (descriptor.configurable && descriptor.writable)) {
    let value = window[initial];
    clean(value);
    const get = () => value;
    Object.defineProperty(window,initial,{
      get, set(next) { clean(next); value = next; },
      configurable:true, enumerable:descriptor?.enumerable ?? true
    });
    cleanup.push(() => {
      active = false;
      if (Object.getOwnPropertyDescriptor(window,initial)?.get !== get) return;
      if (!descriptor && value === undefined) delete window[initial];
      else Object.defineProperty(window, initial, {configurable:true, writable:true,
        enumerable:descriptor?.enumerable ?? true, value});
    });
  } else {
    clean(window[initial]);
    cleanup.push(() => { active = false; });
  }

  // Player loads made by YouTube's single-page navigation. Leave all other
  // responses, including media, account data and captions, untouched.
  const isPlayer = /^https:\/\/(?:[a-z0-9-]+\.)*youtube(?:-nocookie)?\.com\/youtubei\/v1\/(?:player|reel\/reel_item_watch)\/?(?:\?|$)/i;
  for (const type of ['json','text']) {
    const original = Response.prototype[type];
    const read = function(...args) {
      const result = original.apply(this,args);
      if (!active || !this.ok || !isPlayer.test(this.url)) return result;
      return result.then(data => {
        if (type === 'json') clean(data);
        else if (active && /"(adPlacements|playerAds|adSlots|adBreakHeartbeatParams)"\s*:/.test(data)) {
          try {
            const prefix = data.match(/^\)\]\}'\s*/)?.[0] || '';
            const parsed = JSON.parse(data.slice(prefix.length));
            if (clean(parsed)) return prefix + JSON.stringify(parsed);
          } catch { /* Leave unrecognized responses intact. */ }
        }
        return data;
      });
    };
    Response.prototype[type] = read;
    cleanup.push(() => { if (Response.prototype[type] === read) Response.prototype[type] = original; });
  }

  const ad = '.ad-showing,.ad-interrupting';
  const skips = ['button.ytp-skip-ad-button','button.ytp-ad-skip-button-modern',
    'button.ytp-ad-skip-button','.ytp-ad-skip-button-container button',
    'button.ytm-ad-skip-button','button.ytp-ad-skip-button-slot'].join(',');
  let player, frame = 0, last, watchingAd = false, moved = false;
  const check = () => {
    frame = 0;
    const next = document.getElementById('movie_player') || document.querySelector('.html5-video-player');
    const showing = !!next?.matches(ad);
    // Follow removals and reparenting without watching every new thumbnail,
    // comment or progress animation on the rest of the page.
    if (player !== next || moved) {
      moved = false;
      discovery.disconnect();
      if (next) {
        for (let n = next.parentNode; n; n = n.parentNode) discovery.observe(n, {childList:true});
      } else {
        discovery.observe(document, {subtree:true, childList:true});
      }
    }
    if (player !== next || watchingAd !== showing) {
      observer.disconnect();
      last = null;
      player = next;
      watchingAd = showing;
      // During ordinary playback only the player's own class matters. Watch
      // the controls while an ad is actually present, including late buttons.
      if (player) observer.observe(player, showing ? {
        childList:true, subtree:true, attributes:true,
        attributeFilter:['class','style','hidden','disabled','aria-disabled','aria-hidden','inert']
      } : {attributes:true, attributeFilter:['class']});
    }
    if (!showing) return;
    for (const button of player.querySelectorAll(skips)) {
      if (button.disabled || button.closest('[aria-disabled="true"],[aria-hidden="true"],[hidden],[inert]') ||
          !button.getClientRects().length || getComputedStyle(button).visibility !== 'visible' ||
          button.checkVisibility?.({opacityProperty:true,visibilityProperty:true}) === false) continue;
      if (last !== button) {
        last = button;
        button.click();
      }
      return;
    }
    last = null;
  };
  const schedule = () => { if (!frame) frame = requestAnimationFrame(check); };
  const observer = new MutationObserver(schedule);
  const discovery = new MutationObserver(() => {
    moved = !!player;
    schedule();
  });
  const transitioning = e => { if (watchingAd && player.contains(e.target)) schedule(); };
  document.addEventListener('transitionend', transitioning, true);
  const events = ['yt-navigate-finish','yt-player-updated','yt-page-data-updated','playing','loadedmetadata'];
  events.forEach(e=>document.addEventListener(e,schedule,true));
  cleanup.push(() => {
    observer.disconnect();
    discovery.disconnect();
    cancelAnimationFrame(frame);
    document.removeEventListener('transitionend', transitioning, true);
    events.forEach(e=>document.removeEventListener(e,schedule,true));
  });
  check();
}
