// Light New Year snow over every screen, December and January only.
// Every flake is a tiny picture that the graphics card moves by itself: no script runs while it snows.
(() => {
  const month = new Date().getMonth();
  if ((month !== 11 && month !== 0) || matchMedia('(prefers-reduced-motion: reduce)').matches) return;
  const box = document.createElement('div');
  box.className = 'snow';
  box.setAttribute('aria-hidden', 'true');
  box.innerHTML = Array.from({ length: 44 }, () => {
    const near = Math.random(), sec = 48 - near * 26, d = 1.8 + near * 3.4; // near flakes are bigger and faster
    return `<i style="left:${(Math.random() * 100).toFixed(1)}%;width:${d.toFixed(1)}px;height:${d.toFixed(1)}px;opacity:${(0.2 + near * 0.35).toFixed(2)};--x:${Math.round(Math.random() * 90 - 45)}px;animation-duration:${sec.toFixed(1)}s;animation-delay:-${(Math.random() * sec).toFixed(1)}s"></i>`;
  }).join('');
  document.body.append(box);
  // another window is in front (DCS, for example): the snow and the lights stand still and take nothing from the graphics card
  const away = (on) => document.body.classList.toggle('away', on);
  addEventListener('blur', () => away(true));
  addEventListener('focus', () => away(false));
  addEventListener('pointermove', () => { if (document.body.classList.contains('away')) away(false); }, { passive: true });
})();
