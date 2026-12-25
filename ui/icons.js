// Icons from the mockup (mockup.html)
const sv = (s, c, w, body) => `<svg width="${s}" height="${s}" viewBox="0 0 24 24" fill="none" stroke="${c}" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round">${body}</svg>`;
const I = {
  hover: (c = '#fff', s = 26) => sv(s, c, 1.8, `<path d="M3 4.5h14M10 4.5v2.5"/><path d="M6 10.5c0-2 1.8-3.5 4-3.5h2.5c2.2 0 3.5 1.6 3.5 3.5v.5H6z"/><path d="M16 9h5.5M20.5 7.5v3"/><path d="M8 13.5h7"/><ellipse cx="11.5" cy="19.5" rx="6" ry="1.8" stroke-dasharray="2 2"/><path d="M11.5 14.5v2.8M10 16l1.5 1.5L13 16"/>`),
  pylon: (c = '#fff', s = 26) => sv(s, c, 1.8, `<path d="M4 4h16M12 4v3.5"/><rect x="3.5" y="7.5" width="17" height="9" rx="4.5"/><circle cx="8" cy="12" r="1.3"/><circle cx="12" cy="12" r="1.3"/><circle cx="16" cy="12" r="1.3"/><path d="M6 19.5h12"/>`),
  fps: (c = '#fff', s = 26) => sv(s, c, 1.8, `<path d="M4.2 17.5A9 9 0 1 1 19.8 17.5"/><path d="M12 13.5l4.5-4.5"/><circle cx="12" cy="13.8" r="1.6"/><path d="M7 17.5h10"/>`),
  fonts: (c = '#fff', s = 26) => sv(s, c, 1.8, `<path d="M4 19L9.5 5h1L16 19M6.2 14h7.6"/><path d="M17 9h4M19 9v10"/>`),
  hud: (c = '#fff', s = 26) => sv(s, c, 1.8, `<path d="M4 8V5.5A1.5 1.5 0 0 1 5.5 4H8M16 4h2.5A1.5 1.5 0 0 1 20 5.5V8M20 16v2.5a1.5 1.5 0 0 1-1.5 1.5H16M8 20H5.5A1.5 1.5 0 0 1 4 18.5V16"/><circle cx="12" cy="12" r="3.2"/>`),
  home: (c) => sv(18, c, 1.9, `<path d="M3 10.5L12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z"/>`),
  box: (c) => sv(18, c, 1.9, `<path d="M21 8l-9-5-9 5 9 5 9-5zM3 8v8l9 5 9-5V8M12 13v8"/>`),
  upd: (c, s = 18) => sv(s, c, 1.9, `<path d="M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7"/>`),
  gear: (c) => sv(18, c, 1.8, `<path d="M10.1 5.2L10.3 2.2L13.7 2.2L13.9 5.2L15.5 5.8L17.7 3.9L20.1 6.3L18.2 8.5L18.8 10.1L21.8 10.3L21.8 13.7L18.8 13.9L18.2 15.5L20.1 17.7L17.7 20.1L15.5 18.2L13.9 18.8L13.7 21.8L10.3 21.8L10.1 18.8L8.5 18.2L6.3 20.1L3.9 17.7L5.8 15.5L5.2 13.9L2.2 13.7L2.2 10.3L5.2 10.1L5.8 8.5L3.9 6.3L6.3 3.9L8.5 5.8Z"/><circle cx="12" cy="12" r="3"/>`),
  warn: (c) => sv(22, c, 2, `<path d="M10.3 3.9L1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0zM12 9v4M12 17h.01"/>`),
  broom: (c, s = 18) => sv(s, c, 1.9, `<path d="M20 3l-7.5 8"/><path d="M9 9.5l6 5.5-3.5 6H4l1.5-3.5L3.5 16z"/><path d="M8 20.5l1.5-3"/>`),
  dl: (c) => sv(16, c, 2.2, `<path d="M12 3v12M7 10l5 5 5-5M5 21h14"/>`),
  check: (c) => sv(14, c, 2.6, `<path d="M20 6L9 17l-5-5"/>`),
};
// Mod icons: white drawing with one live detail. The classes are moved by the hover animations in style.css.
const pic = (s, body) => `<svg class="pic" width="${s}" height="${s}" viewBox="0 0 64 64" fill="none" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`;
// MiG-29 from above, nose up
const MIG = 'M32 3L32.5 8.2C33.2 9.6 33.6 12 33.8 17C34.2 20.6 35.2 23.8 37.3 32.6L49.4 44.2C50 45 50.3 46.4 50.3 48.6H48.5L38 47L38.2 50.4L44.4 55.2L43.4 59.8L37.6 56L37.2 58.8H33.4L32.8 56.4H31.2L30.6 58.8H26.8L26.4 56L20.6 59.8L19.6 55.2L25.8 50.4L26 47L15.5 48.6H13.7C13.7 46.4 14 45 14.6 44.2L26.7 32.6C28.8 23.8 29.8 20.6 30.2 17C30.4 12 30.8 9.6 31.5 8.2Z';
const BULBS = [[15, 45.4], [20.6, 39.4], [26.2, 33.4], [28.7, 24], [35.3, 24], [37.8, 33.4], [43.4, 39.4], [49, 45.4], [38, 53], [26, 53], [32, 45], [32, 34]];
const BULB_COL = ['#FF4D4D', '#FFC21A', '#22C55E', '#2F8BFF', '#E545E0'];
Object.assign(I, {
  mig: (c = '#fff', s = 18) => pic(s, `<path d="${MIG}" fill="${c}"/>`),
  any: (c = '#fff', s = 18) => pic(s, `<path d="${MIG}" fill="${c}" transform="translate(-6 -2) scale(.72)"/><path d="${MIG}" fill="${c}" opacity=".6" transform="translate(23 17) scale(.72)"/>`),
  ipad: (c = '#fff', s = 26) => pic(s, `<g class="a-tab"><rect x="4" y="12" width="56" height="41" rx="7.5" fill="${c}"/><rect x="8.6" y="16.6" width="46.8" height="31.8" rx="3.6" fill="#17307E"/>
    <path class="a-route" pathLength="100" d="M15.5 40.5L25.5 29.5L35 35.5L44 25" stroke="#fff" stroke-width="3"/><circle cx="15.5" cy="40.5" r="3" fill="#fff"/><path class="a-dart" d="M51.4 19L48.4 30.6L44.4 26.4L39.4 24.4Z" fill="#FFB52E"/></g>`),
  map: (c = '#fff', s = 26) => pic(s, `<path d="M6 19.5L21.5 13V48.5L6 55Z" fill="${c}"/><path d="M24 13L40 19.5V55L24 48.5Z" fill="${c}" opacity=".68"/><path d="M42.5 19.5L58 13V48.5L42.5 55Z" fill="${c}"/>
    <g class="a-pin"><path d="M35.5 43.5C35.5 43.5 23.5 32 23.5 22.6a12 12 0 0 1 24 0C47.5 32 35.5 43.5 35.5 43.5Z" fill="#FF5533" stroke="${c}" stroke-width="2.6"/><circle cx="35.5" cy="22.4" r="4.4" fill="${c}"/></g>`),
  nvg: (c = '#fff', s = 26) => pic(s, `<g class="a-gog"><path d="M3.5 23.5C11 20.5 21.5 20.5 28 23.5H36C42.5 20.5 53 20.5 60.5 23.5" stroke="${c}" stroke-width="4.4"/>
    <g class="a-lens" fill="#06323F" stroke="${c}" stroke-width="3"><path d="M6.5 26.5C13 24 21.5 24.2 28.2 27C29.4 36 26.8 46.5 18.2 46.5C10.2 46.5 6 36.5 6.5 26.5Z"/><path d="M57.5 26.5C51 24 42.5 24.2 35.8 27C34.6 36 37.2 46.5 45.8 46.5C53.8 46.5 58 36.5 57.5 26.5Z"/></g>
    <path class="a-glint" d="M12.5 38L20 29.5M42 38L49.5 29.5" stroke="#8FFBFF" stroke-width="3.4"/></g>`),
  lights: (c = '#fff', s = 26) => pic(s, `<path d="${MIG}" fill="${c}"/><g class="a-bulbs">${BULBS.map(([x, y], i) => `<circle cx="${x}" cy="${y}" r="2.7" fill="${BULB_COL[i % 5]}" style="animation-delay:${(i % 4) * -0.2}s"/>`).join('')}</g>`),
  drone: (c = '#fff', s = 26) => pic(s, `<g class="a-fly"><path class="a-flame" d="M28.8 53H35.2L32 63Z" fill="#FFC21A"/><path d="M32 3C34.4 6 35.6 10 35.8 15L55.5 43V50L37 48.5L36 52.5H28L27 48.5L8.5 50V43L28.2 15C28.4 10 29.6 6 32 3Z" fill="${c}"/><path d="M8.5 39.5V54M55.5 39.5V54" stroke="${c}" stroke-width="3.6"/></g>`),
  left: (c, s = 18) => sv(s, c, 2.2, '<path d="M15 5l-7 7 7 7"/>'),
  right: (c, s = 18) => sv(s, c, 2.2, '<path d="M9 5l7 7-7 7"/>'),
  cross: (c, s = 20) => sv(s, c, 2.2, '<path d="M6 6l12 12M18 6L6 18"/>'),
  grid: (c) => sv(18, c, 1.9, '<rect x="3.5" y="3.5" width="7" height="7" rx="2"/><rect x="13.5" y="3.5" width="7" height="7" rx="2"/><rect x="3.5" y="13.5" width="7" height="7" rx="2"/><rect x="13.5" y="13.5" width="7" height="7" rx="2"/>'),
});
// Every type of mod has its own two colours: the icon, the card and the mod page are tinted with them.
const C = {
  ipad: ['#4A90FF', '#5B5BF0'], map: ['#2FD18B', '#0E9F8E'], nvg: ['#2CD5F2', '#1583C9'], lights: ['#A66BFF', '#D946C8'], drone: ['#FF6B5E', '#D92B5E'],
  hover: ['#F59E0B', '#F97316'], pylon: ['#EF4444', '#DB2777'], fps: ['#8B5CF6', '#A855F7'], fonts: ['#06B6D4', '#3B82F6'], hud: ['#06B6D4', '#3B82F6'],
};
