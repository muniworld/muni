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
assert.equal((await worker.fetch(new Request('https://x.dev/'), env)).status, 200);
console.log('ok');
