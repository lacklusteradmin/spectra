// Independent account public keys, for core/tests/fixtures/account-keys.json:
// the abandon phrase's account 0 on each account UTXO network, written in
// each encoding its wallets read.
// node tests/vectors/generate-account-key-vectors.cjs
//
// The versions are transcribed from their sources, not from chains.toml or
// the registry: SLIP-132 (Bitcoin, Litecoin's Ltub, Mtub and ttub), Trezor's
// coin definitions (trezor-firmware common/defs/bitcoin: Litecoin's zpub and
// testnet keys, Dogecoin's dgub, Dash's drkp, Decred's dpub and testnet tpub,
// and the xpub of Bitcoin Cash, Bitcoin Gold, Peercoin and Zcash), Dash
// Core's and Dogecoin Core's chainparams (Dash's xpub, Dogecoin's testnet
// tpub), ElectrumSV's xpub on Bitcoin SV, rusty-kaspa's
// wallet/bip32/src/prefix.rs (kpub, ktub), Qtum Electrum's XPUB_HEADERS
// (electrum/constants.py: xpub, ypub, zpub), Trezor's DigiByte and eCash
// definitions (xpub, ypub, zpub; xpub) and UniSat's Bitcoin versions on
// Fractal Bitcoin. Each key's first receive address
// is core/tests/fixtures/derivation-profiles.json's address for the same
// network, profile and account 0.
//
// `descriptors` writes the same accounts as single-key output descriptors
// (BIP-380 to BIP-386, BIP-389's `<0;1>`), with the checksum computed by
// BIP-380's reference algorithm transcribed below, and the addresses at
// receive 0 and 1 and change 0 as bitcoinjs-lib's payments encode them.
const fs = require('node:fs');
const bip39 = require('bip39');
const ecc = require('tiny-secp256k1');
const bitcoin = require('bitcoinjs-lib');
const { BIP32Factory } = require('bip32');

bitcoin.initEccLib(ecc);
const bip32 = BIP32Factory(ecc);
const PHRASE = 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about';
const SEED = bip39.mnemonicToSeedSync(PHRASE);

