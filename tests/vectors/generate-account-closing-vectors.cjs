// Account-closing transactions from each network's own SDK: XRP
// AccountDelete and Stellar AccountMerge, each signed with a fixed key.
// node tests/vectors/generate-account-closing-vectors.cjs
const fs = require('node:fs');
const codec = require('ripple-binary-codec');
const keypairs = require('ripple-keypairs');
const stellar = require('@stellar/stellar-base');

function xrpAccountDelete() {
  const publicKey = '0279BE667EF9DCBBAC55A06295CE870B07029BFCDB2DCE28D959F2815B16F81798';
  const privateKey = '00' + '0'.repeat(63) + '1';
  const transaction = {
    TransactionType: 'AccountDelete',
    Flags: 0,
    Sequence: 93_000_000,
    LastLedgerSequence: 93_000_276,
    Fee: '200000',
    SigningPubKey: publicKey,
    Account: keypairs.deriveAddress(publicKey),
    Destination: 'rPT1Sjq2YGrBMTttX4GZHjKu9dyfzbpAYe',
  };
  const signingHex = codec.encodeForSigning(transaction);
  transaction.TxnSignature = keypairs.sign(signingHex, privateKey);
  return {
    key: privateKey.slice(2),
    transaction,
    signing_hex: signingHex,
    signed_hex: codec.encode(transaction),
  };
}

function stellarAccountMerge() {
  const seed = Buffer.alloc(32, 7);
  const source = stellar.Keypair.fromRawEd25519Seed(seed);
  const destination = stellar.Keypair.fromRawEd25519Seed(Buffer.alloc(32, 9)).publicKey();
  const passphrase = stellar.Networks.TESTNET;
  // The builder signs for the account's sequence plus one, valid until
  // `maxTime`.
  const sequence = '123456789013';
  const maxTime = 1800000000;
  const transaction = new stellar.TransactionBuilder(
    new stellar.Account(source.publicKey(), (BigInt(sequence) - 1n).toString()),
    { fee: '100', networkPassphrase: passphrase, timebounds: { minTime: 0, maxTime } },
  ).addOperation(stellar.Operation.accountMerge({ destination })).build();
  transaction.sign(source);
  return {
    seed: seed.toString('hex'),
    source: source.publicKey(),
    destination,
    sequence,
    max_time: maxTime,
    fee: transaction.fee,
    network_passphrase: passphrase,
    envelope_b64: transaction.toEnvelope().toXDR('base64'),
  };
}

const fixture = {
  provenance: 'ripple-binary-codec 2.11.0, ripple-keypairs 3.1.0, @stellar/stellar-base 14.1.0',
  xrp_account_delete: xrpAccountDelete(),
  stellar_account_merge: stellarAccountMerge(),
};
fs.writeFileSync('core/tests/fixtures/account-closing.json', JSON.stringify(fixture, null, 2) + '\n');
