// A CIP-1852 account as cardano-serialization-lib derives it: its extended
// public key as CIP-5's acct_xvk, its stake address, and base addresses on
// the receive (role 0) and change (role 1) chains, for accounts 0 and 1 on
// mainnet and Preprod and with a passphrase; an address naming mainnet
// account 0's stake key under account 1's payment key, which account 0 does
// not own; and a transfer spending from three of the account's addresses,
// signed by each address's payment key.
// node tests/vectors/generate-cardano-account-vectors.cjs
const fs = require('node:fs');
const bip39 = require('bip39');
const { bech32 } = require('bech32');
const CSL = require('@emurgo/cardano-serialization-lib-nodejs');

const PHRASE = 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about';
const harden = (n) => 0x80000000 + n;
const accountKey = (passphrase, account) =>
  CSL.Bip32PrivateKey.from_bip39_entropy(Buffer.from(bip39.mnemonicToEntropy(PHRASE), 'hex'), Buffer.from(passphrase, 'utf8'))
    .derive(harden(1852)).derive(harden(1815)).derive(harden(account));
const credential = (key) => CSL.Credential.from_keyhash(key.to_public().to_raw_key().hash());
const base = (network, keys, role, index) =>
  CSL.BaseAddress.new(network, credential(keys.derive(role).derive(index)), credential(keys.derive(2).derive(0)))
    .to_address();
const PATHS = [[0, 0], [0, 1], [0, 2], [0, 19], [0, 20], [0, 45], [1, 0], [1, 3]];

const accounts = [];
for (const [chain, network, account, passphrase] of [
  ['cardano', 1, 0, ''], ['cardano', 1, 1, ''], ['cardano-preprod', 0, 0, ''], ['cardano', 1, 0, 'spectra'],
]) {
  const keys = accountKey(passphrase, account);
  accounts.push({
    chain,
    account,
    passphrase,
    account_key: bech32.encode('acct_xvk', bech32.toWords(Buffer.from(keys.to_public().as_bytes())), 1023),
    stake_address: CSL.RewardAddress.new(network, credential(keys.derive(2).derive(0))).to_address().to_bech32(),
    addresses: PATHS.map(([role, index]) => ({ role, index, address: base(network, keys, role, index).to_bech32() })),
  });
}

// Anyone may name a stake key in an address of their own payment key.
const franken = CSL.BaseAddress.new(1, credential(accountKey('', 1).derive(0).derive(0)),
  credential(accountKey('', 0).derive(2).derive(0))).to_address().to_bech32();

// A transfer from receive addresses 0 and 1 and change address 0 of
// mainnet account 0, each input's address witnessed by its own key, in the
// order the inputs first name it.
const keys = accountKey('', 0);
const spent = [[0, 0], [0, 1], [1, 0]];
const inputs = spent.map(([role, index], n) => ({
  role,
  index,
  address: base(1, keys, role, index).to_bech32(),
  tx_hash: String(n + 1).padStart(2, '0').repeat(32),
  tx_index: n,
  lovelace: '2000000',
}));
const recipient = base(1, accountKey('', 1), 0, 0);
const change = base(1, keys, 0, 0);
const txInputs = CSL.TransactionInputs.new();
for (const input of inputs) {
  txInputs.add(CSL.TransactionInput.new(CSL.TransactionHash.from_bytes(Buffer.from(input.tx_hash, 'hex')), input.tx_index));
}
const txOutputs = CSL.TransactionOutputs.new();
txOutputs.add(CSL.TransactionOutput.new(recipient, CSL.Value.new(CSL.BigNum.from_str('4000000'))));
txOutputs.add(CSL.TransactionOutput.new(change, CSL.Value.new(CSL.BigNum.from_str('1800000'))));
const body = CSL.TransactionBody.new_tx_body(txInputs, txOutputs, CSL.BigNum.from_str('200000'));
body.set_ttl(CSL.BigNum.from_str('5000'));
const fixed = CSL.FixedTransaction.new_from_body_bytes(body.to_bytes());
for (const [role, index] of spent) fixed.sign_and_add_vkey_signature(keys.derive(role).derive(index).to_raw_key());

fs.writeFileSync('core/tests/fixtures/cardano-account.json', JSON.stringify({
  provenance: '@emurgo/cardano-serialization-lib-nodejs 17.0.0, bip39 3.1.0, bech32 2.0.0',
  phrase: PHRASE,
  accounts,
  franken,
  transfer: {
    inputs,
    recipient: recipient.to_bech32(),
    change: change.to_bech32(),
    body: Buffer.from(body.to_bytes()).toString('hex'),
    transaction: Buffer.from(fixed.to_bytes()).toString('hex'),
  },
}, null, 2) + '\n');
