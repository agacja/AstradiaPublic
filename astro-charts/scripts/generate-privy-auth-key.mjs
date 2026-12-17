// One-time local utility — generates a Privy authorization keypair (P-256),
// in the EXACT format Privy's @privy-io/node SDK expects (verified byte-for-byte
// identical to its generateP256KeyPair). Uses only Node built-ins — no installs.
//
// Run:  node astro-charts/scripts/generate-privy-auth-key.mjs
//
// This key is your backend's cryptographic authority to command Privy
// server-controlled wallets (the future HL trading agent wallets). It replaces
// storing raw HL private keys. The PRIVATE key is a production secret; the
// PUBLIC key is not secret.
//
// Delete this script after you've saved the output. It embeds no secrets — it
// generates a fresh keypair each run.
import crypto from 'node:crypto';

const { publicKey, privateKey } = crypto.generateKeyPairSync('ec', { namedCurve: 'prime256v1' });
const privB64 = privateKey.export({ type: 'pkcs8', format: 'der' }).toString('base64');
const pubB64 = publicKey.export({ type: 'spki', format: 'der' }).toString('base64');

const line = '='.repeat(72);
console.log(`\n${line}`);
console.log('  PRIVY AUTHORIZATION KEY — generated locally, never sent anywhere');
console.log(line);

console.log('\n🔒 PRIVATE KEY  — SECRET. Set as a Railway env var. Do NOT paste in chat/git.');
console.log('   Railway variable name:  PRIVY_AUTHORIZATION_KEY');
console.log('   Value:\n');
console.log('   ' + privB64);

console.log('\n🌐 PUBLIC KEY  — not secret. This is what identifies your key to Privy.');
console.log('   (Safe to share with your assistant — it cannot sign anything.)');
console.log('   Value:\n');
console.log('   ' + pubB64);

console.log(`\n${line}`);
console.log('  WHAT TO DO NEXT');
console.log(line);
console.log(`
  1. In Railway → your service → Variables, add:
       PRIVY_AUTHORIZATION_KEY = <the PRIVATE key above>
     (Also make sure PRIVY_APP_ID and PRIVY_APP_SECRET are set there.)

  2. Save the PRIVATE key somewhere safe too (a password manager). Privy keeps
     no copy — if you lose it you just generate a new one, you don't lose wallets.

  3. Paste ONLY the PUBLIC key back to your assistant. That's all it needs to
     wire the agent-wallet backend (each user's trading wallet will be owned by
     this key). The public key can't sign anything, so it's safe to share.

  4. Then delete this script:  rm astro-charts/scripts/generate-privy-auth-key.mjs
`);