const XPUB = 0x0488b21e, YPUB = 0x049d7cb2, ZPUB = 0x04b24746;
const TPUB = 0x043587cf, UPUB = 0x044a5262, VPUB = 0x045f1cf6;
// network: [[profile, purpose, version, prefix], ...] with the coin type.
const NETWORKS = {
  bitcoin: [0, [['legacy', 44, XPUB, 'xpub'], ['nestedSegWit', 49, YPUB, 'ypub'], ['nativeSegWit', 84, ZPUB, 'zpub']]],
  'bitcoin-testnet': [1, [['legacy', 44, TPUB, 'tpub'], ['nestedSegWit', 49, UPUB, 'upub'], ['nativeSegWit', 84, VPUB, 'vpub']]],
  'bitcoin-testnet-4': [1, [['legacy', 44, TPUB, 'tpub'], ['nestedSegWit', 49, UPUB, 'upub'], ['nativeSegWit', 84, VPUB, 'vpub']]],
  'bitcoin-signet': [1, [['legacy', 44, TPUB, 'tpub'], ['nestedSegWit', 49, UPUB, 'upub'], ['nativeSegWit', 84, VPUB, 'vpub']]],
  litecoin: [2, [['legacy', 44, 0x019da462, 'Ltub'], ['nestedSegWit', 49, 0x01b26ef6, 'Mtub'], ['nativeSegWit', 84, ZPUB, 'zpub']]],
  'litecoin-testnet': [1, [['legacy', 44, TPUB, 'tpub'], ['nestedSegWit', 49, UPUB, 'upub'], ['nativeSegWit', 84, VPUB, 'vpub'], ['legacy', 44, 0x0436f6e1, 'ttub']]],
  peercoin: [6, [['legacy', 44, XPUB, 'xpub'], ['nestedSegWit', 49, YPUB, 'ypub'], ['nativeSegWit', 84, ZPUB, 'zpub']]],
  'peercoin-testnet': [1, [['legacy', 44, TPUB, 'tpub'], ['nestedSegWit', 49, UPUB, 'upub'], ['nativeSegWit', 84, VPUB, 'vpub']]],
  'bitcoin-cash': [145, [['standard', 44, XPUB, 'xpub']]],
  'bitcoin-cash-testnet': [1, [['standard', 44, TPUB, 'tpub']]],
  'bitcoin-sv': [236, [['standard', 44, XPUB, 'xpub']]],
  'bitcoin-sv-testnet': [1, [['standard', 44, TPUB, 'tpub']]],
  'bitcoin-gold': [156, [['standard', 44, XPUB, 'xpub']]],
  zcash: [133, [['standard', 44, XPUB, 'xpub']]],
  'zcash-testnet': [1, [['standard', 44, TPUB, 'tpub']]],
  dash: [5, [['standard', 44, XPUB, 'xpub'], ['standard', 44, 0x02fe52cc, 'drkp']]],
  'dash-testnet': [1, [['standard', 44, TPUB, 'tpub']]],
  dogecoin: [3, [['standard', 44, 0x02facafd, 'dgub']]],
  'dogecoin-testnet': [1, [['standard', 44, TPUB, 'tpub']]],
  decred: [42, [['standard', 44, 0x02fda926, 'dpub']]],
  'decred-testnet': [1, [['standard', 44, 0x043587d1, 'tpub']]],
  kaspa: [111111, [['standard', 44, 0x038f332e, 'kpub']]],
  qtum: [88, [['legacy', 44, XPUB, 'xpub'], ['nestedSegWit', 49, YPUB, 'ypub'], ['nativeSegWit', 84, ZPUB, 'zpub']]],
  'fractal-bitcoin': [0, [['legacy', 44, XPUB, 'xpub'], ['nestedSegWit', 49, YPUB, 'ypub'], ['nativeSegWit', 84, ZPUB, 'zpub']]],
  ecash: [1899, [['standard', 44, XPUB, 'xpub']]],
  digibyte: [20, [['legacy', 44, XPUB, 'xpub'], ['nestedSegWit', 49, YPUB, 'ypub'], ['nativeSegWit', 84, ZPUB, 'zpub']]],
  'kaspa-testnet': [111111, [['standard', 44, 0x0390a241, 'ktub']]],
};

const vectors = [];
for (const [chain, [coin, encodings]] of Object.entries(NETWORKS)) {
  for (const [profile, purpose, version, prefix] of encodings) {
    const network = { bip32: { public: version, private: 0 }, wif: 0, messagePrefix: '', pubKeyHash: 0, scriptHash: 0 };
    const account = bip32.fromSeed(SEED, network).derivePath(`m/${purpose}'/${coin}'/0'`).neutered();
    const xpub = account.toBase58();
    if (!xpub.startsWith(prefix)) throw new Error(`${chain} ${prefix} encodes as ${xpub.slice(0, 4)}`);
    vectors.push({ chain, profile, prefix, xpub });
  }
}
// BIP-380's descriptor checksum, from the BIP's Python reference.
function descsumPolymod(symbols) {
  const GENERATOR = [0xf5dee51989n, 0xa9fdca3312n, 0x1bab10e32dn, 0x3706b1677an, 0x644d626ffdn];
  let chk = 1n;
  for (const value of symbols) {
    const top = chk >> 35n;
    chk = ((chk & 0x7ffffffffn) << 5n) ^ BigInt(value);
    for (let i = 0; i < 5; i++) chk ^= ((top >> BigInt(i)) & 1n) ? GENERATOR[i] : 0n;
  }
  return chk;
}
function descsumExpand(s) {
  const INPUT_CHARSET = '0123456789()[],\'/*abcdefgh@:$%{}IJKLMNOPQRSTUVWXYZ&+-.;<=>?!^_|~ijklmnopqrstuvwxyzABCDEFGH`#"\\ ';
  const groups = [], symbols = [];
  for (const c of s) {
    const v = INPUT_CHARSET.indexOf(c);
    if (v < 0) throw new Error(`no descriptor character ${c}`);
    symbols.push(v & 31);
    groups.push(v >> 5);
    if (groups.length === 3) { symbols.push(groups[0] * 9 + groups[1] * 3 + groups[2]); groups.length = 0; }
  }
  if (groups.length === 1) symbols.push(groups[0]);
  else if (groups.length === 2) symbols.push(groups[0] * 3 + groups[1]);
  return symbols;
}
function descsumCreate(s) {
  const CHECKSUM_CHARSET = 'qpzry9x8gf2tvdw0s3jn54khce6mua7l';
  const symbols = descsumExpand(s).concat([0, 0, 0, 0, 0, 0, 0, 0]);
  const checksum = descsumPolymod(symbols) ^ 1n;
  let out = '';
  for (let i = 0; i < 8; i++) out += CHECKSUM_CHARSET[Number((checksum >> (5n * (7n - BigInt(i)))) & 31n)];
  return `${s}#${out}`;
}

