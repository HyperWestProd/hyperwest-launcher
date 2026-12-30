// HyperWest mods proxy: serves catalog and mod archives from the private hyperwest-mods repo.
const REPO = 'HyperWestProd/hyperwest-mods';
const gh = (env, url, accept, redirect) => fetch(url, { redirect: redirect || 'follow', headers: {
  Authorization: `Bearer ${env.GH_TOKEN}`, Accept: accept || 'application/vnd.github+json', 'User-Agent': 'hyperwest-proxy' } });

async function asset(env, tag, name) {
  const r = await gh(env, `https://api.github.com/repos/${REPO}/releases/tags/${encodeURIComponent(tag)}`);
  if (!r.ok) return null;
  const a = (await r.json()).assets.find((x) => x.name === name);
  if (!a) return null;
  return gh(env, a.url, 'application/octet-stream', 'manual');
}

// Access code and the video that shows it: ACCESS.txt in the private mods repo, lines "code: ..." and "video: ...".
// Editing that file is enough, no deploy needed. HW_PASSWORD (secret) is used only when the file has no code.
let cached = { at: 0, code: '', video: '' };
const norm = (s) => String(s || '').trim().toUpperCase();

export function parseAccess(text, fallback) {
  const line = (k) => ((text || '').match(new RegExp(`^\\s*${k}\\s*:[ \\t]*(.*)$`, 'im')) || [])[1] || '';
  // short youtu.be form: always the same shape, whatever kind of link was pasted
  const id = (line('video').match(/(?:youtu\.be\/|[?&]v=|\/shorts\/|\/live\/)([\w-]{11})/) || [])[1];
  return { code: norm(line('code')) || norm(fallback), video: id ? `https://youtu.be/${id}` : '' };
}

async function access(env) {
  if (Date.now() - cached.at < 30000) return cached;
  const r = await gh(env, `https://api.github.com/repos/${REPO}/contents/ACCESS.txt`, 'application/vnd.github.raw+json');
  if (r.ok) cached = { at: Date.now(), ...parseAccess(await r.text(), env.HW_PASSWORD) };
  else if (r.status === 404 || !cached.at) cached = { at: r.status === 404 ? Date.now() : 0, ...parseAccess('', env.HW_PASSWORD) };
  return cached; // on a GitHub hiccup: the last known code
}

// How many times the launcher installer and every mod (all its versions together) were downloaded, as GitHub counts it.
const LAUNCHER = 'HyperWestProd/hyperwest-launcher';
let counted = { at: 0, body: null };

export function countMods(releases) {
  const mods = {};
  for (const r of releases) {
    const cut = r.tag_name.lastIndexOf('-v'); // <mod id>-v<version>
    if (cut < 1) continue;
    const n = r.assets.filter((a) => a.name.endsWith('.zip')).reduce((s, a) => s + a.download_count, 0);
    const id = r.tag_name.slice(0, cut);
    mods[id] = (mods[id] || 0) + n;
  }
  return mods;
}

async function stats(env) {
  if (Date.now() - counted.at < 300000) return counted.body;
  const releases = [];
  for (let page = 1; page <= 5; page++) {
    const r = await gh(env, `https://api.github.com/repos/${REPO}/releases?per_page=100&page=${page}`);
    if (!r.ok) return counted.body; // the last known numbers
    const part = await r.json();
    releases.push(...part);
    if (part.length < 100) break;
  }
  // a new launcher release starts its counter from zero: the build keeps the sum of the earlier ones in downloads.json
  let launcher = null;
  const l = await gh(env, `https://api.github.com/repos/${LAUNCHER}/releases/tags/dev-build`);
  if (l.ok) {
    const assets = (await l.json()).assets;
    const before = assets.find((a) => a.name === 'downloads.json');
    const old = before ? await fetch(before.browser_download_url, { headers: { 'User-Agent': 'hyperwest-proxy' } }) : null;
    const now = assets.find((a) => a.name === 'HyperWestLauncher-Setup.exe');
    if (now && (!old || old.ok)) launcher = now.download_count + (old ? (await old.json()).setup || 0 : 0);
  }
  counted = { at: Date.now(), body: { launcher: launcher ?? (counted.body && counted.body.launcher), mods: countMods(releases) } };
  return counted.body;
}

export default {
  async fetch(req, env) {
    const u = new URL(req.url);
    if (req.method !== 'GET') return new Response('', { status: 405 });
    const acc = await access(env);
    // public: only where to find the code, never the code itself
    if (u.pathname === '/access') return Response.json({ video: acc.video }, { headers: { 'Cache-Control': 'no-store' } });
    if (!acc.code) return new Response('access code is not set', { status: 503 });
    if (norm(req.headers.get('X-HW-Key')) !== acc.code) {
      await new Promise((r) => setTimeout(r, 2000)); // slow down password guessing
      return new Response('password required', { status: 401 });
    }
    if (u.pathname === '/auth') return new Response('ok');
    if (u.pathname === '/stats') {
      const s = await stats(env);
      return s ? Response.json(s, { headers: { 'Cache-Control': 'no-store' } }) : new Response('stats unavailable', { status: 502 });
    }
    if (u.pathname === '/catalog.json') {
      // Straight from GitHub, like the mods: in Russia a download through Cloudflare stops after about 16 KB.
      const direct = await asset(env, 'catalog', 'catalog-server.json');
      const to = direct && direct.headers.get('Location');
      if (to) return new Response(null, { status: 302, headers: { Location: to, 'Cache-Control': 'no-store' } });
      let r = await asset(env, 'catalog', 'catalog.json');
      if (r && r.status === 302) r = await fetch(r.headers.get('Location'));
      if (!r || !r.ok) return new Response('catalog unavailable', { status: 502 });
      const c = await r.json();
      for (const m of c.mods || []) {
        const d = m.download;
        const mt = d && d.url && d.url.match(/\/releases\/download\/([^/]+)\/([^/]+)$/);
        if (mt) d.url = `${u.origin}/dl/${mt[1]}/${mt[2]}`;
      }
      delete c.repo_url;
      return Response.json(c, { headers: { 'Cache-Control': 'max-age=60' } });
    }
    const m = u.pathname.match(/^\/dl\/([\w.-]+)\/([\w.-]+\.zip)$/);
    if (m) {
      const r = await asset(env, m[1], m[2]);
      // Only a short redirect goes through Cloudflare; the file itself comes from GitHub's signed link (no token in it).
      const loc = r && r.headers.get('Location');
      if (!loc) return new Response('not found', { status: 404 });
      return new Response(null, { status: 302, headers: { Location: loc, 'Cache-Control': 'no-store' } });
    }
    return new Response('', { status: 404 });
  },
};
