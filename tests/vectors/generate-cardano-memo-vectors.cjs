// Cardano transfers carrying a CIP-20 message, as cardano-serialization-lib
// builds them: metadata label 674 holding {"msg": [lines]}, each line at most
// 64 bytes of UTF-8 split between characters, the body naming the auxiliary
// data's hash, the signed transaction carrying the auxiliary data, and the
// protocol's minimum fee for the signed size. One message fits one line; one
// of Latin and CJK text runs to three, a character straddling the first split.
// NODE_PATH=tests/vectors/node_modules node tests/vectors/generate-cardano-memo-vectors.cjs
const fs = require('node:fs');
const bip39 = require('bip39');
const CSL = require('@emurgo/cardano-serialization-lib-nodejs');

const PHRASE = 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about';
const harden = (n) => 0x80000000 + n;
const accountKey = (account) =>
  CSL.Bip32PrivateKey.from_bip39_entropy(Buffer.from(bip39.mnemonicToEntropy(PHRASE), 'hex'), Buffer.from(''))
    .derive(harden(1852)).derive(harden(1815)).derive(harden(account));
const credential = (key) => CSL.Credential.from_keyhash(key.to_public().to_raw_key().hash());
const base = (keys, role, index) =>
  CSL.BaseAddress.new(1, credential(keys.derive(role).derive(index)), credential(keys.derive(2).derive(0))).to_address();

// CIP-20: lines of at most 64 bytes, each split between characters.
const lines = (text) => {
  const out = [];
  let line = '';
  for (const char of text) {
    if (Buffer.byteLength(line + char, 'utf8') > 64) {
      out.push(line);
      line = '';
    }
    line += char;
  }
  out.push(line);
  return out;
};

const keys = accountKey(0);
const sender = base(keys, 0, 0);
const recipient = base(accountKey(1), 0, 0);
const transfers = [
  'Invoice 1234',
  'Rent for December, paid from Spectra: 十二月房租已付，谢谢！This line runs on past the second split, and a third line holds the rest.',
].map((memo) => {
  const msg = lines(memo);
  const metadata = CSL.GeneralTransactionMetadata.new();
  metadata.insert(CSL.BigNum.from_str('674'),
    CSL.encode_json_str_to_metadatum(JSON.stringify({ msg }), CSL.MetadataJsonSchema.NoConversions));
  const auxiliary = CSL.AuxiliaryData.new();
  auxiliary.set_metadata(metadata);

  const inputs = CSL.TransactionInputs.new();
  inputs.add(CSL.TransactionInput.new(CSL.TransactionHash.from_bytes(Buffer.alloc(32, 0x11)), 0));
  const outputs = CSL.TransactionOutputs.new();
  outputs.add(CSL.TransactionOutput.new(recipient, CSL.Value.new(CSL.BigNum.from_str('2000000'))));
  outputs.add(CSL.TransactionOutput.new(sender, CSL.Value.new(CSL.BigNum.from_str('2800000'))));
  const body = CSL.TransactionBody.new_tx_body(inputs, outputs, CSL.BigNum.from_str('200000'));
  body.set_ttl(CSL.BigNum.from_str('5000'));
  body.set_auxiliary_data_hash(CSL.hash_auxiliary_data(auxiliary));

  const fixed = CSL.FixedTransaction.new_with_auxiliary(
    body.to_bytes(), CSL.TransactionWitnessSet.new().to_bytes(), auxiliary.to_bytes(), true);
  fixed.sign_and_add_vkey_signature(keys.derive(0).derive(0).to_raw_key());
  const signed = CSL.Transaction.from_bytes(fixed.to_bytes());
  return {
    memo,
    lines: msg,
    input: { tx_hash: '11'.repeat(32), tx_index: 0, lovelace: '5000000' },
    recipient: recipient.to_bech32(),
    change: sender.to_bech32(),
    fee: '200000',
    ttl: 5000,
    auxiliary_data: Buffer.from(auxiliary.to_bytes()).toString('hex'),
    body: Buffer.from(body.to_bytes()).toString('hex'),
    transaction: Buffer.from(fixed.to_bytes()).toString('hex'),
    min_fee: CSL.min_fee(signed, CSL.LinearFee.new(CSL.BigNum.from_str('44'), CSL.BigNum.from_str('155381'))).to_str(),
  };
});

fs.writeFileSync('core/tests/fixtures/cardano-memo.json', JSON.stringify({
  provenance: '@emurgo/cardano-serialization-lib-nodejs 17.0.0, bip39 3.1.0',
  phrase: PHRASE,
  sender: sender.to_bech32(),
  transfers,
}, null, 2) + '\n');
