// ENS names as ENSIP-15 normalizes them and EIP-137 hashes them, from viem's
// `normalize` and `namehash`, each checked against ethers.js's
// `ensNormalize` and `namehash`: every printable ASCII character inside a
// label, hyphens and underscores at each place they may stand, capitals,
// empty labels, and names in other scripts, emoji and invisible characters.
// node tests/vectors/generate-ens-vectors.cjs
const fs = require('node:fs');
const viem = require('viem/ens');
const ethers = require('ethers');

const outcome = (normalize, input) => {
  try {
    return normalize(input);
  } catch {
    return null;
  }
};

const inputs = [
  'vitalik.eth', 'nick.eth', 'ens.eth', 'wallet.ens.eth', 'a.b.c.d.eth', '0.eth', '123.eth', 'eth',
  'Vitalik.eth', 'VITALIK.ETH', 'vItAlIk.EtH', 'Nick.Eth',
  '-a.eth', 'a-.eth', '-.eth', 'a-b.eth', 'a--b.eth', 'ab--c.eth', 'xn--abc.eth', 'xn--ls8h.eth',
  'abc--.eth', '---.eth', '--ab.eth',
  '_a.eth', '__a.eth', 'a_b.eth', 'a_.eth', '_.eth', '_a_.eth',
  '.', '.eth', 'a..eth', 'eth.', 'a.eth.', ' vitalik.eth', 'vitalik.eth ', 'vita lik.eth',
  'caf\u00e9.eth', 'cafe\u0301.eth', 'CAF\u00c9.eth', '\u00e4.eth', 'stra\u00dfe.eth', '\u017f.eth', '\u0131.eth',
  '\u01c5.eth', '\u0430pple.eth', '\uff56italik.eth', 'vitalik\u200d.eth', 'vit\u00adalik.eth', '\u200b.eth',
  'vitalik\u3002eth', '\u{1f98a}.eth', '\u{1f4a9}\u{1f4a9}\u{1f4a9}.eth', '1\ufe0f\u20e3.eth',
  '\u{1f468}\u200d\u{1f469}\u200d\u{1f467}.eth', '\u0127.eth', '\u216b.eth', '\u24d0.eth', '\u00bc.eth',
  '\u0660\u0661\u0662.eth', '\u4e2d\u6587.eth', '\u03b5\u03bb\u03bb\u03b7\u03bd\u03b9\u03ba\u03ac.eth',
  '\u0440\u0443\u0441\u0441\u043a\u0438\u0439.eth', "'.eth", 'a\u2019b.eth',
];
for (let code = 0x20; code < 0x7f; code += 1) {
  const c = String.fromCharCode(code);
  inputs.push(`a${c}b.eth`, `${c}a.eth`, `a${c}.eth`);
}

const names = [...new Set(inputs)].map(input => {
  const normalized = outcome(viem.normalize, input);
  const cross = outcome(ethers.ensNormalize, input);
  if (normalized !== cross) {
    throw new Error(`viem and ethers disagree on ${JSON.stringify(input)}: ${normalized} / ${cross}`);
  }
  let namehash = null;
  if (normalized !== null) {
    namehash = viem.namehash(normalized);
    if (namehash !== ethers.namehash(normalized)) {
      throw new Error(`namehash disagrees on ${normalized}`);
    }
  }
  return { input, normalized, namehash };
});

const out = 'core/tests/fixtures/ens-names.json';
fs.writeFileSync(out, `${JSON.stringify({
  source: 'viem 2.56.9 normalize/namehash, checked against ethers 6.17.0 ensNormalize/namehash',
  names,
}, null, 2)}\n`);
console.log(`wrote ${names.length} names to ${out}`);
