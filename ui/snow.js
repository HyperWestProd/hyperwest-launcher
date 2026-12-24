// Light New Year snow over every screen, December and January only.
(() => {
  const month = new Date().getMonth();
  if ((month !== 11 && month !== 0) || matchMedia('(prefers-reduced-motion: reduce)').matches) return;
  const cv = document.createElement('canvas');
  cv.className = 'snow';
  cv.setAttribute('aria-hidden', 'true');
  document.body.appendChild(cv);
  const cx = cv.getContext('2d');
  let w, h, flakes = [], last = 0;

  const flake = (y) => {
    const near = Math.random(); // 0 = far and small, 1 = near and big
    return { x: Math.random() * w, y, r: 0.8 + near * 1.8, v: 14 + near * 26, a: 0.18 + near * 0.37, sway: 6 + Math.random() * 12, t: Math.random() * 6.28 };
  };
  function resize() {
    const k = devicePixelRatio || 1;
    w = innerWidth; h = innerHeight;
    cv.width = w * k; cv.height = h * k;
    cx.setTransform(k, 0, 0, k, 0, 0);
    flakes = Array.from({ length: Math.min(90, Math.round((w * h) / 16000)) }, () => flake(Math.random() * h));
  }
  // about 30 frames a second is enough; the browser stops this while the window is hidden
  function draw(now) {
    requestAnimationFrame(draw);
    if (now - last < 32) return;
    const dt = Math.min(0.1, (now - last) / 1000);
    last = now;
    cx.clearRect(0, 0, w, h);
    cx.fillStyle = '#fff';
    flakes.forEach((f, i) => {
      f.y += f.v * dt; f.t += dt * 0.8;
      if (f.y > h + 4) f = flakes[i] = flake(-4);
      cx.globalAlpha = f.a;
      cx.beginPath();
      cx.arc(f.x + Math.sin(f.t) * f.sway, f.y, f.r, 0, 6.29);
      cx.fill();
    });
  }
  addEventListener('resize', resize);
  resize();
  requestAnimationFrame(draw);
})();
