// node worker/test.mjs
import assert from 'node:assert/strict';
import { generateKeyPairSync, sign } from 'node:crypto';
import { readFileSync } from 'node:fs';

const { privateKey, publicKey } = generateKeyPairSync('ed25519');
const source = readFileSync(new URL('index.js', import.meta.url), 'utf8');
const own = source.replace(/PUBLIC_KEY = '[^']*'/, `PUBLIC_KEY = '${publicKey.export({ format: 'jwk' }).x}'`);
assert.notEqual(own, source);
const { default: worker } = await import('data:text/javascript,' + encodeURIComponent(own));

let asked = [];
const env = { AI: { run: async (model, input) => { asked.push([model, input]); if (model.includes('broken')) throw new Error('no such model'); return { response: 'hello' }; } } };
const ask = (body, { time = Date.now(), as = body, path = '/ask', signature } = {}) => worker.fetch(new Request('https://x.dev' + path, {
  method: 'POST', body, headers: { 'x-time': String(time), 'x-signature': signature ?? sign(null, Buffer.from(`${time}.${as}`), privateKey).toString('base64url') },
}), env);
const good = JSON.stringify({ model: '@cf/a/b-1', messages: [{ role: 'user', content: 'hi' }], max_tokens: 1e9 });

const r = await ask(good);
assert.equal(r.status, 200);
assert.equal((await r.json()).answer.response, 'hello');
assert.equal(asked[0][1].max_tokens, 8000);
assert.equal('reasoning_effort' in asked[0][1], false);
await ask(good.replace('{', '{"reasoning_effort":"low","chat_template_kwargs":{"enable_thinking":false},"other":1,'));
assert.deepEqual([asked[1][1].reasoning_effort, asked[1][1].chat_template_kwargs, asked[1][1].other], ['low', { enable_thinking: false }, undefined]);
asked = [];
assert.equal((await ask(good, { as: good + ' ' })).status, 401);
assert.equal((await ask(good, { time: Date.now() - 3 * 60_000 })).status, 401);
assert.equal((await ask(good, { signature: '' })).status, 401);
assert.equal((await ask(good, { signature: '%%' })).status, 401);
assert.equal((await ask('nonsense')).status, 400);
assert.equal((await ask(JSON.stringify({ model: 'https://elsewhere', messages: [] }))).status, 400);
assert.equal((await ask(good, { path: '/other' })).status, 404);
assert.equal((await ask(' '.repeat(70_000))).status, 413);
assert.equal(asked.length, 0);
assert.equal((await ask(good.replace('b-1', 'broken'))).status, 502);

// The pages come from GitHub Pages, without its address and its headers.
let fetched = [];
globalThis.fetch = async (url, options) => {
  fetched.push([url, options]);
  if (url.endsWith('/language')) return new Response(null, { status: 301, headers: { location: 'https://muniworld.github.io/muni/language/' } });
  if (url.endsWith('/none')) return new Response('lost', { status: 404 });
  if (url.endsWith('/down')) throw new Error('unreachable');
  return new Response('page', { headers: { 'content-type': 'text/html', etag: '"1"', server: 'GitHub.com' } });
};
const get = (url, options) => worker.fetch(new Request(url, options), env);
const front = await get('https://muniworld.org/', { headers: { 'if-none-match': '"1"', cookie: 'private' } });
assert.deepEqual([front.status, await front.text(), front.headers.get('content-type'), front.headers.get('server')], [200, 'page', 'text/html', null]);
assert.equal(fetched[0][0], 'https://muniworld.github.io/muni/');
assert.deepEqual(fetched[0][1].headers, { 'if-none-match': '"1"' });
assert.equal((await get('https://muniworld.org/language')).headers.get('location'), '/language/');
assert.equal((await get('https://muniworld.org/none')).status, 404);
assert.equal((await get('https://muniworld.org/down')).status, 502);
fetched = [];
assert.equal((await get('https://www.muniworld.org/guide/?a=1')).headers.get('location'), 'https://muniworld.org/guide/?a=1');
assert.equal((await get('http://muniworld.org/guide/')).status, 301);
assert.equal(fetched.length, 0);
assert.equal((await get('https://muni.goodprogram.workers.dev/')).status, 200);
console.log('ok');
