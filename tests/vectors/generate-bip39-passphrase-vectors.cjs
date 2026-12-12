// BIP-39 seeds under passphrases that are not ASCII, for
// core/tests/fixtures/bip39-passphrases.json.
// node tests/vectors/generate-bip39-passphrase-vectors.cjs
//
// BIP-39 salts PBKDF2 with the NFKD form of the passphrase. Each passphrase
// here has an NFC form that differs from its NFKD form, so a seed derived
// from any other normalization is another wallet: a composed and a
// decomposed accent (one seed), full-width letters (the seed of their ASCII
// spelling) and the passphrase of the BIP-39 Japanese test vectors.
//
// The seed is bitcoinjs's `bip39`, checked against `@scure/bip39`; the
// address is ethers' reading of that seed along m/44'/60'/0'/0/0. A
// passphrase is recorded as the hex of its UTF-8 bytes, so that no editor
// or tool recomposes it.
const fs = require('node:fs');
const assert = require('node:assert');
const bip39 = require('bip39');
const scure = require('@scure/bip39');
const { HDNodeWallet } = require('ethers');

const version = (name) => JSON.parse(fs.readFileSync(`${__dirname}/node_modules/${name}/package.json`, 'utf8')).version;

const PHRASE = 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about';
const PASSPHRASES = [
  'café',
  'café',
  'ｐａｓｓ',
  'pass',
  '㍍ガバヴァぱばぐゞちぢ十人十色',
];

const vectors = PASSPHRASES.map((passphrase) => {
  const seed = bip39.mnemonicToSeedSync(PHRASE, passphrase);
  assert.strictEqual(Buffer.from(scure.mnemonicToSeedSync(PHRASE, passphrase)).toString('hex'), seed.toString('hex'));
  return {
    passphrase_utf8_hex: Buffer.from(passphrase, 'utf8').toString('hex'),
    seed_hex: seed.toString('hex'),
    ethereum_address: HDNodeWallet.fromSeed(seed).derivePath("m/44'/60'/0'/0/0").address,
  };
});
assert.strictEqual(vectors[0].seed_hex, vectors[1].seed_hex);
assert.strictEqual(vectors[2].seed_hex, vectors[3].seed_hex);

fs.writeFileSync('core/tests/fixtures/bip39-passphrases.json', JSON.stringify({
  provenance: `bip39 ${version('bip39')}, @scure/bip39 ${version('@scure/bip39')}, ethers ${version('ethers')} (tests/vectors/generate-bip39-passphrase-vectors.cjs)`,
  phrase: PHRASE,
  vectors,
}, null, 2) + '\n');
