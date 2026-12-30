// A WebView2 popup is itself a tab. Match the regular page only among
// tabs whose URL the extension is already allowed to see. Never grant
// permissions or invent a Tab object. Preserve both query API styles.
((extension, target) => {
  if (self !== top || location.protocol !== 'chrome-extension:' ||
      location.hostname !== extension || !globalThis.chrome?.tabs?.query) return;
  const query = chrome.tabs.query.bind(chrome.tabs);
  const digest = async url => {
    const bytes = new TextEncoder().encode(url);
    const data = await crypto.subtle.digest('SHA-256', bytes);
    return Array.from(new Uint8Array(data), b => b.toString(16).padStart(2, '0')).join('');
  };
  chrome.tabs.query = function (filter, callback) {
    if (!filter?.active || filter.currentWindow === false ||
        filter.lastFocusedWindow === false || filter.windowId != null) {
      return query(...arguments);
    }
    const {active, currentWindow, lastFocusedWindow, ...rest} = filter;
    const run = async () => {
      const tabs = await query(rest);
      const visible = tabs.filter(t => t.url && !t.incognito && /^https?:/.test(t.url));
      const ids = await Promise.all(visible.map(t => digest(t.url)));
      const matches = visible.filter((t, i) => ids[i] === target);
      if (matches.length === 1) return matches;
      const native = await query(filter);
      return native.filter(t => !t.url?.startsWith('chrome-extension:'));
    };
    if (typeof callback !== 'function') return run();
    run().then(callback, () => callback([]));
  };
})('__ID__', '__TARGET__');
