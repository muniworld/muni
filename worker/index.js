// Two things. It shows the web pages, which GitHub Pages publishes, at the address of
// Muni. And it passes questions on to the models of Cloudflare Workers AI, to measure how well they
// write Muni. Only signed questions are answered, so that nobody else can use up the
// daily allowance. The key below is public: it checks signatures and cannot make them.

const PUBLIC_KEY = '5vyiDwbHrb7ZBF8DMJa0VQD-sLTNts8mg_sNF1ZQKg4';
const MODEL = /^@cf\/[\w.-]+\/[\w.-]+$/;
const MOST_TOKENS = 8000;
const MOST_BYTES = 60_000;
const MINUTES = 2;

const PAGES = 'https://muniworld.github.io/muni';
const HOST = 'muniworld.org'; // SITE in site/build.py
const KEPT = ['content-type', 'cache-control', 'etag', 'last-modified'];

const bytes = text => Uint8Array.from(atob(text.replace(/-/g, '+').replace(/_/g, '/')), c => c.charCodeAt(0));
const say = (status, value) => Response.json(value, { status, headers: { 'cache-control': 'no-store' } });

// The signature is over the time in milliseconds, a dot, and the body.
async function signed(request, body) {
  const time = request.headers.get('x-time') ?? '';
  if (!/^\d+$/.test(time) || Math.abs(Date.now() - Number(time)) > MINUTES * 60_000) return false;
  try {
    const key = await crypto.subtle.importKey('jwk', { kty: 'OKP', crv: 'Ed25519', x: PUBLIC_KEY }, 'Ed25519', false, ['verify']);
    const signature = bytes(request.headers.get('x-signature') ?? '');
    return await crypto.subtle.verify('Ed25519', key, signature, new TextEncoder().encode(`${time}.${body}`));
  } catch {
    return false;
  }
}

async function page(request, url) {
  if (url.hostname === `www.${HOST}` || (url.hostname === HOST && url.protocol === 'http:')) {
    return Response.redirect(`https://${HOST}${url.pathname}${url.search}`, 301);
  }
  const seen = request.headers.get('if-none-match');
  let found;
  try {
    found = await fetch(PAGES + url.pathname, {
      method: request.method, redirect: 'manual', headers: seen ? { 'if-none-match': seen } : {}, cf: { cacheEverything: true },
    });
  } catch {
    return new Response('The pages cannot be reached right now.\n', { status: 502 });
  }
  const headers = new Headers();
  for (const name of KEPT) if (found.headers.has(name)) headers.set(name, found.headers.get(name));
  // GitHub Pages adds the slash at the end of a folder by sending the reader to its own address.
  const next = found.headers.get('location')?.replace(/^https?:\/\/muniworld\.github\.io\/muni/, '');
  if (next) headers.set('location', next);
  return new Response(found.body, { status: found.status, headers });
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const { pathname } = url;
    if (request.method === 'GET' || request.method === 'HEAD') return page(request, url);
    if (request.method !== 'POST' || pathname !== '/ask') return say(404, { error: 'not found' });
    if (Number(request.headers.get('content-length') ?? 0) > MOST_BYTES) return say(413, { error: 'too long' });
    const body = await request.text();
    if (body.length > MOST_BYTES) return say(413, { error: 'too long' });
    if (!(await signed(request, body))) return say(401, { error: 'not signed' });
    let question;
    try { question = JSON.parse(body); } catch { return say(400, { error: 'not JSON' }); }
    const { model, messages, max_tokens, temperature, reasoning_effort, chat_template_kwargs } = question ?? {};
    if (!MODEL.test(model) || !Array.isArray(messages)) return say(400, { error: 'needs a model and messages' });
    const input = { messages, max_tokens: Math.min(Number(max_tokens) || 1000, MOST_TOKENS), temperature };
    // How much a model thinks before it answers. Not every model knows these.
    if (reasoning_effort !== undefined) input.reasoning_effort = reasoning_effort;
    if (chat_template_kwargs !== undefined) input.chat_template_kwargs = chat_template_kwargs;
    const began = Date.now();
    try {
      const answer = await env.AI.run(model, input);
      return say(200, { ms: Date.now() - began, answer });
    } catch (e) {
      return say(502, { ms: Date.now() - began, error: String(e?.message ?? e) });
    }
  },
};
