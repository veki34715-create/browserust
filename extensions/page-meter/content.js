const meter = document.createElement('div');
meter.setAttribute('aria-hidden', 'true');
meter.style.cssText = 'pointer-events:none;position:fixed;inset:0 auto auto 0;height:3px;background:#ff985e;z-index:2147483647;width:100%;transform-origin:left';
document.documentElement.append(meter);
let pending = false;
function update() {
  const max = document.documentElement.scrollHeight - innerHeight;
  meter.style.transform = 'scaleX(' + (max > 0 ? Math.min(1, Math.max(0,scrollY/max)) : 0) + ')';
  pending = false;
}
function schedule() {
  if (!pending) {
    pending = true;
    requestAnimationFrame(update);
  }
}
update();
addEventListener('scroll', schedule, {passive:true});
addEventListener('resize', schedule);
