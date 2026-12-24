// HyperWest mods proxy: serves catalog and mod archives from the private hyperwest-mods repo.
const REPO = 'HyperWestProd/hyperwest-mods';
const gh = (env, url, accept) => fetch(url, { headers: {
  Authorization: `Bearer ${env.GH_TOKEN}`, Accept: accept || 'application/vnd.github+json', 'User-Agent': 'hyperwest-proxy' } });

async function asset(env, tag, name) {
  const r = await gh(env, `https://api.github.com/repos/${REPO}/releases/tags/${encodeURIComponent(tag)}`);
  if (!r.ok) return null;
  const a = (await r.json()).assets.find((x) => x.name === name);
  if (!a) return null;
  return gh(env, a.url, 'application/octet-stream');
}

export default {
  async fetch(req, env) {
    const u = new URL(req.url);
    if (req.method !== 'GET') return new Response('', { status: 405 });
    if (u.pathname === '/catalog.json') {
      const r = await asset(env, 'catalog', 'catalog.json');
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
      if (!r || !r.ok) return new Response('not found', { status: 404 });
      return new Response(r.body, { headers: { 'Content-Type': 'application/zip', 'Content-Length': r.headers.get('Content-Length') || '' } });
    }
    return new Response('', { status: 404 });
  },
};
