// LIVE verification of the Privy server-wallet foundation against your real
// Privy app. Run once; it tells us definitively whether the auth-signature
// format is correct (it auto-tries both encodings, so no guessing).
//
// It loads secrets from astro-charts/.env (gitignored) or the shell env.
// Add these to astro-charts/.env before running:
//   PRIVY_APP_ID=<the id of your Privy app>
//   PRIVY_APP_SECRET=<your app secret from Privy dashboard>
//   PRIVY_AUTHORIZATION_KEY=<the PRIVATE key from generate-privy-auth-key.mjs>
//
// Run:  node astro-charts/scripts/verify-privy-wallet.mjs
//
// Nothing here touches real money — it creates a throwaway Privy wallet and
// signs a dummy message. Delete after we confirm the format.
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';

// ── load .env (simple manual parse, no dependency) ──
try {
  const envPath = path.resolve(process.cwd(), 'astro-charts/.env');
  const alt = path.resolve(process.cwd(), '.env');
  const file = fs.existsSync(envPath) ? envPath : (fs.existsSync(alt) ? alt : null);
  if (file) {
    for (const line of fs.readFileSync(file, 'utf8').split('\n')) {
      const m = line.match(/^\s*([A-Z0-9_]+)\s*=\s*(.*)\s*$/);
      if (m && !process.env[m[1]]) process.env[m[1]] = m[2].replace(/^["']|["']$/g, '');
    }
  }
} catch {}

const PRIVY_API = 'https://api.privy.io/v1';
const appId = process.env.PRIVY_APP_ID;
const appSecret = process.env.PRIVY_APP_SECRET;
const authKeyB64 = process.env.PRIVY_AUTHORIZATION_KEY;

function fail(msg) { console.log('\n❌ ' + msg + '\n'); process.exit(1); }
if (!appId) fail('PRIVY_APP_ID not set (add it to astro-charts/.env).');
if (!appSecret) fail('PRIVY_APP_SECRET not set (add it to astro-charts/.env).');
if (!authKeyB64) fail('PRIVY_AUTHORIZATION_KEY not set (add it to astro-charts/.env).');

const loadPriv = () => crypto.createPrivateKey({ key: Buffer.from(authKeyB64, 'base64'), format: 'der', type: 'pkcs8' });
const pubKeyB64 = crypto.createPublicKey(loadPriv()).export({ type: 'spki', format: 'der' }).toString('base64');

function jcs(v) {
  if (v === null || typeof v === 'number' || typeof v === 'boolean' || typeof v === 'string') return JSON.stringify(v);
  if (Array.isArray(v)) return '[' + v.map(x => jcs(x === undefined ? null : x)).join(',') + ']';
  if (typeof v === 'object') { const k = Object.keys(v).filter(k => v[k] !== undefined).sort(); return '{' + k.map(k => JSON.stringify(k) + ':' + jcs(v[k])).join(',') + '}'; }
  throw new Error('bad');
}
function sign(method, url, body, privyHeaders, enc) {
  const payload = { version: 1, method: method.toUpperCase(), url: url.replace(/\/$/, ''), body: body ?? {}, headers: privyHeaders };
  const s = crypto.createSign('SHA256'); s.update(Buffer.from(jcs(payload), 'utf8')); s.end();
  return s.sign({ key: loadPriv(), dsaEncoding: enc }).toString('base64');
}
async function call(method, p, body, sigEnc) {
  const url = `${PRIVY_API}${p}`;
  const privyHeaders = { 'privy-app-id': appId };
  const headers = { 'Content-Type': 'application/json', Authorization: 'Basic ' + Buffer.from(`${appId}:${appSecret}`).toString('base64'), ...privyHeaders };
  if (sigEnc) { privyHeaders['privy-request-expiry'] = String(Date.now() + 60_000); headers['privy-request-expiry'] = privyHeaders['privy-request-expiry']; headers['privy-authorization-signature'] = sign(method, url, body, privyHeaders, sigEnc); }
  const res = await fetch(url, { method, headers, body: method === 'GET' ? undefined : JSON.stringify(body ?? {}) });
  const t = await res.text(); let j; try { j = t ? JSON.parse(t) : {}; } catch { j = { raw: t }; }
  return { ok: res.ok, status: res.status, json: j };
}

console.log('\n=== Privy server-wallet live verification ===');
console.log('App ID:', appId);
console.log('Derived public key:', pubKeyB64.slice(0, 28) + '...');

// STEP 1 — create a server wallet (basic auth; no signature)
console.log('\n[1/2] Creating a server wallet (owner = your authorization key)...');
const create = await call('POST', '/wallets', { chain_type: 'ethereum', owner: { public_key: pubKeyB64 } });
if (!create.ok) fail(`Wallet create failed (${create.status}): ${JSON.stringify(create.json)}\n   → usually PRIVY_APP_SECRET wrong, or the app id/secret env mismatch.`);
const walletId = create.json.id, walletAddr = create.json.address;
console.log('   ✅ created wallet', walletId, '=>', walletAddr);

// STEP 2 — sign with it (needs the authorization signature). Auto-try encodings.
console.log('\n[2/2] Signing a test message (auto-detecting signature encoding)...');
const body = { method: 'personal_sign', params: { message: 'privy-foundation-verification', encoding: 'utf-8' } };
let worked = null, lastErr = null;
for (const enc of ['der', 'ieee-p1363']) {
  const r = await call('POST', `/wallets/${walletId}/rpc`, body, enc);
  if (r.ok) { worked = enc; console.log(`   ✅ signature ACCEPTED with encoding: ${enc}`); break; }
  lastErr = `${r.status}: ${JSON.stringify(r.json)}`;
  console.log(`   … ${enc} rejected (${r.status})`);
}

// STEP 3 — sign a REAL Hyperliquid L1-action typed-data (the exact shape
// signL1Action uses). This proves the agent wallet can sign HL orders.
let hlOk = false, hlErr = null;
if (worked) {
  console.log('\n[3/3] Signing a real Hyperliquid L1-action (EIP-712 Agent struct)...');
  const hlTyped = {
    domain: { name: 'Exchange', version: '1', chainId: 1337, verifyingContract: '0x0000000000000000000000000000000000000000' },
    types: {
      EIP712Domain: [
        { name: 'name', type: 'string' }, { name: 'version', type: 'string' },
        { name: 'chainId', type: 'uint256' }, { name: 'verifyingContract', type: 'address' },
      ],
      Agent: [ { name: 'source', type: 'string' }, { name: 'connectionId', type: 'bytes32' } ],
    },
    primary_type: 'Agent',
    message: { source: 'b', connectionId: '0x' + '11'.repeat(32) },
  };
  const r = await call('POST', `/wallets/${walletId}/rpc`, { method: 'eth_signTypedData_v4', params: { typed_data: hlTyped } }, worked);
  if (r.ok && (r.json.signature || r.json.data?.signature)) {
    hlOk = true;
    console.log('   ✅ HL order signature produced:', (r.json.signature || r.json.data.signature).slice(0, 24) + '...');
  } else {
    hlErr = `${r.status}: ${JSON.stringify(r.json)}`;
    console.log('   ❌ HL typed-data sign failed:', hlErr);
  }
}

console.log('\n' + '='.repeat(60));
if (worked && hlOk) {
  console.log('✅✅ FULL FOUNDATION VERIFIED — Privy can sign Hyperliquid orders.');
  console.log('   encoding=' + worked + ', HL EIP-712 signing works.');
} else if (worked) {
  console.log('⚠️  Auth works (encoding=' + worked + ') but HL typed-data needs a tweak.');
  console.log('   HL error: ' + hlErr);
  console.log('   Paste this output to your assistant.');
} else {
  console.log('❌ Signing failed for both encodings. Last error:\n   ' + lastErr);
  console.log('   Paste this whole output to your assistant to diagnose.');
}
console.log('='.repeat(60) + '\n');
