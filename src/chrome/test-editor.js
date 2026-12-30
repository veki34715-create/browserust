// Used only with the signed Cookie Editor in an isolated --smoke-test profile.
(() => {
  const iframe = document.querySelector('iframe');
  const doc = iframe?.contentDocument;
  const ui = doc?.body?.shadowRoot;
  const button = ui?.querySelector('#__btn-cset');
  if (document.readyState !== 'complete' || !button || !ui.querySelector('.__tree') ||
      !Array.from(ui.querySelectorAll('dt')).some(row => row.domain === 'news.localhost')) return false;
  const field = id => ui.querySelector('#__c' + id);
  field('domain').value = 'news.localhost';
  field('name').value = 'test_regular';
  field('path').value = '/';
  field('val').value = 'edited';
  field('store').value = '0';
  field('session').checked = true;
  field('hostonly').checked = true;
  field('httponly').checked = false;
  field('secure').checked = false;
  field('samesite').value = 'lax';
  button.scrollIntoView({block:'center', inline:'center', behavior:'instant'});
  const rect = button.getBoundingClientRect();
  const outer = iframe.getBoundingClientRect();
  const px = rect.x + rect.width/2, py = rect.y + rect.height/2;
  const x = outer.x + iframe.clientLeft + px, y = outer.y + iframe.clientTop + py;
  if (document.elementFromPoint(x,y) !== iframe || ui.elementFromPoint(px,py) !== button) return false;
  const key = [x,y].map(Math.round);
  if (window.__testButton?.join() !== key.join()) {
    window.__testButton = key;
    window.__testReady = performance.now() + 500;
    return false;
  }
  return performance.now() >= window.__testReady ? key : false;
})()
