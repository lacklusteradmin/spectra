// Independent PSBTs a dapp hands a Bitcoin wallet, and the inputs the wallet
// signs and finalizes in them, for core/tests/fixtures/bitcoin-psbts.json.
// node tests/vectors/generate-bitcoin-psbt-vectors.cjs
//
// bitcoinjs-lib builds each PSBT, the previous transactions its inputs spend
// and the signatures: BIP143 for P2WPKH and nested P2WPKH, legacy for P2PKH,
// BIP341 for a Taproot key path. One input of each PSBT is another wallet's,
// which the wallet leaves unsigned, and one asks SIGHASH_ALL|ANYONECANPAY.
// ECDSA signatures are RFC 6979 and low-S on both sides, so each finalized
// input's script and witness is compared byte for byte. A Schnorr signature
// carries auxiliary randomness, so a Taproot input gives its sighash and
// output key, which a signature must verify against.
const crypto = require('node:crypto');
const fs = require('node:fs');
const bitcoin = require('bitcoinjs-lib');
const ecc = require('tiny-secp256k1');
const { ECPairFactory } = require('ecpair');

bitcoin.initEccLib(ecc);
const ECPair = ECPairFactory(ecc);
const network = bitcoin.networks.testnet;
const hex = (bytes) => Buffer.from(bytes).toString('hex');
const key = (index) => ECPair.fromPrivateKey(
  crypto.createHash('sha256').update(`spectra psbt key ${index}`).digest(), { network },
);
// Keys 0 and 1 are the wallet's; key 2 is another wallet's, and the payee's.
const keys = [key(0), key(1), key(2)];
const internal = (pair) => Buffer.from(pair.publicKey.subarray(1, 33));
const scripts = {
  p2wpkh: (pair) => bitcoin.payments.p2wpkh({ pubkey: pair.publicKey, network }),
  nested: (pair) => bitcoin.payments.p2sh({
    redeem: bitcoin.payments.p2wpkh({ pubkey: pair.publicKey, network }), network,
  }),
  p2pkh: (pair) => bitcoin.payments.p2pkh({ pubkey: pair.publicKey, network }),
  p2tr: (pair) => bitcoin.payments.p2tr({ internalPubkey: internal(pair), network }),
};

// A previous transaction paying `script` `value` at output `vout`.
function previous(serial, script, value, vout) {
  const tx = new bitcoin.Transaction();
  tx.version = 2;
  tx.addInput(crypto.createHash('sha256').update(`spectra psbt funding ${serial}`).digest(), 0);
  for (let index = 0; index <= vout; index += 1) {
    tx.addOutput(index === vout ? script : scripts.p2wpkh(keys[2]).output, BigInt(index === vout ? value : 1_000));
  }
  return tx;
}

// `inputs`: [kind, owner, value, sighash or undefined]. The wallet signs
// every input of keys 0 and 1.
function build(name, inputs) {
  const psbt = new bitcoin.Psbt({ network });
  psbt.setVersion(2);
  const prevouts = [];
  inputs.forEach(([kind, owner, value, sighash], index) => {
    const payment = scripts[kind](keys[owner]);
    const tx = previous(`${name} ${index}`, payment.output, value, index % 2);
    prevouts.push({ txid: tx.getId(), vout: index % 2, hex: tx.toHex() });
    const input = { hash: tx.getId(), index: index % 2, sequence: 0xfffffffd };
    if (kind === 'p2pkh') input.nonWitnessUtxo = tx.toBuffer();
    else input.witnessUtxo = { script: payment.output, value: BigInt(value) };
    if (kind === 'nested') input.redeemScript = payment.redeem.output;
    if (kind === 'p2tr') input.tapInternalKey = internal(keys[owner]);
    if (sighash !== undefined) input.sighashType = sighash;
    psbt.addInput(input);
  });
  psbt.addOutput({ script: scripts.p2wpkh(keys[2]).output, value: 150_000n });
  psbt.addOutput({ script: scripts.p2wpkh(keys[0]).output, value: 120_000n });
  const unsigned = psbt.toBase64();
  const signed = [];
  inputs.forEach(([kind, owner, , sighash], index) => {
    if (owner === 2) return;
    const allowed = sighash === undefined ? undefined : [sighash];
    if (kind === 'p2tr') {
      const tweaked = keys[owner].tweak(
        bitcoin.crypto.taggedHash('TapTweak', internal(keys[owner])),
      );
      psbt.signInput(index, tweaked, allowed);
    } else {
      psbt.signInput(index, keys[owner], allowed);
    }
    if (!psbt.validateSignaturesOfInput(index, (pubkey, msghash, signature) => (
      kind === 'p2tr'
        ? ecc.verifySchnorr(msghash, pubkey, signature)
        : ecc.verify(msghash, pubkey, signature)
    ))) throw new Error(`${name} input ${index} does not verify`);
    psbt.finalizeInput(index);
    const finalized = psbt.data.inputs[index];
    const entry = {
      index,
      finalScriptSig: finalized.finalScriptSig ? hex(finalized.finalScriptSig) : '',
      finalScriptWitness: finalized.finalScriptWitness ? hex(finalized.finalScriptWitness) : '',
    };
    if (kind === 'p2tr') {
      // The BIP341 sighash the witness's signature is over.
      const tx = bitcoin.Transaction.fromBuffer(psbt.data.globalMap.unsignedTx.toBuffer());
      const spent = psbt.data.inputs.map((each, at) => each.witnessUtxo
        || { script: bitcoin.Transaction.fromHex(prevouts[at].hex).outs[prevouts[at].vout].script,
          value: bitcoin.Transaction.fromHex(prevouts[at].hex).outs[prevouts[at].vout].value });
      entry.sighash = hex(tx.hashForWitnessV1(
        index, spent.map((each) => each.script), spent.map((each) => each.value),
        sighash === undefined ? bitcoin.Transaction.SIGHASH_DEFAULT : sighash,
      ));
      entry.outputKey = hex(scripts.p2tr(keys[owner]).output.subarray(2));
      entry.finalScriptWitness = '';
    }
    signed.push(entry);
  });
  return {
    name,
    psbt: unsigned,
    prevouts,
    signed,
    unsignedTxid: bitcoin.Transaction.fromBuffer(psbt.data.globalMap.unsignedTx.toBuffer()).getId(),
  };
}

const ALL_ANYONECANPAY = bitcoin.Transaction.SIGHASH_ALL | bitcoin.Transaction.SIGHASH_ANYONECANPAY;
const vectors = {
  generator: `bitcoinjs-lib ${JSON.parse(fs.readFileSync(require.resolve('bitcoinjs-lib').replace(/src.*$/, 'package.json'))).version}`,
  network: 'testnet',
  keys: keys.map((pair) => hex(pair.privateKey)),
  cases: [
    build('segwit and legacy', [
      ['p2wpkh', 0, 100_000],
      ['p2wpkh', 2, 90_000],
      ['nested', 1, 80_000, ALL_ANYONECANPAY],
      ['p2pkh', 0, 70_000],
    ]),
    build('taproot', [
      ['p2tr', 0, 200_000],
      ['p2wpkh', 2, 60_000],
      ['p2tr', 1, 50_000, ALL_ANYONECANPAY],
    ]),
  ],
};
fs.writeFileSync(
  `${__dirname}/../../core/tests/fixtures/bitcoin-psbts.json`,
  `${JSON.stringify(vectors, null, 2)}\n`,
);
