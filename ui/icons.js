// Icons from the mockup (mockup.html)
const sv = (s, c, w, body) => `<svg width="${s}" height="${s}" viewBox="0 0 24 24" fill="none" stroke="${c}" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round">${body}</svg>`;
const I = {
  ipad: (c = '#fff', s = 26) => sv(s, c, 1.8, `<rect x="4" y="2.5" width="16" height="19" rx="3"/><path d="M7.5 6.5h9M7.5 10h9M7.5 13.5h5"/><circle cx="12" cy="18.2" r=".9" fill="${c}"/>`),
  map: (c = '#fff', s = 26) => sv(s, c, 1.8, `<path d="M3 6.5l5.5-2.5 7 2.5L21 4v13.5L15.5 20l-7-2.5L3 20z"/><path d="M8.5 4v13.5M15.5 6.5V20"/>`),
  hover: (c = '#fff', s = 26) => sv(s, c, 1.8, `<path d="M3 4.5h14M10 4.5v2.5"/><path d="M6 10.5c0-2 1.8-3.5 4-3.5h2.5c2.2 0 3.5 1.6 3.5 3.5v.5H6z"/><path d="M16 9h5.5M20.5 7.5v3"/><path d="M8 13.5h7"/><ellipse cx="11.5" cy="19.5" rx="6" ry="1.8" stroke-dasharray="2 2"/><path d="M11.5 14.5v2.8M10 16l1.5 1.5L13 16"/>`),
  pylon: (c = '#fff', s = 26) => sv(s, c, 1.8, `<path d="M4 4h16M12 4v3.5"/><rect x="3.5" y="7.5" width="17" height="9" rx="4.5"/><circle cx="8" cy="12" r="1.3"/><circle cx="12" cy="12" r="1.3"/><circle cx="16" cy="12" r="1.3"/><path d="M6 19.5h12"/>`),
  fps: (c = '#fff', s = 26) => sv(s, c, 1.8, `<path d="M4.2 17.5A9 9 0 1 1 19.8 17.5"/><path d="M12 13.5l4.5-4.5"/><circle cx="12" cy="13.8" r="1.6"/><path d="M7 17.5h10"/>`),
  fonts: (c = '#fff', s = 26) => sv(s, c, 1.8, `<path d="M4 19L9.5 5h1L16 19M6.2 14h7.6"/><path d="M17 9h4M19 9v10"/>`),
  hud: (c = '#fff', s = 26) => sv(s, c, 1.8, `<path d="M4 8V5.5A1.5 1.5 0 0 1 5.5 4H8M16 4h2.5A1.5 1.5 0 0 1 20 5.5V8M20 16v2.5a1.5 1.5 0 0 1-1.5 1.5H16M8 20H5.5A1.5 1.5 0 0 1 4 18.5V16"/><circle cx="12" cy="12" r="3.2"/>`),
  home: (c) => sv(18, c, 1.9, `<path d="M3 10.5L12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z"/>`),
  box: (c) => sv(18, c, 1.9, `<path d="M21 8l-9-5-9 5 9 5 9-5zM3 8v8l9 5 9-5V8M12 13v8"/>`),
  upd: (c, s = 18) => sv(s, c, 1.9, `<path d="M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7"/>`),
  heli: (c) => sv(18, c, 1.9, `<path d="M2 5h16M10 5v3"/><path d="M5 13c0-2.8 2.2-5 5-5h2c2.5 0 4 2 4 4.5V14H5z"/><path d="M16 11h6M7 17h9"/>`),
  gear: (c) => sv(18, c, 1.9, `<circle cx="12" cy="12" r="3"/><path d="M12 2v3M12 19v3M4.2 4.2l2.1 2.1M17.7 17.7l2.1 2.1M2 12h3M19 12h3M4.2 19.8l2.1-2.1M17.7 6.3l2.1-2.1"/>`),
  warn: (c) => sv(22, c, 2, `<path d="M10.3 3.9L1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0zM12 9v4M12 17h.01"/>`),
  broom: (c, s = 18) => sv(s, c, 1.9, `<path d="M20 3l-7.5 8"/><path d="M9 9.5l6 5.5-3.5 6H4l1.5-3.5L3.5 16z"/><path d="M8 20.5l1.5-3"/>`),
  dl: (c) => sv(16, c, 2.2, `<path d="M12 3v12M7 10l5 5 5-5M5 21h14"/>`),
  check: (c) => sv(14, c, 2.6, `<path d="M20 6L9 17l-5-5"/>`),
  bigheli: (c) => `<svg width="44" height="30" viewBox="0 0 44 30" fill="none" stroke="${c}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M3 4h30M18 4v4"/><path d="M8 17c0-5 4-9 9-9h3c4.5 0 7 3.5 7 8v2H8z"/><path d="M27 13h12M38 9v8M13 23h14M15 18v5M24 18v5"/></svg>`,
};
const G = {
  ipad: 'linear-gradient(135deg,#3B82F6,#6366F1)', map: 'linear-gradient(135deg,#10B981,#0EA5A4)',
  hover: 'linear-gradient(135deg,#F59E0B,#F97316)', pylon: 'linear-gradient(135deg,#EF4444,#DB2777)',
  fps: 'linear-gradient(135deg,#8B5CF6,#A855F7)', fonts: 'linear-gradient(135deg,#06B6D4,#3B82F6)',
  hud: 'linear-gradient(135deg,#06B6D4,#3B82F6)',
};