const BITCOIN = bitcoin.networks.bitcoin, TESTNET = bitcoin.networks.testnet;
const LITECOIN = { messagePrefix: '', bech32: 'ltc', bip32: { public: XPUB, private: 0 }, pubKeyHash: 0x30, scriptHash: 0x32, wif: 0xb0 };
const DOGECOIN = { messagePrefix: '', bip32: { public: XPUB, private: 0 }, pubKeyHash: 0x1e, scriptHash: 0x16, wif: 0x9e };
const SCRIPTS = {
  pkh: [44, (pubkey, network) => bitcoin.payments.p2pkh({ pubkey, network }).address, (k) => `pkh(${k})`],
  'sh(wpkh)': [49, (pubkey, network) => bitcoin.payments.p2sh({ redeem: bitcoin.payments.p2wpkh({ pubkey, network }), network }).address, (k) => `sh(wpkh(${k}))`],
  wpkh: [84, (pubkey, network) => bitcoin.payments.p2wpkh({ pubkey, network }).address, (k) => `wpkh(${k})`],
  tr: [86, (pubkey, network) => bitcoin.payments.p2tr({ internalPubkey: pubkey.subarray(1, 33), network }).address, (k) => `tr(${k})`],
};
// chain: [coin type, network, xpub version, scripts]
const DESCRIPTOR_NETWORKS = {
  bitcoin: [0, BITCOIN, XPUB, ['pkh', 'sh(wpkh)', 'wpkh', 'tr']],
  'bitcoin-testnet': [1, TESTNET, TPUB, ['wpkh', 'tr']],
  'bitcoin-signet': [1, TESTNET, TPUB, ['tr']],
  litecoin: [2, LITECOIN, XPUB, ['wpkh', 'sh(wpkh)']],
  dogecoin: [3, DOGECOIN, XPUB, ['pkh']],
};
const root = bip32.fromSeed(SEED);
const fingerprint = Buffer.from(root.fingerprint).toString('hex');
const descriptors = [];
for (const [chain, [coin, network, version, scripts]] of Object.entries(DESCRIPTOR_NETWORKS)) {
  for (const script of scripts) {
    const [purpose, address, wrap] = SCRIPTS[script];
    const account = bip32.fromSeed(SEED, { ...network, bip32: { public: version, private: 0 } })
      .derivePath(`m/${purpose}'/${coin}'/0'`).neutered();
    const key = `[${fingerprint}/${purpose}h/${coin}h/0h]${account.toBase58()}/<0;1>/*`;
    const at = (branch, index) => address(Buffer.from(account.derive(branch).derive(index).publicKey), network);
    descriptors.push({
      chain,
      script,
      descriptor: descsumCreate(wrap(key)),
      receive: [at(0, 0), at(0, 1)],
      change: [at(1, 0)],
    });
  }
}

fs.writeFileSync('core/tests/fixtures/account-keys.json', JSON.stringify({
  provenance: 'bip39 3.1.0, bip32 5.0.1, tiny-secp256k1 2.2.4, bitcoinjs-lib 7.0.2 (tests/vectors/generate-account-key-vectors.cjs)',
  phrase: PHRASE,
  vectors,
  descriptors,
}, null, 2) + '\n');
