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

export default {
  async fetch(req, env) {
    const u = new URL(req.url);
    if (req.method !== 'GET') return new Response('', { status: 405 });
    // Temporary access password (Worker secret HW_PASSWORD, set from GitHub secret LAUNCHER_PASSWORD).
    if (env.HW_PASSWORD && req.headers.get('X-HW-Key') !== env.HW_PASSWORD) {
      await new Promise((r) => setTimeout(r, 2000)); // slow down password guessing
      return new Response('password required', { status: 401 });
    }
    if (u.pathname === '/auth') return new Response('ok');
    if (u.pathname === '/catalog.json') {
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
