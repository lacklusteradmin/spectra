// Independent sr25519 keys along Substrate derivation paths (`//hard`,
// `/soft`), for core/tests/fixtures/substrate-paths.json.
// node tests/vectors/generate-substrate-path-vectors.cjs
//
// Each key is polkadot.js's reading of the secret URI `phrase + path`, with
// `///passphrase` when one is set: the key derived along the path, its public
// key and its addresses on Polkadot (SS58 prefix 0), Kusama (2), Astar (5)
// and on Westend and Bittensor (42). A hard junction derives a deterministic secret key;
// a soft one a key whose nonce half is random, so only its scalar half is
// recorded.
//
// Two passphrases are not ASCII, one precomposed and one decomposed:
// substrate-bip39 salts with the passphrase's bytes as given, where BIP-39
// would normalize both to one NFKD spelling, so they are two accounts.
//
// `prefixes` is the root key's address at SS58 prefixes on both sides of 64,
// where the prefix becomes two bytes.
const fs = require('node:fs');
const { cryptoWaitReady, keyExtractSuri, keyFromPath, mnemonicToMiniSecret, sr25519PairFromSeed, encodeAddress } = require('@polkadot/util-crypto');
const { u8aToHex } = require('@polkadot/util');

const PHRASE = 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about';
const CASES = [
  { path: '', passphrase: '' },
  { path: '//polkadot', passphrase: '' },
  { path: '//0', passphrase: '' },
  { path: '//1', passphrase: '' },
  { path: '/0', passphrase: '' },
  { path: '//polkadot//0', passphrase: '' },
  { path: '//polkadot//0/1', passphrase: '' },
  { path: '/soft//hard', passphrase: '' },
  { path: '//007', passphrase: '' },
  { path: '//18446744073709551615', passphrase: '' },
  { path: '//my account', passphrase: '' },
  { path: '//钱包', passphrase: '' },
  { path: '//0xabc', passphrase: '' },
  { path: '//a junction name longer than thirty-two bytes', passphrase: '' },
  { path: '//polkadot', passphrase: 'secret' },
  { path: '//polkadot', passphrase: 'caf\u00e9 \u5bc6\u7801' },
  { path: '//polkadot', passphrase: 'cafe\u0301 \u5bc6\u7801' },
];
const PREFIXES = [0, 42, 63, 64, 65, 127, 128, 137, 255, 256, 1284, 2032, 7391, 16383];

(async () => {
  await cryptoWaitReady();
  const vectors = CASES.map(({ path, passphrase }) => {
    const uri = PHRASE + path + (passphrase ? `///${passphrase}` : '');
    const suri = keyExtractSuri(uri);
    const root = sr25519PairFromSeed(mnemonicToMiniSecret(suri.phrase, suri.password || ''));
    const pair = keyFromPath(root, suri.path, 'sr25519');
    const hardOnly = suri.path.every((junction) => junction.isHard);
    return {
      path,
      passphrase,
      hardOnly,
      publicKey: u8aToHex(pair.publicKey).slice(2),
      // The 64-byte secret key when every junction is hard; only its
      // 32-byte scalar half after a soft junction.
      secretKey: u8aToHex(hardOnly ? pair.secretKey : pair.secretKey.slice(0, 32)).slice(2),
      polkadot: encodeAddress(pair.publicKey, 0),
      substrate: encodeAddress(pair.publicKey, 42),
      kusama: encodeAddress(pair.publicKey, 2),
      astar: encodeAddress(pair.publicKey, 5),
    };
  });
  fs.writeFileSync('core/tests/fixtures/substrate-paths.json', JSON.stringify({
    provenance: '@polkadot/util-crypto 14.0.3, @polkadot/keyring 14.0.3, @polkadot/wasm-crypto 7.5.4 (tests/vectors/generate-substrate-path-vectors.cjs)',
    phrase: PHRASE,
    vectors,
    prefixes: PREFIXES.map((prefix) => ({
      prefix,
      address: encodeAddress(sr25519PairFromSeed(mnemonicToMiniSecret(PHRASE, '')).publicKey, prefix),
    })),
  }, null, 2) + '\n');
})();
